# mri_vol2surf, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_vol2surf.cpp | same | `mri_vol2surf --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` |

## Options (80 of 85)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mri_vol2surf.cpp:888 | same | `mri_vol2surf --help` (prints and stops) |
| `--version` | mri_vol2surf.cpp:890 | same | `mri_vol2surf --version` |
| `--debug` | mri_vol2surf.cpp:892 | same | `mri_vol2surf --mov bold.mgh --reg to.lta --srcsubject subj --hemi lh --debug --o o.mgh` |
| `--usehash` | mri_vol2surf.cpp:893 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --hash --usehash --o o.mgh` |
| `--hash` | mri_vol2surf.cpp:894 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --hash --usehash --o o.mgh` |
| `--dontusehash` | mri_vol2surf.cpp:895 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --dontusehash --surf-fwhm 2 --o o.mgh` |
| `--nohash` | mri_vol2surf.cpp:896 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --mapmethod nnfr --nohash --cortex --surfreg sphere.reg --o o.mgh` |
| `--reshape` | mri_vol2surf.cpp:897 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --reshape --o o.mgh` |
| `--reshape3d` | mri_vol2surf.cpp:898 | same | `mri_vol2surf --reshape3d --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` |
| `--noreshape` | mri_vol2surf.cpp:901 | diagnostic |  |
| `--no-reshape` | mri_vol2surf.cpp:902 | diagnostic |  |
| `--fixtkreg` | mri_vol2surf.cpp:903 | diagnostic |  |
| `--nofixtkreg` | mri_vol2surf.cpp:904 | diagnostic |  |
| `--v` (int) | mri_vol2surf.cpp:905 | diagnostic |  |
| `--ref` (word) | mri_vol2surf.cpp:910 | same | `mri_vol2surf --mov bold.mgh --regheader subj --ref orig.mgh --hemi lh --o o.mgh` |
| `--inflated` | mri_vol2surf.cpp:915 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --inflated --o o.mgh` |
| `--sd` (word) | mri_vol2surf.cpp:917 | same | `mri_vol2surf --sd . --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` |
| `--default_type` (word) | mri_vol2surf.cpp:922 | same | `mri_vol2surf --default_type mgh --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` |
| `--srcvol` (word) | mri_vol2surf.cpp:929 | same | `mri_vol2surf --srcvol byte.mgh --reg reg.dat --hemi lh --o o.mgh` |
| `--src` (word) | mri_vol2surf.cpp:929 | same | `mri_vol2surf --src byte.mgh --reg reg.dat --hemi lh --o o.mgh` |
| `--mov` (word) | mri_vol2surf.cpp:929 | same | `mri_vol2surf --mov byte.mgh --reg reg.dat --hemi lh --o o.mgh` |
| `--src_type` (word) | mri_vol2surf.cpp:934 | same | `mri_vol2surf --src_type mgh --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` |
| `--srcvol_type` (word) | mri_vol2surf.cpp:934 | same | `mri_vol2surf --srcvol_type mgh --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` |
| `--srcfmt` (word) | mri_vol2surf.cpp:934 | same | `mri_vol2surf --srcfmt mgh --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` |
| `--srchitvol` (word) | mri_vol2surf.cpp:941 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac-avg 0 1 .5 --srchitvol h --srchit_type mgh --nvox n.txt --o o.mgh` |
| `--srchit` (word) | mri_vol2surf.cpp:941 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --srchit hits.mgh --nvox n.txt --o o.mgh` |
| `--srchit_type` (word) | mri_vol2surf.cpp:946 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac-avg 0 1 .5 --srchitvol h --srchit_type mgh --nvox n.txt --o o.mgh` |
| `--srchitvol_type` (word) | mri_vol2surf.cpp:946 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac-avg 0 1 .5 --srchitvol h --srchitvol_type mgh --nvox n.txt --o o.mgh` |
| `--srchitfmt` (word) | mri_vol2surf.cpp:946 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac-avg 0 1 .5 --srchitvol h --srchitfmt mgh --nvox n.txt --o o.mgh` |
| `--reg` (word) | mri_vol2surf.cpp:953 | same | `mri_vol2surf --mov byte.mgh --reg reg.dat --hemi lh --o o.mgh` |
| `--srcreg` (word) | mri_vol2surf.cpp:953 | same | `mri_vol2surf --mov bold.mgh --srcreg from.lta --srcsubject subj --hemi lh --interp trilinear --o o.mgh` |
| `--regheader` (word) | mri_vol2surf.cpp:958 | same | `mri_vol2surf --mov bold.mgh --regheader subj --ref orig.mgh --hemi lh --o o.mgh` |
| `--vsm-reg` (word) | mri_vol2surf.cpp:964 | same | `mri_vol2surf --vsm-pedir -1 --vsm-reg shift.lta --vol2surf bold.mgh subj/surf/lh.white 0 0 none regheader vsm.mgh 1 o.mgh` |
| `--vg-thresh` (float) | mri_vol2surf.cpp:970 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --vg-thresh .5 --o o.mgh` |
| `--mni152reg` | mri_vol2surf.cpp:975 | same | `mri_vol2surf --mni152reg --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` |
| `--rot` (float, float, float) | mri_vol2surf.cpp:980 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --rot x 5 y --o o.mgh` |
| `--trans` (float, float, float) | mri_vol2surf.cpp:991 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --rot 10 -20.5 30 --trans 1 2.25 -3 --o o.mgh` |
| `--srcoldreg` | mri_vol2surf.cpp:1002 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --srcoldreg --srcwarp w.mgh --debug --o o.mgh` |
| `--srcwarp` (word) | mri_vol2surf.cpp:1004 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --srcoldreg --srcwarp w.mgh --debug --o o.mgh` |
| `--frame` (int) | mri_vol2surf.cpp:1008 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --o o.func.gii --frame 1` |
| `--surf` (word) | mri_vol2surf.cpp:1012 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --interp tli --surf pial --o o.mgh` |
| `--hemi` (word) | mri_vol2surf.cpp:1024 | same | `mri_vol2surf --mov byte.mgh --reg reg.dat --hemi lh --o o.mgh` |
| `--mapmethod` (word) | mri_vol2surf.cpp:1028 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --mapmethod nnf --o o.mgh` |
| `--trgsubject` (word) | mri_vol2surf.cpp:1036 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject subj --o o.mgh` |
| `--srcsubject` (word) | mri_vol2surf.cpp:1040 | same | `mri_vol2surf --mov bold.mgh --reg to.lta --srcsubject subj --hemi lh --o o.mgh` |
| `--icoorder` (int) | mri_vol2surf.cpp:1044 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --o o.mgh --trgsubject ico --icoorder 0 --reshape` |
| `--surfreg` (word) | mri_vol2surf.cpp:1050 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --mapmethod nnfr --nohash --cortex --surfreg sphere.reg --o o.mgh` |
| `--projfrac` (float) | mri_vol2surf.cpp:1054 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac 0.5 --o o.mgh` |
| `--projopt` (word) | mri_vol2surf.cpp:1061 | same | `mri_vol2surf --mov wide.mgh --reg wide.dat --hemi lh --projopt wide --o o.mgh` |
| `--projfrac-int` (float, float, float) | mri_vol2surf.cpp:1066 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac-int 0 1 0.25 --o o.mgh` |
| `--projfrac-avg` (float, float, float) | mri_vol2surf.cpp:1066 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac-avg 0 1 nan --o o.mgh` |
| `--projfrac-max` (float, float, float) | mri_vol2surf.cpp:1074 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projfrac-max 0 0.1 .2 --o o.mgh` |
| `--projdist` (float) | mri_vol2surf.cpp:1085 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projdist 1.5 --interp trilinear --o o.mgh` |
| `--cortex` | mri_vol2surf.cpp:1094 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --cortex --o o.mgh` |
| `--mask` (word) | mri_vol2surf.cpp:1095 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --mask beyond.label --o o.mgh` |
| `--projdist-int` (float, float, float) | mri_vol2surf.cpp:1101 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projdist-int 0 2 1 --o o.mgh` |
| `--projdist-avg` (float, float, float) | mri_vol2surf.cpp:1101 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --use-new --projdist-avg 0 2 1 --o o.mgh` |
| `--projdist-max` (float, float, float) | mri_vol2surf.cpp:1110 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --projdist-max 0 .5 1 --o o.mgh` |
| `--scale` (float) | mri_vol2surf.cpp:1122 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --frame 1 --scale 2.5 --o o.mgh` |
| `--thickness` (word) | mri_vol2surf.cpp:1130 | same | `mri_vol2surf --mov wide.mgh --reg wide.dat --hemi lh --projopt few --thickness curv --o o.mgh` |
| `--interp` (word) | mri_vol2surf.cpp:1134 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --interp nea --o o.mgh` |
| `--float2int` (word) | mri_vol2surf.cpp:1144 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --float2int floor --o o.mgh` |
| `--o` (word) | mri_vol2surf.cpp:1155 | same | `mri_vol2surf --mov byte.mgh --reg reg.dat --hemi lh --o o.mgh` |
| `--out` (word) | mri_vol2surf.cpp:1155 | same | `mri_vol2surf --mov byte.mgh --reg reg.dat --hemi lh --out o.mgh` |
| `--use-new` | mri_vol2surf.cpp:1160 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --use-new --interp trilinear --o o.mgh` |
| `--copy-ctab` | mri_vol2surf.cpp:1163 | same | `mri_vol2surf --mov byte.mgh --regheader subj --ref orig.mgh --hemi lh --copy-ctab --o o.mgh` |
| `--vsm` (int) | mri_vol2surf.cpp:1166 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --vsm vsm.mgh --o o.mgh` |
| `--vsm-pedir` (int) | mri_vol2surf.cpp:1176 | same | `mri_vol2surf --vsm-pedir -1 --vsm-reg shift.lta --vol2surf bold.mgh subj/surf/lh.white 0 0 none regheader vsm.mgh 1 o.mgh` |
| `--out_type` (word) | mri_vol2surf.cpp:1181 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --o o.w --out_type w` |
| `--ofmt` (word) | mri_vol2surf.cpp:1181 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --mask subj/label/lh.part.label --o o.w --ofmt paint` |
| `--nvox` (word) | mri_vol2surf.cpp:1186 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --srchit hits.mgh --nvox n.txt --o o.mgh` |
| `--rf` (int) | mri_vol2surf.cpp:1190 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --rf 2 --o o.mgh` |
| `--rft` (int) | mri_vol2surf.cpp:1195 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --rft 5 --noreshape --o o.mgh` |
| `--srchits` (word) | mri_vol2surf.cpp:1200 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --srchits lh.s.w --o o.mgh` |
| `--trghits` (word) | mri_vol2surf.cpp:1204 | same | `mri_vol2surf --trghits hits.mgh --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` |
| `--fwhm` (float) | mri_vol2surf.cpp:1208 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --fwhm 3 --interp trilinear --o o.mgh` |
| `--surf-fwhm` (float) | mri_vol2surf.cpp:1213 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --surf-fwhm 2 --interp trilinear --o o.mgh` |
| `--srcsynth` (int) | mri_vol2surf.cpp:1218 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --srcsynth 3 --srcsynth-index --o o.mgh` |
| `--srcsynth-index` | mri_vol2surf.cpp:1223 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --srcsynth-index --o o.mgh` |
| `--seedfile` (word) | mri_vol2surf.cpp:1227 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --srcsynth 12 --seedfile seed.txt --interp trilinear --o o.mgh` |
| `--v2slabel` | mri_vol2surf.cpp:1232 | same | `mri_vol2surf --v2slabel byte.mgh subj/surf/lh.white 1 2 .5 ignore o.mgh p.mgh` |
| `--profile` | mri_vol2surf.cpp:1255 | same | `mri_vol2surf --profile subj/surf/lh.white orig.mgh 1 .5 0 cubic0 o.mgh` |
| `--vol2surf` | mri_vol2surf.cpp:1286 | same | `mri_vol2surf --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` |
| `--norm-pointset` | mri_vol2surf.cpp:1360 | same | `mri_vol2surf --norm-pointset subj/surf/lh.white 17 1 .25 points.txt` |
| `--closest-vertex` | mri_vol2surf.cpp:1384 | same | `mri_vol2surf --closest-vertex 1 2 -3 1 nofile subj/surf/lh.white near.txt` |

## Values (6 of 6)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--trgsubject ico` | mri_vol2surf.cpp:680 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --o o.mgh --trgsubject ico --icoorder 0 --reshape` |
| `--mapmethod nnfr` | mri_vol2surf.cpp:702 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --mapmethod nnfr --nohash --cortex --surfreg sphere.reg --o o.mgh` |
| `--out_type w` | mri_vol2surf.cpp:803 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --o o.w --out_type w` |
| `--out_type paint` | mri_vol2surf.cpp:803 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --o lh.o --out_type paint --frame 2 --cortex` |
| `--surf inflated` | mri_vol2surf.cpp:1015 | dead | refused by design: `--inflated` is the option for it (mri_vol2surf.cpp:1015); both end alike: `mri_vol2surf --surf inflated --vol2surf bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5 o.mgh` |
| `--mapmethod nnf` | mri_vol2surf.cpp:1031 | same | `mri_vol2surf --mov bold.mgh --reg reg.dat --hemi lh --trgsubject other --mapmethod nnf --o o.mgh` |
