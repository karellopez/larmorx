# mri_fill, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_fill.cpp | same | `mri_fill wm.mgz out.mgz` |

## Options (37 of 37)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mri_fill.cpp:3512 | same | `mri_fill --help` |
| `--usage` | mri_fill.cpp:3512 | same | `mri_fill --usage` |
| `--version` | mri_fill.cpp:3516 | same | `mri_fill --version wm.mgz out.mgz` |
| `-rval` (int) | mri_fill.cpp:3520 | same | `mri_fill -segmentation aseg.mgz -rval 300 wm.mgz out.mgz` |
| `-findrhv` | mri_fill.cpp:3527 | same | `mri_fill -findrhv -fillonly wm.mgz out.mgz` |
| `-findlhv` | mri_fill.cpp:3532 | same | `mri_fill -findlhv wm.mgz out.mgz` |
| `-lval` (int) | mri_fill.cpp:3537 | same | `mri_fill -fillonly -lhv 23 8 16 -lval 300 wm.mgz out.mgz` |
| `-debug_voxel` (int, int, int) | mri_fill.cpp:3544 | same | `mri_fill -segmentation aseg.mgz -debug_voxel 5 5 5 wm.mgz out.mgz` |
| `-fillven` (int) | mri_fill.cpp:3552 | same | `mri_fill -segmentation aseg.mgz -fillven 1 wm.mgz out.mgz` |
| `-lh` (float, float, float) | mri_fill.cpp:3558 | same | `mri_fill -segmentation aseg.mgz -lh -18 10 6 -rh 18 10 6 wm.mgz out.mgz` |
| `-segmentation` (word) | mri_fill.cpp:3569 | same | `mri_fill -segmentation aseg_nocc.mgz wm.mgz out.mgz` |
| `-lhonly` | mri_fill.cpp:3575 | same | `mri_fill -segmentation aseg.mgz -lhonly wm.mgz out.mgz` |
| `-rhonly` | mri_fill.cpp:3580 | same | `mri_fill -segmentation aseg.mgz -rhonly wm.mgz out.mgz` |
| `-fillonly` | mri_fill.cpp:3585 | same | `mri_fill -fillonly wm.mgz out.mgz` |
| `-topofix` (word) | mri_fill.cpp:3590 | same | `mri_fill -topofix norm.mgz wm.mgz out.mgz` |
| `-rh` (float, float, float) | mri_fill.cpp:3597 | same | `mri_fill -segmentation aseg.mgz -lh -18 10 6 -rh 18 10 6 wm.mgz out.mgz` |
| `-rhv` (int, int, int) | mri_fill.cpp:3608 | same | `mri_fill -fillonly -rhv 6 8 16 wm.mgz out.mgz` |
| `-lhv` (int, int, int) | mri_fill.cpp:3619 | same | `mri_fill -fillonly -lhv 23 8 16 -lval 300 wm.mgz out.mgz` |
| `-ccmask` | mri_fill.cpp:3630 | same | `mri_fill -ccmask wm.mgz out.mgz` |
| `-atlas` (word, word) | mri_fill.cpp:3637 | same | `mri_fill -segmentation aseg_a.mgz -atlas cut sub wm_a.mgz out.mgz` |
| `-xform` (word) | mri_fill.cpp:3644 | same | `mri_fill -xform tal.xfm wm.mgz out.mgz` |
| `-PV` (float, float, float) | mri_fill.cpp:3660 | same | `mri_fill -CV 14 8 16 -PV 15 20 17 wm.mgz out.mgz` |
| `-CV` (float, float, float) | mri_fill.cpp:3672 | same | `mri_fill -CV 14 8 16 -PV 15 20 17 wm.mgz out.mgz` |
| `-ctab` (word) | mri_fill.cpp:3685 | same | `mri_fill -segmentation aseg.mgz -ctab lut.txt wm.mgz out.mgz` |
| `-auto-man` (word, word, word) | mri_fill.cpp:3690 | same | `mri_fill -segmentation aseg.mgz -auto-man auto.mgz man.mgz edits.txt wm.mgz out.mgz` |
| `-no-auto-man` | mri_fill.cpp:3710 | same | `mri_fill -segmentation aseg.mgz -auto-man auto.mgz man.mgz edits.txt -no-auto-man wm.mgz out.mgz` |
| `-pointset` | mri_fill.cpp:3713 | same | `mri_fill -pointset wm.mgz pts.mgz` |
| `-p` (float, float, float) | mri_fill.cpp:3745 | same | `mri_fill -xform transforms/talairach.lta -C 0 -20 18 -P -2 -15 -17 -a cut.log -L cc.txt -D wm.mgz out.mgz` |
| `-c` (float, float, float) | mri_fill.cpp:3756 | same | `mri_fill -segmentation aseg.mgz -C 0 10 6 wm.mgz out.mgz` |
| `-t` (int) | mri_fill.cpp:3767 | same | `mri_fill -T 0 wm.mgz out.mgz` |
| `-l` (word) | mri_fill.cpp:3776 | same | `mri_fill -L cc.log wm.mgz out.mgz` |
| `-a` (word) | mri_fill.cpp:3786 | same | `mri_fill -D -a cut.log -L cc.txt wm.mgz out.mgz` |
| `-f` (int) | mri_fill.cpp:3804 | same | `mri_fill -F 5 wm.mgz out.mgz` |
| `-d` | mri_fill.cpp:3809 | same | `mri_fill -segmentation aseg.mgz -D wm.mgz out.mgz` |
| `-?` | mri_fill.cpp:3812 | same | `mri_fill '-?'` |
| `-h` | mri_fill.cpp:3812 | same | `mri_fill -h` |
| `-u` | mri_fill.cpp:3812 | same | `mri_fill -u` |

## Values (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-auto-man nofile` | mri_fill.cpp:3300 | same | `mri_fill -segmentation aseg.mgz -auto-man auto.mgz man.mgz nofile wm.mgz out.mgz` |
