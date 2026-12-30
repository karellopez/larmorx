# freesurfer-watershed-conformed: `mri_watershed` on a scanner's own grid

`mri_watershed` conforms an input that is not FreeSurfer's 256 x 256 x 256 volume of 1 mm. FreeSurfer then keeps two things wrong: the conformed
volume's map to the scanner's space (FS-1851, its surfaces lie beside the head by the volume's centre) and, with `-brain_atlas`, the order of two
matrices (FS-1853, the atlas lies elsewhere than its transform says). No recorded call meets them (recon-all's input is conformed), so the
heads' own T1.mgz are put on the scanner's grid here.

```bash
source scripts/orchestration/env.sh
PYTHONPATH=python:validation/src scripts/orchestration/boxed.sh 8 python -P \
    validation/investigations/freesurfer-watershed-conformed/compare.py <out> <larmorx-freesurfer> <larmorx>
```

2026-12-30, three heads, two calls each (`-brain_atlas`; `-surf` and `-brainsurf`): the replica with `reproduce` gives FreeSurfer's volumes and surfaces,
and its default gives the clean room's, which was written without the source, in every voxel and vertex.
