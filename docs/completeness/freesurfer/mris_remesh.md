# mris_remesh, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_remesh.cpp | same | `mris_remesh --edge-len 1.7 -i lh.cube -o o13` |

## Options (9 of 9)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-i` (word) | mris_remesh.cpp:13 | same | `mris_remesh --edge-len 1.7 -i lh.cube -o o13` |
| `--input` (word) | mris_remesh.cpp:13 | same | `mris_remesh --remesh --iters 3 --input lh.cube --output o1` |
| `-o` (word) | mris_remesh.cpp:14 | same | `mris_remesh --edge-len 1.7 -i lh.cube -o o13` |
| `--output` (word) | mris_remesh.cpp:14 | same | `mris_remesh --remesh --iters 3 --input lh.cube --output o1` |
| `--remesh` | mris_remesh.cpp:16 | same | `mris_remesh --remesh -i lh.cube -o o4` |
| `--nvert` (int) | mris_remesh.cpp:17 | same | `mris_remesh --nvert 300 -i lh.cube -o o7` |
| `--edge-len` (float) | mris_remesh.cpp:18 | same | `mris_remesh --edge-len 1.7 -i lh.cube -o o13` |
| `--desired-face-area` (float) | mris_remesh.cpp:19 | same | `mris_remesh --desired-face-area 0.8 --iters 2 -i lh.cube -o o16` |
| `--iters` (int) | mris_remesh.cpp:21 | same | `mris_remesh --remesh --iters 0 -i lh.cube -o o5` |
