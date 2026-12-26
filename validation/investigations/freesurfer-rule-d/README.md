# freesurfer-rule-d: corrections that waited for a measurement

Closed to FreeSurfer clean-room implementers (the scripts edit and run the replica).

A correction whose help is unknown is measured first (rule D), then made the default or left out. `patch.py` puts three of
them behind an environment variable in a copy of the repository (commit f3401a8a0; FS-1297 is the default since); `measure.py` runs
the programs with and without on the six recorded heads (classic stream; `results.json`):

| Head | voxels that change | nearer the final surfaces | agreement with them | agreement with the atlas's labels | holes, both hemispheres (FS-1297) |
|---|---|---|---|---|---|
| ds000005-sub-01 | 22,878 of 530,751 | 4,424 of 17,296 | 92.91 % to 92.01 % | 93.64 % to 94.32 % | 27 to 26 (102 voxels) |
| ds000228-sub-pixar008 | 22,405 of 382,759 | 6,564 of 17,422 | 92.36 % to 91.89 % | 90.96 % to 90.72 % | 41 to 41 (169 voxels) |
| ds002422-sub-02 | 63,520 of 631,991 | 20,964 of 47,266 | 78.42 % to 77.95 % | 81.02 % to 83.13 % | 63 to 61 (219 voxels) |
| ds004173-sub-603309 | 37,906 of 518,992 | 11,084 of 28,709 | 90.15 % to 89.45 % | 88.54 % to 89.00 % | no fill (no pons found, FreeSurfer neither) |
| ds005003-sub-RS001 | 35,021 of 772,772 | 8,996 of 25,198 | 92.90 % to 92.36 % | 90.73 % to 90.97 % | 74 to 74 (188 voxels) |
| ds005454-sub-16 | 33,380 of 447,701 | 6,109 of 16,017 | 92.47 % to 91.90 % | 94.82 % to 95.03 % | 32 to 32 (90 voxels) |

- **FS-558** (`mri_segment`: the gray matter's likelihood with its own variance): FreeSurfer's way **kept**. On all six heads the segmentation
  moves away from the surfaces the stream ends with; it comes nearer the atlas's labels on five. No clear gain, a change of 4 to 10 % of the white matter.
  (The surfaces themselves began from FreeSurfer's own segmentation, which favours it.)
- **FS-1297** (`mri_fill` without a segmentation: the test for diagonal voxels along z): **corrected by default**. 237 holes become 234 in the surfaces made of
  the fill, on no hemisphere more. recon-all always gives a segmentation: its fill is not touched.
- **FS-368** (the current positions left at another set's after its normals): FreeSurfer's way **kept**. The only ported caller is `mris_expand -thickness`: with the
  correction 0 of 123,004 vertices of sMRIPrep's midthickness move (ds000005, left).

## Those no head can decide

- **FS-572, FS-574** (`mri_segment` with a segmentation): recon-all's call gives none (the twelve recorded logs): kept.
- **FS-990** (`mrisRemoveLink`): only a tearing surface reaches it; no recorded call tears one: kept.
- **FS-1058, FS-1059** (outline files, `.otl`): no real file to be had: kept.
- **FS-394** (statistics overlays in GIFTI): no recorded call reads one, and what is wrong is plain: rule A (2026-12-24). Corrected 2026-12-25: a run of arrays of one
  kind is one overlay with a frame for each array, as FreeSurfer's own writer writes them (`validation/probes/fs-cortex/statistics_overlays.py`; FS-2145).
- **FS-627** (`mris_fix_topology`'s normal-dot histogram): needs the correction of every defect again on twelve hemispheres and a measure of the
  corrected patches: not done yet.

    boxed.sh 12 python -P validation/investigations/freesurfer-rule-d/measure.py --bin <patched larmorx-freesurfer> \
        --work <folder> --json results.json --jobs 2
