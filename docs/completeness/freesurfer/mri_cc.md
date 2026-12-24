# mri_cc, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| the call without the options below | mri_cc.cpp | same | `mri_cc -a 0 s` | same |  |

## Options (20 of 20)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| `-SDIR` (word) | mri_cc.cpp:1445 | same | `mri_cc -sdir . -a 0 s` | same |  |
| `--HELP` | mri_cc.cpp:1451 | same | `mri_cc --HELP` (prints and stops) | same |  |
| `--USAGE` | mri_cc.cpp:1451 | same | `mri_cc --USAGE` (prints and stops) | same |  |
| `-DEBUG_VOXEL` (int, int, int) | mri_cc.cpp:1456 | same | `mri_cc -sdir . -a 0 -DEBUG_VOXEL 16 16 16 s` | same |  |
| `-ASEG` (word) | mri_cc.cpp:1464 | same | `mri_cc -SDIR . -Aseg aseg.mgz -LH s` | same |  |
| `-NORM` (word) | mri_cc.cpp:1471 | same | `mri_cc -NORM norm.mgz -a 0 s` | same |  |
| `-LTA` (word) | mri_cc.cpp:1477 | same | `mri_cc -sdir . -aseg aseg.auto_noCCseg.mgz -o aseg.auto.mgz -lta ds005454-sub-16-classic/mri/transforms/cc_up.lta ds005454-sub-16-classic` | same |  |
| `-force` | mri_cc.cpp:1484 | same | `mri_cc -sdir . -force -lh s` | same |  |
| `-lh` | mri_cc.cpp:1489 | same | `mri_cc -sdir . -mx 2 -lh s` | same |  |
| `-rh` | mri_cc.cpp:1494 | same | `mri_cc -sdir . -rh -o rh.mgz s` | same |  |
| `-m` (float) | mri_cc.cpp:1501 | same | `mri_cc -sdir . -a 0 -m nan -s 2 s` | same |  |
| `-?` | mri_cc.cpp:1507 | same | `mri_cc -?` (prints and stops) | same |  |
| `-h` | mri_cc.cpp:1507 | same | `mri_cc -h` (prints and stops) | same |  |
| `-u` | mri_cc.cpp:1507 | same | `mri_cc -u` (prints and stops) | same |  |
| `-f` | mri_cc.cpp:1513 | same | `mri_cc -sdir . -a 0 -f -lh -o x.mgz s` | same |  |
| `-d` (int) | mri_cc.cpp:1517 | same | `mri_cc -sdir . -a 0 -d 0 s` | same |  |
| `-s` (int) | mri_cc.cpp:1524 | same | `mri_cc -sdir . -a 0 -m nan -s 2 s` | same |  |
| `-a` (int) | mri_cc.cpp:1529 | same | `mri_cc -a 0 s` | same |  |
| `-o` (word) | mri_cc.cpp:1535 | same | `mri_cc -sdir . -rh -o rh.mgz s` | same |  |
| `-t` (int) | mri_cc.cpp:1540 | same | `mri_cc -sdir . -a 0 -t 20 s` | same |  |
