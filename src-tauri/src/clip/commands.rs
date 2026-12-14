use crate::clip::clipboard::{monitor, paste};
use crate::clip::db::{AppSettings, Clip, ClipQuery, Collection, Db};
use crate::core::ocr;
use crate::clip::paste_stack::{PasteStack, PasteStackMode, PasteStackSnapshot};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

pub struct ClipState {
    pub db: Arc<Db>,
    pub paste_stack: Arc<Mutex<PasteStack>>,
    pub window_pinned: AtomicBool,
}

#[tauri::command]
pub fn clip_list_clips(state: State<'_, ClipState>, query: ClipQuery) -> Result<Vec<Clip>, String> {
    state.db.query_clips(query)
}

#[tauri::command]
pub fn clip_get_clip(state: State<'_, ClipState>, id: i64) -> Result<Option<Clip>, String> {
    state.db.get_clip(id)
}

#[tauri::command]
pub fn clip_paste_clip(
    app: AppHandle,
    state: State<'_, ClipState>,
    id: i64,
    plain_text_only: Option<bool>,
    text_override: Option<String>,
) -> Result<(), String> {
    let clip = state
        .db
        .get_clip(id)?
        .ok_or_else(|| "Clip not found".to_string())?;

    paste::write_clip_to_clipboard(
        &clip,
        plain_text_only.unwrap_or(false),
        text_override.as_deref(),
    )?;
    let _ = state.db.increment_use_count(id);

    if let Some(win) = app.get_webview_window("clip-palette") {
        let _ = win.hide();
    }

    std::thread::spawn(|| {
        paste::restore_focus_and_send_paste();
    });

    Ok(())
}

#[tauri::command]
pub fn clip_copy_only(
    state: State<'_, ClipState>,
    id: i64,
    plain_text_only: Option<bool>,
    text_override: Option<String>,
) -> Result<(), String> {
    let clip = state
        .db
        .get_clip(id)?
        .ok_or_else(|| "Clip not found".to_string())?;

    paste::write_clip_to_clipboard(
        &clip,
        plain_text_only.unwrap_or(false),
        text_override.as_deref(),
    )?;
    let _ = state.db.increment_use_count(id);
    Ok(())
}

#[tauri::command]
pub fn clip_delete_clip(state: State<'_, ClipState>, id: i64) -> Result<(), String> {
    state.db.delete_clip(id)
}

#[tauri::command]
pub fn clip_toggle_pin(state: State<'_, ClipState>, id: i64) -> Result<Option<Clip>, String> {
    state.db.toggle_pin(id)
}

#[tauri::command]
pub fn clip_assign_collection(
    state: State<'_, ClipState>,
    id: i64,
    collection_id: Option<i64>,
) -> Result<Option<Clip>, String> {
    state.db.assign_collection(id, collection_id)
}

#[tauri::command]
pub fn clip_clear_history(state: State<'_, ClipState>) -> Result<usize, String> {
    state.db.clear_unpinned_history()
}

#[tauri::command]
pub fn clip_get_source_apps(state: State<'_, ClipState>) -> Result<Vec<String>, String> {
    state.db.list_source_apps()
}

#[tauri::command]
pub fn clip_sync_get_status() -> crate::clip::sync::ClipSyncStatus {
    crate::clip::sync::get_sync_status()
}

#[tauri::command]
pub fn clip_sync_set_enabled(app: AppHandle, enabled: bool) -> crate::clip::sync::ClipSyncStatus {
    crate::clip::sync::set_sync_enabled(&app, enabled)
}

#[tauri::command]
pub fn clip_get_image_bytes(
    state: State<'_, ClipState>,
    id: i64,
    thumb: Option<bool>,
) -> Result<tauri::ipc::Response, String> {
    let clip = state
        .db
        .get_clip(id)?
        .ok_or_else(|| "Clip not found".to_string())?;
    let use_thumb = thumb.unwrap_or(false);
    let path = if use_thumb {
        clip.thumb_path.as_deref().or(clip.image_path.as_deref())
    } else {
        clip.image_path.as_deref().or(clip.thumb_path.as_deref())
    }
    .ok_or_else(|| "Clip has no image file".to_string())?;
    let bytes = fs::read(path).map_err(|e| format!("Failed to read clip image: {e}"))?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
pub fn clip_save_image_as(state: State<'_, ClipState>, id: i64, dest_path: String) -> Result<(), String> {
    let clip = state
        .db
        .get_clip(id)?
        .ok_or_else(|| "Clip not found".to_string())?;
    let src = clip
        .image_path
        .ok_or_else(|| "Clip has no image file".to_string())?;
    fs::copy(&src, &dest_path).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn clip_run_ocr_on_clip(
    app: AppHandle,
    state: State<'_, ClipState>,
    id: i64,
) -> Result<Option<Clip>, String> {
    let clip = state
        .db
        .get_clip(id)?
        .ok_or_else(|| "Clip not found".to_string())?;
    let img_path = clip
        .image_path
        .ok_or_else(|| "Clip is not an image".to_string())?;
    let db = Arc::clone(&state.db);
    let path_buf = PathBuf::from(img_path);

    let text = tokio::task::spawn_blocking(move || ocr::extract_text_from_image(&path_buf))
        .await
        .map_err(|e| e.to_string())??;

    let updated = db.update_ocr_text(id, text)?;
    if let Some(ref c) = updated {
        let _ = app.emit("clip-updated", c);
    }
    Ok(updated)
}

#[tauri::command]
pub fn clip_list_collections(state: State<'_, ClipState>) -> Result<Vec<Collection>, String> {
    state.db.list_collections()
}

#[tauri::command]
pub fn clip_create_collection(
    state: State<'_, ClipState>,
    name: String,
    color: String,
) -> Result<Collection, String> {
    state.db.create_collection(name, color)
}

#[tauri::command]
pub fn clip_rename_collection(
    state: State<'_, ClipState>,
    id: i64,
    name: String,
    color: String,
) -> Result<Collection, String> {
    state.db.rename_collection(id, name, color)
}

#[tauri::command]
pub fn clip_delete_collection(state: State<'_, ClipState>, id: i64) -> Result<(), String> {
    state.db.delete_collection(id)
}

#[tauri::command]
pub fn clip_get_paste_stack(state: State<'_, ClipState>) -> Result<PasteStackSnapshot, String> {
    let stack = state.paste_stack.lock().map_err(|e| e.to_string())?;
    Ok(stack.snapshot())
}

#[tauri::command]
pub fn clip_set_paste_stack_enabled(
    app: AppHandle,
    state: State<'_, ClipState>,
    enabled: bool,
) -> Result<PasteStackSnapshot, String> {
    let mut stack = state.paste_stack.lock().map_err(|e| e.to_string())?;
    stack.enabled = enabled;
    let snap = stack.snapshot();
    drop(stack);
    let _ = app.emit("paste-stack-updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn clip_set_paste_stack_mode(
    app: AppHandle,
    state: State<'_, ClipState>,
    mode: PasteStackMode,
) -> Result<PasteStackSnapshot, String> {
    let mut stack = state.paste_stack.lock().map_err(|e| e.to_string())?;
    stack.mode = mode;
    let snap = stack.snapshot();
    drop(stack);
    let _ = app.emit("paste-stack-updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn clip_push_to_paste_stack(
    app: AppHandle,
    state: State<'_, ClipState>,
    clip_id: i64,
) -> Result<PasteStackSnapshot, String> {
    let mut stack = state.paste_stack.lock().map_err(|e| e.to_string())?;
    stack.enabled = true;
    stack.push(clip_id);
    let snap = stack.snapshot();
    drop(stack);
    let _ = app.emit("paste-stack-updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn clip_remove_from_paste_stack(
    app: AppHandle,
    state: State<'_, ClipState>,
    clip_id: i64,
) -> Result<PasteStackSnapshot, String> {
    let mut stack = state.paste_stack.lock().map_err(|e| e.to_string())?;
    stack.remove(clip_id);
    let snap = stack.snapshot();
    drop(stack);
    let _ = app.emit("paste-stack-updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn clip_clear_paste_stack(
    app: AppHandle,
    state: State<'_, ClipState>,
) -> Result<PasteStackSnapshot, String> {
    let mut stack = state.paste_stack.lock().map_err(|e| e.to_string())?;
    stack.clear();
    let snap = stack.snapshot();
    drop(stack);
    let _ = app.emit("paste-stack-updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn clip_paste_next_from_stack(
    app: AppHandle,
    state: State<'_, ClipState>,
) -> Result<PasteStackSnapshot, String> {
    let next_id = {
        let mut stack = state.paste_stack.lock().map_err(|e| e.to_string())?;
        stack.pop_next()
    };

    if let Some(clip_id) = next_id {
        if let Some(clip) = state.db.get_clip(clip_id)? {
            paste::write_clip_to_clipboard(&clip, false, None)?;
            let _ = state.db.increment_use_count(clip_id);
            if let Some(win) = app.get_webview_window("clip-palette") {
                let _ = win.hide();
            }
            std::thread::spawn(|| {
                paste::restore_focus_and_send_paste();
            });
        }
    }

    let snap = state
        .paste_stack
        .lock()
        .map_err(|e| e.to_string())?
        .snapshot();
    let _ = app.emit("paste-stack-updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn clip_get_settings(state: State<'_, ClipState>) -> Result<AppSettings, String> {
    state.db.get_settings()
}

#[tauri::command]
pub fn clip_update_settings(
    app: AppHandle,
    state: State<'_, ClipState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    state.db.save_settings(&settings)?;

    // Re-register global shortcuts across all enabled modules
    crate::re_register_all_hotkeys(&app);

    Ok(settings)
}

#[tauri::command]
pub fn clip_set_capture_paused(app: AppHandle, paused: bool) -> bool {
    monitor::set_capture_paused(paused);
    let _ = app.emit("capture-paused-changed", paused);
    paused
}

#[tauri::command]
pub fn clip_get_capture_paused() -> bool {
    monitor::is_capture_paused()
}

#[tauri::command]
pub fn clip_set_window_pinned(state: State<'_, ClipState>, pinned: bool) -> bool {
    state.window_pinned.store(pinned, Ordering::SeqCst);
    pinned
}

#[tauri::command]
pub fn clip_hide_window(app: AppHandle) {
    if let Some(win) = app.get_webview_window("clip-palette") {
        let _ = win.hide();
    }
}
