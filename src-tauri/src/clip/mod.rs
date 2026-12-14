pub mod clipboard;
pub mod commands;
pub mod db;
pub mod paste_stack;
pub mod sync;

use clipboard::{monitor, paste};
use commands::ClipState;
use db::AppSettings;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub fn toggle_palette(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("clip-palette") {
        let is_visible = win.is_visible().unwrap_or(false);
        if is_visible {
            let _ = win.hide();
        } else {
            paste::capture_foreground_window();
            let _ = win.center();
            let _ = win.show();
            let _ = win.set_focus();
            let _ = app.emit("palette-opened", ());
        }
    }
}

pub fn register_hotkeys(app: &AppHandle, settings: &AppSettings) {
    let main_hk = settings.hotkey.clone();
    let stack_hk = settings.paste_stack_hotkey.clone();

    if !main_hk.trim().is_empty() {
        let _ = app
            .global_shortcut()
            .on_shortcut(main_hk.as_str(), move |app_handle, _shortcut, event| {
                if event.state() == ShortcutState::Pressed {
                    toggle_palette(app_handle);
                }
            });
    }

    if !stack_hk.trim().is_empty() {
        let _ = app
            .global_shortcut()
            .on_shortcut(stack_hk.as_str(), move |app_handle, _shortcut, event| {
                if event.state() == ShortcutState::Pressed {
                    let state = app_handle.state::<ClipState>();
                    let next_id = {
                        let Ok(mut stack) = state.paste_stack.lock() else {
                            return;
                        };
                        if !stack.enabled {
                            return;
                        }
                        stack.pop_next()
                    };
                    if let Some(clip_id) = next_id {
                        paste::capture_foreground_window();
                        if let Ok(Some(clip)) = state.db.get_clip(clip_id) {
                            if paste::write_clip_to_clipboard(&clip, false, None).is_ok() {
                                let _ = state.db.increment_use_count(clip_id);
                                std::thread::spawn(|| {
                                    paste::restore_focus_and_send_paste();
                                });
                            }
                        }
                        if let Ok(stack) = state.paste_stack.lock() {
                            let snap = stack.snapshot();
                            let _ = app_handle.emit("paste-stack-updated", &snap);
                        }
                    }
                }
            });
    }
}

pub fn set_module_enabled(app: &AppHandle, enabled: bool) {
    monitor::set_capture_paused(!enabled);
    if !enabled {
        if let Some(win) = app.get_webview_window("clip-palette") {
            let _ = win.hide();
        }
    }
}
