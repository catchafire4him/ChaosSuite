use image::{Rgba, RgbaImage};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StitchOutcome {
    Stitched { added_rows: u32 },
    Unchanged,
    NoOverlap,
    MaxHeightReached,
}

pub struct ScrollStitcher {
    accumulated: RgbaImage,
    last_frame: RgbaImage,
    sticky_top: u32,
    sticky_bottom: u32,
    sticky_detected: bool,
    frame_count: usize,
    max_height: u32,
}

impl ScrollStitcher {
    pub fn new(first_frame: RgbaImage) -> Self {
        Self {
            accumulated: first_frame.clone(),
            last_frame: first_frame,
            sticky_top: 0,
            sticky_bottom: 0,
            sticky_detected: false,
            frame_count: 1,
            max_height: 30_000,
        }
    }

    pub fn width(&self) -> u32 {
        self.accumulated.width()
    }

    pub fn height(&self) -> u32 {
        self.accumulated.height()
    }

    pub fn frame_count(&self) -> usize {
        self.frame_count
    }

    pub fn current_image(&self) -> &RgbaImage {
        &self.accumulated
    }

    pub fn add_frame(&mut self, next: RgbaImage) -> StitchOutcome {
        let w = self.last_frame.width();
        let h = self.last_frame.height();
        if next.width() != w || next.height() != h {
            return StitchOutcome::NoOverlap;
        }
        if self.accumulated.height() >= self.max_height {
            return StitchOutcome::MaxHeightReached;
        }

        // Exclude right scrollbar margin when comparing
        let cmp_w = if w > 40 { w - 20 } else { w };

        // Quick check if the entire frame is unchanged
        if is_band_identical(&self.last_frame, &next, 0, h, cmp_w) {
            return StitchOutcome::Unchanged;
        }

        // Detect sticky top/bottom on the first real scroll movement
        if !self.sticky_detected {
            let (st, sb) = detect_sticky_bands(&self.last_frame, &next, cmp_w);
            self.sticky_top = st;
            self.sticky_bottom = sb;
            self.sticky_detected = true;

            // If we detected a sticky bottom, trim it from the initial accumulated frame
            // so it will be appended once at finalize() instead of duplicated in the middle.
            if sb > 0 && self.accumulated.height() > sb + 8 {
                let keep_h = self.accumulated.height() - sb;
                self.accumulated = crop_vertical(&self.accumulated, 0, keep_h);
            }
        }

        let body_top = self.sticky_top;
        let body_bottom = h.saturating_sub(self.sticky_bottom);
        if body_bottom <= body_top + 24 {
            return StitchOutcome::NoOverlap;
        }
        let body_h = body_bottom - body_top;

        // Check if scrollable body itself is unchanged (bottom of page reached)
        if is_band_identical(&self.last_frame, &next, body_top, body_bottom, cmp_w) {
            return StitchOutcome::Unchanged;
        }

        // Template near the bottom of prev's scrollable body
        let template_h = (body_h / 5).clamp(24, 80).min(body_h.saturating_sub(8));
        let template_y_in_prev = body_bottom - template_h;

        let best = find_vertical_overlap(
            &self.last_frame,
            &next,
            template_y_in_prev,
            template_h,
            body_top,
            body_bottom,
            cmp_w,
        );

        let Some(match_y_in_next) = best else {
            return StitchOutcome::NoOverlap;
        };

        // match_y_in_next corresponds to template_y_in_prev.
        // If match_y_in_next >= template_y_in_prev, the user didn't scroll down.
        if match_y_in_next >= template_y_in_prev {
            return StitchOutcome::Unchanged;
        }

        let new_start_y = match_y_in_next + template_h;
        if new_start_y >= body_bottom {
            return StitchOutcome::Unchanged;
        }

        let added_rows = (body_bottom - new_start_y).min(self.max_height.saturating_sub(self.accumulated.height()));
        if added_rows == 0 {
            return StitchOutcome::MaxHeightReached;
        }

        let old_h = self.accumulated.height();
        let new_h = old_h + added_rows;
        let mut combined = RgbaImage::new(w, new_h);

        // Copy existing accumulated image
        let old_raw = self.accumulated.as_raw();
        let comb_raw = combined.as_mut();
        comb_raw[..old_raw.len()].copy_from_slice(old_raw);

        // Append newly revealed rows from `next`
        let row_bytes = (w as usize) * 4;
        let next_raw = next.as_raw();
        for r in 0..added_rows {
            let src_y = (new_start_y + r) as usize;
            let dst_y = (old_h + r) as usize;
            let src_off = src_y * row_bytes;
            let dst_off = dst_y * row_bytes;
            comb_raw[dst_off..dst_off + row_bytes]
                .copy_from_slice(&next_raw[src_off..src_off + row_bytes]);
        }

        // Subtle 2px seam blend if possible
        if old_h >= 2 && new_start_y >= 2 {
            for x in 0..w {
                let p_prev = self.accumulated.get_pixel(x, old_h - 1);
                let p_next = next.get_pixel(x, new_start_y - 1);
                let blended = Rgba([
                    ((p_prev[0] as u16 + p_next[0] as u16) / 2) as u8,
                    ((p_prev[1] as u16 + p_next[1] as u16) / 2) as u8,
                    ((p_prev[2] as u16 + p_next[2] as u16) / 2) as u8,
                    255,
                ]);
                combined.put_pixel(x, old_h - 1, blended);
            }
        }

        self.accumulated = combined;
        self.last_frame = next;
        self.frame_count += 1;

        StitchOutcome::Stitched { added_rows }
    }

    pub fn finalize(self) -> RgbaImage {
        if self.sticky_bottom == 0 || self.frame_count <= 1 {
            return self.accumulated;
        }
        let w = self.accumulated.width();
        let h = self.accumulated.height();
        let sb = self.sticky_bottom.min(self.last_frame.height());
        let mut final_img = RgbaImage::new(w, h + sb);

        let acc_raw = self.accumulated.as_raw();
        final_img.as_mut()[..acc_raw.len()].copy_from_slice(acc_raw);

        let row_bytes = (w as usize) * 4;
        let src_start_y = (self.last_frame.height() - sb) as usize;
        let last_raw = self.last_frame.as_raw();
        let dst_raw = final_img.as_mut();
        for r in 0..(sb as usize) {
            let s = (src_start_y + r) * row_bytes;
            let d = (h as usize + r) * row_bytes;
            dst_raw[d..d + row_bytes].copy_from_slice(&last_raw[s..s + row_bytes]);
        }
        final_img
    }
}

fn crop_vertical(img: &RgbaImage, start_y: u32, height: u32) -> RgbaImage {
    let w = img.width();
    let mut out = RgbaImage::new(w, height);
    let row_bytes = (w as usize) * 4;
    let src_off = (start_y as usize) * row_bytes;
    let len = (height as usize) * row_bytes;
    out.as_mut().copy_from_slice(&img.as_raw()[src_off..src_off + len]);
    out
}

#[inline]
fn luma(raw: &[u8], idx: usize) -> i32 {
    (raw[idx] as i32 * 30 + raw[idx + 1] as i32 * 59 + raw[idx + 2] as i32 * 11) / 100
}

fn row_mad(a: &RgbaImage, ay: u32, b: &RgbaImage, by: u32, cmp_w: u32) -> f32 {
    let w = a.width() as usize;
    let a_raw = a.as_raw();
    let b_raw = b.as_raw();
    let a_row = (ay as usize) * w * 4;
    let b_row = (by as usize) * w * 4;

    let mut diff_sum: u64 = 0;
    let mut count: u64 = 0;
    let mut x = 0usize;
    let limit = cmp_w as usize;
    while x < limit {
        let ai = a_row + x * 4;
        let bi = b_row + x * 4;
        let d = (a_raw[ai] as i32 - b_raw[bi] as i32).abs()
            + (a_raw[ai + 1] as i32 - b_raw[bi + 1] as i32).abs()
            + (a_raw[ai + 2] as i32 - b_raw[bi + 2] as i32).abs();
        diff_sum += d as u64;
        count += 3;
        x += 2;
    }
    if count == 0 {
        0.0
    } else {
        diff_sum as f32 / count as f32
    }
}

fn is_band_identical(a: &RgbaImage, b: &RgbaImage, y_start: u32, y_end: u32, cmp_w: u32) -> bool {
    let mut total_mad = 0.0f32;
    let mut rows = 0u32;
    let mut y = y_start;
    while y < y_end {
        total_mad += row_mad(a, y, b, y, cmp_w);
        rows += 1;
        y += 2;
    }
    if rows == 0 {
        return true;
    }
    (total_mad / rows as f32) < 1.2
}

fn detect_sticky_bands(prev: &RgbaImage, curr: &RgbaImage, cmp_w: u32) -> (u32, u32) {
    let h = prev.height();
    let max_sticky = h / 4;

    let mut sticky_top = 0u32;
    while sticky_top < max_sticky && row_mad(prev, sticky_top, curr, sticky_top, cmp_w) < 1.5 {
        sticky_top += 1;
    }
    // Require at least 8px to consider it a real sticky header
    if sticky_top < 8 {
        sticky_top = 0;
    }

    let mut sticky_bottom = 0u32;
    while sticky_bottom < max_sticky
        && row_mad(prev, h - 1 - sticky_bottom, curr, h - 1 - sticky_bottom, cmp_w) < 1.5
    {
        sticky_bottom += 1;
    }
    if sticky_bottom < 8 {
        sticky_bottom = 0;
    }

    (sticky_top, sticky_bottom)
}

fn find_vertical_overlap(
    prev: &RgbaImage,
    curr: &RgbaImage,
    template_y: u32,
    template_h: u32,
    body_top: u32,
    body_bottom: u32,
    cmp_w: u32,
) -> Option<u32> {
    let w = prev.width() as usize;
    let prev_raw = prev.as_raw();
    let curr_raw = curr.as_raw();

    // Precompute downsampled luminance rows for template
    let step_x = 2usize;
    let sample_cols = ((cmp_w as usize) + step_x - 1) / step_x;
    let mut best_y: Option<u32> = None;
    let mut best_mad = f32::MAX;

    let max_candidate_y = template_y.min(body_bottom.saturating_sub(template_h));

    for cand_y in body_top..=max_candidate_y {
        let mut total_diff: u64 = 0;
        let mut samples: u64 = 0;

        let mut dy = 0u32;
        while dy < template_h {
            let py = (template_y + dy) as usize;
            let cy = (cand_y + dy) as usize;
            let p_row = py * w * 4;
            let c_row = cy * w * 4;

            let mut sx = 0usize;
            while sx < cmp_w as usize {
                let pl = luma(prev_raw, p_row + sx * 4);
                let cl = luma(curr_raw, c_row + sx * 4);
                total_diff += (pl - cl).unsigned_abs() as u64;
                samples += 1;
                sx += step_x;
            }
            dy += 2;
        }

        let mad = total_diff as f32 / samples.max(1) as f32;
        if mad < best_mad {
            best_mad = mad;
            best_y = Some(cand_y);
        }
    }

    let cand = best_y?;
    // Fine verification at every row around best match
    let refine_start = cand.saturating_sub(2).max(body_top);
    let refine_end = (cand + 2).min(max_candidate_y);
    let mut refined_y = cand;
    let mut refined_mad = f32::MAX;

    for cy in refine_start..=refine_end {
        let mut sum = 0.0f32;
        for dy in 0..template_h {
            sum += row_mad(prev, template_y + dy, curr, cy + dy, cmp_w);
        }
        let mad = sum / template_h as f32;
        if mad < refined_mad {
            refined_mad = mad;
            refined_y = cy;
        }
    }

    let _ = sample_cols;
    // Confidence threshold: average per-channel diff < 9.0 out of 255
    if refined_mad < 9.0 {
        Some(refined_y)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Generates a rich synthetic tall page with unique horizontal patterns on every row
    fn make_synthetic_page(width: u32, height: u32) -> RgbaImage {
        let mut img = RgbaImage::new(width, height);
        for y in 0..height {
            for x in 0..width {
                let r = ((y * 7 + x * 3) % 251) as u8;
                let g = ((y * 13 + (x / 4) * 19) % 241) as u8;
                let b = (((y / 3) * 29 + x * 5) % 239) as u8;
                img.put_pixel(x, y, Rgba([r, g, b, 255]));
            }
        }
        img
    }

    fn slice_viewport(
        page: &RgbaImage,
        scroll_y: u32,
        view_h: u32,
        sticky_top: u32,
        sticky_bottom: u32,
    ) -> RgbaImage {
        let w = page.width();
        let mut frame = RgbaImage::new(w, view_h);
        for y in 0..view_h {
            for x in 0..w {
                if y < sticky_top {
                    frame.put_pixel(x, y, Rgba([30, 40, 80, 255]));
                } else if y >= view_h - sticky_bottom {
                    frame.put_pixel(x, y, Rgba([20, 25, 35, 255]));
                } else {
                    let src_y = (scroll_y + y).min(page.height() - 1);
                    frame.put_pixel(x, y, *page.get_pixel(x, src_y));
                }
            }
        }
        frame
    }

    #[test]
    fn test_standard_three_frame_stitch() {
        let page = make_synthetic_page(300, 900);
        let f1 = slice_viewport(&page, 0, 300, 0, 0);
        let f2 = slice_viewport(&page, 160, 300, 0, 0);
        let f3 = slice_viewport(&page, 320, 300, 0, 0);

        let mut stitcher = ScrollStitcher::new(f1);
        assert_eq!(stitcher.add_frame(f2), StitchOutcome::Stitched { added_rows: 160 });
        assert_eq!(stitcher.add_frame(f3), StitchOutcome::Stitched { added_rows: 160 });

        let final_img = stitcher.finalize();
        assert_eq!(final_img.width(), 300);
        assert_eq!(final_img.height(), 620);
    }

    #[test]
    fn test_sticky_header_and_footer_deduplication() {
        let page = make_synthetic_page(320, 1000);
        let f1 = slice_viewport(&page, 0, 300, 40, 30);
        let f2 = slice_viewport(&page, 120, 300, 40, 30);
        let f3 = slice_viewport(&page, 240, 300, 40, 30);

        let mut stitcher = ScrollStitcher::new(f1);
        assert_eq!(stitcher.add_frame(f2), StitchOutcome::Stitched { added_rows: 120 });
        assert_eq!(stitcher.add_frame(f3), StitchOutcome::Stitched { added_rows: 120 });

        let final_img = stitcher.finalize();
        // 300 initial + 120 + 120 = 540 (sticky top kept once, sticky bottom kept once)
        assert_eq!(final_img.height(), 540);
        // Top row is sticky header
        assert_eq!(*final_img.get_pixel(10, 5), Rgba([30, 40, 80, 255]));
        // Bottom row is sticky footer
        assert_eq!(*final_img.get_pixel(10, 535), Rgba([20, 25, 35, 255]));
    }

    #[test]
    fn test_identical_bottom_frame_detected() {
        let page = make_synthetic_page(240, 600);
        let f1 = slice_viewport(&page, 0, 300, 0, 0);
        let f1_dup = slice_viewport(&page, 0, 300, 0, 0);

        let mut stitcher = ScrollStitcher::new(f1);
        assert_eq!(stitcher.add_frame(f1_dup), StitchOutcome::Unchanged);
    }

    #[test]
    fn test_no_overlap_jump_rejected() {
        let page = make_synthetic_page(260, 1200);
        let f1 = slice_viewport(&page, 0, 300, 0, 0);
        let f_far = slice_viewport(&page, 700, 300, 0, 0);

        let mut stitcher = ScrollStitcher::new(f1);
        assert_eq!(stitcher.add_frame(f_far), StitchOutcome::NoOverlap);
    }
}
