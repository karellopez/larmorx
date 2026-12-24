# mris_smooth, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_smooth.cpp | same | `mris_smooth lh.cube lh.s2` |

## Options (20 of 20, 3 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mris_smooth.cpp:385 | same | `mris_smooth --help` (prints and stops) |
| `--usage` | mris_smooth.cpp:385 | same | `mris_smooth --usage` (prints and stops) |
| `--version` | mris_smooth.cpp:389 | same | `mris_smooth --version lh.in lh.out` |
| `-nbrs` (int) | mris_smooth.cpp:393 | same | `mris_smooth -nbrs 1 -n 2 lh.in lh.out` |
| `-normalize` | mris_smooth.cpp:399 | same | `mris_smooth -a 3 -normalize -n 2 lh.in lh.out` |
| `-nw` | mris_smooth.cpp:403 | same | `mris_smooth -nw -seed 1234 lh.cube lh.s0` |
| `-gt` (float) | mris_smooth.cpp:407 | same | `mris_smooth -gt 2 lh.in lh.out` |
| `-seed` (int) | mris_smooth.cpp:413 | same | `mris_smooth -nw -seed 1234 lh.cube lh.s0` |
| `-area` | mris_smooth.cpp:420 | same | `mris_smooth -area -m 0.5 -d 3 -p 2 -n 1 -nw lh.in lh.out` |
| `-m` (float) | mris_smooth.cpp:427 | same | `mris_smooth -g 20 4 -n 1 -m 0.5 lh.in lh.out` |
| `-g` (float, int) | mris_smooth.cpp:432 | same | `mris_smooth -g 20 2 -n 1 -nw lh.cube lh.s6` |
| `-d` (int) | mris_smooth.cpp:439 | diagnostic |  |
| `-v` (int) | mris_smooth.cpp:444 | diagnostic |  |
| `-w` (int) | mris_smooth.cpp:449 | diagnostic |  |
| `-?` | mris_smooth.cpp:455 | same | `mris_smooth -?` (prints and stops) |
| `-h` | mris_smooth.cpp:455 | same | `mris_smooth -h` (prints and stops) |
| `-u` | mris_smooth.cpp:455 | same | `mris_smooth -u` (prints and stops) |
| `-r` | mris_smooth.cpp:461 | same | `mris_smooth -r -n 2 -nw lh.in lh.out` |
| `-b` (word) | mris_smooth.cpp:465 | same | `mris_smooth -c mycurv -b myarea -n 2 lh.in lh.out` |
| `-c` (word) | mris_smooth.cpp:469 | same | `mris_smooth -c mycurv -b myarea -n 2 lh.in lh.out` |
| `-n` (int) | mris_smooth.cpp:473 | same | `mris_smooth -n 2 rh.in rh.out` |
| `-p` (int) | mris_smooth.cpp:478 | same | `mris_smooth -gt 0.9 -d 1 -p 2 lh.cube lh.s5` |
| `-a` (int) | mris_smooth.cpp:483 | same | `mris_smooth -n 0 -a 0 lh.in lh.out` |
