//! Your record, kept between sessions.
//!
//! One line of text in the user's app-data folder. No serde, no JSON.

use std::fs;
use std::path::PathBuf;

fn save_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("wanderer").join("record.txt")
}

pub fn load_best() -> f32 {
    let text = fs::read_to_string(save_path()).unwrap_or_default();
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("best=") {
            return value.trim().parse().unwrap_or(0.0);
        }
    }
    0.0
}

/// Keeps the better of the stored time and this one.
pub fn record_win(time_left: f32) {
    let best = load_best().max(time_left);
    let path = save_path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(path, format!("best={best:.1}\n"));
}
