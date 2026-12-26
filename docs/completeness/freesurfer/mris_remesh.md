# mris_remesh, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mris_remesh.cpp | same | `mris_remesh --edge-len 1.7 -i lh.cube -o o13` | yes: `mris_remesh --remesh --iters 3 --input lh.orig.premesh --output lh.orig` |

## Options (9 of 9)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-i` (word) | mris_remesh.cpp:13 | same | `mris_remesh --edge-len 1.7 -i lh.cube -o o13` | long |
| `--input` (word) | mris_remesh.cpp:13 | same | `mris_remesh --remesh --iters 3 --input lh.cube --output o1` | yes: `mris_remesh --remesh --iters 3 --input lh.orig.premesh --output lh.orig` |
| `-o` (word) | mris_remesh.cpp:14 | same | `mris_remesh --edge-len 1.7 -i lh.cube -o o13` | long |
| `--output` (word) | mris_remesh.cpp:14 | same | `mris_remesh --remesh --iters 3 --input lh.cube --output o1` | yes: `mris_remesh --remesh --iters 3 --input lh.orig.premesh --output lh.orig` |
| `--remesh` | mris_remesh.cpp:16 | same | `mris_remesh --remesh -i lh.cube -o o4` | yes: `mris_remesh --remesh --iters 3 --input lh.orig.premesh --output lh.orig` |
| `--nvert` (int) | mris_remesh.cpp:17 | same | `mris_remesh --nvert 300 -i lh.cube -o o7` | long |
| `--edge-len` (float) | mris_remesh.cpp:18 | same | `mris_remesh --edge-len 1.7 -i lh.cube -o o13` | long |
| `--desired-face-area` (float) | mris_remesh.cpp:19 | same | `mris_remesh --desired-face-area 0.8 --iters 2 -i lh.cube -o o16` | long |
| `--iters` (int) | mris_remesh.cpp:21 | same | `mris_remesh --remesh --iters 0 -i lh.cube -o o5` | yes: `mris_remesh --remesh --iters 3 --input lh.orig.premesh --output lh.orig` |
