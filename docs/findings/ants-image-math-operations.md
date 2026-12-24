# ImageMath's other operations: values, grids and time series (ANTs v2.6.5)

What the operations ported from 2026-12-23 on really do, by family; those ported before are in
[ants-image-programs.md](ants-image-programs.md), [ants-gaussian-filters.md](ants-gaussian-filters.md)
and [ants-morphology.md](ants-morphology.md). Line numbers are at the tags `ANTs-v2.6.5`
(`Examples/ImageMath_Templates.hxx` unless another file is named) and `ITK-v5.4.5`. The parity
record is [ants-image-math](../validation/ants-image-math.md); which operations are still to come
is in [completeness/ants.md](../completeness/ants.md).

## Operations that do nothing

ANTs 2.6.5 has the output lines of many operations commented out. Where printing was the
operation's whole purpose, nothing is left of it, and the program exits 0:

- **`MinMaxMean`, `Where`, `nvols` and `SetOrGetPixel ... Get`** read their images, compute (or,
  for `Where` and `nvols`, do not even compute) and print nothing (ANTS-164). *Verified.* `MinMaxMean`
  still aborts on an image whose sum is 0, because ITK's moments calculator throws.
- **`PCASLQuantifyCBF`** is in the dispatch table with its call commented out (ANTS-182).

*larmorx:* the first four print what the commented lines printed (minimum, maximum and mean on
one line; one index per line and the count; the number of volumes; the value);
`PCASLQuantifyCBF` is an error that names `pCASL`. `reproduce` prints nothing.

## Operations that cannot run

Runs of every operation on a small image (`validation/investigations/completeness/`) show which
ones ANTs 2.6.5's own build cannot finish; the table in
[completeness/ants.md](../completeness/ants.md) lists them. The common cause is a filter written for
ITK 4's threading.

## Values and statistics

- **`Finite` never replaces anything in a NIfTI image**: ITK's NIfTI reader has already made NaN
  and infinities 0. The replacement value is read from `argv[4]`, the image's own name, so the
  value the user gives is ignored (ANTS-166). *Verified.* It matters for the formats whose
  readers keep NaN.
- **`CorruptImage` calls C's `rand()` without a seed**, so the noise is glibc's stream of seed 1,
  the same in every run and for every image. *Verified:* bit for bit with
  `larmorx_core::glibc_random`.
- **`PValueImage`** takes `1 − CDF(t)` for `t ≥ 1` and `CDF(t)` below. For negative `t` that is the
  lower tail; for `0 < t < 1` it is one minus the p-value: `t = 0.5` with 10 degrees of freedom
  gives 0.686, not 0.314 (ANTS-167). A `t` of exactly 0 stays 0. Its distribution is ITK's
  `TDistribution`, SLATEC's incomplete beta function (`dbetai`); with 0 degrees of freedom
  SLATEC prints an error, goes on and gives a step (ANTS-171).
- **`PearsonCorrelation` and `CountVoxelDifference` sum in `float`** (ANTS-172). On a T1w of
  5.9 million voxels and its grey-matter map ANTs prints 0.413976 where double precision gives
  0.413052. *Verified.*
- **`WindowImage`** has no check of its window (ANTS-173): from 42 to 42 the scale is infinite and
  a voxel of 42 becomes NaN; with the minimum above the maximum every voxel becomes one of the
  two ends. An output range given the other way round is fine: it turns the contrast round.
- **`NeighborhoodStats`** is ANTs' own functor on ITK's moving histogram: the distinct values of
  the box in ascending order with their counts, so the sums do not depend on the path the
  histogram took. The variance divides by `count − 1`: radius 0 gives 0/0, NaN. Voxels outside the
  image are left out, not repeated. The entropy is in nats. On an image with an axis of one voxel
  ITK's moving histogram removes values it does not hold (ITK-95, known from the grayscale
  morphology): radius 0 crashes, larger radii give wrong statistics; larmorx gives the true ones
  in both modes.
- **`MajorityVoting`** breaks a tie for the label that first reached the winning count in the
  images' order. With a fraction it writes a second image whose name it makes with
  `find_last_of(".nii")`, a search for the last of the *characters* `.`, `n`, `i`: `out.nii.gz`
  gives `out_Mask.nii.gz`, `out.nii` gives `ou_Maskt.nii`, `out.mha` aborts (ANTS-168). *Verified.*
  A negative label indexes the array of votes with a number near 2^64: before the array, in memory
  ANTs does not own. It crashed for labels near -10^9 and exited 0 for small ones (random testing),
  with whatever the memory held (ANTS-186).
- **`AverageLabels`** makes its output images in a loop and never stores them, so the first
  label above 0 is written through an empty vector: a crash (ANTS-169). *Verified.* Images without
  labels write nothing. *larmorx:* one image per label, the share of the inputs that have it.

## Grids and headers

- **`Project`'s origin** (ITK-118): `itkProjectionImageFilter.hxx` moves the origin along the
  projected coordinate by `(i − 1) · spacing / 2`, with `i` the axis' *number*, an `unsigned int`:
  half of −1 voxels wraps to 2.1 · 10⁹ spacings for the first axis, nothing for the second, half a
  spacing for the third. *Verified:* a projection along x of a 1.5 mm image has its origin at
  3.2 · 10⁹ mm. *larmorx:* the middle of the projected range, along the image's direction.
- **`stack2` loses the direction** (ITK-119): `itkTileImageFilter.hxx` sets the output's spacing and
  origin and not its direction, so it is the identity. `stack` keeps it, and refuses images whose
  headers differ by more than 1e-4 (silently, exit 0: ANTS-04).
- **`TileImages`** finds the largest image and then places the tiles by the size of the *last* one
  it looked at (ANTS-178). Its help says "assume images are the same size", where both agree.
- **`ClosestSimplifiedHeaderMatrix`** rounds every element of the direction by itself. Turned by 30
  to 60 degrees about an axis, `cos` and `sin` both round to 1 and the result is no direction (its
  determinant is 2); ITK writes it and refuses to read it again (ANTS-185). The origin's rounding to
  two decimals adds 0.5 and truncates, which for negative numbers is towards zero (ANTS-174).
- **`SetDirection` keeps a −0.** ITK's setters change only what compares unequal, element by
  element for the direction, as a whole for the origin, so a `−0.0` of the input's direction
  stays in the output's header where the new value is `+0.0`. *Validated*
  (`simplified-header/sagittal`).
- **`ExtractSlice`** (and the time-series operations that take volumes) collapse the direction to
  its block; a volume stored in sagittal slices has a singular block and ITK throws.
- **`ShiftImageSlicesInTime`** reads its shift into an `unsigned int`: −1 shifts by 4294967295
  modulo the axis' length, which is −1 only when the length is a power of two (ANTS-175).
- **`mresample` with a number** falls through to the arithmetic loop, where no branch is its own:
  an image of zeros (ANTS-176).
- **`ConvertImageToFile`** crashes without the mask its help calls optional (ANTS-177).
- **`TriPlanarView`** on a 4D image runs over every volume and keeps the last one's voxels.
- **`Translate`** is ITK's optimised linear resampling with a translation; a voxel takes the value
  found the given distance *further*, so the image moves the other way.

## Time series

- **The mean along an axis divides by `n + 1`** (ANTS-180): `itkAverageOverDimensionImageFilter.hxx`
  computes the number of values as `nValues − offset + 1`. It is `AverageOverDimension`'s
  whole output, and the mean of `TimeSeriesSimpleSubtraction` (a perfusion-weighted image of 40
  pairs is 2.4 % too small). *Verified.*
- **`SplitAlternatingTimeSeries` aborts for every series** (ANTS-184): its filter defines
  `ThreadedGenerateData` without `DynamicMultiThreadingOff()`, so ITK 5 calls a method that is not
  there ("Subclass should override this method!!!"). *Verified.* As written it would also leave both
  halves' repetition time at the series' own while moving the second half's origin by one.
  *larmorx:* the two halves, each with twice the repetition time.
- **`TimeSeriesSubset`, `SplitAlternatingTimeSeries`, `AverageLabels` and `STAPLE`** split the whole
  output path at its first dot (`find_first_of('.')`), so `/data/v1.2/out.nii.gz` writes to
  `/data/v1100.2/out.nii.gz` (ANTS-170). `TimeSeriesDisassemble` splits the file's name.
- **`TimeSeriesAssemble`** compares no sizes (ANTS-181).
- **`TimeSeriesSubset`** asked for 0 volumes writes nothing and exits 0 (ANTS-183).
