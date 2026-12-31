# `antsAI` (ANTs 2.6.5): program-level behaviour spec

**A program-level spec** (`docs/porting-guide.md`, "Program-level clean rooms for the heavy programs"), in the manner of `specs/antsRegistration.md`, whose sections 3, 4.1, 4.4 and 4.5 belong to it. First the pipelines' two calls (sections 1 to 7), then the rest of the program (section 8). Written by the spec
writer from ANTs 2.6.5 with ITK 5.4.5, the papers and black-box runs; never code or names of routines. What black-box runs confirmed is marked **(observed)**.

- **MUST**: the model, a default, or a detail measured to move the result: keep it. **FREE**: how it is computed.

**Whoever implements it must not open:** ANTs' and ITK's source, larmorx's ports of them (`crates/larmorx-ants`, `-registration`, `-transform`, `-interp`, `-image`), the findings `docs/findings/ants-*.md`, `itk-*.md`, `freesurfer-ants-*.md`, the replica's permanent cases, every folder
`validation/investigations/ants-*-spec-check/`. Open: this file, ANTs' own help, the papers, ANTs' programs as black boxes (`<workspace>/oracles/ants-2.6.5/bin`), the comparison tools of section 7. **Our library**: `larmorx-io` (images, transform files) is called; the metric is the clean room's own (shared with its `antsRegistration`).

**Papers.** Mattes D, Haynor DR, Vesselle H, Lewellen TK, Eubank W (2003), *PET-CT image registration in the chest using free-form deformations*, IEEE TMI 22:120-128 (the metric). Wahba G (1965), *A least squares estimate of satellite attitude*, SIAM Rev 7:409 (the principal axes). Kabsch W (1976), Acta Cryst A 32:922-923. Lindeberg T (1998), *Feature
detection with automatic scale selection*, IJCV 30:79-116 (the blobs).

**Status (the spec writer's relay 2, 2026-12-31).** The pipelines' calls (1 to 7): READY, the alignment, the list of starts and the metric proven by a model. 8 (the other transforms and metrics, principal axes, blobs): READY as mathematics; the blobs not checked by a model.

## 1. What is called

It gives a registration its start: many turned and shifted placements of the moving image are tried, each improved a little, the best is written.

| | Brain extraction (`brain.py`) | Functional reference (`bold.py`) |
|---|---|---|
| Fixed image | the template's head (OASIS30ANTs) at 4 mm | the template's functional reference, 2 mm |
| Moving image | the participant's head, first bias correction, at 4 mm | the run's reference |
| `-m` | `Mattes[f,m,32,Regular,0.25]` | `Mattes[f,m,32,Regular,0.2]` |
| `-x` (fixed) | the template's registration mask | the template's brain mask |
| `-t` | `Affine[0.1]` | `Affine[0.1]` |
| `-s` | `[15,0.1]`: -18, -3 and 12 degrees | `[20,0.12]`: -21.6, -1.6 and 18.4 degrees |
| `-g` | `[40,0x40x40]`: 0; -40, 0, 40; -40, 0, 40 mm | the same |
| `-p`; `-c` | 0; `[10,1e-6,10]` | the same |
| Starts | 3³ turns × 9 shifts = **243** | **243** |

Both `-d 3 -o initialization.mat -v 1`. The file is the start (`-r`) of the registration that follows (`specs/antsRegistration.md`, section 1).

## 2. The command line

| Option | Value | Default |
|---|---|---|
| `-d`, `--dimensionality` | 2 or 3 | needed |
| `-m`, `--metric` | `Mattes[fixed,moving,bins,sampling,fraction]`; `MI`, `GC`: 8.2. Names in any case | needed; 32 bins, `None`, 1 |
| `-t`, `--transform` | `Rigid[step]`, `Affine[step]`, `Similarity[step]`, `AlignGeometricCenters`, `AlignCentersOfMass` | needed; step 0.1 |
| `-c`, `--convergence` | `n` or `[n,threshold,window]` | `[0,1e-6,5]` (the help says 10: ANTS-59). **0 iterations: no search** (4.1 is written) |
| `-s`, `--search-factor` | `step` or `[step in degrees, part of the circle]` | `[20,1]` |
| `-g`, `--translation-search-grid` | `[step,AxBxC]` in mm | no shifts |
| `-p`, `--align-principal-axes` | 0 or 1: 8.3 | 0 |
| `-b`, `--align-blobs` | `n` or `[n,m]`: 8.4 | no |
| `-x`, `--masks` | `fixed` or `[fixed,moving]` | none |
| `-o`, `--output` | a transform file: `.mat`, `.txt`, `.tfm`, `.h5` | none: the search is made, nothing written |
| `--random-seed` | a whole number; else `ANTS_RANDOM_SEED`; else 1234 | 0: ANTs takes the clock, larmorx 121212 |
| `-v`; `-h`, `--help` | | 0 |

Brackets as words, blanks after commas and the thread count: as in `specs/antsRegistration.md`, section 2. The result MUST NOT depend on the thread count (ANTs' moves by 1e-13 as a rule, and now and then to another start altogether, observed).

## 3. The files
**In**: read as 32-bit floats; directions and origins in LPS millimetres as in `specs/antsRegistration.md`, 3. **Out**: one transform, a fixed point to its place in the moving image, in double: `Affine`: `AffineTransform_double_3_3`; `Rigid` and the two alignments: `Euler3DTransform_double_3_3` (three angles in radians, `A = Rz Rx Ry`, then the translation);
`Similarity`: `Similarity3DTransform_double_3_3` (the turn's unit quaternion's vector part, the translation, the scale); in 2D `Euler2DTransform_double_2_2` (angle, translation), `Similarity2DTransform_double_2_2` (scale, angle, translation). **The centre** (the fixed parameters): the fixed image's centre of mass; for `AlignGeometricCenters` its middle. MUST.

## 4. The method

### 4.1 The alignment
`c_f`, `c_m`: the centres of mass of the two images, every voxel's place weighted with its intensity (all voxels, no mask). `y = x - c_f + c_m`. MUST. (`AlignGeometricCenters`: the images' middles in place of them.) With `-c 0` this is the answer.

### 4.2 The starts
The angles `α = -π f, -π f + s, ...` up to `π f` (`f` the part of the circle, `s` the step; a millionth beyond the end still counts); the shifts `-g_k, -g_k + step, ... , g_k` on each axis in LPS. For every triple of angles and every shift `t`:

`y = R_u(α1) R_v(α2) R_u(α3) (x - c_f) + c_m + t`

`R_a(α)`: a right-handed turn by `α` about the axis `a`. `v`: the fixed image's second principal axis, `u` = first × second: its principal axes are the eigenvectors of the intensity-weighted second moments about `c_f`, the first with the largest spread. (Their signs are free: the angles are not symmetric about 0, so another sign gives another list, as good as this one.) **(observed**: with a step of no length ANTs' printed
values are the model's at these places.) MUST: turns about the centre, this many, this far. The order: FREE, except as 4.4 says.

### 4.3 What is compared
Mutual information in Mattes' form (`specs/antsRegistration.md`, 4.5: bins, windows, ranges, value), of the images **as they are**: nothing winsorized, matched or smoothed. The points: every `ceil(1/p)`-th voxel of the fixed image (`Regular`), or a part drawn by lot (`Random`), each moved by a normal deviate of a third of a voxel per axis, those outside the fixed mask dropped; `None`: every voxel's own centre. What must hold is the metric,
not the sample: FREE, and every voxel is the better choice (6.3). The range of the fixed image: of the values at the points; of the moving one: whole, or inside its mask.

### 4.4 Each start improved, and the best
From each start a short search with the transform's own parameters: conjugate gradients as in `specs/antsRegistration.md`, 4.5 (first step: the furthest corner moved by the gradient step in mm; at most 10 trials along each line), up to `n` iterations; the stop rule there (4.8) acts only after a full window, so in the pipelines' calls never. **The answer is the end with the smallest value**, of equals the first in the list
(`α1` slowest, then `α2`, `α3`, the shifts, the last axis fastest). A start whose search fails takes no part (ITK-19). ANTs follows the slope of an image smoothed by its largest voxel size: FREE. FREE: the search, and **which starts are searched at all** (6.3), as long as the answer is as good (7.2).

## 5. What is printed (`-v 1`; observed; MUST for the first lines and the last)

    Using the Mattes MI metric (number of bins = 32)
    Starting optimizer with 243 starting points
    Iteration/Total,MetricValue
    24/243,-0.429784                            the end value of every tenth part of the list
    Optimization complete. Best metric value: -0.481221

A clean room that searches only some starts prints a line for those it searched. `-c 0`: nothing is printed.

## 6. Speed

### 6.1 Where the time goes
<<TIMES>>

### 6.2 The goal
<<GOAL>>

### 6.3 Where a faster method is free
| Freedom | What was measured |
|---|---|
| **The value first at every start, the search only from the best few.** ANTs searches from all 243: 243 × 10 iterations, each a derivative and up to ten values | <<RANK>> |
| Every voxel in the mask instead of a moved sample; the same numbers, no lot, no seed | the spread of 7.3 comes from the sample alone |
| A voxel of the fixed image has its row in the table once for all; a turn walks the moving image in straight lines: the place along a row by adding, the eight corners by vector instructions | exact |
| The metric's table per thread over fixed pieces, added in one order | the same result on any number of threads |
| Gauss-Newton or quasi-Newton steps in place of conjugate gradients | FREE under 7.2 |

## 7. How a result is judged

### 7.1 The tool
`validation/investigations/ants-head-compare/` (open): `compare.py run ai-head-ds000228 --tag TAG --program '...'`, `compare.py table ai-head ai-bold --candidate TAG`. It measures for every run: the call's metric on every voxel at the start written (evaluated by ANTs' `antsRegistration`), where the brain's points go, and **where an affine registration from this start ends** (ANTs', 100 iterations on every voxel): "landed".
`command_line.py antsAI --candidate '...'`: section 8.5.

### 7.2 The rule
The start is worth what the registration after it makes of it. On every case of 7.3, beside every kept run of ANTs:
1. The metric on every voxel at the start no worse than ANTs' worst run by more than **0.002**.
2. The metric after landing no worse than ANTs' worst run by more than **0.0005**.
3. Landed within **1 mm** (mean over the brain) of one of ANTs' runs, or no further from them than they are from each other, or a better value after landing than all of them.
4. The same bits on 1, 4 and 8 threads. Memory at most 110 % of ANTs'. Speed: 6.2.

These limits were written with ANTs' own runs in view and before any clean room's result; **they do not change after one**.

### 7.3 ANTs' own spread **(observed)**
<<SPREAD>>

## 8. The rest of the program

### 8.1 The other transforms
`Rigid`: turn and shift; `Similarity`: one scale besides (starts at 1). In 2D one angle, the turn about `c_f`, two shifts. The shifts of `-g` move every kind of start (in ANTs not all: ANTS-52). `-c` above 0 with one of the two alignments: the alignment is written (ANTs writes an empty file: ANTS-53). A grid with fewer numbers than dimensions: an error (ANTS-55). A step of 0 or below that never reaches the end: an error (ANTs runs for ever).

### 8.2 The other metrics
`GC[f,m,1,sampling,fraction]` (the third value is not used): minus the squared correlation; `MI[f,m,bins,...]`: the smoothed joint histogram: both in `specs/antsRegistration.md`, 8.2 (ITK-18 corrected).

### 8.3 Principal axes (`-p 1`)
`a_1`, `a_2`: the fixed image's first and second principal axes (2D: the first alone), `b_1`, `b_2` the moving one's. The start is turned about `c_f` by the proper rotation `R` with the smallest `Σ_i |b_i - R a_i|²` (Wahba's problem, Kabsch's solution with the determinant kept at +1). An axis has no sign: ANTs takes what its eigensolver returns, so `R` may be half a turn away from the right one. FREE: try the four combinations of signs and keep
the one with the best metric (say so in a line on standard error); it replaces `A = 1` in 4.1, and the turns of 4.2 come before it: `y = R R_u R_v R_u (x - c_f) + c_m + t`.

### 8.4 Blobs (`-b [n,m]`, `n` at least 3, `m` = `n` without it; `-p` is then ignored)
1. **Blobs** of each image: the Laplacian of the image smoothed by Gaussians of 53 widths `σ_i = 2^((i-1)/10)` mm, `i = 0 .. 52`, times `σ²`; a voxel that is at least as large as its 80 neighbours in its own and the two next widths is a blob; the `n` largest are kept (ANTS-112). Radius `σ sqrt(D)`.
2. **Likeness** of a fixed and a moving blob (centre values above 1e-4): balls of 20 voxels around both, each turned so that the main directions of its gradient (the eigenvectors of the weighted sum of `∇I ∇Iᵀ`, `∇I` at 1 mm of smoothing, weights falling from 1 to 0.95) agree, every choice of signs that is a proper rotation tried and the best kept (ANTS-116); the correlation of the two balls, negative ones 0; a ball that leaves its image: 0.
3. **Pairs**: the largest likeness first, accepted when the moving radius is above 1 and the two radii differ by less than 0.25; both blobs then leave the list; until `m` pairs, or nothing above 0 (ANTS-111).
4. **Landmarks**: the pairs whose squared distances to at least 3 other pairs are the same in both images within 10 % (ANTS-110).
5. The affine (`Affine`; least squares, at least `D + 1` landmarks) or rigid map (else) that takes the fixed landmarks to the moving ones is the start; without landmarks an error (ANTS-114). It stands in place of 4.1's alignment, but the turns of 4.2 are then about the coordinate axes.

ANTs crashes here on more than one thread (ANTS-60). It serves two images of one head, not a head and a template (observed: no landmark on five heads). No pipeline uses it: the last thing to write.

### 8.5 Refusals **(observed**, `command_line.py antsAI --verbose`; ANTs says most only with `-v 1`, larmorx always: ANTS-45**)**
All with status 1 and nothing written.

| What is wrong | The message |
|---|---|
| no words | the short help on standard error |
| no `-d` | `Image dimensionality not specified.  See command line option --dimensionality` |
| `-d` without a value, `-d 5` | `Unrecognized dimensionality.  Please see help menu.` |
| no `-m`; fewer than two images | `Input metric not specified.`; `Fixed and/or moving images not specified.` |
| no `-t`, an unknown one | `Unrecognized transform option.` |
| an unknown metric (only when a search is made) | `ERROR: Unrecognized metric. ` |
| an unknown sampling | `Unrecognized sampling strategy.` |
| fewer than 3 blobs | `Please specify a greater number of blobs (>=3).` |
| an image that is not there | ` file <file> does not exist . ` (ANTs aborts) |
| an image whose sum is 0; no point in the mask | ANTs aborts; larmorx's message (`Fixed Sample point set is empty.`) |
| an unknown ending | ANTs aborts: `Could not create Transform IO object for writing file` |
| an unknown option | `ERROR:  Invalid flag provided nonsense`, `ERROR:  Invalid command line flags found! Aborting execution.` |
| a mask that is not there | not an error: the message of the file, and no mask |

### 8.6 The registered defects
ANTS-52 to -55, -58 to -60, -110 to -116, ITK-18 to -20, ITK-60: the register's entries are open. In the pipelines' calls none changes the result. A clean room gives larmorx's default; `reproduce` is the replica's.

### 8.7 Its relative, `antsAffineInitializer`
The T1w's normalisation starts with it when it gets no start: positional words `3 fixed moving out.mat [step=15] [part=0.1] [axes=0] [iterations=10] [fixed mask]`. The same method with: `Affine` always; Mattes with 32 bins on every tenth voxel; turns by **two** angles (about `u`, then `v`), the list one step longer at its end (`α ≤ π f + s`), no shifts; its searches start with a step of 0.1. ANTs runs 20 iterations whatever is asked
(ANTS-54), and lets each search start with the last one's step (ITK-21): by default the iterations asked for, each search on its own. Fewer than two words: the usage on standard error, status **0**. A clean room of `antsAI` holds all it needs; judged by 7.2 with niworkflows' call (`15 0.1 0 10` on the masked images).

## 9. How the mathematics was checked
The spec writer's model of 4.1 to 4.3, written from this text, beside ANTs on made images: five searches (affine with turns, with shifts, rigid, one mask, two masks): the number of starts the same; ANTs' value at ten to thirteen of the starts, left where they stand, met within 5e-7 (with a moving mask 2e-4: the mask's own edge); the value at the result written met in all six printed digits; the centres and shifts of the three alignments within 4e-7 mm.
