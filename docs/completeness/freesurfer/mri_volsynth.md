# mri_volsynth, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_volsynth.cpp | same | `mri_volsynth --hsynth t.mgz missing.mgz 0 h.mgz` |

## Options (57 of 57)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mri_volsynth.cpp:606 | same | `mri_volsynth --help` (prints and stops) |
| `--version` | mri_volsynth.cpp:607 | same | `mri_volsynth --version` (prints and stops) |
| `--debug` | mri_volsynth.cpp:608 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --debug --hsc 0.5 2 --abs` |
| `--abs` | mri_volsynth.cpp:609 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --abs --ABS` |
| `--nogmnnorm` | mri_volsynth.cpp:610 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --fwhm 2.5 --nogmnnorm` |
| `--rescale` | mri_volsynth.cpp:611 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --fwhm 2 --rescale` |
| `--norescale` | mri_volsynth.cpp:612 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --fwhm 2 --rescale --norescale --pdf z` |
| `--no-output` | mri_volsynth.cpp:613 | same | `mri_volsynth --seed 53 --curv subj lh --no-output` |
| `--fft` | mri_volsynth.cpp:614 | same | `mri_volsynth --seed 53 --dim 8 8 8 2 --fwhm 2 --fft --o x.mgz` |
| `--offset` | mri_volsynth.cpp:615 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --offset` |
| `--offset-mid` | mri_volsynth.cpp:616 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --offset-mid` |
| `--hsc` (float, float) | mri_volsynth.cpp:620 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --hsc 0.5 2` |
| `--sum2` (word) | mri_volsynth.cpp:627 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --sum2 s.txt` |
| `--hsynth` (int, word) | mri_volsynth.cpp:635 | same | `mri_volsynth --hsynth t.mgz missing.mgz 0 h.mgz` |
| `--vol` (word) | mri_volsynth.cpp:646 | same | `mri_volsynth --pdf z --dim 8 8 8 1 --seed 6 --vol v.mgz` |
| `--o` (word) | mri_volsynth.cpp:646 | same | `mri_volsynth --o x.mgz` |
| `--temp` (word) | mri_volsynth.cpp:656 | same | `mri_volsynth --seed 53 --temp subj/surf/lh.thickness --o x.mgz` |
| `--template` (word) | mri_volsynth.cpp:656 | same | `mri_volsynth --seed 53 --template subj/surf/lh.thickness --o x.mgz` |
| `--curv` (word, word) | mri_volsynth.cpp:669 | same | `mri_volsynth --seed 53 --curv subj lh --o x.curv` |
| `--dim` (int, word, word, word) | mri_volsynth.cpp:682 | same | `mri_volsynth --seed 53 --dim 4 4 4 0 --o x.mgz` |
| `--dim-surf` (word) | mri_volsynth.cpp:688 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --dim-surf subj/surf/lh.orig` |
| `--nframes` (int) | mri_volsynth.cpp:698 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --nframes 0` |
| `--TR` (float) | mri_volsynth.cpp:704 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --tr 1500` |
| `--tr` (float) | mri_volsynth.cpp:704 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --tr 1500` |
| `--res` (float, word, word, word) | mri_volsynth.cpp:709 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --res 2 x 1 3` |
| `--vox-size` (float, word, word, word) | mri_volsynth.cpp:715 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --vox-size 2 1 1` |
| `--c_ras` (float, word, word) | mri_volsynth.cpp:722 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --c_ras 1 2 3` |
| `--p0` (float, word, word) | mri_volsynth.cpp:727 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --cdircos 0 1 0 --rdircos 0 0 1 --sdircos 1 0 0 --p0 1 2 3` |
| `--cdircos` (float, word, word) | mri_volsynth.cpp:733 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --cdircos 0 1 0 --rdircos 0 0 1 --sdircos 1 0 0 --p0 1 2 3` |
| `--rdircos` (float, word, word) | mri_volsynth.cpp:737 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --cdircos 0 1 0 --rdircos 0 0 1 --sdircos 1 0 0 --p0 1 2 3` |
| `--sdircos` (float, word, word) | mri_volsynth.cpp:741 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --cdircos 0 1 0 --rdircos 0 0 1 --sdircos 1 0 0 --p0 1 2 3` |
| `--fwhm` (float) | mri_volsynth.cpp:745 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --fwhm 2` |
| `--precision` (word) | mri_volsynth.cpp:750 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --precision Float` |
| `--seed` (int) | mri_volsynth.cpp:754 | same | `mri_volsynth --seed 53 --o x.mgz` |
| `--seedfile` (word) | mri_volsynth.cpp:759 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --seedfile seed.txt` |
| `--pdf` (word) | mri_volsynth.cpp:764 | same | `mri_volsynth --pdf const --dim 4 4 4 2 --o x.mgz` |
| `--bb` (int, int, int, int, int, int) | mri_volsynth.cpp:768 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --bb -1 -1 -1 2 3 1` |
| `--checker` | mri_volsynth.cpp:779 | same | `mri_volsynth --checker --hsynth t.mgz missing.mgz 0 h.mgz` |
| `--dof-num` (int) | mri_volsynth.cpp:781 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --pdf F --dof-num 5 --dof 30` |
| `--val-a` (float) | mri_volsynth.cpp:786 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --grid 2 3 1 --val-a 9` |
| `--val-b` (float) | mri_volsynth.cpp:790 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --val-b 0.5 --pdf boundingbox` |
| `--radius` (float) | mri_volsynth.cpp:799 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf sphere --radius 1.5 --val-a 7` |
| `--vox-radius` (float) | mri_volsynth.cpp:799 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf sphere --vox-radius 0` |
| `--mm-radius` (float) | mri_volsynth.cpp:804 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf sphere --mm-radius 2 --sphere-center 1 2 3` |
| `--sphere-center` (int, int, int) | mri_volsynth.cpp:809 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf sphere --mm-radius 2 --sphere-center 1 2 3` |
| `--dof-den` (int) | mri_volsynth.cpp:817 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --pdf chi2 --dof-den 31` |
| `--dof` (int) | mri_volsynth.cpp:817 | same | `mri_volsynth --pdf t --dof 2 --dim 8 7 6 3 --seed 13 --vol out.mgz` |
| `--gmean` (float) | mri_volsynth.cpp:821 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --gmean 3.5 --gstd 0.25` |
| `--gstd` (float) | mri_volsynth.cpp:825 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --gmean 3.5 --gstd 0.25` |
| `--grid` (int, int, int) | mri_volsynth.cpp:830 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --grid 2 3 1 --val-a 9` |
| `--cube` (float) | mri_volsynth.cpp:838 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --cube 2.5 --val-a 3` |
| `--delta-crsf` (int, int, int, int) | mri_volsynth.cpp:844 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --delta-crsf 9 0 0 0 --pdf delta` |
| `--delta-val` (float) | mri_volsynth.cpp:852 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf delta --delta-crsf 1 2 3 1 --delta-val 4 --delta-val-off 0.5` |
| `--delta-val-off` (float) | mri_volsynth.cpp:856 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf delta --delta-crsf 1 2 3 1 --delta-val 4 --delta-val-off 0.5` |
| `--spike` (int) | mri_volsynth.cpp:860 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --spike 1` |
| `--cp` (word) | mri_volsynth.cpp:865 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --cp missing.dat` |
| `--ctab` (word) | mri_volsynth.cpp:873 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --ctab colours.txt --pdf const` |

## Values (24 of 24)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--pdf gaussian` | mri_volsynth.cpp:228 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf gaussian` |
| `--pdf uniform` | mri_volsynth.cpp:230 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf uniform` |
| `--pdf const` | mri_volsynth.cpp:232 | same | `mri_volsynth --pdf const --dim 4 4 4 2 --o x.mgz` |
| `--pdf sphere` | mri_volsynth.cpp:234 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --pdf sphere` |
| `--pdf delta` | mri_volsynth.cpp:246 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --pdf delta` |
| `--pdf chi2` | mri_volsynth.cpp:261 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf chi2` |
| `--pdf z` | mri_volsynth.cpp:268 | same | `mri_volsynth --pdf z --dim 8 8 8 1 --seed 6 --vol v.mgz` |
| `--pdf t` | mri_volsynth.cpp:276 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf t` |
| `--pdf tr` | mri_volsynth.cpp:283 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --pdf tr` |
| `--pdf F` | mri_volsynth.cpp:301 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf F` |
| `--pdf Fr` | mri_volsynth.cpp:309 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --pdf Fr` |
| `--pdf voxcrs` | mri_volsynth.cpp:325 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf voxcrs` |
| `--pdf boundingbox` | mri_volsynth.cpp:338 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --pdf boundingbox` |
| `--pdf checker` | mri_volsynth.cpp:345 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf checker` |
| `--pdf grid` | mri_volsynth.cpp:350 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf grid` |
| `--pdf cube` | mri_volsynth.cpp:362 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf cube` |
| `--pdf sliceno` | mri_volsynth.cpp:403 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf sliceno` |
| `--pdf indexno` | mri_volsynth.cpp:412 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf indexno` |
| `--pdf crs` | mri_volsynth.cpp:421 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --pdf crs` |
| `--pdf cp` | mri_volsynth.cpp:430 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --pdf cp` |
| `--precision uchar` | mri_volsynth.cpp:1026 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --precision UCHAR --pdf const --val-a 3.6` |
| `--precision short` | mri_volsynth.cpp:1027 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --precision short --gstd 1000` |
| `--precision int` | mri_volsynth.cpp:1028 | same | `mri_volsynth --template t.mgz --seed 53 --o x.mgz --precision int --gstd 1000` |
| `--precision float` | mri_volsynth.cpp:1029 | same | `mri_volsynth --dim 7 6 5 2 --seed 53 --o x.mgz --precision Float` |
