# mris_volmask, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_volmask.cpp | same | `mris_volmask subj other` |

## Options (13 of 13)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mris_volmask.cpp:380 | same | `mris_volmask --help` |
| `--usage` | mris_volmask.cpp:382 | same | `mris_volmask --usage` |
| `--aseg_name` (word) | mris_volmask.cpp:392 | same | `mris_volmask --aseg_name aseg.presurf subj` |
| `--out_root` (word) | mris_volmask.cpp:396 | same | `mris_volmask --edit_aseg --aseg_name aseg.presurf --out_root x subj` |
| `--cap_distance` (float) | mris_volmask.cpp:422 | same | `mris_volmask --save_distance --cap_distance 0.7 subj` |
| `--save_distance` | mris_volmask.cpp:427 | same | `mris_volmask --save_distance subj` |
| `--lh-only` | mris_volmask.cpp:432 | same | `mris_volmask --edit_aseg --lh-only subj` |
| `--rh-only` | mris_volmask.cpp:433 | same | `mris_volmask --edit_aseg --rh-only subj` |
| `--parallel` | mris_volmask.cpp:434 | same | `mris_volmask --save_distance --cap_distance 3.0 --parallel subj` |
| `--verbose` | mris_volmask.cpp:435 | same | `mris_volmask --verbose subj other` |
| `--edit_aseg` | mris_volmask.cpp:436 | same | `mris_volmask --edit_aseg subj` |
| `--save_ribbon` | mris_volmask.cpp:441 | same | `mris_volmask subj --save_ribbon` |
| `--sd` (word) | mris_volmask.cpp:446 | same | `mris_volmask --sd case subj` |
