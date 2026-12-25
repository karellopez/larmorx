# mri_fuse_segmentations, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_fuse_segmentations.cpp | same | `mri_fuse_segmentations -a fa1.mgz fa2.mgz -c fc1.mgz fc2.mgz -n fn1.mgz fn2.mgz fin.mgz outdir/o.mgh` |

## Options (12 of 12)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--aseg` | mri_fuse_segmentations.cpp:160 | same | `mri_fuse_segmentations --aseg fa1.mgz fa2.mgz -c fc1.mgz fc2.mgz -n fn1.mgz fn2.mgz fin.mgz outdir/o.mgh` |
| `-a` | mri_fuse_segmentations.cpp:160 | same | `mri_fuse_segmentations -a fa1.mgz fa2.mgz -c fc1.mgz fc2.mgz -n fn1.mgz fn2.mgz fin.mgz outdir/o.mgh` |
| `--nocc` | mri_fuse_segmentations.cpp:163 | same | `mri_fuse_segmentations -a fa1.mgz fa2.mgz --nocc fc1.mgz fc2.mgz -n fn1.mgz fn2.mgz fin.mgz outdir/o.mgh` |
| `-c` | mri_fuse_segmentations.cpp:163 | same | `mri_fuse_segmentations -a fa1.mgz fa2.mgz -c fc1.mgz fc2.mgz -n fn1.mgz fn2.mgz fin.mgz outdir/o.mgh` |
| `--norm` | mri_fuse_segmentations.cpp:166 | same | `mri_fuse_segmentations -a fa1.mgz fa2.mgz -c fc1.mgz fc2.mgz --norm fn1.mgz fn2.mgz fin.mgz outdir/o.mgh` |
| `-n` | mri_fuse_segmentations.cpp:166 | same | `mri_fuse_segmentations -a fa1.mgz fa2.mgz -c fc1.mgz fc2.mgz -n fn1.mgz fn2.mgz fin.mgz outdir/o.mgh` |
| `--trx` | mri_fuse_segmentations.cpp:169 | same | `mri_fuse_segmentations -a ta1.mgz -c tc1.mgz -n tn1.mgz --trx to.m3z fin.mgz o.mgz` |
| `-t` | mri_fuse_segmentations.cpp:169 | same | `mri_fuse_segmentations -a fa1.mgz ta2.mgz ta3.mgz -c fc1.mgz tc2.mgz tc3.mgz -n fn1.mgz tn2.mgz tn3.mgz -t identity.nofile tov.lta to.lta fin.mgz o.mg...` |
| `--sigma` | mri_fuse_segmentations.cpp:172 | same | `mri_fuse_segmentations -a fa1.mgz fa2.mgz -c fc1.mgz fc2.mgz -n fn1.mgz fn2.mgz --sigma 0 fin.mgz o.mgz` |
| `-s` | mri_fuse_segmentations.cpp:172 | same | `mri_fuse_segmentations -a fa1.mgz fa2.mgz -c fc1.mgz fc2.mgz -n fn1.mgz fn2.mgz -s 30 fin.mgz o.mgz` |
| `--debug` | mri_fuse_segmentations.cpp:180 | same | `mri_fuse_segmentations -a fa1.mgz fa2.mgz -c fc1.mgz fc2.mgz -n fn1.mgz fn2.mgz --debug 1 2 3 fin.mgz o.mgz` |
| `-d` | mri_fuse_segmentations.cpp:180 | same | `mri_fuse_segmentations -a fa1.mgz fa2.mgz -c fc1.mgz fc2.mgz -n fn1.mgz fn2.mgz -d 1 2 3 fin.mgz o.mgz` |
