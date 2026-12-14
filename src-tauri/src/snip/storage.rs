use crate::snip::models::{AppSettings, CaptureItem, Rect};
use chrono::Local;
use image::{imageops::FilterType, ImageFormat, RgbaImage};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub fn data_dir() -> PathBuf {
    crate::core::paths::snip_dir()
}

pub fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn history_path() -> PathBuf {
    data_dir().join("history.json")
}

pub fn load_settings() -> AppSettings {
    let path = settings_path();
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(settings_path(), json).map_err(|e| e.to_string())
}

pub fn load_history() -> Vec<CaptureItem> {
    let path = history_path();
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_history(items: &[CaptureItem]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    fs::write(history_path(), json).map_err(|e| e.to_string())
}

pub fn save_capture(
    img: &RgbaImage,
    source_rect: Option<Rect>,
    is_scrolling: bool,
    settings: &AppSettings,
) -> Result<CaptureItem, String> {
    let id = Uuid::new_v4().to_string();
    let now = Local::now();
    let created_at = now.to_rfc3339();

    let dir = data_dir();
    let file_path = dir.join("captures").join(format!("{id}.png"));
    let thumb_path = dir.join("thumbs").join(format!("{id}.png"));

    img.save_with_format(&file_path, ImageFormat::Png)
        .map_err(|e| format!("Failed saving capture PNG: {e}"))?;

    // Generate lightweight thumbnail (max 420px wide, max 260px tall crop/fit)
    let thumb = make_thumbnail(img, 420, 260);
    let _ = thumb.save_with_format(&thumb_path, ImageFormat::Png);

    // Optional auto-save to user folder
    let mut auto_saved_path = None;
    if settings.auto_save && !settings.auto_save_dir.trim().is_empty() {
        let out_dir = PathBuf::from(&settings.auto_save_dir);
        if fs::create_dir_all(&out_dir).is_ok() {
            let ext = match settings.default_format.as_str() {
                "jpeg" | "jpg" => "jpg",
                "webp" => "webp",
                _ => "png",
            };
            let stamp = now.format("%Y-%m-%d_%H-%M-%S");
            let prefix = if is_scrolling { "Windowsnip_Scroll" } else { "Windowsnip" };
            let target = out_dir.join(format!("{prefix}_{stamp}.{ext}"));
            if export_rgba_to_path(img, &target, ext).is_ok() {
                auto_saved_path = Some(target.to_string_lossy().to_string());
            }
        }
    }

    let item = CaptureItem {
        id,
        created_at,
        width: img.width(),
        height: img.height(),
        file_path: file_path.to_string_lossy().to_string(),
        thumb_path: thumb_path.to_string_lossy().to_string(),
        source_rect,
        is_scrolling,
        auto_saved_path,
    };

    let mut history = load_history();
    history.insert(0, item.clone());
    if history.len() > 100 {
        for old in history.drain(100..) {
            let _ = fs::remove_file(&old.file_path);
            let _ = fs::remove_file(&old.thumb_path);
        }
    }
    let _ = save_history(&history);

    Ok(item)
}

pub fn make_thumbnail(img: &RgbaImage, max_w: u32, max_h: u32) -> RgbaImage {
    let w = img.width();
    let h = img.height();
    // For very tall scrolling screenshots, crop the top portion for a readable thumbnail
    let source = if h > w * 2 {
        image::imageops::crop_imm(img, 0, 0, w, (w * 2).min(h)).to_image()
    } else {
        img.clone()
    };

    let scale = (max_w as f32 / source.width() as f32)
        .min(max_h as f32 / source.height() as f32)
        .min(1.0);
    let tw = ((source.width() as f32 * scale).round() as u32).max(1);
    let th = ((source.height() as f32 * scale).round() as u32).max(1);
    image::imageops::resize(&source, tw, th, FilterType::Triangle)
}

pub fn export_rgba_to_path(img: &RgbaImage, path: &Path, format_hint: &str) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_else(|| format_hint.to_lowercase());

    match ext.as_str() {
        "jpg" | "jpeg" => {
            let rgb = image::DynamicImage::ImageRgba8(img.clone()).to_rgb8();
            rgb.save_with_format(path, ImageFormat::Jpeg)
                .map_err(|e| format!("JPEG save failed: {e}"))
        }
        "webp" => img
            .save_with_format(path, ImageFormat::WebP)
            .map_err(|e| format!("WebP save failed: {e}")),
        _ => img
            .save_with_format(path, ImageFormat::Png)
            .map_err(|e| format!("PNG save failed: {e}")),
    }
}

pub fn delete_capture(id: &str) -> Result<(), String> {
    let mut history = load_history();
    if let Some(pos) = history.iter().position(|c| c.id == id) {
        let item = history.remove(pos);
        let _ = fs::remove_file(&item.file_path);
        let _ = fs::remove_file(&item.thumb_path);
        save_history(&history)?;
    }
    Ok(())
}
