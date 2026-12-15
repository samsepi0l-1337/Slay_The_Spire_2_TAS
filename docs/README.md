# Documentation Index

- [Architecture](architecture.md): bridge contract, encoder, PPO + JEPA learner, rewards, curriculum.
- [Playbook](playbook.md): every in-game decision, what the bridge exposes and how it is applied.
- [Implemented work](implemented-work.md): status ledger, verified vs not yet verified.
- [Roadmap](roadmap.md): next steps.
- [Hygiene](hygiene.md) maps the entry points to tests, measurements and remaining manual checks.
- [AGENTS.md](../AGENTS.md) describes project conventions.

## Verification

```bash
source scripts/dev-env.sh   # macOS arm64
python3 scripts/check_repo.py --base main   # uses uv or an installed markdown-it-py==4.0.0
python3 scripts/tests/check_repo.py
cargo fmt --check && cargo clippy --all-targets -- -D warnings
cargo llvm-cov --summary-only --fail-under-lines 100 --fail-under-functions 100
cargo test --release --example compare_encoders
dotnet build bridge/Sts2TelemetryBridge/Sts2TelemetryBridge.csproj -c Release
python3 scripts/tests/fixture.py   # .NET 8 or DOTNET_ROLL_FORWARD=Major
dotnet build bridge/Sts2TasMod/Sts2TasMod.csproj -c Release   # Windows, needs the game's sts2.dll
dotnet test bridge/Sts2TasMod.Tests                          # any OS: Godot-free bridge logic
powershell -File scripts/tests/windows-launcher.tests.ps1   # Windows: desktop launcher request handling
powershell -File scripts/tests/windows-deploy.tests.ps1     # Windows: redeploy waits when the game relaunched early
```

The documentation check reads Markdown link destinations, including titled and reference links.
Production changes in src, examples, bridge projects and top-level PowerShell or shell scripts require a README
or docs update. Changes confined to tests and CI still receive file-length and index checks.

Unit tests and the TCP e2e prove contracts and learning mechanics, not that a run clears. Live claims need the Windows
session evidence (godot.log, `models/status.json`, `models/runs.jsonl`).
