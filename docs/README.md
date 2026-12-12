# Documentation Index

- [Architecture](architecture.md): bridge contract, encoder, PPO + JEPA learner, rewards, curriculum.
- [Playbook](playbook.md): every in-game decision, what the bridge exposes and how it is applied.
- [Implemented work](implemented-work.md): status ledger, verified vs not yet verified.
- [Roadmap](roadmap.md): next steps.
- [AGENTS.md](../AGENTS.md): module ownership.

## Verification

```bash
source scripts/dev-env.sh   # macOS arm64
cargo fmt --check && cargo clippy --all-targets -- -D warnings
cargo llvm-cov --summary-only   # 100% lines and functions
dotnet build bridge/Sts2TasMod/Sts2TasMod.csproj -c Release   # Windows, needs the game's sts2.dll
dotnet test bridge/Sts2TasMod.Tests                          # any OS: Godot-free bridge logic
powershell -File scripts/tests/windows-launcher.tests.ps1   # Windows: desktop launcher request handling
powershell -File scripts/tests/windows-deploy.tests.ps1     # Windows: redeploy waits when the game relaunched early
```

Unit tests and the TCP e2e prove contracts and learning mechanics, not that a run clears. Live claims need the Windows
session evidence (godot.log, `models/status.json`, `models/runs.jsonl`).
