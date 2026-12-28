# mri_robust_register against moves that are known

FS-1062: with `--subsample`, FreeSurfer's registration forms its equations with the positions of the half-size grid. `known.py` turns, moves,
shades and disturbs four recorded heads by known amounts (28 moves) and measures how far the result is from the known move, as
FreeSurfer does it and corrected (2026-12-27, the clean room of CRT's relay 16):

| | mean distance left | median |
|---|---:|---:|
| as FreeSurfer (`--subsample 200` and `128`) | 0.1015 mm | 0.0797 mm |
| corrected (the default) | 0.0598 mm | 0.0574 mm |
| without subsampling | 0.0604 mm | 0.0594 mm |

The correction is nearer in 19 of 28 (by head 3, 5, 7 and 4 of 7).

    scripts/orchestration/boxed.sh 14 python -P validation/investigations/robust-known-moves/known.py <workspace> <larmorx> <output folder>
