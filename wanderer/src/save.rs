//! Your record, kept between sessions.
//!
//! Three lines of text in the user's app-data folder. No serde, no JSON.
//!
//! In the browser there is no filesystem to write to, so the record is not kept
//! between sessions there - the game runs, it just forgets. Everything else in
//! this module is platform-independent.

#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

#[derive(Clone, Copy)]
pub struct Record {
    /// Best time left on the clock when a run was completed.
    pub best_time: f32,
    /// Best rank ever earned: S, A, B, C or D.
    pub best_rank: char,
}

impl Default for Record {
    fn default() -> Self {
        Record {
            best_time: 0.0,
            best_rank: 'D',
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn save_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("wanderer").join("record.txt")
}

pub fn load() -> Record {
    // no filesystem in the browser: the record is not kept between sessions
    #[cfg(target_arch = "wasm32")]
    return Record::default();

    #[cfg(not(target_arch = "wasm32"))]
    {
        let text = fs::read_to_string(save_path()).unwrap_or_default();
        let mut record = Record::default();

        for line in text.lines() {
            if let Some(value) = line.strip_prefix("best=") {
                record.best_time = value.trim().parse().unwrap_or(0.0);
            }
            if let Some(value) = line.strip_prefix("rank=") {
                record.best_rank = value.trim().chars().next().unwrap_or('D');
            }
        }

        record
    }
}

pub fn store(record: Record) {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = record;
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = save_path();
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let body = format!("best={:.1}\nrank={}\n", record.best_time, record.best_rank);
        let _ = fs::write(path, body);
    }
}

/// S is better than A, and so on. Used to decide whether a new rank is a record.
pub fn rank_value(rank: char) -> u8 {
    match rank {
        'S' => 5,
        'A' => 4,
        'B' => 3,
        'C' => 2,
        _ => 1,
    }
}

/// The rank for a finished run.
pub fn rank_for(shards: u32, total: u32, time_left: f32) -> char {
    if shards >= total && time_left >= 45.0 {
        'S'
    } else if shards >= total && time_left >= 20.0 {
        'A'
    } else if shards >= total {
        'B'
    } else if shards * 2 >= total {
        'C'
    } else {
        'D'
    }
}
