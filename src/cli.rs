//! `sts2-tas play` (live online RL) and `sts2-tas smoke` (fixture contract + forward pass).

use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use clap::{Parser, Subcommand};
use serde_json::json;
use tch::Device;

use crate::curriculum::parse_characters;
use crate::encode::{action_obs, state_obs};
use crate::live::{LiveConfig, run as run_live};
use crate::model::{Agent, NetConfig};
use crate::ppo::PpoConfig;
use crate::snapshot::Snapshot;
use crate::transport::{connect, frames};

#[derive(Debug, Parser)]
#[command(
    name = "sts2-tas",
    about = "Slay the Spire 2 online RL agent (masked PPO + JEPA)"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Play the live game through the bridge and update weights while playing.
    Play {
        #[arg(long, default_value = "pipe:sts2-tas")]
        transport: String,
        #[arg(long, default_value = "models")]
        model_dir: PathBuf,
        /// Comma list or `all`; rotates per finished run with one model per character.
        #[arg(long, default_value = "")]
        characters: String,
        /// Send commands to the game; without it the agent only observes.
        #[arg(long)]
        execute: bool,
        #[arg(long)]
        until_clear: bool,
        #[arg(long, default_value_t = 1.5)]
        cooldown: f64,
        #[arg(long, default_value_t = 0.5)]
        delay: f64,
        #[arg(long, default_value_t = 0)]
        max_steps: u64,
        #[arg(long, default_value_t = 128)]
        rollout: usize,
        #[arg(long, default_value_t = 0)]
        seed: u64,
        #[arg(long, default_value_t = 30.0)]
        connect_timeout: f64,
    },
    /// Parse a snapshot fixture, encode it and score its legal options with a fresh network.
    Smoke {
        #[arg(long)]
        fixture: PathBuf,
    },
}

pub fn run(args: Vec<String>) -> Result<String> {
    match Cli::try_parse_from(args)?.command {
        Command::Smoke { fixture } => smoke(&fixture),
        Command::Play {
            transport,
            model_dir,
            characters,
            execute,
            until_clear,
            cooldown,
            delay,
            max_steps,
            rollout,
            seed,
            connect_timeout,
        } => {
            let characters = if characters.is_empty() {
                Vec::new()
            } else {
                parse_characters(&characters)?
            };
            let cfg = LiveConfig {
                model_dir,
                characters,
                execute,
                until_clear,
                cooldown: Duration::from_secs_f64(cooldown),
                delay: Duration::from_secs_f64(delay),
                max_steps,
                ppo: PpoConfig {
                    rollout,
                    ..PpoConfig::default()
                },
                seed,
            };
            let (reader, mut writer) =
                connect(&transport, Duration::from_secs_f64(connect_timeout))?;
            let summary = run_live(frames(reader), &mut writer, &cfg)?;
            Ok(serde_json::to_string(&summary)?)
        }
    }
}

fn smoke(fixture: &PathBuf) -> Result<String> {
    let snapshot = Snapshot::parse(&std::fs::read_to_string(fixture)?)?;
    let agent = Agent::new(NetConfig::default(), Device::Cpu);
    let options: Vec<_> = snapshot
        .valid_actions
        .iter()
        .map(|a| action_obs(&snapshot, a))
        .collect();
    let (probs, value) = agent.evaluate(&state_obs(&snapshot), &options);
    Ok(json!({
        "phase": snapshot.phase,
        "schema_version": snapshot.schema_version,
        "valid_actions": snapshot.valid_actions.len(),
        "probs": probs,
        "value": value,
    })
    .to_string())
}
