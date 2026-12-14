use crate::clip::clipboard::monitor;
use crate::clip::commands::ClipState;
use crate::voice::{engine, hotkey, inject, mic};
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

pub struct TrayHandles {
    mute_mic: MenuItem<tauri::Wry>,
    toggle_note: MenuItem<tauri::Wry>,
    toggle_call: MenuItem<tauri::Wry>,
}

pub fn show_hub(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("hub") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

pub fn build_tray(app: &AppHandle) -> Result<(), String> {
    let device = app
        .try_state::<Arc<engine::VoiceState>>()
        .and_then(|s| s.settings.lock().ok().and_then(|cfg| cfg.input_device.clone()));
    let initial_muted = mic::is_muted(device.as_deref()).unwrap_or(false);

    let open_hub = MenuItem::with_id(app, "open_hub", "Open Chaos Suite", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let sep1 = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;

    // Clipboard
    let open_clip =
        MenuItem::with_id(app, "open_clip", "Clipboard Palette", true, None::<&str>)
            .map_err(|e| e.to_string())?;
    let clip_pause = MenuItem::with_id(
        app,
        "clip_pause",
        "Pause / Resume Clipboard Capture",
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let clip_stack =
        MenuItem::with_id(app, "clip_stack", "Toggle Paste Stack", true, None::<&str>)
            .map_err(|e| e.to_string())?;
    let sep2 = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;

    // Screenshots
    let snip_region =
        MenuItem::with_id(app, "snip_region", "Capture Region", true, None::<&str>)
            .map_err(|e| e.to_string())?;
    let snip_scroll =
        MenuItem::with_id(app, "snip_scroll", "Scrolling Capture", true, None::<&str>)
            .map_err(|e| e.to_string())?;
    let snip_full = MenuItem::with_id(
        app,
        "snip_fullscreen",
        "Capture Full Screen",
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let sep3 = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;

    // Voice
    let copy_last = MenuItem::with_id(app, "voice_copy_last", "Copy last dictation", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let mute_mic = MenuItem::with_id(
        app,
        "voice_mute_mic",
        if initial_muted { "Unmute mic" } else { "Mute mic" },
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let toggle_note = MenuItem::with_id(app, "voice_toggle_note", "Start Note", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let toggle_call = MenuItem::with_id(app, "voice_toggle_call", "Start Call", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let sep4 = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;

    let quit = MenuItem::with_id(app, "quit", "Quit Chaos Suite", true, None::<&str>)
        .map_err(|e| e.to_string())?;

    let menu = Menu::with_items(
        app,
        &[
            &open_hub,
            &sep1,
            &open_clip,
            &clip_pause,
            &clip_stack,
            &sep2,
            &snip_region,
            &snip_scroll,
            &snip_full,
            &sep3,
            &copy_last,
            &mute_mic,
            &toggle_note,
            &toggle_call,
            &sep4,
            &quit,
        ],
    )
    .map_err(|e| e.to_string())?;

    app.manage(TrayHandles {
        mute_mic,
        toggle_note,
        toggle_call,
    });

    let mut builder = TrayIconBuilder::with_id("chaos-suite-tray")
        .menu(&menu)
        .tooltip("Chaos Suite")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open_hub" => show_hub(app),
            "open_clip" => crate::clip::toggle_palette(app),
            "clip_pause" => {
                let next = !monitor::is_capture_paused();
                monitor::set_capture_paused(next);
                let _ = app.emit("capture-paused-changed", next);
            }
            "clip_stack" => {
                if let Some(state) = app.try_state::<ClipState>() {
                    if let Ok(mut stack) = state.paste_stack.lock() {
                        stack.enabled = !stack.enabled;
                        let snap = stack.snapshot();
                        let _ = app.emit("paste-stack-updated", &snap);
                    }
                }
            }
            "snip_region" => {
                let handle = app.clone();
                std::thread::spawn(move || {
                    let _ = crate::snip::windows::open_capture_overlay(&handle, "region");
                });
            }
            "snip_scroll" => {
                let handle = app.clone();
                std::thread::spawn(move || {
                    let _ = crate::snip::windows::open_capture_overlay(&handle, "scroll");
                });
            }
            "snip_fullscreen" => {
                let handle = app.clone();
                std::thread::spawn(move || {
                    if let Ok((rect, img)) = crate::snip::capture::capture_virtual_desktop() {
                        let _ = crate::snip::windows::finalize_capture_pipeline(
                            &handle,
                            img,
                            Some(rect),
                            false,
                        );
                    }
                });
            }
            "voice_copy_last" => copy_last_dictation(app),
            "voice_mute_mic" => toggle_mic_mute(app),
            "voice_toggle_note" => hotkey::request_notes_toggle(),
            "voice_toggle_call" => hotkey::request_call_toggle(),
            "quit" => {
                crate::snip::mark_quitting(app);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_hub(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn refresh_tray_state(app: &AppHandle, state: engine::State) {
    let Some(handles) = app.try_state::<TrayHandles>() else {
        return;
    };
    let note_label = if state == engine::State::NoteRecording {
        "Stop Note"
    } else {
        "Start Note"
    };
    let call_label = if state == engine::State::CallRecording {
        "Stop Call"
    } else {
        "Start Call"
    };
    let _ = handles.toggle_note.set_text(note_label);
    let _ = handles.toggle_call.set_text(call_label);
}

pub fn refresh_tray_mic(app: &AppHandle) {
    let Some(handles) = app.try_state::<TrayHandles>() else {
        return;
    };
    let device = app
        .try_state::<Arc<engine::VoiceState>>()
        .and_then(|s| s.settings.lock().ok().and_then(|cfg| cfg.input_device.clone()));
    if let Ok(muted) = mic::is_muted(device.as_deref()) {
        let _ = handles
            .mute_mic
            .set_text(if muted { "Unmute mic" } else { "Mute mic" });
    }
}

fn copy_last_dictation(app: &AppHandle) {
    let Some(state) = app.try_state::<Arc<engine::VoiceState>>() else {
        return;
    };
    let latest = state.store.list_dictations(1);
    let Some(dictation) = latest.first() else {
        engine::set_notice(app, &state, "No dictations to copy");
        return;
    };
    match inject::copy_to_clipboard(&dictation.text) {
        Ok(()) => engine::set_notice(app, &state, "Copied last dictation"),
        Err(e) => {
            crate::logln!("[tray] copy last dictation failed: {e}");
            engine::set_notice(app, &state, format!("Could not copy: {e}"));
        }
    }
}

fn toggle_mic_mute(app: &AppHandle) {
    let Some(state) = app.try_state::<Arc<engine::VoiceState>>() else {
        return;
    };
    let device = state
        .settings
        .lock()
        .ok()
        .and_then(|s| s.input_device.clone());
    let next_muted = !mic::is_muted(device.as_deref()).unwrap_or(false);
    match mic::set_muted(device.as_deref(), next_muted) {
        Ok(()) => {
            refresh_tray_mic(app);
            engine::set_notice(
                app,
                &state,
                if next_muted {
                    "Microphone muted"
                } else {
                    "Microphone unmuted"
                },
            );
        }
        Err(e) => {
            crate::logln!("[tray] mute mic failed: {e}");
            engine::set_notice(app, &state, format!("Could not change mic mute: {e}"));
        }
    }
}
