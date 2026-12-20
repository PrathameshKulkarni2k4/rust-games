//! Progress that survives closing the game.
//!
//! A two-line text file in the user's app-data folder — no serde, no JSON, no
//! database. If the file is missing or unreadable, you start from zero, which is
//! the correct failure for a score.

use std::fs;
use std::path::PathBuf;

use bevy::prelude::*;

#[derive(Resource, Default, Clone, Copy)]
pub struct Best {
    /// Deepest cellar cleared, 1-based.
    pub depth: u32,
    /// How many times you've escaped with the relic.
    pub wins: u32,
}

fn save_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("lamplighter").join("progress.txt")
}

pub fn load() -> Best {
    let text = fs::read_to_string(save_path()).unwrap_or_default();
    let mut best = Best::default();

    for line in text.lines() {
        if let Some(value) = line.strip_prefix("depth=") {
            best.depth = value.trim().parse().unwrap_or(0);
        }
        if let Some(value) = line.strip_prefix("wins=") {
            best.wins = value.trim().parse().unwrap_or(0);
        }
    }

    best
}

pub fn store(best: &Best) {
    let path = save_path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let body = format!("depth={}\nwins={}\n", best.depth, best.wins);
    let _ = fs::write(path, body);
}
