//! Slay the Spire 2 single-player local research agent.
//! The C# Harmony mod (`bridge/Sts2TasMod`) streams snapshots and applies chosen options; this crate
//! learns online with masked PPO plus a JEPA latent world-model loss while the game is played.

pub mod cli;
pub mod curriculum;
pub mod dataset;
pub mod encode;
pub mod live;
pub mod model;
pub mod outcome;
pub mod ppo;
pub mod snapshot;
pub mod transport;
