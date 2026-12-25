# mris_defects_pointset, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_defects_pointset.cpp | same | `mris_defects_pointset -s tri.surf -d tri.defect_labels -o d.json` |

## Options (10 of 10)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-s` (word) | mris_defects_pointset.cpp:28 | same | `mris_defects_pointset -s tri.surf -d tri.defect_labels -o d.json` |
| `--surf` (word) | mris_defects_pointset.cpp:28 | same | `mris_defects_pointset --surf lh.pieces.nofix --defects defects.mgh --out b.json --label cortex.label` |
| `-d` (word) | mris_defects_pointset.cpp:29 | same | `mris_defects_pointset -s tri.surf -d tri.defect_labels -o d.json` |
| `--defects` (word) | mris_defects_pointset.cpp:29 | same | `mris_defects_pointset --surf lh.pieces.nofix --defects defects.mgh --out b.json --label cortex.label` |
| `-o` (word) | mris_defects_pointset.cpp:30 | same | `mris_defects_pointset -s tri.surf -d tri.defect_labels -o d.json` |
| `--out` (word) | mris_defects_pointset.cpp:30 | same | `mris_defects_pointset --surf lh.pieces.nofix --defects defects.mgh --out b.json --label cortex.label` |
| `-l` (word) | mris_defects_pointset.cpp:32 | same | `mris_defects_pointset -s lh.orig.nofix -d lh.defect_labels -o ctrl.dat -c -l lh.nofix.cortex.label` |
| `--label` (word) | mris_defects_pointset.cpp:32 | same | `mris_defects_pointset --surf lh.pieces.nofix --defects defects.mgh --out b.json --label cortex.label` |
| `-c` | mris_defects_pointset.cpp:33 | same | `mris_defects_pointset -s lh.pieces.nofix -d defects.int.mgh -o c.pts -c` |
| `--control` | mris_defects_pointset.cpp:33 | same | `mris_defects_pointset -s tri.surf -d tri.defect_labels -o m.pts --control` |
