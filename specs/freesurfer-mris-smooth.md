# `mris_smooth` (FreeSurfer 8.2.0): program-level behaviour spec

**A program-level spec**, the shortest of its kind: recon-all's four calls are one averaging of the vertices' positions, and the clean room is asked for **FreeSurfer's files, bit for bit**. Written by the spec writer (FreeSurfer's foundations, track E, relay 47, 2026-12-23)
from FreeSurfer 8.2.0's source, black-box runs of the official program and the replica author's `specs/mris_smooth.md` (**"the options spec"** below, with its section); behaviour, maths, conventions, messages and the validation plan, never code or routines (`docs/porting-guide.md` §1). What black-box runs confirmed is marked
**(observed)**.

| Part | State |
|---|---|
| §1 Where it runs, §2 The reading path, §3 The method | READY: checked by a model that gives FreeSurfer's files bit for bit (§4.3) |
| §4 The validation plan | the tool READY; **the judging rule (§4.2) DECIDED: equality** (the orchestrator, 2026-12-23, before any candidate existed) |
| §5 The speed plan, §6 Defects | READY |

**Whoever implements it must not open** FreeSurfer's source, the replica crates (`crates-freesurfer/`), the findings `docs/findings/freesurfer-*.md`, `docs/freesurfer/`, the closed probes and models (`validation/probes/fs-*`,
`validation/investigations/freesurfer-mris-curvature-spec-check/`), nor `docs/parts/`. Allowed: this file, the other specs, FreeSurfer's documentation and black-box runs of the official program.

## 1. Where it runs

recon-all runs it twice a hemisphere in both streams, in the subject's `scripts` folder:

    mris_smooth -nw -seed 1234 ../surf/?h.orig.nofix ../surf/?h.smoothwm.nofix
    mris_smooth -n 3 -nw -seed 1234 ../surf/?h.white.preaparc ../surf/?h.smoothwm

| Call | Reads | Writes | Read by |
|---|---|---|---|
| nofix | `?h.orig.nofix` (the tessellation, before the topology is corrected) | `?h.smoothwm.nofix` | `mris_inflate` |
| final | `?h.white.preaparc` | `?h.smoothwm` | `mris_inflate`, `mris_sphere`, `mris_register`, `mris_ca_label`, `mris_curvature_stats` |

FreeSurfer's time: about 2 s a call at any count of threads (`docs/validation/freesurfer-mris-smooth.md`; the four calls of ds000005-sub-01 8.4 / 6.9 / 9.0 s at 1, 4 and 8 threads, the replica 6.7 / 5.5 / 7.7 s, other jobs beside: first estimates). Peak memory about 184 MiB.

## 2. The reading path

For recon-all's calls: the options spec's §1 (`-n`, `-nw`, `-seed`), §2, §3 steps 1, 2 and 5, §6; in `specs/freesurfer-surfio.md` the reading (§85, §86; ready: §170, §171), the vertex normals' moves (§40), **the averaging of positions (§18)**, writing (§82, §76; ready: §170). Everything else in the options spec serves options recon-all
never gives. **The program is complete with all of them** (CLAUDE.md, "Full completeness for every tool"): a relay that has only recon-all's calls answers the others with a clear error and status 1, lists them in its record, and the program is not called finished.

## 3. The method (all MUST)

1. The surface is read, and the metric properties are computed once more: **in each of these three computations a vertex without a normal moves**, with its neighbours (surfio §40; on the recorded heads there is none).
2. **Ten rounds** (three with `-n 3`): every vertex becomes the mean of itself and its neighbours, from the positions of the round before (surfio §18: `float`, the sum from the vertex itself in the neighbour list's order, one division by the count as a `float`).
3. The metric properties of the result (a vertex without a normal moves again), and the surface written.

FreeSurfer computes the second fundamental form before and after, and a curvature it averages ten times, and writes none of it (`-nw`): a program that has no use for them does not compute them. Without `-nw` they are the options spec's §3 steps 3 and 4.

## 4. The validation plan

### 4.1 The tool

`validation/investigations/freesurfer-mris-smooth-probe/compare.py` (open; its README has every command): 44 cases, among them every option and, with `--heads`, recon-all's calls on the recorded heads; the exit status, both streams and every file. The library's groups (surfio §171: `smstep`, `smreal`) come first.

### 4.2 The judging rule: DECIDED (the orchestrator, 2026-12-23), final

**Equality, and no other way**: every case in `reproduce`; the default different only where a defect of the options spec's §9 is corrected; recon-all's calls on the six recorded heads (24 files) equal in both modes.

### 4.3 The check of this text

A model written from §3 (`validation/investigations/freesurfer-mris-curvature-spec-check/`, `model smooth`; **closed** to the clean room: by this text's own writer) gives **all 24 recorded files bit for bit** **(observed)**.

## 5. The speed plan

**The goal: under 0.1 s a call at one thread, reading and writing included** (FreeSurfer: 2 s). The averaging is one pass over some 740,000 neighbours a round; the clean room's library has it already in blocks of near vertices, several rounds a block (`docs/findings/fs-surf-clean-room.md`), 0.4 to 0.7 ms a round for 123,000 vertices on one thread. What is left is the file: 5 MB read and written in one piece each, the neighbour lists from the faces, and one pass of
normals before and after to find a vertex that has none: no unit vectors are needed for that, only whether a vertex's sum of unit corner normals has a length above 0; compute it whole only where all its corners' normals are 0 or could cancel out.

## 6. Defects

The options spec's §9. None changes recon-all's result.
