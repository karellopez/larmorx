# mris_remove_intersection, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_remove_intersection.cpp | same | `mris_remove_intersection lh.cube out_cube` |

## Options (11 of 11, 1 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mris_remove_intersection.cpp:132 | same | `mris_remove_intersection --help` (prints and stops) |
| `--usage` | mris_remove_intersection.cpp:132 | same | `mris_remove_intersection --usage` (prints and stops) |
| `--version` | mris_remove_intersection.cpp:133 | same | `mris_remove_intersection --version` |
| `-fill-holes` | mris_remove_intersection.cpp:134 | same | `mris_remove_intersection -fill-holes lh.dent out_dentf` |
| `-no-fill-holes` | mris_remove_intersection.cpp:135 | same | `mris_remove_intersection -fill-holes -no-fill-holes -FILL-HOLES lh.two out_twof` |
| `-map` | mris_remove_intersection.cpp:136 | same | `mris_remove_intersection -map lh.dent map.mgz` |
| `-notches` | mris_remove_intersection.cpp:171 | same | `mris_remove_intersection -notches lh.dent 1 0.05 far.label 1 -1 0.2 ps4.json ocn4.mgz` |
| `-remove-hah` | mris_remove_intersection.cpp:200 | same | `mris_remove_intersection -remove-hah lh.cube 80 1 3 lh.hah4 nodir/hah.mgz` |
| `-v` (int) | mris_remove_intersection.cpp:227 | diagnostic |  |
| `-?` | mris_remove_intersection.cpp:231 | same | `mris_remove_intersection -?` (prints and stops) |
| `-h` | mris_remove_intersection.cpp:231 | same | `mris_remove_intersection -h` (prints and stops) |
| `-u` | mris_remove_intersection.cpp:231 | same | `mris_remove_intersection -u` (prints and stops) |
