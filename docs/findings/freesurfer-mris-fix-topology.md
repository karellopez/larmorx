# FreeSurfer's `mris_fix_topology`: findings of the replica (track C, from relay 72)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived: names FreeSurfer's functions, files and lines). The
behaviour is in `specs/mris_fix_topology.md`.

The program (`mris_fix_topology/mris_fix_topology.cpp`, 891 lines) is ported in
`crates-freesurfer/larmorx-freesurfer-topology/src/mris_fix_topology/`; its library, `utils/mrisurf_defect.cpp`
(15,532 lines), in `crates-freesurfer/larmorx-freesurfer-defect/` (fs.defect), part by part in
`MRIScorrectTopology`'s call order (the plan: track C's NOTES, relay 72). recon-all runs it as `mris_fix_topology
-threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234
<subj> <hemi>` (with `-diagonly` when `FixDiagOnly` is set).

## 1. Where the port stands (complete since relay 77)

- Ported and checked: the options (all of `get_option`), `print_parameters`, `main` to the call of
  `MRIScorrectTopology`; in `MRIScorrectTopology`: the centred sphere, `MRISmarkAmbiguousVertices`,
  `MRISsegmentDefects` (`mrisSegmentDefect`), `mrisMergeNeighboringDefects` (`MERGE_NEIGHBORING_DEFECTS` is 1),
  `mrisMarkRetainedPartOfDefect` with the degenerate, proximal and negative vertices discarded,
  `mrisFindDefectConvexHull` (`SMALL_CONVEX_HULL` is 1: the border and its first neighbours), the coincidence count,
  `mrisFindGrayWhiteBorderMean`, the smoothed original positions, the curvature and normal-dot distributions, the three
  defect files; the corrected surface's first form; `MRISsmoothSurfaceNormals(10)`;
  `mrisComputeJointGrayWhiteBorderDistributions`; `mrisComputeSurfaceStatistics`; per defect
  `mrisComputeGrayWhiteBorderDistributions`, `CORRECTING DEFECT ...`, `computeDefectStatistics` and the worker's edge
  table (costs, existing and original edges, the discarded crossing edges, glibc's `qsort` order).
- Relay 73 (fs.defect `volume`, `dvs`, `patch`, `segmentation`, `optimal`, `greatarc`, `retess`; fs.deform NEW
  `addface.rs`): the head of `mrisComputeOptimalRetessellation_wkr` (12180-12384: the `FS_QCURV`/`FS_CURV`/`FS_MRI`/
  `FS_UNMRI` weights, `FS_DEBUG_PATCH`/`FS_DEBUG_PATCH_N`, the large-defect limits and messages, the `EDGE_TABLE`
  with its overlap lists for `-edge_table`, `mriDefectVolume`, `defectVolumeLikelihood` (and `defectVolumeWM`),
  `mrisRecordVertexState`/`mrisRestoreVertexState`, the `RANDOM_PATCH` record); with `initial_selection` the clusters
  (`segmentIntersectingEdges` and its helpers) and the first patches' orders (`generateOrdering`,
  `mrisMutateDefectPatch`; `mrisCopyDefectPatch`, `defectPatchRank` for the generations); a patch's retessellation
  in `USE_ALL_VERTICES` mode (`retessellateDefect_wkr` with `intersectDefectEdges`' `GreatArcSet` way (realm.cpp
  1700-2527), its one-by-one way (`FREESURFER_intersectDefectEdges_old`) and `intersectDefectConvexHullEdges`),
  `detectDefectFaces` (`mrisAddFace` of `mrisurf_deform.cpp`), `computePatchEulerNumber`, `orientDefectFaces`, and
  the state put back as `mrisDefectPatchFitness` ends.
- Relay 74 (fs.defect `fitness`, `unlikelihood`): a patch's fitness, `mrisDefectPatchFitness` whole: `defectMatch`
  (`-ga` sets `smooth` 2 and `match` 1: `defectSmooth`, every type, and `defectMaximizeLikelihood_new` with its
  `DefectFacesCache`), `computeDisplacement`, `computeDefectFaceNormals`/`computeDefectVertexNormals`,
  `mrisComputeDefectLogLikelihood` (its statics: the weights copied at the first call, `l_unmri` 0 for a defect volume
  of 5 voxels or fewer in a direction and reset after), the intensity terms, the volume term
  (`mrisComputeDefectMRILogUnlikelihood(_wkr)`, without the realm tree: section 5), `computeDefectTangentPlaneAtVertex`
  and `computeDefectSecondFundamentalForm` with the curvature term, the normal term, `mrisCheckDefectFaces`,
  `updateVertexStatistics`.
- Relay 75 (fs.defect NEW `search`; `patch`'s crossover; `correct`'s loop and end; fs.deform NEW `ripremove.rs`):
  the genetic search whole (`mrisComputeOptimalRetessellation_wkr` 12385-13500: both first-patch selections, the
  generations with ranks, elitism, replacements, the selection's weights, crossovers
  (`mrisCrossoverDefectPatches`), mutations, `deleteWorstVertices`, the patch kept with `mrisCountIntersectingFaces`,
  every verbose message), `mrisTessellateDefect`'s dispatch (`USE_GA_TOPOLOGY_CORRECTION`,
  `USE_RANDOM_TOPOLOGY_CORRECTION`), `MRIScorrectTopology`'s loop over the defects with its Euler lines and its end
  (`mrisCheckSurface`, the statistics, the soap bubble, the counts' line, `MRISremoveRippedSurfaceElements`), and
  `main`'s end (`MRISremoveIntersections`, the Euler line, the writes, `MRISmarkOrientationChanges`, the times). The
  program runs recon-all's `-ga` call whole.
- Relay 76 (fs.defect NEW `greedy`, `divide`, `random`, `somevertices`): the greedy search (the default without
  `-ga`: `mrisRetessellateDefect` with the identity order and no edge table, `intersectDefectEdges` without a context
  (always one edge after another), `mrisAddAllDefectFaces`, `mrisOrientRetessellatedSurface`), `-add`'s
  `MRISdivideLongEdges` (`mrisDivideEdge`, and `mrisDivideEdgeTopologically`, `mrisDivideFace`,
  `mrisInitializeNeighborhood` of `mrisurf_topology.cpp`, which fs.surf leaves to fs.defect; the distance is `float`:
  `sqrtss` then `cvtss2sd` in the unit oracle's `mrisurf_defect.cpp.o`), the random search
  (`mrisComputeRandomRetessellation`), `tessellatePatch` (`-patches 0`, `FS_DEBUG_PATCH` naming another defect, the
  random search above 200,000 edges), `USE_SOME_VERTICES` (`-variable 1`: `possiblyAddEdgesAndFaces`,
  `isVertexInsideFace`, `isDiscarded`, `removeVertex`, `updateVertexTriangle`, `possiblyAddNewFaces`, the faces taken
  back by `mrisRestoreFaceVertexState`).
- Relay 76 also: `intersectDefectEdges`' statistics (`FREESURFER_intersectDefectEdges_stats`: its function statics,
  `__FILE__` the build path and `__LINE__` the token's line, 14303, 14317, 14564, 14574, 14594 as the object code
  passes them; `(float)0 / (float)0` prints `-nan`) and both ways together (`_old` with `_new`: FS-1577).
- Relay 77 (fs.defect NEW `save`, `mapping`): `-save` and `-movie` (`savePatch` with `EXTRACT_SMALL_SURFACE` 0,
  `saveSegmentation`, the defect volumes, the eliminated vertices' and fitness curvatures, the end's orientation files),
  the genetic search's snapshot (`Gdiag & 0x1000000`, 12645-12671: `mrisRetessellateDefect` with an order and the
  edge table) and `-mappings` up to FreeSurfer's crash (`defectIdentifyDefectiveVertices`; section 7). Nothing of the
  program is left out but code no input reaches: what follows that crash (8539-8692, 10537-10802, 10977-11122) and what
  the build compiles out (`ADD_EXTRA_VERTICES` and `FIND_ENCLOSING_LOOP` 0).

## 2. The checks (relay 72)

- **Replays.** Every recorded step (18 runs x 2 hemispheres = 36, the 1-thread runs included) replayed with the port
  and `-diagonly` (`r72/wrap-diag.sh`), both modes: the three defect files (`defect_labels`, `defect_borders`,
  `defect_chull`) IDENTICAL in all 72 replays (216 files); `defect_status` is the extra file of `-diagonly`
  (`DIAG_SAVE_DIAGS`), the corrected surface is not written yet.
- **Unit probe** (`validation/probes/fs-fix-topology/`): `mrisurf_defect.cpp` compiled into the probe (its file-local
  functions called in `MRIScorrectTopology`'s order), the state dumped after parts 1, 2 and 3a and compared with the
  port's (`examples/fs_fixtopo_state.rs`) on the replays' rebuilt subjects: every vertex's positions (current,
  original, canonical, temporary), normal, values, curvature, areas, mark and rip flag; the defects; the ambiguous
  face lists; the three histograms and the curvature image; the corrected surface (positions, values, its faces and
  neighbour lists, the vertex and face maps); the joint gray/white histogram; the initial statistics; per defect the
  four distributions, the statistics and the edge table (7.75 million records on ds000005 lh). `reproduce`: SAME on
  all 36 steps. Default mode: SAME on 34; on ds005454-sub-16 lh (classic, and the 1-thread run) defect 1's
  `white_mean_ll` differs in its last bit (`0xc028b722` against glibc's `0xc028b721`): `computeDefectStatistics`
  takes `log` of a `float` count, the C++ overload `logf`, and glibc's `logf` is not correctly rounded there. Whether
  that reaches the outputs is measured when the search exists (the libm finding's run under the correctly rounded
  shim covered ds000005's two steps only).
- **First mismatch found and fixed**: `mrisComputeGrayWhiteBorderDistributions`' gradient `val2 - val2bak` is a
  `float` difference widened to `double` (the port had it in `double`): the gradient histogram's bin size differed in
  its last bit on 9 steps.
- **Relay 73, the probe's dumps `FIXTOPO4` and `FIXTOPO5`.** The probe (`-seed 1234`'s `setRandomSeed` at its
  start, `-ga`'s parameters) now runs per defect, after its edge table: the search's head (limits, the edge table
  copy, `mriDefectVolume`, `defectVolumeLikelihood`, `mrisRecordVertexState`), `segmentIntersectingEdges` on a copy
  of the original edges, `generateOrdering` for each of the `max_patches` first patches (the random draws in the same
  order as the port's, the fitness left out: it draws nothing), then each first patch retessellated as
  `mrisDefectPatchFitness` begins (`retessellateDefect`, `detectDefectFaces`, `computePatchEulerNumber`,
  `orientDefectFaces`) and the state put back as it ends. Dumped: the limits, the three defect volumes (extent,
  geometry, every voxel), the recorded vertex states, the reordered original edges with their clusters, the clusters,
  every first order, every patch's Euler number, counts, edges, vertices (with `undefval`), oriented faces and the
  surface's face count, and the face count after the state was put back. `FIXTOPO4`: `reproduce` SAME on all 36
  steps. `FIXTOPO5`: see the relay's NOTES for the all-steps result (ds000005 lh SAME, 7,754,661 records).
- **Relay 73's first mismatch**: `mrisRecordVertexState` records the defect's vertices and its convex hull, not its
  border: `MRIS_FIX_TOPOLOGY_ERROR_MODE` is 1 (`include/mrisurf_base.h` 286).
- **Relay 74, the probe's dump `FIXTOPO6`**: the first patches now go through FreeSurfer's `mrisDefectPatchFitness`
  (its body copied into the probe as `probe_fitness`, unchanged but for the records), one `ComputeDefectContext` per
  defect (so FreeSurfer's realm tree is in use) and the search's `RANDOM_PATCH`; recorded per patch: the
  retessellation (as `FIXTOPO5`), the fitness (`double`), the nine terms, every patch vertex's original position,
  normal and principal curvatures after the fitness, every defect vertex's `curvbak` and `f` position, the use counts
  and vertex fitnesses; per defect the signed distance volume after the last patch. `reproduce`: SAME on all 36 steps
  (5.2 to 11.4 million records each), the port at one thread with every face tested (section 5) against FreeSurfer
  with its realm tree. With the exactly rounded functions (`--rounding exact`; the default until 2026-12-23, meant by
  "default mode" in this section): SAME on 12 of 36; the others differ through the correctly rounded `logf` (the
  defect volumes' terms, relay 73), `acosf` (the pseudo-normals) and `tanhf` (the smoothing), which move smoothed
  vertices by an ulp or two and so the fitness. `fitdiff.py` on all 36 steps (default mode against FreeSurfer's glibc
  maths): of 11,385 first patches (1,174 defects) 22 have another fitness (largest difference 0.186, relative
  2.0e-3), and no defect's best first patch changes. Whether the search's choice changes is measured with part 6.
- The probe's parameters lacked `-ga`'s `smooth` 2 and `match` 1 until relay 74 (they did not matter before).

## 3. Behaviours kept (FreeSurfer's, not defects)

- `MRIScorrectTopology`'s per-defect logs with `DIAG_WRITE` and verbose (lines 8037-8094) reuse the loop's counter for
  the totals: only defect 0's log and the totals' log are written.
- `mrisComputeJointGrayWhiteBorderDistributions` samples the volume at each vertex (nearest voxel) and never uses the
  values (the histogram uses `val2` and `val2bak` from `mrisFindGrayWhiteBorderMean`); its range check tests
  `nint(val2bak < 0)`, so any negative `val2bak` (also above -0.5) ends the program, and its message prints
  `nint(val)` as the second number. Kept (a message only on inputs out of range).
- `mrisMergeNeighboringDefects`' merged defect gets the mean (not the sum) of its vertices' original areas, and a
  normal that is the mean of its vertices' normals (not normalized); its final recomputation runs only for a negative
  area, which no merged defect has. Kept (it decides nothing written; rule C).
- `MRIScorrectTopology` builds a face table (`MHTcreateFaceTable`) before the retained parts and frees it: nothing
  reads it (`mrisMarkRetainedPartOfDefect` ignores its table argument). Built in the port too (its messages).
- `computeDefectStatistics` (verbose 0 on this path) computes the joint histogram's and the curvature image's moments
  only for its messages; the port computes them only when verbose.
- `mrisTessellateDefect_wkr`'s edge loop computes the volume gradient at each edge's midpoint and never uses it; its
  midpoint loop `for (d = .1; d <= .9; d += .1)` runs 9 times in `double` (the cost divided by 22 = 4 + 18).
- `mrisCheckVertexFaceTopology` is `returnTrue()` in 8.2.0's build (`include/mrisurf.h` 2199).
- `defectVolumeLikelihood` overwrites the edge marks `mriDefectVolume` put in the defect volume with the sampled
  intensities (the marks are never read); `log` of a histogram's `float` count is the C++ `logf` (the object code
  calls `logf`).
- `generateOrdering` mutates the patch unless the LAST random place drawn for the clusters' order equals `i + 1`
  (FreeSurfer reuses the variable `r` that first held the cluster's rank); `segmentEdge` adds an edge to the smaller
  of the first two clusters only (`clusters[1]` compared with `clusters[0]` as often as there are clusters). Kept:
  they decide the search's random path (rule C).
- `mrisMutateDefectPatch`'s search for an edge of the original tessellation never runs (`NTRY` is 0).
- `GreatArcSet`: `decideProjection` passes `h` and `w` the other way round to `greatArcSet_project`, so the grid's
  `h` range is that of the `w` values and the reverse; `greatArcSet_project` sets `universal_cell` for a position
  behind the tangent plane and clears it on the next line (only the grid's range check sends an arc to the universal
  cell), printing `Large defect found - not a problem, but a curiousity` once per run on standard output (no recorded
  step prints it); `decideProjection` tests `fabs(cx) >= fabs(cz)` twice. Its fast test in `float` can skip an edge
  that `edgesIntersect` would find crossing (realm.cpp's own count: 4 in 6.7e7), so the `GreatArcSet` way and the
  one-by-one way may differ: the port has both, FreeSurfer's default (the `GreatArcSet`) by default.
- `mrisComputeDefectLogLikelihood` copies the weights from the search's parameters at its first call only (a
  `static`); only `l_unmri` is the parameters' again after each call. `mrisComputeDefectMRILogLikelihood`'s `mri_ll`
  and the `TP`'s `mrill`/`unmrill` are never written (`TPinit` sets only the lists), so `initial_mri_ll` (part 6) is
  what the stack held: the port's are 0 (to register with part 6 if it reaches an output).
- `updateVertexStatistics` takes the fitness and the total as 1 (`TO BE CHECKED`): each vertex's statistic is the
  mean of its `curvbak` (the smoothing's displacement times the volume term's distance factor) over the patches that
  used it.
- The volume term's quick skip of a face for a voxel (`0.98 |p - c|^2 > (|d| + R)^2`, `R` 1 % over the farthest
  corner) and the squared form's `1.01 d^2 < squared` never drop a face that would change the voxel (the margins are
  well above `float`'s error for faces of this size); so a voxel's distance is the least over the faces that reach
  it, the positive one on a tie (`updateDistanceElt`), whatever the faces' order.
- `defectSmooth`'s other types (1, 3, 4 and more) are ported though no recorded call uses them (`-smooth N`): type 3
  reads `undefval` (the retessellation's reach order) and `old_undefval` as its marks; types 4 and more compute
  `E` and `F` and never use them, and divide the mean and variance by the patch's whole vertex count.
- In `USE_ALL_VERTICES` mode the crossing edge a test returns is never read (only a discarded end would retry it,
  and nothing is discarded in that mode); `retessellateDefect` counts `nadded` and the longest edge for nothing.

## 4. Defects (FS-1523 to FS-1530, FS-1561 to FS-1577 so far)

- FS-1523: `-sphere_smooth` with a negative count: `MRISsmoothOnSphere`'s `while (niters--)` runs about 2^32 rounds.
  Rule B: a clear error by default; `reproduce` stops with the same error (an endless loop is never run).
- FS-1524: more than 25,000 defects: `MRISsegmentDefects` writes past `DEFECT_LIST`'s array (`MAX_DEFECTS`). Rule A:
  every defect kept in both modes, noted (the recorded steps have up to 102 defects found, 10 to 96 after the merges).
- FS-1525: an option's value missing at the end of the arguments (or the hemisphere after the subject): a name is used
  as `(null)` (`printf`'s text for `NULL`; `-orig` then reads `smoothwm`, `MRISreadOriginalProperties`' default; a
  missing `-inflated` crashes in `MRISbuildFileName_read`), a number crashes in `atoi`/`atof`/`atol`/`strcpy`. Rule B:
  a clear error by default; `reproduce` follows FreeSurfer (status 139 for the crashes).
- FS-1526: `-sdir`, `-suffix` or `SUBJECTS_DIR` of 1,024 bytes or more: the checked `strcpy` (`__strcpy_chk`, the
  official binary imports it) aborts. Rule B: a clear error; `reproduce` the abort (134).
- FS-1527: a brain or white-matter volume's name of 1,020 bytes or more before `.mgz`: the checked `strcat` aborts.
  Rule A: the whole name by default; `reproduce` the abort.
- FS-1528: `mrisComputeGrayWhiteBorderDistributions` clamps bins to `[0, nbins]`, so a value at bin `nbins` (a white
  or gray value of 255.5 or more; a gradient rounded past the range) is counted one place past the histogram's counts.
  Rule A: the last bin by default; `reproduce` drops it (FreeSurfer's write lands outside its array).
- FS-1529: `defectVolumeLikelihood` reads `h_white->counts[nint(MIN(val, white_mean))]` and
  `h_gray->counts[nint(MAX(val, gray_mean))]` without a range check: an intensity below -0.5 (a float volume) or a
  mean past bin 255 reads outside the 256 counts. Class a; the nearest bin in both modes, noted.
- FS-1530: `defectVolumeLikelihood`'s `MRIvox(mri_defect, i, j, k) = val` converts a `double` to `unsigned char`;
  outside 0 to 255 after truncation C leaves it undefined (x86-64: `cvttsd2si`, the low byte). Rule A (D13's
  conversions): clamped by default, `reproduce` the low byte; noted. Unreachable for an `MRI_UCHAR` brain.
- FS-1561: the weights' messages print the global weight (`l_qcurv` ..., 1.0 until the first likelihood sets them),
  not the value just set in `parms`. Class f, rule A: the value set by default, `reproduce` FreeSurfer's.
- FS-1562: `segmentIntersectingEdges`' per-vertex edge lists are allocated for `25 + vnum` entries (the corrected
  surface's `vnum`) and filled without a check; `segmentEdge`'s `clusters[MAX_CLUSTERS]` (40) likewise. Class a:
  the lists grow in both modes, noted.
- FS-1563: `defectSmooth`'s types 2 and 4+ sum the neighbours' offsets in `for (n = 0; n < vnum; n++) { ...; n++; }`
  (`// ATH is this supposed to be incremented again?`): every other neighbour, divided by the final counter (the count
  rounded up to even). Class c on every `-ga` run (it shapes every candidate patch, so the search's choice). Kept in both
  modes: measured, no gain (rule C; section 8).
- FS-1564: the selection's fill-out loop (12988-13000) draws the remaining crossover parents with
  `exp(dp->fitness / two_sigma_sq) / fitness_norm`, where the first loop and `fitness_norm` use `exp((dp->fitness -
  best) / two_sigma_sq)`: the fitnesses are negative log-likelihoods of tens, so the weights are near 0 (or overflow)
  and the cumulative sum rarely passes the draw: nearly every fill-out parent is the last selected rank. Class c; kept
  in both modes: measured, no gain (rule C).
- FS-1565: `ranks[]` (a stack array) is read at `nselected - 1` (at least 1) and at every selected rank; with one patch
  (`-patches 1`) `ranks[1]` was never written, and ranks collide when fitnesses are within `FLT_EPSILON` only pairwise
  (`defectPatchRank`'s ties are not transitive), leaving earlier generations' (or the first generation's never
  written) entries. Class a; larmorx's ranks start at 0 (the first patch) in both modes, noted when a never-written
  rank is read.
- FS-1566: `do p2 = selected[(int)randomNumber(0, ncrossovers - .001)]; while (p2 == p1);` loops forever when every
  parent in the list is `p1`: with `-patches 2` (one crossover, one parent) at the first generation, or colliding
  ranks. Class a (a hang); rule B: an error in both modes, named.
- FS-1567: `deleteWorstVertices` discards every kept vertex with `nused == 0` (ripflag `count`), then returns 0 when
  fewer than 10 vertices were kept: the caller's `ndeleted == 0` ends the elimination and the discarded vertices are
  not counted (`nremovedvertices`, the `vertices were eliminated` line). Class c; kept: measured, no effect (rule C).
- FS-1568: `deleteWorstVertices` compares `max_i` (the worst vertex's index) with the static `threshold`, not `max`
  (its fitness), and `threshold /= 2.0f` runs for `fraction > 0.1` in `double`, which 0.1f (0.10000000149) passes:
  both rates halve it at every call of the run, never reset across defects. Class c; kept: measured, no gain (rule C).
- FS-1569: `dps1`, `dps2`, `ranks`, `selected` are `MAX_PATCHES` (1,000) stack arrays: `-patches` above 1,000 writes
  past them. Class a; larmorx's room grows in both modes, noted.
- FS-1570: a negative `-patches` (no large-defect clamp) makes no patch; the loop then copies `dps[ranks[0]]` (never
  written) and the patch kept takes `rp.best_ordering` (`malloc`, never written). Class a; rule B: an error in both
  modes, named.
- Not registered (no output reads them): `rp.best_fitness` is written, never read; `initial_mri_ll` copies `tp.mri_ll`
  (never written: `TPinit` sets the arrays only), never read; `nfinalvertices` before the first best is 0.
- FS-1571 (relay 75, larmorx-io's CTN conditions): see `ctn-dicom.md`.
- FS-1572 (relay 76): `USE_RANDOM_TOPOLOGY_CORRECTION` alone makes every search the random one, but only `-random <n>`
  sets `parms->niters` (-1 by default): `while (niters <= parms->niters)` never runs, `rp.best_ordering` (`malloc`) is
  never written and becomes the patch's order. Measured (`validation/probes/fs-fix-topology/env_cases.py`, the golden
  sphere): the official build prints `0 (out of 10) vertices were eliminated from retessellated patch` and `best patch
  # is 0 - total number of generated patches -1` and ends with a segmentation fault (status 139), 3 of 3 runs. Class a
  (memory never written); rule B: an error in both modes, named (as FS-1570).
- FS-1573 (relay 76): `possiblyAddNewFaces` subtracts from its walk's place `n` the neighbours of `vno1` that
  `updateVertexTriangle` removed, wherever they were in the list: `n` can fall below -1 and `v->v[n]` reads before the
  list. Class a; larmorx skips those places in both modes, noted (not met on the cases run).
- FS-1574 (relay 76): `possiblyIntersectingGreatArcs_callback` reads `vertices_topology[entry->vno].v[entry->n]` (for the
  `old_firstHit` comparison, which needs both ways) after every `isHit`, unconditionally; `removeVertex` (`-variable 1`)
  leaves a removed vertex with `v` NULL, and its arcs stay in the set until the context is revised. Found with gdb on
  the official binary (ds000228 classic rh, `-ga -variable 1`: SIGSEGV at the callback's `mov (%rdx,%r9,1),%edx` after
  `mov 0x18(%rsi,%rdx,1),%rdx`, the `v` pointer). Class a (a null pointer); larmorx goes on by default (the value read
  decides nothing), `reproduce` status 139: the four `-ga -variable 1` cases (ds000005 and ds000228 classic, both
  hemispheres) then give the official build's exit status and both streams.
- FS-1575 (relay 76): `possiblyAddNewFaces` (`-variable 1`) calls `mrisAddFace` without `mrisCanAttachFaceToVertices`,
  whose `cheapAssert` (mrisurf_deform.cpp:5455) then ends the program on real surfaces (ds000005 classic, both
  hemispheres, defect 0). Class a; kept (FS-03's statuses), rule D: no correction measured (no pipeline uses
  `-variable`).
- FS-1576 (relay 76): with `-edge_table 1` the edges of complete overlap lists are tested by
  `intersectDefectConvexHullEdges` (no context), but an added edge still marks the pass's context obsolete; the first
  edge of an incomplete list (more than `MAX_EDGES` crossings) after that finds `greatArcSet` NULL and `obsoleted`
  set, so it revises a set never made (`insertGreatArc(NULL, ...)`). Class a (a null pointer); larmorx makes the set
  by default, `reproduce` status 139. Not met on the cases run (no defect with an incomplete list).
- FS-1577 (relay 76): with `_old` and `_new` both set, a disagreement prints `<file>:14564 old stats_count:<n> didn't
  find, new did` or `<file>:14574 stats_count:<n> old found vno0:<a> vno1:<b>, new did not during ` (then
  `possiblyIntersectingGreatArcs_Debug`'s dump), or in the callback `callback passed the is_old_firstHit, now it is not
  hitting` (then `isHit`'s trace, which prints the edge's address with `%p`), and crashes on purpose (`*(int*)(-1) =
  0`). Class a (a deliberate crash); larmorx keeps the one-by-one answer by default, `reproduce` prints the first line
  and ends with status 139 (the dumps not reproduced: a D13 gap). Not met on the cases run (the two ways agree on the
  golden sphere's whole search).

- FS-1578 (relay 77): `savePatch` and its callers build the names with `sprintf` into `char fname[500]`. Class a; the whole
  name kept in both modes, noted.
- FS-1579 (relay 77): `-mappings`: section 7. Class a (a null pointer); rule B: a clear error by default.
- FS-1580 (relay 77): the snapshot's block resets the edges by hand and forgets `USED_IN_BOTH_TESSELLATION`
  (`mrisRetessellateDefect` sets it on the original edges it adds again; the reset after every patch, 7497 and
  5131, puts it back to `USED_IN_ORIGINAL_TESSELLATION`). The next patch then skips those edges (`used && used !=
  USED_IN_ORIGINAL_TESSELLATION`). Class c; put back by default. Seen in the port only (the golden sphere, 12 edges:
  with `reproduce` the next patch leaves vertex 97 without edges, two `tangent vector of length zero` lines more; the
  final surface the same): an official program never runs with a diagnostic bit here, its licence check would print the
  licence file.

## 5. Threads

`mrisTessellateDefect_wkr`'s edge loop is `if_ROMP(serial)`: serial at any thread count. The search's head, the
clusters, the orders and the retessellation (relay 73) are serial in FreeSurfer. The parallel loops of the
fixer are `mrisComputeDefectMRILogUnlikelihood_wkr`'s (`if_ROMP(shown_reproducible)`: the faces' tasks gathered in
a critical section, the shared pseudo-normal cache, the distances in one array per thread merged at the end);
recon-all passes `-threads 1` because the program's result changes with the count (`scripts/recon-all` 3728-3731).

The port (relay 74) does not use FreeSurfer's realm tree (`realm.cpp`, a spatial index kept on the surface and told
of every vertex move through `MRISsetOriginalXYZ`'s hooks): the tree only narrows the faces looked at (its
candidates are sorted by face number and each still passes the exact box test of lines 1999-2079), and a voxel's
distance depends on the set of faces that reach it (section 3), so the port tests every face with the same exact
test. Measured: identical to FreeSurfer with its tree on all 36 recorded steps in `reproduce`. The port's threads
split the defect volume's columns: each thread runs every face over its own columns in face order, so each voxel sees
FreeSurfer's one-thread order and the answer is the same for any count: on ds000005 lh (15 defects, 150 first
patches) the dumps at 1, 4 and 8 threads are each SAME as FreeSurfer's (7,764,186 records). Everything else in the
fitness is serial, as in FreeSurfer.

Speed so far (parts 1 to 5 on ds000005 lh: the program's head, the defects, the statistics, every defect's edge table,
the search's setup and its 10 first patches' fitness; FreeSurfer's probe at one thread, the port alternating with
it, 3 rounds, medians, beside the other tracks' relays): FreeSurfer 10.24 s, the port 7.06 / 6.76 / 6.59 s at
1 / 4 / 8 threads. Testing every face instead of the realm tree costs less than FreeSurfer's tree here.

The whole search (relay 75): testing every face's box at every patch (about 234,000 faces on ds000005 lh, for each of
the search's thousands of patches) took 44 % of the port's time, and the distances 27 %: the port was slower than
FreeSurfer (292 s against about 197 s for FreeSurfer's own search on ds000005 lh, one thread). During a defect's
search only the defect's vertices move (a patch smooths and matches its inside vertices; the saved state puts them
back) and only the patch's faces (numbered from the face count before the patch) come and go. So the port keeps, per
defect (`DefectContext`), the box test of every face of no defect, border or hull vertex below that count, and their
distances when they cannot have changed (no face below the count holds a defect vertex; no patch face touches a fixed
face's corner, which would change its pseudo-normals or the faces across its edges; verbose below 3, so the
pseudo-normals' messages are never due), and adds the movable and the patch's faces on top. A voxel's distance is
the least over the faces that reach it whatever their order (a face is skipped only when it is farther; only a zero
distance's sign could follow the order, and no output reads it), so the result is the same: the search dump of
ds000005 lh identical before and after, in both modes, at 1 and 4 threads; 292 s -> 101 s.

Speed of the whole program (`validation/probes/fs-speed/time_steps.py`, recon-all's call on ds000005 sub-01 classic
rh, FreeSurfer's program and the port alternating, 3 rounds, medians; beside: this relay's replays (2 processes), the
other tracks' relays, load 10 to 17; 8 threads after the replays): FreeSurfer 113.0 / 64.8 / 54.5 s, the port
**61.8 / 55.6 / 43.7 s** at 1 / 4 / 8 threads. The replays' own times (one thread, 36 recorded steps): the port 1.7 to 2.4 times as fast
as the recorded FreeSurfer runs. Memory (ds000005 rh): the port 429 MiB, FreeSurfer 698 MiB. At one thread, after the
caches, the distances are 28 % of the port's time and the retessellation's crossing tests (the `GreatArcSet` and
`edgesIntersect`) 28 %: the next speed work.

The search's draws, its patches' order and every message are FreeSurfer's. The whole program on the 36 recorded steps
(relay 75, `reproduce`, one thread, through the replay tool): **36 of 36 reproduced** (`?h.orig.premesh` and the three
defect files; the surface's provenance aside), the messages **36 of 36** the same as recon-all.log's (as multisets of
lines; paths, times and notices aside), 7,252 s in all against FreeSurfer's recorded 12,819 s. The default computes with
the C library's functions too (the user's decision of 2026-12-23) and gives FreeSurfer's files there. With `--rounding
exact` (the default until then: exactly rounded `logf`, `acosf`, `tanhf`, `exp`) the port follows FreeSurfer's search until a fitness differs in its last
bit, after which the search may keep another patch: the same surface as `reproduce` on 24 of 36 steps, another
retessellation on 12 (the vertex counts differ by 5 to 209 of 76,000 to 166,000: ds000005 v8 both hemispheres,
ds002422 classic lh in both of its runs, ds004173 classic lh in both, ds005003 v8 lh, ds005454's six steps but v8 lh).

## 6. The other searches and the division (relay 76)

- The program's default (the greedy search, then `-add`'s division of long edges at 12, 6, 3 and 1.5 mm) on the 36
  recorded steps' inputs (`validation/probes/fs-fix-topology/greedy.py`: each step's subject rebuilt, its five inputs
  copied, the recorded command without `-ga` run by the official program through the oracle-output cache and by the
  port): **36 of 36** with both streams the same (masked as the golden cases mask them) and the four outputs
  (`?h.orig.premesh` and the three defect files, provenance aside) equal in `reproduce`, and the four outputs equal in
  the default mode too (2026-12-22, `oracles/logs/fs-found-c-r76-greedy-all.log`). Times (one thread, beside this
  relay's replays and gates and the other tracks' relays): the port 989.8 s in all, FreeSurfer 1,248.5 s for the 35
  runs not served by the cache.
- Golden (`tests/mris_fix_topology_greedy_golden.rs`): the greedy search with `-noadd` gives the official program's
  outputs on the sphere with a handle; the default's division needs more vertices than the corrected surface has room
  for (half as many again as it keeps: `MRISremoveRippedSurfaceElements`' `MRISoverAlloc(1.5 n)`) and ends with
  `mrisDivideEdgeTopologically`'s `cheapAssert` (line 2277), as FreeSurfer's (status 139; larmorx's default 1, FS-03).
  FreeSurfer's `assertFailed` flushes standard output (diag.cpp 86); the port's did not, so a crash lost the assertion's
  lines: fixed in fs.core (`diag::assert_failed`).
- The extra cases (`prog.py --extra --compare`): 34, all the same as the official program (the 18 of relay 75; `-ga
  -add`; `-patches 0`; the greedy search with `-noadd` verbose, low verbose, with warnings, `-wi -suffix .g`,
  `-correct_defect 0`, `-int -smooth 1`; the random search with 0, 3, 2 (low verbose) and 1 (no volume term, seed 7)
  reorderings; `-variable 1` short, with `-patches 0`, recon-all's whole search low verbose, and the random search).
  The environment's cases (`env_cases.py`): `FS_DEBUG_PATCH=1`, `FS_DEBUG_PATCH=0 FS_DEBUG_PATCH_N=2`,
  `FREESURFER_intersectDefectEdges_stats` (genetic and greedy), `_old`, `_old` with `_new`: the same.
- `-ga -variable 1` on four recorded steps (`greedy.py --ga --args "-variable 1"`): the official build crashes on all
  four (FS-1574, FS-1575); the port's `reproduce` gives the same statuses and streams.
- The validation record (`docs/validation/freesurfer-mris-fix-topology.{json,md}`, from clean fb3c117b, the program as
  in batch 166): the 36 recorded steps replayed again on the merged build (batch 165's read): 36 reproduced, messages
  36 of 36, the default mode 24 of 36 the same surface; memory 430.1 / 428.5 MiB against FreeSurfer's 697.4; speed
  (recon-all's rh call on ds000005 classic, alternating, 3 rounds, medians, under load 15 to 20 beside four other
  agents' relays and the clean room's `mri_ca_register` speed run): FreeSurfer 127.7 / 71.9 / 66.4 s, the port 64.7 /
  56.5 / 51.6 s at 1 / 4 / 8 threads.

## 7. The saved files, the mappings and the snapshot (relay 77)

- **`-save`, `-movie`** (`validation/probes/fs-fix-topology/save_cases.py`): 27 cases of the official program and the
  port on the golden inputs, every file either side writes compared: 27 the same (up to 285 files in one run: recon-all's
  whole search with `-movie`). `savePatch` retessellates the patch again, but `retessellateDefect` sets only the lists and
  counts of the patch's `TP`: the fitness terms of its last scoring stay and `printDefectStatistics` prints them later,
  so the port keeps them across the saving. With a folder that does not exist every writer reports its failure and the
  search goes on unchanged. `-save` changes neither the corrected surface nor the defect files on these cases.
- **The orientation files** need orientation changes, which none of the 36 recorded steps has. The probe turns one
  face away from the defect inside out in the three input surfaces: `orientation_changes`, `orientation_changes2`,
  `new_sphere` and `borders` are then the official program's (genetic and random searches); the greedy search writes
  none, because `mrisOrientRetessellatedSurface` has just turned the face back.
- **`-mappings` never works in FreeSurfer 8.2.0.** The official build ends with a segmentation fault (status 139) on every
  input tried, with the genetic and the random search. gdb on the official binary puts it in
  `mrisFindOptimalDefectMapping`'s copy of the first border vertex: `v_dst->dist[m] = v_src->dist[m]` (10977) with
  `v_dst->dist` NULL, because the temporary surface's vertices never get distance lists. It is the first of three mistakes:
  1. the null distance lists (and `dist_orig`), which nothing reads afterwards;
  2. `v_dstt = &mris_src->vertices_topology[vno_dst]` (10893): the temporary surface's neighbour and face lists are
     written over the first vertices of the **source** surface;
  3. the planar mapping lays the defect's border on a circle in the order of `defect->edges`, which only
     `mrisSimplyConnectedDefect` makes, and that is compiled out (`FIND_ENCLOSING_LOOP` 0): there are no edges, every
     vertex maps to one point (`0, 0`) and all but one are discarded as degenerate.
  `build_mappings.sh` builds the program from the same source with 1 and 2 corrected (`oracles/freesurfer-8.2.0-probes/
  fs-fix-topology/mris_fix_topology_mappings`; without `-mappings` it gives the official result on the golden call): it
  ends normally but leaves a hole, Euler number 1 for 2, on each search tried (short and whole genetic, `-keep 1`,
  random), where the program without `-mappings` closes the surface. Correcting 3 would mean segmenting every defect
  differently (the enclosing loop adds vertices to it). So there is no result to correct to: larmorx's default ends with a
  clear error before the first search, and `reproduce` gives FreeSurfer's first search and status 139 (five cases of
  `save_cases.py` and two recorded steps, ds000005 classic lh and ds000228 classic rh, `greedy.py --ga --args "-mappings
  1"`: exit status, streams and files the same).
- **The validation record** made again for the whole program (from clean 6857267c, the program built at 05fdcf5b): the 36
  recorded steps reproduced, messages 36 of 36, the default mode 24 of 36 the same surface; the default search on the same
  36 steps' inputs the same in both modes; memory 429.2 / 428.5 MiB against FreeSurfer's 697.5; speed (rh, ds000005 classic,
  alternating, 3 rounds, medians, load 20 to 27 beside the other relays): FreeSurfer 121.4 / 69.0 / 68.8 s, the port
  68.6 / 57.5 / 60.8 s at 1 / 4 / 8 threads. The port gains nothing from 4 to 8 threads: only the volume term's
  distances run on threads (section 5), the crossing tests of the retessellation do not.

## 8. The four behaviours of the genetic search measured (relays 80 and 81): kept

FS-1563, FS-1564, FS-1567 and FS-1568 shape every recon-all run, and nobody could say whether correcting them helps (rule D). Measured with
a build in which each can be corrected (`validation/probes/fs-fix-topology/rule_d.py`): recon-all's recorded calls on 24 hemispheres
(six heads, both streams), each defect's best patch compared with the one FreeSurfer's behaviour finds with the recorded seed (1234). The fitness is a
log-likelihood (higher is better; from -66 to -116 for nine defects in ten here); `p`: how likely so uneven a split is by chance. Of the 764 defects 15 are left
out: no search found an acceptable patch for them, whatever was corrected.

| Corrected | Seed | Hemispheres | Defects | Better | Worse | Same | p | Mean difference (its error) | Median size |
|---|---|---|---|---|---|---|---|---|---|
| all four | 1234 | 24 | 749 | 359 | 380 | 10 | 0.46 | -0.002 (0.066) | 0.494 |
| FS-1563 (the full mean) | 1234 | 24 | 749 | 345 | 395 | 9 | 0.07 | -0.119 (0.070) | 0.472 |
| FS-1564 (weights relative to the best) | 1234 | 24 | 749 | 361 | 352 | 36 | 0.76 | +0.022 (0.065) | 0.402 |
| FS-1567 (the unused vertices counted) | 1234 | 24 | 749 | 0 | 0 | 749 | 1.00 | +0.000 (0.000) | 0.000 |
| FS-1568 (the fitness compared) | 1234 | 24 | 749 | 194 | 187 | 368 | 0.76 | +0.054 (0.043) | 0.013 |
| nothing: FreeSurfer, another seed | 1235 | 24 | 749 | 370 | 345 | 34 | 0.37 | +0.121 (0.061) | 0.428 |
| all four | 1235 | 24 | 749 | 329 | 410 | 10 | 0.00 | -0.071 (0.064) | 0.464 |
| nothing: FreeSurfer, another seed | 1236 | 24 | 749 | 362 | 364 | 23 | 0.97 | +0.099 (0.067) | 0.421 |
| all four | 1236 | 24 | 749 | 333 | 408 | 8 | 0.01 | -0.099 (0.071) | 0.492 |

- **No correction finds better patches**, alone or together. One by one the mean differences are within twice their errors of 0; the four
  together find a worse patch more often with each of the three seeds (380 to 359, 410 to 329 and 408 to 333, each against seed 1234's
  uncorrected runs; the last two splits would come by chance less than once in a hundred times). FS-1567 changes no patch.
- What each correction does change is which patch is found, by about as much as another seed does or less: FreeSurfer's own search
  with seeds 1235 and 1236 differs by 0.43 and 0.42 in the middle, and comes out 0.12 and 0.10 better on average by chance alone.
- So the four stay FreeSurfer's in both modes (rule C). Every run's numbers: `validation/probes/fs-fix-topology/rule-d.jsonl`.

## 9. FS-627 measured (relay 83): kept

FS-627 (`mrisComputeNormalDotDistribution`): the distribution that a patch's edges are compared with, how far each neighbour lies along a
vertex' normal over the whole surface, is made of `dx nx + dy ny dz nz` where the sum of three products is meant; the patch's own edges are
measured with the right sum. Correcting it changes the fitness itself (one of its five terms), so two searches cannot be compared by their
fitness, as section 8 does; they are compared by the other four terms of the patch each one keeps (`validation/probes/fs-fix-topology/rule_d.py
--terms`): recon-all's recorded calls on 16 hemispheres (four heads, both streams), 345 defects, the recorded seed.

| Corrected | Term | Better | Worse | Same | p | Mean difference (its error) |
|---|---|---|---|---|---|---|
| FS-627 | the four together | 150 | 185 | 10 | 0.06 | +0.009 (0.071) |
| FS-627 | the image at the faces | 169 | 166 | 10 | 0.91 | +0.000 (0.018) |
| FS-627 | the image at the vertices | 164 | 171 | 10 | 0.74 | +0.007 (0.013) |
| FS-627 | the image in the volume | 115 | 166 | 64 | 0.00 | -0.006 (0.006) |
| FS-627 | the curvatures | 181 | 152 | 12 | 0.12 | +0.063 (0.033) |
| nothing: FreeSurfer, seed 1235 | the four together | 166 | 165 | 14 | 1.00 | +0.020 (0.082) |

- **The correction finds no better patches**: together the four terms are worse more often than better (185 to 150) and 0.01 better on average, an eighth
  of the error. The curvatures gain a little (+0.06, two errors), the image in the volume loses more often than it gains. Another seed moves the terms as much.
- Every hemisphere's surface changes, as with another seed: the patches that are found are others, not better ones.
- So FreeSurfer's formula stays in both modes (rule C). Every run's numbers: `validation/probes/fs-fix-topology/rule-d-627.jsonl`.

## 10. The faces that cut each other (FS-1756; relay 84): taken out of the file by default

After the last defect the program holds the inflated positions, and `MRISremoveIntersections` works on those; the original positions, the ones
it writes, are put back afterwards. So `terminating search with 0 intersecting` says nothing of the file. By default the port puts the original
positions back first, removes, and keeps the result (`main.rs`; before `-add`'s division of long edges); `reproduce` is FreeSurfer's order, and a
count of the written surface's crossing faces in its notice.

- **What the files hold.** The 26 recorded surfaces with inputs of their own (seven heads, both streams): 11 to 1,418 faces that cut others, 89 in the
  middle. (Track E counted pairs of faces, 14 to 754.)
- **The default's file is the one that FreeSurfer's own `mris_remove_intersection` makes of FreeSurfer's file** in 38 of 38 recorded steps: the same faces,
  every position within 0.0001 mm (`validation/probes/fs-fix-topology/crossings.py`; the last bits differ because a vertex's neighbours stand in another
  order in a surface that was read from a file, and are summed in it). 26 to 2,020 vertices of about 120,000 move, by 0.4 to 1.2 mm in the middle.
- **FreeSurfer's method does not always succeed**: in 8 of the 26 files 10 to 142 faces still cut others when it gives up (18 files: none). They are
  fewer than before (ds002422 left: 352, then 103), and the worst spikes are gone: there the longest edge falls from 25.0 to 9.5 mm (its tip moves
  26.8 mm, the largest move of all) and the edges of more than 5 mm from 107 to 62; ds004173 left from 220 to 148.

**What is left of it at the end of a head** (three heads from `mri_fill` on, `mris_fix_topology` with this correction and every other program with
`reproduce`; `validation/investigations/freesurfer-whole-stream/`, `tree --fix`, `run --from-step 24`), each finished subject against the recording:

| | ds000005 | ds005454 | ds002422 |
|---|---|---|---|
| Faces that cut others, left and right: in `mris_fix_topology`'s file | 16 and 26, then 0 | 61 and 30, then 0 | 352 and 505, then 103 and 44 |
| ... in the finished white and outer surfaces | none before and after | none before and after | left: 27 and 22, **then none**; right: none |
| White surfaces' distance, mean | 0.029 and 0.032 mm | 0.029 and 0.029 mm | 0.082 and 0.064 mm |
| Outer surfaces' distance, mean | 0.055 and 0.060 mm | 0.054 and 0.056 mm | 0.077 and 0.069 mm |
| Structures' volumes, median and largest | 0.03, 0.5 % | 0.02, 0.7 % | 0.01, 1.0 % |
| Parcels' thickness (aparc), median | 0.011 mm | 0.016 mm (left) | 0.017 mm |
| Parcels' area (aparc), median | 0.9 % | 2.7 % (left) | 1.6 % |

- **On the head with the worst patches the correction mends the result**: FreeSurfer's finished left surfaces still cut themselves (27 faces of the white one,
  22 of the outer one), larmorx's do not. On the two others the finished surfaces hold no crossing either way.
- Elsewhere it changes no more than chance does: one voxel in a hundred of the T1w one unit up or down moves the surfaces by 0.07 to 0.13 mm. `mris_remesh`
  makes the whole surface anew from the file, so a few dozen vertices that moved give another set of triangles everywhere; that is most of the distance.
- ds005454's right hemisphere gets other parcels (entorhinal's area 3.5 times larger): `mris_register`'s rigid search ends at (7, -4, 21.5) degrees where the
  recorded run's ended at (-4, 1, 12). This hemisphere is known for its two outcomes: FreeSurfer's own program finds the first with three other seeds of
  `mris_sphere` (`fs-mris-register-another-minimum.md`), and its error is the smaller one (233,101 against 236,636). Not this correction's doing.
