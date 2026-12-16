# Implementation Ledger

## Done (verified by tests)

- [x] Rust crate replaces the Python stack (tch 0.27 / libtorch 2.15.0).
- [x] Snapshot contract with fail-closed validation and frame ordering (`src/snapshot.rs`).
- [x] Entity-token encoder: cards/relics/potions/powers/enemies/choices are ids only (`src/encode.rs`).
- [x] Masked actor-critic + JEPA (EMA target) network, deep MLPs (`src/model.rs`).
- [x] Online PPO with GAE, saves after every update (`src/ppo.rs`).
- [x] Win/loss reward tracker (`src/outcome.rs`).
- [x] Per-character curriculum and model directories (`src/curriculum.rs`).
- [x] Live loop, status/run logs, TCP + Windows named pipe transport, CLI `play`/`smoke`.
- [x] e2e: real binary plays over TCP against a bridge stand-in; in-process two-character run with rotation and updates.
- [x] Property tests (`tests/properties.rs`, proptest): sampler, GAE terminal cut, curriculum rotation (locked
  requests kept), reward tracker (loading-transparent, one terminal outcome per run), snapshot slot validation and
  encoder shapes, frame ordering, token range, batched vs per-state logits. Found and fixed: a zero draw picked a
  zero-probability option. Godot-free decision tests cover potion locks, rest, shop, rewards and treasure.
- [x] Rust crate coverage reaches 100% lines and functions on macOS and Windows. See the [replay and checks](hygiene.md).

## Done (bridge, compiled on Windows against v0.111.1)

- [x] Character target over the pipe; `extras.character`.
- [x] Raw observations: card ids (+upgraded), real enemy intents/intent damage/powers, player powers, relics, potions,
      deck, orbs, stars, Osty hp, room type, ascension, real out-of-combat hp/gold.
- [x] Learnable options: map node types, card reward picks + skip, deck-select targets (removal/upgrade/transform) + skip,
      reward buttons + proceed, rest options, shop purchases, treasure chest/relics, potion use/discard, `leave_room`.
- [x] Clear detection limited to `victory` / `act3_boss_cleared`.

## Verified on the live game (Windows, v0.111.1)

- [x] Agent runs from `scripts/windows-play.ps1`, updates weights online (`models/ironclad/meta.json`: 3 updates, 340 transitions).
- [x] Run end → `runs.jsonl` entry → character rotation (IRONCLAD death floor 3 → SILENT embark).
- [x] Card reward pick (`select card 0 BLOOD_WALL`), reward buttons + proceed, Neow deck select, map node choice, potion use.
- [x] Fixed live stalls: duplicate map travel (two combats, `X must be added to a CombatState`), Headbutt-style in-combat
      selection, Neow `NChooseACardSelectionScreen` not recognised.

## Not yet verified / known issues

- [x] Shop purchase live (`shop buy 11 ... cost=77`, inventory close + leave) and card removal (`CARD_REMOVAL cost=75` →
      `NDeckCardSelectScreen` → `select card 7 DEFEND_SILENT` → `grid confirm` → `chose cards [DEFEND_SILENT]`).
- [x] Rest option live (`apply choose_rest_option slot=0` → `rest button RestSiteButton` → `leave_room` → `rest proceed`).
- [x] Potion discard live (`discard potion BLOOD_POTION` in a shop with full slots).
- [ ] Treasure relic in a live session.
- [ ] Any character clearing Act 3.
- [x] Bridge fixes verified live (rounds 12–13, ~20 min, 7 embarks):
  - Potion lock: 9 uses, 0 duplicate sends (`already pending` 0).
  - `not currently viewing any reward set`: 0 (29 reward claims, 17 proceeds).
  - Ascension 0 on every embark (`Ascension: 10` 0 times).
  - Requested character embarks in order: IRONCLAD → SILENT → DEFECT → REGENT → NECROBINDER.
  - Neow pack pick (`pick bundle 1 CLOAK_AND_DAGGER+PREDATOR+SPEEDSTER` → `pick confirm`).
  - In-combat pile select confirm (`chose cards [DEFEND_SILENT,DEFEND_SILENT]` → `select confirm`).
  - Shop potions bought only with a free slot (`ENERGY_POTION`, `SPEED_POTION`, `STAR_POTION`); rest → `rest proceed`.
- [ ] Not seen live yet: Neow relic choice (`NChooseARelicSelection`).
- [x] Round 12 queue gate (combat actions only once `ActionQueueSet` drains; in-hand selection exempt, also before the play phase: round 54 `CombatGate`) and round 20
      proceeded-rewards guard verified live (round 24, game started 18:29 with the 18:26 build): 82 card plays, 2 in-hand
      selections, 11 reward claims, 8 proceeds; `command failed`, `Canceled`, `EnergyCostTooHigh`,
      `hand_slot out of range`, `not currently viewing` and `[ERROR]` all 0 (before: 5–9 stale-frame failures per round).
