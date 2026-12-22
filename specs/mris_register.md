# `mris_register` (FreeSurfer 8.2.0): behaviour spec

Status: recon-all's call and every option but the ones §1 marks "not described yet" (queue items 3.5-13 and 3.5-14; relay
78 of track C). Written by the replica's author as the spec writer: behaviour, maths, conventions and messages, for the
clean room, which works from this file, the library modules' specs and black-box runs of the official program only:

- `specs/mrisp_paint.md` §3: the map on the sphere, its reading and its sampling at a surface's vertices ("sampling
  A" below);
- `specs/mris_sphere.md`: the integration step and its terms (§5), the negative faces' removal by smoothing (§10), the
  status and the snapshots (§11), the threads (§12);
- `specs/mris_inflate.md`: the distance term and the spring term (§4), the line minimization (§4b), the SSE (§5), the
  log of the integration parameters (§7);
- `specs/freesurfer-surfio.md`: the surface read and write, the curvature files, the original and canonical positions'
  reads, the neighbourhood sizes (§88) and their reset (§144.3), the metric properties (§38), the projections (§152.2,
  §154), the averaging of gradients (§104.1), the tangent planes, the second fundamental form, the normalized curvature,
  the rotation, the sampled long-range distances (§140.1), the eversion (§144), annotations and labels;
- `specs/freesurfer-core.md`: the version options, the help, C's `atoi`/`atof`/`sscanf`, `nint`, the table
  arctangent (`FREESURFER_fastApproxAtan2f_use_atanf2`), the error messages and exit codes.

Conventions: as `specs/mris_sphere.md` ("prints" is standard output, "reports" standard error; `float` arithmetic one
rounding per operation in the order written, ⊕ ⊖ ⊗ ⊘ in float, + - × / in double). FZERO(x) is `|x| < 2^-23`.
**(observed)** marks what runs of the official program showed.

recon-all runs it once per hemisphere in the subject's `scripts` folder: `mris_register -curv -threads N ../surf/lh.sphere
$FREESURFER_HOME/average/lh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif ../surf/lh.sphere.reg`: the subject's sphere
moved so that its folding lies on the average subject's.

## 1. The command line

`mris_register [options] <surface> <template> <output>`. The version options first (`--version` or `--all-info`; alone:
status 0). Then prints an empty line, `cwd <folder>`, `cmdline <the whole command>`, an empty line. Options are read while
the next argument starts with `-`, compared without case; a value missing: FS-1584. W: reported, P: printed.

| option | effect | message |
|---|---|---|
| `--help`, `--usage`, `-?`, `-h...`, `-u...` | the help, status 1 | |
| `--version` | the version reported, status 1 | |
| `-trinarize t` | curvatures cut to -1, 0, 1 at ±t (§3) | P `binarizing curvatures with threshold = %f` |
| `-median`, `-nonorm` | the normalization by the median, or none | P `using median normalization`, `disabling normalization` |
| `-vnum n m`, `-distances n m` | long-range distances over n rings, m neighbours each (`atof`, truncated) (§3) | W `nbr size = %d, max neighbors = %d` |
| `-sigma s` | one more blurring width (at most 10: `mris_register: too many sigmas specified (10)`, an error); they replace the list 4, 2, 1, 0.5 (FS-1581) | |
| `-vector` | reports the fields' list, status 1 | (observed text) |
| `-annot f` | the annotation read, the medial wall left out (§2) | W `zeroing medial wall in %s` |
| `-keep-label f` | only the label's vertices kept (§2) | P `keep_label %s` |
| `-rotate a b g` | the surface turned first (degrees) | W `rotating brain by (%2.2f, %2.2f, %2.2f)` |
| `-reverse` | the surface mirrored in x | W `mirror image reversing brain before morphing...` |
| `-min_degrees d`, `-max_degrees d`, `-nangles n` | the rigid search (0.5, 64, 8) | W `setting min angle for search to %2.2f degrees`, `... max ...`, `setting # of angles/search per scale to %d` |
| `-jacobian f` | the areas' ratios written to f (§6) | P `writing out jacobian of mapping to %s` |
| `-dist w`, `-area w`, `-parea w`, `-nlarea w`, `-spring w`, `-corr w` | weights (`%f` scans); any of them keeps the program's defaults (distance 5, parametric area 0.1, nonlinear area 1, correlation 1) instead of (5, 0.2, 1, 1) | W `l_dist = %2.3f`, `using l_area = %2.3f`, ... |
| `-norot` | no rigid search | W `disabling initial rigid alignment...` |
| `-inflated`, `-noinflated` | start from the inflated surface, or not | W `using inflated surface for initial alignment` (both) |
| `-multi_scale n` | §5 | W `using %d scales for morphing` |
| `-nsurfaces n` | the surfaces used end before the n-th (0: three) | W `using %d surfaces/curvatures for alignment` |
| `-infname s` | the inflated surface's name (its curvature `s.H`), and start from it | P `using %s as inflated surface name, and using it for initial alignment` |
| `-nosulc` | no rigid search, only the last surface | W `disabling initial sulc alignment...` |
| `-sulc s`, `-curv0 s`, `-curv1 s`, `-curv2 s` | the curvature files' names | W `using %s to replace 'sulc' alignment`, `using %s as curvature function for surface %d.` |
| `-surf0 s`, `-surf1 s`, `-surf2 s` | the surfaces' names of `-1`'s template | W `using %s as input surface %d.` |
| `-threads n` | the thread count | |
| `-lm`, `-search`, `-adaptive`, `-m x` | the step: line minimization (the default), line search, adaptive, momentum x | W `integrating with line minimization`, `integrating with binary search line minimization`, `using adaptive time step integration`, `momentum = %2.2f` |
| `-dt x`, `-dt_inc x`, `-dt_dec x`, `-error_ratio x` | the step (0.9; the base step 0.2 x), its growth and cut (1, 1), the error's ratio (1.1) | W `momentum with dt = %2.2f`, `dt_increase=%2.3f`, `dt_decrease=%2.3f`, `error_ratio=%2.3f` |
| `-remove_negative n` | 0 skips the last smoothing | W `%sremoving negative triangles with iterative smoothing` |
| `-curv`, `-nocurv` | the smoothed white surface's curvature last (the default), or not | W `using smoothwm curvature for final alignment`, `NOT using ...` |
| `-sreg f` | the start's positions read from f | W `starting registration with coordinates in  %s` |
| `-nbrs n` | the neighbourhood before the registration | W `using neighborhood size=%d` |
| `-tol x` | the tolerance (0.5; `%e` scan, none: `mris_register: could not scan tol from <x>`, an error) | W `using tol = %2.2e` |
| `-canon s`, `-o s` | the canonical (`sphere`) and original (`smoothwm`) surfaces' names | W `using %s for canonical properties...`, `using %s for original properties...` |
| `-nonmax` | FS-1586 | W `applying nonmax supporession prior to registration` |
| `-c f` | the surface's curvature read from f first (used by nothing later but `-nonmax`'s message) | |
| `-a n`, `-n n` | the averages (1,024), the steps per round (25; 0: only the rigid search) (`%d` scans) | W `using n_averages = %d`, `using niterations = %d` |
| `-s x` | the distances scaled; the map's size with `-1` | W `scaling distances by %2.2f` |
| `-1` | the template is another subject's sphere (§2) | P `treating target as a single subject's surface...` |
| `-p n`, `-e x`, `-ocorr x`, `-init`, `-rusage f`, `-overlay-dir d` | nothing on this path | W `limiting unfolding to %d passes`; P `setting l_external = %2.1f`; P `setting overlay correlation coefficient to %2.1f` and W `dt_decrease=%2.3f`; W `use initial registration` |
| `-w n` | the diagnostic show and write bits, a snapshot every n steps | W `using write iterations = %d` |
| `-v n` | the diagnostic vertex | |
| `-addframe`, `-overlay`, `-distance`, `-L`, `-reg`, `-vsmooth`, `-topology`, `-lap` | not described yet | |

Anything else reports `unknown option <arg>`, status 1. Then prints the curvatures' names (`0 inflated.H`, `1 sulc`, `2
smoothwm (computed)`: a surface's name where there is no file). Fewer than three arguments left: the help, status 1. Prints
the version, then two blanks and the version.

## 2. The read and the preparation

1. The base name: the output's last name part after its first `.` (`sphere` without one) (FS-1585). Reports `reading surface
   from <surface>...`; the surface read (none: `mris_register: could not read surface file <name>`, an error).
2. The neighbourhood of 1. `-annot`: the annotation read (none: `mris_register: could not read annot file <name>`, an error);
   prints `ripping medial wall...`; every vertex whose annotation is the colour table's `Unknown` or `Medial_wall` (without case)
   ripped, and every face with such a vertex; when the table lacks one of the two names, a vertex whose annotation the table
   does not hold counts too. `-keep-label`: every vertex outside the label ripped (not the faces), prints `Ripping %d vertices
   from label <name>`.
3. `-rotate`. `-c`: reports `reading source curvature from <f>`.
4. The template. Reports `reading template parameterization from <template>...`; the map read (none: `mris_register: could not
   open template file <name>`, an error). For each surface k (0 the inflated, 1 the sulcal depth, 2 the smoothed white one)
   frame 3k is a mean, 3k + 1 its variance.
   **With `-1`** instead: reports `reading spherical surface <template>...`, reads it; the two letters before the first `.` of its
   last name part are its hemisphere (no `.`: `mris_register: could no scan hemi from <name>`, an error); a map of `nint(256 s)`
   columns (`-s`), twice as many rows and nine frames of 0; for each k its curvature file `<folder>/<hemi>.<curvature k>`, or
   without a name the mean curvature of the surface `<folder>/<hemi>.<surface k>` on a neighbourhood of 3, normalized; reports
   `computing parameterization for surface <file>...`; the map of it (§4) in frame 3k; frame 3k + 1 all 1.
5. The weights' defaults (§1). `-nbrs` above 1 sets the neighbourhood. The surface projected onto the sphere of 100 mm (a
   parameterized sphere from now on), its metric properties; more negative faces than `nint(0.8 faces)`: prints `!!!!!!!!!
   everted surface detected - correcting !!!!!!!!!!!!!!` (two blanks before `everted`) and everted back.
6. The original positions `<hemi>.smoothwm` beside the surface (their distances, areas and angles are what the
   registration keeps; a failure: prints `ERROR <n> from MRISreadOriginalProperties().`, status 1), the canonical ones
   `<hemi>.sphere` (`mris_register: could not read canon surface <name>`, an error). `-reverse` mirrors both. `-sreg`'s positions.

## 3. The registration

Prints `MRISregister() -------`, `max_passes = %d `, `min_degrees = %f `, `max_degrees = %f `, `nangles = %d ` (each line with a
blank at its end), the parameters' log, `--------------------`.

1. **The distance term's divisor.** The neighbourhood is set to 3, its mean count of neighbours `m3` kept, the neighbourhood set
   back to 1. From the first surface on, the surface's mean count of neighbours is `m3` (about 36) though its neighbourhoods
   have about 6: the distance term is that much weaker. FreeSurfer keeps this on purpose (its atlases were made so); with
   `MRIS_REGISTER_NEW_BEHAVIOR` in the environment the true count is used.
2. The original distances. With `-vnum n m` and n above 3: prints `sampling long-range distances`, up to m neighbours of each
   ring from 2 to n sampled on the original surface (n of 200 or more: FS-1587). FS-1760 below.
3. The parameters' log reported. The first surface: 2 with `-nosulc` (reports `will not use the sulcal depth map`, `will not
   rigidly align the surface`), 0 with `-inflated`, else 1.
4. For each surface k up to 2 (or `-nsurfaces` - 1; without `-curv` only up to the first aligned one):
   a. Its curvature: with a file's name prints `<k> Reading <hemi>.<name>`, reads it (`MRISregister: could not read curvature file
      '<name>'`, an error); else prints `<k> Reading <surface>`, reads that surface's positions (`MRISregister: could not read
      surface file <name>`, an error), and takes the mean curvature on the surface's largest neighbourhood, the positions and the
      neighbourhood of 1 then put back. Normalized (minus its mean, over its standard deviation; each normalization prints
      `curvature mean = %2.3f, std = %2.3f`), `-trinarize`d. This is the surface's curvature `C`.
   b. For k = 2 with `-curv`: the tolerance doubled, the correlation weight over 20, the spring weight 0.5, the log reported. For
      k = 0: at least 256 averages, the correlation weight over 3, the log reported (both undone after the surface).
   c. For each width s of the list (4, 2, 1, 0.5):
      - `S`: the map of `C` (§4: 256 columns, 512 rows), blurred with s; `T`: the template's frames 3k and 3k + 1 blurred with s;
      - `T`'s mean sampled at the surface (sampling A), normalized, made a map again (§4) in `T`'s place; the same for `S`; the
        vertices' curvatures are now those of `S`, normalized: what the correlation compares;
      - the first time (not with `-norot`): the rigid search (§4c). `-n 0` ends the registration here;
      - the momentum cleared; the very first time a round of 16,384 averages first;
      - a round from `-a`'s averages.
      A round at A averages is an integration (`specs/mris_sphere.md` §5, "One integration", with the correlation term of §4b after the
      area terms, the sphere's projection and at most `-n` steps) at A, A/4, A/16, ... down to and with 0 (integer divisions);
      for k = 0 down to 256 (FS-1590). The weights: nonlinear area 1, parametric area 0.2, distance 5, correlation 1.
5. Faces still negative: one more round from 64 averages with a tenth of the tolerance, 100 times the nonlinear area's weight and
   the parametric area, spring, correlation and distance weights over 100.
6. The parameters put back but the step count. Prints `MRISregister() return, current seed <n>`.

## 4. The map of a surface, the blur, the samples

**The map of a surface** (frame f of a map of `cols` by `rows`). The surface about the origin as in sampling A (the warning too),
`r` its mean radius (float). Each vertex (ripped ones too): `theta` and `phi` as in sampling A (kept as the vertex's angles unless
the surface was moved), `u = nint(cols phi / pi)`, `v = nint(rows theta / 2 pi)` (the quotients in double, stored as float); a column
past the last folded back (`cols - (u - cols + 1)`), a row past the last wrapped. The frame is 0; then for each vertex in vertex
order its pixel gains `curv ⊘ n`, n the pixel's count of vertices. Then the pixels without a vertex, in passes: in each, every pixel
still open with a filled one among the nine around it (columns -1, 0, 1 outside, rows -1, 0, 1 inside; a column below 0 is `-u`, a
column past the last folded; rows wrapped) takes their mean (a float sum in that order over their count), from the values
before the pass.

**The blur** of a frame with width s: `L = nint(6 s) + 1`, one more when even. For column u, `q = sin(u pi / cols)^2`; its kernel's
length `sqrt(L^2 + L^2 / q)` cut to an integer, at most 4 L (4 L where FZERO(q)), at most `cols - 1` and `rows - 1`; `h` half of it
(integer). Each pixel (u, v) becomes `sum(w P) / sum(w)` in double over `i = -h..h` (outside) and `j = -h..h` (inside): the pixel at
column u + i, row v + j, a column below 0 (`-u`) or past the last (folded) with its row moved by half the rows, the rows wrapped; `w =
exp(-((i^2 + q j^2) × k))`, `k` the float `1 ⊘ (s ⊗ s)` (100,000 when FZERO(s)). `NO_SPHERE` in the environment: reports `disabling
spherical geometry`, `q = 1` and the length L everywhere. FS-1582.

**Sampling B** (a position p, frame f; the correlation and the rigid search use it). In float unless said. When `|p|` differs from
100 by `2^-23` or more, p is first moved along its ray onto the sphere, in double: with `R = 100`, `X = x ⊗ x` (and `Y`, `Z`), `F =
X/R^6 + Y/R^6 + Z/R^6`, `G = 2 (X/R^4 + Y/R^4 + Z/R^4)`, `H = X/R^2 + Y/R^2 + Z/R^2 - 1`, `d = (-G + (float)sqrt(G^2 - 4 F H)) / (2
F)`, `x = (float)(x + d x / R^2)`. Then `phi = atan2f(sqrtf(R⊗R ⊖ z⊗z), z)` (0 for a negative difference), the azimuth the **table
arctangent** of (y, x) (not `atan2f`), turned into 0 to 2 pi; columns and rows as sampling A, but a column past the last is
folded **with its row moved by half the rows**; the sum `du dv P(u1,v1) + (1-du) dv P(u0,v1) + (1-du)(1-dv) P(u0,v0) + du (1-dv)
P(u1,v0)` in float.

### 4b. The correlation

At a vertex: `t` the sample B of `T`'s mean, `s` the root of the sample of its variance, 4 when FZERO(s); `c` its curvature.

**The error** (in the SSE with the weight, after the curvature term): the sum over the unripped vertices, in vertex order, of
`((c - t) / s)^2` in double (`s` a double root).

**The gradient** (added after the area terms, before the averaging): with the vertex's tangent plane `e1`, `e2` and `D` a tenth of
the surface's mean vertex distance: `a = (float)((t - c) w / s)` (`s` a float root here), the samples of the mean at `p ± e1 D` and `p
± e2 D` (each offset stored as float), `du = (m(+e1) - m(-e1)) / (2 D)`, `dv` likewise; the gradient loses `a (du e1 + dv e2)` (double,
stored as float). A gradient that is not finite: `mrisComputeCorrelationTerm: delta is not finite at vno <n>`, an error.

### 4c. The rigid search

Prints `Starting MRISrigidBodyAlignGlobal()`, `Starting new MRISrigidBodyAlignGlobal_findMinSSE()`. The unripped vertices put on the
sphere of 100 mm (`100 / sqrtf(...)` in double, stored as float; products in float). The grid: `n` the smallest power of two with
`max / n <= min` (the angles in radians, float); the angle of index i `(i - n/2) ⊗ (max ⊘ n)`; the start `n/2` for all three; the
stride `(n + N - 1) / N - 1` (integers; N the count of angles; FS-1583). A round: for every x index g around the best (`best + stride (j -
N/2)`, j = 0..N, those inside the grid), every y index b, every z index a, each point never evaluated before: its error, with the
points turned by `-g` in the (y, z) plane, then by `-b` in the (x, z) plane (`x' = x cos + z sin`, `z' = -x sin + z cos`, float), and the
azimuth of sampling B less the angle a. The error is the sum of `|c - t| / s` (double), over 16 equal ranges of the vertices, the
ranges' sums added in order. The best (its error -1 and "not known" at the start) is replaced by a point within `stride N / 3` of it
in every index when its error is not known or not lower, by a farther point when the best's error is greater. "Around the best" is
the best at the round's start. A round that replaced nothing halves the stride (integer), or ends the search at a stride of 1.
Prints `  new MRISrigidBodyAlignGlobal_findMinSSE min @ (%2.2f, %2.2f, %2.2f) sse = %2.1f, elapsed since starting=%6.4f min` (a, b, g in
degrees); the surface turned by them; prints `MRISrigidBodyAlignGlobal() done %6.2f min`. The step count goes up by 1.

## 5. `-multi_scale n`

`l` the distance weight: n registrations (§3) without the final curvature, the tolerance not scaled by the averages, with the
weights `l 5^(n-1)`, ..., `l` (after the first: no rigid search and not the inflated surface), each after printing `*************** round
%d, l_dist = %2.3f **************`; then, with long-range distances over 10 rings (10 neighbours each), after `**** starting 2nd epoch,
with long-range distances *****`, n - 1 more from `l 5^(n-2)` (`*********** round %d, l_dist = %2.3f *************`); prints `****** final
curvature registration ***************` and registers once more with only the smoothed white surface. FS-1760.

## 6. The end

Unless `-remove_negative 0`, the negative faces smoothed away (at most 1,000 steps). Reports `writing registered surface to
<output>...`, writes it. `-jacobian`: each unripped vertex's area over its original area times (total area over original total
area), float, as a curvature file. Prints `registration took %2.2f hours`, `#VMPC# mris_register VmPeak  <kB>`, `FSRUNTIME@ mris_register
%7.4f hours <n> threads`, status 0.

## 7. Threads

The result is the same at any thread count, FreeSurfer's too **(observed: six heads recorded at 4 threads and at 1 give the same
files)**.

## 8. The defects (`larmorx_core::defects`)

- FS-1581: `-sigma`'s widths are used for the first blur only: after the first round of 16,384 averages FreeSurfer goes on at the next
  place of its own list. Default: the widths given; `reproduce`: FreeSurfer's.
- FS-1582: the blur keeps its weights while the map's size and L stay the same: a width with the L of the one before (2.05 after
  2) is blurred with the other's weights. Default: each width's own.
- FS-1583: `max` at most N times `min`: the stride is 0 and FreeSurfer never ends. A stride of 1, both modes.
- FS-1584: an option without its value: FreeSurfer crashes (139; the standard output not yet written out lost). Default:
  `mris_register: option <opt> needs a value`, the help, status 1.
- FS-1585: names of 1,024 bytes or more (the output's last part, `-c`; 1,022 for `-infname`): FreeSurfer aborts (134). Default: taken whole.
- FS-1586: `-nonmax` suppresses nothing: each unripped vertex's curvature becomes its own map's sample B (with `-1`, the surface's
  each time a template's curvature is read: prints `suppressing nonmaxima in <file>`). Kept, both modes, noted.
- FS-1587: `-vnum` of 200 rings or more: memory FreeSurfer does not own. An error, both modes.
- FS-1588: `-annot` without a colour table: compared with memory never set. An error, both modes.
- FS-1589: `-keep-label` with a vertex the surface does not have: prints `ERROR: MRISlabel2Mask(): label vertex <n> is >= nvertices <m>`,
  then crashes (139). Default: status 1.
- FS-1590: `-inflated` with averages other than 256 × 4^k: FreeSurfer's rounds never end. Here the last round is the last with at least 256
  averages (or the first), both modes.
- FS-1760: with long-range distances (`-vnum`, `-multi_scale`) FreeSurfer writes the current distances over other vertices': on small
  surfaces it crashes (134 or 139), on a whole hemisphere it ends with a result that depends on its memory **(observed: up to 1.4 mm
  from the defined one)**. Here every neighbour's distance has its place, both modes, noted.

## 9. Validation plan (for the clean room)

Black-box, against the official program (never with `-v`, `-w`, never with `DIAG` in the environment):

1. recon-all's call on the 24 recorded hemispheres: the replica gives FreeSurfer's file bit for bit; for a clean room, the
   distance between the two registered spheres vertex by vertex, against the replica's default mode (correctly rounded functions)
   and one step of the last bit in the input.
2. The small subject of `tests/mris_register_golden/common.rs` (162 vertices): every option of §1 and the failures
   (`validation/probes/fs-register/prog.py --extra`'s cases).
