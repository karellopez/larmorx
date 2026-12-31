# `Atropos` (ANTs 2.6.5): program-level behaviour spec

**A program-level spec** (`docs/porting-guide.md`, "Program-level clean rooms for the heavy programs"), in the manner of `specs/antsRegistration.md`: first the
pipelines' one call (sections 1 to 7), then the rest of the program (section 8). Written by the spec writer from ANTs 2.6.5 with ITK 5.4.5, the papers and black-box runs;
never code or names of routines. What black-box runs confirmed is marked **(observed)**.

- **MUST**: the model, a default, or a detail measured to move the result: keep it. **FREE**: how it is computed.

**Whoever implements it must not open:** ANTs' and ITK's source, larmorx's ports of them (`crates/larmorx-ants`, `-registration`, `-transform`, `-interp`, `-image`), the findings
`docs/findings/ants-*.md`, `itk-*.md`, `freesurfer-ants-*.md`, the replica's permanent cases, every folder `validation/investigations/ants-*-spec-check/`. Open: this file, ANTs' own help, the papers, ANTs'
programs as black boxes (`<workspace>/oracles/ants-2.6.5/bin`), the comparison tools of section 7. **Our library**: `larmorx-io` (reading and writing images) is called; everything of sections 4 and 8 is written new.

**Papers.** Avants BB, Tustison NJ, Wu J, Cook PA, Gee JC (2011), *An open source multivariate framework for n-tissue segmentation with evaluation on public data*, Neuroinformatics 9:381-400. Besag J (1986), *On the statistical
analysis of dirty pictures*, J R Stat Soc B 48:259-302 (the sweeps). Awate SP, Tasdizen T, Foster N, Whitaker RT (2006), *Adaptive Markov modeling for mutual-information-based, unsupervised MRI brain-tissue classification*, Med Image Anal 10:726-739 (Parzen windows).

**Status (the spec writer's relay 2, 2026-12-31).** The pipelines' call (1 to 7): READY and proven by a model. 8 (the other starts, models, priors, partial volumes, outliers): READY as mathematics, not checked by a model.

## 1. What is called

One call, in the brain extraction (`brain.py`; niworkflows' `init_atropos_wf`), once per participant:

`Atropos -d 3 -a <head, first bias correction> -x <mask> -i KMeans[3] -k Gaussian -m [0.1,1x1x1] -c [3,0] -r 0 -o [labels,POSTERIOR_%02d]`

- The mask: the template's brain laid on the head, grown by two voxels, its largest piece: 0.8 to 2.5 million voxels of a T1w of about 1 mm.
- The classes come out in the order of their brightness: 1 fluid, 2 grey, 3 white matter.
- What is used of it: the labels (cleaned, they become the brain mask) and the third posterior (the final bias correction's weight). No smooth intensity, no prior.

## 2. The command line of this call

| Option | Value | Default |
|---|---|---|
| `-d`, `--image-dimensionality` | 2, 3 or 4 | the first image's own (ANTs then reads every image as 3D: ANTS-99) |
| `-a`, `--intensity-image` | file, or `[file,smoothing]`; once per channel | needed |
| `-x`, `--mask-image` | file, read as whole numbers (0.6 is 0); inside where it is not 0 | needed |
| `-i`, `--initialization` | `KMeans[K]`, `KMeans[K,c1xc2x...]`; the others: 8.1. Names in any case; `K` below 2 counts as 2 (observed) | needed |
| `-k`, `--likelihood-model` | `Gaussian`; the others: 8.2 | `Gaussian` |
| `-m`, `--mrf` | `[β,radius]`; radius `1` or `1x1x1`; an image's name in place of `β`: a weight per voxel | `[0.3,1]` |
| `-c`, `--convergence` | `n` or `[n,threshold]` | `[5,0.001]` |
| `-g`, `--icm` | `[sweeps on 0/1, most sweeps, code image]`; ANTs stops at this documented form and wants `1[1,n]`: both are read (ANTS-102) | `[1,1]` |
| `-r`, `--use-random-seed` | 0: ANTs' fixed seed; 1: the clock | 1; larmorx never reads the clock |
| `-o`, `--output` | file, or `[labels,posteriors,likelihoods,distances,smoothed]`, the last four with a `%02d` for the class (without one every class overwrites the same file) | none: nothing is written, status 0 (observed) |
| `-v`; `-h`, `--help`; `--version` | | 0 |

Brackets as words of their own, blanks after commas and the thread count: as in `specs/antsRegistration.md`, section 2. The result does not depend on the thread count, in ANTs either (observed).

## 3. The files
**In**: read as 32-bit floats; all images and the mask on one grid (origin and spacing within 1e-6 of the first spacing, directions within 1e-6), else refused. **Out**: labels as 32-bit unsigned whole numbers, 0 outside the mask; posteriors
(and the others) as 32-bit floats, 0 outside; the mask's geometry.

## 4. The method

`x_v` the intensity of voxel `v` of the mask `Ω`, `N` voxels, classes `k = 1..K`, `ℓ_v` the label.

### 4.1 The start: k-means
1. Centres at `m + (M - m)(k - 1/2)/K`, `m`, `M` the range of `x` in `Ω` (or the given ones).
2. Lloyd's iterations: each value to its nearest centre, each centre to the mean of its values, until nothing moves, at most 200. A centre without values stays.
3. Centres sorted upwards; `ℓ_v` = the nearest one (of equals the lower).

MUST: the result, the fixed point of Lloyd's iterations from these centres. (ANTs leaves some values out of its means: ITK-50, corrected; 1 to 25 voxels of a head.) FREE: how. Sorted values with their running sums give every iteration for two searches.

### 4.2 The model
Per class a Gaussian. First from the start's labels: mean and variance (divisor `n - 1`) of the class's values. Later, with weights `p_v(k)` (4.4) over all of `Ω`:
`μ_k = Σ p x / Σ p`, `σ²_k = Σ p (x - μ_k)² / (Σ p - Σ p²/Σ p)`. MUST.

`L_v(k) = exp(-(x_v - μ_k)²/(2 σ²_k)) / sqrt(2π σ²_k)`.

A variance below 1e-6 is a refusal (section 8.6); so is a class that no voxel wins.

### 4.3 The neighbours
`E_v(k) = Σ_u [ℓ_u = k] / |u - v|` over the voxels `u` in the box of the radius around `v` (26 for `1x1x1`), without `v`, `|u - v|` in **millimetres**; voxels outside the image or the mask (label 0) count for no class.
`M_v(k) = exp(β E_v(k)) / Σ_j exp(β E_v(j))`. MUST. (`β = 0`: `M = 1`.)

### 4.4 The posterior
`q_v(k) = max(L_v(k), 1e-10) · max(M_v(k), 1e-10)`, `p_v(k) = q_v(k)/Σ_j q_v(j)`. MUST, the floors included: they decide what happens to voxels far from every class (all likelihoods at the floor: the neighbours alone decide). The classes' sizes do **not** enter (they would only through priors: 8.3).

### 4.5 One iteration
1. **Sweeps** (`-g` on; one by default): the voxels of `Ω` are visited in groups; no two voxels of a group lie in each other's box. Each takes the class of its largest `q`, with its neighbours' labels **as they are at that moment** and the last model. The sweep's value is the sum of the
   winners' `p`. More sweeps are made while the value grows, up to the number asked for.
2. **All posteriors** `p_v(k)` from the labels after the sweeps and the same model.
3. `ℓ_v` = the class of the largest posterior (of equals the class with fewer voxels before).
4. **The model** again from the posteriors (4.2).
5. The iteration's **value**: the last sweep's sum over `N`; without sweeps the mean of the largest posteriors of step 2. When it is less than `threshold` above the last iteration's, stop; else until the iterations are used up. (With `[3,0]` all three are made unless the value falls.)

The groups: ANTs numbers them greedily (up to 13 for a box of 27 in a brain mask) and visits them in a random order. **Any fixed order is FREE**: with the eight groups "x, y, z even or odd" the spec writer's model gave ANTs' own labels in every small case; on whole heads see 7.3.

### 4.6 What is written
**The labels of step 3 of the last iteration.** **The posteriors are computed once more** after it: step 2 with those labels and the model of step 4. So they are not quite the ones the labels were taken from. MUST.

## 5. What is printed
Without `-v 1` nothing. With it (observed; MUST): a blank line, `Running Atropos for 3-dimensional images.`, a blank line, `Progress:`, before each iteration `  Iteration 0 (of 3): posterior probability = 0 (annealing temperature = 1)` (the number of iterations done, the last value, six digits; a wide enough threshold leaves lines out at the end), a blank line, `Writing output:`,
`  Writing posterior image (class 1)` for each, and at the end `Elapsed time: 0.0182869`. ANTs also prints its settings and, worth keeping, each class: `    Tissue class 1: proportion = 0.566704` (the mean posterior) and `        mean = [6.875558624349497], covariance = [434.222]`; the rest of its objects: FREE to leave out.

## 6. Speed

### 6.1 Where the time goes
The whole call, seconds, on a quiet machine (2026-12-31, one run at a time; the port started through Python, about 0.2 s of it):

| | Voxels in the mask | ANTs, 1, 4, 8 threads | larmorx's port, 1, 4, 8 threads |
|---|---:|---|---|
| `atropos-ds000228` | 1,190,000 | 8.0, 6.1, 5.8 | 3.0, 1.6, 1.4 |
| `atropos-ds004884` | 1,600,000 | 12.7, 9.6, 9.2 | 4.5, 2.7, 2.2 |
| `ds000005`, `ds002422` (4 threads) | 796,000; 1,726,000 | 4.3; 9.6 | 1.2; 2.4 |

One iteration in place of three (`ds004884`): ANTs 9.7 s on one thread and 7.9 on 4, the port 3.4 and 2.3: **more than half of the call is not the iterations** but the k-means on a tree of all voxels, reading and writing. Largest memory: ANTs 0.44 to 0.86 GiB, the port 0.33 to 0.39.

### 6.2 The goal
**At most half of the port's time** at 1, 4 and 8 threads: under a second for a head on 4 threads. With sorted values the k-means costs a few hundredths of a second, an iteration some 26 additions, three Gaussians and a few tables per voxel; reading and writing five files is then most of it. (In a whole run of larmorprepx this is one to two seconds.)

### 6.3 Where a faster method is free
| Freedom | What it gives |
|---|---|
| **k-means on sorted values**: sort once (or a radix sort on threads), running sums in double; an iteration is `K - 1` searches | exact; ANTs builds a tree over the voxels and walks it up to 200 times |
| `E_v(k)` for all classes in one pass over the 26 neighbours; ANTs passes over them once per class and once more for the sweep | exact |
| For equal voxel sizes only a few distances occur: three counts per class (6 faces, 12 edges, 8 corners) and small tables of `exp(β n/d)` in place of exponentials | exact but for rounding |
| Rows of the mask only, eight colours, each a row with step 2: vector instructions and threads without a word between them | the order of the visits: FREE |
| The three Gaussians per voxel once per iteration (steps 1 and 2 use the same model) | exact |
| `ln q` in place of `q` for the largest: no exponential in the sweep at all; the floors as limits on `ln L`, `ln M` | exact, except that the sweep's value needs `p` where it is printed or tested; with one sweep and threshold 0 it is still tested once per iteration |
| Sums for the model in double over fixed pieces, combined in one order | the same on any thread count |

## 7. How a result is judged

### 7.1 The tool
`validation/investigations/ants-head-compare/` (open): `compare.py run atropos-ds000228 --tag TAG --program '...'`, `compare.py table atropos --candidate TAG`; `command_line.py Atropos --candidate '...'` for section 8.6.

### 7.2 The rule
Beside every kept run of ANTs, on every head of 7.3:
1. Each class's overlap (Dice) with ANTs' labels at least **0.998** with every run.
2. The mean difference of the posteriors at most **5e-4** with every run. (The largest single difference is reported, not judged: one voxel at the border of two basins.)
3. Without sweeps (`-g 0` in place of the default; `compare.py run ... --edit` or a small image) nothing is drawn: every label the same as ANTs', the posteriors within 1e-5. This, not 1 and 2, shows a mistake.
4. The same bits on 1, 4 and 8 threads. Memory at most 110 % of ANTs'. Speed: 6.2.

These limits were written with ANTs' own runs in view (7.3: the furthest pair 0.9982 and 3.6e-4) and before any clean room's result; **they do not change after one**.

### 7.3 ANTs' own spread **(observed)**
ANTs gives the same files on 1, 4 and 8 threads, and with the image changed by a millionth the same labels: only the order of the sweeps moves it. Runs with the fixed seed and three with the clock's; least and average of the pairs that differ in the order.

| Case | Labels that differ: average, most | Overlap, least: fluid, grey, white | Posteriors, mean difference: average, most | Largest single difference | The model of section 4 with eight fixed groups, beside the fixed seed |
|---|---|---|---|---:|---|
| `atropos-ds000005` | 305, 372 | 0.99934, 0.99943, 0.99977 | 0.98e-4, 1.2e-4 | 0.19 | 312 labels, 1.0e-4 |
| `atropos-ds000228` | 542, 627 | 0.99865, 0.99954, 0.99968 | 1.2e-4, 1.3e-4 | 0.35 | 544, 1.2e-4 |
| `atropos-ds002422` | 1,419, 1,612 | 0.99976, 0.99841, 0.99913 | 2.5e-4, 2.8e-4 | 0.31 | 1,427, 2.5e-4 |
| `atropos-ds004884` | 1,705, 2,040 | 0.99916, 0.99823, 0.99888 | 3.1e-4, 3.6e-4 | 0.42 | 1,618, 3.0e-4 |

**A fixed order is one more of ANTs' own runs**: as far from them as they are from each other. The port with `reproduce` gives the fixed seed's labels, every one.

## 8. The rest of the program
Everything here must be there before the clean room is called complete; nothing of it stands in the way of larmorprepx.

### 8.1 The other starts
| `-i` | What it does |
|---|---|
| `Random[K]` | a label for every voxel of the mask by lot (any generator, repeatable) |
| `Otsu[K]` | the `K - 1` thresholds that make the variance between the classes largest, on a histogram of 200 bins over the first image's range in the mask; each threshold is the upper edge of its bin; a value below the first: 1, between two: the class between, above the last: `K` |
| `KMeans` with several images | first as 4.1 on the first image; then k-means on all channels together (Euclidean distance) from the classes' mean vectors, its labels kept (ANTS-90) |
| `PriorProbabilityImages[K,series or vector image,w(,t)]` | `prior%02d.nii.gz`, numbered from 1, or one image of `K` components. Where the largest prior is at most `t` or their sum is 0: no label and priors 0; elsewhere the priors divided by their sum, the label the largest one (of equals by lot). The first model: each class's voxels weighted with their prior |
| `PriorLabelImage[K,labels,w]` | the labels inside the mask; voxels without one get theirs in the first iteration |

### 8.2 The other likelihood models (`-k`), each estimated per class from all channels `x` (a vector of `m`) with the weights `p`
- **`Gaussian`, several channels**: mean vector, full covariance with the same divisor as 4.2; `L = (2π)^{-m/2} |Σ|^{-1/2} exp(-½ (x-μ)ᵀ Σ⁻¹ (x-μ))`. `|Σ|` below 1e-6: a refusal.
- **`HistogramParzenWindows[σ,bins]`** (1, 32): per channel a histogram of the values with bin width `h = (max - min)/(bins - 1)` and `3σ` bins more on each side, each value shared linearly between its two bins, weighted; smoothed by a discrete Gaussian of variance `σ²` bins (tails cut at an error of 0.01), divided by its sum, read by an
  interpolating cubic B-spline; 0 outside. `L` = the product over the channels.
- **`ManifoldParzenWindows[σ_r,k_e,k_c,σ_k]`** (1, 50, 0, 1): a Gaussian on every sample; `L(x)` = the sum over the `k_e` nearest samples of weight times Gaussian, divided by all weights' sum. Covariance: `σ_r · 1` with `k_c = 0`; else from the sample's `k_c` nearest neighbours `y`, `Σ κ (y - x)(y - x)ᵀ/Σ κ + σ_r² · 1`, `κ` the Gaussian of variance `σ_k` at `y`. (ANTS-95, ANTS-104.)
- **`LogEuclideanGaussian`**: the channels are the upper triangle of a symmetric matrix `D` (xx, xy, xz, yy, yz, zz; 6 images in 3D, 3 in 2D). `log D` by its eigenvalues (0 for those not above 0). Mean: `exp` of the weighted mean of the logarithms. `d(D)` = the root of the sum of squares of `log D - log mean`. `s` = the weighted mean of `d²` (**ANTs divides by the number of
  voxels instead of the weights' sum**: its `s` is too small by the class's share: new, ANTS-240). `L = exp(-d²/(2s))/sqrt(2π s)`.
- **`JointShapeAndOrientationProbability[σ_s,b_s,σ_o,b_o]`** (2, 64, 1, 32), 3D: matrices as above, eigenvalues `λ1 ≥ λ2 ≥ λ3`. Two histograms of the class: `(λ1/(max λ1 - min λ1), λ2/(max λ2 - min λ2))`, cut to [0, 1], on `b_s × b_s` bins; the direction of the first eigenvector, turned to x ≥ 0, as `(arccos z/π, (arctan(y/x) + π/2)/π)` on `b_o × b_o` bins, the first going round.
  Each voxel counts 1 in its nearest bin, smoothed with variances `σ_s²`, `σ_o²`, divided by the sum, read by the cubic B-spline. `L` = their product (ANTS-103). Not weighted.

### 8.3 Priors
With prior images `P_v(k)` is the prior (divided by the sum, 8.1), `π_k` the classes' proportions (`-p [1]`: the mean posterior of the last iteration, at first the share of the voxels; `-p [0]`: `1/K`) and `S_v(k) = π_k P_v(k) / Σ_j π_j P_v(j)` where that sum exceeds `t`, else the distance prior `D_v(k)`. **With a label image** there is no `P`:
`S_v(k) = D_v(k)` everywhere. Every factor below has the floor 1e-10. The formulations (`-p Name[proportions,T0,rate,Tmin]`, defaults 1, 1, 1, 0.1), `w` the prior weight:

| | `q_v(k)` |
|---|---|
| `Socrates` | `S^w (L M)^(1-w)` |
| `Plato` | the same; 1 where the voxel's prior label is `k` or its prior is 1 |
| `Aristotle` | `(S D)^w (L M)^(1-w)` |
| `Sigmoid` | `L M / (1 + exp(-w (S - 1/K)))` |

In the sweeps `P_v(k)` (with a label image 1) stands in place of `S`, and 1 in place of `D`. **Annealing**, only when `T0` is not 1: `q ← q^(1/T)`, `T = max(T0 · rate^i, Tmin)`, `i` the iterations done. An unknown name: an error (ANTs takes Socrates: ANTS-101).

**`D_v(k)`, the distance prior.** Distance `δ` in mm of every voxel from the border of the region with prior label `k` (from prior images: the label of the largest), negative inside: along the mask (`-e 0`: the arrival time of a front with speed 1 inside the mask that starts from the region's border voxels) or straight (`-e 1`). With `-l k[λ,b]` (or `-l [λ,b]` for all; 0 and 1 without): `λ = 0`: `b`
inside and on the border, 0 outside; else `b exp(-λ δ)` outside, inside `1 - (1 - b)(δ_max - |δ|)/δ_max`, `δ_max` the deepest voxel's. Then divided by the sum over the classes, 0 where that is at most `t`.

**Smoothing** (`-a [image,s]`, `s > 0`, with priors only): for class `k` the intensities where its prior is at least 0.5 are fitted by a B-spline surface (`-b [levels,mesh,order]`: 6, 1, 3; the fit of `specs/N4BiasFieldCorrection.md`, 4.4, weighted by the prior, level after level on the rest with halved spans), and in `L_v(k)` `x` is replaced by `(1 - s) x + s · surface`. Each image its own `s` (ANTS-93).

### 8.4 Partial volumes
`-s 1x2`, repeatable: a class for voxels that hold two tissues, numbered after the `K` tissues in the order given. In 4.3 the sum gets a sign: with `c(k, j)` = 2 for the same label, 1 for two labels of one set (the mixed class is a member of its own set: ANTS-106), else -1: `E_v(k) = Σ_u c(k, ℓ_u)/|u - v|`.
Only with `--use-partial-volume-likelihoods 1` are there voxels of such classes: Gaussian with mean `(μ_a + μ_b)/2` and variance `(μ_a - μ_b)²/12` per channel, from its two tissues' means at each iteration (ANTS-96), at first with proportion 0. **Without it `-s` changes nothing** (observed), although ANTs' help promises the signs above for the tissues
(new, ANTS-241: kept until it is measured whether they help; larmorx says that the option has no effect).

### 8.5 Outliers (`-w`)
Before a model is estimated from the posteriors, each channel's values are drawn in: **`BoxPlot[l,u,f]`** (0.25, 0.75, 1.5): with the quantiles `a`, `b` at `l`, `u`, values outside `[a - f(b - a), b + f(b - a)]` are outliers; they are set to the same bounds computed anew without them. **`GrubbsRosner[α,ω]`** (0.05, 0.10): the value furthest from the mean is an outlier while its
distance in standard deviations exceeds Grubbs' critical value for `n` values at `α`; it is taken out, mean and variance corrected, and so on while more than 6 remain; the outliers become `mean ± t · sd`, `t` Student's quantile at `1 - ω/2`. (ANTS-94, ANTS-107, ITK-51: in ANTs neither does what it says.)

`-u 1` (less memory): the same results. `-g`'s third value: the groups' image.

### 8.6 Refusals **(observed**, `command_line.py Atropos --verbose`; ANTs says most of them only with `-v 1`, larmorx always: ANTS-45**)**
All with status 1 and nothing written.

| What is wrong | The message |
|---|---|
| no words | the short help on standard error |
| no `-i` (also without `-v`) | `No initialization option specified.` |
| `-i KMeans` without a number | `Incorrect initialization option specification.` and the option's help |
| an unknown start; an unknown model | `Unrecognized initialization strategy request.`; `Unrecognized likelihood model request.` |
| centres that are not `K` | `The cluster center vector size does not equal the specified number of classes.` |
| no `-x`; no `-a` | `An image mask is required.  Specify a mask image with the -x option.`; `No input images were specified.  Specify an input image with the -a option.` |
| an image, a mask that is not there | `Input intensity image could not be read.`, `Input mask image could not be read.`, each with ` file <file> does not exist . ` |
| another grid | `Inputs do not occupy the same physical space!` |
| a radius of two numbers in 3D | `MRF radius size needs to be equal to the image dimension.` |
| annealing | `Annealing temperature must be positive.`; `Annealing rate must be in the range [0, 1].` |
| the tensor models with another number of images | ` Expect images in upper triangular order `, ` xx xy xz yy yz zz `, `Incorrect number of intensity images specified.` |
| an empty mask | `Attempting to compute bounds of a sample list containing no measurement vectors` |
| a class of one intensity | `Covariance is singular (determinant = 0 < 1.0e-6)` |
| a class nobody wins | `Updating the class labeling resulted in 2 non-zero label sets but 3 is requested.` |
| an unknown option | `ERROR:  Invalid flag provided nonsense`, `ERROR:  Invalid command line flags found! Aborting execution.` |

### 8.7 The registered defects
ITK-50 (4.1), ITK-51 (8.5), ANTS-90 to ANTS-107 (the register's entries are open: what ANTs does, and larmorx's default), **new: ANTS-240** (8.2, `LogEuclideanGaussian`) and **ANTS-241** (8.4). In the pipelines' call only ITK-50 is met. A clean room gives the default column; `reproduce` is the replica's.

## 9. How the mathematics was checked
The spec writer's model of section 4, written from this text, beside ANTs on made images of 32 × 30 × 26 voxels: four calls without sweeps (nothing is drawn there), three with one or five sweeps in the model's own fixed order: every label the same in all seven, the posteriors within 2e-7 (single precision's last digit), once 4e-6.
On fMRIPrep's four recorded calls: 7.3's last column.
