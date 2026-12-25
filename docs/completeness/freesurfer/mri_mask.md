# mri_mask, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| the call without the options below | mri_mask.cpp | same | `mri_mask vodd.mgz modd.mgz o.mgz` | yes: `mri_mask T1.mgz synthstrip.mgz o.mgz` | same |  |

## Options (38 of 38, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `--version` | mri_mask.cpp:96 | same | `mri_mask --version` | yes: `mri_mask --version vodd.mgz modd.mgz o.mgz` | same |  |
| `--all-info` | mri_mask.cpp:96 | same | `mri_mask --all-info` | yes: `mri_mask --all-info vodd.mgz modd.mgz o.mgz` | same |  |
| `-all-info` | mri_mask.cpp:96 | same | `mri_mask -all-info` | yes: `mri_mask -all-info vodd.mgz modd.mgz o.mgz` | same |  |
| `--help` | mri_mask.cpp:442 | same | `mri_mask --help` (prints and stops) | - | same |  |
| `--usage` | mri_mask.cpp:442 | same | `mri_mask --usage` (prints and stops) | - | same |  |
| `-version` | mri_mask.cpp:446 | same | `mri_mask -version` | yes: `mri_mask -version vodd.mgz modd.mgz o.mgz` | same |  |
| `-samseg` | mri_mask.cpp:450 | same | `mri_mask -samseg vf.mgz seg.mgz out.mgz` | yes | same |  |
| `-abs` | mri_mask.cpp:455 | same | `mri_mask -abs vf.mgz mneg.mgz o.mgz` | yes: `mri_mask -abs vf.mgz mneg.mgz o.mgz` | same |  |
| `-invert` | mri_mask.cpp:459 | same | `mri_mask -invert vf.mgz mk.mgz out.mgz` | yes: `mri_mask -oval 1 -invert brain.finalsurfs.mgz vsinus.mgz brain.finalsurfs.mgz` | same |  |
| `-no-invert` | mri_mask.cpp:463 | same | `mri_mask -invert -no-invert vf.mgz mf.mgz o.mgz` | yes: `mri_mask -invert -no-invert vf.mgz mf.mgz o.mgz` | same |  |
| `-lh` | mri_mask.cpp:467 | same | `mri_mask -lh vf.mgz aseg.mgz o.mgz` | yes: `mri_mask -lh vf.mgz aseg.mgz o.mgz` | same |  |
| `-no_cerebellum` | mri_mask.cpp:471 | same | `mri_mask -lh -no_cerebellum vf.mgz seg.mgz out.mgz` | yes | same |  |
| `-rh` | mri_mask.cpp:475 | same | `mri_mask -rh vf.mgz aseg.mgz o.mgz` | yes: `mri_mask -rh vf.mgz aseg.mgz o.mgz` | same |  |
| `-dilate` (int) | mri_mask.cpp:479 | same | `mri_mask -dilate 0 vf.mgz mf.mgz o.mgz` | yes: `mri_mask -xform talairach.m3z -T 5 -dilate 1 natlas.mgz brainmask.mgz o.mgz` | same |  |
| `-erode` (int) | mri_mask.cpp:485 | same | `mri_mask -erode 1 vf.mgz mu.mgz o.mgz` | yes: `mri_mask -erode 1 vf.mgz mu.mgz o.mgz` | same |  |
| `-xform` (word) | mri_mask.cpp:490 | same | `mri_mask -xform identity.nofile vf.mgz mf.mgz o.mgz` | yes: `mri_mask -xform talairach.m3z natlas.mgz brainmask.mgz o.mgz` | same |  |
| `-T` (float) | mri_mask.cpp:496 | same | `mri_mask -T nan vf.mgz mn.mgz out.mgz` | yes: `mri_mask -T 5 brain.mgz brainmask.mgz brain.finalsurfs.mgz` | same |  |
| `-threshold` (float) | mri_mask.cpp:496 | same | `mri_mask -threshold 7.5 vf.mgz mf.mgz o.mgz` | yes: `mri_mask -threshold 7.5 vf.mgz mf.mgz o.mgz` | same |  |
| `-crop-to-fov` (int, int, int) | mri_mask.cpp:505 | same | `mri_mask -crop-to-fov 16 16 16 vf.mgz mf.mgz o.mgz` | yes: `mri_mask -crop-to-fov 16 16 16 vf.mgz mf.mgz o.mgz` | same |  |
| `-crop-to-fov-mm` (int, int, int) | mri_mask.cpp:513 | same | `mri_mask -crop-to-fov-mm 30 30 20 vf.mgz mf.mgz o.mgz` | yes: `mri_mask -T .001 -crop-to-fov-mm 80 80 80 nu.mgz prior.rh.nii.gz rh.crop.nii.gz` | same |  |
| `-BB` (int) | mri_mask.cpp:522 | same | `mri_mask -BB 2 vf.mgz mk.mgz out.mgz` | yes: `mri_mask -bb 3 orig.mgz orig.mgz o.nii.gz` | same |  |
| `-crop` (int) | mri_mask.cpp:522 | same | `mri_mask -crop 0 vf.mgz mu.mgz o.mgz` | yes: `mri_mask -T .001 -crop 0 prior.mgz prior.mgz mincrop.mgz` | same |  |
| `-boundingbox` (int) | mri_mask.cpp:522 | same | `mri_mask -boundingbox 3 vf.mgz mf.mgz o.mgz` | yes: `mri_mask -boundingbox 3 vf.mgz mf.mgz o.mgz` | same |  |
| `-crop-crs` (int, int, int) | mri_mask.cpp:534 | same | `mri_mask -crop-crs 1 2 3 vf.mgz mf.mgz o.mgz` | yes: `mri_mask -crop-crs 1 2 3 vf.mgz mf.mgz o.mgz` | same |  |
| `-BBM` (int, int, int) | mri_mask.cpp:545 | same | `mri_mask -BBM 1 2 3 vf.mgz mf.mgz o.mgz` | yes: `mri_mask -BBM 1 2 3 vf.mgz mf.mgz o.mgz` | same |  |
| `-boundingboxm` (int, int, int) | mri_mask.cpp:545 | same | `mri_mask -boundingboxm 0 0 0 vf.mgz mu.mgz o.mgz` | yes: `mri_mask -boundingboxm 0 0 0 vf.mgz mu.mgz o.mgz` | same |  |
| `-BBMM` (int, int, int, int, int, int) | mri_mask.cpp:557 | same | `mri_mask -BBMM 2 2 2 0 2 2 vf.mgz mf.mgz o.mgz` | yes: `mri_mask -BBMM 2 2 2 0 2 2 vf.mgz mf.mgz o.mgz` | same |  |
| `-boundingboxmm` (int, int, int, int, int, int) | mri_mask.cpp:557 | same | `mri_mask -boundingboxmm 2 0 2 0 2 0 vf.mgz mu.mgz o.mgz` | yes: `mri_mask -boundingboxmm 2 0 2 0 2 0 vf.mgz mu.mgz o.mgz` | same |  |
| `-BBEQ` (int) | mri_mask.cpp:570 | same | `mri_mask -BBEQ 1 vf.mgz mk.mgz out.mgz` | yes: `mri_mask -BBEQ 1 vf.mgz bq_fits.mgz o.mgz` | same |  |
| `-no-allow-diff-geom` | mri_mask.cpp:577 | same | `mri_mask -no-allow-diff-geom vf.mgz mshift.mgz o.mgz` | yes: `mri_mask -no-allow-diff-geom vf.mgz mshift.mgz o.mgz` | same |  |
| `-transfer` (float) | mri_mask.cpp:582 | same | `mri_mask -transfer 2 vf.mgz m012.mgz o.mgz` | yes: `mri_mask -transfer 2 vf.mgz m012.mgz o.mgz` | same |  |
| `-oval` (float) | mri_mask.cpp:594 | same | `mri_mask -oval 300 vu.mgz mu.mgz o.mgz` | yes: `mri_mask -oval 1 -invert brain.finalsurfs.mgz vsinus.mgz brain.finalsurfs.mgz` | same |  |
| `-lta_src` (word) | mri_mask.cpp:600 | same | `mri_mask -xform nogeo.lta -lta_src mf.mgz -lta_dst vf.mgz vf.mgz mf.mgz o.mgz` | yes: `mri_mask -xform tal.xfm -lta_src mf.mgz -lta_dst vf.mgz vf.mgz mf.mgz o.mgz` | same |  |
| `-src` (word) | mri_mask.cpp:600 | same | `mri_mask -xform nogeo.lta -src mf.mgz -dst vf.mgz vf.mgz mf.mgz o.mgz` | refused: exit 252: error: ERROR: transform geometry does not match | same |  |
| `-lta_dst` (word) | mri_mask.cpp:614 | same | `mri_mask -xform nogeo.lta -lta_src mf.mgz -lta_dst vf.mgz vf.mgz mf.mgz o.mgz` | yes: `mri_mask -xform tal.xfm -lta_src mf.mgz -lta_dst vf.mgz vf.mgz mf.mgz o.mgz` | same |  |
| `-dst` (word) | mri_mask.cpp:614 | same | `mri_mask -xform nogeo.lta -src mf.mgz -dst vf.mgz vf.mgz mf.mgz o.mgz` | refused: exit 252: error: ERROR: transform geometry does not match | same |  |
| `-keep_mask_deletion_edits` | mri_mask.cpp:628 | same | `mri_mask -keep_mask_deletion_edits vf.mgz m012.mgz o.mgz` | yes: `mri_mask -keep_mask_deletion_edits vf.mgz m012.mgz o.mgz` | same |  |
| `-DEBUG_VOXEL` (int, int, int) | mri_mask.cpp:633 | diagnostic |  | - | - |  |
| `-bgnoise` (float, int) | mri_mask.cpp:641 | same | `mri_mask -bgnoise 0 1 vf.mgz mf.mgz o.mgz` | yes: `mri_mask -bgnoise 0 1 vf.mgz mf.mgz o.mgz` | same |  |

## Values (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `-xform identity.nofile` | mri_mask.cpp:161 | same | `mri_mask -xform identity.nofile vf.mgz mf.mgz o.mgz` | yes: `mri_mask -xform identity.nofile vf.mgz mf.mgz o.mgz` | same |  |
