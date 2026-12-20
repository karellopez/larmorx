# `mris_inflate` (FreeSurfer 8.2.0): behaviour spec

Status: complete for the replica's scope (queue item 3.4-16): the command line, the preparation, the inflation by
momentum steps with every weight its options reach, what it prints and writes, every message, the exit statuses, the
defects with their switches and the validation plan (§11). Four paths are not part of the replica yet and end with an
error naming them (§9): `-sphere` without `-explode`, `-explode`, `-lm` and `-curv`. Written by the replica's author
(track D, relay 69) as the spec writer: behaviour, maths, conventions and messages, for the clean room, which works
from this file, the library modules' specs and black-box runs of the official program only:

- `specs/freesurfer-surfio.md`: the surface read (§85, §86), the neighbourhood sizes and their distances (§88), the
  metric properties (§38) and storing them (§28), the averaging of positions (§18), the gradients' averaging
  (§104.1), the mean radius (§90), the coordinates' operations (centring, §8's table "move the origin"), the
  distances' storage (§15), the removal of ripped vertices (§144), the projection back onto a surface's kind (§154),
  a surface written by its name (§82), curvature files (§122), the Talairach matrix (§64), the command lines a
  surface keeps (§8);
- `specs/mris_smooth.md`: the momentum time step (§5, "The momentum time step", with §4 below's correction of its
  step length);
- `specs/freesurfer-core.md`: the version options, the help, the random seed, C's `atoi`/`atof`/`sscanf`, `nint`,
  the error messages and exit codes, the resource usage lines.

Conventions: as `specs/freesurfer-surfio.md` §1 (`float` arithmetic single precision with one rounding per operation
in the order written, ⊕ ⊖ ⊗ ⊘ in float, + - × / in double; sums from 0 in vertex or neighbour order; C's `printf`
conversions). "Prints" is standard output; "reports" is standard error. A vertex's 1-hop neighbours are the first
`vnum` entries of its neighbour list, all its neighbours in use the first `vtotal`. FZERO(x) is `|x| < 2^-23`
(FLT_EPSILON), DZERO(x) `|x| < 1e-15`. **(observed)** marks what runs of the official program showed.

## 1. The command line

`mris_inflate [options] <input surface> <output surface>`. The whole command line is kept for the output surface
(§8 of the surface spec), then the version options are handled (`--version` alone with nothing else: the version line
and status 0; `--all-info`). Options are read while the next argument starts with `-`; each is compared without case
after its first `-`, in this order (a value is the next argument):

| option | value | effect | message |
|---|---|---|---|
| `--help`, `--usage` | | the help (§12) printed, status 1 | |
| `--version` | | the version on standard error, status 1 | |
| `name` | text | the snapshots' and log's base name | reports `base name = <text>` |
| `rusage` | file | the resource usage also written to that file at the end; as the last argument the option keeps no file and the argument count then falls short (help, status 1) | |
| `explode` | stress (atof) | the exploding form (not ported, §9) | prints `exploding with stress threshold %2.3f` |
| `sulc` | text | the sulcal depth's name (default `sulc`) | reports `sulc name = <text>` |
| `angle` | float (`sscanf %f`: unchanged when no number) | the angle weight (SSE only, §5) | reports `l_angle = %2.3f` |
| `sphere` | weight (atof) | the sphere weight; also the sphere's radius 128 | reports `l_sphere = %2.3f` |
| `area` | float (`sscanf %f`) | the negative-area weight (SSE only) | reports `l_area = %2.3f` |
| `dist` | float (`sscanf %f`) | the distance weight (default 0.1) | reports `l_dist = %2.3f` |
| `curv` | weight (atof) | the curvature weight (not ported, §9) | reports `l_curv = %2.3f` |
| `lh`, `rh` | | the surface's hemisphere set after the read (left 0, right 1) | |
| `threads` | `sscanf %d` | the threads of the run (no output change, §8) | |
| `save-sulc` | | the sulcal depth written (the default) | |
| `mm` | | the sulcal depth not made zero-mean (nothing else changes) | prints `computing sulc as mm between inflated and white surfaces projected onto white normal` |
| `scale_brain`, `scale` | atoi | 0: no rescaling at the end (§6) | prints `scaling brain after inflation` or `not scaling brain after inflation` |
| `no-save-sulc` | | the sulcal depth not written | |
| `spring` | weight (atof) | the spring weight | reports `l_spring = %2.3f` |
| `nspring` | weight | the normal spring weight | reports `l_nspring = %2.3f` |
| `tspring` | weight | the tangential spring weight | reports `l_tspring = %2.3f` |
| `spring_norm` | weight | the normalized spring weight (default 1) | reports `l_spring_norm = %2.3f` |
| `tol` | atof | the tolerance (unused by the steps) | reports `tol = %2.2e` |
| `hvariable` | | a flag (no effect) | reports `variable Hdesired to drive integration` |
| `lm` | | line minimization (not ported, §9) | reports `integrating with line minimization` |
| `dt` | atof | the time step (default 0.9); the momentum integration | reports `momentum with dt = %2.2f` |
| `avgs` | atoi | positions averaged that many times before the inflation (default 0) | reports `smoothing surface for <n> iterations before inflating` |
| `nbrs` | atoi | the neighbourhood size (default 2) | reports `setting neighborhood size to <n>` |
| `error_ratio`, `dt_inc`, `dt_dec` | atof | kept, unused by the momentum steps | reports `error_ratio=%2.3f`, `dt_increase=%2.3f`, `dt_decrease=%2.3f` |
| `seed` | atol | the random seed (no output change) | reports `setting seed for random number generator to <atoi>` |
| first letter `T` | | the surface moved to Talairach space before the inflation (nothing without a Talairach transform) | reports `applying talairach transform to brain before inflation` |
| first letter `S` | weight (atof) | the spring weight | reports `l_spring = %2.3f` |
| first letter `M` | atof | the momentum (default 0.9) | reports `momentum = %2.2f` |
| first letter `F` | atof | the target height (default 0.015) | reports `desired rms height = %2.9f` |
| first letter `B` | atof | a base step scale (no effect on the momentum steps) | |
| first letter `V` | atoi | the diagnostic vertex (§7) | |
| first letter `E` | atof | epsilon (unused) | reports `using epsilon=%2.4f` |
| first letter `W` | `sscanf %d` | snapshots every n steps and the diagnostic write bit (§7) | reports `write iterations = <n>` |
| first letter `A` | `sscanf %d` | the starting number of gradient averages (default 16) | reports `n_averages = <n>` |
| first letter `N` | `sscanf %d` | the steps per pass (default 10) | reports `niterations = <n>` |
| anything else (`H`, `?`, `U`, `-` alone) | | the help printed, status 1 | |

An option that takes a value but is the last argument is FS-1305 (§10). Fewer than two arguments after the options:
the help printed, status 1. The base name, when `-name` was not given: the output's file name (after its last `/`)
from its first `.` on, without the dot; `inflated` when it has no dot. Without the sulcal depth: prints `Not saving
sulc`.

## 2. The read and the preparation

Prints `Reading <input>`. The surface is read (§85 with the tkregister conversion); when it cannot be: reports
`mris_inflate: could not read surface file <input>` and ends with status 255 (the read's own messages first). The
hemisphere set by `-lh`/`-rh`. When the surface's volume geometry has a voxel width `xsize` with `0 < xsize < 0.8`,
the steps per pass become `nint((float)n ⊘ xsize)` and it prints `resetting # of iterations to <n> for highres
volume`. The command line is added to the surface. With `-T` the Talairach move (§64). Reports `avg radius = %2.1f
mm, total surface area = %2.0f mm^2` (the mean radius of §90 as a float, the surface's total area). Then, in order:
the neighbourhood size set to `nbrs` hops with its distances (§88); the current positions kept as the white ones;
the normals computed (§38's normals) and kept as the white normals; the metric properties stored (§28); the
positions averaged `avgs` times (§18; 0 changes nothing); the brain's area rescaled to its original area (§28's
"rescale": positions scaled by `sqrt(orig_area ⊘ (total_area ⊕ neg_area))`, then the metric properties).

## 3. The inflation

When the sphere weight is 0, or with `-explode`: the inflation below; otherwise §9.

1. A quadrangle file's triangle links are removed (§144). With the diagnostic write bit (§7) the log is opened and
   written; the metric properties (§38); with snapshots asked and the write bit, snapshot 0 (§7).
2. The current positions become the original ones (the original distances freed first) and the original distances
   are computed for the current neighbourhood (§88's distances on the original positions).
3. The SSE (§5; its value is not used) and the RMS height `H` (§4).
4. Prints `\rstep 000: RMS=%2.3f (target=%2.3f)   ` (H, the target; no line end). The curvature of every unripped
   vertex is set to 0: it accumulates the sulcal depth.
5. Passes: `a` from the starting averages (16) down by integer halves to 0 (no pass when it starts below 0). The
   distance weight of the pass is `w = (float)(w0 × sqrt(a))` with `w0` the given weight. Each pass runs up to `N`
   steps (default 10, the count numbered on from the previous pass: step `t` = the steps so far). Each step:
   1. the positions kept in the vertices' temporary slots; each vertex's "old rip flag" set to its rip flag; the
      ripped vertices' faces removed (§144; with no ripped vertex nothing changes);
   2. the gradient `d` cleared;
   3. the distance term (§4) with weight `w`;
   4. the gradient averaged `a` times (§104.1);
   5. the normal spring, tangential spring and spring terms (§4), each only when its weight is not 0;
   6. the normalized spring term (§4) with its weight (when not 0);
   7. a momentum time step (`specs/mris_smooth.md` §5 with `dt` 0.9, the momentum 0.9, averages 0: `Δ = dt`; the step's
      length is `sqrtf` of the float dot product, widened to double before the 1 mm limit: §4);
   8. each unripped vertex's curvature `c ⊕ (o · n)` (the step `o` dotted with its normal in float, added in float);
   9. the metric properties (§38); the SSE (§5); the RMS height `H`;
   10. every 5th step (`(t + 1) mod 5 = 0`): prints `\rstep %03d: RMS=%2.3f (target=%2.3f)   ` (t + 1, H, target);
   11. with snapshots asked and the write bit, every `W`-th step a snapshot;
   12. the pass ends early when `H` < the target.
   After a pass the steps so far are kept; the passes end after the pass with `a = 0` or when `H` < the target.
6. Prints `\ninflation complete.` and a line end. The log is closed.

## 4. The terms and the measures

Scales (METRIC_SCALE): the **distance scale** `s` is 1 for a patch; for a sphere or a parameterized sphere
`sqrtf(orig_area ⊘ total_area)`; otherwise `sqrtf(orig_area ⊘ (total_area ⊖ neg_area))` while `neg_area < total_area`,
else `sqrtf(orig_area ⊘ total_area)`. The **spring scale** `k` is 1 for a patch, else `sqrtf(orig_area ⊘ total_area)`.

**The distance term** (weight `w`, float; nothing when DZERO(w)). Each unripped vertex with `vtotal > 0`, with its
normal `n`: `δ = 0` (three floats); for each neighbour `j` in its first `vtotal` (in list order) that is not ripped:
`d0 = dist_orig[j] ⊘ s` (0 ⊘ s when the vertex has no original distances), `e = dist[j] ⊖ d0`; `y = p_j ⊖ p` per
axis; when DZERO of `(y.x ⊗ y.x ⊕ y.y ⊗ y.y) ⊕ y.z ⊗ y.z` the neighbour is skipped; else `l = sqrtf` of that sum,
`y = y ⊗ (FZERO(l) ? 1 : 1 ⊘ l)`, `y = y ⊗ e`, `δ = y ⊕ δ`. Then `δ = δ ⊗ (1 ⊘ avg_nbrs)` (the reciprocal in float);
`c = (n.x ⊗ δ.x ⊕ n.y ⊗ δ.y) ⊕ n.z ⊗ δ.z`; `δ = δ ⊕ (n ⊗ (-c))`; the gradient `d = d ⊕ (w ⊗ δ)`. No vertex's term
depends on another's gradient: the vertices may be done in any order or at once. Missing current or original
distances are computed only when the variable `FREESURFER_fix_mrisComputeDistanceTerm` is set (otherwise read as
absent). With the environment's `VDIAG1` and `VDIAG2` (atoi) a vertex that is one of them prints, for its neighbour
that is the other, `nbr <j> (<neighbour %06d>) @ (%2.2f, %2.2f, %2.2f), d0 %2.2f, dt %2.2f, delta %2.3f` and on a new
line `\ty=%2.3f, %2.3f, %2.3f)` (the scaled `y`). The diagnostic vertex `g` and the vertex `VDIAG1` print `v <vno>,
distance term: (%2.3f, %2.3f, %2.3f)` (the gradient after the term); with `DIAG_SHOW`, first `total delta=(%2.3f,
%2.3f, %2.3f)` (δ before the normal is taken out). The diagnostic vertex also writes `v<g>_dist_<call %04d>.log` in
the current folder (the call counted from 0 over the run), one line per neighbour `<i %03d>: <vno %05d>, <dist_orig
%f>   <dist %f>   <dist ⊖ dist_orig ⊘ s %f>`.

**The normalized spring term** (weight `l`, double; nothing when FZERO(l)): `N` = the unripped vertices' count. For
each unripped vertex with unripped 1-hop neighbours (in vertex order): `σ` = the sum of `p_j ⊖ p` over them (float,
neighbour by neighbour), times `k ⊘ count` (float); `dot += l × ((n.x ⊗ σ.x ⊕ n.y ⊗ σ.y) ⊕ n.z ⊗ σ.z)` (double); `d
= (float)(d + l × σ)`; the diagnostic vertex prints `v <vno> spring norm term: (%2.3f, %2.3f, %2.3f)` (`l × σ`). Then
`m = (float)(dot / N)` and every unripped vertex `d = d ⊖ m ⊗ n`.

**The spring term** (weight `l`; nothing when FZERO(l)): each unripped vertex that is not a border vertex with a
non-negative area flag (in vertex order): σ as above (no scale), when there are unripped neighbours `σ = (k ⊗ σ) ⊘
count`; `σ = (float)(σ × l)`; `d = d ⊕ σ`; the diagnostic vertex prints `v <vno> spring term:         (%2.3f, %2.3f,
%2.3f)`.

**The normal spring term** (weight `l`; nothing when FZERO(l)): each unripped vertex (border ones too): the mean
offset `μ = σ ⊘ count` (σ itself without neighbours), `c = (μ.x ⊗ n.x ⊕ μ.y ⊗ n.y) ⊕ μ.z ⊗ n.z`, `d = d ⊕ (float)((l ×
c) × n)`.

**The tangential spring term** (weight `l`; nothing when FZERO(l)): each unripped vertex that is not a border vertex
with a non-negative area flag: μ and c as above, `d = d ⊕ (float)(l × (μ ⊖ c ⊗ n))`.

**The RMS height** `H`: 0 for a plane; otherwise the tangent planes are recomputed (their values are not used here),
then over every unripped vertex and every unripped neighbour among its first `vtotal`: `x = p_j ⊖ p` (float, widened),
`D = (x.x×x.x + x.y×x.y) + x.z×x.z`, skipped when FZERO(D); `t = x.x×n.x + x.y×n.y + x.z×n.z`; `S = t×t/D + S`; `H =
sqrt(S / count)` (0/0 is NaN).

**The step length** (correcting `specs/mris_smooth.md` §5): `sqrtf(o.x ⊗ o.x ⊕ o.y ⊗ o.y ⊕ o.z ⊗ o.z)` in float,
then widened; above 1 the step is multiplied by `1 / length` (double, stored as float). Only steps longer than 1 mm
show the difference **(observed: fsaverage5's `lh.white`, whose steps reach the limit)**.

## 5. The SSE (sum of squared errors)

Its value is not used by the momentum steps; what is observable: its messages, its exit and the `FREESURFER_logSSE`
lines.

- With a nonzero angle, area or (positive) area weight, over the unripped faces: `δ = a_s × area − orig_area`
  (double; `a_s` = 1 for a patch or a surface marked "no scale", else `orig_area ⊘ total_area`), squared into the area
  sum and, for a negative area, the negative-area sum; each angle's difference to its original angle (the angle
  difference of the core spec, float) squared into the angle sum unless the angle is non-negative. When the area or
  angle sum is not finite after a face: the error message `sse not finite at face <fno>!` (its format's own line end kept, core
  spec), status 252 (ERROR_BADPARM, -4).
- **The distance error** (when the distance weight is not DZERO): missing distances are computed only with
  `FREESURFER_fix_mrisComputeDistanceError` set. Its scale: 1 for a patch, `sqrtf(orig_area ⊘ total_area)` for a
  parameterized sphere, else as the distance scale above. Over the unripped vertices and their unripped neighbours
  among the first `vtotal`, skipping original distances of 10^6 or more: `δ = scale × dist − dist_orig` (double),
  `δ×δ` summed per vertex, the vertex sums summed. An original distance that is DZERO counts; while the count before
  this one is above the allowance (`(int)((float)nvertices ⊗ avg_nbrs × 0.001)`, × 0.01 for a sphere or a
  parameterized sphere) it reports `v[<vno>]->dist_orig[<j>] = %f!!!!, count_dist_orig_zeros:<count>`; after more
  than 100 such reports: `>>> dump of head zeroes ` then up to 31 lines listing zero original distances (FS-1303) and
  the end: the error message `mrisComputeDistanceError: Too many errors!` (its own line end kept), status 249
  (ERROR_BADLOOP, -7).
- The spring energy (spring weight not DZERO): over the unripped vertices, `a_e ×` the sum of `dist[j] ⊗ dist[j]`
  over the first `vnum` (`a_e` = 1 for a patch, else `orig_area ⊘ total_area`); the tangential spring energy
  (tangential weight not DZERO): over the unripped vertices and all their first `vnum` neighbours, the squared length
  (float) of the offset less its normal component, times `a_e`.
- The total: `0 + l_parea×area + l_area×neg + l_dist×dist + l_spring×spring + l_tspring×tspring` (double, this
  order).
- **`FREESURFER_logSSE`** (looked at once, at the first call of the run): every call prints `logSSE:<call> ` (from 1);
  with a nonzero distance weight ` dist_avail:%f` (1 or 0), for vertex 0's first `vtotal` neighbours ` dist_n:%f` and
  ` dist_orig_n:%f`, then ` mris->patch:%f`, ` mris->status:%f`, ` mris->orig_area:%f`, ` mris->total_area:%f`,
  ` mris->neg_area:%f`; then for each weighted term that is not 0 `new <name> : %f ` (names `sse_area`,
  `sse_neg_area`, `sse_dist`, `sse_spring`, `sse_tspring`) and `new sum = %f `.

## 6. The end

Reports `writing inflated surface to <output>`. The surface centred (moved so that its bounding box's centre is at 0)
and, unless `-scale 0`, its area rescaled as in §2; written to the output (§82). Unless `-mm`, the curvature made
zero-mean over the unripped vertices. Unless the sulcal depth is off: the name `<folder of the output>/<lh or
rh>.<sulc>` (`lh` for a left hemisphere, `rh` for anything else; the folder `.` for a bare name), cut at 1,023 bytes
with `main: Truncation on line 245` reported; reports `writing sulcal depths to <name>`; the curvature written there
(§122). Else prints `Not saving sulc`. Prints the resource usage, 16 lines `mris_inflate <field> <value>` (core
spec), and writes them to the `-rusage` file; reports `inflation took %2.1f minutes`; status 0.

## 7. Diagnostics

- The diagnostic vertex `g` (`-v`): the terms' lines above, the momentum step's `moving v ...` lines (mris_smooth's
  spec §5) and the gradients' averaging lines (§104.1).
- The write bit (`-w n`): the log `<base name>.out` in the current folder (`w`, or appended when the step count is
  not 0), opened before the inflation; when it cannot be opened, reports `<file>:<line> Error opening parms.fp using
  filename <name> mode <w|a>` and ends with status 1. The log: `tol=%2.1e, sigma=%2.1f, host=%5.5s, nav=<a>,
  nbrs=<nsize>` (host: `$HOST` or `unknown`), `, l_<name>=%2.3f` for each nonzero weight, a line end, `mom=%2.2f,
  dt=%2.2f`, `desired rms height=%2.3f` (no line end), then at the first log of the run 23 lines of settings and an
  empty line; `000: dt: 0.0000, rms height=%2.3f, avgs=<a>` (no line end) and every 5th step `<t %03d>: dt: %2.4f, rms
  height=%2.3f, avgs=<a>, l_dist=%2.2f`. Snapshots: `<folder of the input's name>/<lh|rh|both|unknown>.<base
  name><t %04d>` (with `.geo` in the base, `<base before .geo><t %04d>.geo`), each name cut at 1,023 bytes with
  `mrisWriteSnapshot: Truncation on line <n>`; the surface written there.
- `DIAG_SHOW` (from the diagnostic environment only): the log's parameters on standard error, the progress lines as
  `<t %03d>: dt: %2.4f, rms height=%2.3f, avgs=<a>, l_dist=%2.2f`, `writing <name>` and `done.` around a snapshot.

## 8. Threads

The official program runs the distance term, the gradient averaging's passes and the metric properties on the run's
threads (`-threads n` or larmorx's thread count), the other steps on one. Each vertex's value in those steps reads
only values that step does not write, and every sum whose order changes its bits is taken in the one-thread order, so
the outputs are the same for any thread count **(observed: the official program's recorded runs at 1 and 4 threads
give the same files; the replica's at 1, 6 and 8)**. An implementation may run any step on threads under the same
condition.

## 9. Not ported yet

`-sphere w` with a nonzero `w` and no `-explode` (the inflation to a sphere), `-explode` (the exploding form with its
patch), `-lm` (line minimization) and `-curv` (the quadratic curvature term): the port reports
`MRISinflateBrain: <what> is not ported yet (larmorx)` (or `mris_inflate: -sphere (MRISinflateToSphere) is not ported
yet (larmorx)`) and ends with status 252.

## 10. The defects (`larmorx_core::defects`)

- **FS-1305** (rule A for a crash): an option that needs a value given as the last argument: the official program
  reads past its arguments and crashes (signal 11; what it had printed is lost). Default: reports `mris_inflate:
  option <opt> needs a value`, the help, status 1. `reproduce`: status 139, standard output lost but for full
  4,096-byte blocks.
- **FS-1303** (rule A): the list printed before `mrisComputeDistanceError: Too many errors!` names, for every vertex,
  the entry at the position of the distance that failed rather than its own (and reads past the end of a shorter
  list). Default: each vertex's own zero distances; `reproduce`: the official positions, a position past a vertex's
  list read as no zero distance.
- **FS-134**: an output name of 1,024 bytes or more (its folder is copied past a 1,024-byte buffer): taken whole.
- **FS-01** (every error message): the official build ends error messages without a NUL byte before the newline (core
  spec).

## 11. What a run leaves

The output surface; unless `-no-save-sulc`, the sulcal depth file; with `-rusage` that file; with `-v g` the
distance logs; with `-w n` the log and the snapshots.

## 12. Validation plan (for the clean room)

Black-box, against the official program (never with an option starting with `-v` or `-w`, and never with `DIAG` in the
environment: its licence check prints the licence file from a diagnostic level of 1):

1. recon-all's four calls per run on the recorded heads (`-no-save-sulc ../surf/?h.smoothwm.nofix
   ../surf/?h.inflated.nofix`, `../surf/?h.smoothwm ../surf/?h.inflated`): every output file the same, provenance
   aside (the creation stamp and the command lines). The replica reproduces all 48 recorded calls of the 12 runs in
   both modes.
2. fsaverage5's `lh.white` (10,242 vertices; its steps reach the 1 mm limit, which tests §4's step length) with every
   option of §1 that changes a number: `-n`, `-a` (0, -1, 4), `-f`, `-dist` (also a non-number), `-spring`, `-s`,
   `-nspring`, `-tspring`, `-spring_norm` (0.5, 0), `-dt`, `-m`, `-b`, `-e`, `-tol`, `-error_ratio`, `-dt_inc`,
   `-dt_dec`, `-hvariable`, `-angle`, `-area`, `-avgs`, `-nbrs` (1, 3), `-sulc`, `-name`, `-scale 0`, `-scale_brain`,
   `-mm`, `-save-sulc`, `-T`, `-threads`, `-seed`, `-rusage` (also last), `-lh`, `-rh`, an output in a subfolder, a
   surface named without a hemisphere; the help (`--help`, `-u`, `-h`, `-?`, an unknown option, `-` alone), the
   version, missing values, a missing input, one run with `FREESURFER_logSSE=1` (§5). Streams compared with the resource usage's values and the minutes
   masked. The replica gives the same exit statuses, streams and files in all 51 cases.
3. The golden cases (a small closed surface made with integer arithmetic, `tests/mris_inflate_golden.rs`): the official
   program's hash equals the replica's `reproduce` hash.

## 13. The help text **(observed)**

```
				Help

NAME
	mris_inflate - inflate cortical surface

SYNOPSIS
	mris_inflate [<options>] insurfacefile outsurfacefile

DESCRIPTION
	This program will inflate a cortical surface.

POSITIONAL ARGUMENTS
	insurfacefile
		input surface file

	outsurfacefile
		output surface file 

REQUIRED FLAGGED ARGUMENTS
	None

OPTIONAL FLAGGED ARGUMENTS
	-n <# of iterations>
		set the maximum # of iterations (default = 10)

	-w <# of iterations>
		write out a snapshot of the inflation every #th time step.

	-dist <distance coefficient>
		specify the relative strength of the metric preserving term in
		the cost functional versus the smoothing term (default = 
		0.100000).

	-no-save-sulc
		do not save ?h.sulc

	-sulc sulcname
		save to ?h.sulcname

	-mm
		compute sulc in mm without zero meaning or scaling

	-scale 0/1
		disable or enable scaling of inflated brain

	-lh, -rh
		Override hemi spec in input file (good for topofit)

	-threads nthreads
		Specify number of threads to use for parallel

OUTPUTS
	outsurfacefile
		output surface file

REPORTING
	Report bugs to <freesurfer@nmr.mgh.harvard.edu>
```
