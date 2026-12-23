# `mris_expand` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-24; track G relay 6, 2026-12-23). Written by the replica's author as the
spec writer: behaviour, conventions and messages, for the clean room (`larmorx-fs-cortex`), which works from
this file, `specs/freesurfer-surfio.md` (surfaces, thickness files, positions and their smoothing, metric properties,
hash tables), `specs/mris_place_surface.md` §9.3 (the step no face may make through another), `specs/mris_sphere.md`
§5 (the weights' terms) and §10 (the removal of negative faces), `freesurfer-io.md` (volumes, labels),
`freesurfer-core.md` (version options, messages, random numbers) and black-box runs of the official program only.

The program moves a surface outwards by a distance, by a share of the cortical thickness, or by a share of its own
for each vertex, smoothly and without letting it pass through itself. sMRIPrep makes the midthickness surface with it:
`mris_expand -thickness lh.white 0.5 lh.midthickness` (fMRIPrep's only use).

Conventions: messages on standard output unless said otherwise; "stops" ends with an error's status (255 for a file, 252 for a
parameter); `(null)` stands for a word never given; `%2.3f` and the like are C's formats; positions and gradients are `float`, sums over
neighbours as each section says.

## 1. The command line

`mris_expand [options] <surface> <mm> <output>`; the version options first (`freesurfer-core.md` §13). Options are read while the next word starts with `-`,
compared without case; one that is none of the words is taken by its first letter. Without exactly three words left: the usage, status 1. `-?`, `-u`: the usage,
status 0. Anything else: `unknown option <o>` on standard error, status 1.

| option | effect (default) | line |
|---|---|---|
| `-thickness` | `<mm>` is a share of the thickness | `using distance as a % of thickness` |
| `-tmap <map>` | each vertex's own share, from a volume with one value per vertex | `reading thickness target percent map from <map>` |
| `-tmap random <sd> <min> <max> <averages>` | shares drawn at random (§3) | `creating random tmap in [<%2.2f>, <%2.2f>] with std <%2.2f> and <n> averages` |
| `-wd <file>` | the random shares written | `writing random tmap to <file>` (stderr) |
| `-thickness_name <name>`, `-pial <name>` | the files beside the surface (`thickness`, `pial`) | `using thickness file <name>`, `reading pial surface from <name>` |
| `-label <file>` | only this label's vertices move; read at once (a file not there: status 1) | `Ripping vertices outside of label <file>` |
| `-navgs <most> <least>` | the averages of the first and of the last round (16, 0) | `using n_averages <most> --> <least>` |
| `-n <count>` | surfaces written on the way (1) | `writing <count> surfaces during expansion` |
| `-a <n>` | passes of smoothing after each surface (0) | `smoothing surface with <n> iterations after expansion` |
| `-t <dt>` | the time step (0.25) | `setting dt = <%2.2f>` |
| `-nbrs <n>` | the neighbourhood the curvature and the spacing read (2; not set for 1 or less) | `using neighborhood size = <n>` (stderr) |
| `-o <name>` | the areas and angles to keep are this surface's | `reading original metric properties from <name>` |
| `-intensity <value> <volume>` | a vertex stops where the volume falls to the value (§5) | `cropping target locations to at intensity <%2.0f> in <volume>` |
| `-s <w>` | the spring (0.05) | `setting spring term to <%2.2f>` |
| `-location <w>` | the pull to the target (1) | `l_location = <%2.3f>` (stderr), as the next eight |
| `-curv`, `-nspring`, `-tspring`, `-spring_norm`, `-angle` | the terms of these names (0) | `l_curv = ` ... |
| `-pangle`, `-nltspring`, `-surf_repulse`, `-r` | read and printed (`l_angle = ` for the first, `l_repulse = ` for the last), without effect (FS-2061) | |
| `-convex`, `-norm`, `-max_spring` | the terms of these names (0); read as `sscanf` reads (unchanged by a text without number) | `using l_convex = <%2.3f>` ... (stderr) |
| `-v <vertex>` | the vertex shown | `debugging vertex <n>` |
| `-w <n>` | snapshots, a log, the targets (a diagnostic option: §8) | `writing snapshots of expansion every <n> iterations` |

A number not given: FS-2062; a name not given is `(null)` and the usage follows, no words being left.

## 2. What is read

`expanding surface <surface> by <%2.1f of 100 mm>% of thickness and writing it to <output>`, `... by percentages in <map|random> ...` or `... by <%2.1f> mm ...`. The surface; `MRISread(<surface>) failed` stops. The label:
the vertices outside it, and the faces with one of them, are left out. The neighbourhood. With a share: `reading thickness <name>...` (`could not load thickness file`), the pial positions (`could not read pial vertex positions`), the
canonical positions from `sphere` (an empty message); the vertices whose white and pial positions are the same (each coordinate within `float`'s epsilon) are left out. The metric properties, kept as the original ones, or `-o`'s. A
surface without volume geometry takes the intensity volume's. Each message starts with `mris_expand: `.

## 3. The shares

A map is any volume of one value per vertex along its first axis: `could not read tmap vertex percentages from <map>`, `tmap width <n> != mris->nvertices <m> in <map>` stop. Random ones: `creating random tmap distances`; for each vertex in
order `<mm>` plus a Gaussian number of the standard deviation given (`freesurfer-core.md`'s generator; the seed is the clock's: FS-29), as `float`; the averages (`freesurfer-surfio.md`'s of values); then each kept inside `[min, max]`; 0 for
a vertex left out. A deviation of 0 makes no map: every vertex then takes `<mm>`.

## 4. The expansion

`MRISexpandSurface, use_thick <1|-1|0>, mri_dtrans <0, or a map's address>`. The start is the original position `o`. With a share, §6 gives each vertex the pial point `p` that belongs to it; the vertices are back at `o`.

Rounds: averages `A` = `<most>`, then half (whole numbers), while not below `<least>`, 0 being the last. `nrounds = <R>`, `R = (int)(log2(most) - log2(least + 1) + 2)` (FS-2060). Steps of each round: with a share `N = nint(2 |mm| / (n dt 0.1))`, `n`
the surfaces; with a distance `N = nint(2 |mm| / (location R n dt 0.1))` (FS-1536 when that is not a number).

For each surface `k` = 1 to `n`: the targets. With a share `s` (`<mm>`, or the vertex's own): `t = o + (k s |p - o| / n) (p - o) / |p - o|` in `double`, rounded to `float`; a vertex with `|p - o|` below `float`'s epsilon is left out from here on. With a distance:
`t = o + <mm> m`, `m` the vertex's normal as the last step before found it (for the first surface the original one), so the later surfaces go no farther than the first but along other normals. Then each round prints `***************** integrating with averages = <A>, niter =
<N>, l_spring = <%2.3f> ***********************` with the spring's weight for all rounds, `spring sqrt(least / most)` (0 with the defaults), and takes `N` steps, each after a carriage return and `step <i> of <R N>     ` (no line end). A line end follows, or with `-a` a
line end and `smoothing vertex locations <n> times`.

A step at the positions `x`:

1. the metric properties (a vertex without a normal is moved a little by them: `freesurfer-surfio.md`); the mean distance `h` from a vertex to its neighbours (all of the neighbourhood, the vertices left out not counted);
2. with `-intensity`, §5;
3. the gradient `g`, from 0: towards the target, `location (t - x)`, its length before the weight at most 0.25 mm; then, each when its weight is not 0 and in this order, the spring, the convexity, the normalized spring, the
   normal spring, the push off the surface itself (below), the quadratic curvature, the largest spring (below), the tangential spring, the angles;
4. `g` averaged `A` times over each vertex and its neighbours that take part (`float` sums, own value first, times the reciprocal of their number);
5. every vertex moved by `dt g`, at most 0.1 mm, where no face passes through another: `mris_place_surface.md` §9.3 with a table of faces of voxels `h` wide.

The push (`-norm w`): along the vertex's normal the nearest face that is not its own, looked for in the table's voxel at 0, `h / 2`, `h` ... below 0.2 mm; one at a distance `d` below 0.1 mm gives `-min(3, w exp(1 / (20 d / 0.1))) m`: the farther the face, the weaker,
3 at most. The largest spring: the way to the farthest neighbour (the last of equals), times the weight and `sqrt(original area / area)`.

With `n` above 1 each surface is written: `writing expanded surface to <lh|rh>.<b><%03d>...`, `<b>` the output's name after its first dot (`expanded` without a dot), in the working folder, 000 first (the start). With `-a` the start and the pial surface are smoothed before (without a share:
positions never read, all 0: FS-2068).

## 5. The intensity

Before each step's gradient: the volume at `o` and at `x` (trilinear). A vertex whose two values lie on two sides of the target, or whose own value is below it, or that is outside the volume, is held: its target becomes its place at that moment, once. A held vertex whose value `v` differs from the target
by more than 10 has its pull multiplied by `min(10, |v - target| / 10)`. (`-max_spring` lets every held vertex go at the end of each step.) A negative target turns all this off.

## 6. The pial point of a vertex

The line from a white vertex to the pial surface should run parallel to its neighbours' lines. The surface's vertices are put on the sphere (`sphere`'s positions `c`, its radius `r`) and moved over it. A place `q` of the sphere has a pial point: the face whose centroid is closest among those `q` projects into
(perpendicularly, on or inside its edges; the search and its limits: `freesurfer-surfio.md`'s hash table of faces with voxels of the surface's mean voxel size (FS-2058), 4 or 8 shells; the closest face of all when none is found), and in it the corners' pial positions weighted by `q`'s barycentric coordinates (a third each when
they are outside).

The energy: for a vertex `v` with line direction `u(v)` (unit, from its white position to its pial point; a line shorter than `float`'s epsilon has none), `e(v)` is the mean of `|1 - u(v) . u(w)|` over its neighbours `w` (`float`, summed in `double`); `E(v)` the mean of `e` over `v` and its neighbours. The functional is half the sum of
`E` over the vertices, plus the nonlinear area term's error (`mris_sphere.md` §5) with weight 1 against the white surface's areas. Each evaluation puts the vertices on the sphere first and prints `min=0.000, parallel=<%2.4f: the first part per vertex>, normal=0.0000, spring=0.0000, ashburner=0.000,
tsmooth=0.000`.

The descent: the nonlinear area term's gradient, then for each vertex its energy's slope along its two tangent axes (the axes of the second fundamental form at `c`), from places 0.1 mean distances to each side, as a vector of length 1 at most, downhill; turned round, or left out, when a step of 0.2 along it would raise `E(v)`. One length for all vertices from
`mris_sphere.md`'s line search (the ellipsoid's limits). It ends when a step lowers the functional by less than 0.1 %: on the recorded heads after one step. Then the faces turned over are smoothed away (`mris_sphere.md` §10: its line with the peak memory) and `ending sse = <%f>`.

Every vertex takes part, those left out before too (FS-2059). The pial points replace the pial positions one after the other in the vertices' order, and a later vertex's point is made from the positions already replaced (FS-2067).

## 7. The end

One surface: `writing expanded surface to <output>...` (FS-2064); more: nothing further. `surface expansion took <m> minutes and <s> seconds.`, status 0. No surface asked for: FS-2063.

## 8. Threads and diagnostics

FreeSurfer runs the metric properties and the surfaces' reading on `OMP_NUM_THREADS`, everything else on one thread; its results are the same for any number. `-v 0` prints the vertex's lines of each term (run the official program; with a number above 0 it prints its licence file: never do
that). `-w` writes a log `<output's name>.log`, the distances to the targets (`<b>.target_dist.<k - 1>.mgz`), the targets (`<b>.targets.<k - 1>`) and a surface every `<n>` steps; the official program is not run with it.

## 9. The defects

FS-2057 to FS-2068, FS-1536, FS-1861, FS-29 (`larmorx_core::defects` says what each does and what larmorx does).

## 10. Validation plan

1. `validation/investigations/freesurfer-mris-expand-probe/compare.py` (open; its README): every option, message and failure on made surfaces of 2,562 vertices, calls drawn at random (`--random 200`), sMRIPrep's call on a recorded head; `seeded.py`: the random shares.
2. The clean room is judged on the surface: the distance from FreeSurfer's vertex by vertex (mm) on the recorded heads, beside FreeSurfer's own change when a vertex in a thousand of the white and pial surfaces is moved by 0.001 mm (`docs/validation/freesurfer-mris-expand.md`), and no face through another.
3. Speed: sMRIPrep's call takes FreeSurfer some 15 minutes a hemisphere: two thirds of it look for faces of the sphere (§6), most of the rest is the step (§4, 5.). Neither needs it: the lines around a vertex change only by its own, and once the vertices have slowed down few of them can meet anything.
