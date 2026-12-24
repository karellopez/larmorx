# N4BiasFieldCorrection

`lx.ants.n4_bias_field_correction` (command line `larmorx ants N4BiasFieldCorrection`): N4 bias
field correction, as ANTs 2.6.5's `N4BiasFieldCorrection` computes it.

The port comes first, then the program's section, the source of its reference page on the
documentation site (`python -m larmorx_validation reference`), with its options table checked
against the code; then the speed, the behaviour worth knowing, ANTs' and ITK's defects as the
port corrects them, the differences by design and the Rust API.

## Ports

`N4BiasFieldCorrection` has one port, in `pip install larmorx`: **the replica**
(`crates/larmorx-ants`, `crates/larmorx-image`; Apache-2.0; Rust
`larmorx_ants::n4_bias_field_correction`, `larmorx_image::n4`), translated from ANTs 2.6.5's
`N4BiasFieldCorrection` on ITK 5.4.5's `N4BiasFieldCorrectionImageFilter` (Apache-2.0). Its
result does not depend on the thread count: it is always ANTs' one-thread result.

larmorx computes what ITK's C++ source defines. ANTs built by GCC 11.4 at `-O3` (Ubuntu
22.04's compiler) does not: GCC bug 110182 drops two float roundings of the B-spline fit, so
such a build gives slightly different N4 results
([findings](../findings/ants-n4.md), "GCC 11 miscompiles the fit").

## `N4BiasFieldCorrection`

<!-- reference
program: N4BiasFieldCorrection
group: ants
original: ANTs 2.6.5
python: larmorx.ants.n4_bias_field_correction
command-line: crates/larmorx-ants/src/cli/n4_bias_field_correction.rs
records: {replica: [ants-n4]}
evidence: ants-n4
-->

`N4BiasFieldCorrection` removes a smooth intensity bias field from an image. The method is N4
(Tustison et al., *N4ITK: Improved N3 Bias Correction*, IEEE TMI 29(6), 2010); fMRIPrep, sMRIPrep
and sdcflows run it on BOLD references, T1w images and field maps' magnitudes.

### Python (`N4BiasFieldCorrection`)

`lx.ants.n4_bias_field_correction(image, mask=None, weight=None, *, shrink_factor=4, convergence=((50, 50, 50, 50), 0.0), bspline_fitting=None, spline_order=3, histogram_sharpening=(0.15, 0.01, 200), rescale_intensities=False, dimension=None, n_threads=1, upstream_defects="fix")`

Returns an `N4Result`: `corrected` and `bias_field`, float32 images on the input's grid (the
bias field is always returned), and `iterations`, every iteration as `N4Iteration(level,
iteration, convergence)`. `image` is a path, an `lx.Image`, a nibabel image or `(array,
affine)`, read as `float`.

```python
import larmorx as lx

res = lx.ants.n4_bias_field_correction("sub-01_T1w.nii.gz")                 # ANTs' defaults
res.corrected.to_filename("sub-01_desc-n4_T1w.nii.gz")

# sMRIPrep's final N4: weight = WM probability, spline distance 200 mm, five levels
res = lx.ants.n4_bias_field_correction(
    t1w, weight=wm_probseg, shrink_factor=4,
    convergence=([50] * 5, 1e-7), bspline_fitting=200, n_threads=8,
)
corrected, bias = res.corrected, res.bias_field

# with a brain mask, rescaled to the input's range inside it (the command line's default)
res = lx.ants.n4_bias_field_correction(boldref, mask=brain_mask, bspline_fitting=200,
                                       rescale_intensities=True)
```

### Options of `N4BiasFieldCorrection`

| ANTs option | Python | Notes |
|---|---|---|
| `-d 2/3/4`, `--image-dimensionality` | `dimension` | default: the image's; a 4D file read with `-d 3` gives its first volume; in 4D the time axis is not shrunk but gets a spline too |
| `-i image`, `--input-image` | `image` | path, `lx.Image`, nibabel image or `(array, affine)`; read as `float` |
| `-x mask`, `--mask-image` | `mask` | N4 uses the voxels where the mask is not 0; outside it the output keeps the input's values |
| `-w weight`, `--weight-image` | `weight` | the fit weights each voxel by it; voxels with weight ≤ 0 are not used |
| `-s 4`, `--shrink-factor` | `shrink_factor=4` | `ShrinkImageFilter` along the spatial axes; 0 acts as 1 |
| `-c [50x50x50x50,0.0]`, `--convergence` | `convergence=((50, 50, 50, 50), 0.0)` | iterations per level (one level per entry) and the threshold that ends a level |
| `-b [200]`, `--bspline-fitting` | `bspline_fitting=200.0` | a spline distance in mm: the image is padded so that whole spans of 200 mm cover it |
| `-b [2x2x3]` | `bspline_fitting=(2, 2, 3)` | mesh elements per axis (control points = elements + order) |
| `-b [...,3]` | `spline_order=3` | |
| no `-b` | `bspline_fitting=None` | one element per axis (4 control points for cubic splines) |
| `-t [0.15,0.01,200]`, `--histogram-sharpening` | `histogram_sharpening=(0.15, 0.01, 200)` | the Gaussian's FWHM, the Wiener noise, the number of bins |
| `-r 0/(1)`, `--rescale-intensities` | `rescale_intensities=False` | **different default**: the command line rescales whenever a mask is given unless `-r 0`; Python rescales only when asked (as ANTsPy). Without a mask it never applies |
| `-o out` / `-o [out,bias]`, `--output` | the result | its `corrected` and `bias_field`, float32 images on the input's grid |
| `-v 1`, `--verbose` | the result | ANTs' progress lines; Python returns every iteration in the result's `iterations` |
| `--version` | (command line only) | the version line |
| `-h`, `--help` | (command line only) | ANTs' short and long help |
| `ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS` (or `NSLOTS`, as ITK reads them) | `n_threads` | **ANTs' result depends on it; larmorx's does not**: it always gives ANTs' one-thread result |
| `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce` ([Upstream defects](#upstream-defects-d13)) |

### Examples of `N4BiasFieldCorrection`

<!-- inputs: t1w.nii.gz=head -->

```python example
import larmorx as lx

# ANTs' defaults: four levels of 50 iterations, shrink factor 4.
res = lx.ants.n4_bias_field_correction("t1w.nii.gz")
res.corrected.data.dtype  # -> dtype('float32')
```

```bash example
larmorx ants N4BiasFieldCorrection -d 3 -i t1w.nii.gz -o [ corrected.nii.gz, bias.nii.gz ]
```

### Ports of `N4BiasFieldCorrection`

**The replica: status `validated`** against N4BiasFieldCorrection itself (its
[record](../validation/ants-n4.md), 2026-10-24, standard tier: 52 cases, 47 pass, 5 rejected by
both alike; 46 compared cases, in 2, 3 and 4 dimensions), on every command line fMRIPrep,
sMRIPrep and sdcflows give it:
- against the **unmodified ANTs 2.6.5 binary** at one thread: 29 of 46 cases bit-identical.
  The others differ only because glibc's `expf`, `logf`, `exp` and `sincos` are not always
  correctly rounded and larmorx's are; the differences are smaller than ANTs' own difference
  between thread counts in 14 of the 17 cases, up to 5.3 times that in three, and NCC is at
  least 0.9999999 (corrected images) and 0.9999998 (bias fields);
- against the **same binary run with glibc's `expf`, `logf`, `exp`, `log`, `sin`, `cos` and
  `sincos` replaced by CORE-MATH's correctly rounded ones** (`LD_PRELOAD`,
  `scripts/build_crmath_preload.sh`), which is the arithmetic larmorx uses: **46 of 46 cases
  bit-identical**. ANTs' own code is not changed; only those C-library functions are;
- the same against **fMRIPrep 25.2.6's own ANTs (2.6.2)**, on the 45 cases of the record before
  it: 45 of 45 bit-identical with CORE-MATH, 29 of 45 as built
  ([findings](../findings/ants-n4.md)).

**On the data panel** ([record](../validation/ants-n4-panel.md), 2026-10-26): all 64 N4 nodes of
the fourteen finished fMRIPrep oracle runs (the BOLD references, the brain extraction's and the
final anatomical corrections, the field maps' magnitudes; the 3.5-year-old, the glioma, the
stroke, strong motion, 1.5 T, 7 T, multiband-8 and multi-echo among them), each replayed from its
node with its inputs, and sMRIPrep's final options on five images fMRIPrep never corrects (the
7 T MP2RAGE, a 3 T MP2RAGE UNIT1, the 82-year-old's FLAIR, a glioma's T2w of 6 mm slices, the
stroke's T2w fitted outside its lesion): **69 of 69 bit-identical with CORE-MATH** (20 to the
unmodified ANTs; the others within 0.042 of ANTs' own difference between one thread and two or
three). The panel also checked the input-geometry check: a mask written from the T2w's affine
(2e-6 mm off) is refused by both.

## Speed

From the [benchmark](../benchmarks/ants-n4.md): sMRIPrep's N4 before the anatomical template
(ANTs' defaults) on a raw T1w (160×192×192) takes 8.7 s on one thread and 2.4 s on 12, against
55.2 s and 10.7 s for ANTs; fMRIPrep's BOLD reference 135 ms against 1.00 s. On the six command
lines measured, larmorx is 6.4–7.4× faster than ANTs on one thread, and 4.2–6.3× faster than ANTs
on 12 threads when both use 12.

## Behaviour worth knowing

From ANTs ([findings](../findings/ants-n4.md)):
- without `-c` ANTs uses four levels of 50 iterations and threshold 0;
- the log image keeps zero and negative values as they are, so without a mask a raw image's
  background is part of the histogram;
- with a mask, voxels outside it (mask almost 0) get the input's values back, and rescaling
  maps the corrected range in the mask (mask not 0) to the input's, changing only voxels where
  the mask is almost exactly 1;
- a spline distance pads the image with zeros (and its mask and weight); the outputs are cropped
  back;
- the mask and weight must share the input's grid (ITK's tolerance: 1e-6 of the first spacing).

## Upstream defects (D13)

ANTs' and ITK's deterministic defects are corrected by default and reproduced bit for bit on
request: `upstream_defects="reproduce"` in Python (`N4Options::upstream_defects` /
`DenoiseOptions::upstream_defects` in Rust), `LARMORX_UPSTREAM_DEFECTS=reproduce` on the
command line. A warning (on the command line a line on standard error) names the entry
wherever it changed the result ([upstream-defects.md](upstream-defects.md); each entry in the
[register](../findings/upstream-defects.md)).

| ID | ANTs (what `reproduce` gives) | larmorx's default |
|---|---|---|
| ANTS-38 | the histogram's range is found with `else if` from ∓`FLT_MAX`: the first voxel used always sets the maximum and is never compared with the minimum, so when it is the log image's unique minimum (with a mask, the mask's first voxel in memory order) it falls outside the histogram and is sharpened to the mapping's last value | the true range |
| ANTS-39 | the histogram is padded to `2^(ceil(logf(bins)/log(2)) + 1)` points: a power of two of bins (64, 128, 256) gets twice the size it needs | `2^(ceil(log2(bins)) + 1)`. The size changes only the FFTs' rounding, so the warning comes only where a voxel's sharpened value changes (rare) |
| ANTS-40 | the voxels N4 uses whose value is 0 or negative stay in its log image as they are (0 is the log of an intensity of 1; a negative value a log far below any tissue's), inside the histogram it sharpens and the bias field's fit; without a mask (every fMRIPrep call), a zero background, zero-filled voxels and negative values are fitted like tissue | they are left out of the histogram, the fit and the convergence measure, as a mask of the positive voxels would leave them (decided 2026-10-23: measured on fMRIPrep's 25 N4 calls, then rule A); the warning gives their count. Measured: 16 of the 25 calls include such voxels; the field changes far beyond ANTs' thread band, corrects known fields better on phantoms, and on one run (ds005454's final N4, 43 negative values) repairs a correction ANTs left flat ([investigation](../../validation/investigations/ants-40-n4-nonpositive/README.md)) |
| ANTS-35 | `-c`, `-b` and `-t` without brackets set nothing: `-c 50x50`, `-b 200` and `-t 0.15` leave ITK's defaults (one level of 50 iterations, threshold 0.001, 4 control points) | the value is read as the option's first parameter (`-c 50x50` is `-c [50x50]`) |
| ANTS-36 | a mask that cannot be read is replaced by ones and still counts as given (restoration and rescaling run) | an error (exit 1). `-r` without a mask does nothing, in both modes; a warning says so |
| ANTS-162 | the lattice (`ceil(extent / distance) + order` control points per axis, doubled at each fitting level) and the padding (up to `distance / spacing` voxels) are sized from the image's physical extent with no check: an image in metres or micrometres, or a 4D image's time axis, can need hundreds of GiB to terabytes, and ANTs fills the machine until it is stopped | the same lattice and padding (results unchanged wherever they fit), but larmorx first computes the memory it will need (12 bytes per control point of the largest level, 21 per padded voxel) and, above `LARMORX_MEMORY_LIMIT` (bytes, or `64G`, `512M`) or the machine's physical memory (1 TiB where it cannot be read), stops at once with the GiB needed and the likely cause (exit 1; Python `MemoryError`); `reproduce` attempts it as ANTs does |
| ANTS-03, ITK-02, ITK-08 | as for every ANTs program: names of fewer than 3 characters, the direction of a file with more dimensions than `-d`, `x.nii` read for `x.nii.gz` ([ImageMath](ants-image-math.md#upstream-defects-d13)) | as there |

## Deliberate differences

- **Threads**: the result does not depend on `n_threads` and equals ANTs' single-thread
  result. ANTs' changes with its thread count (by up to about 1e-3 relative on a T1w).
- **Maths**: `expf`, `logf` and `exp` are correctly rounded (CORE-MATH), the same on every
  platform; glibc's are not always, so ANTs as built can differ slightly
  ([findings](../findings/ants-n4.md#glibcs-math-in-n4)).
- Where ANTs aborts or crashes (an unreadable input, a value that is not a number, a mask on
  another grid), larmorx exits 1 with a message.
- `-v` prints ANTs' progress lines but not ITK's dump of the filter object.
- Images: NIfTI and ITK's other formats ([which, and what each can hold](ants-image-formats.md)); not yet
  MINC, JPEG 2000, DICOM, Bruker and GE Signa files.

## Rust

```rust
use larmorx_ants::n4_bias_field_correction::{n4_bias_field_correction, BSplineMesh, N4Options};

let options = N4Options {
    iterations: vec![50; 5],
    convergence_threshold: 1e-7,
    mesh: BSplineMesh::Distance(200.0),
    ..N4Options::default()
};
let out = n4_bias_field_correction(&input, None, Some(&weight), &options, n_threads, None)?;
// out.corrected, out.bias_field, out.iterations
```

The filter itself is `larmorx_image::n4::n4_bias_field`, on any grid with an optional mask and
confidence image; it returns the control-point lattice, which `larmorx_image::bspline::evaluate`
turns into a field of any size. `larmorx_image::shrink::{shrink_plan, shrink}` is ITK's
`ShrinkImageFilter` for any dimension and pixel type.
