# `mris_ca_label` (FreeSurfer 8.2.0): program-level behaviour spec

**A program-level spec**, after `specs/freesurfer-mris-inflate.md` and `specs/freesurfer-mris-curvature.md`: here too the clean room is asked for **FreeSurfer's files, byte for byte**. The one part that goes vertex after vertex in a random order costs a fifth of a second once nothing in it is computed twice (§5: measured).
Written by the spec writer (FreeSurfer's foundations, track E, relay 48, 2026-12-23) from FreeSurfer 8.2.0's source, black-box runs of the official program and the replica author's `specs/mris_ca_label.md` (**"the options spec"** below, with its section);
behaviour, maths, conventions, messages and the validation plan, never code or routines (`docs/porting-guide.md` §1). What black-box runs confirmed is marked **(observed)**.

**The two specs.** The options spec holds every option, message, file and defect: it is complete and stays the reference. This file says what recon-all's calls compute, in which order to read the rest, how to judge a candidate, and where the speed is.

| Part | State |
|---|---|
| §1 Where it runs, §2 The reading path, §3 The method | READY: checked by a model that gives FreeSurfer's annotations bit for bit (§4.4) |
| §4 The validation plan | the tool READY; **the judging rule (§4.2) FINAL: equality only** (the orchestrator, 2026-12-24, before any candidate existed) |
| §5 The speed plan, §6 Defects | READY |

**Whoever implements it must not open** FreeSurfer's source, the replica crates (`crates-freesurfer/`), the findings `docs/findings/freesurfer-*.md`, `docs/freesurfer/`, the closed probes and models (`validation/probes/fs-*`,
`validation/investigations/freesurfer-mris-ca-label-spec-check/`), nor `docs/parts/`. Allowed: this file, the other specs, the papers, FreeSurfer's documentation and black-box runs of the official program.

**Papers.** Fischl B, van der Kouwe A, Destrieux C, et al. (2004), *Automatically parcellating the human cerebral cortex*, Cerebral Cortex 14:11-22 (the method). Desikan RS, et al. (2006), NeuroImage 31:968-980; Destrieux C, et al. (2010), NeuroImage 53:1-15; Klein A, Tourville J (2012), Frontiers in Neuroscience 6:171 (the three atlases).

## 1. Where it runs

`mris_ca_label` names every vertex of the cortex after an atlas. recon-all runs it three times a hemisphere in both streams, in the subject's `scripts` folder:

    mris_ca_label -l ../label/?h.cortex.label -aseg ../mri/aseg.presurf.mgz -seed 1234 <subject> ?h ../surf/?h.sphere.reg <atlas> ../label/<output>

| Output | Atlas (`$FREESURFER_HOME/average/?h.<...>.atlas.acfb40.noaparc.i12.2016-08-02.gcs`) | Read by |
|---|---|---|
| `?h.aparc.annot` | `DKaparc` | `mris_place_surface` (the final white and pial surfaces: which vertices stay), `mris_anatomical_stats`, `mri_surf2volseg`: the parcellation of every table |
| `?h.aparc.a2009s.annot` | `CDaparc` | `mris_anatomical_stats`, `mri_surf2volseg` |
| `?h.aparc.DKTatlas.annot` | `DKTaparc` | the same |

It reads `?h.smoothwm`, `?h.sphere.reg`, `?h.cortex.label`, `aseg.presurf.mgz`, the atlas (19 to 22 MB) and two icosahedra (orders 4 and 7). FreeSurfer's time, one thread: **6.9 to 12.3 s a call, 9.1 on average** (36 recorded calls, other jobs beside **(observed)**), so 55 s a head; no threads. Peak memory about 900 MiB.
The replica takes a third of the time (`docs/validation/freesurfer-mris-ca-label.md`: first estimates).

## 2. The reading path

For recon-all's calls, in this order: the options spec's §2 (the atlas and its covariances), §3 (with one input: recon-all's six atlases have no other), §4, §5.3, §5.2, §5.3 again, §6, §7.2, §7.3, §7.4. In `specs/freesurfer-surfio.md`: the reading (§85, §86; ready: §170, §171), two rings (§88), the second fundamental form **with its directions** (§94, §103; ready: §173),
the areas of the surface as read (§41), the averaging of a curvature (§116), the normalization (§22), the projection onto the sphere (§152.2), the nearest vertex (§148.1), annotation files (ready: §172). `specs/freesurfer-core.md` §9 the random numbers; `specs/freesurfer-io.md` the colour table and the label file; `specs/freesurfer-maths.md` the small matrices' inverse and
determinant. Everything else in the options spec serves options recon-all never gives. **The program is complete with all of them** (CLAUDE.md, "Full completeness for every tool"): a relay that has only recon-all's calls answers the others with a clear error and status 1, lists them in its record, and the program is not called finished.

## 3. The method (all MUST)

1. **The atlas.** On an icosahedron of order 7 (163,842 nodes): per node the labels seen there, each with its prior and, for two directions, how often each label lies beside it. On one of order 4 (2,562 nodes): per node and label a Gaussian of the mean curvature. Classes too narrow for their training get the mean variance added.
2. **The surface.** The mean curvature `H` of `smoothwm`, averaged over the neighbours as often as the atlas says and normalized when it says so; the two principal directions at each vertex. `sphere.reg`, the middle of its box moved to 0, on radius 100: each vertex's node of order 7, and that node's of order 4.
3. **Each vertex alone**: the label with the largest prior times density at its node.
4. **The midline** from the segmentation: in the corpus callosum, the lateral ventricles, the thalamus and the caudates a vertex becomes `corpuscallosum`, `Medial_wall` or `unknown`.
5. **With the neighbours.** Vertex after vertex in a random order, each takes the label that makes it and its neighbours likeliest: for each of these seven or so vertices the density, the prior, and for each of *its* neighbours how often that label lies in that direction. The next passes look at those that changed and their neighbours, until none changes:
   7 to 25 passes on the recorded heads, the first over every vertex, the second over a tenth to a quarter of them **(observed)**.
6. The midline again.
7. **Small islands** (below a tenth of a label's largest piece) are given to their neighbours, up to six rounds.
8. **A mode filter** over two rings, ten passes or until none changes.
9. Outside the cortex label 0; inside it no vertex stays without a region.

Four details decide vertices, and the options spec now says each **(observed**, §4.3): the centring in step 2; the first found of equally near nodes; the order in which the islands are taken, and their areas on `smoothwm`; the mode filter's first table entry.

## 4. The validation plan

### 4.1 The tools

- `validation/investigations/freesurfer-mris-ca-label-compare/parcellation.py` (open; its README has every command), recon-all's calls: `recorded`: the 36 recorded calls (six heads, both hemispheres, three atlases): the annotation file byte for byte, both streams; `seeds`: what another random order changes; `speed`.
- `validation/investigations/freesurfer-mris-ca-label-probe/compare.py` (open): every option, message and failure, small atlases drawn at random, atlases with two and three inputs.

### 4.2 The judging rule: FINAL (the orchestrator, 2026-12-24, before any candidate existed)

**Equality, and no other way**: `recorded` 36 of 36 in both modes; the probe's cases equal in `reproduce`, its default different only where a defect of §6 is corrected. Why no statistical way: another order of the visits changes 0.4 to 2.4 % of the vertices (§4.3), and these labels say which vertices of the final surfaces may move and go into every table; and the exact order costs a fifth of a
second (§5: measured), so a program of its own order would gain nothing for the spread it brings.

### 4.3 What small changes do

| What was changed | vertices that differ (of 80,000 to 172,000) |
|---|---|
| another random order (`-seed`; six heads, three seeds) | 0.4 to 0.9 % for `aparc` and `aparc.DKTatlas`, 1.6 to 2.4 % for `aparc.a2009s` (options spec §10) |
| the sphere not centred (every vertex 0.002 mm elsewhere) | 0 to 65, on ds005454-sub-16's six calls |
| the first of equally near nodes chosen another way too | 0 to 65 |
| the islands taken piece by piece, or by their areas on the sphere | 2 to 65 |
| the mode filter counting its first table entry | up to 135 |

### 4.4 The check of this text

A model written from the options spec and the texts of §2 (`validation/investigations/freesurfer-mris-ca-label-spec-check/`, **closed** to the clean room: by this text's own writer), plain loops, one thread, gives **all 36 recorded annotations, every vertex, and the 882 lines with counts** **(observed)**. It found the four details above, which the options spec did not say or said otherwise.
The tool was checked with larmorx's replica as the candidate (one head: 6 of 6 equal).

## 5. The speed plan

**The goal: half a second a call at one thread** (FreeSurfer: 9), and less with threads; recon-all's three calls of a hemisphere could share all but the last half of it. The model, without any optimization, takes 3.7 to 5.2 s on ds005454-sub-16's left hemisphere (95,160 vertices):

| Step | s | What makes it small |
|---|---|---|
| the atlas read | 0.3 | the matrices are text: a number reader of its own; per node flat arrays (label, prior, a slice of neighbour labels) |
| the surface read | 0.5 | the library's |
| the curvatures and directions | 0.6 to 0.9 | independent vertices: threads, vectors |
| inputs, sphere, nodes | 0.8 | the nearest node of order 7: a grid of cells made once; **the node of order 4 is a function of the node of order 7**: a table of 163,842 numbers |
| each vertex alone | 0.05 | |
| **with the neighbours** | 0.5 to 1.4 | see below: **0.14 to 0.25 measured, and 0.1 for the tables** |
| islands | 0.05 | |
| the mode filter | 0.6 to 0.9 | a small count array instead of a search in the colour table: under 0.05; only vertices near a change need a second look |
| the cortex label | 0.05 | |

- **With the neighbours**: 148,000 to 254,000 likelihoods a call. Every number in one is known before the first pass: `-0.5 log(det S)`, the inverse, `log(prior)`, the logarithm of each neighbour prior, the direction (first or second) of each edge from each of its ends. What changes is only the labels. So a likelihood is a few dozen additions of numbers from tables. **Tried in the model** (tables made once, nothing else changed; three calls of ds005454-sub-16, load 26 to 34: a first estimate): 0.14 to 0.25 s in place of 0.51 to 1.07, the same annotation to the last vertex; the tables take 0.1 s and may use threads.
  **The order of additions is FreeSurfer's** (options spec §5.2: each vertex's sum by itself, its neighbours' logarithms first), in `double`: then the ties and the last digits are its own.
- **The visits stay one after the other.** With the tables they take less time than starting threads for them; everything else is independent and may use any number of threads with the same bits.
- **The random order**: one draw a vertex a pass, 95,160 x 8 to 25 passes: 10 ms.
- FreeSurfer needs 900 MiB for the atlas (each matrix and each label list its own allocation); flat arrays need 40.

## 6. Defects

The options spec's §9. None changes recon-all's result but FS-1685 (the islands' likelihoods cut to whole numbers before they are compared) and the seed, which recon-all gives.
