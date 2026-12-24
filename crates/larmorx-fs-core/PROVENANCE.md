# Provenance: larmorx-fs-core

**Clean-room implementation. No FreeSurfer code was used.**

Written from [`specs/freesurfer-core.md`](../../specs/freesurfer-core.md) (FreeSurfer 8.2.0's core
services, `fs.core`, queue item C3.1-01) by clean-room implementers (FreeSurfer's second clean room,
from 2026-11-13) who never opened FreeSurfer's source (`<workspace>/tags/freesurfer-8.2.0`,
`<workspace>/freesurfer/`, GitHub's repository, the installed package's scripts, Python and
libraries), the unit oracle's build tree (`<workspace>/oracles/freesurfer-8.2.0-unit/`, apart from
running its prebuilt probe), glibc's or libstdc++'s source, the code FreeSurfer borrows (GSL,
Burkardt's and EPFL's code, Washington University's 4dfp tools), the replica crates
(`crates-freesurfer/`, `crates-gpl/`, `crates-nc/`, `crates/larmorx-afni-replica`), the documents and
tools written from those sources (`docs/freesurfer/`, `docs/findings/freesurfer-*.md`, the
preparation's and the replicas' investigations and probes, the replay tool's and the unit oracle's
Python), or `docs/parts/`. Its only inputs were:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-core.md`](../../specs/freesurfer-core.md) | the behaviour of every function: the process state, the messages and their bytes, the exit statuses, the diagnostics read from the environment, the byte swaps, the command-line helpers, the random numbers' seeding and draws, the string, file-name, number and list helpers, the selections, the fast arctangent's table, the version options and stamps, times and dates, the environment record, the memory and usage reports, the logic-problem reports, the temporary files, threads, the reproducible sums, the debugging stack, HIPS and the licence check; the defects FS-01 to FS-12 and FS-261 to FS-263 with their corrections and `reproduce` |
| The standards and papers of the spec's §21 (C11, C++11, POSIX.1-2017, RFC 8536, glibc's reference manual, IEEE 754, Intel's manual, Wirth 1976, Devillard 1998, *Numerical Recipes in C* §8.5) | the C library's documented behaviour where the spec names it |
| The open probe folder [`validation/investigations/freesurfer-core-probe/`](../../validation/investigations/freesurfer-core-probe/README.md) (calls only) and black-box runs of the prebuilt probe `fs_core_probe` (FreeSurfer 8.2.0's compiled core functions and the C library), of the C library (glibc 2.35) and of FreeSurfer 8.2.0's official programs | the comparisons of the spec's §20 (`validation/investigations/freesurfer-cleanroom-core/`) |
| Black-box runs of the C library through the probe's `gmtime`, `localtime`, `strftimec` and `atan2f` commands (`tz_cases.py`) | the `TZ` readings the documents leave open (§14's notes in `clib/time.rs`), and `atan2f`'s NaN of two |
| RFC 8536's format and the system's zone files (read as data) | the zone-file reader |
| larmorx's own Apache-2.0 code: `larmorx_core::vnl_random` (VXL's generator, a permissive port), `larmorx_core::glibc_random` (a clean room), `larmorx_core::x87`, `larmorx_core::cscan`, `larmorx_core::cfmt`, `larmorx_core::math`, `larmorx_core::defects` | the generators, the extended arithmetic, the C library's readings and number formats, the correctly rounded `atan2`, the defect register's entries |

## Clean-room implementation from specs/freesurfer-maths.md

`src/maths/` (FreeSurfer 8.2.0's mathematics, `fs.maths`, queue item C3.1-02) and `src/clib/printf.rs`
were written by the same clean-room implementers, under the same restrictions as above, from
[`specs/freesurfer-maths.md`](../../specs/freesurfer-maths.md) as of commit `a59c9d0e` (2026-11-13),
brought to its amendments of commits `3a1ef09e` (2026-11-13: §2.2, §3, §17, §18.1, §18.2) and
`a8c62d4e` (2026-11-16: §2.2 FS-926, §17.4, §17.5, §18.2 FS-924) and `2b9ef87c` (2026-11-17: §8.2's
and §8.5's NaN orders) and `1b83341d` (2026-11-24: §5.2's NaN bin size, which the code followed
already; `HISTOinit`'s `n - 1` then taken in C's `int`) and `6cfcc60d` (2026-11-24: §5.2's `n - 1` in
C's `int`, as the code took it), never
from Numerical Recipes' code. Its inputs:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-maths.md`](../../specs/freesurfer-maths.md) | the behaviour of every function of its §0: the float and double matrices, the 4 x 4 affine helpers, the histograms, the element-wise operations, regions, vectors, rotations, printing, Gaussian matrices, the inverse, determinant and QR factors, primes, the Gaussian draws and the time-of-day seed, the minimizers, Numerical Recipes' 1-based arrays, the eigensystems and the SVD, the matrix files, the random-field specifications; the defects FS-13 to FS-51 with their corrections and `reproduce` (§24) |
| The standards and papers the spec cites (IEEE 754-2008, C11, POSIX's `drand48`, Powell 1964, Brent 1973, Nocedal 1980, Liu and Nocedal 1989, LINPACK's and EISPACK's guides) | the C library's documented behaviour, the methods' definitions |
| The open probe folder [`validation/investigations/freesurfer-maths-probe/`](../../validation/investigations/freesurfer-maths-probe/README.md) (its README, `compare.py`, and `fs_maths_probe.cpp`'s calls and test costs) and black-box runs of the prebuilt probe `fs_maths_probe` (FreeSurfer 8.2.0's compiled mathematics, with the guard allocator beside it) | the comparisons of the spec's §23 (`validation/investigations/freesurfer-cleanroom-maths/`), the operand orders measured where the spec gives none (`docs/findings/fs-maths-clean-room.md`) |
| larmorx's own Apache-2.0 code: `larmorx_core::vnl_minimize`, `vnl_lbfgs`, `vnl_fixed`, `vnl_qr`, `vnl_eigen`, `vnl_svd_f32` (VXL's routines, permissive ports), `larmorx_core::ranlux` (a clean room), `larmorx_core::drand48`, `x87`, `cscan`, `cfmt`, `math`, `defects` | VNL's bracketing, Brent minimizer, L-BFGS and decompositions as the spec names them, the random fields' generator, the C library's generator, the extended arithmetic, the number readings and formats, the elementary functions, the defect register's entries |

## Clean-room implementation from specs/freesurfer-mri.md

`src/mri/` (FreeSurfer 8.2.0's volume structure, `fs.mri`, the MRI-structure part of queue item
C3.1-05) was written by the same clean-room implementers, under the same restrictions as above, from
[`specs/freesurfer-mri.md`](../../specs/freesurfer-mri.md) as of commit `278e0be0` (2026-11-13),
brought to its amendments of commit `023bbf8a` (2026-11-13: §3, §6, §9, §13) and commit `754e6a60`
(2026-11-29: §4's bounds of the memory filled before a voxel is read, FS-760 and FS-1342). Its inputs:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-mri.md`](../../specs/freesurfer-mri.md) | the behaviour of every function of its §0: the geometry, its copy and assignment, the scanner voxel-to-RAS matrices and their cache, the volume's allocation, freeing, sizes and intents, voxel reads, writes and derivatives, the header and colour-table copies, the tkregister and FSL matrices and registrations, world and voxel coordinates, the geometry's printing and comparisons, the interpolation and precision names, the full copy, the volume's MINC transform, shapes, the bounding box and the linear transform arrays; the defects of its §24 with their corrections and `reproduce` |
| [`specs/freesurfer-core.md`](../../specs/freesurfer-core.md), [`specs/freesurfer-maths.md`](../../specs/freesurfer-maths.md) and this crate's clean rooms of them | the messages, `nint` and the conversions; the float matrices, their products, inverse, determinant and printing |
| The open probe folder [`validation/investigations/freesurfer-mri-probe/`](../../validation/investigations/freesurfer-mri-probe/README.md) (its README, `compare.py`, and `fs_mri_probe.cpp`'s calls and print forms) and black-box runs of the prebuilt probe `fs_mri_probe` (FreeSurfer 8.2.0's compiled volume structure, with the fs.maths probe's guard allocator) | the comparisons of the spec's §23 (`validation/investigations/freesurfer-cleanroom-mri/`), the behaviours measured beyond the spec's text (`docs/findings/fs-mri-clean-room.md`), the new defect FS-331 |
| larmorx's own Apache-2.0 code: `larmorx_core::defects`, `larmorx_core::drand48`, `larmorx_core::cfmt` | the defect register's entries, the C library's generator, the number formats |

## Clean-room implementation from specs/freesurfer-volume.md

`src/volume/` (FreeSurfer 8.2.0's volume functions, `fs.volume`, the rest of queue item C3.1-05;
the whole spec, parts 1 to 11c: §1 to §44, §46 to §50, §52, §54 to §57, §59, §60 and §62 to §65, §67)
was written by the same clean-room implementers, under the same
restrictions as above, from [`specs/freesurfer-volume.md`](../../specs/freesurfer-volume.md) as of
commit `7ef384ea` (2026-11-16; its parts 1 to 3 made ready for the clean room), commit `36d98b93`
(2026-11-17; the answers to the clean room's questions and part 4 made ready) and commit `53a939af`
(2026-11-17; part 4's measured corrections, §22's modes table, FS-960, and part 5 made ready) and
commit `9d7f962d` (2026-11-18; the answers to the clean room's questions on parts 4 and 5, and part 6a
made ready) and commit `80229912` (2026-11-18; the answers to the clean room's questions on part 6a, and
parts 6b and 6c made ready) and commit `061c7071` (2026-11-18; the answers to the clean room's questions
on parts 6b and 6c, the cubic B-spline paths of §29 and §31, and part 7a made ready) and commit
`6dac42e7` (2026-11-20; the answers to the clean room's questions on part 7a and fs.bspline, part 7b and
§54's `LTAfillInverse` and change from physical-voxel to RAS-to-RAS made ready) and commit `cc6165ba`
(2026-11-22; the answers to the clean room's questions on part 7b, §54's six changes between the voxel,
RAS-to-RAS and physical-voxel types, and part 8 made ready) and commit `85f8e4fe` (2026-11-22; the
answers to the clean room's questions on part 8, and §54 made ready in full) and commit `895c5c0d`
(2026-11-22; the answers to the clean room's questions on §39 and §54, FS-508's place, FS-266, and §55 to
§57 made ready) and commit `164ac7d6` (2026-11-23; the answers to the clean room's questions on §55 to
§57, FS-268, and part 9, §41 to §45, made ready with FS-269 as decided) and commit `3c05edce`
(2026-11-23; the answers to the clean room's questions on part 9, and part 10a, §46 to §48, made ready)
and commit `f06c9ac8` (2026-11-23; the answers to the clean room's questions on part 10a, and part 10b,
§49 to §51, made ready) and commit `f229ac68` (2026-11-24; the answers to the clean room's questions on
part 10b, and part 10c, §52 and §53, made ready) and commit `f6aef8a9` (2026-11-24; the answers to the
clean room's questions on part 10c, and part 11a, §59 to §61 with §64's and §65's functions of `mri_cc`,
made ready) and commit `0ab63b5c` (2026-11-24; FS-1233 in §59) and commit `3dfa16fa` (2026-11-24; part
11b, §62 to §66, made ready) and commit `4435d0f7` (2026-11-25; the answers to the clean room's questions on
part 11a) and commit `fc0251c6` (2026-11-25; part 11c, §67 and §68, made ready: every section) and
commits `98a595fb` and `58536a4f` (2026-11-29; the answers to the clean room's questions on parts 11b
and 11c, and §54's `LTAcreate` made ready), and
the definition
fs.bspline's spec cites (below). Its
inputs:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-volume.md`](../../specs/freesurfer-volume.md) §1 to §69 | the behaviour of every function of parts 1 to 3: the volume-geometry text block's writer and reader, the geometry's copies, matrices, comparison and printer, the clones, clearing, size checks and frame copies, value ranges, scaling, thresholds, binarising and signs, the functions of two volumes, the extraction of a region and its centre, the tkregister matrices and points, the orientation string, slice direction and Talairach point, the index check, the nearest sample, centre of mass, principal components and running average, the header comparison, determinant, dump and derivative sign; part 4 (§18 to §22): the samplers (nearest, trilinear, cubic, windowed sinc and their frame variants, the cubic weights, the sinc kernel), the moves (translations, rotations by a matrix and about an axis), the head's box, the reader of linear transforms (`.lta`, MINC `.xfm`, FSL, `register.dat`, `identity.nofile`); part 5 (§23, §24): the CMA label tests, `IsSubCorticalGray`, `MRIasegContraLatLabel`, the brain volume corrections, the left-right swaps, the ribbon fix, the one-hot encoding, the brain volume statistics' cache; part 6a (§25, §26): the resolution, the value fill, the flood fill, the planes' extraction and fill, the up- and downsamplers, the frame mean above a threshold, the limits, the changes of type (`MRIchangeType`, `MRISeqchangeType`); part 6b (§27 to §30): the trilinear corners and kernel, splatting into a volume, the frame-range samplers, the directional derivatives and gradients, the eight neighbour counts, `MRIsetValues`, the RAS-to-voxel transform, the six linear transforms of a volume, the resampling matrix; part 6c (§31, §32): replacing a value, resampling onto a template's grid (the samplers, the vote, the geometry), with the cubic B-spline paths of §29 step 5 and §31 step 4 through fs.bspline; part 7a (§33): the statistics and their print, the type names, the box crop, the centre of a sampled volume, the orientation strings and their direction cosines, the 4 x 4 filler, the voxel-to-RAS and voxel-to-voxel matrices, `MRIsetVoxelToRasXform`; part 7b (§34, §35): the image header and its allocation, a slice as a scaled byte image in a view (`MRItoImageView`), a slice copied into an image (`MRItoImage`), an image as a volume (`ImageToMRI`), the parcellation's smoothing, the border planes, the window maxima and counts, the nearest non-zero voxel, the means, spreads and maxima in a label, the positive shift, the label borders, the label counts in a window and a plane, the label's box, the box fill, the mask and the clipping of bright white matter; part 8 (§37 to §39): the partial-volume count of a label, random and constant volumes, the sequence and frame normalisations, the frames' sort, the slice-order reversal with its b-tables, the clone of another type, the voxels' order and permutation, the non-maximum suppression, the padded region, the root mean square, the volume fractions, the distance transforms' combination, the difference lists and their application, the TIV estimate, the dimension comparison, the frame powers, the binarisation by a tail, the reshape, squares and roots, the maximum, constants added and multiplied, the frame binarisation, the vote, the crop, the slice reversal, the end cut, the label lists and the half-cosine weighting; part 9 (§41 to §44): `MRIvol2Vol`, `MRIvol2VolTLKernel`, `MRIvol2VolVSM` (the voxel-shift map), `MRIvol2VolDelta`, `TransformRegDat2LTA`, `MRImaskAndUpsample`, the frame covariance and `MRIpca`, `PrintPCAStats`, `WritePCAStats`, `fdr2vwth`, `MRIfdr2vwth`, the regions (`REGIONalloc`, `REGIONclear`, `REGIONcopy`, `REGIONprint`) and their bounding boxes (`REGIONgetBoundingBox`, `REGIONgetBoundingBoxM`, `REGIONgetBoundingBoxEqOdd`), `MRIvoxelDx`, `MRIvoxelDy`, `MRIvoxelDz`, `MRIvoxelMean`, `MRIvoxelDirection` and `MRIvoxelGradientDir2ndDerivative`; §54: `LTAfillInverse`, `LTAchangeType` (its checks of the geometries, its six changes between the voxel, RAS-to-RAS and physical-voxel types, its changes to and from REGISTER_DAT, FSL and coronal RAS, its diagnostic print, its unsupported targets and the arrays of another type), `LTAinvert`, `LTAconcat`, `LTAconcat2`, `LTAreduce`, `LTAmriIsSource`, `LTAmriIsTarget`, `LTAprint` and `LTAcreate`; §55 to §57: `MRIaseg2vol` (its maps, the stable sort of the pairs, the hits, the tissue-type vote, the reverse map, the diagnostic lines), `MRIaseg2volMU` (with its upsampling), `MRIapplySpmWarp`, the codes of the interpolation and float-to-integer names, `MRIsegBoundary`, `MRIsegBorder`, `MRIsegStatsRobust`, `MRIsegFrameAvg`, `MRIindexNo`, `MRIzconcat`, `MRIapplyEdits`, `MRIshiftDim`, `MRIfixEntoWM`, `LabelAmygalaCortalJunction`, `MRIcropToFoV`, `MRIcropAroundCRS` and `MRIcropAroundRAS`, and §56's `MRIvol2VolTkRegVSM`; part 10a (§46 to §48): `ModifyTalairachCRAS`, the Talairach volume, `MtalairachFromVoxel`, `MtalVoxelFromVoxel`, `MvoxelFromTalairach`, `MvoxelFromTalVoxel`, `TransformWithMatrix`, `MRIvoxelToTalairachEx`, `MRIvoxelToTalairachVoxelEx`, `MRItalairachToVoxelEx`, `MRItalairachVoxelToVoxelEx`, `MRItoTalairachExInterp`, `MRItoTalairachEx`, `MRIfromTalairachEx`, `MRIdilateUchar`, `MRIdilate`, `MRImatchSegs`, `MRIsegStats` and `HISTOseg`; part 10b (§49, §50): `MRIgetConformMatrix`, `MRIconform`, `MRIconformedTemplate`, `MRIunion`, `MRIintersect`, `MRIcomplement`, `MRIand`, `MRIxor`, `MRIsetEdges`, `MRIerodeNN`, `MRIerode`, `MRIerode2D`, `MRIerodeSegmentation`, `MRIdilateSegmentation`, `MRIdilateThreshLabel`, `MRIdilateInvThreshLabel`, `MRIdilateLabelUchar`, `MRIdilateLabel`, `MRIopenN`, `MRIopen`, `MRIclose`, `MRIdilate6`, `MRIreplaceList`, `MRIreplaceValuesOnly`, `MRImaskDifferentGeometry`, `MRImask`, `MRInMask`, `MRIthresholdMask`, `MRIgrowLabel`, `MRIturnOnFG`, `MRIturnOffBG`, `MRIcopyLabel`, `MRItotalVoxelsOn`, `MRIvoxelsInLabel`, `MRInot`, `MRIcopyLabeledVoxels`, `MRIsetLabelValues`, `MRIlabelInVolume`, `MRIcomputeCentroid`, `MRIbinMaskToCol`, `MRIpercentThresh` and `MRIcountValInNbhd`; part 10c (§52): the region histogram, `MRIhistogramRegion`, `MRIhistogram`, `MRIgetEqualizeHisto`, `MRIhistoEqualize`, `MRIhistogramLabelRegion`, `MRIhistogramLabel`, `MRIhistogramVoxel`, `MRIhistogramRegionWithThreshold` and `MRIhistoSegment`; part 11a (§59, §60): `MRIvol2VolFill`, `MRIfindBrightNonWM`, `QuadEulerCharChange`, `MRIvolTopoErodeOne`, `MRIvolTopoDilateOne`, `FixSubCortMassHA::FixSCM`, `BinarizeMRI` (`dump`, `qualifies`, `binarize`) and `DEMorphBinVol` (`check`, `dump`, `copyFrame` and the three `morph`s), with §64's `Trns_ExtractScaleMatrix` and `Trns_ExtractRotationMatrix` and §65's voxel list, `VLSTalloc` and `VLSTcreateInRegion`; part 11b (§62 to §65): `LTAwriteEx` and `LTAwrite` (MINC's `.xfm`, `register.dat`, FSL and `.lta`), `LTAdumpVolGeom`, `LTAtransformAtPoint`, `LTAtransformInterp`, `LTAtransform`, `LTAvoxelTransformToCoronalRasTransform`, `FixMNITal`, `LTAmodifySrcDstGeom`, `DevolveXFMWithSubjectsDir` and `DevolveXFM`, `MRIangles2RotMat`, `TranformAffineParams2Matrix`, `TranformExtractAffineParams`, `LTAmat2RotMat`, `RMSregDiffMJ`, `VLSTcreate`, `VLSTsort`, `VLSTfree`, `VLSTcomputeStats`, `VLSTcopy`, `VLSTcopyInto`, `VLSTadd`, `VLSTaddUnique`, `VLSTaddWithValue` and `VLSTinList`; part 11c (§67): `LTAinverseTransformInterp`, `LTAvoxelToRasXform`, `LTArasToVoxelXform` and `LTAcompose`; the defects FS-265 to FS-270, FS-285 to FS-330, FS-461 to FS-485, FS-487 to FS-503, FS-504 to FS-517, FS-802 to FS-808, FS-886 to FS-893, FS-954 to FS-957, FS-960, FS-965 and FS-1233 with their corrections and `reproduce` |
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §46 (commit `be11ca54`) and §69 (as of `895c5c0d`) | `regio_read_register` of a `register.dat` (its fields, messages and rounding methods; FS-258), which §21's reader calls; `CTABalloc`, `CTABunique`, `CTABrandom` and `CTABcountRepeats`' random colours (the junction's colour table, §56) |
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §2, §3, §43, §75 and §100 (as of `34a2d977`) | `regio_print_register`'s text and `regio_write_register`'s file (§62's `register.dat` writer); the MGH header read alone, the one-number readers at the end of a file and the cut numbers' bytes (FS-167; §63's original volume) |
| [`specs/freesurfer-mri.md`](../../specs/freesurfer-mri.md), [`specs/freesurfer-maths.md`](../../specs/freesurfer-maths.md), [`specs/freesurfer-core.md`](../../specs/freesurfer-core.md) and this crate's clean rooms of them | the volume structure, voxel access and header copy, the float matrices, the eigensystem, the scanf model of the C library, the messages |
| The open probe folder [`validation/investigations/freesurfer-volume-probe/`](../../validation/investigations/freesurfer-volume-probe/README.md) (its README, `compare.py`, `models.py`'s statement of §20's walks, and `fs_volume_probe.cpp`'s calls and print forms) and black-box runs of the prebuilt probe `fs_volume_probe` (with the fs.maths probe's guard allocator) | the comparisons of the spec's §69 (`validation/investigations/freesurfer-cleanroom-volume/`), the behaviours measured beyond the spec's text (`docs/findings/fs-volume-clean-room.md`), the new defect FS-332 |
| larmorx's own Apache-2.0 code: `larmorx_core::defects`, `larmorx_core::cscan`, `larmorx_core::cfmt`, `larmorx_core::math` (`sin`, `cos`, `exp`, `pow`, `log10`, `atan2`, `atan2f_glibc` and their `_glibc` versions), `larmorx_core::glibc_qsort` | the defect register's entries, the C library's readings and number formats, the sinc kernel's `sin` and `cos`, the scaled derivative's `exp`, the false discovery rate's `pow` and `log10`, §63's point weights' `exp`, §64's rotations' `cos`, `sin`, `pow` and `atan2f` (correctly rounded by default, glibc 2.35's with `reproduce`; `atan2` correctly rounded in both), the C library's `qsort` (glibc's merge order, §65's sort) |
| `flate2` (MIT OR Apache-2.0, with `zlib-rs`, Zlib), the workspace's | gzip's format read for §63's `.mgz` header (zlib's transparent mode for a file that is not gzip written here) |

## Clean-room implementation from specs/freesurfer-bspline.md

`src/bspline/` (FreeSurfer 8.2.0's B-splines, `fs.bspline`, queue item C3.2-01) was written by the
same clean-room implementers, under the same restrictions as above (EPFL's B-spline code, which
FreeSurfer's follows, and track C's replica of this module in `crates-freesurfer/` with its findings
`docs/findings/freesurfer-bspline.md` and `freesurfer-robust.md`, never opened), from
[`specs/freesurfer-bspline.md`](../../specs/freesurfer-bspline.md) as of commit `f577bb3f` (2026-11-18;
made ready for the clean room by commit `5d35ae1f`) and commit `9d43ec64` (2026-11-20; the answers to the
clean room's questions: FS-964's end in each mode, §5.1's `MRIcloneDifferentType`, §5.3's matrices and
its transform arrays of type 2). Its inputs:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-bspline.md`](../../specs/freesurfer-bspline.md) §1 to §9 | the B-spline record and its allocation and freeing; the coefficients (the order of events, the recursive line filter's gain, poles, horizons and starts along x, y and z, the store of a line); sampling (the indices and mirror boundaries, the weights of degrees 2 to 9, the sums, the clip of a source without a negative voxel) and the frame-range sampler; the voxel-to-voxel, RAS-to-RAS and transform-array transforms; the factor-of-two pyramids of the centred cubic spline (the reduce and expand filters, halving and doubling a volume); the defects FS-962 to FS-964 with their corrections and `reproduce` |
| The published method the spec names: Thévenaz, Blu and Unser, "Interpolation Revisited" (IEEE TMI 19(7), 2000); Unser, Aldroubi and Eden, "The L2-polynomial spline pyramid" (IEEE PAMI 15(4), 1993); Brigger, Müller, Illgner and Unser, "Centered pyramids" (IEEE TIP 8(9), 1999) | the meaning of the filter, the weights and the pyramids (the formulas themselves are the spec's) |
| [`specs/freesurfer-volume.md`](../../specs/freesurfer-volume.md): `MRIindexNotInVolume` (§15), `MRIrasXformToVoxelXform` (§29), `MRIclear`, the header copy, the geometry functions; the definition of `MRIcloneDifferentType` (§38) and `LTAchangeType` with `LTAfillInverse` (§54's two ready parts), which fs.bspline's §5 cites | the outside test, the RAS transforms' voxel matrix, the destinations of §5 and §6 |
| [`specs/freesurfer-mri.md`](../../specs/freesurfer-mri.md), [`specs/freesurfer-maths.md`](../../specs/freesurfer-maths.md), [`specs/freesurfer-core.md`](../../specs/freesurfer-core.md) and this crate's clean rooms of them | the volume structure, `MRIgetVoxVal` and `MRIsetVoxVal`, the allocation, the float matrices, their product and inverse, `nint`, the messages and ends of the program |
| The open probe folder [`validation/investigations/freesurfer-volume-probe/`](../../validation/investigations/freesurfer-volume-probe/README.md) (its README, `compare.py`, `fs_volume_probe.cpp`'s calls and print forms) and black-box runs of the prebuilt probe `fs_volume_probe` | the comparisons of the spec's §9 (`validation/investigations/freesurfer-cleanroom-volume/`, groups `vbspline`, `vbsrules`, `vbsvol`), the behaviours measured beyond the spec's text (`docs/findings/fs-bspline-clean-room.md`) |
| larmorx's own Apache-2.0 code: `larmorx_core::defects`, `larmorx_core::math` (`log`, `pow` and their `_glibc` versions) | the defect register's entries, the horizons' `log` and the full start's `pow` (correctly rounded by default, glibc 2.35's with `reproduce`) |

## Clean-room implementation from specs/freesurfer-io.md (part 1)

`src/io/` (FreeSurfer 8.2.0's file helpers, `fs.io`, part 1 of queue items C3.1-25 onwards) was written by
the same clean-room implementers, under the same restrictions as above (the spec's own list included:
track A's replica `crates-freesurfer/larmorx-freesurfer-io` and its probe `validation/probes/fs-io/`, never
opened), from [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §1 to §9 as of commit `7886836d`
(2026-11-29; part 1 made ready for the clean room), its later parts never built from. Its inputs:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §1 to §9 | C streams and znz files (the counts, the end-of-file and error flags, zlib's errors and buffering, folders), the readers of one big-endian number on C streams and znz files and their messages, the writers, `fio_dirname`, `fio_basename`, `fio_extension`, the three file tests, `TSV::read`, `TSV::print` and `TSV::write`, the byte swaps of a buffer, `lcalloc`; the defects FS-49, FS-167 to FS-176 with their corrections and `reproduce` |
| [`specs/freesurfer-maths.md`](../../specs/freesurfer-maths.md) §18.1 (the C library's `%f` and its `errno` at the end of the input), [`specs/freesurfer-core.md`](../../specs/freesurfer-core.md) (the messages) and this crate's clean rooms of them | the tables' `%lf` (rounded to a double), the error lines and FS-01 |
| ISO C 7.21 (streams, `fread`, `fwrite`, `fgets`, `fscanf`, `printf`), POSIX (`errno` numbers, `open` of a folder), RFC 1950 to 1952 (zlib's and gzip's formats) | the streams' and the gzip header's and trailer's meaning |
| The open probe folder [`validation/investigations/freesurfer-io-probe/`](../../validation/investigations/freesurfer-io-probe/README.md) (its README, `compare.py`, `fs_io_probe.cpp`'s calls and print forms) and black-box runs of the prebuilt probe `fs_io_probe` (with the fs.maths probe's guard allocator) | the comparisons of the spec's §9 (`validation/investigations/freesurfer-cleanroom-io/`), the behaviours measured beyond the spec's text (`docs/findings/fs-io-clean-room.md`) |
| larmorx's own code: `larmorx_core::zlib` (zlib 1.2.11's `inflate` on the raw format and its `deflate`, `crc32`; Apache-2.0 AND Zlib), `larmorx_core::cscan` (`strtod`, `is_c_space`), `larmorx_core::defects` | the deflate data read and written with zlib's own bytes, the gzip trailer's CRC-32, the numbers' correctly rounded values, the defect register's entries |

Part 1 was checked again against the spec as of commit `ba9f71a3` (2026-11-30: the spec writer's answers to the
clean room's items 166 to 168, §1's gzip wrapper and §7, and the fixed group `irules1b`), which stated what the
clean room had built: no change.

## Clean-room implementation from specs/freesurfer-io.md (part 2)

`src/io/slots.rs`, `tags.rs`, `ctabbin.rs` and `fstags.rs`, and the part-2 readers of `src/io/numbers.rs`
(FreeSurfer 8.2.0's tags, matrix tags, binary colour tables and `FStagsIO`, part 2 of queue items C3.1-25 onwards)
were written by the same clean-room implementers, under the same restrictions, from
[`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §10 to §18 as of commit `725cada8` (2026-11-30; part 2
made ready for the clean room), its later parts never built from. Its inputs:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §10 to §18 | the tag starts, skips, data reads and writers on C streams and znz files, the command line, the matrix tags' texts and readers, the binary colour tables of both versions, the tag lengths, a volume geometry's stored form, `FStagsIO`'s writers and readers with their diagnostic prints, §17.1's numbers cut by the end of the file (the two memories and their runs); the defects FS-177 to FS-194 with their corrections and `reproduce` |
| [`specs/freesurfer-maths.md`](../../specs/freesurfer-maths.md) §18.1 and §8.6, [`specs/freesurfer-mri.md`](../../specs/freesurfer-mri.md) §4 and §11 and this crate's clean rooms of them | the matrix texts' `%s` and `%f` (`maths::mfiles`), `MatrixPrint`, the header-only volume's messages, `vgprint`, `geomprint` and the shear removal |
| The open probe folder (its README's part-2 commands and encodings, `compare.py`, `fs_io_probe.cpp`'s calls and print forms) and black-box runs of the prebuilt probe `fs_io_probe` | the comparisons of the spec's §18 (`validation/investigations/freesurfer-cleanroom-io/`), the behaviours measured beyond the spec's text (`docs/findings/fs-io-clean-room.md`) |

Parts 1 and 2 were checked again against the spec as of commit `50b42316` (2026-12-09: the spec writer's answers to
the clean room's items 176 to 181, FS-189 allowed in both modes, §13's count of 0, §14's lengths with `addtaglength`,
§17's `read_tagid_len` and frames' line), which stated what the clean room had built: no change.

## Clean-room implementation from specs/freesurfer-io.md (part 3)

`src/io/npy.rs`, `gii.rs` and `dti.rs` (FreeSurfer 8.2.0's `.npy` reader, two GIFTI helpers and the diffusion
files, names and gradient spaces, part 3 of queue items C3.1-25 onwards) were written by the same clean-room
implementers, under the same restrictions, from [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §19 to §24
as of commit `50b42316` (2026-12-09; part 3 made ready for the clean room), its later parts never built from. Its
inputs:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §19 to §24 | `npy2mri` (the magic, versions and header lengths, the dictionary's parse, the missing entries, the verbose report, the squeeze, the types, the volume, the data and its byte swaps, the C-order move), `gifti_alloc_and_add_darray`, `gifti_get_DA_value_2D`, `DTIwriteBValues`, `DTIwriteBVectors`, `DTIparsePulseSeqName`, `DTIbvecChangeSpace`; the defects FS-199 to FS-220 and FS-55 with their corrections and `reproduce` |
| [`specs/freesurfer-mri.md`](../../specs/freesurfer-mri.md) §4 and [`specs/freesurfer-maths.md`](../../specs/freesurfer-maths.md) §2.5, §8.6 and §8.8, and this crate's clean rooms of them | the volume's allocation from its step 2 (split out of `mri::volume` for §20 step 13's own shape messages), `MatrixMultiplyD`, `MatrixPrint`, `MatrixInverse` |
| NumPy's description of the `.npy` format (its magic, versions 1 to 3, the header's dictionary, its padding), ISO C 7.21.6 (`printf`'s `%f` and `%p`, `sscanf`'s `%lf` and `%d`) | the files' layout, the printed numbers and offsets |
| larmorx's own code: `larmorx_io::gifti` (the main package's GIFTI port: `Gifti`, `GiftiImage`, `DataArray`, `add_empty_darray`), `larmorx_core::cscan` (`sscanf_f64`, `sscanf_i32`), `larmorx_core::defects` | the GIFTI structures the two helpers work on, the pulse-sequence name's numbers, the defect register's entries |
| The open probe folder (its README's part-3 commands, `compare.py`, `fs_io_probe.cpp`'s calls and print forms; not `build.sh` or `gifti_statics.cpp`) and black-box runs of the prebuilt probe `fs_io_probe` | the comparisons of the spec's §24 (`validation/investigations/freesurfer-cleanroom-io/`), the behaviours measured beyond the spec's text (`docs/findings/fs-io-clean-room.md`) |

## Clean-room implementation from specs/freesurfer-io.md (part 4)

`src/io/format.rs` and `dicomid.rs` (FreeSurfer 8.2.0's volume format probe, part 4 of queue items C3.1-25 onwards)
were written by a clean-room implementer of the third FreeSurfer clean-room chain, under the same restrictions,
from [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §25 to §33 as of commit `b1899a86` (2026-12-20; part 9
marked ready, part 4 ready since the spec finisher's relay 30), its parts beyond 4 not yet built from. Its inputs:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §25 to §33 | `string_to_type`, `type_to_string`, `MRIgetVolumeName`, `mri_identify`, the format tests, `IDstemFromName`, `IDextensionFromName`, `IDtypeFromStem`, `IDnameFromStem`, the `.bhdr` helpers, `checkBrukerFiles`, `is_bruker`, `is_signa` (its integers and Data General floats), `IsDICOM` with its kept answer and debugging lines, `IsSiemensDICOM`, the condition stack's dump; the defects FS-221 to FS-228 with their corrections and `reproduce` |
| larmorx's own code: `larmorx_io::dicom` (the main package's port of CTN 3.0.6: `open_file_named`, `close_object`, `get_element`, `get_element_value`, `CondStack`, its `Dialect`), `larmorx_core::defects` | the DICOM reader the probe opens files with (FreeSurfer's two changes as a dialect of it), the defect register's entries |
| The open probe folder (its README's part-4 commands and case files, `compare.py`'s part-4 generators and loop, `fs_io_probe.cpp`'s part-4 calls) and black-box runs of the prebuilt probe `fs_io_probe` | the comparisons of the spec's §33 (`validation/investigations/freesurfer-cleanroom-io/`), the behaviours measured beyond the spec's text (`docs/findings/fs-io-clean-room.md`: Bruker's message for each file, ANALYZE's file length, FreeSurfer's longer CTN text) |

## Clean-room implementation from specs/freesurfer-io.md (part 5, §35 and §36)

`src/io/mosaic.rs` and `src/io/matlab.rs` (its writers) were written by the same
clean-room implementer of the third chain, under the same restrictions, from
[`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §34 to §36 as of commit `b1899a86`. Its inputs:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §34 to §36 | `VolSS2MosSS`, `MosSS2VolSS` (32-bit wrapping arithmetic, their messages), `CheckMosaic`'s lines, `MatFileWrite`'s version 4 file, `MatlabWrite`, `Matlab_Install_printf`; FS-229 and FS-247 with their corrections and `reproduce` |
| [`specs/freesurfer-maths.md`](../../specs/freesurfer-maths.md) §2 and this crate's clean room of it | the matrices written (`Matrix`, its real and complex elements) |
| The open probe folder (its README's part-5 commands, `compare.py`'s part-5 writers' generators, `fs_io_probe.cpp`'s part-5 calls) and black-box runs of the prebuilt probe `fs_io_probe` | the comparisons of the spec's §39 for `imos` and `imatw` (`validation/investigations/freesurfer-cleanroom-io/`), the bound measured beyond the spec's text (`docs/findings/fs-io-clean-room.md`) |

## Clean-room implementation from specs/freesurfer-io.md (part 5's readers, §37 and §38, and part 6, §40 to §46)

`src/io/matread.rs`, `src/io/mgh.rs`, `src/io/mriread.rs`, `src/io/xfmfile.rs` and `src/io/register.rs` were written by
the same clean-room implementer of the third chain, under the same restrictions, from
[`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §34, §37 to §39 and §40 to §47 as of commit `b1899a86`. Their
inputs:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §37, §38, §40 to §46 | the `.mat` formats and readers with FS-230 to FS-251; a volume's name, format and frames, `mghRead`, the tags after an MGH volume's data, FreeSurfer's changes to MINC's `.xfm` reader and its inverse, registration files, with FS-76, FS-167, FS-249, FS-253 to FS-258 and FS-1485 |
| [`specs/freesurfer-mri.md`](../../specs/freesurfer-mri.md) §4, §6 and §14, [`specs/freesurfer-volume.md`](../../specs/freesurfer-volume.md) §21, [`specs/freesurfer-maths.md`](../../specs/freesurfer-maths.md) §2 and §8, and this crate's clean rooms of them | the volume and its allocation, the header copy, the transform a volume carries, the `.lta` reader, the matrices and their print |
| The main package's `larmorx_io::xfm` (MINC 1.5.1's permissive port; its public `Dialect`), `larmorx_core::zlib`, `larmorx_core::cscan` | the `.xfm` files' syntax and file search, the compressed streams, the numbers' scanning |
| The open probe folder (its README's commands of parts 5 and 6, `compare.py`'s generators of part 5's readers, `fs_io_probe.cpp`'s calls of parts 5 and 6) and black-box runs of the prebuilt probe `fs_io_probe` | the comparisons of the spec's §39 and §47, and the facts measured beyond the spec's text (`docs/findings/fs-io-clean-room.md`), the `.lta` matrix's products among them |
| SciPy's `scipy.io.savemat` (run, not read) | `.mat` files from an independent writer |

## Clean-room implementation from specs/freesurfer-io.md (part 7, §48 to §54; part 8, §56 to §63; part 9, §65 to §73)

`src/io/bruker.rs`, `src/io/image.rs` and `src/labels/` (`ctabtext.rs`, `ctabops.rs`, `schema.rs`) were written by the same
clean-room implementer of the third chain, under the same restrictions, from
[`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §48 to §74 as of commit `b1899a86`. Their inputs:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §48 to §54, §56 to §63, §65 to §73 | Bruker's parameter lines, files, geometry and voxels; the 2-D images' header, sizes, copies, areas, frames, scalings and pyramid; the text colour tables, their tissue-type lines, random colours, lookups, schemas and merges; FS-221, FS-259, FS-260, FS-401 to FS-410, FS-412 to FS-420 with their corrections and `reproduce` |
| [`specs/freesurfer-core.md`](../../specs/freesurfer-core.md) §2, §3, §9 to §11 and §15, [`specs/freesurfer-maths.md`](../../specs/freesurfer-maths.md) §8 and §18.1, [`specs/freesurfer-mri.md`](../../specs/freesurfer-mri.md) §4, and this crate's clean rooms of them | the messages and endings, the random numbers, the strings, the environment record, the matrices' product, the C library's `%d`, `%s` and `%lf`, the volume and its allocation |
| The open probe folder (its README's commands of parts 7 to 9, `compare.py`'s generators and `fs_io_probe.cpp`'s calls of those parts) and black-box runs of the prebuilt probe `fs_io_probe` | the comparisons of the spec's §55, §64 and §74, and the facts measured beyond the spec's text (`docs/findings/fs-io-clean-room.md`) |

## Clean-room implementation from specs/freesurfer-io.md (part 11's §84, part 12's §88, part 13, §90 and §91, part 14, §93 and §95, part 15, §97 and §98)

`src/io/mghwrite.rs`, `src/io/mriwrite.rs`, `src/io/niiheader.rs`, `src/io/niiread.rs` and `src/io/niiwrite.rs` were written by the
same clean-room implementer of the third chain, under the same restrictions, from
[`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §84, §86, §88 to §99 as of commit `1bdf1688`. Their inputs:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §84, §88, §90, §91, §93, §95, §97, §98 | `MRIwrite`'s formats, names of several volumes and b-values, `MRIwriteFrame`; `mghWrite`'s header, voxels, voxel block and scan parameters, the tags after them; the NIfTI header's fields as FreeSurfer fills and reads them, both forms' arithmetic, FreeSurfer's header extension, the units, the voxels of every type; FS-58, FS-181, FS-432, FS-438 to FS-449, FS-451 to FS-460 and FS-641 to FS-644 with their corrections and `reproduce` |
| [`specs/freesurfer-mri.md`](../../specs/freesurfer-mri.md) §3 to §6 and §11, [`specs/freesurfer-volume.md`](../../specs/freesurfer-volume.md) §39, and this crate's clean rooms of them | the volume, its header copy and voxel access, the voxel-to-RAS matrices and their checks, `mri_reshape` |
| The NIfTI-1 format's own header layout (the public standard) | the 348 bytes' fields and places |
| The open probe folder (its README's commands of parts 11 to 13, `compare.py`'s generators and `fs_io_probe.cpp`'s calls of parts 11 to 15) and black-box runs of the prebuilt probes `fs_io_probe` and `fs_volume_probe` | the comparisons of the spec's §86, §89, §92, §94 and §99, and the facts measured beyond the spec's text (`docs/findings/fs-io-clean-room.md`) |

## Clean-room implementation from specs/freesurfer-io.md (part 10, §75 to §81; part 11's §85; part 12's §87)

`src/labels/label.rs`, `src/labels/lines.rs`, `src/labels/points.rs`, `src/labels/annot.rs`, `src/labels/pointset.rs`,
`src/io/regfile.rs` and `src/clib/fast.rs` were written by the same clean-room implementer of the third chain, under the same
restrictions, from [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §75 to §82, §85 to §87 and §89 as of commit `1bdf1688`. Their
inputs:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §75 to §81, §85, §87 | tkregister's and MNI's registration files printed, written and read; labels read, written, made, enlarged, copied, their duplicates and vertices; control points and the lines between them; the annotation tables; point sets, their texts and their JSON files; a label's coordinates between tkregister RAS, scanner RAS and voxels; FS-12, FS-422 to FS-431, FS-433 and FS-437 with their corrections and `reproduce` |
| [`specs/freesurfer-core.md`](../../specs/freesurfer-core.md) §3, §10 and §14, [`specs/freesurfer-maths.md`](../../specs/freesurfer-maths.md) §8 and §18.1, [`specs/freesurfer-mri.md`](../../specs/freesurfer-mri.md) §9, [`specs/freesurfer-volume.md`](../../specs/freesurfer-volume.md) §13, and this crate's clean rooms of them | the messages and endings, the lines and dates, the matrices' product and inverse, the C library's numbers, the tkregister and scanner matrices |
| The main package's `larmorx_core::json` (nlohmann/json 3.2.0's permissive port; its public API) | the JSON values, their conversions and errors |
| The open probe folder (its README's commands of parts 10 to 12, `compare.py`'s runner and `fs_io_probe.cpp`'s calls of those parts) and black-box runs of the prebuilt probe `fs_io_probe` | the comparisons of the spec's §82, §86 and §89, and the facts measured beyond the spec's text (`docs/findings/fs-io-clean-room.md`) |

## Parts 30 and 31 of `fs.io` and the CMA labels' names (relay 5 of the third chain, 2026-12-22)

`src/io/whole.rs`, `src/io/conformed.rs`, `src/volume/cma_names.rs`.

| Input | What it gave |
|---|---|
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §134, §136 (and §137's plan) | `MRIread` and `MRIreadEx` with their patterns and frames, the removal of non-finite voxels, the conformed-size checks, the command lines; FS-12, FS-17, FS-161, FS-249, FS-841, FS-842 and FS-1489 |
| [`specs/freesurfer-volume.md`](../../specs/freesurfer-volume.md) §23 and [`specs/freesurfer-mri-ca-register.md`](../../specs/freesurfer-mri-ca-register.md) §3.8 | the 329 labels' names (the table alone; its SHA-256 is a test) |
| The open probe folder (its README's "Commands of parts 16, 30 and 31" and `fs_io_probe.cpp`'s calls of them) and black-box runs of the prebuilt probe | the comparisons, `errno` after a pattern, the error codes |

`src/io/inflate.rs`, `src/io/quickgz.rs`, `src/io/tailgz.rs`, `src/io/blocks.rs` and `src/io/pargz.rs` (gzip files read and written
quickly, and on several threads) come from no FreeSurfer behaviour: they are written from RFC 1951 and RFC 1952, on the main package's zlib-rs
(through `flate2`) or alone (`blocks.rs`, a decoder of deflate blocks). The idea of `pargz.rs`, decoding from a block in the middle of a stream with
the bytes before it unknown and filling them in afterwards, is published: M. Kerbiriou and R. Chikhi, "Parallel decompression of
gzip-compressed files and random access to DNA sequences", IPDPSW 2019; M. Knespel and H. Brunst, "Rapidgzip: Parallel decompression and seeking in gzip
files using cache prefetching", HPDC 2023. Neither program's code was read.

## Clean-room implementation from specs/freesurfer-io.md (part 16, §101 and §102; part 19, §104 and §105; part 33, §142)

By relay 6 of the third clean-room chain (2026-12-22 and 23), from the spec at `6c5f405a0` alone and black-box runs of the prebuilt probe `fs_io_probe`
(9b476642): `src/io/analyze.rs` and `analyzewrite.rs` (ANALYZE pairs and series), `src/io/cor.rs` (COR folders), `src/io/bvolume.rs` (bshort and bfloat volumes),
`src/io/gcamorph.rs`, since relay 9 `src/io/morphs/` (GCA morphs and warp volumes read as volumes, but the node-coordinate frames, which wait for fs.filter). `src/volume/devxfm.rs` reads its header
through them. Tests: `tests/defects_io16.rs`, `defects_io19.rs`, `defects_io33.rs`, the golden groups `ana16`, `cor19` and `morph33`. The corrections that other
seeds of the earlier modules' comparisons showed (`validation/investigations/freesurfer-cleanroom-seeds/`) come from black-box runs of the probes alone.

## Clean-room implementation from specs/freesurfer-filter.md (plans §41 to §44), and the morphs' node coordinates

By relay 7 of the third clean-room chain (2026-12-23), from the spec at `99ede0331` alone and black-box runs of the prebuilt probe `fs_filter_probe` (`0ad48760`):
`src/filter/`.

| Input | What it gave |
|---|---|
| [`specs/freesurfer-filter.md`](../../specs/freesurfer-filter.md) §1 to §6, §9 to §11, §13 to §15, §19, §20, §22, §24, §26, §28, §30 and §39 | the distance maps, the Gaussian kernel and the convolutions, the matrix smoothing, the window statistics, the Sobel derivatives, the border classification, the components, the clusters, islands and holes, the non-parametric classification, the segments, the Voronoi diagram and the soap bubble, the intensity normalisation with its control points and tissue levels, the planes of least variance and the thin strands; FS-539 to FS-603, FS-1216 to FS-1218 and FS-1231 with their corrections and `reproduce` |
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §142 item 9 | a morph's frames 7, 8 and 9 (`src/io/morphs/`) |
| [`specs/freesurfer-volume.md`](../../specs/freesurfer-volume.md) §18, §46, §48, §50 and §52, [`specs/freesurfer-maths.md`](../../specs/freesurfer-maths.md) §5 and §8, and this crate's clean rooms of them | the samplers, the Talairach origin, the statistics and histograms, dilation and erosion, the Gaussian matrix |
| The main package's `larmorx_core::cubic_spline`, `larmorx_core::wide`, `larmorx_core::x87` (their public API and documentation) | the natural cubic spline, the widest vectors, the extended-precision sum of the smoothing |
| The fourth clean-room chain's `crates/larmorx-fs-volumes/src/clusters.rs` (the same clean-room family) | the order of the islands' numbers, taken over into `src/filter/clusters.rs` |
| The open probe folder (its README's commands, `compare.py`'s generators and `fs_filter_probe.cpp`'s calls) and black-box runs of the prebuilt probe | the comparisons, and the facts measured beyond the spec's text (`docs/findings/fs-filter-clean-room.md`) |

How the filters are made fast (rows of bits, runs of voxels, slots of a queue, tiles and vectors) comes from no program's code.

## Relay 8 of the third chain (2026-12-23): value files, reordered volumes, linear transforms used by the atlas programs

Written under the same restrictions, from the texts below and the open fs.io probe folder with black-box runs of the prebuilt probe (the build of 2026-12-22).

| Input | What it gave |
|---|---|
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §119's first paragraph (`MRISreadCurvAsMRI`) | a surface's value files read as volumes of one row (`src/io/curv.rs`) |
| the same, §138, §140, §141, §160 | a volume's axes and dimensions reordered (`src/volume/reorder.rs`), a label's overlap with another removed (`src/labels/label.rs`); FS-843 to FS-845, FS-850, FS-937, FS-938 |
| the same, §144, §150, §154, §158, §159 | transforms, for the linear arrays (`src/io/transform.rs`); FS-858, FS-859, FS-928 |
| larmorx's own `larmorx_core::pages` | whole-volume lists in memory pages of 2 MiB |

## Relay 9 of the third chain (2026-12-23): GCA morphs as transforms

Written under the same restrictions, from the texts below (the spec writer's commit e65d3c33a) and the open fs.io probe folder with black-box runs of the prebuilt
probe (the build of 2026-12-22) and of FreeSurfer 8.2.0's `mri_convert`.

| Input | What it gave |
|---|---|
| [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §142, §144, §145, §150, §154, §156 to §159 | morphs read, sampled, inverted, applied to a volume both ways and as a density, converted, copied, composed, inverted in place and written (`src/io/morphs/`, `src/io/transform.rs`), a warp volume converted for a NIfTI file; FS-856, FS-857, FS-861, FS-862, FS-875, FS-929 to FS-936 |
| [`specs/freesurfer-volume.md`](../../specs/freesurfer-volume.md) §18 and this crate's sampler of it | the samples of whole volumes on any thread (`src/volume/points.rs`) |
| [`specs/freesurfer-bspline.md`](../../specs/freesurfer-bspline.md) and this crate's clean room of it | the cubic B-spline onto the atlas (seen on the probe; §157's text says such a sample gives no value) |
| larmorx's own `larmorx_core::wide` and `larmorx_core::pages` | a row's points in the widest vectors, the index volumes' sums in large pages |
