# mri_fill, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| the call without the options below | mri_fill.cpp | same | `mri_fill wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -fillonly -rhv 100 120 128 wm.mgz out.mgz` | same |  |

## Options (39 of 39, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `-version` | mri_fill.cpp:2005 | same | `mri_fill -version` | yes | same |  |
| `--all-info` | mri_fill.cpp:2005 | same | `mri_fill --all-info` | yes | same |  |
| `-all-info` | mri_fill.cpp:2005 | same | `mri_fill -all-info` | yes | same |  |
| `--help` | mri_fill.cpp:3512 | same | `mri_fill --help` | yes | same |  |
| `--usage` | mri_fill.cpp:3512 | same | `mri_fill --usage` | yes | same |  |
| `--version` | mri_fill.cpp:3516 | same | `mri_fill --version wm.mgz out.mgz` | yes | same |  |
| `-rval` (int) | mri_fill.cpp:3520 | same | `mri_fill -segmentation aseg.mgz -rval 300 wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -segmentation aseg.presurf.mgz -rhonly -rval 120 wm.mgz out.mgz` | same |  |
| `-findrhv` | mri_fill.cpp:3527 | same | `mri_fill -findrhv -fillonly wm.mgz out.mgz` | yes | same |  |
| `-findlhv` | mri_fill.cpp:3532 | same | `mri_fill -findlhv wm.mgz out.mgz` | yes | same |  |
| `-lval` (int) | mri_fill.cpp:3537 | same | `mri_fill -fillonly -lhv 23 8 16 -lval 300 wm.mgz out.mgz` | yes | same |  |
| `-debug_voxel` (int, int, int) | mri_fill.cpp:3544 | diagnostic |  | - | - |  |
| `-fillven` (int) | mri_fill.cpp:3552 | same | `mri_fill -segmentation aseg.mgz -fillven 1 wm.mgz out.mgz` | yes | same |  |
| `-lh` (float, float, float) | mri_fill.cpp:3558 | same | `mri_fill -segmentation aseg.mgz -lh -18 10 6 -rh 18 10 6 wm.mgz out.mgz` | yes | same |  |
| `-segmentation` (word) | mri_fill.cpp:3569 | same | `mri_fill -segmentation aseg_nocc.mgz wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -segmentation aseg.presurf.mgz -lhonly wm.mgz out.mgz` | same |  |
| `-lhonly` | mri_fill.cpp:3575 | same | `mri_fill -segmentation aseg.mgz -lhonly wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -segmentation aseg.presurf.mgz -lhonly wm.mgz out.mgz` | same |  |
| `-rhonly` | mri_fill.cpp:3580 | same | `mri_fill -segmentation aseg.mgz -rhonly wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -segmentation aseg.presurf.mgz -rhonly -rval 120 wm.mgz out.mgz` | same |  |
| `-fillonly` | mri_fill.cpp:3585 | same | `mri_fill -fillonly wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -fillonly -rhv 100 120 128 wm.mgz out.mgz` | same |  |
| `-topofix` (word) | mri_fill.cpp:3590 | same | `mri_fill -topofix` | yes: `mri_fill -xform transforms/talairach.lta -segmentation aseg.presurf.mgz -topofix norm.mgz wm.mgz out.mgz` | same |  |
| `-rh` (float, float, float) | mri_fill.cpp:3597 | same | `mri_fill -segmentation aseg.mgz -lh -18 10 6 -rh 18 10 6 wm.mgz out.mgz` | yes | same |  |
| `-rhv` (int, int, int) | mri_fill.cpp:3608 | same | `mri_fill -fillonly -rhv 6 8 16 wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -fillonly -rhv 100 120 128 wm.mgz out.mgz` | same |  |
| `-lhv` (int, int, int) | mri_fill.cpp:3619 | same | `mri_fill -fillonly -lhv 23 8 16 -lval 300 wm.mgz out.mgz` | yes | same |  |
| `-ccmask` | mri_fill.cpp:3630 | same | `mri_fill -ccmask wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -ccmask -T 3 wm.mgz out.mgz` | same |  |
| `-atlas` (word, word) | mri_fill.cpp:3637 | same | `mri_fill -atlas` | yes: `mri_fill -xform transforms/talairach.lta -atlas own sub wm.mgz out.mgz` | same |  |
| `-xform` (word) | mri_fill.cpp:3644 | same | `mri_fill -xform tal.xfm wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -fillonly -rhv 100 120 128 wm.mgz out.mgz` | same |  |
| `-PV` (float, float, float) | mri_fill.cpp:3660 | same | `mri_fill -CV 14 8 16 -PV 15 20 17 wm.mgz out.mgz` | refused: exit 252: | same |  |
| `-CV` (float, float, float) | mri_fill.cpp:3672 | same | `mri_fill -CV 14 8 16 -PV 15 20 17 wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -CV 128 110 128 wm.mgz out.mgz` | same |  |
| `-ctab` (word) | mri_fill.cpp:3685 | same | `mri_fill -segmentation aseg.mgz -ctab lut.txt wm.mgz out.mgz` | yes: `mri_fill -a cut.log -xform talairach.lta -segmentation aseg.presurf.mgz -ctab SubCorticalMassLUT.txt wm.mgz filled.mgz` | same |  |
| `-auto-man` (word, word, word) | mri_fill.cpp:3690 | same | `mri_fill -segmentation aseg.mgz -auto-man auto.mgz man.mgz edits.txt wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -segmentation aseg.presurf.mgz -auto-man filled.mgz filled_edit.mgz edits.txt -ctab lut.txt wm.mgz out.mgz` | same |  |
| `-no-auto-man` | mri_fill.cpp:3710 | same | `mri_fill -segmentation aseg.mgz -auto-man auto.mgz man.mgz edits.txt -no-auto-man wm.mgz out.mgz` | yes | same |  |
| `-pointset` | mri_fill.cpp:3713 | same | `mri_fill -pointset wm.mgz pts.mgz` | yes | same |  |
| `-p` (float, float, float) | mri_fill.cpp:3745 | same | `mri_fill -xform transforms/talairach.lta -C 0 -20 18 -P -2 -15 -17 -a cut.log -L cc.txt -D wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -C 0 -20 18 -P -2 -15 -17 -a cut.log -L cc.txt -D wm.mgz out.mgz` | same |  |
| `-c` (float, float, float) | mri_fill.cpp:3756 | same | `mri_fill -segmentation aseg.mgz -C 0 10 6 wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -C 0 -20 18 -P -2 -15 -17 -a cut.log -L cc.txt -D wm.mgz out.mgz` | same |  |
| `-t` (int) | mri_fill.cpp:3767 | same | `mri_fill -T 0 wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -ccmask -T 3 wm.mgz out.mgz` | same |  |
| `-l` (word) | mri_fill.cpp:3776 | same | `mri_fill -L cc.log wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -C 0 -20 18 -P -2 -15 -17 -a cut.log -L cc.txt -D wm.mgz out.mgz` | same |  |
| `-a` (word) | mri_fill.cpp:3786 | same | `mri_fill -D -a cut.log -L cc.txt wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -C 0 -20 18 -P -2 -15 -17 -a cut.log -L cc.txt -D wm.mgz out.mgz` | same |  |
| `-f` (int) | mri_fill.cpp:3804 | same | `mri_fill -F 5 wm.mgz out.mgz` | yes | same |  |
| `-d` | mri_fill.cpp:3809 | same | `mri_fill -segmentation aseg.mgz -D wm.mgz out.mgz` | yes: `mri_fill -xform transforms/talairach.lta -C 0 -20 18 -P -2 -15 -17 -a cut.log -L cc.txt -D wm.mgz out.mgz` | same |  |
| `-?` | mri_fill.cpp:3812 | same | `mri_fill '-?'` | yes | same |  |
| `-h` | mri_fill.cpp:3812 | same | `mri_fill -h` | yes | same |  |
| `-u` | mri_fill.cpp:3812 | same | `mri_fill -u` | yes | same |  |

## Values (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `-auto-man nofile` | mri_fill.cpp:3300 | same | `mri_fill -segmentation aseg.mgz -auto-man auto.mgz man.mgz nofile wm.mgz out.mgz` | yes | same |  |
