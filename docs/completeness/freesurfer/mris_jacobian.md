# mris_jacobian, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_jacobian.cpp | same | `mris_jacobian lh.ball lh.round o1.jac` |

## Options (8 of 8, 2 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mris_jacobian.cpp:133 | same | `mris_jacobian --help` (prints and stops) |
| `--usage` | mris_jacobian.cpp:133 | same | `mris_jacobian --usage` (prints and stops) |
| `--version` | mris_jacobian.cpp:137 | same | `mris_jacobian --version lh.ball lh.round o8.jac` |
| `-log` | mris_jacobian.cpp:141 | same | `mris_jacobian -log lh.ball lh.sphere o2.jac` |
| `-invert` | mris_jacobian.cpp:146 | same | `mris_jacobian -invert lh.sphere lh.ball o3.jac` |
| `-n` | mris_jacobian.cpp:153 | diagnostic |  |
| `-v` (int) | mris_jacobian.cpp:157 | diagnostic |  |
| `-?` | mris_jacobian.cpp:161 | same | `mris_jacobian -?` (prints and stops) |
| `-h` | mris_jacobian.cpp:161 | same | `mris_jacobian -h` (prints and stops) |
| `-u` | mris_jacobian.cpp:161 | same | `mris_jacobian -u` (prints and stops) |
