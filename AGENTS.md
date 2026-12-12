# AGENTS.md

## Communication

- 한국어로 짧게 답한다. 결과 먼저, 근거는 로그/응답 코드/실패 값 중심으로만 쓴다.
- 추측하지 않는다. 불확실하면 확인하고, 확인 못 한 내용은 확인 못 했다고 말한다.
- tool first. 긴 설명보다 실행, 검증, 결과를 우선한다.

## Work Rules

- 단일 사용 추상화, 미래 확장용 추상화, 의미 없는 wrapper는 만들지 않는다.
- 파일은 350~400줄 이하로 유지한다.
- 큰 함수에는 분기를 계속 쌓지 않는다.
- Functional Programming, SOLID, DRY, KISS, YAGNI, Clean Code principles, TDD를 따른다.
- 파일을 하나하나 생성하지 말고, 명령어를 사용 가능한 것은 사용해서 작업한다.
- test coverage를 100% 유지한다.
- test 진행후 전체 파일을 검토하여 누락된 부분이 있는지 확인한다.
- 코드를 수정한 후에는 documentat를 업데이트한다.
- 작업이 끝나면 PR commit & push 하고, comments에 `@codex review` + review 해야하는 사항들을 작성한다.
- test에는 e2e test를 포함한다.
- windows ssh 연결을 사용하여 테스트를 진행한다.

## Documentation

- 수정하거나 작성하기 전에 관련 영역 문서를 먼저 확인한다.
- 전체 문서 인덱스: `docs/README.md`
- 코드 수정 시 관련 문서도 업데이트한다.

## Module Ownership

- `src/snapshot.rs`: bridge snapshot contract, action slot validation, frame ordering.
- `src/encode.rs`: entity tokens and numeric observations (no hand-written card values).
- `src/model.rs`: tch actor-critic + JEPA network, EMA target encoder, save/load.
- `src/ppo.rs`: online masked PPO, GAE, JEPA loss, rollout buffer, persistence.
- `src/outcome.rs`: win/loss reward tracker.
- `src/curriculum.rs`: character rotation and per-character model directories.
- `src/transport.rs`: named pipe / TCP transport, command lines.
- `src/live.rs`: live play loop, status and run logs.
- `src/dataset.rs`: decision log (`frames.jsonl`) for offline evaluation; `examples/compare_encoders.rs` uses it.
- `src/cli.rs`: `play` and `smoke` commands.
- `bridge/Sts2TasMod/`: Harmony mod: snapshots (`SnapshotFactory`, `PlayerState`, `RunFlow`), learnable options
  (`SelectChoices`, `RoomChoices`, `PotionActions`), command apply (`CommandRunner`), menus (`MenuNav`, `CharacterPick`).
- `bridge/Sts2TasMod.Tests/`: xunit tests for Godot-free bridge logic (`ProceededScreens`, `RewardSync`, `RewardPlan`, `TreasurePlan`).
- `bridge/Sts2TelemetryBridge/`: fixture TCP `pipe-serve` producer.
- `scripts/windows-play.ps1`, `scripts/windows-watch.ps1`, `scripts/windows-launcher.ps1` (desktop-session game
  launcher), `scripts/windows-restart.ps1` (round end: redeploy + relaunch), `scripts/windows-deploy.ps1` (deploy retry): Windows live session; `scripts/dev-env.sh`: macOS libtorch.
- `.github/workflows/windows-exe.yml`: Windows fmt, clippy, tests, smoke, bridge fixture build.

## Project

- PR comment에는 `@codex review`, 문제, 원인, 수정 범위, 검증 결과, UI 변경 시 스크린샷을 포함한다.
