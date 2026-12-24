# mris_curvature, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_curvature.cpp | same | `mris_curvature -k1K2 lh.round 3 k12 more` |

## Options (36 of 36, 2 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mris_curvature.cpp:434 | same | `mris_curvature --help` (prints and stops) |
| `--usage` | mris_curvature.cpp:434 | same | `mris_curvature --usage` (prints and stops) |
| `-distances` (int, int) | mris_curvature.cpp:438 | same | `mris_curvature -seed 7 -distances 4 3 -w lh.in` |
| `-vnum` (int, int) | mris_curvature.cpp:438 | same | `mris_curvature -vnum 4 6 -w lh.ball` [FreeSurfer's result now; its stored one was another] |
| `-distance` (float) | mris_curvature.cpp:446 | same | `mris_curvature -distance 2.5 -w lh.round` |
| `-diff` | mris_curvature.cpp:452 | same | `mris_curvature -diff -ratio -contrast -max -min lh.in` |
| `-mgh` | mris_curvature.cpp:456 | same | `mris_curvature -mgh -w -n -thresh 0 lh.ball` |
| `--mgh` | mris_curvature.cpp:456 | same | `mris_curvature --mgh -w -n -thresh 0 lh.ball` |
| `-mgz` | mris_curvature.cpp:456 | same | `mris_curvature -mgz -w lh.in` |
| `--mgz` | mris_curvature.cpp:456 | same | `mris_curvature --mgz -w -n -thresh 0 lh.ball` |
| `-ratio` | mris_curvature.cpp:462 | same | `mris_curvature -diff -ratio -contrast -max -min lh.in` |
| `-defect` | mris_curvature.cpp:462 | same | `mris_curvature -defect -a 2 -N -median -max -MIN lh.ball` |
| `-contrast` | mris_curvature.cpp:466 | same | `mris_curvature -diff -ratio -contrast -max -min lh.in` |
| `-suffix` (word) | mris_curvature.cpp:470 | same | `mris_curvature -suffix .s -w lh.in` |
| `-neg` | mris_curvature.cpp:476 | same | `mris_curvature -neg lh.in` |
| `-max` | mris_curvature.cpp:480 | same | `mris_curvature -diff -ratio -contrast -max -min lh.in` |
| `-min` | mris_curvature.cpp:484 | same | `mris_curvature -diff -ratio -contrast -max -min lh.in` |
| `-stretch` | mris_curvature.cpp:488 | same | `mris_curvature -stretch lh.in` |
| `-median` | mris_curvature.cpp:492 | same | `mris_curvature -median -n -w lh.in` |
| `-thresh` (float) | mris_curvature.cpp:497 | same | `mris_curvature -thresh 0 -w lh.in` |
| `-param` (word) | mris_curvature.cpp:504 | same | `mris_curvature -param map.tif lh.round` |
| `-curvs` | mris_curvature.cpp:510 | same | `mris_curvature -curvs lh.round 2 cv` |
| `-H` | mris_curvature.cpp:510 | same | `mris_curvature -H lh.ball 2 ./././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././...` |
| `-K` | mris_curvature.cpp:510 | same | `mris_curvature -k lh.ball 1 kk` |
| `-k1` | mris_curvature.cpp:510 | same | `mris_curvature -k1 lh.in 2 out.k1` |
| `-k2` | mris_curvature.cpp:510 | same | `mris_curvature -k2 lh.in 2 out.k2` |
| `-k1k2` | mris_curvature.cpp:510 | same | `mris_curvature -k1K2 lh.round 3 k12 more` |
| `-nparam` | mris_curvature.cpp:547 | same | `mris_curvature -nparam '-n#4' -param map.mgh -suffix .m lh.ball` |
| `--version` | mris_curvature.cpp:562 | same | `mris_curvature --version` |
| `-nbrs` (int) | mris_curvature.cpp:566 | same | `mris_curvature -nbrs 3 -w lh.round` |
| `-seed` (int) | mris_curvature.cpp:572 | same | `mris_curvature -w -seed 1234 lh.ball` |
| `-n` | mris_curvature.cpp:581 | same | `mris_curvature -n -w lh.in` |
| `-p` | mris_curvature.cpp:585 | same | `mris_curvature -p -w -neg lh.cut.patch` |
| `-a` (int) | mris_curvature.cpp:588 | diagnostic |  |
| `-v` (int) | mris_curvature.cpp:593 | diagnostic |  |
| `-w` | mris_curvature.cpp:597 | same | `mris_curvature -w lh.ball extra args` |
| `-?` | mris_curvature.cpp:600 | same | `mris_curvature -?` (prints and stops) |
| `-u` | mris_curvature.cpp:600 | same | `mris_curvature -u` (prints and stops) |
