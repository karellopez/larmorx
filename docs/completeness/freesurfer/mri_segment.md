# mri_segment, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| the call without the options below | mri_segment.cpp | same | `mri_segment in_nc.mgz out.mgz` | yes: `mri_segment -wsizemm 13 -mprage -thicken 0 antsdn.brain.mgz wm.seg.mgz` | same |  |

## Options (49 of 49, 5 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `-version` | mri_segment.cpp:119 | same | `mri_segment -version in.mgz out.mgz` | yes | same |  |
| `--all-info` | mri_segment.cpp:119 | same | `mri_segment --all-info` | yes | same |  |
| `-all-info` | mri_segment.cpp:119 | same | `mri_segment -all-info` | yes | same |  |
| `--version` | mri_segment.cpp:463 | same | `mri_segment --Version in.mgz out.mgz` | yes | same |  |
| `--help` | mri_segment.cpp:468 | same | `mri_segment --help` | yes | same |  |
| `--usage` | mri_segment.cpp:468 | same | `mri_segment --usage` | yes | same |  |
| `-MGH_MPRAGE` | mri_segment.cpp:472 | same | `mri_segment -mgh_mprage in.mgz out.mgz` | yes | same |  |
| `-MPRAGE` | mri_segment.cpp:472 | same | `mri_segment -wsizemm 13 -mprage in.mgz out.mgz` | yes: `mri_segment -wsizemm 13 -mprage -thicken 0 antsdn.brain.mgz wm.seg.mgz` | same |  |
| `-WASHU_MPRAGE` | mri_segment.cpp:479 | same | `mri_segment -washu_mprage in.mgz out.mgz` | yes | same |  |
| `-no1d_remove` | mri_segment.cpp:486 | same | `mri_segment -no1d_remove in.mgz out.mgz` | yes | same |  |
| `-slope` (float) | mri_segment.cpp:491 | same | `mri_segment -slope 2 -pslope 1.5 -nslope 0.5 in.mgz out.mgz` | yes | same |  |
| `-pslope` (float) | mri_segment.cpp:497 | same | `mri_segment -slope 2 -pslope 1.5 -nslope 0.5 in.mgz out.mgz` | yes | same |  |
| `-debug_voxel` (int, int, int) | mri_segment.cpp:503 | diagnostic |  | - | - |  |
| `-auto` | mri_segment.cpp:511 | same | `mri_segment -auto in.mgz out.mgz` | yes | same |  |
| `-noauto` | mri_segment.cpp:517 | same | `mri_segment -noauto zero.mgz out.mgz` | yes: `mri_segment -wsizemm 13 -mprage -noauto antsdn.brain.mgz wm.seg.mgz` | same |  |
| `-log` | mri_segment.cpp:523 | same | `mri_segment -log -dat x.dat in.mgz out.mgz` | yes | same |  |
| `-keep` | mri_segment.cpp:528 | same | `mri_segment -keep in.mgz keep.mgz` | yes: `mri_segment -wsizemm 13 -mprage -keep antsdn.brain.mgz wm.seg.mgz` | same |  |
| `-nslope` (float) | mri_segment.cpp:533 | same | `mri_segment -slope 2 -pslope 1.5 -nslope 0.5 in.mgz out.mgz` | yes | same |  |
| `-ghi` (float) | mri_segment.cpp:539 | same | `mri_segment -ghi 95 -mprage in.mgz out.mgz` | yes | same |  |
| `-gray_hi` (float) | mri_segment.cpp:539 | same | `mri_segment -gray_hi 92 in.mgz out.mgz` | yes | same |  |
| `-glo` (float) | mri_segment.cpp:546 | same | `mri_segment -glo 40 in.mgz out.mgz` | yes | same |  |
| `-gray_low` (float) | mri_segment.cpp:546 | same | `mri_segment -gray_low -5 in.mgz out.mgz` | yes | same |  |
| `-wlo` (float) | mri_segment.cpp:553 | same | `mri_segment -wlo 85 in.mgz out.mgz` | yes | same |  |
| `-wm_low` (float) | mri_segment.cpp:553 | same | `mri_segment -wm_low nan in.mgz out.mgz` | yes: `mri_segment -wm_low 85 in.mgz out.mgz` | same |  |
| `-wm_low_factor` (float) | mri_segment.cpp:560 | same | `mri_segment -wm_low_factor 0.5 in.mgz out.mgz` | yes | same |  |
| `-whi` (float) | mri_segment.cpp:566 | same | `mri_segment -whi 120 in.mgz out.mgz` | yes | same |  |
| `-wm_hi` (float) | mri_segment.cpp:566 | same | `mri_segment -wm_hi 130 -wlo 70 in.mgz out.mgz` | yes | same |  |
| `-nseg` (int) | mri_segment.cpp:573 | same | `mri_segment -nseg 0 in.mgz out.mgz` | yes | same |  |
| `-thicken` (int) | mri_segment.cpp:580 | same | `mri_segment -thicken 2 in.mgz out.mgz` | yes: `mri_segment -wsizemm 13 -mprage -thicken 0 antsdn.brain.mgz wm.seg.mgz` | same |  |
| `-thickenonly` | mri_segment.cpp:586 | same | `mri_segment -thickenonly in.mgz out.mgz` | yes | same |  |
| `-fillbg` | mri_segment.cpp:591 | same | `mri_segment -fillbg in.mgz out.mgz` | yes: `mri_segment -wsizemm 13 -mprage -fillbg -fillv antsdn.brain.mgz wm.seg.mgz` | same |  |
| `-fill_bg` | mri_segment.cpp:591 | same | `mri_segment -fill_bg -fill_bg -fill_ventricles -fill_ventricles in.mgz out.mgz` | yes | same |  |
| `-fillv` | mri_segment.cpp:596 | same | `mri_segment -fill_bg -fill_bg -fillv -fillv in.mgz out.mgz` | yes: `mri_segment -wsizemm 13 -mprage -fillbg -fillv antsdn.brain.mgz wm.seg.mgz` | same |  |
| `-fill_ventricles` | mri_segment.cpp:596 | same | `mri_segment -fill_bg -fill_bg -fill_ventricles -fill_ventricles in.mgz out.mgz` | yes | same |  |
| `-dat` (word) | mri_segment.cpp:602 | same | `mri_segment -dat nodir/x.dat in.mgz out.mgz` | yes | same |  |
| `-seg` (float, float, int, int, word) | mri_segment.cpp:606 | same | `mri_segment -seg aseg.presurf.mgz 3 3 2 2 in.mgz out.mgz` | yes: `mri_segment -seg aseg.presurf.mgz 3 3 2 2 antsdn.brain.mgz wm.seg.mgz` | same |  |
| `-polvwsize` (int) | mri_segment.cpp:617 | same | `mri_segment -polvwsize 1 in.mgz out.mgz` | yes | same |  |
| `-min-wm-mask` (word) | mri_segment.cpp:621 | same | `mri_segment -min-wm-mask mask.mgz in.mgz out.mgz` | yes | same |  |
| `-polvlen` (float) | mri_segment.cpp:636 | same | `mri_segment -polvlen 0 in.mgz out.mgz` | yes | same |  |
| `-wsizemm` (float) | mri_segment.cpp:640 | same | `mri_segment -wsizemm 5 in.mgz out.mgz` | yes: `mri_segment -wsizemm 13 -mprage -thicken 0 antsdn.brain.mgz wm.seg.mgz` | same |  |
| `-diagno` (int) | mri_segment.cpp:644 | diagnostic |  | - | - |  |
| `-diag_no` (int) | mri_segment.cpp:644 | diagnostic |  | - | - |  |
| `-diag-write` | mri_segment.cpp:648 | diagnostic |  | - | - |  |
| `-diag-verbose` | mri_segment.cpp:651 | diagnostic |  | - | - |  |
| `-b` (float) | mri_segment.cpp:656 | same | `mri_segment -b 0 in.mgz out.mgz` | yes | same |  |
| `-n` (int) | mri_segment.cpp:660 | same | `mri_segment -n 0 in.mgz out.mgz` | yes | same |  |
| `-t` (int) | mri_segment.cpp:665 | same | `mri_segment -t 0 in.mgz out.mgz` | yes | same |  |
| `-v` | mri_segment.cpp:671 | same | `mri_segment -v in.mgz out.mgz` | yes | same |  |
| `-p` (float) | mri_segment.cpp:674 | same | `mri_segment -p 0.5 in.mgz out.mgz` | yes | same |  |
| `-x` (int) | mri_segment.cpp:679 | same | `mri_segment -x 3 in.mgz out.mgz` | yes | same |  |
| `-w` (int) | mri_segment.cpp:685 | same | `mri_segment -w 5 in.mgz out.mgz` | yes | same |  |
| `-?` | mri_segment.cpp:690 | same | `mri_segment '-?'` | yes | same |  |
| `-h` | mri_segment.cpp:690 | same | `mri_segment -h` | yes | same |  |
| `-u` | mri_segment.cpp:690 | same | `mri_segment -u` | yes | same |  |
