use std::fs;
use std::path::PathBuf;

/// Root data directory: `%LOCALAPPDATA%\ChaosSuite`
pub fn root_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .or_else(|_| std::env::var("APPDATA"))
        .unwrap_or_else(|_| ".".to_string());
    let dir = PathBuf::from(base).join("ChaosSuite");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn clip_dir() -> PathBuf {
    let dir = root_dir().join("clip");
    let _ = fs::create_dir_all(dir.join("images"));
    let _ = fs::create_dir_all(dir.join("thumbs"));
    dir
}

pub fn snip_dir() -> PathBuf {
    let dir = root_dir().join("snip");
    let _ = fs::create_dir_all(dir.join("captures"));
    let _ = fs::create_dir_all(dir.join("thumbs"));
    dir
}

pub fn voice_dir() -> PathBuf {
    let dir = root_dir().join("voice");
    let _ = fs::create_dir_all(dir.join("audio"));
    dir
}

pub fn net_dir() -> PathBuf {
    let dir = root_dir().join("net");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn logs_dir() -> PathBuf {
    let dir = root_dir().join("logs");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn suite_settings_path() -> PathBuf {
    root_dir().join("suite_settings.json")
}
