//! Per-run character rotation with one model directory per character.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

/// CharacterModel.Id.Entry values in sts2.dll v0.111.1.
pub const CHARACTERS: [&str; 5] = ["IRONCLAD", "SILENT", "DEFECT", "REGENT", "NECROBINDER"];

pub fn parse_characters(text: &str) -> Result<Vec<String>> {
    if text.trim().eq_ignore_ascii_case("all") {
        return Ok(CHARACTERS.iter().map(|c| (*c).to_string()).collect());
    }
    let names: Vec<String> = text
        .split(',')
        .map(|p| p.trim().to_ascii_uppercase())
        .filter(|p| !p.is_empty())
        .collect();
    let unknown: Vec<&String> = names
        .iter()
        .filter(|n| !CHARACTERS.contains(&n.as_str()))
        .collect();
    if names.is_empty() || !unknown.is_empty() {
        bail!(
            "unknown characters {unknown:?} in {text:?}; expected {} or all",
            CHARACTERS.join(", ")
        );
    }
    Ok(names)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub runs: u64,
    pub clears: u64,
    pub best_floor: i64,
    pub best_act: i64,
}

#[derive(Debug, Clone)]
pub struct Curriculum {
    pub characters: Vec<String>,
    pub index: usize,
    pub stats: BTreeMap<String, Stats>,
}

impl Curriculum {
    pub fn new(characters: Vec<String>) -> Self {
        let stats = characters
            .iter()
            .map(|c| (c.clone(), Stats::default()))
            .collect();
        Self {
            characters,
            index: 0,
            stats,
        }
    }

    pub fn current(&self) -> &str {
        &self.characters[self.index]
    }

    pub fn model_dir(&self, base: &Path) -> PathBuf {
        base.join(self.current().to_ascii_lowercase())
    }

    /// Records the finished run for the current character and rotates to the next one.
    pub fn finish(&mut self, floor: i64, act: i64, cleared: bool) {
        let entry = self
            .stats
            .get_mut(&self.characters[self.index])
            .expect("stats for every character");
        entry.runs += 1;
        entry.clears += u64::from(cleared);
        entry.best_floor = entry.best_floor.max(floor);
        entry.best_act = entry.best_act.max(act);
        self.index = (self.index + 1) % self.characters.len();
    }

    /// The game started `actual` instead of the requested character (a locked request falls back to IRONCLAD):
    /// credit this run to the played character; the request stays in the rotation and is retried.
    /// Returns whether the current character changed.
    pub fn retarget(&mut self, actual: &str) -> bool {
        if self.current() == actual {
            return false;
        }
        if !self.characters.iter().any(|c| c == actual) {
            self.characters.push(actual.to_string());
            self.stats.insert(actual.to_string(), Stats::default());
        }
        self.index = self
            .characters
            .iter()
            .position(|c| c == actual)
            .expect("actual character is in the rotation");
        true
    }

    /// Continues the rotation after the character of the newest logged run. Every live round restarts the agent; from
    /// index 0 each time, three runs per round only ever reached IRONCLAD, SILENT and DEFECT (rounds 74-79: no REGENT
    /// or NECROBINDER run). An unknown character leaves the rotation as it is.
    pub fn resume_after(&mut self, last: &str) {
        if let Some(position) = self.characters.iter().position(|c| c == last) {
            self.index = (position + 1) % self.characters.len();
        }
    }

    pub fn all_cleared(&self) -> bool {
        self.stats.values().all(|s| s.clears > 0)
    }
}
