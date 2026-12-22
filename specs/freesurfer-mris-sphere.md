# `mris_sphere` (FreeSurfer 8.2.0): program-level behaviour spec

**A program-level spec**, the third after `specs/freesurfer-mri-ca-register.md` and `specs/freesurfer-mri-em-register.md`,
whose form it keeps. It describes the whole program: what it reads, what it writes, the energy it lowers and how FreeSurfer
lowers it, so that a clean room can design its own, much faster implementation and be judged on the program's output
against FreeSurfer's own spread (`docs/porting-guide.md` §3 and "Program-level clean rooms for the heavy programs";
PLAN.md §11.3). Written by the spec writer (FreeSurfer's foundations, track E, relay 43) from FreeSurfer 8.2.0's source,
its documentation, black-box runs of the official program and the replica author's `specs/mris_sphere.md` (below);
behaviour, maths, conventions, messages and the validation plan, never code or routines (`docs/porting-guide.md` §1).
What black-box runs confirmed is marked **(observed)**.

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
| §4 The method | @@MODEL@@ |
| §5 Standard output and standard error | READY |
| §6 The validation plan and FreeSurfer's measured spread | the tool READY; **the judging rule (§6.3) PROPOSED: the orchestrator decides it before any candidate exists** |
| §7 The speed plan, §8 Defects, §9 Open items | READY |

## 1. Where it runs

`mris_sphere` spreads a closed cortical surface over a sphere of radius 100 mm so that distances along the cortex change as
little as possible (Fischl, Sereno, Dale 1999, NeuroImage 9:195-207). recon-all runs it twice per hemisphere in both
streams, in the subject's `scripts` folder (`?h` is `lh` or `rh`):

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
- recon-all's options: `-q` (`doing quick spherical unfolding.`), `-p n` (`limitting unfolding to %d passes`; no effect on the
  quick call), `-a n` (`using n_averages = %d`), `-seed n`, `-threads n` (`Setting OMP_NUM_THREADS=%d`): their
  messages on standard error in the arguments' order.

**Exit statuses (observed)**: 0 after a sphere is written and for `--version` (`mris_sphere freesurfer 8.2.0`, standard
output); 1 for the help, an unknown option and an original surface that cannot be read (`MRISreadOriginalProperties:
could not read surface file <name>`); 255 for an input that is not there (`mris_sphere: could not read surface file <name>`),
251 for one that is no surface; 252 for a number that cannot be read after `-tol`; 139 for a missing value, where the
default gives a clear error and status 1 (the options spec's §13). **An output that cannot be written** (FS-1751): the
writer's messages, then the usual last lines and status **0** in FreeSurfer; status 1 by default (rule A), 0 with
`reproduce`.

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

A triangle file (`specs/freesurfer-surfio.md` §76): the same vertices in the same order at their places on the sphere, **the
same faces in the same order**, each position at 100 mm from the origin (32-bit floats: within 0.00001 **(observed)**);
the real-RAS flag and the volume geometry of the input (`-no-vol-geom`: without a valid one); the command lines of the
input, then this program's; the space tags 22 to 24 as that section says. Nothing else is written in recon-all's calls.

## 4. The method

### 4.1 Overview

**Full call (MUST, in this order):**

1. the start: the input scaled, centred and projected onto the sphere (§4.2);
2. for every vertex, the distances along the original surface to about 60 vertices within seven edges (§4.3);
3. the energy (§4.4): the squared differences between distances on the sphere and on the original surface, and the area
   of folded faces;
4. its descent from smooth to detailed movements (§4.5): first the folds alone, then folds with a tenth of the
   distances' weight, then with their whole weight; then the small folds again among immediate neighbours;
5. the last folds removed by smoothing (§4.6).

**Quick call (MUST):** the input scaled and inflated for 300 steps (§4.7), projected, then only the folded area is lowered,
with a penalty that grows sharper four times (§4.8); no distances, no last stage.

Positions are `p_v`, unit vectors `u_v = p_v / 100`; `n`, `m` the vertex and face counts; `N1(v)` the vertices that share an
edge with `v`; `A⁰_f` face `f`'s area on the original surface, `A⁰ = Σ A⁰_f`; `A_f` its area on the sphere, negative when its
corners run the other way round as seen from outside (`(p_1 - p_0) × (p_2 - p_0) · (p_0 + p_1 + p_2) < 0`: a **folded
face**); `A` the sum of the areas that are not negative; `s = sqrt(A⁰ / A)`, the scale that compares the two surfaces.

### 4.2 The start (MUST)

1. The input's largest extent along x, y or z; above 75 mm the surface is scaled about 0 by 75 over it (prints `scaling brain by
   %2.3f...`).
2. The centre of its bounding box moved to 0.
3. Each vertex moved along its ray from 0 to 100 mm. The sphere is not turned afterwards: its axes stay the input's.
4. When more than 0.8 m faces (rounded) are folded, the surface is inside out: a message, and x is mirrored (the options
   spec's §4); it does not happen in recon-all's calls.

### 4.3 The distances to keep (full call)

For each vertex `v`, its neighbours `N(v)` with a distance `D_vj` each:

- **the first two rings whole** (the vertices one and two edges away): `D_vj` the straight distance on the original surface;
- **eight vertices of each ring 3 to 7** (ring r: the vertices whose shortest way to `v` has r edges); a ring of eight or
  fewer whole. FreeSurfer draws them at random, each at least 40.5 degrees from those already taken, as seen from `v` in space
  (the angle lowered by a quarter whenever a ring has no such vertex left): in effect, one per direction. `D_vj` is the
  length of the shortest path over the edges of the original surface, each edge's length divided by 1.09 (a path of edges is
  longer than the way across the faces), found ring by ring: the least over the neighbours in the ring before of that
  neighbour's distance plus the edge, then once more over the neighbours in the same ring; rings 1 and 2 enter it with
  their straight distances;
- where each of two vertices has the other, both distances become their mean.

That the two rings and the five sampled rings are kept, their sizes and the 1.09: **MUST**. Which eight vertices are drawn:
**FREE** (@@SEEDS@@); one vertex per sector of 45 degrees is as good a choice and needs no random numbers. `q` is the mean count
of neighbours per vertex (about 58).

### 4.4 The energy (MUST)

`E = w_d Σ_v Σ_{j ∈ N(v)} (s d_vj - D_vj)² + w_a Σ_{f folded} (s² A_f - A⁰_f)² + w_n Σ_f [ln(1 + exp(K s² A_f)) / K - s² A_f]`

with `d_vj = 100 · angle(u_v, u_j)` the distance along the sphere. The last sum (the **sharp area penalty**: about 0 for a
face of positive area, `|s² A_f|` for a folded one, the sharper the larger `K`) replaces the second where §4.5 and §4.8 say so.
The exponent is cut at ±400.

**The direction of descent** is not the exact gradient (MUST: it decides which of many minima is reached):

- distances: `g_v = (w_d / q) Σ_j (d_vj - D_vj / s) e_vj`, `e_vj` the unit vector from `p_v` to `p_j` (the chord), then its part
  along the surface's normal at `v` taken out (FreeSurfer's vertex normal; `u_v` serves as well: FREE);
- folded faces (`w_a`), each with `δ = s² A_f - A⁰_f` when `A_f ≤ 0`, else 0: with `a = p_1 - p_0`, `b = p_2 - p_0` and `ν` the
  face's unit normal turned outwards, its corners get `(b × ν - a × ν) δ`, `-(b × ν) δ`, `(a × ν) δ`;
- the sharp penalty (`w_n`): the same three moves for every face with `δ = w_n (s² A_f - A⁰_f) / (1 + exp(K s² A_f))`.

### 4.5 The descent of the full call

**One integration** at `c` averages, at most `T` steps, tolerance `τ`:

1. each step: the direction `g` (§4.4); `g` averaged `c` times: each time every vertex takes the mean of its own and its
   immediate neighbours' values (MUST as a filter: `c` averages spread a movement over about sqrt(c) edges; FREE in how it is
   computed);
2. **the step's length**: the energy is computed at `p + t g`, projected back onto the sphere, for `t = 0.001/μ, 0.01/μ, ...`
   below `12.2/μ` (`μ` the mean length of `g`); the last `t` whose energy is no higher than every one before (the
   present one included) is kept, `t / 2` and `3 t / 2` are tried, then the lowest point of the parabola through the
   three when it lies between `t / 10` and `10 t`; the best of all, "no movement" included, is taken (FREE: any line
   search that lowers `E` as well);
3. it ends when a step lowers the energy by less than `τ sqrt((c + 1) / 1024)` percent, after `T` steps, or without
   movement.

**One epoch** with weights `(w_d, w_a)`: integrations at `c` = 1024, 256, 64, 16, 4, 1, 0 (MUST: the order from coarse to
fine), each of at most 25 steps with `τ = 0.5`, and after each but the last one at most 10 **momentum steps** by the same end
rule: `o ← 0.05 sqrt(c + 1) g + 0.9 o`, cut to 1 mm per vertex, `p ← p + o` projected (they leave a minimum of the line
search; FREE).

**The full call's descent (MUST, but for the numbers of steps):**

1. **Folds first**: nothing when the folded area is at most 0.005 % of the whole. Else `w_a = 1` and `w_d` = 1e-6, 1e-5, 1e-3, 1e-2,
   1e-1 in turn, each with integrations at 1024, 256, ..., 0 averages of at most 30 steps, `τ = 0.5`, no momentum steps.
2. An epoch with `(0.1, 1)`, then one with `(1, 1)`.
3. **Small folds**: the neighbours cut to the immediate ones with their straight distances (`q` kept); step 1 again
   with the sharp penalty (`w_n = 1`, `K = 10`, `w_a = 0`) in place of `w_a`, from 32 averages (32, 8, 2, 0), at most 25 steps,
   `τ = 0.01`.

### 4.6 The last folds (full call)

What FreeSurfer does: while folded faces remain, at most 1,000 times: every corner of a folded face moves 0.99 of its way to the
mean of its immediate neighbours and back onto the sphere; the factor falls by 5 % after every ten steps without a new
lowest count; after 50 such steps the corners' neighbours move too (once: the factor 0.99 again).

**MUST**: the vertices that move are those of folded faces and their near surroundings, so that the rest of the sphere stays the
descent's; no more folded faces are left than FreeSurfer leaves (§6.3). **FREE**: how. A clean room is expected to
leave **none**: FreeSurfer's steps move all corners at once and circle around the last few dozen folds of area below 1e-6 mm²
**(observed)**; local solutions (each fold's surroundings flattened alone, a convex target for its vertices) end in a few
steps.

### 4.7 The inflation of the quick call (MUST)

The surface (scaled to 75 mm, centred) is blown up and smoothed at once, 300 steps. At each step, with `n_v` the vertex
normal (the mean of its faces' unit normals, made unit length), `μ_v` the mean of `p_j - p_v` over its immediate
neighbours, `A` the area now and `A⁰` the area at the start:

- **the sphere**: `g_v = 0.025 (1 - r_v / 200) x_v`, `x_v` the unit vector from the centre of the bounding box to `p_v`, `r_v`
  that distance: outwards until 200 mm;
- **the smoothing**: `σ_v = sqrt(A⁰ / A) μ_v` added; then the mean over all vertices of `σ_v · n_v`, times `n_v`, taken away, so
  that smoothing alone does not shrink the surface;
- **the hollows**: `max(0, n_v · μ_v) n_v` added: a vertex below its neighbours is pushed out;
- **the movement**: `o ← 0.9 g + 0.9 o`, cut to 1 mm, `p ← p + o`.

It would end early within 1 % of a sphere of 200 mm, which 300 steps do not reach **(observed**: the printed distance falls
from about 175 to 126 mm**)**. The surface is then scaled by 1/2, centred and projected onto the 100 mm sphere (§4.2 item 3).
What it is for: the inflated surface still has dents, whose rays from the centre cross it more than once; the
inflation opens them, so that the projection starts with few folds that are not the mesh's own.

### 4.8 The descent of the quick call (MUST, but for the numbers of steps)

The start is §4.2's with the inflated surface. No distances: `w_n = 1` alone, with `A⁰_f` the
face areas of the input itself, scaled to 75 mm (no original surface is read). Four epochs with `K` = 10, 40, 160, 640: integrations at 128, 32, 8, 2, 0 averages of at most 25 steps, 10
momentum steps after each but the last, end rule `τ sqrt((c + 1) / 1024)` percent with `τ` = 9.0157. An epoch is run again
while it lowers the energy by more than 9.0157 per step on average as a fraction, which never happens: once each
**(observed)**. The last folds are left: they mark the defects.

## 5. Standard output and standard error (MUST: the forms)

One line each, in this order; **(e)** on standard error, the others on standard output (recon-all's log mixes the two).
Numbers that follow the descent are the program's own; a clean room that descends otherwise prints the same kinds of
lines for its own steps, or leaves out the lines marked (search).

1. (e) the options' messages (§2); `version: 8.2.0`; `available threads: %d`; (e) full: `reading original vertex
   positions...`; `scaling brain by %2.3f...` when §4.2 scales; (e) quick: `inflating...`, then its lines (2); (e)
   `projecting onto sphere...`, `surface projected - minimizing metric distortion...`.
2. Quick, the inflation: `Entering MRISinflateToSphere()`, `inflating to sphere (rms error < 2.00)`, `000: dt: 0.0000, rms
   radial error=%2.3f, avgs=0`, then every fifth step `%03d/300: dt: 0.9000, rms radial error=%2.3f, avgs=0` (the root mean
   square of 200 - r_v), an empty line, `spherical inflation complete.`
3. Quick, (e) the tessellation: `vertex spacing %2.2f +- %2.2f (%2.2f-->%2.2f) (max @ vno %d --> %d)` and `face area %2.2f +-
   %2.2f (%2.2f-->%2.2f)` (the options spec's §6). Per epoch `epoch %d (K=%2.1f), pass %d, starting sse = %2.2f`, one
   `taking momentum steps...` per integration but the last, `pass %d complete, delta sse/iter = %2.2f/%d = %2.5f`; at the
   end `final distance error %%100000.00` (there are no distances: a fixed text).
4. Full: `MRISunfold() max_passes = 1 -------`, the parameters (39 lines, the options spec's §7 item 1 and
   `specs/mris_inflate.md` §7: fixed in recon-all's call but for `host=` and the lines `singular matrix in quadratic form`
   (search)), `--------------------`; `  mrisRemoveNegativeArea()`; `pass 1: epoch 1 of 3 starting distance error %%%2.2f`, `pass 1:
   epoch 2 of 3 ...`; `unfolding complete - removing small folds...`, `starting distance error %%%2.2f`, `removing remaining
   folds...`, `final distance error %%%2.2f` (100 Σ|s d_vj - D_vj| / Σ D_vj over the neighbours in use), `MRISunfold() return,
   current seed %ld`.
5. Full, §4.6: `-01: dt=0.0000, %3d negative triangles  VmPeak %d`; (search) per step `%03d: dt=%2.4f, %3d negative
   triangles` (numbered on from the descent's steps) and `expanding nbhd size to 1`; when folds are left `%03d: %d negative
   triangles`.
6. (e) `writing spherical brain to <output>`; (e) `spherical transformation took %2.4f hours`; `FSRUNTIME@ mris_sphere %7.4f
   hours %d threads`; `#VMPC# mris_sphere VmPeak  %d`; `mris_sphere done`.

