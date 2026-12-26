# mri_vol2surf, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_vol2surf.cpp | same | `mri_vol2surf --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` | yes: `mri_vol2surf --mov rawavg.mgz --hemi lh --noreshape --interp trilinear --o lh.gm.mgh --projfrac 0.3 --regheader sub-pixar008 --cortex` |

## Options (86 of 86, 2 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mri_vol2surf.cpp:307 | same | `mri_vol2surf -version` | yes: `mri_vol2surf -version --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` |
| `--all-info` | mri_vol2surf.cpp:307 | same | `mri_vol2surf --all-info` | yes: `mri_vol2surf --all-info --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` |
| `-all-info` | mri_vol2surf.cpp:307 | same | `mri_vol2surf -all-info` | yes: `mri_vol2surf -all-info --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` |
| `--help` | mri_vol2surf.cpp:888 | same | `mri_vol2surf --help` (prints and stops) | - |
| `--version` | mri_vol2surf.cpp:890 | same | `mri_vol2surf --version` | yes |
| `--debug` | mri_vol2surf.cpp:892 | diagnostic |  | - |
| `--usehash` | mri_vol2surf.cpp:893 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --hash --usehash --o o.mgh` | yes |
| `--hash` | mri_vol2surf.cpp:894 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --hash --usehash --o o.mgh` | yes |
| `--dontusehash` | mri_vol2surf.cpp:895 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --dontusehash --surf-fwhm 2 --o o.mgh` | long: more than 120 s |
| `--nohash` | mri_vol2surf.cpp:896 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --mapmethod nnfr --nohash --cortex --surfreg sphere.reg --o o.mgh` | long: more than 120 s |
| `--reshape` | mri_vol2surf.cpp:897 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --reshape --o o.mgh` | yes |
| `--reshape3d` | mri_vol2surf.cpp:898 | same | `mri_vol2surf --reshape3d --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` | yes |
| `--noreshape` | mri_vol2surf.cpp:901 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --rft 5 --noreshape --o o.mgh` | yes: `mri_vol2surf --mov rawavg.mgz --hemi lh --noreshape --interp trilinear --o lh.gm.mgh --projfrac 0.3 --regheader sub-pixar008 --cortex` |
| `--no-reshape` | mri_vol2surf.cpp:902 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --rft 5 --no-reshape --reshape --o o.mgh` | yes |
| `--fixtkreg` | mri_vol2surf.cpp:903 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --float2int tkregister --fixtkreg --o o.mgh` | refused: exit 1: ERROR: cannot fix tkreg matrix with resolution inconsistency |
| `--nofixtkreg` | mri_vol2surf.cpp:904 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --fixtkreg --nofixtkreg --float2int rint --o o.mgh` | yes |
| `--v` (int) | mri_vol2surf.cpp:905 | diagnostic |  | - |
| `--ref` (word) | mri_vol2surf.cpp:910 | same | `mri_vol2surf --mov bold.mgh --regheader subj --ref orig.mgh --hemi lh --o o.mgh` | yes |
| `--inflated` | mri_vol2surf.cpp:915 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --inflated --o o.mgh` | yes |
| `--sd` (word) | mri_vol2surf.cpp:917 | same | `mri_vol2surf --sd . --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` | yes |
| `--default_type` (word) | mri_vol2surf.cpp:922 | same | `mri_vol2surf --default_type mgh --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` | yes |
| `--srcvol` (word) | mri_vol2surf.cpp:929 | same | `mri_vol2surf --srcvol byte.mgh --reg reg.dat --hemi lh --o o.mgh` | yes |
| `--src` (word) | mri_vol2surf.cpp:929 | same | `mri_vol2surf --src byte.mgh --reg reg.dat --hemi lh --o o.mgh` | yes |
| `--mov` (word) | mri_vol2surf.cpp:929 | same | `mri_vol2surf --mov byte.mgh --reg reg.dat --hemi lh --o o.mgh` | yes: `mri_vol2surf --mov rawavg.mgz --hemi lh --noreshape --interp trilinear --o lh.gm.mgh --projfrac 0.3 --regheader sub-pixar008 --cortex` |
| `--src_type` (word) | mri_vol2surf.cpp:934 | same | `mri_vol2surf --src_type mgh --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` | yes |
| `--srcvol_type` (word) | mri_vol2surf.cpp:934 | same | `mri_vol2surf --srcvol_type mgh --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` | yes |
| `--srcfmt` (word) | mri_vol2surf.cpp:934 | same | `mri_vol2surf --srcfmt mgh --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` | yes |
| `--srchitvol` (word) | mri_vol2surf.cpp:941 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac-avg 0 1 .5 --srchitvol h --srchit_type mgh --nvox n.txt --o o.mgh` | yes |
| `--srchit` (word) | mri_vol2surf.cpp:941 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --srchit hits.mgh --nvox n.txt --o o.mgh` | yes |
| `--srchit_type` (word) | mri_vol2surf.cpp:946 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac-avg 0 1 .5 --srchitvol h --srchit_type mgh --nvox n.txt --o o.mgh` | yes |
| `--srchitvol_type` (word) | mri_vol2surf.cpp:946 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac-avg 0 1 .5 --srchitvol h --srchitvol_type mgh --nvox n.txt --o o.mgh` | yes |
| `--srchitfmt` (word) | mri_vol2surf.cpp:946 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac-avg 0 1 .5 --srchitvol h --srchitfmt mgh --nvox n.txt --o o.mgh` | yes |
| `--reg` (word) | mri_vol2surf.cpp:953 | same | `mri_vol2surf --mov byte.mgh --reg reg.dat --hemi lh --o o.mgh` | yes |
| `--srcreg` (word) | mri_vol2surf.cpp:953 | same | `mri_vol2surf --mov bold.mgh --srcreg from.lta --srcsubject subj --hemi lh --interp trilinear --o o.mgh` | yes |
| `--regheader` (word) | mri_vol2surf.cpp:958 | same | `mri_vol2surf --mov bold.mgh --regheader subj --ref orig.mgh --hemi lh --o o.mgh` | yes: `mri_vol2surf --mov rawavg.mgz --hemi lh --noreshape --interp trilinear --o lh.gm.mgh --projfrac 0.3 --regheader sub-pixar008 --cortex` |
| `--vsm-reg` (word) | mri_vol2surf.cpp:964 | same | `mri_vol2surf --vsm-pedir -1 --vsm-reg shift.lta --vol2surf bold.mgh subj/surf/lh.white 0 0 none regheader vsm.mgh 1 o.mgh` | yes |
| `--vg-thresh` (float) | mri_vol2surf.cpp:970 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --vg-thresh .5 --o o.mgh` | yes |
| `--mni152reg` | mri_vol2surf.cpp:975 | same | `mri_vol2surf --mni152reg --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` | yes |
| `--rot` (float, float, float) | mri_vol2surf.cpp:980 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --rot x 5 y --o o.mgh` | yes |
| `--trans` (float, float, float) | mri_vol2surf.cpp:991 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --rot 10 -20.5 30 --trans 1 2.25 -3 --o o.mgh` | yes |
| `--srcoldreg` | mri_vol2surf.cpp:1002 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --srcoldreg --srcwarp w.mgh --o o.mgh` | yes |
| `--srcwarp` (word) | mri_vol2surf.cpp:1004 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --srcoldreg --srcwarp w.mgh --o o.mgh` | yes |
| `--frame` (int) | mri_vol2surf.cpp:1008 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --o o.func.gii --frame 1` | yes |
| `--surf` (word) | mri_vol2surf.cpp:1012 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --interp tli --surf pial --o o.mgh` | yes: `mri_vol2surf --regheader subj --surf white.preaparc --mov ../mri/aseg.presurf.mgz --projdist-max -1 0 .1 --hemi rh --o ga.mgz` |
| `--hemi` (word) | mri_vol2surf.cpp:1024 | same | `mri_vol2surf --mov byte.mgh --reg reg.dat --hemi lh --o o.mgh` | yes: `mri_vol2surf --mov rawavg.mgz --hemi lh --noreshape --interp trilinear --o lh.gm.mgh --projfrac 0.3 --regheader sub-pixar008 --cortex` |
| `--mapmethod` (word) | mri_vol2surf.cpp:1028 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --mapmethod nnf --o o.mgh` | yes |
| `--trgsubject` (word) | mri_vol2surf.cpp:1036 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject subj --o o.mgh` | yes |
| `--srcsubject` (word) | mri_vol2surf.cpp:1040 | same | `mri_vol2surf --mov bold.mgh --reg to.lta --srcsubject subj --hemi lh --o o.mgh` | yes |
| `--icoorder` (int) | mri_vol2surf.cpp:1044 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --o o.mgh --trgsubject ico --icoorder 0 --reshape` | yes |
| `--surfreg` (word) | mri_vol2surf.cpp:1050 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --mapmethod nnfr --nohash --cortex --surfreg sphere.reg --o o.mgh` | long: more than 120 s |
| `--projfrac` (float) | mri_vol2surf.cpp:1054 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac 0.5 --o o.mgh` | yes: `mri_vol2surf --mov rawavg.mgz --hemi lh --noreshape --interp trilinear --o lh.gm.mgh --projfrac 0.3 --regheader sub-pixar008 --cortex` |
| `--projopt` (word) | mri_vol2surf.cpp:1061 | same | `mri_vol2surf --mov wide.mgh --reg wide.dat --hemi lh --projopt wide --o o.mgh` | long: more than 120 s |
| `--projfrac-int` (float, float, float) | mri_vol2surf.cpp:1066 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac-int 0 1 0.25 --o o.mgh` | yes |
| `--projfrac-avg` (float, float, float) | mri_vol2surf.cpp:1066 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac-avg 0 1 nan --o o.mgh` | yes |
| `--projfrac-max` (float, float, float) | mri_vol2surf.cpp:1074 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac-max 0 0.1 .2 --o o.mgh` | yes |
| `--projdist` (float) | mri_vol2surf.cpp:1085 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projdist 1.5 --interp trilinear --o o.mgh` | yes: `mri_vol2surf --mov rawavg.mgz --hemi rh --noreshape --interp trilinear --projdist -1 --o rh.wm.mgh --regheader sub-01 --cortex` |
| `--cortex` | mri_vol2surf.cpp:1094 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --cortex --o o.mgh` | yes: `mri_vol2surf --mov rawavg.mgz --hemi lh --noreshape --interp trilinear --o lh.gm.mgh --projfrac 0.3 --regheader sub-pixar008 --cortex` |
| `--mask` (word) | mri_vol2surf.cpp:1095 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --mask beyond.label --o o.mgh` | yes |
| `--projdist-int` (float, float, float) | mri_vol2surf.cpp:1101 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projdist-int 0 2 1 --o o.mgh` | yes |
| `--projdist-avg` (float, float, float) | mri_vol2surf.cpp:1101 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --use-new --projdist-avg 0 2 1 --o o.mgh` | yes |
| `--projdist-max` (float, float, float) | mri_vol2surf.cpp:1110 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projdist-max 0 .5 1 --o o.mgh` | yes: `mri_vol2surf --regheader subj --surf white.preaparc --mov ../mri/aseg.presurf.mgz --projdist-max -1 0 .1 --hemi rh --o ga.mgz` |
| `--scale` (float) | mri_vol2surf.cpp:1122 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --frame 1 --scale 2.5 --o o.mgh` | yes |
| `--thickness` (word) | mri_vol2surf.cpp:1130 | same | `mri_vol2surf --mov wide.mgh --reg wide.dat --hemi lh --projopt few --thickness curv --o o.mgh` | yes: `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac -0.25 --thickness curv --o o.mgh` |
| `--interp` (word) | mri_vol2surf.cpp:1134 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --interp nea --o o.mgh` | yes: `mri_vol2surf --mov rawavg.mgz --hemi lh --noreshape --interp trilinear --o lh.gm.mgh --projfrac 0.3 --regheader sub-pixar008 --cortex` |
| `--float2int` (word) | mri_vol2surf.cpp:1144 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --float2int floor --o o.mgh` | yes |
| `--o` (word) | mri_vol2surf.cpp:1155 | same | `mri_vol2surf --mov byte.mgh --reg reg.dat --hemi lh --o o.mgh` | yes: `mri_vol2surf --mov rawavg.mgz --hemi lh --noreshape --interp trilinear --o lh.gm.mgh --projfrac 0.3 --regheader sub-pixar008 --cortex` |
| `--out` (word) | mri_vol2surf.cpp:1155 | same | `mri_vol2surf --mov byte.mgh --reg reg.dat --hemi lh --out o.mgh` | yes |
| `--use-new` | mri_vol2surf.cpp:1160 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --use-new --interp trilinear --o o.mgh` | yes |
| `--copy-ctab` | mri_vol2surf.cpp:1163 | same | `mri_vol2surf --mov byte.mgh --regheader subj --ref orig.mgh --hemi lh --copy-ctab --o o.mgh` | yes |
| `--vsm` (int) | mri_vol2surf.cpp:1166 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --vsm vsm.mgh --o o.mgh` | yes |
| `--vsm-pedir` (int) | mri_vol2surf.cpp:1176 | same | `mri_vol2surf --vsm-pedir -1 --vsm-reg shift.lta --vol2surf bold.mgh subj/surf/lh.white 0 0 none regheader vsm.mgh 1 o.mgh` | yes |
| `--out_type` (word) | mri_vol2surf.cpp:1181 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --o o.w --out_type w` | yes |
| `--ofmt` (word) | mri_vol2surf.cpp:1181 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --mask subj/label/lh.part.label --o o.w --ofmt paint` | yes |
| `--nvox` (word) | mri_vol2surf.cpp:1186 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --srchit hits.mgh --nvox n.txt --o o.mgh` | yes |
| `--rf` (int) | mri_vol2surf.cpp:1190 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --rf 2 --o o.mgh` | yes |
| `--rft` (int) | mri_vol2surf.cpp:1195 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --rft 5 --noreshape --o o.mgh` | yes |
| `--srchits` (word) | mri_vol2surf.cpp:1200 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --srchits lh.s.w --o o.mgh` | yes |
| `--trghits` (word) | mri_vol2surf.cpp:1204 | same | `mri_vol2surf --trghits hits.mgh --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` | yes |
| `--fwhm` (float) | mri_vol2surf.cpp:1208 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --fwhm 3 --interp trilinear --o o.mgh` | yes |
| `--surf-fwhm` (float) | mri_vol2surf.cpp:1213 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --surf-fwhm 2 --interp trilinear --o o.mgh` | yes |
| `--srcsynth` (int) | mri_vol2surf.cpp:1218 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --srcsynth 3 --srcsynth-index --o o.mgh` | yes |
| `--srcsynth-index` | mri_vol2surf.cpp:1223 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --srcsynth-index --o o.mgh` | yes |
| `--seedfile` (word) | mri_vol2surf.cpp:1227 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --srcsynth 12 --seedfile seed.txt --interp trilinear --o o.mgh` | yes |
| `--v2slabel` | mri_vol2surf.cpp:1232 | same | `mri_vol2surf --v2slabel byte.mgh subj/surf/lh.white 1 2 .5 ignore o.mgh p.mgh` | yes |
| `--profile` | mri_vol2surf.cpp:1255 | same | `mri_vol2surf --profile subj/surf/lh.white orig.mgh 1 .5 0 cubic0 o.mgh` | yes |
| `--vol2surf` | mri_vol2surf.cpp:1286 | same | `mri_vol2surf --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` | yes |
| `--norm-pointset` | mri_vol2surf.cpp:1360 | same | `mri_vol2surf --norm-pointset subj/surf/lh.white 17 1 .25 points.txt` | yes |
| `--closest-vertex` | mri_vol2surf.cpp:1384 | same | `mri_vol2surf --closest-vertex 1 2 -3 1 nofile subj/surf/lh.white near.txt` | yes |

## Values (6 of 6)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--trgsubject ico` | mri_vol2surf.cpp:680 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --o o.mgh --trgsubject ico --icoorder 0 --reshape` | yes |
| `--mapmethod nnfr` | mri_vol2surf.cpp:702 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --mapmethod nnfr --nohash --cortex --surfreg sphere.reg --o o.mgh` | long: more than 120 s |
| `--out_type w` | mri_vol2surf.cpp:803 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --o o.w --out_type w` | yes |
| `--out_type paint` | mri_vol2surf.cpp:803 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --o lh.o --out_type paint --frame 2 --cortex` | yes |
| `--surf inflated` | mri_vol2surf.cpp:1015 | dead | refused by design: `--inflated` is the option for it; both end alike: `mri_vol2surf --surf inflated --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` | - |
| `--mapmethod nnf` | mri_vol2surf.cpp:1031 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --mapmethod nnf --o o.mgh` | yes |
