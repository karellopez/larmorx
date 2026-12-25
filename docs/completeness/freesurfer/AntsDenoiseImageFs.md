# AntsDenoiseImageFs, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| the call without the options below | AntsDenoiseImageFs.cpp | same | `AntsDenoiseImageFs -i in.mgz -o out.mgz` | yes: `AntsDenoiseImageFs -i brain.mgz -o antsdn.brain.mgz` | same |  |

## Options (5 of 5)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `-i` (word) | AntsDenoiseImageFs.cpp:32 | same | `AntsDenoiseImageFs -i in.mgz -o out.mgz` | yes: `AntsDenoiseImageFs -i brain.mgz -o antsdn.brain.mgz` | same |  |
| `--input` (word) | AntsDenoiseImageFs.cpp:32 | same | `AntsDenoiseImageFs --input in.mgz -o out.mgz` | yes | same |  |
| `-o` (word) | AntsDenoiseImageFs.cpp:33 | same | `AntsDenoiseImageFs -i in.mgz -o out.mgz` | yes: `AntsDenoiseImageFs -i brain.mgz -o antsdn.brain.mgz` | same |  |
| `--output` (word) | AntsDenoiseImageFs.cpp:33 | same | `AntsDenoiseImageFs -i in.mgz --output out.mgz` | yes | same |  |
| `--rician` | AntsDenoiseImageFs.cpp:34 | same | `AntsDenoiseImageFs --rician -i in.mgz -o out.mgz` | yes | same |  |
