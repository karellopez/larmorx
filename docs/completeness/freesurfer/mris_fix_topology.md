# mris_fix_topology, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_fix_topology.cpp | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |

## Options (57 of 57, 3 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mris_fix_topology.cpp:355 | same | `mris_fix_topology --help` (prints and stops) |
| `--usage` | mris_fix_topology.cpp:355 | same | `mris_fix_topology --usage` (prints and stops) |
| `--version` | mris_fix_topology.cpp:359 | same | `mris_fix_topology --version` |
| `-name` (word) | mris_fix_topology.cpp:363 | same | `mris_fix_topology -threads 1 -mgz -sdir . -name qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-sphere` (word) | mris_fix_topology.cpp:363 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-inflated` (word) | mris_fix_topology.cpp:370 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-wm` (word) | mris_fix_topology.cpp:376 | same | `mris_fix_topology -wm wm -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-verbose` | mris_fix_topology.cpp:382 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -verbose...` |
| `-sphere_smooth` (int) | mris_fix_topology.cpp:388 | same | `mris_fix_topology -sphere_smooth 1 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd go...` |
| `-rusage` (word) | mris_fix_topology.cpp:397 | same | `mris_fix_topology -rusage ru.dat -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd gold...` |
| `-int` | mris_fix_topology.cpp:402 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -int -sm...` |
| `-verbose_low` | mris_fix_topology.cpp:407 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -verbose...` |
| `-warnings` | mris_fix_topology.cpp:413 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -warning...` |
| `-errors` | mris_fix_topology.cpp:419 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` |
| `-movie` | mris_fix_topology.cpp:426 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -ga -niters 3 -...` |
| `-intersect` (int) | mris_fix_topology.cpp:432 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` |
| `-mappings` (int) | mris_fix_topology.cpp:441 | same | `mris_fix_topology -mappings 1 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden ...` |
| `-correct_defect` (int) | mris_fix_topology.cpp:450 | same | `mris_fix_topology -correct_defect 1 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd g...` |
| `-mri` (float) | mris_fix_topology.cpp:456 | same | `mris_fix_topology -mri 0.5 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-curv` (float) | mris_fix_topology.cpp:462 | same | `mris_fix_topology -curv 0.5 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-qcurv` (float) | mris_fix_topology.cpp:468 | same | `mris_fix_topology -qcurv 0.5 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden l...` |
| `-unmri` (float) | mris_fix_topology.cpp:474 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` |
| `-vol` (int) | mris_fix_topology.cpp:484 | same | `mris_fix_topology -vol 1 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-patches` (int) | mris_fix_topology.cpp:498 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` |
| `-generations` (int) | mris_fix_topology.cpp:505 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -generation...` |
| `-niters` (int) | mris_fix_topology.cpp:512 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` |
| `-optimize` | mris_fix_topology.cpp:519 | same | `mris_fix_topology -optimize -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noad...` |
| `-ga` | mris_fix_topology.cpp:538 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 golden lh` |
| `-match` (int) | mris_fix_topology.cpp:557 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` |
| `-smooth` (int) | mris_fix_topology.cpp:569 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -int -sm...` |
| `-select` (int) | mris_fix_topology.cpp:582 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` |
| `-save` (int, word) | mris_fix_topology.cpp:595 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -save go...` |
| `-genetic` | mris_fix_topology.cpp:607 | same | `mris_fix_topology -genetic -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd...` |
| `-random` (int) | mris_fix_topology.cpp:617 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -random ...` |
| `-variable` (int) | mris_fix_topology.cpp:626 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` |
| `-eliminate` (int) | mris_fix_topology.cpp:639 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -eliminate ...` |
| `-keep` (int) | mris_fix_topology.cpp:652 | same | `mris_fix_topology -keep 1 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-edge_table` (int) | mris_fix_topology.cpp:664 | same | `mris_fix_topology -edge_table 1 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golde...` |
| `-diag` | mris_fix_topology.cpp:677 | diagnostic |  |
| `-diagonly` | mris_fix_topology.cpp:682 | diagnostic |  |
| `-sdir` (word) | mris_fix_topology.cpp:689 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-wi` | mris_fix_topology.cpp:695 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -wi -suf...` |
| `-suffix` (word) | mris_fix_topology.cpp:701 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -wi -suf...` |
| `-add` | mris_fix_topology.cpp:707 | same | `mris_fix_topology -add -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-noadd` | mris_fix_topology.cpp:712 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-openmp` (int) | mris_fix_topology.cpp:717 | same | `mris_fix_topology -openmp 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-threads` (int) | mris_fix_topology.cpp:717 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-orig` (word) | mris_fix_topology.cpp:733 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-defect` (word) | mris_fix_topology.cpp:739 | same | `mris_fix_topology -defect defects -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd gol...` |
| `-out` (word) | mris_fix_topology.cpp:745 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-brain` (word) | mris_fix_topology.cpp:751 | same | `mris_fix_topology -brain brain -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden...` |
| `-surf` (word) | mris_fix_topology.cpp:757 | same | `mris_fix_topology -surf surf -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden l...` |
| `-seed` (int) | mris_fix_topology.cpp:763 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd golden l...` |
| `-mgz` | mris_fix_topology.cpp:770 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-nomgz` | mris_fix_topology.cpp:775 | same | `mris_fix_topology -nomgz -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-s` (int) | mris_fix_topology.cpp:782 | same | `mris_fix_topology -s 1 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` |
| `-?` | mris_fix_topology.cpp:787 | same | `mris_fix_topology -?` (prints and stops) |
| `-h` | mris_fix_topology.cpp:787 | same | `mris_fix_topology -h` (prints and stops) |
| `-u` | mris_fix_topology.cpp:787 | same | `mris_fix_topology -u` (prints and stops) |
| `-v` (int) | mris_fix_topology.cpp:793 | diagnostic |  |
