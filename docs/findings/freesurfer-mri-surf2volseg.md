# FreeSurfer 8.2.0 `mri_surf2volseg`: findings of the replica (track F)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in
`specs/mri_surf2volseg.md`).

The program is `mri_aparc2aseg/mri_surf2volseg.cpp` (1,029 lines, the class `Surf2VolSeg`); the replica is
`crates-freesurfer/larmorx-freesurfer-cortex/src/mri_surf2volseg/` on fs.surf's new `nearest.rs`.

## Where FreeSurfer's time goes

- `MHTfindClosestVertexNoXYZ` runs on tables of 16 mm buckets (`hashres`): 8 or 27 of them hold some 10,000 vertices, all
  tried for each cortex voxel and surface.
- `MRISfindMinDistanceVertexWithDotCheckXYZ` tries every vertex of the surface (120,000 to 190,000) for each voxel whose
  closest vertex has it on its wrong side: 10,000 to 40,000 voxels a call.

The port keeps the vertices by cells of 2 mm (`nearest::VertexGrid`) and gives the same vertex and the same distance, bit for
bit, from the vertices around the voxel. The proof is in the module's head; the test (`larmorx-freesurfer-surf/tests/nearest.rs`)
compares it with both searches on surfaces and points with many equal distances, tables of 1 to 100 mm, ripped vertices and a
vertex that is not a number. What cannot be decided so (two vertices at the same distance, a distance within 0.01 mm of the
table's reach) is asked of the table itself.

## The defects

- **FS-1947**: `involseg->width` before `if (involseg == NULL) exit(1)`.
- **FS-1948**: `MRIwrite`'s answer is not read.
- **FS-1949**: `MRIgetVoxVal(ribbon, c, r, s, 0)` and `MRIsetVoxVal(outvolseg, ...)` on the segmentation's extent; the ripping
  loop runs over the white surface's vertices for both.
- **FS-1950**: `nrelabled` is reduced over the threads and never increased.
- **FS-1951**: with `DoRH` 0 a right cortex voxel gets `AllowLH = AllowRH = 0`, `GetClosestVertexNo` returns NULL and the label 0. With
  `--src` the zeros are written over what the other hemisphere's run left. The two options are not in the help and no script of FreeSurfer
  uses them; corrected (rule A).
- **FS-1952**: `rms = sqrt(dx*dx+dy*dy*dz*dz)`, a `*` for a `+`. Only the sign of the cosine is used, so it matters only where `rms` is 0
  and the cosine is not a number, which passes the check. None of the 90 recorded calls has such a voxel that changes: the default's volumes are
  FreeSurfer's.
- **FS-1953**: `RelabelSegVoxWithSurf` returns the voxel's own label with `*dmin` left at 1e9, and the caller makes any label farther than
  `wmparc_dist_thresh` 0; the hemisphere is 0, so it stays 0.
- **FS-1954**: `dotfunc(x, y, z, rhwhite, -1)`; `hemi`, `surftype`, `dmin` of the loop are not initialised.
- `annotation_to_index` (an annotation file without a colour table) reads its table at the first voxel that needs it: its line on standard
  output falls among the columns' numbers. The port prints it there.
- The columns' numbers come in the threads' order in FreeSurfer; the port prints them in their own.

Validation: `docs/validation/freesurfer-mri-surf2volseg.md`.
