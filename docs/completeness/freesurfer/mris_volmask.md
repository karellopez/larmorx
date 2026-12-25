# mris_volmask, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mris_volmask.cpp | same | `mris_volmask subj other` | long: more than 120 s |

## Options (24 of 24)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--version` | mris_volmask.cpp:178 | same | `mris_volmask --version subj` | yes |
| `-version` | mris_volmask.cpp:178 | same | `mris_volmask -version subj` | yes |
| `--all-info` | mris_volmask.cpp:178 | same | `mris_volmask --all-info` | yes |
| `-all-info` | mris_volmask.cpp:178 | same | `mris_volmask -all-info` | yes |
| `--help` | mris_volmask.cpp:380 | same | `mris_volmask --help` | yes |
| `--usage` | mris_volmask.cpp:382 | same | `mris_volmask --usage` | yes |
| `--surf_white` (word) | mris_volmask.cpp:384 | same | `mris_volmask --surf_white onlyleft --lh-only subj` | yes |
| `--surf_pial` (word) | mris_volmask.cpp:388 | same | `mris_volmask --surf_white partw --surf_pial partp --save_distance subj` | long: more than 120 s |
| `--aseg_name` (word) | mris_volmask.cpp:392 | same | `mris_volmask --aseg_name aseg.presurf subj` | long: more than 120 s |
| `--out_root` (word) | mris_volmask.cpp:396 | same | `mris_volmask --edit_aseg --aseg_name aseg.presurf --out_root x subj` | yes |
| `--label_background` (int) | mris_volmask.cpp:402 | same | `mris_volmask --label_background 1 --edit_aseg subj` | yes |
| `--label_left_white` (int) | mris_volmask.cpp:406 | same | `mris_volmask --label_left_white 0 subj` | long: more than 120 s |
| `--label_left_ribbon` (int) | mris_volmask.cpp:410 | same | `mris_volmask --label_left_white 2 --label_left_ribbon 3 --label_right_white 41 --label_right_ribbon 42 subj` | long: more than 120 s |
| `--label_right_white` (int) | mris_volmask.cpp:414 | same | `mris_volmask --label_left_white x7 --label_right_white 7x subj` | long: more than 120 s |
| `--label_right_ribbon` (int) | mris_volmask.cpp:418 | same | `mris_volmask --label_left_white 2 --label_left_ribbon 3 --label_right_white 41 --label_right_ribbon 42 subj` | long: more than 120 s |
| `--cap_distance` (float) | mris_volmask.cpp:422 | same | `mris_volmask --save_distance --cap_distance 0.7 subj` | long: more than 120 s |
| `--save_distance` | mris_volmask.cpp:427 | same | `mris_volmask --save_distance subj` | long: more than 120 s |
| `--lh-only` | mris_volmask.cpp:432 | same | `mris_volmask --edit_aseg --lh-only subj` | yes |
| `--rh-only` | mris_volmask.cpp:433 | same | `mris_volmask --edit_aseg --rh-only subj` | yes |
| `--parallel` | mris_volmask.cpp:434 | same | `mris_volmask --save_distance --cap_distance 3.0 --parallel subj` | yes: `mris_volmask --lh-only --parallel --save_ribbon subj` |
| `--verbose` | mris_volmask.cpp:435 | same | `mris_volmask --verbose subj other` | long: more than 120 s |
| `--edit_aseg` | mris_volmask.cpp:436 | same | `mris_volmask --edit_aseg subj` | yes |
| `--save_ribbon` | mris_volmask.cpp:441 | same | `mris_volmask subj --save_ribbon` | long: more than 120 s |
| `--sd` (word) | mris_volmask.cpp:446 | same | `mris_volmask --sd case subj` | long: more than 120 s |
