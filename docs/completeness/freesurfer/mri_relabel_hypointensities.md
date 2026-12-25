# mri_relabel_hypointensities, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_relabel_hypointensities.cpp | same | `mri_relabel_hypointensities aseg.mgh surf o1.mgh` |

## Options (9 of 9)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mri_relabel_hypointensities.cpp:138 | same | `mri_relabel_hypointensities --help` (prints and stops) |
| `-lh` | mri_relabel_hypointensities.cpp:140 | same | `mri_relabel_hypointensities -lh aseg.mgh surf o2.mgh` |
| `-lh-only` | mri_relabel_hypointensities.cpp:140 | same | `mri_relabel_hypointensities -lh-only -rh aseg.mgh surf o4.mgh` |
| `-rh` | mri_relabel_hypointensities.cpp:143 | same | `mri_relabel_hypointensities -lh-only -rh aseg.mgh surf o4.mgh` |
| `-rh-only` | mri_relabel_hypointensities.cpp:143 | same | `mri_relabel_hypointensities -RH-only aseg.mgh surf/ o3.mgh` |
| `--version` | mri_relabel_hypointensities.cpp:146 | same | `mri_relabel_hypointensities --version` |
| `-debug_voxel` (int, int, int) | mri_relabel_hypointensities.cpp:148 | same | `mri_relabel_hypointensities -debug_voxel 3 4 5 -lh aseg.mgh small o5.mgh more` |
| `-?` | mri_relabel_hypointensities.cpp:155 | same | `mri_relabel_hypointensities -?` (prints and stops) |
| `-u` | mri_relabel_hypointensities.cpp:155 | same | `mri_relabel_hypointensities -u` (prints and stops) |
