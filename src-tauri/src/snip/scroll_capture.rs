use crate::snip::capture::{capture_rect, exclude_hwnd_from_capture, send_mouse_wheel};
use crate::snip::models::{Rect, ScrollStatusPayload};
use crate::snip::stitcher::{ScrollStitcher, StitchOutcome};
use crate::snip::windows::{close_window_if_exists, finalize_capture_pipeline, open_scroll_windows};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{imageops::FilterType, ImageFormat, RgbaImage};
use parking_lot::Mutex;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollMode {
    Auto,
    Manual,
    Paused,
}

impl ScrollMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ScrollMode::Auto => "auto",
            ScrollMode::Manual => "manual",
            ScrollMode::Paused => "paused",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "manual" => ScrollMode::Manual,
            "paused" => ScrollMode::Paused,
            _ => ScrollMode::Auto,
        }
    }
}

pub struct ActiveScrollSession {
    pub rect: Rect,
    pub mode: ScrollMode,
    pub stitcher: ScrollStitcher,
    pub stop_flag: Arc<AtomicBool>,
    pub unchanged_streak: u32,
    pub status: String,
    pub warning: Option<String>,
}

pub type SharedScrollSession = Arc<Mutex<Option<ActiveScrollSession>>>;

fn make_mini_preview_b64(img: &RgbaImage) -> Option<String> {
    let w = img.width();
    let h = img.height();
    let target_w = 120u32.min(w).max(1);
    let scale = target_w as f32 / w as f32;
    let target_h = ((h as f32 * scale).round() as u32).clamp(1, 320);

    // Show bottom-most portion if very tall so user sees live progress
    let src = if (h as f32 * scale) > 320.0 {
        let crop_h = ((320.0 / scale).round() as u32).min(h);
        image::imageops::crop_imm(img, 0, h.saturating_sub(crop_h), w, crop_h).to_image()
    } else {
        img.clone()
    };

    let resized = image::imageops::resize(&src, target_w, target_h, FilterType::Nearest);
    let mut buf = Cursor::new(Vec::new());
    if resized.write_to(&mut buf, ImageFormat::Png).is_ok() {
        Some(format!("data:image/png;base64,{}", STANDARD.encode(buf.into_inner())))
    } else {
        None
    }
}

pub fn emit_status(app: &AppHandle, session: &ActiveScrollSession) {
    let payload = ScrollStatusPayload {
        active: true,
        mode: session.mode.as_str().to_string(),
        frame_count: session.stitcher.frame_count(),
        width: session.stitcher.width(),
        height: session.stitcher.height(),
        status: session.status.clone(),
        warning: session.warning.clone(),
        preview_b64: make_mini_preview_b64(session.stitcher.current_image()),
    };
    let _ = app.emit_to("snip-scroll-hud", "scroll-status", payload);
}

pub fn start_session(
    app: &AppHandle,
    shared: SharedScrollSession,
    rect: Rect,
    initial_mode: ScrollMode,
    initial_frame: Option<RgbaImage>,
) -> Result<(), String> {
    // Cancel any existing session
    cancel_session(app, shared.clone());

    // Close corner toast if open so it doesn't interfere
    close_window_if_exists(app, "snip-toast");

    // Use pre-overlay clean frame if provided; otherwise capture fresh
    let first_frame = match initial_frame {
        Some(img) => img,
        None => {
            thread::sleep(Duration::from_millis(120));
            capture_rect(rect)?
        }
    };
    let stop_flag = Arc::new(AtomicBool::new(false));

    let session = ActiveScrollSession {
        rect,
        mode: initial_mode,
        stitcher: ScrollStitcher::new(first_frame),
        stop_flag: stop_flag.clone(),
        unchanged_streak: 0,
        status: if initial_mode == ScrollMode::Paused {
            "paused".to_string()
        } else {
            "capturing".to_string()
        },
        warning: None,
    };

    {
        let mut guard = shared.lock();
        *guard = Some(session);
    }

    // Open border + HUD windows and exclude them from screen capture
    open_scroll_windows(app, rect)?;
    for label in ["snip-scroll-border", "snip-scroll-hud"] {
        if let Some(win) = app.get_webview_window(label) {
            if let Ok(hwnd) = win.hwnd() {
                exclude_hwnd_from_capture(hwnd.0 as isize);
            }
        }
    }

    // Emit initial status shortly after HUD loads
    let app_init = app.clone();
    let shared_init = shared.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(220));
        if let Some(ref s) = *shared_init.lock() {
            emit_status(&app_init, s);
        }
    });

    // Background worker loop
    let app_bg = app.clone();
    let shared_bg = shared.clone();
    thread::spawn(move || {
        // Allow any closing overlay DWM animation to finish before first scroll
        thread::sleep(Duration::from_millis(250));
        loop {
            if stop_flag.load(Ordering::Relaxed) {
                break;
            }

            let (mode, rect) = {
                let guard = shared_bg.lock();
                match guard.as_ref() {
                    Some(s) => (s.mode, s.rect),
                    None => break,
                }
            };

            match mode {
                ScrollMode::Paused => {
                    thread::sleep(Duration::from_millis(120));
                }
                ScrollMode::Auto => {
                    // Send wheel down inside the capture region
                    let cx = rect.x + (rect.width as i32) / 2;
                    let cy = rect.y + (rect.height as i32) / 2;
                    // ~3-5 notches depending on region height
                    let notches = ((rect.height as i32) / 180).clamp(2, 6);
                    send_mouse_wheel(cx, cy, -120 * notches);

                    thread::sleep(Duration::from_millis(320));
                    if stop_flag.load(Ordering::Relaxed) {
                        break;
                    }

                    if let Ok(frame) = capture_rect(rect) {
                        let mut auto_done = false;
                        {
                            let mut guard = shared_bg.lock();
                            if let Some(s) = guard.as_mut() {
                                if s.mode != ScrollMode::Auto {
                                    continue;
                                }
                                match s.stitcher.add_frame(frame) {
                                    StitchOutcome::Stitched { .. } => {
                                        s.unchanged_streak = 0;
                                        s.warning = None;
                                        s.status = "capturing".to_string();
                                    }
                                    StitchOutcome::Unchanged => {
                                        s.unchanged_streak += 1;
                                        if s.unchanged_streak >= 2 {
                                            s.status = "reached_bottom".to_string();
                                            s.mode = ScrollMode::Paused;
                                            auto_done = true;
                                        }
                                    }
                                    StitchOutcome::NoOverlap => {
                                        s.warning = Some(
                                            "Scroll step too large — try +1 Step or Manual mode"
                                                .to_string(),
                                        );
                                        s.mode = ScrollMode::Paused;
                                        s.status = "paused".to_string();
                                    }
                                    StitchOutcome::MaxHeightReached => {
                                        s.status = "reached_bottom".to_string();
                                        s.warning = Some("Maximum height (30,000 px) reached".to_string());
                                        s.mode = ScrollMode::Paused;
                                        auto_done = true;
                                    }
                                }
                                emit_status(&app_bg, s);
                            }
                        }

                        if auto_done {
                            thread::sleep(Duration::from_millis(450));
                            let _ = finish_session(&app_bg, shared_bg.clone());
                            break;
                        }
                    }
                }
                ScrollMode::Manual => {
                    thread::sleep(Duration::from_millis(180));
                    if stop_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    if let Ok(frame) = capture_rect(rect) {
                        let mut guard = shared_bg.lock();
                        if let Some(s) = guard.as_mut() {
                            if s.mode != ScrollMode::Manual {
                                continue;
                            }
                            match s.stitcher.add_frame(frame) {
                                StitchOutcome::Stitched { .. } => {
                                    s.warning = None;
                                    s.status = "capturing".to_string();
                                    emit_status(&app_bg, s);
                                }
                                StitchOutcome::NoOverlap => {
                                    s.warning = Some(
                                        "Scrolled too fast — scroll back slightly".to_string(),
                                    );
                                    emit_status(&app_bg, s);
                                }
                                StitchOutcome::MaxHeightReached => {
                                    s.warning = Some("Maximum height reached".to_string());
                                    s.mode = ScrollMode::Paused;
                                    emit_status(&app_bg, s);
                                }
                                StitchOutcome::Unchanged => {}
                            }
                        }
                    }
                }
            }
        }
    });

    Ok(())
}

pub fn step_once(app: &AppHandle, shared: SharedScrollSession) -> Result<(), String> {
    let rect = {
        let mut guard = shared.lock();
        let s = guard.as_mut().ok_or("No active scroll session")?;
        s.mode = ScrollMode::Paused;
        s.status = "capturing".to_string();
        s.rect
    };

    let cx = rect.x + (rect.width as i32) / 2;
    let cy = rect.y + (rect.height as i32) / 2;
    let notches = ((rect.height as i32) / 200).clamp(2, 5);
    send_mouse_wheel(cx, cy, -120 * notches);
    thread::sleep(Duration::from_millis(300));

    let frame = capture_rect(rect)?;
    let mut guard = shared.lock();
    if let Some(s) = guard.as_mut() {
        match s.stitcher.add_frame(frame) {
            StitchOutcome::Stitched { .. } => {
                s.unchanged_streak = 0;
                s.warning = None;
                s.status = "paused".to_string();
            }
            StitchOutcome::Unchanged => {
                s.status = "reached_bottom".to_string();
                s.warning = Some("Reached bottom of scrollable area".to_string());
            }
            StitchOutcome::NoOverlap => {
                s.warning = Some("Could not match overlap — try Manual scroll".to_string());
                s.status = "paused".to_string();
            }
            StitchOutcome::MaxHeightReached => {
                s.warning = Some("Maximum height reached".to_string());
                s.status = "reached_bottom".to_string();
            }
        }
        emit_status(app, s);
    }
    Ok(())
}

pub fn set_mode(app: &AppHandle, shared: SharedScrollSession, mode: ScrollMode) {
    let mut guard = shared.lock();
    if let Some(s) = guard.as_mut() {
        s.mode = mode;
        s.unchanged_streak = 0;
        s.warning = None;
        s.status = if mode == ScrollMode::Paused {
            "paused".to_string()
        } else {
            "capturing".to_string()
        };
        emit_status(app, s);
    }
}

pub fn finish_session(app: &AppHandle, shared: SharedScrollSession) -> Result<(), String> {
    let session_opt = {
        let mut guard = shared.lock();
        guard.take()
    };

    close_window_if_exists(app, "snip-scroll-hud");
    close_window_if_exists(app, "snip-scroll-border");

    if let Some(s) = session_opt {
        s.stop_flag.store(true, Ordering::Relaxed);
        let rect = s.rect;
        let final_img = s.stitcher.finalize();
        let _ = finalize_capture_pipeline(app, final_img, Some(rect), true)?;
    }
    Ok(())
}

pub fn cancel_session(app: &AppHandle, shared: SharedScrollSession) {
    let session_opt = {
        let mut guard = shared.lock();
        guard.take()
    };
    if let Some(s) = session_opt {
        s.stop_flag.store(true, Ordering::Relaxed);
    }
    close_window_if_exists(app, "snip-scroll-hud");
    close_window_if_exists(app, "snip-scroll-border");
}
