# mri_edit_wm_with_aseg, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| the call without the options below | mri_edit_wm_with_aseg.cpp | same | `mri_edit_wm_with_aseg wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |

## Options (24 of 24)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| `-dilate` | mri_edit_wm_with_aseg.cpp:268 | same | `mri_edit_wm_with_aseg -dilate wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `--help` | mri_edit_wm_with_aseg.cpp:269 | same | `mri_edit_wm_with_aseg --help` | same |  |
| `--usage` | mri_edit_wm_with_aseg.cpp:269 | same | `mri_edit_wm_with_aseg --usage` | same |  |
| `-fillven` (int) | mri_edit_wm_with_aseg.cpp:273 | same | `mri_edit_wm_with_aseg -fillven 2 wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-keep` | mri_edit_wm_with_aseg.cpp:279 | same | `mri_edit_wm_with_aseg -keep wm.seg.mgz brain.mgz aseg.presurf.mgz keep.mgz` | same |  |
| `-fcd` | mri_edit_wm_with_aseg.cpp:284 | same | `mri_edit_wm_with_aseg -fcd wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-lh` | mri_edit_wm_with_aseg.cpp:289 | same | `mri_edit_wm_with_aseg -lh wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-rh` | mri_edit_wm_with_aseg.cpp:294 | same | `mri_edit_wm_with_aseg -rh wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-keep-in` | mri_edit_wm_with_aseg.cpp:299 | same | `mri_edit_wm_with_aseg -keep-in wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-fix-scm-ha` (int) | mri_edit_wm_with_aseg.cpp:305 | same | `mri_edit_wm_with_aseg -fix-scm-ha 0 wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-fix-scm-ha-only` | mri_edit_wm_with_aseg.cpp:312 | same | `mri_edit_wm_with_aseg -fix-scm-ha-only aseg.presurf.mgz wm.seg.mgz 1 o.mgz` | same |  |
| `-fix-ento-wm` | mri_edit_wm_with_aseg.cpp:327 | same | `mri_edit_wm_with_aseg -fix-ento-wm entowm.mgz 3 255 255 wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-sa-fix-ento-wm` | mri_edit_wm_with_aseg.cpp:327 | same | `mri_edit_wm_with_aseg -sa-fix-ento-wm entowm.mgz 2 255 255 brain.finalsurfs.mgz o.mgz` | same |  |
| `-wmsa` (word) | mri_edit_wm_with_aseg.cpp:354 | same | `mri_edit_wm_with_aseg -wmsa wmsa.mgz wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-label-acj` | mri_edit_wm_with_aseg.cpp:358 | same | `mri_edit_wm_with_aseg -label-acj aseg.presurf.mgz acj.mgz` | near | the same files, other messages |
| `-fix-acj` | mri_edit_wm_with_aseg.cpp:367 | same | `mri_edit_wm_with_aseg -fix-acj aseg.presurf.mgz x 1e3 wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | near | the same files, other messages |
| `-sa-fix-acj` | mri_edit_wm_with_aseg.cpp:367 | same | `mri_edit_wm_with_aseg -sa-fix-acj aseg.presurf.mgz 255 255 brain.finalsurfs.mgz o.mgz` | near | the same files, other messages |
| `-fill-seg-wm` | mri_edit_wm_with_aseg.cpp:394 | same | `mri_edit_wm_with_aseg -fill-seg-wm wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-no-fill-seg-wm` | mri_edit_wm_with_aseg.cpp:395 | same | `mri_edit_wm_with_aseg -fill-seg-wm -no-fill-seg-wm wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-keep-hailvcp` | mri_edit_wm_with_aseg.cpp:396 | same | `mri_edit_wm_with_aseg -keep-hailvcp wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-debug_voxel` (int, int, int) | mri_edit_wm_with_aseg.cpp:401 | same | `mri_edit_wm_with_aseg -debug_voxel 9 20 12 wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-?` | mri_edit_wm_with_aseg.cpp:411 | same | `mri_edit_wm_with_aseg '-?'` | same |  |
| `-h` | mri_edit_wm_with_aseg.cpp:411 | same | `mri_edit_wm_with_aseg -h` | same |  |
| `-u` | mri_edit_wm_with_aseg.cpp:411 | same | `mri_edit_wm_with_aseg -u` | same |  |
