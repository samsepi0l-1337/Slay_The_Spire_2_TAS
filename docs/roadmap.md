# Roadmap

1. Live-verify every new bridge option (shop, treasure, deck select, potions, rest) and fix bridge edge cases.
2. Investigate the Regent combat stall (`DEFEND_REGENT must be added to a CombatState`).
3. GPU training on Windows (`TORCH_CUDA_VERSION` libtorch) once rollouts are large enough to matter.
4. Use the JEPA predictor for latent lookahead when choosing map paths and shop purchases.
5. Ascension ladder per character after A0 clears.

## Acceptance boundary

Do not claim a character clears until `models/runs.jsonl` shows `cleared: true` for it and godot.log shows the victory.
