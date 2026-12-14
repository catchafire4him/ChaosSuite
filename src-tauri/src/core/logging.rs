use crate::core::paths;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static DEBUG: AtomicBool = AtomicBool::new(false);
static LOCK: Mutex<()> = Mutex::new(());

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

pub fn set_debug(on: bool) {
    DEBUG.store(on, Ordering::SeqCst);
}

pub fn debug_enabled() -> bool {
    DEBUG.load(Ordering::SeqCst)
}

pub fn log_file_path() -> std::path::PathBuf {
    paths::logs_dir().join("chaos-suite.log")
}

pub fn log(message: impl AsRef<str>) {
    let line = format!(
        "{} {}\n",
        chrono::Local::now().format("%H:%M:%S%.3f"),
        message.as_ref()
    );

    let _guard = LOCK.lock();
    eprint!("{line}");

    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file_path())
    {
        let _ = file.write_all(line.as_bytes());
    }
}

pub fn start_session() {
    let current = log_file_path();
    if std::fs::metadata(&current).map(|m| m.len()).unwrap_or(0) > MAX_LOG_BYTES {
        let _ = std::fs::rename(&current, paths::logs_dir().join("chaos-suite.prev.log"));
    }
    log(format!(
        "=== Chaos Suite {} started ===",
        env!("CARGO_PKG_VERSION")
    ));
}

pub fn read_recent_log(max_lines: usize) -> String {
    let content = std::fs::read_to_string(log_file_path()).unwrap_or_default();
    let lines: Vec<&str> = content.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

#[macro_export]
macro_rules! logln {
    ($($arg:tt)*) => { $crate::core::logging::log(format!($($arg)*)) };
}
