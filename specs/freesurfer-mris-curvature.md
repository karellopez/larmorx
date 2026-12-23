# `mris_curvature` (FreeSurfer 8.2.0): program-level behaviour spec

**A program-level spec**, after `specs/freesurfer-mris-inflate.md`: here too the clean room is asked for **FreeSurfer's files, bit for bit**, because the one thing that could make that slow, the chain of random numbers, is cheap once it is written well (§5).
Written by the spec writer (FreeSurfer's foundations, track E, relay 47, 2026-12-23) from FreeSurfer 8.2.0's source, black-box runs of the official program and the replica author's `specs/mris_curvature.md` (**"the options spec"** below, with its section);
behaviour, maths, conventions, messages and the validation plan, never code or routines (`docs/porting-guide.md` §1). What black-box runs confirmed is marked **(observed)**.

**The two specs.** The options spec holds every option, message, file and defect: it is complete and stays the reference. This file says what recon-all's calls compute, in which order to read the rest, how to judge a candidate, and where the speed is.

| Part | State |
|---|---|
| §1 Where it runs, §2 The reading path, §3 The method | READY: checked by a model that gives FreeSurfer's files bit for bit (§4.4) |
| §4 The validation plan | the tool READY; **the judging rule (§4.2) DECIDED: equality** (the orchestrator, 2026-12-23, before any candidate existed) |
| §5 The speed plan, §6 Defects | READY |

**Whoever implements it must not open** FreeSurfer's source, the replica crates (`crates-freesurfer/`), the findings `docs/findings/freesurfer-*.md`, `docs/freesurfer/`, the closed probes and models (`validation/probes/fs-*`,
`validation/investigations/freesurfer-mris-curvature-spec-check/`), nor `docs/parts/`. Allowed: this file, the other specs, the papers, FreeSurfer's documentation and black-box runs of the official program.

## 1. Where it runs

`mris_curvature` fits a quadratic surface to the neighbours of each vertex and gives its mean curvature `H` and its Gaussian curvature `K`. recon-all runs it twice a hemisphere in both streams, in the subject's `surf` folder:

    mris_curvature -w -seed 1234 ?h.white.preaparc
    mris_curvature -seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 ?h.inflated

| Call | Reads | Writes | Read by |
|---|---|---|---|
| white | `?h.white.preaparc` | `?h.white.preaparc.K`, `.H` (linked as `?h.white.K`, `?h.white.H`) | recon-all's `-qcache` maps |
| inflated | `?h.inflated` | `?h.inflated.K`, `?h.inflated.H` | nothing in recon-all: `mris_register` computes its own curvature and leaves the atlas's pages of this one unused (`specs/freesurfer-mris-register.md` §2) |

FreeSurfer's time: 1.3 s and **32 to 51 s** a call at one thread; 38 s at eight (`docs/validation/freesurfer-mris-curvature.md`; other jobs beside: first estimates; the replica 1.5 and 41 s). Peak memory 137 and 322 MiB.

## 2. The reading path

For recon-all's two calls, in this order: the options spec's §1 (`-w`, `-seed`, `-thresh`, `-n`, `-a`, `-distances`), §2, §3 and the row `-w` of §5; in `specs/freesurfer-surfio.md` the reading (§85, §86; ready: §170, §171), the vertex normals (§40), three rings (§88), **the sampled
neighbours (§140)**, the tangent planes and the vertex spacing (§94), **the second fundamental form (§103)**, the curvature indices (§102.4), the total variation (§97), the choice of `K` and `H` (§102.3), the threshold by a histogram (§94), the averaging (§116), the normalization (§22), curvature files (§122); all of
them ready: §172, §173. `specs/freesurfer-core.md` §9 the random numbers; `specs/freesurfer-maths.md` the small matrices (`MatrixSVDInverse`, `MatrixConditionNumber`, `MatrixEigenSystem`) and the angle of two vectors (§8.5). Everything else in the options spec serves options recon-all never gives. **The program is
complete with all of them** (CLAUDE.md, "Full completeness for every tool"): a relay that has only recon-all's calls answers the others with a clear error and status 1, lists them in its record, and the program is not called finished.

## 3. The method (all MUST)

1. The surface is read (a vertex without a normal moves, surfio §40). The seed is 1234.
2. **Which neighbours are fitted.** White: the vertices within two edges, about 18. Inflated: the vertices within three edges, and after them, for each distance of 1 to 10 edges, ten of the vertices at that distance (all where there are ten or fewer), drawn so that no two of them stand closer than 32.4 degrees seen from
   the vertex, a limit that shrinks when it cannot be kept (surfio §140.1). Distances 1 to 3 are asked for like the others, so **their vertices stand twice in the list and weigh twice in the fit** **(observed)**: 133 entries a vertex on average, most of one 36 near ones and 97 drawn.
3. **The fit.** At each vertex, in the plane of its tangents `e1`, `e2`: `u`, `v` a neighbour's place in the plane and `z` its height along the normal; `z = c1 u² + 2 c2 u v + c3 v²` by least squares over the list; `k1`, `k2` the eigenvalues of twice that form; `K = k1 k2`, `H = (k1 + k2) / 2`. With `-thresh`, only neighbours
   farther than a quarter of the mean spacing count (the mean over every list, repeats and all; less if fewer than four remain). Then the two extreme thousandths of `k1` and of `k2` are cut (surfio §103.6). An ill-conditioned fit takes the largest and the smallest of `z / (u² + v²)`.
4. The two lines with the total, the indices and the variation (options spec §5).
5. `K`, then `H`, each: made the vertices' curvature; inflated: its extreme thousandths cut by a histogram, **averaged five times** over each vertex and its neighbours, less its mean and divided by its deviation; written.

Three details that decide bits, all in the texts named: the list's order is the order of the sums in `UᵀU` and `Uᵀz` (`float`, one row after the other); a row's three products are rounded from `double`; the draws of a vertex go on from where those of the vertex before it ended, so **one vertex drawn otherwise changes every later one**.

## 4. The validation plan

### 4.1 The tool

`validation/investigations/freesurfer-mris-curvature-compare/curvature.py` (open; its README has every command): FreeSurfer's program as a black box through the oracle-output cache, a candidate beside it on the same files.

- `recorded`: recon-all's four calls on the six recorded heads (24): both files of each, both streams.
- `cases`: 44 calls on fsaverage5's left white surface (10,242 vertices), one or two per option of the options spec's §1 that changes a number, and the command lines that end early.
- `speed`.

The library's own groups (surfio §173: `scsamp`, `scfund`, `sccurv`, `screal`) come first: they show a wrong step by itself.

### 4.2 The judging rule: DECIDED (the orchestrator, 2026-12-23), final

**Equality, and no other way**: `recorded` 24 of 24 in both modes; `cases` all in `reproduce`, and its default different only where a defect of the options spec's §8 is corrected. No statistical way is offered: the seed is FreeSurfer's own, the generator is known, and §5 says why following it costs little.

### 4.3 What the draws decide

The model of §4.4 with other seeds than 1234 in the inflated call (ds000005-sub-01's left hemisphere, 123,004 vertices), against its own files for 1234, which are FreeSurfer's; both files have a deviation of 1:

| seed | `H`: mean difference, 99th percentile, largest | correlation | `K`: the same | correlation |
|---|---|---|---|---|
| 1 | 0.0083, 0.042, 6.0 | 0.9965 | 0.0070, 0.062, 3.6 | 0.9987 |
| 2 | 0.0036, 0.025, 0.44 | 0.99997 | 0.0345, 0.248, 17.0 | 0.976 |

No value stays the same, and nearly all move by under a hundredth of a deviation; the large ones are the few vertices that the two cuts of the extremes and the normalization hold or let go. So a program with draws of its own would give a map as good as FreeSurfer's, but not its numbers.

### 4.4 The check of this text

A model written from §3 and the sections of §2 (`validation/investigations/freesurfer-mris-curvature-spec-check/`, **closed** to the clean room: by this text's own writer; it calls the library functions named in §2's last sentence), plain loops, one thread, gives **all 48 recorded files bit for bit** **(observed)**, and every line
of the two streams with a number stands in recon-all's logs. It found two gaps of surfio §140, closed since: a ring the list holds already is asked for again, and the draw that is kept counts as a try.

The tool itself was checked with larmorx's replica as the candidate: `recorded` 24 of 24 equal in its default mode (and FreeSurfer's own runs there give recon-all's files), `cases` 44 of 44 under `reproduce`.

## 5. The speed plan

**The goal: under three seconds for the inflated call at one thread and under one at eight; the white call under 0.3 s** (FreeSurfer: 32 to 51 s, and 1.3). In the model (no optimization; ds000005-sub-01's left hemisphere, 123,004 vertices, a first estimate) the inflated call takes 41 s, **37 of them the sampled neighbours**.

- **The rings.** A vertex's ten rings hold about 330 vertices. Only their members and places are needed here: the distances along the surface that §140 also computes feed `mris_sphere`, not this program (but its two ways to end the program must be kept: an asked ring's distance not found cannot happen on a connected surface). Rings are one vertex's own:
  any number of threads.
- **The draws.** 158,667,261 random numbers and 438,535,528 angles on that hemisphere: 1,290 and 3,565 a vertex, because ten vertices 32.4 degrees apart hardly fit into a ring and most draws are refused. **A refused draw needs no angle**: a ring has 6 to 60 vertices; keep for each the smallest angle to those taken so far, and bring it up to date when one is taken (nine
  times a ring). A draw is then one random number, one rounding and one comparison: a loop of that shape with a simpler generator makes all of them in 0.5 s beside other jobs (a first estimate; the program's own takes two words of a subtract-with-borrow sequence a draw, perhaps twice that). The angles that are left (about 3,000 a vertex at most, in vectors) belong to the vertex alone and can be computed beforehand by other threads, as tables of the ring's pairs. An angle is an arccosine rounded to `float`:
  compare cosines, and compute the arccosine itself only where the two are within a few units of the last place of the limit.
- **The chain.** The generator's raw numbers do not depend on what they are used for: one thread can make them in blocks ahead. What stays in order is only the walk through them, vertex after vertex, over tables that are ready.
- **The fit.** 133 rows: `UᵀU` (six sums) and `Uᵀz` (three), each in the list's order; eight or sixteen vertices side by side keep every order. The decompositions of a 3 x 3 and a 2 x 2 matrix are `specs/freesurfer-maths.md`'s, and their bits are needed: about a microsecond each. Threads: one vertex by itself; the total and the extremes in vertex order after them.
- **What is not needed**: FreeSurfer computes angles, areas, mean distances and every metric property again before the fit; here the read's normals, the positions and one mean distance are all.

Memory: the lists are 133 numbers a vertex (65 MB) in FreeSurfer; a vertex's list can be dropped once it is fitted (the mean spacing over every list is needed first: one more pass, or the sums kept per vertex as the lists are made).

## 6. Defects

The options spec's §8. None changes recon-all's result.
