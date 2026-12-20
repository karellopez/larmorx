# FreeSurfer's `mris_remesh`: findings of the replica (track C, relay 71)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived: names FreeSurfer's functions, files and tables). The
behaviour is in `specs/mris_remesh.md`.

The program (`mris_remesh/mris_remesh.cpp`, 105 lines) and its `Remesher` (`mris_remesh/remesher.cpp` 2,253 lines,
`remesher.h` 355) are ported in `crates-freesurfer/larmorx-freesurfer-topology/src/mris_remesh/`: `main.rs` (the
program and `Remesher::toSurface`) and `remesher.rs` (the remesher). The read, the metric properties, the topology,
the metadata copy, the quality statistics and the writer are fs.surf's; `MRISremoveIntersections` is fs.deform's.

## 1. How it runs

- FreeSurfer's `ArgumentParser` (`-i/--input`, `-o/--output` required; `--remesh`, `--nvert` (int), `--edge-len`
  (float), `--desired-face-area` (float), `--iters` (int, default 5)). `MRISread`; `MRIScomputeMetricProperties`; the
  `Remesher` built (its `init`: free vertices removed, `createVtoT`, `createEdges`, `createVBoundary`,
  `createQualities`) BEFORE the check of the number of targets, so a non-manifold message precedes `must only specify
  one remeshing target`.
- `--remesh`: `remeshBK(iters)` with `l = -1`: `adjusted l` = 0.8 times the average edge length. `--edge-len`:
  `remeshBK(iters, edgelength)` (a negative length is the same default: rule C, FreeSurfer's own sentinel). `--nvert`
  and `--desired-face-area`: `remeshBKV(iters, n)`. `iters` is passed to an `unsigned int` (a negative count is about
  4 billion iterations: never run in a test).
- `remeshBK`: per iteration, `insertVerticesOnLongEdgesQueue(l*4/3)` until a pass splits none, `init`,
  `contractShortEdgesQueue(l*4/5)` until a pass contracts none (each pass ends with `rmTrias(true)`, so `init`),
  `tangentialSmoothing(2, true)`; then `init`, `checkStructure` (a failure: `exit(<test number>)`, silent), the
  qualities' line. `remeshBKV`: the same with per-iteration targets (`targetn`, `targetl` interpolated between the
  input's vertex count and average edge length and the target's count and `st`) and a cap on the contractions
  (`maxndown`), the last iteration capped at the exact count.
- `toSurface`: `MRISalloc`, `MRISsetXYZ` and `MRISsetOriginalXYZ` (the `double` points rounded to `float`),
  `mrisAttachFaceToVertices` per triangle (edges added as needed), `mrisCompleteTopology`,
  `MRIScomputeMetricProperties`. Then `MRIScopyMetadata(surf, remeshed)`, `MRISremoveIntersections(remeshed, 0)`, the
  ratio line (`printf %g`), `MRISedges`, `MRIScorners`, the face, edge and corner metrics,
  `MRISprettyPrintSurfQualityStats(stdout, ...)`, `MRISwrite` (answer ignored: FS-1522), both surfaces freed, `mris_remesh
  done`.
- `remesher.cpp` begins with `#undef NDEBUG`: its `assert`s are active in the official `-O3 -DNDEBUG` build (the
  binary holds their texts and `__PRETTY_FUNCTION__` names; `assert(vother != vnew)` in `replaceVertexInEdges` is
  missing from it: GCC proved it true after the `continue` above it). A failed one: glibc's `<prog>: <file>:<line>:
  <function>: Assertion `<test>' failed.` and `abort()` (glibc 2.35 does not flush standard output: what the C
  library holds is lost). The multi-line assertion in `mergeEdges` carries line 2034 (GCC 8 gives the line of the
  closing parenthesis, measured with Ubuntu's gcc-8 8.4.0).
- `contractEdge`'s flip test uses `cos(M_PI/3.0)` computed at run time (`-fno-builtin`): glibc gives
  0x1.0000000000001p-1, the correctly rounded value larmorx-core's `cos` gives (a unit test checks it).

## 2. The port

- Arithmetic: `Vector` and `Matrix` in `double`, each inline operator in its order (no contraction in GCC 8.4.0's
  x86-64 code without `-mfma`); `scalar * vect` is `vect * scalar`; `I - M` keeps `0 - x` for the off-diagonal terms.
- `SparseMatrix` (`std::list<entry>` rows kept sorted by `setVal`/`getRef`): sorted vectors, the same entries in the
  same order; `getRef` (the non-constant `operator()`) inserts a 0 entry when there is none, as FreeSurfer's does
  (only failure paths keep one). `getRow` in `replaceVertexInEdges` is a copy, as in FreeSurfer.
- The two `std::priority_queue<std::pair<double,int>>` (`std::less` for the long edges, `std::greater` for the short):
  libstdc++'s heap algorithms move for move. Each edge is queued at most once at a time, so keys are distinct and any
  heap pops them in the same order, except for NaN lengths, where the exact algorithm decides.
- Tables of fixed size (`tria`, `t_to_e`: three entries; `e_to_v`: two) keep their entries on `clear` (FreeSurfer's
  vectors keep their memory); `e_to_t` keeps two triangles in place and the rest beside them.
- `createVtoT`'s search of the vertex's list for the triangle looks only at the list's last entry: triangles are added
  in increasing order, so the triangle can only be the last (the same answer).
- Not translated (no path of the program reaches them): `makeRidge` (`ridge` is never true), `get1Ring`'s ordered
  form, `contractShortEdges`, `insertVerticesOnLongEdges`, and every `verbose > 0` message (`verbose` stays 0). The
  qualities' vector is not kept (only its worst and average are read).
- `get1Ring` of a vertex with no entry reads `ret[0]` of an empty vector (a null pointer): status 139 in both modes
  (unreachable: every point is in a triangle after `init`).

## 3. Defects (rules A to D; `larmorx_core::defects`)

- **FS-1520** (class a: abort): a failed `assert` of the remesher. Seen: `--nvert` whose target the contractions cannot
  reach (the golden case `--nvert 200 --iters 1` on the dented cube: `maxndown == 0` at line 517), `--nvert` with
  `--iters 0` (the loop never runs, `maxndown` stays -1). Rule B: by default the same message and status 1 (standard
  output passed on); `reproduce`: status 134, the C library's unwritten standard output lost.
- **FS-1521** (class a: undefined conversion): `--desired-face-area 0` (also a negative zero, NaN, or an area so small
  that the count passes 2^31): `int nverts = round(nvertices * decimationLevel)` converts infinity or an out-of-range
  value; x86-64 gives `INT_MIN`, printed as `target vertices = -2147483648`, then `Error: specify number of target
  vertices!` (status 1). Rule B: by default `error: --desired-face-area <a> gives a vertex count outside the int range`
  before the four lines (status 1); `reproduce`: FreeSurfer's lines. A negative area gives a negative count, FreeSurfer's
  own error (no defect).
- **FS-1522** (class c: status): `MRISwrite`'s answer ignored: an output into a missing folder ends with status 0 and
  `mris_remesh done`. Rule A: by default `error: could not write <out>` after the writer's messages, status 1;
  `reproduce`: FreeSurfer's end.
- Not a defect of this program: the cube with one unit square open is remeshed (the remesher skips border edges);
  `MRISedges` then stops at the border (`not enough faces`) and `MRIScorners` crashes on the missing edge numbers
  (status 139): fs.surf's FS-535 (by default its errors, the table's `DListStats() nlist = 0` (FS-536), the surface
  written, status 0).
- `--edge-len 0` asks for endless splitting (every edge is longer than 0): FreeSurfer runs until memory is exhausted.
  Not run (the memory rule); no switch added: the port behaves as FreeSurfer (to be decided by rule B in the program's
  completeness relay if a box measurement shows the official program's end).

## 4. Validation, speed and memory

- Replays: recon-all's 36 recorded steps (18 runs: the six heads' classic, one-thread classic and v8 streams, both
  hemispheres), both modes: 72 of 72 reproduced (only the creation stamp differs).
- Golden: 31 cases, the official program's value `58a649df...` equals the port's `reproduce` (31 of 31 case by
  case, `validation/probes/fs-remesh/prog.py --compare`); the default `fd4fc793...`.
- Speed (`validation/probes/fs-speed/time_steps.py`, recon-all's call on three runs, both hemispheres, FreeSurfer
  and the port alternating, 3 rounds, medians summed; `--upstream-defects fix`; beside: two other agents' relays and
  FreeSurfer runs, load 12 to 24): 1 thread FreeSurfer 217.0 s, port 102.7 s; 4 threads 201.2 s against 90.9 s; 8
  threads 175.4 s against 79.2 s (2.1 to 2.2 times faster; faster in every step). The remesher itself takes about 6 s of
  a ds004173 step's 39 s at one thread; the rest is `MRISremoveIntersections` (fs.deform, about 38 s there: its 100
  marking steps on a surface whose 156 intersections no smoothing removes), which is at FreeSurfer's speed; FreeSurfer's
  threads only shorten its read and metric properties.
- Memory (`tests/parity/test_memory_peak.py`, one thread): ds000005 lh 578 to 579 MiB against FreeSurfer's 642 MiB;
  ds004173 lh 559 MiB against 645 MiB.
