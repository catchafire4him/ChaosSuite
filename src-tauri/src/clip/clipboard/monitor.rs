use crate::clip::clipboard::classifier::classify_text;
use crate::clip::db::{Db, NewClip};
use crate::core::ocr;
use crate::clip::paste_stack::PasteStack;
use chrono::Utc;
use image::ImageFormat;
use once_cell::sync::OnceCell;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

pub static CAPTURE_PAUSED: AtomicBool = AtomicBool::new(false);
pub static SUPPRESS_UNTIL_MS: AtomicI64 = AtomicI64::new(0);

struct MonitorContext {
    app: AppHandle,
    db: Arc<Db>,
    paste_stack: Arc<Mutex<PasteStack>>,
}

static MONITOR_CTX: OnceCell<MonitorContext> = OnceCell::new();

pub fn suppress_capture_for_ms(ms: i64) {
    let until = Utc::now().timestamp_millis() + ms;
    SUPPRESS_UNTIL_MS.store(until, Ordering::SeqCst);
}

pub fn set_capture_paused(paused: bool) {
    CAPTURE_PAUSED.store(paused, Ordering::SeqCst);
}

pub fn is_capture_paused() -> bool {
    CAPTURE_PAUSED.load(Ordering::SeqCst)
}

#[cfg(windows)]
pub fn start_clipboard_monitor(
    app: AppHandle,
    db: Arc<Db>,
    paste_stack: Arc<Mutex<PasteStack>>,
) {
    let _ = MONITOR_CTX.set(MonitorContext {
        app,
        db,
        paste_stack,
    });

    thread::spawn(|| {
        use windows::core::w;
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::System::DataExchange::AddClipboardFormatListener;
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
            TranslateMessage, HWND_MESSAGE, MSG, WINDOW_EX_STYLE, WINDOW_STYLE,
            WM_CLIPBOARDUPDATE, WNDCLASSW,
        };

        unsafe extern "system" fn wnd_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            if msg == WM_CLIPBOARDUPDATE {
                handle_clipboard_update();
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        unsafe {
            let hinstance = match GetModuleHandleW(None) {
                Ok(h) => h,
                Err(_) => return,
            };
            let class_name = w!("WinclipClipboardListener");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            RegisterClassW(&wc);

            let hwnd = match CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class_name,
                w!("WinclipListener"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                hinstance,
                None,
            ) {
                Ok(h) => h,
                Err(_) => return,
            };

            let _ = AddClipboardFormatListener(hwnd);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    });
}

#[cfg(not(windows))]
pub fn start_clipboard_monitor(
    _app: AppHandle,
    _db: Arc<Db>,
    _paste_stack: Arc<Mutex<PasteStack>>,
) {
}

#[cfg(windows)]
fn handle_clipboard_update() {
    if is_capture_paused() {
        return;
    }
    let now = Utc::now().timestamp_millis();
    if now < SUPPRESS_UNTIL_MS.load(Ordering::SeqCst) {
        return;
    }

    let Some(ctx) = MONITOR_CTX.get() else {
        return;
    };

    let settings = ctx.db.get_settings().unwrap_or_default();
    let (source_app, source_app_path, exe_name) = get_foreground_app_info();

    // Check ignored apps blacklist
    if let Some(ref exe) = exe_name {
        let exe_lower = exe.to_ascii_lowercase();
        if settings
            .ignored_apps
            .iter()
            .any(|ignored| ignored.to_ascii_lowercase() == exe_lower)
        {
            return;
        }
    }

    // Open clipboard with retry-on-busy
    let captured = match read_clipboard_payload(&ctx.db, source_app, source_app_path) {
        Ok(Some(clip)) => clip,
        _ => return,
    };

    let (saved_clip, is_new) = match ctx.db.upsert_clip(captured, settings.max_history) {
        Ok(res) => res,
        Err(_) => return,
    };

    let _ = ctx.app.emit("clip-added", &saved_clip);
    crate::clip::sync::broadcast_clip(&saved_clip);

    // Enqueue into Paste Stack if enabled
    if let Ok(mut stack) = ctx.paste_stack.lock() {
        if stack.enabled {
            stack.push(saved_clip.id);
            let snapshot = stack.snapshot();
            drop(stack);
            let _ = ctx.app.emit("paste-stack-updated", &snapshot);
        }
    }

    // Trigger background OCR for new image clips
    if is_new && saved_clip.clip_type == "image" && settings.ocr_enabled {
        if let Some(ref img_path) = saved_clip.image_path {
            let db_clone = Arc::clone(&ctx.db);
            let app_clone = ctx.app.clone();
            let clip_id = saved_clip.id;
            let path_buf = std::path::PathBuf::from(img_path);
            thread::spawn(move || {
                if let Ok(text) = ocr::extract_text_from_image(&path_buf) {
                    if !text.trim().is_empty() {
                        if let Ok(Some(updated)) = db_clone.update_ocr_text(clip_id, text) {
                            let _ = app_clone.emit("clip-updated", &updated);
                        }
                    }
                }
            });
        }
    }
}

#[cfg(windows)]
fn open_clipboard_with_retry() -> bool {
    use windows::Win32::System::DataExchange::OpenClipboard;
    for _ in 0..5 {
        if unsafe { OpenClipboard(None) }.is_ok() {
            return true;
        }
        thread::sleep(Duration::from_millis(25));
    }
    false
}

#[cfg(windows)]
fn should_exclude_clipboard() -> bool {
    use windows::core::w;
    use windows::Win32::System::DataExchange::{
        GetClipboardData, IsClipboardFormatAvailable, RegisterClipboardFormatW,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};

    unsafe {
        let exclude_fmt = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        if exclude_fmt != 0 && IsClipboardFormatAvailable(exclude_fmt).is_ok() {
            return true;
        }

        let ignore_fmt = RegisterClipboardFormatW(w!("Clipboard Viewer Ignore"));
        if ignore_fmt != 0 && IsClipboardFormatAvailable(ignore_fmt).is_ok() {
            return true;
        }

        let history_fmt = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if history_fmt != 0 && IsClipboardFormatAvailable(history_fmt).is_ok() {
            if let Ok(handle) = GetClipboardData(history_fmt) {
                let hmem = windows::Win32::Foundation::HGLOBAL(handle.0);
                let ptr = GlobalLock(hmem);
                if !ptr.is_null() {
                    let val = *(ptr as *const u32);
                    let _ = GlobalUnlock(hmem);
                    if val == 0 {
                        return true;
                    }
                }
            }
        }
    }
    false
}

#[cfg(windows)]
fn read_clipboard_payload(
    db: &Db,
    source_app: Option<String>,
    source_app_path: Option<String>,
) -> Result<Option<NewClip>, String> {
    use windows::core::w;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, IsClipboardFormatAvailable, RegisterClipboardFormatW,
    };
    use windows::Win32::System::Ole::{CF_DIB, CF_DIBV5, CF_HDROP, CF_UNICODETEXT};

    if !open_clipboard_with_retry() {
        return Ok(None);
    }

    struct ClipboardGuard;
    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }
    let _guard = ClipboardGuard;

    if should_exclude_clipboard() {
        return Ok(None);
    }

    unsafe {
        // 1. Files (CF_HDROP)
        if IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_ok() {
            if let Some(files) = read_hdrop_files() {
                if !files.is_empty() {
                    let json = serde_json::to_string(&files).unwrap_or_default();
                    let summary = files
                        .iter()
                        .filter_map(|f| Path::new(f).file_name().and_then(|n| n.to_str()))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let hash = sha256_hex(format!("files:{}", json).as_bytes());
                    return Ok(Some(NewClip {
                        clip_type: "files".to_string(),
                        content_text: Some(summary),
                        content_html: None,
                        image_path: None,
                        thumb_path: None,
                        image_width: None,
                        image_height: None,
                        image_size_bytes: None,
                        file_paths_json: Some(json),
                        content_hash: hash,
                        source_app,
                        source_app_path,
                    }));
                }
            }
        }

        // 2. Image (PNG format first, then CF_DIB / CF_DIBV5)
        let png_fmt = RegisterClipboardFormatW(w!("PNG"));
        let has_png = png_fmt != 0 && IsClipboardFormatAvailable(png_fmt).is_ok();
        let has_dib = IsClipboardFormatAvailable(CF_DIB.0 as u32).is_ok();
        let has_dibv5 = IsClipboardFormatAvailable(CF_DIBV5.0 as u32).is_ok();

        if has_png || has_dib || has_dibv5 {
            let decoded_img = if has_png {
                read_raw_format_bytes(png_fmt)
                    .and_then(|bytes| image::load_from_memory_with_format(&bytes, ImageFormat::Png).ok())
            } else {
                None
            }
            .or_else(|| {
                let fmt = if has_dib { CF_DIB.0 as u32 } else { CF_DIBV5.0 as u32 };
                read_raw_format_bytes(fmt).and_then(|dib| decode_dib_to_image(&dib))
            });

            if let Some(img) = decoded_img {
                let width = img.width() as i64;
                let height = img.height() as i64;
                let mut png_bytes = Vec::new();
                if img
                    .write_to(&mut std::io::Cursor::new(&mut png_bytes), ImageFormat::Png)
                    .is_ok()
                {
                    let hash = sha256_hex(&png_bytes);
                    let img_path = db.images_dir.join(format!("{}.png", hash));
                    let thumb_path = db.thumbs_dir.join(format!("{}.png", hash));

                    if !img_path.exists() {
                        let _ = fs::write(&img_path, &png_bytes);
                    }
                    if !thumb_path.exists() {
                        let thumb = img.thumbnail(360, 360);
                        let _ = thumb.save_with_format(&thumb_path, ImageFormat::Png);
                    }

                    return Ok(Some(NewClip {
                        clip_type: "image".to_string(),
                        content_text: Some(format!("Image {}×{}", width, height)),
                        content_html: None,
                        image_path: Some(img_path.to_string_lossy().to_string()),
                        thumb_path: Some(thumb_path.to_string_lossy().to_string()),
                        image_width: Some(width),
                        image_height: Some(height),
                        image_size_bytes: Some(png_bytes.len() as i64),
                        file_paths_json: None,
                        content_hash: hash,
                        source_app,
                        source_app_path,
                    }));
                }
            }
        }

        // 3. HTML + Text or Plain Text
        let html_fmt = RegisterClipboardFormatW(w!("HTML Format"));
        let html_content = if html_fmt != 0 && IsClipboardFormatAvailable(html_fmt).is_ok() {
            read_raw_format_bytes(html_fmt)
                .map(|b| String::from_utf8_lossy(&b).trim_end_matches('\0').to_string())
        } else {
            None
        };

        let text_content = if IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32).is_ok() {
            read_unicode_text()
        } else {
            None
        };

        if let Some(text) = text_content {
            if text.is_empty() && html_content.is_none() {
                return Ok(None);
            }
            let (clip_type, hash_input) = if let Some(ref html) = html_content {
                let classified = classify_text(&text);
                if classified == "text" {
                    ("html", format!("html:{}:{}", text, html))
                } else {
                    (classified, format!("{}:{}", classified, text))
                }
            } else {
                let classified = classify_text(&text);
                (classified, format!("{}:{}", classified, text))
            };

            let hash = sha256_hex(hash_input.as_bytes());
            return Ok(Some(NewClip {
                clip_type: clip_type.to_string(),
                content_text: Some(text),
                content_html: html_content,
                image_path: None,
                thumb_path: None,
                image_width: None,
                image_height: None,
                image_size_bytes: None,
                file_paths_json: None,
                content_hash: hash,
                source_app,
                source_app_path,
            }));
        }
    }

    Ok(None)
}

#[cfg(windows)]
unsafe fn read_raw_format_bytes(format: u32) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::GetClipboardData;
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

    let handle = GetClipboardData(format).ok()?;
    let hmem = HGLOBAL(handle.0);
    let size = GlobalSize(hmem);
    if size == 0 {
        return None;
    }
    let ptr = GlobalLock(hmem);
    if ptr.is_null() {
        return None;
    }
    let slice = std::slice::from_raw_parts(ptr as *const u8, size);
    let out = slice.to_vec();
    let _ = GlobalUnlock(hmem);
    Some(out)
}

#[cfg(windows)]
unsafe fn read_unicode_text() -> Option<String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::GetClipboardData;
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows::Win32::System::Ole::CF_UNICODETEXT;

    let handle = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
    let hmem = HGLOBAL(handle.0);
    let size = GlobalSize(hmem);
    if size < 2 {
        return None;
    }
    let ptr = GlobalLock(hmem);
    if ptr.is_null() {
        return None;
    }
    let len_u16 = size / 2;
    let slice = std::slice::from_raw_parts(ptr as *const u16, len_u16);
    let nul_pos = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    let s = String::from_utf16_lossy(&slice[..nul_pos]);
    let _ = GlobalUnlock(hmem);
    Some(s)
}

#[cfg(windows)]
unsafe fn read_hdrop_files() -> Option<Vec<String>> {
    use windows::Win32::System::DataExchange::GetClipboardData;
    use windows::Win32::System::Ole::CF_HDROP;
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

    let handle = GetClipboardData(CF_HDROP.0 as u32).ok()?;
    let hdrop = HDROP(handle.0);
    let count = DragQueryFileW(hdrop, 0xFFFFFFFF, None);
    let mut files = Vec::with_capacity(count as usize);
    for i in 0..count {
        let len = DragQueryFileW(hdrop, i, None);
        if len == 0 {
            continue;
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        DragQueryFileW(hdrop, i, Some(&mut buf));
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        files.push(path);
    }
    Some(files)
}

/// Prepends the 14-byte BITMAPFILEHEADER to a Win32 CF_DIB buffer and decodes it with `image`.
fn decode_dib_to_image(dib: &[u8]) -> Option<image::DynamicImage> {
    if dib.len() < 40 {
        return None;
    }
    let header_size = u32::from_le_bytes(dib[0..4].try_into().ok()?);
    let bit_count = u16::from_le_bytes(dib[14..16].try_into().ok()?);
    let compression = u32::from_le_bytes(dib[16..20].try_into().ok()?);
    let clr_used = u32::from_le_bytes(dib[32..36].try_into().ok()?);

    let color_table_bytes = if clr_used > 0 {
        clr_used * 4
    } else if bit_count <= 8 {
        (1u32 << bit_count) * 4
    } else if compression == 3 && header_size == 40 {
        // BI_BITFIELDS adds 3 DWORD masks after BITMAPINFOHEADER
        12
    } else {
        0
    };

    let pixel_offset = 14u32 + header_size + color_table_bytes;
    let file_size = 14u32 + dib.len() as u32;

    let mut bmp = Vec::with_capacity(file_size as usize);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&pixel_offset.to_le_bytes());
    bmp.extend_from_slice(dib);

    image::load_from_memory_with_format(&bmp, ImageFormat::Bmp).ok()
}

#[cfg(windows)]
fn get_foreground_app_info() -> (Option<String>, Option<String>, Option<String>) {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return (None, None, None);
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return (None, None, None);
        }
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return (None, None, None);
        };
        let mut buf = vec![0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(handle);
        if !ok || len == 0 {
            return (None, None, None);
        }
        let full_path = String::from_utf16_lossy(&buf[..len as usize]);
        let exe_name = Path::new(&full_path)
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string());
        let friendly = exe_name.as_deref().map(friendly_app_name);
        (friendly, Some(full_path), exe_name)
    }
}

fn friendly_app_name(exe: &str) -> String {
    match exe.to_ascii_lowercase().as_str() {
        "code.exe" => "VS Code".to_string(),
        "chrome.exe" => "Chrome".to_string(),
        "msedge.exe" => "Edge".to_string(),
        "firefox.exe" => "Firefox".to_string(),
        "brave.exe" => "Brave".to_string(),
        "windowsterminal.exe" => "Terminal".to_string(),
        "powershell.exe" | "pwsh.exe" => "PowerShell".to_string(),
        "explorer.exe" => "Explorer".to_string(),
        "notepad.exe" => "Notepad".to_string(),
        "slack.exe" => "Slack".to_string(),
        "discord.exe" => "Discord".to_string(),
        "figma.exe" => "Figma".to_string(),
        "snippingtool.exe" | "screenclippinghost.exe" => "Snipping Tool".to_string(),
        "excel.exe" => "Excel".to_string(),
        "winword.exe" => "Word".to_string(),
        "outlook.exe" | "olk.exe" => "Outlook".to_string(),
        other => other
            .strip_suffix(".exe")
            .unwrap_or(other)
            .to_string(),
    }
}

fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}
