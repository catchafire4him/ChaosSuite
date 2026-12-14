pub mod clip;
pub mod core;
pub mod net;
pub mod snip;
pub mod voice;

use crate::clip::commands::ClipState;
use crate::clip::db::Db;
use crate::clip::paste_stack::PasteStack;
use crate::core::importer::{self, ImportResult, LegacySourceStatus};
use crate::core::settings::SuiteSettings;
use crate::core::shortcuts::{self, ShortcutConflict, ShortcutEntry};
use crate::snip::windows::SnipState;
use parking_lot::Mutex as ParkingMutex;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

pub struct SuiteState {
    pub settings: ParkingMutex<SuiteSettings>,
}

pub fn refresh_tray_mic(app: &AppHandle) {
    core::tray::refresh_tray_mic(app);
}

pub fn refresh_tray_state(app: &AppHandle, state: voice::engine::State) {
    core::tray::refresh_tray_state(app, state);
}

pub fn re_register_all_hotkeys(app: &AppHandle) {
    let _ = app.global_shortcut().unregister_all();
    let suite_settings = app.state::<SuiteState>().settings.lock().clone();

    if suite_settings.modules.clip {
        if let Some(clip_state) = app.try_state::<ClipState>() {
            if let Ok(clip_settings) = clip_state.db.get_settings() {
                clip::register_hotkeys(app, &clip_settings);
            }
        }
    }

    if suite_settings.modules.snip {
        if let Some(snip_state) = app.try_state::<SnipState>() {
            let snip_settings = snip_state.settings.lock().clone();
            snip::register_hotkeys(app, &snip_settings);
        }
    }
}

#[tauri::command]
fn suite_get_settings(state: State<'_, SuiteState>) -> SuiteSettings {
    state.settings.lock().clone()
}

#[tauri::command]
fn suite_save_settings(
    app: AppHandle,
    state: State<'_, SuiteState>,
    settings: SuiteSettings,
) -> Result<SuiteSettings, String> {
    settings.save()?;
    *state.settings.lock() = settings.clone();

    // Sync Windows autostart
    let autostart = app.autolaunch();
    if settings.launch_at_startup {
        let _ = autostart.enable();
    } else {
        let _ = autostart.disable();
    }

    // Apply module enable/disable states
    clip::set_module_enabled(&app, settings.modules.clip);
    snip::set_module_enabled(&app, settings.modules.snip);
    voice::set_module_enabled(&app, settings.modules.voice);

    // Re-register global shortcuts for enabled modules
    re_register_all_hotkeys(&app);

    // Broadcast theme change to all open windows
    let _ = app.emit("suite-theme-changed", &settings.theme);

    Ok(settings)
}

#[tauri::command]
fn suite_detect_legacy_sources() -> Vec<LegacySourceStatus> {
    importer::detect_legacy_sources()
}

#[tauri::command]
fn suite_import_legacy_data(
    app: AppHandle,
    clip_state: State<'_, ClipState>,
    snip_state: State<'_, SnipState>,
    voice_state: State<'_, Arc<voice::engine::VoiceState>>,
    import_clip: bool,
    import_snip: bool,
    import_voice: bool,
) -> Result<ImportResult, String> {
    let result = importer::import_legacy_data(
        &clip_state.db,
        &voice_state.store,
        import_clip,
        import_snip,
        import_voice,
    )?;

    if result.snip_imported {
        let fresh_snip = snip::storage::load_settings();
        *snip_state.settings.lock() = fresh_snip;
    }

    if result.voice_imported {
        let (fresh_voice, warning) = voice::settings::Settings::load_checked(&voice_state.store);
        core::logging::set_debug(fresh_voice.debug_logging);
        voice::sound::set_enabled(fresh_voice.sounds_enabled);
        voice::sound::set_volume(fresh_voice.sound_volume);
        voice::hotkey::set_binding(&fresh_voice.hotkey);
        voice::hotkey::set_notes_binding(&fresh_voice.notes_hotkey);
        voice::hotkey::set_call_binding(&fresh_voice.call_hotkey);
        if let Ok(mut s) = voice_state.settings.lock() {
            *s = fresh_voice.clone();
        }
        if let Ok(mut w) = voice_state.startup_warning.lock() {
            *w = warning;
        }
        let _ = app.emit("settings://changed", &fresh_voice);
    }

    if result.clip_imported || result.snip_imported {
        re_register_all_hotkeys(&app);
    }

    Ok(result)
}

#[tauri::command]
fn suite_get_shortcut_conflicts(
    app: AppHandle,
    suite_state: State<'_, SuiteState>,
) -> Vec<ShortcutConflict> {
    let suite = suite_state.settings.lock().clone();
    let mut entries = Vec::new();

    if let Some(clip_state) = app.try_state::<ClipState>() {
        if let Ok(cs) = clip_state.db.get_settings() {
            entries.push(ShortcutEntry {
                module: "Clipboard".into(),
                action: "Open Palette".into(),
                binding: cs.hotkey,
                enabled: suite.modules.clip,
            });
            entries.push(ShortcutEntry {
                module: "Clipboard".into(),
                action: "Paste Next from Stack".into(),
                binding: cs.paste_stack_hotkey,
                enabled: suite.modules.clip,
            });
        }
    }

    if let Some(snip_state) = app.try_state::<SnipState>() {
        let ss = snip_state.settings.lock().clone();
        entries.push(ShortcutEntry {
            module: "Screenshots".into(),
            action: "Region Capture".into(),
            binding: ss.hotkey_region,
            enabled: suite.modules.snip,
        });
        entries.push(ShortcutEntry {
            module: "Screenshots".into(),
            action: "Scrolling Capture".into(),
            binding: ss.hotkey_scroll,
            enabled: suite.modules.snip,
        });
        entries.push(ShortcutEntry {
            module: "Screenshots".into(),
            action: "Full Screen Capture".into(),
            binding: ss.hotkey_fullscreen,
            enabled: suite.modules.snip,
        });
    }

    if let Some(voice_state) = app.try_state::<Arc<voice::engine::VoiceState>>() {
        if let Ok(vs) = voice_state.settings.lock() {
            entries.push(ShortcutEntry {
                module: "Voice".into(),
                action: "Dictation (Hold)".into(),
                binding: vs.hotkey.clone(),
                enabled: suite.modules.voice,
            });
            entries.push(ShortcutEntry {
                module: "Voice".into(),
                action: "Voice Notes".into(),
                binding: vs.notes_hotkey.clone(),
                enabled: suite.modules.voice,
            });
            entries.push(ShortcutEntry {
                module: "Voice".into(),
                action: "Phone Call Notes".into(),
                binding: vs.call_hotkey.clone(),
                enabled: suite.modules.voice,
            });
        }
    }

    shortcuts::find_conflicts(&entries)
}

#[tauri::command]
fn suite_get_recent_log() -> String {
    core::logging::read_recent_log(200)
}

#[tauri::command]
fn suite_get_data_dir() -> String {
    core::paths::root_dir().to_string_lossy().to_string()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let Some(_instance_guard) = core::single_instance::acquire() else {
        return;
    };

    core::logging::start_session();

    let suite_settings = SuiteSettings::load();
    let clip_db = Arc::new(Db::init().expect("Failed to initialize Chaos Suite clipboard DB"));
    let paste_stack = Arc::new(Mutex::new(PasteStack::default()));

    let clip_state = ClipState {
        db: Arc::clone(&clip_db),
        paste_stack: Arc::clone(&paste_stack),
        window_pinned: AtomicBool::new(false),
    };

    let snip_settings = snip::storage::load_settings();
    let snip_state = SnipState {
        settings: ParkingMutex::new(snip_settings),
        overlay_cache: ParkingMutex::new(None),
        scroll_session: Arc::new(ParkingMutex::new(None)),
        quitting: AtomicBool::new(false),
    };

    let suite_state = SuiteState {
        settings: ParkingMutex::new(suite_settings.clone()),
    };

    // Initialize Voice (GeminiFlow) store & state
    let voice_store = Arc::new(
        voice::store::Store::open().expect("Failed to initialize Chaos Suite voice DB"),
    );
    let (voice_settings, voice_warning) = voice::settings::Settings::load_checked(&voice_store);
    core::logging::set_debug(voice_settings.debug_logging);
    voice::sound::set_enabled(voice_settings.sounds_enabled);
    voice::sound::set_volume(voice_settings.sound_volume);

    // One-time seed of owner vocabulary (matches original GeminiFlow startup)
    if voice_store.get_setting("owner_vocab_seeded_v1").is_none() {
        let seeded = if voice_store.vocabulary().is_empty() {
            voice_store.set_vocabulary(&voice::gemini::starter_vocabulary())
        } else {
            voice_store.merge_vocabulary(voice::gemini::OWNER_VOCABULARY)
        };
        if seeded.is_ok() {
            let _ = voice_store.set_setting("owner_vocab_seeded_v1", "1");
        }
    }

    // Prune aged-out dictation audio and old dictations
    let pruned_audio = voice_store.prune_dictation_audio(voice_settings.dictation_audio_days);
    if pruned_audio > 0 {
        crate::logln!("[voice/store] pruned {pruned_audio} expired dictation recordings");
    }
    if let Ok(pruned) = voice_store.prune(voice_settings.retention_days) {
        if pruned > 0 {
            crate::logln!("[voice/store] pruned {pruned} dictations past retention window");
        }
    }
    voice::hotkey::set_binding(&voice_settings.hotkey);
    voice::hotkey::set_notes_binding(&voice_settings.notes_hotkey);
    voice::hotkey::set_call_binding(&voice_settings.call_hotkey);
    voice::VOICE_ENABLED.store(suite_settings.modules.voice, std::sync::atomic::Ordering::SeqCst);
    let voice_state = Arc::new(voice::engine::VoiceState::new(
        Arc::clone(&voice_store),
        voice_settings.clone(),
        voice_warning,
    ));

    let net_db = Arc::new(net::db::NetDb::init().expect("Failed to initialize Chaos Suite network DB"));
    let net_state = net::NetState {
        db: Arc::clone(&net_db),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(suite_state)
        .manage(clip_state)
        .manage(snip_state)
        .manage(net_state)
        .manage(Arc::clone(&voice_state))
        .invoke_handler(tauri::generate_handler![
            // Suite core commands
            suite_get_settings,
            suite_save_settings,
            suite_detect_legacy_sources,
            suite_import_legacy_data,
            suite_get_shortcut_conflicts,
            suite_get_recent_log,
            suite_get_data_dir,
            // Clipboard module commands
            clip::commands::clip_list_clips,
            clip::commands::clip_get_clip,
            clip::commands::clip_paste_clip,
            clip::commands::clip_copy_only,
            clip::commands::clip_delete_clip,
            clip::commands::clip_toggle_pin,
            clip::commands::clip_clear_history,
            clip::commands::clip_list_collections,
            clip::commands::clip_create_collection,
            clip::commands::clip_rename_collection,
            clip::commands::clip_delete_collection,
            clip::commands::clip_assign_collection,
            clip::commands::clip_get_source_apps,
            clip::commands::clip_run_ocr_on_clip,
            clip::commands::clip_sync_get_status,
            clip::commands::clip_sync_set_enabled,
            clip::commands::clip_get_image_bytes,
            clip::commands::clip_save_image_as,
            clip::commands::clip_get_paste_stack,
            clip::commands::clip_set_paste_stack_enabled,
            clip::commands::clip_set_paste_stack_mode,
            clip::commands::clip_push_to_paste_stack,
            clip::commands::clip_remove_from_paste_stack,
            clip::commands::clip_clear_paste_stack,
            clip::commands::clip_paste_next_from_stack,
            clip::commands::clip_get_settings,
            clip::commands::clip_update_settings,
            clip::commands::clip_set_capture_paused,
            clip::commands::clip_get_capture_paused,
            clip::commands::clip_set_window_pinned,
            clip::commands::clip_hide_window,
            // Screenshots module commands
            snip::commands::snip_start_capture,
            snip::commands::snip_get_overlay_session,
            snip::commands::snip_get_overlay_image_bytes,
            snip::commands::snip_complete_region_capture,
            snip::commands::snip_complete_fullscreen_capture,
            snip::commands::snip_cancel_overlay,
            snip::commands::snip_get_capture_meta,
            snip::commands::snip_get_capture_image_bytes,
            snip::commands::snip_get_capture_thumb_bytes,
            snip::commands::snip_copy_capture_to_clipboard,
            snip::commands::snip_copy_png_bytes_to_clipboard,
            snip::commands::snip_save_png_bytes_to_path,
            snip::commands::snip_save_capture_to_path,
            snip::commands::snip_run_ocr,
            snip::commands::snip_copy_text,
            snip::commands::snip_open_editor,
            snip::commands::snip_open_editor_for_file,
            snip::commands::snip_open_pin,
            snip::commands::snip_start_scroll_from_capture,
            snip::commands::snip_scroll_step_once,
            snip::commands::snip_scroll_set_mode,
            snip::commands::snip_scroll_finish,
            snip::commands::snip_scroll_cancel,
            snip::commands::snip_list_history,
            snip::commands::snip_delete_history_item,
            snip::commands::snip_open_in_explorer,
            snip::commands::snip_get_settings,
            snip::commands::snip_update_settings,
            // Voice (GeminiFlow) module commands
            voice::commands::voice_get_state,
            voice::commands::voice_get_settings,
            voice::commands::voice_get_startup_warning,
            voice::commands::voice_dismiss_startup_warning,
            voice::commands::voice_save_settings,
            voice::commands::voice_list_input_devices,
            voice::commands::voice_get_vocabulary,
            voice::commands::voice_save_vocabulary,
            voice::commands::voice_list_dictations,
            voice::commands::voice_delete_dictation,
            voice::commands::voice_list_notes,
            voice::commands::voice_get_note,
            voice::commands::voice_set_action_done,
            voice::commands::voice_list_open_action_items,
            voice::commands::voice_retry_note_summary,
            voice::commands::voice_delete_note,
            voice::commands::voice_send_to_vscode,
            voice::commands::voice_ui_hotkey,
            voice::commands::voice_data_stats,
            voice::commands::voice_recover_recordings,
            voice::commands::voice_orphaned_audio,
            voice::commands::voice_delete_orphaned_audio,
            voice::commands::voice_note_audio,
            voice::commands::voice_read_log,
            voice::commands::voice_mic_level,
            voice::commands::voice_set_mic_level,
            voice::commands::voice_set_mic_muted,
            voice::commands::voice_test_sound,
            voice::commands::voice_touch_press,
            voice::commands::voice_touch_release,
            voice::commands::voice_touch_cancel,
            voice::commands::voice_touch_move,
            voice::commands::voice_touch_dragging,
            voice::commands::voice_touch_settle,
            voice::commands::voice_touch_dismiss,
            voice::commands::voice_open_data_folder,
            voice::commands::voice_clear_dictations,
            voice::commands::voice_delete_all_notes,
            voice::commands::voice_has_api_key,
            voice::commands::voice_set_api_key,
            voice::commands::voice_clear_api_key,
            voice::commands::voice_get_pairing_payload,
            // Network module commands
            net::commands::net_get_snapshot,
            net::commands::net_run_speed_test,
            net::commands::net_list_speed_tests,
            net::commands::net_scan_devices,
            net::commands::net_list_devices,
            net::commands::net_set_device_nickname,
            net::commands::net_list_active_apps,
            net::commands::net_get_plan,
            net::commands::net_set_plan,
            net::commands::net_flush_dns,
            net::commands::net_copy_support_summary,
        ])
        .setup(move |app| {
            let app_handle = app.handle().clone();

            // Allow asset protocol access to ChaosSuite data dir
            let _ = app
                .asset_protocol_scope()
                .allow_directory(core::paths::root_dir(), true);

            // Start clipboard monitor (paused if module is disabled)
            clip::clipboard::monitor::set_capture_paused(!suite_settings.modules.clip);
            clip::clipboard::monitor::start_clipboard_monitor(
                app_handle.clone(),
                Arc::clone(&clip_db),
                Arc::clone(&paste_stack),
            );
            clip::sync::start_sync_server(app_handle.clone(), Arc::clone(&clip_db));

            // Register hotkeys for all enabled modules
            re_register_all_hotkeys(&app_handle);

            // Explicitly apply the latest embedded icon to the Hub window so the Windows
            // taskbar always shows the updated Chaos Suite logo (bypassing stale icon caches).
            if let (Some(hub), Some(icon)) = (
                app.get_webview_window("hub"),
                app.default_window_icon(),
            ) {
                let _ = hub.set_icon(icon.clone());
            }

            // Build unified system tray
            if let Err(e) = core::tray::build_tray(&app_handle) {
                crate::logln!("[tray] failed to build tray icon: {e}");
            }

            // Start Voice (GeminiFlow) overlay, touch button, hotkey hook & engine (gated by VOICE_ENABLED)
            voice::overlay::setup(&app_handle);
            let touch_saved = if voice_settings.touch_placed {
                Some((voice_settings.touch_x, voice_settings.touch_y))
            } else {
                None
            };
            voice::touch::setup(
                &app_handle,
                suite_settings.modules.voice && voice_settings.touch_button,
                voice_settings.touch_size,
                touch_saved,
            );

            let (raw_tx, raw_rx) = std::sync::mpsc::channel::<voice::hotkey::Event>();
            let (gated_tx, gated_rx) = std::sync::mpsc::channel::<voice::hotkey::Event>();
            voice::engine::spawn(app_handle.clone(), Arc::clone(&voice_state), gated_rx);

            std::thread::spawn(move || {
                for ev in raw_rx {
                    if voice::is_enabled() {
                        let _ = gated_tx.send(ev);
                    }
                }
            });

            let hook_app = app_handle.clone();
            let hook_state = Arc::clone(&voice_state);
            std::thread::spawn(move || {
                match voice::hotkey::install_and_pump(raw_tx) {
                    Err(e) => {
                        crate::logln!("[voice/hotkey] FAILED to install: {e:#}");
                        voice::engine::mark_hook_dead(
                            &hook_app,
                            &hook_state,
                            format!("Global keyboard hook failed to install ({e})"),
                        );
                    }
                    Ok(()) => {
                        voice::engine::mark_hook_dead(
                            &hook_app,
                            &hook_state,
                            "Global keyboard hook stopped",
                        );
                    }
                }
            });

            if suite_settings.modules.voice && voice_settings.control_enabled {
                let _ = voice::control::start(
                    Arc::clone(&voice_state),
                    voice_settings.control_port as u16,
                );
            }

            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                let label = window.label();
                if label == "hub" || label == "clip-palette" {
                    let quitting = window
                        .app_handle()
                        .try_state::<SnipState>()
                        .map(|s| s.quitting.load(std::sync::atomic::Ordering::SeqCst))
                        .unwrap_or(false);
                    if !quitting {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
            WindowEvent::Focused(false) => {
                if window.label() == "clip-palette" {
                    let pinned = window
                        .app_handle()
                        .try_state::<ClipState>()
                        .map(|s| s.window_pinned.load(std::sync::atomic::Ordering::SeqCst))
                        .unwrap_or(false);
                    if !pinned {
                        let _ = window.hide();
                    }
                }
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running Chaos Suite");
}
