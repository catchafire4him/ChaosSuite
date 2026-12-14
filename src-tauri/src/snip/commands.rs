use crate::core::ocr::extract_text_from_rgba;
use crate::snip::capture::capture_virtual_desktop;
use crate::snip::clipboard::{copy_rgba_to_clipboard, copy_text_to_clipboard};
use crate::snip::models::{AppSettings, CaptureItem, OverlaySessionPayload, Rect};
use crate::snip::scroll_capture::{
    cancel_session, finish_session, set_mode, start_session, step_once, ScrollMode,
};
use crate::snip::storage;
use crate::snip::windows::{
    close_window_if_exists, finalize_capture_pipeline, open_capture_overlay, open_editor,
    open_pin_window, SnipState,
};
use image::ImageFormat;
use std::io::Cursor;
use std::path::PathBuf;
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub async fn snip_start_capture(app: AppHandle, mode: String) -> Result<(), String> {
    if mode == "fullscreen" {
        if let Some(hub) = app.get_webview_window("hub") {
            if hub.is_visible().unwrap_or(false) {
                let _ = hub.hide();
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
        }
        let (rect, img) = capture_virtual_desktop()?;
        let _ = finalize_capture_pipeline(&app, img, Some(rect), false)?;
        return Ok(());
    }
    open_capture_overlay(&app, &mode)
}

#[tauri::command]
pub fn snip_get_overlay_session(state: State<'_, SnipState>) -> Result<OverlaySessionPayload, String> {
    let guard = state.overlay_cache.lock();
    let cache = guard.as_ref().ok_or("No active overlay session")?;
    Ok(OverlaySessionPayload {
        virtual_rect: cache.virtual_rect,
        initial_mode: cache.initial_mode.clone(),
        windows: cache.windows.clone(),
    })
}

#[tauri::command]
pub async fn snip_get_overlay_image_bytes(state: State<'_, SnipState>) -> Result<Response, String> {
    let guard = state.overlay_cache.lock();
    let cache = guard.as_ref().ok_or("No active overlay session")?;
    let mut buf = Cursor::new(Vec::new());
    cache
        .image
        .write_to(&mut buf, ImageFormat::Png)
        .map_err(|e| format!("PNG encode failed: {e}"))?;
    Ok(Response::new(buf.into_inner()))
}

#[tauri::command]
pub async fn snip_complete_region_capture(
    app: AppHandle,
    state: State<'_, SnipState>,
    rect: Rect,
    start_scroll: bool,
) -> Result<(), String> {
    let cropped = {
        let mut guard = state.overlay_cache.lock();
        let cache = guard.take().ok_or("No overlay cache")?;
        let rel_x = (rect.x - cache.virtual_rect.x).max(0) as u32;
        let rel_y = (rect.y - cache.virtual_rect.y).max(0) as u32;
        let max_w = cache.image.width().saturating_sub(rel_x);
        let max_h = cache.image.height().saturating_sub(rel_y);
        let w = rect.width.min(max_w).max(1);
        let h = rect.height.min(max_h).max(1);
        image::imageops::crop_imm(&cache.image, rel_x, rel_y, w, h).to_image()
    };

    close_window_if_exists(&app, "snip-overlay");

    if start_scroll {
        start_session(
            &app,
            state.scroll_session.clone(),
            rect,
            ScrollMode::Auto,
            Some(cropped),
        )?;
    } else {
        let _ = finalize_capture_pipeline(&app, cropped, Some(rect), false)?;
    }

    Ok(())
}

#[tauri::command]
pub async fn snip_complete_fullscreen_capture(
    app: AppHandle,
    state: State<'_, SnipState>,
) -> Result<(), String> {
    let (rect, img) = {
        let mut guard = state.overlay_cache.lock();
        let cache = guard.take().ok_or("No overlay cache")?;
        (cache.virtual_rect, cache.image)
    };
    close_window_if_exists(&app, "snip-overlay");
    let _ = finalize_capture_pipeline(&app, img, Some(rect), false)?;
    Ok(())
}

#[tauri::command]
pub async fn snip_cancel_overlay(
    app: AppHandle,
    state: State<'_, SnipState>,
) -> Result<(), String> {
    *state.overlay_cache.lock() = None;
    close_window_if_exists(&app, "snip-overlay");
    Ok(())
}

#[tauri::command]
pub fn snip_get_capture_meta(id: String) -> Result<CaptureItem, String> {
    storage::load_history()
        .into_iter()
        .find(|c| c.id == id)
        .ok_or_else(|| "Capture not found".to_string())
}

#[tauri::command]
pub async fn snip_get_capture_image_bytes(id: String) -> Result<Response, String> {
    let item = snip_get_capture_meta(id)?;
    let bytes = std::fs::read(&item.file_path).map_err(|e| e.to_string())?;
    Ok(Response::new(bytes))
}

#[tauri::command]
pub async fn snip_get_capture_thumb_bytes(id: String) -> Result<Response, String> {
    let item = snip_get_capture_meta(id)?;
    let bytes = std::fs::read(&item.thumb_path)
        .or_else(|_| std::fs::read(&item.file_path))
        .map_err(|e| e.to_string())?;
    Ok(Response::new(bytes))
}

#[tauri::command]
pub async fn snip_copy_capture_to_clipboard(id: String) -> Result<(), String> {
    let item = snip_get_capture_meta(id)?;
    let img = image::open(&item.file_path)
        .map_err(|e| e.to_string())?
        .to_rgba8();
    copy_rgba_to_clipboard(&img)
}

#[tauri::command]
pub async fn snip_copy_png_bytes_to_clipboard(png_bytes: Vec<u8>) -> Result<(), String> {
    let img = image::load_from_memory(&png_bytes)
        .map_err(|e| format!("Decode PNG failed: {e}"))?
        .to_rgba8();
    copy_rgba_to_clipboard(&img)
}

#[tauri::command]
pub async fn snip_save_png_bytes_to_path(png_bytes: Vec<u8>, path: String) -> Result<(), String> {
    let img = image::load_from_memory(&png_bytes)
        .map_err(|e| format!("Decode PNG failed: {e}"))?
        .to_rgba8();
    storage::export_rgba_to_path(&img, &PathBuf::from(path), "png")
}

#[tauri::command]
pub async fn snip_save_capture_to_path(id: String, path: String) -> Result<(), String> {
    let item = snip_get_capture_meta(id)?;
    let img = image::open(&item.file_path)
        .map_err(|e| e.to_string())?
        .to_rgba8();
    storage::export_rgba_to_path(&img, &PathBuf::from(path), "png")
}

#[tauri::command]
pub async fn snip_run_ocr(id: String) -> Result<String, String> {
    let item = snip_get_capture_meta(id)?;
    let img = image::open(&item.file_path)
        .map_err(|e| e.to_string())?
        .to_rgba8();
    let text = extract_text_from_rgba(&img)?;
    if !text.trim().is_empty() {
        let _ = copy_text_to_clipboard(&text);
    }
    Ok(text)
}

#[tauri::command]
pub fn snip_copy_text(text: String) -> Result<(), String> {
    copy_text_to_clipboard(&text)
}

#[tauri::command]
pub async fn snip_open_editor(app: AppHandle, id: String) -> Result<(), String> {
    open_editor(&app, &id)
}

/// Cross-module bridge: opens any image file (e.g. a WinClip image clip) in the Markup Editor.
#[tauri::command]
pub async fn snip_open_editor_for_file(
    app: AppHandle,
    state: State<'_, SnipState>,
    path: String,
) -> Result<String, String> {
    let img = image::open(&path)
        .map_err(|e| format!("Failed to open image for annotation: {e}"))?
        .to_rgba8();
    let settings = state.settings.lock().clone();
    let item = storage::save_capture(&img, None, false, &settings)?;
    open_editor(&app, &item.id)?;
    Ok(item.id)
}

#[tauri::command]
pub async fn snip_open_pin(app: AppHandle, id: String) -> Result<(), String> {
    let item = snip_get_capture_meta(id.clone())?;
    open_pin_window(&app, &id, item.width, item.height)
}

#[tauri::command]
pub async fn snip_start_scroll_from_capture(
    app: AppHandle,
    state: State<'_, SnipState>,
    id: String,
) -> Result<(), String> {
    let item = snip_get_capture_meta(id)?;
    let rect = item
        .source_rect
        .ok_or("This capture does not have a screen region for scrolling")?;
    start_session(&app, state.scroll_session.clone(), rect, ScrollMode::Auto, None)
}

#[tauri::command]
pub async fn snip_scroll_step_once(
    app: AppHandle,
    state: State<'_, SnipState>,
) -> Result<(), String> {
    step_once(&app, state.scroll_session.clone())
}

#[tauri::command]
pub async fn snip_scroll_set_mode(
    app: AppHandle,
    state: State<'_, SnipState>,
    mode: String,
) -> Result<(), String> {
    set_mode(&app, state.scroll_session.clone(), ScrollMode::from_str(&mode));
    Ok(())
}

#[tauri::command]
pub async fn snip_scroll_finish(
    app: AppHandle,
    state: State<'_, SnipState>,
) -> Result<(), String> {
    finish_session(&app, state.scroll_session.clone())
}

#[tauri::command]
pub async fn snip_scroll_cancel(
    app: AppHandle,
    state: State<'_, SnipState>,
) -> Result<(), String> {
    cancel_session(&app, state.scroll_session.clone());
    Ok(())
}

#[tauri::command]
pub fn snip_list_history() -> Vec<CaptureItem> {
    storage::load_history()
}

#[tauri::command]
pub fn snip_delete_history_item(id: String) -> Result<(), String> {
    storage::delete_capture(&id)
}

#[tauri::command]
pub fn snip_open_in_explorer(path: String) -> Result<(), String> {
    std::process::Command::new("explorer")
        .args(["/select,", &path])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn snip_get_settings(state: State<'_, SnipState>) -> AppSettings {
    state.settings.lock().clone()
}

#[tauri::command]
pub fn snip_update_settings(
    app: AppHandle,
    state: State<'_, SnipState>,
    settings: AppSettings,
) -> Result<(), String> {
    storage::save_settings(&settings)?;
    *state.settings.lock() = settings;
    crate::re_register_all_hotkeys(&app);
    Ok(())
}
