# `mris_place_surface` (FreeSurfer 8.2.0): program-level behaviour spec

**A program-level spec** (after `specs/freesurfer-mris-sphere.md`, whose way it follows): it says what recon-all's placements must achieve, what of FreeSurfer's way must be kept, how far FreeSurfer's own runs lie apart, how a candidate is judged, and, operation by operation, the arithmetic that gives FreeSurfer's surfaces bit for bit (§8). Written by the spec writer (FreeSurfer's
foundations, track E, relays 48 to 50, 2026-12-23 and 24) from FreeSurfer 8.2.0's source, black-box runs of the official program and the replica author's `specs/mris_place_surface.md` (**"the options spec"** below, with its section); behaviour, maths, conventions, messages and the validation plan, never code or routines
(`docs/porting-guide.md` §1). What black-box runs confirmed is marked **(observed)**.

**The two specs.** The options spec holds every option, message, file and defect, and describes the positioning term by term: it stays the reference. This file says which of it a clean room must keep and which it may do its own way.

| Part | State |
|---|---|
| §1 Where it runs, §2 The reading path | READY |
| §3 What must hold and what may be free | DECIDED: way 1, bit for bit (§3.3) |
| §4 FreeSurfer's own spread | READY: five runs on each of the twelve hemispheres |
| §5 The judging rule | **FINAL: equality** (the orchestrator, 2026-12-24, before any candidate existed) |
| §6 The speed plan | first estimates |
| §7 What is left to do | `--mm-refine` and the smaller options |
| §8 The exact arithmetic of recon-all's three placements | READY: **a model of the text gives FreeSurfer's surfaces bit for bit** (§8.8) |
| §9 A T2 or FLAIR volume (`--mmvol`: `-T2pial`, `-FLAIRpial`) | READY: the model bit for bit (§14) |
| §10 The edges' forces, §11 the point set, §12 `--fit` | READY: the model bit for bit (§14) |
| §13 recon-all's other calls: version 8's stream, longitudinal, lesions, `--stopmask`, high myelin, `--first-peak-d1` | READY: the model bit for bit (§14) |

**Whoever implements it must not open** FreeSurfer's source, the replica crates (`crates-freesurfer/`), the findings `docs/findings/freesurfer-*.md`, `docs/freesurfer/`, the closed probes and models (`validation/probes/fs-*`, `validation/investigations/freesurfer-mris-place-surface-spec-check/`), nor `docs/parts/`. Allowed: this file, the other specs, the papers, FreeSurfer's documentation and black-box runs of the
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

For recon-all's three placements: **§8 below, which says how each of the following is computed**, and beside it the options spec's §3 (the volume prepared: white matter clipped at 110, bright voxels outside it), §4 (the vertices that must not move), §5 (the targets), §9 (the positioning), §9.5 (the end); `specs/mris_autodet_gwstats.md` (the statistics' file). In `specs/freesurfer-surfio.md` the metric properties (§171), two rings (§88), the second fundamental form's plane fit (§103), the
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

### 3.3 What may be FREE: DECIDED (the orchestrator, 2026-12-24): way 1

**Way 1, bit for bit.** Way 2 stays described and is allowed only by the orchestrator's word, after way 1's speed is measured. Way 3 is not built: it would give other surfaces, and that is the user's to want. The three, from the exact one to the freest:

1. **Bit for bit.** Every part of an iteration but one is each vertex by itself, from the positions at its start: any number of threads and any vector width give the same bits. The one: the vertices are moved one after the other, each looking whether its faces, moved, would cut others *where these are now*. Its order is fixed by a grid of 4 x 4 x 4 boxes whose insides cannot see each other (options spec §9.3), so
   they can be done side by side; the vertices near the boxes' borders (a minority) come after, one by one. **So the exact way has threads too**, and its cost is the collision tests' and the sampling's, not the order's.
2. **The same steps, another order of moves**: any order of independent groups (a colouring of the neighbourhoods), exact tests of two triangles; everything else exact. The result differs where faces nearly touch.
3. **Another solver**: the same terms taken to where they balance (implicit springs, steps of each vertex's own length), instead of 30 to 50 cut steps. FreeSurfer's surfaces are not at that balance: it stops when three halvings bring nothing, and two of its terms (the curvature, the spring along the normal) do not count in the energy it watches. **A better balance is another surface**: a systematic difference
   everywhere, by a few hundredths of a millimetre at least, not spread. It would need to be shown better, not equal: a decision of the user's kind.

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

## 5. The judging rule: FINAL (the orchestrator, 2026-12-24, before any candidate existed)

**Equality, and no other way**, on every one of:

1. the 36 recorded placements (six heads, both hemispheres, `white.preaparc`, `white`, `pial.T1`, each from the recorded surface before it): every coordinate, every face, the file's tags, the lines of standard output (time, memory and thread numbers hidden);
2. recon-all's maps on the recorded surfaces (`--curv-map`, `--area-map`, `--thickness`): every value.

**The tool**: `validation/investigations/freesurfer-mris-place-surface-compare/placement.py recorded --candidate '<command line>'` (open; 96 calls in all, `--heads`, `--hemis`, `--calls` for a part).

In `reproduce`; in the default mode a difference only where a corrected defect says so (on the recorded placements none is met: FS-1861 needs two vertices within 0.01 mm at a box's border).

**Why no looser way**: a last bit of the input moves the pial surface by 0.14 mm on average (§4), so a wrong term hides easily behind limits taken from that spread; equality is the only sharp test here, and §8 shows that it can be met. PLAN.md §11.3's first threshold for the thickness (0.05 mm on average) lies *below* the spread: FreeSurfer itself does not meet it.

## 6. The speed plan

**The goal: a placement in under 10 s at one thread and 2 s at eight, a head's six in 20 s** (FreeSurfer: 1,300 s). First estimates, from the options spec and the lines of the runs: 30 to 50 tried steps a placement, 120,000 to 170,000 vertices.

- **The targets** (four times a placement): some 40 to 100 samples a vertex along its normal, each a derivative smoothed over a few millimetres: the smoothed samples of neighbouring places on one line are the same samples: sample each normal once at the finest step, then weigh. Independent vertices: threads, vectors.
- **A step**: normals, one sample and the brightness' sign, the averaged pull (4, 2, 1, 0 rounds, or 16 to 2), the springs, the plane fit of the curvature, the repulsion from a grid of cells. All each vertex by itself, on flat arrays with the vertices numbered so that neighbours lie together.
- **The moves**: a move is at most 0.3 mm, the edges about 0.8 mm: which faces could meet is known from the start of the step (a grid of boxes grown by the largest move); most vertices have none but their own neighbours and need no test at all.
- **The errors** come out of the same loops.

## 7. What is left to do

The options recon-all does not give in its three plain calls: **a T2 or FLAIR volume (§9), the edges' forces (§10), the point set (§11), `--fit` (§12) and what recon-all adds to its calls when asked, version 8's stream among it (§13), have their exact text and its check (§14).** Left with the options spec's text alone, not checked by a model: `--mm-refine` (its §10.6), and of its §3 to §5 the overlay, `--rip-projection`, `--smooth-after-rip`, `--fill-lat-vents`, `--neg-sign`, `--cbv-zero`, `--cover-seg`, `--shrink`, the statistics detected without `--adgws-in`. **The program is complete only with all of them**; a clean room that
has some alone answers the others with a clear error and status 1, and is not called finished.

## 8. The exact arithmetic of recon-all's three placements (MUST)

`⊕ ⊖ ⊗ ⊘` are single-precision operations, each rounded; `+ - × /` double ones. A vertex `v` has the position `p_v`, the unit normal `n_v`, one ring `N1(v)` and two rings `N2(v)` of neighbours in the list's order (surfio §87, §88), its faces in the order of their numbers. *Still* vertices never move; they keep the normal they had when they became still. "Rounded" is `nint`
(half away from zero). `V(q)` is the trilinear sample at the voxel point `q` (volume spec §15's rules, 0 beyond half a voxel outside), in double. **`q = Q(x, y, z)`**, the voxel of a point: the point's three numbers rounded to single precision, through the matrix of surfio §118 (the volume's scanner-to-voxel matrix times the surface's own surface-to-scanner matrix, `specs/freesurfer-io.md`'s label section, all in float), the
product in float: `((M_i1 ⊗ x ⊕ M_i2 ⊗ y) ⊕ M_i3 ⊗ z) ⊕ M_i4`.

**"The metric properties"** below are surfio §40's normals (still vertices left out), §41's face areas and their total `A` (the reproducible sum), for a surface of kind 0.

### 8.1 Before the first scale

1. The surface read; two rings; the metric properties; with `--nsmooth 5` five averages (surfio §18, no vertex still yet); the metric properties; the crossing faces removed (surfio §154.6 without holes); **the metric properties anew** (the quality lines need them: without this the midline's rule marks 7 other vertices of 95,160).
2. The surface's own positions are its *white* and its *other* positions, unless `--white-surf` and `--repulse-surf` name others. Every target value is -1, every smoothing value 0, no vertex refused.
3. The volumes: the options spec's §3 with `specs/freesurfer-volume.md`'s `MRIclipBrightWM` and `MRIfindBrightNonWM`. White: one volume for everything, 0 where the labels are 130 or 100. Pial: 100 becomes `MID_GRAY` of the statistics rounded to a byte; then two volumes, with 255 (**`VT`, the targets'**) and with 0 (**`VM`, the movement's**) at 130.

### 8.2 The still vertices

**`--rip-label`**: every vertex that is not in the label (`reproduce`: the vertices of faces that still cross after a removal that could not end count as the label's, until the first scale's positioning is done: FS-2253). **`--rip-bg`** (on `--rip-surf`'s surface as read, whose normals are its own): each vertex of the three regions for which, at one of `d` = -2, -1.5, ... 2, the label at `Q(p + d n)` (in double) is a putamen (12, 51), caudate (11, 50), claustrum (138, 139) or accumbens (26, 58). **247** the same way, on the unripped vertices.

**The label at a point**, here and in the midline's search: 0 when one of its three voxel numbers, rounded half to even, lies outside the volume (below 0 or above `n - 1`); else the segmentation's voxel, each number rounded half away from zero and clamped. (So a surface that leaves the volume meets no label there.)

**The midline** (the first placement: once before the first scale and again at each; the others give `--rip-label` and leave it out). For each vertex not still, with `L(d)` the label at `Q(p + d n)`:

1. `d` = 0, 0.5, ... 2: for `d > 0` it ends at this hemisphere's cortex. A label of the options spec's list 1 *takes* the vertex; the search goes on.
2. `d` = 0, 0.5, ... 2 inwards (`L(-d)`): for `d < 1` a lesion or hypointensity (25, 57, 77 to 79, 87 to 89) marks it. A putamen, accumbens or claustrum whose border faces the first voxel axis takes it (an accumbens: marks it, its distance 0) and ends this search.
3. `d` as before inwards: for `d < 1.1` it ends at this hemisphere's white matter or cortex. A label of list 3 (list 1 without the lesions and hypointensities), or for `d < 1.1` the putamen, takes it, but a lateral ventricle with `d > 1` ends the search.
4. The 21 points `Q(p_x, p_y, p_z + d)`, `d` = 0 to 10 by 0.5: more than half putamen, one of them with `d < 1.5`, and the border of the label at the vertex's own voxel facing the second axis: taken.

*Taken*: marked, its distance 0 and **its target value the volume `VT` at the vertex** (`V(Q(p))`). A vertex unmarked again below keeps that value: if §8.3 then finds nothing for it, it counts as "an earlier target".

*A border's axis*: over the voxels within 3 on every axis of the point's voxel **cut to whole numbers** (not rounded, though the label itself was read at the rounded voxel), clamped to the volume, that hold the label: for each of the six neighbours that does not, one for its axis. The axis whose count is larger than both others; none when two are alike.

Then the marks (still vertices count as marked and stay so) grow three times to the largest and shrink three times to the smallest over the vertex and `N1`. The marked vertices not still, in groups joined by links, each from its smallest vertex: a group whose vertices' areas (a third of their faces' areas, in float; the sum in double) are below 1 mm² **stays marked and is not looked at**; one of fewer than 5
vertices is unmarked. The marked vertices become still. (Their distance is 0, those the growing alone marked too: the positioning of the scale before set every vertex's to 0, §8.4; §8.9's counts see it. Their target value is what it was.)

### 8.3 The targets

`σ` is the scale's smoothing (2, 1, 0.5, ...), `h = xsize ⊘ 2`, `VT0` is `VT` with 0 for 255. `S(q, σ)` = `MRIsampleVolumeDerivativeScale` (volume spec §28) of `VT0` at `q` along `u`: the unit direction (float) from `Q(p)` to `Q(p ⊕ n)` (the difference in double, rounded; shorter than 2^-23: the vertex is passed over, everything as it was). For each vertex not still:

1. `g = |(o · n)|`, `o` = `p` less its *other* position, each difference in float, the products in double.
2. **The bracket**, for `s = σ, 2σ, 4σ, 8σ` until found: inwards `t = 0, -h, -2h, ...` (float, `t ⊖ h`) while `t > -10`: it ends where `|t| + g > 10`, where `S(Q(x(t)), s) >= 0`, or where `VT(Q(x(t))) > border_hi`; `a = t ⊕ h ⊘ 2`. Outwards `t = 0, h, ...` while `t < 10`: it ends likewise, or where `VT < border_low`; `b = t ⊖ h ⊘ 2`. **Here `x(t) = p ⊕ n ⊗ t` in float.** Found when `a <= 0` or `b >= 0`. Not found:
   `s = σ` (and the search below has no point). The vertex keeps `s` (float) for §8.5.
3. **The search**: `t = a` (float), then `t = (float)(t + 0.1)` while `t <= b`. **The points `t` and `t ⊕ 1` are `p ⊕ n ⊗ t` in float; the points `t ± 0.1` are `p + n (t ± 0.1)` in double.** At each: `v' = VT(t - 0.1)`; nothing more unless `border_low <= v' < inside_hi`; `v = VT(t)` (the smallest so far kept with its `t`); `D+ = S(t + 0.1)`, `D- = S(t - 0.1)`, `D = S(t)`, all at `σ`; **when the point `t` lies in the volume (`0 <= q <= size - 1` on every axis, between the centres of the first and last voxels: the samples go half a voxel further) and the
   segmentation's rounded voxel there is of the other hemisphere** (white matter, cortex, lateral and inferior lateral ventricle, cerebellum's two, thalamus, caudate, putamen, pallidum, hippocampus, amygdala, accumbens, ventral DC, vessel, choroid plexus) the search ends; pial: when `VT(t + 0.1) < border_low`, `D+` counts as 0.
   - *A peak*: `|D| > |D-|`, `|D| > |D+|`, `border_low <= v <= border_hi`. With `w = VT(t ⊕ 1)`: taken when `outside_low <= w <= min(border_hi, outside_hi)` and no peak was taken yet or `|D|` exceeds **the last taken value's** (which may be the largest slope below; 0 before any).
   - *Otherwise*, while no peak is taken: `|D|` above the last taken (0 before any: a slope of exactly 0 is never taken), `v` in the same range, and `outside_low <= w <= border_hi`, `w < outside_hi`: taken as the largest slope.
4. Pial, no peak, a slope at `t0 > 0`: when `VT` at `t0`, `t0 + 0.1`, ... below `t0 + 2` (`t` in float) is everywhere between `outside_hi` and `border_hi`, it is given up.
5. Taken (and its value above 0): the value (at least `border_low`), the distance. Not: the smallest `v` met, when below 1000 (at least `border_low`), and its `t`. None met: distance 0; a value of 0 or more from before stays the target, -1 leaves the vertex without one.
6. Five averages over the vertices with a target: `(v ⊕ Σ v_j) ⊘ c` over `N1`, in list order.

The lines this step prints: §8.9.

### 8.4 The positioning's frame

At each scale: the metric properties; `A0` their total. The errors (§8.7) give line 000. Then steps as the options spec's §9.1. In each: **the table of the faces** (surfio §136, 1 mm) and, white, the table of the vertices, made from the positions; the gradient; the step with `dt`; the metric properties; the errors. A step taken back: the positions restored, the metric properties; the next try starts from the same table of faces, **as
the step taken back left it** (FS-1862), and from the steps the vertices made (§8.6) in place of the gradient. `last` errors are those of the last step that stood. `dt` is 0.5 again at every scale.

The lines print `sse` and `rms` in float (`sse=%2.1f`), the line of a halving in double.

### 8.5 The gradient `d` (float, from 0), in this order

1. **Intensity** (target `T >= 0`): `I = VM(Q(p))`; `q` the vertex's smoothing from §8.3 (the scale's when 0); `k = min(q / 2, half the smallest voxel size)`; for `t = k, 2k, ...` (added) `<= 2q`: weights `w = exp(-t t / (2 q q))`, the samples `VM(Q(p + t n))` and `VM(Q(p - t n))` (double); the two weighted means; `s` = the sign of half their difference (-1 when it is below 2^-23 in size); `c = 0.2f × clamp(T - I, -5, 5) × s`; `d ⊕ (float)(n × c)`.
2. **The other surface** (pial; not a refused vertex): the table of the *other* positions of the vertices not still, 1 mm; over the vertex's bucket in order, `j`'s normal `m_j` on the other surface (surfio §97), `h = (δx ⊗ m_x ⊕ δy ⊗ m_y) ⊕ δz ⊗ m_z`, `δ = p ⊖ other_j`; `h > 1`: left out; `c = 5 (1 - h)^4` (double), each component `(float)(s + c n)`; the sum added.
3. **The averages** (surfio §104.3).
   **`--spring w`** (0 in every call of recon-all's) stands here, before §10's edges and the repulsion: `s` = the sum of `p_j ⊖ p` over `N1`'s vertices not still (float, in order), `k = sqrtf(A0 ⊘ A)`, `A` the area now and `A0` the one §8.4 starts from; each component `(float)(d + (float)(w × ((k ⊗ s) ⊘ count)))`. (`k` is 1 at a scale's first step only.)
4. **Repulsion** (white): over the vertex's bucket in order, neither itself nor in `N2`, nor still: `δ = p ⊖ p_j`, `l = |δ|` (float), `r = (float)(l + 0.25)`, `c = 4 / r^7` (the seven factors multiplied in float), `δ ⊘ l` (`l` below 2^-23: divided by 1), each component `(float)(s + c δ)`; the sum times `5 / count`.
5. **Normal spring**: `m` the mean of `p_j ⊖ p` over `N1`'s vertices not still (float sums, `⊘ count`), `c = m · n` (float); `(float)((0.3f × c) × n)`.
6. **Curvature**: the tangent planes of surfio §94; for every `j` in `N2` (still ones too) `δ = p_j ⊖ p`, `h = δ · n`, `x = e1 · δ`, `y = e2 · δ` (float), the row `(x ⊗ x, y ⊗ y, x, y, 1)`; `X⁺ = (XᵀX)⁻¹Xᵀ` (`specs/freesurfer-maths.md` §17, float products, §8.8's inverse); `e` the fifth of `X⁺ h`; `d ⊕ e ⊗ n`.
7. **Tangential spring**: `(float)(0.3f × (m ⊖ c ⊗ n))`.

**The springs' weights are never above 1**: `--spring` and `--nspring`, and for a pial surface `--tspring`, given above 1 are 1 here and in §8.7; `Positioning Surface:` and the settings' line show them so, `opt weights` as given. Kept in both modes (rule C).

### 8.6 The step

1. `o = dt ⊗ d` (`dt` in float), its length `|o|` (float, then double); above 0.3f times `0.3f / |o|` (double). For **every** vertex, still ones too, the box between `p` and `p ⊕ o`; the box of all of them, cut into 4 equal lengths `len` per axis (float), with the verge `(float)(len × 0.02) ⊕ m`; **`m` = `(float)max(0.01, 0.01 × ((s_x ⊕ s_y) ⊕ s_z) / 3)`, `s` the voxel sizes of the volume geometry the surface's own file names** (1 mm each when it names none), not the intensity volume's.
   **A still vertex's box**: it does not move, but nothing clears its `d`: 0 when it has been still from the start; when it became still between two scales (the midline's search looks again at each), the step it made last (`d` of 3 below), and its `o` is `dt ⊗` that from then on, at every step. So its box is not a point and decides which faces lie in one cell (without it, a third of the first placements of small made surfaces differ).
2. A point's cell per axis: `min(3, (int)((x ⊖ verge ⊖ lo) ⊘ len))` and the same with `⊕ verge`; different on an axis: no cell. A face's cell: that of the low corner of its three vertices' boxes and of the high one when they are the same; a vertex's: its faces' when all have the same one. The vertices not still, by cell (x slowest, then y, then z), within it by number; then those without a cell, by number.
3. For each vertex in turn: its faces are taken out of the table (as they lie now); for each neighbour in `N1`, still ones too, `δ = p_j ⊖ p` (float, where they are now), when `|δ| <= m`: `δ ⊘ |δ|`, `c = δ · o`, and when `c > 0`, `o ⊖ c ⊗ δ` (when that would take a vertex of a cell to another cell or none, `p ⊕ o` looked up as in 2: it is *turned away*, see 4; not met in the 36 placements). Then, face by face with the vertex at `p ⊕ o`: does it cut a face listed in the
   table's buckets it passes (surfio §136.4, §136.6, faces that share a corner left out)? One does: `o = 0`, refused; none: no longer refused. `p ⊕ o`; `d = o`; its faces are put back into the table where they lie now.

4. **A vertex turned away** (FS-1861) does not move in its turn: its `o` stays as the neighbours before that one left it, its `d` is still the gradient, refused or not as before; its faces go back where they lay. *By default* it takes its turn again, once, at the front of the vertices without a cell (the last one turned away first), from 3 on, with that `o`, and may then go anywhere. *`reproduce`*: it has no other turn;
   the vertices without a cell are lost to this step (none of them moves, their `d` stays the gradient), and in their place, after all the cells, those that come after the turned-away vertex in **its own cell's** order take a second turn, from 3 on, each with the `o` its first turn left (0 for a refused one). Of several turned away the last, in the order of the cells, decides; when it is the last vertex of its cell nothing moves after the cells. (FreeSurfer's result on one thread; on
   several which one is last is chance.)

### 8.7 The errors

`rms`: the square root of the mean of `(VM(Q(p)) - T)^2` (double, vertex order, not still, `T >= 0`). `sse = (R + 0.3f × S) + 0.2f × I` (with `--spring w`: `((R + w × S1) + 0.3f × S) + 0.2f × I`):
- `R` (white) = `5 Σ_v Σ_j 1 / r^6`: a table of the vertices with buckets as wide as **the mean of the distances over `N2`** (float distances, a double mean, stored in float); `r = (float)(l + 0.25)`, `r ⊗ r ⊗ r`, squared in float; the inner sum per vertex, then the outer, in double;
- `S = Σ_v (A0 ⊘ A) × Σ_{j in N1} l²`, `l²` the squared length (float) of `δ ⊖ (δ · n) ⊗ n`, still neighbours too;
- `S1 = Σ_v (A0 ⊘ A) × Σ_{j in N1} l_j ⊗ l_j`, `l_j` the distance to the neighbour, rounded to float before it is squared, still neighbours too;
- `I = Σ_v (T - VM(Q(p)))²`.

A vertex that lies beyond 1,000 of `R`'s buckets from the origin on an axis (a small mean distance) is found nowhere there (surfio §136.8, FS-910): `reproduce` so; by default every pair counts.

### 8.8 After the last scale, and the check of this text

Pial: the vertices outside `--pin-medial-wall`'s label take the white positions. The crossing faces removed (surfio §154.6: **still vertices do not move and are left out of the means**).

**The model** (`validation/investigations/freesurfer-mris-place-surface-spec-check/`, closed: by this text's own writer; plain loops, one thread, one and a half to ten minutes a placement; relay 49, 2026-12-24): **all 36 recorded placements, 4,588,260 vertices: 0 differ in any coordinate; the 4,158 lines with numbers (the volumes' counts, the crossings, the midline, the targets, every step): 0 differ.** The still vertices of one placement beside `--ripflag-out`: the same. Not met in the 36: two vertices within 0.01 mm at the border of a cell (FS-1861), a vertex
with fewer than five neighbours in `N2`, a fit without an inverse.

### 8.9 The lines of a placement

A run of the official program on a recorded head shows them all (standard output; they are the same at every thread count but for the ones named last). What the numbers are:

- **`Area`, `Corner`, `Edge`, `Hinge`** (after the first removal of crossings): surfio's `MRISprettyPrintSurfQualityStats`, on the surface with no vertex still. When removing crossing faces has brought neighbours to the very same point (a surface of 8 faces of 24 mm drawn together by five averages: all six vertices), they do not agree with each other (`reproduce`): the face normals and the edges' directions are measured there (no direction: every corner 90 degrees; no normal: every
  hinge `-nan`), then the areas' metric properties push the vertices without a normal apart, up to 0.001 mm per axis at a time (surfio §40), and `Area` and `Edge` measure that surface, which is also the one that goes on **(observed)**; no size decides. By default all four are of the surface that goes on (FS-537, FS-538).
  **Each of the four makes the metric properties anew, one after the other**, each on the places the one before left: a surface with vertices pushed apart by the first has other normals after the second (§40's rounds give the neighbours of such a vertex the normals they had before it moved; the next measure theirs). The normals that go on are the last's; a surface without coinciding neighbours is the same after one.
  The mean is `Σ / n` and the deviation `sqrt(Σ² / n - mean × mean)` with both sums in x87 extended precision; a hinge's cosine is `c` of §10, 4.
- **`vertex <k>: xyz = ... oxyz = ... wxzy = ... pxyz = ... `**: `k` half the count of vertices, rounded (120,395: 60,198); its position, the *other* one, the *white* one, and the pial one (0 without `--repulse-surf`; for a pial surface the input's, from before a late smoothing), `%g`.
- **`#FML0# MRISripMidline(): nripped=`** the still vertices before, **`#FML# ... nmarked=, nmarked2=, nripped=`** the marked ones; those that met a lesion or hypointensity (25, 57, 77 to 79 in step 1; 87 to 89 too in step 2), counted whether their mark stays or not, the still ones keeping theirs from scale to scale; the still ones after; `removing <n> vertices from ripped group in thread:<t>` in between, one for each group taken out.
- **`Starting MRISripSegs() d = (-2 2 0.5) segnos: 247 `**: the numbers' list grows by one 247 at every scale of the first placement (`247 247 ` at the first scale, and so on) and the vertices are looked at once for each.
- **`#SI# sigma=%g had to be increased for %d vertices, nripped=%d`**: those whose `s` is above `σ`; the still ones.
- **`mean border=%2.1f, %d (%d) missing vertices, mean dist %2.1f [%2.1f (%%%2.1f)->%2.1f (%%%2.1f))]`**: the mean of the targets (taken ones and smallest values, over their count `c`); the vertices of case 5 without any value `m`, and those of them without a target from before; the sum of the taken distances over `c - m`; the mean of the taken distances at or below 0, without their sign (0.0 when there are none), and their share of the taken ones in percent; the same of those above 0. The shares, here and in the next line, are single-precision numbers: `(100 ⊗ count) ⊘ all`.
- **`%%%2.0f local maxima, %%%2.0f large gradients and %%%2.0f min vals, %d gradients ignored`**: the peaks, the largest slopes, the smallest values, each in percent of **all** vertices; those given up in 4.
- **The first placement and `white`**: `Finding expansion regions`, `mean absolute distance = %2.2f +- %2.2f` (of `|t|` over the vertices not still with a target above 0; the sums in float), and on standard error `<n> vertices more than 2 sigmas from mean.`: those with `|t|` at least the mean and twice the deviation whose share among themselves and their `N1` with a target above 0 (still ones too, their distance 0, those that became still since the last scale included) is above a quarter. Only with a segmentation.
- **A step's line** with an error that is not a number (a surface with every vertex still) ends after `rms=-nan`, without a share. A try taken back at the third halving: the line prints that try's `sse` and `rms` and its share against the last step that stood, then `  maximum number of reductions reached, breaking from loop` and the scale ends with the positions of before the try; the next scale's numbers go on from it.
- **The positioning's block**: the options and weights as `%g` and `%2.3f`; `tol=1.0e-04, sigma=<σ>, host=<five letters of the variable `HOST`: `unkno` without it, blanks before a shorter one (`%5.5s`), never the system's own name>, nav=<n>, nbrs=2, ...`; a list of settings that never change.

Differ from run to run: the host's name, the minutes, `VMPeak`/`VmPeak`, the threads' numbers and shares (`vno start`, `stop`), the paths.

## 9. The exact arithmetic of a second contrast (`--mmvol`, recon-all's `-T2pial` and `-FLAIRpial`; MUST)

The options spec's §10.4 says what is looked for; here is every number. §8's notation and its frame hold, but for what is said here. `T` is the second volume, `T(q)` its trilinear sample at the voxel point `q` (volume spec §15, double), `Q` the point's voxel in the volume that is sampled (each volume and each map below has its own matrix, made as §8's).

### 9.1 The frame

1. The input surface is `pial.T1`; `--white-surf` names the *white* and `--repulse-surf` the *other* positions. The intensity volume is prepared as §8.1's 3 says; `I` below is that volume **with the border at `MID_GRAY` and the bright voxels as they were** (what `--outvol` writes). Two scales: averages 4 and 2.
2. Each scale makes the targets of 9.2 to 9.5 in place of §8.3 (their values count only with `--intensity`: 9.7), then positions the surface. The steps' numbers go on from scale to scale; `dt` is 0.5 again at each.
3. **The gradient** (§8.5): first the *location*, `δ = target ⊖ p` (float), `l = |δ|` in double; `l > 0.25`: `δ / l`, then times 0.25 (double); each component `(float)(d + 0.5 δ)`; no intensity term; then the other surface (weight 5) and the averages; the repulsion as §8.5's 4 with `0.025f` in place of 5 (the still vertices do not push); the normal spring with 1 in place of 0.3f; the curvature with
   `e = (float)(e × 0.5)`; the tangential spring with 0.3f.
4. **The errors** (§8.7): `r = sqrt(Σ |p ⊖ target|² / c)` over the `c` vertices not still (each difference in float, squares and sum in double, `(x² + y²) + z²`); `sse = (R + 0.3f × S) + 0.5 × Σ |p ⊖ target|²`, `R` with `0.025f`.
5. **The step**: never taken back. After it, `#@% <n, two places> loc cost weight=0.5, cost = <r, %14.12lf>` (`n` the step's number less 1). When `(r0 - r) / r0 < 0.0001` (double; also when the error rises): a halving is counted, `dt` halved, and `rms = <r>/<r0>, sse=<e>/<e0>, time step reduction <count> of 3 to <dt>  1 0 0` printed; then the step's line; after the third halving
   `  maximum number of reductions reached, breaking from loop` and the scale ends. `r0` and `e0` are the last step's.

### 9.2 The maps, once a scale

1. **The labels `L`**: the segmentation; for a T2 a copy with 0 at every voxel of 3 or 42 where `1.1 × I > T` (double). Line: `Changed <n> aseg cortex voxels to 0`.
2. **`C3`, `C42`**: the signed distances to the voxels of `L` that are 3, and 42 (`specs/freesurfer-filter.md` §6, limit 100), on the volume's grid.
3. **`Dw`**: the signed distances to the *white* positions. The surface's bounding volume at half the volume's voxel size `xsize / 2` and its filled interior (filter spec, "The bounding volume", "The interior"; **the box is that of these very positions**, every vertex in it, still ones too); `nint(30 / xsize)` voxels of margin on every side (volume spec, `MRIextractRegionAndPad`); the signed
   distances to its 1s, limit 100.
4. **`Dp`**: the same of the present positions averaged twice (surfio §18: still vertices stay and are left out of the means). **`n`, the normals of 9.4 and 9.5, are those of the averaged surface** (its metric properties; a still vertex keeps the normal it had). Then the positions are the present ones again.

Distances are in mm, negative inside; **a place outside a map's grid (volume spec §15) samples as 100**, whatever the voxel size: far outside of everything.

**The label of `L` at a place** (9.4 and 9.5; not as §8.2's): the three voxel numbers of `Q(x)`, each rounded half away from zero, `c`, `r`, `s`. A place past the volume's end has the label 0. **`reproduce`** (FS-2254): 0 when one of the three is below 0; else the voxel whose number, counted column by column, row by row, is `c + W (r + H s)`, `W` and `H` the volume's columns and rows, whether `c` and `r` lie
within them or not: past the last column stands the next row's first voxel, past the last row the next slice's first row. Past the last voxel of all FreeSurfer reads what memory holds: 0 there, noted.

### 9.3 A vertex's limits

The vertices not still, by number. `lo_in, hi_in, lo_out, hi_out` start each scale as the options' (T2: 110, 300, 130, 300; FLAIR: 50, 200, 10, 50) and **go on from vertex to vertex where a rule below finds nothing**, but for `lo_out`, the option's again at each vertex.

1. `k = nint(7 / the mean voxel size)`; the cube of `2k + 1` voxels around the rounded voxel of `p`. `h` = the histogram of `T` in it over the voxels of `L` that are 3, plus that of 42 (volume spec, `MRIhistogramLabelRegion`, no count of bins given; the sum bin by bin), smoothed with 4 (`specs/freesurfer-maths.md` §5.4). `(m, s)` = the robust Gaussian fit of **the smoothed** histogram with 0.2 (§5.7, which
   smooths it once more). `P` its highest bin, the first of equals; `h(P)` its count. *Down under `a`*: the first bin below `P`, going down, whose count is below `h(P) × a` (double); *up under `a`* the same above. A bin's value is what is taken.
2. **T2**: `hi_in`: up under 0.01; when it is below `m + 2s`, `m + 2s`; at most 300; no bin: stays. `lo_in`: down under 0.1 (no bin: 0, FS-1874); when above `m - s`, `m - s`; at least 110. `hi_out`: up under 0.5, at most 300; no bin: stays. `lo_out`: down under 0.5 (no bin: 0), **at most** 130.
3. **FLAIR**: `c` = 20 when a voxel of `L` within 3 on every axis of the vertex's voxel **cut to whole numbers** (the neighbours clamped to the volume) is 8 or 47, else 0. `lo_in`: down under 0.01, at least `50 + c`; no bin: `50 + c`. `lo_out`: down under 0.5, at least `10 + c`; no bin: `10 + c`. The two others stay the options'.
4. No cortex in the cube: there is no `P`; T2: `hi_in`, `hi_out` stay, `lo_in = max(min(0, m - s), 110)`, `lo_out = 0` (`m`, `s` as the fit leaves them for a histogram of zeros).

### 9.4 Inside: from the white surface to the vertex

`u = (p ⊖ q) / w`, `q` the white place, `w = |p ⊖ q|` (double from the float differences). `w` below 2^-23: the vertex is its own target (nothing counted, the limits set all the same). `step = min(0.1, xsize / 2)`.

`t = min(0.5, w / 2)`, then `t + step` while `t <= w` (double, added up). `x = q + t u` in double, rounded to single by `Q`. At each, in this order:

1. `i = T(Q(x))`; `i <= 0`: next place.
2. `a = Dw(Q(x))`; `a <= 0`: **the search ends, nothing found**; `a <= 1`: next place.
3. No place has reached `lo_in` yet, `i < lo_in` and `i > nint(0.75 lo_out)`: next place. The first place with `i >= lo_in`: reached, and `i'`, the intensity before, becomes `i`. (`i'` is 0 until then.)
4. The label is of the other hemisphere (§8.3's list): **found**.
5. T2, `a > xsize`: `i < i'` and `i < m - 2s`: found; `i > i'` and `i > m + 2s` and `T(Q(q + (t + 1) u)) < lo_in`: found.
6. `i' = i`; `i < lo_in` or `i > hi_in`: found.

Found: **the target is `x - u × step / 2`** (double, then float), counted `in`.

### 9.5 Outside: from the vertex outwards

Nothing found inside. `b' = Dp(Q(p))`; *out* no; *beyond* no; `t1 = 0`. For `t = 0, step, ...` while `t <= 3`, at `x = p + t n` (double, `n` float):

1. `a = Dw(Q(x))`. The rounded voxel of `x` outside `Dw`'s grid, or `a > 0`: *out*. Else, not *out* yet: `t1 = t`, next place.
2. `i = T(Q(x))`, `b = Dp(Q(x))`. `b - b' < -step`: the search ends here; when `lo_out < i < hi_out` it is **given up**.
3. `b > xsize / 2`: *beyond*. Else, *beyond* already and (`b < xsize / 2` or `b < b'`): given up. `b' = b`.
4. *Out* and `a <= 0`: when `t - t1 > 0.5` given up, else `t1 = t`.
5. `i < 0`: next place.
6. The label: of the other hemisphere: ends. Unknown (0, 255, 190, 191): ends when the other hemisphere's cortex is no farther than its own and 0.1 mm (`C3`, `C42` at `Q(x)`: `far <= own + 0.1`; past the volume's end both are 100, so with the label 0 the search ends there). 8 or 47: given up.
7. `i < lo_in` and `a > 1.2`, or `i > hi_in`: ends.

**Given up, or `t > 3`**: at `x = p + 0.5 n`: when the label is neither 8 or 47 nor of the other hemisphere, and `lo_out <= T(Q(x)) <= hi_out`, `t = 0.5 + step`; else there is no target.

**The target**: `p + (t - step) n` (double, then float), counted `out`: a search that ends at its first place gives a target 0.1 mm **inwards**. No target: `p` itself, when this vertex had a target (inside or outside) at this scale's or an earlier scale's search; else the place the input surface gave it (before a late smoothing, `--smooth-after-rip`).

A vertex whose target is `p` is not counted.

### 9.6 The lines (one run of the official program shows them all)

Before the scales: `Reading in multimodal volume <file>`, `Using multi modal weights `, then the weights' line. At each scale, in place of §8.9's for the targets:

- `Computing pial target locations using multimodal (<c>)` (`c`: T2 1, FLAIR 2), `starting MRIScomputePialTargetLocationsMultiModal()`, `max_outward_dist = 3, sample_dist = <step>, pix_size = <mean voxel size>, whalf = <k>`, the four limits `T2_min_inside = %g, T2_max_inside %g, T2_min_outside = %g, T2_max_outside %g` (a FLAIR's under the same names), `inside_peak_pct = <0.1, a FLAIR's 0.01>, 0.01, outside_peak_pct = 0.5, 0.5`,
  `wm_weight = 3, nlabels=0, contrast_type=<c>`;
- T2: `Changed <n> aseg cortex voxels to 0`; `Creating lowres distance volumes t=<minutes>`, `Creating white distance volumes t=<minutes>`, the three lines of `MRIextractRegionAndPad` with the bounding volume's extent (volume spec), `Creating pial distance volumes t=<minutes>`, the three lines again;
- `locating cortical regions not in interior range [%2.1f --> %2.1f], and not in exterior range [%2.1f --> %2.1f]` (the options' limits), `t = <minutes>`, `Starting loop over <vertices> vertices`, `   vno = <v>, t = <minutes>` at every 20,000th vertex (still ones too), `CPTL: t = <minutes>`;
- `<in + out> surface locations found to contain inconsistent values (<in> in, <out> out)`.

`Positioning Surface: ...` then ends with `checktol = 1`. The minutes (`%g`) differ from run to run.

### 9.7 With `--intensity <w>` above 0

Every call of recon-all's has 0 here. At each scale, from the first on, every vertex not still, whether a target was found for it or not, has the target value `(float)T(Q(target))`: **the second volume's** at its target place; its smoothing is 2 at every scale. (A vertex of 9.4 whose `w` is below 2^-23 keeps what it had: at first -1, no value.) The gradient has §8.5's 1 with these values between the location and the other surface, `VM` being the first volume's as ever;
`sse` has `w × Σ_v (value - VM(Q(p)))²` before the location's term. So one volume's intensities are pulled towards the other's values: FS-2195, kept in both modes.

## 10. The exact arithmetic of the edges' forces (`--hinge`, `--spring_nzr`; MUST)

The options spec's §10.1 says what they are. Between the averages (§8.5's 3) and the repulsion, the spring first. `long` is x87 extended precision (64 bits of significand), rounded to double where a number is stored; the stored numbers named below are doubles.

1. **The edges** in the order of surfio §115's table (its two faces, the two third corners, where each corner stands in each face), made once. The still vertices are those of the moment.
2. An edge's length `L`: `w = p_b - p_a` per axis and `sqrt((w_x² + w_y²) + w_z²)`, all in long, stored. **`L0`** (before the first scale, after the vertices were frozen, of the input's positions): the sum in long, in table order, of the lengths of the edges none of whose four corners is still, over their count, **kept in single precision**. (With a spring's weight above 0 the metric properties are made anew for it, so after `--smooth-after-rip` the first scale's midline and targets see the smoothed surface's normals; with `--hinge` alone they do not.)
3. **`--spring_nzr <w>`**: over the edges with an end that is not still (`N` of them): `l = L - L0` in long, the cost `l²` added in long; `a = 2 l / L` in long; for the first end `p_a ⊖ p_b` (float), each component times `a` in long, stored, and added (double) to that end's sum; for the second end the same with `p_b ⊖ p_a`. The cost over `N`, times `w` (long), printed as a double.
   Then with `k = w / N` (double) every vertex not still: `(float)(d + (-k) × sum)`.
4. **`--hinge <w>`**: over the edges none of whose corners is still (`N`), with `n0`, `n1` the unit normals of its faces (surfio §115's, stored): `c = n0 · n1` (long products and sum), stored, kept within [-1, 1]; the cost `(1 - c)²` (double) added in long. For each corner `m` = 0 to 3 of the edge: the derivative of `c` by its place, `g = n1ᵀ G0 + n0ᵀ G1` (a face it is not in adds nothing; each
   of the two a sum in long of products of doubles, stored; their sum in double), and `g × (-2 (1 - c))` added to that corner's sum. The cost over `N` times `w`, and the vertices, as in 3.
5. **`G`, the derivative of a face's normal** by the place of its corner `j`: `q` = corner `j - 1`, `b` = corner `j + 1` less `q` (long), `C` the cross product and `l` its length (surfio §115's, before the division; stored); `K` = the rows (0, b_z, -b_y), (-b_z, 0, b_x), (b_y, -b_x, 0), stored; `t_k = (Σ_i C_i K_ik) × (1 / l)` (the sum in long, stored);
   `G_ik = K_ik × (1 / l) - (C_i × t_k) × (1 / (l × l))` (double).

`w` is the weight as single precision holds it.

## 11. The exact arithmetic of the point set (`--tps`; MUST)

The options spec's §10.3 says what each step is for. The mapping is made anew for every gradient (after the other surface, before the averages) and again for every error, from the positions and normals of that moment. The points' coordinates are read in single precision (converted to the surface's own by its volume geometry when they are not `tkreg`: `specs/freesurfer-volume.md` §13's `MRIRASToSurfaceRAS`), then double.

1. **The nearest vertex** of each point, in the file's order: the table of the vertices not still at the resolution of the largest distance between neighbours (surfio's vertex spacing), searched as `MHTfindClosestVertexNoXYZ` (surfio §148.2); none there: every vertex not still (`MRISfindClosestVertex`). The list holds each vertex once, where its first point put it; the later points' coordinates are added to its target, their count kept; at the end the
   targets of more than one point are divided by it (double).
2. **The rings**: for each vertex of the list in order, from its rings 0 to `hops - 1` (a ring: the neighbours, in their list's order, of the ring before's vertices, in its order, not met yet): a vertex that is itself nearest to a point is passed over; one that is in the list gets the target added; another is put at the end with the target. Then the means, as in 1. **`reproduce`** (FS-1871): the `k`-th vertex of the list spreads
   to the rings of the `k`-th vertex that a point ever went to (since the program's start, in the order they first came), not to its own.
3. **The holes**: the vertices not in the list, joined by links (still ones too), form groups; all but the one of the largest area (the vertices' areas, `specs/freesurfer-surfio.md` §41): each of their vertices, by number, is put at the end of the list with the target of the entry (those put there in this step too) nearest to it, the first of equals: `((float)(p_x - t_x)² ⊕ (float)(p_y - t_y)²) ⊕ (float)(p_z - t_z)²`, the squares in float.
4. `δ = t - p` (double), `l = sqrt((δ_x² + δ_y²) + δ_z²)`, `c = ((δ_x n_x + δ_y n_y) + δ_z n_z) / l` kept within [-1, 1], its angle in degrees `acos(c) × 180 / π`: left out by angle when it is below 90 and above the limit, or above 90 with 180 less it above the limit (exactly 90 stays); by distance when `l` is below the limit.
5. **The gradient**, in the list's order: each component `(float)(d + (w δ) / l)`. **The error**: `sse` plus `w × Σ l²` (after §9.1's location term). `w` is the weight as single precision holds it. A still vertex in the list does not move but counts in the sum, and **the pull is added to its `d` too, which nothing clears** (§8.6, 1): its box grows from step to step, and with it the cells and the order of the moves around it.

## 12. The exact arithmetic of `--fit` (MUST)

The options spec's §10.2 with these: no vertex is still; a vertex's neighbours in use are its **one** ring (the repulsion of §8.5's 4 and `R` of §8.7 leave out only those, and `R`'s buckets are as wide as the mean distance to them); the targets are the places read. The gradient: §9.1's location with the first weight, no averages, §10's spring and hinge, the repulsion with its weight; nothing else. With a location weight no step is halved or taken back: ten steps of `dt` 0.5
each time, their numbers going on; the first line's `rms` is 0 and the first step's share `-inf%`. `sse = R + location × Σ |p ⊖ target|²`. The surface is written as the last step leaves it: no crossing faces are removed, before or after. The line `Corner` takes the corners from the edges' directions as they were measured last: every corner 90 degrees at first, then as at the last pull with a hinge's weight, without one as at the lines before.

## 13. recon-all's other calls of the program: exact (MUST)

What recon-all adds to its three calls when it is asked for something, or runs version 8's stream. §8 holds but for what is said here.

### 13.1 Version 8's stream

Its calls are `white.preaparc` with `--restore-255 --rip-bg --rip-bg-no-annot --rip-bg-lof --outvol`, `white` with `--restore-255 --rip-bg-lof --outvol`, `pial.T1` with `--restore-255`.

- **`--restore-255`** (a white surface; for the pial one it changes nothing): the voxels that are 255 in the input volume **as read** are 110 in the finished volume, whatever the labels 100 and 130 made of them. Line, after the masks': `Restoring 255->110 <their count>`.
- **`--rip-bg` with `--rip-bg-no-annot`**: §8.2's rule for every vertex not still, of whatever region (`--rip-bg-lof` then changes nothing). In the first placement it runs with the midline, before the first scale and again at each: the midline, the basal ganglia, 247, each on what the one before left. Line: `MRISripBasalGanglia(): <1 with the annotation, else 0> -2 2 0.5 ripped <n>`.
- **`--rip-bg-lof`** with the annotation: a fourth region, `lateralorbitofrontal`. Line: `Ripping lateralorbitofrontal`.

### 13.2 A longitudinal time point

recon-all `-long`'s three calls a hemisphere: `white.preaparc` from `?h.orig` **without `--nsmooth`** (no smoothing) and with the midline's search as ever; `white` from `?h.orig_white`, which is `--rip-surf`'s surface too; `pial.T1` from `?h.orig_pial` with `--blend-surf .25 ../surf/?h.white` (the white surface just made). All three with `--max-cbv-dist 3.5`; the rest as §1's.

- **`--blend-surf <w> <surface>`** (0.25): right after the reading, each coordinate `(w ⊗ theirs) ⊕ (w' ⊗ own)`, `w'` = `1 - w` rounded to single precision; everything of §8.1 follows on these positions.
- **`--max-cbv-dist <d>`** (3.5): every 10 of §8.3's bracket is `2d` (single precision): inwards while `t > -2d`, outwards while `t < 2d`, both ended where `|t| + g > 2d`.

### 13.3 Lesions: `--rip-wmsa`, `--rip-lesion`

§8.2's rule for 247 with 77, 78 and 79, and with 25 and 57: a number of the list at any of the nine distances holds the vertex still. (`Ripping WMSA voxels`, `Ripping Lesion voxels`; the list is gone through number by number, each line's `ripped` counts its own; the result does not depend on the order.)

### 13.4 `--stopmask <volume>`

Both sides of the bracket (§8.3, 2) also end where the mask's trilinear sample at the point is above 0.5, looked at after the intensity's own limit. Nothing else looks at it.

### 13.5 `--alt-border-low <label> <f>` (recon-all's high myelin)

For the label's vertices `border_low` is `f × gray_mean + (1 - f) × white_mean` (double) everywhere in §8.3. Lines before the scales: `CBVO High Myelin`, `CBVO Reading label <file>`, `CBVO Creating mask <vertices>`, `AltBorderLowFactor = %g, AltBorderLow = %g`.

### 13.6 `--first-peak-d1`, `--first-peak-d2`

1. *In the search* (§8.3, 3), a white surface: after the slopes, before the other hemisphere's tissue: when `v > v'` and `w' > v`, the search ends; `w'` is the last intensity 1 mm further out that was sampled for this vertex, at an earlier place (0 before any).
2. *After it*, for a white or a pial surface, before §8.3's 4. The samples: `s_i = VT` (float) at every place `t_i` of the search, those with `v'` out of range too, the place where the search ended included; `m` of them. `a_i = s_{i+1} ⊖ s_{i-1}`, 0 at both ends. Only when a value was taken (above 0) and the largest `s_i / 1.15` (double) is above it.
3. For `i` = 0, 1, ... with `a_i <= 0`: from `max(0, i - 7)` up to `i + 7` (and `m - 1`) the `a` are added (float) until one is **below `a_i`** (it is still added); `mean` = the sum over their count (float). The first `i` with `a_i < 0` where none was below it and `i + 7` was reached is the peak. When there is one, `i < m - 7`, and `a_i ⊘ mean > 1.5`: the value becomes `s_i`, its place `t_i`, its slope `|a_i|`, and it
   counts as a local maximum.
4. Otherwise, with `--first-peak-d2`: the same on `b_i = a_{i+1} ⊖ a_{i-1}` (0 at both ends), over the `i` with `b_i < 0`, whose `s_i` lies in [`border_low`, `border_hi`], `s_{i-1}` in [`border_low`, `inside_hi`], `s_{i+1}` in [`outside_low`, `outside_hi`] (and `s_{i+8}`, where the search has it, is not 0; where it has not, what stands there is what the last vertex whose search went that far left, in the scales before too, and only a 0 or memory never written if there was none: FS-1552). When found: from that `i`, going out, while no `a_j` (`j > i`) is below `a_i`; the place before the first that is (all of them passed: `i` itself) is taken.

## 14. The check of §9 to §13, §15 and §16

**The model** (`validation/investigations/freesurfer-mris-place-surface-spec-check/`, closed; `more.py`, and `check.py --v8` for the first row; relay 50, 2026-12-24) beside FreeSurfer's program, every coordinate and every line with numbers; vertices and lines that differ:

| Call | Vertices | Differ | Lines | Differ |
|---|---|---|---|---|
| version 8's stream, recorded (six heads, both hemispheres, the three placements) | 4,854,750 | 0 | 2,922 | 0 |
| a longitudinal time point, recorded (ds000114, both hemispheres, the three placements: §13.2; this row: relay 52) | 624,885 | 0 | 452 | 0 |
| recon-all `-T2pial`, recorded (ds000256-sub-CTS203, both hemispheres) | 213,164 | 0 | 67 | 0 |
| the same with other limits (90 to 220, 100 to 180; right) | 102,366 | 0 | 31 | 0 |
| a FLAIR made from the T1 (left) | 110,798 | 0 | 28 | 0 |
| `--spring_nzr 200000 --hinge 100000`, white (right) | 102,366 | 0 | 101 | 0 |
| `--tps`, 143 points around three holes, three rings, both prunings, white (right) | 102,366 | 0 | 51 | 0 |
| `--fit`, two times, all four weights (right) | 102,366 | 0 | 85 | 0 |
| `--blend-surf .25 --max-cbv-dist 3.5`, pial (right) | 102,366 | 0 | 102 | 0 |
| `--rip-wmsa --rip-lesion`, 40 made lesions, white (right) | 102,366 | 0 | 51 | 0 |
| `--alt-border-low` on 52,860 vertices and `--stopmask`, white (right) | 102,366 | 0 | 51 | 0 |
| `--first-peak-d1 --first-peak-d2`, white (right) | 102,366 | 0 | 46 | 0 |
| `--first-peak-d1`, pial (right) | 102,366 | 0 | 82 | 0 |
| `--spring 0.3`, white (right) (§8.5, §8.7; this row and the next: relay 51) | 102,366 | 0 | 52 | 0 |
| `--mmvol` with the T2 and `--intensity 0.1` (right) (§9.7) | 102,366 | 0 | 41 | 0 |
| `--tps` in scanner coordinates, two rings, no pruning, white (right) (§11) | 102,366 | 0 | 51 | 0 |
| `--mm-refine` with the T1 and the T2 (right) (§16; its targets file too: 0 of 102,366) | 102,366 | 0 | 401 | 0 |
| `--shrink 0.7`, white (right) (§15.2) | 102,366 | 0 | 65 | 0 |
| `--cover-seg` with the segmentation itself, pial (right) (§15.3) | 102,366 | 0 | 133 | 0 |
| `--cbv-zero`, white (right) (§15.4) | 102,366 | 0 | 91 | 0 |
| `--neg-sign --rip-projection -1 3 0.4`, white (right) (§15.5) | 102,366 | 0 | 45 | 0 |
| 24 made heads whose surface touches the volume's last column, last row, first slice or a corner, `--mmvol` with a T2 (`ends.py`; §9.2; this row: relay 52) | 24,624 | 0 | 4,710 | 0 |

The volumes version 8's stream leaves (`mrisps.wpa.mgz`, `mrisps.white.mgz`, six heads): 0 voxels differ. The five white surfaces of the made calls are not recon-all's own (8,732 to 94,649 vertices lie elsewhere): the options were at work.

Not met: a vertex whose white place is its own, a cube without cortex, voxels of another size than 1 mm, `--first-peak-d2`'s second difference at an end of the search.

## 15. The options no pipeline gives: exact (MUST)

What each is for: the options spec. §8 holds but for what is said here.

### 15.1 `--fill-lat-vents <mm> <neighbourhood> <count>`

After the masks (§8.1, 3), before `--outvol`'s volume is written. `steps = round(mm / z)` (half away from zero), `z = ((s_x ⊕ s_y) ⊕ s_z) ⊘ 3`, the intensity volume's voxel sizes. The voxels whose number in the segmentation (cut to a whole one) is 4 or 43 become 110, and 1 in a mask. With `steps` above 0 the mask grows that many times (`specs/freesurfer-volume.md` §60, `DEMorphBinVol`'s `morph`, a dilation): a
voxel, not one of the outermost, joins when more than `<count>` of its neighbours are in the mask, among the faces' (1), the edges' too (2) or the corners' too (3) of `<neighbourhood>` (`reproduce`: the faces' always, FS-1464); then the voxels of the mask that are 2 or 41 become 110 too. Lines: `Filling lateral ventricles`, `FillLatVents: dilmm=%g, vosize=%g, ndil=%d, val=110`, the growing's own,
`   nvents=<n>  nwm=<n>`.

### 15.2 `--shrink <z>` (0 or more; below 0 as not given)

Once, at the start of the second scale, before its midline: `Shrinking big triangles <z>`. The metric properties; over the faces without a still corner: their count, the mean `a`, the deviation `s` (§8.9's sums), the smallest and the largest area: `Shrink Pre:  %d %g %g %g %g`; `θ = a + z × s`; `MRISshrinkFaces(): <a> <s> <z> <θ> <largest>` (`%g`). When the largest is below `θ` that is all. Else, again and again:

1. the face of the largest area of **all** faces, still corners or not, the first of equals (none above 0: face 0); `g` its area;
2. `k = 1 - sqrt(a / g)` (double). Each corner `p`, with the two others `p'`, `p''` in the face's order after it, all three where they lay before: `c = ((p ⊕ p') ⊕ p'') / 3` per axis, `w = c - p`, `m = sqrt((w_x² + w_y²) + w_z²)`, and it moves to `(float)(p + (k × m) × (w / m))` (double but for `⊕`). Still corners move too;
3. the area of every face of the three corners made anew: `u = p_0 ⊖ p_2`, `v = p_1 ⊖ p_0`, the cross product's three numbers `(-v_y ⊗ u_z) ⊕ (u_y ⊗ v_z)`, `(v_x ⊗ u_z) ⊖ (u_x ⊗ v_z)`, `(-v_x ⊗ u_y) ⊕ (u_x ⊗ v_y)`, half its length (float). `b` the largest of them. (At an open edge: FS-1860.)

until neither `g` nor `b` is above `θ`: **the last face shrunk is then one that was not above it.** (A `z` of 0, or one so small that the faces cannot all lie below `θ`, never ends: FS-2257. No face with three free corners: the sums are of nothing, `a = s = 0`, so `θ` is 0, and the lines are `Shrink Pre:  0 0 0 0 0` and `MRISshrinkFaces(): 0 0 <z> 0 0`; then FreeSurfer crashes: FS-2259.) `iter = <the times>`, the metric properties, `Shrink Post: ` and the five numbers again. The *white*, *other* and *pial* positions stay.

### 15.3 `--cover-seg <segmentation>`

Read among the checks (`Reading in <file>`, no new line after it). At the first scale only, after the midline: a mask of 1 where the segmentation holds 2, 10, 11, 12, 13, 28, 4, 25, 26, 78, 81, 30 (left), 41, 49, 50, 51, 52, 60, 43, 57, 58, 79, 82, 62 (right), 16, 14 or 77 (both), and for a pial surface this hemisphere's cortex (3 or 42); its signed distances (`specs/freesurfer-filter.md` §6, limit 20, negative
inside), times `(float)(100 / s_x)` for a white surface, `(float)(5 / s_x)` for a pial one. **This volume is `VT` in §8.3 from then on, at every scale**; `VT0` is the same volume (nothing stands for 255, no line about it). A place beyond it: 20 in `VT`, 0 in `VT0`. The limits stay those of the statistics. Every vertex not still has the target value 0 "from before" instead of -1. The movement's volume `VM` stays. Lines:
`MRIScoverSeg(): hemi=<0 left, 1 right>, surftype=<1 white, 2 pial>`, `  Creating distance transform volume from segmentation`. FS-1865: but for a pial surface with `--wm` FreeSurfer ends at the first positioning: the volume is let go of before; it may print the settings of the positioning first (34 lines on a recorded head, `max_mm = 0` among them) and an error of the volume's size or memory (status 254) or end by a signal. By default the volume is kept and the surface placed.

### 15.4 `--cbv-zero`

`--wm` then counts for nothing (the volume as it was read). At each scale, in place of §8.3 (no averages, no expansion regions): `Forcing CBV to be 0`; **every vertex is free again**, whatever froze it, its target value 0; its place: over `d = -2`, then `d + s_x / 2` while `d <= 5` (double), the first of the smallest `|(float)V(Q(p + d n))|`; the target's place `p + d n`. Lines: `CBVplaceConst(): dmin -2 dmax 5 dstep <%g>`,
`MRISsampleProfile(): -2 5 <%g> -1 1 <count of places>`. The smoothing of §8.5's 1 is then the scale's.

### 15.5 The smaller ones

- **`--neg-sign`**: prints `Settting MRIsampleVolumeDerivativeSign to -1` where it stands; every `S` of §8.3 times -1. The sign of §8.5's 1 is not touched.
- **`--rip-projection <first> <last> <step>`**: the distances of §8.2 for the numbers and the basal ganglia are `first`, then `d + step` (double, added up) while `d <= last`; the midline's stay. The lines show the three (`%g`). A step of 0 or less: FS-1235.
- **`--smooth-after-rip`** with `--nsmooth <n>`: after the first ripping (`Smoothing surface after ripping with <n> iterations`) `n` averages of surfio §18, in which still vertices stay and are left out of the means; the metric properties are not made anew (§10, 2 for the exception).
- **`--location-mov-len <mm>`** (`Setting LOCATION_MOVE_LEN to <%g>`): the 0.25 of §9.1's 3 by default; `reproduce`: 0.25 all the same (FS-1863).
- **`--subiters <n>`**: §8.4 `n` times at each scale with the same targets, `dt` 0.5 again and the momentum cleared each time, the steps' numbers going on.

### 15.6 The statistics without `--adgws-in`

Made after all the options and the checks, from `<SUBJECTS_DIR>/<subject>/mri/brain.finalsurfs.mgz`, `mri/wm.mgz` and `surf/<hemi>.orig`, by `specs/mris_autodet_gwstats.md` §5 and §6 with its starting values, its lines from `Auto detecting stats` on. A file that does not read ends the program with status 1 after the reader's lines (without `--s` the subject's name is `(null)`, so it always does). The limits given one by one are
replaced, and nothing is rounded: a file's numbers have six decimals, these are the ones computed (the ten limits double, the means single; the hemisphere's code 1 for `lh`, 2 for `rh`) (**observed**: `--adgws-out` then writes, byte for byte, the file `mris_autodet_gwstats` makes of the same three files; a `--white_border_hi` given is gone). The white surface's `border_low`: FS-1555.

## 16. The exact arithmetic of `--mm-refine` (MUST)

The options spec's §10.6 says what is looked for. §9.1 holds (the scales, `I`, the gradient, the errors, the step); the targets are made here, anew at each scale. `V_1`, `V_2`, ... are the volumes given, `K` of them, in the order T1, T2, FLAIR; `q` the *white* place, `N1` the neighbours in the list's order.

1. **`W` and `U`**, two volumes of 0 and 1. `a` is the T1 given, else `I`; `b` the T2, else the FLAIR; both in single precision. `W` where `1.3 × a > b` (double), `a ⊕ b >= 180`, `a > 80` and `b > 80`. `U` where `f ⊗ a > b` and `a ⊕ b < 180`, or both below `m`, or both above 110 (T2: `f` 1.4f, `m` 80; FLAIR: 1 and 50). A T1 alone: `W` where the segmentation is 2 or 41, `U` nowhere.
2. **Each vertex's cortex**, for each `V_k`: its own values are, for `i` = 2, 4, 6, the samples `V_k(Q(p ⊖ (δ ⊘ i)))`, `δ = p ⊖ q`, that lie above 30 and below 300 where `W`'s sample is below 0.3. Over the own values of the vertex and of all those up to nine links away (ring after ring as §11, 2 makes them; still ones too), in that order: `M = Σ v / count` (double), `s = sqrt(Σ ((float)v - M)² / count)`; both kept in float.
   Without any value they are no numbers, and neither is a likeness below: nothing that asks for one holds.
3. **Which vertices move**, by number, together with 4 and 5. At its turn the vertex counts as still, whatever it was before the scale (a vertex outside `--rip-label` can move). It moves when `(δ_x ⊗ δ_x ⊕ δ_y ⊗ δ_y) ⊕ δ_z ⊗ δ_z > 1` and not all four points `(float)(p + (k / 2) × n / |n|)`, `k` = 1 to 4 (double), are *another's*: the nearest vertex to the point, among those not still at that moment that were not still at the scale's
   start (`MHTfindClosestVertexNoXYZ`, surfio §148.2, on a table with cubes of 10 mm), has a number above 0 and is not in `N1`. (None found is not another's.) A vertex that moves is not still any more from here on.
4. **The line.** In the voxels of `V_1`: `c = Q(p)`, `u = Q(p ⊕ n) - c` divided by its length (the length in float); place `i` is `x_i = (float)(c + (u × (i - 12)) × 0.4f)` per axis. At each: `u_i` and `w_i`, the samples of `U` and `W` (float); `l_i`, the segmentation's rounded voxel; the slope `S_i = Σ_k |D_k| / K`, `D_k` the derivative of `V_k` along `u` (volume spec §28) at the scale 0.3f; the likeness
   `L_i = Σ_k (1 - w) × (float)exp(-(v - M)² / (2 ⊗ s))`, `v` and `w` the samples in double; both sums kept in float. Read are the places 0 to 24, and on while `L_{i-1} > P` up to 60; the reading ends at the second place in a row whose likeness is exactly 0 once one was above 0.5. `P = 1 / 10^g`, `Q' = 1 / 10^(g ⊘ 3)`: `g` and its third in single precision, the powers in double (`g` 20: 1e-20 and 2.15444e-07).
5. **The target**, for a vertex that moves; it is `p` at first, the best slope `B` 0, the last label `r` 0, the empty places `z` 0. For `i = 1, 2, ...` while `i <= 12`, or `L_{i-1} > P` and `i < 60`:
   - *met* and *crossed* as the options spec's *structure* and *other hemisphere*, from `l_i`, `w_i`, `u_{i+1}`, `w_{i+1}`, `l_{i+1}` and `r`; crossed is asked only when not met. `l_i = 0`: `z + 1`.
   - Looked at when `S_i > B` and `L_i > P`; or met; or crossed and `1.5 × S_i > B`; or crossed, `z < 3` and `B < 5`.
   - Looked at: from `j = i` backwards: `ok = (L_{j-1} >= L_j and u_j < 0.1)`, then `j - 1`; again while `j > 0`, `ok` and `L_{j-1} < Q'` (the first time in any case). **Taken** when `L_{j-1} > Q'` (0 for `j = 0`), or `ok`, or met and `L_{i-1} > 0.0001`; never where `l_i` is 2 or 41. So the place just before the one where the likeness fell can still take it, when it is above `Q'`.
   - Taken: `B = S_i`, the target `x_i` through **`V_1`'s own** tkregister matrix from voxels to places (float products), not the surface's geometry.
   - Met or crossed: the search ends. `l_i` not 0: `r = l_i`, `z = 0`.

   `u`, `w` and `l` of a place not read for this vertex are 0 by default; `reproduce`: what the vertices before it left there, over the whole scale (FS-1878): every vertex by number, **those that stay still too**, has its line read (with the moving ones' alone 186 of 56,998 targets of a recorded hemisphere were others, with every one's 0: **observed**). `S` and `L` are 0 there in both modes.
6. `<out>.target` holds the targets of the scale just made (still vertices at their own places), with the surface's tags but without the list of the commands that made it (`specs/freesurfer-surfio.md`, tag 3), which `<out>` has; then §9.1's positioning.
