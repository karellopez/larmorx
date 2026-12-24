# mris_register, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_register.cpp | same | `mris_register -canon nosuch lh.sphere t.mgh lh.r0` |

## Options (77 of 80)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mris_register.cpp:679 | same | `mris_register --help` (prints and stops) |
| `--usage` | mris_register.cpp:679 | same | `mris_register --usage` (prints and stops) |
| `--version` | mris_register.cpp:683 | same | `mris_register --version` |
| `-trinarize` (float) | mris_register.cpp:687 | same | `mris_register -a 4 -n 2 -median -trinarize 0.3 lh.sphere t.mgh lh.r0` |
| `-median` | mris_register.cpp:693 | same | `mris_register -a 4 -n 2 -median -trinarize 0.3 lh.sphere t.mgh lh.r0` |
| `-vnum` (float, float) | mris_register.cpp:698 | same | `mris_register -vnum 0.5 0.5 -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` |
| `-distances` (float, float) | mris_register.cpp:698 | same | `mris_register -distances 0.5 0.5 -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` |
| `-nonorm` | mris_register.cpp:706 | same | `mris_register -a 4 -n 2 -nonorm lh.sphere t.mgh lh.r0` |
| `-vsmooth` | mris_register.cpp:711 | same | `mris_register -vsmooth -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` |
| `-sigma` (float) | mris_register.cpp:716 | same | `mris_register -a 4 -n 2 -sigma 1 p/surf/lh.sphere t.mgh lh.r0` |
| `-vector` | mris_register.cpp:727 | dead | it prints the fields and ends with status 1 (mris_register.cpp:727); both end alike: `mris_register -vector -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` |
| `-annot` (word) | mris_register.cpp:743 | same | `mris_register -a 4 -n 2 -annot aparc.annot lh.sphere t.mgh lh.r0` |
| `-keep-label` (word) | mris_register.cpp:749 | same | `mris_register -a 4 -n 2 -keep-label cortex.label lh.sphere t.mgh lh.r0` |
| `-init` | mris_register.cpp:755 | same | `mris_register -a 4 -n 2 -init lh.sphere t.mgh lh.r0` |
| `-addframe` (int, int, float, float) | mris_register.cpp:760 | same | `mris_register -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` |
| `-topology` | mris_register.cpp:814 | same | `mris_register -a 4 -n 2 -topology p/surf/lh.sphere t.mgh lh.r0` |
| `-rotate` (float, float, float) | mris_register.cpp:827 | same | `mris_register -a 4 -n 2 -rotate 3 -5 7 lh.sphere t.mgh lh.r0` |
| `-reg` (word) | mris_register.cpp:836 | same | `mris_register -a 4 -n 2 -reg ras.lta p/surf/lh.sphere t.mgh lh.r0` |
| `-reverse` | mris_register.cpp:841 | same | `mris_register -a 4 -n 2 -reverse lh.sphere t.mgh lh.r0` |
| `-min_degrees` (float) | mris_register.cpp:846 | same | `mris_register -a 4 -n 2 -min_degrees 8 -max_degrees 32 -nangles 4 p/surf/lh.sphere t.mgh lh.r0` |
| `-max_degrees` (float) | mris_register.cpp:854 | same | `mris_register -a 4 -n 2 -min_degrees 8 -max_degrees 32 -nangles 4 p/surf/lh.sphere t.mgh lh.r0` |
| `-nangles` (int) | mris_register.cpp:862 | same | `mris_register -a 4 -n 2 -min_degrees 8 -max_degrees 32 -nangles 4 p/surf/lh.sphere t.mgh lh.r0` |
| `-jacobian` (word) | mris_register.cpp:868 | same | `mris_register -nosulc -median -sigma 0.5 -a 4 -n 1 -jacobian lh.jac -remove_negative 0 lh.sphere t.mgh lh.r1` |
| `-dist` (float) | mris_register.cpp:874 | same | `mris_register -a 4 -n 2 -dist 0 -addframe 1 1 0 1 p/surf/lh.sphere t.mgh lh.r0` |
| `-norot` | mris_register.cpp:881 | same | `mris_register -a 4 -n 2 -norot lh.sphere t.mgh lh.r0` |
| `-inflated` | mris_register.cpp:886 | same | `mris_register -a 4 -n 2 -inflated -noinflated lh.sphere t.mgh lh.r0` |
| `-noinflated` | mris_register.cpp:891 | same | `mris_register -a 4 -n 2 -inflated -noinflated lh.sphere t.mgh lh.r0` |
| `-multi_scale` (int) | mris_register.cpp:896 | same | `mris_register -multi_scale 1 -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` |
| `-nsurfaces` (int) | mris_register.cpp:902 | same | `mris_register -a 4 -n 2 -nsurfaces 2 lh.sphere t.mgh lh.r0` |
| `-infname` (word) | mris_register.cpp:910 | same | `mris_register -a 4 -n 2 -infname inflated -a 256 lh.sphere t.mgh lh.r0` |
| `-nosulc` | mris_register.cpp:923 | same | `mris_register -a 4 -n 2 -nosulc lh.sphere t.mgh lh.r0` |
| `-sulc` (word) | mris_register.cpp:928 | same | `mris_register -a 4 -n 2 -sulc sulc lh.sphere t.mgh lh.r0` |
| `-surf0` (word) | mris_register.cpp:937 | same | `mris_register -surf0 inflated -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` |
| `-surf1` (word) | mris_register.cpp:945 | same | `mris_register -surf1 smoothwm -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` |
| `-surf2` (word) | mris_register.cpp:953 | same | `mris_register -a 4 -n 2 -1 -curv0 sulc -surf2 inflated lh.sphere s2/lh.sphere lh.r0` |
| `-curv0` (word) | mris_register.cpp:961 | same | `mris_register -a 4 -n 2 -1 -curv0 sulc -surf2 inflated lh.sphere s2/lh.sphere lh.r0` |
| `-curv1` (word) | mris_register.cpp:970 | same | `mris_register -curv1 sulc -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` |
| `-curv2` (word) | mris_register.cpp:979 | same | `mris_register -a 4 -n 2 -curv2 inflated.H lh.sphere t.mgh lh.r0` |
| `-threads` (int) | mris_register.cpp:987 | same | `mris_register -curv -threads 1 -a 16 -n 2 lh.sphere t.mgh lh.r0` |
| `-lm` | mris_register.cpp:995 | same | `mris_register -a 4 -n 2 -lm lh.sphere t.mgh lh.r0` |
| `-search` | mris_register.cpp:1000 | same | `mris_register -a 4 -n 2 -search lh.sphere t.mgh lh.r0` |
| `-dt` (float) | mris_register.cpp:1005 | same | `mris_register -a 4 -n 2 -m 0.5 -dt 0.3 lh.sphere t.mgh lh.r0` |
| `-area` (float) | mris_register.cpp:1012 | same | `mris_register -a 4 -n 2 -dist 2 -parea 0.1 -nlarea 0.5 -corr 0.5 -area 0.3 -spring 0.1 lh.sphere t.mgh lh.r0` |
| `-parea` (float) | mris_register.cpp:1019 | same | `mris_register -a 4 -n 2 -dist 2 -parea 0.1 -nlarea 0.5 -corr 0.5 -area 0.3 -spring 0.1 lh.sphere t.mgh lh.r0` |
| `-nlarea` (float) | mris_register.cpp:1026 | same | `mris_register -a 4 -n 2 -dist 2 -parea 0.1 -nlarea 0.5 -corr 0.5 -area 0.3 -spring 0.1 lh.sphere t.mgh lh.r0` |
| `-spring` (float) | mris_register.cpp:1033 | same | `mris_register -a 4 -n 2 -dist 2 -parea 0.1 -nlarea 0.5 -corr 0.5 -area 0.3 -spring 0.1 lh.sphere t.mgh lh.r0` |
| `-corr` (float) | mris_register.cpp:1040 | same | `mris_register -a 4 -n 2 -dist 2 -parea 0.1 -nlarea 0.5 -corr 0.5 -area 0.3 -spring 0.1 lh.sphere t.mgh lh.r0` |
| `-remove_negative` (int) | mris_register.cpp:1047 | same | `mris_register -a 4 -n 2 -remove_negative 0 lh.sphere t.mgh lh.r0` |
| `-curv` | mris_register.cpp:1054 | same | `mris_register -curv -n 0 surf/lh.sphere atlas.tif surf/lh.out` |
| `-nocurv` | mris_register.cpp:1059 | same | `mris_register -a 4 -n 2 -nocurv lh.sphere t.mgh lh.r0` |
| `-sreg` (word) | mris_register.cpp:1064 | same | `mris_register -a 4 -n 2 -sreg lh.start lh.sphere t.mgh lh.r0` |
| `-adaptive` | mris_register.cpp:1071 | same | `mris_register -adaptive -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` |
| `-nbrs` (int) | mris_register.cpp:1076 | same | `mris_register -a 4 -n 2 -nbrs 2 lh.sphere t.mgh lh.r0` |
| `-tol` (word) | mris_register.cpp:1082 | same | `mris_register -a 4 -n 2 -tol 1e-2 lh.sphere t.mgh lh.r0` |
| `-error_ratio` (float) | mris_register.cpp:1091 | same | `mris_register -error_ratio 0.5 -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` |
| `-dt_inc` (float) | mris_register.cpp:1097 | same | `mris_register -dt_inc 0.5 -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` |
| `-lap` (float) | mris_register.cpp:1103 | same | `mris_register -a 4 -n 2 -lap 1 p/surf/lh.sphere t.mgh lh.r0` |
| `-dt_dec` (float) | mris_register.cpp:1117 | same | `mris_register -dt_dec 0.5 -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` |
| `-ocorr` (float) | mris_register.cpp:1123 | same | `mris_register -a 4 -n 2 -e 5 -ocorr 2 -rusage x -overlay-dir y lh.sphere t.mgh lh.r0` |
| `-rusage` (word) | mris_register.cpp:1130 | same | `mris_register -a 4 -n 2 -e 5 -ocorr 2 -rusage x -overlay-dir y lh.sphere t.mgh lh.r0` |
| `-overlay` (float, word) | mris_register.cpp:1136 | same | `mris_register -dist 0 -sigma 2 -a 4 -n 2 -overlay ov 3 p/surf/lh.sphere t3.mgh lh.r0` |
| `-distance` (float, word) | mris_register.cpp:1164 | same | `mris_register -dist 0 -sigma 2 -a 4 -n 2 -distance ov 3 p/surf/lh.sphere t3one.mgh lh.r0` |
| `-canon` (word) | mris_register.cpp:1192 | same | `mris_register -canon nosuch lh.sphere t.mgh lh.r0` |
| `-nonmax` | mris_register.cpp:1198 | same | `mris_register -a 4 -n 2 -nonmax lh.sphere t.mgh lh.r0` |
| `-overlay-dir` (word) | mris_register.cpp:1203 | same | `mris_register -dist 0 -sigma 2 -a 4 -n 2 -overlay-dir other -overlay ov 3 p/surf/lh.sphere t3.mgh lh.r0` |
| `-m` (float) | mris_register.cpp:1210 | same | `mris_register -a 4 -n 2 -m 0.5 -dt 0.3 lh.sphere t.mgh lh.r0` |
| `-l` (word, word, word) | mris_register.cpp:1216 | same | `mris_register -a 4 -n 2 -sigma 2 -L held.label plain.gcs red lh.sphere t.mgh lh.r0` |
| `-e` (float) | mris_register.cpp:1244 | same | `mris_register -a 4 -n 2 -sigma 2 -E 0 -L held.label l.gcs red lh.sphere t.mgh lh.r0` |
| `-c` (word) | mris_register.cpp:1249 | same | `mris_register -a 4 -n 2 -c sulc lh.sphere t.mgh lh.r0` |
| `-a` (int) | mris_register.cpp:1253 | same | `mris_register -a 4 -n 2 p/surf/lh.sphere t.mgh lh.r0` |
| `-1` | mris_register.cpp:1258 | same | `mris_register -a 4 -n 2 -1 -s 0.5 lh.sphere s2/lh.sphere lh.r0` |
| `-s` (float) | mris_register.cpp:1262 | same | `mris_register -a 4 -n 2 -s 0.5 lh.sphere t.mgh lh.r0` |
| `-n` (int) | mris_register.cpp:1267 | diagnostic |  |
| `-w` (int) | mris_register.cpp:1272 | diagnostic |  |
| `-v` (int) | mris_register.cpp:1281 | diagnostic |  |
| `-o` (word) | mris_register.cpp:1285 | same | `mris_register -a 4 -n 2 -canon sphere -o smoothwm lh.sphere t.mgh lh.r0` |
| `-p` (int) | mris_register.cpp:1290 | same | `mris_register -a 4 -n 2 -p 2 lh.sphere t.mgh lh.r0` |
| `-?` | mris_register.cpp:1295 | same | `mris_register -?` (prints and stops) |
| `-h` | mris_register.cpp:1295 | same | `mris_register -h` (prints and stops) |
| `-u` | mris_register.cpp:1295 | same | `mris_register -u` (prints and stops) |
