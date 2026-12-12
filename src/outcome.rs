//! Win/loss rewards only: the agent is never told what a card or choice is worth, only whether
//! the sequence of choices won fights, died, or cleared the run.

use crate::snapshot::Snapshot;

pub const CLEAR_REWARD: f32 = 10.0;
pub const DEATH_REWARD: f32 = -1.0;

pub fn is_cleared(snapshot: &Snapshot) -> bool {
    snapshot.extra_flag("victory") || snapshot.extra_flag("act3_boss_cleared")
}

pub fn is_game_over(snapshot: &Snapshot) -> bool {
    snapshot.extra_str("ui") == Some("game_over")
}

pub fn died(snapshot: &Snapshot) -> bool {
    is_game_over(snapshot)
        || (snapshot.phase == "terminal" && !snapshot.enemies.is_empty() && snapshot.player.hp <= 0)
}

/// A run has started once a fight or the map is on screen.
pub fn run_started(snapshot: &Snapshot) -> bool {
    snapshot.phase == "combat" || snapshot.extra_str("ui") == Some("map")
}

/// Combat win reward scaled by the room the fight happened in (bosses and elites end runs more often).
pub fn combat_win_reward(snapshot: &Snapshot) -> f32 {
    match snapshot.extra_str("room") {
        Some("boss") => 3.0,
        Some("elite") => 2.0,
        _ => 1.0,
    }
}

/// Stateful so loading frames between screens neither drop a combat win nor double-count a death.
/// Starts "over" so a leftover game-over screen before the first run is not scored.
#[derive(Debug)]
pub struct RewardTracker {
    combat_reward: Option<f32>,
    run_over: bool,
}

impl Default for RewardTracker {
    fn default() -> Self {
        Self {
            combat_reward: None,
            run_over: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    pub reward: f32,
    pub done: bool,
    pub cleared: bool,
}

impl RewardTracker {
    pub fn observe(&mut self, snapshot: &Snapshot) -> Outcome {
        let none = Outcome {
            reward: 0.0,
            done: false,
            cleared: false,
        };
        if snapshot.is_loading() {
            return none;
        }
        if self.run_over {
            if !run_started(snapshot) || died(snapshot) || is_cleared(snapshot) {
                return none;
            }
            self.run_over = false;
        }
        if is_cleared(snapshot) {
            self.end();
            return Outcome {
                reward: CLEAR_REWARD,
                done: true,
                cleared: true,
            };
        }
        if died(snapshot) {
            self.end();
            return Outcome {
                reward: DEATH_REWARD,
                done: true,
                cleared: false,
            };
        }
        if snapshot.phase == "combat" {
            self.combat_reward = Some(combat_win_reward(snapshot));
            return none;
        }
        match self.combat_reward.take() {
            Some(reward) => Outcome { reward, ..none },
            None => none,
        }
    }

    pub fn run_over(&self) -> bool {
        self.run_over
    }

    fn end(&mut self) {
        self.combat_reward = None;
        self.run_over = true;
    }
}
