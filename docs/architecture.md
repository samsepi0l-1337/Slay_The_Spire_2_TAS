# Architecture

## 1. Bridge contract (`bridge/Sts2TasMod`, game v0.111.1)

The Harmony mod listens on `\\.\pipe\sts2-tas`. Each line it writes is `{"sequence": n, "payload": Snapshot}`; each line it
reads is either `{"action": {"action_type", "args"}}` or `{"character": "SILENT"}` (target for the next character select).

Snapshot (`schema_version` 1, `src/snapshot.rs`):

| Field | Content |
| --- | --- |
| `phase` | `combat`, `map`, `event`, `card_reward`, `rest`, `shop`, `treasure`, `terminal`, `menu` |
| `player` | hp, max_hp, energy, max_energy, block, gold, character, powers `{id, amount}`, resources `{stars, orb_slots, orbs, osty_hp}` |
| `deck`, `hand`, `draw_pile`, `discard_pile`, `exhaust_pile` | cards as `{id, upgraded}` only |
| `enemies` | `{id, hp, max_hp, block, intent, intent_damage, powers}` from `Monster.NextMove.Intents` / `AttackIntent.GetTotalDamage` |
| `relics`, `potions` | `{id}` / `{id, target}` |
| `map_choices` | travelable nodes `{kind: monster/elite/boss/rest_site/shop/treasure/unknown/ancient, row, col}` |
| `reward_choices` | card reward cards + skip, deck-select cards (remove/upgrade/transform) + skip, reward buttons + proceed, treasure chest/relics (`leave_room` only once nothing is left to take; any command opens an unopened chest, since proceeding first leaves the map with travel disabled) |
| `rest_choices`, `shop_choices`, `event_choices` | rest options `{id, enabled}`, shop entries `{kind, id, cost, stocked, affordable}`, event buttons |
| `valid_actions` | legal options for this decision |
| `extras` | `ui`, `room` (monster/elite/boss/...), `ascension`, `character`, `victory`, `act3_boss_cleared`, `loading` |

Action types: `play_card`, `end_turn`, `use_potion`, `discard_potion`, `choose_map_node`, `choose_reward`,
`choose_event_option`, `choose_rest_option`, `shop_buy`, `leave_room`. Slots are validated against the lists above; corrupt,
duplicate and out-of-order frames are dropped (fail closed).

## 2. Encoder (`src/encode.rs`)

- Entity tokens: FNV-1a of `kind:id` into 8192 buckets. Upgraded cards get their own token (`ID+`).
- 8 bags × 48 tokens, mean-pooled embeddings: hand, deck, relics, potions, enemies+intents, player powers (+amount bucket),
  enemy powers, context (character, room, screen, orbs). Deck and relic bags carry the effect of earlier choices.
- 34 numeric observations (hp, energy, stars, orb slots, Osty hp, gold, floor, act, ascension, enemy hp/block, incoming
  damage, pile sizes, phase one-hot). No card values.
- Option features: action type one-hot, slots, target hp/block/intent damage, price and price/gold, enabled flag, plus the
  option's entity token (played card, map node kind, reward/shop/rest id, potion id).

## 3. Learner (`src/model.rs`, `src/ppo.rs`)

- Encoder: embeddings + numerics → 3×256 ReLU MLP → z (128).
- Policy: 3×256 MLP over `[z, option features, option embedding]` → one logit per legal option; softmax over legal options only.
- Value: 2×256 MLP on z.
- JEPA: predictor `g(z, option)` → EMA target encoder `f̄(s')` (τ = 0.99), latent MSE.
- Loss: clipped PPO (ε 0.2) + 0.5·value − 0.01·entropy + 0.5·JEPA, Adam 3e-4, grad-norm 0.5, GAE (γ 0.99, λ 0.95).
- Online: every 128 transitions (and at each run end) the weights update in place and are saved
  (`models/<character>/agent.safetensors`, `target.safetensors`, `meta.json`).
- Each epoch is one batched pass: option sets are padded to the widest state and masked (−1e9 logits), so a 128-step
  update is a constant number of kernels (Mac CPU: 2.5–3.7 s per-transition loop → 0.09–0.49 s). `act` is ~0.2 ms; live
  wall time is dominated by `--delay` (0.5 s) and game animations, not by the learner.
- Sampling never returns a zero-probability option (property-tested).
- Every learned transition is logged as the raw snapshot + chosen option + reward + done (`models/frames.jsonl`,
  rotated at 256 MB, `src/dataset.rs`) so encoders can be compared offline on the same play:
  `cargo run --release --example compare_encoders -- models/frames.jsonl` trains the production (flat) encoder and a
  self-first variant (character/deck/relics/potions/player numerics encoded before hand/enemies/powers) to predict
  discounted returns and prints held-out MSE over three seeds.

## 4. Rewards (`src/outcome.rs`)

Win/loss only. Combat win +1 (elite +2, boss +3) when combat ends alive, death −1, run clear (`victory` or
`act3_boss_cleared`) +10. A stateful tracker ignores loading frames and leftover game-over screens so nothing is dropped or
double counted.

## 5. Live loop and curriculum (`src/live.rs`, `src/curriculum.rs`)

Commands are sent only on decision frames (not loading/menu/terminal) with a cooldown for repeated identical screens.
After 50 identical consecutive decision frames the game is treated as stuck: commands continue, but those transitions
are not learned (`stalled` in `status.json`).
`--characters all` rotates IRONCLAD → SILENT → DEFECT → REGENT → NECROBINDER after every finished run, each with its own
model directory. On restart the agent skips torn JSON and UTF-8 rows in `runs.jsonl` and resumes after the newest
complete run's character. An unknown character keeps the initial rotation. Each new run starts on a fresh log line.
If the game plays a different character (a locked request falls back to IRONCLAD), the run is
learned and counted under the played character; the request stays in the rotation and is retried; `--until-clear` stops once every requested character has cleared. `models/status.json` and
`models/runs.jsonl` record progress.
