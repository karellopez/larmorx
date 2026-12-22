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
