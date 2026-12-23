# `mris_sphere` (FreeSurfer 8.2.0): program-level behaviour spec

**A program-level spec**, the third after `specs/freesurfer-mri-ca-register.md` and
`specs/freesurfer-mri-em-register.md`, whose form it keeps. It describes the whole program: what it reads, what it
writes, the energy it lowers and how FreeSurfer lowers it, so that a clean room can design its own, much faster
implementation and be judged on the program's output against FreeSurfer's own spread (`docs/porting-guide.md` §3 and
"Program-level clean rooms for the heavy programs"; PLAN.md §11.3). Written by the spec writer (FreeSurfer's
foundations, track E, relay 43) from FreeSurfer 8.2.0's source, its documentation, black-box runs of the official
program and the replica author's `specs/mris_sphere.md` (below); behaviour, maths, conventions, messages and the
validation plan, never code or routines (`docs/porting-guide.md` §1). What black-box runs confirmed is marked
**(observed)**.

Each rule of the method is marked:

- **MUST**: the model itself, a default, or a detail measured to move the result: the clean room keeps it.
- **FREE**: how it is computed (order of operations, data layout, precision, threads, how the energy is lowered, how the
  folds are removed): the clean room chooses, within what §6 judges.

**The two specs of this program.** `specs/mris_sphere.md` (the replica author's) states every option's effect in full,
operation by operation, the rare ones included. This file states recon-all's two calls completely, as mathematics, and
points there for the rest (**"the options spec"** below, with its section). A clean room does not follow the options
spec's roundings and orders for recon-all's calls: §4 here is enough.

**Status (relay 43 of the spec writer, 2026-12-23).**

| Part | State |
|---|---|
| §1 Where it runs, §2 The command line, §3 The files | READY |
| §4 The method | READY: checked by a model written from this text, against FreeSurfer's energies step by step (§6.5) |
| §5 Standard output and standard error | READY |
| §6 The validation plan and FreeSurfer's measured spread | the tool READY; **the judging rule (§6.3) PROPOSED: the orchestrator decides it before any candidate exists** |
| §7 The speed plan, §8 Defects, §9 Open items | READY |

## 1. Where it runs

`mris_sphere` spreads a closed cortical surface over a sphere of radius 100 mm so that distances along the cortex
change as little as possible (Fischl, Sereno, Dale 1999, NeuroImage 9:195-207). recon-all runs it twice per hemisphere
in both streams, in the subject's `scripts` folder (`?h` is `lh` or `rh`):

| Call | Command | Reads | Writes | Read by |
|---|---|---|---|---|
| **quick** | `mris_sphere -q -p 6 -a 128 -seed 1234 ../surf/?h.inflated.nofix ../surf/?h.qsphere.nofix` | `?h.inflated.nofix` | `?h.qsphere.nofix` | `mris_fix_topology`: where the quick sphere folds over, the tessellation has a hole or a handle to repair |
| **full** | `mris_sphere -threads <n> -seed 1234 ../surf/?h.inflated ../surf/?h.sphere` | `?h.inflated`, `?h.smoothwm` | `?h.sphere` | `mris_register`: the start of the registration to the average folding pattern; through it `mris_jacobian`, the parcellations (`mris_ca_label`), every map onto fsaverage |

FreeSurfer's times on the six recorded heads **(observed, recon-all's logs, one thread)**: quick 51 to 174 s, full 286 to
1,713 s per hemisphere (2.45 hours for the twelve full calls, about a tenth of the classic stream); peak memory 190 to
250 MB on ds000005-sub-01. The replica: quick 79.7 / 40.3 / 31.7 s against FreeSurfer's 91.2 / 56.3 / 47.3 s at 1 / 4 / 8
threads (ds000005-sub-01).

**Why the full call's time varies six times**: its last stage (§4.6) runs until no face is folded, or 1,000 steps. On
five of the twelve recorded surfaces it took all 1,000 and left 7 to 74 folded faces; each step recomputes the whole
surface though fewer than a few hundred of its 160,000 to 344,000 faces are folded (§7).

## 2. The command line

`mris_sphere [options] <input surface> <output surface>`: the options spec's §1 (every option, its message and default),
§13 (missing values) and §15 (the help) hold as they are (MUST), with the preparation's messages in its §2. In short:

- options are read while the next argument starts with `-`, compared without case by their whole name, then by their
  first letter alone; an unknown one, or `-` alone: `unknown option <argument>` on standard error, status 1;
- not exactly two arguments left: the help (its §15) on standard output, status 1;
- recon-all's options: `-q` (`doing quick spherical unfolding.`), `-p n` (`limitting unfolding to %d passes`; no
  effect on the quick call), `-a n` (`using n_averages = %d`), `-seed n`, `-threads n` (`Setting OMP_NUM_THREADS=%d`):
  their messages on standard error in the arguments' order.

**Exit statuses (observed)**: 0 after a sphere is written and for `--version` (`mris_sphere freesurfer 8.2.0`,
standard output); 1 for the help, an unknown option and an original surface that cannot be read
(`MRISreadOriginalProperties: could not read surface file <name>`); 255 for an input that is not there (`mris_sphere:
could not read surface file <name>`), 251 for one that is no surface; 252 for a number that cannot be read after
`-tol`; 139 for a missing value, where the default gives a clear error and status 1 (the options spec's §13). **An
output that cannot be written** (FS-1751): the writer's messages, then the usual last lines and status **0** in
FreeSurfer; status 1 by default (rule A), 0 with `reproduce`.

Other options than recon-all's: the options spec. A first clean room may answer an option it does not have yet with a
clear error and status 1, listed in its record; the judged calls are recon-all's.

## 3. The files

### 3.1 The input surfaces

Triangle files (`specs/freesurfer-surfio.md` §73, §74 and §85; the other formats a name can choose: its §79 and §86). All
numbers big-endian:

| Bytes | What |
|---|---|
| 3 | `ff ff fe` (not checked by the triangle reader once the format is known) |
| a line | `created by <user> on <date>`, its newline, then white space up to the next number (an empty line) |
| 4 + 4 | the vertex count `n`, the face count `m` (32-bit integers; below 0: an error) |
| 12 n | the vertices' x, y, z (32-bit floats): beyond 10,000 in size or not finite, an error that ends the program |
| 12 m | the faces' three vertex numbers (32-bit integers, from 0): outside 0 to n - 1, an error that ends the program |
| tags | a 32-bit number each, until the end of the file: 2 (a 32-bit "real RAS" flag), 20 (a volume geometry block of text lines, without a length: `specs/freesurfer-io.md` §15), 3 (a command line: a 64-bit length, that many bytes), 32 (a group average area: a 64-bit length and a float), 22 to 24 and any other (a 64-bit length and as many bytes: skipped) |

- **The input** gives the positions, the faces, the real-RAS flag, the geometry and the command lines it already holds.
- **The original surface** (full call only) is `<the input's folder>/<lh|rh>.smoothwm` (`-O` another name; `lh` or `rh`
  as the input's file name starts): the positions whose distances and areas are to be kept. The same vertex and face
  counts, else the options spec's §2 errors.
- A closed surface is assumed (every edge in two faces). `?h.inflated.nofix` has handles and holes: a sphere that covers
  itself there is its expected result.

### 3.2 The output surface (MUST)

A triangle file (`specs/freesurfer-surfio.md` §76): the same vertices in the same order at their places on the sphere,
**the same faces in the same order**, each position at 100 mm from the origin (32-bit floats: within 0.00001
**(observed)**); the real-RAS flag and the volume geometry of the input (`-no-vol-geom`: without a valid one); the
command lines of the input, then this program's; the space tags 22 to 24 as that section says. Nothing else is written
in recon-all's calls.

## 4. The method

### 4.1 Overview

**Full call (MUST, in this order):**

1. the start: the input scaled, centred and projected onto the sphere (§4.2);
2. for every vertex, the distances along the original surface to about 76 vertices within seven edges (§4.3);
3. the energy (§4.4): the squared differences between distances on the sphere and on the original surface, and the area
   of folded faces;
4. its descent from smooth to detailed movements (§4.5): first the folds alone, then folds with a tenth of the
   distances' weight, then with their whole weight; then the small folds again among immediate neighbours;
5. the last folds removed by smoothing (§4.6).

**Quick call (MUST):** the input scaled and inflated for 300 steps (§4.7), projected, then only the folded area is
lowered, with a penalty that grows sharper four times (§4.8); no distances, no last stage.

Positions are `p_v`, unit vectors `u_v = p_v / 100`; `n`, `m` the vertex and face counts; `N1(v)` the vertices that
share an edge with `v`; `A⁰_f` face `f`'s area on the original surface; `A_f` its area on the sphere, negative when
its corners run the other way round as seen from outside (`(p_1 - p_0) × (p_2 - p_0) · (p_0 + p_1 + p_2) < 0`: a
**folded face**). **The scale** that compares the two surfaces is a constant: `s = sqrt(A⁰ / (4 π 100²))`, `A⁰` the
total area of the input surface as read (`mris_inflate` keeps the original surface's: the two agree within 0.001 % on
the recorded heads **(observed)**), and the sphere's own area, not the sum of its faces' (MUST).

### 4.2 The start (MUST)

1. The input's largest extent along x, y or z; above 75 mm the surface is scaled about 0 by 75 over it (prints
   `scaling brain by %2.3f...`).
2. The centre of its bounding box moved to 0.
3. Each vertex moved along its ray from 0 to 100 mm. No rotation is applied (but §4.3's last item).
4. When more than 0.8 m faces (rounded) are folded, the surface is inside out: a message, and x is mirrored (the options
   spec's §4); it does not happen in recon-all's calls.

### 4.3 The distances to keep (full call)

For each vertex `v`, its neighbours `N(v)` with a distance `D_vj` each:

- **the first three rings whole** (the vertices one, two and three edges away): `D_vj` the straight distance on the
  original surface;
- **then eight vertices of each ring 3 to 7** (ring r: the vertices whose shortest way to `v` has r edges), ring 3's
  so for a second time; a ring of eight or fewer whole. They are **drawn at random**, evenly over the ring, each at
  least 40.5 degrees from those already drawn from that ring, as seen from `v` in space on the original surface; after
  more refusals in a row than the ring has vertices the angle becomes a quarter smaller. `D_vj` is the length of the
  shortest path over the edges of the original surface, each edge's length divided by 1.09 (a path of edges is longer
  than the way across the faces), found ring by ring: the least over the neighbours in the ring before of that
  neighbour's distance plus the edge, then once more over the neighbours in the same ring; rings 1 and 2 enter it with
  their straight distances;
- where each of two vertices has the other, both distances (each vertex's first of the other) become their mean.

**MUST**: the three rings and the five sampled rings, their sizes and the 1.09. **The way the eight are drawn**, at
random and apart, is what to follow unless a trial shows another to be as good; **the random numbers themselves are
FREE** (`-seed` changes them in FreeSurfer too). The evidence for the rule is mixed. On fsaverage4's surface
**(observed)**, FreeSurfer with four seeds gives spheres 0.6 to 1.5 mm apart once turned onto each other; §6.5's model
with its own random numbers 0.6 to 0.8 mm from three of them; the same model with eight vertices drawn without the
angle 3.2 to 3.9 mm, with one vertex per 45-degree sector 2.2 to 3.0 mm. On a real surface (ds005454-sub-16's right
hemisphere) no such difference is clear: against two of FreeSurfer's seeds, two runs with the rule lie 1.6 to 2.5 mm
away (1.9 on average), one with a vertex per sector 2.2 and 2.4 mm; the seeds themselves lie 1.9 mm apart. The coarse
surface has 9 mm edges and rings of few vertices; what holds there need not hold on a head. `q` is the mean count of
neighbours per vertex (about 76).

**The sphere turns.** A vertex pulled by a drawn neighbour does not pull it back, so the pulls of a draw have a small
net turning moment, and the sphere drifts around its centre as it relaxes: by 5 to 23 mm between seeds on fsaverage4
**(observed)**, by about 1 to 2 mm on the recorded heads (§6.4: the displacement with and without the best rotation).
The programs that read the sphere align it first (`mris_register` searches rotations up to 64 degrees), so the turn
has no meaning of its own: §6.2 measures a sphere after the best rotation.

### 4.4 The energy (MUST)

`E = w_d Σ_v Σ_{j ∈ N(v)} (s d_vj - D_vj)² + w_a Σ_{f folded} (s² A_f - A⁰_f)² + w_n Σ_f [ln(1 + exp(K s² A_f)) / K -
s² A_f]`

with `d_vj = 100 · angle(u_v, u_j)` the distance along the sphere. The last sum (the **sharp area penalty**: about 0
for a face of positive area, `|s² A_f|` for a folded one, the sharper the larger `K`) replaces the second where §4.5
and §4.8 say so. The exponent is cut at ±400.

**The direction of descent** is not the exact gradient (MUST: it decides which of many minima is reached):

- distances: `g_v = (w_d / q) Σ_j (d_vj - D_vj / s) e_vj`, `e_vj` the unit vector from `p_v` to `p_j` (the chord),
  then its part along the surface's normal at `v` taken out (FreeSurfer's vertex normal; `u_v` serves as well: FREE);
- folded faces (`w_a`), each with `δ = s² A_f - A⁰_f` when `A_f ≤ 0`, else 0: with `a = p_1 - p_0`, `b = p_2 - p_0`
  and `ν` the face's unit normal turned outwards, its corners get `(b × ν - a × ν) δ`, `-(b × ν) δ`, `(a × ν) δ`;
- the sharp penalty (`w_n`): the same three moves for every face with `δ = w_n (s² A_f - A⁰_f) / (1 + exp(K s² A_f))`.

### 4.5 The descent of the full call

**One integration** at `c` averages, at most `T` steps, tolerance `τ`:

1. each step: the direction `g` (§4.4); `g` averaged `c` times: each time every vertex takes the mean of its own and
   its immediate neighbours' values (MUST as a filter: `c` averages spread a movement over about sqrt(c) edges; FREE
   in how it is computed);
2. **the step's length**: the energy is computed at `p + t g`, projected back onto the sphere, for `t = 0.001/μ,
   0.01/μ, ...` below `12.2/μ` (`μ` the mean length of `g`); the last `t` whose energy is no higher than every one
   before (the present one included) is kept, `t / 2` and `3 t / 2` are tried, then the lowest point of the parabola
   through the three when it lies between `t / 10` and `10 t`; the best of all, "no movement" included, is taken
   (FREE: any line search that lowers `E` as well);
3. it ends when a step lowers the energy by less than `τ sqrt((c + 1) / 1024)` percent, after `T` steps, or without
   movement.

**One epoch** with weights `(w_d, w_a)`: one integration at each of `c` = 1024, 256, 64, 16, 4, 1, 0 (MUST: the order
from coarse to fine), each of at most 25 steps with `τ = 0.5`.

**The full call's descent (MUST, but for the numbers of steps):**

1. **Folds first**: nothing when the folded area is at most 0.005 % of the whole. Else `w_a = 1` and `w_d` = 1e-6,
   1e-5, 1e-3, 1e-2, 1e-1 in turn, each with integrations at 1024, 256, ..., 0 averages of at most 30 steps, `τ =
   0.5`, no momentum steps.
2. An epoch with `(0.1, 1)`, then one with `(1, 1)`.
3. **Small folds**: the neighbours cut to the immediate ones with their straight distances (`q` kept); step 1 again
   with the sharp penalty (`w_n = 1`, `K = 10`, `w_a = 0`) in place of `w_a`, from 32 averages (32, 8, 2, 0), at most
   25 steps, `τ = 0.01`.

### 4.6 The last folds (full call)

What FreeSurfer does: while folded faces remain, at most 1,000 times: every corner of a folded face moves 0.99 of its
way to the mean of its immediate neighbours and back onto the sphere; the factor falls by 5 % after every ten steps
without a new lowest count; after 50 such steps the corners' neighbours move too (once: the factor 0.99 again).

**MUST**: the vertices that move are those of folded faces and their near surroundings, so that the rest of the sphere
stays the descent's; no more folded faces are left than FreeSurfer leaves (§6.3). **FREE**: how. A clean room is
expected to leave **none**: FreeSurfer's steps move all corners at once and circle around the last few dozen folds of
area below 1e-6 mm² **(observed)**; local solutions (each fold's surroundings flattened alone, a convex target for its
vertices) end in a few steps.

### 4.7 The inflation of the quick call (MUST)

The surface (scaled to 75 mm, centred) is blown up and smoothed at once, 300 steps. At each step, with `n_v` the vertex
normal (the mean of its faces' unit normals, made unit length), `μ_v` the mean of `p_j - p_v` over its immediate
neighbours, `A` the area now and `A⁰` the area at the start:

- **the sphere**: `g_v = 0.025 (1 - r_v / 200) x_v`, `x_v` the unit vector from the centre of the bounding box to
  `p_v`, `r_v` that distance: outwards until 200 mm;
- **the smoothing**: `σ_v = sqrt(A⁰ / A) μ_v` added; then the mean over all vertices of `σ_v · n_v`, times `n_v`,
  taken away, so that smoothing alone does not shrink the surface;
- **the hollows**: `max(0, n_v · μ_v) n_v` added: a vertex below its neighbours is pushed out;
- **the movement**: `o ← 0.9 g + 0.9 o`, cut to 1 mm, `p ← p + o`.

It would end early within 1 % of a sphere of 200 mm, which 300 steps do not reach **(observed**: the printed distance
falls from about 175 to 126 mm**)**. The surface is then scaled by 1/2, centred and projected onto the 100 mm sphere
(§4.2 item 3). What it is for: the inflated surface still has dents, whose rays from the centre cross it more than
once; the inflation opens them, so that the projection starts with few folds that are not the mesh's own.

### 4.8 The descent of the quick call (MUST, but for the numbers of steps)

The start is §4.2's with the inflated surface. No distances: `w_n = 1` alone, with `A⁰_f` the face areas of the input
itself, scaled to 75 mm (no original surface is read). Four epochs with `K` = 10, 40, 160, 640: integrations (§4.5) at
`c` = 128, 32, 8, 2, 0 averages of at most 25 steps with `τ` = 9.0157; after each but the last (`taking momentum
steps...`) an integration of at most 10 **momentum steps** (`o ← 0.05 sqrt(c + 1) g + 0.9 o`, cut to 1 mm per vertex,
`p ← p + o` projected; the same end rule; `o` kept from one to the next), then the first integration once more at the
same `c` (they lead out of a minimum of the line search). An epoch is run again while it lowers the energy by more
than 9.0157 per step on average as a fraction, which never happens: once each **(observed)**. The last folds are left:
they mark the defects.

## 5. Standard output and standard error (MUST: the forms)

One line each, in this order; **(e)** on standard error, the others on standard output (recon-all's log mixes the two).
Numbers that follow the descent are the program's own; a clean room that descends otherwise prints the same kinds of
lines for its own steps, or leaves out the lines marked (search).

1. (e) the options' messages (§2); `version: 8.2.0`; `available threads: %d`; (e) full: `reading original vertex
   positions...`; `scaling brain by %2.3f...` when §4.2 scales; (e) quick: `inflating...`, then its lines (2); (e)
   `projecting onto sphere...`, `surface projected - minimizing metric distortion...`.
2. Quick, the inflation: `Entering MRISinflateToSphere()`, `inflating to sphere (rms error < 2.00)`, `000: dt: 0.0000,
   rms radial error=%2.3f, avgs=0`, then every fifth step `%03d/300: dt: 0.9000, rms radial error=%2.3f, avgs=0` (the
   root mean square of 200 - r_v), an empty line, `spherical inflation complete.`
3. Quick, (e) the tessellation: `vertex spacing %2.2f +- %2.2f (%2.2f-->%2.2f) (max @ vno %d --> %d)` and `face area
   %2.2f +- %2.2f (%2.2f-->%2.2f)` (the options spec's §6). Per epoch `epoch %d (K=%2.1f), pass %d, starting sse =
   %2.2f`, one `taking momentum steps...` per integration but the last, `pass %d complete, delta sse/iter = %2.2f/%d =
   %2.5f`; at the end `final distance error %%100000.00` (there are no distances: a fixed text).
4. Full: `MRISunfold() max_passes = 1 -------`, the parameters (39 lines, the options spec's §7 item 1 and
   `specs/mris_inflate.md` §7: fixed in recon-all's call but for `host=` and the lines `singular matrix in quadratic
   form` (search)), `--------------------`; `  mrisRemoveNegativeArea()`; `pass 1: epoch 1 of 3 starting distance
   error %%%2.2f`, `pass 1: epoch 2 of 3 ...`; `unfolding complete - removing small folds...`, `starting distance
   error %%%2.2f`, `removing remaining folds...`, `final distance error %%%2.2f` (100 Σ|s d_vj - D_vj| / Σ D_vj over
   the neighbours in use), `MRISunfold() return, current seed %ld`.
5. Full, §4.6: `-01: dt=0.0000, %3d negative triangles  VmPeak %d`; (search) per step `%03d: dt=%2.4f, %3d negative
   triangles` (numbered on from the descent's steps) and `expanding nbhd size to 1`; when folds are left `%03d: %d
   negative triangles`.
6. (e) `writing spherical brain to <output>`; (e) `spherical transformation took %2.4f hours`; `FSRUNTIME@ mris_sphere
   %7.4f hours %d threads`; `#VMPC# mris_sphere VmPeak  %d`; `mris_sphere done`.

## 6. The validation plan

### 6.1 The tool

`validation/investigations/freesurfer-mris-sphere-compare/sphere.py` (open; it holds no FreeSurfer code; its README has
every command). It runs FreeSurfer's programs as black boxes through the oracle-output cache on the six recorded heads'
own surfaces, both hemispheres (**twelve surfaces**, 79,909 to 172,151 vertices), and a candidate on the same inputs.

### 6.2 The measures

A sphere against FreeSurfer's **on the same input**, vertex by vertex (both hold the same vertices):

- **displacement**: the distance along the sphere between the two places of a vertex, in mm of a sphere of 100 mm
  radius (neighbouring vertices lie about 1 mm apart), **after the rotation that brings the two spheres closest**
  (§4.3's last item); mean and 95th percentile; the same without the rotation beside it;
- **a sphere by itself** (full call): the folded faces; the **distance error**, `100 Σ|s d - D| / Σ D` over 370,000
  pairs of vertices up to seven edges apart (2,000 fixed vertices, every vertex around them, `D` the shortest path
  along the original surface's edges: near FreeSurfer's printed measure, the same pairs for every program); the **area
  error**, the mean over the surface of `|log2(s² A_f / A⁰_f)|`;
- **after it** (full call): recon-all's `mris_register` on the sphere: the registered sphere's displacement from the
  one FreeSurfer's sphere gives; the rank correlation, over the cortex, of the head's sulcal depth and smoothed
  curvature (`?h.sulc`, `?h.curv`) with the atlas's at the registered vertices. (Two forms were tried before on
  FreeSurfer's own runs and dropped: the plain correlation of the unsmoothed curvature of `?h.smoothwm`, then of
  `?h.curv`. A few vertices far out, up to 1,570 and 130, left either near 0 on some surfaces.); the two parcellations
  (`mris_ca_label`: Desikan-Killiany and Destrieux): the share of vertices with the same label, the mean Dice of the
  labels;
- **after it** (quick call): `mris_fix_topology` on the sphere: the vertices it takes for defects (Dice), and the
  distance between the two corrected surfaces (each vertex to the nearest of the other; mean, share above 1 mm); the
  folded faces in common (Dice).

### 6.3 The judging rule: DECIDED (2026-12-23, the orchestrator, before any candidate existed)

Proposed by relay 43 from three of FreeSurfer's runs a surface; accepted on the same day in its form, with three changes: five of
FreeSurfer's runs a surface instead of three (`s3`, `s4`, `e3`, `e4` added) and the limits computed once more by the same formula, how much
their pairs count for sized again by simulation; item 7; the folds' report. **No part of it changes after these numbers or after a result.**

**A candidate runs 72 times, at one thread count that the report names**: the full call on each of the twelve surfaces
with `-seed` 1234, 1 and 2 on the recorded input; the quick call on each surface's recorded input and on the two
inputs with a last bit changed (`e1`, `e2` of §6.4). Each run is measured (§6.2) against **FreeSurfer's run with the
same arguments on the same input**. The trial is judged once, as a whole; every figure is shown (`sphere.py trial`).
It passes when all of these hold:

1. **Each run** ends with status 0; it holds the input's vertices and faces in their order, every vertex at 100 mm within
   0.001, the other contents of §3.2 as FreeSurfer's run has them; it prints the same kinds of lines (§5).
2. **Folds (full call)**: the folded faces left, less FreeSurfer's on the same input, averaged over the twelve surfaces, are at most
   the margin of item 4 for that difference: 35 faces a run. Fewer always pass. This is wide (FreeSurfer leaves 23 a run on
   average) because FreeSurfer's own number is unstable: none on ds004173-sub-603309's left hemisphere with one seed, 281 with another.
   Without a margin the item is a coin toss: FreeSurfer's own runs put in the candidate's place failed it, 824 against 814. The report also names
   the surface with the most folds of the candidate, and FreeSurfer's.
3. **As little distortion (full call)**: the distance error less FreeSurfer's on the same input, and the area error less
   FreeSurfer's, each averaged over the twelve surfaces, are at most the margin of item 4 for that difference. Less
   distortion than FreeSurfer's always passes.
4. **Agreement, pooled**: each measure below, averaged over the surfaces' means of three runs, is no further from agreement than
   **FreeSurfer's own average over the same surfaces plus a one-sided 99 % margin**, `2.3263 x sqrt(Σ sd² (1/0.5 + 1/3)) / n`.
   FreeSurfer's own values are the **ten pairs of its five runs** on a surface: the recorded run and `s1` to `s4` (the full call with other seeds), or the
   recorded run and `e1` to `e4` (the quick call with a last bit changed); `sd` is a surface's standard deviation over the ten, `n` the number of
   surfaces. For the measures "less its own" (items 2, 3 and 5) FreeSurfer's values are the four runs against the recorded one,
   `1/0.5` is `1/2`, and the limit is the margin alone.

**Limits from three runs a surface (relay 43). The two more seeds and the two more last bits are running (2026-12-23); the table is replaced by the five-run numbers, by the formula and the
sizing above, before any candidate exists.**

| call | measure | surfaces, values each | FreeSurfer's own: average (least to largest) | limit | with every surface |
|---|---|---|---|---|---|
| quick | displacement.turned_mean | 12, 3 | 0.4612 (0.1214 to 1.633) | <= 0.6505 |  |
| quick | folded_dice | 12, 3 | 0.8783 (0.7369 to 0.9506) | >= 0.8529 |  |
| quick | defect_dice | 12, 3 | 0.949 (0.8746 to 0.9897) | >= 0.9355 |  |
| quick | corrected.mean | 12, 3 | 0.009179 (0.000856 to 0.03329) | <= 0.01189 |  |
| full | displacement.turned_mean | 12, 3 | 1.401 (0.542 to 3.543) | <= 1.918 |  |
| full | displacement.turned_p95 | 12, 3 | 2.829 (1.075 to 6.53) | <= 3.891 |  |
| full | registered.mean | 11, 3 | 0.6585 (0.24 to 1.206) | <= 0.8415 | 4.549 |
| full | registered.p95 | 11, 3 | 1.72 (0.5941 to 3.215) | <= 2.267 | 14.48 |
| full | labels.aparc.agree | 11, 3 | 0.9821 (0.9695 to 0.9898) | >= 0.9786 | 0.9362 |
| full | labels.aparc.dice | 11, 3 | 0.9765 (0.9597 to 0.9866) | >= 0.9717 | 0.9013 |
| full | labels.aparc.a2009s.agree | 11, 3 | 0.9562 (0.9386 to 0.9721) | >= 0.9504 | 0.8958 |
| full | sphere.folded, less its own | 12, 2 | 12.12 (-4 to 281) | <= 35.17 |  |
| full | sphere.distance_error, less its own | 12, 2 | 0.03315 (-0.6491 to 0.5919) | <= 0.07981 |  |
| full | sphere.area_error, less its own | 12, 2 | -0.005496 (-0.1139 to 0.1167) | <= 0.01407 |  |
| full | atlas.sulc_r, less its own | 12, 2 | 0.004657 (-0.01865 to 0.07253) | >= -0.006336 |  |
| full | atlas.curv_r, less its own | 12, 2 | 0.002077 (-0.02347 to 0.06322) | >= -0.004171 |  |

5. **As good a registration (full call)**: the rank correlation of the head's sulcal depth with the atlas's, and that
   of its smoothed curvature, less FreeSurfer's on the same input, averaged over the twelve surfaces, are at least
   minus their margin.
6. **No surface far off**: no surface's mean displacement (after the best rotation) over its three runs is above twice
   the largest of FreeSurfer's own runs on any surface (largest 3.54 mm, limit 7.09, for the full call; 1.63 and 3.27 for the quick). Wide on purpose: it catches a failure, not a difference.
7. **A surface left out is still watched**: on a surface left out of item 4 (below), each of the candidate's three registered spheres lies within 5 mm, on
   average over the vertices, of **at least one of FreeSurfer's five runs** on that surface: where FreeSurfer has two outcomes, a candidate may have
   either, not a third.

**A surface left out of item 4's measures after the registration, and why.** FreeSurfer's own registration is not stable on
ds005454-sub-16's right hemisphere. With seeds 1 and 2 its sphere lies 1.9 and 2.3 mm from the recorded one, within the range of the
other surfaces, but `mris_register`'s search for the first rotation prints another minimum: (6, -4, 20) and (6.5, -2, 19), for
(-4, 1, 12) in the recorded run. The registered spheres end 19.6 and 18.3 mm from the recorded one (0.3 to 1.2 mm on the others), a
quarter of the vertices change their `aparc` label, and with seed 1 the entorhinal and isthmus cingulate regions do not overlap at
all. The recorded run is the odd one and the worst: the others reach a lower error in that search and a higher correlation with the atlas, and lie 1.5 to 2.4 mm from each other, with 95 % of the `aparc` labels
equal (seeds 1, 2 and 3; `docs/findings/fs-mris-register-another-minimum.md`). Kept in the average, this one surface would set the limits (the table's last column). So a surface that
**one of FreeSurfer's own runs** registers more than 5 mm from another is left out of the registered displacement and the
labels; items 1 to 3, 5, 6 and the sphere's own displacement keep it, and item 7 watches it. A candidate's runs never decide this: where a candidate registers
elsewhere than FreeSurfer, `trial` names the surface and the average carries it. **This exclusion was written after seed 1's result was
seen**, before any candidate existed and before seed 2's runs, which left out the same surface and no other;
`sphere.py limits --every` prints the limits without it.

**Why other seeds** for the full call and not a changed last bit: the random numbers of a clean room are its own
(§4.3), and on average they move the sphere more than a last bit does, though not on every surface (§6.4). **Why
pooled**: as in the program-level specs before this one, a surface's two or three runs say little about its spread,
the average over twelve surfaces is steady.

**What the ten pairs count for.** Measured against the recorded run only, two runs can look alike because the recorded one
lies apart; every pair of the five runs is therefore used, but ten pairs of five runs are not ten independent values. `sphere.py chance` simulates the
procedure (each run at a distance from its surface's centre, the scatter fitted to FreeSurfer's) for several counts and takes **the largest that keeps a
program exactly as good as FreeSurfer within each limit in at least 98 % of trials**, close to the 99 % meant: with three runs a surface half a pair (98 to 99 % within each limit; three pairs counted as three: 92 to 95 %). (This way of choosing was written down before
the new runs were seen. With three runs a surface the three pairs had counted as half a pair.)

**The rule's chances** (the same command). With three runs a surface: FreeSurfer's own distances multiplied by a factor: **a program 1.5 times as far from FreeSurfer as FreeSurfer's runs are from each other fails** (it stays within
the sphere's mean displacement in 4 % of trials, the registered mean in none, the quick sphere's in 14 %); one 1.25 times as far mostly passes (98, 72 and 99 %). **The whole rule at once** holds sixteen averaged
measures, and chance alone can fail one of them: a program exactly as good as FreeSurfer passes all sixteen in about 93 % of trials with 99 % margins, in about 65 % with 95 % margins. That is why this
rule takes 99 %. `trial` was tried on stand-ins: FreeSurfer's own runs in the candidate's place pass every item; the same with every distance multiplied by 1.5 fail six.

**What a clean room should expect.** One that follows §4 in its own arithmetic and with its own random numbers should land about as
far from FreeSurfer as FreeSurfer's seeds do. §6.5's model averaged 1.52 mm on three surfaces where FreeSurfer's two seeds averaged
1.38, 10 % more; the limit is 37 % above FreeSurfer's average. Three surfaces do not tell whether the model would pass on twelve. A
faster descent that lands elsewhere with as little distortion fails item 4 by design unless the registration absorbs it; it
would be an option the user asks for (D11), judged on the programs that follow.

### 6.4 FreeSurfer's spread, measured

FreeSurfer 8.2.0, relay 43, 2026-12-22 and 23 (`sphere.py job`, `band --write`, `limits`; log
`<workspace>/oracles/logs/fs-mris-sphere-band-2026-12-22.log`). **(observed)**:

- **Threads: no effect.** recon-all's recorded runs at one and at four threads gave the same quick sphere, the same
  full sphere and the same registered sphere on all twelve surfaces, every number.
- **A last bit, another seed, one unit of noise**: the runs below. `e1` changes a last bit of 1 % of the input's
  vertices, `s1` and `s2` are `-seed 1` and `2`, `u1` one unit of noise on the head's image upstream. A changed last bit moves the full
  sphere 0.3 to 1.1 mm on the 9 surfaces measured (0.69 on average; the same surfaces with seed 1 1.17, more on 7 of them), another seed 0.7 to 3.5 mm on all twelve.
- **Folds are not stable either**: FreeSurfer leaves none on ds004173-sub-603309's left hemisphere in the recorded run
  and with a last bit changed, 281 with seed 1 and 366 with a unit of noise. Over the twelve surfaces 176 in the recorded runs, 462 with seed 1, 181 with seed 2. Item 2's comparison is therefore wide: a third of FreeSurfer's 819 come from
  one run.
- **One surface of twelve registers elsewhere**, with either seed (§6.3).

| surface | run | displacement.turned_mean | displacement.turned_p95 | displacement.mean | folded_dice | defect_dice | corrected.mean | corrected.far |
|---|---|---|---|---|---|---|---|---|
| ds000005-sub-01 lh | e1 | 0.6378 | 1.949 | 0.6381 | 0.842 | 0.9422 | 0.002363 | 0.0006001 |
| ds000005-sub-01 lh | e2 | 0.6048 | 1.302 | 0.6057 | 0.8899 | 0.9737 | 0.001502 | 0.0003577 |
| ds000005-sub-01 lh | e2~e1 | 0.4362 | 1.156 | 0.4363 | 0.8335 | 0.9347 | 0.002356 | 0.0006511 |
| ds000005-sub-01 rh | e1 | 0.2295 | 0.6428 | 0.2153 | 0.9233 | 0.9829 | 0.001391 | 0.0002069 |
| ds000005-sub-01 rh | e2 | 0.5003 | 1.454 | 0.4648 | 0.8971 | 0.9665 | 0.002553 | 0.0006029 |
| ds000005-sub-01 rh | e2~e1 | 0.5108 | 1.39 | 0.5069 | 0.8931 | 0.9765 | 0.002476 | 0.0005382 |
| ds000228-sub-pixar008 lh | e1 | 0.8696 | 3.115 | 0.8377 | 0.8151 | 0.9244 | 0.0032 | 0.0005514 |
| ds000228-sub-pixar008 lh | e2 | 0.4221 | 0.8787 | 0.4148 | 0.7843 | 0.9261 | 0.002998 | 0.0005123 |
| ds000228-sub-pixar008 lh | e2~e1 | 1.046 | 3.135 | 0.9895 | 0.7369 | 0.9137 | 0.00333 | 0.0006917 |
| ds000228-sub-pixar008 rh | e1 | 0.571 | 0.8505 | 0.4761 | 0.8103 | 0.89 | 0.008086 | 0.00188 |
| ds000228-sub-pixar008 rh | e2 | 0.7047 | 1.725 | 0.7046 | 0.8097 | 0.9051 | 0.006842 | 0.001404 |
| ds000228-sub-pixar008 rh | e2~e1 | 0.6666 | 1.45 | 0.6355 | 0.7403 | 0.8746 | 0.007722 | 0.001781 |
| ds002422-sub-02 lh | e1 | 0.3315 | 0.6396 | 0.3244 | 0.9361 | 0.9666 | 0.00775 | 0.001983 |
| ds002422-sub-02 lh | e2 | 0.1727 | 0.3287 | 0.1302 | 0.9219 | 0.9573 | 0.007915 | 0.001933 |
| ds002422-sub-02 lh | e2~e1 | 0.2945 | 0.6351 | 0.2936 | 0.9466 | 0.9759 | 0.004116 | 0.0009781 |
| ds002422-sub-02 rh | e1 | 0.6969 | 1.608 | 0.6668 | 0.8451 | 0.8805 | 0.01512 | 0.004141 |
| ds002422-sub-02 rh | e2 | 1.633 | 3.422 | 1.634 | 0.8095 | 0.8871 | 0.01471 | 0.003895 |
| ds002422-sub-02 rh | e2~e1 | 1.221 | 2.577 | 1.219 | 0.838 | 0.9038 | 0.008637 | 0.001856 |
| ds004173-sub-603309 lh | e1 | 0.4244 | 0.8628 | 0.4168 | 0.9461 | 0.9726 | 0.03329 | 0.005551 |
| ds004173-sub-603309 lh | e2 | 0.3867 | 0.9871 | 0.3827 | 0.9342 | 0.9718 | 0.03318 | 0.005433 |
| ds004173-sub-603309 lh | e2~e1 | 0.3912 | 0.8524 | 0.3873 | 0.9506 | 0.9807 | 0.0208 | 0.003334 |
| ds004173-sub-603309 rh | e1 | 0.2697 | 0.8339 | 0.2679 | 0.9213 | 0.9705 | 0.02786 | 0.005636 |
| ds004173-sub-603309 rh | e2 | 0.168 | 0.3888 | 0.167 | 0.9497 | 0.9785 | 0.0253 | 0.004445 |
| ds004173-sub-603309 rh | e2~e1 | 0.3308 | 0.9047 | 0.3286 | 0.9055 | 0.9699 | 0.02843 | 0.005572 |
| ds005003-sub-RS001 lh | e1 | 0.3308 | 0.8369 | 0.3296 | 0.9284 | 0.9798 | 0.006972 | 0.001187 |
| ds005003-sub-RS001 lh | e2 | 0.2868 | 0.7292 | 0.286 | 0.9318 | 0.9767 | 0.007496 | 0.001491 |
| ds005003-sub-RS001 lh | e2~e1 | 0.1214 | 0.3617 | 0.1215 | 0.9466 | 0.984 | 0.006467 | 0.001113 |
| ds005003-sub-RS001 rh | e1 | 0.2227 | 0.7039 | 0.2207 | 0.8496 | 0.9509 | 0.0009546 | 0.0001065 |
| ds005003-sub-RS001 rh | e2 | 0.2634 | 0.7105 | 0.258 | 0.8241 | 0.948 | 0.000856 | 5.326e-05 |
| ds005003-sub-RS001 rh | e2~e1 | 0.1879 | 0.4408 | 0.1864 | 0.8338 | 0.9579 | 0.0009999 | 8.144e-05 |
| ds005454-sub-16 lh | e1 | 0.1971 | 0.4668 | 0.1973 | 0.9237 | 0.988 | 0.002954 | 0.0007465 |
| ds005454-sub-16 lh | e2 | 0.1239 | 0.3119 | 0.1234 | 0.9322 | 0.9897 | 0.003336 | 0.0008941 |
| ds005454-sub-16 lh | e2~e1 | 0.3054 | 0.7449 | 0.3054 | 0.9208 | 0.9808 | 0.003086 | 0.0009389 |
| ds005454-sub-16 rh | e1 | 0.2985 | 0.9804 | 0.2921 | 0.8765 | 0.9191 | 0.009852 | 0.002511 |
| ds005454-sub-16 rh | e2 | 0.4467 | 1.142 | 0.3949 | 0.8449 | 0.9011 | 0.01075 | 0.002702 |
| ds005454-sub-16 rh | e2~e1 | 0.3003 | 0.4498 | 0.2748 | 0.9249 | 0.9609 | 0.004783 | 0.0006468 |

| surface | run | displacement.turned_mean | displacement.turned_p95 | displacement.mean | sphere.folded | sphere.distance_error | sphere.area_error | registered.mean | registered.p95 | labels.aparc.agree | labels.aparc.dice | labels.aparc.a2009s.agree | atlas.sulc_r | atlas.curv_r |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| ds000005-sub-01 lh | e1 | 0.9132 | 1.741 | 2.063 | 45 | 19.29 | 0.3349 |  |  |  |  |  |  |  |
| ds000005-sub-01 lh | s1 | 0.7971 | 1.594 | 1.114 | 41 | 19.29 | 0.3386 | 0.3003 | 0.9124 | 0.9881 | 0.9837 | 0.9684 | 0.8751 | 0.6119 |
| ds000005-sub-01 lh | s2 | 1.168 | 1.832 | 1.252 | 43 | 19.27 | 0.337 | 0.348 | 0.9566 | 0.9877 | 0.9834 | 0.9682 | 0.8738 | 0.6108 |
| ds000005-sub-01 lh | s2~s1 | 0.542 | 1.091 | 1.216 | 43 | 19.27 | 0.337 | 0.24 | 0.5941 | 0.9898 | 0.9866 | 0.9721 | 0.8738 | 0.6108 |
| ds000005-sub-01 rh | e1 | 0.4677 | 1.062 | 1.026 | 36 | 18.75 | 0.3441 |  |  |  |  |  |  |  |
| ds000005-sub-01 rh | s1 | 1.786 | 3.673 | 1.841 | 34 | 19.32 | 0.2354 | 0.7025 | 1.69 | 0.9793 | 0.972 | 0.9525 | 0.8695 | 0.6055 |
| ds000005-sub-01 rh | s2 | 1.946 | 4.685 | 2.588 | 33 | 19.33 | 0.2258 | 0.8324 | 1.777 | 0.9767 | 0.9698 | 0.9483 | 0.8566 | 0.5984 |
| ds000005-sub-01 rh | s2~s1 | 1.055 | 1.858 | 1.755 | 33 | 19.33 | 0.2258 | 0.5881 | 1.182 | 0.9822 | 0.9762 | 0.9513 | 0.8566 | 0.5984 |
| ds000228-sub-pixar008 lh | e1 | 0.4557 | 0.9081 | 0.5805 | 0 | 18.94 | 0.3602 |  |  |  |  |  |  |  |
| ds000228-sub-pixar008 lh | s1 | 1.031 | 1.814 | 3.065 | 0 | 18.95 | 0.3556 | 0.5067 | 1.282 | 0.9847 | 0.9814 | 0.9626 | 0.8198 | 0.5636 |
| ds000228-sub-pixar008 lh | s2 | 0.7166 | 1.582 | 1.193 | 0 | 18.96 | 0.3546 | 0.3903 | 0.9159 | 0.9858 | 0.9796 | 0.9644 | 0.8299 | 0.5643 |
| ds000228-sub-pixar008 lh | s2~s1 | 0.5822 | 1.075 | 2.757 | 0 | 18.96 | 0.3546 | 0.4969 | 1.115 | 0.983 | 0.9776 | 0.9596 | 0.8299 | 0.5643 |
| ds000228-sub-pixar008 rh | e1 | 1.475 | 2.651 | 1.599 | 0 | 20.81 | 0.1848 |  |  |  |  |  |  |  |
| ds000228-sub-pixar008 rh | s1 | 1.816 | 3.029 | 2.653 | 0 | 20.81 | 0.2452 | 0.517 | 1.375 | 0.9863 | 0.9819 | 0.9603 | 0.8387 | 0.558 |
| ds000228-sub-pixar008 rh | s2 | 1.804 | 3.53 | 2.738 | 0 | 20.2 | 0.3501 | 1.019 | 2.482 | 0.979 | 0.969 | 0.9451 | 0.8352 | 0.559 |
| ds000228-sub-pixar008 rh | s2~s1 | 1.848 | 4.013 | 3.621 | 0 | 20.2 | 0.3501 | 0.6755 | 1.545 | 0.983 | 0.9745 | 0.9546 | 0.8352 | 0.559 |
| ds002422-sub-02 lh | e1 | 0.7195 | 1.825 | 2.035 | 74 | 19.29 | 0.2321 |  |  |  |  |  |  |  |
| ds002422-sub-02 lh | s1 | 0.9249 | 1.614 | 2.628 | 75 | 19.34 | 0.2401 | 1.205 | 3.215 | 0.9735 | 0.967 | 0.9487 | 0.7946 | 0.5101 |
| ds002422-sub-02 lh | s2 | 1.389 | 3.613 | 2.578 | 75 | 19.32 | 0.2315 | 0.8825 | 2.154 | 0.9782 | 0.9723 | 0.9528 | 0.7926 | 0.5095 |
| ds002422-sub-02 lh | s2~s1 | 1.77 | 3.671 | 2.143 | 75 | 19.32 | 0.2315 | 0.5434 | 1.505 | 0.9852 | 0.9822 | 0.9656 | 0.7926 | 0.5095 |
| ds002422-sub-02 lh | u1 | 0.662 | 1.519 | 1.138 | 73 | 19.31 | 0.2318 |  |  |  |  |  |  |  |
| ds002422-sub-02 rh | e1 | 0.391 | 0.8173 | 0.5914 | 0 | 19.44 | 0.2333 |  |  |  |  |  |  |  |
| ds002422-sub-02 rh | s1 | 0.7604 | 1.479 | 2.312 | 0 | 19.49 | 0.2167 | 0.8124 | 2.865 | 0.9816 | 0.9787 | 0.9526 | 0.809 | 0.5198 |
| ds002422-sub-02 rh | s2 | 0.9341 | 1.861 | 1.771 | 0 | 19.44 | 0.2327 | 0.4466 | 1.18 | 0.9865 | 0.9811 | 0.9679 | 0.8069 | 0.525 |
| ds002422-sub-02 rh | s2~s1 | 1.174 | 2.458 | 1.382 | 0 | 19.44 | 0.2327 | 0.6795 | 2.99 | 0.9832 | 0.9806 | 0.9566 | 0.8069 | 0.525 |
| ds004173-sub-603309 lh | e1 | 0.9118 | 2.166 | 1.362 | 0 | 24.53 | 0.2707 |  |  |  |  |  |  |  |
| ds004173-sub-603309 lh | s1 | 1.873 | 3.859 | 2.105 | 281 | 24.5 | 0.2767 | 0.6818 | 1.992 | 0.9823 | 0.98 | 0.9568 | 0.8001 | 0.488 |
| ds004173-sub-603309 lh | s2 | 1.483 | 3.749 | 2.149 | 0 | 24.35 | 0.2789 | 1.095 | 3.05 | 0.9729 | 0.9667 | 0.9415 | 0.7867 | 0.4813 |
| ds004173-sub-603309 lh | s2~s1 | 1.535 | 2.76 | 2.449 | 0 | 24.35 | 0.2789 | 1.04 | 2.803 | 0.9737 | 0.967 | 0.9436 | 0.7867 | 0.4813 |
| ds004173-sub-603309 lh | u1 | 1.836 | 3.959 | 2.122 | 366 | 24.65 | 0.2753 |  |  |  |  |  |  |  |
| ds004173-sub-603309 rh | e1 | 1.13 | 2.471 | 1.41 | 0 | 23.51 | 0.2604 |  |  |  |  |  |  |  |
| ds004173-sub-603309 rh | s1 | 1.291 | 2.574 | 2.246 | 0 | 23.55 | 0.2437 | 0.4555 | 1.32 | 0.9867 | 0.9832 | 0.9609 | 0.8307 | 0.5267 |
| ds004173-sub-603309 rh | s2 | 0.7679 | 1.569 | 1.644 | 0 | 23.51 | 0.2302 | 0.4748 | 1.346 | 0.9857 | 0.9811 | 0.9584 | 0.8349 | 0.5274 |
| ds004173-sub-603309 rh | s2~s1 | 1.435 | 2.897 | 2.218 | 0 | 23.51 | 0.2302 | 0.5516 | 1.52 | 0.9841 | 0.9789 | 0.9582 | 0.8349 | 0.5274 |
| ds005003-sub-RS001 lh | e1 | 1.146 | 2.41 | 2.247 | 22 | 20.23 | 0.2306 |  |  |  |  |  |  |  |
| ds005003-sub-RS001 lh | s1 | 1.061 | 1.982 | 2.156 | 20 | 20.26 | 0.2303 | 0.4853 | 1.13 | 0.9839 | 0.9789 | 0.9599 | 0.7646 | 0.4692 |
| ds005003-sub-RS001 lh | s2 | 1.038 | 1.856 | 1.071 | 23 | 20.28 | 0.2303 | 0.7917 | 1.824 | 0.9791 | 0.972 | 0.9497 | 0.7692 | 0.463 |
| ds005003-sub-RS001 lh | s2~s1 | 1.175 | 2.431 | 2.399 | 23 | 20.28 | 0.2303 | 0.527 | 1.386 | 0.9832 | 0.9785 | 0.9566 | 0.7692 | 0.463 |
| ds005003-sub-RS001 lh | u1 | 1.495 | 2.394 | 1.529 | 19 | 20.2 | 0.2324 |  |  |  |  |  |  |  |
| ds005003-sub-RS001 rh | e1 | 0.2672 | 0.5732 | 0.2933 | 0 | 18.46 | 0.3187 |  |  |  |  |  |  |  |
| ds005003-sub-RS001 rh | s1 | 0.8705 | 1.576 | 2.074 | 0 | 18.48 | 0.3157 | 0.3722 | 0.8848 | 0.9868 | 0.9821 | 0.9628 | 0.8229 | 0.5201 |
| ds005003-sub-RS001 rh | s2 | 3.543 | 6.53 | 3.725 | 0 | 18.52 | 0.3141 | 0.3912 | 1.118 | 0.9877 | 0.9839 | 0.9633 | 0.8183 | 0.5158 |
| ds005003-sub-RS001 rh | s2~s1 | 2.921 | 5.452 | 3.378 | 0 | 18.52 | 0.3141 | 0.3817 | 0.9574 | 0.9897 | 0.9865 | 0.9628 | 0.8183 | 0.5158 |
| ds005454-sub-16 lh | e1 | 0.2697 | 0.6324 | 0.2998 | 2 | 20.65 | 0.196 |  |  |  |  |  |  |  |
| ds005454-sub-16 lh | s1 | 1.201 | 2.569 | 1.623 | 11 | 20.59 | 0.2159 | 1.041 | 2.292 | 0.9719 | 0.9611 | 0.9439 | 0.7637 | 0.45 |
| ds005454-sub-16 lh | s2 | 1.132 | 2.052 | 3.553 | 7 | 20.65 | 0.1844 | 1.05 | 2.468 | 0.9766 | 0.9669 | 0.9469 | 0.7382 | 0.4357 |
| ds005454-sub-16 lh | s2~s1 | 1.546 | 3.087 | 4.59 | 7 | 20.65 | 0.1844 | 1.206 | 2.933 | 0.9695 | 0.9597 | 0.9386 | 0.7382 | 0.4357 |
| ds005454-sub-16 rh | e1 | 1.902 | 3.853 | 2.683 | 0 | 22.13 | 0.2647 |  |  |  |  |  |  |  |
| ds005454-sub-16 rh | s1 | 1.878 | 4.392 | 3.251 | 0 | 22.2 | 0.2655 | 19.55 | 60.44 | 0.7497 | 0.5894 | 0.6429 | 0.6772 | 0.3979 |
| ds005454-sub-16 rh | s2 | 2.338 | 4.809 | 2.545 | 0 | 22.12 | 0.2604 | 18.26 | 60.66 | 0.7746 | 0.6333 | 0.6814 | 0.7143 | 0.4248 |
| ds005454-sub-16 rh | s2~s1 | 1.319 | 3.247 | 2.75 | 0 | 22.12 | 0.2604 | 2.431 | 5.8 | 0.9519 | 0.9196 | 0.9079 | 0.7143 | 0.4248 |

Displacements in mm, `turned` after the best rotation; `distance_error` in per cent; empty: not run, or measured by
the other call.

### 6.5 The check of this text

A model of §4 written from this text alone (`validation/investigations/freesurfer-mris-sphere-spec-check/`, **closed**
to the clean room: written by this spec's writer), in double precision, with its own random numbers, whole arrays at a
time, the parabola of §4.5 solved in double and the last folds removed one neighbourhood at a time **(observed)**:

- **Quick call**, ds005454-sub-16's right hemisphere: the inflation's last printed distance equal (126.393 mm); the
  first energy 8131.3562 against FreeSurfer's 8131.3561; 13, 14, 14 and 15 steps in the four epochs against 13, 14, 13
  and 15; the sphere 0.48 mm from FreeSurfer's, where FreeSurfer itself moves by 0.29 mm when a last bit of its input
  changes (0.41 on average over the twelve surfaces); 3,186 folded faces against 3,516, Dice 0.86 (FreeSurfer against
  itself 0.88). Three more surfaces, the model's distance and Dice, then FreeSurfer's own with a last bit changed:
  ds005454-sub-16's left 0.09 mm and 0.93 (0.20, 0.92); ds000228-sub-pixar008's left 0.97 and 0.84 (0.87, 0.82);
  ds004173-sub-603309's right 0.24 and 0.94 (0.27, 0.92). Over the four: 0.44 mm against 0.41.
- **Full call**, the same surface: FreeSurfer's first 29 energies (its own trace, the variable `FREESURFER_logSSE`)
  reproduced to five or six digits, the folds' part exactly, the distances' part within 1 % (other draws); the printed
  distance errors 22.08, 22.08 and 20.76 against 21.86, 21.86 and 20.85; 9 folded faces before the last stage against
  14, none after three steps against none after sixteen; the sphere after the best rotation 1.6 to 2.5 mm from two of
  FreeSurfer's seeds (two runs of the model, 1.9 on average), which are 1.9 mm from each other. The left hemisphere:
  0.8 and 1.4 mm, FreeSurfer's two seeds 1.2; 4 folded faces left against 7 (this model's simple removal does not end
  every fold). ds000228-sub-pixar008's left: 1.7 mm from the recorded one, where FreeSurfer's other seed lies 1.0 mm
  from it; no folds.
- **fsaverage4's surface** (2,562 vertices), full call: 0.6 to 0.8 mm from three of FreeSurfer's seeds, as far as they
  are from each other (§4.3), after 489 energies against 491.

So double precision, another line search and other random numbers leave the model about as far from FreeSurfer as
FreeSurfer's seeds are from each other (the three surfaces' averages: 1.52 mm from the recorded spheres, FreeSurfer's two other seeds 1.38), on the surfaces tried (two hemispheres of one head, one of another, and fsaverage4): few, and one or
two runs each. The trial of §6.3 is the test, not this.

The check also corrected the options spec: momentum steps belong to the quick call only, the scale is a constant of the
run, three rings are kept whole, several exit statuses.

### 6.6 The candidate

```sh
T=validation/investigations/freesurfer-mris-sphere-compare/sphere.py
python -P $T candidate --head ds005454-sub-16 --hemi rh --call full --input recorded --tag <tag> --candidate '<the candidate program>' --threads 4 [--after]
python -P $T trial --tag <tag> --candidate '<the candidate program>' --threads 4 --after
python -P $T cli --candidate '<the candidate program>'
```

The candidate is given recon-all's arguments (§1) after its own, in the subject's `scripts` folder beside `surf`.
Start with ds005454-sub-16's right hemisphere, the smallest (FreeSurfer: 51 s quick, 7 minutes full).

## 7. The speed plan

`sphere.py speed` times FreeSurfer's program (never served from the cache) and the candidate in turns at the same
thread counts. **The goal: considerably faster than FreeSurfer and than the replica at 1, 4 and 8 threads**, in both
calls. Where FreeSurfer's time goes **(observed** by the replica's track with a sampling profiler, ds000005-sub-01,
one thread**)**, and what this text leaves open:

- **The last folds** (§4.6), about 60 % of a full call that runs to its 1,000 steps: every step recomputes the areas,
  normals and distances of the whole surface twice to move a few hundred vertices. A clean room keeps the faces around
  the folds only: the stage then costs nothing worth measuring.
- **The averaging** (§4.5 item 1): 1,024 passes over the surface per step at the coarsest level, 1,364 per sweep of
  the seven levels. The filter is linear and the same at every step: vertices renumbered so that neighbours lie
  together in memory, three components beside each other, several passes per block of vertices, threads over blocks;
  or the same filter by fewer products (a polynomial in the averaging matrix of much lower degree, a coarser mesh for
  the coarse levels), whose difference §6.3 judges.
- **The energy** (about nine evaluations per step, 6 to 13 million distances each): distances between unit vectors need no
  arc tangent table; the pairs in the vertices' new order; threads over pairs with sums that do not depend on the thread
  count (fixed blocks). The direction needs the same distances as the energy before it.
- **The drawing of distances** once per run: independent per vertex (a random stream per vertex keeps the result the same
  at any thread count).
- FreeSurfer itself gains little from threads (quick 91 / 56 / 47 s at 1 / 4 / 8): the clean room's gain should grow
  with them.

Memory: FreeSurfer 190 to 250 MB on 120,000 vertices; the pairs alone take 12 bytes each (76 a vertex) with 32-bit
numbers: a clean room fits in the same.

## 8. Defects

| ID | What FreeSurfer does | Default | `reproduce` |
|---|---|---|---|
| FS-1751 | an output that cannot be written: the writer's messages, then the usual last lines and status **0** (§2) | the same lines, status 1 (rule A) | status 0 |

The options spec's §13 has the others: the missing values (FS-1531), numbers beyond an integer (FS-1532), long names
(FS-1533, FS-1539, FS-1540), `-adaptive`, `-NLDIST`, `-expand`, `-T`, large rings (FS-1534 to FS-1538).

## 9. Open items (after relay 44)

1. **The rule of §6.3 is decided; its limits wait for `s3`, `s4`, `e3` and `e4`** on the twelve surfaces (running since 2026-12-23): computed once more by the same formula, then final.
2. **One unit of noise upstream** (`u1`): three surfaces measured, not part of the rule.
3. **The draw rule** (§4.3): whether another way to draw the eight neighbours is as good. Mixed evidence; a clean room
   that wants a cheaper draw tries it in a trial.
4. **FreeSurfer's registration of ds005454-sub-16's right hemisphere** (§6.3): the recorded run sits in another, worse minimum than seeds 1, 2 and 3 (`docs/findings/fs-mris-register-another-minimum.md`; `specs/mris_register.md` §9.1).
5. **Speed**: every time in this file was taken beside other jobs or read from FreeSurfer's own log: a first estimate.
