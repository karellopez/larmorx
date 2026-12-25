# mri_relabel_hypointensities, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_relabel_hypointensities.cpp | same | `mri_relabel_hypointensities aseg.mgh surf o1.mgh` | yes |

## Options (11 of 11, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mri_relabel_hypointensities.cpp:66 | same | `mri_relabel_hypointensities -version` | yes: `mri_relabel_hypointensities -version aseg.mgh surf o1.mgh` |
| `--all-info` | mri_relabel_hypointensities.cpp:66 | same | `mri_relabel_hypointensities --all-info` | yes: `mri_relabel_hypointensities --all-info aseg.mgh surf o1.mgh` |
| `-all-info` | mri_relabel_hypointensities.cpp:66 | same | `mri_relabel_hypointensities -all-info` | yes: `mri_relabel_hypointensities -all-info aseg.mgh surf o1.mgh` |
| `--help` | mri_relabel_hypointensities.cpp:138 | same | `mri_relabel_hypointensities --help` (prints and stops) | - |
| `-lh` | mri_relabel_hypointensities.cpp:140 | same | `mri_relabel_hypointensities -lh aseg.mgh surf o2.mgh` | yes |
| `-lh-only` | mri_relabel_hypointensities.cpp:140 | same | `mri_relabel_hypointensities -lh-only -rh aseg.mgh surf o4.mgh` | yes |
| `-rh` | mri_relabel_hypointensities.cpp:143 | same | `mri_relabel_hypointensities -lh-only -rh aseg.mgh surf o4.mgh` | yes |
| `-rh-only` | mri_relabel_hypointensities.cpp:143 | same | `mri_relabel_hypointensities -RH-only aseg.mgh surf/ o3.mgh` | yes |
| `--version` | mri_relabel_hypointensities.cpp:146 | same | `mri_relabel_hypointensities --version` | yes |
| `-debug_voxel` (int, int, int) | mri_relabel_hypointensities.cpp:148 | diagnostic |  | - |
| `-?` | mri_relabel_hypointensities.cpp:155 | same | `mri_relabel_hypointensities -?` (prints and stops) | - |
| `-u` | mri_relabel_hypointensities.cpp:155 | same | `mri_relabel_hypointensities -u` (prints and stops) | - |
