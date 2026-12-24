# `mris_place_surface` (FreeSurfer 8.2.0): program-level behaviour spec

**A program-level spec, BEGUN** (after `specs/freesurfer-mris-sphere.md`, whose way it follows): it says what recon-all's placements must achieve, what of FreeSurfer's way there might be free, how far FreeSurfer's own runs lie apart, and what is still to do before a candidate can be judged. Written by the spec writer (FreeSurfer's
foundations, track E, relay 48, 2026-12-23) from FreeSurfer 8.2.0's source, black-box runs of the official program and the replica author's `specs/mris_place_surface.md` (**"the options spec"** below, with its section); behaviour, maths, conventions, messages and the validation plan, never code or routines
(`docs/porting-guide.md` §1). What black-box runs confirmed is marked **(observed)**.

**The two specs.** The options spec holds every option, message, file and defect, and describes the positioning term by term: it stays the reference. This file says which of it a clean room must keep and which it may do its own way.

| Part | State |
|---|---|
| §1 Where it runs, §2 The reading path | READY; the options spec's text **not yet checked by a model** (§7) |
| §3 What must hold and what may be free | a first list; **the orchestrator's word wanted on §3.3** |
| §4 FreeSurfer's own spread | READY: five runs on each of the twelve hemispheres |
| §5 The judging rule | a first design, not to be used |
| §6 The speed plan | first estimates |
| §7 What is left to do | the plan of the next relays |

**Whoever implements it must not open** FreeSurfer's source, the replica crates (`crates-freesurfer/`), the findings `docs/findings/freesurfer-*.md`, `docs/freesurfer/`, the closed probes (`validation/probes/fs-*`), nor `docs/parts/`. Allowed: this file, the other specs, the papers, FreeSurfer's documentation and black-box runs of the
official program.

**Papers.** Dale AM, Fischl B, Sereno MI (1999), *Cortical surface-based analysis I: Segmentation and surface reconstruction*, NeuroImage 9:179-194 (the deformation, its terms); Fischl B, Dale AM (2000), *Measuring the thickness of the human cerebral cortex from magnetic resonance images*, PNAS 97:11050-11055 (the pial surface, the thickness).

## 1. Where it runs

It moves every vertex of a surface to the place where the image changes from white to gray matter (the white surface) or from gray matter to fluid (the pial one), while springs keep the mesh even and faces may not pass through each other. Everything FreeSurfer says about a cortex rests on these two surfaces: the thickness, the areas, the volumes,
`ribbon.mgz`, `bbregister`'s boundary. recon-all runs it eight times a hemisphere in both streams, in the subject's `mri` folder; three are placements:

    mris_place_surface --adgws-in ../surf/autodet.gw.stats.?h.dat --wm wm.mgz --threads <n> --invol brain.finalsurfs.mgz --?h --i ../surf/?h.orig --o ../surf/?h.white.preaparc --white --seg aseg.presurf.mgz --nsmooth 5
    mris_place_surface <the same volumes> --i ../surf/?h.white.preaparc --o ../surf/?h.white --white --nsmooth 0 --rip-label ../label/?h.cortex.label --rip-bg --rip-surf ../surf/?h.white.preaparc --aparc ../label/?h.aparc.annot
    mris_place_surface <the same volumes> --i ../surf/?h.white --o ../surf/?h.pial.T1 --pial --nsmooth 0 --rip-label ../label/?h.cortex+hipamyg.label --pin-medial-wall ../label/?h.cortex.label --aparc ../label/?h.aparc.annot --repulse-surf ../surf/?h.white --white-surf ../surf/?h.white

The other five make maps (`--curv-map`, `--area-map`, `--thickness`): 1 to 3 s each, the thickness 15 to 32 s.

| Placement | s at one thread: mean (least to most) of twelve | iterations | the target missed by (root mean square, intensity), first and last scale, start to end |
|---|---|---|---|
| `white.preaparc` | 233 (104 to 535) | 24 to 36 | 10.1 to 1.7; 1.8 to 1.1 |
| `white` | 197 (117 to 559) | 20 to 33 | 7.0 to 1.5; 1.8 to 1.0 |
| `pial.T1` | 225 (111 to 433) | 28 to 48 | 29.9 to 3.8; 3.8 to 3.4 |

**(observed**; recon-all's logs, other jobs beside). Together **22 minutes a head**: after the registration of the volume the longest family of the classic stream. The replica takes about a quarter (`docs/validation/`: its record is track D's).

## 2. The reading path

For recon-all's three placements: the options spec's §3 (the volume prepared: white matter clipped at 110, bright voxels outside it), §4 (the vertices that must not move), §5 (the targets), §9 (the positioning), §9.5 (the end); `specs/mris_autodet_gwstats.md` (the statistics' file). In `specs/freesurfer-surfio.md` the metric properties (§171), two rings (§88), the second fundamental form's plane fit (§103), the
averages, the table of faces (§136, §173), the removal of intersections (§154); in `specs/freesurfer-volume.md` the sampling and the smoothed derivative along a direction. For the maps: the options spec's §2. Everything else (§10: a second contrast, points to pass through, hinges, `--fit`) serves options recon-all gives only with a T2 or FLAIR volume or never. **The program is complete with
all of them** (CLAUDE.md, "Full completeness for every tool"): until then the others end with a clear error and status 1.

## 3. What must hold, and what may be free

### 3.1 The way in five steps

1. **The volume** is made simple: nothing brighter than 110, no fat or vessels where the surface could catch on them.
2. **The still vertices**: those of the midline, beside the basal ganglia, outside the cortex keep their places.
3. **The targets**, vertex by vertex: along the normal, where the image falls steepest between two intensities the statistics give; the intensity found there, averaged over the neighbours, is what the vertex shall stand at.
4. **The movement**: each vertex is pulled along its normal towards its target's intensity, and by springs and a curvature term towards a smooth, even mesh; at most 0.3 mm a step; no face may cut another. Steps are taken at half of the pull until they stop helping, then at a quarter, an eighth.
5. Steps 2 to 4 four times, with a finer and finer smoothing of the image and of the pull. The pial surface starts from the white one and is pushed away from it.

### 3.2 MUST

| What | Why |
|---|---|
| **The mesh**: every vertex and face in the input's order | labels, maps and the thickness go by vertex number |
| **The volume** the surface is placed in (`--outvol`), byte for byte | each voxel by itself or a flood from few: no reason for another |
| **The vertices that must not move**, on the input surface (options spec §4), bit for bit; they stand where they stood | they are anatomy's rule (the midline), not the solver's |
| **The rule of the targets** (§5 of the options spec), for a given surface: the same intensities and distances | each vertex by itself: exact costs nothing; it is what "white" and "pial" mean here |
| **The terms, their weights, the scales** (§9.2) | they say what surface is wanted: where the image is blank, they alone |
| **No two faces that cut each other**, the pinned vertices at the white surface's places, the pial surface nowhere inside the white | the thickness and the volumes |
| The kinds of lines, the files, their tags | recon-all's log is read by people and by tools |

### 3.3 What may be FREE: to be decided

Three ways, from the exact one to the freest; the spread of §4 and the speed of each decide:

1. **Bit for bit.** Every part of an iteration but one is each vertex by itself, from the positions at its start: any number of threads and any vector width give the same bits. The one: the vertices are moved one after the other, each looking whether its faces, moved, would cut others *where these are now*. Its order is fixed by a grid of 4 x 4 x 4 boxes whose insides cannot see each other (options spec §9.3), so
   they can be done side by side; the vertices near the boxes' borders (a minority) come after, one by one. **So the exact way has threads too**, and its cost is the collision tests' and the sampling's, not the order's.
2. **The same steps, another order of moves**: any order of independent groups (a colouring of the neighbourhoods), exact tests of two triangles; everything else exact. The result differs where faces nearly touch.
3. **Another solver**: the same terms taken to where they balance (implicit springs, steps of each vertex's own length), instead of 30 to 50 cut steps. FreeSurfer's surfaces are not at that balance: it stops when three halvings bring nothing, and two of its terms (the curvature, the spring along the normal) do not count in the energy it watches. **A better balance is another surface**: a systematic difference
   everywhere, by a few hundredths of a millimetre at least, not spread. It would need to be shown better, not equal: a decision of the user's kind.

**The spec writer's proposal**: way 1, with way 2 allowed as a second way with limits from §4 if way 1 proves slow; way 3 later, as an option with its own evidence.

## 4. FreeSurfer's own spread

**The tool**: `validation/investigations/freesurfer-mris-place-surface-compare/placement.py` (open; its README has every command): recon-all's three placements one after the other, each on what the one before it left, and the thickness, from the recorded `?h.orig`, volumes, statistics and labels. The runs were made with larmorx's replica under `reproduce`, which gives FreeSurfer's recorded surfaces bit for bit
(`r`: four hemispheres here; the whole recorded stream in the replica's own record), and on one of the changed inputs FreeSurfer's own program gave the same four files.

- **Threads: no effect** (recon-all's recorded runs at one and at four threads: all three surfaces the same on all twelve hemispheres, **observed**).
- **What a small change does** (the vertices of the cortex label; each run against the recorded one, vertex by vertex):

| what changed | surface | runs | moved, mm: mean (least to largest run) | 95 % within | 99.9 % within | the largest | across the surface: mean, 95 % |
|---|---|---|---|---|---|---|---|
| a last bit of `orig` | white.preaparc | 36 | 0.0028 (0.0001 to 0.0125) | 0.0120 | 0.175 | 1.77 | 0.0022, 0.0092 |
| a last bit of `orig` | white | 36 | 0.0246 (0.0020 to 0.0676) | 0.0864 | 0.632 | 4.33 | 0.0172, 0.0666 |
| a last bit of `orig` | pial.T1 | 36 | 0.1404 (0.0647 to 0.2592) | 0.4400 | 1.679 | 6.40 | 0.0609, 0.2269 |
| a last bit of `orig` | thickness | 36 | 0.0632 (0.0331 to 0.1048) | 0.2307 | 0.955 | 3.27 | a head's mean by 0.00216, at most 0.01089 |
| a quarter of the volume's voxels by 1 | white.preaparc | 24 | 0.0582 (0.0409 to 0.0850) | 0.1629 | 0.940 | 4.60 | 0.0387, 0.1252 |
| a quarter of the volume's voxels by 1 | white | 24 | 0.0684 (0.0495 to 0.1069) | 0.1967 | 1.199 | 5.20 | 0.0419, 0.1362 |
| a quarter of the volume's voxels by 1 | pial.T1 | 24 | 0.1810 (0.1152 to 0.2915) | 0.5283 | 2.009 | 7.61 | 0.0723, 0.2583 |
| a quarter of the volume's voxels by 1 | thickness | 24 | 0.0847 (0.0546 to 0.1182) | 0.2832 | 1.083 | 3.32 | a head's mean by 0.00326, at most 0.01031 |

(One last bit in 1 % of the vertices of `orig`: three draws on each of the twelve hemispheres; a quarter of the volume's voxels by 1: two.)

**What it says.**

- **The program blows up a last digit**: 0.003 mm after the first placement, 0.025 after the second, **0.140 after the third**, and a vertex's thickness by 0.063 mm on average, though nobody would call the input another one. A unit in a quarter of the image's voxels, a change anybody would call real, does only 1.3 times as much to the pial surface. So most of it is the program's own: its moves one after the other, its refusals, its steps kept or not by the whole error.
- **Less than half of it is across the surface** (0.061 of 0.140 mm): the rest slides along it, where the image does not hold a vertex.
- A hemisphere's mean thickness stays within 0.002 mm on average, 0.011 at most.
- `docs/findings/fs-mris-place-surface-last-bit.md` tells it for users of FreeSurfer.

## 5. The judging rule: a first design

Not to be used before §7's steps. If way 1 is decided: **equality**, on the 36 recorded placements and the maps, as for `mris_inflate`; nothing else is needed. A second way (way 2) would be judged from the twelve hemispheres, by the surfaces' distance vertex by vertex (mean and 95th percentile, along the normal and in all), the thickness (mean absolute difference, a head's mean), the folds and crossings, each held
against the spread of a last bit (§4), by the way of `specs/freesurfer-mris-register.md` §6.3. PLAN.md §11.3's first threshold for the thickness (0.05 mm on average) lies *below* that spread: a program that follows the text in its own arithmetic cannot meet it, FreeSurfer itself does not. **Where a last digit counts for so much, a wrong term hides easily: equality is the only sharp test here**, and way 1 can give it.

## 6. The speed plan

**The goal: a placement in under 10 s at one thread and 2 s at eight, a head's six in 20 s** (FreeSurfer: 1,300 s). First estimates, from the options spec and the lines of the runs: 30 to 50 tried steps a placement, 120,000 to 170,000 vertices.

- **The targets** (four times a placement): some 40 to 100 samples a vertex along its normal, each a derivative smoothed over a few millimetres: the smoothed samples of neighbouring places on one line are the same samples: sample each normal once at the finest step, then weigh. Independent vertices: threads, vectors.
- **A step**: normals, one sample and the brightness' sign, the averaged pull (4, 2, 1, 0 rounds, or 16 to 2), the springs, the plane fit of the curvature, the repulsion from a grid of cells. All each vertex by itself, on flat arrays with the vertices numbered so that neighbours lie together.
- **The moves**: a move is at most 0.3 mm, the edges about 0.8 mm: which faces could meet is known from the start of the step (a grid of boxes grown by the largest move); most vertices have none but their own neighbours and need no test at all.
- **The errors** come out of the same loops.

## 7. What is left to do

1. **The orchestrator's word** on §3.3.
2. **A model of the text** (options spec §3 to §5 and §9) that gives the recorded surfaces: the program's volume by `--outvol`, the still vertices by `--ripflag-out`, the targets by `--target` and `--local-max`, then the first line's `sse` and `rms`, the first step, the whole: each a check of its own against the official program.
3. The rule's final form, before any candidate exists.
4. The maps (`--curv-map`, `--area-map`, `--thickness`): equality; open groups exist (surfio §172, §173).
