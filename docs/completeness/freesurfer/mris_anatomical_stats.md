# mris_anatomical_stats, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mris_anatomical_stats.cpp | same | `mris_anatomical_stats -no-th3 -f t5 subj lh` | yes: `mris_anatomical_stats -no-th3 -mgz -cortex ../label/lh.cortex.label -f ../stats/lh.aparc.stats -b -a ../label/lh.aparc.annot -c ../label/aparc.annot.c...` |

## Options (31 of 31, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mris_anatomical_stats.cpp:110 | same | `mris_anatomical_stats -version` | yes: `mris_anatomical_stats -version -no-th3 -f t5 subj lh` |
| `--all-info` | mris_anatomical_stats.cpp:110 | same | `mris_anatomical_stats --all-info` | yes: `mris_anatomical_stats --all-info -no-th3 -f t5 subj lh` |
| `-all-info` | mris_anatomical_stats.cpp:110 | same | `mris_anatomical_stats -all-info` | yes: `mris_anatomical_stats -all-info -no-th3 -f t5 subj lh` |
| `--help` | mris_anatomical_stats.cpp:1121 | same | `mris_anatomical_stats --help` (prints and stops) | - |
| `--usage` | mris_anatomical_stats.cpp:1121 | same | `mris_anatomical_stats --usage` (prints and stops) | - |
| `--version` | mris_anatomical_stats.cpp:1125 | same | `mris_anatomical_stats --version` | yes |
| `-suffix` (word) | mris_anatomical_stats.cpp:1129 | same | `mris_anatomical_stats -suffix x -u -no-th3 subj lh` | yes |
| `-log` (word) | mris_anatomical_stats.cpp:1134 | same | `mris_anatomical_stats -log l1 -no-th3 subj lh` | yes |
| `-nsmooth` (int) | mris_anatomical_stats.cpp:1140 | same | `mris_anatomical_stats -nsmooth 1 -no-th3 -f t5 subj lh` | yes |
| `-noheader` | mris_anatomical_stats.cpp:1146 | same | `mris_anatomical_stats -log l2 -noheader -b -no-th3 subj lh` | yes |
| `-white` (word) | mris_anatomical_stats.cpp:1151 | same | `mris_anatomical_stats -no-th3 -white pial -pial white subj lh mid` | yes |
| `-pial` (word) | mris_anatomical_stats.cpp:1157 | same | `mris_anatomical_stats -no-th3 -white pial -pial white subj lh mid` | yes |
| `-sdir` (word) | mris_anatomical_stats.cpp:1163 | same | `mris_anatomical_stats -sdir . -no-th3 subj lh` | yes |
| `-mgz` | mris_anatomical_stats.cpp:1176 | same | `mris_anatomical_stats -no-th3 -mgz -f t3 -b -a parts.annot subj lh white` | yes: `mris_anatomical_stats -no-th3 -mgz -cortex ../label/lh.cortex.label -f ../stats/lh.aparc.stats -b -a ../label/lh.aparc.annot -c ../label/aparc.annot.c...` |
| `-COR` | mris_anatomical_stats.cpp:1181 | same | `mris_anatomical_stats -COR -no-th3 -f t5 subj lh` | yes |
| `-cortex` (word) | mris_anatomical_stats.cpp:1186 | same | `mris_anatomical_stats -crosscheck -cortex subj/label/lh.cortex.label -a parts.annot -f t12 -no-th3 subj lh` | yes: `mris_anatomical_stats -no-th3 -mgz -cortex ../label/lh.cortex.label -f ../stats/lh.aparc.stats -b -a ../label/lh.aparc.annot -c ../label/aparc.annot.c...` |
| `-crosscheck` | mris_anatomical_stats.cpp:1198 | same | `mris_anatomical_stats -crosscheck -no-th3 -f t14 subj lh mid` | yes |
| `-noglobal` | mris_anatomical_stats.cpp:1204 | same | `mris_anatomical_stats -th3 -a parts.annot -f t4 -noglobal subj lh mid` | yes |
| `-th3` | mris_anatomical_stats.cpp:1209 | same | `mris_anatomical_stats -th3 -a parts.annot -f t4 -noglobal subj lh mid` | yes |
| `-no-th3` | mris_anatomical_stats.cpp:1215 | same | `mris_anatomical_stats -no-th3 -f t5 subj lh` | yes: `mris_anatomical_stats -no-th3 -mgz -cortex ../label/lh.cortex.label -f ../stats/lh.aparc.stats -b -a ../label/lh.aparc.annot -c ../label/aparc.annot.c...` |
| `-t` (word) | mris_anatomical_stats.cpp:1221 | same | `mris_anatomical_stats -t missing -no-th3 subj lh` | yes |
| `-l` (word) | mris_anatomical_stats.cpp:1226 | same | `mris_anatomical_stats -l ./subj/label/lh.part.label -no-th3 -f t8 subj lh` | yes |
| `-m` (word) | mris_anatomical_stats.cpp:1231 | same | `mris_anatomical_stats -m aseg -h h2 -no-th3 subj lh` | yes |
| `-h` (word) | mris_anatomical_stats.cpp:1237 | same | `mris_anatomical_stats -h h1 -no-th3 subj lh` | yes |
| `-v` (int) | mris_anatomical_stats.cpp:1246 | diagnostic |  | - |
| `-a` (word) | mris_anatomical_stats.cpp:1250 | same | `mris_anatomical_stats -l lh.part.label -a parts.annot -no-th3 -f t10 subj lh` | yes: `mris_anatomical_stats -no-th3 -mgz -cortex ../label/lh.cortex.label -f ../stats/lh.aparc.stats -b -a ../label/lh.aparc.annot -c ../label/aparc.annot.c...` |
| `-c` (word) | mris_anatomical_stats.cpp:1256 | same | `mris_anatomical_stats -c out.ctab -l lh.part.label -a parts.annot -no-th3 -f t10 subj lh` | yes: `mris_anatomical_stats -no-th3 -mgz -cortex ../label/lh.cortex.label -f ../stats/lh.aparc.stats -b -a ../label/lh.aparc.annot -c ../label/aparc.annot.c...` |
| `-i` (float, float) | mris_anatomical_stats.cpp:1260 | same | `mris_anatomical_stats -i 1 2.5 -no-th3 -a parts.annot subj lh` | yes |
| `-b` | mris_anatomical_stats.cpp:1268 | same | `mris_anatomical_stats -log l2 -noheader -b -no-th3 subj lh` | yes: `mris_anatomical_stats -no-th3 -mgz -cortex ../label/lh.cortex.label -f ../stats/lh.aparc.stats -b -a ../label/lh.aparc.annot -c ../label/aparc.annot.c...` |
| `-f` (word) | mris_anatomical_stats.cpp:1272 | same | `mris_anatomical_stats -no-th3 -f t5 subj lh` | yes: `mris_anatomical_stats -no-th3 -mgz -cortex ../label/lh.cortex.label -f ../stats/lh.aparc.stats -b -a ../label/lh.aparc.annot -c ../label/aparc.annot.c...` |
| `-?` | mris_anatomical_stats.cpp:1276 | same | `mris_anatomical_stats -suffix x -? -no-th3 subj lh` | yes |
| `-u` | mris_anatomical_stats.cpp:1276 | same | `mris_anatomical_stats -suffix x -u -no-th3 subj lh` | yes |
