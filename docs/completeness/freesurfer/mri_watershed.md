# mri_watershed, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_watershed.cpp | same | `mri_watershed -copy nu.mgz o.mgz` | yes: `mri_watershed --all-info` |

## Options (41 of 41, 2 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--help` | mri_watershed.cpp:591 | same | `mri_watershed --help` | yes: `mri_watershed --help` |
| `--usage` | mri_watershed.cpp:591 | same | `mri_watershed --usage` | yes: `mri_watershed --usage` |
| `-brain_atlas` (word, word) | mri_watershed.cpp:596 | same | `mri_watershed -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta nu.mgz o.mgz` | yes: `mri_watershed -T1 -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta T1.mgz brainmask.auto.mgz` |
| `-more` | mri_watershed.cpp:613 | same | `mri_watershed -T1 -more -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta T1.mgz o.mgz` | yes: `mri_watershed -T1 -more -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta T1.mgz o.mgz` |
| `-debug_voxel` (int, int, int) | mri_watershed.cpp:619 | diagnostic |  | - |
| `-T1` | mri_watershed.cpp:627 | same | `mri_watershed -T1 -wat T1.mgz o.mgz` | yes: `mri_watershed -T1 -wat -xmask small.mgz T1.mgz o.mgz` |
| `-noT1` | mri_watershed.cpp:633 | same | `mri_watershed -noT1 T1.mgz o.mgz` | yes: `mri_watershed -noT1 T1.mgz o.mgz` |
| `-useSRAS` | mri_watershed.cpp:639 | same | `mri_watershed -useSRAS -copy nu.mgz o.mgz` | yes: `mri_watershed -T1 -useSRAS -brainsurf ./s T1.mgz o.mgz` |
| `-less` | mri_watershed.cpp:650 | same | `mri_watershed -T1 -less -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta T1.mgz o.mgz` | yes: `mri_watershed -T1 -less -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta T1.mgz o.mgz` |
| `-copy` | mri_watershed.cpp:656 | same | `mri_watershed -copy nu.mgz o.mgz` | yes: `mri_watershed -copy -rusage ru.txt nu.mgz o.mgz` |
| `-wat+temp` | mri_watershed.cpp:662 | same | `mri_watershed -T1 -wat+temp T1.mgz o.mgz` | yes: `mri_watershed -T1 -wat+temp T1.mgz o.mgz` |
| `-first_temp` | mri_watershed.cpp:669 | same | `mri_watershed -T1 -first_temp -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta T1.mgz o.mgz` | yes: `mri_watershed -T1 -first_temp -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta T1.mgz o.mgz` |
| `-mask` (word, word) | mri_watershed.cpp:677 | same | `mri_watershed -T1 -wat -mask nu.mgz m.mgz -mask T1.mgz m2.mgz T1.mgz o.mgz` | yes: `mri_watershed -T1 -wat -mask nu.mgz m.mgz -mask T1.mgz m2.mgz T1.mgz o.mgz` |
| `-xmask` (word) | mri_watershed.cpp:689 | same | `mri_watershed -T1 -wat -xmask small.mgz T1.mgz o.mgz` | yes: `mri_watershed -T1 -wat -xmask small.mgz T1.mgz o.mgz` |
| `-sa-xmask` | mri_watershed.cpp:699 | same | `mri_watershed -sa-xmask T1.mgz o.mgz xm.mgz` | yes: `mri_watershed -sa-xmask T1.mgz o.mgz xm.mgz` |
| `-rusage` (word) | mri_watershed.cpp:719 | same | `mri_watershed -copy -rusage ru.txt nu.mgz o.mgz` | yes: `mri_watershed -copy -rusage ru.txt nu.mgz o.mgz` |
| `-LABEL` | mri_watershed.cpp:725 | same | `mri_watershed -T1 -surf ./s -LABEL T1.mgz o.mgz` | yes: `mri_watershed -T1 -surf ./s -LABEL T1.mgz o.mgz` |
| `-surf_debug` | mri_watershed.cpp:747 | diagnostic |  | - |
| `-brainsurf` (word) | mri_watershed.cpp:754 | same | `mri_watershed -T1 -brainsurf ./s T1.mgz o.mgz` | yes: `mri_watershed -T1 -brainsurf ./s T1.mgz o.mgz` |
| `-surf` (word) | mri_watershed.cpp:761 | same | `mri_watershed -T1 -surf ./s -LABEL T1.mgz o.mgz` | yes: `mri_watershed -T1 -surf ./s -LABEL T1.mgz o.mgz` |
| `-shk_br_surf` (int, word) | mri_watershed.cpp:769 | same | `mri_watershed -T1 -shk_br_surf 3 ./s T1.mgz o.mgz` | yes: `mri_watershed -T1 -shk_br_surf 3 ./s T1.mgz o.mgz` |
| `-dark` (int) | mri_watershed.cpp:777 | same | `mri_watershed -T1 -dark 0 T1.mgz o.mgz` | yes: `mri_watershed -T1 -dark 0 T1.mgz o.mgz` |
| `-wat` | mri_watershed.cpp:785 | same | `mri_watershed -T1 -wat T1.mgz o.mgz` | yes: `mri_watershed -T1 -wat -xmask small.mgz T1.mgz o.mgz` |
| `-no_ta` | mri_watershed.cpp:791 | same | `mri_watershed -T1 -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta -no_ta T1.mgz o.mgz` | yes: `mri_watershed -T1 -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta -no_ta T1.mgz o.mgz` |
| `-no_wta` | mri_watershed.cpp:797 | same | `mri_watershed -T1 -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta -no_wta T1.mgz o.mgz` | yes: `mri_watershed -T1 -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta -no_wta T1.mgz o.mgz` |
| `-atlas` | mri_watershed.cpp:803 | same | `mri_watershed -atlas -copy nu.mgz o.mgz` | yes: `mri_watershed -T1 -atlas -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta T1.mgz o.mgz` |
| `-no_seedpt` | mri_watershed.cpp:809 | same | `mri_watershed -T1 -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta -no_seedpt T1.mgz o.mgz` | yes: `mri_watershed -T1 -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta -no_seedpt T1.mgz o.mgz` |
| `-man` (int, int, int) | mri_watershed.cpp:815 | same | `mri_watershed -T1 -man 30 45 60 T1.mgz o.mgz` | yes: `mri_watershed -T1 -man 30 45 60 T1.mgz o.mgz` |
| `-xthresh` (float) | mri_watershed.cpp:824 | same | `mri_watershed -T1 -wat -xthresh 115.5 T1.mgz o.mgz` | yes: `mri_watershed -T1 -wat -xthresh 115.5 T1.mgz o.mgz` |
| `-keep` (word, word, word) | mri_watershed.cpp:831 | same | `mri_watershed -T1 -wat -keep pre.mgz post.mgz kept.mgz T1.mgz o.mgz` | yes: `mri_watershed -T1 -wat -keep pre.mgz post.mgz kept.mgz T1.mgz o.mgz` |
| `-n` | mri_watershed.cpp:858 | same | `mri_watershed -T1 -n T1.mgz o.mgz` | yes: `mri_watershed -T1 -n T1.mgz o.mgz` |
| `-s` (int, int, int) | mri_watershed.cpp:863 | same | `mri_watershed -T1 -s 1 1 1 -s 128 120 110 T1.mgz o.mgz` | yes: `mri_watershed -T1 -s 1 1 1 -s 128 120 110 T1.mgz o.mgz` |
| `-c` (int, int, int) | mri_watershed.cpp:890 | same | `mri_watershed -T1 -c 128 128 120 -r 75 T1.mgz o.mgz` | yes: `mri_watershed -T1 -c 128 128 120 -r 75 T1.mgz o.mgz` |
| `-b` (float) | mri_watershed.cpp:900 | same | `mri_watershed -T1 -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta -b 0.5 -w 0.6 T1.mgz o.mgz` | yes: `mri_watershed -T1 -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta -b 0.5 -w 0.6 T1.mgz o.mgz` |
| `-w` (float) | mri_watershed.cpp:909 | same | `mri_watershed -T1 -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta -b 0.5 -w 0.6 T1.mgz o.mgz` | yes: `mri_watershed -T1 -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta -b 0.5 -w 0.6 T1.mgz o.mgz` |
| `-r` (int) | mri_watershed.cpp:922 | same | `mri_watershed -T1 -c 128 128 120 -r 75 T1.mgz o.mgz` | yes: `mri_watershed -T1 -c 128 128 120 -r 75 T1.mgz o.mgz` |
| `-h` (int) | mri_watershed.cpp:931 | same | `mri_watershed -T1 -h 30 -t 60 T1.mgz o.mgz` | yes: `mri_watershed -T1 -h 30 -t 60 T1.mgz o.mgz` |
| `-t` (int) | mri_watershed.cpp:940 | same | `mri_watershed -T1 -h 30 -t 60 T1.mgz o.mgz` | yes: `mri_watershed -T1 -h 30 -t 60 T1.mgz o.mgz` |
| `--version` | mri_watershed.cpp:1002 | same | `mri_watershed --version` | yes: `mri_watershed --version` |
| `-version` | mri_watershed.cpp:1002 | same | `mri_watershed -version` | yes |
| `--all-info` | mri_watershed.cpp:1002 | same | `mri_watershed --all-info` | yes: `mri_watershed --all-info` |
| `-all-info` | mri_watershed.cpp:1002 | same | `mri_watershed -all-info` | yes |
| `-no-ta` | its help | help only | exit 1: Mode: unknown option -no-ta (`mri_watershed -no-ta`) | - |
