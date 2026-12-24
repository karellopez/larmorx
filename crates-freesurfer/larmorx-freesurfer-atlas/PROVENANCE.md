# Provenance: larmorx-freesurfer-atlas

**Replica: translated from FreeSurfer's source.** This crate holds wave 3.3's programs and wave 3.6's `mri_ca_label` of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): the atlas programs (`mri_em_register`, `mri_ca_normalize`, `mri_ca_register`, `mri_ca_label`). It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

The crate was created empty by queue item 3.1-01 (`docs/freesurfer/queue.md`). Each item that brings
code adds its files and functions here, with the third-party code it found in them (CLAUDE.md rule 3:
each ported file is audited for third-party code first).

### `mri_em_register` (queue items 3.3-11 to 3.3-13, track C's relay 57)

| FreeSurfer 8.2.0 | Functions | Module |
|---|---|---|
| `mri_em_register/mri_em_register.cpp` 54-221, 222-1174, 1652-2213, 2485-2509; `mri_em_register/mri_em_register.help.xml` (FreeSurfer's file, copied unchanged) | `main` (FS-1374), `get_option` (FS-1375), `printUsage`, `mark_gcas_classes` | `src/mri_em_register/main.rs` |
| `mri_em_register/mri_em_register.cpp` 1178-1644, 2222-2482; `mri_em_register/findtranslation.cpp` 82-247; `mri_em_register/emregisterutils.cpp` 34-89 | `register_mri` (FS-1371), `find_optimal_transform`, `find_optimal_linear_xform`, `find_optimal_translation`, `local_GCAcomputeLogSampleProbability` (its default criterion) | `src/mri_em_register/main.rs`, `src/mri_em_register/search.rs`; `src/mri_em_register/grid.rs` (the same evaluation for 64 transforms at a time, larmorx's own loop; relay 83) |
| `utils/mrimorph.cpp` 114-150, 1630-1685, 5557-5600, 5671-5700, 6061-6230, 6255-6315, 6684-6745 | `showTran`, `MatrixPrintHires`, `openLogFile`, `logIntegration`, `mriOrthonormalizeTransform`, `dfp_em_step_func`, `computeEMAlignmentGradient`, `computeEMAlignmentErrorFunctional`, `MRIemAlign`, `mriQuasiNewtonEMAlignPyramidLevel` | `src/mri_em_register/emalign.rs` |
| `mri_em_register/emregisterutils.cpp` 34-89 (`-exvivo`'s branch), 90-214 | `local_GCAcomputeLogSampleProbability`'s other criteria, `compute_tissue_modes` (relays 58, 59; FS-1443) | `src/mri_em_register/search.rs` |
| `mri_em_register/mri_em_register.cpp` 195-214, 739-751, 813-845, 865-876, 1228-1240, 1323-1366, 1509-1534, 1577-1600; `utils/mrimorph.cpp` 1411-1458, 5684-5697 | `apply_transform`, `-w`'s snapshots (FS-1444), `writeSnapshot` and `dfp_em_step_func`'s snapshot (relay 59) | `src/mri_em_register/snap.rs`, `main.rs`, `emalign.rs` |
| `mri_em_register/mri_em_register.cpp` 505-597, 636-640 | `-flash`, FLASH and parameter atlases, `-flash_parms` (relay 59) | `src/mri_em_register/main.rs` |
| `utils/mrimorph.cpp` 3822-3906 | `MRIwriteImageViews`, `mriWriteImageView` (relay 59; the atlas wave's programs share it) | `src/views.rs` |

### `mri_ca_normalize` (queue item 3.3-14, track D's relay 62)

| FreeSurfer 8.2.0 | Functions | Module |
|---|---|---|
| `mri_ca_normalize/mri_ca_normalize.cpp` 49-150, 151-702, 710-954, 1684-1691; `mri_ca_normalize/mri_ca_normalize.help.xml` (FreeSurfer's file, copied unchanged) | `main` (FS-1465, FS-1468, FS-1470, FS-1471, FS-1473, FS-1474, FS-1477), `get_option`, `usage_exit` | `src/mri_ca_normalize/main.rs` |
| `mri_ca_normalize/mri_ca_normalize.cpp` 956-1682, 2178-2307 | `find_control_points` (FS-1461, FS-1462, FS-1463, FS-1469, FS-1472), `gcas_concatenate`, `gcas_bounding_box`, `min_region_prior`, `uniform_region`, `discard_unlikely_control_points`, `copy_ctrl_points_to_volume`, `copy_ctrl_points_from_volume`, `fill_in_sample_means` | `src/mri_ca_normalize/control.rs` |
| `mri_ca_normalize/mri_ca_normalize.cpp` 213-239, 1693-1763, 1976-2177 | `-long`'s control-point volume, `normalize_from_segmentation_volume`, `normalizeChannelFromLabel` (FS-1475, FS-1476); `normalizeFromLabel` (1766-1975) is not reached (its call is commented out) and not ported | `src/mri_ca_normalize/seg.rs` |
| the fs.gca functions it adds (`GCAcomputeSampleCoords`, `GCAnormalizeSamplesOneChannel`, `GCAnormalizeSamplesAllChannels`, `GCAregularizeConditionalDensities`) | fs.gca's PROVENANCE | `larmorx-freesurfer-gca/src/normchan.rs` |

### `mri_ca_register` (queue item 3.3-17's program, track A's relay 68)

| FreeSurfer 8.2.0 | Functions | Module |
|---|---|---|
| `mri_ca_register/mri_ca_register.cpp` 64-176, 177-1645, 1647-2344, 2346-2350, 2352-2382; `mri_ca_register/mri_ca_register.help.xml` (FreeSurfer's file, copied unchanged) | `main` (the inputs, the atlas's edits and mappings, `GCAMinit`, the registrations, `-align-after`'s schedule, the last registration without the label term, `GCAMwrite`, the call counts; FS-1409), `get_option` (every option; FS-271, FS-1408 until its retirement on 2026-12-14; `-invert-and-save`), `print_help`, `write_vector_field` (FS-1410) | `src/mri_ca_register/main.rs` |
| `mri_ca_register/mri_ca_register.cpp` 546-619 (relay 74), 1034-1048 (relay 74) | `-twm`'s control points (`twm_control_points`: `MRIreadControlPoints`, `GCAisLeftHemisphere` (`utils/gca.cpp`), `GCAfindSourceGC`; FS-1359 to FS-1362); `-cross-sequence-new` with a previous morph (FS-1358) | `src/mri_ca_register/main.rs` |
| `mri_ca_register/mri_ca_register.cpp` 828-852, 1249-1286, 1375-1408, 1426-1491 (relay 75) | `-bigventricles` (the morph inverted, the parameters, three `GCAMregisterVentricles`, the reset), `-W`'s targets (`-TL`'s, main's, `-align-after`'s with its appended log), the snapshots' folder and `MRIwriteImageViews` handed to fs.gca | `src/mri_ca_register/main.rs` |
| the registration itself (`GCAMinit`, `GCAMregister` and what they call) and gcamorph.h's call counters | fs.gca's and fs.core's PROVENANCE | `larmorx-freesurfer-gca/src/gcam*.rs`, `larmorx-freesurfer-core/src/globals.rs` |

Third-party code in these files: none (their only borrowed piece, FreeSurfer's L-BFGS through `OpenDFPMin`, is
fs.core's port of `numerics.cpp`, `fs_lbfgs.cpp` and VXL's netlib routine).

### `mri_ca_label` (queue items 3.6-07 to 3.6-10, track A from relay 79)

| FreeSurfer 8.2.0 | Here |
|---|---|
| `mri_ca_label/mri_ca_label.cpp` 55-252, `main` 253-1476, `get_option` 1484-2128, `usage_exit` 2133-2138, `preprocess` 2299-2372 | `src/mri_ca_label/main.rs` |
| `mri_ca_label/mri_ca_label.cpp` `MRIcountNbhdLabels` 2251-2275 (fs.gca's `gcalabel.rs`), `distance_to_label`, `edit_hippocampus`, `edit_amygdala` 2374-3243 | `src/mri_ca_label/edit.rs` |
| `mri_ca_label/mri_ca_label.cpp` `GCAremoveWMSA` 4495-4567 | `src/mri_ca_label/wmsa.rs` |
| `mri_ca_label/mri_ca_label.cpp` `find_unlikely_voxels_in_region`, `change_unlikely_voxels`, `GCArelabelUnlikely` 4997-5310; `utils/gca.cpp` `GCAwindowPosteriorLogProbability` 6672-6693 | `src/mri_ca_label/unlikely.rs` |
| `mri_ca_label/mri_ca_label.cpp` `insert_wm_segmentation` 2160-2245, `gcaCheckForFCDs` 5312-5394, `insert_wm_bet_putctx` 5406-5477, `MRIinsertFromSeg` 5480-5529 (relay 80) | `src/mri_ca_label/insert.rs` |
| `mri_ca_label/mri_ca_label.cpp` `insert_thin_temporal_white_matter`, `is_possible` 3246-4122; `utils/gca.cpp` `GCAcomputeLogSampleProbabilityUsingCoords` 4254-4316 (relay 80) | `src/mri_ca_label/temporal.rs` |
| `mri_ca_label/mri_ca_label.cpp` `MRIexpandVentricles` 4571-4695 (relay 80) | `src/mri_ca_label/bigvent.rs` |
| `mri_ca_label/mri_ca_label.cpp` `replace_cortex_far_from_surface_with_wmsa` 4697-4816 (relay 80) | `src/mri_ca_label/wmsa.rs` |
| `utils/ventfix.cpp` `VentFix::fixasegps`, `VentFix::ExpandSegIndices` 14-248 (relay 80) | `src/mri_ca_label/ventfix.rs` |
| `utils/cma.cpp` `MRIaqueductSeg` 2160-2389 (relay 80) | `src/mri_ca_label/aqueduct.rs` |
| `mri_ca_label/mri_ca_label.help.xml` | `src/mri_ca_label/mri_ca_label.help.xml` (unchanged) |

## Changes from the originals

`mri_em_register`: the searches' grid points are evaluated on the run's threads (each on one thread, the
samples' sum FreeSurfer's reproducible reduction), the best then picked in FreeSurfer's order, and what the
evaluations leave in the samples (each sample's last voxel inside the volume) applied in that order; the EM
gradient's sample terms are computed on the run's threads and added in the samples' order on one thread
(FreeSurfer computes them on one thread): the same bits for any thread count. Standard output is kept as the C
library buffers it (fs.core's `cstdout`). Every option is ported (relay 59). `-exvivo`'s criterion is evaluated in FreeSurfer's order on one thread (as
FreeSurfer's); `GCAupdateDistributions` groups the nodes by label once (fs.gca's PROVENANCE).

`mri_ca_normalize`: its samples own their means (FreeSurfer's struct copies share the atlas samples' arrays; the
values read are the same on every path: docs/findings/freesurfer-mri-ca-normalize.md §1); `MRIvalRange` and
`MRIvalRangeFrame` are computed once per pass instead of once per structure (the same volume); standard output is
kept as the C library buffers it (fs.core's `cstdout`). Every option is ported; a morph transform is not ported yet (the atlas
normalization's morph paths, with `mri_ca_register`'s).

`mri_ca_register`: standard output is kept as the C library buffers it (fs.core's `cstdout`); the call counters are atomic (a
function that reads the globals without changing them counts too), their times in microseconds (FreeSurfer's
`Timer` milliseconds; the program prints minutes with `%g`). Paths not ported yet end with FreeSurfer's context
and "is not ported yet" (`ERROR_BADPARM`); as of relay 72: `-align`'s and `-secondpassrenorm`'s renormalization by
structure alignment before the registration (`GCAcomputeRenormalizationWithAlignment`'s linear branch,
`GCAseqRenormalizeWithAlignment`), `-renorm_map`, `-cross-sequence(-new)`, `-histo-norm`, `-twm`, `-bigventricles`,
`-W`, an atlas with gradient inputs
(docs/findings/freesurfer-mri-ca-register.md, "The program (relay 68)" and the later sections). Ported since:
`-align-after` (relay 69), `-renorm`, `-read_intensities`, `-nobright`, `-Z 0`, `-X`/`-L` (relay 71), `-gsmooth`
(relay 72: fs.gca's `gca_smooth.rs`), `-L` with a morph registration and relabelling (`-relabel`,
`-relabel_avgs`, with `-X` too: fs.gca's `gcam_compute_labels`) (relay 72).

Track A's relay 77 (FreeSurfer 8.2.0's `mri_ca_register/mri_ca_register.cpp`): main's `-align` branch (1050-1240:
the log, `-read_lta`, the cross-sectional and longitudinal renormalizations, `-secondpassrenorm`, `-write_gca`, the
array written, the reinitialisation; `renormalize_by_alignment`, `align_passes`) and `-align-after`'s sequential
renormalization with the scales (1498-1504).

Track A's relay 78 (FreeSurfer 8.2.0's `mri_ca_register/mri_ca_register.cpp`): main's gradient inputs for an atlas
flagged `GCA_XGRAD`, `GCA_YGRAD`, `GCA_ZGRAD` (459-473 and 650-700; `gradient_inputs`, `with_frames`, the frames laid
out as `mri_ca_train/mri_ca_train.cpp` 505-520 allocates them), and the ventricles' registration with `-align`'s log
(1375-1410: the saved parameters, the log closed by the first `GCAMregisterVentricles` and used again by
`GCAMregister`).
