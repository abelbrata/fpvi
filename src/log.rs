//! Tiny file logger: %LOCALAPPDATA%\fpvi\fpvi.log (falls back to stderr).

use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Where fpvi.log goes (the mod's folder next to the .asi). Set once at load.
pub fn set_dir(dir: PathBuf) {
    let _ = DIR.set(dir);
}

pub fn data_dir() -> PathBuf {
    if let Some(d) = DIR.get() {
        return d.clone();
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("fpvi")
}

pub fn write(msg: &str) {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let line = format!("[{secs}] {msg}\n");
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    match std::fs::OpenOptions::new().create(true).append(true).open(dir.join("fpvi.log")) {
        Ok(mut f) => {
            let _ = f.write_all(line.as_bytes());
        }
        Err(_) => eprint!("{line}"),
    }
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => { $crate::log::write(&format!($($arg)*)) };
}
