# mri_surf2surf, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_surf2surf.cpp | same | `mri_surf2surf --proj-norm a/surf/lh.white 2 ./lh.out` | yes: `mri_surf2surf --srcsubject sub-01 --trgsubject fsaverage5 --hemi lh --sval thickness --sfmt curv --tval out.mgh` |

## Options (96 of 96, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mri_surf2surf.cpp:510 | same | `mri_surf2surf -version` | yes: `mri_surf2surf -version --proj-norm a/surf/lh.white 2 ./lh.out` |
| `--all-info` | mri_surf2surf.cpp:510 | same | `mri_surf2surf --all-info` | yes |
| `-all-info` | mri_surf2surf.cpp:510 | same | `mri_surf2surf -all-info` | yes |
| `--help` | mri_surf2surf.cpp:1269 | same | `mri_surf2surf --help` (prints and stops) | - |
| `--version` | mri_surf2surf.cpp:1273 | same | `mri_surf2surf --version --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh` | yes |
| `--debug` | mri_surf2surf.cpp:1277 | diagnostic |  | - |
| `--prune` | mri_surf2surf.cpp:1278 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --prune` | yes |
| `--no-prune` | mri_surf2surf.cpp:1279 | same | `mri_surf2surf --no-prune --proj-norm a/surf/lh.white 2 ./lh.out` | yes |
| `--prune_thr` (float) | mri_surf2surf.cpp:1280 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --prune --prune_thr 0.5 --nsmooth-in 2` | yes |
| `--old` | mri_surf2surf.cpp:1285 | same | `mri_surf2surf --old --proj-norm a/surf/lh.white 2 ./lh.out` | yes |
| `--new` | mri_surf2surf.cpp:1286 | same | `mri_surf2surf --srcsubject a --trgsubject a --hemi lh --sval v3.mgh --tval out.mgh --new` | yes |
| `--usehash` | mri_surf2surf.cpp:1287 | same | `mri_surf2surf --usehash --proj-norm a/surf/lh.white 2 ./lh.out` | yes |
| `--hash` | mri_surf2surf.cpp:1289 | same | `mri_surf2surf --hash --proj-norm a/surf/lh.white 2 ./lh.out` | yes |
| `--dontusehash` | mri_surf2surf.cpp:1291 | same | `mri_surf2surf --dontusehash --proj-norm a/surf/lh.white 2 ./lh.out` | yes |
| `--nohash` | mri_surf2surf.cpp:1293 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --nohash --mapmethod nnf` | long: more than 120 s |
| `--noreshape` | mri_surf2surf.cpp:1295 | same | `mri_surf2surf --noreshape --proj-norm a/surf/lh.white 2 ./lh.out` | yes |
| `--reshape` | mri_surf2surf.cpp:1297 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --reshape` | yes |
| `--reshape3d` | mri_surf2surf.cpp:1299 | same | `mri_surf2surf --reshape3d --proj-norm a/surf/lh.white 2 ./lh.out` | yes |
| `--usediff` | mri_surf2surf.cpp:1302 | same | `mri_surf2surf --usediff --proj-norm a/surf/lh.white 2 ./lh.out` | yes |
| `--nousediff` | mri_surf2surf.cpp:1304 | same | `mri_surf2surf --nousediff --proj-norm a/surf/lh.white 2 ./lh.out` | yes |
| `--synth` | mri_surf2surf.cpp:1306 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --synth --seed 77` | yes |
| `--ones` | mri_surf2surf.cpp:1308 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --ones --jac` | yes |
| `--jac` | mri_surf2surf.cpp:1310 | same | `mri_surf2surf --srcsubject b --trgsubject a --hemi lh --sval vb.mgh --tval out.mgh --jac` | yes: `mri_surf2surf --srcsubject sub-01 --trgsubject ico --trgicoorder 5 --hemi lh --sval-area white --jac --tval out.mgh` |
| `--norm-var` | mri_surf2surf.cpp:1312 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --norm-var` | yes |
| `--split` | mri_surf2surf.cpp:1314 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v3.mgh --tval out.mgh --split` | yes |
| `--conv` | mri_surf2surf.cpp:1316 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --conv --nsmooth-in 2` | yes |
| `--no-rev-face-order` | mri_surf2surf.cpp:1318 | same | `mri_surf2surf --s a --hemi lh --sval-xyz white --reg mirror.dat --no-rev-face-order --tval-xyz func.mgz --tval ./lh.func` | yes |
| `--seed` (int) | mri_surf2surf.cpp:1322 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --synth --seed 77` | yes |
| `--sd` (word) | mri_surf2surf.cpp:1328 | same | `mri_surf2surf --sd sub --s e --hemi lh --sval vb.mgh --tval out.mgh` | yes |
| `--s` (word) | mri_surf2surf.cpp:1335 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh` | yes: `mri_surf2surf --reg reg.dat --reg-diff reg2.dat --sval-xyz white --rms rms.dat --s sub-01 --hemi lh` |
| `--srcsubject` (word) | mri_surf2surf.cpp:1342 | same | `mri_surf2surf --srcsubject a --trgsubject a --hemi lh --sval v3.mgh --tval out.mgh` | yes: `mri_surf2surf --srcsubject sub-01 --trgsubject fsaverage5 --hemi lh --sval thickness --sfmt curv --tval out.mgh` |
| `--srcsurfval` (word) | mri_surf2surf.cpp:1348 | same | `mri_surf2surf --s a --hemi lh --srcsurfval v1.mgh --tval out.mgh` | yes |
| `--sval` (word) | mri_surf2surf.cpp:1348 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh` | yes: `mri_surf2surf --srcsubject sub-01 --trgsubject fsaverage5 --hemi lh --sval thickness --sfmt curv --tval out.mgh` |
| `--sval-xyz` (word) | mri_surf2surf.cpp:1354 | same | `mri_surf2surf --s a --hemi lh --sval-xyz white --tval out.mgh` | yes: `mri_surf2surf --reg reg.dat --reg-diff reg2.dat --sval-xyz white --rms rms.dat --s sub-01 --hemi lh` |
| `--patch` (int, word, word) | mri_surf2surf.cpp:1362 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --patch cut.patch white 1 --tval ./lh.out.patch --srcsurfreg sphere.reg` | refused: exit 251: error: MRISreadPatch: bad vertex # (62977023) found in patch file |
| `--projabs` (float, word) | mri_surf2surf.cpp:1372 | same | `mri_surf2surf --s a --hemi lh --projabs white -1.25 --tval ./lh.in` | yes |
| `--projfrac` (float, word) | mri_surf2surf.cpp:1384 | same | `mri_surf2surf --s a --hemi lh --projfrac white 0.5 --tval ./lh.mid` | yes: `mri_surf2surf --s sub-01 --hemi lh --projfrac white 0.5 --tval ./lh.mid` |
| `--proj-norm` | mri_surf2surf.cpp:1396 | same | `mri_surf2surf --proj-norm a/surf/lh.white 2 ./lh.out` | yes |
| `--reshape-factor` (int) | mri_surf2surf.cpp:1412 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v3.mgh --tval out.mgh --reshape-factor 3` | yes |
| `--sval-nxyz` (word) | mri_surf2surf.cpp:1419 | same | `mri_surf2surf --s a --hemi lh --sval-nxyz white --tval out.mgh` | yes |
| `--sval-tal-xyz` (word) | mri_surf2surf.cpp:1426 | same | `mri_surf2surf --s a --hemi lh --sval-tal-xyz white --tval out.mgh` | yes |
| `--reg` (word) | mri_surf2surf.cpp:1434 | same | `mri_surf2surf --s a --hemi lh --sval-xyz white --tval out.mgh --reg nosuch.lta` | yes: `mri_surf2surf --reg reg.dat --reg-diff reg2.dat --sval-xyz white --rms rms.dat --s sub-01 --hemi lh` |
| `--reg-inv` (word) | mri_surf2surf.cpp:1434 | same | `mri_surf2surf --s a --hemi lh --sval-xyz white --reg-inv reg.dat --tval-xyz func.mgz --tval ./lh.func` | yes |
| `--reg-diff` (word) | mri_surf2surf.cpp:1481 | same | `mri_surf2surf --reg reg.dat --reg-diff reg2.dat --sval-xyz white --rms rms.dat --s a --hemi lh` | yes: `mri_surf2surf --reg reg.dat --reg-diff reg2.dat --sval-xyz white --rms rms.dat --s sub-01 --hemi lh` |
| `--rms` (word) | mri_surf2surf.cpp:1491 | same | `mri_surf2surf --reg reg.dat --sval-xyz white --rms rms.dat --rms-mask zero.mgh --s a --hemi lh` | yes: `mri_surf2surf --reg reg.dat --reg-diff reg2.dat --sval-xyz white --rms rms.dat --s sub-01 --hemi lh` |
| `--rms-mask` (word) | mri_surf2surf.cpp:1497 | same | `mri_surf2surf --reg reg.dat --sval-xyz white --rms rms.dat --rms-mask zero.mgh --s a --hemi lh` | yes |
| `--reg-inv-lrrev` (word) | mri_surf2surf.cpp:1503 | same | `mri_surf2surf --s a --hemi lh --sval-xyz white --reg-inv-lrrev reg.dat --tval out.mgh` | yes |
| `--sval-area` (word) | mri_surf2surf.cpp:1529 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval-area white --tval out.mgh` | yes: `mri_surf2surf --srcsubject sub-01 --trgsubject ico --trgicoorder 5 --hemi lh --sval-area white --jac --tval out.mgh` |
| `--sval-annot` (word) | mri_surf2surf.cpp:1536 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval-annot a/label/lh.aparc.annot --tval ./out.annot` | yes: `mri_surf2surf --srcsubject sub-01 --trgsubject fsaverage5 --hemi lh --sval-annot aparc.annot --tval ./out.annot` |
| `--sval-rip` (word) | mri_surf2surf.cpp:1546 | same | `mri_surf2surf --s a --hemi lh --sval-rip white --tval out.mgh` | yes |
| `--srcdump` (word) | mri_surf2surf.cpp:1553 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --srcdump src.txt --trgdump trg.txt` | yes |
| `--srcfmt` (word) | mri_surf2surf.cpp:1559 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval a/surf/lh.sulc --tval out.mgh --srcfmt curv` | yes |
| `--sfmt` (word) | mri_surf2surf.cpp:1559 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval a/surf/lh.sulc --tval out.mgh --sfmt curv` | yes: `mri_surf2surf --srcsubject sub-01 --trgsubject fsaverage5 --hemi lh --sval thickness --sfmt curv --tval out.mgh` |
| `--src_type` (word) | mri_surf2surf.cpp:1559 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval ./v1.w --tval out.mgh --src_type paint` | yes |
| `--srcicoorder` (int) | mri_surf2surf.cpp:1567 | same | `mri_surf2surf --srcsubject ico --srcicoorder 4 --trgsubject b --hemi lh --sval ./v1.w --sfmt w --tval out.mgh` | yes |
| `--nsmooth-in` (int) | mri_surf2surf.cpp:1573 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --nsmooth-in 0` | yes |
| `--nsmooth-out` (int) | mri_surf2surf.cpp:1583 | same | `mri_surf2surf --s a --hemi lh --sval v3.mgh --tval out.mgh --prune --nsmooth-out 2` | yes |
| `--nsmooth` (int) | mri_surf2surf.cpp:1583 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --nsmooth-in 2 --nsmooth 1` | yes |
| `--fwhm-src` (float) | mri_surf2surf.cpp:1594 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --conv --fwhm-src 12` | yes |
| `--fwhm` (float) | mri_surf2surf.cpp:1601 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --fwhm 8` | yes: `mri_surf2surf --s sub-01 --hemi lh --sval thickness --sfmt curv --fwhm 5 --cortex --tval out.mgh` |
| `--fwhm-trg` (float) | mri_surf2surf.cpp:1601 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --fwhm-src 6 --fwhm-trg 10` | yes |
| `--label-trg` (word) | mri_surf2surf.cpp:1609 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --label-trg lh.cortex.label` | yes |
| `--label-src` (word) | mri_surf2surf.cpp:1616 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --label-src lh.cortex.label` | yes |
| `--label-invert` | mri_surf2surf.cpp:1623 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --label-src lh.cortex.label --label-invert --nsmooth-in 2` | yes |
| `--cortex` | mri_surf2surf.cpp:1624 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --cortex --nsmooth-in 3` | yes: `mri_surf2surf --s sub-01 --hemi lh --sval thickness --sfmt curv --fwhm 5 --cortex --tval out.mgh` |
| `--no-cortex` | mri_surf2surf.cpp:1626 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --cortex --no-cortex` | yes |
| `--trgsubject` (word) | mri_surf2surf.cpp:1631 | same | `mri_surf2surf --srcsubject a --trgsubject a --hemi lh --sval v3.mgh --tval out.mgh` | yes: `mri_surf2surf --srcsubject sub-01 --trgsubject fsaverage5 --hemi lh --sval thickness --sfmt curv --tval out.mgh` |
| `--trgicoorder` (int) | mri_surf2surf.cpp:1637 | same | `mri_surf2surf --srcsubject ico --trgsubject ico --trgicoorder 2 --hemi lh --sval v1.mgh --tval out.mgh` | yes: `mri_surf2surf --srcsubject sub-01 --trgsubject ico --trgicoorder 5 --hemi lh --sval-area white --jac --tval out.mgh` |
| `--trgsurfval` (word) | mri_surf2surf.cpp:1643 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --trgsurfval out.mgh` | yes |
| `--tval` (word) | mri_surf2surf.cpp:1643 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh` | yes: `mri_surf2surf --srcsubject sub-01 --trgsubject fsaverage5 --hemi lh --sval thickness --sfmt curv --tval out.mgh` |
| `--trgval` (word) | mri_surf2surf.cpp:1643 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --trgval out.mgh` | yes |
| `--o` (word) | mri_surf2surf.cpp:1643 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --o out.mgh` | yes |
| `--tval-xyz` (word) | mri_surf2surf.cpp:1650 | same | `mri_surf2surf --s a --hemi lh --sval-tal-xyz white --tval-xyz a/mri/orig.mgz --tval ./lh.tal` | yes |
| `--trgdump` (word) | mri_surf2surf.cpp:1659 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --srcdump src.txt --trgdump trg.txt` | yes |
| `--trgfmt` (word) | mri_surf2surf.cpp:1665 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v3.mgh --tval ./out.w --trgfmt w --frame 2` | yes |
| `--tfmt` (word) | mri_surf2surf.cpp:1665 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v3.mgh --tval ./out.w --tfmt w --frame 2` | yes |
| `--trg_type` (word) | mri_surf2surf.cpp:1665 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out --trg_type curv` | yes |
| `--frame` (int) | mri_surf2surf.cpp:1673 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v3.mgh --tval ./lh.out --trg_type curv --frame 1` | yes |
| `--cavtx` (int) | mri_surf2surf.cpp:1679 | same | `mri_surf2surf --cavtx 1 --proj-norm a/surf/lh.white 2 ./lh.out` | yes |
| `--hemi` (word) | mri_surf2surf.cpp:1686 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh` | yes: `mri_surf2surf --srcsubject sub-01 --trgsubject fsaverage5 --hemi lh --sval thickness --sfmt curv --tval out.mgh` |
| `--h` (word) | mri_surf2surf.cpp:1686 | same | `mri_surf2surf --s a --h lh --sval v1.mgh --tval out.mgh` | yes |
| `--srchemi` (word) | mri_surf2surf.cpp:1693 | same | `mri_surf2surf --srcsubject a --trgsubject b --srchemi lh --trghemi rh --sval v1.mgh --tval out.mgh` | yes |
| `--trghemi` (word) | mri_surf2surf.cpp:1699 | same | `mri_surf2surf --srcsubject a --trgsubject b --srchemi lh --trghemi rh --sval v1.mgh --tval out.mgh` | yes |
| `--dual-hemi` | mri_surf2surf.cpp:1705 | same | `mri_surf2surf --srcsubject a --trgsubject b --srchemi lh --trghemi rh --dual-hemi --sval v1.mgh --tval out.mgh` | yes |
| `--surfreg` (word) | mri_surf2surf.cpp:1707 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --surfreg sphere.two` | yes |
| `--srcsurfreg` (word) | mri_surf2surf.cpp:1714 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --patch cut.patch white 1 --tval ./lh.out.patch --srcsurfreg sphere.reg` | yes: `mri_surf2surf --srcsubject a --trgsubject ico --hemi lh --sval v1.mgh --tval out.mgh --trgicoorder 1 --srcsurfreg sphere.two` |
| `--trgsurfreg` (word) | mri_surf2surf.cpp:1720 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --trgsurfreg sphere.far` | yes |
| `--mapmethod` (word) | mri_surf2surf.cpp:1726 | same | `mri_surf2surf --srcsubject a --trgsubject a --hemi lh --sval v3.mgh --tval out.mgh --mapmethod nnf` | yes |
| `--mul` (float) | mri_surf2surf.cpp:1737 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --mul 2.5` | yes |
| `--div` (float) | mri_surf2surf.cpp:1749 | same | `mri_surf2surf --s a --hemi lh --sval v1.mgh --tval out.mgh --div -3` | yes |
| `--srchits` (word) | mri_surf2surf.cpp:1766 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --jac --srchits ./sh.w --trgdist td.mgh --vtxmap map.txt` | yes |
| `--srcdist` (word) | mri_surf2surf.cpp:1772 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --srchits ./sh.w --srcdist ./sd.w --trghits ./th.w --trgdist td.mgh...` | yes: `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --srchits ./sh.w --srcdist ./sd.w --trghits ./th.w --trgdist td.mgh...` |
| `--trghits` (word) | mri_surf2surf.cpp:1778 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --srchits ./sh.w --srcdist ./sd.w --trghits ./th.w --trgdist td.mgh...` | yes: `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --srchits ./sh.w --srcdist ./sd.w --trghits ./th.w --trgdist td.mgh...` |
| `--trgdist` (word) | mri_surf2surf.cpp:1784 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --jac --srchits ./sh.w --trgdist td.mgh --vtxmap map.txt` | yes |
| `--vtxmap` (word) | mri_surf2surf.cpp:1791 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out.mgh --jac --srchits ./sh.w --trgdist td.mgh --vtxmap map.txt` | yes |
| `--proj-surf` (float) | mri_surf2surf.cpp:1798 | same | `mri_surf2surf --proj-surf a/surf/lh.white v1.mgh 0.5 ./lh.out` | yes |
| `--normvar` | its help | help only | exit 255: ERROR: Option --normvar unknown (`mri_surf2surf --normvar`) | - |

## Values (9 of 9)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--s ico` | mri_surf2surf.cpp:553 | same | `mri_surf2surf --s ico --proj-norm a/surf/lh.white 2 ./lh.out` | yes |
| `--srcfmt curv` | mri_surf2surf.cpp:607 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval a/surf/lh.sulc --tval out.mgh --sfmt curv` | yes: `mri_surf2surf --srcsubject sub-01 --trgsubject fsaverage5 --hemi lh --sval thickness --sfmt curv --tval out.mgh` |
| `--srcfmt paint` | mri_surf2surf.cpp:619 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval ./v1.w --tval out.mgh --src_type paint` | yes |
| `--srcfmt w` | mri_surf2surf.cpp:619 | same | `mri_surf2surf --srcsubject ico --trgsubject b --hemi lh --sval ./v1.w --sfmt w --tval out.mgh` | yes |
| `--mapmethod nnfr` | mri_surf2surf.cpp:937 | same | `mri_surf2surf --mapmethod nnfr --proj-norm a/surf/lh.white 2 ./lh.out` | yes |
| `--trgfmt paint` | mri_surf2surf.cpp:1121 | same | `mri_surf2surf --trgfmt paint --proj-norm a/surf/lh.white 2 ./lh.out` | yes |
| `--trgfmt w` | mri_surf2surf.cpp:1121 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v3.mgh --tval ./out.w --tfmt w --frame 2` | yes |
| `--trgfmt curv` | mri_surf2surf.cpp:1126 | same | `mri_surf2surf --srcsubject a --trgsubject b --hemi lh --sval v1.mgh --tval out --trg_type curv` | yes |
| `--mapmethod nnf` | mri_surf2surf.cpp:1731 | same | `mri_surf2surf --srcsubject a --trgsubject a --hemi lh --sval v3.mgh --tval out.mgh --mapmethod nnf` | yes |
