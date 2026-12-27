# Provenance: larmorx-freesurfer-filter

**Replica: translated from FreeSurfer's source.** This crate holds `fs.filter` (wave 3.1) of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): volume filters and morphology, intensity normalisation (with Burkardt's spline), segmentation helpers, flood fill, connected components, fast marching and clusters. It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

The crate was created empty by queue item 3.1-01 (`docs/freesurfer/queue.md`); each item that
brings code adds its files and functions here, with the third-party code it found in them
(CLAUDE.md rule 3: each ported file is audited for third-party code first).

| Module | FreeSurfer 8.2.0 | Item, relay |
|---|---|---|
| `src/conv.rs` | `utils/mrifilter.cpp` (`MRIgaussian1d` 2368, `MRIconvolve1d` 3006, `MRIconvolve1dByte` 3321, `MRIconvolve1dShort` 3464, `MRIconvolve1dInt` 3550, `MRIconvolveGaussian` 2564, `MRIgaussianSmoothNI` 6517, `MRIgaussianSmooth` 2643, `MRImaskedGaussianSmooth` 2665, `MRImean` 2034, `MRIstd` 2429, `MRIstdNonzero` 2496, `MRImodifySampledHeader` 2743, the reduction kernel 2890, `MRIreduce` 2891, `MRIreduce2D` 2943, `MRIreduce1d` 3722, `MRIreduceSlice` 3852); `include/mri.h` (`smni_*` 2035, `MRI_HEIGHT`/`WIDTH`/`DEPTH` 1500) | 3.1-42 (and 3.1-43's line 6517), track D relay 26 |
| `src/sobel.rs` | `utils/mrifilter.cpp` (`MRIdivergence` 923, `MRIlaplacian` 947, `MRIsobelFrame` 1109, `MRIsobel` 1125, `MRIxSobel` 1192, `MRIxSobelForAllTypes` 1242, `MRIySobel` 1322, `MRIySobelForAllTypes` 1369, `MRIzSobel` 1442, `MRIzSobelForAllTypes` 1490) | 3.1-42, track D relay 26 |
| `src/classify.rs` | `utils/mrifilter.cpp` (`MRImarkBorderVoxels` 4515, `MRIborderClassifyVoxel` 4687, `MRIreclassify` 4824, `MRIcomputeClassStatistics` 5395); `include/mri.h` (`MRI_AMBIGUOUS`, `MRI_WHITE`, `MRI_NOT_WHITE`) | 3.1-42, track D relay 26 |
| `src/cc.rs` | `utils/connectcomp.cpp` (`xoff6`..`zoff26` 30-36, `RemoveHoles` 38, `GrassFire6` 180, `GrassFire18` 260, `GetLargestCC6` 340, `GetLargestCC18` 391; `myList*`/`myQueue*` 779-1335 as a `VecDeque`) | 3.1-42, track D relay 26 |
| `src/diffuse.rs` | `utils/diffuse.cpp` (the global tables `sy`, `sx`, 28-29) | 3.1-42, track D relay 26 |
| `src/fmri.rs` | `utils/fmriutils.cpp` (`fMRImatrixMultiply` 49, `fMRIcovariance` 120, `fMRItemporalAR1` 193, `fMRInskip` 521, `fMRIndrop` 572, `fMRIframe` 623, `MRIvolMax` 1450, `MRIvolMin` 1486, `MRIconjunct` 1531, `MRIvolMaxIndex` 1571, `MRIframeMean` 1683, `MRIframeMedian` 1720, `MRIframeSum` 1745, `fMRIsubSample` 2371, `fMRIextractFrames` 2412, `ASLinterpMatrix` 2645, `fMRItoMatrix` 2681, `fMRIfromMatrix` 2719, `fMRIspatialCorMatrix` 2790, `fMRIcumSum` 2886, `MRIframeNorm` 2999); `utils/matrix.cpp` (`MatrixDemean` 4039, the in-place call only); `include/surfcluster.h` (`SIGN`) | 3.1-42, track D relay 27 |
| `src/volcluster.rs` | `utils/volcluster.cpp` (`clustAllocCluster` 40, `clustAllocClusterList` 60, `clustFreeCluster` 72, `clustFreeClusterList` 110, `clustValueInRange` 165, `clustInitHitMap` 181, `clustAddMember` 297, `clustGrowOneVoxel` 357, `clustGrow` 398, `clustMaxMember` 437, `clustPruneBySize` 458, `clustPruneByDistance` 486, `clustCopyCluster` 580, `clustCopyClusterList` 609, `clustCompareCluster` 623, `clustSortClusterList` 646, `clustComputeXYZ` 667, `clustComputeTal` 680, `clustClusterList2Vol` 693, `clustGetClusters` 778, `ConvertCRS2XYZ` 925, `MRIremoveVolumeIslands` 2056, `MRIremoveVolumeHoles` 2114); `include/volcluster.h` (`VOLCLUSTER`) | 3.1-43 (40-165), 3.1-44 (181-925) and lines 2056-2175, track D relay 27 |
| `src/nonpar.rs` | `utils/mrifilter.cpp` (`MRIreclassifyWMCtxNonPar` 4914, `MRIclassifyAmbiguousNonPar` 5093; `MRIcomputeClassStatisticsSeg` 5542, relay 56) | 3.1-42, track D relay 27; 3.2-31, relay 56 |
| `src/segment.rs` | `utils/mrisegment.cpp` (`MRImaxSegmentArea` 67, `MRImaxsegment` 83, `MRIsegment` 313, `MRIsegmentFree` 477, `MRIsegmentAlloc` 499, `mriSegmentMerge` 529, `mriSegmentReallocateVoxels` 573, `mriSegmentReallocateSegments` 638, `MRIsegmentToImage` 672, `MRIsetSegmentValue` 703, `mriSegmentNew` 727, `MRIcompactSegments` 757, `MRIsegmentDilate` 829, `MRIremoveSmallSegments` 883, `MRIeraseSmallSegments` 900, `mriComputeSegmentStatistics` 924, `MRIsegmentDilateThreshold` 958, `MRIsegmentMax` 1014, `MRIsegmentClearIgnoreFlags` 1034, `MRIfindMaxSegmentNumber` 1046, `MRIsegmentFill` 1061); `include/mrisegment.h` (`MSV`, `MRI_SEGMENT`, `MRI_SEGMENTATION`); `utils/rfa.cpp` (`csf_labels` 680) | 3.1-43, track D relay 28 |
| `src/flood.rs` | `utils/mriflood.cpp` (`MRISfloodoutside` 253, `MRISaccentuate` 433, `distance` 1129) | 3.1-43, track D relay 28 |
| `src/norm.rs` | `utils/mrinorm.cpp` (`mriBuildVoronoiDiagramShort` 1635, `mriBuildVoronoiDiagramFloat` 1795, `mriBuildVoronoiDiagramUchar` 1943, `MRIbuildVoronoiDiagram` 2097, `MRIsoapBubble` 2119, `mriSoapBubbleFloat` 2367, `mriSoapBubbleShort` 2521, `mriMarkUnmarkedNeighbors` 2708); `include/mrinorm.h` (`CONTROL_*`) | 3.1-43, track D relay 28; the `Gdiag` lines (1761, 1922, 2074, 2154, 2224, 2453, 2497, 2577) track A relay 38 |
| `src/mode.rs` | `utils/mrifilter.cpp` (`MRImodeFilter` 5712; FS-1192) | 3.2-38 part 2 (`mri_vol2vol --filter`), track A relay 54 |
| `src/normalize.rs` | `utils/mrinorm.cpp` (the file's state 75-81, `MRIsplineNormalize` 98, `mriSplineNormalizeShort` 168, `MRInormInit` 368, `MRInormFindPeaks` 555, `MRInormCheckPeaks` 610, `MRInormGentlyFindControlPoints` 1096, `MRInormFindControlPointsInWindow` 1260, `MRIbuildBiasImage` 1347, `MRI3dGentleNormalize` 1502, `mriRemoveOutliers` 2781, `MRI3dUseFileControlPoints` 2838, `MRI3dUseLabelControlPoints` 2940, `MRI3dWriteControlPoints` 2985, `MRI3dWriteBias` 2991, `MRInormAddFileControlPoints` 2997, `csf_in_window` 3292, `MRIapplyBiasCorrectionSameGeometry` 3635); `include/mrinorm.h` (`MNI`, the window and peak constants) | 3.1-43, track D relay 29 |
| `src/normalize.rs` (relay 30 part) | `utils/mrinorm.cpp` (`MRInormFillHistograms` 536, `MRInormalize` 724, `MRInormFindControlPoints` 774, `MRI3dNormalize` 1386, `remove_gray_matter_control_points` 3043, `find_tissue_intensities` 3355) | 3.1-43, track D relay 30 |
| `src/normalize.rs` (relay 31 part) | `utils/mrinorm.cpp` (`WSIZE` 3443, `MRInormFindHighSignalLowStdControlPoints` 3446, `MRInormalizeHighSignalLowStd` 3525); the speed work of relay 31 (the growth's frontier, the window search's running counts, direct byte access) changes no operation of the ported code | 3.1-43, track D relay 31 |
| `src/normalize.rs` (relay 59 part) | `utils/matrix.cpp` 878: `MRInormComputeWindows`' print of the volume's Talairach matrix ends with `MatrixPrint`'s `fflush(stdout)` on standard output (it went to a sink) | 3.2-37, track D relay 59 |
| `src/rfa.rs` | `utils/rfa.cpp` (`csf_labels` 680, `MRIcountCSFInNbhd` 690); `include/cma.h` (the labels) | 3.1-43, track D relay 31 |
| `src/t2mask.rs` | `utils/mri2.cpp` (`MRImask_with_T2_and_aparc_aseg` 4000; fs.volume's file, here for `GetLargestCC6`); `include/mri2.h` 137 | 3.1-43 (the orchestrator, 2026-11-15, from track C), track D relay 34 |
| `src/polv.rs` | `utils/mripolv.cpp` (the parts `mri_segment` reaches, first piece: the `ic_*_vertices` tables 29-37 as `init_basis_vectors` 1244 scales them and the basis vectors it makes, `MRIcentralPlaneOfLeastVarianceNormalVoxel` 3802, `MRIcpolvMedianCurveSegment` 3893, `MRIcpolvMedianCurveVoxel` 3940, `MRIcpolvMedianAtVoxel` 4078, `MRIintensitySegmentation` 3603, `MRImaskLabels` 3768; `compare_sort_farray` 1196) | 3.2-31, track D relay 55 (no queue item of its own: only `mri_segment` reaches mripolv.cpp) |
| `src/polv.rs` (relay 56) | `utils/mripolv.cpp` second piece: `MRIthickenThinWMStrands` (the compiled `#else` branch, 1660-1962, `TOO_THIN`; in place, as `mri_segment` calls it), `MRIremoveIslands` 4143, `MRIfillPlanarHoles` 4187 (in place), `MRIcpolvMaxWhiteAtVoxel` 4261, `MRIcpolvAllQuadrantsFilled` 4327 (the compiled `#if 1` branch); `include/mri.h`'s `THICKEN_FILL`, `NBHD_FILL`; FS-1216 to FS-1218, FS-1225. Two scans re-ordered with the same results (the planar holes' candidates listed once per pass; the neighbourhood filter in the strand's box) and direct reads of byte volumes (`vox_val`, `byte_read`); `MRIbinarize`/`MRIxor` of byte volumes done directly in `binarize_strand`/`xor_border` | 3.2-31, track D relay 56 |
| `src/mem.rs` | the row-pointer voxel macros of `include/mri.h` (`MRIvox`, `MRIseq_vox`, `MRIFseq_vox`, `MRISseq_vox`, `MRIIseq_vox` 1477-1495) as an access model (in, another voxel, outside) | 3.1-42, track D relay 26 |
| `src/fastmarch.rs` | `utils/mri_fastmarching.cpp` (`MRIextractDistanceMap`, 25-116); `include/fastmarching.h` (`FastMarching<sign>`: constructor, destructor, `Init`, `SetLimit`, `AddTrialPoint`, `AddAlivePoint`, `InitTrialFromAlive`, `Run`, `_UpdatePoint`, `_GetValue`, `_UpdateValue`, `InitFromMRI`, `_AddAlivePoint`; `HeapCompare`); `utils/mri.cpp` (`MRIdistanceTransform`, 15492-15540); since track D relay 33 `InitForOutsideMatch` (493-553; `outside_match`, `label_matches`: FS-609, FS-614, for the surface crate's `MRISextractOutsideDistanceMap`) and `_UpdateValue`'s `errno` (glibc's `sqrtf` of the first trinome's negative delta: `EDOM`) | 3.1-42, track D relay 25 |
| `src/gauss.rs` | `utils/mrifilter.cpp` 6517 (`MRIgaussianSmoothNI`), as `src/conv.rs` ports it, for `float`, `uchar`, `short` and `ushort` volumes: the same sums, those of zero weights left out | track F relays 5 and 6: `src/conv.rs` calls it (mri_coreg, mri_normalize, mri_convert, mri_volsynth, mri_vol2surf); the bytes of its lines one by one |
| `src/taps.rs` | `utils/mrifilter.cpp` 3006 (`MRIconvolve1d`), as `src/conv.rs` ports it: a row's sums side by side, in the processor's widest vectors | track F relay 6: every program that smooths with `MRIconvolveGaussian`; the bytes of the sums one by one |
| `src/fft.rs` | `utils/fftutils.cpp` (`ReorderArray`, `InitializeReverseBits`, `InitializeComplexRotations`, `FFT`, `RFFT`, `RFFTforward`, `CFFTforward`, `CFFTbackward`, `FFTswitch_with_z`, `FFTinv_quarter`, `argument`, `FFTreim_to_modarg`, `FFTmodarg_to_reim`: the first five a C translation of Exocortex.DSP's `Fourier.cs`, Ben Houston, BSD licence, its notice in the file and in `NOTICE`; found here by comparing the two, `Fourier.cs` SHA-256 `f55782860d96...` from github.com/curit/ExocortexDSP); `utils/mrifilter.cpp` (`MRI_Gaussian` 6027, `MRI_fft` 6054, `MRI_ifft` 6209, `MRI_fft_gaussian` 6328) | no queue item (`mri_volsynth --fft`), track F relay 5 |

Third-party code: `src/fft.rs` alone (Exocortex.DSP's Fourier transform, BSD, named in its row and in
`crates-freesurfer/NOTICE`); none in the other files (FreeSurfer's own code under FreeSurfer's licence: the
headers name Florent Segonne for `mri_fastmarching.cpp` and `connectcomp.cpp`, Bruce Fischl for
`mrifilter.cpp`; MGH's copyright). The trial queue is libstdc++'s `std::priority_queue` (GCC 8.4.0's `bits/stl_heap.h`:
`__push_heap`, `__adjust_heap`, `__pop_heap`; GPL-3.0 with the GCC Runtime Library Exception):
its steps are written here from the algorithm (a binary heap's sift-up and sift-down in that
order, `specs/freesurfer-filter.md` §5), not copied; the official build's machine code
(`mri_fastmarching.cpp.o` of the unit oracle) gave `_UpdateValue`'s operand orders.

`mriflood.cpp`'s surface functions (`MRISshell` 154, `MRISribbon` 97, `MRISmakeBoundingVolume`
1421, `MRISfillInterior` 1495) are in `larmorx-freesurfer-surf`'s `src/mriflood.rs` (relay 32: they
draw the surface, and the surface crate builds on this one). Since relay 32 `MRISfloodoutside`
fills breadth-first the closure FreeSurfer's sweeps converge to (the same voxels; a dense byte
volume read and written directly; `docs/findings/freesurfer-filter.md` §16).

`InitForOutsideMatch` and `MRISextractOutsideDistanceMap` (`utils/mris_fastmarching.cpp`, the
surface variant) are not here: they need `MRISbinarizeVolume` (3.1-51's leftovers).

## Changes from the originals

- (track D's relay 62, `mri_ca_normalize`'s speed; the same values) `MRIbuildVoronoiDiagram` of a short field grows
  from its frontier as the byte and float versions do (interior voxels by fixed offsets, a byte control volume's
  bytes read straight, its `CONTROL_TMP` marks cleared in place); `MRImean` of a byte or short volume laid out in one
  buffer sums its windows as running integer box sums (each sum a whole number below 2^24 in magnitude, exact in
  FreeSurfer's `float` sum in any order).

- The distance volume's frame 0 is read and written in its own bytes (no copy); the status volume
  is a byte array of the extent (FreeSurfer's `MRIalloc` of bytes, allocated the same way).
- The points `Run` appends to the alive list are not kept (nothing reads them).
- When the march reaches its limit the queue's points are set far at the limit in array order
  (FreeSurfer pops them one by one: the same result).
- FS-539 to FS-544 (`larmorx_core::defects`): the default corrects them; `reproduce` gives
  FreeSurfer's results, with FS-540's and FS-541's memory contents filled with the pass's limit.
- `mrifilter.cpp`'s OpenMP loops run in one thread's order (`MRIgaussianSmoothNI`'s kernel sum
  included); `MRIconvolve1d`'s loops of a `float` source (track D relay 60) and `MRIgaussianSmoothNI`'s
  three line loops (track C relay 54: `smooth_lines`, each line's sums `MatrixMultiply`'s own,
  `tests/smooth_ni_threads.rs`) run on `Globals::threads` with the one-thread bytes; `exec_progress_callback` and `global_progress_range` (no output) are not kept, nor
  `MRIcomputeClassStatistics`' diagnostic `border.mgz` and Gaussian fit under `DIAG_SHOW` and
  `DIAG_VERBOSE`.
- The integer outputs and conversions go through `larmorx_freesurfer_core::utils::nint` (FS-12) and
  FS-557's truncation; the direct accesses through `src/mem.rs` (FS-546, FS-547, FS-555, FS-559).
- FS-545 to FS-561 (`larmorx_core::defects`): the default corrects them (FS-558 is kept in both
  modes until measured, rule D); `reproduce` gives FreeSurfer's results, but where FreeSurfer
  crashes, hangs or touches memory outside its volumes (an error, or the accesses dropped and read
  as 0).
- `mrisegment.cpp`: a segment's voxel list is a vector of `nvoxels` (no spare capacity: FreeSurfer's
  `max_voxels` only decides memory); the scan's search for an empty slot and the compaction's
  search for the next live slot resume where they stopped (the same slots, linear instead of
  quadratic); `MRImaxsegment` takes `getMemoryUsed` as a function. FS-577 to FS-582.
- `mrinorm.cpp`'s Voronoi diagram and soap bubble work on arrays of the volumes' values and write
  them back; FreeSurfer's byte accesses of wider volumes read their bytes (FS-585); the float soap
  bubble's OpenMP loop runs in one thread's order (FS-584). FS-583 to FS-586.
- Relay 60 (speed and threads, the same values): the fast marching's queue and alive list hold
  places, not coordinates, and its initialisation keeps each voxel's "label or not" as a bit;
  `MRIconvolve1d` of a float source and `mriSoapBubbleFloat`'s passes run on the run's threads
  (`Globals::threads`; FreeSurfer's OpenMP loops at or above the ROMP level), one thread's answer
  for any count (the soap bubble's largest change kept per thread and combined: FS-584 never
  reproduced); `MRIframeMean` and `fMRIcovariance` visit the voxels slices outermost where every
  access is within the volumes.
  Relay 61 (track D): `fMRIextractFrames`' loop (a plain OpenMP loop) on the run's threads (runs of
  whole slices, `uchar`/`int`/`float` outputs converted as `MRIsetVoxVal`; another type or a
  conversion that notes a defect: one thread); `MRInormFindControlPointsInWindow`'s window test as
  running counts in the memory's order and both control-point searches' byte control volumes read
  and written directly (the same values, no notice possible there).
- Relay 8 of track G (2026-12-23, for `mri_fwhm`), three new files. `src/spatial_ar.rs`: `utils/fmriutils.cpp` `fMRIsumSquare` (237-279), `fMRIdetrend` (1770-1801),
  `fMRIspatialAR1` (1812-1965), `fMRIspatialAR2` (1979-2133), `fMRIspatialAR1Mean` (2140-2177), `fMRIspatialARreduce` (2185-2228), `fMRIarToFWHM` (2238-2272), `fMRIspatialAR2Mean`
  (2278-2320), `SpatialINorm` (3109-3135), `fMRIspatialARN` (3144-3256); `utils/randomfields.cpp` `RFglobalStats` (313-345), `RFar1ToGStd`, `RFar1ToFWHM` (524-544). Changes: a row of voxels at a
  time, on threads (the same sums in the same order); whole numbers' statistics in integers (exact).
  `src/blur.rs`: `utils/mrifilter.cpp` `MRImedian` (2164-2283), `MRItemporalGSmooth` (6775-6806), `MRImotionBlur2D` (7021-7224; the nearest voxel only, as its one caller asks),
  `MRImaskedGaussianSmooth` with `mri.h`'s mixture (FS-2076, FS-2231). `src/gaussmat.rs`: `MRIgaussianSmoothNI` (6518-6768) of a `float` volume, fast (its tests: `conv.rs`'s bits).
- Relay 82 of track D (speed; the same bits): `norm::mri_build_voronoi_diagram` grows a `float` diagram with `grow_float` (larmorx's own
  arrangement: each voxel of a layer adds to its neighbours' sums, by slices on threads; `tests/voronoi_growth.rs`).
- Relay 84 of track D (speed and memory; the same bits; larmorx's own arrangement): `classify::Plain` relabels volumes of bytes on threads, a slice at a time, passing over the
  empty rows of a window (`tests/reclassify_threads.rs`: against the walk voxel by voxel); the Voronoi diagram of a `short` or byte volume reads its first frontier off the marks.
