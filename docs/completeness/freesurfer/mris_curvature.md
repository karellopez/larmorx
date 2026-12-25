# mris_curvature, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mris_curvature.cpp | same | `mris_curvature -k1K2 lh.round 3 k12 more` | yes: `mris_curvature -w -seed 1234 lh.white.preaparc` |

## Options (40 of 40, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mris_curvature.cpp:85 | same | `mris_curvature -version` | yes: `mris_curvature -version -k1K2 lh.round 3 k12 more` |
| `--all-info` | mris_curvature.cpp:85 | same | `mris_curvature --all-info` | yes: `mris_curvature --all-info -k1K2 lh.round 3 k12 more` |
| `-all-info` | mris_curvature.cpp:85 | same | `mris_curvature -all-info` | yes: `mris_curvature -all-info -k1K2 lh.round 3 k12 more` |
| `--help` | mris_curvature.cpp:434 | same | `mris_curvature --help` (prints and stops) | - |
| `--usage` | mris_curvature.cpp:434 | same | `mris_curvature --usage` (prints and stops) | - |
| `-distances` (int, int) | mris_curvature.cpp:438 | same | `mris_curvature -seed 7 -distances 4 3 -w lh.in` | yes: `mris_curvature -seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 rh.inflated` |
| `-vnum` (int, int) | mris_curvature.cpp:438 | same | `mris_curvature -vnum 4 6 -w lh.ball` [FreeSurfer's result now; its stored one was another] | yes: [with FREESURFER_SEED=1234: the clock seeds it otherwise] |
| `-distance` (float) | mris_curvature.cpp:446 | same | `mris_curvature -distance 2.5 -w lh.round` | yes |
| `-diff` | mris_curvature.cpp:452 | same | `mris_curvature -diff -ratio -contrast -max -min lh.in` | yes |
| `-mgh` | mris_curvature.cpp:456 | same | `mris_curvature -mgh -w -n -thresh 0 lh.ball` | yes |
| `--mgh` | mris_curvature.cpp:456 | same | `mris_curvature --mgh -w -n -thresh 0 lh.ball` | yes |
| `-mgz` | mris_curvature.cpp:456 | same | `mris_curvature -mgz -w lh.in` | yes |
| `--mgz` | mris_curvature.cpp:456 | same | `mris_curvature --mgz -w -n -thresh 0 lh.ball` | yes |
| `-ratio` | mris_curvature.cpp:462 | same | `mris_curvature -diff -ratio -contrast -max -min lh.in` | yes |
| `-defect` | mris_curvature.cpp:462 | same | `mris_curvature -defect -a 2 -N -median -max -MIN lh.ball` | yes |
| `-contrast` | mris_curvature.cpp:466 | same | `mris_curvature -diff -ratio -contrast -max -min lh.in` | yes |
| `-suffix` (word) | mris_curvature.cpp:470 | same | `mris_curvature -suffix .s -w lh.in` | yes |
| `-neg` | mris_curvature.cpp:476 | same | `mris_curvature -neg lh.in` | yes |
| `-max` | mris_curvature.cpp:480 | same | `mris_curvature -diff -ratio -contrast -max -min lh.in` | yes |
| `-min` | mris_curvature.cpp:484 | same | `mris_curvature -diff -ratio -contrast -max -min lh.in` | yes |
| `-stretch` | mris_curvature.cpp:488 | same | `mris_curvature -stretch lh.in` | yes |
| `-median` | mris_curvature.cpp:492 | same | `mris_curvature -median -n -w lh.in` | yes |
| `-thresh` (float) | mris_curvature.cpp:497 | same | `mris_curvature -thresh 0 -w lh.in` | yes: `mris_curvature -seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 rh.inflated` |
| `-param` (word) | mris_curvature.cpp:504 | same | `mris_curvature -param map.tif lh.round` | yes |
| `-curvs` | mris_curvature.cpp:510 | same | `mris_curvature -curvs lh.round 2 cv` | yes |
| `-H` | mris_curvature.cpp:510 | same | `mris_curvature -H lh.ball 2 ./././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././...` | yes: `mris_curvature -H lh.ball 2 ./././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././...` |
| `-K` | mris_curvature.cpp:510 | same | `mris_curvature -k lh.ball 1 kk` | yes |
| `-k1` | mris_curvature.cpp:510 | same | `mris_curvature -k1 lh.in 2 out.k1` | yes |
| `-k2` | mris_curvature.cpp:510 | same | `mris_curvature -k2 lh.in 2 out.k2` | yes |
| `-k1k2` | mris_curvature.cpp:510 | same | `mris_curvature -k1K2 lh.round 3 k12 more` | yes |
| `-nparam` | mris_curvature.cpp:547 | same | `mris_curvature -nparam '-n#4' -param map.mgh -suffix .m lh.ball` | yes |
| `--version` | mris_curvature.cpp:562 | same | `mris_curvature --version` | yes |
| `-nbrs` (int) | mris_curvature.cpp:566 | same | `mris_curvature -nbrs 3 -w lh.round` | yes |
| `-seed` (int) | mris_curvature.cpp:572 | same | `mris_curvature -w -seed 1234 lh.ball` | yes: `mris_curvature -w -seed 1234 lh.white.preaparc` |
| `-n` | mris_curvature.cpp:581 | same | `mris_curvature -n -w lh.in` | yes: `mris_curvature -seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 rh.inflated` |
| `-p` | mris_curvature.cpp:585 | same | `mris_curvature -p -w -neg lh.cut.patch` | refused: exit 251: error: MRISreadPatch: bad vertex # (62977023) found in patch file |
| `-a` (int) | mris_curvature.cpp:588 | same | `mris_curvature -w lh.ball -a` | yes: `mris_curvature -seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 rh.inflated` |
| `-v` (int) | mris_curvature.cpp:593 | diagnostic |  | - |
| `-w` | mris_curvature.cpp:597 | same | `mris_curvature -w lh.ball extra args` | yes: `mris_curvature -w -seed 1234 lh.white.preaparc` |
| `-?` | mris_curvature.cpp:600 | same | `mris_curvature -?` (prints and stops) | - |
| `-u` | mris_curvature.cpp:600 | same | `mris_curvature -u` (prints and stops) | - |
