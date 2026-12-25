# mri_info, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| the call without the options below | mri_info.cpp | same | `mri_info --otags tags.mgz seg.mgz` | yes: `mri_info orig.mgz` | same |  |

## Options (68 of 68, 2 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `-version` | mri_info.cpp:125 | same | `mri_info -version` | yes: `mri_info -version --otags tags.mgz seg.mgz` | same |  |
| `--all-info` | mri_info.cpp:125 | same | `mri_info --all-info` | yes: `mri_info --all-info --otags tags.mgz seg.mgz` | same |  |
| `-all-info` | mri_info.cpp:125 | same | `mri_info -all-info` | yes: `mri_info -all-info --otags tags.mgz seg.mgz` | same |  |
| `--help` | mri_info.cpp:201 | same | `mri_info --help` (prints and stops) | - | same |  |
| `--version` | mri_info.cpp:205 | same | `mri_info --version` | yes | same |  |
| `--dump` | mri_info.cpp:209 | same | `mri_info --o out.txt --cras --dump v1.mgh v0.mgz` | yes | same |  |
| `--zero-cras` | mri_info.cpp:213 | same | `mri_info --o out.txt --zero-cras v0.img v1.mgh --sdc` | yes | same |  |
| `--debug` | mri_info.cpp:217 | diagnostic |  | - | - |  |
| `--tr` | mri_info.cpp:221 | same | `mri_info --tr v0.nii.gz --o out.txt` | yes | same |  |
| `--te` | mri_info.cpp:225 | same | `mri_info --te p.mgh` | yes | same |  |
| `--ti` | mri_info.cpp:229 | same | `mri_info --ti v1.mgz v0.nii.gz v2.nii.gz` | yes | same |  |
| `--fa` | mri_info.cpp:233 | same | `mri_info v0.mgh --fa v1.mgz --o out.txt` | yes | same |  |
| `--fad` | mri_info.cpp:237 | same | `mri_info v1.mgz --depth --fad v0.mgz v2.mgz --o out.txt` | yes | same |  |
| `--flip_angle` | mri_info.cpp:241 | same | `mri_info --flip_angle v.mgz` | yes | same |  |
| `--pedir` | mri_info.cpp:245 | same | `mri_info v1.mgz v0.img --o out.txt --pedir --orig_ras2vox` | yes | same |  |
| `--cres` | mri_info.cpp:249 | same | `mri_info --cres v0.mgz` | yes | same |  |
| `--xsize` | mri_info.cpp:253 | same | `mri_info m0.m3z --o out.txt --xsize` | yes: `mri_info --xsize v.mgz` | same |  |
| `--rres` | mri_info.cpp:257 | same | `mri_info --rres v0.mgz v2.nii.gz v1.nii` | yes | same |  |
| `--ysize` | mri_info.cpp:261 | same | `mri_info --ysize v.mgz` | yes | same |  |
| `--sres` | mri_info.cpp:265 | same | `mri_info v1.nii.gz --sres --o out.txt v2.mgh v0.mgz` | yes | same |  |
| `--zsize` | mri_info.cpp:269 | same | `mri_info v1.mgz v0.img --zsize --o out.txt --ras2vox-tkr` | yes | same |  |
| `--voxvol` | mri_info.cpp:273 | same | `mri_info --voxvol v.mgz` | yes | same |  |
| `--type` | mri_info.cpp:277 | same | `mri_info v1.img --type v0.nii v2.mgz --height --o out.txt` | yes | same |  |
| `--is-1mm-iso` | mri_info.cpp:281 | same | `mri_info --o out.txt v0.mgz --otags t.bin --is-1mm-iso` | yes | same |  |
| `--conformed` | mri_info.cpp:285 | same | `mri_info --conformed v0.img --o out.txt` | yes: `mri_info v1.img v0.nii.gz --o out.txt --ras2vox --conformed` | same |  |
| `--conformed-to-min` | mri_info.cpp:289 | same | `mri_info --conformed-to-min --o out.txt w0.mgz w1.mgz` | yes: `mri_info --o isconformed --conformed-to-min aseg.auto_noCCseg.mgz` | same |  |
| `--ncols` | mri_info.cpp:293 | same | `mri_info --in_type nii m0.m3z --o out.txt --ncols v1.mgz` | yes | same |  |
| `--width` | mri_info.cpp:297 | same | `mri_info --width v1.mgz v0.mgh` | yes | same |  |
| `--nrows` | mri_info.cpp:301 | same | `mri_info --o out.txt --nrows v.mgz` | yes | same |  |
| `--height` | mri_info.cpp:305 | same | `mri_info v1.img --type v0.nii v2.mgz --height --o out.txt` | yes | same |  |
| `--nslices` | mri_info.cpp:309 | same | `mri_info --o out.txt --nframes v0.mgz v1.mgh --nslices v2.nii.gz` | yes | same |  |
| `--depth` | mri_info.cpp:313 | same | `mri_info v1.mgz --depth --fad v0.mgz v2.mgz --o out.txt` | yes | same |  |
| `--dim` | mri_info.cpp:317 | same | `mri_info --otags t.bin --o out.txt --dim v0.nii` | yes | same |  |
| `--res` | mri_info.cpp:321 | same | `mri_info --o out.txt --res seg.mgz` | yes | same |  |
| `--min-res` | mri_info.cpp:325 | same | `mri_info v1.mgz --min-res v2.mgz v0.mgh` | yes | same |  |
| `--dof` | mri_info.cpp:329 | same | `mri_info --dof v1.nii.gz --o out.txt v2.nii v0.mgh --vox2ras-tkr` | yes | same |  |
| `--cdc` | mri_info.cpp:333 | same | `mri_info --o out.txt v0.img --cdc` | yes: `mri_info --o out.txt v0.nii.gz --cdc --scanner2tkr` | same |  |
| `--rdc` | mri_info.cpp:337 | same | `mri_info --o out.txt v0.nii --rdc` | yes | same |  |
| `--sdc` | mri_info.cpp:341 | same | `mri_info v1.img --o out.txt --sdc v0.img --stats` | yes: `mri_info --o out.txt --zero-cras v0.img v1.mgh --sdc` | same |  |
| `--vox2ras` | mri_info.cpp:345 | same | `mri_info --o out.txt --vox2ras v1.img v2.mgz v0.nii --voxvolsum` | yes | same |  |
| `--ras2vox` | mri_info.cpp:349 | same | `mri_info v1.img v0.nii.gz --o out.txt --ras2vox --conformed` | yes | same |  |
| `--vox2ras-tkr` | mri_info.cpp:353 | same | `mri_info --dof v1.nii.gz --o out.txt v2.nii v0.mgh --vox2ras-tkr` | yes | same |  |
| `--ras2vox-tkr` | mri_info.cpp:357 | same | `mri_info v1.mgz v0.img --zsize --o out.txt --ras2vox-tkr` | yes | same |  |
| `--vox2ras-fsl` | mri_info.cpp:361 | same | `mri_info --vox2ras-fsl v0.nii --o out.txt --dump v1.nii` | yes | same |  |
| `--tkr2scanner` | mri_info.cpp:365 | same | `mri_info --tkr2scanner seg.mgz` | yes | same |  |
| `--ctab` | mri_info.cpp:369 | same | `mri_info --ctab v0.mgh v1.nii --o out.txt` | yes | same |  |
| `--scanner2tkr` | mri_info.cpp:373 | same | `mri_info --o out.txt v0.nii.gz --cdc --scanner2tkr` | yes | same |  |
| `--ras_good` | mri_info.cpp:377 | same | `mri_info v1.mgh --ras_good --o out.txt v0.mgh` | yes | same |  |
| `--cras` | mri_info.cpp:381 | same | `mri_info --o out.txt --cras --dump v1.mgh v0.mgz` | yes | same |  |
| `--center` | mri_info.cpp:387 | same | `mri_info --center v.mgz` | yes | same |  |
| `--p0` | mri_info.cpp:392 | same | `mri_info --p0 --o out.txt v0.mgz` | yes | same |  |
| `--det` | mri_info.cpp:396 | same | `mri_info v2.mgz v1.mgh w0.mgz --o out.txt --det` | yes | same |  |
| `--nframes` | mri_info.cpp:400 | same | `mri_info v0.mgh --otags t.binz --nframes v1.mgz --o out.txt` | yes: `mri_info --nframes 001.mgz` | same |  |
| `--mid-frame` | mri_info.cpp:404 | same | `mri_info --mid-frame v.mgz` | yes | same |  |
| `--format` | mri_info.cpp:408 | same | `mri_info --o out.txt v0.mgz --fad --format` | yes | same |  |
| `--orientation` | mri_info.cpp:412 | same | `mri_info v0.mgz --o out.txt --orientation m1.m3z` | yes | same |  |
| `--ori` | mri_info.cpp:412 | same | `mri_info v1.mgh --ras2vox-tkr --o out.txt v0.mgz --ori` | yes | same |  |
| `--slicedirection` | mri_info.cpp:417 | same | `mri_info --slicedirection v.mgz` | yes | same |  |
| `--autoalign` | mri_info.cpp:421 | same | `mri_info --o out.txt v1.mgz --autoalign v0.mgz` | yes | same |  |
| `--orig_ras2vox` | mri_info.cpp:425 | same | `mri_info --o out.txt v0.nii.gz --orig_ras2vox v1.mgz` | yes | same |  |
| `--entropy` | mri_info.cpp:429 | same | `mri_info --o out.txt --entropy orig.mgz` | yes: `mri_info --o out.txt --entropy orig.mgz` | same |  |
| `--voxvolsum` | mri_info.cpp:433 | same | `mri_info --o out.txt --voxvolsum rawavg.mgz` | yes: `mri_info --o out.txt --voxvolsum rawavg.mgz` | same |  |
| `--stats` | mri_info.cpp:437 | same | `mri_info v2.nii.gz --stats v1.nii.gz v0.mgz --o out.txt` | yes: `mri_info --o out.txt --stats orig.mgz` | same |  |
| `--cmds` | mri_info.cpp:441 | same | `mri_info v0.img --cmds --cmds --o out.txt v1.mgz` | yes | same |  |
| `--o` | mri_info.cpp:445 | same | `mri_info v2.img w1.mgz --o out.txt v0.mgz` | yes: `mri_info --o out.txt --voxvolsum rawavg.mgz` | same |  |
| `--otags` | mri_info.cpp:452 | same | `mri_info --otags tags.mgz seg.mgz` | yes | same |  |
| `--diag-debug` | mri_info.cpp:460 | diagnostic |  | - | - |  |
| `-it` | mri_info.cpp:462 | same | `mri_info v0.mgz -it analyze4d --otags t.mgz` | yes | same |  |
| `--in_type` | mri_info.cpp:462 | same | `mri_info --o out.txt v1.mgz v0.nii --in_type nii v2.mgh` | yes | same |  |
| `--voxel` (int, int, int) | mri_info.cpp:470 | same | `mri_info --o out.txt --voxel 1 2 0 v.mgz` | yes | same |  |
