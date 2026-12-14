use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowBounds {
    pub hwnd: isize,
    pub title: String,
    pub rect: Rect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureItem {
    pub id: String,
    pub created_at: String,
    pub width: u32,
    pub height: u32,
    pub file_path: String,
    pub thumb_path: String,
    pub source_rect: Option<Rect>,
    pub is_scrolling: bool,
    pub auto_saved_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub hotkey_region: String,
    pub hotkey_scroll: String,
    pub hotkey_fullscreen: String,
    pub auto_copy: bool,
    pub auto_save: bool,
    pub auto_save_dir: String,
    pub toast_duration_secs: u64,
    pub default_format: String,
    pub open_editor_immediately: bool,
    pub launch_at_startup: bool,
    pub theme: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        let default_save_dir = std::env::var("USERPROFILE")
            .map(|p| format!("{}\\Pictures\\Windowsnip", p))
            .unwrap_or_else(|_| "C:\\Windowsnip".to_string());

        Self {
            hotkey_region: "Ctrl+Shift+S".to_string(),
            hotkey_scroll: "Ctrl+Shift+A".to_string(),
            hotkey_fullscreen: "Ctrl+Shift+F".to_string(),
            auto_copy: true,
            auto_save: false,
            auto_save_dir: default_save_dir,
            toast_duration_secs: 6,
            default_format: "png".to_string(),
            open_editor_immediately: false,
            launch_at_startup: false,
            theme: "dark".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlaySessionPayload {
    pub virtual_rect: Rect,
    pub initial_mode: String,
    pub windows: Vec<WindowBounds>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrollStatusPayload {
    pub active: bool,
    pub mode: String, // "auto" | "manual" | "paused"
    pub frame_count: usize,
    pub width: u32,
    pub height: u32,
    pub status: String, // "capturing" | "paused" | "reached_bottom" | "done"
    pub warning: Option<String>,
    pub preview_b64: Option<String>,
}
