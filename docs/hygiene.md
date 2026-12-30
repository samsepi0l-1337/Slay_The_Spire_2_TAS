# Feature contract since 5a91ec3

Sources are the README, architecture, playbook, implementation ledger, exported Rust modules, bridge dispatch and Windows scripts.
The roadmap is future work. The Rust test names below are searchable prefixes. Live refers to the manual Windows checks
in the ledger. Wire tests end at command serialization. Godot applies commands in the live game.

| Entry point and feature | Verification (new coverage marked +) |
| --- | --- |
| cli::run, binary smoke --fixture (schema, option probabilities and value), invalid commands | binary_plays_over_tcp, cli_rejects, +seeded_smoke |
| play --transport, --connect-timeout, --model-dir, --characters, --execute, --until-clear, --cooldown, --delay, --max-steps, --rollout, --seed | binary_plays_over_tcp, cli_play_without, single_model_stops, live_loop_rotates |
| snapshot::{Snapshot, Action, Choice, Entity, Player, Enemy, Resources, Power, FrameReader, slot_key}, schema, extras, BOM, ordering | snapshot_outcome suite, validated_snapshots, frame_reader_accepts, +each_action_indexes, +every_supplied_target, +bom_and_bad_payloads, +duplicate_payload_fields |
| transport::{connect, frames, action_line, control_line}, TCP and named pipe | transport_lines, binary_plays_over_tcp, +named_pipe_receives on Windows |
| encode::{token, state_obs, action_token, action_obs}, fixed bags, upgrade, orbs, powers, intent, gold, target and type dimensions | encode_model suite, tokens_stay, validated_snapshots |
| model::{NetConfig, Encoder, Agent}, encode/target, logits, padded masks, evaluate, value, predictor, EMA, persistence | batched_logits, agent_scores, ema_moves, learner_updates |
| ppo::{Learner, PpoConfig, Decision, Transition, UpdateStats, gae, sample}, rollout, online PPO + JEPA, meta | ppo_curriculum suite, gae_is_cut, sample_never |
| outcome predicates, room rewards, RewardTracker, Outcome, victory, death, loading | tracker_scores, room_weights, reward_tracker_is, +all_short_run_traces |
| curriculum::{parse_characters, Curriculum, Stats}, five characters, fallback, per-character directories, clears | curriculum_parses, curriculum_keeps, locked_character |
| live::{run, should_command, LiveConfig, Summary}, cooldown, stalled/busy screens, status, runs, observe-only | live_e2e suite including should_command, stalled_screen, busy_combat, single_model |
| dataset::{Record, append, load}, rotation, torn writes, nonfatal IO | dataset suite including +append_recovers, unwritable_decision_log |
| compare_encoders frames.jsonl ... (finished runs, per-character holdout, flat/self-first MSE, three seeds) | +finished_runs_split, recorded replay below |
| Sts2TelemetryBridge bridge-smoke (default), pipe-serve --listen --fixture | +scripts/tests/fixture.py, test_smoke and test_pipe_serve |
| Sts2TasMod pipe, character request, menu, locked fallback, A0, game-over continue | live, locked_character, live_loop_rotates |
| combat play_card × target, end_turn, use_potion, queue, discard_potion | action_obs_tokens, busy_combat, live, +PotionUsesAreLockedPerInstanceForThreeSeconds |
| hand and pile selection, grid/preview confirm, card reward and deck skip | live, slot_keys, +selection_slots_preserve |
| rewards buttons and proceed on open/closed sets, retired screens | RewardSyncTests, RewardPlanTests, ProceededScreensTests, +RewardsRetireByInstanceAndTreasureWaitsForModels |
| map travel, event/Neow dialogue, choices | live, slot_keys |
| rest enabled choices, leave after proceed, shop purchases, removal, full potion slots, leave | live, action_obs_tokens, +RestExposesEnabledSlotsOrLeave, +ShopRequiresStockGoldAndSpaceForPotions |
| chest, pending holders, relics then leave | TreasurePlanTests, live relic unverified |
| Neow bundle, relic + skip, Crystal Sphere cells + confirm | bundle live, +selection_slots_preserve, live relic and sphere unverified |
| Windows play, agent, launcher, deploy retry, restart, watch, manual launch, signing and log inspection | windows-launcher.tests.ps1, windows-deploy.tests.ps1 (+relaunch counts, restart arguments, run-boundary wait), live desktop procedure in README |
| SnapshotFactory.Capture, CombatGate, CommandRunner.Apply: hand picks alone even before play or with a busy queue, empty-hand confirm | CombatGateTests, selection_slots_preserve, live picks |
| RunFlow.OutOfCombat / Apply: emit loading frames and drop room commands during travel, close a stranded map over a playable room | StrandedMapTests, Windows mod build |
| SnapshotFactory.Base via Capture and OutOfCombat, architect and victory flags, terminal screen | tracker_scores, all_short_run_traces, envelope replay below |
| RoomChoices.Treasure via RunFlow.Apply: open even on stale leave, wait for spawning, take by slot or proceed | TreasurePlanTests, Windows mod build |
| ScreenAdvance.TryWorld: wait during a chosen rest action, allow another choice after cancelled Smith | RestGateTests, DecisionTests |
| play --characters → live::run, Curriculum::resume_after: resume from runs.jsonl, wrap, ignore unknown character, recover and append after torn writes | curriculum_parses, +resume_after_preserves_rotation_and_stats, restarted_agent_continues |
| windows-restart.ps1 -WaitRunMinutes, Wait-RunBoundary: arm before closing, retry torn status, distinguish loading and won fights from run end, enforce timeout | windows-deploy.tests.ps1 (mock task and process, real status files) |
| Windows build workflow: lint, release, coverage and bridge jobs, source length, documentation links and production diff | scripts/tests/check_repo.py, scripts/check_repo.py --base 5a91ec3, hosted runs below |

No HTTP routes. Full test discovery uses cargo test -- --list, dotnet test bridge/Sts2TasMod.Tests --list-tests
and scripts/tests/*.tests.ps1. The playbook defines manual integration cases for the game-only interactions.

## Rounds 42–82 since 8bcc773

The table includes the earlier 5a91ec3–8bcc773 changes. The following checks cover the subsequent rounds through
146f8de and the fixes in this pass.

- CombatGateTests checks all eight phase, selection and queue combinations. Selection wins in all four cases.
  Only an idle play phase otherwise permits play. The slot range has length max(1, count) for every hand size.
  The test checks every emitted action and argument for sizes 0–64 and the range length at Int32.MaxValue.
  With an empty hand, 146f8de emitted a pick rejected by Rust smoke with `play_card hand_slot=0 out of range 0`.
  The serialized confirm choice now passes smoke with one legal action and probability 1. HandSelect handles it
  before ordinary reward dispatch.
- StrandedMapTests exhausts all 16 flag masks across the three time intervals separated by 5,000 and 15,000 ms,
  including adjacent ticks and Int64 extrema. Only open, idle, disabled travel over room choices can strand a map
  after the guard. That state excludes settling. At 15,000 ms both traveling states release commands.
- TreasurePlanTests checks 320 cases across both flags, counts 0–8 and Int32.MaxValue, and representatives of
  every slot class (absent, negative, in range, at or above count). The first two branches force open, then wait.
  Only a ready chest and an index in [0, count) allow taking a relic. The remaining cases proceed.
- RestGateTests already enumerates all four inputs. Only a prior choice with every button disabled waits.
- For rotation length n, a match at p implies 0 ≤ p < n. Taking (p + 1) modulo n stays in range. A miss skips
  the assignment, including for an empty list. The generated property covers repeated names, unknowns, varied
  starting positions and preservation of stats and order. With SILENT followed by a truncated character field,
  restarted_agent_continues reproduced IRONCLAD instead of DEFECT. It now verifies clean and torn restarts,
  broken UTF-8, a log with no complete rows and a separately parseable next write.
- On Windows an independent three-read model checked Wait-RunBoundary against all 512 traces over torn, absent,
  combat, loading, won fight, menu, game over and changed-counter samples. The result, reads and sleeps matched
  the first boundary or timeout. The existing deploy suite checks task order and the actual status-file reader.

### Differential replay against 146f8de

Temporary release harnesses used Windows recordings outside git. The Rust readers agreed on the last character,
next character and model directory for all 290 prefixes of runs.jsonl
(`2b93c651f9261b36c60ebce21822356f005b4da962d0a42fd4862371d6884542`).
The shared-model path now skips this read. Median full-log read time over three warm batches of 10,000 reads
on macOS was 10.24 µs before and 10.07 µs after.

The .NET harness used 17,900 combat, map, shop, rest and treasure rows from frames.jsonl. It projected phase,
hand length and map choice count onto game stand-ins. Map open and enabled flags came from map phase and
available nodes. Both versions agreed on map visibility and 107,400 travel locks at six simulated elapsed times.
All 71,600 serialized base envelopes matched with a fixed timestamp and all architect/victory pairs.
Forcing hand selection matched all 15,120 nonempty hand projections. The 487 empty projections exercised the
confirm fix. These are simulated selection states. The recording does not identify active hand selection.

On macOS the median of three warm batches of 1,790,000 travel lock checks fell from 25.82 to 4.92 ms with
direct property access. This measures the predicate on stand-ins. Windows compiled the mod against copied
game assemblies. Each frame now shares a single victory result between both flags. Production changes total
57 added and 66 removed lines. Live button timing, map closure and treasure interactions remain manual checks.

## Earlier replay and size

The Windows replay used an isolated copy of frames.jsonl, SHA-256
`ee670a1185246e2c1e8bcc2a9ea618f244fb0b52f74a281f51188582886acaa8`.
It contains 2,099 decisions (1,303 combat, 448 event, 209 card_reward, 105 map, 21 shop, 13 rest).
The data stays outside git. The baseline was 5a91ec3. Both builds used release mode, CPU, seed 7 and one torch thread.

- Load the log, wrap each snapshot with its row index as sequence, accept in order, encode state and all options,
  evaluate, then submit the first 128 logged choices and rewards four times with current-policy log probabilities
  and the following state. The serialized Rust debug output of snapshots, observations, policy/value and four
  UpdateStats had SHA-256 `295e04b5450dc6f8fef096a8b97ba7a0206ed570b8cab0d3b02e06d7dd77fea8`
  in both builds and all three post-QA runs. This covers byte-delimited log reading, frame decoding, slot lookup, token hashing,
  fixed-size bag assembly and shared network helpers. The seeded smoke fixture also matched. CLI smoke normally
  initializes random weights, so seeded_smoke checks the saved CPU output with 1e-5 tolerance.
- compare_encoders on the same file returned 19 completed runs, 1,441 train / 175 test, mean baseline 0.7729.
  Both builds printed the same six MSEs. Flat was 0.3615447283, 0.5613473058, 0.3362011015.
  Self-first was 0.5236918926, 0.4179107547, 0.3581997156. The example now shares MLP construction,
  masked mean pooling and state tensor packing with the agent.
- A temporary .NET harness compiled the original action, shop, rest and lock code from git with recorded data
  replacing game objects. The new helpers matched 8,005 serialized actions, 26 rest and 42 shop plans
  (both proceed/space flags), and 16,792 potion lock lookups (eight identities, simulated 500 ms ticks).
  This exercises the decision code independently of rendering, callback timing and actual purchases.
- Caller search found only the declaration of internal CharacterPick.Current. Removed it and the duplicate menu,
  event, room, potion and combat action constructors. Public mod entry points remain available, including
  ModEntry.Initialize, CombatStateChangedPatch.Postfix, PipeHub.Start/StartHeartbeat/Publish, MainThread.Run,
  SnapshotFactory.Capture/ReadIntPublic, RunFlow.OutOfCombat/Apply, CommandRunner.Apply, ScreenAdvance.TryWorld/
  InWorldRoom/WorldPhase and PatchPoints.AssertPresent/Describe. The Windows build checks linkage. Manual checks
  in the playbook cover dispatch. ReadIntPublic, WorldPhase and Describe have no in-tree runtime test.

First-party physical source lines (.rs, .cs, .ps1, .py, .sh, excluding vendor and build outputs) changed from
7,138 to 7,785. Production fell from 5,596 to 5,527 (Rust 1,862 to 1,874, bridge 3,301 to 3,266,
example 245 to 199, scripts 188). Tests including the example's cfg(test) declaration grew from 1,542 to 2,185.
The source and documentation checker adds 73 lines.

## Invariants and historical regressions

- A frame can advance last_sequence only at the single assignment after schema, action and strictly greater
  sequence checks. By induction a rejected frame leaves the accepted prefix intact. Generated sequence tests
  and BOM/corrupt retries cover the induction step, including PowerShell fixtures (91cd385). At 239ded8 an
  unpaired surrogate in the ignored seed field exposed four actions and consumed the sequence. Parsing
  the entire payload into Value first validates unknown fields and preserves last-key-wins behavior.
  corrupt_ignored_payload_values checks both surrogates, nested values, overflow and same-sequence recovery.
- Each primary index must convert to usize and be below its own length. Validation and choice lookup now
  use the same slices. The independent slot table checks all eight indexed actions at -1 through 8 and i64
  extrema. A counterexample on 5a91ec3 was end_turn with zero enemies and target_slot = i64::MIN, accepted
  due to an early return. Every supplied target now goes through the bounds check, including leave_room.
- For finite nonnegative probabilities of positive mass the running draw starts nonnegative. Subtraction
  occurs only when draw >= p. A zero cannot pass the strict comparison, and the fallback is the last
  positive entry (215344f). Generated ragged sets check zero padded mass and unit legal mass. Inference
  constructs logits only for the supplied legal actions. The sampler property includes an exact zero draw.
- With |reward|, |value|, |next value| <= 2, |delta| <= 5.98. Backwards induction bounds |advantage|
  by 5.98 / (1 - 0.99 × 0.95), allowing f32 rounding. A done flag zeros both future factors.
  gae_is_cut checks this bound, return identity and suffix independence.
- For a nonempty rotation, finish maps i to (i+1) mod length. Retarget either finds an existing index or
  appends the character and its stats before lookup. Induction preserves all requested names and index
  validity. curriculum_keeps tests generated operation traces including locked fallbacks (c030d23, 4aadd42).
- all_short_run_traces checks all 7^5 traces against a five-state model (over, travelling, three room weights).
  Loading is an identity. Victory and death reset to over, where a new map or combat is required to score again.
- f15edc8, f22f829, 4932ca3 and 804d877 are covered by DecisionTests. Two value-equal potion instances are
  checked at every millisecond through 8,999. Rest uses all 512 enabled-mask/proceed combinations, shop
  all 16 stock/gold/type/space combinations (6c06a13). All 256 retired/visible masks exercise screen selection,
  reward availability, pending relics and leave. A closed reward set always permits proceed.
- A torn multibyte character caused load to stop before the following good row (fc45213). The minimized
  regression was a one-byte prefix of a four-byte code point, yielding zero rows instead of one. Reading
  byte-delimited rows isolates parse errors. The test covers every interior split of 2-, 3- and 4-byte symbols.
  At 239ded8 an invalid byte in an ignored field produced choices [1, 2]. invalid_utf8_in_ignored_field
  checks that UTF-8 validation of each row gives [2].
  Rotation replaces a previous backup (b9067dc). Generated interrupted runs check holdout identity and
  discounted returns for two characters (3f400d9). Deployment tests generate 0–16 relaunches (5a4d7d7)
  and eight character-list/path combinations (40f0d0c).
- The two non-merge fix/bug subjects reachable from the baseline are f15edc8 and f28b1e3. Python OCR was
  removed in 92e0588. With full git history run
  `uv run --no-project --python 3.14.5 --with pillow python scripts/tests/historical_ocr.py`.
  It reads the original Python modules from f28b1e3 and checks 36 menu fragment permutations, three continue
  aliases (91cd385), two capture failures and the interpreter pin. Running against f28b1e3^ raised
  `ValueError: unknown OCR screen layout`. The archived Python packaging smoke in 8de90e0 exercised
  training in a frozen executable. Current binary_plays_over_tcp runs the Rust binary through an update.

## Agent instruction audit

The repository has one agent instruction file. The module listing duplicated the exports, project includes,
workflow and feature table above. PR comment instructions were consolidated. Operational rules for review,
Windows SSH, reading documentation and Korean reporting remain in AGENTS.md.

| Removed claim | Replacement and failure evidence |
| --- | --- |
| 350–400 line guideline | scripts/check_repo.py enforces a 400-line ceiling on first-party source, workflows and Markdown. On 82824c6 it reported tests/test_core_runtime.py 427 and tests/test_live.py 404. |
| Maintain the documentation index | The same check resolves local Markdown link tokens and requires every docs page to be linked. On 92e0588 it reported missing docs/playbook.md. test_only_rendered_links_count exercises comments, code, images, references and titles. |
| Update documentation with code (twice) | The PR check compares production paths with the first parent. Against 92e0588^ at 92e0588 it requested an update to README.md or docs/. test_documentation_required_only_for_production_changes covers the test and CI exceptions. Relevance is reviewed by a person. |
| 100% coverage | Windows cargo llvm-cov gates Rust crate lines and functions at 100%. Baseline failed with 1,164/1,170 Windows lines and 1,157/1,162 macOS. The pipe success path now runs on Windows. Sharing the same vector iterator type across live-loop scenarios resolves five missed lines in LLVM's per-instantiation accounting. |
| Include e2e | Existing cargo test --release runs binary_plays_over_tcp. The bridge job additionally runs both fixture commands and checks three TCP frames. |

At e219c3a, extending only the inline example property's input range from 5..21 to 5..22 triggered the
documentation requirement. The example now imports that property from tests/examples/compare_encoders.rs.
test_example_property_change_needs_docs_only_with_implementation checks that editing the property alone
passes and editing the implementation in the same diff requires documentation.

Coverage percentages refer to Rust crate lines and functions. Bridge, scripts and the offline example use separate suites.

## Timing

Median [minimum, maximum] of three runs. Local measurements used warm builds, excluding warmup runs.
Windows SSH used a Ryzen 7 5800X (16 logical CPUs), Rust 1.100.1 and .NET SDK 10.0.404.
Uptime uses days + hh:mm:ss since boot and Win32_Processor.LoadPercentage at sample start.

| Work | Baseline | Candidate |
| --- | --- | --- |
| Parse 2,099 frames, ms | 58.47 [58.47, 65.53] | 55.41 [53.59, 56.79] |
| Encode states and actions, ms | 16.26 [15.80, 16.62] | 8.22 [8.08, 8.31] |
| Evaluate policies and values, ms | 619.63 [618.98, 649.63] | 558.67 [553.26, 570.21] |
| 128 transitions including evaluation, update and save, ms | 243.72 [242.10, 248.02] | 228.23 [221.13, 228.82] |
| Same original Windows repo check, s | 28.89 [28.14, 28.98] | 27.83 [27.55, 30.55] |
| Full repo check including added tests and documentation check, s | 28.89 [28.14, 28.98] | 37.55 [37.10, 40.42] |
| Hosted Windows workflow, s | 368 [352, 398] | 232 [226, 252] |
| Original Windows CI commands in sequence, local at 239ded8, s | 14.03 [13.83, 14.17] | 13.82 [13.36, 15.19] |
| Expanded Windows CI commands in parallel, local at 239ded8, s | — | 24.71 [24.37, 32.17] |

- Replay samples averaged 15 parse, 60 encode, two evaluation and three rollout passes per process.
  Before 5d 04:03:42/44%, 04:03:49/29%, 04:03:57/42%. After 5d 05:36:39/21%, 05:36:46/23%, 05:36:53/19%.
  The earlier 20.90 ms parser skipped validation and was reverted. The current difference is within spread.
  Encoding improved beyond the spreads. Lower CPU load may explain the evaluation and update timings.
- Original repo check ran fmt, clippy, llvm-cov, Release mod build, debug xUnit and both PowerShell scripts.
  The mod used copies of the installed game assemblies in an isolated deployment directory. New checks include
  the offline split test, fixture build and TCP exercise, source/index validation and scripts/tests/check_repo.py.
  Before (5a91ec3) 5d 04:12:54/26%, 04:13:24/43%, 04:13:54/31%. After (85dfb68) 5d 05:41:56/26%,
  05:42:38/26%, 05:43:16/31%. The original command timings overlap. All three expanded checks finished under 300 s.
- Local Windows CI used warm Cargo artifacts and one host, with four concurrent command groups after the split.
  Before 5d 04:27:45/37%, 04:28:01/26%, 04:28:16/37%. After 5d 04:48:27/38%, 04:48:42/24%, 04:48:58/37%
  for the original sequence (within spread), 04:44:15/40%, 04:44:41/28%, 04:45:14/28% for the expanded suite.
- The 12-core Mac was heavily loaded throughout. Its Rust checks took 39.22 [33.84, 41.79] seconds before and
  84.06 [79.00, 89.93] at 239ded8. Uptime and one-minute load before were 15d 09:23/132.41, 09:24/118.11,
  09:24/117.78 and after 15d 10:05/68.22, 10:07/66.19, 10:08/61.36. These timings are inconclusive.

### Hosted Windows CI

Elapsed seconds span run_started_at through updated_at, including the final windows check.
Historical PR runs 49070539365 (804d877), 48977837422 (4932ca3) and 48971452269 (8ca2b4a) took
398, 352 and 368 seconds. Format/lint took 127, 105 and 116 seconds, release tests 186, 171 and 171,
and smoke 28, 26 and 27. The historical runners lack load measurements, so the speedup is unproven.

All three dispatches at 85dfb68 passed under 300 seconds. Release was the longest job each time.
Each job cell gives elapsed seconds and runner uptime (mm:ss) / CPU at job start.

| Run | Total (s) | Release | Coverage | Lint | Bridge |
| --- | ---: | --- | --- | --- | --- |
| 49639283925 | 232 | 220 (05:45/30%) | 171 (03:29/49%) | 154 (01:57/34%) | 63 (06:17/19%) |
| 49639372834 | 226 | 214 (03:00/31%) | 210 (05:06/26%) | 185 (08:21/19%) | 63 (07:30/9%) |
| 49639410937 | 252 | 239 (02:12/14%) | 189 (04:43/7%) | 142 (05:05/30%) | 67 (06:16/35%) |
