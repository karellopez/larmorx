# mris_inflate, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_inflate.cpp | same | `mris_inflate lh.cube lh.i1` |

## Options (46 of 46, 1 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mris_inflate.cpp:279 | same | `mris_inflate --help` (prints and stops) |
| `--usage` | mris_inflate.cpp:279 | same | `mris_inflate --usage` (prints and stops) |
| `--version` | mris_inflate.cpp:283 | same | `mris_inflate --version lh.in lh.out` |
| `-name` (word) | mris_inflate.cpp:287 | same | `mris_inflate -name foo -n 2 lh.in lh.inflated` |
| `-rusage` (word) | mris_inflate.cpp:297 | same | `mris_inflate lh.in lh.inflated -rusage` |
| `-explode` (float) | mris_inflate.cpp:303 | same | `mris_inflate -explode 2 -n 0 rh.cube rh.i14` |
| `-sulc` (word) | mris_inflate.cpp:311 | same | `mris_inflate -sulc mysulc -n 2 lh.in lh.inflated` |
| `-angle` (float) | mris_inflate.cpp:321 | same | `mris_inflate -angle 0.5 -n 2 surf/lh.in surf/lh.out` |
| `-sphere` (float) | mris_inflate.cpp:331 | same | `mris_inflate -sphere 0.5 lh.in lh.inflated` |
| `-area` (float) | mris_inflate.cpp:342 | same | `mris_inflate -area 0.5 -n 2 surf/lh.in surf/lh.out` |
| `-dist` (float) | mris_inflate.cpp:352 | same | `mris_inflate -dist abc -n 2 lh.in lh.inflated` |
| `-curv` (float) | mris_inflate.cpp:372 | same | `mris_inflate -curv 0.5 lh.in lh.inflated` |
| `-lh` | mris_inflate.cpp:383 | same | `mris_inflate -lh -n 2 surf.in surf.out` |
| `-rh` | mris_inflate.cpp:384 | same | `mris_inflate -rh -n 2 surf.in surf.out` |
| `-threads` (int) | mris_inflate.cpp:385 | same | `mris_inflate -threads 2 -n 2 lh.in lh.inflated` |
| `-save-sulc` | mris_inflate.cpp:393 | same | `mris_inflate -save-sulc -n 2 surf/lh.in surf/lh.out` |
| `-mm` | mris_inflate.cpp:394 | same | `mris_inflate -mm -n 2 lh.in lh.inflated` |
| `-scale_brain` (int) | mris_inflate.cpp:399 | same | `mris_inflate -scale_brain 1 -n 2 lh.in lh.inflated` |
| `-scale` (int) | mris_inflate.cpp:399 | same | `mris_inflate -scale 0 -n 2 lh.in lh.inflated` |
| `-no-save-sulc` | mris_inflate.cpp:405 | same | `mris_inflate -no-save-sulc lh.cube lh.i0` |
| `-spring` (float) | mris_inflate.cpp:409 | same | `mris_inflate -spring 0.3 -n 2 surf/lh.in surf/lh.out` |
| `-nspring` (float) | mris_inflate.cpp:419 | same | `mris_inflate -nspring 0.4 -n 2 surf/lh.in surf/lh.out` |
| `-tspring` (float) | mris_inflate.cpp:429 | same | `mris_inflate -tspring 0.5 -n 2 surf/lh.in surf/lh.out` |
| `-spring_norm` (float) | mris_inflate.cpp:439 | same | `mris_inflate -spring_norm 0 -n 3 lh.in lh.inflated` |
| `-tol` (float) | mris_inflate.cpp:449 | same | `mris_inflate -sphere 1 -tol 70 lh.in lh.inflated` |
| `-hvariable` | mris_inflate.cpp:459 | same | `mris_inflate -hvariable -n 2 surf/lh.in surf/lh.out` |
| `-lm` | mris_inflate.cpp:464 | same | `mris_inflate -lm lh.in lh.inflated` |
| `-dt` (float) | mris_inflate.cpp:469 | same | `mris_inflate -dt 0.5 -n 2 surf/lh.in surf/lh.out` |
| `-avgs` (int) | mris_inflate.cpp:481 | same | `mris_inflate -f 0.5 -avgs 2 lh.cube lh.i9` |
| `-nbrs` (int) | mris_inflate.cpp:492 | same | `mris_inflate -nbrs 1 -n 2 surf/lh.quad surf/lh.out` |
| `-error_ratio` (float) | mris_inflate.cpp:502 | same | `mris_inflate -error_ratio 1.5 -n 2 surf/lh.in surf/lh.out` |
| `-dt_inc` (float) | mris_inflate.cpp:523 | same | `mris_inflate -dt_inc 1.2 -n 2 surf/lh.in surf/lh.out` |
| `-dt_dec` (float) | mris_inflate.cpp:533 | same | `mris_inflate -dt_dec 0.4 -n 2 surf/lh.in surf/lh.out` |
| `-seed` (int) | mris_inflate.cpp:543 | same | `mris_inflate -seed 5 -n 2 lh.in lh.inflated` |
| `-t` | mris_inflate.cpp:552 | same | `mris_inflate -T -n 2 lh.in lh.inflated` |
| `-s` (float) | mris_inflate.cpp:557 | same | `mris_inflate -s 0.4 -n 2 lh.in lh.inflated` |
| `-m` (float) | mris_inflate.cpp:566 | same | `mris_inflate -m 0.5 -n 2 surf/lh.in surf/lh.out` |
| `-f` (float) | mris_inflate.cpp:576 | same | `mris_inflate -f 0.5 lh.in lh.inflated` |
| `-b` (float) | mris_inflate.cpp:586 | same | `mris_inflate -b 2 -n 2 surf/lh.in surf/lh.out` |
| `-v` (int) | mris_inflate.cpp:595 | diagnostic |  |
| `-e` (float) | mris_inflate.cpp:603 | same | `mris_inflate -e 0.1 -n 2 surf/lh.in surf/lh.out` |
| `-w` (int) | mris_inflate.cpp:612 | same | `mris_inflate -w 1 lh.cube lh.i1` |
| `-a` (int) | mris_inflate.cpp:622 | same | `mris_inflate -a -1 lh.in lh.inflated` |
| `-n` (int) | mris_inflate.cpp:631 | same | `mris_inflate -n 2 surf/lh.body surf/lh.out.asc` |
| `-h` | mris_inflate.cpp:640 | same | `mris_inflate -h` (prints and stops) |
| `-?` | mris_inflate.cpp:640 | same | `mris_inflate -?` (prints and stops) |
| `-u` | mris_inflate.cpp:640 | same | `mris_inflate -u` (prints and stops) |
