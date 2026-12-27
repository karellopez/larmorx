# `mris_sphere` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.4-17; relay 73 of track D): the command line, the preparation, the inflation to a sphere, the quick
spherical unfolding (`-q`), the unfolding without it, the removal of negative faces by smoothing, what it prints and
writes, every message, the exit statuses, the defects with their switches and the validation plan (§14); `-T` (a
linear transform and a volume, §2.5a) and `-expand` (§3a) since relay 73. Written by the replica's author (track D,
relays 72 and 73) as the spec writer:
behaviour, maths, conventions and messages, for the clean room, which works from this file, the library modules'
specs and black-box runs of the official program only:

- `specs/freesurfer-surfio.md`: the surface read (§85, §86), the original properties' read (§124), the
  neighbourhood sizes (§88) and their reset (§144.3), the metric properties (§38) and storing them (§28), saved
  positions (§25), the averaging of positions (§18), the gradients' averaging (§104.1), the neighbour distances and
  the percent distance error (§20), the sampled long-range distances (§140.1), the projection onto a sphere (§152.2),
  the projection back onto a surface's kind (§154), the negative faces and the tessellation statistics (§94), the
  eversion and the removal of triangle links (§144), marks and their dilation (§99, §138), the momentum and the
  gradient cleared (§138), the Talairach move (§126.1), a surface written by its name (§82), the command lines a
  surface keeps (§8), disturbing the vertices (§45);
- `specs/mris_inflate.md`: the inflation to a sphere (§3b), the terms (§4: the distance, sphere, spring, tangential
  spring, normalized spring and quadratic curvature terms), the line minimization (§4b), the SSE (§5), the log of the
  integration parameters (§7);
- `specs/mris_smooth.md`: the momentum time step (§5, with `specs/mris_inflate.md` §4's correction of its length);
- `specs/freesurfer-core.md`: the version options, the help, the random seed, C's `atoi`/`atof`/`sscanf`, `nint`,
  the error messages and exit codes, the peak memory (`VmPeak`).

Conventions: as `specs/freesurfer-surfio.md` §1 (`float` arithmetic single precision with one rounding per operation
in the order written, ⊕ ⊖ ⊗ ⊘ in float, + - × / in double; sums from 0 in face or vertex order; C's `printf`
conversions). "Prints" is standard output; "reports" is standard error. FZERO(x) is `|x| < 2^-23`, DZERO(x) `|x| <
1e-15`. `K` is the process's negative-area constant (10 at the start). `M_PI` is the double nearest π.
**(observed)** marks what runs of the official program showed.

## 1. The command line

`mris_sphere [options] <input surface> <output surface>`. The whole command line is kept for the output surface,
then the version options are handled (core spec). Options are read while the next argument starts with `-`, compared
without case; an option's value is the next argument (a missing one: FS-1531, §12). Each prints its message on
standard error:

| option | effect | message |
|---|---|---|
| `--help`, `--usage` | the help (§15) on standard output, status 1 | |
| `--version` | `mris_sphere freesurfer 8.2.0` on standard output, status 0 (**observed**, corrected by the spec writer's relay 43) | |
| `-dist w` | distance weight (`%f` scan; unchanged when none) | `l_dist = %2.3f` |
| `-lm` | the binary line search (§5) | `integrating using binary search line minimization` |
| `-avgs n` | `atoi`: smooth the original positions `n` times | `smoothing original positions %d times before computing metrics` |
| `-rotate a b g` | `atof` each (degrees, stored as float) | `rotating brain by (%2.1f, %2.1f, %2.1f)` |
| `-openmp n`, `-threads n` | the thread count (`atoi`; below 1: 1) | `Setting OMP_NUM_THREADS=%d` |
| `-rusage f` | kept, never used | |
| `-talairach` / `-notal` | the Talairach move on / off | both `transforming surface into Talairach space.` |
| `-remove_negative n` | `atoi`; 0 skips §10 | `%sremoving negative triangles with iterative smoothing` (`not ` when 0) |
| `-dt x` | step `atof`; base step `scale_b × dt` | `momentum with dt = %2.2f` |
| `-curv w`, `-area w`, `-spring w`, `-tspring w`, `-angle w` | weights (`%f` scans) | `using l_curv = %2.3f` (and `l_area`, `l_spring`, `l_tspring`, `l_angle`) |
| `-iarea w`, `-itol x`, `-in n`, `-idt x`, `-iavgs n`, `-inlarea w`, `-ispring w` | the inflation's area weight, tolerance, steps, step, averages, nonlinear area, spring (`atof`/`atoi`) | `inflation l_area = %2.3f`, `inflation tol = %2.3f`, `inflation iterations = %d`, `inflation dt = %f`, `inflation averages = %d`, `inflation l_nlarea = %2.3f`, `inflation l_spring = %2.3f` |
| `-itspring w`, `-convex w`, `-expand w`, `-spring_norm w`, `-sphere w` | the inflation's tangential spring, convexity, expansion, normalized spring, sphere weights (`%f`) | `using inflation l_tspring = %2.3f`, `using l_convex = %2.3f`, `using l_expand = %2.3f`, `using l_spring_norm = %2.3f`, `using l_sphere = %2.3f` |
| `-adaptive` | adaptive steps (§5) | `using adaptive time step integration` |
| `-nbrs n` | neighbourhood size (`atoi`) | `using neighborhood size=%d` |
| `-name s` | base name (FS-1533 at 1,024 bytes) | `using base name = %s` |
| `-tol x` | `%e` scan into a float; none: the error `mris_sphere: could not scan tol from <x>` (status 252, **observed**) | `using tol = %2.2e` |
| `-error_ratio x`, `-dt_inc x`, `-dt_dec x` | `atof` | `error_ratio=%2.3f`, `dt_increase=%2.3f`, `dt_decrease=%2.3f` |
| `-NLAREA w`, `-PAREA w`, `-NLDIST w` | `atof` (as float) | `nlarea = %2.3f`, `parea = %2.3f`, `nldist = %2.3f` |
| `-RADIUS r` | target radius `atof` | `target radius = %2.3f` |
| `-RA` | the radius whose sphere has the surface's area | `computing area-matching target radius` |
| `-debug` | the show bit (§11) | `enabling DIAG_SHOW for debug` |
| `-vnum a b`, `-distances a b` | ring size and per-ring count (`atof` converted to `int`, FS-1532; 200 rings or more: FS-1538) | `nbr size = %d, max neighbors = %d` |
| `-seed n` | the random seed (`atol`) | `setting seed for random number genererator to %d` (`atoi`) |
| `-left-right-reverse` | §2.6 | |
| `-remove-vol-geom`, `-no-vol-geom` | the output without its volume geometry | |

Then by the first letter (upper-cased): `T f v` (a transform and a volume; not in the replica yet; two values, no
crash when missing), `O s` (the original surface's name, `using %s as original surface...`, `(null)` when missing),
`P n` (passes, `limitting unfolding to %d passes`), `Q` (§3), `L` (load: no inflation, no quick unfolding, nothing
written), `B x` (`scale_b`, base step `scale_b × dt`, no message), `S x` (a scale, `scaling brain by = %2.3f`; it only
sets the integration's scale), `V n` (the diagnostic vertex), `D x` (disturb, `disturbing vertex positions by
%2.3f`), `R` (toggles a flag nothing reads, `using random placement for projection.`), `M x` (momentum steps with
momentum `x`, `momentum = %2.2f`), `W n` (the write bit and the snapshot interval, `%d` scan, `using write
iterations = %d`), `I` (inflate first, `inflating brain...`), `A n` (`%d` scan, `using n_averages = %d`), `N n` (`%d`
scan, `using niterations = %d`); `?`, `H`, `U`: the help, status 1; anything else (`-` alone too): `unknown option
<argument>` on standard error, status 1. Fewer or more than two arguments left: the help, status 1.

**Single and double.** The inflation's own numbers (`-iarea`, `-itol`, `-idt`, `-inlarea`, `-ispring`, `-itspring`, `-convex`, `-expand`,
`-spring_norm`, `-sphere`, whose default 0.025 too) and every weight are floats. The unfolding's `-dt`, `-dt_inc`, `-dt_dec`,
`-error_ratio`, `-m` and `-tol` are kept as doubles. The options' own messages print the double, but `-m`'s prints it through a float: `-dt 0.595` prints `0.59`, `-m 0.595` prints `0.60` **(observed**, here and in `mris_register`**)**; but **a momentum step takes
its momentum, step and tolerance as floats** (the momentum steps, `-m` and `-adaptive` alike; the adaptive step's own products and
comparisons are in double), and the settings lines print each as a float (`dt=0.60` for 0.595).

**Defaults.** Step 0.05, ellipsoid projection, tolerance 0.5, 1,024 averages (down to 0), distance weight 1, area
weight 1, other weights 0, 25 steps, snapshots every 1,000 steps, line minimization, momentum 0.9, `dt_increase`
1.01, `dt_decrease` 0.99, `error_ratio` 1.03, ring size 7 with 8 vertices per ring, neighbourhood 2, 1 pass, base
name empty, the original surface `smoothwm`, target radius 100, removal of negative faces on. The inflation's
defaults: 1,000 steps, 0 averages, tolerance 1, step 0.9, convexity 1, normalized spring 1, sphere 0.025, the other
weights 0.

**`-q`** (the quick form): no removal of negative faces, inflation on, 300 inflation steps, 3 passes, neighbourhood 1,
spring, distance, parallel-area and area weights 0, nonlinear area weight 1, tolerance 0.1, 32 averages.

## 2. The read and the preparation

1. Prints `version: <version>` and `available threads: <n>` (the run's thread count). With an empty base name: the
   output's file name (after its last `/`, cut at its last `#`, then `@`), the part after its first `.` (none:
   `sphere`); a name part of 1,024 bytes or more: FS-1540; a base name so made of 1,024 bytes or more: FS-1539.
2. The surface read (§85; none: the error `mris_sphere: could not read surface file <name>`, status 255 when no file is there, 251 for a file that is no surface: **observed**; its reader's messages first); the command
   line added. With `-D x` (not FZERO): reports `disturbing vertex positions...`, the vertices disturbed by `x` (§45).
3. Without `-q`: reports `reading original vertex positions...`; the original surface (`<surface's folder>/<lh|rh>.
   <name>`) read as the original positions with their properties (§124); a failure: status 1 after its messages.
4. `-avgs n` above 0: reports `smoothing...`; the original positions averaged `n` times (the current ones kept).
5. Any of the three angles not FZERO: reports `rotating...`; the surface rotated by `RADIANS(angle)` = `(2 M_PI ×
   angle) / 360` (double, given as float); written as `rot` (§82). `-talairach`: reports `talairach...`; the Talairach
   move (§126.1); written as `tal`.
5a. `-T <transform> <volume>` (relay 73): reports `xform...` (standard output written out before it); the transform
   read as a linear transform array (`specs/freesurfer-io.md`'s LTA read: its own messages on a failure, e.g.
   `ltaReadFile(<name>): can't open file`), then the volume (`specs/freesurfer-io.md`'s volume read, e.g.
   `mghRead(<full path>, -1): could not open file`). Either missing: the error `<name>: could not load (null)`
   **(observed)**, status 255 (FS-1537: the default names the program, `mris_sphere: could not load <name>`). The
   surface moved through the transform with the volume as both source and destination (`specs/freesurfer-io.md`
   §162), then written as `xfm` (§82: in the current folder for that bare name).
6. `-left-right-reverse`: prints `Left-right reversing input`; every vertex's `x` negated through the 4 × 4 float
   matrix `diag(-1, 1, 1, 1)` (the distances freed first); prints `Reversing face order`; every face's corner order
   reversed.
7. The extent `m = max(max(|xhi ⊖ xlo|, |yhi ⊖ ylo|), |zhi ⊖ zlo|)` (float absolute values; `max(a, b)` is `a` when
   `a ≥ b`, else `b`) **of the box the surface holds**: `-rotate` does not renew it, so after a rotation it is the box of the
   surface before it (the Talairach move and `-T` renew it). When `m > 75` (double): `ratio = (float)(75 / m)`, prints `scaling brain by %2.3f...`, every
   vertex scaled by `ratio` **around the middle of the box**, the box of the positions as they are now (made anew by the scaling:
   `specs/freesurfer-surfio.md` §16's anisotropic scale with `ratio` three times), not about 0.
8. `-RA`: the radius `sqrt(total_area / (4 M_PI))` (double), prints `setting target radius to be %2.3f to match
   surface areas`.

## 3. The inflation (`-I` or `-q`, not `-L`)

Reports `inflating...`. The surface centred (its bounding box's centre moved to 0). A fresh set of parameters (every
weight 0) with the base name, the snapshot interval, the inflation's steps, normalized spring, spring, nonlinear area,
area, averages, expansion, tangential spring, sphere and convexity weights, radius `a = 200` (float), the inflation's
tolerance, momentum steps with momentum 0.9 and the inflation's step. The current positions saved as the canonical
ones. The surface centred again; its origin set to its centre. The inflation to a sphere (`specs/mris_inflate.md`
§3b) with two more terms after the sphere term, before the gradient is averaged. **The expansion term** (weight `w` of `-expand`, 0 by default; nothing when FZERO(w)): each unripped vertex's gradient
`d = (float)(d + w × n)` per axis (double; `n` its normal); the vertex `g` prints `v <g> expansion term: (%2.3f, %2.3f, %2.3f)` (`w × n`). Then **the convexity term** (weight `w`; nothing when FZERO(w)): each
unripped vertex: `s` the sum of offsets `p_j ⊖ p` over its unripped 1-hop neighbours (float, in list order), divided
by their count `n` when `n > 0` (`s ⊘ (float)n`); `c = (s.x ⊗ n.x ⊕ s.y ⊗ n.y) ⊕ s.z ⊗ n.z` (the vertex normal);
`c = 0` when `c < 0`; `t = c ⊗ n`; the gradient `d = (float)(d + w × t)` per axis (double). No vertex's term depends
on another's gradient. The vertex `g` prints `v <g> convexity term: (%2.3f, %2.3f, %2.3f)` (`w × t`, double).

Then every vertex scaled by `(float)(R / 200)` around the middle of its box, as in §2 item 7 (`R` the target radius), the step count kept for the next
integration, the neighbourhood reset to `nbrs` (§144.3).

### 3a. The expansion (`-expand w`, w > 0; relay 73)

Between saving the canonical positions and the second centring: the expansion by `d = (float)(R / 2)` with the
inflation's parameters (§3), then `w` set to 0 for the unfolding's parameters (the inflation's keep it), the centring,
the inflation to a sphere with the expansion weight, and, since the inflation's expansion weight is still above 0, a
second inflation to a sphere with expansion weight 0 and `niterations` raised to `(int)(niterations + 0.1 ×
inflation steps)` (double; the steps the options set, 300 with `-q`), which continues the step numbers. The expansion:

1. Prints `MRISexpandSurface, use_thick 0, mri_dtrans 0`. The parameters and the status line only in the log, with the write bit (**not** on standard output with the show bit: **observed** with §14 item 4's program).
2. The current positions kept as the original ones (`specs/freesurfer-surfio.md` §25); with the write bit, a snapshot
   interval above 0 and step 0 the snapshot 0; the momentum cleared.
   **The 23 lines of the settings** (`specs/mris_inflate.md` §7) come once a program: in the log when there is one (the inflation's are the first), else on standard error with the show bit, else in `MRISunfold`'s lines. The second inflation begins with 0 averages (the first used them up), tells its settings again (two lines), and has no snapshot and no line `000`. The status line goes to the log only with the show bit.
3. `nrounds = (int)(log2(A) - log2(m + 1) + 2)` (double; `A` the inflation's averages, `-iavgs`, 0 by default; `m` the
   least averages, 0); prints `nrounds = <n>` (`log2(0)` is minus infinity: −2147483648 on x86-64 **(observed)**).
4. The step count `niter = nint(2 ⊗ |d| / (l_location × nrounds × 1 × dt × 0.1))`: the numerator in float, `l_location
   ⊗ (float)nrounds ⊗ 1` in float, then times `dt` and 0.1 in double. `mris_sphere` never sets a target weight
   (`l_location` 0): the quotient is ±infinity (or NaN for `d` 0) and `niter` is −2147483648 (FS-1536).
5. With the diagnostic vertex `g`: prints `v %d: moving outwards %2.2fmm` (`g`, `d`). Each unripped vertex's target: its
   original position plus `d` times its normal (float, per axis: `orig ⊕ n ⊗ d`); the vertex `g` prints `v<g>, target
   - %2.1f %2.1f %2.1f`. With the write bit: prints `writing target surface distances to <base name>.target_dist.0.mgz` and writes each vertex's distance
   to its target under that name (in the surface's folder, with the hemisphere before it, as `specs/freesurfer-surfio.md` §122 writes a curvature), then prints `writing target
   surface to <base name>.targets.0` and writes the surface at its targets there (§82: in the current folder).
6. For `avgs` from `A` halving while `avgs ≥ m`: the spring weight `(float)(l × sqrtf(m / A))` (`l` the spring weight
   at the start, `-ispring`, 0 by default; `m / A` and its root in float: `0/0` is NaN, sign bit set); prints
   `***************** integrating with averages = <avgs>, niter = <niter>, l_spring = <%2.3f> ***********************`
   (NaN prints `-nan` **(observed)**); `niter` steps (none of the calls `mris_sphere` can make reaches a positive
   count); the start step advanced by `niter` (32-bit wrap-around); after the round of 0 averages the loop ends.
7. Prints an empty line.

With FreeSurfer's numbers (`reproduce`): by default (`A` 0) the spring weight is NaN; the first inflation step moves
every vertex to NaN and the program crashes in the next metric properties (status 139; standard output not yet
written out is lost: after `inflating...` nothing more appears **(observed)**); with `A ≥ 1` the start step wraps to
−2147483648 and the next round runs 2^31 steps (practically endless **(observed)**: the replica stops there with an
error). The default (FS-1536, rule A): no expansion step (`niter` 0; the lines above are printed) and the spring weight's factor 1 for `A` 0, so
both inflations run, **with the current positions kept as the original ones** (item 2: a full unfolding then keeps the distances of the
scaled input, not those of `smoothwm`) and, for `A` of 1 or more, the inflation's spring weight 0 (item 6's factor). **(observed)** with FreeSurfer's library, the expansion's steps left
out: §14 item 4.

## 4. The projection and the eversion

With the write bit and the verbose bit the surface written as `before`. A debug message `should but doesn't set
orig xyz here` (only with the verbose bit). Reports `projecting onto sphere...`; the surface projected onto the sphere
of radius `R` (§152.2; the status becomes a sphere); with both bits written as `after`. Reports `surface projected -
minimizing metric distortion...`. The neighbourhood set to `nbrs` (§88). When the negative faces (§94) number more
than `nint(0.8 × nfaces)`: prints `!!!!!!!!!  everted surface detected (countNegativeFaces:<n> >
allowedNegativeFaces:<m>) - correcting !!!!!!!!!!!!!!` and the surface everted (§144.7).

## 5. The integration step and its terms

**The areas' totals.** On a sphere `total_area` is the sphere's own area `4 π r²` (`specs/freesurfer-surfio.md` §38), whatever
the faces' sum, and `orig_area` in the full unfolding is the total area of the **input** surface as read, before §2's
scaling (**observed**; the original surface gives the faces' own original areas), so every scale below is a constant of
the run.

**The area terms** (in the gradient, after the distance term). The area scale: `orig_area ⊘ total_area` for a sphere
or a parameterized sphere that is not a patch, else 1.

- **Nonlinear area** (weight `wn`, not FZERO): each unripped face in face order, with its cached normal `n` (float)
  and original area `A0`, its corners `v0, v1, v2`, `a = v1 ⊖ v0`, `b = v2 ⊖ v0`: `A = scale × area` (double, the
  scale widened), `r = A` clamped to `±400 / K` (double), `k = wn / (1 + exp(K × r))`, `δ = k × (A − A0)` (double;
  `exp` as glibc 2.35's); `ax = a × n`, `bx = b × n` (float cross products: `(a.y⊗n.z ⊖ a.z⊗n.y, a.z⊗n.x ⊖ a.x⊗n.z,
  a.x⊗n.y ⊖ a.y⊗n.x)`); `v0` gets `(float)(((-1 ⊗ ax) ⊕ bx) × δ)`, `v1` `(float)(bx × (−δ))`, `v2` `(float)(ax × δ)`
  added (float sums), per axis. A face with a corner `g` prints `face <fno>, orig area %2.2f, area, %2.2f, delta =
  %2.2f` (`A0`, `A`, `k`), each corner that is `g` `\tv <g>, area/angle term = (%2.3f %2.3f, %2.3f)` (its move).
- **Area and parallel area** (weights `wa`, `wp`; nothing more when both and the angle weight are FZERO): each
  unripped face, `A = scale ⊗ area` (float), `δ = 0`; `δ = δ ⊕ wp ⊗ (A ⊖ A0)` when `wp` is not FZERO; `δ = δ ⊕ wa ⊗ (A ⊖
  A0)` when `wa` is not FZERO and `A ≤ 0`; the corners move by `((-1 ⊗ ax) ⊕ bx) ⊗ δ`, `bx ⊗ (−δ)`, `ax ⊗ δ` (float).
  With `wa` not FZERO, a face with a corner `g` prints the line above (with this `δ`) and each such corner its move.
- **Angles** (weight `wn_a`, not FZERO; the full unfolding sets it to 0 for its epochs, §7: `-angle` acts in the first removal of negative area only, and in the quick one not at all). **The angles read here are never those of the
  sphere**: FreeSurfer measures them last on the **input** surface, once the original surface has been read (§2 item 3), and the original angles on the original
  surface; from then on each projection onto the sphere (§4's, each step's and each trial's of a line minimization) only turns signs: a
  face whose last computed normal points inwards at the projected positions gets its three angles negated (surfio §152.2), and nothing turns them
  back but a next such projection. With `-q` no angle is ever measured: all are 0. After a face's area moves, for each corner `o` (0, 1, 2) with the two others
  `(a, b)` = (`v2`, `v1`), (`v0`, `v2`), (`v1`, `v0`): `e` = the angle's difference to its original (the core spec's
  angle difference, float), 0 when the angle is ≥ 0 on a plane or a sphere; `e = e ⊗ wn_a`; `ea = a ⊖ o`, `eb = b ⊖
  o`; `t = ((ea × n) ⊗ e) ⊘ |ea|²` (`⊗ 0` when FZERO(|ea|²); `|·|²` as `(x⊗x ⊕ y⊗y) ⊕ z⊗z`); `u = ((n × eb) ⊗ e) ⊘
  |eb|²` likewise; `a` gets `t` added, `b` gets `u` added, `o` gets `t ⊕ u` subtracted. A face with a corner `g`
  prints `face <fno>, ano <k>, orig angle %2.1f, current angle %2.1f, delta %2.1f` (degrees `(360 × x) / (2 M_PI)`,
  the difference before the weight) and `\tv <g>, area/angle term = (...)` for each of `a`, `b`, `o` that is `g`
  (for `a` the previous move's vector, as the official program prints it).

Only one thread's order matters: each face's moves are added in face order.

**The nonlinear area error** (in the SSE, weight `wn` not FZERO): `scale` = 1 for a patch, else `orig_area ⊘
total_area` (float, widened); for each unripped face `r = min(max(−400/K, scale × area), 400/K)` (`max(x, y)` = `y`
when `x < y`, else `x`; `min(x, y)` = `y` when `y < x`, else `x`: a NaN area gives `−400/K`), the error `log(1 +
exp(K r)) / K − r` (double; glibc 2.35's `exp` and `log`); the faces cut into at most 128 contiguous ranges as
`specs/mris_inflate.md` §5's distance error is (each range summed from 0 in face order, the range sums added in
order to 0). The SSE's total gains `wn × error` after the negative-area term and before the distance term; with
`FREESURFER_logSSE` its line is `new sse_nl_area : %f `.

**One integration** (`N` steps at `a` averages; the run's step count `t0` and the parameters as they stand):

1. With the write bit and no log open: the log `<lh|rh>.<base name>.out` opened (`w` when `t0` is 0, else appended;
   the name cut at 1,023 bytes with `MRISintegrate: Truncation on line 421` reported) and the parameters logged.
2. The tolerance `τ = tol × sqrt((a + 1) / 1024)` (double). With the show bit prints `integrating with navgs=<a> and
   tol=%2.3e`. The surface projected back onto its kind (§154), the metric properties, the SSE `S`. At `t0` = 0 the
   status (§11; with the write bit also into the log, and snapshot 0 when snapshots are asked). The vertex `g` prints
   `v <g> curvature = %2.5f, position = (%2.3f,%2.3f,%2.3f)`.
3. Steps `t = t0 ... t0 + N − 1`: with a curvature weight the second fundamental form; the gradient cleared; the
   distance term; the area terms (above); the gradient averaged `a` times (§104.1); the spring, tangential spring
   and quadratic curvature terms; the step: momentum (the momentum time step with momentum, step, `τ` and `a`), the
   line minimization (`specs/mris_inflate.md` §4b with the ellipsoid projection: the longest step `12.2 / μ`), the
   line search or the adaptive step (below);
   the projection back (§154); the metric properties; the SSE `S'`. A small step: `(S − S') / S < τ` (when `S` is
   not FZERO): 50,000 in a row or 15,000 in all (each other step takes 0.25 back from the total) end the steps. The
   step count raised; the status (§11). With the write bit and snapshots asked, every `n`-th step a snapshot. The
   steps end when `S'` is FZERO, when `100 (S − S') / S' < τ` (**not with adaptive steps**: those go on until the steps are used up), or when the step taken was FZERO; `S = S'`.
4. The SSE once more. The steps taken returned.

**The nonlinear distance term** (`-NLDIST w`, before the distance term; nothing when FZERO(w)): the scale 1 for a
patch, `sqrtf(orig_area ⊘ total_area)` for a parameterized sphere, else `sqrtf(orig_area ⊘ (total_area ⊖ neg_area))`
while `neg_area < total_area`, else `sqrtf(orig_area ⊘ total_area)` (a sphere is not special here). Each unripped
vertex with `vtotal > 0`, in vertex order: `δ = 0`; for each unripped neighbour among its first `vtotal`: `d0` the
original distance, `t = scale ⊗ dist`, `e = t ⊖ d0`; `y = p_j ⊖ p` (float); skipped when `(y.x⊗y.x ⊕ y.y⊗y.y) ⊕
y.z⊗y.z` is DZERO; `l = (float)sqrt(that)`, `y = y ⊗ (FZERO(l) ? 1 : 1 ⊘ l)`; unless FZERO(d0), `e = e ⊗ (1 ⊘ (1 ⊕
expf((−1) ⊗ (t ⊘ d0))))` (glibc 2.35's `expf`); `δ = (y ⊗ e) ⊕ δ`. Then `δ = δ ⊗ (1 ⊘ avg_nbrs)`, `c = (n.x⊗δ.x ⊕
n.y⊗δ.y) ⊕ n.z⊗δ.z`, `δ = δ ⊕ n ⊗ (−c)`, the gradient `d = d ⊕ w ⊗ δ`. The vertex `g` prints `v <g>, distance term:
(%2.3f, %2.3f, %2.3f)` (its gradient after), with the show bit each neighbour's `nbr <k> (<j %6.6d>) @ (%2.2f,
%2.2f, %2.2f), d0 %2.2f, dt %2.2f, delta %2.3f` and `\ty=%2.3f, %2.3f, %2.3f)` and `total delta=(%2.3f, %2.3f,
%2.3f)`; with the show and verbose bits `distance scale = %2.3f` and `computing distance term for v <g> @ (%2.2f, %2.2f,
%2.2f)`. **Its error** (in the SSE after the nonlinear area's, `new sse_nl_dist : %f `): FreeSurfer counts the
tangential spring energy (`specs/mris_inflate.md` §5) there (FS-1535, `reproduce`); the replica's default counts the
nonlinear distance error: the SSE's distance scale of `specs/mris_inflate.md` §5 for a parameterized sphere and the
others (widened); each unripped vertex, each neighbour among its first `vtotal` whose original distance is not FZERO:
`log(1 + exp(scale × dist / d0))` (double, glibc's), summed per vertex, the vertex sums summed in order.

**The line search** (`-lm`): over the unripped vertices the gradient lengths as in the line minimization, but the mean
divides by the count of lengths that are not FZERO (as a float); a largest length FZERO: no step. The longest and
shortest steps and the starting SSE as there; the steps `min_dt, 10 min_dt, ...` below `max_dt`, each SSE on the
moved and projected surface (positions restored after, the metric properties not): the last at most the lowest so
far is `t0` (none, or FZERO(t0): `min_dt / 10`, its SSE computed). With the show and verbose bits `grad=%2.3f, max_del=%2.3f,
mean=%2.3f, max_dt=%2.1f, starting dt=%2.3f, min_dt=%2.3f`. Then from the starting SSE, with the step `t` from `t0` and the total from 0, **the first round always and
another while `t` is still at least `min_dt`** (looked at after the change of `t`: the first step may be the short `min_dt / 10`): the gradient applied with `t` (the positions stored first), projected, the metric
properties, the SSE. At most the lowest so far: kept; with an ellipsoid projection the growth stops when the total **before this step** plus
`t` passes `max_dt`; then the total grows by `t`. Else the step undone (the stored positions back, projected, their metric
properties) and the growth stopped. Then a total plus `t` of at least `10 t0` (the total with this step in it) stops the growth; `t` doubles while growing,
else halves. The step's Δ is the total. With the write and verbose bits an empty `<base name's file name><t+1
%04d>.dat`.

**The adaptive step** (`-adaptive`): the SSE `S0`; the positions stored; a momentum step (momentum, `dt`, tolerance,
averages); the SSE `S1`, **taken before the moved surface's metric properties are made** (FS-2197): its areas are still those of before the step (after a projection has given them their signs and the surface its new total, `specs/freesurfer-surfio.md` §152.2), so it differs from `S0` by
thousandths or not at all and says nothing about the step. By default the metric properties come first (rule A), so the test sees the step; `reproduce`: as FreeSurfer. When `S1 > S0`: the momentum cleared, `dt = dt × dt_decrease` (at least the base step);
when `S1 / S0 > error_ratio`: with the show bit `sse increased by %2.0f%%, undoing time step...` (`(float)S1 / S0 ×
100`), `dt` back to the base step when above it, the stored positions back and projected. Otherwise `dt = dt ×
dt_increase`. The step's Δ is the momentum step's. The momentum step frees the current distances, so with a
distance or spring weight the second SSE reads distances that are gone: FreeSurfer crashes there (FS-1534; `-adaptive` without
`-q` always ends with status 139 after the unfolding's parameters).

**An epoch** (`b` averages): the area weight in use is the nonlinear area's, else the area's, the parallel area's,
the spring's; the distance weight; with the show bit the parameters on standard error, with the write bit into the
log; when the distance weight is not FZERO, `<nlarea|area|parea|spring>/dist = %2.3f` (float ratio) printed with the
show bit and logged with the write bit. Then for `a = b, b/4, b/16, ...` (integer quarters) until `a` equals 0 (the
smallest count): an integration with `a`; **in the quick unfolding only (§6)**, for `a > 0` with the line minimization or the line search (`-lm`),
prints `taking momentum steps...`, an integration of at most 10 momentum steps, then an integration with the line
minimization (or search) once more, all with `a` (the full unfolding, §7, takes no momentum steps and prints no such line:
**observed**, stated by the spec writer's relay 43); the run's step count advanced by each. On a
sphere the integration's scale times `dt_decrease`, at least 1. The averages restored.

## 6. The quick spherical unfolding (`-q`, not `-L`)

Reports the tessellation statistics (§94). A quadrangle file's triangle links removed. Distances are used when the
distance or nonlinear distance weight is not DZERO and the ring size exceeds the neighbourhood (`-q` sets both to 0:
not used): then, with the show bit, `resampling long-range distances` (no line end), the original positions' long-range distances sampled (§140.1: `max_nbrs` vertices from each ring
`nbrs + 1 ... ring size`), the current positions back, the momentum cleared; no metric properties are computed around the sampling. **The quick form reads no original surface**: every original position is 0, so with `-dist` every
original distance is 0 and the first SSE ends the program with `mrisComputeDistanceError: Too many errors!`, status 249 **(observed)**; with `-NLDIST` alone the
run goes on (**observed**; a neighbour of original distance 0 is left out of the default's error, §5). With the write bit the log opened
(`MRISquickSphere: Truncation on line 2622` for a long name), the parameters logged and, with distances, `<i>: <n> |
` per ring and a line end; with the show bit the rings on standard output and the parameters on standard error.

The tolerance becomes `tol × 1024 / sqrt(b + 1)` (`b` the averages; `-q`: 0.1 × 1024 / sqrt(129) ≈ 9.0157). Four
epochs with `K` = 10, 40, 160, 640: each repeats `epoch <e> (K=%2.1f), pass <p>, starting sse = %2.2f` (the SSE `S0`),
an epoch (§5) of `s` steps, the SSE `S1`, `pass <p> complete, delta sse/iter = %2.2f/<s> = %2.5f` (`(S0 − S1) / S0`
and `(S0 − S1) / (S0 × s)`) while that last value is above the tolerance (a NaN ends it). `K` back to 10. Prints
`final distance error %%%2.2f` (§20, as a float); the surface projected back. With the show bit the status, `optimization
complete.` and `unfolding took %2.2f hours`; with the write bit the hours, the status and `final distance error
%%%2.2f` (double) in the log, which stays open. The passes (`-p`) are not used.

## 7. The unfolding (without `-q`)

1. Prints `MRISunfold() max_passes = <passes> -------`, the parameters (`specs/mris_inflate.md` §7's log, on standard
   output; the run's first log adds its long list) and `--------------------`. A quadrangle file's triangle links
   removed. The rings: `max_nbrs` for each size from the neighbourhood + 1 to the ring size, **fixed here once** for every pass (the sampling widens the neighbourhood). With the write bit the log
   (`MRISunfold: Truncation on line 2321`), the parameters and the rings; with the show bit the rings on standard
   output and the parameters on standard error.
2. Each pass: with the show bit `resampling long-range distances` (no line end); the current positions saved; the original positions' metric properties and their long-range distances
   sampled (§140.1; the random generator: `-seed`; each vertex's list then holds its first **three** rings whole and
   up to 8 of each ring 3 to 7 after them, ring 3's a second time: **observed**, 70 entries for a vertex of 5 neighbours); the current positions back, their metric properties; the
   momentum cleared. With `FS_MEASURE_DISTANCES` set: prints `outputting distance errors to distance.log...`, writes
   `distance.log` (for each unripped vertex and each unripped neighbour among its first `vtotal`: `%2.4f  %2.4f`, the
   original positions' distance — float differences squared and summed, the root in double stored as float — and the
   sampled original distance) and ends with status 1. `FS_DISTURB_DISTANCES`, `FS_SPHERE`, `FS_PLANE`: not in the
   replica yet. Then prints `  mrisRemoveNegativeArea()` and removes negative area (§9) at tolerance 0.5 with at most
   `min(30, N)` steps an integration (`N` the steps asked for, 25 by default: so 25; the steps and tolerance restored after). Then the epochs `e = 1, 2, 3` (the third skipped on a sphere:
   always here): prints `pass <p>: epoch <e> of 3 starting distance error %%%2.2f` (with the write bit the log gets
   `pass <p − 1>: ...`); distance weight 0.1, 1, 1 and area weight (the nonlinear area's when it was set) 1, 1, 0.1;
   angle weight 0; an epoch (§5). After the epochs the weights of the third, and one more SSE with them (it shows with `FREESURFER_logSSE` only).
3. Prints `unfolding complete - removing small folds...` and `starting distance error %%%2.2f` (also in the log).
   Nonlinear area weight 1, area 0, distance 0.1 (float), angle 0, the steps restored, tolerance 0.01; every vertex's
   3-hop count set to its `vtotal` (§144.3); prints `removing remaining folds...`; the neighbourhood reset to 1, its
   mean neighbour count put back as it was before the reset unless `MRIS_SPHERE_NEW_BEHAVIOR` is set; negative area
   removed (§9) with at most 32 averages; the neighbourhood reset to 3.
4. Prints `final distance error %%%2.2f`; the surface projected back; with the show and write bits as in §6 (the log
   closed); prints `MRISunfold() return, current seed <seed>`.

## 8. (reserved)

## 9. Removing negative area

With the write bit and no log open, the log opened (`mrisRemoveNegativeArea: Truncation on line 2017`) and the
parameters logged; with the show bit the parameters on standard error (once, on standard error alone, before it is looked at whether there is anything to remove). Nothing when `100 × neg_area / (neg_area +
total_area)` (float) is at most 0.005. Otherwise the tolerance, steps and averages kept; the area, parallel area,
nonlinear area, spring, distance and correlation weights set to 0. The weight kept is the distance's; the removing
one the first of these that was set (not FZERO): the area's; the nonlinear area's; the parallel area's, for which the **area's** weight then removes; none set: the spring's. Five
passes: the removing weight 1, the distance weight 1e-6, 1e-5, 1e-3, 1e-2, 1e-1 (float); `<area|nlarea|spring>/dist =
%2.3f` (float `1 ⊘ w`) printed with the show bit and logged with the write bit; integrations (§5) with `b, b/4, ...,
0` averages, the run's step count advanced. Then the averages, the area, parallel area, spring, distance and
correlation weights, the steps and the tolerance restored. The nonlinear area weight is **not** restored: it stays 1 when it was the removing one, else 0. (Nothing in
`mris_sphere` depends on it: where a nonlinear weight was given, each epoch sets it anew, §7.)

## 10. Removing negative faces by smoothing (unless `-q` or `-remove_negative 0`)

The steps limit 1,000; step `dt = 0.99`, the dilation 0, the step count from the run's. **The step of the lowest count and that of the last widening both start at 0**, not at the run's step: a run that comes here
after more than 50 steps and whose first smoothing step does not lower the count widens at once (or takes `dt × 0.95` when its step count is then a multiple of 10); after 1,000 steps or more it ends there with `terminating loop
due to lack of progress`. With the write bit and no log,
the log appended. Prints `-01: dt=0.0000, <n %3d> negative triangles  VmPeak <kB>`. While negative faces remain:
every 100th step (by the run's count) `%03d: dt=%2.4f, %d negative triangles` in the log; prints `%03d: dt=%2.4f, %3d
negative triangles`; one smoothing step: the metric properties; the marks cleared; every face (ripped too) of
negative area marks its corners and sets their areas to −1; the marks dilated `dilation` times (§99); each marked
vertex's gradient the mean of `p_j − p` over its unripped 1-hop neighbours (double, from float positions; stored as
float); the current distances freed; each unripped marked vertex moved to `(float)(p + d × dt)` (double); the marks
cleared. **"Cleared" is §99.2's: of the unripped vertices only** (relay 57). A ripped vertex that was once a corner of a negative face keeps its mark until the program ends; it does not move, and while the dilation is 0 nothing comes of it, but from
`expanding nbhd size to 1` on the dilation reads it: its unripped neighbours are marked, and moved, at **every** later step, whether a face there is negative or not (`mris_register -keep-label` and `-annot`, whose ripped vertices come here). The step count raised; the projection back; the metric properties; the negative faces counted. A new lowest
count is remembered with its step; otherwise every 10th step after it `dt × 0.95` (while `dt > 0.01`), or, more than
50 steps after it and more than 25 after the last widening, the dilation raised to 1 once (`expanding nbhd size to 1`,
`dt` 0.99). More than 1,000 steps after the lowest: `terminating loop due to lack of progress`, the end. An unchanged
count for the 27th time in a row (and the dilation still 0) widens likewise. The loop ends once the steps since the
start exceed the limit. Then `%03d: %d negative triangles` when some remain; the log closed; the run's step count
becomes the steps plus the count at the start.

## 10a. The write and the end (added by the spec writer's relay 43)

Unless `-L`: reports `writing spherical brain to <output>` and writes the surface (`specs/freesurfer-surfio.md` §82). Then
reports `spherical transformation took %2.4f hours`; prints `FSRUNTIME@ mris_sphere %7.4f hours %d threads`, `#VMPC#
mris_sphere VmPeak  %d` and `mris_sphere done`; status 0. **FS-1751**: an output that cannot be written gives its writer's
messages (`error: No such file or directory`, `error: MRISwriteTriangularSurface(<output>): can't create file`), then the
same end and **status 0 (observed)**. Default: the same lines, status 1 (rule A); `reproduce`: status 0.

## 11. Diagnostics

- **The status** (the show bit only): with a tangential spring weight `%03d: dt: %2.4f, sse: %2.1f  neg: %d
  (%%%2.3f:%%%2.2f), avgs: %d, %2.2f%%` (the SSE only when both distance sets exist, else 0; the change from the
  previous SSE in percent when that is positive); otherwise `%03d: dt: %2.2f, sse: %2.1f (%2.3f, %2.1f, %2.3f), neg:
  %d (%%%2.3f:%%%2.2f), avgs: %d` with the RMS area error, the RMS angle error in degrees and the RMS distance error
  (all float; the area and angle sums over the unripped faces in double, the distance error over the pairs counted as
  `vtotal + 1` per unripped vertex), the negative faces, `100 neg_area / (neg_area + total_area)`, `100
  neg_orig_area / orig_area`, the averages. To standard error, or the log.
- The write bit (`-W n`): the log `<lh|rh>.<base name>.out` in the current folder, snapshots every `n` steps (as in
  `specs/mris_inflate.md` §7). The verbose bit (only from the environment) adds the `before`/`after` surfaces.
- The diagnostic vertex (`-V g`): the terms' lines above; and in a smoothing step (§10) that moves it, one line for each unripped 1-hop
  neighbour `n` in list order, `v <g> --> <n> spring term:         (%2.3f, %2.3f, %2.3f)`: the neighbour's position less `g`'s (each a float, the difference in double), then `v
  <g> spring term:         (%2.3f, %2.3f, %2.3f)`: their mean, before it is multiplied by `dt`. Nine blanks before each bracket.
- **The settings' weights**, in the order the settings line gives them, each only when not FZERO: `l_area`, `l_parea`, `l_nlarea`, `l_nldist`, `l_angle`, `l_spring`, `l_spring_norm`, `l_tspring`, `l_dist`, `l_sphere`, `l_expand`, `l_curv`, `l_convex` (`, l_<name>=%2.3f`). The
  line after it: `using quadratic fit line minimization`; with `-lm` `using binary search line minimization`; with `-adaptive` `mom=%2.2f, dt=%2.2f, base_dt=%2.3f, dt_inc=%2.2f, dt_dec=%2.2f, err_rat=%2.2f`; the inflation's and `-m`'s `mom=%2.2f, dt=%2.2f`.
- **The angles of the status line** are the stale ones of §5 with their turned signs, so its RMS angle error changes only when faces fold or a trial step folds them.

## 12. Threads

The run's thread count (`-threads`, or the larmorx setting) never changes a result: every term, sum and step gives
the one-thread bits for any count (the nonlinear area error's 128 ranges are summed in order). FreeSurfer's own
threads (OpenMP) change nothing in its outputs either: the recorded runs at 4 threads are reproduced at 1 and 8
**(observed)**.

## 13. The defects (`larmorx_core::defects`)

- **FS-1531** a missing option value: FreeSurfer reads past its arguments and crashes (status 139; `-rusage`, `-T`,
  `-O` alone end with the help and status 1 instead, in both modes; `-O` prints `using (null) as original surface...` first). Default: `mris_sphere: option <opt> needs a value` and the help, status 1;
  `reproduce`: 139 with the standard output not yet written out lost.
- **FS-1532** `-vnum`/`-distances` values beyond the `int` range or NaN: FreeSurfer gets −2147483648 (x86-64).
  Default: clamped to the range (NaN: 0) with a notice; `reproduce`: −2147483648.
- **FS-1533** `-name` of 1,024 bytes or more: FreeSurfer aborts (`*** buffer overflow detected ***: terminated`,
  status 134). Default: the name taken whole; `reproduce`: the abort.
- **FS-1534** an SSE with a distance **or a spring** weight (`-spring`: its energy is the sum of the squared distances) while the current distances are freed (the
  adaptive step's second SSE): FreeSurfer crashes (status 139; standard output not yet written out lost). A nonlinear distance weight alone does not crash it (FS-1535: the energy it counts needs no distances); the default's, which does, has them made first too. Default: the
  distances computed first (as `FREESURFER_fix_mrisComputeDistanceError` set would), a notice; `reproduce`: 139.
- **FS-2197** the adaptive step judges a step by the energy of the areas before it (§5). Default (rule A): the moved surface's; `reproduce`: as FreeSurfer.
- **FS-1882** `-expand` with `-debug` and `-w`: a status line goes to a log that is not open yet: FreeSurfer crashes. Default: that line is left out; `reproduce`: status 139.
- **FS-1535** the nonlinear distance error: FreeSurfer counts the tangential spring energy. Default: the nonlinear
  distance error (rule A); `reproduce`: the tangential spring energy.
- **FS-1536** `-expand`: the expansion's step count and spring weight are not numbers (§3a): FreeSurfer crashes (no
  `-iavgs`) or runs 2^31 steps (`-iavgs` of 1 or more). Default: no expansion step and the spring weight kept (rule
  A), a notice; `reproduce`: FreeSurfer's numbers, status 139 at the inflation's first metric properties, an error
  where the endless round would begin.
- **FS-1537** `-T`: a transform or volume that cannot be read gives `<name>: could not load (null)` (the message's
  second `%s` has no value). Default: `mris_sphere: could not load <name>`, a notice; `reproduce`: the observed
  message.
- **FS-1538** `-vnum` with a ring size of 200 or more (relay 74, observed on the official build with a per-ring count
  of 4; the sizes below are FreeSurfer's): up to 457 rings nothing observed changes (`-q` without `-dist`: the same
  sphere as 199 rings; with `-dist` or without `-q`, 100 rings or more end in the sampling's error, §140.1). From 458
  rings `-q` without `-dist` computes the whole sphere, then aborts: `*** stack smashing detected ***: terminated` on
  standard error, status 134, no output surface, the standard output not yet written out lost. From 2,110 rings (`-q`
  without `-dist`), 2,118 (`-q -dist`) or 2,112 (without `-q`) it crashes before the computation (status 139, the
  standard output not yet written out lost). Other per-ring counts can change the crash (a count of 0 with 2,111 to
  3,000 rings aborts as at 458 instead). Default: the sphere computed (the ring counts beyond the sizes used change
  nothing), a notice where FreeSurfer's run would change; `reproduce`: the abort from 458 rings and the crash from the
  three sizes.
- **FS-1539** no `-name`, and the output's name gives a base name of 1,024 bytes or more (the part after its name
  part's first `.`): FreeSurfer aborts before the surface is read (`*** buffer overflow detected ***: terminated`,
  status 134; the standard output after `available threads` lost). Default: the base name taken whole (the output then
  cannot be written: FS-126), a notice; `reproduce`: the abort.
- **FS-1540** no `-name`, and the output's name part (after its last `/`) has 1,024 bytes or more: FreeSurfer's copy
  of it overruns. Up to about 2,400 bytes nothing observed changes (the run goes on to FS-1539 or to the write,
  FS-126); beyond that, at a length that depends on the environment and the other arguments, FreeSurfer crashes
  (status 139 right after `available threads`) or aborts. Default and `reproduce`: the shorter names' outcome, a
  notice.

## 14. Validation plan (for the clean room)

Black-box, against the official program (never with `-V`, `-W` or `-debug`, never with `DIAG` in the environment: its
licence check prints the licence file from a diagnostic level of 1):

1. recon-all's four calls per run on the recorded heads (`-q -p 6 -a 128 -seed 1234 ../surf/?h.inflated.nofix
   ../surf/?h.qsphere.nofix`; `-threads 4 -seed 1234 ../surf/?h.inflated ../surf/?h.sphere`): every output the same,
   provenance aside. The replica reproduces the 24 recorded quick calls of the 12 runs in both modes.
2. fsaverage4's and fsaverage5's inflated surfaces with their `smoothwm` and `white` beside them, every option of §1
   and the failures (`validation/probes/fs-sphere/check.py`'s cases); `-T` with fsaverage's `orig.mgz` and two
   recorded transforms (a voxel-to-voxel one and a RAS-to-RAS one), each missing in turn; `-expand` (status 139);
   `-vnum` of 250, 458 and 2,110 rings with `-q`, 2,117 and 2,118 with `-q -dist`, 100 and 2,112 without `-q`; output
   names of 1,100 bytes with a dot after the hemisphere and with none (FS-1538 to FS-1540).
3. The golden cases (a small closed surface made with integer arithmetic, `tests/mris_sphere_golden.rs`).
4. **The diagnostics** (`-v`, `-w`, `-debug`) and `-expand` in the default mode: `validation/investigations/freesurfer-mris-sphere-compare/sphere.py diagnostics --candidate '<command line>' [--show 10]`, twenty calls on fsaverage4's left surface against a
   prebuilt program that makes the calls this text describes of FreeSurfer's library, turns the diagnostics on once the surfaces are read (so what the show bit prints during the reading is not in it) and leaves the steps of §3a's expansion out: every line and file. The four `expand` calls with the candidate's default mode.

## 15. The help text **(observed)**

`--help`, `-u`, `-h`, `-?` and a wrong argument count print this (the help file rendered as `specs/freesurfer-core.md` says), then end with status 1:

```
				Help

NAME
	mris_sphere

SYNOPSIS
	mris_sphere [options] <surface file> <patch file name> <output patch>

DESCRIPTION
	This program will add a template into an average surface

POSITIONAL ARGUMENTS
	surface file

	patch file name

	output patch

REQUIRED FLAGGED ARGUMENTS
	********************************************************

OPTIONAL FLAGGED ARGUMENTS
	********************************************************

	-t xform 
		Apply xform to the surface

	-o origname 
		Eg, white

	-p max_passes 
		max passes 

	-q 
		remove negative = 0

	-l 
		set load=1

	-s scale 
		scale brain by scale

	-left-right-reverse 
		Left-right reverse the input (good for topofit)

	-threads threads 
		Set number of OpenMP threads

	-no-vol-geom
		Do not save with volume geom (good for spheres)

	-w No-of-iters-skip
		write out a snapshot of every nth iter

	See code for more 
		See code for more

REPORTING
	Report bugs to <freesurfer@nmr.mgh.harvard.edu>


```
