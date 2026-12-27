# Provenance: larmorx-freesurfer-volumes

**Replica: translated from FreeSurfer's source.** This crate holds wave 3.2's programs of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): the volume programs both streams run (`mri_convert`, `mri_info`, `mri_normalize`, `mri_segment`, `mri_fill`, ...), fMRIPrep's `mri_coreg`, `mri_robust_register` and `mri_robust_template`, and the scripts around them (`mri_nu_correct.mni`, `seg2cc`, ...). It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

Created empty by queue item 3.1-01 (`docs/freesurfer/queue.md`); each item that brings code adds
its files and functions here, with the third-party code it found in them (CLAUDE.md rule 3: each
ported file is audited for third-party code first).

| FreeSurfer 8.2.0 | What | Here |
|---|---|---|
| `mri_normalize/mri_normalize.cpp` 47-160, 1001-1348 (queue item 3.2-24, track D relay 46) | the file statics the options set, `get_option`, `usage_exit`, `main`'s option loop (FS-1016) | `src/mri_normalize/options.rs` |
| `mri_normalize/mri_normalize.help.xml` | the help text `usage_exit` renders (FreeSurfer's file, copied unchanged) | `src/mri_normalize/mri_normalize.help.xml` |
| `mri_normalize/mri_normalize.cpp` 1350-2167 (3.2-24) | `compute_bias`, `MRIremoveWMOutliersAndRetainMedialSurface` and `MRIremoveWMOutliers` (the `#if 1` forms; FS-1014), `add_interior_points`, `remove_surface_outliers` and `remove_outliers_near_surface` (their bodies after the first `return` never run), `remove_nonwm_voxels`, `build_outside_of_brain_mask`, `remove_surface_outliers_T2` (FS-1015), `threshold_control_points`, `remove_controlpoints_outside_range` | `src/mri_normalize/helpers.rs` |
| `mri_normalize/mri_normalize.cpp` 162-994 (queue item 3.2-25, track D relay 47) | `main`: the version options, the options, `-atlas`'s mask, the label's points, `-renorm`, `-surface`, `-conform`, `-mask`, `-r`, `-l`, `-grad`, the float input, `-aseg`, the first pass, the aseg and 1-D normalisations, the gentle and 3-D passes, `-w`'s bias, the byte result, the timing line (FS-1017); the program `mri_normalize` of `larmorx-freesurfer` | `src/mri_normalize/main.rs` |
| `include/csv.h` (queue item 3.2-04, track A relay 46) | `CSVState`, `readCSVRow`, `readCSV` | `src/mri_convert/csv.rs` |
| `utils/stats.cpp` 53-415 (3.2-04, taken from 3.2-07) | `LoadStatTableFS`, `LoadStatTableCSV`, `LoadStatTableTSV`, `LoadStatTable`, `AllocStatTable`, `WriteStatTable`, `PrintStatTable`, `InitStatTableFromMRI` (FS-949, FS-950, FS-1031 to FS-1037), `STAT_TABLE` (`include/stats.h`) | `src/mri_convert/stat_table.rs` |
| `utils/fsgdf.cpp` 868-886 (3.2-04) | `gdfCountItemsInString` (FS-948) | `src/mri_convert/stat_table.rs` |
| `mri_convert/mri_convert.cpp` 57-73, 79-1882, 3889-4001 (3.2-04 and 3.2-05, first half) | the file statics, `main` from its start to the check of a GDF image stem (the option loop, its checks, the parse-only report; FS-1038 to FS-1042), `get_ints`, `get_floats`, `get_string`, `usage_message`, `usage`; `include/DICOMRead.h`'s globals the options set (`DicomSettings`) | `src/mri_convert/options.rs` |
| `mri_convert/mri_convert.help.xml` | the help text `usage` renders (FreeSurfer's file, copied unchanged) | `src/mri_convert/mri_convert.help.xml` |
| `mri_convert/mri_convert.cpp` 2116, 3798; `utils/mriio.cpp` 1309-1360 (3.7-17, track A relay 85) | the several images of a DICOM series, as FreeSurfer writes them and each converted by itself (larmorx's own; FS-2103, FS-2104) | `src/mri_convert/several.rs` |
| `mri_convert/mri_convert.cpp` 1876-3848, 3860-3888 (3.2-05, second half; track A relay 47) | `main` after the GDF stem check (the input reads, the steps on the input, the header overrides, the reports, the transform and template, the transform applied, the type change, the reslice, the steps after it, the colour table, the outputs; FS-1043 to FS-1053), `applyGaussianFilter`; the in-place `MRIhalfCosBias` (`utils/mri.cpp`'s loop, `MRIcopy` of a volume onto itself a no-op) | `src/mri_convert/main.rs` |
| `utils/transform.cpp` 4182-4218, 4239-4277 (3.2-07's lines, taken with 3.2-05) | `LTAtransformTypeName`, `LTAdumpLinearTransform`, `LTAdump` | `src/mri_convert/lta_dump.rs` |
| `include/mri.h` 1931-1934, `utils/mriio.cpp` 194-198, 6521-6914, 7144-7271, `utils/cma.cpp` 48-366, `include/cma.h` 576-625 (3.2-06, track A relay 48) | `READ_OTL_*` flags; `MAX_UNKNOWN_LABELS`, `unknown_labels`, `register_unknown_label`, `clear_unknown_labels`, `print_unknown_labels`, `read_otl_file`, `MRIreadOtl`; `CMAoutlineClaim`, `CMAoutlineField`, `CMAfreeOutlineField`, `CMAoutlineFieldAlloc`, `CMAclearFillField`, `CMAfill` (an explicit stack in the recursion's order), `CMAclaimPoints`, `CMAvalueClaims`, `CMAvalueAllClaims`, `CMAaddWeightedTotals`, `CMAtotalClaims` (the sums kept sparse), `CMAassignLabels`, `CMAzeroOutlines` (FS-1054 to FS-1060, FS-1141 to FS-1145) | `src/mri_convert/otl.rs` |
| `mri_binarize/mri_binarize.cpp` 207-290, 712-1269, 1519-1612 (queue item 3.2-19, track D relay 48) | the file statics (`Options`), `parse_commandline` with its stand-alone options `--ohe`, `--crop-around-ras`, `--dilate-vertex(-sum)` (FS-1023, FS-1024, FS-1026), `usage_exit`, `print_version`, `check_options`, `dump_options` | `src/mri_binarize/options.rs` |
| `mri_binarize/mri_binarize.cpp` 1275-1355, 1357-1517 (3.2-19) | `print_usage`'s and `print_help`'s texts (their `printf` literals, made by `validation/probes/fs-binarize/help_text.py`) | `src/mri_binarize/help.rs` |
| `mri_binarize/mri_binarize.cpp` 292-709 (3.2-19) | `main` (FS-1018 to FS-1022, FS-1025): the in-place `MRIframeSum(InVol, InVol)` and `MRImultiplyConst(InVol, -1, InVol)` as their loops on the input (`utils/fmriutils.cpp` 1745-1765, `utils/mri2.cpp` 1866-1888); the program `mri_binarize` of `larmorx-freesurfer` | `src/mri_binarize/main.rs` |
| `utils/randomfields.cpp` 313-345 (3.2-19: only `mri_binarize --rmin`/`--rmax` reach it) | `RFglobalStats` (without a mask, as the program calls it) | `src/mri_binarize/main.rs` |
| `mri_binarize/mri_binarize.cpp` 453-519, 640-656 (track D relay 61) | the binarisation's and the final count's OpenMP loops on the run's threads (`--threads`/`--nthreads` as `omp_set_num_threads`): runs of whole slices through frame readers, each value converted as `MRIsetVoxVal`; a frame that needs FreeSurfer's per-voxel functions or notes a defect computed again on one thread in FreeSurfer's order (one thread's answer for any count) | `src/mri_binarize/loops.rs` |
| `mri_segstats/mri_segstats.cpp` 102-200, 1500-2273 (queue item 3.2-20, track D relay 49) | the file statics (`Options`), `parse_commandline` with its stand-alone options `--xfm2etiv`, `--rescale-by-seg`, `--sum-in`, `--qa-stats` (FS-1103 to FS-1105, FS-1107, FS-1109, FS-1110), `print_usage`, `usage_exit`, `print_help`, `print_version`, `argnerr`, `check_options`, `dump_options`, `singledash` | `src/mri_segstats/options.rs` |
| `mri_segstats/mri_segstats.help.xml` | the help text `print_usage` renders (FreeSurfer's file, copied unchanged) | `src/mri_segstats/mri_segstats.help.xml` |
| `mri_segstats/mri_segstats.cpp` 203-1494, 2279-2298 (3.2-20) | `main` (FS-1101, FS-1102, FS-1106, FS-1111, FS-1113 to FS-1116, FS-1118; the ids' OpenMP loop on `Settings::threads`, results in id order; `MRIsegCount` of every id in one pass), `MRIsegCount`; the in-place `MRImultiplyConst`, `MRIsquare`, `MRIsquareRoot` of the input as their loops (`utils/mri2.cpp`, `utils/mriset.cpp`); the program `mri_segstats` of `larmorx-freesurfer` | `src/mri_segstats/main.rs` |
| `mri_segstats/mri_segstats.cpp` 2300-2364; `include/stats.h` 24-45; `utils/stats.cpp` 1667-1781 (3.2-20) | `LoadStatSumFile`, `DumpStatSumTable`; `STATSUMENTRY`, `SEGSTAT`; `PrintSegStat`; the table without it (`main` 1287-1409) | `src/mri_segstats/table.rs` |
| `mri_segstats/mri_segstats.cpp` 2376-2714 (3.2-20) | `CountEdits` (FS-1111, FS-1112), `WMAnatStats`, `MRIrescaleBySeg` | `src/mri_segstats/qa.rs` |
| `utils/gtm.cpp` 306-391, 2516-2551 (3.2-20: only `mri_segstats` reaches them so far; they move to the GTM module with `mri_gtmpvc`) | `GTMdefaultSegReplacmentList`, `GTMloadReplacmentList` (FS-1108) | `src/mri_segstats/gtm.rs` |
| `mri_info/mri_info.cpp` 56-118, 177-600 (queue item 3.2-08, track A relay 49) | the file statics (`Options`, `Flags`), `parse_commandline` (FS-1146, FS-1149, FS-1150), `print_usage` and `print_help` (their `printf` literals, copied), `print_version`, `check_options`, `usage_exit` | `src/mri_info/options.rs` |
| `mri_info/mri_info.cpp` 121-174, 603-630, 633-1469 (3.2-08) | `main`, `PrettyMatrixPrint`, `do_file` (FS-1147, FS-1148, FS-1152, FS-1153), `__printTagsToFile` (FS-1150, FS-1151), `__reportWarp`; the program `mri_info` of `larmorx-freesurfer` | `src/mri_info/main.rs` |
| `mris_calc/mris_calc.cpp` 62-638, 1627-1824 (queue item 3.2-21, track D relay 50) | `e_operation`, `fn_mul` to `fn_dev`, `Gfn_sum`, `Gfn_prod`, the counts' and minima's statics, `operation_lookup`, `b_outCurvFile_write`; the operand order and NaNs of the official build's object code (its disassembly: `fn_pctdiff`'s `* 0.5`, `fn_bcor`'s `sign * -log10(p)`, the sums' `a + sum`) | `src/mris_calc/ops.rs` |
| `mris_calc/mris_calc.cpp` 56-60, 72-111, 221-278, 695-1626, 1826-2554, 2556-2628 (3.2-21) | `main`, `options_parse`, `options_print`, `version_print`, `synopsis_show`, `simpleSynopsis_show`, `verbosity_set`, `error_exit` and its callers, `xmalloc`, `output_init`, `fileType_find`, `fileIO_errorHander`, `fileRead`, `fileWrite`, `debuggingInfo_display`, `CURV_set`, `CURV_copy`, the label's `array_compressUsingLabelMask`, `primaryCurvs_backup`, `primaryCurvs_compress`, `label_initialize`, `array_expandUsingLabelMask`, `VOL_fileRead`, `VOL_fileWrite`, `CURV_fileRead`, `ascii_fileWrite`, `CURV_fileWrite`, `CURV_arrayProgress_print`, `CURV_process`, `PrintStatToFile`, `CURV_functionRunABC`, `CURV_functionRunAC` (FS-1119 to FS-1126); the program `mris_calc` of `larmorx-freesurfer` | `src/mris_calc/main.rs` |
| `mris_calc/mris_calc.help.xml` | the help text `synopsis_show` renders (FreeSurfer's file, copied unchanged) | `src/mris_calc/mris_calc.help.xml` |
| `mri_add_xform_to_header/mri_add_xform_to_header.cpp` 45-221 (queue item 3.2-10, track A relay 50) | `main` (FS-1154, FS-1155), `get_option`, `usage_exit`, `print_usage`; the program `mri_add_xform_to_header` of `larmorx-freesurfer` | `src/mri_add_xform_to_header/main.rs` |
| `mri_add_xform_to_header/mri_add_xform_to_header.help.xml` (3.2-10) | the help text, copied unchanged (`print_usage` renders it) | `src/mri_add_xform_to_header/mri_add_xform_to_header.help.xml` |
| `utils/mriio.cpp` 11852-11905 (3.2-10; decided for the program's crate: no other program on the default paths calls it) | `MRIwriteInfo` (FS-1156, FS-1157, FS-1158) | `src/mri_add_xform_to_header/write_info.rs` |
| `mri_convert/mri_make_uchar.cpp` 52-285 (queue item 3.2-22, track D relay 51) | `main` (FS-1127, FS-1129), `get_option` (FS-1128), `usage_exit` (its `printf` literals, copied), `MRIconvertToUchar` (FS-1130, FS-1131; the operand order and NaNs of the official build's object code: `255 * FIRST_PERCENTILE`, `x2 * m`, `val * m + b`, `(-b) / m`); `include/mrinorm.h` `DEFAULT_DESIRED_WHITE_MATTER_VALUE`; `utils/transform.cpp` `LTAtransformPoint` (1496-1503, inline: its static matrix kept by the caller); the program `mri_make_uchar` of `larmorx-freesurfer` | `src/mri_make_uchar/main.rs` |
| `mri_mask/mri_mask.cpp` 89-655 (queue item 3.2-26, track D relays 51 and 52) | `main` (FS-1133, FS-1134, FS-1135), `usage`, `print_version`, `get_option` (FS-1132; its option names in the order it compares them: the transform's `-invert` never reached); `include/cma.h`'s labels `-samseg` clears; the program `mri_mask` of `larmorx-freesurfer` | `src/mri_mask/main.rs` |
| `mri_mask/mri_mask.help.xml` (3.2-26) | the help text `usage` renders (FreeSurfer's file, copied unchanged) | `src/mri_mask/mri_mask.help.xml` |
| `mri_cc/mri_cc.cpp` 162-762, 1432-1555 (queue item 3.2-27, track D relays 53 and 54) | `main` (FS-1204; FS-1213, FS-1214; FS-1215 at the slab), `print_usage`, `get_option` (FS-1203, FS-1211, FS-1212); the program `mri_cc` of `larmorx-freesurfer` | `src/mri_cc/main.rs` |
| `mri_cc/mri_cc.cpp` 115-160, 288-436, 758-1431 (3.2-27, relay 54) | `findMinSize`, `main`'s white-matter path (`-a 0`; FS-1205, FS-1210), `find_corpus_callosum`, `find_cc_slice` (FS-1206, FS-1207), `remove_fornix` (FS-1208, FS-1209), `edge_detection`; `include/mri.h`'s fill labels and `WM_MIN_VAL`, `include/mrinorm.h`'s `DEFAULT_DESIRED_WHITE_MATTER_VALUE` | `src/mri_cc/wm.rs` |
| `mri_cc/mri_cc.cpp` 1557-2662 (3.2-27, relay 53) | `find_cc_with_aseg` (FS-1201; FS-1215 at the slab, relay 54), `cc_cutting_plane_correct` (its debug part), `remove_fornix_new` (FS-1202), `find_voxels_close_to_both_hemis` (the window as masks widened along each axis: the same voxels); `include/cma.h`'s callosum labels, `include/macros.h` `RADIANS`, `DEGREES`, `ISINT` | `src/mri_cc/aseg.rs` |
| `mri_cc/mri_cc.help.xml` (3.2-27) | the help text `print_usage` renders (FreeSurfer's file, copied unchanged) | `src/mri_cc/mri_cc.help.xml` |
| `mri_segment/mri_segment.cpp` 1-703, 1572-1579 (queue item 3.2-31, track D relay 56) | `main` (the default and `-seg` paths; FS-1221 to FS-1224, FS-1226, FS-1230 to FS-1232), `get_option` (FS-1219, FS-1220, FS-1229; the defaults' refusal of `-polvwsize` and `-polvlen` values, FS-1216 to FS-1218), `usage_exit`; `include/mrinorm.h`'s `WM_MEAN`, `include/mri.h`'s scan types and edit values; the program `mri_segment` of `larmorx-freesurfer` | `src/mri_segment/main.rs` |
| `mri_segment/mri_segment.cpp` 706-1275 (3.2-31, relay 56) | `MRIremoveWrongDirection`, `MRIfillBasalGanglia` (FS-1228), `MRIfilterMorphology`, `MRIremove1dStructures`, `is_diagonal`, `MRIfillVentricles` (FS-1227, FS-1228), `MRIrecoverBrightWhite`; `include/mri.h`'s `DIAGONAL_FILL`, `BASAL_GANGLIA_FILL`, `VENTRICLE_FILL` | `src/mri_segment/local.rs` |
| `mri_segment/mri_segment.help.xml` (3.2-31) | the help text `usage_exit` renders (FreeSurfer's file, copied unchanged) | `src/mri_segment/mri_segment.help.xml` |
| `mri_edit_wm_with_aseg/mri_edit_wm_with_aseg.cpp` 104-438 (queue item 3.2-32, track D relay 57) | `main` (FS-1240), `get_option` (FS-1238, FS-1239), `usage_exit`; `include/mri.h`'s `WM_EDITED_ON_VAL`, `WM_EDITED_OFF_VAL`; the program `mri_edit_wm_with_aseg` of `larmorx-freesurfer` | `src/mri_edit_wm_with_aseg/main.rs` |
| `mri_edit_wm_with_aseg.cpp` 440-2103 (3.2-32, relay 57) | `edit_segmentation` (FS-1236, FS-1237; its last pass reads only and is not run; the unknown windows' counts from per-row column counts, the same counts) | `src/mri_edit_wm_with_aseg/edit.rs` |
| `mri_edit_wm_with_aseg.cpp` 2305-2890, 2981-3163 (3.2-32, relay 57) | `remove_paths_to_cortex` (FS-1234, kept), `remove_anterior_and_superior_amygdala`, `remove_lateral_and_anterior_hippocampus` (changes nothing: not run), `remove_medial_voxels`, `remove_unknown_voxels`, `remove_gray_matter_voxels` | `src/mri_edit_wm_with_aseg/paths.rs` |
| `mri_edit_wm_with_aseg.cpp` 2104-2134, 2182-2304, 2891-2980, 3164-3259 (3.2-32, relay 57) | `neighborLabel`, `distance_to_label`, `distance_to_nonzero`, `distance_to_zero`, `MRInonfilledInNbhd`, `medial_edge_of_hippocampus`, `anterior_edge_of_amygdala`, `distance_to_superior_edge`, `distance_to_lateral_edge`, `distance_to_inferior_edge`, `distance_to_anterior_edge`, `spackle_wm_superior_to_mtl`, `KeepHAILVCP` (relay 61: its OpenMP loop on the run's threads, runs of whole slices where the segmentation shares the white matter's extent and nothing is noted, else one thread in FreeSurfer's order); `include/mri.h`'s `AUTO_FILL`, `WM_MIN_VAL`; FreeSurfer's byte pointers (`MRIvox`) on any type (FS-1236 outside the volume) | `src/mri_edit_wm_with_aseg/local.rs` |
| `mri_edit_wm_with_aseg/mri_edit_wm_with_aseg.help.xml` (3.2-32) | the help text `usage_exit` renders (FreeSurfer's file, copied unchanged) | `src/mri_edit_wm_with_aseg/mri_edit_wm_with_aseg.help.xml` |
| `mri_mc/mri_pretess.cpp` 1049-1329 (queue item 3.2-33, track D relay 58) | `main` (FS-1282, FS-1283, FS-1284, FS-1285; the branch that would keep a non-byte segmentation's type is unreachable and not ported), `get_option` (FS-1281; `StrUpper` of the option in the arguments), `print_help`; `include/mri.h`'s `WM_MIN_VAL`, `WM_EDITED_ON_VAL`, `WM_EDITED_OFF_VAL`, `PRETESS_FILL`; the program `mri_pretess` of `larmorx-freesurfer` | `src/mri_pretess/main.rs` |
| `mri_pretess.cpp` 55-1047, 1339-1413 (3.2-33, relay 58) | `mriRemoveEdgeConfiguration`, `mriRemoveCornerConfiguration`, `mriRemoveBackgroundCornerConfiguration` (FS-1286, kept), each family of loops written once with its directions as data (the same bounds, reads and writes in the same order), `MRIaddEdgeVoxel` | `src/mri_pretess/tess.rs` |
| `mri_mc/mri_pretess.help.xml` (3.2-33) | the help text `print_help` renders (FreeSurfer's file, copied unchanged) | `src/mri_pretess/mri_pretess.help.xml` |
| `mri_fill/mri_fill.cpp` 106-120, 199-1946 (queue item 3.2-34, track D relay 58) | `mriRemoveEdgeConfiguration`, `mriRemoveCornerConfiguration`, `mriRemoveBackgroundCornerConfiguration` with the forbidden label (FS-1286, FS-1289, kept), `mri_topofix` (FS-1287, FS-1288; FS-1290 kept), `findMinSize`, `verifyLRSplit` | `src/mri_fill/topofix.rs` |
| `mri_fill.cpp` 1996-3361, 3505-3840 (3.2-35 and 3.2-37, relay 59) | `main` (the labels saved and restored, the Talairach header and transform, the callosum's and the pons' searches and cuts, the seeds, both fills, `-atlas` (relay 8 of track G, below), `-topofix`, `-auto-man`, `-ctab`, the write, the split's check; FS-1292, FS-1298, FS-1299, FS-1301), `get_option` (every option; `-pointset`), `print_version`, `print_help`; the program `mri_fill` of `larmorx-freesurfer` | `src/mri_fill/main.rs` |
| `mri_fill.cpp` 3848-5126, 6267-6460, 6698-6727 (3.2-36, relay 59) | `find_cutting_plane` (FS-1293, FS-1295), `find_slice_center`, `find_corpus_callosum`, `find_pons` (FS-1294 kept), `find_cc_slice`, `neighbors_on`, `extend_to_lateral_borders`, `find_cc_seed_with_segmentation`, `find_rh_seed_point`, `mri_erase_nonmidline_voxels`, `MRIreplaceCCwithWM` | `src/mri_fill/planes.rs` |
| `mri_fill.cpp` 3363-3498, 5160-5501, 5858-6183, 6463-6697 (3.2-36, relay 59) | `fill_brain`, `fill_holes`, `MRIfillVolume` (FS-1302), `mriFindBoundingBox`, `MRIcombineHemispheres`, `MRIfillDegenerateLocations`, `fillDiagonals`, `is_diagonal`, `count_voxel_diagonals`, `count_diagonals` (FS-1297 kept), `fill_with_aseg`; FS-1296 (a loop that never ends detected by its state coming back) | `src/mri_fill/hemi.rs` |
| `include/mri.h`'s `MRIvox`, the index tables; `WM_MIN_VAL`, `WM_EDITED_ON_VAL`, `WM_EDITED_OFF_VAL`, `MRI_LEFT_HEMISPHERE`, `MRI_RIGHT_HEMISPHERE`, the fill labels; `include/mrinorm.h`'s `DEFAULT_DESIRED_WHITE_MATTER_VALUE` (relay 59) | the voxel accesses outside the volumes (FS-1291, FS-1300) | `src/mri_fill/local.rs` |
| `mri_fill.cpp` 3117-3227, 5503-5857 (3.2-37, relay 8 of track G) | `-atlas`: `main`'s part, `mriReadConditionalProbabilities`, `mriReadBinaryProbabilities`, `MRIfillVentricle` (its passes over the voxels not met yet, the same counts); FS-2070 to FS-2073 | `src/mri_fill/atlas.rs` |
| `mri_fill/mri_fill.help.xml` (3.2-37) | the help text `print_help` renders (FreeSurfer's file, copied unchanged) | `src/mri_fill/mri_fill.help.xml` |
| `mri_fwhm/mri_fwhm.cpp` 1-1658 (relay 8 of track G) | the whole program: `main`, `parse_commandline`, `check_options`, `dump_options`, the usage and help texts, `MRIbinarize2`, `EvalFWHM`, `MRImaskedGaussianSmoothTo`, `getybest`, `fMRIspatialFWHMMean`; `utils/mriset.cpp` `MRImaskInvert` (2527-2552); FS-2074 to FS-2079, FS-2230 to FS-2232 | `src/mri_fwhm/` |
| `lta_convert/lta_convert.cpp` 116-1441 (queue item 3.2-09, track A relay 51) | `main` (FS-1164, FS-1168, FS-1169), `parseNextCommand` (FS-1159, FS-1160), `parseCommandLine` (FS-1170), `printUsage`; the program `lta_convert` of `larmorx-freesurfer` | `src/lta_convert/main.rs` |
| `lta_convert/lta_convert.cpp` 196-921 (3.2-09) | `shallowCopyLTA`, `readLTA`, `readFSL`, `readMNI`, `readREG`, `readNIFTYREG`, `readITK`, `readVOX`, `writeFSL`, `writeMNI`, `writeREG`, `writeNIFTYREG`, `writeITK`, `writeVOX` (FS-1161 to FS-1165) | `src/lta_convert/formats.rs` |
| `lta_convert/lta_convert.cpp` 116-193, `utils/transform.cpp` 5665-5794 (3.2-09; `conformGeom` decided for the program's crate: no other program on the default paths calls it) | `upsampleGeom`, `downsampleGeom` (FS-1166), `conformGeom` (FS-1167) | `src/lta_convert/geom.rs` |
| libstdc++'s `std::ifstream` `>>` (`float`, words), `peek`, `getline` and `std::ofstream` `<<` with `precision` in the "C" locale (behaviour as C++ defines it and as measured on the official program; no library code) | the program's NiftyReg, ITK and voxel-space text | `src/lta_convert/cxx.rs` |
| `lta_convert/lta_convert.help.xml` (3.2-09) | the help text, copied unchanged (`printUsage` renders it) | `src/lta_convert/lta_convert.help.xml` |
| `mri_concatenate_lta/mri_concatenate_lta.cpp` 41-747 (queue item N-07, track A relay 84) | `main` (FS-2086, FS-2087, FS-2089), `usage`, `get_option` (FS-2090), `ltaMNIwrite` (its own, `%f`; FS-2088); its own `ltaMNIreadEx` is the library's but for the size of its buffers: fs.volume's is called; the program `mri_concatenate_lta` of `larmorx-freesurfer` | `src/mri_concatenate_lta/main.rs` |
| `mri_map_cpdat/mri_map_cpdat.cpp` 30-256 (queue item 3.7-20, track A relay 84) | `main` (FS-2088), `get_option`, `usage_exit`, `LTAloadTalairachXFM`, `LTAloadTalairachXFMInv`; the program `mri_map_cpdat` | `src/mri_map_cpdat/main.rs` |
| `utils/ctrpoints.cpp` 182-243, 285-476 (3.7-20; no other program on the ported paths calls them) | `MRImapControlPoints`, `ControlPointsApplyMatrix`, `ControlPoints2TalMatrix`, `GetTalControlPoints` (FS-2092), `GetTalControlPointsSFile` (FS-2091) | `src/mri_map_cpdat/points.rs` |
| `mri_fuse_segmentations/mri_fuse_segmentations.cpp` 41-412 (queue item 3.7-18, track A relay 84) | `main` (FS-2088, FS-2093), `parseCommand`, `parseList`, `readMriOrError`, `warpReplace`; `MRIfuseSegmentations` (FS-2094, FS-2095; the vote row by row, the corpus callosum's second pass over the voxels found, in FreeSurfer's order); the program `mri_fuse_segmentations` | `src/mri_fuse_segmentations/main.rs`, `fuse.rs` |
| `mri_fuse_segmentations/mri_fuse_segmentations.help.xml` (3.7-18) | the help text `printUsage` renders (FreeSurfer's file, copied unchanged) | `src/mri_fuse_segmentations/mri_fuse_segmentations.help.xml` |
| `mri_compile_edits/mri_compile_edits.cpp` 44-431; `utils/mriset.cpp` 73-99, 3822-3879 (queue item 3.7-19, track A relay 84) | `main` (FS-2088, FS-2091), `get_option` (FS-2090), `usage_exit`; `MRIcheckVolDims`, `MRIsetDifferentVoxelsWithValue`, `MRIsetVoxelsWithValue`; the program `mri_compile_edits` | `src/mri_compile_edits/main.rs` |
| `mri_diff/mri_diff.cpp` 187-690, 825-855, 856-890, 1052-1325 (queue item N-09, track A relay 84) | `main` (FS-2088, FS-2098, FS-2100), `dump_options`, `print_version`, `check_options`, `diff_mgh_morph` (FS-2101), `diff_colortable`; the program `mri_diff` | `src/mri_diff/main.rs`, `voxels.rs`, `morphs.rs` |
| `mri_diff/mri_diff.cpp` 692-824, 891-1050 (N-09) | `parse_commandline` (FS-2102); `print_usage`'s and `print_help`'s texts (their `printf` literals, taken out by a script) | `src/mri_diff/options.rs`, `usage.txt`, `help.txt` |
| `io/fs_temp_file.cpp` 13-31 (queue item 3.2-11, track A relay 52) | `main` (FS-1171); the program `fs_temp_file` of `larmorx-freesurfer` (on `fs.core`'s `ArgumentParser` and `makeTempFile`) | `src/fs_temp_file/main.rs` |
| `io/fs_temp_file.help.xml` (3.2-11) | the help text, copied unchanged (`ArgumentParser`'s help renders it) | `src/fs_temp_file/fs_temp_file.help.xml` |
| `scripts/getfullpath` 21-42 (queue item 3.2-12, track A relay 52) | the script (FS-1173 to FS-1176): the default by the name as given, `reproduce` as tcsh runs it; the program `getfullpath` of `larmorx-freesurfer` | `src/getfullpath/main.rs` |
| tcsh 6.21.00 (Ubuntu 22.04's build) and GNU coreutils 8.32's `dirname`, `basename`, `pwd`: behaviour measured on the official script and test scripts (no tcsh or coreutils code) | the word splitting, braces, `~`, `=N`, patterns, command substitution, `echo`, the options and messages the scripts meet | `src/csh.rs` |
| `scripts/seg2cc` (queue item 3.2-28, track A relay 58) | the script (FS-1274 to FS-1280): its options, checks, both paths (the conformed segmentation's `mri_cc`; the conformation, `mri_cc -norm`, the mapping back and the five merges), messages and log; the program `seg2cc` of `larmorx-freesurfer`; the help's text after `BEGINHELP` copied unchanged (`src/seg2cc/help.txt`) | `src/seg2cc/` |
| `scripts/mergeseg` (queue item 3.2-29, track A relay 58) | the script (FS-1274, FS-1277, FS-1278, FS-1341): the merge's steps, options and messages; the program `mergeseg`; its help's text copied unchanged | `src/mergeseg/` |
| `scripts/fscalc` and `scripts/fname2ext` (queue item 3.5-29, brought into this crate because mergeseg runs it; track A relay 58) | the script: inputs and operations, options, messages; the extension test of `fname2ext`; the program `fscalc` (a first input that is a number through `mri_volsynth`, since track F's relay 5); its help's text copied unchanged | `src/fscalc/` |
| `scripts/mri_nu_correct.mni` and `scripts/mri_nu_correct.mni.help.xml` (queue item 3.2-23, track A relay 62) | the script (FS-1343, FS-1344; FS-1277, FS-1278): its options, checks, N4's command, the mean rescale, the conversion back and the unsigned-char step, MNI's N3 branch as where `nu_correct` is not installed, messages and log; the program `mri_nu_correct.mni` of `larmorx-freesurfer`; the help file copied unchanged (`src/mri_nu_correct/mri_nu_correct.mni.help.xml`, rendered by fs.core's `fsPrintHelp`); `bc -l`'s ratio of the two means as GNU bc 1.07.1 prints it, measured (no bc code: `src/mri_nu_correct/bc.rs`) | `src/mri_nu_correct/` |
| `scripts/UpdateNeeded`, `scripts/fsr-checkxopts`, `scripts/fs_time`, `io/fs_temp_dir.cpp` (track A relay 58) | what these helpers print and decide for the three scripts (UpdateNeeded's answer, fsr-checkxopts's check and messages, fs_time's lines, fs_temp_dir's folder through fs.core's `make_temp_dir`); with tcsh 6.21.00, GNU coreutils 8.32 (`date`, `uname -a`, `mkdir -p`, `rm`, `cat`, `printf`, `bc -l`), GNU time 1.9 and procps 3.3.17's behaviour measured on the official scripts and test scripts (no tcsh, coreutils, time or procps code); relay 62: a program's two streams in one pipe (`|&`: the C library's buffer of standard output, `std::cerr`'s flush), tcsh's lines for a signal, `which`, `mv`, `rm -r`, `mkdir -p`'s `File exists` | `src/script.rs` |
| `mri_robust_register/mri_robust_register.cpp` 71-142, 592-1360, 1424-1827, 1838-2370 (queue item 3.2-13, track C relay 44) | `Parameters`, `main` (FS-1071), `printUsage`, `initRegistration` (FS-1072), `parseNextCommand` (FS-1070), `parseCommandLine`; the robust cost's path, with the entropy images (`--cost ROBENT`, relay 45: fs.robust's `entropy.rs`, FS-1074) ; the Powell registration of `LS`, `NCC`, `TB`, `LNCC`, `SAD` (relay 46: fs.robust's `powell.rs`; `MI`, `NMI`, `ECC`, `SCR`, `SB`, relay 47; the Powell half-way outputs, FS-1075, and `--test`, fs.robust's `testmode.rs`, relay 48; `--debug`, relay 49: the library's intermediate images and key presses (fs.robust's `debug.rs`), `main`'s means of the half-way images (1037-1090, 1093-1127, `CostFunctions.h`'s `MRIiterator` 192-380; FS-1079) and its `tkmedit` lines (1156-1164)); the program `mri_robust_register` of `larmorx-freesurfer` | `src/mri_robust_register/main.rs`, `options.rs` |
| `mri_robust_register/MyMRI.cpp` 580-612 (3.2-13) | `MyMRI::setTypeUCHAR`, `MyMRI::setMaxOutsideVal` | `src/mri_robust_register/main.rs` |
| `mri_robust_register/mri_robust_register.help.xml` (3.2-13) | the help text, copied unchanged (`printUsage` renders it) | `src/mri_robust_register/mri_robust_register.help.xml` |
| `mri_robust_register/mri_robust_template.cpp` 82-133, 135-404, 406-954 (queue item 3.2-14, track C relay 50) | `Parameters` and their defaults, `getRandomNumber` (FS-1083; glibc's `srand`/`rand` as the main package's `larmorx_core::glibc_random`, the clean room of `specs/glibc-random.md`), `main` (FS-1096, FS-1097, FS-1098), `printUsage`, `parseNextCommand` (FS-1080), `parseCommandLine`; the program `mri_robust_template` of `larmorx-freesurfer` | `src/mri_robust_template/main.rs`, `options.rs` |
| `mri_robust_register/MultiRegistration.cpp` 53-1024 (but `halfWayTemplate` 879-1022, no caller), 1024-2269, `MultiRegistration.h` (3.2-14) | `MultiRegistration`: `clear`, `getSeed` (FS-1082), `loadMovables` (FS-1084, FS-1085, FS-1086), `loadLTAs` (FS-1087, FS-1088, FS-1089), `loadIntensities`, `initRegistration`, `mapAndAverageMov` (FS-1093), `averageConformSet` (FS-1091), `computeTemplate` (FS-1094), `getAverageCosines`, `createTemplateGeo`, `initialXforms` (FS-1081, FS-1092; the affine mean space's `MyMatrix::GeometricMean` not yet: 3.2-15), `normalizeIntensities`, the writers (`writeMean`, `writeConformMean`, `writeLTAs`, `writeMapMovHdr`, `writeWarps` FS-1090, `writeIntensities`, `writeWeights`), `averageSet` (FS-1095), `initialAverageSet`, `printParams`, `setSampleType`; `initialXforms`' registrations and `averageSet`'s median on the run's threads as FreeSurfer's OpenMP loops (relay 54: each registration with its own copy of the state, its lines and notices given in the one-thread order); `MyMRI::MRIvoxelXformToRasXform` (`MyMRI.cpp` 516-538) and `MyMatrix::AffineTransDistSq`'s `MATRIX` overload (`MyMatrix.cpp` 2498-2553) as they use them | `src/mri_robust_template/multireg.rs` |
| `mri_robust_register/mri_robust_template.help.xml` (3.2-14) | the help text, copied unchanged (`printUsage` renders it) | `src/mri_robust_template/mri_robust_template.help.xml` |
| `mri_coreg/mri_coreg.cpp` 193-555, 557-1160 (queue item 3.2-17, track C relay 52) | `main`, `parse_commandline` (FS-1313, FS-1314) with its stand-alone options `--mat2par`, `--mat2par-vox`, `--mat2rot`, `--par2mat` (FS-1316), `--lrrev` (FS-1318), `--rms` (FS-1316, FS-1317), `--landmarks`, `--landmarks-2d` (`utils/transform.cpp`'s `RegLandmarks`: `ReadCoords` 5424-5438, `ComputeLTA` 5439-5474, `ComputeReg` 5475-5512, `ComputeReg2D` 5513-5554, `ReadSTVPairFile` 5565-5596 FS-1326, `ReadJsonPair` 5597-5625, `Coords2PointSet` 5646-5662; FS-1327), `--init-reg`, `usage_exit`, `print_usage`, `print_help`, `print_version`, `check_options` (FS-1315), `dump_options` (FS-1322, FS-1323, FS-1324, FS-1325 in `main`); the program `mri_coreg` of `larmorx-freesurfer` | `src/mri_coreg/main.rs`, `options.rs`, `standalone.rs` |
| `mri_coreg/mri_coreg.cpp` 1162-2149 (3.2-17) | `COREGvolIndex`, `COREGsamp` (FS-1321), `COREGhist` (its 32 chunks on the run's threads, summed in chunk order; FS-1323), `MRIrescaleToUChar`, `MRItoUCharVect`, `MRIgetVoxelToVoxelXformBase`, `conv1d`, `conv1dmat`, `NMICost`, `COREGoptSchema2MatrixPar`, `COREGmatrixPar2OptSchema`, `COREGcost`, `COREGcostPowell`, `COREGMinPowell`, `COREGpreproc`, `COREGfwhm`, `MRIgetPercentile` (FS-1320; `qsort` as larmorx-core's `glibc_qsort`, the clean room of `specs/glibc-qsort.md`), `COREGprint`, `MRIconformNoScale`, `COREGoptBruteForce` (FS-1319); `utils/randomfields.cpp` `RFsynth` (165-187) and `RFdrawVal` (348-379) for the uniform field (`sc_ran_flat` and RANLUX389 as larmorx-core's `ranlux`, the clean room of `specs/ranlux.md`) | `src/mri_coreg/coreg.rs` |
| `AntsN4BiasFieldCorrectionFs/AntsN4BiasFieldCorrectionFs.cpp` 32-302 (queue item 3.2-18, track C relay 53) and `utils/mri.cpp` `MRI::toITKImage` 17783-17826, `MRI::loadITKImage` 17832-17855 | `main` (the argument parser's configuration, `--rescale` and `--rescale-only`, `-e` and its message (FS-1332), `-d`, the zero replacement with `srand48(53)`, the mask's binarisation, ITK's shrink, N4, `BSplineControlPointImageFilter`, `ExpImageFilter`, `DivideImageFilter` and `ExtractImageFilter` as larmorx-image computes them (ITK's exceptions: FS-1330; ITK's ANTS-40 kept in both modes, FS-1335, with the Rust interface's opt-in `N4Settings::correct_zeros`), the output's type, the remask, the rescale; FS-1328, FS-1331); the converters; the program `AntsN4BiasFieldCorrectionFs` of `larmorx-freesurfer`; the help `AntsN4BiasFieldCorrectionFs.help.xml` copied | `src/ants_n4/main.rs`, `itk.rs`, `AntsN4BiasFieldCorrectionFs.help.xml` |
| `AntsDenoiseImageFs/AntsDenoiseImageFs.cpp` 27-97 (queue item 3.2-30, track C relay 53) | `main` (the parser, each frame through `toITKImage`, the adaptive non-local means filter as larmorx-image computes it with FreeSurfer's settings, `loadITKImage`, `MRIwrite`; FS-1333, FS-1334); the program `AntsDenoiseImageFs`; the help `AntsDenoiseImageFs.help.xml` copied. FreeSurfer's copies of `itkAdaptiveNonLocalMeansDenoisingImageFilter`, `itkNonLocalPatchBasedImageFilter` and `itkVarianceImageFilter` (Apache-2.0, ITK's) are not translated here: larmorx-image's port of AdaptiveDenoising 24825c8 gives their bits | `src/ants_denoise/main.rs`, `AntsDenoiseImageFs.help.xml` |
| `mri_vol2vol/mri_vol2vol.cpp` 492-638, 1316-1693, 2148-2420 (queue item 3.2-38, part 1; track A relay 53) | the file statics (`Options`), `parse_commandline` (`--spm-warp`, `--gcam`/`--gcam0`, `--map-point`: their work in `standalone.rs`, part 2), `check_options` (FS-1177, FS-1178, FS-1180, FS-1183), `dump_options`, `print_version`, `argnerr`, `singledash`, `istringnmatch`, `LoadRtal`, `LoadRfsl` | `src/mri_vol2vol/options.rs` |
| `mri_vol2vol/mri_vol2vol.cpp` 1695-2145 (3.2-38) | `print_usage`'s and `print_help`'s texts (their `printf` literals, unescaped) | `src/mri_vol2vol/usage.txt`, `help.txt` |
| `mri_vol2vol/mri_vol2vol.cpp` 640-1310 (3.2-38, part 1; part 2, track A relay 54: the morphs, `--filter`, `--disp`, `--cost`) | `main` (FS-1178, FS-1179, FS-1181, FS-1182; FS-1186, FS-1187, FS-1191, FS-1193) | `src/mri_vol2vol/main.rs` |
| `mri_vol2vol/mri_vol2vol.cpp` 1570-1683 (3.2-38 part 2, relay 54) | `parse_commandline`'s `--spm-warp`, `--gcam`/`--gcam0` and `--map-point` bodies (FS-1184) | `src/mri_vol2vol/standalone.rs` |
| `mri_vol2vol/mri_vol2vol.cpp` 2413-2655, 2660-2841 (3.2-38 part 2, relay 54) | `MRIvol2volGCAM` (FS-1188, FS-1189; FS-482, FS-930, FS-931), `MRIvol2volGCAM0` (FS-1190) | `src/mri_vol2vol/gcam.rs` |
| `mri_concat/mri_concat.cpp` 61-136, 778-1371 (queue item 3.2-39, track A relay 55) | the file statics (`Options`), `parse_commandline` (FS-1194 to FS-1198, FS-1247: the list files' table and buffer, `--zconcat`), `usage_exit`, `print_usage`, `print_help`, `print_version`, `argnerr`, `check_options` | `src/mri_concat/options.rs` |
| `mri_concat/mri_concat.cpp` 139-772, 1373-1394, 1471-1497 (3.2-39) | `main` (FS-1200, FS-1241 to FS-1246, FS-1248), `GroupedMeanMatrix`, `MRIfirstNonZero`; `MRImultiplyConst`, `MRIaddConst`, `MRIsqrt` and `fMRIcumSum` in place (`utils/mri2.cpp`, `fmriutils.cpp`: the loops of fs.volume's and fs.filter's functions with their source as their destination, without the copy); the program `mri_concat` of `larmorx-freesurfer` | `src/mri_concat/main.rs` |
| `mri_label2vol/mri_label2vol.cpp` 55-138, 553-1254 (queue item 3.2-40 part 1, track A relay 56) | the file statics (`Options`), `parse_commandline` (FS-1259: the table of 100 labels), `check_options`, `dump_options`, `usage_exit`, `print_usage`, `print_help` (the texts in `usage.txt`, `help.txt`), `print_version`, `argnerr`, `singledash`, `checkhemi`, `get_proj_type_id` | `src/mri_label2vol/options.rs` |
| `mri_label2vol/mri_label2vol.cpp` 145-549, 731-778, 1259-1328 (3.2-40; part 2, `--new-aseg2vol` 294-307 and `--fill-ribbon` 312-363, track A relay 57) | `main` (FS-1254 to FS-1258, FS-1260 to FS-1262, FS-1272, FS-1273), the `--defects` branch of `parse_commandline` (FS-1251 to FS-1253), `get_crs`, `is_surface_label`, `load_annotation`; `MRImultiplyConst` (`utils/mri2.cpp` 1866-1888) as a new `float` volume; the program `mri_label2vol` of `larmorx-freesurfer` | `src/mri_label2vol/main.rs` |
| `utils/resample.cpp` 2041-2343, 2385-2441, 1642-1798 and `mri_label2vol/mri_label2vol.cpp` 1365-1389 (3.2-40 part 2, track A relay 57; taken for the program until `mri_gtmpvc` or `mri_surf2vol` needs them) | `MRIseg2SegPVF` as the program calls it (no mask, a new output; its caches made at its one call, its loop on one thread: FS-1263, FS-1266, FS-1267), `VOXsegPVF2Seg` (FS-1264, FS-1265), `MRIsurf2VolOpt` for one surface and one overlay (FS-1270, FS-1271), the program's `MRIsurfaceLabel2VolOpt` (FS-1268, FS-1269); relay 59, speed only (the same outputs): the surface hash's vertex positions taken once, the 4 x 4 products' rows read once, the voxels read through fs.mri's `FrameReader`, `MRIsurf2VolOpt`'s writes of 0 into its fresh volume left out; relay 60, `MRIseg2SegPVF`'s loop on the program's threads (runs of columns, each thread's streams, notices, stored values and first error taken in column order: one thread's answer for any count, `tests/label2vol_threads.rs`); relay 61, speed only: a first pass in the order that reads the segmentation along its rows (kept when it printed and noted nothing new, else FreeSurfer's order again), the label-to-frame table, the segmentation's plain rows read directly, a voxel without samples not voted | `src/mri_label2vol/resample.rs` |
| `utils/mrisutils.cpp` 957-981, `utils/resample.cpp` 626-634 and 659-665, `utils/annotation.cpp` 318-367 (3.2-40, taken for the program until a later one needs them) | `MRISloadSurfSubject`, `ProjNormFracThick`, `ProjNormDist`, `annotation2label` | `src/mri_label2vol/surface.rs` |
| `mri_volsynth/mri_volsynth.cpp`, `utils/ctrpoints.cpp` 249 (`ControlPoints2Vox`), `utils/mriio.cpp` 11919 (`MRIwriteAnyFormat` without a surface) (no queue item: `fscalc` runs it; track F relay 5) | the program `mri_volsynth`, whole; its usage and help copied unchanged | `src/mri_volsynth/` |
| (no FreeSurfer code) | moved here from `larmorx-freesurfer-cortex` by track F's relay 5, for `mri_volsynth`: numbers as `sscanf` reads them, what the programs share around `main`, the standard output with what a crash leaves of it | `src/cmdline.rs`, `src/program.rs`, `src/stdout.rs` |

Third-party code: none in `mri_normalize.cpp` (FreeSurfer's own file, MGH's notice). Its library
calls are the other crates' (`larmorx-freesurfer-filter`'s normalisation, `-volume`, `-surf`,
`-gca`; `GCAsourceVoxelToPrior` added to `larmorx-freesurfer-gca` for `-atlas`).

Third-party code: none in `csv.h`, `stats.cpp`, `fsgdf.cpp` and `mri_convert.cpp` (FreeSurfer's own, MGH's notice; `csv.h` carries no notice
and is FreeSurfer's). Their library calls are the other crates' (`larmorx-freesurfer-io`'s TSV
reader, file names, format identification and `MRIwrite`; `-core`'s matrices, version and help;
`-volume`'s orientation check) and `larmorx-core`'s `strtod`/`strtof` (C's conversions, black box).

Third-party code: none in `mri_info.cpp` (FreeSurfer's own file, MGH's notice). Its library calls are
the other crates' (`larmorx-freesurfer-io`'s format identification, header and volume reads, the tag
writer and the colour table's text; `-gca`'s morph reader and `cma_label_to_name`; `-mri`'s
geometry matrices and `vgprint`; `-volume`'s orientation, slice direction, conformed test,
tkregister matrices and histogram; `-core`'s matrices and version) and `larmorx-io`'s znzlib.

Third-party code: none in `lta_convert.cpp` (FreeSurfer's own, MGH's notice; Martin Reuter's) and
`conformGeom` (FreeSurfer's own). Their library calls are the other crates' (`larmorx-freesurfer-volume`'s
`LTAreadEx`, `LTAchangeType`, `LTAprint`, `LTAwrite`, the conformed sizes; `-io`'s `MRIreadHeader`;
`-mri`'s geometry; `-core`'s matrices, version and help; `-gca`'s readers behind the `.lta` reader).

Third-party code: none in `mri_add_xform_to_header.cpp` and `MRIwriteInfo` (FreeSurfer's own,
MGH's notice). Their library calls are the other crates' (`larmorx-freesurfer-io`'s file tests,
`MRIreadInfo`, `MRIread`, `MRIwrite` and FreeSurfer's `.xfm` reader on `larmorx_io::xfm`, MINC's
volume_io: MNI's notice; `-mri`'s transform matrices; `-volume`'s slice direction; `-core`'s
version, help and error messages).

Third-party code: none in `mri_label2vol.cpp` (FreeSurfer's own, MGH's notice; Douglas N. Greve's), `mrisutils.cpp`'s, `resample.cpp`'s (part 2's three functions included) and `annotation.cpp`'s functions above. Its library calls are the other crates' (`larmorx-freesurfer-io`'s `MRIread`, `MRIreadHeader`, `MRIwrite`, `MRIaddCommandLine`, `LabelRead`, `LabelAlloc`, `regio_read_register`, `TissueTypeSchema`, `CTABfindAnnotation`, `annotation_to_index`; `-surf`'s `MRISread`, `MRISreadCurvatureFile`, `MRISreadAnnotation`, `MRISlabel2Mask`, `MRISdefects2Seg`; `-volume`'s `MRIaseg2volMU`, `TransformRegDat2LTA`, `LTAread`, `LabelToSurfaceRAS`, `MRIconst`, `MRIchangeType`; `-mri`'s `MRItkRegMtx`, `MRIxfmCRS2XYZtkreg`, `MRIxfmCRS2XYZ`, `CTABdeepCopy`, `MRIallocSequence`, `MRIcopyHeader`, the voxel access; `-core`'s matrices, `getAllInfo` and the version options).

Third-party code: none in `mri_concat.cpp` (FreeSurfer's own, MGH's notice; Bruce Fischl's). Its
library calls are the other crates' (`larmorx-freesurfer-io`'s `MRIread`, `MRIreadHeader`,
`MRIwrite`, `CTABreadASCII`, `IDstemFromName`, `fio_basename`; `-filter`'s `fMRImatrixMultiply`,
`fMRIcovariance`, `fMRItemporalAR1`, `fMRIextractFrames`, `MRIvolMax`, `MRIvolMin`, `MRIconjunct`,
`MRIvolMaxIndex`, `MRIframeMean`, `MRIframeMedian`, `MRIframeSum`, `MRIframeNorm`,
`ASLinterpMatrix`, `fMRIspatialCorMatrix`; `-volume`'s `MRIzconcat`, `MRIabs`, `MRIpos`,
`MRIneg`, `MRIcloneBySpace`, `MRInormalizeFramesMean`, `MRInormalizeFramesFirst`, `MRIsort`,
`MRIvote`, `MRIframeBinarize`, `MRInMask`, `MRImask`, `MRIrms`, `MRIpca`, `WritePCAStats`; `-mri`'s
`MRIallocSequence`, `MRIcopyHeader`, `CTABdeepCopy`, the voxel accesses; `-core`'s matrices'
text files, `MatrixPrint`, the version options, `PrintRUsage`, `WriteRUsage`, the C-style
`sscanf`) and `larmorx-core`'s `log10` (`--max-bonfcor`: glibc's with `reproduce`).

Third-party code: none in `mri_vol2vol.cpp` (FreeSurfer's own, MGH's notice; Doug Greve's). Its
library calls are the other crates' (`larmorx-freesurfer-io`'s `MRIread`, `MRIreadHeader`,
`MRIwrite`, `regio_read_register`, `regio_write_register`, `regio_read_registermat`,
`regio_read_mincxfm`, `CTABreadASCII`, `fio_dirname`; `-volume`'s `MRIvol2Vol`,
`MRIvol2VolTLKernel`, `MRIvol2VolDelta`, `MRIvol2VolFill`, `MRIvol2VolVSM`, `TransformRegDat2LTA`,
`MRIcrop`, `MRIreverseSlices`, `MRIhalfCosBias`, `MRImultiplyConst`, `MRIsetVoxelToRasXform`,
`MRIangles2RotMat`, `DevolveXFM`, `MRIrandn`, `MRIbinarize`, the LTA reader, writer, inverse,
change of type and geometry; `-gca`'s `TransformLTA2RegDat`; `-filter`'s `MRIsoapBubble`; `-mri`'s
`MRItkRegMtx`, `MRIfsl2TkReg`, the voxel-to-RAS matrices, `MRIboundingBox`, `LTAalloc`; `-core`'s
matrices, version options, `PDFtodSeed`, `GetVmPeak`, `nint`) and `larmorx-core`'s `drand48`
(POSIX's definition).

## Changes from the originals

- `mri_coreg` (relay 52): `COREGhist`'s chunks keep only the bins they touch and are summed in
  chunk order (a bin left at 0 adds nothing); the smoothed joint histogram is kept column by column
  and the convolutions spread each non-zero bin's terms (zero bins skipped, a NaN sum redone with
  x86-64's NaN rules); `NMICost`'s `log2` of the bins no sample reached is taken once (the same
  number): every sum in FreeSurfer's order, the same bits. Standard output is kept as the C
  library buffers it (fs.core's `cstdout`): a crash's status with `reproduce` writes only what
  FreeSurfer's buffer had written out (the flushes of the source: the dither lines,
  `COREGpreproc`'s, each `#@#` and `#BF#` line, `nEvals`, `MatrixPrint`). `MRIconformNoScale`'s
  float volume, which FreeSurfer allocates and replaces unused, is not allocated. The time lines
  come from the clock (masked by the probe).

- Each function takes the volumes as `main` passes them: a control volume that is both a
  function's source and its destination is one `&mut Mri` (`main` never passes two).
- `remove_surface_outliers` and `remove_outliers_near_surface` do nothing (FreeSurfer's return at
  their start; the clone `remove_surface_outliers` makes first is never used).
- `main` (relay 47): its file statics are `Options`, `mrinorm.cpp`'s state (`NormState`), `mni` and
  `mri_not_control`, one struct (`Prog`) for the run; `Progname` is the name recon-all runs it by
  (`mri_normalize`); volumes FreeSurfer leaks are dropped when the C code stops using them (a
  lower peak: `MRIcopy`'s copy before `MRInormalize`, the bias field `-l` reads); the timer is the
  monotonic clock (fs.core's `Timer`). `MRIcombineDistanceTransforms(one, dist, dist)` (a source
  that is also the destination) is computed into a new volume of the same geometry, which holds
  the same values (it is voxel by voxel). FS-1017 (a step that gives no volume where FreeSurfer
  goes on with none, a crash: both modes end with an error).
- FS-1014 (the white-matter peak of an empty histogram: 0, as glibc's heap gives it), FS-1015 (a
  walk of `-T2`'s outlier removal past 10,000,000 steps ends the program), FS-1016 (an option
  short of its arguments: an error where FreeSurfer crashes; `(null)` where it reads the
  environment).
- `main`'s variables are one struct (`Options`), the unset ones `None` until an option sets them;
  the DICOM reader's globals the options set are kept in it (`DicomSettings`) until the DICOM
  reader is ported (queue item 3.7-14); `setenv`/`unsetenv` act on the program's environment
  table (`run::Environment`).
- `std::stof`'s `ERANGE` comes from fs.core's scanner on the characters `strtof` read (glibc's
  `strtof` and `%f` share the conversion).
- FS-948 (the item count's read past the line: the count kept, no notice), FS-949 and FS-950 (rule
  A), FS-1031 to FS-1042 (crashes and memory: both modes as `specs/mri_convert.md` says).
- The outline reader (relay 48): FS-1054 (a crash in an error message), FS-1055 (entry 5307's
  never-reset score: rule A, `reproduce` sums from 0 per slice as the official build does,
  observed), FS-1056 (writes outside a never-read array the official build leaves out), FS-1057
  (reads past the outline field), FS-1058 and FS-1059 (kept, rule D), FS-1060 (the inverted
  warning: rule A), FS-1141 to FS-1145 (memory, files, the fill's stack, the field's size);
  `docs/findings/freesurfer-convert.md` Part 4.
- Relay 47: `main`'s volumes are owned values (a step's result replaces the volume; FreeSurfer's
  `MRIfree`s are drops); its NULL checks follow FreeSurfer's, the unchecked ones FS-1052; the
  float arithmetic the output and messages show through fs.core's `sse` helpers (C's operand
  order, x86-64's NaNs), `x *= -1.0` as a sign flip (the object code's `xorps`);
  `applyGaussianFilter`'s constants as the official build has them (`logf(5)` folded,
  `docs/findings/freesurfer-convert.md` Part 3); `run` reads the process's standard error's
  access mode and tracks writes to it (`Globals::stderr`, the C library's `perror`); DICOM inputs
  wait for 3.7-14 (fs.io's not-ported message), outline inputs for relay 48.
- `mri_info` (relay 49): its file statics are `Options` (the input list a growable list: FS-1149);
  `fpout` is standard output or `--o`'s file (buffered, flushed on every exit, as `exit()` flushes
  it). A call FreeSurfer makes with a null pointer where it crashes (FS-1148 with `reproduce`,
  FS-1150, FS-1152) prints what FreeSurfer printed before the crash where that is defined, then an
  error, status 1. `--otags` with a file that cannot be created (FS-1151 with `reproduce`): the tag
  writer's own lines that do not depend on the file (`saving original ras2vox`, the colour table's
  `CTABwriteIntoBinary: fp was NULL`); its debug lines with `--diag-debug` (positions of a file that
  is not there, -1) are not printed. `MRIread` of a type given with `-it` (FS-1147's correction) is
  `MRIread` of `<name>@<type>`, its own way of naming a type.
- `mris_calc` (relay 50): the file statics are one struct (`Calc`), the arrays owned vectors (the
  C's frees are drops; `norm`'s two arrays FreeSurfer leaks are not kept); standard output is held
  until the C program flushes it, so that a crash or an abort in `reproduce` loses what
  FreeSurfer's buffer would (at most whole 4,096-byte blocks written); the elementwise loops run
  on one thread (FreeSurfer's only at ROMP's experimental level); the C library's `powf`,
  `atan2f`, `log10f`, `logf`, `pow`, `log10` through larmorx-core's `Libm` choice with glibc's NaNs
  in both modes, `fmodf` as glibc's measured results (`ops::fmodf_glibc`); `stat` and `strtof`'s
  `errno` modelled (the fatal errors print it); `atof`'s `ERANGE` from fs.core's scanner;
  `docs/findings/freesurfer-mris-calc.md`.
- `mri_make_uchar` (relay 51): standard output is held until the end (FreeSurfer's buffer, never
  flushed before), so that a crash in `reproduce` (FS-1127, FS-1128) loses what it would; the
  per-voxel `MRIvoxelToTalairach` of a coronal volume, whose point is never used, is called only
  while the geometry's matrices are not cached yet (its only other effect; an input that is not
  coronal calls it at every voxel in `reproduce` for its error); `docs/findings/
  freesurfer-mri-make-uchar.md`.
- `mri_mask` (relays 51 and 52): standard output passed on as the C library would write it (fs.core's `cstdout`), what a crash in `reproduce`
  keeps being the part before the last flush (an explicit one, or a message of the C++ error stream: `std::cerr`
  is tied to `std::cout`, fs.core's `StderrState::cxx_messages`) and the full 4,096-byte buffers after it;
  `-no-allow-diff-geom`'s `setenv` changes the run's own copy of the environment, which `MRImask` reads; the C's
  `(int)` of a voxel or of `-transfer`'s value is fs.core's `float_to_int` (FS-17 for NaN and out of range).
  FS-1133 (a `-BBEQ` region `NULL`, `REGIONprint(stdout, NULL)`), FS-1134 (`LTAreduce` `NULL`, then
  `lta->xforms[0]`), FS-1135 (`TransformApplyType` `NULL`: the rest of `main` without a mask modelled in
  `null_mask`, each later step's crash or message as the official's) by default an error with status 1;
  `docs/findings/freesurfer-mri-mask.md`.
- `mri_add_xform_to_header` (relay 50): the transform file is read with
  `input_transform_file_ex` (what C's `transform` argument holds after a failure, and `errno`),
  the volume keeping a partial transform as C's does; a transform never read gives no matrices
  (C's zeroed `General_transform`: type `LINEAR` with null pointers). FS-1154 and FS-1156 with
  `reproduce` print the C library's `*** buffer overflow detected ***: terminated` and end with
  status 134 (the official build's fortified copy aborts); standard output as written (C's buffer,
  lost at the abort when it is not a terminal, is not modelled).

Third-party code: none in `mri_robust_register.cpp` and its `MyMRI` pieces (Martin Reuter's,
MGH's notice). Their library calls are `larmorx-freesurfer-robust`'s (`RegRobust`, `MyMatrix`'s
conversions and polar decomposition, `MyMRI::MRIvalscale`), the other crates' (`-io`'s `MRIread`
and `MRIwrite`, `-gca`'s `TransformRead`, `-volume`'s LTA conversions, writer and resampling,
`MRImask`, change of type, `MRIlinearScale`, C++'s `>> double`; `-filter`'s `MRIsobel`; `-core`'s
version, help and errors) and `larmorx-core`'s VNL ports (`vnl_matlab_print` of a diagonal matrix
added for `Scale`, BSD-3-Clause (VXL)).

- `mri_robust_register` (relay 44): `Parameters` is `Options` (owned strings; the images are the
  values `initRegistration` returns); `RegPowell` is fs.robust's `RegRobust` with `powell` set
  (relay 46; its joint-histogram costs, `SB` and its half-way outputs end with "not ported yet"); the `--iscalein` file is read
  whole and C++'s `>> double` applied (a folder: nothing read, as libstdc++'s stream opens it), the
  `--iscaleout` file written whole (both as their streams write them; `errno` set from a failed
  open); FS-1070 and FS-1071 with `reproduce` print the C++ runtime's and the C library's lines and
  end with status 134 (standard output as flushed: each option's line is). The time taken comes
  from the clock (masked by the probe).

- `mri_vol2vol` (relay 53): its file statics are `Options` (owned strings; `R` an owned matrix:
  FreeSurfer's `R` points into the `--lta` array's matrix, and nothing reads the array's matrix
  after `R` changes); `in`/`mri_template` and `mov`/`targ` are one pair of volumes (FreeSurfer's two
  names point at the same two); the options' `setenv` calls change the program's own copy of the
  environment; the version options keep `argc` (`handle_version_option_whole`, FS-07); the noise
  seed's `unsigned long` is stored as an `int` (its low 32 bits); a `reproduce` abort (FS-1178)
  prints the C library's `*** buffer overflow detected ***: terminated` and ends with status 134,
  the crashes (FS-1179's division by 0: 136; FS-1180, FS-1181: 139) end with their statuses, the
  unflushed standard output FreeSurfer loses there not modelled (the probe counts those cases).
- Relay 60 of track D (speed and threads, the same outputs): track D's programs store the run's thread
  count in `Globals::threads` (`romp::run_threads` of `--n-threads`, else `OMP_NUM_THREADS`, else
  every logical CPU), which fs.filter's loops that FreeSurfer runs on OpenMP's threads use;
  `mri_normalize`'s outlier loop reads through frame readers (`MRImaxInLabelInRegion`'s cube too,
  fs.volume's function where a reader is missing) and its brain mask takes the transform's matrix
  once (fs.gca's `gca_template_point_to_prior`) with each prior node's answer kept; `mri_make_uchar`'s
  `MatrixMultiply` through fs.core's 4 x 4 product (`mul4x4_vec4`, the same `float` sums) and its
  input's voxels through the frame reader.
- Relay 55 of track C (threads, the user's rule of 2026-11-30): `mri_robust_template`'s `computeTemplate`
  (`MultiRegistration.cpp` 601-840) runs each input's preparation (`setSourceAndTarget`'s pyramids and
  `--satit`'s `findSaturation`) side by side on the run's threads and each input's mapping to the template
  (the warp, its intensity scale, the weights' copy) on a thread beside the next registration, the
  registrations one at a time as FreeSurfer's critical section; each part's lines and notices kept and
  given in the one-thread order (`multireg.rs` `prepare_side_by_side`, `template_inputs_overlapped`).
