# `N4BiasFieldCorrection` (ANTs 2.6.5): program-level behaviour spec

**A program-level spec** (`docs/porting-guide.md`, "Program-level clean rooms for the heavy programs"), in the manner of
`specs/antsRegistration.md`: what the pipelines call, the files, the method as mathematics, what is printed, where the time goes and where
a faster method is free, how a result is judged; then the rest of the program. Written by the spec writer from ANTs 2.6.5 with ITK 5.4.5, the
papers and black-box runs; never code or names of routines. What black-box runs confirmed is marked **(observed)**.

- **MUST**: the model, a default, or a detail measured to move the result: keep it. **FREE**: how it is computed.

**Whoever implements it must not open:** ANTs' and ITK's source, larmorx's ports of them (`crates/larmorx-ants`, `-registration`, `-transform`,
`-interp`, `-image`), the findings `docs/findings/ants-*.md`, `itk-*.md`, `freesurfer-ants-*.md`, the replica's permanent cases, every folder
`validation/investigations/ants-*-spec-check/`. Open: this file, ANTs' own help, the papers, ANTs' programs as black boxes
(`<workspace>/oracles/ants-2.6.5/bin`), the comparison tools of section 7. **Our library**: `larmorx-io` (reading and writing images) is called, not
rewritten; everything of section 4 is written new.

**Papers.** Tustison NJ, Avants BB, Cook PA, et al. (2010), *N4ITK: improved N3 bias correction*, IEEE TMI 29:1310-1320. Sled JG, Zijdenbos AP,
Evans AC (1998), *A nonparametric method for automatic correction of intensity nonuniformity in MRI data*, IEEE TMI 17:87-97 (the sharpening).
Lee S, Wolberg G, Shin SY (1997), *Scattered data interpolation with multilevel B-splines*, IEEE TVCG 3:228-244 (the fit).

**Status (the spec writer's relay 2, 2026-12-31):** READY, whole program.

## 1. What is called

| Call | Image | Words | Who |
|---|---|---|---|
| **First correction** of the head | T1w with its extreme values cut | `-b [200] -c [50x50x50x50,1e-7] -s 4` | brain extraction (`brain.py`) |
| **Final correction** of the head | T1w | `-b [200] -c [50x50x50x50x50,1e-7] -s 4 -r -w <white matter's probability> -o [corrected,bias]` | brain extraction (`brain.py`) |
| A head without its skull | T1w | the final one's without `-w` | `brain.py` |
| **Functional reference** | the run's reference, 2 to 4 mm | `-b [200] -r -w <the template's brain laid on it, 0 to 1>`; fMRIPrep: no `-s`, so 4; larmorprepx: `-s 2` | `bold.py` |
| **Field map's magnitude** | magnitude or EPI reference, clipped to whole numbers | `-c [50x50x50x50x50,1e-7] -s 4`, no `-b` | `lx.sdcflows` |
| Several T1w images, before they are averaged | T1w | none: the defaults | `anatomy.py` |

All with `-d 3`, `-i` and `-o`; `compare.py words CASE` (section 7) prints each call's exact words. `-r` without a mask does nothing. No call gives a mask.

## 2. The command line

| Option | Value | Default |
|---|---|---|
| `-d`, `--image-dimensionality` | 2, 3 or 4 | the image's own |
| `-i`, `--input-image` | file | needed |
| `-x`, `--mask-image` | file | none |
| `-w`, `--weight-image` | file | none |
| `-r`, `--rescale-intensities` | 0 or 1; the word alone: 1 | 1 **with** a mask; without one it never acts |
| `-s`, `--shrink-factor` | a whole number (0 counts as 1) | 4 |
| `-c`, `--convergence` | `[50x50x50x50,1e-7]`: the iterations of each level, and the threshold (left out: 0) | `[50x50x50x50,0]` |
| `-b`, `--bspline-fitting` | `[distance]` or `[distance,order]` in mm; `[2x2x3]` or `[2x2x3,order]`: spans per axis | one span per axis, order 3 |
| `-t`, `--histogram-sharpening` | `[FWHM,noise,bins]` | `[0.15,0.01,200]` |
| `-o`, `--output` | a file, or `[corrected,bias]` | none: the run is made and nothing written, status 0 (observed) |
| `-v`, `--verbose` | 0 or 1 | 0 |
| `--version`; `-h`; `--help` | | larmorx's version line; the short and the long help, status 0 |

- nipype writes the brackets as words of their own with blanks after the commas (`-c [ 50x50, 1e-07 ]`): both forms MUST be read alike.
- `-c 50x50`, `-b 200`, `-t 0.2` **without** brackets: ANTs takes no notice of the value and then runs one level of 50 iterations with threshold 0.001 (`-c`),
  one span (`-b`), the defaults (`-t`). By default larmorx reads the value as the bracket's first (ANTS-35).
- `-d 3` with a 4D file: its first volume. Threads: as `specs/antsRegistration.md`, section 2. **The result MUST NOT depend on the thread count** (ANTs' does: section 7.3).

## 3. The files

**In**: any image `larmorx-io` reads, taken as 32-bit floats. Mask, weight and image MUST lie on one grid: same size, origin and spacing within 1e-6 of the first spacing,
directions within 1e-6; else a refusal (section 8.2).

**Out**: 32-bit floats on the input's grid with its geometry, whatever the input's type. `corrected`: the image divided by the field (4.6). `bias`: the field itself, about 1, always above 0,
defined everywhere (also outside mask and weight).

## 4. The method

The image is `I = J · B`: `J` what the tissues would show, `B` smooth. In logarithms `v = ln I = ln J + b`. N4 looks for the smooth `b` that makes the histogram of `v - b` as sharp as
it can be: it asks which intensity each voxel most probably had before a narrow Gaussian blurred the histogram, and fits a B-spline surface to what is left over.

### 4.1 The grid
1. **Spline distance** `D` (`-b [200]`). Per axis with `n` voxels of size `s`: length `L = (n - 1) s`, spans `K = ceil(L/D)`; the image is lengthened by `e = floor((K D - L)/s + 1/2)` voxels, `floor(e/2)` of them before the first, so that `K` spans of `D` cover it. The new
   voxels are never used in the fit (weight 0). MUST: the field depends on where the spans lie. (`L`, `K`, `e` in single precision. Copying the image into a larger one is not needed: FREE.) With spans given or without `-b`: nothing is added, `K` as given or 1.
2. **Shrinking** by `f`: `n' = max(1, floor(n/f))` voxels per axis, **taken, not averaged**: voxel `o + f k`, `k = 0 .. n'-1`, with `o = floor((n - 1 - f (n'-1))/2 + 1/2)` (the two grids share their middle; between two voxels the later one); when `p` voxels were added before the first, at least `o = p - f floor(p/f)`. MUST. In 4D the last axis is not shrunk.
   **In ANTs chance decides between the two voxels.** With `n` a multiple of 4 (the usual matrix) and `f = 4` the middle falls exactly between them, ANTs works the place out in millimetres, and the last bit of the header's directions sends it one way or the other, on each axis for itself (**observed**: a header turned by a thousandth of a radian, which N4 does not look at, changes the answer). The calls with
   `-b [200]` escape: lengthened to whole spans they have a voxel in the middle. The calls without it do not: **the field's shape changes by about 10 %** on the two magnitudes (7.3), and by 1 to 8 % on two heads of 1 mm corrected with the defaults (the model, each choice in turn): one voxel in 64 carries the fit. New: ITK-178, kept in the port; a clean room takes the later voxel always.
3. **The voxels used**, `Ω`: mask not 0, weight above 0, **and value above 0**. (ANTs keeps voxels of 0 and below in `Ω` with their value in place of its logarithm: ANTS-40, corrected by default; it changes the field's shape by 0.6 to 36 % on the
   pipelines' images.) `w`: the weight, 1 without one. From here on everything happens on the shrunk grid.

### 4.2 The loop
`v0 = ln I` on `Ω`; `b = 0`; one lattice `C` of control points, `K + order` per axis, all 0. For each level (entry of `-c`), and in it until the iterations are used up:

1. `v = v0 - b`; `E` = the sharpening map of `v` (4.3); the rest `r(x) = v(x) - E(v(x))` on `Ω`.
2. Fit a lattice `c` to `r` (4.4), `C ← C + c`, `b_new` = the surface of `C` (4.5) on the whole shrunk grid.
3. `q(x) = exp(b(x) - b_new(x))` on `Ω`: the **convergence** is its standard deviation (divisor `N - 1`) over its mean. `b ← b_new`. The level ends when the convergence is **not above** the threshold.

Between two levels every span is halved (`K ← 2 K`) and `C` replaced by the lattice of the same surface on the halved spans (exact for B-splines: each new control point is a weighted sum of old ones, for order 3 (1, 4, 6, 4, 1)/8). `b` goes on unchanged. MUST: the levels, the update as a sum.

### 4.3 Sharpening (Sled's deconvolution)
`n_b` bins (200), `a` and `z` the smallest and largest `v` on `Ω`, `h = (z - a)/(n_b - 1)`; bin `k` has its centre at `a + k h`.

1. **Histogram** `H`: a voxel at `t = (v - a)/h` adds `1 - (t - i)` to bin `i = floor(t)` and `t - i` to bin `i + 1`. Not weighted by `w`. MUST.
2. **The blur**: `g(k) = (2/W) sqrt(ln 2/π) exp(-4 ln 2 k²/W²)` at whole bins `k`, `W = FWHM/h`. `H` is laid into the middle of an array of `P = 2^(ceil(log2 n_b) + 1)` zeros (512; `H` begins at `(P - n_b)/2`), distances `k` taken around the circle.
3. **Deconvolution** (Wiener): in the Fourier domain `U = Ĥ · ĝ/(ĝ² + Z)`, `Z` the noise (0.01), `ĝ` the plain (unscaled) transform of `g`; back, and **negative values set to 0**: `u`. MUST.
4. **The map**: with `c_k` the bins' centres (going on evenly into the empty parts), `E_k = (g ⊛ (c u))_k / (g ⊛ u)_k` (circular convolutions; 0 where the denominator is 0): the expected true value for an observed one. For a voxel: linear between `E_i` and `E_{i+1}` at its `t`; at or beyond the last bin `E`'s last value. MUST.

`z = a` (every voxel of `Ω` alike): there is nothing to sharpen, the field is 1 everywhere (section 8.3; ANTs makes one up from a division by 0). `Ω` empty: the field is 1.

### 4.4 The fit (Lee, Wolberg and Shin)
The voxel `i` of an axis of `n'` voxels lies at `p = i K/(n' - 1)` (the first at the lattice's start, the last at its end: by number, not by millimetres. MUST). `β_c(x)`: the weight of control point `c` there: the product over the axes of the uniform B-spline of the order at `p - c`; `(order + 1)^d` of them are not 0.
With `S(x) = Σ_c β_c(x)²`:

`c_c = Σ_x w(x) β_c(x)³ r(x)/S(x)  /  Σ_x w(x) β_c(x)²`, 0 where the denominator is 0 (no used voxel within reach). MUST: this is an approximation, not a least-squares fit; the loop's many small steps are made for it.

### 4.5 The surface
`b(x) = Σ_c C_c β_c(x)`, the same places. **At the end** the surface is read on the full lengthened grid with `n` voxels in place of `n'`: `p = i K/(n - 1)`: first voxel on the lattice's start, last on its end again. (So the field is stretched by a part of a shrunk voxel: MUST, it is what `corrected` and `bias` hold.) The added voxels are cut off.

### 4.6 The outputs
`bias = exp(b)`, `corrected = I / bias`, everywhere. **With a mask**: where the mask is 0 `corrected` is `I`. **Then** unless `-r 0`: with `[m0, m1]` the range of `I` and `[c0, c1]` that of `corrected` where the mask is not 0, `corrected ← m1 - (m1 - m0)/(c1 - c0) (c1 - corrected)` where the mask **is 1**
(a mask value of 0.5 counts for the ranges and is not rescaled, observed). `bias` is not changed by either.

## 5. What is printed
Without `-v 1` nothing. With it (**observed**; MUST: `lx.ants` and users read the iteration lines):

    (blank) Running N4 for 3-dimensional images. (blank)
    Mask not read.  Using the entire image as the mask.              only without a mask; a blank line after it
    Original intensity range:  [0, 1284]                             of the image where the mask is not 0
    Specified spline distance: 200mm                                 only with a distance; then
      original image size:  [64, 64, 24]
      padded image size:  [68, 68, 62]
      number of control points:  [4, 4, 4]
    Current level = 1                                                before each level's first line
      Iteration 1 (of 50).   Current convergence value = 9.52496e-05 (threshold = 1e-07)
    Elapsed time: 0.014837

When the range begins at 0 or below: `Warning:  Your input image contains nonpositive values`, `which could cause failure or problematic results.  A`, `possible workaround would be to:`, `   1. rescale your image to positive values e.g., [10,100].`, `   2. run N4 on your rescaled image.`,
`   3. (optional) rescale the N4 output to the original`, `      intensity range.` between two rows of 59 `*`. Numbers with six significant digits. ANTs also prints its objects with their addresses before the elapsed time: FREE to leave out.

## 6. Speed

### 6.1 Where the time goes
Whole calls, seconds, on a quiet machine (2026-12-31, one run at a time; the port started through Python, about 0.2 s of it):

| Call | ANTs, 1, 4, 8 threads | larmorx's port, 1, 4, 8 threads |
|---|---|---|
| First correction, `ds000228` (176 × 192 × 192 voxels of 1 mm) | 31.3, 9.0, 5.6 | 1.6, 0.8, 0.7 |
| First correction, `ds004884` (192 × 256 × 256 voxels of 1 mm) | 63.7, 18.1, 11.1 | 3.4, 1.7, 1.4 |
| Final correction, `ds000228`, `ds004884` | 8.5, 3.1, 2.3; 15.9, 5.8, 4.2 | 1.1, 0.5, 0.5; 2.2, 1.0, 0.9 |
| Functional reference (four) | 0.2 to 0.5 | 0.1 |
| Field map's magnitude, `ds005454` | 3.0, 1.0, 0.7 | 0.1 (4 threads) |

- **ANTs**: more than nine tenths of a first correction is the loop of 200 iterations: in every one each of the 64 to 125 control points around each voxel is visited, with its weights computed anew, for the fit and for the surface. Without the loop (one iteration a level) `ds004884` takes 4.5 s (1 thread) and 2.3 (4).
- **The port** keeps the weights of a level: 3.4 s and 1.7, of which 1.8 and 0.8 are reading, the full-size field and writing.
- Largest memory: ANTs 0.34 to 1.2 GiB for the heads, the port a quarter less.

### 6.2 The goal
The loop has little left to give in the pipelines: **a whole call at most two thirds of the port's time at 1, 4 and 8 threads**, the loop itself under a tenth of a second for a head on 4 threads. The spec writer's model, numpy on one thread, needs 0.3 to 0.9 s for a whole recorded call of `ds000228` or `ds000005` (reading and 200 to 250 iterations; nothing written): the loop is no longer the cost.

### 6.3 Where a faster method is free
The voxels lie on a grid, and so every weight is a product of one factor per axis. **Measured** with the spec writer's model (a few lines of numpy, double precision), which meets ANTs as 9 says:

| Freedom | What it gives |
|---|---|
| **The fit axis by axis.** `S(x)` is the product of the axes' own `S_d(i) = Σ β²`, so the numerator is the array `w r` multiplied along each axis by the small table `β³/S_d` (voxels × control points), the denominator `w` by `β²`: a few multiplications per voxel instead of 64 to 128 | the same numbers (exact but for rounding) |
| **The denominator does not change within a level**: once per level | exact |
| **Only the new lattice's surface** is read in an iteration: `b_new = b + surface(c)`, and `q = exp(-surface(c))` | exact |
| Tables per axis and level once; the surface axis by axis, on the full grid too | exact |
| `ln` once; `Ω` as a list, sorted by rows; histogram and map in one pass each over `Ω` | exact |
| Fourier transforms of 512 points: `ĝ` once per iteration (it depends on `h`), real transforms | exact |
| Threads: the axes' products and the passes over `Ω` in fixed pieces, sums combined in one order (the histogram in double or in whole numbers) | the same result on any number of threads |
| Single or double precision | ANTs works in single, and its fit's sums carry an error that grows with the voxels: 7.3's spread between thread counts is that error. Double for the sums |
| Fewer iterations, a better solver for the same end | **not free without the judge of 7.2**: at threshold 1e-7 most levels use up their 50 iterations, the field is still moving, and where it stands after 50 is the answer everybody knows |

After that the reading, the full-size surface with its exponential and the writing (gzip) are most of the run: they want threads as well.

## 7. How a result is judged

### 7.1 The tool
`validation/investigations/ants-head-compare/` (open; its README has the commands): `compare.py run CASE --tag TAG --program '...'` runs a recorded call with any program, `compare.py table CASE --candidate TAG` lays it beside ANTs' kept runs; `command_line.py N4BiasFieldCorrection --candidate '...'` the short calls of section 8.2.
**ANTs as a yardstick for what larmorx fits**: every run there gets a mask of the voxels above 0 and `-r 0` besides the recorded words, so that ANTs leaves the voxels of 0 out (4.1); a correct candidate gives the same field with and without that mask.

### 7.2 The rule
`d(x) = ln(bias_candidate/bias_ANTs)` on the bright part of the head (above a fifth of the image's 98th percentile); its median is the **scale**, its spread about the median the **shape**.
1. **The head's calls** (`n4-first`, `n4-final`), beside every kept run of ANTs: shape: standard deviation at most **0.02 %**, 99th percentile at most **0.1 %**; scale at most **0.05 %**.
2. **The functional reference and the magnitudes** (`n4-bold`, `n4-fmap`), beside the **nearest** of ANTs' runs, the turned ones included (7.3): standard deviation at most **0.3 %**, 99th percentile at most **1 %**, scale at most **0.5 %**.
3. Evenness (the spread of the corrected white matter, or of the brighter half of a functional image, as a robust coefficient of variation): at most **0.05** percentage points above ANTs' worst run.
4. The same bits on 1, 4 and 8 threads. Memory at most 110 % of ANTs'. Speed: 6.2.

These limits were written with ANTs' own runs and the port's in view and before any clean room's result; **they do not change after one**.

### 7.3 ANTs' own spread **(observed)**
Four heads (`ds000005`, `ds000228`, `ds002422`, `ds004884`) with 1, 4 and 8 threads and with the image changed in its last digit; the largest of all pairs, in per cent of the field:

| Calls | Scale | Shape: standard deviation | 99th percentile | Evenness | The port beside ANTs' runs: shape |
|---|---:|---:|---:|---|---:|
| `n4-first-*` | 0.0011 | 0.0002 | 0.0007 | 3.60, 5.36, 5.45, 6.00 (the same in every run to 0.0002) | 0.0005 at most |
| `n4-final-*` | 0.0020 | 0.0004 | 0.0011 | 2.88, 3.01, 3.24, 3.65 | 0.0002 |
| `n4-bold-*` | 0.018; `ds002422` 0.043 | 0.011; 0.056 | 0.047; 0.13 | 10.1, 10.6, 15.4, 22.0 | 0.006; 0.12 |
| `n4-fmap-*` | 0.0012 | 0.0013 | 0.0035 | 9.13, 11.87 | 0.0006 |
| the same calls, headers turned by 1 to 16 thousandths of a radian (4.1) | `n4-fmap`: 8 and 29; `n4-bold-ds002422`: 0.27 | **12 and 14**; 0.26; the three other references 0.014 at most | 39 and 44; 0.58 | | |

So for a magnitude ANTs has up to eight answers about 10 % apart, and the header's last bit picks one; between runs that take the same voxels it is steady. `turned-*` keeps 16 such runs of each functional reference and magnitude: with the exact rule of 4.1 the model meets some of them within 0.02 %.

## 8. The rest of the program

### 8.1 Two and four dimensions
The same mathematics with 2 or 4 axes. In 4D the time axis is not shrunk but has spans of its own (`D` then counts seconds).

### 8.2 Refusals **(observed**, `command_line.py`; ANTs explains most only with `-v 1`, larmorx always, on standard error: ANTS-45**)**

| What is wrong | ANTs | larmorx |
|---|---|---|
| no words | the short help on standard error, status 1 | the same |
| no `-i`; and no `-d` either | status 1; `No input images were specified.  Specify an input image with the -i option` | the same; `Input image not specified.` |
| `-d 5` | `Unsupported dimension`, status 1 | the same |
| an unknown option | `ERROR:  Invalid flag provided nonsense`, `ERROR:  Invalid command line flags found! Aborting execution.`, status 1 | the same |
| an image that is not there | ` file <file> does not exist . ` and a crash (signal 11) | the message, status 1 |
| a mask that is not there | the message, then runs with a mask of ones, status 0 | an error, status 1 (ANTS-36) |
| a weight that is not there | the message, then runs without, status 0 | the same as ANTs |
| a mask on another grid | aborts: `Inputs do not occupy the same physical space!` | the message, status 1 |
| a weight on another grid | status 1 | the message, status 1 |
| `-b [2x2]` in 3D | `Incorrect mesh resolution`, status 1 | the same |
| `-s 2.5`, `-s two` | aborts: `ERROR: Unable to convert` | the message, status 1 |
| an unknown ending, a folder that is not there | aborts after the run, nothing written | the message, status 1 (before the run is better: FREE) |
| a weight or mask of zeros | runs: field 1, status 0 | the same |

### 8.3 The registered defects
| Defect | ANTs | By default |
|---|---|---|
| ANTS-35 | values without brackets pass unnoticed | read |
| ANTS-36 | a mask that is not there: ones | an error |
| ANTS-37 | the result depends on the thread count | it does not |
| ANTS-38 | the first voxel of `Ω`, when it holds the smallest value, is left out of the range and gets the map's last value | the true range |
| ANTS-39 | 64, 128, 256 bins: an array twice as long | 4.3's `P` |
| ANTS-40 | voxels of 0 and below inside the histogram and the fit | left out |
| ANTS-162 | lattice and padding sized from the header's millimetres without a limit: an image in metres fills the machine | the memory needed is computed first, and refused beyond the machine's or `LARMORX_MEMORY_LIMIT` |
| **new (ITK-178)** | which voxels a shrunk image takes hangs on rounding errors when two are as near (4.1) | the later one |
| **new (ANTS-239)** | an image of one value (or `Ω` of one value): a field out of a division by 0 (a constant 7 becomes 0.45 to 0.88, the field 8 to 15.7, observed) | the field is 1 |

A clean room gives the default column, and says on standard error, as larmorx's programs do, when a corrected defect changed the result (`docs/api/upstream-defects.md`). `reproduce` is the replica's.

## 9. How the mathematics was checked
The spec writer's model of 4.1 to 4.6, written from this text (the fit axis by axis), beside ANTs on one thread, the largest relative difference of the field: ten calls on made images of 30 × 34 × 28 voxels (defaults, spans given, a distance of 40 and of 200 mm, a weight, a mask, a mask with halves, other sharpening, order 2, zeros kept
as ANTs keeps them): 4e-7 to 3e-4, and 1.4e-3 with the defaults, where the last level has more control points than voxels and ANTs' single precision decides; the convergence values agree within 5e-4 of themselves.
On fMRIPrep's calls, with ANTs on 1 and 4 threads: the shape of the field within 0.0002 % (first correction), 0.0005 to 0.002 % (final), 0.0001 to 0.007 % (three functional references), 0.2 % (`n4-bold-ds002422`, which moves as much by itself); the two magnitudes within 0.02 % of the turned runs that take the same voxels, and 10 % from the others.
