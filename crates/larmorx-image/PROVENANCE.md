# Provenance: larmorx-image

**Ported** from ITK v5.4.5 (`f51594ad8819`, Apache-2.0), as ANTs v2.6.5 uses these filters.
The logic is re-expressed in Rust; no code was copied verbatim. Each module lists its
upstream files below as it is ported.

| larmorx module | ITK v5.4.5 files |
|---|---|
| `itk_math` (`float_almost_equal_*`, `almost_equal_*`) | `Modules/Core/Common/include/itkMath.h` (`FloatAlmostEqual`), `itkMathDetail.h` (`FloatIEEE::AsULP`) |
| `statistics::Histogram` (`new`, `index`, `quantile`, `measurement`) | `Modules/Numerics/Statistics/include/itkHistogram.hxx` (`Initialize`, `GetIndex`, `Quantile`, `GetMeasurement`) |
| `statistics::scalar_image_histogram` | `Modules/Numerics/Statistics/include/itkScalarImageToHistogramGenerator.hxx`, `itkSampleToHistogramFilter.hxx` (automatic bounds, marginal scale), `itkStatisticsAlgorithm.hxx` (`FindSampleBound`) |
| `statistics::label_histogram`, `label_minimum_maximum` | `Modules/Filtering/ImageStatistics/include/itkLabelStatisticsImageFilter.h/.hxx` |
| `statistics::minimum_maximum` | `Modules/Core/Common/include/itkMinimumMaximumImageCalculator.hxx` |
| `threshold::binary_threshold` | `Modules/Filtering/Thresholding/include/itkBinaryThresholdImageFilter.h/.hxx` |
| `threshold::otsu_thresholds` | `Modules/Filtering/Thresholding/include/itkOtsuMultipleThresholdsCalculator.h/.hxx` |
| `threshold::threshold_labels` | `Modules/Filtering/Thresholding/include/itkThresholdLabelerImageFilter.h/.hxx` |
| `threshold::otsu_multiple_thresholds` | `Modules/Filtering/Thresholding/include/itkOtsuMultipleThresholdsImageFilter.h/.hxx` (ITK 5 defaults: 128 bins, bin upper bounds) |
| `intensity::rescale_intensity` | `Modules/Filtering/ImageIntensity/include/itkRescaleIntensityImageFilter.h/.hxx` |
| `gaussian::RecursiveCoefficients`, `recursive_gaussian` (Deriche coefficients for orders 0–2, normalisation across scale, the causal and anti-causal recursion with its border coefficients) | `Modules/Filtering/Smoothing/include/itkRecursiveGaussianImageFilter.h/.hxx`, `Modules/Filtering/ImageFilterBase/include/itkRecursiveSeparableImageFilter.h/.hxx` |
| `gaussian::smoothing_recursive_gaussian` | `Modules/Filtering/Smoothing/include/itkSmoothingRecursiveGaussianImageFilter.h/.hxx` |
| `gaussian::laplacian_recursive_gaussian` | `Modules/Filtering/ImageFeature/include/itkLaplacianRecursiveGaussianImageFilter.h/.hxx` |
| `gaussian::gradient_components`, `gradient_recursive_gaussian`, `gradient_recursive_gaussian_f64` (float intermediate images, the derivative divided by the spacing, the vectors turned by the direction) | `Modules/Filtering/ImageGradient/include/itkGradientRecursiveGaussianImageFilter.h/.hxx` |
| `gaussian::gradient_magnitude_recursive_gaussian` | `Modules/Filtering/ImageGradient/include/itkGradientMagnitudeRecursiveGaussianImageFilter.h/.hxx`, `Modules/Filtering/ImageIntensity/include/itkSqrtImageFilter.h` |
| `discrete_gaussian` (`gaussian_kernel`, the Bessel functions, the separable convolution with nearest-edge boundaries; the corrected kernel of defect ANTS-14 is larmorx's: ITK's polynomials for `I_0` and `I_1` without their factor `e^x`, and Miller's recurrence started above `k + t`) | `Modules/Filtering/Smoothing/include/itkDiscreteGaussianImageFilter.h/.hxx`, `Modules/Core/Common/include/itkGaussianOperator.h/.hxx`, `itkNeighborhoodOperator.hxx` (`CreateDirectional`, `FillCenteredDirectional`), `itkNeighborhoodInnerProduct.hxx`, `itkZeroFluxNeumannBoundaryCondition.hxx`, `Modules/Filtering/ImageFilterBase/include/itkNeighborhoodOperatorImageFilter.hxx` |
| `median` | `Modules/Filtering/Smoothing/include/itkMedianImageFilter.h/.hxx` (box neighbourhood, `ZeroFluxNeumannImageNeighborhoodPixelAccessPolicy`) |
| `morphology::ball_contains`, `ball_squared_radius` | `Modules/Filtering/MathematicalMorphology/include/itkBinaryBallStructuringElement.h/.hxx`, `itkFlatStructuringElement.h/.hxx` (`Ball`), `Modules/Core/Common/include/itkEllipsoidInteriorExteriorSpatialFunction.h/.hxx`, `itkFloodFilledSpatialFunctionConditionalConstIterator.hxx` (the centre inclusion strategy) |
| `morphology::binary_dilate`, `binary_erode` (the values, `BoundaryToForeground`, the defaults) | `Modules/Filtering/BinaryMathematicalMorphology/include/itkBinaryMorphologyImageFilter.h/.hxx`, `itkBinaryDilateImageFilter.h/.hxx`, `itkBinaryErodeImageFilter.h/.hxx`. The voxel sets come from an exact integer distance transform, larmorx's own code after Felzenszwalb and Huttenlocher, *Distance Transforms of Sampled Functions*, Theory of Computing 8 (2012) |
| `morphology::binary_opening`, `binary_closing` (`SafeBorder`, the pad value, the final restore) | `itkBinaryMorphologicalOpeningImageFilter.h/.hxx`, `itkBinaryMorphologicalClosingImageFilter.h/.hxx`; `Modules/Filtering/ImageGrid/include/itkConstantPadImageFilter.h`, `itkCropImageFilter.h` (`morphology::pad`, `crop`) |
| `morphology::grayscale_dilate`, `grayscale_erode`, `grayscale_opening`, `grayscale_closing` (boundary values, `SafeBorder`) | `Modules/Filtering/MathematicalMorphology/include/itkGrayscaleDilateImageFilter.h/.hxx`, `itkGrayscaleErodeImageFilter.h/.hxx`, `itkBasicDilateImageFilter.hxx`, `itkBasicErodeImageFilter.hxx`, `itkMovingHistogramDilateImageFilter.h`, `itkMovingHistogramErodeImageFilter.h`, `itkMorphologyHistogram.h`, `itkGrayscaleMorphologicalOpeningImageFilter.h/.hxx`, `itkGrayscaleMorphologicalClosingImageFilter.h/.hxx`. The run decomposition of the ball is larmorx's |
| `components::connected_components` (run-length rows, labels in the order of the first run, face or full connectivity) | `Modules/Segmentation/ConnectedComponents/include/itkConnectedComponentImageFilter.h/.hxx`, `Modules/Filtering/ImageLabel/include/itkScanlineFilterCommon.h` |
| `components::relabel_components`, `label_sizes` | `Modules/Segmentation/ConnectedComponents/include/itkRelabelComponentImageFilter.h/.hxx` |
| `components::label_contour` | `Modules/Filtering/ImageLabel/include/itkLabelContourImageFilter.h/.hxx`, `itkScanlineFilterCommon.h` (`CompareLines`, `SetupLineOffsets`), `Modules/Core/Common/include/itkConnectedComponentAlgorithm.h` (`setConnectivity`) |
| `distance::danielsson_distance_map` (the initial offsets, the reflective sweeps, `UpdateLocalDistance`, the final distances) | `Modules/Filtering/DistanceMap/include/itkDanielssonDistanceMapImageFilter.h/.hxx`, `itkReflectiveImageRegionConstIterator.h/.hxx` |
| `distance::signed_maurer_distance_map` (the thresholding, the inner contour, the float Voronoi pass and `Remove`, the signed square root) | `Modules/Filtering/DistanceMap/include/itkSignedMaurerDistanceMapImageFilter.h/.hxx`, `Modules/Filtering/ImageLabel/include/itkBinaryContourImageFilter.h/.hxx`, `Modules/Filtering/Thresholding/include/itkBinaryThresholdImageFilter.h/.hxx` |
| `lines` (running a line filter along an axis, `float → float` with double arithmetic) | the line iteration of `itkRecursiveSeparableImageFilter.hxx` (`DynamicThreadedGenerateData`); the grouping of lines and `for_each_line` are larmorx's |
| `grid` (`ItkGrid`: index ↔ point with a start index, `round_half_integer_up`, `vnl_floor_f32`, `itk_floor_f64`) | `Modules/Core/Common/include/itkImageBase.h/.hxx` (`TransformIndexToPhysicalPoint`, `TransformContinuousIndexToPhysicalPoint`, `TransformPhysicalPointToIndex`), `itkMath.h` (`RoundHalfIntegerUp`, `Floor`), `itkMathDetail.h` (`Floor_64`, the SSE2 form); VXL in ITK v5.4.5: `core/vnl/vnl_math.h` (`vnl_math::floor` for `float`, the SSE2 form), `vnl_inverse.h` |
| `shrink` (`shrink_plan`, `shrink`: output spacing, size, start, origin by matching centres, the input offset) | `Modules/Filtering/ImageGrid/include/itkShrinkImageFilter.h/.hxx` (`GenerateOutputInformation`, `DynamicThreadedGenerateData`) |
| `bspline::kernel` (B-spline kernels of orders 0–3, Cox–de Boor kernels above 3, the refinement coefficients) | `Modules/Core/Common/include/itkBSplineKernelFunction.h`, `Modules/Filtering/ImageGrid/include/itkCoxDeBoorBSplineKernelFunction.h/.hxx`, `itkBSplineControlPointImageFilter.hxx` (`SetSplineOrder`: the refinement matrix solved with `vnl_svd<float>`, `larmorx_core::vnl_svd_f32`); VXL: `core/vnl/vnl_real_polynomial.cxx` (`evaluate`, `+`, `*`) |
| `bspline` (`Lattice`, `evaluate`, `refine`) | `Modules/Filtering/ImageGrid/include/itkBSplineControlPointImageFilter.h/.hxx` (`DynamicThreadedGenerateData`, `CollapsePhiLattice`, `RefineControlPointLattice`) |
| `bspline::fit` (one level of the scattered-data fit on an image grid: `r`, `epsilon`, the span index, the kernel weights, ω and δ, φ = δ/ω) | `Modules/Filtering/ImageGrid/include/itkBSplineScatteredDataPointSetToImageFilter.h/.hxx` (`ThreadedGenerateDataForFitting`, `AfterThreadedGenerateData`). ITK splits the points among work units and sums their lattices, so its result depends on the thread count; larmorx gives the one-work-unit result on any number of threads (each task owns a block of control points and adds the points in ITK's order). The arithmetic is the source's; the `double_axes` option (0 by default) reproduces ANTs built by GCC 11.4 at `-O3`, which miscompiles the fit (GCC bug 110182, `docs/findings/ants-n4.md`), for comparisons with such a build only |
| `vnl_fft` (`VnlFft1d`: `vnl_fft_1d<double>` for powers of 2) | VXL in ITK v5.4.5 (**BSD-3-Clause**; the file's SPDX header is `Apache-2.0 AND BSD-3-Clause`): `core/vnl/algo/vnl_fft_1d.h`, `vnl_fft_base.hxx`, `vnl_fft_prime_factors.hxx`, `vnl_fft.cxx`, `v3p/netlib/temperton/{setdgpfa,dgpfa,dgpfa2f}.{f,c}` (C. Temperton's GPFA, radix 2 only) |
| `n4` (`n4_bias_field`: log transform, histogram sharpening, the fit of the residual, convergence, lattice refinement between levels) | `Modules/Filtering/BiasCorrection/include/itkN4BiasFieldCorrectionImageFilter.h/.hxx` |
| `neighborhood` (`mean_filter`, `variance_filter`: the box neighbourhood in ITK's offset order, nearest-edge values outside, sums in double) | `Modules/Filtering/Smoothing/include/itkMeanImageFilter.h/.hxx`, `Modules/Core/Common/include/itkNeighborhood.hxx` (`ComputeNeighborhoodOffsetTable`), `itkRectangularImageNeighborhoodShape.h`, `itkZeroFluxNeumannBoundaryCondition.hxx`; ITK's remote module **AdaptiveDenoising** at `24825c8d` (Apache-2.0, the commit ITK v5.4.5 fetches): `include/itkVarianceImageFilter.h/.hxx` |
| `adaptive_denoising` (`adaptive_non_local_means`: which centres and neighbours take part, the noise estimate, the patch weights, the accumulation into the output and its count, the Rician bias image, its smoothing and correction factor) | AdaptiveDenoising at `24825c8d`: `include/itkAdaptiveNonLocalMeansDenoisingImageFilter.h/.hxx`, `include/itkNonLocalPatchBasedImageFilter.h/.hxx`; ITK v5.4.5: `Modules/Core/Common/include/itkGaussianOperator.hxx` (`ModifiedBesselI0`, `ModifiedBesselI1`), `itkConstNeighborhoodIterator.hxx` (`IndexInBounds`), `itkMath.h` (`AlmostEquals`, `FloatAlmostEqual`), `Modules/Filtering/ImageStatistics/include/itkStatisticsImageFilter.hxx` (the maximum), `Modules/Filtering/Smoothing/include/itkDiscreteGaussianImageFilter.hxx`. ITK's threads add to shared output voxels without locks, so its result depends on the thread count; larmorx gives the one-thread result on any number of threads (the centres in parallel, each output voxel summed in ITK's raster order afterwards). The padded images and the groups of 8 centres computed side by side are larmorx's |
| `volume` (`Volume`, `VolumeRef`) | original larmorx code |
| `kdtree` (`KdTree`: `WeightedCentroidKdTreeGenerator`'s tree with `NthElement`, `MedianOfThree`, `InsertSort` and `UnguardedPartition`, the weighted centroids and bounds; `Search` for the k nearest neighbours; `Kmeans`: `KdTreeBasedKmeansEstimator`'s filtering algorithm, `IsFarther`, `GetClosestCandidate`, the iterations and the split points ITK-50 leaves out) | ITK v5.4.5: `Modules/Numerics/Statistics/include/itkKdTree.h/.hxx`, `itkWeightedCentroidKdTreeGenerator.h/.hxx`, `itkKdTreeGenerator.hxx`, `itkStatisticsAlgorithm.hxx`, `itkKdTreeBasedKmeansEstimator.h/.hxx` | Apache-2.0 |
| `blobs` (`detect`: the scales, `LaplacianRecursiveGaussianImageFilter` normalised across scale at each, the maxima over `3^D` neighbourhoods in three scales with `ImageBoundaryFacesCalculator`'s faces and `ZeroFluxNeumann` values, the per-work-unit heaps with libstdc++'s `push_heap`, `pop_heap`, `sort_heap` and `std::merge`, the threshold between scales; ANTS-112's corrected list and ANTS-60's per-thread heaps) | ANTs v2.6.5: `Utilities/itkMultiScaleLaplacianBlobDetectorImageFilter.h/.hxx` (Bradley Lowekamp, a **public-domain** work of the U.S. National Library of Medicine); ITK v5.4.5: `Modules/Filtering/ImageFeature/include/itkLaplacianRecursiveGaussianImageFilter.hxx`, `Modules/Core/Common/include/itkNeighborhoodAlgorithm.hxx` (`ImageBoundaryFacesCalculator`), `itkZeroFluxNeumannBoundaryCondition.hxx`, `Modules/Core/SpatialObjects/include/itkGaussianSpatialObject.h` (`GetObjectRadius`'s use); libstdc++'s `std::push_heap`, `pop_heap`, `sort_heap`, `merge` (GCC 14.3's `bits/stl_heap.h`, `bits/stl_algo.h`, reimplemented from their code paths as the oracle's GCC builds them) |

Parity records: [ants-image-math](../../docs/validation/ants-image-math.md),
[ants-threshold-image](../../docs/validation/ants-threshold-image.md),
[ants-smooth-image](../../docs/validation/ants-smooth-image.md),
[ants-resample-image-by-spacing](../../docs/validation/ants-resample-image-by-spacing.md),
[ants-n4](../../docs/validation/ants-n4.md),
[ants-denoise](../../docs/validation/ants-denoise.md),
[ants-ai](../../docs/validation/ants-ai.md) (the blob detector).
Behaviour found while porting: [ants-image-programs.md](../../docs/findings/ants-image-programs.md),
[ants-gaussian-filters.md](../../docs/findings/ants-gaussian-filters.md),
[ants-morphology.md](../../docs/findings/ants-morphology.md),
[ants-n4.md](../../docs/findings/ants-n4.md),
[ants-denoise.md](../../docs/findings/ants-denoise.md),
[ants-ai.md](../../docs/findings/ants-ai.md#blobs).

`gaussian::gradient_recursive_gaussian` stores each component as ITK's `GradientRecursiveGaussianImageFilter` does through `NthElementImageAdaptor<TOutputImage, float>` (ITK v5.4.5, `Modules/Filtering/ImageGradient/include/itkGradientRecursiveGaussianImageFilter.h/.hxx`): the quotient by the spacing rounded to float.

**ITK 4.13.2 and the C library's bits (track C relay 53 of FreeSurfer's foundations, 2026-11-30).**
FreeSurfer 8.2.0's `AntsN4BiasFieldCorrectionFs` and `AntsDenoiseImageFs` link ITK 4.13.2
(`InsightToolkit-4.13.2`, Apache-2.0) and FreeSurfer's copy of the AdaptiveDenoising filter; their
N4, shrink, B-spline, Gaussian kernel and denoiser arithmetic reads the same as 5.4.5's and
24825c8's (`docs/freesurfer/third-party.md` §10), and these modules give the official programs'
bits (`docs/findings/freesurfer-ants-n4.md`, `freesurfer-ants-denoise.md`). The only addition: a
choice of the C library's last bits for an original program linked with glibc 2.35, for its
`reproduce` mode only (`larmorx_core::math`'s `logf_glibc`, `expf_glibc`, `exp_glibc`, Arm's
Optimized Routines as glibc ships them): `n4::N4Parameters::glibc_math` (`logf`, `expf`, `exp`),
`adaptive_denoising::AdaptiveNlmParameters::glibc_math` (`expf` of the weights and the Rician
factor, `exp` of its Bessel functions), `discrete_gaussian::DiscreteGaussianOptions::glibc_math` and
`gaussian_kernel_with` (`exp` of `GaussianOperator`'s kernel). The default stays correctly rounded.
`n4::N4Parameters::keep_nonpositive` lets a caller keep ITK's ANTS-40 apart from its mode (FreeSurfer's
program, FS-1335; `N4Result::nonpositive` counts the voxels concerned); `None`, the default, follows
`upstream_defects` as before.
