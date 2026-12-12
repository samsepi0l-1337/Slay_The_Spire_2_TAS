//! Decision log for offline evaluation: every learned transition as the raw bridge snapshot it was decided on, the
//! chosen option, the reward that followed and whether the run ended. Re-encoding raw snapshots lets alternative
//! encoders be compared on the same play (`examples/compare_encoders.rs`).

use std::io::{BufRead, BufReader, Write};
use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::snapshot::Snapshot;

pub const FILE: &str = "frames.jsonl";
/// Rotated to `frames.old.jsonl` past this size so a long session cannot fill the disk.
pub const MAX_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub snapshot: Snapshot,
    pub chosen: usize,
    pub reward: f32,
    pub done: bool,
}

pub fn append(dir: &Path, record: &Record) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(FILE);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES) {
        std::fs::rename(&path, dir.join("frames.old.jsonl"))?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(file, "{}", serde_json::to_string(record)?)?;
    Ok(())
}

/// Records of one log; unreadable lines (a torn last write) are skipped.
pub fn load(path: &Path) -> Result<Vec<Record>> {
    let reader = BufReader::new(std::fs::File::open(path)?);
    Ok(reader
        .lines()
        .map_while(std::result::Result::ok)
        .filter_map(|line| serde_json::from_str(&line).ok())
        .collect())
}
