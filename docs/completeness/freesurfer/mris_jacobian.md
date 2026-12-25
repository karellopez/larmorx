# mris_jacobian, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mris_jacobian.cpp | same | `mris_jacobian lh.ball lh.round o1.jac` | yes: `mris_jacobian ../surf/rh.white.preaparc ../surf/rh.sphere.reg ../surf/rh.jacobian_white` |

## Options (13 of 13, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mris_jacobian.cpp:60 | same | `mris_jacobian -version` | yes: `mris_jacobian -version lh.ball lh.round o1.jac` |
| `--all-info` | mris_jacobian.cpp:60 | same | `mris_jacobian --all-info` | yes: `mris_jacobian --all-info lh.ball lh.round o1.jac` |
| `-all-info` | mris_jacobian.cpp:60 | same | `mris_jacobian -all-info` | yes: `mris_jacobian -all-info lh.ball lh.round o1.jac` |
| `--help` | mris_jacobian.cpp:133 | same | `mris_jacobian --help` (prints and stops) | - |
| `--usage` | mris_jacobian.cpp:133 | same | `mris_jacobian --usage` (prints and stops) | - |
| `--version` | mris_jacobian.cpp:137 | same | `mris_jacobian --version lh.ball lh.round o8.jac` | yes |
| `-log` | mris_jacobian.cpp:141 | same | `mris_jacobian -log lh.ball lh.sphere o2.jac` | yes: `mris_jacobian -log ../surf/rh.white.preaparc ../surf/rh.sphere.reg ../surf/rh.jacobian_white` |
| `-invert` | mris_jacobian.cpp:146 | same | `mris_jacobian -invert lh.sphere lh.ball o3.jac` | yes: `mris_jacobian -invert ../surf/rh.white.preaparc ../surf/rh.sphere.reg ../surf/rh.jacobian_white` |
| `-n` | mris_jacobian.cpp:153 | same | `mris_jacobian -n lh.ball lh.sphere o5.jac more` | yes |
| `-v` (int) | mris_jacobian.cpp:157 | diagnostic |  | - |
| `-?` | mris_jacobian.cpp:161 | same | `mris_jacobian -?` (prints and stops) | - |
| `-h` | mris_jacobian.cpp:161 | same | `mris_jacobian -h` (prints and stops) | - |
| `-u` | mris_jacobian.cpp:161 | same | `mris_jacobian -u` (prints and stops) | - |
| `-noscale` | its help | same | `mris_jacobian -noscale ../surf/rh.white.preaparc ../surf/rh.sphere.reg ../surf/rh.jacobian_white` | yes: `mris_jacobian -noscale ../surf/rh.white.preaparc ../surf/rh.sphere.reg ../surf/rh.jacobian_white` |
