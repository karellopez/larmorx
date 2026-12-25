# mri_info, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| the call without the options below | mri_info.cpp | same | `mri_info --otags tags.mgz seg.mgz` | same |  |

## Options (66 of 66, 1 never compared)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| `--help` | mri_info.cpp:201 | same | `mri_info --help` (prints and stops) | same |  |
| `--version` | mri_info.cpp:205 | same | `mri_info --version` | same |  |
| `--dump` | mri_info.cpp:209 | same | `mri_info --o out.txt --cras --dump v1.mgh v0.mgz` | same |  |
| `--zero-cras` | mri_info.cpp:213 | same | `mri_info --o out.txt --zero-cras v0.img v1.mgh --sdc` | same |  |
| `--debug` | mri_info.cpp:217 | same | `mri_info --debug p.mgh` | same |  |
| `--tr` | mri_info.cpp:221 | same | `mri_info --tr v0.nii.gz --o out.txt` | same |  |
| `--te` | mri_info.cpp:225 | same | `mri_info --te p.mgh` | same |  |
| `--ti` | mri_info.cpp:229 | same | `mri_info --ti v1.mgz v0.nii.gz v2.nii.gz` | same |  |
| `--fa` | mri_info.cpp:233 | same | `mri_info v0.mgh --fa v1.mgz --o out.txt` | same |  |
| `--fad` | mri_info.cpp:237 | same | `mri_info v1.mgz --depth --fad v0.mgz v2.mgz --o out.txt` | same |  |
| `--flip_angle` | mri_info.cpp:241 | same | `mri_info --flip_angle v.mgz` | same |  |
| `--pedir` | mri_info.cpp:245 | same | `mri_info v1.mgz v0.img --o out.txt --pedir --orig_ras2vox` | same |  |
| `--cres` | mri_info.cpp:249 | same | `mri_info --cres v0.mgz` | same |  |
| `--xsize` | mri_info.cpp:253 | same | `mri_info m0.m3z --o out.txt --xsize` | same |  |
| `--rres` | mri_info.cpp:257 | same | `mri_info --rres v0.mgz v2.nii.gz v1.nii` | same |  |
| `--ysize` | mri_info.cpp:261 | same | `mri_info --ysize v.mgz` | same |  |
| `--sres` | mri_info.cpp:265 | same | `mri_info v1.nii.gz --sres --o out.txt v2.mgh v0.mgz` | same |  |
| `--zsize` | mri_info.cpp:269 | same | `mri_info v1.mgz v0.img --zsize --o out.txt --ras2vox-tkr` | same |  |
| `--voxvol` | mri_info.cpp:273 | same | `mri_info --voxvol v.mgz` | same |  |
| `--type` | mri_info.cpp:277 | same | `mri_info v1.img --type v0.nii v2.mgz --height --o out.txt` | same |  |
| `--is-1mm-iso` | mri_info.cpp:281 | same | `mri_info --o out.txt v0.mgz --otags t.bin --is-1mm-iso` | same |  |
| `--conformed` | mri_info.cpp:285 | same | `mri_info --conformed v0.img --o out.txt` | same |  |
| `--conformed-to-min` | mri_info.cpp:289 | same | `mri_info --conformed-to-min --o out.txt w0.mgz w1.mgz` | same |  |
| `--ncols` | mri_info.cpp:293 | same | `mri_info --in_type nii m0.m3z --o out.txt --ncols v1.mgz` | same |  |
| `--width` | mri_info.cpp:297 | same | `mri_info --width v1.mgz v0.mgh` | same |  |
| `--nrows` | mri_info.cpp:301 | same | `mri_info --o out.txt --nrows v.mgz` | same |  |
| `--height` | mri_info.cpp:305 | same | `mri_info v1.img --type v0.nii v2.mgz --height --o out.txt` | same |  |
| `--nslices` | mri_info.cpp:309 | same | `mri_info --o out.txt --nframes v0.mgz v1.mgh --nslices v2.nii.gz` | same |  |
| `--depth` | mri_info.cpp:313 | same | `mri_info v1.mgz --depth --fad v0.mgz v2.mgz --o out.txt` | same |  |
| `--dim` | mri_info.cpp:317 | same | `mri_info --otags t.bin --o out.txt --dim v0.nii` | same |  |
| `--res` | mri_info.cpp:321 | same | `mri_info --o out.txt --res seg.mgz` | same |  |
| `--min-res` | mri_info.cpp:325 | same | `mri_info --o out.txt v0.mgz --diag-debug --min-res` [DEBUG] MRITAGread(): remaining taglen = -1 (tag = 0) | same |  |
| `--dof` | mri_info.cpp:329 | same | `mri_info --dof v1.nii.gz --o out.txt v2.nii v0.mgh --vox2ras-tkr` | same |  |
| `--cdc` | mri_info.cpp:333 | same | `mri_info --o out.txt v0.img --cdc` | same |  |
| `--rdc` | mri_info.cpp:337 | same | `mri_info --o out.txt v0.nii --rdc` | same |  |
| `--sdc` | mri_info.cpp:341 | same | `mri_info v1.img --o out.txt --sdc v0.img --stats` | same |  |
| `--vox2ras` | mri_info.cpp:345 | same | `mri_info --o out.txt --vox2ras v1.img v2.mgz v0.nii --voxvolsum` | same |  |
| `--ras2vox` | mri_info.cpp:349 | same | `mri_info v1.img v0.nii.gz --o out.txt --ras2vox --conformed` | same |  |
| `--vox2ras-tkr` | mri_info.cpp:353 | same | `mri_info --dof v1.nii.gz --o out.txt v2.nii v0.mgh --vox2ras-tkr` | same |  |
| `--ras2vox-tkr` | mri_info.cpp:357 | same | `mri_info v1.mgz v0.img --zsize --o out.txt --ras2vox-tkr` | same |  |
| `--vox2ras-fsl` | mri_info.cpp:361 | same | `mri_info --vox2ras-fsl v0.nii --o out.txt --dump v1.nii` | same |  |
| `--tkr2scanner` | mri_info.cpp:365 | same | `mri_info --tkr2scanner seg.mgz` | same |  |
| `--ctab` | mri_info.cpp:369 | same | `mri_info --ctab v0.mgh v1.nii --o out.txt` | same |  |
| `--scanner2tkr` | mri_info.cpp:373 | same | `mri_info --o out.txt v0.nii.gz --cdc --scanner2tkr` | same |  |
| `--ras_good` | mri_info.cpp:377 | same | `mri_info v1.mgh --ras_good --o out.txt v0.mgh` | same |  |
| `--cras` | mri_info.cpp:381 | same | `mri_info --o out.txt --cras --dump v1.mgh v0.mgz` | same |  |
| `--center` | mri_info.cpp:387 | same | `mri_info --center v.mgz` | same |  |
| `--p0` | mri_info.cpp:392 | same | `mri_info --p0 --o out.txt v0.mgz` | same |  |
| `--det` | mri_info.cpp:396 | same | `mri_info v2.mgz v1.mgh w0.mgz --o out.txt --det` | same |  |
| `--nframes` | mri_info.cpp:400 | same | `mri_info v0.mgh --otags t.binz --nframes v1.mgz --o out.txt` | same |  |
| `--mid-frame` | mri_info.cpp:404 | same | `mri_info --mid-frame v.mgz` | same |  |
| `--format` | mri_info.cpp:408 | same | `mri_info --o out.txt v0.mgz --fad --format` | same |  |
| `--orientation` | mri_info.cpp:412 | same | `mri_info v0.mgz --o out.txt --orientation m1.m3z` | same |  |
| `--ori` | mri_info.cpp:412 | same | `mri_info v1.mgh --ras2vox-tkr --o out.txt v0.mgz --ori` | same |  |
| `--slicedirection` | mri_info.cpp:417 | same | `mri_info --slicedirection v.mgz` | same |  |
| `--autoalign` | mri_info.cpp:421 | same | `mri_info --o out.txt v1.mgz --autoalign v0.mgz` | same |  |
| `--orig_ras2vox` | mri_info.cpp:425 | same | `mri_info --o out.txt v0.nii.gz --orig_ras2vox v1.mgz` | same |  |
| `--entropy` | mri_info.cpp:429 | same | `mri_info --o out.txt --entropy orig.mgz` | same |  |
| `--voxvolsum` | mri_info.cpp:433 | same | `mri_info --o out.txt --voxvolsum rawavg.mgz` | same |  |
| `--stats` | mri_info.cpp:437 | same | `mri_info v2.nii.gz --stats v1.nii.gz v0.mgz --o out.txt` | same |  |
| `--cmds` | mri_info.cpp:441 | same | `mri_info v0.img --cmds --cmds --o out.txt v1.mgz` | same |  |
| `--o` | mri_info.cpp:445 | same | `mri_info v2.img w1.mgz --o out.txt v0.mgz` | same |  |
| `--otags` | mri_info.cpp:452 | same | `mri_info --otags tags.mgz seg.mgz` | same |  |
| `--diag-debug` | mri_info.cpp:460 | diagnostic |  | - |  |
| `-it` | mri_info.cpp:462 | same | `mri_info v0.mgz -it analyze4d --otags t.mgz` | same |  |
| `--in_type` | mri_info.cpp:462 | same | `mri_info --o out.txt v1.mgz v0.nii --in_type nii v2.mgh` | same |  |
| `--voxel` (int, int, int) | mri_info.cpp:470 | same | `mri_info --o out.txt --voxel 1 2 0 v.mgz` | same |  |
