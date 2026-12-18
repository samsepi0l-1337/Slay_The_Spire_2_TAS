//! Decision log for offline evaluation: every learned transition as the raw bridge snapshot it was decided on, the
//! chosen option, the reward that followed and whether the run ended. Re-encoding raw snapshots lets alternative
//! encoders be compared on the same play (`examples/compare_encoders.rs`).

use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::snapshot::Snapshot;

pub const FILE: &str = "frames.jsonl";
/// Rotated to `frames.old.jsonl` past this size so a long session cannot fill the disk.
pub const MAX_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    /// `<agent start ms>:<runs finished before>`; changes on `done` and on an agent restart, so a run cut off by a
    /// restart is never merged with the next one.
    #[serde(default)]
    pub run: String,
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
    append_json(&path, record)
}

pub(crate) fn append_json(path: &Path, record: &impl Serialize) -> Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(path)?;
    // A write torn by a crash leaves no trailing newline; start on a fresh line so only the torn fragment is lost.
    if file.seek(SeekFrom::End(0))? > 0 {
        let mut last = [0u8];
        file.seek(SeekFrom::End(-1))?;
        file.read_exact(&mut last)?;
        if last[0] != b'\n' {
            writeln!(file)?;
        }
    }
    writeln!(file, "{}", serde_json::to_string(record)?)?;
    Ok(())
}

/// Records of one log; unreadable lines (a torn last write) are skipped.
pub fn load(path: &Path) -> Result<Vec<Record>> {
    let reader = BufReader::new(std::fs::File::open(path)?);
    Ok(reader
        .split(b'\n')
        .map_while(std::result::Result::ok)
        .filter_map(|line| serde_json::from_str(std::str::from_utf8(&line).ok()?).ok())
        .collect())
}
