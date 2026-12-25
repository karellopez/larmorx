# mris_fix_topology, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mris_fix_topology.cpp | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | yes: `mris_fix_topology -sdir . -threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 sub-16 rh` |

## Options (61 of 61, 3 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mris_fix_topology.cpp:105 | same | `mris_fix_topology -version` | long |
| `--all-info` | mris_fix_topology.cpp:105 | same | `mris_fix_topology --all-info` | long |
| `-all-info` | mris_fix_topology.cpp:105 | same | `mris_fix_topology -all-info` | long |
| `--help` | mris_fix_topology.cpp:355 | same | `mris_fix_topology --help` (prints and stops) | - |
| `--usage` | mris_fix_topology.cpp:355 | same | `mris_fix_topology --usage` (prints and stops) | - |
| `--version` | mris_fix_topology.cpp:359 | same | `mris_fix_topology --version` | long |
| `-name` (word) | mris_fix_topology.cpp:363 | same | `mris_fix_topology -threads 1 -mgz -sdir . -name qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | long |
| `-sphere` (word) | mris_fix_topology.cpp:363 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | yes: `mris_fix_topology -sdir . -threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 sub-16 rh` |
| `-inflated` (word) | mris_fix_topology.cpp:370 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | yes: `mris_fix_topology -sdir . -threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 sub-16 rh` |
| `-wm` (word) | mris_fix_topology.cpp:376 | same | `mris_fix_topology -wm wm -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | long |
| `-verbose` | mris_fix_topology.cpp:382 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -verbose...` | long |
| `-sphere_smooth` (int) | mris_fix_topology.cpp:388 | same | `mris_fix_topology -sphere_smooth 1 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd go...` | long |
| `-rusage` (word) | mris_fix_topology.cpp:397 | same | `mris_fix_topology -rusage ru.dat -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd gold...` | long |
| `-int` | mris_fix_topology.cpp:402 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -int -sm...` | long |
| `-verbose_low` | mris_fix_topology.cpp:407 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -verbose...` | long |
| `-warnings` | mris_fix_topology.cpp:413 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -warning...` | long |
| `-errors` | mris_fix_topology.cpp:419 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` | long |
| `-movie` | mris_fix_topology.cpp:426 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -ga -niters 3 -...` | long |
| `-intersect` (int) | mris_fix_topology.cpp:432 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` | long |
| `-mappings` (int) | mris_fix_topology.cpp:441 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -mapping...` | long |
| `-correct_defect` (int) | mris_fix_topology.cpp:450 | same | `mris_fix_topology -correct_defect 1 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd g...` | long |
| `-mri` (float) | mris_fix_topology.cpp:456 | same | `mris_fix_topology -mri 0.5 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | long |
| `-curv` (float) | mris_fix_topology.cpp:462 | same | `mris_fix_topology -curv 0.5 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | long |
| `-qcurv` (float) | mris_fix_topology.cpp:468 | same | `mris_fix_topology -qcurv 0.5 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden l...` | long |
| `-unmri` (float) | mris_fix_topology.cpp:474 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` | long |
| `-vol` (int) | mris_fix_topology.cpp:484 | same | `mris_fix_topology -vol 1 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | long |
| `-patches` (int) | mris_fix_topology.cpp:498 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` | long |
| `-generations` (int) | mris_fix_topology.cpp:505 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -generation...` | long |
| `-niters` (int) | mris_fix_topology.cpp:512 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` | long |
| `-optimize` | mris_fix_topology.cpp:519 | same | `mris_fix_topology -optimize -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noad...` | long |
| `-ga` | mris_fix_topology.cpp:538 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 golden lh` | yes: `mris_fix_topology -threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 sub-16 lh` |
| `-match` (int) | mris_fix_topology.cpp:557 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` | long |
| `-smooth` (int) | mris_fix_topology.cpp:569 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -int -sm...` | long |
| `-select` (int) | mris_fix_topology.cpp:582 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` | long |
| `-save` (int, word) | mris_fix_topology.cpp:595 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -save go...` | long |
| `-genetic` | mris_fix_topology.cpp:607 | same | `mris_fix_topology -genetic -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd...` | long |
| `-random` (int) | mris_fix_topology.cpp:617 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -random ...` | long |
| `-variable` (int) | mris_fix_topology.cpp:626 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -niters 3 -...` | long |
| `-eliminate` (int) | mris_fix_topology.cpp:639 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 -eliminate ...` | long |
| `-keep` (int) | mris_fix_topology.cpp:652 | same | `mris_fix_topology -keep 1 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | long |
| `-edge_table` (int) | mris_fix_topology.cpp:664 | same | `mris_fix_topology -edge_table 1 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golde...` | long |
| `-diag` | mris_fix_topology.cpp:677 | diagnostic |  | - |
| `-diagonly` | mris_fix_topology.cpp:682 | diagnostic |  | - |
| `-sdir` (word) | mris_fix_topology.cpp:689 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | yes: `mris_fix_topology -sdir . -threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 sub-16 rh` |
| `-wi` | mris_fix_topology.cpp:695 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -wi -suf...` | long |
| `-suffix` (word) | mris_fix_topology.cpp:701 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd -wi -suf...` | long |
| `-add` | mris_fix_topology.cpp:707 | same | `mris_fix_topology -add -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | long |
| `-noadd` | mris_fix_topology.cpp:712 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | long |
| `-openmp` (int) | mris_fix_topology.cpp:717 | same | `mris_fix_topology -openmp 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | long |
| `-threads` (int) | mris_fix_topology.cpp:717 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | yes: `mris_fix_topology -sdir . -threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 sub-16 rh` |
| `-orig` (word) | mris_fix_topology.cpp:733 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | yes: `mris_fix_topology -sdir . -threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 sub-16 rh` |
| `-defect` (word) | mris_fix_topology.cpp:739 | same | `mris_fix_topology -defect defects -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd gol...` | long |
| `-out` (word) | mris_fix_topology.cpp:745 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | yes: `mris_fix_topology -sdir . -threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 sub-16 rh` |
| `-brain` (word) | mris_fix_topology.cpp:751 | same | `mris_fix_topology -brain brain -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden...` | long |
| `-surf` (word) | mris_fix_topology.cpp:757 | same | `mris_fix_topology -surf surf -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden l...` | long |
| `-seed` (int) | mris_fix_topology.cpp:763 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 -noadd golden l...` | yes: `mris_fix_topology -sdir . -threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 sub-16 rh` |
| `-mgz` | mris_fix_topology.cpp:770 | same | `mris_fix_topology -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | yes: `mris_fix_topology -sdir . -threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -seed 1234 sub-16 rh` |
| `-nomgz` | mris_fix_topology.cpp:775 | same | `mris_fix_topology -nomgz -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | long |
| `-s` (int) | mris_fix_topology.cpp:782 | same | `mris_fix_topology -s 1 -threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -noadd golden lh` | long |
| `-?` | mris_fix_topology.cpp:787 | same | `mris_fix_topology -?` (prints and stops) | - |
| `-h` | mris_fix_topology.cpp:787 | same | `mris_fix_topology -h` (prints and stops) | - |
| `-u` | mris_fix_topology.cpp:787 | same | `mris_fix_topology -u` (prints and stops) | - |
| `-v` (int) | mris_fix_topology.cpp:793 | diagnostic |  | - |
| `-movies` | its help | help only | exit 1: unknown option -movies (`mris_fix_topology -movies`) | - |
