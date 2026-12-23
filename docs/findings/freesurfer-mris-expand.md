# Findings: FreeSurfer 8.2.0's `mris_expand` (replica, track G)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source: `mris_expand/mris_expand.cpp`,
`utils/mrisurf_timeStep.cpp`, `mrisurf_integrate.cpp`, `mrisurf_sseTerms.cpp`, `mrisurf_compute_dxyz.cpp`,
`mrisurf_metricProperties_slow.h`). The behaviour is in `specs/mris_expand.md`; the defects' texts in
`larmorx_core::defects` (FS-2057 to FS-2068).

## 1. Where the time goes

sMRIPrep's call on a head (`ds000005-sub-01-classic`, left, 123,004 vertices), FreeSurfer on one thread of a busy machine: 1,019 s. Some
ten minutes pass before the first of the 240 steps: `MRISminimizeThicknessFunctional` evaluates its functional 14 times, and
each evaluation asks `MHTfindClosestFaceGeneric` twice a vertex for the face a point of the sphere falls in, testing the
projection into every face of 8 to 729 voxels, and samples 49 lines a vertex anew. The port:

- `spherefaces.rs`: the faces of a voxel side by side with their centroids, each face's part of `face_barycentric_coords`
  worked out once, the last answer tried first. The search stops, as FreeSurfer's, when the best is within half a voxel after 8 voxels or one voxel after
  27; past that, for equal distances, for a face without area, the table itself answers. Same answers, 5 µs to about 0.7 µs a search.
- `thickness.rs`: a line changes only with its own vertex, so each evaluation makes every line once.
- `growth.rs`: only location's pull has a weight by default (the spring's is `0.05 sqrt(0 / 16)` = 0), so a step needs no metric properties: the
  normals are computed because `MRIScomputeMetricProperties` moves a vertex that has none; the vertices in space-filling order (track D's `Layout`,
  `Stepper`). A vertex whose step does not change its coordinates is left out of the crossing test: refused or not, it stays.

What is left at one thread (busy machine): some 15 s for the functional, 0.4 s a step, nearly all in the crossing test. The figures at 1, 4 and 8 threads are in the
record; FreeSurfer's surface is the same on 1 and on 4 threads.

## 2. What is computed and not used

- `MRISexpandSurface` reads `$FREESURFER_HOME/lib/bem/ic7.tri` (163,842 vertices), scales it, keeps its positions as canonical ones, and never looks at it again
  (FS-2057). It is most of the program's memory above the port's.
- `thick_parms.momentum`, `max_thick`, the white and pial normals (`l_thick_normal` is 0): never used. `voxel_res`, in every step, neither.
- `MRISreadCurvatureFile`'s thickness is only printed (`-v`): the thickness that counts is the distance to the pial point, which overwrites `curv`.
- `l_repulse`, `l_surf_repulse`: `MRISexpandSurface` has no such term. `l_nltspring`: `parms.min_dist` is 0, no distance is below it. `l_pangle`: the angle term multiplies
  by `l_angle`, which is 0 when `l_pangle` counts (FS-2061).

## 3. The angle term's order of operations

`V3_SCALAR_MUL(v_tmp, delta / len, v_tmp)` is a macro without parentheses: `x * delta / len`, two roundings in another order than
`x * (delta / len)`. The port of `mrisComputeAngleAreaTerms` (relay 72 of track D) had the second; `-angle` found it (125 of 2,562 vertices, at most
1.9e-6 mm). Every other macro of that kind in 8.2.0 and its translations: `validation/investigations/freesurfer-macro-args/`.

## 4. The defects

- **FS-2057.** Section 2. `getenv` first (`(null): FREESURFER_HOME not defined in environment`: the message's argument is the `NULL`), then `MRISread`.
- **FS-2058.** `vsize = (xsize + ysize + zsize) / 3` of `mris->vg`: 0 for a surface without volume information (any made outside FreeSurfer). The table's voxel numbers are then infinite.
- **FS-2059.** `MRISrestoreRipFlags(mris)` before the functional restores `oripflag`, which no caller of `mris_expand` stores: 0 everywhere, so the label's marks and
  `MRISripZeroThicknessRegions`' go. The hash table was made before, with the label's faces alone, so the vertices outside find their pial points in faces far away (7 mm on the probe's
  surface). The port's default makes the lines on the whole surface and puts the label's marks back after them. The marks of the vertices without
  thickness are not put back, as in FreeSurfer: on a head they are the medial wall, where the point found lies on the same surface.
- **FS-2060.** `log2(0)` in `nrounds`; `sqrt((float)min / (float)n)` with both 0. With a distance the count of steps is then 0. With a share the spring's weight is a NaN,
  so are all coordinates, and the hash table's voxel lists grow without end (stopped after 25 minutes).
- **FS-2061** to **FS-2065.** Section 2; `argv[2]` unchecked; `-n 0`; `MRISwrite`'s answer; `ErrorExit(ERROR_NOFILE, "%s: could not load target intensity volume %s\n", argv[3])`.
- **FS-2066.** `fno` -1 after the search of 1,000 mm: `face` points before the faces.
- **FS-2067.** The last loop of `MRISminimizeThicknessFunctional` writes `v->pialx` and samples `PIAL_VERTICES` for the next vertex. Kept (rule C): on the head above it changes
  125 of 123,004 vertices of the midthickness, by 1.2e-5 mm on average and 0.35 mm at most; the surface stays FreeSurfer's.
- **FS-2068.** `MRISexpandSurface` smooths `PIAL_VERTICES` and `WHITE_VERTICES` when `nsurfaces > 1`, whatever `use_thick` says; `main` reads them only with a share. The white
  surface written as 000 is a point at the origin.
- **FS-1861** (track D's): the crossing test's groups; no recorded head reaches it here.
- `v->marked` is cleared by `mrisComputeMaxSpringTerm` (`MRIScopyMarked3ToMarked`), so `-max_spring` with `-intensity` takes a new hold at every step. Kept: a side effect without a clear right answer.

## 5. Standard output

A crash keeps what was written out: `MRISreadCurvatureFile` asks `mri_identify` for the thickness file's kind, whose Siemens test flushes the standard output
(`DICOMRead.cpp`'s `IsSiemensDICOM`), so the lines up to `reading thickness` survive.
