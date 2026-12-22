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
| `src/mrisp_paint/main.rs` | `mrisp_paint/mrisp_paint.cpp` 1-387 (`main`, `get_option`, `usage_exit`, `print_usage`, `print_help`, `print_version`) (queue item 3.5-16, relay 1 of track F) | the options, the reads, the map's sampling (fs.surf's `mrisp`, `utils/mrisp.cpp`), `-variance`'s comparison (`utils/field_code.cpp`: fs.surf's `field_code`), the averages and the writers; FS-1614 to FS-1621 |
| `src/mrisp_paint/mrisp_paint.help.xml` | `mrisp_paint/mrisp_paint.help.xml` | copied as it is (the help's text) |
| `src/program.rs` | (no FreeSurfer code; `include/version.h`'s and `utils/diag.cpp`'s callers' order; relay 2 of track F) | what the programs share around their `main` |
| `src/mris_ca_label/main.rs` | `mris_ca_label/mris_ca_label.cpp` 1-615 (`main`, `get_option`, `usage_exit`, `print_help`, `print_version`, `relabel_unknowns_with_cortex_label`) (queue item 3.5-17, relay 3 of track G) | the options, the run and the cortex label's correction, on fs.surf's `gcsa` |
| `src/mris_ca_label/mris_ca_label.help.xml` | `mris_ca_label/mris_ca_label.help.xml` | copied as it is (the help's text) |
| `src/mris_volmask/main.rs`, `signed.rs`, `options.rs` | `mris_volmask/mris_volmask.cpp` 1-1017 (`main`, `IoParams`, `LoadInputFiles`, `InitVolmask`, `ComputeSurfaceDistanceFunction`, `CreateHemiMask`, `CombineMasks`, `FilterLabel`, the savers), `mris_volmask/cmd_line_interface.cpp` 108-278 and `.h` (`CCmdLineInterface::Parse`, `PrintHelp`) (queue item 3.5-19, relay 4 of track G) | the options, the inputs, the masks; the signs from the rows' runs instead of a queue of allocated points (`signed.rs`; FreeSurfer's loop kept as `plain`), on fs.surf's `distfield`, `obbtree` and `ribbonseg`; `CCmdLineInterface::print` is never called |
| `src/mris_volmask/mris_volmask.help.xml` | `mris_volmask/mris_volmask.help.xml` | copied as it is (the help's text) |
| `src/mri_surf2surf/main.rs`, `options.rs` | `mri_surf2surf/mri_surf2surf.cpp` 466-1783, 2150-2520 (`main`, `parse_commandline`, `dump_options`, `print_version`, `argnerr`, `check_options`, `singledash`, `GetNVtxsFromWFile`, `GetNVtxsFromValFile`, `GetICOOrderFromValFile`, `dump_surf`), 2850-3035 (`DumpSurface`, `MRIleftRightRevMatrix`, `NormVar`) (queue item 3.5-23, relay 4 of track G) | the options, the source's values, the output; on fs.surf's `resample` and `surfsmooth`; the smoothing functions the program never calls are not translated (`docs/findings/freesurfer-mri-surf2surf.md` §4) |
| `src/mri_surf2surf/usage.txt`, `help.txt` | `mri_surf2surf/mri_surf2surf.cpp` 1784-2149 (`print_usage`, `print_help`) | the texts as they are (the version's place marked) |
| `src/stdout.rs` | (no FreeSurfer code) | the run's standard output with what had been flushed before a crash |

## Changes from the originals

- The class modes' outside samples are left out (FS-1600, both modes); the working folder's line, `--s`'s paths and
  an output that cannot be opened follow D13 (FS-1601 to FS-1603).
- `mris_curvature`: `-distance`'s lists stop at 5,000 (FS-1604, both modes); FS-1605 to FS-1610 follow D13.
- `mris_jacobian`: FS-1611 to FS-1613 follow D13 (a mapped surface that is not finite refused before the areas).
- `mrisp_paint`: FS-1614 to FS-1621 follow D13.
- `mri_surf2surf`: FS-1911 to FS-1924 follow D13 (FS-1914 an error in both modes); the nearest vertices are searched on the threads.
- `mris_volmask`: FS-1698, FS-1699 and FS-1900 to FS-1910 follow D13; the lines of `--parallel`'s threads come in the
  surfaces' order.
- `mris_ca_label`: FS-1681 to FS-1697 follow D13; `-A`, `-NORM` and `-SULC` are compiled out of FreeSurfer's program and
  unknown options here too.
- The volumes and surfaces are released by the process's end, as FreeSurfer's `exit(0)` leaves them.
