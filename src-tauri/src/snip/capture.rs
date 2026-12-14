use crate::snip::models::{Rect, WindowBounds};
use image::RgbaImage;
use std::mem::{size_of, zeroed};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_WHEEL, MOUSEINPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetSystemMetrics, GetWindowLongW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetCursorPos,
    SetWindowDisplayAffinity, SystemParametersInfoW, GWL_EXSTYLE, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SPI_GETWORKAREA,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WDA_EXCLUDEFROMCAPTURE, WS_EX_TOOLWINDOW,
};

pub fn virtual_desktop_rect() -> Rect {
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1) as u32;
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1) as u32;
        Rect { x, y, width, height }
    }
}

pub fn primary_work_area() -> Rect {
    unsafe {
        let mut rc: RECT = zeroed();
        let ok = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rc as *mut RECT as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        if ok.is_ok() {
            Rect {
                x: rc.left,
                y: rc.top,
                width: (rc.right - rc.left).max(1) as u32,
                height: (rc.bottom - rc.top).max(1) as u32,
            }
        } else {
            Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1040,
            }
        }
    }
}

pub fn capture_rect(rect: Rect) -> Result<RgbaImage, String> {
    if rect.width == 0 || rect.height == 0 {
        return Err("Capture dimensions must be non-zero".to_string());
    }

    unsafe {
        let hdc_screen = GetDC(None);
        if hdc_screen.is_invalid() {
            return Err("Failed to acquire screen DC".to_string());
        }

        let hdc_mem = CreateCompatibleDC(hdc_screen);
        if hdc_mem.is_invalid() {
            ReleaseDC(None, hdc_screen);
            return Err("Failed to create compatible DC".to_string());
        }

        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = rect.width as i32;
        bmi.bmiHeader.biHeight = -(rect.height as i32); // top-down DIB
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;

        let mut bits_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let hbitmap = CreateDIBSection(hdc_mem, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0)
            .map_err(|e| {
                let _ = DeleteDC(hdc_mem);
                ReleaseDC(None, hdc_screen);
                format!("CreateDIBSection failed: {e}")
            })?;

        if bits_ptr.is_null() {
            let _ = DeleteObject(hbitmap);
            let _ = DeleteDC(hdc_mem);
            ReleaseDC(None, hdc_screen);
            return Err("CreateDIBSection returned null buffer".to_string());
        }

        let old_obj = SelectObject(hdc_mem, hbitmap);
        let blt_res = BitBlt(
            hdc_mem,
            0,
            0,
            rect.width as i32,
            rect.height as i32,
            hdc_screen,
            rect.x,
            rect.y,
            SRCCOPY,
        );

        let pixel_count = (rect.width as usize) * (rect.height as usize);
        let mut rgba = vec![0u8; pixel_count * 4];

        if blt_res.is_ok() {
            let src = std::slice::from_raw_parts(bits_ptr as *const u8, pixel_count * 4);
            for i in 0..pixel_count {
                let idx = i * 4;
                rgba[idx] = src[idx + 2];     // R
                rgba[idx + 1] = src[idx + 1]; // G
                rgba[idx + 2] = src[idx];     // B
                rgba[idx + 3] = 255;          // A
            }
        }

        SelectObject(hdc_mem, old_obj);
        let _ = DeleteObject(hbitmap);
        let _ = DeleteDC(hdc_mem);
        ReleaseDC(None, hdc_screen);

        blt_res.map_err(|e| format!("BitBlt failed: {e}"))?;

        RgbaImage::from_raw(rect.width, rect.height, rgba)
            .ok_or_else(|| "Failed to construct RgbaImage".to_string())
    }
}

pub fn capture_virtual_desktop() -> Result<(Rect, RgbaImage), String> {
    let rect = virtual_desktop_rect();
    let img = capture_rect(rect)?;
    Ok((rect, img))
}

struct EnumContext {
    exclude_pid: u32,
    windows: Vec<WindowBounds>,
}

unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumContext);

    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }

    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == ctx.exclude_pid {
        return BOOL(1);
    }

    let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
        return BOOL(1);
    }

    let mut cloaked: u32 = 0;
    let _ = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut _,
        size_of::<u32>() as u32,
    );
    if cloaked != 0 {
        return BOOL(1);
    }

    let mut rc: RECT = zeroed();
    let dwm_ok = DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        &mut rc as *mut RECT as *mut _,
        size_of::<RECT>() as u32,
    )
    .is_ok();

    if !dwm_ok && GetWindowRect(hwnd, &mut rc).is_err() {
        return BOOL(1);
    }

    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    if w < 40 || h < 40 {
        return BOOL(1);
    }

    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return BOOL(1);
    }

    let mut buf = vec![0u16; (len + 1) as usize];
    let copied = GetWindowTextW(hwnd, &mut buf);
    let title = String::from_utf16_lossy(&buf[..copied as usize]);
    if title.trim().is_empty() || title == "Program Manager" {
        return BOOL(1);
    }

    ctx.windows.push(WindowBounds {
        hwnd: hwnd.0 as isize,
        title,
        rect: Rect {
            x: rc.left,
            y: rc.top,
            width: w as u32,
            height: h as u32,
        },
    });

    BOOL(1)
}

pub fn list_visible_windows(exclude_pid: u32) -> Vec<WindowBounds> {
    let mut ctx = EnumContext {
        exclude_pid,
        windows: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_window_proc),
            LPARAM(&mut ctx as *mut EnumContext as isize),
        );
    }
    ctx.windows
}

pub fn exclude_hwnd_from_capture(hwnd: isize) {
    unsafe {
        let _ = SetWindowDisplayAffinity(HWND(hwnd as *mut _), WDA_EXCLUDEFROMCAPTURE);
    }
}

pub fn send_mouse_wheel(screen_x: i32, screen_y: i32, wheel_delta: i32) {
    unsafe {
        let _ = SetCursorPos(screen_x, screen_y);
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: wheel_delta as u32,
                    dwFlags: MOUSEEVENTF_WHEEL,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let _ = SendInput(&[input], size_of::<INPUT>() as i32);
    }
}
