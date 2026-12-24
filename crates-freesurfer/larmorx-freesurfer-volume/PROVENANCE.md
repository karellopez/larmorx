# Provenance: larmorx-freesurfer-volume

**Replica: translated from FreeSurfer's source.** This crate holds `fs.volume` (3.1-35 to 3.1-41) and `fs.bspline` (wave 3.2) of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): the `MRI` structure, voxels and frames, conforming, regions, voxel lists, resampling, transforms (LTA, `.xfm`, FSL matrices), the Talairach helpers, warp fields and CMA labels (`fs.volume`); EPFL's B-splines as Reuter's `mriBSpline.cpp` writes them, crediting EPFL (`fs.bspline`). It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

| FreeSurfer file | What | Item | Here |
|---|---|---|---|
| `utils/transform.cpp` 285-603 | `vg_print`, `getVolGeom`, `copyVolGeom`, `writeVolGeom`, `readVolGeom`, `vg_i_to_r`, `vg_r_to_i`, `TkrVox2RASfromVolGeom`, `vg_isEqual`, `vg_isNotEqualThresh` (taken first from 3.1-39 for the surface readers) | 3.1-39 | `vgeom.rs` |
| `utils/mri.cpp` 1966-2450, 3128, 3863-4090, 4315-4360, 4696-4800, 4913-5555, 5597-5760 | `MRImatch`, `MRImatchDimensions`, `MRIlinearScale`, `MRIscalarMul`, `MRIscalarMulFrame`, `MRIlabelValRange`, `MRIvalRange`, `MRIvalRangeFrame`, `MRIvalRangeRegion`, `MRIcheckSize`, `MRIextract`, `MRIcopyFrames`, `MRIextractRegion`, `MRIextractInto`, `MRIclear`, `MRIthreshold`, `MRIupperthresholdAllFrames`, `MRIinvertContrast`, `MRIbinarize`, `MRIsubtract`, `MRIabs`, `MRIpos`, `MRIneg`, `MRIadd`, `MRImultiply`, `MRIscaleAndMultiply`, `MRIdivide`, `MRIclone`, `MRIcloneBySpace` (the row-pointer macros of `include/mri.h`: `MRIvox`, `MRIseq_vox`, `MRIFseq_vox`, `MRISseq_vox`, `MRIUSseq_vox`, `MRIIseq_vox`, `MRILseq_vox` with `machine.h`'s `long32`) | 3.1-35 | `arith.rs`, `rows.rs` |
| `utils/mri.cpp` 5557-5588 (`MRIaverage`), 9434-9501 (`MRIsampleVolumeFrameType`'s nearest path at whole coordinates, `arith.rs`), 56-61, 3281-3312, 3515-3741, 4371-4490, 6007-6044, 6156-6192, 9371-9426 (the nearest path), 10814-10832, 12829-12862, 15408-15485 | `MRIsetSampleVolumeDerivativeSign`, `MRIvoxelToTalairach`, `surfaceRASFromVoxel_`, `voxelFromSurfaceRAS_`, `surfaceRASFromRAS_`, `MRIRASToSurfaceRAS`, `MRIvoxelToSurfaceRAS`, `GetSurfaceRASToVoxelMatrix`, `MRIsurfaceRASToVoxel`, `MRIcenterOfMass`, `MRIprincipleComponents`, `MRIdump` (moved with `MRIvolumeDeterminant` to larmorx-freesurfer-mri's `info.rs` by track A's relay 26, re-exported here), `MRIcompareHeaders`, `MRIsampleVolumeType` (`SAMPLE_NEAREST`), `MRIindexNotInVolume`, `MRIvolumeDeterminant` (with `stuff_four_by_four`), `MRIdircosToOrientationString`, `MRIsliceDirectionName` | 3.1-35 (the last four taken early from 3.1-36 to 3.1-38) | `coords.rs` |
| `utils/mriio.cpp` 263-288 | `getSliceDirection` (taken from fs.io for `MRIvoxelToTalairach`) | 3.1-25 | `coords.rs` |
| `packages/minc/minc_volume_io.c` 199-250 | `transform_point` (`homogenous_transform_point` with `w = 1`) in the official build's operand order (`coords::transform_point_fs`) | 3.1-14 | `coords.rs` |
| `utils/mri.cpp` 11600 | `MRIcopyFrame` (taken early for `MRIcopyFrames`) | 3.1-36 | `arith.rs` |
| `utils/mri.cpp` 14858 | `MRIcalcCRASforExtractedVolume` (taken early for `MRIextractInto`; `affine.h`'s `AffineMV` as the official build inlines it) | 3.1-37 | `arith.rs` |
| `utils/mri.cpp` 9033-9146, 9371-9501, 9688-9765, 10187-10207, 10254-10372, 10463-10581, 10582-10813 | `MRIsampleVolumeFrame`, `MRIsampleVolumeType`, `MRIsampleVolumeFrameType`, `MRIsampleVolume`, `MRIcubicCoeff`, `MRIcubicSampleVolume`, `MRIcubicSampleVolumeFrame`, `ham_sinc`, `MRIsincSampleVolume`, `MRIsincSampleVolumeFrame` (the official build's operand orders from the unit oracle's `mri.cpp.o`; `include/machine.h`'s `long32`); relay 49 of track C: `ByteSampler`, `MRIsampleVolumeFrame` of a byte volume with its voxels read straight from the buffer (the same operations in the same order; for the Powell registration's costs) | 3.1-36 | `sample.rs` |
| `utils/mri.cpp` 6313-6349, 6472-6556, 6670-6735 | `MRItranslate`, `MRIrotateX_I`, `MRIrotateY_I`, `MRIrotateZ_I`, `MRIrotate_I` | 3.1-35 | `rotate.rs` |
| `utils/mri.cpp` 2754-3011 | `MRIfindApproximateSkullBoundingBox` (`MIN_DARK`, `MAX_LIGHT`) | 3.1-35 | `skull.rs` |
| `utils/transform.cpp` 1576-1621, 2737-3240, 3332-3365; `utils/utils.cpp` 284-304 | `TransformFileNameType`, `ltaReadRegisterDat`, `mincFindVolume`, `mincGetVolumeInfo`, `mincGetVolInfo`, `ltaMNIreadEx`, `ltaReadFileEx`, `LTAreadExType`, `LTAreadEx`, `ltaFSLread`; `fgetl`'s buffer as these functions read it | 3.1-39 | `ltaread.rs` |
| `include/cma.h` (whole); `utils/cma.cpp` 463-1098, 1541-1645, 2117-2160 | the label numbers and the `IS_*` macros (transcribed mechanically); `IsSubCorticalGray`, `SupraTentorialVolCorrection`, `CorticalGMVolCorrection`, `MRIasegContraLatLabel`, `MRIlrswapAseg`, `MRIlrswapSeg`, `MRIfixAsegWithRibbon`, `brainVolumeStatsFilename`, `CacheBrainVolumeStats`, `ReadCachedBrainVolumeStats` (its compute step the caller's), `MRIoneHotEncode`; libstdc++'s `>> double` (`num_get`, "C" locale) as these functions read the cache | 3.1-35 | `cma.rs` |
| `utils/label.cpp` 3111-3236, 3285-3305; `include/label.h` 78; `utils/mrisurf_mri.cpp` 7199-7247, 7473-7530 | `LabelToScannerRAS`, `LabelToSurfaceRAS` (`LabelFromScannerRAS`), `LabelToVoxel`, `LabelVoxelToSurfaceRAS`; `MRISsurfaceRASToVoxel` and `MRISsurfaceRASFromVoxel` over the surface's `VolGeom` (track A's module of fs.labels, relay 22) | 3.1-31 | `label_coords.rs` |
| `utils/mriio.cpp` 1297-1308 | `MRIwriteFrame` (track A's module of fs.io, relay 22) | 3.1-30 | `io_frames.rs` |
| `utils/mriio.cpp` 305-427 | `mriConformed`, `MRIfindMinSize`, `MRIfindRightSize` (fs.io's item, placed beside `getSliceDirection`; track A relay 36) | 3.1-28 | `conformed.rs` |
| `utils/mri.cpp` 9573-9670 | `MRIinterpolateIntoVolume`, `MRIinterpolateIntoVolumeFrame` (every type; `GCAMinvert`, fs.gca, calls them; track A relay 38) | 3.3-06 | `interpolate_into.rs` |
| `utils/mri.cpp` (`MRIsampleSeqVolume`) | the same values for a `float` volume of many frames at many points: the corners and weights once per point (relay 4 of track F, for `mri_vol2surf`) | 3.5-04 | `points.rs` |
| `utils/mriBSpline.cpp` 40-132, 136-250, 252-485, 766-937 (order 3), 1353-1385, 1521-1642, 1644-1668, 1670-2976; `include/mriBSpline.h` | **fs.bspline** (3.2-01; relay 39 of track C): `MRI_BSPLINE`, `MRIallocBSpline`, `MRIfreeBSpline`, `MRItoBSpline`, `MRIsampleBSpline`, `MRIsampleSeqBSpline`, `MRIlinearTransformBSpline`, `MRIapplyRASlinearTransformBSpline`, `LTAtransformBSpline`, `MRIdownsample2BSpline`, `MRIupsample2BSpline`; the static `InitialCausalCoefficient`, `InitialAntiCausalCoefficient`, `ConvertToInterpolationCoefficients`, `get/set{X,Y,Z}Line(Stop)`, `initPoles`, `BsplineWeights`, `PyramidFilterCentered` (order 3, the only filter `GetPyramidFilter` is asked for), `ReduceCentered_1D`, `ExpandCentered_1D`, `Reduce_1D`, `Expand_1D` (the official build's operand orders from the unit oracle's `mriBSpline.cpp.o`, `docs/findings/freesurfer-volume.md` §30). **Credit:** the file follows Thévenaz, Blu and Unser, "Interpolation Revisited", IEEE TMI 19(7) 739-758 (2000), and the example code of EPFL's Biomedical Imaging Group (<http://bigwww.epfl.ch/thevenaz/interpolation/>: the causal and anticausal initialisations, the poles and weights of degrees 2 to 9); its pyramid filters are Michael Unser's (NIH, 1992, 1994), Patrick Brigger's (NIH, 1996) and Daniel Sage's (EPFL, 1999), <http://bigwww.epfl.ch/sage/pyramids/>; FreeSurfer distributes the file (Martin Reuter's) under its licence with MGH's notice (`docs/freesurfer/third-party.md` TP-05, P-10). Not translated: the other pyramid filters (`PyramidFilterSplinel2`, `PyramidFilterSplineL2`, `PyramidFilterCenteredL2`, the other orders of `PyramidFilterCentered`) and `ReduceStandard_1D`, `ExpandStandard_1D`: static, never chosen | 3.2-01 | `bspline.rs` |
| `utils/mri.cpp` 13802 (`MRIdrand48`); `utils/mriset.cpp` 3308, 3360 (`MRIsphereMask`, `MRIsetBoundingBox`); `utils/mri2.cpp` 2378, 2499, 2546, 3746, 3799 (`MRIsum2All`, `MRIchecker`, `MRIgrid`, `MRIsliceNo`, `MRIcrs`); `utils/fmriutils.cpp` 2331 (`fMRIaddOffset`); `utils/randomfields.cpp` 165, 283, 313, 348, 464-522 (`RFsynth`, `RFrescale`, `RFglobalStats`, `RFdrawVal`, the expected means and deviations) | volumes made from nothing, for `mri_volsynth`; the draws of RANLUX389 from `larmorx_core::ranlux` (the clean room; no line of FreeSurfer's transcription of GSL read) | no queue item, track F relay 5 | `src/synth.rs` |
| `utils/mri.cpp` (`MRIsampleVolumeDerivativeScale`, as `deriv`) | the derivative at one scale over many points: the weights once, a volume of bytes read straight, `deriv`'s bits (relay 78 of track D) | 3.1-36 | `linederiv` |
| no upstream code | three loops over a whole volume of bytes made on the bytes themselves (`MRIreplaceValuesUchar`'s, `MRIvoxelsInLabel`'s, the box of `MRIdilateLabelUchar` and `MRIdilateThreshLabel`), the loops' own answers (relay 83 of track C) | | `bytes` |
| `utils/mrimorph.cpp`, `utils/mri2.cpp` (`MRIclipBrightWM`, `MRIfindBrightNonWM`, as `labels` and `mri2ops`) | both on two volumes of bytes read straight, the dilations from the labelled voxels: `labels`' and `mri2ops`' voxels and messages (relay 81 of track D) | 3.1-36 | `brightwm` |

No third-party code in these lines (the audit of `docs/freesurfer/third-party.md`). `readVolGeom`'s
`sscanf` calls are modelled on glibc 2.35's behaviour measured as a black box (the open
`validation/investigations/glibc-scanf-probe/`; the conversions themselves are
`larmorx-freesurfer-core`'s `cscan`), no glibc code.

## Changes from the originals

- `src/label_coords.rs` and `src/io_frames.rs` (track A, relay 22; `docs/findings/freesurfer-io.md` Part 12):
  FS-437 (a voxel label of a surface made tkregister RAS with the surface's voxels-to-RAS conversion,
  rule A; `reproduce` FreeSurfer's opposite direction) and FS-438 (`MRIwriteFrame` returns the write's
  status, rule A; `reproduce` 0). The label's surface is given as its volume geometry (FreeSurfer reads
  only `mris->vg`).

- `readVolGeom`: FS-285 to FS-288 (`docs/findings/freesurfer-volume.md` §1): the words are read whole
  (FS-285, FS-286; `reproduce` compares what the official build compares after FS-286's overflow);
  a line with no word is neither counted nor read by default (FS-287); before any word, no key in
  both modes (FS-288).
- The voxel arithmetic: FS-289 to FS-297 (`docs/findings/freesurfer-volume.md` §3): accesses outside
  a smaller volume (FS-289 other voxels, `reproduce` follows; FS-290 memory, never made); the byte-only
  functions on other types an error (FS-291); `MRIdivide`'s byte loop moves on (FS-292); a destination
  of another type kept (FS-293); a negative row length an error (FS-294); the new volume's start and
  end with the float voxel sizes (FS-295); a NaN stored as 0 (FS-296); 64-bit rows copied from their
  column (FS-297).
- The samplers, moves, head box and transform reading: FS-298 to FS-310 (`docs/findings/freesurfer-volume.md`
  §5-7): long volumes sampled whole (FS-298), cubic sums over 8 (FS-299), samples stored with the
  volume's conversion (FS-301), rule A; the cubic frame window's unread points 0 (FS-300), a sample
  never set 0 (FS-303), the `.lta` header values never set 0 (FS-308), a long name classified whole
  (FS-306), both modes; the crashes and hangs errors (FS-302, FS-304, FS-305, FS-307, FS-309, FS-310).
  `MRIrotateX_I` and the others do not allocate the clone FreeSurfer loses. `MRIreadHeader` and
  `regio_read_register` (fs.io) are the caller's (`ltaread::LtaIo`).
- The CMA labels and segmentation functions: FS-311 to FS-315 (`docs/findings/freesurfer-volume.md` §8):
  a voxel label that is NaN or beyond `int` saturates (FS-311), a thalamus voxel counts once (FS-312),
  `Right_vessel` counts as `Left_vessel` does (FS-313), rule A; a cache line without a number that
  ends in white space gives no number (FS-314, an error under `reproduce`); label lists read past
  their numbers an error (FS-315). `USE_AVERAGE305` comes from `ltaread::LtaIo::env` (the program's
  environment), not the process's.
- `src/resize.rs` (3.1-36; relay 16): `utils/mri.cpp` `MRIsetResolution`, `MRIvalueFill`, `MRIfillFG`,
  `MRIextractPlane`, `MRIfillPlane`, `MRIupsampleN`, `MRIupsample2`, `MRIupsampleNConserve`,
  `MRIdownsample2`, `MRIdownsampleN`, `MRImeanFrameThresh`, `MRIchangeType`, `MRISeqchangeType` and (from
  3.1-37) `MRIlimits` (moved to larmorx-freesurfer-mri's `info.rs` by track A's relay 26, re-exported
here); `include/macros.h`'s `MAX`; the official build's operand orders from the unit
  oracle's `mri.cpp.o` (`docs/findings/freesurfer-volume.md` §9). Changes: FS-316 (the fill's seed clamped
  by its own axis), FS-318 (the frame's mean of the frame asked for), rule A; FS-317 (out-of-range
  conversions clamped, D13); FS-319 (an error, both modes); the fill keeps the bytes written where the
  destination holds no voxel and reads them back (FreeSurfer reads back the memory it wrote).
- `src/seq.rs` (3.1-36; relay 17): `utils/mri.cpp` `MRIinterpolateIntoVolume`, `MRIinterpolateIntoVolumeFrame`,
  `MRIsampleSeqVolume`, `MRIsampleSeqVolumeType`, `MRItrilinKernel`, `MRIsampleVolumeFrame_xyzInt_nRange_floats`,
  `MRIsampleVolumeFrameType_xyzInt_nRange_SAMPLE_NEAREST_floats` (compiled: `include/faster_variants.h`); operand
  orders from the unit oracle's `mri.cpp.o` (`docs/findings/freesurfer-volume.md` §10). Changes: FS-320 (sums clamped
  to the type's range), FS-321 (64-bit voxels added into whole), rule A.
- `src/deriv.rs` (3.1-36; relay 17): `utils/mri.cpp` `MRIsampleVolumeDerivativeScale`, `MRIsampleVolumeDerivative`,
  `MRIsampleVolumeGradient`, `MRIsampleVolumeGradientFrame`, `MRIneighborsOn`, `MRIneighborsOn3x3`,
  `MRIneighborsInWindow`, `MRIneighbors`, `MRIneighborsInRange`, `MRIneighbors3x3`, `MRIneighborsOff`,
  `MRIneighborsOff3x3`. Changes: FS-322 (a value never written taken as 0, both modes), FS-323 and FS-324 (errors,
  both modes).
- `src/xform.rs` (3.1-36, 3.1-37, 3.1-38; relay 17): `utils/mri.cpp` `MRIinverseLinearTransform`,
  `MRIapplyRASlinearTransform`, `MRIapplyRASlinearTransformInterp`, `MRIapplyRASinverseLinearTransform`,
  `MRIlinearTransform`, `MRIlinearTransformInterp`, `MRIgetResampleMatrix`, `MRIrasXformToVoxelXform`;
  `utils/mriset.cpp` `MRIsetValues`. Changes: FS-325 (a value never written taken as 0, both modes); cubic B-spline
  sampling is a port error until `fs.bspline` (wave 3.2) exists.
- `src/resize.rs`, relay 17: `MRIextractPlane` stores the float it read (no round trip through `double`, as the
  official build; the debug build quieted signalling NaNs before).
- `src/resample.rs` (3.1-37; relay 18): `utils/mri.cpp` `MRIresample`, `MRIresampleFill` (12072-12657), the limit
  macros (75-95); the trilinear sum's operand orders, the nearest path's bit copies and the 4-byte long stores from
  the unit oracle's `mri.cpp.o` (`docs/findings/freesurfer-volume.md` §11). Changes: FS-326 (every vote counted),
  FS-328 (64-bit voxels written whole), rule A; FS-327 (an error, both modes); cubic B-spline sampling is a port
  error until `fs.bspline` (wave 3.2) exists. Relay 60 of track A, speed only (the same bytes, `mri_convert
  --conform` 3.3 -> 1.65 s): the resample matrix's rows taken once for each voxel's product (fs.core's `mul_rows4`,
  `MatrixMultiply`'s float sums), the corners read through fs.mri's `FrameReader` and the stores made at the
  voxel's offset when a volume's rows are its plain layout (`plain_layout`: not FS-298's or FS-328's 64-bit
  volumes, nor a header changed after the allocation), the fill of +0 into the fresh volume left out for the
  five plain types (a byte volume of several frames keeps it for FS-461's notice); `src/rows.rs`'s `encode`
  returns its bytes in an array (no allocation per voxel).
- `src/arith.rs`, relay 18 (3.1-38): `utils/mriset.cpp` `MRIcheckVolDims` (73-98), `MRIreplaceValues` (2263-2297),
  `MRIreplaceValuesUchar` (2338-2368). Change: FS-461 (every frame replaced), rule A. FreeSurfer's OpenMP loop over
  the slices writes each voxel once: run in order.
- `src/stats.rs` (3.1-37; relay 19): `utils/mri.cpp` `MRIprintStats`, `MRIstats` (12681-12828), `MRItype2str`
  (16535-16558), `MRIcropBoundingBox` (15191-15200), `MRIcalcCRASforSampledVolume` (14776-14842; `affine.h`'s
  `AffineMV` as in `MRIcalcCRASforExtractedVolume`). Changes: FS-329 (the 64-bit voxels read), rule A; FS-330 (0 for
  values never written), FS-462 (an error), both modes.
- `src/orient.rs` (3.1-37; relay 19): `utils/mri.cpp` `stuff_four_by_four` (12863-12908), `MRIvoxelXformToRasXform`
  (12992-13008), `MRIsetVoxelToRasXform` (13019-13075), `MRIgetVoxelToVoxelXform` (15202-15212),
  `MRIorientationStringToDircos` (15256-15319), `MRIcheckOrientationString` (15328-15398); `getenv` through the
  caller's `Environment`. Changes: FS-463 (NUL past the end), FS-464 (an error), both modes.
- `src/image.rs` (3.1-35's image part; relay 19): `utils/mri.cpp` `MRItoImageView` (6796-7106), `MRItoImage`
  (7115-7155), `ImageToMRI` (7157-7314), on track A's `larmorx_freesurfer_io::image`. Changes: FS-466 (each RGB frame's
  own pixels), rule A; FS-465 (only the pixels written and read), both modes. `register_io` (larmorx's own, relay 31 of
  track A) registers `ImageToMRI` and `MRItoImage` with fs.io's `upper` table, which `mri_read` and `MRIwriteType` call.
- `src/labels.rs` (3.1-37; relay 19): `utils/mri.cpp` `MRIsmoothParcellation` (13124-13186), `MRIeraseBorderPlanes`
  (13188-13220), `MRImaxInNbhd` (13286-13304), `MRIcountNonzeroInNbhd`, `MRIareNonzeroInNbhd` (13329-13362),
  `MRIfindNearestNonzeroLocation` (13363-13401), `MRImeanInLabelMultispectral` .. `MRImaxInLabelInRegion` (14108-14246),
  `MRImakePositive` (14247-14269), `MRImarkLabelBorderVoxels` (14671-14718), `MRIcomputeLabelNbhd` (14720-14765),
  `MRIlabelsInNbhd`, `MRIlabelsInPlanarNbhd` (15807-15857), `MRIlabelBoundingBox` (16224-16250), `MRIcountThreshInNbhd`,
  `MRIfillBox` (16373-16404), `MRImaskZero` (16518-16533), `MRIclipBrightWM` (17744-17776); `WM_MIN_VAL`
  (`include/mri.h`), `DEFAULT_DESIRED_WHITE_MATTER_VALUE` (`include/mrinorm.h`). Changes: FS-468 (clamped bytes), rule
  A; FS-467 (a bin of its own), both modes; FS-12's rule for the `(int)` truncations.
- `src/labels.rs` (3.1-37; relay 20): `utils/mri.cpp` `MRIvoxelsInLabelWithPartialVolumeEffects` (14346-14583),
  its label windows kept as sorted maps of the labels met (the same reads and `float` sums as `MRIcomputeLabelNbhd`),
  operand orders from the official build (`volume += vox_vol`; `vox_vol * pv + volume`). Changes: FS-469 (an own label
  outside the limit takes its window mean), both modes; FS-470, FS-471 (crashes: errors; tables past the stack counted).
- `src/frames.rs` (3.1-37; relay 20): `utils/mri.cpp` `MRIrandn` (13718-13751), `MRIconst` (13926-13999),
  `MRInormalizeSequence` (14005-14043), `MRInormalizeFrames`, `MRInormalizeFramesMean`, `MRInormalizeFramesFirst`
  (15945-16020), `MRIsort`, `CompareDoubles` (16076-16134; the C library's `qsort` through
  `larmorx_core::glibc_qsort`), `MRIreverseSliceOrder` (15547-15586), `MRIcloneDifferentType` (16406-16416). Changes:
  FS-472 (clamped narrow stores), rule A; FS-473 (b-table entries past the rows left 0), both modes.
- `src/order.rs` (3.1-37; relay 20): `utils/mri.cpp` `compare_sort_mri`, `MRIorderIndices` (16441-16480),
  `MRIcomputeVoxelPermutation` (16482-16516, fs.core's `randomNumber`). Changes: FS-474 (whole coordinates, clamped
  values), rule A.
- `src/deriv.rs` (3.1-37; relay 20): `utils/mri.cpp` `MRInonMaxSuppress` (15641-15724).
- `src/resize.rs` (3.1-37; relay 20): `utils/mri.cpp` `MRIextractRegionAndPad` (15726-15769).
- `src/combine.rs` (3.1-37; relay 20): `utils/mri.cpp` `MRIrms` (16643-16675; the official build's operand order in
  the last frame), `MRIcomputeVolumeFractions` (16690-16774), `MRIcombineDistanceTransforms` (17386-17412),
  `MRIapplyDiffVect`, `MRIdiff2Vect` (17899-17996), `MRIestimateTIV` (15892-15911); `utils/mri2.cpp` `MRIdimMismatch`
  (1346-1353). Changes: FS-476, FS-477, FS-478, rule A; FS-475 (label 0 left out), both modes; FS-479 (an error).
- `src/voxops.rs` (3.1-37; relay 20): `utils/mri2.cpp` `mri_framepower` (417-466; `sqrtf`, `powf`), `mri_binarize`
  (476-546), `mri_reshape` (653-734), `MRIsqrt`, `MRImax` (1781-1835), `MRImultiplyConst`, `MRIaddConst` (1866-1912),
  `MRIframeBinarize` (1922-1958), `MRIvote` (2063-2149), `MRIsquare`, `MRIsquareRoot` (2401-2466), `MRIcrop`
  (2643-2708), `MRIreverseSlices` (2748-2799), `MRIcutEndSlices` (2801-2838), `MRIsegIdListNot0`, `MRIsegIdList`
  (2873-2928), `MRIhalfCosBias` (3077-3100); operand orders from the official build's object `mri2.cpp.o` (the unit
  oracle's `libutils.a`). Changes: FS-480, FS-481, rule A.
- `src/vol2vol.rs` (3.1-37; relay 21): `utils/mri2.cpp` `MRIvol2Vol` (877-1051), `MRIvol2VolTLKernel` (1233-1302),
  `MRImaskAndUpsample` (1304-1344), `MRIvol2VolDelta` (2580-2641), `MRIvol2VolVSM` (3102-3266); `utils/transform.cpp`
  `TransformRegDat2LTA` (4417-4452, 3.1-40 taken early); operand orders from the official `mri2.cpp.o`. Changes:
  FS-482 (0 for a shift never written, both modes); cubic B-splines and `LTAchangeType` port errors until ported
  (both wired since: `LTAchangeType` of the voxel-shift transform's copy by track A's relay 53, `mri_vol2vol_vsm_env`).
- `src/pca.rs` (3.1-37; relay 21): `utils/mri2.cpp` `MRIfdr2vwth` (1402-1574), `MRIcovarianceMatrix` (1576-1641),
  `MRIpca` (1643-1744), `PrintPCAStats`, `WritePCAStats` (1746-1779); `utils/sig.cpp` `fdr2vwth`, `doublecompar`
  (53-110). Changes: FS-483 (rule A), FS-484 (an error); `log10` glibc's with `reproduce`, CORE-MATH's correctly
  rounded `larmorx_core::math::log10` by default (relay 22; GLIBC-07 noted where it changes the returned threshold
  or the debug line's text).
- `src/region.rs` (3.1-38; relay 21): `utils/region.cpp` `REGIONalloc` (49-57), `REGIONclear`, `REGIONcopy` (116-133),
  `REGIONgetBoundingBoxM` (299-334), `REGIONgetBoundingBox` (344-379), `REGIONgetBoundingBoxEqOdd` (387-492),
  `REGIONprint` (495-499); `FZERO`'s 1e-5 of this file.
- `src/mrivoxel.rs` (3.1-38; relay 21): `utils/mrivoxel.cpp` `MRIvoxelDx`, `MRIvoxelDy`, `MRIvoxelDz` (55-148),
  `MRIvoxelMean` (174-205), `MRIvoxelDirection` (316-384), `MRIvoxelGradientDir2ndDerivative` (393-433); operand
  orders from `mrivoxel.cpp.o`. Changes: FS-485 (the window not cut by default); a sample the trilinear path
  does not write leaves the previous one (the first is the nearest-voxel path's, always written).
- `src/talairachex.rs` (3.1-38; relay 22): `utils/talairachex.cpp` `ModifyTalairachCRAS` (33-95),
  `MtalairachFromVoxel` (111-127), `MtalVoxelFromVoxel` (129-148), `MvoxelFromTalairach` (150-164),
  `MvoxelFromTalVoxel` (166-184), `TransformWithMatrix` (207-253), `MRIvoxelToTalairachEx` (255-263),
  `MRIvoxelToTalairachVoxelEx` (267-275), `MRItalairachToVoxelEx` (279-287), `MRItalairachVoxelToVoxelEx` (302-310),
  `MRItoTalairachExInterp` (315-328), `MRItoTalairachEx` (330-343; 3.1-39's), `MRIfromTalairachEx` (347-361; 3.1-39's);
  operand orders from `talairachex.cpp.o`. Changes: FS-487, FS-488 (errors where FreeSurfer crashes; no matrix for a
  transform array without transforms, both modes). Relay 59 of track D: the resamplings' matrix print ends with
  `MatrixPrint`'s `fflush(stdout)` on the caller's standard output (it went to a sink: a crash after it lost what
  FreeSurfer keeps).
- `src/mriset.rs` (3.1-38; relay 22, taken first for fs.filter): `utils/mriset.cpp` `MRIdilateUchar` (1642-1721),
  `MRIdilate` (1723-1822). Changes: none.
- `src/mriset.rs` (3.1-38; relay 23): the rest of `utils/mriset.cpp`'s reached functions: `MRIunion` (108-140),
  `MRIintersect` (142-169), `MRIcomplement` (171-201), `MRIand` (203-232), `MRIxor` (306-330), `MRIsetEdges`
  (366-406), `MRIerodeNN` (418-470), `MRIerode` (472-565), `MRIerode2D` (951-1000), `MRIerodeSegmentation`
  (1002-1066), `MRIdilateSegmentation` (1068-1175), `MRIdilateThreshLabel` (1190-1281), `MRIdilateInvThreshLabel`
  (1377-1469), `MRIdilateLabelUchar` (1475-1545), `MRIdilateLabel` (1553-1634), `MRIopenN` (1824-1838), `MRIopen`
  (1844-1854), `MRIclose` (1860-1870), `MRIdilate6` (1929-1991), `MRIreplaceList` (2212-2261),
  `MRIreplaceValuesOnly` (2301-2336), `MRImaskDifferentGeometry` (2409-2460), `MRImask` (2467-2529), `MRInMask`
  (2556-2574), `MRIthresholdMask` (2582-2626), `MRIgrowLabel` (2691-2790), `MRIturnOnFG` (2795-2823), `findLabel`
  (2829-2869), `MRIturnOffBG` (2874-2900), `MRIcopyLabel` (3077-3113), `MRItotalVoxelsOn` (3189-3207),
  `MRIvoxelsInLabel` (3218-3235), `MRInot` (3237-3256), `MRIcopyLabeledVoxels` (3258-3281), `MRIsetLabelValues`
  (3283-3298), `MRIlabelInVolume` (3332-3340), `MRIcomputeCentroid` (3541-3568), `MRIbinMaskToCol` (3691-3716),
  `MRIpercentThresh` (3883-3907), `MRIcountValInNbhd` (3966-3982); `FZERO`'s constant from `mriset.cpp.o`. Changes:
  FS-493 (an error where FreeSurfer never returns, both modes), FS-494 (rule A), FS-495 (rule A), FS-496 (memory:
  the largest value by default, 0 with `reproduce`), FS-12 for `(int)` of values.
- `src/mrihisto.rs` (3.1-38; relay 24): `utils/mrihisto.cpp` `MRIhistogramRegion` (101-187), `mriHistogramRegion`
  (321-447, as `region_histogram`), `MRIgetEqualizeHisto` (568-601), `MRIhistoEqualize` (643-696), `MRIhistogram`
  (725-753), `MRIhistogramLabelRegion` (754-830), `MRIhistogramLabel` (831-939), `MRIhistoSegment` (940-1091),
  `MRIhistogramVoxel` (1194-1230), `MRIhistogramRegionWithThreshold` (1231-1335); operand orders and `FZERO`'s constant
  from `mrihisto.cpp.o`. Changes: FS-498 (bins kept inside by default), FS-499 (memory: 0 read, writes dropped),
  FS-500 (rule A), FS-501 and FS-502 (errors), FS-503 (one thread's order).
- `src/conform.rs` (3.1-38; relay 23): `utils/mri_conform.cpp` `MRIgetConformMatrix` (39-73), `MRIconform` (75-138),
  `MRIconformedTemplate` (140-256). Changes: FS-491 (memory: an error by default, zeros with `reproduce`), FS-492
  (rule A).
- `src/arith.rs`, relay 23: `Vols` (the source/destination resolution), `getv`, `setv`, `clone_into` and `fequal`
  shared with `mriset.rs`; `Vols::copy_a` (`dst = MRIcopy(src, dst)`) and `Vols::with_pair` added.
- `src/segs.rs` (3.1-38; relay 22, taken first for fs.filter): `utils/mri2.cpp` `MRIsegStats` (3826-3877),
  `MRImatchSegs` (5687-5708), `HISTOseg` (5717-5740); operand orders from `mri2.cpp.o`. Changes: FS-489 (rule A),
  FS-490 (no count, both modes).
- `src/ltaops.rs` (3.1-40; relay 25): `utils/transform.cpp` `LTAprint` (3238-3279), `LTAconcat2` (3378-3385),
  `LTAconcat` (3396-3461), `LTAreduce` (3469-3521), `LTAinvert` (3530-3560), `LTAfillInverse` (3568-3580), the static
  `LTAgetV2V` (3646-3668) and `LTAgetR2R` (3672-3694), `LTAchangeType` (3695-4064), `LTAmriIsSource` (4908-4915),
  `LTAmriIsTarget` (4921-4929). Changes: FS-504 (errors), FS-505, FS-506, FS-507 (rule A), FS-508 (error).
- `src/vgeom.rs`, relay 25: `utils/transform.cpp` `VGgetVoxelToRasXform` (4340-4398), `VGgetRasToVoxelXform`
  (4402-4410); `vol_geom_text` (the bytes of `writeVolGeom`, for `LTAprint`).
- `src/aseg2vol.rs` (3.1-37; relay 25): `utils/resample.cpp` `ASEGVOLINDEX` (87-93), `MRIaseg2vol` (2509-2697),
  `MRIaseg2volMU` (2699-2742), `MostHitsInVolVox` (2777-2835), `CompareAVIndices` (2845-2864), `MRIapplySpmWarp`
  (2879-2994). Changes: FS-509 (error), FS-510 (rule A), FS-511 (0 in both modes).
- `src/segs.rs`, relay 25: `utils/mri2.cpp` `MRIsegBoundary` (3700-3739), `MRIsegStatsRobust` (3886-3958),
  `MRIsegFrameAvg` (3965-3998), `MRIsegBorder` (8072-8125); `utils/utils.cpp` `compare_floats` (1197-1205).
- `src/vol2vol.rs`, relay 25: `utils/mri2.cpp` `MRIvol2VolTkRegVSM` (3525-3553).
- `src/mri2ops.rs` (3.1-37; relay 25): `utils/mri2.cpp` `MRIindexNo` (3771-3789), `MRIzconcat` (6466-6531),
  `MRIapplyEdits` (7168-7193), `MRIfixEntoWM` (7222-7253), `LabelAmygalaCortalJunction` (7264-7329), `MRIshiftDim`
  (7338-7401), `MRIcropToFoV` (7480-7547), `MRIcropAroundCRS` (7641-7752), `MRIcropAroundRAS` (7763-7836). Changes:
  FS-512, FS-513 (rule A), FS-514 (one thread's order), FS-515 (error), FS-516 (rule A), FS-517 (error).
- `src/vol2vol.rs`, relay 29: `utils/mri2.cpp` `MRIvol2VolFill` (3568-3692). Changes: FS-504 (an error where
  `MRImaskAndUpsample` gives no volume).
- `src/mri2ops.rs`, relay 29: `utils/mri2.cpp` `MRIfindBrightNonWM` (6361-6454); `include/mri.h` `BRIGHT_LABEL`,
  `BRIGHT_BORDER_LABEL` (1690-1691). Changes: FS-802 (rule A); FS-1233 (rule A, track D's relay 57: a T1 or
  white-matter volume not of bytes labelled from byte copies of their values, the labels written in the T1's type;
  `tests/fs1233_bright_non_wm.rs`).
- `src/topo.rs` (3.1-37; relay 29): `utils/mri2.cpp` `MRIvolTopoErodeOne` (5885-5908), `MRIvolTopoDilateOne`
  (5917-5940), `QuadEulerCharChange` (5965-6068).
- `src/morph.rs` (3.1-37; relay 29): `utils/mri2.cpp` `FixSubCortMassHA::FixSCM` (6534-6587), `BinarizeMRI::dump`
  (6620-6642), `BinarizeMRI::qualifies` (6652-6691), `BinarizeMRI::binarize` (6692-6789), `DEMorphBinVol::morph`
  (6794-6844, 6846-6867, 6868-6888), `DEMorphBinVol::check` (6890-6922), `DEMorphBinVol::dump` (6923-6935),
  `DEMorphBinVol::copyFrame` (6937-6964); `include/mri2.h` the classes' fields and defaults (225-237, 249-271,
  281-300). Changes: FS-803, FS-805, FS-808 (rule A), FS-804 (frame 0), FS-806, FS-807 (rule B: errors).
- `src/ltawrite.rs` (3.1-39; relay 34): `utils/transform.cpp` `LTAwrite` (687-690), `LTAread` (700-704: its `return
  LTAreadEx`), `ltaFSLwrite` (1626-1659), `ltaMNIwrite` (1663-1720), `LTAwriteEx` (3279-3321), `LTAdumpVolGeom`
  (4221-4235). Changes: FS-504 (errors).
- `src/ltaapply.rs` (3.1-39, 3.1-40; relay 34): `utils/transform.cpp` `MAX_TRANSFORMS` (54), `LTAtransform` (907-910),
  `LTAtransformInterp` (912-1155), `LTAtransformAtPoint` (1388-1430), `LTAvoxelTransformToCoronalRasTransform`
  (1946-1976), `FixMNITal` (1983-2016), `DevolveXFM` (2027-2030), `DevolveXFMWithSubjectsDir` (2032-2124),
  `LTAmodifySrcDstGeom` (3582-3641); `include/mri.h` `VOL_GEOM`'s member initialisers (185-202). Changes: FS-504,
  FS-886, FS-887 (errors). Relay 51 of track D (`mri_make_uchar`, a call per voxel): `LTAtransformAtPoint` sets
  `errno` to `ERANGE` where the C library's `exp` does (a finite exponent giving 0 or an infinity; glibc 2.35
  observed with `validation/investigations/freesurfer-make-uchar-errno/`), which the official program's errors
  print; its weights on the stack and the first matrix copied without a clone (no allocation per call).
- `src/rotmat.rs` (3.1-40; relay 34): `utils/transform.cpp` `MRIangles2RotMat` (4591-4652), `LTAmat2RotMat`
  (4956-4977), `RMSregDiffMJ` (4989-5024), `TranformAffineParams2Matrix` (5228-5289), `TranformExtractAffineParams`
  (5298-5361; the official object code's `atan2f` for its two `float`-argument angles). Changes: FS-504 (error).
- `src/mritransform.rs` (added by track D's relay 54 for `mri_cc -a 0`): `utils/mriTransform.cpp`
  `Trns_ExtractRotationMatrix` (638-674) and `Trns_ExtractScaleMatrix` (676-728), FreeSurfer 8.2.0; the rest of the
  file is reached by no program.
- `src/voxlist.rs` (3.1-40; relay 34; `VLSTcreateInRegion` (29-96) added by track D's relay 53 for `mri_cc`,
  3.2-27, its count frame 0's alone and its `MRIneighbors` given the frame as the value, as FreeSurfer):
  `utils/voxlist.cpp` `VLSTcreate` (98-169), `compare_sort` (176-215), `VLSTsort`
  (217-252), `VLSTfree` (254-276), `VLSTcomputeStats` (419-446), `VLSTalloc` (588-608), `VLSTcopy` (610-647),
  `VLSTcopyInto` (649-686), `VLSTaddUnique` (688-693), `VLSTaddWithValue` (695-707), `VLSTadd` (709-721), `VLSTinList`
  (723-730); `include/voxlist.h` `VOXEL_LIST` (32-56). Changes: FS-888, FS-891 (rule A), FS-889, FS-890 (errors);
  FS-892, FS-893 kept (rule C).
- `src/ltaapply.rs`, relay 35: `utils/transform.cpp` `LTAinverseTransformInterp` (1157-1381; its octree loop shared
  with `LTAtransformInterp`'s as `octree`). Changes: FS-504 (errors).
- `src/ltaconv.rs` (3.1-40; relay 35): `utils/transform.cpp` `LTAvoxelToRasXform` (1898-1928), `LTArasToVoxelXform`
  (1930-1944), `LTAsetVolGeom` (4280-4289), `LTAcompose` (4844-4857); `utils/mri.cpp` `MRIcopyVolGeomFromMRI`
  (16279-16301, through fs.mri). Changes: FS-954, FS-956, FS-957 (rule A), FS-955 kept (rule C), FS-504 (errors).
  Relay 52 of track C (3.2-17, `mri_coreg`): `LTAcreate` (`utils/transform.cpp` 4936-4949).
- `src/bspline.rs` (3.2-01, fs.bspline; relay 39 of track C): FS-962 (rule A: the upsampling's copy of the source
  over expanded lines skipped), FS-963 (rule D, pending: both modes FreeSurfer's voxel sizes), FS-964 (memory:
  an error in both modes); the lines of each pass computed in order (FreeSurfer's OpenMP lines are independent);
  `log` and `pow` through `larmorx_core::math::Libm` (correctly rounded by default, glibc 2.35's with
  `reproduce`: they differ only on degree 6 for lines of 5 samples). `MRIlinearTransformInterp` (`xform.rs`),
  `MRIvol2Vol` and `MRIvol2VolVSM` (`vol2vol.rs`), `MRIresampleFill` (`resample.rs`) and fs.gca's
  `GCAMmorphToAtlas` (track A's `larmorx-freesurfer-gca/src/morph.rs`) now sample cubic B-splines through it.
- `src/mrihisto.rs`, relay 39: FS-965 (memory: an automatic bin count above 2^26 an error in both modes).
- Relay 45 of track C (track E's R16.5; `docs/findings/freesurfer-volume.md` §32): `src/mri2ops.rs`
  `MRIcropAroundRAS` FS-268 (rule A: each voxel axis takes the field of view its letter names; `reproduce`
  FreeSurfer's assignment) and FS-515's `reproduce` (FreeSurfer's assignment, the unset field 0); `src/region.rs`
  FS-269 (measured: rule A where the box ends before the mask's last voxel, a pad after it of 0 or less, rule C
  otherwise; `REGIONgetBoundingBox` and `REGIONgetBoundingBoxM` share `padded_box`); `src/aseg2vol.rs`
  `MRIaseg2volMU` FS-270 (rule B: the program ends after `LTAconcat`'s refusal in both modes).
- Relay 53 of track C (`AntsN4BiasFieldCorrectionFs`): `src/combine.rs` `mri_rescale_by_seg`, `utils/mri2.cpp`'s
  `MRIrescaleBySeg` (250-330) with its mask; FS-1329 (rule A: the voxels outside the mask stay 0 by default;
  `reproduce` gives them the rescaled value as FreeSurfer does).
- Relay 55 of track C (speed, bit for bit; `docs/findings/freesurfer-robust-register.md` §12): `src/sample.rs`
  `FrameSampler` (`MRIsampleVolumeFrameType`'s trilinear sample of a byte or `float` volume read straight from its
  buffer, SSE's NaN rules kept; `None` where the general function decides) and `ByteSampler::try_sample`;
  `src/xform.rs` `MRIlinearTransformInterp`'s trilinear loop through it (the product's `float` sums by fs.core's
  `mul_rows4`, a `float` destination's stores straight, the general calls wherever they could print, note or
  clip); `src/arith.rs` `MRIadd`, `MRIsubtract`, `MRIscalarMul` of `float` volumes and `MRIcopyFrame` of `float`
  and byte frames straight from their buffers (`plain_voxels`); `src/bspline.rs` the reduce filter's interior
  eight samples at a time (plain arithmetic on a line of finite samples, which makes no NaN or infinity), the
  B-spline transforms' product by `mul_rows4`, the coefficients' layout once per transform, no division for an
  index inside its axis. Tests: `the_frame_sampler_gives_the_general_samplers_bits`,
  `the_reduce_filter_gives_the_one_sample_loops_bits`; the official cases (`tests/fs_volume_official.rs`) reach
  every new path.
- Relay 56 of track C (speed, bit for bit; `docs/findings/freesurfer-volume.md` §34): `src/sample.rs` the
  samplers' inside path (`MRIindexNotInVolume`'s 0 and no clamping for a point inside the extent; the
  truncations of a coordinate below 1e9 without `cvtt`'s checks), a `float` corner read with one range
  check, `FrameSampler`'s plain sums on a volume of numbers below 1e30, the generic trilinear's corners
  straight from the buffer (`plain_rows`); `src/resize.rs` `MRIchangeType`'s limits, histogram and byte
  copy of a `float` volume in the buffer's order where the order cannot show (`float_limits`,
  `float_histogram`, `scaled_bytes`; else FreeSurfer's loops); `src/rows.rs` `row_run`, used by
  `src/mrihisto.rs` `mriHistogramRegion` (with its `nint` and count inline), `src/arith.rs`
  `MRIvalRangeRegion` and `src/mri2ops.rs` `MRIfindBrightNonWM` (its T1 of bytes or floats straight too).
  Tests: `the_byte_sampler_gives_the_general_samplers_bits`, `the_frame_sampler_gives_the_general_samplers_bits`
  (volumes of numbers only added), `change_type_tests::the_buffer_order_gives_the_loops_volume`.
- Relay 60 of track C (speed and threads, bit for bit; `docs/findings/freesurfer-volume.md` §35): `src/sample.rs`
  `VolumeSampler` (`MRIsampleVolumeFrame` straight from the buffer for bytes, shorts, unsigned shorts, ints and
  floats: `ByteSampler`'s twin, plain sums with a NaN total taken again with SSE's rules); `src/mriset.rs`
  `MRImask`'s loop on plain buffers (`mask_plain`, else `mask_voxels`), `MRIerode`'s byte erosion on the run's
  threads (slabs), `MRIdilate` of a source that is not bytes on its buffer with each frame's box on the threads
  (`dilate_plain`, else `dilate_voxels`; written in FreeSurfer's order); `src/ltaapply.rs` `LTAtransformAtPoint`'s
  clear, copy and weighted sum of real 4 x 4 matrices in their data (`clear_real4`, `copy_real4`, `sum_real4`, else
  `sum_matrices`) and `exp`'s witness only until GLIBC-07 is noted; `src/arith.rs` `MRIvalRange` and
  `src/mrihisto.rs` `MRIhistogram` on plain buffers (`rows::plain_elems`, `rows::elem_f32`; else the loops).
  Tests: `the_volume_sampler_gives_the_general_samplers_bits`, `volume_samplers_for_the_types_read_straight`,
  `the_plain_mask_gives_the_voxel_functions_bytes`, `byte_erosion_is_the_clamped_box_minimum_at_every_thread_count`,
  `the_plain_dilation_gives_the_voxel_functions_bytes`, `the_in_place_sums_give_the_matrix_functions_bits`,
  `the_real4_clear_and_copy_are_the_matrix_functions`, `the_buffer_histogram_gives_the_loops_counts`,
  `the_buffer_range_gives_the_loops_range`; `examples/sampler_bench.rs` against `validation/probes/fs-sampler/`.
- Relay 61 of track C (speed and threads, bit for bit; `docs/findings/freesurfer-volume.md` §36): `src/mrihisto.rs`
  `MRIhistoSegment`'s voxels on the run's threads (`segment_threads`: a copy of the program's state per thread,
  slices in increasing order, notices per slice added in order; the voxel loop `segment_voxel` alone where a thread
  cannot know the kept histogram's state or anything but notices changed) and the region histogram of a byte
  window from its counts (`byte_counts`, `tally_byte_counts`); `src/resample.rs` `MRIresample`'s trilinear corners
  from the buffer where all eight lie inside (`inner_corners`), the rows' first two terms once per column
  (`row_heads`, `row_tails`: `mul_rows4`'s operations in its order), `ifloor` without `floor`'s call, a byte
  destination written at its place; `src/labels.rs` `MRIcomputeLabelNbhd`'s windows from dense tables
  (`WindowTables`), `MRIvoxelsInLabelWithPartialVolumeEffects` and `src/segs.rs` `MRIsegStats` visiting only the
  voxels their loops count (`in_loop_order`: found in memory order, sorted into the loops' order), `int_of` without
  `trunc`'s call. Relay 66 of track C: `src/labels.rs` `MRIlabelsInNbhd` of a window inside a byte, `int` or `float`
  volume and `MRIlabelBoundingBox` of such a volume read straight from the buffer (`IntFrame`: values within 2^24,
  the general path beyond and for NaNs), `mri_labels_in_nbhd_each` (several labels in one pass, as separate calls give
  them). Tests: `the_threaded_histo_segment_gives_one_threads_labels`,
  `the_byte_window_histogram_gives_the_loops_counts`, `the_truncating_floor_gives_floors_integers`,
  `the_hoisted_rows_give_the_products_bits`, `the_window_tables_give_the_maps`,
  `the_prescan_gives_the_loops_volume` (with `MRIsegStats`).
- Relay 62 of track C (speed and threads, the same bits): `src/vol2vol.rs` `MRIvol2Vol` on `g.threads` threads
  (FreeSurfer's OpenMP loop over the target's columns at `assume_reproducible`, one value vector per thread):
  the target's slices handed out in turn, a state copy per thread, each voxel's values stored as `MRIsetVoxVal`
  stores them (`rows::store_as`, with fs.mri's new `short_voxel_value`/`ushort_voxel_value`), the serial loop for
  the whole call at the first message, notice or error (the only voxels whose vector is not fully written are
  those whose sampler prints an error; FreeSurfer's per-thread carry-over is then the serial loop's); `Vt2s`'s
  rows read once (`rows_of`), `set_plain` in the serial loop. `src/seq.rs` `MRIsampleSeqVolume` from a plain
  buffer (`seq_plain`). `src/sample.rs`: the sinc sampler's weights normalised once per axis (FreeSurfer divides
  at every use: the same quotients) and kept per axis for the next point with the same coordinate and window
  (`SincWeights`, `sinc_sample_volume_cached`), its window read straight from a plain buffer (`sinc_plain`);
  `MRIsampleVolume` and `MRIsampleVolumeFrame` through `VolumeSampler` first (`sample_volume_frame_general` kept for
  the samplers' tests and the sampler benchmark). Plain-arithmetic sums with SSE's NaN rules only for a NaN result
  (those rules choose a NaN's payload; a NaN anywhere makes the sum a NaN): the B-spline window
  (`window_sum_flat`), the sinc window and `seq_plain`. `src/cma.rs` `MRIlrswapSeg` (always parallel in
  FreeSurfer, its swaps a reduction): the lists read and converted once, the labels read from a plain buffer, the
  first frame's slices on threads (one thread in the caller's), the counts summed; FreeSurfer's loop at any
  message or notice. `src/mriset.rs` `MRIunion`, `MRIxor`, `MRIdilate(Inv)ThreshLabel` and `MRIcopyLabel` on
  one-frame byte volumes straight; `src/mri2ops.rs` `MRIfindBrightNonWM`'s neighbour count from the white
  matter's bytes; `src/arith.rs` the voxelwise functions (`MRIbinarize`, `MRIthreshold`, `MRIscalarMul`,
  `MRIabs`/`pos`/`neg`) on plain buffers of every direct type (`plain_voxelwise`), `src/resize.rs`
  `MRIchangeType`'s unscaled copy likewise. Tests: `the_threaded_vol2vol_gives_one_threads_voxels`,
  `the_threaded_lrswap_gives_one_threads_clone`, `byte_fast_paths_give_the_general_loops_bytes`,
  `the_buffer_voxelwise_gives_the_loops_voxels`.
- Relay 8 of track G (2026-12-23, for `mri_fill -atlas`), three new files: `src/morph3d.rs`: `utils/mrimorph.cpp` `m3dalloc` (2055-2080),
  `MRIapplyInverse3DMorph` (2629-2668), `MRIsample3Dmorph` (2729-2775), `MRI3Dwrite` (4155-4186), `MRI3DreadSmall` (4198-4240),
  `include/mrimorph.h` `MORPH_3D`, `M3D_MAGIC` (changes: FS-2070; the nodes held with the width innermost; the slices on `g.threads` threads, FreeSurfer's loop is serial).
  `src/mriprob.rs`: `utils/mriprob.cpp` `MRIapplyBayesLaw` (29-63), `MRIcomputeConditionalProbabilities` (64-98) (its 65,536 values once each).
  `src/growlabel.rs`: `utils/mriset.cpp` `MRIgrowLabel` (2691-2789), `MRIturnOnFG` (2795-2826), `findLabel` (2829-2866), `MRIturnOffBG` (2874-2902)
  (the passes visit only the voxels not met yet: `Front`, larmorx's own; its test walks the box as FreeSurfer does).
