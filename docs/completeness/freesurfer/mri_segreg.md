# mri_segreg, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_segreg.cpp | same | `mri_segreg --cf cost.txt` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg bbr.pass1.dat --subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --su...` |

## Options (100 of 100, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mri_segreg.cpp:370 | same | `mri_segreg -version` | yes: `mri_segreg -version --cf cost.txt` |
| `--all-info` | mri_segreg.cpp:370 | same | `mri_segreg --all-info` | yes |
| `-all-info` | mri_segreg.cpp:370 | same | `mri_segreg -all-info` | yes |
| `--help` | mri_segreg.cpp:1051 | same | `mri_segreg --help` (prints and stops) | - |
| `--version` | mri_segreg.cpp:1052 | same | `mri_segreg --version` | yes |
| `--debug` | mri_segreg.cpp:1053 | diagnostic |  | - |
| `--profile` | mri_segreg.cpp:1054 | same | `mri_segreg --profile --cf cost.txt` | yes |
| `--abs` | mri_segreg.cpp:1055 | same | `mri_segreg --mov signed.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --abs` | yes |
| `--no-abs` | mri_segreg.cpp:1056 | same | `mri_segreg --mov signed.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --abs --no-abs` | yes |
| `--no-cortex-label` | mri_segreg.cpp:1057 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --no-cortex-label` | yes |
| `--brute_trans` (float, float, float) | mri_segreg.cpp:1058 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --brute -1 1 1 --brute_trans -4 4 2` | yes |
| `--brute` (float, float, float) | mri_segreg.cpp:1066 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --brute 2 -2 1` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg bbr.pass1.dat --subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --su...` |
| `--gm-proj-frac` (float) | mri_segreg.cpp:1074 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --gm-proj-frac 0.3` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg bbr.pass1.dat --subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --su...` |
| `--wm-proj-frac` (float) | mri_segreg.cpp:1081 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --wm-proj-frac 0.4` | yes |
| `--gm-proj-abs` (float) | mri_segreg.cpp:1088 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --gm-proj-abs 1.5` | yes |
| `--wm-proj-abs` (float) | mri_segreg.cpp:1095 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --wm-proj-abs 1` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg out.dat --interp trilinear --wm-proj-abs 2 --tol 1e-8 --tol1d 1e-3 --c0 0 --mincost out.dat...` |
| `--mid-frame` | mri_segreg.cpp:1102 | same | `mri_segreg --mov three.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --mid-frame` | yes |
| `--no-mask` | mri_segreg.cpp:1103 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --mask --no-mask` | yes |
| `--mask` | mri_segreg.cpp:1104 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --mask` | yes |
| `--exclude-zero-voxels` | mri_segreg.cpp:1105 | same | `mri_segreg --mov hole.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --include-zero-voxels --exclude-zero-voxels` | yes |
| `--include-zero-voxels` | mri_segreg.cpp:1106 | same | `mri_segreg --include-zero-voxels --penalty-abs x --cf cost.txt` | yes |
| `--lh-mask` (word) | mri_segreg.cpp:1107 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --lh-only --lh-mask short.mgh` | yes |
| `--rh-mask` (word) | mri_segreg.cpp:1114 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --rh-mask rh.mask.mgh` | yes |
| `--sd` (word) | mri_segreg.cpp:1121 | same | `mri_segreg --mov func.mgz --init-reg sd.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --sd sub` | yes |
| `--label` (word) | mri_segreg.cpp:1127 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --label part.label` | yes |
| `--surf` (word) | mri_segreg.cpp:1134 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --surf orig` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg bbr.pass1.dat --subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --su...` |
| `--lh-only` | mri_segreg.cpp:1138 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --lh-only` | yes |
| `--rh-only` | mri_segreg.cpp:1139 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --rh-only` | yes |
| `--surf-cost` (word) | mri_segreg.cpp:1145 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --surf-cost cost` | yes |
| `--surf-con` (word) | mri_segreg.cpp:1150 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --surf-con con --lh-only` | yes |
| `--init-surf-cost` (word) | mri_segreg.cpp:1155 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --init-surf-cost cost0` | yes |
| `--init-surf-cost-only` (word) | mri_segreg.cpp:1160 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --init-surf-cost cost0 --init-surf-cost-only` | yes |
| `--surf-cost-diff` (word) | mri_segreg.cpp:1164 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --init-surf-cost cost0 --surf-cost-diff diff` | yes |
| `--mov` (word) | mri_segreg.cpp:1169 | same | `mri_segreg --mov func.mgz --reg reg.dat --out-reg out.dat --nsub 4` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg bbr.pass1.dat --subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --su...` |
| `--vsm` (int) | mri_segreg.cpp:1174 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --vsm vsm.mgz 1` | yes |
| `--vsm-scale` (float) | mri_segreg.cpp:1183 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --vsm vsm.mgz --vsm-scale -0.5` | yes |
| `--vsm-pedir` (int) | mri_segreg.cpp:1189 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --vsm vsm.mgz --vsm-pedir 3` | yes |
| `--vsm-reg` (word) | mri_segreg.cpp:1194 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --vsm vsm.mgz --vsm-reg vsm.lta` | yes |
| `--frame` (int) | mri_segreg.cpp:1200 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --frame 5` | yes |
| `--dof` (int) | mri_segreg.cpp:1205 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --dof 0` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg out.dat --interp trilinear --wm-proj-abs 2 --tol 1e-8 --tol1d 1e-3 --c0 0 --mincost out.dat...` |
| `--9` | mri_segreg.cpp:1210 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --9` | yes |
| `--n1dmin` (int) | mri_segreg.cpp:1213 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --n1dmin 5` | yes |
| `--1dpreopt` (float, float, float) | mri_segreg.cpp:1217 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --1dpreopt 3 -3 1` | yes |
| `--preopt-file` (word) | mri_segreg.cpp:1225 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --1dpreopt -3 3 1 --preopt-file pre.txt` | yes |
| `--preopt-only` | mri_segreg.cpp:1230 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --brute -1 1 1 --preopt-only` | yes |
| `--preopt-dim` (int) | mri_segreg.cpp:1231 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --1dpreopt -3 3 1.5 --preopt-dim 4` | yes |
| `--nsub` (int) | mri_segreg.cpp:1236 | same | `mri_segreg --mov func.mgz --reg reg.dat --out-reg out.dat --nsub 4` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg out.dat --interp trilinear --wm-proj-abs 2 --tol 1e-8 --tol1d 1e-3 --c0 0 --mincost out.dat...` |
| `--subsamp` (int) | mri_segreg.cpp:1236 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --subsamp 7` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg bbr.pass1.dat --subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --su...` |
| `--skip` (int) | mri_segreg.cpp:1236 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --skip 9` | yes |
| `--subsamp-brute` (int) | mri_segreg.cpp:1243 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 50 --subsamp-brute 300 --brute -1.5 1.5 1` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg bbr.pass1.dat --subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --su...` |
| `--nmax` (int) | mri_segreg.cpp:1248 | same | `mri_segreg --mov func.mgz --regheader a --out-reg out.dat --nmax 1 --tol 1e-3 --tol1d 1e-2` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg out.dat --interp trilinear --wm-proj-abs 2 --tol 1e-8 --tol1d 1e-3 --c0 0 --mincost out.dat...` |
| `--tol` (float) | mri_segreg.cpp:1252 | same | `mri_segreg --mov func.mgz --regheader a --out-reg out.dat --nmax 1 --tol 1e-3 --tol1d 1e-2` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg bbr.pass1.dat --subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --su...` |
| `--tol1d` (float) | mri_segreg.cpp:1257 | same | `mri_segreg --mov func.mgz --regheader a --out-reg out.dat --nmax 1 --tol 1e-3 --tol1d 1e-2` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg bbr.pass1.dat --subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --su...` |
| `--o` (word) | mri_segreg.cpp:1262 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --o nodir/moved.mgz` | yes |
| `--cost-eval` (word) | mri_segreg.cpp:1267 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --dof 9 --param p.txt --cost-eval eval.txt` | yes |
| `--relcost` (word) | mri_segreg.cpp:1272 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --relcost rel.txt` | yes |
| `--init-reg` (word) | mri_segreg.cpp:1277 | same | `mri_segreg --mov func.mgz --init-reg reg.lta --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg bbr.pass1.dat --subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --su...` |
| `--reg` (word) | mri_segreg.cpp:1277 | same | `mri_segreg --mov func.mgz --reg reg.dat --out-reg out.dat --nsub 4` | yes |
| `--s` (word) | mri_segreg.cpp:1286 | same | `mri_segreg --mov func.mgz --init-reg other.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --s a` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg bbr.pass1.dat --subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --su...` |
| `--regheader` (word) | mri_segreg.cpp:1292 | same | `mri_segreg --mov func.mgz --regheader a --out-reg out.dat --nmax 1 --tol 1e-3 --tol1d 1e-2` | yes |
| `--rot` (float, float, float) | mri_segreg.cpp:1298 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --rot 2 -1 0.5` | yes |
| `--rot-rand` (float) | mri_segreg.cpp:1310 | same | `mri_segreg --rot-rand 0.5 --cf cost.txt` | yes |
| `--trans` (float, float, float) | mri_segreg.cpp:1320 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --trans 1 -2 0.5` | yes |
| `--scale` (float, float, float) | mri_segreg.cpp:1332 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --scale 1.1 0.95 1.02` | yes |
| `--shear` (float, float, float) | mri_segreg.cpp:1344 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --shear 0.05 -0.02 0.01` | yes |
| `--trans-rand` (float) | mri_segreg.cpp:1355 | same | `mri_segreg --trans-rand 0.5 --cf cost.txt` | yes |
| `--out-reg` (word) | mri_segreg.cpp:1368 | same | `mri_segreg --mov func.mgz --reg reg.dat --out-reg out.dat --nsub 4` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg bbr.pass1.dat --subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --su...` |
| `--cur-reg` (word) | mri_segreg.cpp:1373 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --cur-reg nodir/cur.dat` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg out.dat --interp trilinear --wm-proj-abs 2 --tol 1e-8 --tol1d 1e-3 --c0 0 --mincost out.dat...` |
| `--sum` (word) | mri_segreg.cpp:1378 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg nodir/out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --sum x.sum` | yes |
| `--gm-gt-wm` (float) | mri_segreg.cpp:1382 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --gm-gt-wm 0.2` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg bbr.pass1.dat --subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --su...` |
| `--wm-gt-gm` (float) | mri_segreg.cpp:1388 | same | `mri_segreg --mov t1.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --wm-gt-gm 0.7` | yes |
| `--slope` (float) | mri_segreg.cpp:1394 | same | `mri_segreg --T1 --slope 0.2 --c0 3 --cf cost.txt` | yes |
| `--T1` | mri_segreg.cpp:1399 | same | `mri_segreg --T1 --slope 0.2 --c0 3 --cf cost.txt` | yes |
| `--t1` | mri_segreg.cpp:1399 | same | `mri_segreg --T1 --slope 0.2 --c0 3 --cf cost.txt` | yes |
| `--T2` | mri_segreg.cpp:1401 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --T2` | yes |
| `--t2` | mri_segreg.cpp:1401 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --T2` | yes |
| `--bold` | mri_segreg.cpp:1401 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --bold` | yes |
| `--c0` (float) | mri_segreg.cpp:1404 | same | `mri_segreg --T1 --slope 0.2 --c0 3 --cf cost.txt` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg out.dat --interp trilinear --wm-proj-abs 2 --tol 1e-8 --tol1d 1e-3 --c0 0 --mincost out.dat...` |
| `--offset` (float) | mri_segreg.cpp:1404 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --offset 10` | yes |
| `--penalty-abs` (word) | mri_segreg.cpp:1415 | same | `mri_segreg --include-zero-voxels --penalty-abs x --cf cost.txt` | yes |
| `--ignore-neg` (word) | mri_segreg.cpp:1420 | same | `mri_segreg --ignore-neg x --cf cost.txt` | yes |
| `--fwhm` (float) | mri_segreg.cpp:1424 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --fwhm 0` | yes |
| `--noise` (float) | mri_segreg.cpp:1430 | same | `mri_segreg --noise 0.5 --cf cost.txt` | yes |
| `--seed` (int) | mri_segreg.cpp:1435 | same | `mri_segreg --seed 1 --cf cost.txt` | yes |
| `--tx-mmd` (float, float, float) | mri_segreg.cpp:1440 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --tx-mmd -1 1 0.5 --ty-mmd 0 1 1 --tz-mmd 0 ...` | yes: `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --tx-mmd -1 1 0.5 --ty-mmd 0 1 1 --tz-mmd 0 ...` |
| `--ty-mmd` (float, float, float) | mri_segreg.cpp:1453 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --tx-mmd -1 1 0.5 --ty-mmd 0 1 1 --tz-mmd 0 ...` | yes: `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --tx-mmd -1 1 0.5 --ty-mmd 0 1 1 --tz-mmd 0 ...` |
| `--tz-mmd` (float, float, float) | mri_segreg.cpp:1466 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --tx-mmd -1 1 0.5 --ty-mmd 0 1 1 --tz-mmd 0 ...` | yes: `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --tx-mmd -1 1 0.5 --ty-mmd 0 1 1 --tz-mmd 0 ...` |
| `--ax-mmd` (float, float, float) | mri_segreg.cpp:1479 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --tx-mmd -1 1 0.5 --ty-mmd 0 1 1 --tz-mmd 0 ...` | yes: `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --tx-mmd -1 1 0.5 --ty-mmd 0 1 1 --tz-mmd 0 ...` |
| `--ay-mmd` (float, float, float) | mri_segreg.cpp:1492 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --tx-mmd -1 1 0.5 --ty-mmd 0 1 1 --tz-mmd 0 ...` | yes: `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --tx-mmd -1 1 0.5 --ty-mmd 0 1 1 --tz-mmd 0 ...` |
| `--az-mmd` (float, float, float) | mri_segreg.cpp:1505 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --tx-mmd -1 1 0.5 --ty-mmd 0 1 1 --tz-mmd 0 ...` | yes: `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --tx-mmd -1 1 0.5 --ty-mmd 0 1 1 --tz-mmd 0 ...` |
| `--target-volume` (word) | mri_segreg.cpp:1519 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.lta --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --target-volume targ.mgz --o moved.mgz` | yes |
| `--cost` (word) | mri_segreg.cpp:1525 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --mincost m.txt --param p.txt --rms r.txt --initcost i...` | yes: `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --mincost m.txt --param p.txt --rms r.txt --initcost i...` |
| `--targ-con` (word, word) | mri_segreg.cpp:1530 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --targ-con lh.targ.mgh rh.targ.mgh` | yes |
| `--mincost` (word) | mri_segreg.cpp:1538 | same | `mri_segreg --mov byte.mgz --init-reg reg.dat --out-reg out.dat --nmax 3 --tol 1e-2 --tol1d 1e-2 --nsub 20 --dof 12 --label part.label --mincost m.txt` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg out.dat --interp trilinear --wm-proj-abs 2 --tol 1e-8 --tol1d 1e-3 --c0 0 --mincost out.dat...` |
| `--initcost` (word) | mri_segreg.cpp:1543 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --mincost m.txt --param p.txt --rms r.txt --initcost i...` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg out.dat --interp trilinear --wm-proj-abs 2 --tol 1e-8 --tol1d 1e-3 --c0 0 --mincost out.dat...` |
| `--param` (word) | mri_segreg.cpp:1548 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --dof 9 --param p.txt --cost-eval eval.txt` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg out.dat --interp trilinear --wm-proj-abs 2 --tol 1e-8 --tol1d 1e-3 --c0 0 --mincost out.dat...` |
| `--rms` (word) | mri_segreg.cpp:1553 | same | `mri_segreg --mov byte.mgz --init-reg reg.lta --out-reg out.dat --nmax 3 --tol 1e-2 --tol1d 1e-3 --nsub 7 --dof 6 --frame 2 --rms r.txt` | refused: exit 1: error: mghRead(./subject-unknown/mri/orig.mgz, -1): could not open file |
| `--cf` (word) | mri_segreg.cpp:1558 | same | `mri_segreg --cf cost.txt` | yes |
| `--interp` (int) | mri_segreg.cpp:1568 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --interp nearest` | yes: `mri_segreg --mov template.mgh --init-reg reg.dat --out-reg out.dat --interp trilinear --wm-proj-abs 2 --tol 1e-8 --tol1d 1e-3 --c0 0 --mincost out.dat...` |
| `--trilinear` | mri_segreg.cpp:1577 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --interp nearest --trilinear` | yes |
| `--nearest` | mri_segreg.cpp:1581 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 20 --nearest` | yes |

## Values (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--interp sinc` | mri_segreg.cpp:1572 | same | `mri_segreg --mov func.mgz --init-reg reg.dat --out-reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 100 --interp sinc` | yes |
