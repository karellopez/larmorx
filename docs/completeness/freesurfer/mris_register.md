# mris_register, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mris_register.cpp | same | `mris_register -n 0 lh.smoothwm at.tif lh.o` | yes: `mris_register -curv -threads 1 ../surf/rh.sphere rh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif ../surf/rh.sphere.reg` |

## Options (81 of 81, 2 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mris_register.cpp:146 | same | `mris_register -version` | long |
| `--all-info` | mris_register.cpp:146 | same | `mris_register --all-info` | long |
| `-all-info` | mris_register.cpp:146 | same | `mris_register -all-info` | long |
| `--help` | mris_register.cpp:679 | same | `mris_register --help` (prints and stops) | - |
| `--usage` | mris_register.cpp:679 | same | `mris_register --usage` (prints and stops) | - |
| `--version` | mris_register.cpp:683 | same | `mris_register --version` | long |
| `-trinarize` (float) | mris_register.cpp:687 | same | `mris_register -a 4 -n 2 -median -trinarize 0.3 lh.sphere t.mgh lh.r0` | long |
| `-median` | mris_register.cpp:693 | same | `mris_register -a 4 -n 2 -median -trinarize 0.3 lh.sphere t.mgh lh.r0` | long |
| `-vnum` (float, float) | mris_register.cpp:698 | same | `mris_register -n 1 -a 16 -vnum 3 2 lh.sphere at.tif lh.o` | long |
| `-distances` (float, float) | mris_register.cpp:698 | same | `mris_register -n 1 -a 16 -distances 3 2 lh.sphere at.tif lh.o` | long |
| `-nonorm` | mris_register.cpp:706 | same | `mris_register -a 4 -n 2 -nonorm lh.sphere t.mgh lh.r0` | long |
| `-vsmooth` | mris_register.cpp:711 | same | `mris_register -vsmooth -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` | long |
| `-sigma` (float) | mris_register.cpp:716 | same | `mris_register -a 4 -n 2 -sigma 1 p/surf/lh.sphere t.mgh lh.r0` | long |
| `-vector` | mris_register.cpp:727 | dead | it prints a list and ends with status 1; both end alike: `mris_register -vector -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` | - |
| `-annot` (word) | mris_register.cpp:743 | same | `mris_register -a 4 -n 2 -annot aparc.annot lh.sphere t.mgh lh.r0` | long |
| `-keep-label` (word) | mris_register.cpp:749 | same | `mris_register -a 4 -n 2 -keep-label cortex.label lh.sphere t.mgh lh.r0` | long |
| `-init` | mris_register.cpp:755 | same | `mris_register -a 4 -n 2 -init lh.sphere t.mgh lh.r0` | long |
| `-addframe` (int, int, float, float) | mris_register.cpp:760 | same | `mris_register -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` | long |
| `-topology` | mris_register.cpp:814 | same | `mris_register -a 4 -n 2 -topology p/surf/lh.sphere t.mgh lh.r0` | long |
| `-rotate` (float, float, float) | mris_register.cpp:827 | same | `mris_register -a 4 -n 2 -rotate 3 -5 7 lh.sphere t.mgh lh.r0` | long |
| `-reg` (word) | mris_register.cpp:836 | same | `mris_register -a 4 -n 2 -reg ras.lta p/surf/lh.sphere t.mgh lh.r0` | long |
| `-reverse` | mris_register.cpp:841 | same | `mris_register -a 4 -n 2 -reverse lh.sphere t.mgh lh.r0` | long |
| `-min_degrees` (float) | mris_register.cpp:846 | same | `mris_register -a 4 -n 2 -min_degrees 8 -max_degrees 32 -nangles 4 p/surf/lh.sphere t.mgh lh.r0` | long |
| `-max_degrees` (float) | mris_register.cpp:854 | same | `mris_register -a 4 -n 2 -min_degrees 8 -max_degrees 32 -nangles 4 p/surf/lh.sphere t.mgh lh.r0` | long |
| `-nangles` (int) | mris_register.cpp:862 | same | `mris_register -n 0 -nangles 0 -norot lh.sphere at.tif lh.o` | long |
| `-jacobian` (word) | mris_register.cpp:868 | same | `mris_register -n 0 -norot -jacobian no/x lh.sphere at.tif lh.o` | long |
| `-dist` (float) | mris_register.cpp:874 | same | `mris_register -a 4 -n 2 -dist 0 -addframe 1 1 0 1 p/surf/lh.sphere t.mgh lh.r0` | long |
| `-norot` | mris_register.cpp:881 | same | `mris_register -norot -n 0 lh.sphere at.tif lh.o` | long |
| `-inflated` | mris_register.cpp:886 | same | `mris_register -inflated -n 0 lh.sphere at.tif lh.o` | long |
| `-noinflated` | mris_register.cpp:891 | same | `mris_register -a 4 -n 2 -inflated -noinflated lh.sphere t.mgh lh.r0` | long |
| `-multi_scale` (int) | mris_register.cpp:896 | same | `mris_register -n 0 -norot -sigma 2 -trinarize 0.5 -nangles 4 -min_degrees 1 -max_degrees 32 -multi_scale 0 -nsurfaces 2 -ocorr 2 -e 5 -p 3 -median -in...` | long |
| `-nsurfaces` (int) | mris_register.cpp:902 | same | `mris_register -n 2 -a 4 -nsurfaces 1 lh.sphere at.tif lh.o` | long |
| `-infname` (word) | mris_register.cpp:910 | same | `mris_register -a 4 -n 2 -infname inflated -a 256 lh.sphere t.mgh lh.r0` | long |
| `-nosulc` | mris_register.cpp:923 | same | `mris_register -n 0 -nosulc lh.sphere at.tif lh.o` | long |
| `-sulc` (word) | mris_register.cpp:928 | same | `mris_register -a 4 -n 2 -sulc sulc lh.sphere t.mgh lh.r0` | long |
| `-surf0` (word) | mris_register.cpp:937 | same | `mris_register -surf0 inflated -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` | long |
| `-surf1` (word) | mris_register.cpp:945 | same | `mris_register -surf1 smoothwm -a 4 -n 2 -addframe 1 1 0 0 p/surf/lh.sphere t.mgh lh.r0` | long |
| `-surf2` (word) | mris_register.cpp:953 | same | `mris_register -n 2 -a 4 -surf2 white lh.sphere at.tif lh.o` | long |
| `-curv0` (word) | mris_register.cpp:961 | same | `mris_register -a 4 -n 2 -1 -curv0 sulc -surf2 inflated lh.sphere s2/lh.sphere lh.r0` | long |
| `-curv1` (word) | mris_register.cpp:970 | same | `mris_register -n 2 -a 4 -curv0 sulc -curv1 inflated.H -curv2 sulc lh.sphere at.tif lh.o` | long |
| `-curv2` (word) | mris_register.cpp:979 | same | `mris_register -a 4 -n 2 -curv2 inflated.H lh.sphere t.mgh lh.r0` | long |
| `-threads` (int) | mris_register.cpp:987 | same | `mris_register -curv -threads 1 -a 16 -n 2 lh.sphere t.mgh lh.r0` | yes: `mris_register -curv -threads 1 ../surf/rh.sphere rh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif ../surf/rh.sphere.reg` |
| `-lm` | mris_register.cpp:995 | same | `mris_register -lm -n 0 lh.sphere at.tif lh.o` | long |
| `-search` | mris_register.cpp:1000 | same | `mris_register -search -n 0 lh.sphere at.tif lh.o` | long |
| `-dt` (float) | mris_register.cpp:1005 | same | `mris_register -a 4 -n 2 -m 0.5 -dt 0.3 lh.sphere t.mgh lh.r0` | long |
| `-area` (float) | mris_register.cpp:1012 | same | `mris_register -a 4 -n 2 -dist 2 -parea 0.1 -nlarea 0.5 -corr 0.5 -area 0.3 -spring 0.1 lh.sphere t.mgh lh.r0` | long |
| `-parea` (float) | mris_register.cpp:1019 | same | `mris_register -a 4 -n 2 -dist 2 -parea 0.1 -nlarea 0.5 -corr 0.5 -area 0.3 -spring 0.1 lh.sphere t.mgh lh.r0` | long |
| `-nlarea` (float) | mris_register.cpp:1026 | same | `mris_register -a 4 -n 2 -dist 2 -parea 0.1 -nlarea 0.5 -corr 0.5 -area 0.3 -spring 0.1 lh.sphere t.mgh lh.r0` | long |
| `-spring` (float) | mris_register.cpp:1033 | same | `mris_register -spring 0.2 -s 0.7 -a 64 -n 0 -tol 0.3 -nbrs 2 lh.sphere at.tif lh.o` | long |
| `-corr` (float) | mris_register.cpp:1040 | same | `mris_register -a 4 -n 2 -dist 2 -parea 0.1 -nlarea 0.5 -corr 0.5 -area 0.3 -spring 0.1 lh.sphere t.mgh lh.r0` | long |
| `-remove_negative` (int) | mris_register.cpp:1047 | same | `mris_register -a 4 -n 2 -remove_negative 0 lh.sphere t.mgh lh.r0` | long |
| `-curv` | mris_register.cpp:1054 | same | `mris_register -curv -n 0 surf/lh.sphere atlas.tif surf/lh.out` | yes: `mris_register -curv -threads 1 ../surf/rh.sphere rh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif ../surf/rh.sphere.reg` |
| `-nocurv` | mris_register.cpp:1059 | same | `mris_register -n 0 -nocurv lh.sphere at.tif lh.o` | long |
| `-sreg` (word) | mris_register.cpp:1064 | same | `mris_register -a 4 -n 2 -sreg lh.start lh.sphere t.mgh lh.r0` | long |
| `-adaptive` | mris_register.cpp:1071 | same | `mris_register -adaptive -dt_inc 1.3 -n 0 lh.sphere at.tif lh.o` | long |
| `-nbrs` (int) | mris_register.cpp:1076 | same | `mris_register -a 4 -n 2 -nbrs 2 lh.sphere t.mgh lh.r0` | long |
| `-tol` (word) | mris_register.cpp:1082 | same | `mris_register -a 4 -n 2 -tol 1e-2 lh.sphere t.mgh lh.r0` | long |
| `-error_ratio` (float) | mris_register.cpp:1091 | same | `mris_register -n 1 -a 1 -dt_inc 1.0055 -dt_dec 0.5155 -error_ratio 1.0445 -nocurv lh.sphere at.tif lh.o` | long |
| `-dt_inc` (float) | mris_register.cpp:1097 | same | `mris_register -adaptive -dt_inc 1.3 -n 0 lh.sphere at.tif lh.o` | long |
| `-lap` (float) | mris_register.cpp:1103 | same | `mris_register -a 4 -n 2 -lap 1 p/surf/lh.sphere t.mgh lh.r0` | long |
| `-dt_dec` (float) | mris_register.cpp:1117 | same | `mris_register -n 1 -a 1 -dt_inc 1.0055 -dt_dec 0.5155 -error_ratio 1.0445 -nocurv lh.sphere at.tif lh.o` | long |
| `-ocorr` (float) | mris_register.cpp:1123 | same | `mris_register -a 4 -n 2 -e 5 -ocorr 2 -rusage x -overlay-dir y lh.sphere t.mgh lh.r0` | long |
| `-rusage` (word) | mris_register.cpp:1130 | same | `mris_register -a 4 -n 2 -e 5 -ocorr 2 -rusage x -overlay-dir y lh.sphere t.mgh lh.r0` | long |
| `-overlay` (float, word) | mris_register.cpp:1136 | same | `mris_register -dist 0 -sigma 2 -a 4 -n 2 -overlay ov 3 p/surf/lh.sphere t3.mgh lh.r0` | long |
| `-distance` (float, word) | mris_register.cpp:1164 | same | `mris_register -dist 0 -sigma 2 -a 4 -n 2 -distance ov 3 p/surf/lh.sphere t3one.mgh lh.r0` | long |
| `-canon` (word) | mris_register.cpp:1192 | same | `mris_register -canon nosuch lh.sphere t.mgh lh.r0` | long |
| `-nonmax` | mris_register.cpp:1198 | same | `mris_register -a 4 -n 2 -nonmax lh.sphere t.mgh lh.r0` | long |
| `-overlay-dir` (word) | mris_register.cpp:1203 | same | `mris_register -dist 0 -sigma 2 -a 4 -n 2 -overlay-dir other -overlay ov 3 p/surf/lh.sphere t3.mgh lh.r0` | long |
| `-m` (float) | mris_register.cpp:1210 | same | `mris_register -a 4 -n 2 -m 0.5 -dt 0.3 lh.sphere t.mgh lh.r0` | long |
| `-l` (word, word, word) | mris_register.cpp:1216 | same | `mris_register -a 4 -n 2 -sigma 2 -L held.label plain.gcs red lh.sphere t.mgh lh.r0` | long |
| `-e` (float) | mris_register.cpp:1244 | same | `mris_register -a 4 -n 2 -sigma 2 -E 0 -L held.label l.gcs red lh.sphere t.mgh lh.r0` | long |
| `-c` (word) | mris_register.cpp:1249 | same | `mris_register -a 4 -n 2 -c sulc lh.sphere t.mgh lh.r0` | long |
| `-a` (int) | mris_register.cpp:1253 | same | `mris_register -a 4 -n 2 p/surf/lh.sphere t.mgh lh.r0` | long |
| `-1` | mris_register.cpp:1258 | same | `mris_register -a 4 -n 2 -1 -s 0.5 lh.sphere s2/lh.sphere lh.r0` | long |
| `-s` (float) | mris_register.cpp:1262 | same | `mris_register -a 4 -n 2 -s 0.5 lh.sphere t.mgh lh.r0` | long |
| `-n` (int) | mris_register.cpp:1267 | same | `mris_register -n 0 lh.smoothwm at.tif lh.o` | long |
| `-w` (int) | mris_register.cpp:1272 | diagnostic |  | - |
| `-v` (int) | mris_register.cpp:1281 | diagnostic |  | - |
| `-o` (word) | mris_register.cpp:1285 | same | `mris_register -a 4 -n 2 -canon sphere -o smoothwm lh.sphere t.mgh lh.r0` | long |
| `-p` (int) | mris_register.cpp:1290 | same | `mris_register -a 4 -n 2 -p 2 lh.sphere t.mgh lh.r0` | long |
| `-?` | mris_register.cpp:1295 | same | `mris_register -?` (prints and stops) | - |
| `-h` | mris_register.cpp:1295 | same | `mris_register -h` (prints and stops) | - |
| `-u` | mris_register.cpp:1295 | same | `mris_register -u` (prints and stops) | - |
