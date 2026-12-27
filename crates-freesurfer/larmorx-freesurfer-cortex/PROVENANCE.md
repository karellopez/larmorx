# Provenance: larmorx-freesurfer-cortex

**Replica: translated from FreeSurfer's source.** This crate holds wave 3.5's programs of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): placement, registration, parcellation and statistics (`mris_place_surface`, `mris_register`, `mris_ca_label`, `mris_anatomical_stats`, ...), fMRIPrep's surface programs and `bbregister` with `mri_segreg`. It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

The crate was created empty by queue item 3.1-01 (`docs/freesurfer/queue.md`); each item that brings code adds its
files and functions here, with the third-party code it found in them (CLAUDE.md rule 3: each ported file is audited
for third-party code first; none found so far: the files below are MGH's own; Geometric Tools' distance, which
`mris_volmask` includes, is in larmorx-freesurfer-surf).

| larmorx | FreeSurfer 8.2.0 | Notes |
|---|---|---|
| `src/autodet.rs` | `utils/mrisurf_mri.cpp` 6703-6861 (`MRIScomputeClassModes`), 7833-7969 (`AutoDetGWStats::AutoDetectStats()`), 7999-8054 (`AutoDetGWStats::Print`, `Write`); `include/mrisurf.h` 2554-2612 (`class AutoDetGWStats`: its members and their initial values) (queue item 3.5-06, relay 1 of track F) | the class's arithmetic in C's types (`float` limits, `double` placement values; `docs/findings/freesurfer-mris-autodet-gwstats.md` §1); `MRIclipBrightWM` (fs.volume), `MRIbinarize`, `MRIvalRange` (fs.volume), `MRIcomputeClassStatistics` (fs.filter), the saved vertex sets, the metric properties and the cached conversion to voxels (fs.surf), `MRIsampleVolume` (fs.volume), the histograms (fs.core); the CSF branch of the class modes translated too (reachable from `mris_make_surfaces` only); FS-1600 (a sample outside the histograms left out), FS-22 (no peak: 0). Not translated yet: `AutoDetectStats(subject, hemi)`, `Read`, `ReadStream` (`mris_place_surface`'s, with its item) |
| `src/mris_autodet_gwstats/main.rs` | `mris_make_surfaces/mris_autodet_gwstats.cpp` 1-361 (`main`, `parse_commandline`, `check_options`, `print_usage`, `print_help`, `usage_exit`, `print_version`; `dump_options` is never called) (queue item 3.5-06, relay 1 of track F) | the options (six without case, the rest exactly), the checks, the header, the reads, the statistics (`src/autodet.rs`), the output; standard output kept until the end and lost on an abort as FreeSurfer's buffer would be (after its `fflush`); FS-1601 to FS-1603 |
| `src/mris_curvature/main.rs` | `mris_curvature/mris_curvature.cpp` 1-636 (`main`, `get_option` with its `-curvs` branch, `usage_exit`, `print_help`, `print_version`); `include/const.h` (`STRLEN`) (queue item 3.5-12, relay 1 of track F) | the options (without case, then by the first letter), the surface or patch read, the neighbourhoods (`MRISsetNeighborhoodSizeAndDist`, `MRISsampleAtEachDistance`), `-distance`'s canonical scaling, the second fundamental form, the indices, the variation, each output kind with fs.surf's selections, averaging, normalization and writer; the `-curvs` family (`MRIScomputeSecondFundamentalFormDiscrete`, `MRIcopyMRIS`, `MRIwrite`); standard output kept until the end and lost on a crash or abort as FreeSurfer's buffer would be; `-param` on fs.surf's `mrisp` (with `mrisp_paint`'s item); FS-1605 to FS-1610, FS-1622 |
| `src/mris_curvature/neighbors.rs` | `mris_curvature/mris_curvature.cpp` 637-726 (`MRIScomputeNeighbors`) | the list grown in a `Vec` (FreeSurfer's stack array of 5,000), the same order; FS-1604 |
| `src/mris_curvature/mris_curvature.help.xml` | `mris_curvature/mris_curvature.help.xml` | copied as it is (the help's text) |
| `examples/fs_curvature_stages.rs` | (no FreeSurfer code) | the stage times of recon-all's second call, for the speed work |
| `src/mris_jacobian/main.rs` | `mris_jacobian/mris_jacobian.cpp` 1-306 (`main`, `get_option`, `usage_exit`, `print_usage`, `print_help`, `print_version`, `compute_area_ratios`, `log_ratios`, `invert_ratios`) (queue item 3.5-15, relay 1 of track F) | the options, the surface read, the metric properties stored, the mapped positions read (fs.surf's `MRISreadVertexPositions`), the area ratios in `float`, `-log` with glibc's `log10f` (`larmorx_core::math::log10f_glibc`), `-invert`, the curvature writer; FS-1611 to FS-1613 |
| `src/mris_jacobian/mris_jacobian.help.xml` | `mris_jacobian/mris_jacobian.help.xml` | copied as it is (the help's text) |
| `src/mris_register/main.rs` | `mris_register/mris_register.cpp` 1-1416 but `gcsaSSE` and `-L` (queue items 3.5-13 and 3.5-14, relays 78 and 79 of track C) | the options, the reads, `-1`'s template, `-annot`, `-keep-label`, `-multi_scale`, the jacobian, the several fields (`utils/field_code.cpp` 140-164: `InitFieldLabel`, `SetFieldLabel`, `SetFieldName`), `-reg`; the registration is fs.deform's `register`; FS-1581 to FS-1590, FS-1761 to FS-1769 |
| `src/mris_register/held.rs` | `mris_register/mris_register.cpp` 1215-1242 (`-L`) and 1360-1404 (`gcsaSSE`) (relay 81 of track C) | the labels held in place by a classifier; the classifier's reader is fs.surf's `gcsa` |
| `src/mris_register/mris_register.help.xml` | `mris_register/mris_register.help.xml` | copied as it is (the help's text) |
| `src/mrisp_paint/main.rs` | `mrisp_paint/mrisp_paint.cpp` 1-387 (`main`, `get_option`, `usage_exit`, `print_usage`, `print_help`, `print_version`) (queue item 3.5-16, relay 1 of track F) | the options, the reads, the map's sampling (fs.surf's `mrisp`, `utils/mrisp.cpp`), `-variance`'s comparison (`utils/field_code.cpp`: fs.surf's `field_code`), the averages and the writers; FS-1614 to FS-1621 |
| `src/mrisp_paint/mrisp_paint.help.xml` | `mrisp_paint/mrisp_paint.help.xml` | copied as it is (the help's text) |
| `src/mris_place_surface/` (`main.rs`, `options.rs`, `modes.rs`, `preproc.rs`, `rip.rs`, `stats.rs`, `targets.rs`, `multimodal.rs`, `mmrange.rs`, `refine.rs`) | `mris_make_surfaces/mris_place_surface.cpp` 1-2174, `resurf/Code/mris_multimodal_refinement.h` 11-323, 583-755 (`MRIS_MultimodalRefinement`: `getTarget`, `GetMeanAndVariance`, `SegmentWM`, `SegmentVessel`, `getNormal`) and `utils/mrisurf_mri.cpp` 1609-1630, 7676-7731, 7976-7993, 8056-8106, 8837-9574, 9585-9636 (`CBV_OPTIONS`, `MRISsampleProfile` as `CBVplaceConst` calls it, `AutoDetGWStats::AutoDetectStats(subject, hemi)`, `Read`, `ReadStream`, `MRIScomputePialTargetLocationsMultiModal`, `MRIScoverSeg`) (queue items 3.5-07 to 3.5-11, relays 78 to 81 of track D) | the options and checks, the map modes, the preprocessing, the ripping, the loop over the scales; FS-1140, FS-1235, FS-1464, FS-1478 to FS-1480, FS-1549, FS-1553 to FS-1560, FS-1868 to FS-1881 |
| `src/mris_place_surface/mris_place_surface.help.xml` | `mris_make_surfaces/mris_place_surface.help.xml` | copied as it is (the help's text) |
| `src/program.rs` | (no FreeSurfer code; `larmorx-freesurfer-volumes`' since relay 5, named here again) | what the programs from `mris_curvature_stats` on share around `main`: the streams, the version options, a crash's or a checked buffer's end, the files kept open until the end |
| `src/mris_ca_label/main.rs` | `mris_ca_label/mris_ca_label.cpp` 1-615 (`main`, `get_option`, `usage_exit`, `print_help`, `print_version`, `relabel_unknowns_with_cortex_label`) (queue item 3.5-17, relay 3 of track G) | the options, the run and the cortex label's correction, on fs.surf's `gcsa` |
| `src/mris_ca_label/mris_ca_label.help.xml` | `mris_ca_label/mris_ca_label.help.xml` | copied as it is (the help's text) |
| `src/mris_volmask/main.rs`, `signed.rs`, `options.rs` | `mris_volmask/mris_volmask.cpp` 1-1017 (`main`, `IoParams`, `LoadInputFiles`, `InitVolmask`, `ComputeSurfaceDistanceFunction`, `CreateHemiMask`, `CombineMasks`, `FilterLabel`, the savers), `mris_volmask/cmd_line_interface.cpp` 108-278 and `.h` (`CCmdLineInterface::Parse`, `PrintHelp`) (queue item 3.5-19, relay 4 of track G) | the options, the inputs, the masks; the signs from the rows' runs instead of a queue of allocated points (`signed.rs`; FreeSurfer's loop kept as `plain`), on fs.surf's `distfield`, `obbtree` and `ribbonseg`; `CCmdLineInterface::print` is never called |
| `src/mris_volmask/mris_volmask.help.xml` | `mris_volmask/mris_volmask.help.xml` | copied as it is (the help's text) |
| `src/mri_surf2surf/main.rs`, `options.rs` | `mri_surf2surf/mri_surf2surf.cpp` 466-1783, 2150-2520 (`main`, `parse_commandline`, `dump_options`, `print_version`, `argnerr`, `check_options`, `singledash`, `GetNVtxsFromWFile`, `GetNVtxsFromValFile`, `GetICOOrderFromValFile`, `dump_surf`), 2850-3035 (`DumpSurface`, `MRIleftRightRevMatrix`, `NormVar`) (queue item 3.5-23, relay 4 of track G) | the options, the source's values, the output; on fs.surf's `resample` and `surfsmooth`; the smoothing functions the program never calls are not translated (`docs/findings/freesurfer-mri-surf2surf.md` §4) |
| `src/mri_surf2surf/usage.txt`, `help.txt` | `mri_surf2surf/mri_surf2surf.cpp` 1784-2149 (`print_usage`, `print_help`) | the texts as they are (the version's place marked) |
| `src/mri_segreg/main.rs`, `options.rs`, `surfs.rs`, `cost.rs` | `mri_segreg/mri_segreg.cpp` 165-2399 (`main`, `parse_commandline`, `usage_exit`, `print_help`, `check_options`, `dump_options`, `print_version`, `argnerr`, `singledash`, `istringnmatch`, `compute_powell_cost`, `MRISbbrSurfs`, `VertexCost`, `GetSurfCosts`, `MinPowell`, `RelativeSurfCost`); `utils/mri2.cpp` 3292-3511 (`MRIvol2surfVSM`, its case without a shift map), `utils/mri.cpp` (`MRIsampleSeqVolume`) in `cost.rs` (queue item 3.5-25, relay 5 of track G) | the vertices that count taken into arrays once per subsampling; each evaluation in blocks of 64 vertices on the threads, the sums in FreeSurfer's order; the other cases on fs.surf's `vol2surf` |
| `src/mri_segreg/usage.txt` | `mri_segreg/mri_segreg.cpp` 1602-1627 (`print_usage`) | the text as it is |
| `src/bbregister/main.rs`, `options.rs` | `scripts/bbregister` 1-1224; `scripts/IsLTA`, `scripts/reg2subject`, `scripts/stem2fname` (functions here) (queue item 3.5-34, relay 5 of track G) | tcsh on the volume crate's shell model; `tkregister2_cmdl` (another licence), `mri_fwhm`, `fslregister`, `spmregister`, `mni152reg` started as programs of their own |
| `src/bbregister/help.txt` | the installed `bin/bbregister` after `BEGINHELP` (`scripts/bbregister.help.xml` as its build prints it) | copied as it is |
| `src/fslregister/main.rs`, `src/mni152reg/main.rs` | `scripts/fslregister` 1-832, `scripts/mni152reg` 1-278; `scripts/fname2stem` (a function here) (relay 10 of track G) | tcsh on the volume crate's shell model; FSL's programs are never linked (`src/fslregister/fsl.rs`, larmorx's own: where they are looked for) |
| `src/fslregister/usage.txt`, `help.txt`, `src/mni152reg/usage.txt`, `help.txt` | what the installed scripts print (their `echo` lines and what follows `BEGINHELP`) | copied as they are |
| `src/mris_expand/main.rs` | `mris_expand/mris_expand.cpp` 1-486 (`main`, `get_option`, `usage_exit`) (queue item 3.5-24, relay 6 of track G) | the expansion is fs.deform's `growth`; `-tmap random` draws from larmorx-core's `ranlux` (clean room) |
| `src/mris_curvature_stats/{main,options,filters,stats}.rs` | `mris_curvature_stats/mris_curvature_stats.cpp` 1-3386 (`main`, `get_option`, `outputFileNames_create`, `outputFiles_open`, `outputFiles_close`, `LABEL_RipSurface`, `surface_applyFilter`, `MRIS_surfaceRipFlags_filter[Vertex]`, `MRIS_curvatureStats_analyze`, `MRIS_curvatures_prepare`, `MRISvertexAreaPostProcess`, `MRIS_minMaxCurve_report`, `MRISminMaxCurvaturesSearch`, `MRIS_surfaceIntegrals_report`, `MRIS_surfaceIntegral_compute`, `LABEL_save`, `MRISvertexCurvature_set`, `histogram_wrapper`, `histogram_create`, `AlmostEqual2sComplement`) (queue item 3.5-18, relay 2 of track F) | the whole program; FS-1623 to FS-1634 |
| `src/mris_curvature_stats/help.txt` | the string of `print_help` in `mris_curvature_stats.cpp` | copied as it is (the help's text) |
| `src/mris_anatomical_stats/{main,options,table}.rs` | `mris_anatomical_stats/mris_anatomical_stats.cpp` 1-1742 (`main`, `get_option`, `print_usage`, `print_help`, `print_version`, `MRIScomputeAbsoluteCurvatureMarked`, `MRIScomputeCurvatureIndicesMarked`; the functions nothing calls left out) (queue item 3.5-20, relay 2 of track F) | the whole program, its structures' sums in one pass; FS-1635 to FS-1642 |
| `src/mris_anatomical_stats/mris_anatomical_stats.help.xml` | `mris_anatomical_stats/mris_anatomical_stats.help.xml` | copied as it is (the help's text) |
| `src/mri_brainvol_stats/main.rs` | `mri_brainvol_stats/mri_brainvol_stats.cpp` 1-47 (queue item 3.5-03, relay 2 of track F) | the program; the statistics are fs.surf's `brainvol` |
| `src/mri_relabel_hypointensities/main.rs` | `mri_relabel_hypointensities/mri_relabel_hypointensities.cpp` 1-293 (queue item 3.5-01, relay 2 of track F) | the whole program, its closest-vertex searches on the run's threads; FS-1643 to FS-1647 |
| `src/mris_label2annot/main.rs` | `mris_label2annot/mris_label2annot.cpp` 208-287 (`main`), 654-704 (`dump_options`, `dilate_label_into_unknown`), 773-981 (`label2annotationV2`) (queue item 3.5-21, relay 3 of track F) | the program; the report made from the labels' vertices instead of a volume of one row a label; FS-1648, FS-1940, FS-1944, FS-1945 |
| `src/mris_label2annot/options.rs`, `usage.txt`, `help.txt` | the same 291-651 | the command line, the labels found through the table; FS-1649, FS-1940 to FS-1943, FS-1946 |
| `src/mri_surf2volseg/main.rs` | `mri_aparc2aseg/mri_surf2volseg.cpp` 104-168 (`main`), 451-484 (`RelabelSegVol`), 890-1029 (`Free`, `LoadData`) (queue item 3.5-02, relay 3 of track F) | the program; slices labelled on the run's threads; FS-1947 to FS-1950 |
| `src/mri_surf2volseg/options.rs`, `mri_surf2volseg.help.xml` | the same 176-447; `mri_aparc2aseg/mri_surf2volseg.help.xml` as it is | the command line, its checks, the help |
| `src/mri_surf2volseg/relabel.rs` | the same 486-888 (`RelabelSegVox`, `RelabelSegVoxWithRibbon`, `RelabelSegVoxWithSurf`, `GetClosestVertexNo`, `GetNearestVertexWithAnnot`, `CRS2SurfRAS`) | a voxel's label, the closest vertices through fs.surf's `nearest`; FS-1951 to FS-1954 |
| `src/mri_cor2label/main.rs`, `options.rs`, `usage.txt`, `help.txt` | `mri_cor2label/mri_cor2label.cpp` 1-673 (queue item 3.5-05, relay 3 of track F) | the whole program; FS-1955 to FS-1961 |
| `src/mris_convert/main.rs` | `mris_convert/mris_convert.cpp` 1-762 (`main` and the converters), 1240-1330 (the paint files, `MRISwriteVertexNeighborsAscii`) (queue item 3.5-22, relay 3 of track F) | the program; FS-1963 to FS-1969, FS-1971 |
| `src/mris_convert/options.rs`, `mris_convert.help.xml` | the same 767-1232; `mris_convert/mris_convert.help.xml` as it is | the command line, what goes together, the help; FS-1962 |
| `src/mris_convert/direct.rs` | the same (the options of `get_option` that end the program), 1332-1411 (`computeAngles`); `utils/mrisutils.cpp` 2423-2480 (`ComputeMRISvolumeTH3`) | `--volume`, `--area`, `--angle` and the others; FS-1962, FS-1970 |
| `src/mri_vol2surf/main.rs` | `mri_vol2surf/mri_vol2surf.cpp` 90-848 (`main`) (queue item 3.5-04, relay 4 of track F) | the run; the sampling is fs.surf's `vol2surf`, the mapping its `resample`; the steps along the normal added in place, the voxels hit kept as their numbers; FS-1980 to FS-1987, FS-1993 |
| `src/mri_vol2surf/options.rs`, `usage.txt`, `help.txt` | the same 850-1420 (`parse_commandline`), 1424-1984 (`print_usage`, `print_help`, `print_version`, `argnerr`, `check_options`, `dump_options`, `singledash`) | the command line, its checks, the usage and the help; FS-1986 |
| `src/mri_vol2surf/alone.rs` | the same 60-190 (`V2SLabel`), 1229-1413 (the options that end the program); `include/mrisurf.h` 2648-2671 (`ClosestVertex::WriteVertexDist`) | `--v2slabel`, `--profile`, `--vol2surf`, `--norm-pointset`, `--closest-vertex`; FS-1986, FS-1988, FS-1989, FS-1994 |
| `src/mri_vol2surf/optimal.rs` | the same 2243-2473 (`build_sample_array`; its `rms_fit` diagnostic left out; `MRIvol2surf`, which nothing calls, not translated) | `--projopt`; FS-1990 to FS-1992 |
| `src/scripts/fsr_getxopts.rs` | `scripts/fsr-getxopts` 1-80 (queue item 3.5-35, relay 4 of track F) | the whole script |
| `src/scripts/mri_mergelabels.rs`, `help/mri_mergelabels.txt` | `scripts/mri_mergelabels` 1-171 (queue item 3.5-30) | the whole script, `bc -l`'s sums included; FS-1972 to FS-1975 |
| `src/scripts/vertexvol.rs`, `help/vertexvol.txt` | `scripts/vertexvol` 1-228 (queue item 3.5-32) | the whole script; FS-1976, FS-1977 |
| `src/scripts/label_cortex.rs`, `help/label-cortex.txt`, `help/label-cortex-help.txt` | `scripts/label-cortex` 1-515 (queue item 3.5-28) | the whole script; FS-1995, FS-1996 |
| `src/scripts/pctsurfcon.rs`, `help/pctsurfcon.txt`, `help/pctsurfcon-help.txt` | `scripts/pctsurfcon` 1-394 (queue item 3.5-33); `scripts/reg2subject`, `scripts/IsLTA` (what they answer) | the whole script |
| `src/scripts/mod.rs` | (no FreeSurfer code) | what the scripts share: the programs they run, a pipe of both streams, `ls -l`'s line |
| `src/cmdline.rs` | (no FreeSurfer code; `larmorx-freesurfer-volumes`' since relay 5, named here again) | numbers as `sscanf` reads them, the run's description that opens a `dump_options` |
| `src/stdout.rs` | (no FreeSurfer code; `larmorx-freesurfer-volumes`' since relay 5, named here again) | the run's standard output with what had been flushed before a crash, and before each message on standard error (the order of the two in one pipe) |
| `src/scripts/rca_surfreg.rs` | `scripts/rca-surfreg` (queue item 3.5-31; relay 5 of track F) | the script but `--josa`'s `josareg`; FS-2136 to FS-2138 |

## Changes from the originals

- The class modes' outside samples are left out (FS-1600, both modes); the working folder's line, `--s`'s paths and
  an output that cannot be opened follow D13 (FS-1601 to FS-1603).
- `mris_curvature`: `-distance`'s lists stop at 5,000 (FS-1604, both modes); FS-1605 to FS-1610 follow D13.
- `mris_jacobian`: FS-1611 to FS-1613 follow D13 (a mapped surface that is not finite refused before the areas).
- `mrisp_paint`: FS-1614 to FS-1621 follow D13.
- `mri_surf2surf`: FS-1911 to FS-1924 follow D13 (FS-1914 an error in both modes); the nearest vertices are searched on the threads.
- `mri_segreg`: FS-1925 to FS-1939 and FS-2050 to FS-2053 follow D13; `DIAG_NO`'s watched vertex is not printed by the evaluations.
- `bbregister`: FS-2054 to FS-2056 follow D13; every step runs on larmorx's threads (FreeSurfer's script asks for one).
- `fslregister`, `mni152reg`: FS-2234 to FS-2236 follow D13; without FreeSurfer's installation the default takes FSL's schedules and programs from the user's FSL, or larmorx's own FLIRT and BET as programs of their own.
- `mris_expand`: FS-2057 to FS-2068 follow D13; `-W` (a log, snapshots, the targets) is written from the source and not compared (it sets a diagnostic flag); the address of a map is printed as 1.
- `mris_volmask`: FS-1698, FS-1699 and FS-1900 to FS-1910 follow D13; the lines of `--parallel`'s threads come in the
  surfaces' order.
- `mris_ca_label`: FS-1681 to FS-1697 follow D13; `-A`, `-NORM` and `-SULC` are compiled out of FreeSurfer's program and
  unknown options here too.
- `mris_curvature_stats`: FS-1623 to FS-1634 follow D13 (the filters per map, `-b`, `-z` with `-G`, the region's extremes and histograms).
- `mris_anatomical_stats`: FS-1635 to FS-1642 follow D13 (`-i`'s range, `-log` for every structure, a missing thickness refused).
- `mri_relabel_hypointensities`: FS-1643 to FS-1647 follow D13; the distances to the surface are computed only when they decide a voxel.
- `mris_register`: FS-1581, FS-1582, FS-1584, FS-1585, FS-1589 and FS-1763 to FS-1766 follow D13; FS-1583, FS-1587,
  FS-1588, FS-1590, FS-1761 and FS-1768 (searches and rounds without end, memory) are corrected or refused in both modes;
  FS-1586, FS-1762, FS-1767 and FS-1769 are kept in both.
- `mri_surf2surf`: FS-1911 to FS-1924 follow D13 (FS-1914 an error in both modes); the nearest vertices are searched on the threads.
- `mris_volmask`: FS-1698, FS-1699 and FS-1900 to FS-1910 follow D13; the lines of `--parallel`'s threads come in the
  surfaces' order.
- `mris_ca_label`: FS-1681 to FS-1697 follow D13; `-A`, `-NORM` and `-SULC` are compiled out of FreeSurfer's program and
  unknown options here too.
- `mris_label2annot`: FS-1648, FS-1649 and FS-1940 to FS-1946 follow D13 (`label2annotation`, which nothing calls, left out).
- `mri_surf2volseg`: FS-1947 to FS-1954 follow D13; the closest vertices found by small cells (the same vertices and distances); the columns' numbers printed in their order.
- `mris_convert`: FS-1962 to FS-1971 follow D13; a surface only written again is read without its areas and distances.
- `mri_cor2label`: FS-1955 to FS-1961 follow D13; the label has the places it needs, not one for each voxel.
- `mris_place_surface`: FS-2250, FS-2252 to FS-2259 follow D13 since relay 85 of track D (FS-2257 the same in both modes), as `mris_curvature`'s FS-2260 and FS-2261; FS-1140 to FS-1560 and FS-1861 to FS-1876 as listed follow D13 (FS-1235, FS-1479, FS-1480, FS-1862, FS-1864, FS-1867,
  FS-1869, FS-1874 and FS-1876 the same in both modes).
- `mri_vol2surf`: FS-1978 to FS-1994 follow D13; a step without end is refused in both modes.
- The scripts: FS-1972 to FS-1977, FS-1995 and FS-1996 follow D13; tcsh's own traces (`--debug`) and its reading of names again (FS-1277) are not reproduced.
- The volumes and surfaces are released by the process's end, as FreeSurfer's `exit(0)` leaves them.
