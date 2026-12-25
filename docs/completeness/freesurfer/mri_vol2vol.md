# mri_vol2vol, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_vol2vol.cpp | same | `mri_vol2vol --gcam m.mgz ta.lta a.m3z d.lta vsm.mgz 1 o.mgz` |

## Options (73 of 73, 1 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mri_vol2vol.cpp:1200 | same | `mri_vol2vol --help` (prints and stops) |
| `--version` | mri_vol2vol.cpp:1201 | same | `mri_vol2vol --version` |
| `--debug` | mri_vol2vol.cpp:1202 | same | `mri_vol2vol --debug --gcam m.mgz 0 0 r.lta 0 1 o.mgz --foo` |
| `--tal` | mri_vol2vol.cpp:1203 | same | `mri_vol2vol --mov m.mgz --reg r.dat --tal --o o.mgz` |
| `--inv` | mri_vol2vol.cpp:1204 | same | `mri_vol2vol --inv --lta r.lta --mov m.mgz --targ t.mgz --o o.mgz` |
| `--no-resample` | mri_vol2vol.cpp:1205 | same | `mri_vol2vol --no-resample --o o.nii.gz --mov ms.nii.gz --lta r.lta` |
| `--no-resample-scale` (word) | mri_vol2vol.cpp:1206 | same | `mri_vol2vol --no-resample-scale 1 --gcam m.mgz ta.lta a.m3z d.lta vsm.mgz 1 o.mgz` |
| `--regheader` | mri_vol2vol.cpp:1212 | same | `mri_vol2vol --mov seg.mgz --targ m.mgz --regheader --o o.nii` |
| `--kernel` | mri_vol2vol.cpp:1213 | same | `mri_vol2vol --mov seg.mgz --reg r.lta --o o.mgz --kernel` |
| `--nomr` | mri_vol2vol.cpp:1214 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --o o.mgz --regheader --nomr` |
| `--mr` | mri_vol2vol.cpp:1215 | same | `mri_vol2vol --mov m4.mgz --targ t.mgz --xfm x.xfm --o o.mgh --mr` |
| `--delta` | mri_vol2vol.cpp:1216 | same | `mri_vol2vol --lta r.lta --delta --o o.mgh --mov seg.mgz` |
| `--no-save-reg` | mri_vol2vol.cpp:1217 | same | `mri_vol2vol --no-save-reg --gcam m.mgz ta.lta a.m3z d.lta vsm.mgz 1 o.mgz` |
| `--save-reg` | mri_vol2vol.cpp:1218 | same | `mri_vol2vol --mov m.mgz --lta v.lta --o o.mgz --save-reg` |
| `--cost-only` | mri_vol2vol.cpp:1219 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --regheader --o o.mgz --s s1 --cost cost.txt --cost-only` |
| `--synth` | mri_vol2vol.cpp:1220 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --o o.mgz --regheader --seed 7 --synth --nearest` |
| `--soap` (int, word) | mri_vol2vol.cpp:1221 | same | `mri_vol2vol --mov box.mgz --targ t.mgz --regheader --o o.mgz --soap box.mgz 0` |
| `--new` | mri_vol2vol.cpp:1231 | same | `mri_vol2vol --mov seg.mgz --reg r.lta --o o.mgh --new` |
| `--fill-average` | mri_vol2vol.cpp:1232 | same | `mri_vol2vol --mov mu.mgz --fill-average --o o.nii --lta-inv rt.lta --cubic` |
| `--fill-conserve` | mri_vol2vol.cpp:1236 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --o o.mgz --regheader --fill-conserve` |
| `--fill-upsample` (int) | mri_vol2vol.cpp:1240 | same | `mri_vol2vol --mov thin.mgz --reg r.lta --o o.nii.gz --fill-conserve --fill-upsample 3` |
| `--downsample` (int, int, int) | mri_vol2vol.cpp:1245 | same | `mri_vol2vol --mov m.mgz --downsample 2 2 2 --o o.mgz` |
| `--morph` | mri_vol2vol.cpp:1256 | same | `mri_vol2vol --mov m.mgz --s s1 --morph --o o.mgz` |
| `--fstarg` (word) | mri_vol2vol.cpp:1260 | same | `mri_vol2vol --mov m.mgz --s s1 --fstarg --o o.mgz --save-reg` |
| `--inv-morph` | mri_vol2vol.cpp:1268 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --s s1 --inv-morph --o o.mgz --lta r.lta` |
| `--m3z` (word) | mri_vol2vol.cpp:1272 | same | `mri_vol2vol --mov m.mgz --s s1 --morph --o o.mgz --regheader --m3z xb.m3z` |
| `--noDefM3zPath` | mri_vol2vol.cpp:1276 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --o o.mgz --noDefM3zPath` |
| `--mov` (word) | mri_vol2vol.cpp:1280 | same | `mri_vol2vol --o o.nii.gz --mov m.nii.gz --lta-inv rt.lta` |
| `--vsm` (int) | mri_vol2vol.cpp:1285 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --o o.mgz --regheader --vsm vsm.mgz 1` |
| `--vsm-reg` (word) | mri_vol2vol.cpp:1295 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --o o.mgz --regheader --vsm vsm.mgz --vsm-reg v.lta` |
| `--vsm-pedir` (int) | mri_vol2vol.cpp:1301 | same | `mri_vol2vol --vsm-pedir 3 --gcam m.mgz ta.lta a.m3z d.lta vsm.mgz 1 o.mgz` |
| `--targ` (word) | mri_vol2vol.cpp:1306 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --o o.mgz --xfm x.xfm` |
| `--reg` (word) | mri_vol2vol.cpp:1311 | same | `mri_vol2vol --o outdir/o.mgz --mov m4.mgz --reg r.lta` |
| `--lta` | mri_vol2vol.cpp:1329 | same | `mri_vol2vol --mov thin.mgz --lta r.lta --o o.nii.gz` |
| `--lta-inv` | mri_vol2vol.cpp:1329 | same | `mri_vol2vol --o o.nii.gz --mov m.nii.gz --lta-inv rt.lta` |
| `--mni152reg` | mri_vol2vol.cpp:1372 | same | `mri_vol2vol --mov m.mgz --mni152reg --o o.mgz` |
| `--reg-final` (word) | mri_vol2vol.cpp:1377 | same | `mri_vol2vol --mov thin.mgz --reg r.lta --o outdir/o.mgz --reg-final final.dat` |
| `--s` (word) | mri_vol2vol.cpp:1381 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --o o.mgz --s s1` |
| `--copy-ctab` | mri_vol2vol.cpp:1387 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --o o.mgz --regheader --ctab lut.txt --copy-ctab` |
| `--fsl` (word) | mri_vol2vol.cpp:1390 | same | `mri_vol2vol --mov in.mgz --targ like.mgz --fsl x.txt --o o.mgz` |
| `--fslreg` (word) | mri_vol2vol.cpp:1390 | same | `mri_vol2vol --mov in.mgz --targ like.mgz --fslreg x.txt --o o.mgz` |
| `--xfm` (word) | mri_vol2vol.cpp:1402 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --o o.mgz --xfm x.xfm` |
| `--talxfm` (word) | mri_vol2vol.cpp:1409 | same | `mri_vol2vol --mov m.mgz --reg r.dat --talxfm talairach.xfm --o o.mgz` |
| `--out` (word) | mri_vol2vol.cpp:1415 | same | `mri_vol2vol --out o.nii.gz --mov m.nii.gz --lta-inv rt.lta` |
| `--o` (word) | mri_vol2vol.cpp:1415 | same | `mri_vol2vol --o o.nii.gz --mov m.nii.gz --lta-inv rt.lta` |
| `--disp` (word) | mri_vol2vol.cpp:1421 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --lta r.lta --disp d.mgz` |
| `--talres` (int) | mri_vol2vol.cpp:1426 | same | `mri_vol2vol --mov m.mgz --reg r.dat --tal --talres 1 --o o.mgz --save-reg` |
| `--crop` (float) | mri_vol2vol.cpp:1434 | same | `mri_vol2vol --mov box.mgz --crop 2 --lta r.lta --o c.mgz` |
| `--mul` (float) | mri_vol2vol.cpp:1440 | same | `mri_vol2vol --mov m.nii.gz --reg r.lta --o o.nii --mul 1.5` |
| `--slice-crop` (int, int) | mri_vol2vol.cpp:1452 | same | `mri_vol2vol --mov m.mgz --lta-inv rt.lta --o o.nii --slice-crop 0 2` |
| `--slice-reverse` | mri_vol2vol.cpp:1459 | same | `mri_vol2vol --mov box.mgz --lta v.lta --o o.nii.gz --slice-reverse` |
| `--slice-bias` (float) | mri_vol2vol.cpp:1460 | same | `mri_vol2vol --mov mu.mgz --lta v.lta --o outdir/o.mgz --slice-bias 0.75` |
| `--interp` (int) | mri_vol2vol.cpp:1466 | same | `mri_vol2vol --interp nearest --mov seg.mgz --lta v.lta --o o.nii.gz` |
| `--trilin` | mri_vol2vol.cpp:1475 | same | `mri_vol2vol --mov thin.mgz --lta-inv rt.lta --o o.mgz --trilin` |
| `--nearest` | mri_vol2vol.cpp:1478 | same | `mri_vol2vol --nearest --spm-warp m.mgz 0 w.nii x o.mgz` |
| `--cubic` | mri_vol2vol.cpp:1481 | same | `mri_vol2vol --cubic --mov mu.mgz --lta v.lta --o o.mgz` |
| `--precision` (word) | mri_vol2vol.cpp:1484 | same | `mri_vol2vol --lta-inv rt.lta --mov ms.nii.gz --o o.mgh --precision uchar` |
| `--keep-precision` | mri_vol2vol.cpp:1495 | same | `mri_vol2vol --mov mu.mgz --lta-inv rt.lta --o outdir/o.mgz --keep-precision` |
| `--seed` (int) | mri_vol2vol.cpp:1498 | same | `mri_vol2vol --mov m.nii.gz --lta r.lta --o o.mgh --seed 11` |
| `--sd` (word) | mri_vol2vol.cpp:1504 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --o o.mgz --regheader --sd nowhere` |
| `--ctab` (word) | mri_vol2vol.cpp:1509 | same | `mri_vol2vol --mov m4.mgz --lta-inv rt.lta --o o.nii --ctab lut.txt` |
| `--rot` (float, float, float) | mri_vol2vol.cpp:1514 | same | `mri_vol2vol --lta v.lta --rot 3 -2 1 --o o.mgh --mov m4.mgz` |
| `--trans` (float, float, float) | mri_vol2vol.cpp:1525 | same | `mri_vol2vol --mov m.mgz --targ t2.nii.gz --reg r.lta --o o.mgz --trans nan 0 0` |
| `--shear` (float, float, float) | mri_vol2vol.cpp:1536 | same | `mri_vol2vol --mov seg.mgz --lta-inv rt.lta --o o.mgz --shear 0.05 0 0.02` |
| `--vg-thresh` (float) | mri_vol2vol.cpp:1548 | same | `mri_vol2vol --vg-thresh 1000 --gcam m.mgz r.lta a.m3z d.lta 0 1 o.mgz` |
| `--filter` | mri_vol2vol.cpp:1553 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --o o.mgz --regheader --filter` |
| `--gdiagno` (int) | mri_vol2vol.cpp:1556 | diagnostic |  |
| `--subject` (word) | mri_vol2vol.cpp:1560 | same | `mri_vol2vol --mov thin.mgz --subject sx --reg r.lta --shear 0.05 0 0.02 --o o.nii.gz` |
| `--cost` (word) | mri_vol2vol.cpp:1565 | same | `mri_vol2vol --mov m.mgz --targ t.mgz --regheader --o o.mgz --s s1 --cost cost.txt` |
| `--spm-warp` | mri_vol2vol.cpp:1570 | same | `mri_vol2vol --spm-warp m.mgz rt.lta w.nii 0 o.nii.gz` |
| `--gcam` | mri_vol2vol.cpp:1597 | same | `mri_vol2vol --gcam m.mgz ta.lta a.m3z d.lta vsm.mgz 1 o.mgz` |
| `--gcam0` | mri_vol2vol.cpp:1597 | same | `mri_vol2vol --gcam0 m.mgz ta.lta a.m3z c.lta 0 1 o.mgz` |
| `--map-point` | mri_vol2vol.cpp:1639 | same | `mri_vol2vol --map-point 12.875 17 7.125 3 v.lta 3 pt.txt` |
| `--map-point-inv-lta` | mri_vol2vol.cpp:1639 | same | `mri_vol2vol --map-point-inv-lta 4.625 -19.875 22.375 1 rt.lta 1 pt.txt` |

## Values (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--interp sinc` | mri_vol2vol.cpp:1470 | same | `mri_vol2vol --mov m4.mgz --lta r.lta --o o.nii.gz --interp sinc 2` |
