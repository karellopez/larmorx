# mri_normalize, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| the call without the options below | mri_normalize.cpp | same | `mri_normalize t1_u8_32.mgz out.mgz` | yes: `mri_normalize -g 1 -seed 1234 -mprage t1_u8_256.mgz out.mgz` | same |  |

## Options (59 of 59, 2 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `--version` | mri_normalize.cpp:173 | same | `mri_normalize --version` | yes: `mri_normalize --version t1_u8_32.mgz out.mgz` | same |  |
| `-version` | mri_normalize.cpp:173 | same | `mri_normalize -version` | yes: `mri_normalize -version t1_u8_32.mgz out.mgz` | same |  |
| `--all-info` | mri_normalize.cpp:173 | same | `mri_normalize --all-info` | yes: `mri_normalize --all-info t1_u8_32.mgz out.mgz` | same |  |
| `-all-info` | mri_normalize.cpp:173 | same | `mri_normalize -all-info` | yes: `mri_normalize -all-info t1_u8_32.mgz out.mgz` | same |  |
| `--help` | mri_normalize.cpp:1008 | same | `mri_normalize --help` | - | same |  |
| `--usage` | mri_normalize.cpp:1008 | same | `mri_normalize --usage` | - | same |  |
| `-no1d` | mri_normalize.cpp:1012 | same | `mri_normalize -seed 1234 -no1d t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -no1d t1_u8_32.mgz out.mgz` | same |  |
| `-T1` | mri_normalize.cpp:1017 | same | `mri_normalize -T1 t1_u8_32.mgz out.mgz` | yes: `mri_normalize -T1 t1_u8_32.mgz out.mgz` | same |  |
| `-T2` | mri_normalize.cpp:1022 | same | `mri_normalize -seed 1234 -T2 t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -T2 t1_u8_32.mgz out.mgz` | same |  |
| `-PD` | mri_normalize.cpp:1022 | same | `mri_normalize -seed 1234 -PD t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -PD t1_u8_32.mgz out.mgz` | same |  |
| `-nonmax_suppress` (int) | mri_normalize.cpp:1027 | same | `mri_normalize -seed 1234 -surface lh.white identity.nofile -aseg aseg_u8_32.mgz -nonmax_suppress 0 t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -surface lh.white identity.nofile -aseg aseg_u8_32.mgz -nonmax_suppress 0 t1_u8_32.mgz out.mgz` | refused | larmorx does not normalize inside a surface (-surface) yet |
| `-erode` (int) | mri_normalize.cpp:1034 | same | `mri_normalize -seed 1234 -renorm renorm_32.mgz -erode 1 t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -renorm renorm_32.mgz -erode 1 t1_u8_32.mgz out.mgz` | same |  |
| `-renorm` (word) | mri_normalize.cpp:1040 | same | `mri_normalize -seed 1234 -renorm renorm_u8_16.mgz t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -renorm renorm_u8_16.mgz t1_u8_32.mgz out.mgz` | same |  |
| `-checknorm` (float, float, word) | mri_normalize.cpp:1046 | same | `mri_normalize -seed 1234 -surface lh.white identity.nofile -checknorm t1_u8_32.mgz 90 120 t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -surface lh.white identity.nofile -checknorm t1_u8_32.mgz 90 120 t1_u8_32.mgz out.mgz` | refused | larmorx does not normalize inside a surface (-surface) yet |
| `-ATLAS` (int, word, word) | mri_normalize.cpp:1054 | same | `mri_normalize -seed 1234 -ATLAS @FS@RB_all_2020-01-02.gca s/mri/transforms/talairach.lta 5 s/mri/nu.mgz out.mgz` | yes: `mri_normalize -seed 1234 -ATLAS RB_all_2020-01-02.gca s/mri/transforms/talairach.lta 5 s/mri/nu.mgz out.mgz` | same |  |
| `-C` (word) | mri_normalize.cpp:1066 | same | `mri_normalize -seed 1234 -aseg aseg_u8_32.mgz -c cp.mgz t1_f32_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -aseg aseg_u8_32.mgz -c cp.mgz t1_f32_32.mgz out.mgz` | same |  |
| `-MASK` (word) | mri_normalize.cpp:1072 | same | `mri_normalize -seed 1234 -mask mask_32.mgz t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -mprage -aseg aseg.presurf.mgz -mask brainmask.mgz norm.mgz brain.mgz` | same |  |
| `-NOSKULL` | mri_normalize.cpp:1078 | same | `mri_normalize -seed 1234 -noskull t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -noskull t1_u8_32.mgz out.mgz` | same |  |
| `-GRAD` (float) | mri_normalize.cpp:1083 | same | `mri_normalize -seed 1234 -grad 8 t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -grad 8 t1_u8_32.mgz out.mgz` | same |  |
| `-MASK_SIGMA` (float) | mri_normalize.cpp:1089 | same | `mri_normalize -seed 1234 -surface lh.white identity.nofile -mask_sigma 1 5 t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -surface lh.white identity.nofile -mask_sigma 1 5 t1_u8_32.mgz out.mgz` | refused | larmorx does not normalize inside a surface (-surface) yet |
| `-MASK_ORIG` (float) | mri_normalize.cpp:1098 | same | `mri_normalize -seed 1234 -surface lh.white identity.nofile -mask_orig t1_u8_32.mgz 100 t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -surface lh.white identity.nofile -mask_orig t1_u8_32.mgz 100 t1_u8_32.mgz out.mgz` | refused | larmorx does not normalize inside a surface (-surface) yet |
| `-SURFACE` (word, word) | mri_normalize.cpp:1107 | same | `mri_normalize -seed 1234 -surface lh.white identity.nofile t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -surface lh.white identity.nofile t1_u8_32.mgz out.mgz` | refused | larmorx does not normalize inside a surface (-surface) yet |
| `-MIN_DIST` (float) | mri_normalize.cpp:1124 | same | `mri_normalize -MIN_DIST 0.5 t1_u8_32.mgz out.mgz` | yes: `mri_normalize -MIN_DIST 0.5 t1_u8_32.mgz out.mgz` | same |  |
| `-INTERIOR` (word, word) | mri_normalize.cpp:1131 | same | `mri_normalize -seed 1234 -no1d -interior lh.white rh.white t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -no1d -interior lh.white rh.white t1_u8_32.mgz out.mgz` | refused | larmorx does not use a surface's interior (-interior) yet |
| `-MGH_MPRAGE` | mri_normalize.cpp:1139 | same | `mri_normalize -seed 1234 -MGH_MPRAGE t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -MGH_MPRAGE t1_u8_32.mgz out.mgz` | same |  |
| `-MPRAGE` | mri_normalize.cpp:1139 | same | `mri_normalize -seed 1234 -mprage t1_u8_32.mgz out.mgz` | yes: `mri_normalize -g 1 -seed 1234 -mprage t1_u8_256.mgz out.mgz` | same |  |
| `-WASHU_MPRAGE` | mri_normalize.cpp:1145 | same | `mri_normalize -seed 1234 -washu_mprage t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -washu_mprage t1_u8_32.mgz out.mgz` | same |  |
| `-monkey` | mri_normalize.cpp:1152 | same | `mri_normalize -seed 1234 -monkey t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -monkey t1_u8_32.mgz out.mgz` | same |  |
| `-nosnr` | mri_normalize.cpp:1160 | same | `mri_normalize -nosnr t1_u8_32.mgz out.mgz` | yes: `mri_normalize -nosnr t1_u8_32.mgz out.mgz` | same |  |
| `-snr` | mri_normalize.cpp:1165 | same | `mri_normalize -snr -seed 1234 -r ctrl_f32_32.mgz bias_32.mgz t1_f32_32.mgz out.mgz` | yes: `mri_normalize -snr -seed 1234 -r ctrl_f32_32.mgz bias_32.mgz t1_f32_32.mgz out.mgz` | same |  |
| `-sigma` (float) | mri_normalize.cpp:1170 | same | `mri_normalize -seed 1234 -sigma 4 t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -sigma 4 t1_u8_32.mgz out.mgz` | same |  |
| `-no-gentle-cp` | mri_normalize.cpp:1177 | same | `mri_normalize -seed 1234 -f control.dat -no-gentle-cp t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -f control.dat -no-gentle-cp t1_u8_32.mgz out.mgz` | same |  |
| `-gentle-cp` | mri_normalize.cpp:1178 | same | `mri_normalize -gentle-cp t1_u8_32.mgz out.mgz` | yes: `mri_normalize -gentle-cp t1_u8_32.mgz out.mgz` | same |  |
| `-conform` | mri_normalize.cpp:1179 | same | `mri_normalize -conform t1_u8_32.mgz out.mgz` | yes: `mri_normalize -conform t1_u8_32.mgz out.mgz` | same |  |
| `-noconform` | mri_normalize.cpp:1186 | same | `mri_normalize -seed 1234 -noconform t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -noconform t1_u8_32.mgz out.mgz` | same |  |
| `-aseg` (word) | mri_normalize.cpp:1193 | same | `mri_normalize -seed 1234 -aseg aseg_32.mgz t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -mprage -aseg aseg.presurf.mgz -mask brainmask.mgz norm.mgz brain.mgz` | same |  |
| `-segmentation` (word) | mri_normalize.cpp:1193 | same | `mri_normalize -seed 1234 -segmentation aseg_32.mgz t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -segmentation aseg_32.mgz t1_u8_32.mgz out.mgz` | same |  |
| `-gentle` | mri_normalize.cpp:1200 | same | `mri_normalize -seed 1234 -gentle t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -gentle t1_u8_32.mgz out.mgz` | same |  |
| `-label` (word) | mri_normalize.cpp:1205 | same | `mri_normalize -seed 1234 -label ./pts.label in.mgz out.mgz` | yes | same |  |
| `-lonly` (word) | mri_normalize.cpp:1213 | same | `mri_normalize -seed 1234 -lonly ./pts.label in.mgz out.mgz` | yes | same |  |
| `-label_only` (word) | mri_normalize.cpp:1213 | same | `mri_normalize -seed 1234 -label_only ./pts.label in.mgz out.mgz` | yes | same |  |
| `-labelonly` (word) | mri_normalize.cpp:1213 | same | `mri_normalize -seed 1234 -labelonly ./pts.label in.mgz out.mgz` | yes | same |  |
| `-file_only` (word) | mri_normalize.cpp:1225 | same | `mri_normalize -seed 1234 -file_only control.dat t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -file_only control.dat t1_u8_32.mgz out.mgz` | same |  |
| `-fonly` (word) | mri_normalize.cpp:1225 | same | `mri_normalize -seed 1234 -fonly control.dat t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -fonly control.dat t1_u8_32.mgz out.mgz` | same |  |
| `-fileonly` (word) | mri_normalize.cpp:1225 | same | `mri_normalize -seed 1234 -fileonly control.dat t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -fileonly control.dat t1_u8_32.mgz out.mgz` | same |  |
| `-seed` (int) | mri_normalize.cpp:1237 | same | `mri_normalize -seed 1234 t1_f32_32.mgz out.mgz` | yes: `mri_normalize -g 1 -seed 1234 -mprage t1_u8_256.mgz out.mgz` | same |  |
| `-d` (int, int, int) | mri_normalize.cpp:1246 | diagnostic |  | - | - |  |
| `-v` (int, int, int) | mri_normalize.cpp:1253 | diagnostic |  | - | - |  |
| `-p` (int) | mri_normalize.cpp:1260 | same | `mri_normalize -p 1 t1_u8_32.mgz out.mgz` | yes: `mri_normalize -p 1 t1_u8_32.mgz out.mgz` | same |  |
| `-r` (word, word) | mri_normalize.cpp:1269 | same | `mri_normalize -seed 1234 -r ctrl_f32_32.mgz bias_32.mgz t1_f32_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -r ctrl_f32_32.mgz bias_32.mgz t1_f32_32.mgz out.mgz` | same |  |
| `-l` (word, word) | mri_normalize.cpp:1277 | same | `mri_normalize -seed 1234 -l ctrl_32.mgz bias_32.mgz t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -l ctrl_32.mgz bias_32.mgz t1_u8_32.mgz out.mgz` | same |  |
| `-w` (word, word) | mri_normalize.cpp:1286 | same | `mri_normalize -seed 1234 -w ctrl.mgz bias.mgz t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -w ctrl.mgz bias.mgz t1_u8_32.mgz out.mgz` | same |  |
| `-f` (word) | mri_normalize.cpp:1293 | same | `mri_normalize -seed 1234 -f control.dat t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -f control.dat t1_u8_32.mgz out.mgz` | same |  |
| `-a` (float) | mri_normalize.cpp:1299 | same | `mri_normalize -seed 1234 -sigma 2 -a 20 -b 6 t1_u8_64.mgz out.mgz` | yes: `mri_normalize -seed 1234 -sigma 2 -a 20 -b 6 t1_u8_64.mgz out.mgz` | same |  |
| `-b` (float) | mri_normalize.cpp:1306 | same | `mri_normalize -seed 1234 -sigma 2 -a 20 -b 6 t1_u8_64.mgz out.mgz` | yes: `mri_normalize -seed 1234 -sigma 2 -a 20 -b 6 t1_u8_64.mgz out.mgz` | same |  |
| `-g` (float) | mri_normalize.cpp:1313 | same | `mri_normalize -g 1 -seed 1234 -mprage in.mgz out.mgz` | yes: `mri_normalize -g 1 -seed 1234 -mprage t1_u8_256.mgz out.mgz` | same |  |
| `-n` (int) | mri_normalize.cpp:1323 | same | `mri_normalize -seed 1234 -n 0 t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -n 0 t1_u8_32.mgz out.mgz` | same |  |
| `-?` | mri_normalize.cpp:1328 | same | `mri_normalize -?` | yes: `mri_normalize -? t1_u8_32.mgz out.mgz` | same |  |
| `-u` | mri_normalize.cpp:1328 | same | `mri_normalize -u` | - | same |  |
| `-h` | mri_normalize.cpp:1328 | same | `mri_normalize -h` | yes: `mri_normalize -h t1_u8_32.mgz out.mgz` | same |  |
| `-prune` (<boolean>) | its help | same | `mri_normalize -seed 1234 -prune 1 t1_u8_32.mgz out.mgz` | yes: `mri_normalize -seed 1234 -prune 1 t1_u8_32.mgz out.mgz` | same |  |
