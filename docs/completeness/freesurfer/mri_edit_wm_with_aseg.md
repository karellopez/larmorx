# mri_edit_wm_with_aseg, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| the call without the options below | mri_edit_wm_with_aseg.cpp | same | `mri_edit_wm_with_aseg wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | yes: `mri_edit_wm_with_aseg -sa-fix-ento-wm entowm.mgz 2 255 255 brain.finalsurfs.mgz brain.finalsurfs.mgz` | same |  |

## Options (27 of 27, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `--version` | mri_edit_wm_with_aseg.cpp:111 | same | `mri_edit_wm_with_aseg --version` | yes | same |  |
| `-version` | mri_edit_wm_with_aseg.cpp:111 | same | `mri_edit_wm_with_aseg -version` | yes | same |  |
| `--all-info` | mri_edit_wm_with_aseg.cpp:111 | same | `mri_edit_wm_with_aseg --all-info` | yes | same |  |
| `-all-info` | mri_edit_wm_with_aseg.cpp:111 | same | `mri_edit_wm_with_aseg -all-info` | yes | same |  |
| `-dilate` | mri_edit_wm_with_aseg.cpp:268 | same | `mri_edit_wm_with_aseg -dilate wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | yes | same |  |
| `--help` | mri_edit_wm_with_aseg.cpp:269 | same | `mri_edit_wm_with_aseg --help` | yes | same |  |
| `--usage` | mri_edit_wm_with_aseg.cpp:269 | same | `mri_edit_wm_with_aseg --usage` | yes | same |  |
| `-fillven` (int) | mri_edit_wm_with_aseg.cpp:273 | same | `mri_edit_wm_with_aseg -fillven 2 wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | yes: `mri_edit_wm_with_aseg -keep-in -fill-seg-wm -fillven 0 wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-keep` | mri_edit_wm_with_aseg.cpp:279 | same | `mri_edit_wm_with_aseg -keep wm.seg.mgz brain.mgz aseg.presurf.mgz keep.mgz` | yes | same |  |
| `-fcd` | mri_edit_wm_with_aseg.cpp:284 | same | `mri_edit_wm_with_aseg -fcd wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | yes: `mri_edit_wm_with_aseg -keep-in -fcd -lh wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-lh` | mri_edit_wm_with_aseg.cpp:289 | same | `mri_edit_wm_with_aseg -lh wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | yes: `mri_edit_wm_with_aseg -keep-in -fcd -lh wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-rh` | mri_edit_wm_with_aseg.cpp:294 | same | `mri_edit_wm_with_aseg -rh wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | yes | same |  |
| `-keep-in` | mri_edit_wm_with_aseg.cpp:299 | same | `mri_edit_wm_with_aseg -keep-in wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | yes: `mri_edit_wm_with_aseg -keep-in wm.seg.mgz brain.mgz aseg.presurf.mgz wm.asegedit.mgz` | same |  |
| `-fix-scm-ha` (int) | mri_edit_wm_with_aseg.cpp:305 | same | `mri_edit_wm_with_aseg -fix-scm-ha 0 wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | yes: `mri_edit_wm_with_aseg -keep-in -fix-ento-wm entowm.mgz 3 255 255 -fix-acj aseg.presurf.mgz 255 255 -fill-seg-wm -fix-scm-ha 1 wm.seg.mgz brain.mgz ase...` | same |  |
| `-fix-scm-ha-only` | mri_edit_wm_with_aseg.cpp:312 | same | `mri_edit_wm_with_aseg -fix-scm-ha-only aseg.presurf.mgz wm.seg.mgz 1 o.mgz` | yes | same |  |
| `-fix-ento-wm` | mri_edit_wm_with_aseg.cpp:327 | same | `mri_edit_wm_with_aseg -fix-ento-wm entowm.mgz 3 255 255 wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | yes: `mri_edit_wm_with_aseg -keep-in -fix-ento-wm entowm.mgz 3 255 255 -fix-acj aseg.presurf.mgz 255 255 -fill-seg-wm -fix-scm-ha 1 wm.seg.mgz brain.mgz ase...` | same |  |
| `-sa-fix-ento-wm` | mri_edit_wm_with_aseg.cpp:327 | same | `mri_edit_wm_with_aseg -sa-fix-ento-wm entowm.mgz 2 255 255 brain.finalsurfs.mgz o.mgz` | yes: `mri_edit_wm_with_aseg -sa-fix-ento-wm entowm.mgz 2 255 255 brain.finalsurfs.mgz brain.finalsurfs.mgz` | same |  |
| `-wmsa` (word) | mri_edit_wm_with_aseg.cpp:354 | same | `mri_edit_wm_with_aseg -wmsa wmsa.mgz wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | yes | same |  |
| `-label-acj` | mri_edit_wm_with_aseg.cpp:358 | same | `mri_edit_wm_with_aseg -label-acj aseg.presurf.mgz acj.mgz` | yes | near | the same files, other messages |
| `-fix-acj` | mri_edit_wm_with_aseg.cpp:367 | same | `mri_edit_wm_with_aseg -fix-acj aseg.presurf.mgz x 1e3 wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | yes: `mri_edit_wm_with_aseg -keep-in -fix-ento-wm entowm.mgz 3 255 255 -fix-acj aseg.presurf.mgz 255 255 -fill-seg-wm -fix-scm-ha 1 wm.seg.mgz brain.mgz ase...` | near | the same files, other messages |
| `-sa-fix-acj` | mri_edit_wm_with_aseg.cpp:367 | same | `mri_edit_wm_with_aseg -sa-fix-acj aseg.presurf.mgz 255 255 brain.finalsurfs.mgz o.mgz` | yes | near | the same files, other messages |
| `-fill-seg-wm` | mri_edit_wm_with_aseg.cpp:394 | same | `mri_edit_wm_with_aseg -fill-seg-wm wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | yes: `mri_edit_wm_with_aseg -keep-in -fill-seg-wm -fillven 0 wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | same |  |
| `-no-fill-seg-wm` | mri_edit_wm_with_aseg.cpp:395 | same | `mri_edit_wm_with_aseg -fill-seg-wm -no-fill-seg-wm wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | yes | same |  |
| `-keep-hailvcp` | mri_edit_wm_with_aseg.cpp:396 | same | `mri_edit_wm_with_aseg -keep-hailvcp wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | yes | same |  |
| `-debug_voxel` (int, int, int) | mri_edit_wm_with_aseg.cpp:401 | diagnostic |  | - | - |  |
| `-?` | mri_edit_wm_with_aseg.cpp:411 | same | `mri_edit_wm_with_aseg '-?'` | yes | same |  |
| `-h` | mri_edit_wm_with_aseg.cpp:411 | same | `mri_edit_wm_with_aseg -h` | yes | same |  |
| `-u` | mri_edit_wm_with_aseg.cpp:411 | same | `mri_edit_wm_with_aseg -u` | yes | same |  |
