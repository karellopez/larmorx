# `mris_register` (FreeSurfer 8.2.0): program-level behaviour spec

**A program-level spec**, after `specs/freesurfer-mri-ca-register.md`, `specs/freesurfer-mri-em-register.md` and
`specs/freesurfer-mris-sphere.md`, whose form it keeps. It describes the whole program: what it reads, what it writes, the energy it
lowers and how FreeSurfer lowers it, so that a clean room can design its own, much faster implementation and be judged on the program's
output against FreeSurfer's own spread (`docs/porting-guide.md` §3 and "Program-level clean rooms for the heavy programs"; PLAN.md §11.3).
Written by the spec writer (FreeSurfer's foundations, track E, relay 45) from FreeSurfer 8.2.0's source, its documentation, black-box runs of
the official program and the replica author's `specs/mris_register.md` (below); behaviour, maths, conventions, messages and the validation
plan, never code or routines (`docs/porting-guide.md` §1). What black-box runs confirmed is marked **(observed)**.

Each rule of the method is marked:

- **MUST**: the model itself, a default, or a detail measured to move the result: the clean room keeps it.
- **FREE**: how it is computed (order of operations, data layout, precision, threads, how the energy is lowered, how the folds are
  removed): the clean room chooses, within what §6 judges.

**The two specs of this program.** `specs/mris_register.md` (the replica author's: **"the options spec"** below, with its section) states every
option's effect in full, operation by operation. This file states recon-all's call completely, as mathematics, and points there for the
rest. A clean room does not follow the options spec's roundings and orders for recon-all's call: §4 here is enough.

**Status (relay 45 of the spec writer, 2026-12-23).**

| Part | State |
|---|---|
| §1 Where it runs, §2 The command line, §3 The files | READY |
| §4 The method | READY: checked by a model written from this text, against FreeSurfer's energies step by step (§6.5) |
| §5 Standard output and standard error | READY |
| §6 The validation plan and FreeSurfer's measured spread | the tool READY; **the judging rule (§6.3) FINAL (relay 46)** |
| §7 The speed plan, §8 Defects, §9 Open items | READY |

**Whoever implements it must not open** FreeSurfer's source, the replica crates (`crates-freesurfer/`), the findings
`docs/findings/freesurfer-*.md`, `docs/freesurfer/`, the closed probes and models (`validation/probes/fs-*`,
`validation/investigations/freesurfer-mris-register-spec-check/`), nor `docs/parts/`. Allowed: this file, the other specs, the papers,
FreeSurfer's documentation and black-box runs of the official program.

**Papers.** Fischl B, Sereno MI, Tootell RBH, Dale AM (1999), *High-resolution intersubject averaging and a coordinate system for the
cortical surface*, Human Brain Mapping 8:272-284 (the method); Fischl B, Sereno MI, Dale AM (1999), NeuroImage 9:195-207 (the distances and
folds, as in `specs/freesurfer-mris-sphere.md`).

## 1. Where it runs

`mris_register` moves a subject's spherical surface so that its folding pattern lies on an average one. recon-all runs it once per
hemisphere in both streams, in the subject's `scripts` folder (`?h` is `lh` or `rh`):

    mris_register -curv -threads <n> ../surf/?h.sphere $FREESURFER_HOME/average/?h.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif ../surf/?h.sphere.reg

| Reads | Writes | Read by |
|---|---|---|
| `?h.sphere` (`mris_sphere`'s), `?h.sulc` (the sulcal depth), `?h.smoothwm` (the smoothed white surface), the atlas; `?h.sphere` once more as the canonical surface (not used by this call) | `?h.sphere.reg` | `mris_ca_label` (the parcellations `aparc`, `aparc.a2009s`, `aparc.DKTatlas`), `mris_jacobian`, `mrisp_paint` (`?h.avg_curv`), and every map between the subject and fsaverage |

FreeSurfer's times on the twelve recorded hemispheres **(observed, recon-all's logs)**: 234 to 1,044 s at one thread (1.7 hours for the
twelve), 128 to 457 s at four; the first search over rotations 10 to 17 s of it. Peak memory about 230 MB of data. The replica: 102 / 47 / 66 s against
FreeSurfer's 455 / 280 / 295 s at 1 / 4 / 8 threads (ds000228-sub-pixar008's left hemisphere, other jobs beside: a first estimate).

**Where the time goes**: about 100 to 145 steps, each the gradient, its averaging over up to 16,384 rounds of neighbours, and nine or ten
energies of the whole surface (1,000 to 1,300 energies a run); then, on five of the twelve recorded surfaces, **1,000 smoothing steps** that
circle around the last 8 to 71 folded faces (§4.7) and change nothing else (§7).

## 2. The command line

`mris_register [options] <surface> <template> <output>`: the options spec's §1 (every option, its message and default) holds as it is (MUST).
In short:

- options are read while the next argument starts with `-`, compared without case; an unknown one: `unknown option <argument>` on standard
  error, status 1; fewer than three arguments left: the help on standard output, status 1; `--version`: `mris_register freesurfer 8.2.0`, status 0;
- recon-all's options: `-curv` (the smoothed white surface's curvature as the second feature: the default; no message), `-threads n`.

**Exit statuses (observed)**: 0 after a surface is written; 1 for the help and an unknown option; 252 for a number that cannot be read after
`-tol`; 255 for a surface or a template that cannot be read; 139 for a missing value, where the default gives a clear error and status 1
(FS-1584). **A curvature file that cannot be read** (`?h.sulc` missing) (FS-1752): `error: MRISregister: could not read curvature file '<name>'`, no output,
and status **0** in FreeSurfer: a script goes on without the registration; status 1 by default (rule A), 0 with `reproduce`.

Other options than recon-all's: the options spec. A first clean room may answer an option it does not have yet with a clear error and status
1, listed in its record; the judged call is recon-all's.

## 3. The files

- **The surfaces**: triangle files (`specs/freesurfer-mris-sphere.md` §3.1). The sphere gives the start, the faces, and what is copied to the
  output; `<the sphere's folder>/<lh|rh>.smoothwm` (`lh` or `rh` as the sphere's file name starts) the distances and face areas to keep and
  the second feature.
- **The sulcal depth** `<folder>/<lh|rh>.sulc`: a curvature file (`ff ff ff`, three 32-bit big-endian integers: the vertex count, the face count, 1;
  then one 32-bit big-endian float a vertex).
- **The atlas**: a TIFF file of nine pages (`specs/freesurfer-io.md`'s images), each 256 columns by 512 rows of 32-bit floats **though the file does not say
  that its numbers are floats** (a reader that trusts the tags takes integers). **The rows are the map's as they stand in the file (MUST)**: the page's orientation tag is 4 (bottom-left), and the page's first
  row is row 0 of the map; a page that says 1 (top-left) holds row 511 first (`specs/freesurfer-io.md` §148 item 4: row `r` of the file is the map's row `r` for 4, `h - 1 - r` for 1). A reader that applies the tag itself (Pillow does) turns such a page over: turn it back. A `.mgz` or NIfTI map: the
  options spec. Pages 0 to 2 belong to the inflated surface's curvature (not used here), **3, 4, 5** to the sulcal depth, **6, 7, 8** to the smoothed white
  surface's curvature: the average, its variance over the subjects, the count of subjects (40 in the first element; not used).
- **The output** (MUST): `specs/freesurfer-mris-sphere.md` §3.2: the same vertices in the same order at their new places on the sphere of 100 mm, the
  same faces, the input's real-RAS flag and geometry, its command lines and then this program's.

## 4. The method

### 4.1 Overview (MUST, in this order)

1. The start: the sphere centred (the middle of its bounding box moved to 0: at most 0.004 mm on the recorded spheres) and projected onto the 100 mm sphere; the distances and areas to keep, from the smoothed white surface (§4.2).
2. For the **sulcal depth**, then for the **mean curvature** of the smoothed white surface: at four widths of blurring, 4, 2, 1 and 0.5 (in
   pixels of the atlas's map), the subject's feature and the atlas's are blurred on the sphere and normalized (§4.3), and the surface moves along the
   sphere down an energy (§4.4) that asks for the same feature as the atlas's and for as little distortion as possible (§4.5).
3. Before the first descent, one rotation of the whole sphere is searched (§4.6).
4. The last folds are removed (§4.7).

Positions are `p_v`, unit vectors `u_v = p_v / 100`; `N1(v)` the vertices that share an edge with `v`; a face is **folded** when its corners run the
other way round as seen from outside (`specs/freesurfer-mris-sphere.md` §4.1).

### 4.2 What is kept (MUST)

- `D_vj`, for `j` in `N1(v)`: the straight distance between the two on the smoothed white surface; `A⁰_f`: its face areas.
- **They are compared with the sphere's without any scale.** The area scale is the sum of the sphere's face areas at the start over the sphere's own
  area: 1 to four decimals **(observed: 0.99996)**, never the ratio of the two surfaces' areas. A hemisphere of 80,000 mm² on a sphere of 125,664 mm²
  has distances about a quarter longer there than on the cortex, and the energy keeps pulling every edge shorter, which it cannot have. FreeSurfer's atlas was made so; `mris_sphere`, by contrast,
  scales. (`s² = Σ|A_f| / (4 π 100²)` at the start; a clean room may take 1.)
- `q`: the mean count of vertices within **three** rings of a vertex (about 37), although only the first ring's distances are compared: the
  distances' pull (§4.4) is divided by it, not by 6. FreeSurfer keeps this on purpose (the options spec's §3 item 1).

### 4.3 The features (MUST)

**The map.** 256 columns `u` by 512 rows `w`: a direction with the angle `φ` from the +z axis and the azimuth `θ` around it (from +x towards +y, 0 to 2π) lies at `u = 256 φ/π`, `w =
512 θ/2π`. Rows are cyclic. Past a pole (`u` below 0, or 256 and more) a column is folded back, `-u` or `511 - u`, and its row moves by half a
turn (256).

- **From the surface to the map**: every vertex goes to its nearest pixel; a pixel takes the mean of its vertices; then, pass after pass until every pixel
  has a value, each empty pixel takes the mean of the filled ones among the nine around it (values of the pass before).
- **From the map to a point**: bilinear.
- **The blur** of width `s`: each pixel becomes the weighted mean of the pixels `i` columns and `j` rows away with the weight `exp(-(i² + j² sin²φ) / s²)` (no 2 in the
  denominator), `φ` the pixel's own angle; `i` and `j` run to half of `min(4L, sqrt(L² + L²/sin²φ))`, `L = 6s + 1` rounded (one more when even).
  The weight is a product, so the columns can be summed first and the rows after.

**The two features.** The sulcal depth as read. The mean curvature of the smoothed white surface: at a vertex `v` with the normal `ν` (the unit mean of its faces' unit
normals), every vertex `j` within three rings gives its height `h_j = ν · (p_j - p_v)` and its place `(a_j, b_j)` in the tangent plane; the least-squares fit of `h = c₁ a² + 2 c₂ a b + c₃ b²`; the mean curvature is
`c₁ + c₃`. **An ill-conditioned fit** (the 3 x 3 normal matrix has a smallest singular value below 1.2e-7, or 500,000 times below its largest; a
handful of vertices, where the mesh is folded into a point): half the sum of the largest and the smallest `h_j / (a_j² + b_j²)` over the neighbours.
Such vertices reach thousands per mm where the rest lies within ±0.5, and set the standard deviation of the whole feature on some surfaces
(**observed**: 13.8 on ds005454-sub-16's left hemisphere, 2.6 on ds005003-sub-RS001's, 0.24 to 0.40 on the ten others); the second normalization below takes the scale back
out, but their own blurred spot stays.

**Normalized** means: minus the mean over the vertices, over the standard deviation. For each feature `C` (normalized once, at the start of its turn) and each width `s`:

1. `S` = the blur of the map of `C` at the vertices' **present** places; `c_v` = `S` sampled at `p_v`, normalized: the subject's feature.
2. `T` = the blurred average map of the atlas sampled at the present places, normalized over **this subject's** vertices, and made a map again from
   the vertices (as `C` was). So the target's contrast is set by the subject's own sampling.
3. `V` = the blurred variance map; `σ(p) = sqrt(V(p))` (4 where it is 0).

`c_v`, `T` and `σ` then stay as they are while the surface moves at this width.

### 4.4 The energy (MUST)

`E = w_c Σ_v ((c_v - T(p_v)) / σ(p_v))² + w_d Σ_v Σ_{j ∈ N1(v)} (d_vj - D_vj)² + w_p Σ_f (A_f - A⁰_f)² + w_n Σ_f [ln(1 + exp(10 A_f)) / 10 - A_f] +
w_s Σ_v Σ_{j ∈ N1(v)} d_vj²`

with `d_vj = 100 · angle(u_v, u_j)`, `A_f` the face's area on the sphere (negative when folded), the exponent cut at ±400.

| | correlation `w_c` | distances `w_d` | face areas `w_p` | folds `w_n` | springs `w_s` | tolerance `τ` |
|---|---|---|---|---|---|---|
| the sulcal depth, all four widths | 1 | 5 | 0.2 | 1 | 0 | 0.5 |
| the mean curvature, all four widths | 0.05 | 5 | 0.2 | 1 | 0.5 | 1 |
| the folds left at the end (§4.7) | 0.0005 | 0.05 | 0.002 | 100 | 0.005 | 0.1 |

**The direction of descent** is not the exact gradient (MUST: it decides which of many minima is reached):

- correlation: `-(w_c / σ) (T(p_v) - c_v) ∇T(p_v)` (one division by `σ`, not two), `∇T` along the sphere from differences over a tenth of the mean
  edge length to either side in two perpendicular directions;
- distances: `(w_d / q) Σ_j (d_vj - D_vj) e_vj`, `e_vj` the unit vector from `p_v` to `p_j`, then its part along the vertex normal taken out;
- face areas and folds: `δ = (w_p + w_n / (1 + exp(10 A_f))) (A_f - A⁰_f)`; with `a = p_1 - p_0`, `b = p_2 - p_0` and `ν` the face's unit normal turned outwards, its corners get
  `(b × ν - a × ν) δ`, `-(b × ν) δ`, `(a × ν) δ`;
- all this is averaged (§4.5); **then** the springs are added, unaveraged: `w_s (mean of p_j over N1(v) - p_v)`.

### 4.5 The descent

**One integration** at `c` averages, at most 25 steps, is `specs/freesurfer-mris-sphere.md` §4.5's: the direction averaged `c` times over each vertex and its immediate neighbours (MUST as a filter, FREE in how), the line search over `0.001/μ,
0.01/μ, ...` below `12.2/μ` and the parabola (FREE: any that lowers `E` as well), the end when a step lowers `E` by less than `τ sqrt((c + 1) / 1024)` percent, after 25
steps, or without movement.

**One epoch** from `c`: one integration at each of `c`, `c/4`, `c/16`, ... (whole numbers) down to 0 (MUST: from coarse to fine).

**In all** (MUST, but for the numbers of steps): with the sulcal depth at width 4, an epoch from **16,384**, then one from 1,024; at every other width of either feature, one from 1,024. (16,384 averages spread a movement over some 130 edges, about 140 mm: a fifth of the way round the
sphere.) What FreeSurfer does on ds005454-sub-16's left hemisphere **(observed)**: the correlation's part falls from 1,027,927 to 131,210 in the first epoch, some twenty steps, while the distances' grows from 1,128,638 to 1,393,400. **The other 350 energies of
the sulcal depth change almost nothing**: the second epoch and the three finer widths lower `E` by 0.005 to 0.04 % each, most of their integrations by nothing. The mean curvature's four epochs then give back distortion: the distances' part falls to 1,114,500 and the springs' from 605,800
to about 548,000, while the correlation's stays where the blur puts it. So the first epoch decides where the sphere lies.

### 4.6 The first rotation (MUST: the outcome; FREE: how it is found)

At width 4 of the sulcal depth, before the first epoch, the whole surface is turned by the angles `(α, β, γ)` that make

`Σ_v |c_v - T(R p_v)| / σ(R p_v)` least (magnitudes, not squares), with

`R p = (x₂ cos α + y₁ sin α, -x₂ sin α + y₁ cos α, z₂)`, where `y₁ = y cos γ - z sin γ`, `z₁ = y sin γ + z cos γ`, `x₂ = x cos β - z₁ sin β`, `z₂ = x sin β + z₁ cos β`.

`c`, `T` and `σ` stay those of the unturned surface. FreeSurfer looks on a grid of half-degree steps between -32 and 32 degrees: nine values an angle, 7.5 degrees apart, around 0; around the best again while it changes; then with the stride halved (15, 7, 3, 1
steps of the grid). It tries about 3,400 rotations **(observed)**.

**The sum has more than one minimum.** On ds005454-sub-16's right hemisphere two lie 14 degrees apart with sums that differ by less than 3 %, and FreeSurfer ends in one or the other as its input sphere is:
in one with recon-all's sphere, whatever last bit is changed, in the other with four spheres of other random numbers (§6.4; `docs/findings/fs-mris-register-another-minimum.md`). **The lower sum is not always the better place**: with recon-all's sphere it is the one that ends with the lower correlation, and a search begun at the other goes back to it.
A finer or a repeated search is a FREE improvement where it ends at the lower sum.

### 4.7 The last folds

When faces are folded after the last width: one more epoch from 64 averages with §4.4's third line of weights, the last width's `c`, `T` and `σ`. Then `specs/freesurfer-mris-sphere.md` §4.6: the
corners of folded faces moved to their neighbours' mean, at most 1,000 times (FreeSurfer's steps are numbered on from the registration's 100 to 145, so its first one that does not lower the count takes the neighbours in at once).

**MUST**: the vertices that move here are those of folded faces and their near surroundings; no more folded faces are left than FreeSurfer leaves (§6.3). **FREE**: how. FreeSurfer has 6 to 159 folded faces before the smoothing and 1 to 71 after it
**(observed)**; a clean room is expected to leave none, but where the input sphere is folded already (`mris_sphere` leaves 7 to 74 on five of the twelve recorded surfaces).

## 5. Standard output and standard error (MUST: the forms)

One line each, in this order; **(e)** on standard error, the others on standard output. Numbers that follow the descent are the program's own; a clean room that descends otherwise prints the same kinds of lines for its own steps, or leaves out the lines marked (search).

1. An empty line, `cwd <folder>`, `cmdline <the command and a blank>`, an empty line; `0 inflated.H`, `1 sulc`, `2 smoothwm (computed)`; `8.2.0`, `  8.2.0`; (e) `reading surface from <surface>...`, `reading template parameterization from <template>...`; the image reader's lines, one per page
   (`TiffReadStrippedImage(): read strip image 256 x 512, nsamples = 1, bits_per_sample = 32`).
2. `MRISregister() -------`, `max_passes = 4 `, `min_degrees = 0.500000 `, `max_degrees = 64.000000 `, `nangles = 8 `; the parameters' lines (fixed in recon-all's call but for `host=`; the options spec's §3 and `specs/mris_inflate.md` §7); `--------------------`; (e) the parameters' first two lines again.
3. `1 Reading <h>.sulc`, `curvature mean = %2.3f, std = %2.3f` (`C`'s), then per width two more such lines (the target's, then the subject's, before their normalization); after the first width's two: `Starting MRISrigidBodyAlignGlobal()`, `Starting new
   MRISrigidBodyAlignGlobal_findMinSSE()`, `  new MRISrigidBodyAlignGlobal_findMinSSE min @ (%2.2f, %2.2f, %2.2f) sse = %2.1f, elapsed since starting=%6.4f min` (`α`, `β`, `γ` in degrees and the sum), `MRISrigidBodyAlignGlobal() done %6.2f min`; (search) `singular matrix in quadratic form`.
4. `2 Reading smoothwm`, its nine lines; (e) the parameters' two lines with the second feature's weights.
5. `MRISregister() return, current seed 0`; `-01: dt=0.0000, %3d negative triangles  VmPeak %d`; (search) per smoothing step `%03d: dt=%2.4f, %3d negative triangles`, `expanding nbhd size to 1`; when folds are left `%03d: %d negative triangles`.
6. (e) `writing registered surface to <output>...`; `registration took %2.2f hours`; `#VMPC# mris_register VmPeak  %d`; `FSRUNTIME@ mris_register %7.4f hours %d threads`.

`register.py forms` compares a run's kinds of lines with FreeSurfer's.

## 6. The validation plan

### 6.1 The tool

`validation/investigations/freesurfer-mris-register-compare/register.py` (open; it holds no FreeSurfer code; its README has every command). It runs
FreeSurfer's programs as black boxes through the oracle-output cache on the six recorded heads' spheres, both hemispheres, and a candidate on the same inputs.

### 6.2 The measures

A run's `?h.sphere.reg` against FreeSurfer's of the same input:

- **`registered.mean`, `registered.p95`**: the distance along the sphere between the two places of each vertex (mm): its mean and its 95th percentile. No rotation is taken out: where the sphere lies is the result.
- **`labels.*`**: FreeSurfer's `mris_ca_label` on either sphere: the share of vertices with the same `aparc` and `aparc.a2009s` label, and the mean Dice over the `aparc` regions.
- **`jacobian`**: `mris_jacobian`'s file on either sphere: the mean of `|log₂|` of their ratio.
- **`atlas.*`** (each sphere by itself): the rank correlation over the cortex of the head's own sulcal depth, and of its smoothed curvature, with the atlas's painted at the registered vertices: how good the registration is.
- **`sphere.*`** (each sphere by itself): `specs/freesurfer-mris-sphere.md` §6.2's folded faces, distance error (per cent) and area error against the smoothed white surface: what the registration cost.

### 6.3 The judging rule: FINAL (2026-12-23, before any candidate existed; item 5's version 2 of 2026-12-25)

Its form was proposed by relay 45 and decided by the orchestrator, with more runs than proposed (twelve of FreeSurfer's a surface, seven of the candidate's); the numbers are relay 46's, from FreeSurfer's runs alone. **No part of it changes after a candidate's result.** One thing could
still change a number: an official run that is not the replica's (§6.4); none has been so far.

**A candidate runs 84 times, at one thread count that the report names**: recon-all's call on each of the twelve recorded spheres and on six with a last bit changed (`e1` to `e6` of §6.4). Each run is measured (§6.2) against **FreeSurfer's run on
the same input**. The trial is judged once, as a whole; every figure is shown (`register.py trial`). It passes when all of these hold:

1. **Each run** ends with status 0; it holds the input's vertices and faces in their order, every vertex at 100 mm within 0.001, the other contents of §3 as FreeSurfer's run has them; it prints the same kinds of lines (§5). (The tool judges all of this since 2026-12-25; before, it judged the status and the faces and printed the rest.)
2. **Agreement, pooled**: each measure of the table's first six lines, averaged over the surfaces' means of seven runs, is no further from agreement than **FreeSurfer's own average over the same surfaces plus a one-sided 99 % margin**,
   `2.3263 x sqrt(Σ sd² (1/6 + 1/7)) / n`. FreeSurfer's own values are the 66 pairs of its twelve runs on a surface: the recorded one, six with a last bit of the sphere changed (`e1` to `e6`), and five with its exact arctangent, on the recorded sphere and on `e1`'s to `e4`'s (`a1` to `a5`; §6.4); `sd` is a
   surface's standard deviation over the pairs, `n` the number of surfaces.
3. **As good a registration, at no higher cost**: the two correlations with the atlas, less FreeSurfer's on the same input, averaged alike, are at least minus their margin; the folded faces, the distance error and the area error, less FreeSurfer's, at most their margin. Better always passes. (FreeSurfer's
   values are its eleven other runs less the recorded one; `1/6` is `1/11`; the limit is the margin alone.)
4. **No surface far off**: no surface's mean displacement over its seven runs is above twice the largest of FreeSurfer's own pairs on any surface (1.44 mm: 2.89). It catches a failure, not a difference.
5. **A surface with two minima is watched, not averaged (version 2 of this item, 2026-12-25; version 1 below).** A surface that one of FreeSurfer's own runs registers more than 5 mm from another (its runs on the same sphere, and on the spheres of `mris_sphere`'s four other seeds) is left out of items 2 to 4: today
   ds005454-sub-16's right hemisphere, and no other. FreeSurfer's runs there fall into **places**: two runs whose registered spheres lie within 5 mm of each other, on average over the vertices, share a place. Of the candidate's seven registered spheres there:
   - each lies within 5 mm, on average over the vertices, of at least one of FreeSurfer's runs; the nearest run's place is its place. A third place fails here;
   - **in each place where one or more of them end, their sulcal depth's correlation with the atlas, averaged over the `k` that end there, is at least FreeSurfer's average in that place less `t x sd x √(1/12 + 1/k)`**, `t = 2.718`.
   FreeSurfer's runs alone decide which surfaces and which places these are. The table after item 5's reasons has the numbers.

| measure | surfaces | FreeSurfer's own: average (least to largest) | limit |
|---|---|---|---|
| registered.mean | 11 | 0.2943 (0.02309 to 1.444) | <= 0.3692 |
| registered.p95 | 11 | 0.6882 (0.0575 to 3.222) | <= 0.8778 |
| labels.aparc.agree | 11 | 0.9888 (0.9648 to 0.9978) | >= 0.9873 |
| labels.aparc.dice | 11 | 0.9846 (0.9425 to 0.9973) | >= 0.9825 |
| labels.aparc.a2009s.agree | 11 | 0.9699 (0.9318 to 0.9932) | >= 0.9666 |
| jacobian | 11 | 0.03001 (0.004484 to 0.1428) | <= 0.03556 |
| atlas.sulc_r, less its own | 11 | 5.91e-05 (-0.02462 to 0.02856) | >= -0.001701 |
| atlas.curv_r, less its own | 11 | -0.001686 (-0.01881 to 0.0206) | >= -0.001725 |
| sphere.folded, less its own | 11 | -0.008264 (-9 to 7) | <= 0.5503 |
| sphere.distance_error, less its own | 11 | 0.009417 (-0.5222 to 0.7764) | <= 0.05303 |
| sphere.area_error, less its own | 11 | 0.0001879 (-0.01307 to 0.05183) | <= 0.002077 |

**Item 5's places, from FreeSurfer's runs alone** (`register.py limits`):

| ds005454-sub-16 rh | runs that end there | the correlation of its twelve runs: average (sd; least to largest) | limit for the average of 7 runs (6, 5, 4, 3, 2, 1) |
|---|---|---|---|
| place 1, where recon-all's run ends | the recorded one, `e1` to `e6`, `a1` to `a5`; `r1`, `t1` to `t8` | 0.6263 (0.0098; 0.6136 to 0.6418) | 0.6137 (0.6130, 0.6122, 0.6110, 0.6092, 0.6060, 0.5987) |
| place 2, the better one | `b1` to `b12`; `s1` to `s4` | 0.6953 (0.0073; 0.6849 to 0.7080) | 0.6859 (0.6854, 0.6848, 0.6839, 0.6825, 0.6802, 0.6747) |

- **How the place is told.** No two of FreeSurfer's runs measured in one place are more than 3.4 mm apart, and none of place 1 is nearer than 18.2 mm to one of place 2 (`band.json`): 5 mm parts them whatever the run.
- **Which runs make the average.** Twelve in each place, all on the recorded sphere or with a last bit or the arctangent changed, as the candidate's inputs are. In place 1 the twelve of item 2. FreeSurfer's runs on that sphere never end in place 2 by themselves (§6.4), so `b1` to `b12` are begun there: the same
  twelve inputs, the sphere first turned as a whole to where `s1`'s run ended (the rotation of least squares from the recorded sphere), registered with recon-all's arguments and `-norot` (no search). The runs on other spheres (`s1` to `s4`) and on turned ones (`r1`, `t1` to `t8`) show where a place is and make no
  average: another sphere's correlation spreads twice as widely.
- **Why `t = 2.718`, not 2.3263.** The spread is known from one surface's twelve runs, not from eleven surfaces' together: Student's one-sided 99 % for eleven degrees of freedom. With 2.3263 FreeSurfer would fail in 2.1 to 2.5 % of the trials.
- **What each version finds** (`register.py chance`; the candidate's seven drawn from FreeSurfer's own runs: each run's distance to its surface's average, in standard deviations, of all twelve surfaces together):

| seven runs of | version 1 fails | version 2 fails |
|---|---|---|
| FreeSurfer itself | **0.354** | **0.015** |
| a program whose correlation is truly 0.005 lower: place 1; place 2 | 0.600; 0.681 | 0.095; 0.157 |
| 0.01 lower | 0.792; 0.895 | 0.332; 0.571 |
| 0.02 lower | 0.981; 0.999 | 0.914; 0.996 |
| 0.05 lower | 1.000; 1.000 | 1.000; 1.000 |

  Without a model, taking every seven of a surface's twelve runs as the candidate's beside the other five, on all twelve surfaces (9,504 ways): version 1 fails 58 %, version 2 (with five runs' `t`) 1.5 %. A program 0.05 worse has no chance, one 0.02 worse little; one 0.01 worse passes in two trials of three in place 1 and in
  two of five in place 2: version 1 found it more often only at the price of failing FreeSurfer too. The eleven other surfaces' average (item 3) finds 0.0017.

**Version 1 of item 5** (2026-12-23 to 2026-12-25), its second half word for word: "There each of the candidate's seven registered spheres lies within 5 mm, on average over the vertices, of at least one of FreeSurfer's runs, and its sulcal depth's correlation with the atlas is at least the lowest of FreeSurfer's runs there: a better
search may end in the better place, not in a third one. FreeSurfer's runs alone decide which surfaces these are."
**Why it was replaced**: it holds the lowest of a few runs to the lowest of a few others. Of nineteen runs of one kind the lowest is among a given seven in 7 cases of 19, whatever the program: with it FreeSurfer passes the whole rule in 63 % of the trials, not in 98 %. It happened to FreeSurfer: of eight further runs on this surface that
end in place 1 (`t1` to `t8`, §6.4) two lie below the lowest of the twelve (0.6106 and 0.6132, for 0.6136); the first seven of them in a candidate's place fail version 1, and pass version 2 (average 0.6304).
**What version 2 holds for.** Two trials of a candidate were judged by version 1 and failed it; that verdict stays. Version 2 was written by this text's author from FreeSurfer's runs alone, without having seen any result of a candidate. It holds for a **new trial**, on inputs no trial has run on: the seven spheres `e21` to `e27` in the place of the
recorded one and `e1` to `e6`; judged once, as a whole, by all five items. The runs of the two earlier trials read again by version 2 (`register.py trial --rule 2 --inputs ...`) are information, never a verdict; `--rule 1` still judges by version 1.
**The limits of items 2 to 4 stay as they are.** FreeSurfer's own runs on the seven new inputs are not among the twelve the limits come from, so a program as good as FreeSurfer might fail them more often than the 2 % meant. How that would be settled was written down before a number was seen: above 95 % of the draws the limits stay, below it the seven
runs join the twelve and the limits are computed anew. FreeSurfer's runs on `e21` to `e27` of the twelve surfaces (84, by larmorx's replica under `reproduce`), each measured against its twelve and against each other (1,260 pairs: `band-new.json`), with one of FreeSurfer's other eighteen runs of the surface drawn for each new input in the
candidate's place: **98.0 %** pass items 2 to 4, 96.6 % item 5 too. (The simulation from which the counts below come had said 94 to 97 % for each distance alone: its tails are heavier than the runs'.) `register.py trial` itself with FreeSurfer's runs `e1` to `e6` in the place of a candidate's on `e21` to `e26`, `a1` on `e27`, passes every item but
one: `a1` prints the line that tells of its arctangent. (The official program has run all 84 since, by 2026-12-25: every coordinate of every sphere is the replica's.)

**Why this yardstick.** `mris_register` draws nothing at random; what it does differently for no reason is what a last bit of its input, or another way to compute an arctangent, makes of its line search. That is the program's own variability, and a program that follows §4 in its own arithmetic
stays within it (§6.5's model: 0.43 mm on seven surfaces where FreeSurfer's own pairs averaged 0.40 with seven runs). Other spheres of the same surface (`mris_sphere`'s seeds) move the result twice as far; that is `mris_sphere`'s variability, and measures nothing of this program: a wrong rule could hide in it
(§6.5: three of the rules marked MUST, each changed, move the result 0.7 to 4 mm).

**What the 66 pairs count for** was sized as in `specs/freesurfer-mris-sphere.md` §6.3 (`register.py chance`: the largest of a fixed list of counts that keeps a program exactly as good as FreeSurfer within each limit in at least 98 % of simulated trials): six (98.2 % or more; seven would give 97.9 % for one measure);
the eleven differences: all eleven (98.1 %). With seven runs a surface the pairs had counted for one and a half.

**The rule's chances** (the same command): FreeSurfer's own other runs in the candidate's place pass all eleven measures at once in **98.0 %** of trials, and item 5 with them in 96.6 % (version 1 of it: 63 %). A program **1.25 times as far from FreeSurfer as its own runs are from each other fails**: it stays within the labels' limits in 1 % of the trials or fewer. One 1.1 times
as far passes the `aparc.a2009s` labels' limit in 60 %, the mean displacement's in 97 %.

**The labels decide.** Their limits stand 11 to 14 % above FreeSurfer's own disagreement, the Jacobian's 19 %. **The mean displacement's stands 25.5 % above FreeSurfer's own average** (41 % with seven runs), its 95th percentile's 28 %: a little more than the quarter aimed at, because that spread differs from surface to surface and from run to
run by a factor of sixty; a program 1.25 times as far would pass it in half of the trials, and none passes the labels.

### 6.4 FreeSurfer's spread, measured

FreeSurfer 8.2.0, relays 45 and 46, 2026-12-23 (`register.py job`, `band --write`, `tables`; logs `<workspace>/oracles/logs/fs-mris-register-band-2026-12-23.log`). **How the runs were made**: `s1` to `s4` by FreeSurfer's program; the other 144 by larmorx's replica under `reproduce`, which gives FreeSurfer's
file bit for bit (the 24 recorded calls). 84 of them (`e1` to `e3`, `a1` to `a3`, `r1`) are made by the official program too: all 84 finished, every coordinate equal.

- **Threads: no effect** (recon-all's recorded runs at one and at four threads: the same registered sphere on all twelve surfaces).
- **What changes, averaged over the eleven surfaces with one minimum** (each run against the run it was changed from; the last five columns are the run's own):

| what changes | runs | registered.mean | registered.p95 | labels.aparc.agree | labels.aparc.dice | labels.aparc.a2009s.agree | jacobian | atlas.sulc_r | atlas.curv_r | sphere.folded | sphere.distance_error | sphere.area_error |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| a last bit of the sphere | 231 | 0.3089 | 0.731 | 0.9885 | 0.9843 | 0.9693 | 0.03039 | 0.8158 | 0.528 | 15.44 | 22.5 | 0.4253 |
| its exact arctangent | 55 | 0.2911 | 0.686 | 0.9887 | 0.9845 | 0.9697 | 0.02928 | 0.8143 | 0.5284 | 15.71 | 22.44 | 0.4223 |
| the sphere turned 5 degrees | 11 | 0.3415 | 0.8377 | 0.9881 | 0.9835 | 0.9685 | 0.02662 | 0.814 | 0.5276 | 16.45 | 22.42 | 0.4212 |
| another sphere (mris_sphere's seeds) | 44 | 0.6568 | 1.737 | 0.9822 | 0.9764 | 0.9567 | 0.04046 | 0.816 | 0.5292 | 17.3 | 22.49 | 0.4235 |

- **A last bit is enough**: 0.31 mm on average, 1.2 % of the vertices with another `aparc` label. A line search chooses between lengths by comparing energies, and the first epoch's averaging spreads what one vertex does over the hemisphere.
- **The table of arctangents** FreeSurfer uses for distances and azimuths (its switch `FREESURFER_fastApproxAtan2f_use_atanf2` turns it off) is wrong by about 1e-4 of a distance (estimated from the energies); exact arctangents move the result by no more than a last bit does.
- **A turned sphere** changes the first rotation by up to 6 degrees an angle, as it must, and the result by no more than a last bit: the first epoch brings the difference back.
- **Folds**: FreeSurfer leaves none on seven surfaces in the recorded runs, 8 to 71 on the five whose input sphere is folded; the count changes by a few from run to run.
- **ds005454-sub-16's right hemisphere, begun in its other place** (2026-12-25; `b1` to `b12` by FreeSurfer's program, and every coordinate the replica's; `t1` to `t8` by the replica alone; log `<workspace>/oracles/logs/fs-mris-register-other-place-2026-12-25.log`). With recon-all's call the sphere turned to the other place **goes back**: all eight runs `t1` to `t8` (the sphere of the recorded run, `e1` to `e6` and, with the exact
  arctangent, `a1`, turned) print the first rotation (-14, 0.5, -7) with the sum 234,879, lower than the 236,636 the search finds from the unturned sphere, and end in place 1, 1.2 to 1.8 mm from the recorded run, their correlation 0.6106 to 0.6425 (average 0.6293). On this sphere place 1 is the lower sum: the sum decides, not a coarse search.
  Without the search (`-norot`) the twelve runs `b1` to `b12` stay in place 2, 2.4 to 2.6 mm from `s1`'s run and 20.5 mm from the recorded one, with the correlation 0.6849 to 0.7080.
- **ds005454-sub-16's right hemisphere** keeps its first rotation, and so its place, under every change of a last bit, of the arctangent and of a turn; the four other spheres of the same surface end 18 to 20 mm away, in the place with the lower sum and the better correlation (`docs/findings/fs-mris-register-another-minimum.md`).

Each surface: the first rotation FreeSurfer's runs printed (degrees) and their mean distance from the recorded one (mm).

| surface | recorded: first rotation | the eleven others: first rotation; mm from the recorded one, least to largest (average) | r1: first rotation, mm | s1: first rotation, mm | s2: first rotation, mm | s3: first rotation, mm | s4: first rotation, mm |
|---|---|---|---|---|---|---|---|
| ds000005-sub-01 lh | (3, -7.5, -9) | the same; 0.03 to 0.18 (0.09, 11 runs) | (4, -3, -11), 0.20 | (3, -8, -8.5), 0.30 | (3, -7, -8.5), 0.35 | (3, -8.5, -9.5), 0.40 | (3, -8.5, -8.5), 0.29 |
| ds000005-sub-01 rh | (9.5, -6, -6) | the same; 0.04 to 0.34 (0.18, 11 runs) | (11, -1.5, -7.5), 0.09 | (10, -6.5, -5.5), 0.70 | (9.5, -7, -5), 0.83 | (11, -6, -5), 0.37 | (10, -6.5, -5.5), 0.30 |
| ds000228-sub-pixar008 lh | (12, -15, -10.5) | the same; 0.04 to 0.29 (0.14, 11 runs) | (13, -10.5, -13), 0.15 | (14, -13, -11.5), 0.51 | (12.5, -14, -11), 0.39 | (12, -14.5, -10), 0.55 | (11.5, -15, -8.5), 0.66 |
| ds000228-sub-pixar008 rh | (23, -15.5, -9.5) | the same; 0.05 to 0.87 (0.32, 11 runs) | (24, -11, -11.5), 0.26 | (22.5, -16, -12), 0.52 | (22, -13, -13), 1.02 | (24, -16, -9), 0.72 | (23, -14.5, -11), 0.49 |
| ds002422-sub-02 lh | (6.5, -1.5, 10.5) | the same; 0.11 to 0.47 (0.29, 11 runs) | (9, 2.5, 8.5), 0.18 | (5.5, -3, 11.5), 1.21 | (6.5, -3, 11.5), 0.88 | (6.5, -3.5, 11.5), 0.78 | (6.5, -2.5, 11.5), 1.16 |
| ds002422-sub-02 rh | (6.5, -6, 15.5) | the same; 0.33 to 0.87 (0.74, 11 runs) | (9, -2.5, 13.5), 0.77 | (7, -5, 16), 0.81 | (7.5, -5, 16), 0.45 | (7.5, -5, 16.5), 0.85 | (7.5, -6.5, 15.5), 1.32 |
| ds004173-sub-603309 lh | (5.5, -6, 5) | the same; 0.07 to 0.48 (0.23, 11 runs) | (7.5, -2, 3), 0.52 | (5.5, -5.5, 6), 0.68 | (6, -5, 4.5), 1.10 | (5.5, -6, 4.5), 0.57 | (5.5, -4, 5.5), 0.72 |
| ds004173-sub-603309 rh | (9, 2.5, 10.5) | the same; 0.10 to 0.43 (0.20, 11 runs) | (11.5, 6.5, 8.5), 0.12 | (8, 3.5, 9), 0.46 | (8, 2, 9.5), 0.47 | (8, 1.5, 10), 0.60 | (9, 1.5, 9.5), 0.44 |
| ds005003-sub-RS001 lh | (6.5, -6.5, -4) | the same; 0.31 to 0.67 (0.52, 11 runs) | (8, -2, -6), 0.51 | (7, -5.5, -5), 0.49 | (6.5, -6.5, -4), 0.79 | (6.5, -5, -4.5), 0.61 | (6.5, -6.5, -5), 0.45 |
| ds005003-sub-RS001 rh | (6, -1, 0.5) | the same; 0.12 to 0.57 (0.22, 11 runs) | (7.5, 3.5, -1.5), 0.16 | (6.5, 0.5, 0), 0.37 | (5.5, -1, 0), 0.39 | (6, -2, 0), 0.29 | (6.5, -0.5, -0.5), 0.50 |
| ds005454-sub-16 lh | (3.5, -6.5, 10) | the same; 0.52 to 1.13 (0.86, 11 runs) | (6, -2.5, 8), 0.80 | (3.5, -7, 11.5), 1.04 | (7, -5, 7.5), 1.05 | (2.5, -8.5, 10.5), 1.01 | (4, -6.5, 12), 1.02 |
| ds005454-sub-16 rh | (-4, 1, 12) | the same; 0.47 to 1.26 (0.85, 11 runs) | (-1.5, 4.5, 10.5), 0.81 | (6, -4, 20), 19.55 | (6.5, -2, 19), 18.26 | (7, -4, 20), 18.61 | (5.5, -4, 20.5), 18.63 |

### 6.5 The check of this text

A model of §4 written from this text (`validation/investigations/freesurfer-mris-register-spec-check/`, **closed** to the clean room: by this text's own writer), in double precision and plain loops, every angle by the C library **(observed)**:

- **Step by step** on ds005454-sub-16's left hemisphere, against the energies FreeSurfer prints with its variable `FREESURFER_logSSE`: the first rotation equal, its sum 227,817.4 for 227,816.3, after about 3,400 rotations; the features' printed means and standard deviations equal to the third decimal (13.841 for 13.839 in the worst
  case); the first energy 2,163,380 for 2,163,802, every part within 0.03 %; 2,096,172 for 2,096,609 after the first step; 2,027,837 for 2,028,698 at the start of the second feature, some 600 energies later. The first rotation is FreeSurfer's on all seven surfaces tried, the doubtful one too.
- **The registered sphere**, on seven surfaces: 0.04 to 1.29 mm from FreeSurfer's recorded one, 0.43 on average, where FreeSurfer's own runs with a last bit or its exact arctangent lie 0.12 to 0.80 mm from it, 0.38 on average (the pairs among themselves 0.40).
- **One rule changed at a time**, on ds000005-sub-01's and ds000228-sub-pixar008's left hemispheres (unchanged: 0.04 and 0.28 mm): the correlation's direction divided by `V`, not `σ`: 0.78 and 0.93; `q` counted over the first ring: 0.74 and 0.86; the original distances and areas scaled by the surfaces' areas: 4.1 and 3.4. **The sulcal
  depth's epochs after the first left out: 0.13 and 0.20, as near as before, with 40 % fewer energies**; the first epoch alone, without the second feature: 0.30 and 0.62.

What it does not cover: every option, a map of another size, an input that is inside out. The check also corrected the options spec: the scales are 1, a TIFF map's rows go by the page's orientation tag.

### 6.6 The candidate

```sh
T=validation/investigations/freesurfer-mris-register-compare/register.py
python -P $T candidate --head ds005454-sub-16 --hemi rh --tag <tag> --candidate '<the candidate program>' --threads 4
python -P $T trial --tag <tag> --candidate '<the candidate program>' --threads 4
python -P $T cli --candidate '<the candidate program>'
```

The candidate is given recon-all's arguments (§1) after its own, in the subject's `scripts` folder beside `surf`. Start with ds000228-sub-pixar008's left hemisphere, one of the steadiest, and ds005454-sub-16's right one, the smallest and the one with two minima.

## 7. The speed plan

**The goal: considerably faster than FreeSurfer and than the replica at 1, 4 and 8 threads** (§1's times). Where FreeSurfer spends its time on nothing, and what is FREE about it:

- **The last smoothing**: 1,000 steps over the whole surface for a few dozen faces, on five of twelve surfaces. Only the folds' surroundings need recomputing, and folds the input has already need no more than the same treatment as in `mris_sphere`.
- **The averaging**: up to 16,384 rounds over every vertex for one direction. A filter of the same width needs far fewer operations: a coarser mesh, a polynomial of the averaging matrix, or repeated squaring on the coarse levels; the numbers at 16,384 to 256 averages are smooth
  over tens of vertices.
- **Epochs that change nothing** (§4.5): after the first epoch, whole integrations at 1,024 to 16 averages try nine lengths, find no lower energy and stay. A clean room may leave out what lowers `E` by less than its own rounding, or test it with one energy.
- **The energies**: nine or ten per step, each with the sines, arctangents and logarithms of 300,000 edges and faces: vector-friendly loops over arrays of coordinates; the map's place of a vertex, its variance and its target share one lookup.
- **The search**: 3,400 rotations of 100,000 vertices; the azimuth needs one computation for all nine `α` of a pair `(β, γ)`; a tenth of the vertices ranks the rotations as well, with the full sum at the end.

Threads with one answer for any count (rule 5): the sums over vertices and faces in fixed pieces.

## 8. Defects

FS-1752 (§2: the status of a sulcal depth that cannot be read), FS-1581 to FS-1590 and FS-1760 to FS-1769 (options only: the options spec's §8), the library's of the surfaces' and maps' files. **None changes recon-all's result.** Kept on purpose, for the atlas was made with them: `q` counts three rings (§4.2), the missing scale (§4.2).
Not defects but worth knowing: one ill-conditioned vertex sets a feature's scale (§4.3); the search's two minima (§4.6).

## 9. Open items (after relay 46)

1. (Decided: the rule of §6.3, relay 46.)
2. **The official runs** (§6.4): all 84 are the replica's, every coordinate.
3. **A better first search**: where FreeSurfer's ends in the worse of two places (one of twelve hemispheres) ending in the other is an improvement a user would want (D11). A finer search by the same sum does not do it there (§4.6): the descent begun at each of the two and the better correlation kept does (FreeSurfer's own descent from the other place: 0.695 for 0.626, §6.3). Which of the two the clean room's default takes: item 5 of the rule allows both.
4. **The epochs that change nothing** (§4.5): leaving them out was tried on two surfaces only.
5. **The library a clean room needs first**: surface files (`specs/freesurfer-surfio.md` §170), what is computed on them (§171), curvature files read (§172) and TIFF images read (`specs/freesurfer-io.md` §148, §170): all READY since relay 46.
6. **Speed**: every time in this file was taken beside other jobs or read from FreeSurfer's own log: a first estimate.
