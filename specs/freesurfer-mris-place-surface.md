# `mris_place_surface` (FreeSurfer 8.2.0): program-level behaviour spec

**A program-level spec** (after `specs/freesurfer-mris-sphere.md`, whose way it follows): it says what recon-all's placements must achieve, what of FreeSurfer's way must be kept, how far FreeSurfer's own runs lie apart, how a candidate is judged, and, operation by operation, the arithmetic that gives FreeSurfer's surfaces bit for bit (§8). Written by the spec writer (FreeSurfer's
foundations, track E, relays 48 and 49, 2026-12-23 and 24) from FreeSurfer 8.2.0's source, black-box runs of the official program and the replica author's `specs/mris_place_surface.md` (**"the options spec"** below, with its section); behaviour, maths, conventions, messages and the validation plan, never code or routines
(`docs/porting-guide.md` §1). What black-box runs confirmed is marked **(observed)**.

**The two specs.** The options spec holds every option, message, file and defect, and describes the positioning term by term: it stays the reference. This file says which of it a clean room must keep and which it may do its own way.

| Part | State |
|---|---|
| §1 Where it runs, §2 The reading path | READY |
| §3 What must hold and what may be free | DECIDED: way 1, bit for bit (§3.3) |
| §4 FreeSurfer's own spread | READY: five runs on each of the twelve hemispheres |
| §5 The judging rule | **FINAL: equality** (the orchestrator, 2026-12-24, before any candidate existed) |
| §6 The speed plan | first estimates |
| §7 What is left to do | the options recon-all does not give |
| §8 The exact arithmetic of recon-all's three placements | READY: **a model of the text gives FreeSurfer's surfaces bit for bit** (§8.8) |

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

The options recon-all does not give in these calls (a T2 or FLAIR volume, `--mm-refine`, `--fit`, the point sets, lesions, `--first-peak-d1`, the edges' forces: options spec §4, §5 and §10): their texts are the options spec's, not yet checked by a model. **The program is complete only with all of them**; a clean room that has recon-all's calls alone answers the others with a clear error and status 1, and is not called finished.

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

**`--rip-label`**: every vertex that is not in the label. **`--rip-bg`** (on `--rip-surf`'s surface as read, whose normals are its own): each vertex of the three regions for which, at one of `d` = -2, -1.5, ... 2, the segmentation's voxel at `Q(p + d n)` (in double, the voxel rounded and clamped) is a putamen (12, 51), caudate (11, 50), claustrum (138, 139) or accumbens (26, 58). **247** the same way, on the unripped vertices.

**The midline** (the first placement: once before the first scale and again at each; the others give `--rip-label` and leave it out). For each vertex not still, with `L(d)` the segmentation's voxel at `Q(p + d n)` (rounded, clamped):

1. `d` = 0, 0.5, ... 2: for `d > 0` it ends at this hemisphere's cortex. A label of the options spec's list 1 *takes* the vertex; the search goes on.
2. `d` = 0, 0.5, ... 2 inwards (`L(-d)`): for `d < 1` a lesion or hypointensity (25, 57, 77 to 79, 87 to 89) marks it. A putamen, accumbens or claustrum whose border faces the first voxel axis takes it (an accumbens: marks it, its distance 0) and ends this search.
3. `d` as before inwards: for `d < 1.1` it ends at this hemisphere's white matter or cortex. A label of list 3 (list 1 without the lesions and hypointensities), or for `d < 1.1` the putamen, takes it, but a lateral ventricle with `d > 1` ends the search.
4. The 21 points `Q(p_x, p_y, p_z + d)`, `d` = 0 to 10 by 0.5: more than half putamen, one of them with `d < 1.5`, and the border of the label at the vertex's own voxel facing the second axis: taken.

*Taken*: marked, its distance 0 and **its target value the volume `VT` at the vertex** (`V(Q(p))`). A vertex unmarked again below keeps that value: if §8.3 then finds nothing for it, it counts as "an earlier target".

*A border's axis*: over the voxels within 3 on every axis of the point's voxel **cut to whole numbers** (not rounded, though the label itself was read at the rounded voxel), clamped to the volume, that hold the label: for each of the six neighbours that does not, one for its axis. The axis whose count is larger than both others; none when two are alike.

Then the marks (still vertices count as marked and stay so) grow three times to the largest and shrink three times to the smallest over the vertex and `N1`. The marked vertices not still, in groups joined by links, each from its smallest vertex: a group whose vertices' areas (a third of their faces' areas, in float; the sum in double) are below 1 mm² **stays marked and is not looked at**; one of fewer than 5
vertices is unmarked. The marked vertices become still.

### 8.3 The targets

`σ` is the scale's smoothing (2, 1, 0.5, ...), `h = xsize ⊘ 2`, `VT0` is `VT` with 0 for 255. `S(q, σ)` = `MRIsampleVolumeDerivativeScale` (volume spec §28) of `VT0` at `q` along `u`: the unit direction (float) from `Q(p)` to `Q(p ⊕ n)` (the difference in double, rounded; shorter than 2^-23: the vertex is passed over, everything as it was). For each vertex not still:

1. `g = |(o · n)|`, `o` = `p` less its *other* position, each difference in float, the products in double.
2. **The bracket**, for `s = σ, 2σ, 4σ, 8σ` until found: inwards `t = 0, -h, -2h, ...` (float, `t ⊖ h`) while `t > -10`: it ends where `|t| + g > 10`, where `S(Q(x(t)), s) >= 0`, or where `VT(Q(x(t))) > border_hi`; `a = t ⊕ h ⊘ 2`. Outwards `t = 0, h, ...` while `t < 10`: it ends likewise, or where `VT < border_low`; `b = t ⊖ h ⊘ 2`. **Here `x(t) = p ⊕ n ⊗ t` in float.** Found when `a <= 0` or `b >= 0`. Not found:
   `s = σ` (and the search below has no point). The vertex keeps `s` (float) for §8.5.
3. **The search**: `t = a` (float), then `t = (float)(t + 0.1)` while `t <= b`. **The points `t` and `t ⊕ 1` are `p ⊕ n ⊗ t` in float; the points `t ± 0.1` are `p + n (t ± 0.1)` in double.** At each: `v' = VT(t - 0.1)`; nothing more unless `border_low <= v' < inside_hi`; `v = VT(t)` (the smallest so far kept with its `t`); `D+ = S(t + 0.1)`, `D- = S(t - 0.1)`, `D = S(t)`, all at `σ`; **when the point `t` lies in the volume and the
   segmentation's rounded voxel there is of the other hemisphere** (white matter, cortex, lateral and inferior lateral ventricle, cerebellum's two, thalamus, caudate, putamen, pallidum, hippocampus, amygdala, accumbens, ventral DC, vessel, choroid plexus) the search ends; pial: when `VT(t + 0.1) < border_low`, `D+` counts as 0.
   - *A peak*: `|D| > |D-|`, `|D| > |D+|`, `border_low <= v <= border_hi`. With `w = VT(t ⊕ 1)`: taken when `outside_low <= w <= min(border_hi, outside_hi)` and no peak was taken yet or `|D|` exceeds **the last taken value's** (which may be the largest slope below).
   - *Otherwise*, while no peak is taken: `|D|` above the last taken, `v` in the same range, and `outside_low <= w <= border_hi`, `w < outside_hi`: taken as the largest slope.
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
4. **Repulsion** (white): over the vertex's bucket in order, neither itself nor in `N2`: `δ = p ⊖ p_j`, `l = |δ|` (float), `r = (float)(l + 0.25)`, `c = 4 / r^7` (the seven factors multiplied in float), `δ ⊘ l` (`l` below 2^-23: divided by 1), each component `(float)(s + c δ)`; the sum times `5 / count`.
5. **Normal spring**: `m` the mean of `p_j ⊖ p` over `N1`'s vertices not still (float sums, `⊘ count`), `c = m · n` (float); `(float)((0.3f × c) × n)`.
6. **Curvature**: the tangent planes of surfio §94; for every `j` in `N2` (still ones too) `δ = p_j ⊖ p`, `h = δ · n`, `x = e1 · δ`, `y = e2 · δ` (float), the row `(x ⊗ x, y ⊗ y, x, y, 1)`; `X⁺ = (XᵀX)⁻¹Xᵀ` (`specs/freesurfer-maths.md` §17, float products, §8.8's inverse); `e` the fifth of `X⁺ h`; `d ⊕ e ⊗ n`.
7. **Tangential spring**: `(float)(0.3f × (m ⊖ c ⊗ n))`.

### 8.6 The step

1. `o = dt ⊗ d` (`dt` in float), its length `|o|` (float, then double); above 0.3f times `0.3f / |o|` (double). For **every** vertex the box between `p` and `p ⊕ o`; the box of all of them, cut into 4 equal lengths `len` per axis (float), with the verge `(float)(len × 0.02) ⊕ 0.01f`.
2. A point's cell per axis: `min(3, (int)((x ⊖ verge ⊖ lo) ⊘ len))` and the same with `⊕ verge`; different on an axis: no cell. A face's cell: that of the low corner of its three vertices' boxes and of the high one when they are the same; a vertex's: its faces' when all have the same one. The vertices not still, by cell (x slowest, then y, then z), within it by number; then those without a cell, by number.
3. For each vertex in turn: its faces are taken out of the table (as they lie now); for each neighbour in `N1`, still ones too, `δ = p_j ⊖ p` (float, where they are now), when `|δ| <= 0.01f` (on a volume of larger voxels 1 % of their mean size: options spec §9.3): `δ ⊘ |δ|`, `c = δ · o`, and when `c > 0`, `o ⊖ c ⊗ δ` (a vertex of a cell whose step would then end in another: FS-1861; it was not met in the 36 placements). Then, face by face with the vertex at `p ⊕ o`: does it cut a face listed in the
   table's buckets it passes (surfio §136.4, §136.6, faces that share a corner left out)? One does: `o = 0`, refused; none: no longer refused. `p ⊕ o`; `d = o`; its faces are put back into the table where they lie now.

### 8.7 The errors

`rms`: the square root of the mean of `(VM(Q(p)) - T)^2` (double, vertex order, not still, `T >= 0`). `sse = (R + 0.3f × S) + 0.2f × I`:
- `R` (white) = `5 Σ_v Σ_j 1 / r^6`: a table of the vertices with buckets as wide as **the mean of the distances over `N2`** (float distances, a double mean, stored in float); `r = (float)(l + 0.25)`, `r ⊗ r ⊗ r`, squared in float; the inner sum per vertex, then the outer, in double;
- `S = Σ_v (A0 ⊘ A) × Σ_{j in N1} l²`, `l²` the squared length (float) of `δ ⊖ (δ · n) ⊗ n`, still neighbours too;
- `I = Σ_v (T - VM(Q(p)))²`.

### 8.8 After the last scale, and the check of this text

Pial: the vertices outside `--pin-medial-wall`'s label take the white positions. The crossing faces removed (surfio §154.6: **still vertices do not move and are left out of the means**).

**The model** (`validation/investigations/freesurfer-mris-place-surface-spec-check/`, closed: by this text's own writer; plain loops, one thread, one and a half to ten minutes a placement; relay 49, 2026-12-24): **all 36 recorded placements, 4,588,260 vertices: 0 differ in any coordinate; the 4,158 lines with numbers (the volumes' counts, the crossings, the midline, the targets, every step): 0 differ.** The still vertices of one placement beside `--ripflag-out`: the same. Not met in the 36: two vertices within 0.01 mm at the border of a cell (FS-1861), a vertex
with fewer than five neighbours in `N2`, a fit without an inverse.

### 8.9 The lines of a placement

A run of the official program on a recorded head shows them all (standard output; they are the same at every thread count but for the ones named last). What the numbers are:

- **`Area`, `Corner`, `Edge`, `Hinge`** (after the first removal of crossings): surfio's `MRISprettyPrintSurfQualityStats`, on the surface with no vertex still.
- **`vertex <k>: xyz = ... oxyz = ... wxzy = ... pxyz = ... `**: `k` half the count of vertices; its position, the *other* one, the *white* one, and the pial one (0 without `--repulse-surf`), `%g`.
- **`#FML0# MRISripMidline(): nripped=`** the still vertices before, **`#FML# ... nmarked=, nmarked2=, nripped=`** the marked ones; those that met a lesion or hypointensity (25, 57, 77 to 79 in step 1; 87 to 89 too in step 2), counted whether their mark stays or not, the still ones keeping theirs from scale to scale; the still ones after; `removing <n> vertices from ripped group in thread:<t>` in between, one for each group taken out.
- **`Starting MRISripSegs() d = (-2 2 0.5) segnos: 247 `**: the numbers' list grows by one 247 at every scale of the first placement (`247 247 ` at the first scale, and so on) and the vertices are looked at once for each.
- **`#SI# sigma=%g had to be increased for %d vertices, nripped=%d`**: those whose `s` is above `σ`; the still ones.
- **`mean border=%2.1f, %d (%d) missing vertices, mean dist %2.1f [%2.1f (%%%2.1f)->%2.1f (%%%2.1f))]`**: the mean of the targets (taken ones and smallest values, over their count `c`); the vertices of case 5 without any value `m`, and those of them without a target from before; the sum of the taken distances over `c - m`; the mean of the taken distances at or below 0, without their sign, and their share of the taken ones in percent; the same of those above 0.
- **`%%%2.0f local maxima, %%%2.0f large gradients and %%%2.0f min vals, %d gradients ignored`**: the peaks, the largest slopes, the smallest values, each in percent of **all** vertices; those given up in 4.
- **The first placement and `white`**: `Finding expansion regions`, `mean absolute distance = %2.2f +- %2.2f` (of `|t|` over the vertices not still with a target above 0; the sums in float), and on standard error `<n> vertices more than 2 sigmas from mean.`: those with `|t|` at least the mean and twice the deviation whose share among themselves and their `N1` with a target above 0 (still ones too) is above a quarter.
- **The positioning's block**: the options and weights as `%g` and `%2.3f`; `tol=1.0e-04, sigma=<σ>, host=<the host name's first five letters>, nav=<n>, nbrs=2, ...`; a list of settings that never change.

Differ from run to run: the host's name, the minutes, `VMPeak`/`VmPeak`, the threads' numbers and shares (`vno start`, `stop`), the paths.
