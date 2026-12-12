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
  zero-probability option. Bridge (C#) fixes need the game's Godot types and are not property-tested.
- [x] Coverage: 100% lines and functions (`cargo llvm-cov`), clippy `-D warnings` clean.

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
- [ ] Bridge fixes below are written but not yet built or run live (Windows host offline):
  - `use_potion` resent before `IsQueued` flips → `PotionActions` 3 s per-potion lock (not offered, not re-applied).
  - `not currently viewing any reward set` (log: `rewards proceed` → `map` → ERROR → `claim reward 1 potion`) →
    `SelectChoices.LiveRewardsScreen` hides the screen we proceeded from while it animates out.
  - Neow pack (`NChooseABundleSelectionScreen`, 48 stuck overlay hits) and relic choice (`NChooseARelicSelection`) only
    offered `proceed`, so a human had to click → pack/relic picks as choices (AutoSlay handlers).
  - Runs embarked at Ascension 10 (profile preference) → character select forces Ascension 0.
  - DEFECT/REGENT/NECROBINDER runs embarked as IRONCLAD (`Embarking IRONCLAD` logged before `character DEFECT`): the
    select flag survived the previous embark → `MenuNav` selects per screen visit and target before embarking.
    Runs that still differ are learned as the played character (`Curriculum::retarget`, request kept in rotation).
  - In-combat pile select (`NCombatPileCardSelectScreen`) toggled one card for 10 min → `confirm` choice; agent stops
    learning after 50 identical decisions (`STALL_LIMIT`, Rust, tested).
  - Shop potions offered with full slots (bought nothing twice) → only with a free slot.
  - Rest site offered `leave_room` before any option, which actually ran HEAL → options until proceed unlocks, then only
    `leave_room`.
