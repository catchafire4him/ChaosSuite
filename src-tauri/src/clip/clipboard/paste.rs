use crate::clip::clipboard::monitor::suppress_capture_for_ms;
use crate::clip::db::Clip;
use image::ImageFormat;
use std::fs;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::thread;
use std::time::Duration;

static LAST_FOREGROUND_HWND: AtomicIsize = AtomicIsize::new(0);

#[cfg(windows)]
pub fn capture_foreground_window() {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    unsafe {
        let hwnd = GetForegroundWindow();
        if !hwnd.0.is_null() {
            LAST_FOREGROUND_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
        }
    }
}

#[cfg(not(windows))]
pub fn capture_foreground_window() {}

#[cfg(windows)]
pub fn write_clip_to_clipboard(
    clip: &Clip,
    plain_text_only: bool,
    text_override: Option<&str>,
) -> Result<(), String> {
    use windows::core::w;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW,
    };
    use windows::Win32::System::Ole::{CF_DIB, CF_HDROP};

    suppress_capture_for_ms(700);

    let mut opened = false;
    for _ in 0..6 {
        if unsafe { OpenClipboard(None) }.is_ok() {
            opened = true;
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    if !opened {
        return Err("Could not open Windows clipboard".to_string());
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

    unsafe {
        let _ = EmptyClipboard();

        if let Some(override_text) = text_override {
            set_unicode_text(override_text)?;
            return Ok(());
        }

        if plain_text_only {
            let text = clip
                .content_text
                .as_deref()
                .or(clip.ocr_text.as_deref())
                .unwrap_or("");
            set_unicode_text(text)?;
            return Ok(());
        }

        match clip.clip_type.as_str() {
            "image" => {
                if let Some(ref img_path) = clip.image_path {
                    let png_bytes = fs::read(img_path).map_err(|e| e.to_string())?;
                    let png_fmt = RegisterClipboardFormatW(w!("PNG"));
                    if png_fmt != 0 {
                        let _ = set_raw_format_bytes(png_fmt, &png_bytes);
                    }
                    if let Ok(img) = image::load_from_memory_with_format(&png_bytes, ImageFormat::Png)
                    {
                        let mut bmp_bytes = Vec::new();
                        if img
                            .write_to(&mut std::io::Cursor::new(&mut bmp_bytes), ImageFormat::Bmp)
                            .is_ok()
                            && bmp_bytes.len() > 14
                        {
                            let _ = set_raw_format_bytes(CF_DIB.0 as u32, &bmp_bytes[14..]);
                        }
                    }
                }
            }
            "files" => {
                if let Some(ref json) = clip.file_paths_json {
                    if let Ok(paths) = serde_json::from_str::<Vec<String>>(json) {
                        set_hdrop_files(CF_HDROP.0 as u32, &paths)?;
                    }
                }
            }
            "html" => {
                if let Some(ref html) = clip.content_html {
                    let html_fmt = RegisterClipboardFormatW(w!("HTML Format"));
                    if html_fmt != 0 {
                        let mut bytes = html.as_bytes().to_vec();
                        bytes.push(0);
                        let _ = set_raw_format_bytes(html_fmt, &bytes);
                    }
                }
                if let Some(ref text) = clip.content_text {
                    set_unicode_text(text)?;
                }
            }
            _ => {
                let text = clip.content_text.as_deref().unwrap_or("");
                set_unicode_text(text)?;
            }
        }
    }

    Ok(())
}

#[cfg(not(windows))]
pub fn write_clip_to_clipboard(
    _clip: &Clip,
    _plain_text_only: bool,
    _text_override: Option<&str>,
) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn restore_focus_and_send_paste() {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
        VK_CONTROL, VK_LMENU, VK_LSHIFT, VK_RMENU, VK_RSHIFT, VK_V,
    };
    use windows::Win32::UI::WindowsAndMessaging::{IsWindow, SetForegroundWindow};

    let prev = LAST_FOREGROUND_HWND.load(Ordering::SeqCst);
    unsafe {
        if prev != 0 {
            let hwnd = HWND(prev as *mut core::ffi::c_void);
            if IsWindow(hwnd).as_bool() {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }

    thread::sleep(Duration::from_millis(50));

    let make_key = |vk: VIRTUAL_KEY, key_up: bool| -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: if key_up {
                        KEYEVENTF_KEYUP
                    } else {
                        Default::default()
                    },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    };

    // Explicitly release any held Shift/Alt keys (e.g., from Shift+Enter plain-text paste)
    // before synthesizing Ctrl+V.
    let inputs = [
        make_key(VK_LSHIFT, true),
        make_key(VK_RSHIFT, true),
        make_key(VK_LMENU, true),
        make_key(VK_RMENU, true),
        make_key(VK_CONTROL, false),
        make_key(VK_V, false),
        make_key(VK_V, true),
        make_key(VK_CONTROL, true),
    ];

    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(not(windows))]
pub fn restore_focus_and_send_paste() {}

#[cfg(windows)]
unsafe fn set_raw_format_bytes(format: u32, data: &[u8]) -> Result<(), String> {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::DataExchange::SetClipboardData;
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    let hmem = GlobalAlloc(GMEM_MOVEABLE, data.len()).map_err(|e| e.to_string())?;
    let ptr = GlobalLock(hmem);
    if ptr.is_null() {
        return Err("GlobalLock failed".to_string());
    }
    std::ptr::copy_nonoverlapping(data.as_ptr(), ptr as *mut u8, data.len());
    let _ = GlobalUnlock(hmem);
    SetClipboardData(format, HANDLE(hmem.0)).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(windows)]
unsafe fn set_unicode_text(text: &str) -> Result<(), String> {
    use windows::Win32::System::Ole::CF_UNICODETEXT;
    let mut utf16: Vec<u16> = text.encode_utf16().collect();
    utf16.push(0);
    let byte_slice =
        std::slice::from_raw_parts(utf16.as_ptr() as *const u8, utf16.len() * std::mem::size_of::<u16>());
    set_raw_format_bytes(CF_UNICODETEXT.0 as u32, byte_slice)
}

#[cfg(windows)]
unsafe fn set_hdrop_files(format: u32, paths: &[String]) -> Result<(), String> {
    // DROPFILES struct (20 bytes): pFiles=20, pt=(0,0), fNC=0, fWide=1
    let mut buf: Vec<u8> = Vec::new();
    buf.extend_from_slice(&20u32.to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&1i32.to_le_bytes());

    for path in paths {
        for u in path.encode_utf16() {
            buf.extend_from_slice(&u.to_le_bytes());
        }
        buf.extend_from_slice(&0u16.to_le_bytes());
    }
    buf.extend_from_slice(&0u16.to_le_bytes()); // double null terminator

    set_raw_format_bytes(format, &buf)
}
