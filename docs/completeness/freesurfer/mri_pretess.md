# mri_pretess, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| the call without the options below | mri_pretess.cpp | same | `mri_pretess empty.mgz 255 norm.mgz out.mgz` | same |  |

## Options (9 of 9, 1 never compared)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| `-debug_voxel` (int, int, int) | mri_pretess.cpp:1277 | same | `mri_pretess -debug_voxel 3 3 3 wm.mgz wm norm.mgz out.mgz` | same |  |
| `--help` | mri_pretess.cpp:1285 | same | `mri_pretess --help` (prints and stops) | same |  |
| `--usage` | mri_pretess.cpp:1285 | same | `mri_pretess --usage` (prints and stops) | same |  |
| `-nocorners` | mri_pretess.cpp:1290 | same | `mri_pretess -nocorners filled.mgz 127 norm_nan.mgz out.mgz` | same |  |
| `-keep` | mri_pretess.cpp:1295 | same | `mri_pretess -keep wm.mgz wm norm.mgz old.mgz` | same |  |
| `-test` | mri_pretess.cpp:1300 | same | `mri_pretess -test wm_float.mgz wm norm.mgz out.mgz` | same |  |
| `-w` | mri_pretess.cpp:1307 | diagnostic |  | - |  |
| `-?` | mri_pretess.cpp:1310 | same | `mri_pretess -?` (prints and stops) | same |  |
| `-h` | mri_pretess.cpp:1310 | same | `mri_pretess -h` (prints and stops) | same |  |
| `-u` | mri_pretess.cpp:1310 | same | `mri_pretess -u` (prints and stops) | same |  |
