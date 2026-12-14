use crate::core::paths;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LegacySourceStatus {
    pub id: String,
    pub name: String,
    pub path: String,
    pub detected: bool,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResult {
    pub clip_imported: bool,
    pub snip_imported: bool,
    pub voice_imported: bool,
    pub api_key_imported: bool,
    pub messages: Vec<String>,
}

fn legacy_winclip_dir() -> Option<PathBuf> {
    std::env::var("LOCALAPPDATA")
        .ok()
        .map(|p| PathBuf::from(p).join("Winclip"))
}

fn legacy_windowsnip_dir() -> Option<PathBuf> {
    std::env::var("LOCALAPPDATA")
        .ok()
        .map(|p| PathBuf::from(p).join("Windowsnip"))
}

fn legacy_geminiflow_dir() -> Option<PathBuf> {
    std::env::var("APPDATA")
        .ok()
        .map(|p| PathBuf::from(p).join("GeminiFlow"))
}

pub fn detect_legacy_sources() -> Vec<LegacySourceStatus> {
    let mut out = Vec::new();

    if let Some(dir) = legacy_winclip_dir() {
        let db = dir.join("winclip.db");
        let detected = db.exists();
        out.push(LegacySourceStatus {
            id: "clip".to_string(),
            name: "WinClip".to_string(),
            path: dir.to_string_lossy().to_string(),
            detected,
            summary: if detected {
                "Clipboard database & images found".to_string()
            } else {
                "No existing data found".to_string()
            },
        });
    }

    if let Some(dir) = legacy_windowsnip_dir() {
        let hist = dir.join("history.json");
        let settings = dir.join("settings.json");
        let detected = hist.exists() || settings.exists();
        out.push(LegacySourceStatus {
            id: "snip".to_string(),
            name: "Windowsnip".to_string(),
            path: dir.to_string_lossy().to_string(),
            detected,
            summary: if detected {
                "Screenshot history & settings found".to_string()
            } else {
                "No existing data found".to_string()
            },
        });
    }

    if let Some(dir) = legacy_geminiflow_dir() {
        let db = dir.join("geminiflow.db");
        let detected = db.exists();
        out.push(LegacySourceStatus {
            id: "voice".to_string(),
            name: "GeminiFlow".to_string(),
            path: dir.to_string_lossy().to_string(),
            detected,
            summary: if detected {
                "Voice notes, dictation history & audio found".to_string()
            } else {
                "No existing data found".to_string()
            },
        });
    }

    out
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<usize, String> {
    if !src.exists() {
        return Ok(0);
    }
    fs::create_dir_all(dst).map_err(|e| format!("Failed creating {}: {e}", dst.display()))?;
    let mut count = 0;
    for entry in fs::read_dir(src).map_err(|e| format!("Failed reading {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            count += copy_dir_recursive(&entry.path(), &target)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), &target)
                .map_err(|e| format!("Failed copying {}: {e}", entry.path().display()))?;
            count += 1;
        }
    }
    Ok(count)
}

/// Non-destructively copies legacy data from WinClip, Windowsnip, and GeminiFlow
/// into `%LOCALAPPDATA%\ChaosSuite\`. Originals are never deleted or modified.
pub fn import_legacy_data(
    clip_db: &crate::clip::db::Db,
    voice_store: &crate::voice::store::Store,
    import_clip: bool,
    import_snip: bool,
    import_voice: bool,
) -> Result<ImportResult, String> {
    let mut result = ImportResult {
        clip_imported: false,
        snip_imported: false,
        voice_imported: false,
        api_key_imported: false,
        messages: Vec::new(),
    };

    if import_clip {
        if let Some(src) = legacy_winclip_dir() {
            let src_db = src.join("winclip.db");
            if src_db.exists() {
                let dst = paths::clip_dir();
                let _ = copy_dir_recursive(&src.join("images"), &dst.join("images"));
                let _ = copy_dir_recursive(&src.join("thumbs"), &dst.join("thumbs"));
                clip_db.import_from_legacy(
                    &src_db,
                    &src.to_string_lossy(),
                    &dst.to_string_lossy(),
                )?;
                result.clip_imported = true;
                result
                    .messages
                    .push("Imported WinClip database, clips, and images.".to_string());
            }
        }
    }

    if import_snip {
        if let Some(src) = legacy_windowsnip_dir() {
            if src.join("history.json").exists() || src.join("settings.json").exists() {
                let dst = paths::snip_dir();
                if src.join("settings.json").exists() {
                    let _ = fs::copy(src.join("settings.json"), dst.join("settings.json"));
                }
                if src.join("history.json").exists() {
                    // Rewrite legacy paths inside history.json to point to the copied files
                    if let Ok(raw) = fs::read_to_string(src.join("history.json")) {
                        let old_prefix = src.to_string_lossy().to_string();
                        let new_prefix = dst.to_string_lossy().to_string();
                        let rewritten = raw.replace(
                            &old_prefix.replace('\\', "\\\\"),
                            &new_prefix.replace('\\', "\\\\"),
                        );
                        let _ = fs::write(dst.join("history.json"), rewritten);
                    }
                }
                let _ = copy_dir_recursive(&src.join("captures"), &dst.join("captures"));
                let _ = copy_dir_recursive(&src.join("thumbs"), &dst.join("thumbs"));
                result.snip_imported = true;
                result
                    .messages
                    .push("Copied Windowsnip history, captures, and settings.".to_string());
            }
        }
    }

    if import_voice {
        if let Some(src) = legacy_geminiflow_dir() {
            let src_db = src.join("geminiflow.db");
            if src_db.exists() {
                let dst = paths::voice_dir();
                let _ = copy_dir_recursive(&src.join("recordings"), &dst.join("recordings"));
                if src.join("control-token.txt").exists() {
                    let _ = fs::copy(src.join("control-token.txt"), dst.join("control-token.txt"));
                }
                voice_store.import_from_legacy(
                    &src_db,
                    &src.to_string_lossy(),
                    &dst.to_string_lossy(),
                )?;
                result.voice_imported = true;
                result
                    .messages
                    .push("Imported GeminiFlow settings, notes, dictations, and recordings.".to_string());
            }
        }

        // Also check Windows Credential Manager for GeminiFlow's existing API key
        if let Ok(legacy_entry) = keyring::Entry::new("GeminiFlow", "gemini-api-key") {
            if let Ok(key) = legacy_entry.get_password() {
                if !key.trim().is_empty() {
                    if let Ok(new_entry) = keyring::Entry::new("ChaosSuite", "gemini-api-key") {
                        if new_entry.set_password(&key).is_ok() {
                            result.api_key_imported = true;
                            result
                                .messages
                                .push("Imported Gemini API key from Windows Credential Manager.".to_string());
                        }
                    }
                }
            }
        }
    }

    Ok(result)
}
