# `mris_inflate` (FreeSurfer 8.2.0): program-level behaviour spec

**A program-level spec**, after `specs/freesurfer-mris-sphere.md` and `specs/freesurfer-mris-register.md`, and much shorter: here the clean room is
asked for **FreeSurfer's files, bit for bit**, because nothing in the method makes that slow (§5). Written by the spec writer (FreeSurfer's foundations, track E,
relay 46, 2026-12-23) from FreeSurfer 8.2.0's source, black-box runs of the official program and the replica author's `specs/mris_inflate.md` (**"the options spec"** below, with its
section); behaviour, maths, conventions, messages and the validation plan, never code or routines (`docs/porting-guide.md` §1). What black-box runs confirmed is marked **(observed)**.

**The two specs.** The options spec holds every option, message, file and defect, operation by operation: it is complete and stays the reference. This file says what recon-all's calls compute, in which order to read the rest, how to judge a candidate, and
where the speed is.

| Part | State |
|---|---|
| §1 Where it runs, §2 The reading path, §3 The method | READY: checked by a model that gives FreeSurfer's files bit for bit (§4.4) |
| §4 The validation plan | READY: **the judging rule (§4.2) is DECIDED: equality** (the orchestrator, 2026-12-23, before any candidate existed) |
| §5 The speed plan, §6 Defects | READY |

**Whoever implements it must not open** FreeSurfer's source, the replica crates (`crates-freesurfer/`), the findings `docs/findings/freesurfer-*.md`, `docs/freesurfer/`, the closed probes and models (`validation/probes/fs-*`,
`validation/investigations/freesurfer-mris-inflate-spec-check/`), nor `docs/parts/`. Allowed: this file, the other specs, the papers, FreeSurfer's documentation and black-box runs of the official program.

**Paper.** Fischl B, Sereno MI, Dale AM (1999), *Cortical surface-based analysis II: Inflation, flattening, and a surface-based coordinate system*, NeuroImage 9:195-207 (the inflation and the average convexity, FreeSurfer's `sulc`).

## 1. Where it runs

`mris_inflate` smooths a folded surface into a balloon-like one while it keeps the distances between near vertices, and sums how far each vertex moved along its normal: the **sulcal depth**. recon-all runs it twice a hemisphere in both streams, in the
subject's `scripts` folder:

    mris_inflate -no-save-sulc ../surf/?h.smoothwm.nofix ../surf/?h.inflated.nofix
    mris_inflate ../surf/?h.smoothwm ../surf/?h.inflated

| Call | Reads | Writes | Read by |
|---|---|---|---|
| nofix | `?h.smoothwm.nofix` (before the topology is corrected) | `?h.inflated.nofix` | `mris_sphere -q` (`?h.qsphere.nofix`), `mris_fix_topology` |
| final | `?h.smoothwm` | `?h.inflated`, `?h.sulc` | `mris_sphere`, `mris_curvature` (`?h.inflated.H`, `.K`); `?h.sulc`: `mris_register`, `mris_ca_label`, every map of folding |

FreeSurfer's time: about 6 s a call at one thread, 3.8 at four, 3.4 at eight (`docs/validation/freesurfer-mris-inflate.md`: the four calls of ds000005-sub-01, 24.1 / 15.3 / 13.7 s; the replica 20.5 / 9.4 / 8.1 s; other jobs beside: first estimates). Peak memory about 184 MiB.

## 2. The reading path

For recon-all's two calls, in this order: the options spec's §2, §3 and, of its §4, "the distance term", "the normalized spring term" (both with the scales above them), "the RMS height" and "the step length"; its §6; `specs/mris_smooth.md` §5's momentum time step; in
`specs/freesurfer-surfio.md` the reading (§85, §86; ready: §170), the metric properties of a surface of kind 0 (§38 to §41, §20's plane formula, §88's two rings), storing them (§28), the averaging of gradients (§104.1), scaling to the original area (§45, §16's
anisotropic scale), centring (§16), the zero mean (§22), writing (§82, §76; ready: §170, §171) and curvature files (§122; ready: §172). Everything else in the options spec serves options recon-all never gives. **The program is complete with all of them** (CLAUDE.md, "Full completeness for every tool"): a relay that has only
recon-all's calls answers the others with a clear error and status 1, lists them in its record, and the program is not called finished.

## 3. The method (all MUST)

Positions `p_v`, normals `n_v`, `N1(v)` and `N2(v)` the vertices within one and two edges, `D⁰` and `D` the straight distances from `v` to each of `N2(v)` at the start and now, `A⁰` and `A` the whole area at the start and now.

1. The surface is read; two rings with their distances; the normals; areas and distances stored; the scaling to the original area (a factor of exactly 1 here, which leaves the vertices alone).
2. **Sixty steps** in six passes of ten, with `a` = 16, 8, 4, 2, 1, 0 averages and the distances' weight `0.1 sqrt(a)` (nothing in the last pass). At each step:
   - **the distances' pull**: `(1 / q) Σ_{j ∈ N2(v)} (D_vj - D⁰_vj / s) e_vj` with `s = sqrt(A⁰ / A)`, `q` the mean count of neighbours in `N2`, `e_vj` the unit vector to `p_j`; its part along `n_v` taken out; times the weight;
   - **averaged `a` times** over each vertex and `N1(v)`;
   - **the smoothing**: `sqrt(A⁰ / A)` times the mean of `p_j - p_v` over `N1(v)`, added; then the mean over all vertices of its part along the normals, times `n_v`, taken away;
   - **the movement**: `o ← 0.9 g + 0.9 o`, cut to 1 mm, `p ← p + o`; **the sulcal depth** grows by `o · n_v`, with the normal from before the movement;
   - the normals, distances and areas of the new positions; the RMS height; every fifth step a line with it. The inflation would end once the height is below 0.015: it stands at 0.018 to 0.085 after them on the recorded heads, so all sixty steps are made **(observed)**.
3. The surface centred on 0 by its box and scaled to its original area; the sulcal depth less its mean.

**The arithmetic is the options spec's**, float or double as it says, with one detail that decides every last digit **(observed)**: **the time step 0.9 is a `float` (0.89999997615814208984375) widened to double** before it multiplies the gradient. With a double 0.9 the surfaces move by
well under a hundredth of a millimetre on average, yet hardly a value is FreeSurfer's (§4.3).

Where an order matters: the area's sum over the faces in at most 128 ranges (surfio §41); the smoothing's mean over the vertices, one sum in double in vertex order; the depth's mean likewise; each vertex's own sums in the order of its neighbour list or face list. Everything else is one vertex or one face
by itself: **any number of threads and any vector width give the same bits**.

## 4. The validation plan

### 4.1 The tool

`validation/investigations/freesurfer-mris-inflate-compare/inflate.py` (open; its README has every command): FreeSurfer's program as a black box through the oracle-output cache, a candidate beside it on the same files.

- `recorded`: recon-all's four calls on the six recorded heads (24): every coordinate, face, value of the sulcal depth, the surface file's tags and command lines, both streams (the resource usage's values, the minutes and the time stamps hidden).
- `cases`: 70 calls: on fsaverage5's left white surface (10,242 vertices, whose steps reach the 1 mm limit), one or two per option of the options spec's §1 that changes a number; on a small closed body of voxels given as a **quadrangle file** (floats, and
  hundredths of a millimetre), a triangle file and a text file, with one, two and three rings, `-sphere`, `-lm`, every term, and written as text and as GIFTI; and the command lines that end early.
- `diagnostics`: 17 calls with `-v` and `-w` (the options spec's §7: the lines about one vertex, the log, the snapshots, the vertex's files), against a prebuilt program that makes the same calls of FreeSurfer's library: the official program would print
  the licence file.
- `speed`.

### 4.2 The judging rule: DECIDED (the orchestrator, 2026-12-23), final

**Equality, and no other way**: `recorded` 24 of 24 in both modes; `cases` 70 of 70 and `diagnostics` 17 of 17 in `reproduce`, and its default different only where a defect of §6 is corrected. No statistical way is offered: §3's last paragraph says why it would buy no speed, and the sulcal depth steers
`mris_register`, whose result a last bit already moves by 0.3 mm (`specs/freesurfer-mris-register.md` §6.4).

### 4.3 What a last digit does

The model of §4.4 with 0.9 in double instead of `float` (3e-8 of each movement), against FreeSurfer's files:

| file (12 of each) | values that differ | mean distance, mm: average (largest) | largest distance, mm: average (largest) |
|---|---|---|---|
| `?h.inflated.nofix` | 99.4 to 100.0 % | 4.8e-05 (0.00033) | 0.011 (0.029) |
| `?h.inflated` | 99.5 to 100.0 % | 0.00032 (0.0035) | 0.021 (0.053) |
| `?h.sulc` | 97.5 to 99.1 % | 1.5e-05 (3.7e-05) | 0.13 (0.39) |

### 4.4 The check of this text

A model written from §3 and the sections of §2 (`validation/investigations/freesurfer-mris-inflate-spec-check/`, **closed** to the clean room: by this text's own writer), plain loops, one thread, gives **all 24 recorded files bit for bit, and the twelve sulcal depths** **(observed)**. It found the one gap above (the options
spec said "0.9").

The tool itself was checked with larmorx's replica as the candidate: `recorded` 24 of 24 equal in its default mode, `cases` 70 of 70 and `diagnostics` 17 of 17 under `reproduce`.

## 5. The speed plan

**The goal: well under a second a call at one thread, and faster still at 4 and 8** (FreeSurfer: 6 / 3.8 / 3.4 s). Where the time goes in the model (9 s, no optimization at all; ds000005-sub-01's left `smoothwm`, 123,000 vertices, a first estimate): **the vertex normals 5.8 s**, the distances' pull 0.7, the RMS height
0.6, the averaging 0.6, the distances 0.4, smoothing and movement 0.3, areas 0.1.

- **Normals**: each face has three corner normals, each from two edges made unit length first (surfio §40). A face's three edges serve all three corners (with a sign, which changes no bit of a length): three square roots and three quotients of vectors a face instead of six, eight or sixteen faces at a time; then a
  vertex adds up its corners in face-list order. The area comes from the same edges.
- **One neighbour table** in one flat array, sixteen or so numbers a vertex, the vertices renumbered so that neighbours lie together in memory (the sums' orders are the file's: keep each vertex's own list order; the two sums over all vertices and the area's over the faces go in the file's numbering).
- **The distances and the pull in one pass**: the pull needs the offset and its length again; the RMS height needs the same offsets a third time. (The height is printed every fifth step and compared with 0.015 at every step: it must be computed, but beside the distances.)
- **The averaging** (31 passes for every ten steps): three components beside each other; two buffers.
- **Threads**: every loop over vertices or faces in fixed pieces; the three sums in order after them.

Memory: positions, normals, movements, gradients (twice), two distances per neighbour pair of two rings (18 a vertex): about 40 MB for 123,000 vertices.

## 6. Defects

The options spec's §10. None changes recon-all's result.
