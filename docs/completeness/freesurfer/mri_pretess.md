# mri_pretess, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| the call without the options below | mri_pretess.cpp | same | `mri_pretess empty.mgz 255 norm.mgz out.mgz` | yes: `mri_pretess filled.mgz 255 norm.mgz filled-pretess255.mgz` | same |  |

## Options (12 of 12, 2 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `--version` | mri_pretess.cpp:1058 | same | `mri_pretess wm.mgz wm norm.mgz out.mgz --version` | yes | same |  |
| `-version` | mri_pretess.cpp:1058 | same | `mri_pretess wm.mgz wm norm.mgz out.mgz -version` | yes | same |  |
| `--all-info` | mri_pretess.cpp:1058 | same | `mri_pretess --all-info` | yes | same |  |
| `-all-info` | mri_pretess.cpp:1058 | same | `mri_pretess -all-info` | yes | same |  |
| `-debug_voxel` (int, int, int) | mri_pretess.cpp:1277 | diagnostic |  | - | - |  |
| `--help` | mri_pretess.cpp:1285 | same | `mri_pretess --help` (prints and stops) | - | same |  |
| `--usage` | mri_pretess.cpp:1285 | same | `mri_pretess --usage` (prints and stops) | - | same |  |
| `-nocorners` | mri_pretess.cpp:1290 | same | `mri_pretess -nocorners filled.mgz 127 norm_nan.mgz out.mgz` | yes: `mri_pretess -nocorners wm.asegedit.mgz wm norm.mgz out.mgz` | same |  |
| `-keep` | mri_pretess.cpp:1295 | same | `mri_pretess -keep wm.mgz wm norm.mgz old.mgz` | yes: `mri_pretess -keep wm.asegedit.mgz wm norm.mgz wm.mgz` | same |  |
| `-test` | mri_pretess.cpp:1300 | same | `mri_pretess -test wm_float.mgz wm norm.mgz out.mgz` | yes: `mri_pretess -test filled.mgz 127 norm.mgz out.mgz` | same |  |
| `-w` | mri_pretess.cpp:1307 | diagnostic |  | - | - |  |
| `-?` | mri_pretess.cpp:1310 | same | `mri_pretess -?` (prints and stops) | - | same |  |
| `-h` | mri_pretess.cpp:1310 | same | `mri_pretess -h` (prints and stops) | - | same |  |
| `-u` | mri_pretess.cpp:1310 | same | `mri_pretess -u` (prints and stops) | - | same |  |
