# FreeSurfer's `mris_fix_topology`: findings of the replica (track C, from relay 72)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived: names FreeSurfer's functions, files and lines). The
behaviour is in `specs/mris_fix_topology.md`.

The program (`mris_fix_topology/mris_fix_topology.cpp`, 891 lines) is ported in
`crates-freesurfer/larmorx-freesurfer-topology/src/mris_fix_topology/`; its library, `utils/mrisurf_defect.cpp`
(15,532 lines), in `crates-freesurfer/larmorx-freesurfer-defect/` (fs.defect), part by part in
`MRIScorrectTopology`'s call order (the plan: track C's NOTES, relay 72). recon-all runs it as `mris_fix_topology
-threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234
<subj> <hemi>` (with `-diagonly` when `FixDiagOnly` is set).

## 1. Where the port stands (relay 72)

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
- Not yet: the searches (`mrisComputeOptimalRetessellation` for `-ga`, `mrisComputeRandomRetessellation`,
  `mrisRetessellateDefect`), the patch fitness and its volume term (`mrisComputeDefectMRILogUnlikelihood` with its
  realm tree), the retessellation, the defect smoothing and matching, the end of the fixer and of `main`. A run
  without `-diagonly` ends after the corrected surface's first form with `mris_fix_topology: the retessellation of the
  defects is not ported yet` (status 1).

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

## 4. Defects (FS-1523 to FS-1528 so far)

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

## 5. Threads

`mrisTessellateDefect_wkr`'s edge loop is `if_ROMP(serial)`: serial at any thread count. The parallel loop of the
fixer is `mrisComputeDefectMRILogUnlikelihood_wkr`'s (`if_ROMP(shown_reproducible)`, with critical sections and a
per-thread pseudo-normal cache), not yet ported; recon-all passes `-threads 1` because the program's result changes
with the count (`scripts/recon-all` 3728-3731).
