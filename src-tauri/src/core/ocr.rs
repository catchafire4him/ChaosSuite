use image::RgbaImage;
use std::path::Path;

/// Runs Windows' built-in offline OCR engine (`Windows.Media.Ocr`) on an in-memory RGBA image.
#[cfg(windows)]
pub fn extract_text_from_rgba(img: &RgbaImage) -> Result<String, String> {
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Security::Cryptography::CryptographicBuffer;

    let w = img.width() as i32;
    let h = img.height() as i32;
    if w <= 0 || h <= 0 {
        return Ok(String::new());
    }

    let ibuffer = CryptographicBuffer::CreateFromByteArray(img.as_raw())
        .map_err(|e| format!("CreateFromByteArray failed: {e}"))?;

    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&ibuffer, BitmapPixelFormat::Rgba8, w, h)
        .map_err(|e| format!("SoftwareBitmap::CreateCopyFromBuffer failed: {e}"))?;

    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|e| format!("Windows OCR engine unavailable: {e}"))?;

    let result = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("OCR RecognizeAsync failed: {e}"))?
        .get()
        .map_err(|e| format!("OCR execution failed: {e}"))?;

    let lines = result
        .Lines()
        .map_err(|e| format!("OCR Lines failed: {e}"))?;

    let mut out = Vec::new();
    let count = lines.Size().unwrap_or(0);
    for i in 0..count {
        if let Ok(line) = lines.GetAt(i) {
            if let Ok(text) = line.Text() {
                out.push(text.to_string());
            }
        }
    }

    Ok(out.join("\n"))
}

/// Runs Windows' built-in offline OCR engine (`Windows.Media.Ocr`) on an image file on disk.
#[cfg(windows)]
pub fn extract_text_from_image(image_path: &Path) -> Result<String, String> {
    use windows::core::HSTRING;
    use windows::Graphics::Imaging::BitmapDecoder;
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::{FileAccessMode, StorageFile};

    let abs_path = std::fs::canonicalize(image_path).unwrap_or_else(|_| image_path.to_path_buf());
    let path_str = abs_path.to_string_lossy().to_string();
    let clean_path = path_str.strip_prefix(r"\\?\").unwrap_or(&path_str);

    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|e| format!("Failed to initialize Windows OCR engine: {e}"))?;

    let hpath = HSTRING::from(clean_path);
    let file = StorageFile::GetFileFromPathAsync(&hpath)
        .map_err(|e| format!("GetFileFromPathAsync failed: {e}"))?
        .get()
        .map_err(|e| format!("StorageFile open failed: {e}"))?;

    let stream = file
        .OpenAsync(FileAccessMode::Read)
        .map_err(|e| format!("OpenAsync failed: {e}"))?
        .get()
        .map_err(|e| format!("Stream open failed: {e}"))?;

    let decoder = BitmapDecoder::CreateAsync(&stream)
        .map_err(|e| format!("BitmapDecoder::CreateAsync failed: {e}"))?
        .get()
        .map_err(|e| format!("BitmapDecoder creation failed: {e}"))?;

    let bitmap = decoder
        .GetSoftwareBitmapAsync()
        .map_err(|e| format!("GetSoftwareBitmapAsync failed: {e}"))?
        .get()
        .map_err(|e| format!("SoftwareBitmap decode failed: {e}"))?;

    let result = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("RecognizeAsync failed: {e}"))?
        .get()
        .map_err(|e| format!("OCR recognition failed: {e}"))?;

    let lines = result
        .Lines()
        .map_err(|e| format!("Failed to read OCR lines: {e}"))?;

    let mut output_lines = Vec::new();
    for i in 0..lines.Size().unwrap_or(0) {
        if let Ok(line) = lines.GetAt(i) {
            if let Ok(text) = line.Text() {
                let s = text.to_string();
                if !s.trim().is_empty() {
                    output_lines.push(s);
                }
            }
        }
    }

    Ok(output_lines.join("\n"))
}

#[cfg(not(windows))]
pub fn extract_text_from_rgba(_img: &RgbaImage) -> Result<String, String> {
    Err("Windows OCR is only supported on Windows".to_string())
}

#[cfg(not(windows))]
pub fn extract_text_from_image(_image_path: &Path) -> Result<String, String> {
    Err("Windows OCR is only supported on Windows".to_string())
}
