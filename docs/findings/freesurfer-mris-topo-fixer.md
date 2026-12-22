# FreeSurfer 8.2.0's `mris_topo_fixer`: findings (track D, relays 74 and 75)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's functions and code). The behaviour is in
`specs/mris_topo_fixer.md`; this file holds the mechanisms behind it and the port's decisions.

## 1. What runs (parts 1 to 3)

`mris_topo_fixer/mris_topo_fixer.cpp`'s `main`: `MRISreadOverAlloc(fname, 1.1)`, `MRIScomputeEulerNumber`,
`MRISisSurfaceValid`, `MRISextractMainComponent`, `IsMRISselfIntersecting`, `MRISaverageVertexPositions(2)`,
`MRISwrite("input")`, `MRISreadVertexPositions("qsphere")`, `MRIScenterSphere`, `MRISidentifyDefects` (library,
`utils/mrisurf_defect.cpp`), the brain and wm volumes, `MRISwriteCurvature("defects")`, then `MRISduplicateOver`,
`MRISinitTopoFixParameters` and the per-defect `MRIScorrectDefect` (the program's own classes, `mris_topology.cpp`,
`surface.cpp`, `fastloop.cpp`, `patchdisk.cpp`). recon-all runs it only when `mris_fix_topology` leaves a defect, so no
recorded step: the port is checked on the program's own runs (`validation/probes/fs-topo-fixer/`).

The port: `crates-freesurfer/larmorx-freesurfer-topology/src/mris_topo_fixer/` (the program and its classes) and
`crates-freesurfer/larmorx-freesurfer-defect/src/topofix.rs` (the identification, track D's file in track C's crate).

## 2. The identification (relay 75)

`MRISidentifyDefects` (3438-3469): `MRISrestoreVertexPositions(CANONICAL_VERTICES)`, `MRISmarkAmbiguousVertices`
(the same function `mris_fix_topology` calls), then the **static** `mrisSegmentDefects` (3315-3348), not the public
`MRISsegmentDefects` `mris_fix_topology` uses: it calls `mrisSegmentDefect` (shared) and then
`mrisSimplyConnectedDefect` (9460-9831) for each defect, never `mrisMergeNeighboringDefects`; then
`mrisRemoveOverlappingDefects` (3352-3433) and `MRISclearMarks`. `ADD_EXTRA_VERTICES` is 0: `nadded` is always 0
(no "total of ... vertices" line).

- `mrisSimplyConnectedDefect` keeps its flags in `undefval`/`old_undefval`; `mrisSegmentConnectedComponents`
  (9369-9446) labels the regions. The edge orientation is all `float` (`VECTOR_LOAD` into a `float` `VECTOR`,
  `V3_CROSS_PRODUCT`, `cx = v1->cx + v2->cx`, `dot`), no excess precision (SSE). `vno_in`/`vno_out` are overwritten by
  every face of `b` that holds `p` (the loops never break out of the face loop): the last face decides.
- The closed loop's `defect->edges[0]` is read even when `nedges` is 0 (a `malloc(0)` block): the loop from 1 then
  finds nothing and the program stops on `initialization of the closed loop` whatever was read; the port gives the
  same error without the read. `nedges = nborder * (nborder - 1) / 2` sizes the edge buffer in `int`: a border of
  46,342 vertices or more overflows it (no real surface comes near; not reproduced, noted here).
- `tab` and `new_edges` hold `nedges` entries; the walk adds at most as many distinct vertices as there are kept
  border vertices (each kept edge's two ends are kept vertices, the Euler check makes the counts equal), so they do not
  overflow.

## 3. FS-1545: the overlapping defects' rebuild

After removing defect `removed`, the list is rebuilt by

```
for (i = 0; i < dl->ndefects; i++) {
  if (removed) continue;
  ...
```

where `i == removed` was meant: unless the removed defect is the first (`removed == 0`), every defect is skipped and
the new list is empty. The program then writes an all-zero `<hemi>.defects`, corrects nothing and writes the surface
unchanged. The loop reuses the outer loop's `i`; after the rebuild `i` is the old count, so the outer loop ends either
way (the `found` flag also breaks it). The removed defect's `edges` are not freed (a leak only).

Reached when a later defect, made simply connected, encloses an earlier one (the earlier defect's vertices are
marked 3, not 0, so they are not on the later defect's border and lie in one of its holes). Measured (relay 75,
`cmp_ident.sh`): none of the 36 recorded `orig.nofix` surfaces (six heads, classic and v8, both hemispheres, the
1-thread runs' copies included; 11 to 107 defects) reaches it; the probe's overlap subject (`make_overlap.py`:
ds000005-sub-01's lh surface and sphere renumbered, the sphere folded into a ring around a small fold) does: FreeSurfer
reports `-removing defect 19 (overlapping defect 20)` and lists no defect; the port in `reproduce` the same bit for bit,
by default 20 defects (rule A, FS-1545 noted).

FS-1544: `DEFECT_LIST` holds `MAX_DEFECTS` (25,000) entries; the static `mrisSegmentDefects` does not check the count
(as FS-1524 in `MRISsegmentDefects`). The port keeps every defect in both modes. Beyond 32,767 defects the `short`
marks of `mrisRemoveOverlappingDefects` would wrap (unreachable without passing FS-1544 first).

## 4. Validation of the identification (relay 75)

- `validation/probes/fs-topo-fixer/topo_unit.cpp --identify <surface> <sphere>` (FreeSurfer's library from the unit
  oracle) against the port's example `fs_topo_unit --identify`: the surface read with 10 % room, the sphere's
  positions read, centred and saved as canonical, `MRISidentifyDefects`; every defect's number, vertex, status, border
  and edge lists in order, the centroid, area and normal bits, the vertices' marks, flags, values, curvatures and
  positions, and the standard error. 36 recorded surfaces and the overlap subject: all the same (`cmp_ident.sh`).
- `check.py`: recon-all's call and the overlap case, the official program against the port in `reproduce`, the same
  up to the port's stop (`lh.input` and `lh.defects` bit for bit); the overlap case without `reproduce`: 20 defects
  kept, FS-1545 noted.

## 5. Part 2: the cuts and the patch helpers (relay 75)

- `surface.cpp`'s `ExtractPatch`, `IncreaseEuler` and `CorrectTopology` are compiled into the program but never
  called: the program cuts with `CutPatch` from `mris_topology.cpp`'s `MRISincreaseEuler` (part 3). Not translated;
  nor `MRIPclone` (no caller) and `SurfaceToMRISwkr_old` (the `false ?` branch).
- `CutLoop`'s `ASSERT` is `check()`: its expression is always evaluated (`LoopValid` re-marks faces, `IsSurfaceValid`
  walks the surface) and a failure only prints `e` on standard output.
- `_OverAlloc` (and `Clone`) copy vertices with `Vertex::operator=`, whose `AllocateFaces(fnum)` /
  `AllocateVertices(vnum)` into fresh slots leave every copied list exactly as long as its count: `CutLoop` writes
  past a count only on the new vertices (room for 6; each is shared by at most two loop faces: at most 5 neighbours
  and 4 faces) and on `vn2` after `ExpandFaces(1)`/`ExpandVertices(1)`. The port indexes the same vectors (a write past
  the room would panic, where FreeSurfer would overwrite the heap; none is reachable by that count).
- `CutPatch` with a maximum face of 0 would draw seeds forever (`Random(0)` is 0 or -1, never below 0); its only
  caller passes the patch's face count, so the port returns -1 there instead (no defect ID: unreachable).
- `MRIPextractFromMRIS` allocates the patch with room for its corrections (`MRIPalloc(max_vertices, max_faces)`) and
  then `MRISreallocVerticesAndFaces(mris_dst, nvertices, nfaces)` cuts the room back to the counts: the room that
  `MRIStoSurface` gives the fixer's copy is the counts, and `CutLoop`'s `_OverAlloc` grows it. The maps' entries for
  vertices and faces outside the patch are -1.
- `MRISgetEulerNumber` sets every vertex's `vertices_topology[n].e` to `NULL` without freeing it (a leak), then
  allocates and frees its own lists: after it, no vertex has an edge list. The port drops them (`None`).
- `MRIScopyHeader` shares the source's `lta`, `SRASToTalSRAS_` and `TalSRASToSRAS_` (`free_transform = 0`); the port
  copies them (as fs.surf's `MRISclone` does with `LTAcopy`); nothing writes through them.
- Validation (relay 75): `topo_unit --cut` (CutPatch five times on the whole surface and on its first half of faces,
  seeds drawn after `setRandomSeed(1234)`, the minimal-loop mode last) against `fs_topo_unit --cut`, every digest the
  same on 39 surfaces (fsaverage4 lh.white and lh.sphere, fsaverage5 rh.pial, the 36 recorded `orig.nofix`; Euler
  numbers 2 to -248); `topo_unit --patch` (the program's path to its defects, then every defect's patch extracted, each
  loop cut, back to a FreeSurfer surface, duplicated and put back, without the fitness of part 3) against
  `fs_topo_unit --patch` on the 36 recorded surfaces (every defect): every digest and Euler number the same.

## 6. Part 3: the fitness and the correction (relay 76)

Where it lives: fs.defect `topofit.rs` (track D's file in track C's crate: `MRISinitTopoFixParameters`,
`mriInitDefectVolume`, `mrisInitDefectMRIParameters`, `MRISinitDefectParameters`, `MRISmarkPatchVertices`,
`MRISmarkBorderVertices`, `MRISinitDefectPatch`, `MRIScomputeInitialFitness`, `MRISdefectMatch` with the static
`MRISdefectMaximizeLikelihood`'s mode 1, `MRISprintInfo`/`TPprint`, `computeSurfaceLikelihood`,
`computeVolumeLikelihood`, `MRIScomputeFitness`, `MRIScomputeDistanceVolume` with the static `vertexPseudoNormal` and
`mrisurf_vals.cpp`'s `findNonMarkedFace`), reusing track C's statistics (segment, stats, volume, fitness); the program's
`mris_topology.cpp` 38-473 in the topology crate's `mris_topo_fixer/correct.rs`.

What the source does that a reader would not expect (all reproduced):

- `MRIScomputeFitness` keeps `l_vol`, `l_surf`, `l_wm` in file-level globals set on the first call of the process
  (`static int first_time`), so the weights are the first defect's parameters for the whole run (the program never
  changes them between defects).
- `MRIScomputeDistanceVolume` takes `parms->mris_defect` while `MRIScomputeFitness` computes the normals of its own
  `mris` argument: every caller sets the two to the same surface first, so the port takes one.
- `mrisInitDefectMRIParameters` allocates the five `float` volumes with `MRIalloc` and never sets their geometry
  (`xstart`, `xsize` keep `MRIalloc`'s); only the byte volume's geometry is ever read, so the port gives all six the
  byte volume's. The unit probe's digests hash geometry only for the byte volume.
- `TPinit` (inside `MRISinitDefectPatch`) resets only the lists: the patch's terms persist between patches and are
  overwritten by `MRIScomputeFitness`, except `fll` and `vll`, which nothing sets (the `DP` is `calloc`ed): `TPprint`'s
  `mri =` is always 0.000.
- `MRIScorrectDefect` prints `INITIAL FITNESS :  0.00000` always (`MRIScomputeInitialFitness` sets
  `parms->initial_fitness = 0.0`).
- `MRISincreaseEuler`: in the self-intersection retry the second cut's `euler`/`init_euler` are new locals shadowing the
  outer ones, so `final_euler` keeps the first cut's value (equal anyway: the same patch). The retry's `CutPatch` has
  three arguments (large disks, `very_small_patch` 0). A patch still intersecting after the retry is **not** freed
  and falls through to the matching (`-match` is on by default): the matched patch is kept if it no longer intersects
  and scores better. `nattempts` is re-read by the loop test, so `-minimal`'s `__MAX(50, nattempts)` extends the run.
- `MRISdefectMaximizeLikelihood`'s mode 1 (the one `MRISdefectMatch` uses; mode 0 is `defectMaximizeLikelihood_new`,
  track C's) moves every marked vertex of the whole surface, clamps `g` by `0.1 * g / fabs(g)` (not exactly ±0.1), its
  neighbour mean is a division by the count (`_new` multiplies by `1/n`), its face normals use no cache, and its `NRG`
  is computed and never used.
- `MRIScorrectPatchTopology`'s `2000/nloops`: the patch's Euler number is odd and not 1 (`MRIPextractFromMRIS` returns
  no patch otherwise), so `nloops` is never 0; a patch of Euler number 3 would give `nloops = -1`, `nattempts = -2000`
  and no loop at all (kept as C's integer division).
- `MRIScomputeDistanceVolume`: `delta` is computed from the distance and then overwritten by 3; the box test and the
  in-plane tests in `float` as `MRISbinarizeVolume`'s (track D relay 33, read from the object code); the pseudo-normals
  of the patch's border vertices sum the source's unmarked faces and all the patch's faces. Its "should not happen"
  paths: `fn1=-1 in defect-`/`in source-` then reads the other surface's face numbered like the face itself (FS-1546:
  rule A, the face's own normal by default); `problem with vfrom vn<k>` / `vto` cannot happen (the marks are exactly
  the maps' entries); a NaN pseudo-normal ends the program with `exit(-1)` (status 255), reproduced.
- `MRISsaveLocal` (debug writes of `./def_*.asc`, `./mri_sign_*.mgz`) has no caller: not translated.

Validation (relay 76):

- Unit probe `--fit` (`topo_unit.cpp` / `fs_topo_unit.rs`, `cmp_ident.sh --fit`): the program's parameters and
  volumes, `MRISinitTopoFixParameters` (contrast, joint histogram, curvature and dot histograms, every vertex's values
  and the surface's digest), then every defect: its statistics (ten `float`s), its four histograms, its volumes, the
  initial fitness (the patch's lists and terms, the initial signed volume), for each loop one cut and its fitness (the
  `double`'s bits, the terms, the signed volume), the matching (the surface's digest), the fitness again and
  `MRISprintInfo`, the patch put back: identical on the 36 recorded `orig.nofix` (relay76/fit-all.log).
- The whole program on recon-all's call (`-orig_name orig.nofix -out_name orig.premesh -mgz -warnings -seed 1234`):
  ds000005-sub-01 lh (the probe's `recon` case): every stream, the status and the three files (`lh.input`,
  `lh.defects`, `lh.orig.premesh`) the same; the six heads' lh and rh (`check.py --heads`): see the record.

## 7. The loop finder's edges, and speed (relay 77)

**FS-1547** (`fastloop.cpp`): `_UpdateSegmentFaces` adds a closed region's faces to the front with `_AddAliveFace`, which
sets the state and the corners but not `fmFather`. A face that was still `eFar` keeps what its record held: in the first
`FindLoop` of a `FastLoop` object, the memory `new FaceData[nfaces+1]` returned (the constructor sets three fields only);
later, what an earlier search left (`_SimplifyLoop` resets `fmFather` to 0, 1, 2 or 3 as its own mark). When a later clash
starts at such a face (a corner's `fmFather` is the region's face), `_ExtractFirstLoop` follows it: its first walk stops
at `father same as son` when the number leads to a face that is its own father (0 in face 0), its second walk has no such
check and never ends on a cycle. Reached by 2 of 10,400 small surfaces of high genus (`make_handles.py`: 2,400 of seed 78,
4,000 each of `--divide 1 --seed 91` and `--divide 2 --seed 92`, the port's `LARMORX_TOPO_UNIT_NOTES=1` counts), both in
the first search of a cut; FreeSurfer's run of the first (`lh.handles0279`) read some other number there and went on. None
of the 36 recorded surfaces reaches it (`--cut` and `--patch`; the heads' runs note nothing). Default: the face's way back
is its race's (`fccFather`), the race's first face's the clashing face.

**FS-1548**: `_OrderLoop` allocates `loop.npoints` numbers and sets only the faces its walk reached; `ASSERT` prints `e`
and the rest stays unset. No input reaches it (the unit test in `fastloop.rs` builds the case).

Other reads before the records (`facedata[-1]`), each guarded in the port (the search finds no loop) and reached by none
of the 10,800 surfaces: `_SimplifyLoop` with every face triple, or a triple face with fewer than two faces left. And
`_ExtractFirstLoop` without a common corner writes 0 to `vertexdata[-1].fmState`, the zero upper half of the allocation's
size word: no effect; `_FindFacePath` then prints its message and fails, as the port does.

`make_handles.py`'s surfaces against FreeSurfer's classes (`cmp_unit.sh --cut`): 400 of 400 (seed 77) and 2,399 of 2,400
(seed 78) the same, the other one FS-1547's; no crash on either side.

**Speed.** The port of relay 76 took as long as FreeSurfer (ds000005 lh, one thread: 234.5 against 234.9 processor
seconds). 57 % was `MRIScomputeDistanceVolume`, called 1,198 times for that surface: of about 7,900 faces near the defect
volume a call, all but 2,200 patch faces and 180 on its border belong to the source surface and give the same distances
every time. Now, bit for bit the same:

- the source's faces without a corner in the patch are taken into a volume of their own once per defect (`Around`: the
  signed distance and the face it comes from, so ties go to the same face as in FreeSurfer's order);
- a voxel farther than 1.5 voxels from every face ends as `NPY` whatever its distance, so a face of ordinary shape
  (`is_plain`: unit normal, no needle, below 100 voxels) is measured only within 1.75 voxels of its box and its plane
  instead of 3; other faces (a face without area has distance 0 everywhere) as before;
- the sweeps that carry the sign outwards go through the voxels still without one, in the same order, instead of the
  whole volume each time.

The figures are in the record (`docs/validation/freesurfer-mris-topo-fixer.md`).
