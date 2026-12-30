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
| `-tmap <map>` | each vertex's own share, from a volume with one value per vertex. (`-thickness` after it: the share `<mm>` again, the map is still read) | `reading thickness target percent map from <map>` |
| `-tmap random <sd> <min> <max> <averages>` | shares drawn at random (§3). With a deviation of 0 and a map named before: that map is read and named; with none: `by percentages in (null)`; `-tmap random 0.1 ... -tmap map.mgz` says `random` and reads the map | `creating random tmap in [<%2.2f>, <%2.2f>] with std <%2.2f> and <n> averages` |
| `-wd <file>` | the random shares written | `writing random tmap to <file>` (stderr, and once more on standard output when they are written) |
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
surface without volume geometry takes the intensity volume's, marked valid, and so it is written. Each message starts with `mris_expand: `.

## 3. The shares

A map is any volume of one value per vertex along its first axis: `could not read tmap vertex percentages from <map>`, `tmap width <n> != mris->nvertices <m> in <map>` stop (each with a line end of its own inside the message: an empty line follows). Random ones: `creating random tmap distances`; for each vertex in
order `<mm>` plus a Gaussian number of the standard deviation given (`freesurfer-core.md`'s generator; the seed is the clock's: FS-29), as `float`; the averages (`freesurfer-surfio.md`'s of values); then each kept inside `[min, max]`; 0 for
a vertex left out. A deviation of 0 makes no map: every vertex then takes `<mm>`.

## 4. The expansion

`MRISexpandSurface, use_thick <1|-1|0>, mri_dtrans <0, or a map's address>`. The start is the original position `o`. With a share, §6 gives each vertex the pial point `p` that belongs to it; the vertices are back at `o`.

Rounds: averages `A` = `<most>`, then half (whole numbers), while not below `<least>`, 0 being the last. `nrounds = <R>`, `R = (int)(log2(most) - log2(least + 1) + 2)` (FS-2060). Steps of each round: with a share `N = nint(2 |mm| / (n dt 0.1))`, `n`
the surfaces; with a distance `N = nint(2 |mm| / (location R n dt 0.1))` (FS-1536 when that is not a number).

For each surface `k` = 1 to `n`: the targets. With a share `s` (`<mm>`, or the vertex's own): `t = o + (k s |p - o| / n) (p - o) / |p - o|` in `double` (but `k s`, the first product, is a `float`), rounded to `float`; a vertex with `|p - o|` below `float`'s epsilon is left out from here on. With a distance:
`t = o + <mm> m`, `m` the vertex's normal as the last step before found it (for the first surface the original one), so the later surfaces go no farther than the first but along other normals. Then each round prints `***************** integrating with averages = <A>, niter =
<N>, l_spring = <%2.3f> ***********************` with the spring's weight for all rounds, `spring sqrt(least / most)` (0 with the defaults), and takes `N` steps, each after a carriage return and `step <i> of <R N>     ` (no line end; `<i>` counts on from one surface to the next, less `R N` for each: with averages that end before `<least>`, `-navgs 3 2` with its one round of two, the second surface begins at `step 0`, the third at `step -1`). A line end follows, or with `-a` a
line end and `smoothing vertex locations <n> times`.

A step at the positions `x`:

1. the metric properties (a vertex without a normal is moved a little by them: `freesurfer-surfio.md`); the mean distance `h` from a vertex to its neighbours (all of the neighbourhood, the vertices left out not counted);
2. with `-intensity`, §5;
3. the gradient `g`, from 0: towards the target, `location (t - x)`, its length before the weight at most 0.25 mm; then, each when its weight is not 0 and in this order, the spring, the convexity, the normalized spring, the
   normal spring, the push off the surface itself (below), the quadratic curvature, the largest spring (below), the tangential spring, the angles;
4. `g` averaged `A` times over each vertex and its neighbours that take part (`float` sums, own value first, times the reciprocal of their number);
5. every vertex moved by `dt g`, at most 0.1 mm, where no face passes through another: `mris_place_surface.md` §9.3 with a table of faces of voxels `h` wide. (A face that `-label` took out is in no table, but the step still tests it at the new place as one of its vertex's own: a vertex beside the label can be held back by it.) `-angle` with a share changes nothing.

The push (`-norm w`): a table of the faces at the current positions with voxels `h` wide (as in 5); for each vertex, along its normal, the places at `a` = 0, `h / 2`, `h` ... below 0.2 mm (`double`, added up): in the table's voxel there the nearest face that is not its own on the normal's side (`freesurfer-surfio.md` §158.9: its distance `d` is a `float`; it need not lie in that voxel). The first `a` with one at `d` below 0.1 ends the search; one farther than that is passed over and the search goes on. The push, in `double` with 0.1 the `double`:
`s = (0.1 - d) / 0.1`, `f = min(3, w exp(1 / (20 (1 - s))))` (`w` the `float` widened; `exp` the C library's), and each coordinate of `g` becomes `(float)(g - f m)`, one rounding: the farther the face, the weaker, 3 at most. (**The distance `d` is what decides the last digits**: §136.6a works out how far the face's plane lies with a 3 x 3 matrix of `float`s and its SVD inverse, §158.9 rounds the way to the hit to `float` before it measures it. Read so, all 142 pushes of `-norm 0.2 -navgs 1 0 -s 0 -t 0.5 lh.groove 0.7` are FreeSurfer's bit for bit, in `d`, `f` and `g` (relay 57); with the plane's distance in `double`, as every textbook's test has it, 4 of the 142 distances and 25 of the pulls are.)
An example (FreeSurfer's own numbers, nine digits: enough for a `float`): `h / 2` = 1.47579014 mm, so only `a` = 0 is asked; the sixteenth step, vertex 361, the face (1424, 1416, 1425): `p` = (-14.108599, 1.1391523, -2.0978243), `n` = (-0.32180017, 0.01683506, -0.94665796), `t` = `d` = 0.0875046402, `f` = 0.211760773, `g` from (0.002696991, -0.0036014318, -0.032119989) to (0.070841648, -0.0071664373, 0.16834503).
The largest spring: the way to the farthest neighbour (the last of equals), times one `float`, the product of the scale `sqrt(original area / area)` and the weight (both `float`); neighbours that are left out count too.

With `n` above 1 each surface is written: `writing expanded surface to <lh|rh>.<b><%03d>...`, `<b>` the output's name after its first dot (`expanded` without a dot), in the working folder, 000 first (the start). With `-a` the start and the pial surface are smoothed before, with the line `smoothing vertex locations <n> times` before `writing expanded surface to ...000...` (without a share:
positions never read, all 0: FS-2068).

## 5. The intensity

Before each step's gradient: the volume at `o` and at `x` (trilinear). A vertex whose two values lie on two sides of the target, or whose own value is below it, or that is outside the volume, is held: its target becomes its place at that moment, once. The target is a `double` (`-intensity 85.899`). A vertex that is held **anew in this step** (its values lie on two sides of the target now, or its own is below it, or it is outside the volume; not one held before that is back above the value it started above) and whose value `v` differs from the target
by more than 10 has its pull multiplied by `min(10, |(double)(float)v - target| / 10)`: the pull of point 3 is rounded to `float` first, `(float)(location * d)`, then multiplied in `double` and rounded again, before the other terms are added. (`-max_spring` lets every held vertex go at the end of each step.) A negative target turns all this off.

## 6. The pial point of a vertex

The line from a white vertex to the pial surface should run parallel to its neighbours' lines. The surface's vertices are put on the sphere (`sphere`'s positions `c`, its radius `r`) and moved over it. A place `q` of the sphere has a pial point: the face whose centroid is closest among those `q` projects into
(perpendicularly, on or inside its edges; the search and its limits: `freesurfer-surfio.md`'s hash table of faces with voxels of the surface's mean voxel size (FS-2058), 4 or 8 shells; the closest face of all when none is found), and in it the corners' pial positions weighted by `q`'s barycentric coordinates (a third each when
they are outside).

**Without a sphere** (no `<hemi>.sphere` beside the surface) FreeSurfer's reader looks for a GIFTI file of that name, says ` ** failed to open GIFTI XML file '<name>.gii'` and `mrisReadGIFTIdanum: ERROR reading gifti <name>.gii`, and **the program goes on**: the positions `c` were never set (all 0), the metric properties give each vertex the small random move of one without a normal, and the search runs on that cloud. The result is a surface 8 mm from the right one (made head, `lh.white 0.5`: 7.2 mm from the white surface on average in place of 1.25), status 0 **(observed)**: FS-2380 (new; rule A: an error that names the file, status 1; `reproduce` as FreeSurfer). FreeSurfer's own numbers on that head (relay 58; larmorx's replica gives its surface to the last coordinate): all places are 0; the first measuring moves the vertices (surfio §40: every vertex in order, its three coordinates and then its neighbours', by up to 0.001 mm; one round is enough) and finds a total area of 0.0205 mm² and an area part of 7.822; the vertices are then put on a sphere of radius 22.20 mm, the **white** surface's mean radius
about the middle of its box, not about the origin. The trials measure 1,567,155, 1,568,696, 1,584,158, 1,743,911 and 3,831,512 mm² (area part 7.4235, 7.4183, 7.3645, 6.9078, 5.1207), half and one and a half times the best 5.8820 and 4.7024, **the parabola's place** 4.5767: the lowest, the step taken (0.21713). A second round begins; its pull is nothing, its step 0, and it measures the surface where it lies by then, on the sphere: 2,004,301 mm², area part 3.25436, which every later evaluation reads (the fifth chain: with it FreeSurfer's surface to the last bit).

The energy: for a vertex `v` with line direction `u(v)` (unit, from its white position to its pial point; a line shorter than `float`'s epsilon has none), `e(v)` is the mean of `|1 - u(v) . u(w)|` over its neighbours `w` (`float`, summed in `double`); `E(v)` the mean of `e` over `v` and its neighbours. The functional is half the sum of
`E` over the vertices, plus the nonlinear area term's error (`mris_sphere.md` §5) with weight 1 against the white surface's areas. Each evaluation puts the vertices on the sphere first and prints `min=0.000, parallel=<%2.4f: the first part per vertex>, normal=0.0000, spring=0.0000, ashburner=0.000,
tsmooth=0.000`.

**What the library takes this surface for** (the fifth chain's 85: with it three recorded hemispheres are FreeSurfer's in every vertex and line). It keeps the kind of the file it was read from: **no sphere**. So a distance is a chord, the scale in the area part's **pull** is 1 (the scale `r` of the error below stays), no face ever has a sign, and "a face is turned over" never happens.
With `-label` and a share (FS-2059): the table of the sphere's faces holds only the faces that take part, but **all** vertices and faces take part in the search and in the expansion after it, with the label's area as the original total area; the corners of the faces that were out are a border from then on (no spring and no tangential spring there). The vertices without a thickness take part again too, and move to their share like the others.
**Why a small label takes hours.** A vertex outside the label has none of the table's faces near it, so "the closest of all" is looked for: cube around cube of voxels (of the surface's voxel size, 1 mm), the empty ones asked too, out to the nearest face of the label: some `8 D^3` voxels for a vertex `D` mm away on the sphere of 100 mm, in each of the 25 to 30 searches a round makes for every vertex. The time grows with the number of vertices outside and with the cube of their distance. FreeSurfer's own, measured by the orchestrator (2026-12-28), a surface of 2,562 vertices, labels of
2,540, 2,450 and 1,900 of them: 107, 182 and 1,317 s; a whole head with a label of 2,500 vertices was not done after 11.5 hours. The answers do not depend on the empty voxels: a search that passes over them, or that goes no farther than the table does, gives FreeSurfer's file byte for byte (seven calls with large labels) in a second.

**One evaluation, exactly** (relay 56, for the fifth chain's 79 to 81). The energy line above belongs to each. (1) **An evaluation measures nothing**: the areas it reads are those last measured. They are measured at the places as read, before the first evaluation; in each trial, after its move and **before** the vertices are put on the sphere; and after the chosen step. So the evaluation at a round's start, the one after the last round and the last one read the areas of the last measuring (it shows in `ending sse`). The area part: with `r` a face's area times `(float)(the white surface's total area / the total area now)`, cut to `[-40, 40]`, the error is `log(1 + exp(10 r)) / 10 - r` (`double`), summed over all faces.
(2) Then every vertex is moved along its ray onto the sphere in `float` (`freesurfer-surfio.md` §158.1) **and stays there**, and gets its face: the closest one it projects into within 8 mm and 8 voxels, else the closest of all. (3) `E(v)` is §158.7's: the vertex's place projected once more, a face for it anew (4 mm, 4 voxels, else the closest of all), the line's end read there, its neighbours' at their own places in the faces of (2); a third of each corner where the place lies outside its face by more than 2^-23.

**The axes of a vertex: two surfaces at once** (relay 57; the text before it, "the tangent plane at the sphere's positions", was misleading). They are made once, before the first evaluation, by `freesurfer-surfio.md` §103 with

- the **normal** `n` of the vertex on the **white** surface (the metric properties of the surface as read, or as read again with `-o`; nobody computes a normal on the sphere before this), and
- the **places** `c` of the vertex and its neighbours on the **sphere**, as the file has them.

So: `t1 = n x (n_y, n_z, n_x)`, `t2 = n x t1`, each over its length (§94; when that `t1` is shorter than 0.001: `n x (n_y, -n_z, n_x)`); for every neighbour `w` that takes part (the whole neighbourhood: two rings, or `-nbrs`' number) `y = c(w) - c(v)`, `u = y . t1`, `v = y . t2`, `z = y . n`; the least-squares form `z = A u^2 + 2 B u v + C v^2`; of the matrix `(2A, 2B; 2B, 2C)` the unit eigenvectors
`(p1, q1)`, `(p2, q2)`, the one of the larger magnitude first; `e1 = p1 t1 + q1 t2`, `e2 = p2 t1 + q2 t2`. (A sign does not matter: it turns the slope round too.) The axes have length 1 and stand at right angles, in the **white** surface's tangent plane: on the made head they leave the sphere's by up to 55 degrees, 26 in the mean. A vertex left out (it takes part in the search all the same) keeps `t1`, `t2` of the normal it got
when the surface was read; one that takes part but has no face left (`-label`) has the normal 0, the axes 0 and no pull of its lines. Checked with a model of these lines on the made head: 2,562 vertices, five calls (1, 2 and 3 rings, a label, `-n 2 -a 3 -o`): every axis within 0.033 degrees of FreeSurfer's (`float`'s own limit there).

A worked example, FreeSurfer's own numbers (the open probe's made head, `-thickness lh.white 0.5 lh.out`; `h` = 0.7743943336; one round, its step 2.3479595753; all three vertices without a pull of the area's part, so the move is the step times `p`):

| | vertex 1000 | vertex 6 (turned round) | vertex 100 (left out of this move) |
|---|---|---|---|
| place `x` | 49.87188, 51.85324, 69.45529 | 72.82159, -52.31572, -44.27280 | -66.02100, -69.32832, -28.89313 |
| white normal `n` | 0.383520, 0.835020, 0.394531 | 0.303289, -0.532879, -0.789972 | -0.959214, -0.150783, -0.239109 |
| `e1` | 0.922425, -0.367261, -0.119377 | 0.909228, -0.086261, 0.407262 | -0.246029, 0.861852, 0.443487 |
| `e2` | -0.045214, -0.409709, 0.911095 | -0.285165, -0.841783, 0.458347 | 0.139206, 0.484227, -0.863797 |
| `E(x + h e1)`, `E(x - h e1)` | 0.0035037, 0.0039431 | 0.0040396, 0.0029824 | 0.0187535, 0.0054961 |
| `E(x + h e2)`, `E(x - h e2)` | 0.0037287, 0.0209417 | 0.0032160, 0.0033670 | 0.0039679, 0.0187535 |
| slopes `s1`, `s2` | -0.0002837, -0.0111139 | 0.0006826, -0.0000975 | 0.0085599, -0.0095466 |
| `E_0`, `E_1`, `E_2` | 0.0029798, 0.0029797, not asked | 0.0026490, 0.0149103, 0.0026490 (lower than `E_0` in the next digit) | 0.0029944, 0.0029947, 0.0187535 |
| `p` | -0.0002408, -0.0046576, 0.0100919 | 0.0006485, 0.0000232, 0.0002333 | 0.0000000, 0.0000000, 0.0000000 |
| place after the step | 49.87131, 51.84230, 69.47899 | 72.82312, -52.31566, -44.27225 | -66.02100, -69.32832, -28.89313 |

(The places after it are then put on the sphere; from them §6's end gives the pial points, and halfway to them lies FreeSurfer's surface: 2,557 of the 2,562 vertices within 0.001 mm, the other five the left-out ones of FS-2067.)

**The descent.** The axes; then the first evaluation, `S_old`. Rounds:

1. The gradient, from 0: the nonlinear area term's (`mris_sphere.md` §5, weight 1) at the positions as they are, `float`; then the vertices are put on the sphere and get their faces as in (2) above, and each vertex `x` gets its lines' part `p` **added** to it:
   with `h` = 0.1 times the mean distance between neighbours (`double`, of the last metric properties), `a_i = E(x + h e_i)`, `b_i = E(x - h e_i)` (each place worked out in `double`, rounded once), the slopes `s_i = (float)((a_i - b_i) / (2 h))` (the difference in `float`, the quotient in `double`); **these two numbers** over their length (`float`) when it is above 1; `p = -(s_1 e1 + s_2 e2)` (the sum in `float`).
   Then `E_0 = E(x)` and `E_1 = E(x + 0.2 p)`, **`p` alone, not the area's part**: when `E_1 > E_0` (strictly): `E_2 = E(x - 0.2 p)`; `E_2 < E_0`: `p` turned round; else `p = 0`: the vertex keeps the area's pull. All vertices read the same state (the neighbours' lines as the faces of (2) gave them).
2. **The step's length**, one for all vertices, `mean` the mean length of the gradient (`double` roots of `float` sums; when the longest is below 2^-23: a step of 0, and no evaluation here):
   an evaluation at the places as they are, `S_0`, **whose projection stays**: the trials start from there; trials `d` = `0.001 / mean`, times 10 each, while below `12.2 / mean` (five of them): each moves the vertices by `d g`, evaluates, and puts them back where they were; **the last of the lowest** at or below `S_0` is `D`, `S_D`. None: `D` = a tenth of the first, evaluated. Then `D / 2` and `3 D / 2`, evaluated. The parabola through these three (`mris_sphere.md` §5's fit in `float`; none: `singular matrix in quadratic form` on standard error): its lowest place `t = (float)(-b / a)`, evaluated when `a` is finite and not below 2^-23 in size and `t` lies strictly between `D / 10` and `10 D`.
   The step is the first with the lowest energy of `D / 2`, `D`, `3 D / 2`, 0 (with `S_0`) and `t`, in this order (without a parabola the first three only). So a round has 1 + 5 + (0 or 1) + 2 + (0 or 1) evaluations.
3. The vertices moved by it; the metric properties (after a step of 0 too: then of the places on the sphere); when a face is turned over, §10's smoothing of `mris_sphere.md` (its line); one evaluation, `S_new`, the projection included.
4. The end when `S_new` is 0, when **`100 (S_old - S_new) / S_new`** is below 0.1 (the whole functional, the area part included; `S_old` the last round's `S_new`, or the first evaluation), or when the step was 0. On the recorded heads after one round.

One more evaluation; then the faces turned over are smoothed away (`mris_sphere.md` §10: its line with the peak memory, always printed); one more evaluation, and `ending sse = <%f>` with its value. (The fifth chain's made head: 0.0069, the first; 0.0078, `S_0`: the vertices have been projected once more since, and the few that stand in the middle of a face read it otherwise; five trials; `D / 2`, `3 D / 2`, `t`; `S_new`; one; the line of the folds; one.)

**The end.** For each vertex, in the vertices' order, the pial point of its place **now** (`freesurfer-surfio.md` §158.2: projected again only when its distance from the centre is not the radius to within 2^-23; its face looked for anew, 8 mm and 8 voxels, else the closest of all with a third of each corner, **even when the place lies inside that face**: met where the sphere's faces are larger than 8 mm).

Every vertex takes part, those left out before too (FS-2059). The pial points replace the pial positions one after the other in the vertices' order, and a later vertex's point is made from the positions already replaced (FS-2067).

## 7. The end

One surface: `writing expanded surface to <output>...` (FS-2064); more: nothing further. `surface expansion took <m> minutes and <s> seconds.`, status 0. No surface asked for: FS-2063.

## 8. Threads and diagnostics

FreeSurfer runs the metric properties and the surfaces' reading on `OMP_NUM_THREADS`, everything else on one thread; its results are the same for any number.

**`-w <n>` and `-v <vertex>`: from the source alone. The official program is run with neither** (it can print its licence file); what follows is larmorx's replica's, a second reading of the source. The surface that is written is the same with them.

`-w <n>`, `<b>` the output's name after its first dot (§4), everything in the current folder:

- the log `<the output's last part>.log`, made anew: `writing log results to <log>` before `expanding surface ...` (`could not open log file <log>`, status 252). It holds the settings and nothing else: `tol=0.0e+00, sigma=0.0, host=unkno, nav=<most>, nbrs=2, l_repulse=0.025, l_spring=0.050, l_location=1.000` (a weight of 0 is not named; those of this program stand in the order `angle`, `repulse`, `surf_repulse`, `spring`, `spring_norm`, `tspring`, `nspring`, `location`, `curv`, `convex`; `-norm`'s and `-max_spring`'s weights are never named; `host=` is five letters of the variable `HOST`, `unkno` without it, `specs/mris_inflate.md` §7), `mom=0.00, dt=<%2.2f>`, the 23 lines of `specs/mris_inflate.md` §7 (`smooth_averages` is `-a`'s number, `SURFACES 3`), an empty line;
- with a share the settings of the search twice, two lines each (`tol=1.0e-01, sigma=0.0, host=unkno, nav=0, nbrs=2, l_nlarea=1.000, l_thick_parallel=1.000`, `using quadratic fit line minimization`), appended to a file named `<lh|rh>..out` (its own name is empty);
- for each surface `k` from 0, before its rounds: `writing target surface distances to <b>.target_dist.<k>.mgz` (written with the hemisphere before it, `lh.<b>.target_dist.<k>.mgz`: each vertex's distance to its target) and `writing target surface to <b>.targets.<k>` (the targets as a surface, with no hemisphere);
- a surface `<lh|rh>.<b><%04d>` before the first step (0000) and after every step whose number (counted over all rounds and surfaces, from 1) `<n>` divides; nothing is said.

`-v <vertex>`, on standard output, each number of a place or a pull as `%2.1f` or `%2.3f` as shown:

- before the rounds, `v <n>: moving outwards <%2.2f>mm` (a share: `v <n>: thickness=<%2.2f>, moving outwards <%2.2f>mm`, the thickness of the file times `<mm>`); for each surface `v<n>, target - <x> <y> <z>` (`%2.1f`); each `step ...` ends its line;
- in each step, in this order, for the terms that are on: with `-intensity` an empty line and `v <n>: orig (<voxel, %2.1f each>) = <value>, current (...) = <value>, marked <0|1>, ripped <0|1>`, then, when it is held, `resetting target location from (...) to (...)`; `l_location: targ (%2.1f, %2.1f, %2.f), current (%2.1f, %2.1f, %2.1f), del (...), norm=%2.1f, dot=%2.3f` (`del` the pull, `norm` the way left, `dot` the pull along the normal); `v <n>, increasing weight of intensity term by %2.1f (val=%2.1f)`; `v <n> spring term:         (%2.3f, %2.3f, %2.3f)`;
  `v <n> convexity term: (...)`; `v <n> spring norm term: (...)`; the push's `v <n> surface self intersection at distance %2.3f` and, after a tab, ` intersection scale %2.2f, vector (%2.2f, %2.2f, %2.2f)`; `v <n> curvature term:      (...), e=%2.1f` (and a file `qcurv.dat` in the current folder, new each step: a line `<neighbour> <u> <v> <z>` as `%f` for each); `v <n> spring max term:     (...)`; the angles: for each corner 0 to 2 of each of the vertex's faces `face <f>, ano <c>, orig angle %2.1f, current angle %2.1f, delta %2.1f` and, after a tab, `v <n>, area/angle term = (%2.3f %2.3f, %2.3f)` (so spelled); the normal and tangential springs say nothing;
- after the averaging `before averaging <A> times dot = %2.2f ` and ` after dot = %2.2f D = (%2.2f, %2.2f, %2.2f), N = (%2.1f, %2.1f, %2.1f)` (the pull along the normal before and after, the pull, the normal), one line (none in a round with `A` = 0);
- in the search (§6): `E_parallel: vno = <n>, E = %f` before each energy line; at a round's start `v <n> curvature = %2.5f, position = (%2.3f,%2.3f,%2.3f)`, `v <n>: C=(place on the sphere) W=(white) P=(pial point) DX=(...)`, for each of its faces `face <f>, orig area %2.2f, area, %2.2f, delta = %2.2f` with its `area/angle term`, and `l_thick_parallel: v <n>: E0=%f, E1=%f, dE = (%2.3f, %2.3f), e1 = (%2.1f, %2.1f, %2.1f), e2 = (...), DX = (%2.3f, %2.3f, %2.3f)`.

## 9. The defects

FS-2057 to FS-2068, FS-1536, FS-1861, FS-29 (`larmorx_core::defects` says what each does and what larmorx does).

## 10. Validation plan

1. `validation/investigations/freesurfer-mris-expand-probe/compare.py` (open; its README): every option, message and failure on made surfaces of 2,562 vertices, calls drawn at random (`--random 200`), sMRIPrep's call on a recorded head; `seeded.py`: the random shares.
2. The clean room is judged on the surface: the distance from FreeSurfer's vertex by vertex (mm) on the recorded heads, beside FreeSurfer's own change when a vertex in a thousand of the white and pial surfaces is moved by 0.001 mm (`docs/validation/freesurfer-mris-expand.md`), and no face through another.
3. Speed: sMRIPrep's call takes FreeSurfer some 15 minutes a hemisphere: two thirds of it look for faces of the sphere (§6), most of the rest is the step (§4, 5.). Neither needs it: the lines around a vertex change only by its own, and once the vertices have slowed down few of them can meet anything.
