# `antsRegistration` (ANTs 2.6.5): program-level behaviour spec

**A program-level spec** (`docs/porting-guide.md`, "Program-level clean rooms for the heavy programs"): what the
program reads, the quantity each stage makes as good as it can, the schedule, what it writes and how a result is
judged. It is written in the order of use: first what fMRIPrep and larmorprepx call (sections 1 to 7), then the rest of
the program (section 8). Written by the spec writer from ANTs 2.6.5 with ITK 5.4.5, the papers and black-box runs;
mathematics, conventions, messages and numbers, never code or names of routines. What black-box runs confirmed is
marked **(observed)**.

- **MUST**: the model, a default, or a detail measured to move the result: keep it.
- **FREE**: how it is computed. Section 6.3 says what each freedom is worth and what was measured when it was used.

**Whoever implements it must not open:** ANTs' and ITK's source (`<workspace>/tags/ANTs-*`, `ITK-*`, the clones `ANTs/`
and `ITK/`), larmorx's ports of them (`crates/larmorx-ants`, `-registration`, `-transform`, `-interp`, `-image`), the findings
`docs/findings/ants-*.md` and `itk-*.md`, the replica's permanent cases, every folder `validation/investigations/ants-*-spec-check/`
(models written from ANTs' source, and a profiler that prints its names). Open: this file, ANTs' own help (`antsRegistration --help`), the papers, ANTs' programs as
black boxes (`<workspace>/oracles/ants-2.6.5/bin`), and the comparison tool of section 7.

**Papers.** Avants BB, Epstein CL, Grossman M, Gee JC (2008), *Symmetric diffeomorphic image registration with
cross-correlation*, Med Image Anal 12:26-41 (SyN). Avants BB, Tustison NJ, Song G, et al. (2011), *A reproducible
evaluation of ANTs similarity metric performance in brain image registration*, NeuroImage 54:2033-2044. Avants BB,
Tustison NJ, Stauffer M, et al. (2014), *The Insight ToolKit image registration framework*, Front Neuroinform 8:44
(both images sampled on a third, "virtual" grid). Mattes D, Haynor DR, Vesselle H, et al. (2003), *PET-CT image registration in the chest
using free-form deformations*, IEEE TMI 22:120-128, and Thévenaz P, Unser M (2000), *Optimization of mutual information
for multiresolution image registration*, IEEE TIP 9:2083-2099 (mutual information with B-spline windows). Nyúl LG, Udupa JK,
Zhang X (2000), *New variants of a method of MRI scale standardization*, IEEE TMI 19:143-150 (the histogram match).
Chen M, Lu W, Chen Q, et al. (2008), *A simple fixed-point approach to invert a deformation field*, Med Phys 35:81-88. Lindeberg T (1990), *Scale-space for discrete signals*, IEEE PAMI
12:234-254 (the discrete Gaussian). Lee S, Wolberg G, Shin SY (1997), *Scattered data interpolation with multilevel
B-splines*, IEEE TVCG 3:228-244 (the stop rule's fit).

**Status (the spec writer's relay 1, 2026-12-30).**

| Part | State |
|---|---|
| 1 What is called | READY |
| 2 The command line of these calls, 3 The files | READY for these calls |
| 4 The method: preparation, linear stages, SyN with CC and Mattes, masks, outputs | READY |
| 5 What is printed | READY for these calls |
| 6 Where the time goes, where a faster method is free | READY |
| 7 How it is judged, ANTs' own spread | READY, the limits fixed 2026-12-31 (relay 2) |
| 8 The rest of the program | the list, the options and the defects; the other metrics' and transforms' mathematics: not yet |

## 1. What is called

`T1w`: the participant's head; every call is three-dimensional. "vox" after a smoothing list: sigmas in voxels.

| | Normalisation | Brain extraction | BOLD mask | Way to the field map | T1w to EPI (no field map) | Distortion from the T1w |
|---|---|---|---|---|---|---|
| Case in section 7's tool | `norm-*` | `brain-*` | `bold-*` | `fmap-*` | `epi-*` | `sdc-*` |
| Fixed image | template (MNI152NLin2009cAsym, 1 mm, 193 × 229 × 193), brain only | template (OASIS30ANTs, 1 mm, 216 × 291 × 256), whole head | template's BOLD reference, 2 mm | the field map's magnitude | T1w brain | T1w moved to the EPI; and its gradient-like twin |
| Moving image | T1w, brain only, 0 outside | T1w, whole head | the run's reference | the run's reference | EPI reference | EPI reference; and its twin |
| Start (`-r`) | a file (affine) | a file (affine) | a file (affine or rigid) | the centres of mass (`[f,m,1]`) | the centres of mass | none |
| Precision | `--float 1` | `--float 1` | double | double | double | double |
| Winsorizing | 0.005, 0.995 | 0.025, 0.975 | 0.05, 0.98 | 0.001, 0.999 | 0.001, 0.998 | 0.001, 0.998 |
| Histogram matching | yes | yes | yes | yes | yes | yes |
| Masks | none; with a lesion: fixed all 1, moving 1 outside the lesion | fixed only | none | both | fixed; both in stage 2 | fixed; both in stage 2 |
| **Stage 1** | Rigid[0.05] | Rigid[0.1] | Affine[0.1] | Rigid[0.1] | Rigid[2] | SyN[0.8,6,10] |
| metric | Mattes, 56 bins, Regular 0.25 | Mattes, 32, Regular 0.25 | Mattes, 64, Random 0.2 | Mattes, 32, Random 0.25 | Mattes, 32, Regular 1 | Mattes 48 × 0.9 + Mattes 48 × 0.1 (the twins), Random 0.8 |
| iterations | 100×100 | 1000×500×250×100 | 200 | 50 | 1000×0 | 200×100 |
| stop: threshold, window | 1e-6, 20 | 1e-8, 10 | 1e-9, 10 | 1e-7, 5 | 1e-6, 10 | 1e-6, 5 |
| shrink; smoothing | 2×1; 2×1 vox | 8×4×2×1; 4×2×1×0 vox | 2; 2 mm | 2; 8 mm | 4×1; 6×0 mm | 1×1; 2×0 vox |
| **Stage 2** | Affine[0.08], the same metric | Affine[0.1], all as stage 1 | | Rigid[0.1], Random 0.5 | Affine[1], Random 0.4 | SyN[0.8,2,0.5], Mattes 48 × 0.8 + × 0.2, every voxel |
| iterations; stop | 100×100; 1e-6, 20 | | | 20; 1e-8, 3 | 250×100; 1e-7, 5 | 10; 1e-8, 2 |
| shrink; smoothing | 2×1; 1×0 vox | | | 1; 2 mm | 2×1; 2×1 vox | 1; 0 vox |
| **Stage 3** | SyN[0.1,3,0], CC radius 4 | SyN[0.1,3,0], CC radius 4 on two pairs × 0.5 each (the heads; their Laplacians) | | | | |
| iterations; stop | 100×70×50×20; 1e-6, 10 | 50×10×0; 1e-9, 15 | | | | |
| shrink; smoothing | 8×4×2×1; 3×2×1×0 vox | 4×2×1; 2×1×0 vox | | | | |
| `-g` | | | | | | 1 along the phase encoding, 0.1 across (both stages) |
| Written | `Composite.h5`, `InverseComposite.h5`, the warped image (Lanczos) | `0GenericAffine.mat`, `1Warp.nii.gz`, `1InverseWarp.nii.gz`, the warped image (Lanczos) | `0GenericAffine.mat` | `0GenericAffine.mat` | `0GenericAffine.mat` | `0Warp.nii.gz`, `0InverseWarp.nii.gz` |

- `compare.py words CASE` (section 7) prints each call's exact words. The settings come from niworkflows' and sdcflows' data
  files; larmorprepx keeps the same (`python/larmorx/pipelines/larmorprepx/data/`, `anatomy.py`, `brain.py`, `bold.py`; `lx.sdcflows`).
- When the normalisation fails, two more settings files are tried: Rigid and Affine as above with Mattes at 0.3, then SyN with **Mattes and CC
  together** (weights 0.5, 0.5; 100×30×20 iterations, shrink 4×2×1, smoothing 1×0.5×0 vox, threshold **-0.01**, window 5: a negative
  threshold, which only a metric that rises by that much meets).
- **Only the transforms are used.** Both pipelines delete the warped image of the normalisation and of the brain extraction, but the call asks
  for it, so it MUST be written. (larmorprepx may leave it out of the call: section 6.3.)

**What it costs today** (section 6.1): in fMRIPrep's recorded runs of four heads with one participant's anatomy at a time, the normalisation took
3,250 to 4,360 s with one thread, 1,660 to 2,240 s with two, 710 to 980 s with eight; the brain extraction 1,110 to 1,310, 640 to 710 and 210 to 280 s.

## 2. The command line of these calls

The long option names and the short ones are the same options (`-d --dimensionality`, `-o --output`, `-r --initial-moving-transform`,
`-t --transform`, `-m --metric`, `-c --convergence`, `-f --shrink-factors`, `-s --smoothing-sigmas`, `-x --masks`, `-g --restrict-deformation`,
`-w --winsorize-image-intensities`, `-u --use-histogram-matching`, `-z --collapse-output-transforms`, `-a --write-composite-transform`,
`-i --initialize-transforms-per-stage`, `-n --interpolation`, `-v --verbose`, `--float`, `--random-seed`).

- **A value** is a name, or a name with a bracketed list: `Mattes[fixed,moving,1,56,Regular,0.25]`. nipype writes the brackets as words of their own and
  puts blanks after the commas (`Mattes[ fixed.nii.gz, moving.nii.gz, 1, 56, Regular, 0.25 ]`): both forms MUST be read alike. An omitted list position keeps its default.
- **Stages** are the `-t` options in their order. `-c`, `-f` and `-s` are given once per `-t`; the `-m`, `-x` and `-g` of a stage are those between its `-t` and the
  next one. A stage's `-x` counts for that stage alone when every stage has one; with **fewer** `-x` than stages the program refuses (section 8.3).
- **Lists**: `100x70x50x20`; one sigma for all levels may be given once. `-s 2x1vox` in voxels, `-s 8mm` in millimetres, no unit: voxels.
- **Defaults**: weight 1; Mattes 32 bins, CC radius 4; sampling `None`, percentage 1; threshold 1e-6, window 10 (a window below 2 is refused); SyN update variance 3, total variance 0; `-u` 0 (the calls give 1), `-z` 1, `-a` 0, `-n Linear`, `--float` 0, `-v` 0.
- **`-r`**: a transform file; `[file,0]` the same, `[file,1]` its inverse; `[fixed,moving,k]` a translation that lays the images on each other: `k` 0 their geometric
  centres, 1 their centres of mass (intensities as weights), 2 their origins. Several `-r`: the last one given is applied first to a point.
- **The seed**: `--random-seed`, else the environment's `ANTS_RANDOM_SEED` (fMRIPrep: 50495), else ANTs takes the clock and larmorx a fixed 121212. A clean room's
  result may depend on the seed only through its sampling; if it samples no voxels at random the seed changes nothing (FREE).
- **Threads**: `ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS`, `NSLOTS` before it when set; larmorx's `--n-threads` wins. **The result MUST NOT depend on the thread count** (ANTs' does, by up to section 7.3's spread).
- **Exit status** 0 when every file was written, 1 for every refusal and failure.

## 3. The files

**Images in.** NIfTI-1 (`.nii`, `.nii.gz`) of any stored type and scaling; other formats: section 8. Everything is computed in physical coordinates **in millimetres, LPS** (x to the
left, y to the back, z up: NIfTI's first two world axes with their signs changed). A voxel index `i` lies at `x = o + R diag(s) i`: `o` the origin, `s` the spacing (positive), `R` the
direction cosines, from the sform when its code is set and it is a rotation with spacings (not sheared) and either the qform code is 0, the sform code is 1, or both agree; else from the
qform. Non-finite values are read as 0. A mask is inside where its nearest voxel is not 0.

**What a transform means.** A transform `T` takes a point of the **fixed** image's space to the point of the moving image it matches; the moving image is laid on the fixed one by reading
it at `T(x)`. "Forward" files hold `T`, "inverse" files its inverse.

**Transform files out (observed).** With one or more linear stages and then SyN, `-z 1`:

- `<prefix>0GenericAffine.mat`: the start and every linear stage as **one** affine, `y = A (x - c) + c + t`: MATLAB level-4 file with two column vectors: `AffineTransform_double_3_3` (12 values: `A` by rows, then `t`)
  and `fixed` (the centre `c`). With `--float 1` the name is `AffineTransform_float_3_3` and both vectors are 32-bit floats. `c`: the last linear stage's centre (section 4.4).
- `<prefix>1Warp.nii.gz`, `<prefix>1InverseWarp.nii.gz`: the displacement `u(x) = φ(x) - x` in mm (LPS) on the **fixed** image's grid: a NIfTI-1 file of five dimensions `nx ny nz 1 3`, intent code 1007
  (vector), 32-bit floats with `--float 1`, else 64-bit, no scaling, units millimetres and seconds, qform and sform codes 1. A list of only linear stages has no field; a list of only SyN stages starts with `0Warp`.
- `-a 1`: `<prefix>Composite.h5` and `<prefix>InverseComposite.h5` in ITK's HDF5 form: datasets `/HDFVersion`, `/ITKVersion`, `/OSName`, `/OSVersion` (strings), and groups `/TransformGroup/0`, `/1`, `/2`: 0 holds only `TransformType` =
  `CompositeTransform_float_3_3` (or `_double_`); each other group `TransformType` (a string), `TransformFixedParameters` (64-bit) and `TransformParameters` (the file's precision; gzip level 5, chunks of
  1,048,576 values or the whole when it is shorter). The affine: as above. The field: `DisplacementFieldTransform_float_3_3`, fixed parameters size (3), origin (3), spacing (3), direction (9, by rows), parameters
  the vectors, x fastest, the three components of a voxel together. **Order**: a point goes through the **last** group first. `Composite.h5`: 1 the affine, 2 the field; `InverseComposite.h5`: 1 the inverse
  field, 2 the inverse affine (a new affine with the matrix `A⁻¹`, the same centre and the translation that belongs to it).
- The warped image (`-o [prefix,warped]`): the moving image **as given** (not prepared, section 4.2) read at `T(x)` for every voxel of the fixed image as given, by `-n`'s interpolation (`LanczosWindowedSinc`: a sinc windowed by Lanczos' window, three
  voxels each way), 0 outside; 32-bit floats with `--float 1`, else 64-bit. A third name: the fixed image laid on the moving one.
- **Our library** (decided 2026-12-30): `larmorx-io` reads and writes images, `.mat` and `.h5` files: it is called, its source is open. The interpolation of the warped images and everything of section 4 the clean room writes itself: `larmorx-interp`, `-image`, `-transform` and `-registration` are ports of ITK, closed and not called.

## 4. The method

`F` and `M` are the prepared fixed and moving images (4.2). A stage works on **levels**, from coarse to fine; a level has a grid `Ω`, on which both images are looked at.

### 4.1 Reading an image between voxels
Trilinear interpolation. A point is inside an image when its continuous index is at least -0.5 and below `n - 0.5` on every axis; within half a voxel of the edge the edge voxel's value goes on. A point outside is **not a valid point**: it takes
no part in a metric. Images read onto a grid (4.6) get 0 there.

### 4.2 Preparing the images (each metric's pair, the same in every stage: compute it once, FREE)
1. **Winsorizing.** The histogram of the whole image (background included): 256 equal bins from the smallest value to the largest plus a tenth of a bin. `lo`, `hi`: its quantiles at `-w`'s two fractions, linear inside a bin (without `-w`: 0 and 1).
   Values are clamped to `[lo, hi]` and mapped linearly to `[0, 1]`. MUST. (How the quantile is found: FREE; a brain on a background of zeros has `lo` = 0 or near it.)
2. **Histogram matching** (`-u 1`): the prepared moving image's values are changed so that its histogram looks like the prepared fixed image's. For each image take its mean `μ` over all voxels, its smallest and largest value, and, **of the voxels at or above the
   mean only**, the 12 quantiles at `j/13` (from a histogram of 256 bins between mean and maximum). The map takes `μ_M` to `μ_F`, quantile `j` to quantile `j`, maximum to maximum, linear between them; below the mean linear from (smallest, smallest) to (`μ_M`, `μ_F`). MUST.

The metrics' constants (4.5's and 4.7's `ε`) assume values in `[0, 1]`.

### 4.3 Levels
For a level with shrink factor `f` and smoothing `σ`:
- **The factor per axis.** The axis with the smallest spacing (the first of equals) gets `f`. Every other axis gets the factor `k` in `1..f` whose spacing `k s` is nearest to that axis's `f s_min` (of equals the smaller). For 1 mm voxels all are `f`. MUST.
- **The grid `Ω`**: from the stage's **first** metric's fixed image: `floor(n / k)` voxels per axis (at least 1), spacing `k s`, the same directions, and the **same centre** as the image. MUST.
- **Smoothing**: `F` and `M`, each on its own full grid, are convolved with a Gaussian of `σ` voxels (of that image, per axis) or `σ` mm; `σ` 0: none. ANTs uses a recursive approximation; its largest error on these images is 0.003 of the range (observed). Any Gaussian of that width is FREE, with one warning: the filter's far tails reach into the empty background, where CC still
  sees them (4.7's `ε`; double precision above all): the printed values differ by about 0.01 there. The edge value goes on outside.
- **No shrunken image exists in ANTs:** the smoothed full-size images are interpolated at the points of `Ω`. FREE as long as the values at those points are the same within interpolation error.

Each level starts from the result of the one before. A stage's levels with 0 iterations: section 8.4 (in these calls: `1000x0` and `50x10x0`: the last level is not run; the field is carried to its grid, 4.6).

### 4.4 The order of the transforms
Start `T0` (`-r`), then stages 1, 2, 3. While stage `k` runs, a fixed point `x` goes through the stage's own transform **first** and then backwards through the earlier ones: `T(x) = T0(T1(... T_k(x)))`. Each linear stage begins at the
identity about the centre `c` = the centre of the last linear transform before it (the start's; for `[f,m,1]` the fixed image's centre of mass, for `[f,m,0]` its middle). MUST (the centre only decides how a matrix is written and how the search is scaled: 4.5).

### 4.5 Linear stages with mutual information
**The transform.** Rigid: rotation about `c` and a translation. Affine: a full 3 × 3 matrix about `c` and a translation. `y = A (x - c) + c + t`. ANTs' rigid parameters are three angles (rotation `Rz Rx Ry`) and `t`; its affine's the nine matrix entries and `t`. Other coordinates of the same group: FREE.

**The points.** `Regular` with fraction `p`: every `ceil(1/p)`-th voxel of `Ω` counted along x, then y, then z, from the first. `Random`: `floor(N p)` voxels of `Ω` drawn with replacement. Then every point is moved by a normal deviate
of a third of the voxel's size on each axis, and points outside the fixed mask are dropped. The points are drawn once per level and stay. `None`: the voxels' own centres. **What must hold is the metric, not the sample** (6.3): FREE.

**The value** (Mattes' form). `n` bins per image, two of them on each side for the window. With `a`, `b` the smallest and largest value of `F` (with sampled points: of the voxels nearest to them; with `None`: of the whole
smoothed image, or its part inside the mask) and of `M` (the whole smoothed image, or its part inside the moving mask), the bin width is `Δ = (b - a)/(n - 4)`
and a value `v` lies at `t = v/Δ - a/Δ + 2`. A pair `(F(x), M(T(x)))` adds 1 to the fixed bin `i = floor(t_F)` (kept in `2 .. n-3`) and `β3(j - t_M)` to the four moving bins `j` around `t_M` (`j0 - 1 .. j0 + 2`, `j0 = floor(t_M)` kept in `2 .. n-3`), `β3` the cubic B-spline. The table is
divided by its sum: `p(i,j)`; `p_F`, `p_M` its margins. `value = - Σ p log(p / (p_F p_M))` over the cells where all three exceed `ε` (the arithmetic's machine epsilon). MUST: the bins, the windows, the ranges.

**Its derivative** with respect to a parameter `θ`: `Σ_x (1/(N Δ_M)) Σ_j β3'(j - t_M) L(i,j) ∇M(y)·∂y/∂θ` with `L = log(p(i,j)/p_M(j))`, `y = T(x)`, `N` the valid points, `∇M` central differences over one voxel each way of the smoothed image. (The other terms cancel.)

**ANTs' search**, for reference: conjugate gradients (Polak-Ribière, restarted when its factor is below 0 or above 5) on the parameters scaled so that a unit of each moves the corners of `Ω` by the same distance (`S_θ` = the square of the largest corner's shift per unit of `θ`; the gradient is
divided by it). The first step of a level is the one that moves the furthest corner by the stage's **gradient step** in mm (Rigid[0.05]: 0.05 mm); each step is then chosen by a golden-section search between 0 and twice the last step, ended when the bracket is under a fifth of its place (at most 20 trials, each a full
evaluation of the value). At the end the parameters with the best value seen are taken. FREE: any search that ends at a value of the same metric as good as ANTs' (7.2's rule for linear calls).

**Its stop rule**: 4.8, with "at most the threshold". The number of evaluations: section 6.1.

### 4.6 SyN
**State on the level's grid `Ω`:** two maps, each a displacement field in mm with its inverse: `φ_F` (from the fixed image's side to the middle) and `φ_M` (from the moving side to the middle); both start at the identity. The image pair is always compared **in the middle**. One iteration:

1. **Images in the middle**, on `Ω`: `f(x) = F(φ_F⁻¹(x))` and `m(x) = M(T_lin(φ_M⁻¹(x)))` with `T_lin` everything before the stage (4.4); `F`, `M` the level's smoothed images. Points outside: 0. MUST.
2. **Two update fields** (4.7): `u_F` from `(f, m)` with the gradient of `m`; `u_M` from `(m, f)` with the gradient of `f`. The two metric values are averaged: the iteration's value (belonging to the fields **before** this update). MUST.
3. `-g`: each component of both multiplied by its weight.
4. **Smoothing the update**: each component convolved with the discrete Gaussian of variance `v_u` (**in voxels of `Ω`, squared**: SyN[0.1,3,0] has `v_u = 3`): weights `e^{-v} I_k(v)` (`I_k`: modified Bessel functions), cut where the sum passes 0.999 and divided by the sum (for 3: 13 weights); the edge
   value goes on outside. Then the vectors on the six faces of the grid are set to 0. For a variance below 0.5 the result is mixed with the field before it (weight `2v` for the smoothed one). MUST: the variance.
5. **Scaling**: multiplied so that the longest vector is `δ` voxels long (`δ` the gradient step, each component divided by that axis's spacing for the length). **MUST**: this is what keeps the maps smooth and what the iteration counts are made for.
6. **Composition**: `φ_F ← (id + u_F) ∘ φ_F`: the new displacement at `x` is `w(x) + u_F(x + w(x))`, `w` the old one (trilinear; 0 outside the grid). The same for `M`.
7. **Smoothing the total**: the displacement of each map smoothed as in 4 with `v_t` (0 in the head's calls: nothing; 10 and 0.5 in the distortion's).
8. **The two inversions. MUST, exactly as described: they are not a way to compute an inverse but the part of the method that keeps the maps from folding.** First `v` = `φ_F⁻¹` is brought towards the inverse of the new `φ_F`, starting at the last iteration's inverse; then `φ_F` itself is replaced by the
   result of the same search for the inverse of the new `φ_F⁻¹`, starting at `φ_F`. The same for `M`. One pass of the search for the inverse `v` of a displacement `w`:
   - the error everywhere: `e(x) = v(x) + w(x + v(x))` (trilinear, 0 outside the grid), its length `|e|` in voxels, the largest `e_max` and the mean `e_mean` over the whole grid;
   - `v ← v - τ e'`, `e'` = `e` with vectors longer than `τ e_max` shortened to that length; `τ` = 0.75 in the first pass, 0.5 in the later ones; the grid's faces set to 0;
   - after the pass: end when `e_max ≤ 0.1` **or** `e_mean ≤ 0.001`, `e` being the error measured **before** this pass; else another, at most 20.

   The first error is about the new update itself, whose longest vector is `δ` = 0.1 voxel, and mean errors are mostly below 0.001: so the searches end after 1 to 2 passes (**measured**, 20 iterations at full size, a child's head: 21, 31, 22 and 30 passes for the four searches), far from an exact inverse. Each iteration's update enters the inverse
   by about three quarters, and the second search takes the rest out of the map again. What happens otherwise (**measured**, 6.3): with the second search left out the maps fold in 800 to 10,000 voxels and end 2.5 to 4.5 mm away; with both searches carried on to 20 passes they end 0.26 to 0.43 mm away, smoother and with a lower correlation.
   (The gradient step is read in single precision: in double 0.1 is then 0.1000000015, above the limit, and a first search never ends after its first pass because of it, **observed**; with `--float 1` this first comparison is a tie that rounding decides.)

**The next level**: all four displacement fields are read by trilinear interpolation at the points of the new grid (0 outside the old one).

**The stage's result**: `φ = φ_M⁻¹ ∘ φ_F` (a fixed point to the middle, then to the moving side) and `φ⁻¹ = φ_F⁻¹ ∘ φ_M`, displacements on the last level's grid (composed as in step 6). The whole map: `T_lin ∘ φ`.

### 4.7 The update field at a voxel
Written for the pair (`f`, `m`) with the gradient of `m`; the two images trade places for the other field. `∇m`: central differences on `Ω`, in mm along the world axes (for a rotated grid: over half a voxel's length each way along each world axis, the image read between voxels). On the first voxel of an axis half the
difference to its neighbour, on the last 0 (observed; the faces' vectors spread inwards in step 4 before they are set to 0; FREE where nothing lies at the grid's edge, as in the head's calls).

**CC, radius r.** Over the window `W(x)`: the cube of `(2r+1)³` voxels of `Ω` around `x`, cut at the grid's edge, only valid voxels (4.9). With the window's means taken off: `A = Σ f m`, `B = Σ f²`, `C = Σ m²`; `f̂`, `m̂` the centre's values minus the window's means.

`cc(x) = A²/(B C)` (1 when `|B C| ≤ ε`), `value = -mean of cc over the valid voxels` (flat background counts as 1: MUST, the stop rule sees it),

`u(x) = 2A/(B C) · (f̂ - (A/C) m̂) · ∇m(x)` where `B > ε` and `C > ε`, else 0. `ε`: 1.19e-7 with `--float 1`, 2.2e-16 in double: MUST in its order of size (it decides where the smooth background stops pulling).

Only the centre voxel's part of the derivative is taken; the windows of its neighbours are not. MUST.

**Mattes.** The table `p`, as in 4.5, over all valid voxels (or the stage's sampled points) of the two images in the middle, their ranges (each inside its own mask) taken anew at every iteration; then `u(x) = (1/(N Δ_m)) Σ_j β3'(t_m(x) - j) L(i(x), j) ∇m(x)` (the direction in which the information grows). With sampling only the voxels that hold a sample point get a vector (several points in one voxel add up), the others 0, before the smoothing.
The points are drawn once per level, as in 4.5, and used in both directions.

**Several metrics in a stage** (the brain extraction's two CC, the distortion's two Mattes). Each metric `k` gives a field `u_k`; `‖u_k‖` its length over the whole grid (root of the sum of squares), `w_k` the weights divided by their sum. `u = (mean of the ‖u_k‖) · Σ_k (w_k/‖u_k‖) u_k`. So a weight says how much of the direction a metric gives, whatever its units.
**The value printed and tested is the first metric's alone.** MUST.

### 4.8 When a level stops
After each evaluation the value `E` joins a list (one per level). With fewer values than the window `w`: go on (the convergence printed is `inf` in single precision, `1.797693134862e+308` in double, observed). Else take the last `w` values, divide them by the sum of `|E|` over **all** the level's values so far, `z_0 .. z_{w-1}`, place them at `s_k = k/(w-1)`, the last one at 0.9999, and
with `a_k = 1 - s_k`, `b_k = s_k`, `q_k = a_k² + b_k²`:

`convergence = Σ a_k³ z_k/q_k / Σ a_k²  -  Σ b_k³ z_k/q_k / Σ b_k²`

(the last place, 0.9999 for 1, adds about `1e-4 |z|/Σ b²`, as much as the thresholds of 1e-6 themselves after some 50 iterations: MUST). It is (minus the slope of a straight line fitted through the window: positive while the value falls)). A **linear** stage stops when it is at most the threshold, before making the step; a **SyN** level when it is below the threshold, after the step. A value that rises over the window makes it negative and stops the level. MUST for SyN (the counts of 7.4 rest on it); FREE for linear stages under 7.2's rule.

### 4.9 Masks
- **Linear stages**: a point counts when it lies in the fixed mask and its image `T(x)` in the moving mask. The fixed image's range (4.5) is that of the points used, the moving one's that inside its mask.
- **SyN**: each mask given is carried to the middle at every iteration (nearest voxel), as its image is in 4.6 step 1. A voxel is **valid** where both images are inside and every mask given is not 0; only valid voxels enter windows, tables, values and update vectors. The smoothing (step 4) then spreads the update into the masked parts.
- A mask given for one image only MUST be used in both directions with its image. (ANTs, for the second direction, leaves in the other image's place the mask of the first: ITK-31; the difference in the brain extraction: 0.0004 mm in the median voxel, 0.18 at most.)
- The lesion's call: the fixed mask is 1 everywhere, the moving one 0 in the lesion.

### 4.10 What a stage's `-g` does
`-g AxBxC` weighs the three world axes of the update vectors in SyN (4.6 step 3; weights all within 1e-4 of 1: nothing). In a linear stage it has one weight per parameter (rigid 6: the three angles, then the translation; affine 12: the matrix by rows, then the translation), multiplied into
the scaled gradient. A list of another length is silently without effect (**observed**: `-g 1x1` with a rigid stage). `-g` is given for every stage up to the last one that needs it.

## 5. What is printed

Without `-v 1` a successful run prints nothing. With it (fMRIPrep's node reads the last two kinds of line; `lx.ants.registration` reads the iteration lines): MUST, in this order and form (**observed**):

- `All_Command_lines_OK`, `Using single precision for computations.` or `Using double precision for computations.`; the initial transforms (`The composite transform comprises the following transforms (in order): ` between two rows of 77 `=`, one line each, `  1. <file> (type = AffineTransform)` or
  `  1. Center of mass alignment using fixed image: <f> and moving image: <m> (type = Euler3DTransform)`); the masks (`  Reading mask(s).`, `    Registration stage 0`, `      Fixed mask = <file>`, `      No moving mask`).
- `Registration using <n> total stages.` and for each stage `Stage <k>` (from 0), `  iterations = 100x70x50x20`, `  convergence threshold = 1e-06`, `  convergence window size = 10`, `  number of levels = 4`, one line per metric (`  using the CC metric (radius = 4, weight = 1, use gradient filter = 0)`,
  `  using the Mattes MI metric (number of bins = 56, weight = 1, use gradient filter = 0)`), `  preprocessing:  winsorizing the image intensities`, `  preprocessing:  histogram matching the images`, `  Shrink factors (level 1 out of 4): [8, 8, 8]` per level, `  smoothing sigmas per level: [3, 2, 1, 0]`,
  the sampling (`  regular sampling (percentage = 0.25)`, `  random sampling (percentage = 0.2)`, `  Using default NONE metricSamplingStrategy`), then `*** Running Euler3DTransform registration ***`, `*** Running AffineTransform registration ***` or
  `*** Running SyN registration (varianceForUpdateField = 3, varianceForTotalField = 0) ***`.
- Once per stage (SyN: once per level, as `XXDIAGNOSTIC,Iteration,...`): `DIAGNOSTIC,Iteration,metricValue,convergenceValue,ITERATION_TIME_INDEX,SINCE_LAST`, then one line per iteration: ` 2DIAGNOSTIC,` (linear) or ` 1DIAGNOSTIC,` (SyN), the iteration in five places, the value and the convergence with twelve
  digits (`-7.932965159416e-01`; no convergence yet: `inf` with `--float 1`, `1.797693134862e+308` without), the seconds since the stage's start and since the last line with four (`2.9715e-01`), each followed by `, `.
- `  Elapsed time (stage 0): 1.2378e+01`, and at the end `Total elapsed time: 8.0134e+00`.

ANTs also prints each stage's objects before the first stage (`Stage 1 State` and some 140 lines of addresses and counters per stage): FREE to leave out. The state a clean room is in may be told in lines of its own on standard error.

## 6. Speed

### 6.1 Where the time goes
Wall times on a quiet machine (2026-12-31: one timed run at a time, 16 cores; during the one-thread runs at most two other threads worked), both programs on the same call.

**One normalisation** (`norm-ds000228`; `Ω` at full size 8,530,021 voxels), seconds:

| Threads | ANTs | larmorx's port |
|---:|---:|---:|
| 1 | 3,795 | 548 |
| 4 | 1,067 | 174 |
| 8 | 601 | 111 |

By part, on 1, 4 and 8 threads:

| Part | Voxels or points | Iterations | ANTs | The port |
|---|---:|---:|---:|---:|
| Linear stages, 2 mm (a quarter of the voxels) | 265,000 | 26 + 23 | 17, 4, 2 | 18, 5, 3 |
| Linear stages, 1 mm | 2,130,000 | 19 + 25 to 33 | 71, 22, 11 | 84, 27, 18 |
| SyN, 8 mm | 16,000 | 42 to 49 | 11, 3, 2 | 1.3, 0.4, 0.2 |
| SyN, 4 mm | 131,000 | 70 | 142, 38, 21 | 17, 5, 3 |
| SyN, 2 mm | 1,050,000 | 50 | 864, 231, 121 | 101, 29, 16 |
| **SyN, 1 mm** | 8,530,000 | 20 | **2,673, 761, 439** | **314, 100, 65** |
| Reading, preparing, writing | | | 18, 7, 6 | 13, 7, 6 |

- **Inside ANTs** (sampled over a whole run, 1.06 million samples of CPU time): more than 90 % goes into the windows of CC. For every voxel ANTs looks up the 81 voxels of the window's new slab one by one, and for each it goes through two displacement fields that are zero everywhere and interpolates both images at what is already a grid point.
  Everything else of SyN (smoothing, composing, inverting the fields, the images in the middle) is a few per cent.
- **Inside the port** (the four SyN levels together, sampled on a busy machine): the metric 65 %, the inversions 16 %, smoothing 8 %, composing 5 %, the images in the middle 5 %. It still adds the 81 voxels of each slab, once per direction. **In the linear stages the port is slower than ANTs**: by a seventh on one thread, a fifth on 4, a half on 8 (it threads worse).
- **The brain extraction** is another case: its linear stages are most of the cost, because a threshold of 1e-8 is met late or never and up to 1000, 500, 250 and 100 iterations run in each stage, each with one derivative and four to seven values (more near the end). `brain-ds004884` on 1, 4 and 8 threads:
  ANTs 1,256, 331 and 184 s, the linear stages 484, 125 and 70 of them; the port 643, 197 and 123 s, **the linear stages 539, 163 and 101**. The SyN part (50 iterations at 4 mm, 10 at 2 mm, none at 1 mm): ANTs 738, 192, 103; the port 79, 23, 13.
- **The distortion's call** (two Mattes metrics on a 1 mm grid, 41 + 9 + 10 iterations on this image), 4 threads: ANTs 628 s, the port 543.
- ANTs' largest memory: 2.4 to 2.5 GiB for the normalisation, 2.7 for the brain extraction, 8.7 for the distortion. A clean room stays within 110 % of it (the user's rule).

### 6.2 The goal
**Several times the speed of larmorx's port** at the same number of threads (1, 4 and 8), in every call of section 1: the port is what larmorprepx runs today, and it already takes a sixth of ANTs' time in the normalisation and six tenths in the brain extraction, where the linear stages are more than four fifths of it: **there the linear stages come first**.

What the arithmetic allows (an estimate, nothing measured): an iteration at full size needs, per voxel, two trilinear reads (images), five running window sums, two gradients, 13 weights along three axes for two fields, two trilinear reads of a vector (composition) and about five more (inversion): some 2 to 3 s on one thread for 8.5 million voxels, where the port takes 16
and ANTs about 134. That would put a normalisation near one to one and a half minutes on one thread, against the port's nine. The reading, preparing and writing (9 s today) then count and want threads too.

### 6.3 Where a faster method is free, and what it changes
"Away": the mean distance of the brain's points from ANTs' run of the same input (7.2), on `norm-ds000228` and `norm-ds002422`; ANTs from itself: 7.3.

| Freedom | What was measured |
|---|---|
| **Windows by running sums**: `A`, `B`, `C` from five sums (`f`, `m`, `f²`, `m²`, `fm`, and the count at edges and masks), each axis in turn | the same numbers as ANTs in the model (double). **Not measured, but sure to come: in single precision a running sum carries the rounding of everything it has passed into the empty background, where `B` and `C` must come out as 0: beyond `ε` the noise becomes full-size vectors.** Sum in double, in whole numbers, or start the sum anew every few voxels. |
| **One set of windows for both directions**: `A`, `B`, `C` are the same for `u_F` and `u_M` | exact |
| No identity transforms, no reading of images at grid points | exact |
| **Every voxel in the linear metric instead of a sample** (or fewer points, well spread) | 0.075 and 0.084 mm away (95 %: 0.18 and 0.23). In the BOLD mask's calls every voxel gives a better fit than any of ANTs' seeds (7.3). |
| **A better search in the linear stages** (Gauss-Newton or quasi-Newton steps on the same metric, the derivative gathered per point after the table is known: no table of derivatives per bin) | ANTs' own search stops early or crawls. In the brain extraction a tenth to a fifth of the iterations (100×100×50×10) ends at the same values of the metric (two heads, within 0.0003 of 0.45 to 0.50), 0.27 and 0.15 mm away, where ANTs is 0.26 and 0.21 from itself; the template's brain laid on the head is the same (overlap 0.998 and 0.999). |
| | The call took 56 and 62 s (the port, 4 threads, on a busy machine; the whole call of `ds004884` takes it 197 s on a quiet one). |
| Sums over voxels in double (the table's cells, the mean of `cc`) | ANTs adds millions of numbers in single precision with `--float 1`: Mattes' printed value at 1 mm is -0.6723 on one thread (the port, which gives ANTs' one-thread sums), -0.6685 on 4, -0.6684 on 8, and -0.6682 in double, which is the right one. |
| Fields in single precision, in voxels of `Ω` instead of mm, components apart; images and fields walked in blocks that fit the cache; vector instructions for the eight-corner reads | not measured on their own. Precision is not neutral, though: the same call in double (`--float 0`) ends 0.146 mm away (95 %: 0.38), above all because `ε` (4.7) is then 2.2e-16: keep 1.19e-7 with `--float 1` whatever the arithmetic inside. |
| The work limited to where something happens: a brain on a background of zeros has no vectors further out than the window's radius plus the smoothing's reach | exact where the fields are exactly 0; else check with section 7 |
| Smoothing the images by a true Gaussian | the values of the empty background change (4.3); smaller than the rest with `--float 1` |
| The files: HDF5's chunks compressed on several threads, at any level | the content is the same (`.h5` files are compared by content) |
| The warped image | larmorprepx deletes it: it can leave it out of its call (8.5 million voxels read with 216 neighbours each) |

**What changes the answer, and is therefore not free:**

| Change | Away |
|---|---|
| the second inversion left out (4.6 step 8) | 2.5 and 4.5 mm; 796 and 10,155 folded voxels |
| both inversions carried on (up to 20 passes, to 0.001 voxel) | 0.26 and 0.43 mm (95 %: 0.62 and 1.15), smoother, the correlation with the template lower by 0.009 and 0.016 |
| the last level (1 mm, 20 iterations) left out | 0.25 and 0.27 mm (95 %: 0.60 and 0.63), the correlation with the template lower by 0.043 (0.717 for 0.760; 0.612 for 0.654) |
| the step length, the update's variance, the levels, the windows' radius | the user's settings: never changed |

## 7. How a result is judged

### 7.1 The tool
`validation/investigations/ants-registration-compare/` (open; its README has the commands). `compare.py run CASE --tag TAG --program '...'` runs a recorded call with any program, `compare.py judge CASE... --candidate TAG` prints the table of 7.3 for ANTs' kept runs and the candidate, then 7.2's verdict; `command_line.py --candidate '...'` lays fifty short calls beside ANTs (section 8.3).

### 7.2 The rule
A candidate is laid beside **every** kept run of ANTs of the same case and the distances are averaged. Distances: where the brain's points (every 3 mm) go. "Back": from the head to the template; "forward": the other way.

**The normalisation, the brain extraction and the distortion**, each on every head of 7.3:
1. Both ways: mean at most **0.2 mm** and 95th percentile at most **0.5 mm** (PLAN.md §11.3), or at most the distance of ANTs' two furthest runs where that is more.
2. The overlap (Dice) with what ANTs' runs lay on the template (grey matter, white matter, fluid; for the brain extraction the template's brain laid on the head): at least **0.97** each, or at least that of ANTs' two furthest runs where that is less.
3. **The fit no worse**: the overlap of the head's brain and tissues with the template's, and the local correlation with it, at most **0.002** below ANTs' worst run.
4. No more folded voxels than ANTs' runs (none in any run here).
5. There and back again: the 95th percentile at most 1.5 times ANTs'.

**The linear calls** (BOLD mask, field map, T1w to EPI). ANTs' answer there depends on the draw of its sample (up to 2.6 mm between two seeds), so the fit decides:
1. The call's own metric, on **every** voxel, at the result (evaluated by ANTs) no worse than ANTs' worst run; a method that uses every voxel should reach ANTs' best.
2. As near to ANTs' runs as those are to each other, **or** a better fit than any of them.
3. BOLD mask: the overlap of the laid brain with fMRIPrep's final mask at most 0.002 below ANTs' worst run.

And everywhere: the same result, bit for bit, on 1, 4 and 8 threads; the seed without effect unless a sample is drawn; times and memory by 6.2 and 6.1.

**What the rule says of runs that are not ANTs** (it was written with these numbers in view, except for the 0.2, 0.5 and 0.97 of PLAN.md): larmorx's port passes in all 13 cases, in one of them only since item 2 allows ANTs' own furthest pair, as item 1 does
(`norm-ds004884`, grey matter: the port 0.9696 on average, ANTs' furthest pair of three runs 0.9682; without that clause a run of ANTs would fail against another. The clause was added after the port had missed 0.97 by 0.0004); every voxel in the linear stages passes (two heads and the three small calls it was tried on); the inversions carried on, the second inversion left out and the last level left out all fail.
The brain extraction with fewer linear iterations passes on both heads it was tried on (0.285 and 0.216 mm on average, 95 %: 0.70 and 0.51).

**The limits are fixed** (2026-12-31, before any clean room's result: six runs of ANTs per head for the brain extraction, seven for the lesion head). Where "ANTs' two furthest runs" is more than 0.2 and 0.5 mm, or less than 0.97, item 1 and 2 mean these numbers:

| Case | Mean, mm | 95 %, mm | Overlap |
|---|---:|---:|---|
| `brain-ds000228` | 0.381 | 0.992 | 0.97 |
| `brain-ds002422` | 0.415 | 0.921 | 0.97 |
| `brain-ds004884` | 0.407 | 1.049 | 0.97 |
| `norm-ds004884` (lesion masked) | back 0.412, forward 0.383 | 0.958, 0.896 | GM 0.917, WM 0.958, CSF 0.933 |
| all others | 0.2 | 0.5 | 0.97 |

**No rule and no limit of this section changes after a clean room's first result**; a wish to change one goes to the orchestrator before the next run, with its reason.

### 7.3 ANTs' own spread **(observed)**
The same inputs and words every time; the runs: 4 threads with fMRIPrep's seed and with seed 2 (`brain-*` and `norm-ds004884`: seeds 2 to 6), 4 threads with the moving image changed by at most half a unit of its last digit (not for `brain-*`), and for `norm-ds000228` 8 threads. Millimetres; least, average and most of the pairs.

| Case | Runs | Back: mean | 95 % | Forward: mean | 95 % | Overlap of the average pair | Correlation with the template | There and back, 95 % |
|---|---:|---|---|---|---|---|---|---:|
| `norm-ds000228` (3.5 years) | 4 | 0.004, 0.029, 0.040 | 0.009, 0.073, 0.095 | 0.003, 0.024, 0.033 | 0.008, 0.063, 0.081 | GM 0.998, WM 0.997, CSF 0.994 | 0.7599 to 0.7605 | 0.019 |
| `norm-ds002422` (large ventricles) | 3 | 0.009, 0.025, 0.036 | 0.027, 0.065, 0.089 | 0.009, 0.025, 0.036 | 0.027, 0.063, 0.086 | 0.994, 0.998, 0.994 | 0.6537 to 0.6541 | 0.036 |
| `norm-ds000005` (adult) | 3 | 0.022, 0.033, 0.044 | 0.056, 0.086, 0.118 | 0.020, 0.029, 0.039 | 0.050, 0.076, 0.103 | 0.995, 0.998, 0.994 | 0.7715 to 0.7722 | 0.020 |
| `norm-ds004884` (lesion masked) | 7 | 0.056, 0.218, 0.412 | 0.129, 0.491, 0.958 | 0.052, 0.203, 0.383 | 0.122, 0.459, 0.896 | 0.956, 0.978, 0.964 | 0.5704 to **0.6025** | 0.009 |
| `brain-ds000228` | 6 | 0.152, 0.273, 0.381 | 0.362, 0.713, 0.992 | | | brain 0.998 | | 0.013 |
| `brain-ds002422` | 6 | 0.112, 0.236, 0.415 | 0.289, 0.533, 0.921 | | | 0.999 | | 0.014 |
| `brain-ds000005` | 6 | 0.030, 0.091, 0.172 | 0.089, 0.255, 0.479 | | | 0.999 | | 0.017 |
| `brain-ds004884` | 6 | 0.096, 0.248, 0.407 | 0.225, 0.609, 1.049 | | | 0.998 | | 0.016 |
| `sdc-ds000228` | 2 | 0.047 | 0.112 | | | | | 0.011 |

| Case | Runs (6 seeds, 1 thread, changed digit) | Back: mean | 95 % | Metric on every voxel, worst to best | With every voxel: metric; distance from ANTs' runs |
|---|---:|---|---|---|---|
| `bold-ds005454` | 8 | 0.000, 0.834, 1.330 | 0.000, 1.471, 2.198 | -0.8987 to -0.9026 | **-0.9055**; 0.65 |
| `bold-ds000228` | 8 | 0.083, 1.240, 2.590 | 0.126, 2.108, 4.393 | -0.8772 to -0.8992 | **-0.9205**; 4.88 |
| `fmap-ds005454` | 8 | 0.000, 0.505, 0.955 | 0.000, 0.817, 1.575 | -0.4851 to -0.4912 | -0.4897; 0.43 |

- In `bold-ds000228` every one of ANTs' runs stops 4 to 6 mm short of a better fit, which the same search finds with every voxel (the overlap with fMRIPrep's final mask 0.957 against 0.946 to 0.952). Being near ANTs is no merit there.
- No run of ANTs folds a voxel in any of the nine calls with a field.
- **The whole pipeline moves more than one call**: fMRIPrep's own recordings of these heads, where the threads change every step before the normalisation too, lie 0.04 to 0.08 mm (ds000228), 0.08 to 0.17 (ds002422) and 0.19 to 0.42 (ds004884) apart (`docs/larmorprepx/comparison.md`).
- **The port** beside ANTs' runs: 0.021 to 0.027 mm on three heads and 0.190 on ds004884 (normalisation), 0.100 to 0.224 (brain extraction), 0.029 (distortion).
- **The lesion head has room above ANTs' usual answer**: seed 5 reaches a correlation of 0.6025 where the others stay at 0.570 to 0.582, with more overlap in every tissue. The sample of the linear stages decides it. A method that gets there every time would be better, not wrong: item 1 measures nearness, item 3 the fit; bring such a result to the orchestrator.

## 8. The rest of the program

### 8.1 The options the pipelines do not use
Everything here must be there before the clean room is called complete (`CLAUDE.md`, "What complete means"); nothing of it stands in the way of larmorprepx.

| Option | What it does |
|---|---|
| `-d 2`, `-d 4` | the same mathematics in 2 and 4 dimensions (rigid in 2D: one angle and two translations). Without `-d` ANTs stops (status 1), although its help says it looks at the image. |
| `-q` (as `-r`) | a transform before the **fixed** image: it is read at `T_q(x)`; the grid `Ω` stays the fixed image's. Not part of the written transforms. |
| `-z 0` | one file per stage, numbered from the start's place on: `0Rigid.mat`, `1Affine.mat`, `2Warp.nii.gz`, ...; a start made from images as `0DerivedInitialMovingTranslation.mat`; velocity stages also `VelocityField.nii.gz`. With `-a 1` one composite of the parts. |
| `-a 1` | composites only, no other transform file |
| `-i 1` | a linear stage starts from the stage before it (translation → rigid → affine) and takes its place, a SyN stage from the SyN stage before it; needs `-a 1` (else `ERROR:  --initialize-transforms-per-stage requires --write-composite-transform`, status 1) and `-z 0` |
| `-j`, `-k` | after a SyN stage: its two maps and their inverses written to and read from a composite `.h5`, so that a later call goes on where this one stopped. `-k` with `-r` or `-q`: refused. |
| `-p n` | every `n`-th SyN iteration one more number in its line: the CC of radius 4 between the full-size images |
| `--write-interval-volumes n` | every `n`-th iteration the warped image as `<prefix>Stage<s>_level<l>_Iter<iiii>.nii.gz` |
| `-n` | the warped images' interpolation: section 8.6 |
| a metric's 7th value | `1`: the gradient from a Gaussian derivative (`σ` the largest voxel size) of the image instead of central differences |
| `--minc 1` | MINC transform files: refused by larmorx |
| `--version`, `-h`, `--help` | larmorx's version line; ANTs' help texts, status 0 |

### 8.2 The other image metrics
In the notation of 4.7 (the update vector for the pair (`f`, `m`)); a linear stage takes `Σ_x u(x)·∂y/∂θ`, divided by the number of valid points, as the direction that improves the value. **(observed)**: the model of section 9 meets ANTs with each within 3e-6 mm.

| Name | Value | `u(x)` |
|---|---|---|
| `MeanSquares` | the mean of `(f - m)²` | `2 (f - m) ∇m` |
| `Demons` (SyN and the other fields only) | the mean of `(f - m)²` | `(f - m) ∇f / (|∇f|² + (f - m)²/k)`, `k` the mean of the squared voxel sizes; 0 where `|f - m| < 0.001` or the denominator is below 1e-9. **The gradient is the first image's.** |
| `GC` | `-(Σ f̂ m̂)²/(Σ f̂² Σ m̂²)`, means over all valid points taken off | `2a/(bc) (f̂ - (a/c) m̂) ∇m` with the three sums `a`, `b`, `c`. (With a displacement field ANTs puts every vector into the first voxel: ITK-30, corrected.) |
| `MI2` | `-Σ p log2(p/(p_F p_M))` over a smoothed joint histogram, below | below |

**`MI2`.** With `n` bins, `h = 1/(n - 5)`; each image's value is taken as `a = (v - min)/(max - min)` (range: the whole image, or inside its mask) and lies at `a/h + 2` bins. Each valid pair counts 1 in its nearest cell; the table is divided by the number of pairs and smoothed along both axes by the discrete Gaussian of variance 1 cut at
an error of 0.01 (seven weights, the edge cells going on). `p_F`, `p_M` its margins; cells count where `p_F p_M > ε` and `p/(p_F p_M) > ε`. Update: read `P` = the table at (`a`, `b`) and `Q` = `p_M` at `b` by linear interpolation; `P'`, `Q'` their differences along the moving axis between `b + h/2` and `b - h/2`, both ends kept in `[h, 1]`, divided by the distance; then
`u(x) = (ln 2 · Q' P/Q - P' ln(P/Q)) ∇m(x)`, 0 where `P` or `Q` is below 1e-16. (**observed**: the model meets ANTs within 1e-6 mm with ITK-18's exchanged margins; the corrected ones are the default.)

`Mattes` and `MI` are one metric. In a linear stage `Demons` throws (`The moving transform must be a displacement field transform`) and ANTs goes on without the stage, status 0 (**observed**): ANTS-49, by default an error, status 1.

### 8.3 Refusals **(observed**, `command_line.py --verbose`; ANTs says them only with `-v 1`, larmorx always, on standard error: ANTS-45**)**
All with status 1 and no file written, unless said otherwise.

| What is wrong | The message |
|---|---|
| no `-d` | `Image dimensionality not specified.  See command line option --dimensionality` |
| `-d 5` | `bad image dimension 5` |
| no `-t`, `-m`, `-c`, `-f`, `-s` (tested in this order) | `ERROR: the transform option ('-t') must be specified.  See help menu.`; `metric`, `convergence`, `shrink factors`, `smoothing sigmas` |
| no `-o` (tested after them) | `ERROR: the output option ('-o') must be specified.  See help menu.` |
| an unknown option, or `--name=value` | `ERROR:  Invalid flag provided nonsense`, one line each, then `ERROR:  Invalid command line flags found! Aborting execution.` (also without `-v`) |
| `-c`, `-f`, `-s` not once per `-t` | `ERROR: smoothing sigmas, shrink factors, and convergence options must be set once for each transform.` |
| a window below 2 | `Convergence Window Size must be greater than or equal to 2` |
| an unknown transform | `Unknown registration method "bend"` (in small letters) |
| an unknown metric | `ERROR: Unrecognized metric. ` |
| an unknown sampling | `ERROR: invalid sampling strategy specified: dense` |
| a fraction outside (0, 1] | `sampling percentage outside expected (0,1] range` (in ITK's exception: `Exception Object caught: ` and five lines) |
| fewer factors than levels | `ERROR:  The number of shrink factors does not match the number of levels.` and `Shrink Factors: 1` |
| neither one `-x` nor one per stage | `The number of fixed masks must be equal to 1 (use the mask for all stages) or the number of fixed masks must be equal to the number of stages.` |
| a start that is not there | `Can't read initial transform <file>`, and always `Transform file does not exist: <file>` |
| an unknown interpolation, with a warped image asked for | `Error:  Unrecognized interpolation option. best`, **after** the registration, nothing written. By default: before it. |
| an image that is not there | ` file <file> does not exist . ` and a crash (signal 11). By default the message and status 1. |
| blanks inside **one** word (`'MeanSquares[ f.nii.gz, ...]'`) | ANTs keeps the blank in the file's name and crashes. By default read as without them. |
| a mask that is not there, or the word `NULL` | not an error: ` file NULL does not exist . ` (standard error) and no mask |
| an unknown feature (`-r [f,m,7]`) | not an error: as 0 |

### 8.4 Levels of no iterations
A SyN stage's level with 0 iterations is passed: its maps are carried to its grid and written on it (**observed**: `50x10x0` writes full-size fields). `-c 0`: fields of zeros. A linear stage whose **first** level has 0 iterations runs none in the later ones either; a later level of 0 runs one (what
ANTs' counting does; `1000x0` in section 1's T1w-to-EPI call therefore makes one step at full size). FREE by default, as ANTs under `reproduce`.

### 8.5 The other transforms
**`Translation`**: `y = x + t`, three parameters. **`Similarity`**: a rotation and one scale about `c`, and a translation. **`CompositeAffine`**: an affine written as rotation, scales and shears about `c`: the same maps as `Affine`. All searched as in 4.5 (the coordinates FREE), all collapsed into `0GenericAffine.mat`.

Not yet written (the next relay): `BSplineSyN` (SyN with the two smoothings done by B-spline fits), `GaussianDisplacementField`, `BSplineDisplacementField`, `BSpline`, `Exponential`, `BSplineExponential`, `TimeVaryingVelocityField`, `TimeVaryingBSplineVelocityField`. The point-set metrics
`ICP`, `PSE`, `JHCT`, `IGDM`: the same.

### 8.6 The interpolations of the warped images
Those of `antsApplyTransforms -n`; they belong to its specification (not yet written). `Linear` as 4.1; `LanczosWindowedSinc` as section 3 says.

### 8.7 The registered defects of these paths
| Defect | ANTs | By default |
|---|---|---|
| ANTS-45 | refusals explained only with `-v` | always explained |
| ANTS-49 | a linear stage that fails is dropped, status 0 | an error, status 1 |
| ANTS-50, ANTS-74 | `-j` after linear stages writes nothing, or an older SyN's state | the state as it is |
| ANTS-51 | without collapsing, files named after the wrong stage when the start is a composite | each file its own stage's name |
| ANTS-71 | `-p` crashes without `-q`, or with several metrics | works |
| ANTS-72 | a linear stage after a field scales its parameters from 1,000 voxels drawn by the clock | repeatable |
| ANTS-73 | any image taken for a displacement field as a start | refused |
| ITK-01 | an index just below a whole number read as the next voxel | the right voxel |
| ITK-18, ITK-30 | 8.2 | corrected |
| ITK-31 | 4.9: the mask of the other image left in place | each mask with its image |
| ITK-97, ITK-99 | with sampling and a shrink factor, a sample beside the grid moves another voxel | dropped |
| ITK-100, ITK-20 | an image of one value inside its mask: metric 0, or a crash | an error that says so |

A clean room gives the default column. `reproduce` is the replica's (`--implementation replica`): ANTs' last bits cannot come from another method.

## 9. Open points

1. Our own library in the clean room: decided, section 3.
2. **Not measured**: the brain extraction and the distortion with every voxel, the brain extraction with its inversions carried on (the trials were stopped with the relay).
3. More runs of ANTs and quiet times: done (6.1, 7.2, 7.3).
4. Not yet in this specification: 8.5's deformable transforms and point-set metrics, 8.6, the 2D and 4D particulars, the exact text of ANTs' help.

**How the mathematics was checked.** The spec writer's model of sections 4.1 to 4.9 and 8.2, written from this text, meets ANTs on small images: eight SyN calls (CC, Mattes, mean squares, Demons, `MI2`, two metrics with masks, weights per axis, two levels) with every vector of the forward and inverse fields within 1e-5 mm, the values within 3e-8, the
stop rule within 1e-7; Mattes', GC's and the mean squares' values of a linear stage within 3e-8.
