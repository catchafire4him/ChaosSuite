use crate::snip::capture::{
    capture_virtual_desktop, exclude_hwnd_from_capture, list_visible_windows, primary_work_area,
};
use crate::snip::clipboard::copy_rgba_to_clipboard;
use crate::snip::models::{AppSettings, CaptureItem, Rect, WindowBounds};
use crate::snip::scroll_capture::SharedScrollSession;
use crate::snip::storage;
use image::RgbaImage;
use parking_lot::Mutex;
use std::sync::atomic::AtomicBool;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder,
};

pub struct OverlayCache {
    pub virtual_rect: Rect,
    pub image: RgbaImage,
    pub windows: Vec<WindowBounds>,
    pub initial_mode: String,
}

pub struct SnipState {
    pub settings: Mutex<AppSettings>,
    pub overlay_cache: Mutex<Option<OverlayCache>>,
    pub scroll_session: SharedScrollSession,
    pub quitting: AtomicBool,
}

pub fn close_window_if_exists(app: &AppHandle, label: &str) {
    if let Some(win) = app.get_webview_window(label) {
        let _ = win.hide();
        let _ = win.close();
    }
}

pub fn open_hub(app: &AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("hub") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
        return Ok(());
    }

    WebviewWindowBuilder::new(app, "hub", WebviewUrl::App("index.html#/hub".into()))
        .title("Windowsnip")
        .inner_size(940.0, 660.0)
        .min_inner_size(760.0, 520.0)
        .center()
        .resizable(true)
        .decorations(true)
        .build()
        .map_err(|e| format!("Failed to open hub: {e}"))?;

    Ok(())
}

pub fn open_capture_overlay(app: &AppHandle, initial_mode: &str) -> Result<(), String> {
    // Close existing overlay or toast
    close_window_if_exists(app, "snip-overlay");
    close_window_if_exists(app, "snip-toast");

    // Hide Hub if visible so we capture the desktop underneath instead of the Hub itself
    if let Some(hub) = app.get_webview_window("hub") {
        if hub.is_visible().unwrap_or(false) {
            let _ = hub.hide();
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
    }

    // Capture freeze-frame & window list BEFORE showing overlay
    let (virtual_rect, image) = capture_virtual_desktop()?;
    let windows = list_visible_windows(std::process::id());

    {
        let state = app.state::<SnipState>();
        let mut cache = state.overlay_cache.lock();
        *cache = Some(OverlayCache {
            virtual_rect,
            image,
            windows,
            initial_mode: initial_mode.to_string(),
        });
    }

    let win = WebviewWindowBuilder::new(app, "snip-overlay", WebviewUrl::App("index.html#/snip/overlay".into()))
        .title("Windowsnip Capture")
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .visible(false)
        .build()
        .map_err(|e| format!("Failed to create overlay window: {e}"))?;

    let _ = win.set_position(PhysicalPosition::new(virtual_rect.x, virtual_rect.y));
    let _ = win.set_size(PhysicalSize::new(virtual_rect.width, virtual_rect.height));
    let _ = win.show();
    let _ = win.set_focus();

    Ok(())
}

pub fn show_corner_toast(app: &AppHandle, capture_id: &str) -> Result<(), String> {
    close_window_if_exists(app, "snip-toast");

    let work = primary_work_area();
    let toast_w = 370.0;
    let toast_h = 228.0;

    let win = WebviewWindowBuilder::new(
        app,
        "snip-toast",
        WebviewUrl::App(format!("index.html#/snip/toast?id={capture_id}").into()),
    )
    .title("Windowsnip Preview")
    .inner_size(toast_w, toast_h)
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .shadow(false)
    .visible(false)
    .build()
    .map_err(|e| format!("Failed to create toast window: {e}"))?;

    let scale = win.scale_factor().unwrap_or(1.0);
    let phys_w = (toast_w * scale).round() as i32;
    let phys_h = (toast_h * scale).round() as i32;
    let margin = (18.0 * scale).round() as i32;
    let px = work.x + work.width as i32 - phys_w - margin;
    let py = work.y + work.height as i32 - phys_h - margin;

    let _ = win.set_position(PhysicalPosition::new(px, py));
    let _ = win.show();

    Ok(())
}

pub fn open_scroll_windows(app: &AppHandle, rect: Rect) -> Result<(), String> {
    close_window_if_exists(app, "snip-scroll-border");
    close_window_if_exists(app, "snip-scroll-hud");

    // 1. Click-through glowing border around the capture rect
    let border_pad = 3i32;
    let border = WebviewWindowBuilder::new(
        app,
        "snip-scroll-border",
        WebviewUrl::App("index.html#/snip/scroll-border".into()),
    )
    .title("Scroll Region")
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .shadow(false)
    .visible(false)
    .build()
    .map_err(|e| format!("Failed to create scroll border: {e}"))?;

    let _ = border.set_ignore_cursor_events(true);
    if let Ok(hwnd) = border.hwnd() {
        exclude_hwnd_from_capture(hwnd.0 as isize);
    }
    let _ = border.set_position(PhysicalPosition::new(
        rect.x - border_pad,
        rect.y - border_pad,
    ));
    let _ = border.set_size(PhysicalSize::new(
        rect.width + (border_pad as u32) * 2,
        rect.height + (border_pad as u32) * 2,
    ));
    let _ = border.show();

    // 2. Interactive floating HUD positioned outside the capture rect
    let hud_w = 460.0;
    let hud_h = 84.0;
    let hud = WebviewWindowBuilder::new(
        app,
        "snip-scroll-hud",
        WebviewUrl::App("index.html#/snip/scroll-hud".into()),
    )
    .title("Scroll Controls")
    .inner_size(hud_w, hud_h)
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .shadow(false)
    .visible(false)
    .build()
    .map_err(|e| format!("Failed to create scroll HUD: {e}"))?;

    let scale = hud.scale_factor().unwrap_or(1.0);
    let phys_w = (hud_w * scale).round() as i32;
    let phys_h = (hud_h * scale).round() as i32;
    let work = primary_work_area();

    let mut hx = rect.x + (rect.width as i32 - phys_w) / 2;
    hx = hx.clamp(work.x + 12, work.x + work.width as i32 - phys_w - 12);

    // Prefer below rect, else above rect, else bottom of work area
    let below_y = rect.y + rect.height as i32 + 12;
    let above_y = rect.y - phys_h - 12;
    let hy = if below_y + phys_h <= work.y + work.height as i32 {
        below_y
    } else if above_y >= work.y {
        above_y
    } else {
        work.y + work.height as i32 - phys_h - 16
    };

    if let Ok(hwnd) = hud.hwnd() {
        exclude_hwnd_from_capture(hwnd.0 as isize);
    }
    let _ = hud.set_position(PhysicalPosition::new(hx, hy));
    let _ = hud.show();

    Ok(())
}

pub fn open_editor(app: &AppHandle, capture_id: &str) -> Result<(), String> {
    close_window_if_exists(app, "snip-editor");
    close_window_if_exists(app, "snip-toast");

    let win = WebviewWindowBuilder::new(
        app,
        "snip-editor",
        WebviewUrl::App(format!("index.html#/snip/editor?id={capture_id}").into()),
    )
    .title("Windowsnip — Markup Editor")
    .inner_size(1160.0, 780.0)
    .min_inner_size(820.0, 560.0)
    .center()
    .resizable(true)
    .decorations(true)
    .build()
    .map_err(|e| format!("Failed to open editor: {e}"))?;

    let _ = win.set_focus();
    Ok(())
}

pub fn open_pin_window(app: &AppHandle, capture_id: &str, img_w: u32, img_h: u32) -> Result<(), String> {
    let label = format!("snip-pin-{}", &uuid::Uuid::new_v4().to_string()[..8]);
    let work = primary_work_area();
    let max_w = (work.width as f64 * 0.65).max(320.0);
    let max_h = (work.height as f64 * 0.72).max(240.0);

    let iw = img_w.max(1) as f64;
    let ih = img_h.max(1) as f64;

    let (w, h) = if ih > iw * 1.6 {
        // Tall scrolling screenshot: keep readable width & allow vertical scrolling with zero pillarbox
        let scale = (max_w / iw).min(1.0);
        let tw = (iw * scale).clamp(240.0, max_w);
        let th = (ih * scale).min(max_h);
        (tw, th)
    } else {
        // Standard screenshot: preserve exact aspect ratio with zero sidebars
        let scale = (max_w / iw).min(max_h / ih).min(1.0);
        let tw = (iw * scale).max(160.0);
        let th = (tw * ih / iw).min(max_h);
        (tw, th)
    };

    let win = WebviewWindowBuilder::new(
        app,
        &label,
        WebviewUrl::App(format!("index.html#/snip/pin?id={capture_id}").into()),
    )
    .title("Pinned Snip")
    .inner_size(w, h)
    .center()
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(true)
    .build()
    .map_err(|e| format!("Failed to open pin window: {e}"))?;

    let _ = win.set_focus();
    Ok(())
}

pub fn finalize_capture_pipeline(
    app: &AppHandle,
    img: RgbaImage,
    source_rect: Option<Rect>,
    is_scrolling: bool,
) -> Result<CaptureItem, String> {
    let settings = {
        let state = app.state::<SnipState>();
        let s = state.settings.lock().clone();
        s
    };

    if settings.auto_copy {
        let _ = copy_rgba_to_clipboard(&img);
    }

    let item = storage::save_capture(&img, source_rect, is_scrolling, &settings)?;

    // Notify hub if open
    let _ = app.emit_to("hub", "history-updated", &item);

    if settings.open_editor_immediately {
        let _ = open_editor(app, &item.id);
    } else {
        let _ = show_corner_toast(app, &item.id);
    }

    Ok(item)
}
