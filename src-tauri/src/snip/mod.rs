pub mod capture;
pub mod clipboard;
pub mod commands;
pub mod models;
pub mod scroll_capture;
pub mod stitcher;
pub mod storage;
pub mod windows;

use crate::snip::capture::capture_virtual_desktop;
use crate::snip::models::AppSettings;
use crate::snip::windows::{
    close_window_if_exists, finalize_capture_pipeline, open_capture_overlay, SnipState,
};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub fn register_hotkeys(app: &AppHandle, settings: &AppSettings) {
    let gs = app.global_shortcut();

    let register_one = |hotkey: &str, action: &'static str| {
        if hotkey.trim().is_empty() {
            return;
        }
        if let Ok(shortcut) = hotkey.parse::<Shortcut>() {
            let _ = gs.on_shortcut(shortcut, move |app_handle, _shortcut, event| {
                if event.state() == ShortcutState::Pressed {
                    let handle = app_handle.clone();
                    std::thread::spawn(move || match action {
                        "region" => {
                            let _ = open_capture_overlay(&handle, "region");
                        }
                        "scroll" => {
                            let _ = open_capture_overlay(&handle, "scroll");
                        }
                        "fullscreen" => {
                            if let Ok((rect, img)) = capture_virtual_desktop() {
                                let _ = finalize_capture_pipeline(&handle, img, Some(rect), false);
                            }
                        }
                        _ => {}
                    });
                }
            });
        }
    };

    register_one(&settings.hotkey_region, "region");
    register_one(&settings.hotkey_scroll, "scroll");
    register_one(&settings.hotkey_fullscreen, "fullscreen");
}

pub fn set_module_enabled(app: &AppHandle, enabled: bool) {
    if !enabled {
        close_window_if_exists(app, "snip-overlay");
        close_window_if_exists(app, "snip-toast");
        close_window_if_exists(app, "snip-scroll-border");
        close_window_if_exists(app, "snip-scroll-hud");
    }
}

pub fn mark_quitting(app: &AppHandle) {
    if let Some(state) = app.try_state::<SnipState>() {
        state.quitting.store(true, Ordering::SeqCst);
    }
}
