# FreeSurfer 8.2.0 `mri_relabel_hypointensities`: findings of the replica (track F)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in
`specs/mri_relabel_hypointensities.md`).

The program is `mri_relabel_hypointensities/mri_relabel_hypointensities.cpp` (293 lines); the replica is
`crates-freesurfer/larmorx-freesurfer-cortex/src/mri_relabel_hypointensities/`.

- **FS-1647**: `if (v == NULL) { dot = -1; dist = MRIgetVoxVal(mri_dist, ...); if (dist > 0) dot = 1; }` and then `if (dot < 0 && dist > 1)`: `dot < 0` needs `dist <= 0`. The
  distance volume (`MRIScomputeDistanceToSurface`: the surface's interior filled and its distance transform) is computed for each hemisphere before anything else and never decides a voxel. The port
  computes it only by default and only when a cortex voxel has no vertex near. On the recorded heads the correction changes the output on two: ds005003
  sub-RS001 (a glioma), 450 voxels on the classic runs and 225 on the v8 run, and ds002422 sub-02, 5 voxels on the classic runs. (An earlier version of
  this file gave 240 and 1: the voxels the test itself changes. The program's last step makes a hypointensity beside a cortex voxel cortex again, so in FreeSurfer's
  output the voxels around them are cortex too.)
  **The corrected labels are the right ones** (`validation/probes/fs-cortex/deep_cortex.py`): the ribbon calls every one of these voxels white matter, 6.1 to 10.7 mm
  from the closest vertex of the white surface, so they cannot be cortex; their median intensity in `norm.mgz` is 80 (glioma, classic), 82 (v8) and 67 (ds002422), where the
  white matter has 99 to 100 and the heads' hypointensities 82, 76 and 75. FreeSurfer's next step (`mri_surf2volseg` with the ribbon) makes them plain white matter in
  `aseg.mgz`; with the correction they stay white matter hypointensities. Rule A: the input makes sense, the program's own comment says what it means to do, and the result is wrong.
- **FS-1643**: `if (argc < 3) usage_exit()` and then `out_aseg_name = argv[3]`: `MRIwrite(mri, NULL)`.
- **FS-1644**, **FS-1646**: `MRIwrite`'s answer is not read; `sprintf` into `fname[STRLEN]` (checked).
- `sqrt(dx*dx+dy*dy+dz*dz)` of `float`s is the C++ `float` overload.
- The loops run in x, y, z order, but a voxel's test reads only its own label and the surface: the port searches the cortex voxels on its threads, with the vertices'
  positions read once (`mhtfind`'s `VertexPositions`).

Validation: `docs/validation/freesurfer-mri-relabel-hypointensities.md`.
