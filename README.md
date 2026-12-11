# StS2 TAS

Single-player, local research agent that learns to clear Slay the Spire 2 with every character by playing it.

```text
Slay the Spire 2 (Godot/.NET)
  └─ bridge/Sts2TasMod  (C# Harmony mod, named pipe `sts2-tas`)
        ├─ emits snapshots: raw ids + observations, legal options for the current decision
        └─ applies the chosen option through game APIs (no raw mouse coordinates)
  └─ sts2-tas (Rust, tch/libtorch)
        ├─ masked PPO actor-critic over the legal options
        ├─ JEPA latent world-model loss (EMA target encoder)
        └─ online updates while playing, one model per character
```

Cards, relics, potions, powers, enemies, map nodes, rest options and shop entries are only id tokens the network embeds.
No hand-written card damage/block or heuristics: the reward is win/loss (combat win +1/elite +2/boss +3, death −1, run clear +10).

## Commands

```bash
source scripts/dev-env.sh          # macOS arm64 only: libtorch from a PyTorch 2.15.0 wheel
cargo test                         # unit + e2e (TCP bridge stand-in, real binary)
cargo llvm-cov --summary-only      # line/function coverage
cargo run -- smoke --fixture data/fixtures/telemetry-combat.json
cargo run --release -- play --transport pipe:sts2-tas --model-dir models --characters all --execute
```

On Windows `scripts/windows-play.ps1 -Characters all` builds, signs and deploys the mod, launches the game and starts the
agent. When the game cannot be launched remotely (interactive tasks fail with `0xC0000142`), add `-ManualLaunch`: it
waits for the game to be closed, deploys, then waits for it to be started by hand. `scripts/windows-watch.ps1` prints status, recent runs and mod log lines. `tch` downloads libtorch 2.15.0 on Windows.

## Safety

Single-player local research only. Do not use it for online co-op, leaderboards, matchmaking, anti-cheat bypass, memory
writes or result mutation. Without `--execute` the agent only observes.

See [docs/README.md](docs/README.md) for architecture, the decision playbook and status.
