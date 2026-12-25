# AntsN4BiasFieldCorrectionFs, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| the call without the options below | AntsN4BiasFieldCorrectionFs.cpp | same | `AntsN4BiasFieldCorrectionFs -i in.mgz -o out.mgz -t 2 3` | same |  |

## Options (19 of 19)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| `-i` (word) | AntsN4BiasFieldCorrectionFs.cpp:38 | same | `AntsN4BiasFieldCorrectionFs -i in.mgz -o out.mgz -t 2 3` | same |  |
| `--input` (word) | AntsN4BiasFieldCorrectionFs.cpp:38 | same | `AntsN4BiasFieldCorrectionFs --input in.mgz -o out.mgz -t 2 3` | same |  |
| `-o` (word) | AntsN4BiasFieldCorrectionFs.cpp:39 | same | `AntsN4BiasFieldCorrectionFs -i in.mgz -o out.mgz -t 2 3` | same |  |
| `--output` (word) | AntsN4BiasFieldCorrectionFs.cpp:39 | same | `AntsN4BiasFieldCorrectionFs -i in.mgz --output out.mgz -t 2 3` | same |  |
| `-m` (word) | AntsN4BiasFieldCorrectionFs.cpp:40 | same | `AntsN4BiasFieldCorrectionFs -i in.mgz -o out.mgz -t 2 2 3 -m mask.mgz` | same |  |
| `--mask` (word) | AntsN4BiasFieldCorrectionFs.cpp:40 | same | `AntsN4BiasFieldCorrectionFs -i in.mgz -o out.mgz -t 2 2 3 --mask mask.mgz` | same |  |
| `-s` (int) | AntsN4BiasFieldCorrectionFs.cpp:41 | same | `AntsN4BiasFieldCorrectionFs -i in.mgz -o out.mgz -t 4 1 -s 6` | same |  |
| `--shrink` (int) | AntsN4BiasFieldCorrectionFs.cpp:41 | same | `AntsN4BiasFieldCorrectionFs -i in.mgz -o out.mgz -t 4 1 --shrink 6` | same |  |
| `-t` (int) | AntsN4BiasFieldCorrectionFs.cpp:42 | same | `AntsN4BiasFieldCorrectionFs -i in.mgz -o out.mgz -t 2 3` | same |  |
| `--iters` (int) | AntsN4BiasFieldCorrectionFs.cpp:42 | same | `AntsN4BiasFieldCorrectionFs -i in.mgz -o out.mgz --iters 2 3` | same |  |
| `-d` (word) | AntsN4BiasFieldCorrectionFs.cpp:43 | same | `AntsN4BiasFieldCorrectionFs -i in.mgz -o out.mgz -t 2 3 -d uchar` | same |  |
| `--dtype` (word) | AntsN4BiasFieldCorrectionFs.cpp:43 | same | `AntsN4BiasFieldCorrectionFs -i vf.mgz -o out.mgz --dtype uchar -t 8 6 4 4` | same |  |
| `-r` (float, float, float) | AntsN4BiasFieldCorrectionFs.cpp:44 | same | `AntsN4BiasFieldCorrectionFs -i in.mgz -o out.mgz -t 2 -r 0 1.54857 1` | same |  |
| `--replace-zeros` (float, float, float) | AntsN4BiasFieldCorrectionFs.cpp:44 | same | `AntsN4BiasFieldCorrectionFs -i in.mgz -o out.mgz -t 2 --replace-zeros 0 1.54857 1` | same |  |
| `-e` (int) | AntsN4BiasFieldCorrectionFs.cpp:45 | same | `AntsN4BiasFieldCorrectionFs -i vf.mgz -o out.mgz -e 1 -t 3 3` | same |  |
| `--threads-nondetermistic` (int) | AntsN4BiasFieldCorrectionFs.cpp:45 | same | `AntsN4BiasFieldCorrectionFs -i vf.mgz -o out.mgz --threads-nondetermistic 1 -t 3 3` | same |  |
| `-c` (word) | AntsN4BiasFieldCorrectionFs.cpp:46 | same | `AntsN4BiasFieldCorrectionFs -i vu.mgz -o out.mgz -c 90.5 seg.mgz 2 --rescale-only` | same |  |
| `--rescale` (word) | AntsN4BiasFieldCorrectionFs.cpp:46 | same | `AntsN4BiasFieldCorrectionFs -i vu.mgz -o out.mgz --rescale 90.5 seg.mgz 2 --rescale-only` | same |  |
| `--rescale-only` | AntsN4BiasFieldCorrectionFs.cpp:47 | same | `AntsN4BiasFieldCorrectionFs -i vu.mgz -o out.mgz -c 90.5 seg.mgz 2 --rescale-only` | same |  |
