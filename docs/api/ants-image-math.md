# ImageMath

`lx.ants.image_math` (the command line on in-memory images) and typed wrappers of its
operations: `lx.ants.image_arithmetic`, `add_to_zero`, `negative_image`,
`truncate_image_intensity`, `normalize_image`, `rescale_image`, `discrete_gaussian`,
`laplacian`, `gradient_magnitude`, `unsharp_mask`, `morphology`, `morphological_dilate`,
`morphological_erode`, `morphological_open`, `morphological_close`, `grayscale_dilate`,
`grayscale_erode`, `grayscale_open`, `grayscale_close`, `fill_holes`, `pad_image`,
`largest_component`, `distance_map`, `maurer_distance`, `extract_contours`,
`threshold_at_mean`, `replace_voxel_value`. Command line `larmorx ants ImageMath`. Every
operation of ANTs 2.6.5's `ImageMath`, in every dimension it has it for (since 2026-12-25); each with
its state is in [completeness/ants.md](../completeness/ants.md).

The port comes first, then the program's section, the source of its reference page on the
documentation site (`python -m larmorx_validation reference`), with its options table checked
against the code; then the speed, the typed functions, the command line's behaviour, the
behaviour worth knowing and ANTs' defects as the port corrects them.

## Ports

`ImageMath` has one port, in `pip install larmorx`: **the replica** (`crates/larmorx-ants`,
`crates/larmorx-image`; Apache-2.0; Rust `larmorx_ants::image_math` (operations),
`larmorx_ants::cli::image_math` (the dispatcher), `larmorx_image` (ITK filters)), translated
from ANTs 2.6.5 on ITK 5.4.5 (Apache-2.0).

## `ImageMath`

<!-- reference
program: ImageMath
group: ants
original: ANTs 2.6.5
python: larmorx.ants.image_math
command-line: crates/larmorx-ants/src/cli/image_math/mod.rs
records: {replica: [ants-image-math]}
evidence: ants-programs
-->

`ImageMath` applies one operation to an image (and to a second image or numbers): arithmetic,
intensity clipping and scaling, Gaussian filters, binary and grayscale morphology, hole filling,
padding, connected components, distance maps, filters, diffusion tensors, displacement fields,
metrics between two images, tables, time series and perfusion.

The operations ([the list with each one's state](../completeness/ants.md)):

| Group | Operations |
|---|---|
| arithmetic | `m`, `+`, `-`, `/`, `^`, `exp`, `max`, `abs`, `addtozero`, `overadd`, `Decision`, `total`, `mean`, `vtotal`, `Neg` |
| intensity | `TruncateImageIntensity`, `Normalize`, `RescaleImage`, `ThresholdAtMean`, `ReplaceVoxelValue` |
| gaussian | `G`, `Laplacian`, `Grad`, `UnsharpMask` |
| morphology | `MD`, `ME`, `MO`, `MC`, `GD`, `GE`, `GO`, `GC`, `FillHoles`, `PadImage` |
| components | `GetLargestComponent`, `D`, `MaurerDistance`, `ExtractContours` |
| values and statistics | `Byte`, `WindowImage`, `SigmoidImage`, `FlattenImage`, `Finite`, `CorruptImage`, `PValueImage`, `HistogramMatch`, `NeighborhoodStats`, `CorrelationUpdate`, `PearsonCorrelation`, `CountVoxelDifference`, `MinMaxMean`, `Where`, `SetOrGetPixel` |
| voting | `MajorityVoting`, `MostLikely`, `AverageLabels` |
| grids and headers | `mresample`, `ExtractSlice`, `SetTimeSpacing`, `ClosestSimplifiedHeaderMatrix`, `CoordinateComponentImages`, `MakeImage`, `stack`, `stack2`, `TileImages`, `TriPlanarView`, `Project`, `Translate`, `CenterImage2inImage1`, `ReplicateImage`, `ShiftImageSlicesInTime`, `ConvertVectorToImage`, `ConvertImageToFile` |
| time series | `nvols`, `TimeSeriesMask`, `TimeSeriesAssemble`, `TimeSeriesDisassemble`, `TimeSeriesSubset`, `TimeSeriesSimpleSubtraction`, `SplitAlternatingTimeSeries`, `AverageOverDimension`, `PCASLQuantifyCBF`, `TimeSeriesInterpolationSubtraction`, `SliceTimingCorrection` |
| tables of a series | `TimeSeriesToMatrix`, `ComputeTimeSeriesLeverage`, `ThreeTissueConfounds`, `CompCorrAuto` |
| perfusion and magnetization transfer | `PASL`, `pCASL`, `PASLQuantifyCBF`, `MTR` |
| labels grown by fast marching | `PropagateLabelsThroughMask`, `oldPropagateLabelsThroughMask`, `FastMarchingExtension` (`FastMarchingSegmentation` is disabled in ANTs) |
| filters | `Sharpen`, `Canny`, `PeronaMalik`, `Convolve`, `InPaint`, `PoissonDiffusion` |
| vectors and displacement fields | `vm`, `v+`, `v-`, `vmresample`, `ExtractVectorComponent`, `ComponentToVector`, `FuseNImagesIntoNDVectorField`, `SetTimeSpacingWarp`, `ReplicateDisplacement`, `InvId`, `Lipschitz`, `KinematicTensor` |
| transforms | `ReflectionMatrix`, `MakeAffineTransform` |
| diffusion tensors | `4DTensorTo3DTensor`, `ComponentTo3DTensor`, `FSLTensorToITK`, `ITKTensorToFSL`, `ExtractComponentFrom3DTensor`, `SmoothTensorImage`, `TensorColor`, `TensorFA`, `TensorFADenominator`, `TensorFANumerator`, `TensorIOTest`, `TensorMeanDiffusion`, `TensorRadialDiffusion`, `TensorAxialDiffusion`, `TensorEigenvalue`, `TensorToVector`, `TensorToVectorComponent`, `TensorMask`, `TensorToPhysicalSpace`, `TensorToLocalSpace`, `ValidTensor` |
| metrics between two images | `NeighborhoodCorrelation`, `NormalizedCorrelation`, `Demons`, `Mattes` |
| tables of images and regions | `ConvertImageSetToMatrix`, `RandomlySampleImageSetToCSV`, `ConvertImageSetToEigenvectors`, `TimeSeriesRegionCorr`, `TimeSeriesRegionSCCA` |
| headers | `CompareHeadersAndImages`, `PH` |
| features | `BlobDetector`, `MatchBlobs`, `ConvertLandmarkFile` |
| labels | `LabelStats`, `ROIStatistics`, `LabelThickness`, `LabelSurfaceArea`, `DiceAndMinDistSum`, `RemoveLabelInterfaces`, `EnumerateLabelInterfaces`, `ClusterThresholdVariate`, `STAPLE`, `CorrelationVoting`, `Check3TissueLabeling`, `PureTissueN4WeightMask` |

They run in the dimensions ANTs has them for, which the completeness page lists: most in 2, 3 and 4,
the tensors in 3, the time series and their tables in 4. The Gaussian and morphology operations and
`NeighborhoodStats` work in all of the image's dimensions (a 4D image along time too).

### Python (`ImageMath`)

`lx.ants.image_math(operation, *operands, dimension=3, n_threads=1, upstream_defects="fix")`

Runs `ImageMath <dimension> <output> <operation> <operands...>` with images held in memory:
`lx.Image` objects, nibabel images and `(array, affine)` pairs are passed without files;
paths, numbers and strings are passed as on the command line (numbers as their shortest
round-trip text). Returns the image the operation writes, in the type and geometry ANTs
gives it. Raises `lx.ants.ImageMathError` with the program's messages when it fails or writes
nothing. `lx.ants.image_math_operations()` lists the implemented operations.

Operations that write several images or a text file, or print their result, go through
`lx.ants.image_math_outputs(operation, *operands, dimension=3, n_threads=1,
upstream_defects="fix")`, with the same arguments. It returns an `lx.ants.ImageMathOutputs`:

- `images`: the images by what the operation adds to the output's name: `""` for the output
  itself, `"0001"`, `"0002"` for `AverageLabels`, `"0"`, `"1"` for `CoordinateComponentImages`
  and `SplitAlternatingTimeSeries`, `"1000"` and on for `TimeSeriesDisassemble`, `"_Mask"` for
  `MajorityVoting` with a fraction;
- `text`: the text file's content (`ConvertImageToFile`, `CountVoxelDifference`, a transform of
  `ReflectionMatrix` or `MakeAffineTransform` as ITK's text);
- `texts`: every text file by what the operation adds to the output's name, where there are several;
- `printed`: what the operation prints (`PearsonCorrelation`, `MinMaxMean`, `Where`, `nvols`,
  `total`, `mean`, `Mattes`, `PH`).

An image of vectors or tensors has its components on the array's fifth axis, as in a NIfTI file
(`(x, y, z, 1, 3)` for a field, `(x, y, z, 1, 6)` for tensors). ITK tells displacement
fields, vectors and tensors apart by the NIfTI file's intent; the images `lx.ants` returns carry it,
and a nibabel image passed in keeps its own.

In-memory images are placed by their affine (the spatial axes) and their header's
repetition time (a fourth axis; spacing 1 without a header); files are read as ITK reads
them. Each operation also has a typed function, `lx.ants.truncate_image_intensity` and the
others the API page lists under "Typed functions".

```python
import larmorx as lx

# fMRIPrep's intensity clipping of the T1w before registration
t1 = lx.ants.truncate_image_intensity("sub-01_T1w.nii.gz", 0.01, 0.999, 256)

# The command line, on in-memory images (exactly the command-line code)
t1 = lx.ants.image_math("TruncateImageIntensity", "sub-01_T1w.nii.gz", 0.01, 0.999, 256)
both = lx.ants.add_to_zero(wm_mask, gm_mask)

# The Laplacian feature channel of fMRIPrep's brain extraction (ImageMath 3 out Laplacian in 1.5 1)
lap = lx.ants.laplacian(t1, 1.5, normalize=True)

# Several images, and a printed result
halves = lx.ants.image_math_outputs("SplitAlternatingTimeSeries", asl, dimension=4).images
r = float(lx.ants.image_math_outputs("PearsonCorrelation", t1, t2, mask).printed)

# sMRIPrep's mask clean-up steps (ImageMath MD 2, ME 10, FillHoles 2, PadImage 10)
mask = lx.ants.morphological_dilate("brain_mask.nii.gz", 2)
csf = lx.ants.morphological_erode(csf_mask, 10)
filled = lx.ants.fill_holes(gm_mask, 2)
padded = lx.ants.pad_image(mask, 10)
largest = lx.ants.largest_component(mask)
dist = lx.ants.maurer_distance(mask)  # signed, mm, negative inside
```

### Options of `ImageMath`

| ANTs argument (positional) | Python | Notes |
|---|---|---|
| 1 `ImageDimension` (2, 3, 4) | `dimension=3` | a path is read in that many dimensions |
| 2 `outputImage` | the result | in the type and geometry ANTs gives it |
| 3 `operation` | `operation` | ImageMath's name, case-sensitive (the implemented operations are listed above the Python call) |
| 4 and after: the operands | `operands` | images (paths, `lx.Image`, nibabel images, `(array, affine)`), numbers and strings, in the operation's order |
| `ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS` (or `NSLOTS`, as ITK reads them) | `n_threads` | the result does not depend on it |

### Examples of `ImageMath`

<!-- inputs: t1w.nii.gz=head mask.nii.gz=head-mask -->

```python example
import larmorx as lx

# fMRIPrep's clipping of the T1w's intensities, through the command line's code.
clipped = lx.ants.image_math("TruncateImageIntensity", "t1w.nii.gz", 0.01, 0.999, 256)
clipped.shape  # -> (40, 48, 40)
# sMRIPrep's dilation of a mask by 2 voxels, through its typed function.
dilated = lx.ants.morphological_dilate("mask.nii.gz", 2)
dilated.data.dtype  # -> dtype('float32')
```

```bash example
larmorx ants ImageMath 3 clipped.nii.gz TruncateImageIntensity t1w.nii.gz 0.01 0.999 256
larmorx ants ImageMath 3 laplacian.nii.gz Laplacian t1w.nii.gz 1.5 1
larmorx ants ImageMath 3 dilated.nii.gz MD mask.nii.gz 2
larmorx ants ImageMath 3 filled.nii.gz FillHoles mask.nii.gz 2
```

### Ports of `ImageMath`

**The replica: status `validated`** for the operations the pipelines call and `experimental` for
those on values, votes, grids, time series, perfusion and labels (2026-12-23 and 24; the final validation phase's evidence
is to come), against ImageMath itself (its [record](../validation/ants-image-math.md),
2026-12-24): 764 cases, 612 with outputs compared, 606 bit-identical, 94 rejected by both alike (or
that ANTs cannot run); every output has ANTs' exact header bytes, and every text file and printed
line its exact characters. Of the 6 others, 4 are `^`, where ANTs calls glibc's `powf`, which is
not correctly rounded; larmorx's is, so up to 35 of 35,840 voxels differ by one ulp
([why](../findings/platform-math.md#powf)); 2 are grayscale morphology on an image made to hold
`-0.0` next to `+0.0`, where only the sign of a zero result differs
([why](../findings/ants-morphology.md#grayscale-morphology)). Every Gaussian case is
bit-identical (fMRIPrep's `Laplacian 1.5 1` on real T1w, boldref and template images included),
and so is every other morphology case (sMRIPrep's `MD 2/5`, `ME 2/10`, `FillHoles 2` and
`PadImage ±10` on real masks included), every component and distance-map case, and every case of
the operations on values, votes, grids and time series (each option, each dimension ANTs has the
operation for, real T1w, probability maps, boldref and BOLD series among them).
The corrections of ANTS-167, -169, -175, -180, -184, -196, -197, -199 to -203, -207 to -209, -212
and ITK-118 are checked against NumPy and SciPy, or against images whose answer is known.
Compared with ANTs' defects reproduced (`LARMORX_UPSTREAM_DEFECTS=reproduce`); the record's "D13
fix pass" lists what larmorx's default changes. One more case, `FillHoles 0.5` with a hole on the
first slice, compares everything but the values, which ANTs takes from memory outside the image
(ANTS-19).

**On the data panel** ([record](../validation/ants-image-math-panel.md), 2026-10-27): every
ImageMath node of the fourteen finished fMRIPrep oracle runs (378 nodes, 365 distinct calls:
sMRIPrep's brain extraction and template steps, the BOLD references' and field maps' masks),
each replayed from its node with its inputs, and nine calls on the panel's images (truncation of
the 7 T MP2RAGE, a FLAIR and a 1.5 T float T1w, Laplacians of a glioma's and an older adult's
T2w, the stroke lesion mask's components, morphology and holes, a 600-volume multiband-8 series
times a scalar): **374 of 374 bit-identical, header bytes included**.

## Speed

From the [benchmark](../benchmarks/ants-programs.md): fMRIPrep's
`TruncateImageIntensity 0.01 0.999 256` on a raw T1w takes 234 ms on one thread and 83 ms on
12, against 388 ms and 175 ms for ANTs; `addtozero`, `Normalize`, `RescaleImage` and
`ImageMath 4 m` are 1.3–2.7× faster on one thread and up to 5× with threads. Reading the
gzipped input is most of the time. The Gaussian operations
([benchmark](../benchmarks/ants-gaussian.md)): fMRIPrep's `Laplacian 1.5 1` on a raw T1w takes
351 ms on one thread and 128 ms on 12, against 1.23 s and 277 ms for ANTs (7 ms against 52 ms
on a boldref); `Grad 1` 306 ms against 1.23 s; `G 2` 119 ms against 716 ms. The morphology
operations ([benchmark](../benchmarks/ants-morphology.md)) on a 1 mm brain mask: `ME 10`
278 ms on one thread and 72 ms on 12, against 956 ms for ANTs (which does not gain from
threads here); `MD 2` 130 ms against 248 ms; `FillHoles 2` 68 ms against 2.91 s;
`GetLargestComponent` 55 ms against 240 ms; `D` 547 ms against 2.90 s (both sequential);
`MaurerDistance` 213 ms against 518 ms (58 ms against 115 ms on 12 threads); `GD 2` on a
raw T1w 170 ms against 1.84 s.

The operations on values, votes, grids and time series, first estimates of 2026-12-23 on a busy
machine (whole program, best of three, one thread and four; the
[benchmark suite](../benchmarks/README.md) `ants-image-math` measures them again on a quiet one):
on a raw T1w `PValueImage` 3.2 s and 1.2 s against 4.5 s and 4.2 s for ANTs, `HistogramMatch`
0.63 s and 0.51 s against 1.34 s and 1.42 s, `NeighborhoodStats` 2.9 s and 0.9 s against 6.6 s
and 2.4 s (the mean, radius 1), `CorrelationUpdate` 0.21 s against 0.76 s, `stack` of two T1w
0.52 s against 2.10 s, `Translate` 0.63 s and 0.39 s against 0.71 s and 0.72 s,
`AverageOverDimension` of a BOLD series 0.25 s against 0.47 s. Of 2026-12-24, the same way: `CompCorrAuto`
of a BOLD series 3.5 s and 1.3 s against 7.6 s and 8.7 s, `DiceAndMinDistSum` with distances 4.4 s and
1.7 s against 18.6 s and 18.9 s, `LabelStats` of an aseg 0.14 s against 0.81 s, `LabelThickness` 0.38 s
against 0.55 s, `CorrelationVoting` 0.78 s and 0.39 s against 0.90 s and 0.94 s, `STAPLE` of three
masks 0.30 s and 0.16 s against 0.30 s and 0.33 s, `TimeSeriesInterpolationSubtraction` 5.8 s and
2.4 s against 6.3 s and 3.4 s.

Of 2026-12-25, processor time on one thread, on images of 176 × 208 × 176 voxels of a busy machine (first estimates; both
programs' answers the same): `PropagateLabelsThroughMask` with two labels 4.3 s against 7.7 s for ANTs, `Canny` 0.9 s against
1.6 s, `PeronaMalik` (5 iterations) 2.1 s against 3.3 s, `PoissonDiffusion` (10) 0.2 s against 0.9 s, `NeighborhoodCorrelation`
(radius 3) 3.5 s against 19.7 s, `Mattes` 1.0 s against 1.6 s, `BlobDetector` 25 s against 57 s, `KinematicTensor` 1.1 s against
1.8 s, `TensorFA` 4.4 s against 5.5 s, `SmoothTensorImage` 12.3 s against 14.9 s, `TensorToPhysicalSpace` 1.9 s against 2.7 s.
None needs more memory than ANTs.

## Typed functions

Each takes an image (path, `lx.Image`, nibabel image or `(array, affine)`), returns an
`lx.Image` with float32 voxels and the input's affine and header, and has an explicit
`n_threads` (the result does not depend on it). Paths are read as ITK reads them; arrays are
converted to float32 as a C++ `static_cast` converts them. The functions whose ANTs operation
has a defect (below, "Upstream defects") take `upstream_defects="fix"` or `"reproduce"`.

| ImageMath | Python | Notes |
|---|---|---|
| `m`, `+`, `-`, `/`, `^`, `exp`, `max`, `abs`, `addtozero`, `overadd`, `Decision`, `total`, `mean` | `image_arithmetic(image, operation, operand=1.0)` | `operation`: ImageMath's name or `multiply`, `add`, `subtract`, `divide`, `power`, `exp`, `max`, `abs`, `addtozero`, `overadd`, `decision`, `total`, `mean`. `operand`: a number or an image (read at `image`'s voxel indices) |
| `addtozero a b` | `add_to_zero(a, b)` | |
| `Neg a` | `negative_image(a)` | |
| `TruncateImageIntensity a lo hi bins mask` | `truncate_image_intensity(a, lower_quantile=0.025, upper_quantile=None, bins=64, mask=None)` | `upper_quantile` defaults to `1 - lower_quantile` |
| `Normalize a` / `Normalize a 1` / `Normalize a mask` | `normalize_image(a)` / `normalize_image(a, by_mean=True)` / `normalize_image(a, mask)` | |
| `RescaleImage a min max` | `rescale_image(a, minimum, maximum)` | |
| `G a sigma` | `discrete_gaussian(a, sigma)` | `DiscreteGaussianImageFilter`, variance `sigma²` (in float) in mm², maximum error 0.01, kernels of at most 32 voxels each side; `sigma`: one or one per axis |
| `Laplacian a sigma normalize` | `laplacian(a, sigma=1.0, normalize=False)` | `LaplacianRecursiveGaussianImageFilter`, sigma in mm; fMRIPrep's `Laplacian a 1.5 1` is `laplacian(a, 1.5, normalize=True)` (ANTs reads the flag from the sigma's argument, ANTS-16 below) |
| `Grad a sigma normalize` | `gradient_magnitude(a, sigma=1.0, normalize=False)` | `GradientMagnitudeRecursiveGaussianImageFilter`, sigma in mm |
| `UnsharpMask a amount radius threshold physical` | `unsharp_mask(a, amount=0.5, radius=1.0, threshold=0.0, radius_in_physical_units=False)` | `UnsharpMaskImageFilter` in float; `radius` is the Gaussian's sigma |
| `MD a r value` | `morphological_dilate(a, radius=1, value=1.0)` | ITK's `BinaryDilateImageFilter` with its ball (offsets with `Σ o² ≤ r(r+1)`, in voxels); `value` is the foreground |
| `ME a r value` | `morphological_erode(a, radius=1, value=1.0)` | `BinaryErodeImageFilter` (the border does not erode), as a 0/1 mask: 1 where the voxel is still `value` after the erosion (ANTs: 1 where the eroded value and the input exceed 0.5, ANTS-17) |
| `MO a r value`, `MC a r value` | `morphological_open(...)`, `morphological_close(...)` | the binary opening (removed voxels set to 0, or to 1 when `value` is 0; ANTs: 0, ANTS-17) and closing (padded by `r` first; voxels that do not end as `value` keep their input) |
| `GD a r`, `GE a r`, `GO a r`, `GC a r` | `grayscale_dilate(a, radius=1)`, `grayscale_erode`, `grayscale_open`, `grayscale_close` | maximum / minimum over the ball; opening and closing pad by `r` |
| any of the eight | `morphology(a, operation, radius=1, value=1.0)` | `operation` is ImageMath's name |
| `FillHoles a p` | `fill_holes(a, hole_param=2.0)` | the background regions other than the largest set to 1 (all of them for 2; by their share of object neighbours for `p ≤ 1`) |
| `GetLargestComponent a n` | `largest_component(a, min_size=50)` | 1 in the largest face-connected component(s) of the voxels in `[0.25, 1e9]` (ties keep all of them), 0 elsewhere; components under `n` voxels are dropped first, and if none is left every voxel becomes 0 (ANTs: 1, ANTS-20) |
| `D a` | `distance_map(a)` | ITK's Danielsson map: the distance (mm) to the nearest non-zero voxel; sequential, as ITK's |
| `MaurerDistance a f` | `maurer_distance(a, foreground=1.0)` | ITK's signed Maurer map of the voxels equal to `f`: the distance (mm) to the object's inner contour, negative inside, `-0.0` on the contour |
| `ExtractContours a full` | `extract_contours(a, fully_connected=True)` | ITK's `LabelContourImageFilter`, every distinct value a label (ANTs truncates them to integers, ANTS-23) |
| `ThresholdAtMean a f` | `threshold_at_mean(a, fraction=1.0)` | 1 where `mean·f ≤ v ≤ max` (float mean in image order) |
| `ReplaceVoxelValue a lo hi v` | `replace_voxel_value(a, low, high, value)` | voxels in `[lo, hi]` become `v` |
| `PadImage a p value` | `pad_image(a, pad, value=0.0)` | `int(p)` voxels of `value` added on each side of every axis (removed if negative); the origin moves so voxels keep their positions (ANTs: a fractional `p` grows by `int(2p)` and shifts by `int(p)`, ANTS-22) |

## Values, votes, grids and time series

The operations of these groups are called through `lx.ants.image_math` (one image) and
`lx.ants.image_math_outputs` (several images, text files, or what the program prints), with the
command line's operands in its order. `d` is the dimension.

| Operation and operands | What it writes | Notes |
|---|---|---|
| `Byte a` | uint8 | the range stretched to 0-255, truncated |
| `WindowImage a inMin inMax outMin outMax` | float32 | below the window `outMin`, above it `outMax` |
| `SigmoidImage a [alpha=1] [beta=0]` | float32 | `1 / (1 + exp(-(v - beta) / alpha))` |
| `FlattenImage a [f=1]` | float32 | values above `f · max` become `f · max` |
| `Finite a [value=0]` | float32 | NaN and infinities become `value` (a NIfTI file's are read as 0 already) |
| `CorruptImage a [noise=1] [variance=1]` | float32 | uniform noise from C's `rand()` with seed 1, then a Gaussian (variance in voxels²; none for 0) |
| `PValueImage a [dof=1]` | float32 | the one-sided p-value of t statistics |
| `HistogramMatch a ref [bins=255] [points=64] [atMean=0]` | float32 | ITK's histogram matching |
| `NeighborhoodStats a which radius` | float32 | 0 mean, 1 minimum, 2 maximum, 3 variance, 4 standard deviation, 5 skewness, 6 kurtosis, 7 entropy, over a box clipped to the image |
| `CorrelationUpdate a b [radius=2]` | float32 | `(a − b)` minus its mean over the box |
| `PearsonCorrelation a b [mask]` | prints | |
| `CountVoxelDifference a b mask` | a text file | the sum of `\|a − b\|`, it and the negative part per voxel × 100 |
| `MinMaxMean a` | prints | minimum, maximum, mean |
| `Where a value [mask] [tolerance=0]` | prints | the indices found, then their number |
| `SetOrGetPixel a (value \| Get) x y [z] [physical=0]` | float32, or prints | the position in voxels (truncated) or mm (LPS) |
| `MajorityVoting [fraction] a b ...` | int32 | with a fraction, a second image `<output>_Mask` marks the voxels without such a majority |
| `MostLikely threshold a b ...` | int32 | the number of the map with the largest value above the threshold |
| `AverageLabels a b ...` | float32, one per label | `out0001.nii.gz`, ...: the share of the images with the label |
| `mresample a b` | float32 | `b` stretched over `a`'s extent, on `a`'s grid |
| `ExtractSlice a k` | float32, `d − 1` dimensions | slice (volume) `k` of the last axis |
| `SetTimeSpacing a [s=1]` | float32 | the last axis' spacing |
| `ClosestSimplifiedHeaderMatrix a` | float32 | the direction along the nearest axes, the origin at two decimals |
| `CoordinateComponentImages a` | float32, one per axis | `<output>0.nii.gz`, ...: the voxels' coordinates (LPS mm) |
| `MakeImage x y [z] [t]` | float32 | zeros |
| `stack a b ...` | float32 | along the last axis; the headers must match |
| `stack2 a b` | float32 | along the last axis; sizes may differ |
| `TileImages columns a b ...` | float32, 2D | a mosaic |
| `TriPlanarView a [low=0.1] [high=0.1] [x] [y] [z]` | uint8, 2D | three slices side by side |
| `Project a axis which` | float32 | 0 sum, 1 maximum, 2 minimum |
| `Translate a x y [z] [t]` | float32 | each voxel from the position `(x, y, ...)` mm further, linearly |
| `CenterImage2inImage1 a b` | float32 | `b` with its centre of mass on the middle of `a`'s grid |
| `ReplicateImage a n spacing origin` | float32, `d + 1` dimensions | `n` copies along a new axis |
| `ShiftImageSlicesInTime a [shift=1] [axis=last]` | float32 | wraps around |
| `ConvertVectorToImage mask v` | float32 | the values of `v` in the mask's voxels |
| `ConvertImageToFile a [mask]` | a text file | the values on one line, six digits |
| `nvols a` | prints | the number of volumes |
| `TimeSeriesMask a mask` | float32 | 0 outside the mask in every volume |
| `TimeSeriesAssemble spacing origin a b ...` | float32, 4D | |
| `TimeSeriesDisassemble a` | float32, one per volume | `out1000.nii.gz`, `out1001.nii.gz`, ... |
| `TimeSeriesSubset a n` | float32, `n` volumes | `out100.nii.gz`, ... |
| `TimeSeriesSimpleSubtraction a [mean=0]` | float32 | volume `2k` minus `2k + 1`, or the mean of the pairs |
| `SplitAlternatingTimeSeries a` | float32, two series | `out0.nii.gz` and `out1.nii.gz` |
| `AverageOverDimension a axis` | float32, 3D | the mean along an axis |
| `TimeSeriesToMatrix a mask` | a table (`.csv`) or an image (`.mha`) | the table: a row per volume, a column `V0`, `V1`, ... per voxel of the mask (0.5 and more); the image: a column per volume |
| `ComputeTimeSeriesLeverage a k` | a table | each volume's mean distance from the mean volume, and that distance's difference from its `k` neighbours', over its own |
| `ThreeTissueConfounds a labels [csf=3] [wm=1]` | `<out>_compcorr.csv` | the mean signals: global (labels above 0), CSF, white matter |
| `CompCorrAuto a labels [n=4]` | `<out>_compcorr.csv`, `<out>_corrected`, `<out>_variance` | label 1 is the brain: its mean signal and `n` principal components of its 5 % most variable voxels (not taken about their means); its normalized series without them; its standard deviation |
| `TimeSeriesInterpolationSubtraction a [linear \| sinc \| bspline] [mean=0] [control] [label]` | float32 | the even volumes minus the odd ones, both interpolated at the same times (without the first and last; four at each end with the sinc) |
| `SliceTimingCorrection a [delay=TR/slices] [sinc \| bspline] [radius=4 \| order=3]` | float32 | slice `k`, acquired `k · delay` late, at its volume's start |
| `PASL a firstIsControl [M0]`, `pCASL ...` | float32, one dimension less | the blood flow of alternating volumes by the models of ANTs' help, in 1/ms; 2800 without `M0`, 0 where it is 0 |
| `PASLQuantifyCBF ratio M0 [TI1=700] [TI2=1900] [T1blood=1664] [Lambda=0.9] [Alpha=0.95] [SliceDelay=45]` | float32 | QUIPSS II's blood flow in ml/100 g/min (the times in ms) |
| `MTR m0 m1 [mask]` | float32 | `(m0 − m1) / m0` within 0 and 1 |
| `LabelStats labels [values]` | a table | per label: its mean position (LPS mm), the sum of the values, volume, voxels |
| `ROIStatistics names.txt labels [values]` | a table | per named label (the first name is label 1): the voxels with a value, their sum and mean, the label's mean position |
| `LabelThickness labels` | float32 | twice the label's volume over its voxels at the background, in mm |
| `LabelSurfaceArea labels [radius=1]` | float32 | the neighbours' values in reach times a voxel's face, over `radius^(d−1)` |
| `DiceAndMinDistSum a b [distances]` | a log, `<out>.csv`, two small images `<prefix>mds` and `<prefix>dice` | the labels both have: Dice, intersection over union, shares; with a third image, the mean distance between the regions and the distances on `a`'s surfaces |
| `RemoveLabelInterfaces labels` | float32 | 0 where a label touches another |
| `EnumerateLabelInterfaces labels [colors] [fraction=0.1]` | float32; `face<out>`, 2D; `colors` | each interface voxel's pair of labels as a number; the shares of each label's interface; the labels in up to six colours |
| `ClusterThresholdVariate a mask [size=50]` | float32 | `a` without its face-connected clusters under that size inside the mask |
| `STAPLE confidence a b ...` | float32, one per label | `out0001.nii.gz`, ...: the label's probability |
| `CorrelationVoting target images... labels... [radius=5]` | int32 | where the labels disagree, the one whose images correlate most with the target around the voxel |
| `Check3TissueLabeling prior1 prior2 prior3 posterior1 posterior2 posterior3` | writes over the output (the segmentation) and the posteriors | labels 1, 2 and 3 renamed so that they overlap best with the largest prior |
| `PureTissueN4WeightMask p1 p2 ...` | float32 | `Σᵢ pᵢ · Πⱼ≠ᵢ (1 − pⱼ)` |

### Fronts, filters, metrics, tables and features

| Operation and operands | What it writes | Notes |
|---|---|---|
| `PropagateLabelsThroughMask speed labels [stop=100] [topology=0]` | float32 | each label grown by fast marching through the voxels whose speed is above 0; the earliest front wins. Topology 1: no label may change its topology; 2: no handles |
| `oldPropagateLabelsThroughMask speed labels [stop=100] [topology=0]` | float32, `_speed`, `_label` | the same with ANTs' older filter; the arrival times and the last label's front |
| `FastMarchingExtension speed label values` | float32 | the values on the label's contour carried through the image; inside the label its own values |
| `Sharpen a [spacing=1]` | float32 | the image minus its Laplacian, back to the image's mean and range |
| `Canny a sigma lower upper` | float32 | edges: 1 |
| `PeronaMalik a iterations [conductance=0.25]` | float32 | anisotropic diffusion |
| `Convolve a kernel [normalize=1]` | float32 | |
| `InPaint a iterations [reach]` | float32 | voxels of 0 filled from their neighbours |
| `PoissonDiffusion a labels [sigma=1] [label=1] [iterations=500] [threshold=1e-10]` | float32 | the image diffused inside the label |
| `NeighborhoodCorrelation a b [radius=5] [mask]`, `NormalizedCorrelation a b [mask]`, `Mattes a b [bins=32] [mask]`, `Demons a b [mask]` | prints | ANTs' registration metrics at the identity |
| `ConvertImageSetToMatrix rows mask a b ...` | float32, 2D, or a `.csv` | the images' values in the mask, a row (1) or a column (0) per image |
| `RandomlySampleImageSetToCSV n a b ...` | a `.csv` | the seed is fixed (`ANTS_RANDOM_SEED` sets it); ANTs takes the clock |
| `ConvertImageSetToEigenvectors n mask a b ...` | a `.csv` per label | the images' means and the first `n` eigenvectors |
| `TimeSeriesRegionCorr labels series [smallest=3]` | float32, 2D | the regions' correlations; the series is a matrix, a row per time point |
| `TimeSeriesRegionSCCA labels series` | float32, 2D | zeros for one region; an error for more, where ANTs crashes |
| `CompareHeadersAndImages a b` | float32 | `b` with the errors of its header repaired by `a`'s |
| `PH a` | prints | the size, spacing, origin and direction |
| `BlobDetector a n [b out_b n_match [radius=20] [tolerance=0.02]]` | float32 (two images) | the `n` strongest blobs, each as its scale σ (rounded) at its centre; with a second image, the pairs of blobs that match, by number |
| `MatchBlobs a landmarks b [n] [radius=5] [tolerance=0.02]` | `<prefix>lm1`, `lm2`, `conf2`, two tables | the landmarks of `a` found in `b` |
| `ConvertLandmarkFile in` | `.txt` or `.vtk` | points with labels from a text, VTK or image file |

### Vectors, displacement fields, transforms and tensors

| Operation and operands | What it writes | Notes |
|---|---|---|
| `vm a b`, `v+ a b`, `v- a b` | vectors | `b` a vector image or a number |
| `vmresample a b` | vectors | `b` stretched over `a`'s extent, on `a`'s grid |
| `ExtractVectorComponent v k` | float32 | component `k`, from 0 |
| `ComponentToVector *components` | vectors | `*` stands for `x`, `y`, `z` |
| `FuseNImagesIntoNDVectorField x y [z]` | vectors | |
| `SetTimeSpacingWarp field s` | vectors | the last axis' spacing |
| `ReplicateDisplacement field n spacing origin` | vectors, `d + 1` dimensions | `n` copies along a new axis, whose component is 0 |
| `InvId field inverse` | float32 | the distance (mm) each point is off after both |
| `Lipschitz field` | float32 | the field's largest stretching from each voxel; the maximum is printed |
| `KinematicTensor field which` | nine components, or a tensor | the deformation gradient (`d`), Lagrangian (`l`) and Eulerian (`e`) strain, the Cauchy-Green tensors (`rc`, `lc`), the stretches (`rs`, `ls`) |
| `ReflectionMatrix a axis` | a transform (`.mat`, `.txt`) | reflects about the image's centre of mass |
| `MakeAffineTransform 1` | a transform | the identity |
| `4DTensorTo3DTensor a` | tensors | six volumes (the upper triangle) or seven (b = 0 first) |
| `ComponentTo3DTensor prefix extension` | tensors | from `<prefix>xx<extension>`, `xy`, ... |
| `FSLTensorToITK a`, `ITKTensorToFSL t` | tensors; 4D | FSL's six volumes, mirrored in x where the image's determinant is positive |
| `ExtractComponentFrom3DTensor t which` | float32 | `xx`, `xy`, `xz`, `yy`, `yz`, `zz` |
| `SmoothTensorImage t sigma` | tensors | the tensors' logarithms smoothed by a Gaussian (mm) |
| `TensorFA`, `TensorFANumerator`, `TensorFADenominator`, `TensorMeanDiffusion`, `TensorRadialDiffusion`, `TensorAxialDiffusion t` | float32 | |
| `TensorEigenvalue t k` | float32 | 0 the smallest, 2 the largest |
| `TensorColor t [mask]` | RGB | the main direction's colour, times the fractional anisotropy |
| `TensorToVector t k` | vectors | the direction of eigenvalue `k` (2 the largest) |
| `TensorToVectorComponent t k` | float32 | 0 to 2: a component of the main direction; 3 to 8: an element of the tensor |
| `TensorMask t mask [md=0]` | tensors | outside the mask 0, or isotropic |
| `TensorToPhysicalSpace t`, `TensorToLocalSpace t` | tensors | between the image's axes and the physical ones |
| `ValidTensor t` | tensors | the eigenvalues' absolute values |
| `TensorIOTest t` | tensors | the image it read |

What ANTs really does in each, with the source's lines:
[findings/ants-image-math-operations.md](../findings/ants-image-math-operations.md).

## Command-line behaviour (as in ANTs)

| Situation | ANTs | larmorx |
|---|---|---|
| fewer than 4 arguments | usage, exit 1 (`--help`, `-h`: exit 0) | same |
| dimension not 2, 3 or 4 | " Dimension d is not supported ", exit 1 | same |
| dimension not a number | aborts (`std::stoi` throws) | message, exit 1 |
| unknown operation (case-sensitive) | " Operation op not found or not supported for dimension d", exit 1 | same |
| missing input file | " file f does not exist . ", then a crash (SIGSEGV) | the message, then exit 1 |
| an operation that reports an error and returns | exit 0 | exit 1 (ANTS-04) |
| `ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS` (or `NSLOTS`, as ITK reads them) | threads | threads (results do not depend on it) |

## Checked on known values

`SliceTimingCorrection` and `PASLQuantifyCBF` never give a result in ANTs 2.6.5, and `PASL` and `pCASL`
compute something else than the models ANTs' help states. For larmorx's default **no comparison with ANTs
is possible: it is checked on known values**, series made so that the right answer is known
([record](../validation/ants-image-math.md), "a result known independently").

| Operation | The series | How near the default comes | ANTs |
|---|---|---|---|
| `SliceTimingCorrection` | slow waves between 90 and 110, each slice sampled at its own time (0.3 s apart, a TR of 2.4 s) | at most 0.87 off (linear), 0.017 (`bspline`), 0.047 (`bspline 5`), 0.37 (`sinc`); uncorrected 6.2 | writes nothing |
| `PASL` | a flow of 20 to 80 ml/100 g/min put into 100 pairs of volumes by the published equation (QUIPSS II), with noise and a drift | an error of 1.69, of which the noise alone makes 1.76; 0.03 off on average | 13 times the flow |
| `pCASL` | the same by Wang et al.'s equation | 0.95, the noise alone 0.97; 0.04 off on average | −0.33 times the flow |
| `PASLQuantifyCBF` | the same as 100 difference images | 3.10, the noise alone 3.30; 0.03 off on average | aborts |

`PASL` and `pCASL` give the flow in 1/ms, as ANTs does; times 6,000,000 it is in ml/100 g/min.

## Behaviour worth knowing

All from ANTs (the defects among them are listed under "Upstream defects" below); details
and sources in [findings/ants-image-programs.md](../findings/ants-image-programs.md):
- **Operands** are numbers if `istringstream >> float` reaches the end (`2.nii` is a file,
  `7 ` with a trailing blank too).
- **`total` and `mean`** print the total (and total × voxel volume) or the mean.
- **`addtozero` / `overadd`** treat values within `FloatAlmostEqual` of 0 (like 1e-9) as 0.
- **`TruncateImageIntensity`** counts positive, finite voxels inside the mask (read as
  `int`, so ≥ 1) and clips every voxel.
- **Non-finite input values are read as 0** (ITK's NIfTI reader), so NaN never reaches an
  operation (ITK-06, kept in both modes by decision, 2026-10-23: [io.md](io.md)).
- `Neg`, `TruncateImageIntensity`, `Normalize`, `RemoveLabelInterfaces`, `EnumerateLabelInterfaces`,
  `ClusterThresholdVariate` and `CompCorrAuto` keep the input's `descrip` in the output
  header (they write the image they read); most others do not.
- **Random numbers**: `RandomlySampleImageSetToCSV` and `MatchBlobs` draw voxels with a generator ANTs
  seeds from the clock, so no two of its runs agree. larmorx takes the same seed every time, or
  `ANTS_RANDOM_SEED`'s; with ANTs' seed its answer is ANTs' byte for byte
  (`validation/investigations/ants-clock-seed/`).
- **Fronts**: a label's contour is where ITK's marching starts; voxels of speed 0 and below are never
  entered. The labels' order is the order of arrival, ties by the voxels' order in memory.
- **The blob detector** crashes in ANTs with more than one thread (ANTS-60 of the register); larmorx
  gives ANTs' answer of one thread for any number of them.
- **Gaussian operations** ([findings](../findings/ants-gaussian-filters.md)): the recursive
  filters need at least 4 voxels along every axis (ITK throws; larmorx exits 1) and treat
  the image edges as extending to infinity; a sigma ≤ 0 becomes 0.5 for `Laplacian` and
  `Grad`.
- **Morphology** ([findings](../findings/ants-morphology.md)): radii are in voxels and
  truncated (`2.9` is 2; `-1` makes ANTs abort); `ME`'s output is 0/1; in ANTs it keeps
  voxels that are above 0.5 but not the foreground (a label 2 stays 1) and `MO r 0` is a
  dilation of the zeros (the opening's eroded voxels become 0, the foreground), both corrected
  by default (ANTS-17); the binary erosion does not erode at the image border. Their outputs and `PadImage`'s have no `descrip`; `FillHoles` writes
  the image it read (keeping it). `PadImage` needs its pad argument (ANTs crashes without
  it) and crashes ANTs when an axis would end with 0 or fewer voxels.
- **Components and distance maps** ([findings](../findings/ants-morphology.md)):
  `GetLargestComponent` keeps every component of the largest size; it writes the image it
  read (keeping its `descrip`). `D` is Danielsson's
  propagation, not an exact Euclidean transform, and an image without non-zero voxels gets
  distances near `2·max(size)` mm; `MaurerDistance` gives `∓1.8446743e19` when there is
  nothing to measure from. ANTs' `ExtractContours` truncates values to integer labels (1.7
  is 1, 0.6 is 0; corrected by default, ANTS-23). `ThresholdAtMean` with a fraction above
  `max/mean` and `ReplaceVoxelValue` with fewer than three numbers make ANTs abort or
  crash; larmorx exits 1.

## Upstream defects (D13)

ANTs' deterministic defects are corrected by default and reproduced bit for bit on request:
`upstream_defects="reproduce"` in Python (`image_math` and the typed functions),
`LARMORX_UPSTREAM_DEFECTS=reproduce` on the command line. A warning (on the command line a
line on standard error, `larmorx: upstream defect ANTS-08 (ImageMath) corrected: ...`) names
the entry wherever it changed the result, in both modes
([upstream-defects.md](upstream-defects.md); each entry in the
[register](../findings/upstream-defects.md)).

| ID | ANTs (what `reproduce` gives) | larmorx's default |
|---|---|---|
| ANTS-03 | a file name of fewer than 3 characters is neither read nor written, silently, and the arithmetic, `TruncateImageIntensity`, `Normalize`, morphology, `GetLargestComponent` and `D` operations write no name of 3 characters or fewer; `PadImage` reads no such name (and crashes) | read and written like any other name; the warning comes when such a file was read or written |
| ANTS-04 | exit 0 after an operation that reports an error and writes nothing | exit 1 ( their failures are crashes in ANTs and exit 1 in both modes) |
| ANTS-05 | the operand of the arithmetic operations: `1e` and `-` are the number 0, `1e40` is `FLT_MAX`, no operand at all is the number 1 | a malformed or out-of-range number is an error; no operand is an error, except for `abs`, `exp`, `total`, `mean` and `vtotal`, where ANTs' 1 means the image alone |
| ANTS-06 | `ExtractContours` labels a negative value by its wrapped conversion (near 2^64; x86-64's answer to an undefined conversion) | no conversion: a negative value is a label like any other (ANTS-23), with a warning |
| ANTS-07 | images of different sizes: one is read (in `ClusterThresholdVariate` and `MTR` also written) at the voxel indices of the other, where another row or no voxel at all may stand. `reproduce` reads what ANTs reads, takes the reads beyond the image's memory as 0, and says how many there are | an error; an image that is larger along every axis is read at the same indices by the arithmetic, `mean`, `total` and the like |
| ANTS-08 | `/` divides only where the divisor is positive; other voxels keep the previous voxel's result | divides wherever the divisor is not 0, and writes 0 where it is |
| ANTS-09 | `total` and `mean` write the running sum into each voxel | every voxel holds the printed value (the total, or the mean) |
| ANTS-10 | `vtotal` writes an image of zeros (ANTs implements nothing for it) | an error |
| ANTS-11 | `Neg` finds the range with `else if`, so the minimum is missed on images whose values increase in memory order | the true range |
| ANTS-12 | `TruncateImageIntensity` finds the histogram's range with `else if`: the brightest voxel can fall outside the histogram | the true range |
| ANTS-13 | `Normalize` starts the range at a maximum of 0 and a minimum of 1e9 | the true range |
| ANTS-14 | `G` with a variance above about 709 voxels² writes NaN everywhere (the kernel's Bessel function overflows) | the kernel computed with exponentially scaled Bessel functions, so it stays finite; elsewhere ITK's kernel bit for bit |
| ANTS-15 | `G` with a sigma list of the wrong length prints "Incorrect sigma vector size" and returns the image unchanged, exit 0 | an error |
| ANTS-16 | `Laplacian` reads its normalize flag from the sigma's argument (`stoi("1.5")` is 1; `.5` aborts) | the flag from its own argument, as `Grad`; the warning comes when the two readings differ |
| ANTS-17 | `ME` makes 1 every voxel its erosion keeps that is above 0.5, so on a label map the other labels become 1, and a remaining foreground of 0.5 or less (`ME r 0.3`, `ME r 0`) becomes 0; `MO r 0` sets the voxels its erosion removes to 0, the foreground itself, so it only dilates the zeros | `ME`: the eroded foreground as a 0/1 mask (1 where the voxel is still the foreground after the erosion); `MO` with the foreground 0: the removed voxels become 1 (for a 0/1 mask, the opening of its zeros, the closing of its ones by duality). On a 0/1 mask with the foreground 1, every pipeline's call, both agree (decided 2026-10-23, rule A) |
| ANTS-19 | `FillHoles` with `p ≤ 1` counts neighbours outside the image at their unclamped offsets: the next row's voxels, or memory before or after the image on the first or last slice (undefined: `reproduce` takes it as background and warns) | neighbours outside the image are not counted |
| ANTS-20 | `GetLargestComponent` turns every voxel into 1 when no component is kept | every voxel 0 |
| ANTS-22 | `PadImage` with a fractional pad grows each axis by `int(2·pad)` but shifts the image by `int(pad)`: 2.5 adds 2 voxels before and 3 after; a negative fractional pad also moves the voxels by one more than the origin (a one-voxel shift in space) and leaves the last row of every axis the pad value | `int(pad)` voxels on each side, the voxels where the origin says (decided 2026-10-23, rule A); integer pads (sMRIPrep's ±10) are unchanged |
| ANTS-23 | `ExtractContours` labels each voxel by its value truncated to an unsigned integer: 1.2 and 1.7 are one label with no contour between them, values below 1 are background, a contour voxel holds the truncated value | every distinct value is a label (`±0` the background, every NaN one label) and a contour voxel keeps its value (decided 2026-10-23, rule A); integer labels are unchanged |
| ANTS-164 | `MinMaxMean`, `Where`, `nvols` and `SetOrGetPixel`'s `Get` print nothing, exit 0 | they print their answer |
| ANTS-165 | `SetOrGetPixel` with a position outside the image does nothing, exit 0 | an error |
| ANTS-166 | `Finite` reads its replacement value from the image's name | the value given |
| ANTS-167 | `PValueImage` gives a `t` between 0 and 1 one minus its p-value | the upper tail for every positive `t` |
| ANTS-168 | `MajorityVoting` names its second image right for `.nii.gz` only (`ou_Maskt.nii`; it aborts for `out.mha`) | `_Mask` before the extension |
| ANTS-169 | `AverageLabels` crashes at the first label | the images its help describes |
| ANTS-170 | numbered outputs are named by splitting the whole path at its first dot | the file's name is split |
| ANTS-171 | `PValueImage` with 0 or fewer degrees of freedom writes a step or nearly the normal distribution | an error |
| ANTS-172 | `PearsonCorrelation` and `CountVoxelDifference` sum in single precision: the third digit is off on a whole head | sums in double |
| ANTS-173 | `WindowImage` with a window whose minimum is not below its maximum writes NaN or two values | an error |
| ANTS-174 | `ClosestSimplifiedHeaderMatrix` rounds a negative origin towards zero | to the nearest hundredth |
| ANTS-175 | `ShiftImageSlicesInTime` with a negative shift shifts by 2³² minus it, modulo the length | backwards |
| ANTS-176 | `mresample` with a number writes zeros | an error |
| ANTS-177 | `ConvertImageToFile` crashes without its optional mask | every voxel |
| ANTS-178 | `TileImages` places the tiles by the last image's size | by the largest |
| ANTS-179 | `Project` with an unknown projection writes nothing, exit 0 | an error |
| ANTS-180 | the mean along an axis is the sum over `n + 1` | over `n` |
| ANTS-181 | `TimeSeriesAssemble` copies volumes of other sizes by index | an error (a larger one in both modes) |
| ANTS-182 | `PCASLQuantifyCBF` does nothing, exit 0 | an error |
| ANTS-183 | `TimeSeriesSubset` of 0 volumes writes nothing, exit 0 | an error |
| ANTS-184 | `SplitAlternatingTimeSeries` aborts for every series | the two halves, each with twice the repetition time |
| ANTS-185 | `ClosestSimplifiedHeaderMatrix` on an image turned by 30 to 60 degrees writes a direction ITK cannot read | the nearest axes |
| ANTS-186 | `MajorityVoting` counts a negative label's votes outside its array (a crash, or a result that depends on memory; `reproduce` refuses) | a label like any other |
| ANTS-194 | `TimeSeriesToMatrix` takes the extension from the name's first dot: `run-1.bold.csv` writes nothing, exit 0 | the last one |
| ANTS-195 | `STAPLE` writes NaN for a label nobody drew (one skipped below the largest) or that covers everything | 0, or 1 |
| ANTS-196 | `ComputeTimeSeriesLeverage` leaves out the last of each volume's `k` neighbours, and gives NaN without one | `k/2` on both sides; 0 without one |
| ANTS-197 | `TimeSeriesInterpolationSubtraction` places the label volumes one repetition time too late | at their own times |
| ANTS-198 | it crashes on an odd number of volumes, and aborts when only the control series is asked for | the last volume is the control's; the control alone is written |
| ANTS-199 | `SliceTimingCorrection` writes nothing for any series, exit 0 | the corrected series |
| ANTS-200 | `PASL` and `pCASL` use the M0 image's zeros only and 2800 for every other voxel | its values |
| ANTS-201 | `PASL` takes the slice's delay from the volume's number; `pCASL` computes another formula than its help states and takes the second volume of a pair for the control whatever the flag says | the slice's number; the help's formula and the flag |
| ANTS-202 | `PASL`, `pCASL` and `MTR` write NaN where they compute nothing | 0 |
| ANTS-203 | `PASLQuantifyCBF` aborts for every image | the blood flow its help describes |
| ANTS-163 | `Normalize` pairs the voxels of a mask of another size with the image's in memory order | an error, except for a mask of one volume with a series: the mean in the first volume, as in ANTs |
| ANTS-204 | `CompCorrAuto` writes voxels of other labels than 1 outside its memory, and fills voxels that never change with random numbers seeded by the clock (`reproduce`: refused, and 0) | left out; 0 |
| ANTS-205 | unknown interpolations and parameters are ignored without a word (`PASL`'s parameter list too, which its help names) | an error |
| ANTS-206 | `LabelStats` and `DiceAndMinDistSum` count in single precision (up to 2²⁴ voxels), and `LabelStats` sums in it | double precision |
| ANTS-207 | `LabelThickness` counts some border voxels for another label, and takes the voxel's volume to the power 0.3333 as its size in 2D too | each label's own; the root for the image's dimensions |
| ANTS-208 | `RemoveLabelInterfaces` removes only the side of an interface it meets first | both sides |
| ANTS-209 | `CorrelationVoting` leaves the first voxel's product out of its correlations, and a constant image's label wins | the correlation; a constant image counts nothing |
| ANTS-210 | `ClusterThresholdVariate` also removes clusters of exactly the size asked for | they stay |
| ANTS-211 | `EnumerateLabelInterfaces` puts `face` before the whole path, so it aborts for an output in a folder | before the file's name |
| ANTS-212 | `Check3TissueLabeling` mixes the posteriors up when all three labels change, and leaves the labels when the first one stays | all renamed |
| ANTS-213 | `ROIStatistics` reads the values at single-precision positions: voxels of 0 count as voxels with a value | at the voxels |
| ANTS-62 | a landmark text file whose last point's line ends with a new line has that point twice | once |
| ANTS-63 | of a binary VTK file's labels only the first few are read, the others are memory | all read |
| ANTS-111, ANTS-112, ANTS-116 | the blobs' defects of [antsAI](ants-ai.md#upstream-defects-d13), in `BlobDetector` and `MatchBlobs` | corrected as there |
| ANTS-215 | `oldPropagateLabelsThroughMask` labels the voxels its topology check refuses all the same | they stay 0 |
| ANTS-216 | the operations on vectors take the values of any image for a colour's: a scalar image gives its value to the first components and a default alpha to the last of 4 | a scalar image gives its value to every component; any other number of values is an error |
| ANTS-217 | `vmresample` writes vectors of zeros | the resampled field; an error for a number |
| ANTS-218 | `ReplicateDisplacement` never sets the component along the new axis: memory (`reproduce`: 0) | 0 |
| ANTS-219 | `ReflectionMatrix` with an axis the image does not have writes the identity | an error |
| ANTS-220 | the eigenvalue operations take a tensor along the image's axes, or a small one, for background: 0 | computed |
| ANTS-221 | `TensorToPhysicalSpace` and `TensorToLocalSpace` turn the tensors into wrong directions (right in an image in RAS+) | `R D Rᵀ` |
| ANTS-222 | `ValidTensor` writes zeros | the tensors with their eigenvalues' absolute values |
| ANTS-223 | `SmoothTensorImage` smooths along the first axis only | along all three |
| ANTS-224 | `TensorEigenvalue` with a rank above 2 gives the mean, with −1 the radial diffusivity; `TensorToVector` reads memory | an error |
| ANTS-225 | `KinematicTensor`: derivatives along the image's axes, halved at the border, transposed; the right stretch for the left | the tensors its help names |
| ANTS-226 | `ITKTensorToFSL` never sets the time offset: memory (`reproduce`: 0) | 0 |
| ANTS-227 | `Canny` takes its sigma for a variance | the sigma |
| ANTS-228 | `PoissonDiffusion` stops at the first iteration that lowers the mean | when the mean no longer changes |
| ANTS-229, ANTS-230 | `Demons` and `PH` print nothing, exit 0 | they print their answer |
| ANTS-231 | `ConvertImageSetToEigenvectors` crashes for every input | the tables its help describes |
| ANTS-232 | `NeighborhoodCorrelation` with a radius of 0 prints rounding errors | an error |
| ANTS-233 | `ConvertLandmarkFile`'s VTK files begin with `#vtk`, which no VTK program reads; 4D points are written wrongly | `# vtk`; all four coordinates, a point a line |
| ANTS-234 | `MatchBlobs` writes its tables into the working folder under fixed names | beside the other outputs, after their prefix |
| ANTS-235 | the metrics end the program when the second image has fewer than 4 voxels along an axis | the value, which does not need the gradient ANTs computes first |
| ANTS-236 | `ClusterThresholdVariate` removes no cluster when the mask's first voxel is below 0 | the clusters where the mask is above 0 |
| ANTS-237 | `ThreeTissueConfounds` and `CompCorrAuto` die when a voxel's variance over time is beyond single precision | the signals; the bin that infinity falls into is the last |
| ANTS-238 | `CorrelationUpdate` writes zeros without having read its second image when the first is too thin for a neighbourhood | an error |
| ITK-95 | `GD`, `GE`, `GO`, `GC` with a radius of 0 (in 4D with any) and `NeighborhoodStats`, on an image one voxel wide, or two in an axis between the first and the last: ITK's moving histogram stands at a wrong place, so the first plane's values are another place's, or ANTs dies (and with more threads there are more first planes) | the extreme, or the statistic, over the neighbourhood |
| ITK-170 | NaN (from a format that can hold it) makes the same histogram count wrong | left out by the morphology; the statistics of a box with NaN are NaN |
| ITK-168 | a displacement field with its own intent (1006) in 2D or 4D is read, and written, with the signs of two of every three values changed | x and y of every vector |
| ITK-160 | the fronts of `PropagateLabelsThroughMask` and `FastMarchingExtension` never leave the image's border | they do |
| ITK-161 | topology 2 takes separate parts of a region for one, which never merge | they merge |
| ITK-162 | `FastMarchingExtension` never writes the values inside the label: memory (`reproduce`: 0) | their own values |
| ITK-163 | `Sharpen` makes a constant image NaN | unchanged |
| ITK-118 | `Project` moves the origin by the axis' number instead of its length (10⁹ mm for the first axis) | the middle of the projected range |
| ITK-119 | `stack2` writes the identity direction | the first image's |
| ITK-02 | a file with more dimensions than the operation's (a 4D series read in 3D) is read with an identity direction | the file's direction of its first `D` axes, where they do not reach into the others (every NIfTI time series) |
| ITK-03 | the connected components relabelled in a float image stop getting new labels at 2^24 | counted in integers |
| ITK-08 | asked for `x.nii.gz`, ITK's NIfTI reader takes the voxels from `x.nii` when that file exists too | the named file's |

## Deliberate differences

- `^` is correctly rounded (ANTs: glibc's `powf`, one ulp off in about 0.06 % of calls).
- Where ANTs crashes, larmorx exits 1 with a message, in both modes.
- The coefficients of the recursive Gaussians use correctly rounded `sin`, `cos` and `exp`;
  ANTs uses glibc's, which differ in the last bit for about 0.6 % of sigmas. That has not
  changed a single output value: each pass rounds to float.
- Radii above 65535 voxels are refused.
- Images: NIfTI and ITK's other formats ([which, and what each can hold](ants-image-formats.md)).
