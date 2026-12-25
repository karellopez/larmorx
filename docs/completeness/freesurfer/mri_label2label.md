# mri_label2label, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_label2label.cpp | same | `mri_label2label --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |

## Options (56 of 56, 1 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mri_label2label.cpp:931 | same | `mri_label2label --help` (prints and stops) |
| `--version` | mri_label2label.cpp:932 | same | `mri_label2label --version` |
| `--debug` | mri_label2label.cpp:933 | same | `mri_label2label --s src --srclabel sd/src/label/vol.label --trglabel ./o17.label --hemi lh --paint 30 white --debug` |
| `--hash` | mri_label2label.cpp:934 | same | `mri_label2label --hash --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--nohash` | mri_label2label.cpp:935 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel o3.label --hemi lh --nohash` |
| `--norevmap` | mri_label2label.cpp:936 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel o2.label --hemi lh --norevmap` |
| `--revmap` | mri_label2label.cpp:937 | same | `mri_label2label --revmap --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--usepathfiles` | mri_label2label.cpp:938 | same | `mri_label2label --srcsubject src --trgsubject trg --srclabel sd/src/label/b1.path --trglabel o50.path --regmethod volume --usepathfiles` |
| `--xfm-invert` | mri_label2label.cpp:939 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel ./o19.label --reg reg.dat --xfm-invert` |
| `--src-invert` | mri_label2label.cpp:940 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o6.label --hemi lh --src-invert` |
| `--direct` (word, word) | mri_label2label.cpp:941 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel o.label --hemi lh --direct sd/src/...` |
| `--trg-invert` | mri_label2label.cpp:949 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o7.label --hemi lh --trg-invert` |
| `--scanner` | mri_label2label.cpp:950 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o12.label --hemi lh --outstat m1...` |
| `--to-scanner` (word) | mri_label2label.cpp:951 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel o26.label --regmethod volume --to-scanner sd/src/mri/or...` |
| `--to-tkr` (word) | mri_label2label.cpp:957 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/scan.label --trgsubject trg --trglabel ./o25.label --regmethod volume --to-tkr sd/src/mri/ori...` |
| `--s` (word) | mri_label2label.cpp:965 | same | `mri_label2label --s src --srclabel sd/src/label/vol.label --trglabel ./o17.label --hemi lh --paint 30 white --debug` |
| `--sd` (word) | mri_label2label.cpp:972 | same | `mri_label2label --sd . --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--dilate` (int) | mri_label2label.cpp:976 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o8.label --hemi lh --dilate 1 --...` |
| `--ring` (int) | mri_label2label.cpp:980 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o9.label --hemi lh --ring 1` |
| `--erode` (int) | mri_label2label.cpp:984 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o8.label --hemi lh --dilate 1 --...` |
| `--open` (int) | mri_label2label.cpp:988 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o10.label --hemi lh --open 1 --c...` |
| `--close` (int) | mri_label2label.cpp:992 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o10.label --hemi lh --open 1 --c...` |
| `--srcsubject` (word) | mri_label2label.cpp:996 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel o18.label --regmethod volume` |
| `--srclabel` (word) | mri_label2label.cpp:1000 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel o18.label --regmethod volume` |
| `--sample` (word) | mri_label2label.cpp:1004 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o24.label --hemi lh --sample sd/...` |
| `--srcicoorder` (int) | mri_label2label.cpp:1008 | same | `mri_label2label --srcsubject ico --srcicoorder 0 --srclabel ico.label --trgsubject trg --trglabel ./o90.label --hemi lh --regmethod surface --nohash` |
| `--srcmask` (float, word) | mri_label2label.cpp:1012 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o67.label --hemi lh --srcmask ma...` |
| `--srcmaskframe` (int) | mri_label2label.cpp:1021 | same | `mri_label2label --srcmaskframe 1 --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--srcmasksign` (word) | mri_label2label.cpp:1025 | same | `mri_label2label --srcsubject sub-01 --srclabel lh.BA1_exvivo.label --trgsubject fsaverage --hemi lh --regmethod surface --trglabel ./x2.label --srcmas...` [FreeSurfer's result now; its stored one was another] |
| `--trgsubject` (word) | mri_label2label.cpp:1038 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel o18.label --regmethod volume` |
| `--trglabel` (word) | mri_label2label.cpp:1042 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel o18.label --regmethod volume` |
| `--trgsurface` (word) | mri_label2label.cpp:1046 | same | `mri_label2label --trgsurface white --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--trgsurf` (word) | mri_label2label.cpp:1046 | same | `mri_label2label --trgsurf white --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--surfreg` (word) | mri_label2label.cpp:1051 | same | `mri_label2label --surfreg sphere.reg --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--srcsurfreg` (word) | mri_label2label.cpp:1056 | same | `mri_label2label --srcsurfreg sphere.reg --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--trgsurfreg` (word) | mri_label2label.cpp:1061 | same | `mri_label2label --trgsurfreg sphere.reg --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--srcsurfreg-file` (word) | mri_label2label.cpp:1066 | same | `mri_label2label --srcsurfreg-file sd/src/surf/lh.sphere.reg --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--trgsurfreg-file` (word) | mri_label2label.cpp:1071 | same | `mri_label2label --trgsurfreg-file sd/trg/surf/lh.sphere.reg --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--trgicoorder` (int) | mri_label2label.cpp:1077 | same | `mri_label2label --srcsubject sub-01 --srclabel lh.BA1_exvivo.label --trgsubject ico --trgicoorder 7 --hemi lh --regmethod surface --trglabel ./x3.labe...` [FreeSurfer's result now; its stored one was another] |
| `--hashres` (float) | mri_label2label.cpp:1081 | same | `mri_label2label --hashres 0.5 --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--projabs` (float) | mri_label2label.cpp:1085 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o4.label --hemi lh --projabs 0.5` |
| `--projfrac` (float) | mri_label2label.cpp:1090 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o5.label --hemi lh --projfrac 0....` |
| `--hemi` (word) | mri_label2label.cpp:1095 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel o1.label --hemi lh` |
| `--srchemi` (word) | mri_label2label.cpp:1099 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o13.label --srchemi lh --trghemi...` |
| `--trghemi` (word) | mri_label2label.cpp:1103 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o13.label --srchemi lh --trghemi...` |
| `--regmethod` (word) | mri_label2label.cpp:1107 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel o18.label --regmethod volume` |
| `--paint` (float, word) | mri_label2label.cpp:1119 | same | `mri_label2label --s src --srclabel sd/src/label/vol.label --trglabel ./o17.label --hemi lh --paint 30 white --debug` |
| `--dminmin` (word) | mri_label2label.cpp:1129 | same | `mri_label2label --s src --srclabel sd/src/label/vol.label --trglabel ./o16.label --hemi lh --paint 3 white --dminmin d16.mgh` |
| `--xfm` (word) | mri_label2label.cpp:1134 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel ./o20.label --regmethod vol --xfm x.lta` |
| `--reg` (word) | mri_label2label.cpp:1139 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel ./o19.label --reg reg.dat --xfm-invert` |
| `--outmask` (word) | mri_label2label.cpp:1145 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o11.label --hemi lh --outmask m1...` |
| `--surf-label2mask` (word, word, word) | mri_label2label.cpp:1150 | same | `mri_label2label --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--outstat` (word) | mri_label2label.cpp:1164 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel ./o12.label --hemi lh --outstat m1...` |
| `--Gdiag_no` (int) | mri_label2label.cpp:1170 | diagnostic |  |
| `--label-cortex` (int, word, word, word) | mri_label2label.cpp:1176 | same | `mri_label2label --label-cortex sd/src/surf/lh.white aseg.mgz 0 c22.label` |
| `--baryfill` | mri_label2label.cpp:1212 | same | `mri_label2label --baryfill sd/src/surf/lh.white sd/src/label/lh.a.label 0.1 ./b77.label` |
| `--annot-fill-holes` | mri_label2label.cpp:1228 | same | `mri_label2label --annot-fill-holes sd/src/surf/lh.white annot.mgz f88.mgz` |

## Values (9 of 9)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--regmethod volume` | mri_label2label.cpp:399 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel o18.label --regmethod volume` |
| `--regmethod surface` | mri_label2label.cpp:485 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface --trglabel o1.label --hemi lh` |
| `--s ico` | mri_label2label.cpp:490 | same | `mri_label2label --s ico --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--srcmasksign abs` | mri_label2label.cpp:1029 | same | `mri_label2label --srcmasksign abs --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--srcmasksign pos` | mri_label2label.cpp:1030 | same | `mri_label2label --srcsubject sub-01 --srclabel lh.BA1_exvivo.label --trgsubject fsaverage --hemi lh --regmethod surface --trglabel ./x2.label --srcmas...` [FreeSurfer's result now; its stored one was another] |
| `--srcmasksign neg` | mri_label2label.cpp:1031 | same | `mri_label2label --srcmasksign neg --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--regmethod surf` | mri_label2label.cpp:1111 | same | `mri_label2label --regmethod surf --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
| `--regmethod vol` | mri_label2label.cpp:1111 | same | `mri_label2label --srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel ./o20.label --regmethod vol --xfm x.lta` |
| `--s talairach` | mri_label2label.cpp:1565 | same | `mri_label2label --s talairach --surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh` |
