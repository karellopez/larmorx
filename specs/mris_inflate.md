# `mris_inflate` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.4-16): the command line, the preparation, the inflation by momentum steps or by line
minimization with every weight its options reach (the curvature term included), the inflation to a sphere (§3b), the
exploding form (§9: it stops at its first step), what it prints and writes, every message, the exit statuses, the
defects with their switches and the validation plan (§12). Written by the replica's author (track D, relays 69 and
71) as the spec writer: behaviour, maths, conventions and messages, for the clean room, which works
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
| `--help`, `--usage` | | the help (§13) printed, status 1 | |
| `--version` | | the version on standard error, status 1 | |
| `name` | text | the snapshots' and log's base name | reports `base name = <text>` |
| `rusage` | file | the resource usage also written to that file at the end; as the last argument the option keeps no file and the argument count then falls short (help, status 1) | |
| `explode` | stress (atof) | the exploding form (§9) with that stress threshold | prints `exploding with stress threshold %2.3f` |
| `sulc` | text | the sulcal depth's name (default `sulc`) | reports `sulc name = <text>` |
| `angle` | float (`sscanf %f`: unchanged when no number) | the angle weight (SSE only, §5) | reports `l_angle = %2.3f` |
| `sphere` | weight (atof) | the sphere weight; also the sphere's radius `a` = 128; a nonzero weight without `-explode` inflates to a sphere (§3b) | reports `l_sphere = %2.3f` |
| `area` | float (`sscanf %f`) | the negative-area weight (SSE only) | reports `l_area = %2.3f` |
| `dist` | float (`sscanf %f`) | the distance weight (default 0.1) | reports `l_dist = %2.3f` |
| `curv` | weight (atof) | the curvature weight (§4's curvature term; §5) | reports `l_curv = %2.3f` |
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
| `tol` | atof | the tolerance (default 1e-4; only the inflation to a sphere reads it, §3b) | reports `tol = %2.2e` |
| `hvariable` | | a flag (no effect) | reports `variable Hdesired to drive integration` |
| `lm` | | the steps by line minimization (§4b) instead of momentum | reports `integrating with line minimization` |
| `dt` | atof | the time step (default 0.9; the momentum steps take it as a `float`); the momentum integration (undoes an earlier `-lm`) | reports `momentum with dt = %2.2f` |
| `avgs` | atoi | positions averaged that many times before the inflation (default 0) | reports `smoothing surface for <n> iterations before inflating` |
| `nbrs` | atoi | the neighbourhood size (default 2) | reports `setting neighborhood size to <n>` |
| `error_ratio`, `dt_inc`, `dt_dec` | atof | kept, unused by the momentum steps | reports `error_ratio=%2.3f`, `dt_increase=%2.3f`, `dt_decrease=%2.3f` |
| `seed` | atol | the random seed (no output change) | reports `setting seed for random number generator to <atoi>` |
| first letter `T` | | the surface moved to Talairach space before the inflation (nothing without a Talairach transform) | reports `applying talairach transform to brain before inflation` |
| first letter `S` | weight (atof) | the spring weight | reports `l_spring = %2.3f` |
| first letter `M` | atof | the momentum (default 0.9); the momentum integration (undoes an earlier `-lm`) | reports `momentum = %2.2f` (the double: `-m 0.595` shows `0.59` here, `0.60` in `mris_sphere` and `mris_register`: **observed**) |
| first letter `F` | atof | the target height (default 0.015) | reports `desired rms height = %2.9f` |
| first letter `B` | atof | a base step scale (no effect on the momentum steps) | |
| first letter `V` | atoi | the diagnostic vertex (§7) | |
| first letter `E` | atof | epsilon (unused) | reports `using epsilon=%2.4f` |
| first letter `W` | `sscanf %d` | snapshots every n steps and the diagnostic write bit (§7) | reports `write iterations = <n>` |
| first letter `A` | `sscanf %d` | the starting number of gradient averages (default 16) | reports `n_averages = <n>` |
| first letter `N` | `sscanf %d` | the steps per pass (default 10) | reports `niterations = <n>` |
| anything else (`H`, `?`, `U`, `-` alone) | | the help printed, status 1 | |

**Every weight an option gives is kept in single precision** and widened where it is used (`-spring 0.3` as a double moves 8,958 of 10,242 vertices: observed); the target height (`-f`) is a double. An option that takes a value but is the last argument is FS-1305 (§10; `-sulc` alone does not crash: `sulc name = (null)`, then the help, status 1: observed). Fewer than two arguments after the options:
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

With `-explode`, before the inflation: the surface is marked a patch (from here on every "for a patch" rule of the
library applies: the distance, spring and SSE scales are 1); the metric properties (§38); the second fundamental form
(§103); every unripped vertex's curvature set to its mean curvature (§102); the curvatures averaged 10 times (§116);
every vertex's `d` value set to its curvature (§134). Then the inflation of §3 (the sphere weight is then a term of
§3, not §3b).

## 3. The inflation

When the sphere weight is 0, or with `-explode`: the inflation below; otherwise the inflation to a sphere (§3b).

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
   1. the positions kept in the vertices' temporary slots; each vertex's "old rip flag" set to its rip flag; with
      `-explode` the tear (§4); the ripped vertices' faces removed (§144; with no ripped vertex nothing changes);
      with `-explode` the original area set to the current total and the renumbering without the ripped faces and
      vertices, which stops the run (§9);
   2. the gradient `d` cleared;
   3. the distance term (§4) with weight `w`; the sphere term (§4; only with `-explode` and a sphere weight, never
      reached: §9);
   4. the gradient averaged `a` times (§104.1);
   5. the normal spring and tangential spring terms (§4), the curvature term (§4), the spring term (§4), each only
      when its weight is not 0;
   6. the normalized spring term (§4) with its weight (when not 0);
   7. the integration step: a momentum time step (`specs/mris_smooth.md` §5 with `dt` 0.9 **as a `float`, widened to double: 0.89999997615814208984375** (**(observed)**: with a double 0.9 no file is FreeSurfer's), the momentum 0.9,
      averages 0: `Δ = dt`; the step's length is `sqrtf` of the float dot product, widened to double before the 1 mm
      limit: §4), or with `-lm` the line minimization (§4b, which does not touch the momentum `o`);
   8. each unripped vertex's curvature `c ⊕ (o · n)` (the momentum step `o` dotted with its normal in float, added in
      float; with `-lm` `o` stays 0, so the sulcal depth stays 0);
   9. the metric properties (§38); the SSE (§5); the RMS height `H`;
   10. every 5th step (`(t + 1) mod 5 = 0`): prints `\rstep %03d: RMS=%2.3f (target=%2.3f)   ` (t + 1, H, target);
   11. with snapshots asked and the write bit, every `W`-th step a snapshot;
   12. the pass ends early when `H` < the target.
   After a pass the steps so far are kept; the passes end after the pass with `a = 0` or when `H` < the target.
6. Prints `\ninflation complete.` and a line end. The log is closed.

## 3b. The inflation to a sphere (`-sphere w`, `w` not 0, without `-explode`)

1. Prints `Entering MRISinflateToSphere()`. A quadrangle file's triangle links are removed (§144). With the
   diagnostic write bit (§7) the log `<lh|rh>.<base name>.out` (`rh` for a right hemisphere, else `lh`; cut at 1,023
   bytes with `MRISinflateToSphere: Truncation on line 2980` reported) is opened (`w`, appended when the step count is
   not 0) and written as in §7. The metric properties (§38), stored as the reference (§28).
2. The **RMS radial error** `E = sqrt(S(1, a) / nvertices)` (double; `S` the sphere error of §5 with weight 1 and
   radius `a` = 128, divided by the vertex count, ripped ones included). Prints `inflating to sphere (rms error <
   %2.2f)` (`tol × a / 100`, double: 0.00 with the default 1e-4). With snapshots asked and the write bit, snapshot 0.
   The SSE (§5; its value is not used).
3. When the step count is 0: prints `000: dt: 0.0000, rms radial error=%2.3f, avgs=<a>` (E as a float; in the log
   with E as a double) and every unripped vertex's curvature set to 0.
4. Passes: `a` from the starting averages (16) down by integer quarters (16, 4, 1, 0; no pass when it starts below 0).
   For each: the time step `dt = (float)(sqrtf((float)a) ⊕ 1) × dt0` (double; `dt0` the given time step, 0.9, a double here; the step itself then takes `dt` as a `float`: 4.5,
   2.7, 1.8, 0.9). Up to `N` steps (numbered on from the steps so far; `last` = the steps so far + `N`), each: the
   gradient cleared; the distance term (§4, the weight not changed by the pass); the sphere term (§4, radius `a`);
   the tangential spring term; the gradient averaged `a` times (§104.1); the spring term; the normalized spring term;
   the integration step (momentum with the pass's `dt`, or line minimization with `-lm`, §4b); each unripped vertex's
   curvature `c ⊕ (d · n)` (the step's gradient `d`, not the momentum); the metric properties; the SSE; `E`. Every
   5th step prints `%03d/%d: dt: %2.4f, rms radial error=%2.3f, avgs=<a>` (step, `last`, the step's Δ and E as
   floats; in the log without `/<last>`); snapshots as in §3; the pass ends early when `100 × E / a < tol`. After the
   pass the steps so far are kept; the passes end after `a = 0` or when `100 × E / a < tol`; otherwise prints
   `reducing # of averages to <a / 4>`.
5. Prints `\nspherical inflation complete.` and a line end. The log is closed. The end of §6 follows.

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

**The curvature term** (weight `l` as a double; nothing when FZERO(l)). The tangent planes are recomputed (§38's
tangent planes: `e1`, `e2` per vertex). Each unripped vertex `v` with position `p`, normal `n` and planes `e1`, `e2`,
and its `m` = `vtotal` neighbours `j` (in list order, ripped ones too): the offset `y = p_j ⊖ p` (float per axis), its
height `h_j = (y.x ⊗ n.x ⊕ y.y ⊗ n.y) ⊕ y.z ⊗ n.z`, `u_j = (e1.x ⊗ y.x ⊕ e1.y ⊗ y.y) ⊕ e1.z ⊗ y.z`, `v_j` the same with
`e2`. The m x 5 float matrix `X` with rows `(u_j ⊗ u_j, v_j ⊗ v_j, u_j, v_j, 1)` and the m-vector `h`; the pseudo-inverse
of `X` (`specs/freesurfer-maths.md` §17: `(XᵀX)⁻¹Xᵀ` through the float transpose, product and inverse, the SVD inverse
when the inverse fails; for fewer than 5 neighbours the transpose's pseudo-inverse transposed); none: the vertex is
skipped. The 5 coefficients `P = X⁺ h` (float product, §8.1); `e = (float)(P_5 × l)`; the gradient `d = d ⊕ e ⊗ n`.
No vertex's term reads another's gradient (any order, or at once). The diagnostic vertex `g` writes `qcurv.dat` in
the current folder (one line `<j> <u_j %f> <v_j %f> <h_j %f>` per neighbour, written before its pseudo-inverse) and
prints `v <g> curvature term:      (%2.3f, %2.3f, %2.3f), e=%2.1f` (`e ⊗ n`, e).

**The sphere term** (weight `l` double, radius `R` float; nothing when FZERO(l)). The centre `c = (lo ⊕ hi) ⊘ 2` per
axis (the surface's bounding box, float). A negative `R` becomes the largest distance of an unripped vertex from `c`
(below) ⊕ 1 (`mris_inflate` always gives 128). Each unripped vertex: `x = p ⊖ c` per axis, `r = sqrtf((x.x ⊗ x.x ⊕
x.y ⊗ x.y) ⊕ x.z ⊗ x.z)`; skipped when FZERO(r); `x = x ⊘ r`; `f = (R ⊖ r) ⊘ R` (1 with `-explode`); `d = (float)(d +
(f × l) × x)` per axis. The diagnostic vertex prints `v <g> sphere    term: (%2.3f, %2.3f, %2.3f), r=%2.2f` (its
gradient after the term, f).

**The tear** (`-explode`, threshold `T` double; once per step, before the ripped faces' removal). A call count of the
run (starting at 1). Every vertex not ripped at the start of the step (in vertex order), whose 1-hop neighbours not
ripped at the start (the list as it stands then: earlier tears shorten it) are `k` ≥ 1: its stress is the mean of the
distances (double: `sqrt` of the sum of squared double differences of the kept positions) to them, `Σ / k`; the
largest stress is kept (from 0). A vertex whose stress is at least `T` counts as torn: the surface is marked a patch
and the vertex's links to its 1-hop neighbours are removed (§144's link removal, which rips faces and vertices left
without faces): all of them by default; the official program removes only every other one (FS-1308). After the
ripped faces' removal it prints `max stress = %2.2f, nrip = <n>, nv = <nvertices>, nf = <nfaces>` (`n` = the vertices
ripped at the start plus the torn ones; the totals of vertices and faces); at the first call with a negative `T`, `T`
becomes the largest stress and it prints `!!!!!!!!! setting thresh flag to %2.2f`; then (from the first call on) the
Euler counts of §144 (unripped vertices and faces, edges between unripped vertices): `euler # = v-e+f = 2g-2: <v> -
<e> + <f> = <euler> --> <2 - euler> holes`.

**The step length** (correcting `specs/mris_smooth.md` §5): `sqrtf(o.x ⊗ o.x ⊕ o.y ⊗ o.y ⊕ o.z ⊗ o.z)` in float,
then widened; above 1 the step is multiplied by `1 / length` (double, stored as float). Only steps longer than 1 mm
show the difference **(observed: fsaverage5's `lh.white`, whose steps reach the limit)**.

## 4b. The line minimization (`-lm`)

One step along the gradient `d`, of the length that gives the lowest SSE among a few tried:

1. Over the unripped vertices: `q = (d.x ⊗ d.x ⊕ d.y ⊗ d.y) ⊕ d.z ⊗ d.z` (float, widened), `δ = sqrt(q)`; `M` the
   largest δ, `μ` the sum of δ over the count, `G = sqrt(Σq)`. When FZERO(M): the step is 0 and nothing moves.
2. The longest step `max_dt = 100 × 12.2 / M` (no projection, `mris_inflate`'s), the shortest `min_dt = 0.001 / μ`
   (double; 12.2 is the float `122 ⊘ 10`).
3. `S0` = the SSE (§5) of the surface as it is. The SSE of a step `t`: every unripped vertex moved to `(float)(p + t ×
   d)` (the positions kept first), the projection back onto the surface's kind (§154: nothing for `mris_inflate`'s
   surfaces), the metric properties (§38), the SSE (§5), then the kept positions restored. The metric properties are
   left as the moved surface's (they are not recomputed after the restoring).
4. The steps `t = min_dt, 10 min_dt, 100 min_dt, ...` while `t < max_dt` (each the previous × 10): the last whose SSE
   is at most the lowest so far (from `S0`) is kept as `t*` with its SSE `S*`; when none is (`t*` FZERO), `t* =
   min_dt / 10` and `S*` its SSE.
5. The SSEs at `t0 = t* − t*/2` and `t2 = t* + t*/2`. The quadratic fit: the 3 x 3 float matrix of rows `((float)t²,
   (float)(2t), 1)` for `t0, t*, t2` and the float vector of their SSEs; `XᵀX` (float transpose and product, maths spec
   §8.1, §8.2) inverted (§8.8). **All of it, and the point it gives, in single precision (MUST)**: with energies of thousands and steps of 0.05 to 0.15 mm the point is off by chance, long and short steps by turns, and the result depends on it (the last stage of
   `mris_sphere` from the same positions leaves an area error of 0.255 so and of 0.273 with an exact fit, where FreeSurfer has 0.252: **observed**). No inverse: reports `singular matrix in quadratic form`, and **neither `0` nor `t'` is among the points of item 6** (the step taken can then raise
   the SSE). Otherwise `(a, b, c) =
   (XᵀX)⁻¹(Xᵀy)` (float products); the point `(0, S0)` is added; when `a` is finite and not FZERO, `t' = (float)(-b /
   a)`, and when `t' < 10 t*` and `t' > t*/10` (double) its SSE is computed and the point added.
6. Of the points there are, in the order `t0, t*, t2, 0, t'`, the first with the lowest SSE gives the step `t`: a plane surface
   first has its mean gradient (double sums, a count of 0 taken as 1) taken out of every unripped vertex's gradient;
   every unripped vertex moves to `(float)(p + t × d)` (the positions kept in the temporary slots first; distances
   freed). `t` is the step's Δ in the progress lines.

On `fsaverage5`'s `lh.white` with the default weights, every step SSE raises the distance error, so `0` wins at every
step and the surface does not move (`RMS=0.291` at every step) **(observed)**. With the diagnostic write bit and the
verbose bit: an empty file `<base name after its last /><step + 1 %04d>.dat` and `nn<same>.dat`, 100 lines `<t %f>
<sse %f>  <S0 − G t %f>` for `t = max_dt/100, 2 max_dt/100, ...` up to `max_dt` (the step summed); with `DIAG_SHOW`
and verbose: `grad=%2.3f, max_del=%2.3f, mean=%2.3f, max_dt=%2.1f, starting dt=%2.3f, min_dt=%2.3f`, `(a,b,c) =
(%2.3f, %2.3f, %2.3f), predicted min at %2.3f`, `sses: %2.2f  ` and each further SSE `%2.2f  `, `min <i> (%2.3f)`.

## 5. The SSE (sum of squared errors)

Its value is not used by the momentum steps (it is by the line minimization, §4b); what is observable: its messages,
its exit and the `FREESURFER_logSSE` lines.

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
  `δ×δ` summed per vertex, the vertex sums summed **in at most 128 ranges** of vertices (`specs/freesurfer-surfio.md` §41's reproducible sums: each range's
  sum from 0 in vertex order, the ranges' sums then added in order). The area and angle sums above, and the spring energies below, are plain sums in face or vertex order. An original distance that is DZERO counts; while the count before
  this one is above the allowance (`(int)((float)nvertices ⊗ avg_nbrs × 0.001)`, × 0.01 for a sphere or a
  parameterized sphere) it reports `v[<vno>]->dist_orig[<j>] = %f!!!!, count_dist_orig_zeros:<count>`; after more
  than 100 such reports: `>>> dump of head zeroes ` then up to 31 lines listing zero original distances (FS-1303) and
  the end: the error message `mrisComputeDistanceError: Too many errors!` (its own line end kept), status 249
  (ERROR_BADLOOP, -7).
- The spring energy (spring weight not DZERO): over the unripped vertices, `a_e ×` the sum of `dist[j] ⊗ dist[j]`
  over the first `vnum` (`a_e` = 1 for a patch, else `orig_area ⊘ total_area`); the tangential spring energy
  (tangential weight not DZERO): over the unripped vertices and all their first `vnum` neighbours, the squared length
  (float) of the offset less its normal component. In both a vertex's sum (double) is multiplied by `a_e` **before** it is added to the total.
- The curvature error (curvature weight not DZERO): the tangent planes are recomputed and every unripped vertex's
  fit made as in §4's curvature term (the diagnostic vertex prints `v <g>: e=%2.2f, curvature sse %2.2f`, `e` and
  `e ⊗ e`), but the error counted is 0 (FS-1306), so this term is `(l_curv × 1000) × 0`.
- **The sphere error** `S(l, R)` (sphere weight not DZERO; 0 when FZERO(l)): with the centre `c` of §4's sphere term
  widened to double, over the unripped vertices in order: `x = p − c` (double), `r = sqrt((x.x×x.x + x.y×x.y) +
  x.z×x.z)`, `(R − r)²` summed in double (not weighted here).
- The total: `0 + l_parea×area + l_area×neg + l_dist×dist + l_spring×spring + l_tspring×tspring + (l_curv×1000)×0 +
  l_sphere×S(l_sphere, a)` (double, this order).
- **`FREESURFER_logSSE`** (looked at once, at the first call of the run), on standard output, **one item a line** (corrected after the clean room's runs): every call prints `logSSE:<call> ` (from 1);
  with a distance weight other than 0, and only then, ` dist_avail:%f` (1 or 0; the current distances are there or not), when they are there for each of vertex 0's first `vtotal` neighbours a line ` dist_n:%f` and a line
  ` dist_orig_n:%f`, then ` mris->patch:%f`, ` mris->status:%f`, ` mris->orig_area:%f`, ` mris->total_area:%f`,
  ` mris->neg_area:%f` (each starts with a blank and has none at its end); then for each term whose weighted value is not 0 `new <name> : %f ` (names `sse_area`,
  `sse_neg_area`, `sse_dist`, `sse_spring`, `sse_tspring`, `sse_curv`, `sse_sphere`; a blank at the end) and `new sum = %f ` (the total, always).

## 6. The end

Reports `writing inflated surface to <output>`. The surface centred (moved so that its bounding box's centre is at 0)
and, unless `-scale 0`, its area rescaled as in §2; written to the output (§82). Unless `-mm`, the curvature made
zero-mean over the unripped vertices. Unless the sulcal depth is off: the name `<folder of the output>/<lh or
rh>.<sulc>` (`lh` for a left hemisphere, `rh` for anything else; the folder `.` for a bare name), cut at 1,023 bytes
with `main: Truncation on line 245` reported; reports `writing sulcal depths to <name>`; the curvature written there
(§122). Else prints `Not saving sulc`. Prints the resource usage, 16 lines `mris_inflate <field> <value>` (core
spec), and writes them to the `-rusage` file (there without the `mris_inflate ` before each: observed); reports `inflation took %2.1f minutes`; status 0. An output that cannot be written gives its writer's messages and the same end, **status 0 in FreeSurfer (FS-1883; observed)**: status 1 by default (rule A), 0 with `reproduce`.

## 7. Diagnostics

- The diagnostic vertex `g` (`-v`), on standard output, in the order of §3's step: the terms' lines above, the gradients' averaging
  lines (surfio §104.1; printed only when `a > 0`), the momentum step's two lines (`specs/mris_smooth.md` §5) and the SSE's (§5: once before the
  first step too). A line of §3's step 10 has no line end, so the next line follows it on the same line. A `g` below 0 or
  beyond the surface's last vertex prints nothing, but for the averaging, which reads that vertex (§104.1's rule).
- The write bit (`-w n`): the log `<base name>.out` in the current folder (`w`, or appended when the step count is
  not 0), opened before the inflation; when it cannot be opened, reports `<file>:<line> Error opening parms.fp using
  filename <name> mode <w|a>` and ends with status 1. The log: `tol=%2.1e, sigma=%2.1f, host=%5.5s, nav=<a>,
  nbrs=<nsize>` (host: `$HOST` or `unknown`), `, l_<name>=%2.3f` for each nonzero weight, a line end, `mom=%2.2f,
  dt=%2.2f` (with `-lm` `using quadratic fit line minimization`), a line end, `desired rms height=%2.3f` (only for a height above 0, no line end), then at
  the first log of the run the 23 lines of settings below and an empty line; `000: dt: 0.0000, rms height=%2.3f, avgs=<a>` (no line end) and every 5th step `<t %03d>: dt: %2.4f, rms
  height=%2.3f, avgs=<a>, l_dist=%2.2f`. Snapshots: `<folder of the input's name>/<lh|rh|both|unknown>.<base
  name><t %04d>` (with `.geo` in the base, `<base before .geo><t %04d>.geo`), each name cut at 1,023 bytes with
  `mrisWriteSnapshot: Truncation on line <n>`; the surface written there. A patch (`-explode`) is written as a
  surface, then prints `\nwriting patch to <name>.patch` and writes the patch file (§124), sets every vertex's
  curvature to its `d` value (§134), prints `\nwriting curvature to <name>.curv` and writes that curvature file
  (§122). The inflation to a sphere's log is `<lh|rh>.<base name>.out` (§3b), with `000: dt: 0.0000, rms radial
  error=%2.3f, avgs=<a>` and every 5th step `%03d: dt: %2.4f, rms radial error=%2.3f, avgs=<a>`.
  The weights stand in this order: `area`, `angle`, `spring`, `spring_norm`, `tspring`, `nspring`, `dist`, `sphere`, `curv`, each when not FZERO. (The same line of `mris_sphere` and `mris_register`: `area`, `extern`, `parea`, `nlarea`, `nldist`, `angle`, `corr`, `spring`, `spring_norm`, `tspring`, `nspring`, `dist`, `sphere`, `expand`, `curv`, `convex`.) `$HOST` is cut to
  its first 5 bytes and set to the right of 5 columns. **The 23 lines (observed)**, those with a value in angle brackets from the call, the others always the same here:
  `complete_dist_mat 0`, `rms 0`, `smooth_averages 0`, `remove_neg 0`, `ico_order 0`, `which_surface 0`, `target_radius 0.000000`, `nfields 0`, `scale 0.000000`,
  `desired_rms_height <%lf of -f>`, `momentum <%lf of -m>`, `nbhd_size 0`, `max_nbrs 0`, `niterations <the steps of a pass, after §2's change for a fine volume>`, `nsurfaces 0`, `SURFACES 3`, `flags 0 (0)` (with `-hvariable` `flags 1 (1)`), `use curv 0`,
  `no sulc 0`, `no rigid align 0`, `mris->nsize <-nbrs>`, `mris->hemisphere <0 left, 1 right, 2 a name without one, 3 both>`, `randomSeed <-seed, 0 without>`. The first of them follows `desired rms height=0.015` on the same line, and the
  line of the 5th step follows `avgs=<a>` of step 0.
- The curvature term's and the sphere term's lines and `qcurv.dat` (§4); the line minimization's files and lines
  (§4b).
- `DIAG_SHOW` (from the diagnostic environment only): the log's parameters on standard error, the progress lines as
  `<t %03d>: dt: %2.4f, rms height=%2.3f, avgs=<a>, l_dist=%2.2f`, `writing <name>` and `done.` around a snapshot.

## 8. Threads

The official program runs the distance term, the gradient averaging's passes, the metric properties and the curvature
term's and curvature error's fits on the run's threads (`-threads n` or larmorx's thread count), the other steps (the
sphere term and error, the line minimization's own loops) on one. Each vertex's value in those steps reads
only values that step does not write, and every sum whose order changes its bits is taken in the one-thread order, so
the outputs are the same for any thread count **(observed: the official program's recorded runs at 1 and 4 threads
give the same files; the replica's at 1, 6 and 8)**. An implementation may run any step on threads under the same
condition.

## 9. The exploding form (`-explode T`)

The preparation of §2 (a patch, its averaged mean curvature in `d`), then §3. At the first step the tear (§4) and the
ripped faces' removal print their lines; then the original area is set and the surface is to be renumbered without
its ripped faces and vertices, which the official program refuses while the surface holds vertex distances (it always
does there): it prints `ASSERTION FAILED: <build root>/utils/mrisurf_topology.cpp:2859 !mris->dist_alloced_flags` on
standard output and standard error, ` break <build root>/utils/diag.cpp:85` on standard output, and ends with status
139 (FS-1307; the core spec's failed assertion: status 1 by default). No surface is written. Only a run with no step
(`-n 0`, or a negative `-a`) ends normally: the patch-marked surface is written as in §6 (a surface file, not a patch
file), its sulcal depth 0. **(observed: `-explode 2`, `-explode -1`, `-explode 2 -n 0`, `-explode 3 -a -1 -sphere
0.5` on fsaverage5; `-explode 1` on the golden surface.)** With the write bit, snapshot 0 is a patch's (§7).

The paths no option of `mris_inflate` reaches (the line search, the adaptive step, the nonlinear, nonlinear
tangential, Laplacian, nonlinear distance, repulsive ratio and convexity terms, the topology- and area-preserving
steps, a thickness field's snapshot) end in the port with `<function>: <what> is not ported yet (larmorx)`, status
252.

## 10. The defects (`larmorx_core::defects`)

- **FS-1305** (rule A for a crash): an option that needs a value given as the last argument: the official program
  reads past its arguments and crashes (signal 11; what it had printed is lost). Default: reports `mris_inflate:
  option <opt> needs a value`, the help, status 1. `reproduce`: status 139, standard output lost but for full
  4,096-byte blocks.
- **FS-1303** (rule A): the list printed before `mrisComputeDistanceError: Too many errors!`, on **standard error**, each line `v[<v>]->dist_orig[<n>] = %f!!!!, count_dist_orig_zeros:<count from 1>`: for every unripped vertex `v` in order FreeSurfer runs `n` over its
  neighbours, but looks at (and prints the distance of) the entry at the position of the distance that failed, not at entry `n`, whose number it prints (a vertex whose entry at that position is 0 gives one line per
  neighbour; past the end of a shorter list it reads beyond). Default: each vertex's own zero distances; `reproduce`: the official positions, a position past a vertex's
  list read as no zero distance.
- **FS-134**: an output name of 1,024 bytes or more (its folder is copied past a 1,024-byte buffer): taken whole.
- **FS-1306** (rule D, kept): the curvature error is computed and then dropped: the SSE's curvature term is 0, so the
  line minimization ignores the curvature (§4b, §5). Both modes.
- **FS-1307** (a failed assertion): `-explode` stops at its first step (§9). Default: the same lines, status 1;
  `reproduce`: status 139.
- **FS-1308** (rule A): the tear removes only every other link of a torn vertex (the 1st, 3rd, ... of its list as the
  removals shorten it). Default: all of them; `reproduce`: every other.
- **FS-1309** (a crash): the diagnostic vertex's distance log or `qcurv.dat` (§4) that cannot be created: the official
  program writes through the missing file and crashes. Default: nothing written; `reproduce`: status 139.
- **FS-1310** (an abort): a `-name` value of 1,024 bytes or more: the official build's checked copy aborts at the option
  (`*** buffer overflow detected ***: terminated` on standard error, status 134; standard output not yet written out is
  lost). Default: the name taken whole; `reproduce`: the abort. A name of 1,023 bytes runs normally **(observed)**.
- An output name of 1,024 bytes or more: the inflation runs, `writing inflated surface to <name>` is reported, then the
  surface's writer aborts (the surface spec's long-name rule for writing, status 134) **(observed: a name of 1,100
  bytes, with and without `-sphere`)**. Standard output at any abort or crash keeps what was written out: the program
  writes its buffer out after `Reading <input>` and after each `\rstep` progress line of §3 (not in §3b), and full
  4,096-byte buffers.
- **FS-01** (every error message): the official build ends error messages without a NUL byte before the newline (core
  spec).

## 11. What a run leaves

The output surface; unless `-no-save-sulc`, the sulcal depth file; with `-rusage` that file; with `-v g` the
distance logs (and with `-curv` `qcurv.dat`); with `-w n` the log and the snapshots (for `-explode` also the
snapshot's `.patch` and `.curv` files). `-explode` with steps leaves nothing (§9).

## 12. Validation plan (for the clean room)

**The program-level spec, the open tool and the judging rule are in `specs/freesurfer-mris-inflate.md` (2026-12-23)**; what follows is the replica's plan.

Black-box, against the official program (never with an option starting with `-v` or `-w`, and never with `DIAG` in the
environment: its licence check prints the licence file from a diagnostic level of 1; for those two options the open tool's `diagnostics` compares with a prebuilt program that
makes the same calls of FreeSurfer's library):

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
   version, missing values, a missing input, one run with `FREESURFER_logSSE=1` (§5); and (relay 71) `-explode` (2,
   -1, `-n 0`, with `-a -1 -sphere`), `-sphere` (default, with `-lm`, with the SSE weights and `FREESURFER_logSSE`,
   `-tol 70` ending at once, `-a 0`, `-a -1`), `-lm` (default, with springs, with `-curv` and `FREESURFER_logSSE`, with
   `-dt`), `-curv` (0.5, -2). Streams compared with the resource usage's values and the minutes masked. The replica
   gives the same exit statuses, streams and files in all 71 cases (with `-name` of 1,023 and 1,024 bytes and an output
   name of 1,100 bytes, with and without `-sphere`).
3. The golden cases (a small closed surface made with integer arithmetic, `tests/mris_inflate_golden.rs`; since relay
   71 with `-curv`, `-sphere`, `-lm`, `-explode`, `-explode -n 0` and a `-name` of 1,024 bytes): the official program's
   hash equals the
   replica's `reproduce` hash.
4. A recorded head's `lh.smoothwm` (about 123,000 vertices) with `-curv 0.5`, `-sphere 0.5 -n 3`, `-lm -spring 0.3
   -n 2`: the same files (the replica at 8 threads).

## 13. The help text **(observed)**; two empty lines follow it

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
