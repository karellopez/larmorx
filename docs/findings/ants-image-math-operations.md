# ImageMath's other operations: values, grids, time series, perfusion and labels (ANTs v2.6.5)

What the operations ported from 2026-12-23 on really do, by family; those ported before are in
[ants-image-programs.md](ants-image-programs.md), [ants-gaussian-filters.md](ants-gaussian-filters.md)
and [ants-morphology.md](ants-morphology.md). Line numbers are at the tags `ANTs-v2.6.5`
(`Examples/ImageMath_Templates.hxx` unless another file is named) and `ITK-v5.4.5`. The parity
record is [ants-image-math](../validation/ants-image-math.md); the state of every operation is in
[completeness/ants.md](../completeness/ants.md) (all are ported since 2026-12-25).

## Operations that do nothing

ANTs 2.6.5 has the output lines of many operations commented out. Where printing was the
operation's whole purpose, nothing is left of it, and the program exits 0:

- **`MinMaxMean`, `Where`, `nvols` and `SetOrGetPixel ... Get`** read their images, compute (or,
  for `Where` and `nvols`, do not even compute) and print nothing (ANTS-164). *Verified.* `MinMaxMean`
  still aborts on an image whose sum is 0, because ITK's moments calculator throws.
- **`PCASLQuantifyCBF`** is in the dispatch table with its call commented out (ANTS-182).
- **`Demons`** returns before it computes anything (`ImageMetrics`, 12623; ANTS-229), and **`PH`**
  (`PrintHeader`, 9146) has its output lines commented out (ANTS-230).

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
  morphology): radius 0 crashes, larger radii give wrong statistics; larmorx gives the true ones, and ANTs' with `reproduce`.
  The wrong ones are not memory's: `RemovePixel` takes the map's end for the value it did not find, and what stands behind it is the
  histogram's own count, which so goes down twice. Only when that reaches 0 does the map erase its end, and the program
  dies. larmorx tells every such case (8,000 tiny images at random, 699 of them deadly).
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

## Tables of a series (2026-12-24)

- **`TimeSeriesToMatrix`** (line 3638) takes the extension with `GetFilenameExtension`, everything
  from the name's *first* dot, and accepts `.csv` and `.mha` (ANTS-194). An empty mask leaves the
  matrix without a buffer, the writer throws, and nothing is written.
- **`ComputeTimeSeriesLeverage`** (3502): the neighbours of volume `t` run from `t − k/2` to
  `t + k/2` *excluded* (`for (k = lo; k < hi; k++)`), so 4 neighbours are 3, and `k = 1`, or `k = 2` for the
  first volume, leaves none: 0/0 (ANTS-196).
- **`ThreeTissueConfounds`** (4546) returns after its table: the correlations and the corrected
  series below it are never computed. Without a voxel of the CSF's label it makes a table of one
  column and writes the second and third into it: a crash. It also crashes on values whose squared
  deviations overflow a float (10³⁰ in random testing): an infinite standard deviation gives the
  histogram's bin the index 2³¹ − 1. The histogram is not used for anything, and larmorx writes the table.
- **`CompCorrAuto`** (4251) sizes its matrix by the voxels of label 1 and fills it with every voxel
  above 0 (ANTS-204). Its components are the eigenvectors (vnl's SVD) of `X·Xᵀ + 0.001·I`, `X` the
  most variable voxels' series as they are: `GetCovMatEigenvector` computes the normalized
  matrix's product and then overwrites it (`Utilities/antsMatrixUtilities.hxx:112-118`), so the first
  component is close to the mean course. *Kept and documented (rule C):* what the operation gives
  everyone is a table of regressors, and larmorx has the usual CompCor among fMRIPrep's
  confounds. `NormalizeMatrix` replaces a column that never changes by `drand32()` seeded with
  `time(nullptr)`. *Read; verified* (two runs differ).

## Interpolation in time

- **`TimeSeriesInterpolationSubtraction`** (2701, `Utilities/itkAlternatingValueDifferenceImageFilter.hxx`)
  splits the series into the even volumes and the odd ones. `BeforeThreadedGenerateData` doubles
  the spacing and then moves the label's origin by the *doubled* spacing, so the first label volume
  stands at 2 TR instead of 1 (ANTS-197). *Shown without larmorx:* on a ramp in time the difference is
  one TR's rise, not 0. Both halves have `T/2` volumes, so the last of an odd number is written past
  the control's end (ANTS-198). The sinc has a radius of 4 and a Hamming window; every interpolation is
  in four dimensions, on points that fall on the spatial grid.
- **`SliceTimingCorrection`** (2857) catches the exception its filter throws ("Subclass should
  override this method", ITK 5) and returns; the program exits 0 (ANTS-199). Its default delay, the
  TR over the slices in float, would also fail the filter's own check by a rounding error for many
  TRs. *larmorx:* each voxel's course interpolated along time at `t − k·delay/TR`, the first value held
  before the first sample. ANTs' filter as written would repeat the second volume in place of the
  first, and the last but one in place of the last.

## Perfusion

- **`PASL`** and **`pCASL`** (3805, 4000) set `M_0 = calculatedM0` in the branch where an M0 image was
  given, so the image is a mask (ANTS-200). `PASL`'s `TI_2 = TI_1 + t · slice_delay` runs with the
  volume's number `t`; the comment above it says "slice_number" (ANTS-201): in a series of 100 volumes
  the last pair's flow is scaled by `e^(4116/1650)`, 12 times the first's. `pCASL`'s comment and help
  state Wang et al.'s model, `λΔM / (2αM₀T₁ₐ[e^(−w/T₁ₐ) − e^(−(τ+w)/T₁ₐ)])`; the code has a factor 4 and
  the tissue's T₁ in two places. Without a pair or an M0 value, 0/0 (ANTS-202). The results are in
  1/ms: neither operation applies the factor to ml/100 g/min. *Kept.*
- **`PASLQuantifyCBF`** (3334) aborts: its filter has no method for ITK 5's threading (ANTS-203). As
  written, `Utilities/itkPulsedArterialSpinLabeledCerebralBloodFlowImageFilter.hxx:105-130` would take
  `TI₂ − TI₁` for the time of the decay, `SliceDelay · (z − 1)` for slice `z` counted from 0, and
  `5.4·10⁶ · λ` for the unit factor, which is `6·10⁶ · 0.9` with λ in it already (its comment says
  540,000). *larmorx:* the QUIPSS II model (Wong et al. 1998, Alsop et al. 2015) with the help's
  parameters (its `TI2` is 1900, the filter's 1700).

## Labels

- **Equality.** `LabelStats`, `DiceAndMinDistSum` and `ROIStatistics` compare labels within ITK's
  `FloatAlmostEqual` (4 ulps); the lists of labels hold exact values.
- **`LabelThickness`** (10917) subtracts the grayscale erosion from the label and uses the
  *difference* as the index of the surface count (ANTS-207): for a voxel of label 3 beside label 1
  and the background's corner, label 2 gets it. A label with no voxel at the background gets one
  voxel's size as its thickness.
- **`LabelSurfaceArea`** (5229) compares a distance in voxels with twice the mean voxel size in mm, and
  adds the neighbours' *values*, so its unit is an area only for a mask with voxels of 1 mm. *Kept (rule
  C):* nothing says which surface it should measure.
- **`DiceAndMinDistSum`** (9920) writes its table to `<output>.csv` and a line of averages to the
  output itself.
- **`RemoveLabelInterfaces`** (9491) sets voxels to 0 through the iterator it reads the neighbours
  from (ANTS-208).
- **`EnumerateLabelInterfaces`** (9595) writes `std::string("face") + outname`: with a path, a folder
  that does not exist (ANTS-211).
- **`ClusterThresholdVariate`** (567) tests the mask at the index of an iterator that has ended, a
  voxel after the image's last one; larmorx takes that test as passed. Its size test is `<=`
  (ANTS-210).
- **`STAPLE`** (12314) runs `itkSTAPLEImageFilter` once per label up to the largest: for a label nobody
  drew every sensitivity is 0/0 (ANTS-195). The probabilities are stored in float between iterations,
  as ITK stores them.
- **`CorrelationVoting`** (12456) starts its products in the `else` of the first voxel's branch, so
  one product is missing from the sum it compares with `k·mean·mean` (ANTS-209). For a constant
  image the numerator is then not 0 and the correlation infinite.
- **`Check3TissueLabeling`** (13569) reads the output's own file as the segmentation. It walks the
  permutation with swaps, which is right when two labels are exchanged; when all three change, the
  third write lands on the first posterior. The labels are rewritten inside the step for the first
  label only (ANTS-212).
- **`ROIStatistics`** (11038) interpolates the value image at each voxel's own point, but its
  interpolator's points are in float (`LinearInterpolateImageFunction<ImageType, float>`): the position
  is off by up to 10⁻⁵ voxels, and the test for a value is `> 10⁻⁹` (ANTS-213).

## Fronts (2026-12-25)

- **The two propagations.** `PropagateLabelsThroughMask` (8625) runs ITK's
  `FastMarchingImageFilterBase`, `oldPropagateLabelsThroughMask` (8336) ANTs' own older filter: they
  differ at the image's border, where the speed is 0 and in what a refused voxel holds. Each runs over
  the whole image once per label; larmorx's fronts cost only the voxels they cover, with the same answer.
  The heap is `std::priority_queue`'s, move for move: among equal times its order decides which
  neighbours are alive when a time is computed, and so the last bits.
- **The border** (ITK-160). `UpdateNeighbors` moves to a neighbour along an axis only from a voxel that
  is on neither end of that axis. A label that starts at the image's border stays there.
- **No handles** (ITK-161). The components compared on the two sides of a voxel are those of the alive
  points given at the start; no voxel that becomes alive ever joins one, so they are all "component 0"
  and two separate fronts never merge: topology 2 is nearly topology 1.
- **The refused voxels** (ANTS-215). ANTs' filter marks a voxel its topology check refuses with a
  negative time, and the operation then takes the smallest time over the labels: the label gets the
  voxel all the same.
- **The extension** (ITK-162). `FastMarchingExtensionImageFilterBase` walks its alive points from their
  beginning to their beginning: the inside of the label (its voxels that are not on its contour) holds
  memory. *Shown without larmorx:* three runs of ANTs with memory filled differently (`MALLOC_PERTURB_`)
  differ there and nowhere else.
- **`FastMarchingSegmentation`** prints that it is disabled, and returns.

## Filters

- **`Canny`** hands its `sigma` to `SetVariance` (ANTS-227).
- **`PoissonDiffusion`** (9343) repeats a Gaussian and puts the sources back; its convergence is
  `lastmean - mean`, not the size of it, so the first iteration that lowers the mean ends
  the loop (ANTS-228). The voxels from 0.2 to 1e9 are sources, whatever the image's range. *The limits are kept.*
- **`Sharpen`** divides by the Laplacian's range (ITK-163); the mean and the range of the input come
  back afterwards.
- **`PeronaMalik`** takes `0.4 / 2^(D+1)` for its time step, where the filter's own warning asks for
  less with small voxels; the filter's conductance and flows are in double, its image in float.
  `m_K` is stored in float.
- **`InPaint`** (13326) treats every value of 0 and below as a hole.

## Vectors, displacement fields and transforms

- **The kind of an image.** ITK reads vectors, displacement fields (NIfTI intent 1006) and tensors
  (1005) differently: a displacement field's first two components change sign (LPS), a vector's do not.
  Every other image read as vectors is converted as a colour (ANTS-216): one value goes to three
  components, but to a colour with alpha for four, whose alpha is ITK's default; two values are gray and
  alpha, multiplied.
- **Fields in two and four dimensions** (ITK-168). ITK turns a displacement field (intent 1006) between RAS+ and LPS+ with a
  function for vectors of three components: it changes the sign of the first two of every three values of its buffer. Of a 2D field
  the first vector is turned, of the second only y, of the third only x. Written again, the first two thirds of the stored values are
  turned, which is x and a third of y. *Shown without larmorx:* a field of positive numbers read by `ExtractVectorComponent`. ANTs' own
  fields carry the intent of plain vectors (1007) and are not concerned.
- **`vmresample`** (ANTS-217): `VectorMath`'s branch tests for `mresample`, which its caller never
  gives it.
- **`ReplicateDisplacement`** (10531; ANTS-218) and **`ITKTensorToFSL`** (ANTS-226) leave one number
  unset: the vectors' new component, and the fourth coordinate of the origin. Both are 0 in larmorx,
  in both modes.
- **`InvId`** interpolates in single precision (`TCoordRep` is float), and so do the points it adds.
- **`KinematicTensor`** (14434; ANTS-225). `EvaluateDeformationGradientTensorAtIndex` differentiates
  along the voxel axes and adds the identity; the vectors are physical. In an image in RAS+ x and y have
  the wrong sign, so a stretch of 10 % along x comes out as a compression of 10 %. *Shown without
  larmorx:* a linear field on a turned grid, whose tensor is known, comes out right in the default and
  wrong in ANTs.
- **`Lipschitz`** compares every pair of voxels. *Kept*; a pair costs no root and no division here unless
  it can be the largest.
- **`ReflectionMatrix`** (339) checks its axis and then writes the identity (ANTS-219).

## Tensors

`TensorFunctions` (6044) computes with `Tensor/TensorFunctions.h` on single-precision tensors, in
vnl's symmetric eigensystem.

- **What counts as background** (ANTS-220). `IsRealTensor` tests the elements off the diagonal: a tensor
  exactly along the image's axes gives 0 for its direction, colour and radial diffusivity. Tensors in
  m²/s are all below its norm of 1e-9. Real tensors in mm²/s are not concerned.
- **Turning tensors** (ANTS-221). `vnl_symmetric_eigensystem` gives the eigenvectors as columns, ITK's
  `ComputeEigenAnalysis` as rows; ANTs takes the rows' matrix for the columns'. For a diagonal direction
  matrix the errors cancel except in the signs. *Shown without larmorx:* `R D Rᵀ` in NumPy.
- **`ValidTensor`** (ANTS-222) multiplies by a matrix it never filled.
- **`SmoothTensorImage`** (6011; ANTS-223) runs a filter for one axis once. The
  logarithms and exponentials are `antsApplyTransforms -e 2`'s.
- **Ranks** (ANTS-224): the eigenvalue's rank is compared with 0, 1 and 2 and "else" is the mean.
- The colours are truncated to bytes; an anisotropy above 1 (a negative eigenvalue) wraps in ANTs and is
  255 here (ANTS-06).

## Metrics, tables and headers

- **The metrics** (12623) are `antsRegistration`'s at the identity, in double over float images. Mattes'
  bins are at least 5 whatever is asked for. A window of radius 0 has a variance of 0 up to rounding
  (ANTS-232). The products of the local correlation are taken in the images' float before the sums. ITK computes the
  second image's gradient when a metric starts, by a recursive Gaussian that needs four voxels along every axis: a slice or a thin
  slab ends the program for a gradient the value does not use (ANTS-235).
- **`ConvertImageSetToEigenvectors`** (11771; ANTS-231): the matrix is never sized. As its help
  describes: per label, the images' means and the eigenvectors of `X·Xᵀ + 0.001·I`
  (`GetCovMatEigenvectors`, which takes no mean away).
- **`TimeSeriesRegionCorr`** (3199) reads outside a series that is shorter than the label image; larmorx
  refuses it.
- **`TimeSeriesRegionSCCA`** (3024) calls `SparseCCA`'s object, never lets it compute, and reads its
  empty vector of correlations: it crashes as soon as there are two regions. With one region the matrix
  is one zero. Nothing says what it should compute (its sparsity is 1, and with more voxels than time
  points every canonical correlation is 1), so more regions are an error here (rule B).
- **`CompareHeadersAndImages`** (6802) repairs the second header where the two differ by a little.
- **Random voxels**: `RandomlySampleImageSetToCSV` (11674) and `MatchBlobs` let ITK seed its generator
  from the clock. With the clock held, larmorx's files are ANTs' byte for byte
  (`validation/investigations/ants-clock-seed/`).

## Blobs and landmark files

- **`BlobDetector`** (13911) is `antsAI`'s detector ([ants-ai.md](ants-ai.md)): it crashes with more
  than one thread, and has the same defects (ANTS-60, -111, -112, -116). One image's
  blobs are written as their scale (`0.5 + σ`, truncated) at their centre, two images' as the pair's
  number; a pair whose distances to fewer than three others agree is taken out of the images again, but
  not out of the printed list.
- **`MatchBlobs`** (14176): a correlation of 0 lets ANTs pair the first two blobs for ever (ANTS-111),
  a run that never ends when they are no pair; larmorx stops. A patch radius of 0 never ends either: an
  error here. Its two tables go to the working folder (ANTS-234).
- **`ConvertLandmarkFile`** (1250) is a tool on `itk::ants::LabeledPointSetFileReader/Writer`: the
  reader's defects are antsRegistration's (ANTS-62, -63). The writer begins its VTK files with
  `#vtk DataFile` (ANTS-233): VTK's own readers refuse them, ANTs' reader does not look.

## Images of different sizes (2026-12-25)

- **What ANTs reads is mostly defined.** `GetPixel(index)` computes an offset from the image's own strides. A second image that is shorter
  along an axis but the last gives the voxel of another row; only beyond its last voxel does memory begin. ANTs answers the same in every
  run then, and with memory filled with two different patterns (`MALLOC_PERTURB_`): of 189 random calls that differed, 103 were defined,
  and `reproduce` gives them now. The others agree in every voxel whose reads lie inside.
- **Who walks over what.** Most operations walk over the first image; `ClusterThresholdVariate`, `MTR` and `PearsonCorrelation` over the
  mask, and the first two write at its indices too (beyond the image into other memory: ANTs often dies). `CorrelationVoting` walks over
  its first *moving* image and compares neighbourhoods clipped to the target. `PropagateLabelsThroughMask` walks over the labels, while the
  fronts run on the mask's grid from the seeds whose index is in it.
- **`ClusterThresholdVariate`** (567) asks, for every voxel of the mask, for the mask's value at the *end* of an iterator that is done, which
  ITK leaves on the first voxel. Below 0 there, nothing is removed (ANTS-236).
- **`ThreeTissueConfounds`, `CompCorrAuto`**: an infinite standard deviation gives a bin of `(int)NaN − 1`, 2,147,483,647 (ANTS-237).
- **`TruncateImageIntensity`**: ITK's statistics refuse a mask elsewhere in space ("Inputs do not occupy the same physical space!"), unless one
  more argument stands after the mask: then its place is the image's. An error in both modes here.
- **`BlobDetector`** writes the first image's blobs before it looks at anything else it was given.
