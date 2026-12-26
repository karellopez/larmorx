# `mri_label2label --label-cortex`, checked by a model of its text

**Closed to the clean room of `mri_label2label`** (written by the specification's author, who has read FreeSurfer's source; `docs/porting-guide.md` §1).

`check.py` holds the cortex label once more, written from `specs/mri_label2label.md` §6.2 and §7.1 alone, and compares it with FreeSurfer
8.2.0's official program on made heads: balls and eggs with bumps (2,562 or 642 vertices), cortex and white matter by the distance from the surface,
blobs of the other labels (ventricles, thalamus, putamen, lesions, hippocampus, ...) near it, a ventricle beside a thalamus over a patch of the surface.
The surface has no geometry of its own, the segmentation's, the segmentation's moved by a few millimetres, or another one; the segmentation
has cubic or oblong voxels and one of three sets of axes.

    scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-label-cortex-spec-check/check.py --heads 150

Compared: the lines on standard output (the segments, those erased with their first vertex) and the label's vertices.

**Results (relay 55, 2026-12-25)**: 150 heads, 0 differ.

What it settled: the windows that look for a thalamus with its ventricle and for cortex are laid around the vertex's own voxel, found through the
**surface's** volume geometry, while the samples along the normal go through the segmentation's. On a made surface whose geometry has the centre (1, 2, 3) and a
segmentation without one the windows lie 3 mm above the vertex. In recon-all's calls the two geometries are one.
