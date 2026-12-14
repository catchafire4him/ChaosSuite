pub mod audio;
pub mod commands;
pub mod control;
pub mod engine;
pub mod gemini;
pub mod hotkey;
pub mod inject;
pub mod mic;
pub mod overlay;
pub mod secrets;
pub mod settings;
pub mod sound;
pub mod store;
pub mod touch;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Manager};

pub static VOICE_ENABLED: AtomicBool = AtomicBool::new(true);

pub fn is_enabled() -> bool {
    VOICE_ENABLED.load(Ordering::SeqCst)
}

pub fn set_module_enabled(app: &AppHandle, enabled: bool) {
    VOICE_ENABLED.store(enabled, Ordering::SeqCst);
    if !enabled {
        if let Some(w) = app.get_webview_window("voice-overlay") {
            let _ = w.hide();
        }
        if let Some(w) = app.get_webview_window("voice-touch") {
            let _ = w.hide();
        }
        if let Some(w) = app.get_webview_window("voice-touch-target") {
            let _ = w.hide();
        }
    } else if let Some(state) = app.try_state::<Arc<engine::VoiceState>>() {
        if let Ok(s) = state.settings.lock() {
            if s.touch_button {
                let saved = if s.touch_placed {
                    Some((s.touch_x, s.touch_y))
                } else {
                    None
                };
                touch::setup(app, true, s.touch_size, saved);
            }
        }
    }
}
