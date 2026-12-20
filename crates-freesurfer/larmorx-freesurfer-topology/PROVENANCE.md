# Provenance: larmorx-freesurfer-topology

**Replica: translated from FreeSurfer's source.** This crate holds wave 3.4's programs of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): tessellation to the fixed, remeshed surface (`mri_tessellate`, `mris_smooth`, `mris_inflate`, `mris_sphere`, `mris_fix_topology`, `mris_remesh`, ..., `defect2seg`). It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

| larmorx | FreeSurfer 8.2.0 | Notes |
|---|---|---|
| `src/mri_tessellate/main.rs` | `mri_tessellate/mri_tessellate.cpp` 117-254 (`main`, `read_images`), 625-720 (`get_option`, `is_hippo`, `remove_non_hippo_voxels`, `usage_exit`); `include/mri.h` (`MRI_LEFT_HEMISPHERE`, `MRI_RIGHT_HEMISPHERE`), `include/cma.h` (the hippocampal labels), `include/const.h` (`STRLEN`), `include/mrisurf.h` (`tface_type`, `tvertex_type`: their sizes) (queue item 3.4-13, relay 63 of track C) | the options, the label from the output's name, the conversion to bytes, the hippocampus mode (one pass: in a byte volume a voxel becomes 0 exactly when it is not 17 or 53), the library's tessellation for `-new`/`FS_GII` (`larmorx-freesurfer-deform`'s `MRIStessellate`, `larmorx-freesurfer-surf`'s `MRISwrite`); the allocations FreeSurfer makes at their limits asked of the system and released (their answer is FreeSurfer's); FS-1337 to FS-1340, FS-1395, FS-174 |
| `src/mri_tessellate/surface.rs` | `mri_tessellate/mri_tessellate.cpp` 255-623 (`add_face`, `add_vertex`, `facep`, `check_face`, `make_surface`, `write_binary_surface`) | the vertex and quadrangle lists grow with what they hold, the face tables hold the 6 planes used (FreeSurfer's 600), the vertex table (written, never read) and each vertex's list of faces (never written out) are not kept; the twelve face tests of a corner run only where one of its eight voxels holds the label (`-a`: two different values), the same vertices |
| `src/mri_tessellate/mri_tessellate.help.xml` | `mri_tessellate/mri_tessellate.help.xml` | copied as it is (the help's text) |
| `src/mris_extract_main_component/main.rs` | `mri_mc/mris_extract_main_component.cpp` (`main`, `usage_exit`) (queue item 3.4-14, relay 64 of track C) | the help for fewer than two arguments (status 255), `MRISread` (fs.surf), `MRISextractMainComponent` (fs.deform's `extract`, the surface made in the input's arrays: FreeSurfer's copy, field by field, without a second surface), `MRISwrite`, `\ndone\n\n`; FreeSurfer ignores the writer's answer (FS-1396: by default status 1 when the output is not written; STL's writer answers 1 when it wrote) |
| `src/mris_extract_main_component/mris_extract_main_component.help.xml` | `mri_mc/mris_extract_main_component.help.xml` | copied as it is (the help's text) |
| `src/mris_defects_pointset/main.rs` | `mris_defects_pointset/mris_defects_pointset.cpp` (`main`, `sras2ras`) (queue item 3.4-30, relay 65 of track C) | FreeSurfer's `ArgumentParser` (fs.core), `MRISread` (fs.surf), `MRIread`, `LabelRead` (fs.io), `MRISlabel2Mask` (fs.surf), the centroids in `double` per defect (only the defects with vertices kept: a map instead of FreeSurfer's vector of `ndefects` lists, the same additions in the same order), `RASFromSurfaceRAS_` of a header with the surface's geometry and `MatrixMultiply` in `float`, the point-set writers (fs.labels); standard output buffered as the C library's (`mri_mask`'s `Cout`); FS-1398, FS-1399, FS-1400 |
| `src/mris_defects_pointset/mris_defects_pointset.help.xml` | `mris_defects_pointset/mris_defects_pointset.help.xml` | copied as it is (the help's text) |
| `src/mri_label2label/options.rs` | `mri_label2label/mri_label2label.cpp` 908-1250 (`parse_commandline`), 1252-1426 (`usage_exit`, `print_usage`, `print_help`), 1428-1503 (`dump_options`, `print_version`, `argnerr`, `isflag`, `nth_is_arg`), 1505-1601 (`check_options`, `singledash`) (queue item 3.4-29, relay 66 of track C) | the options (case-blind for the eight FreeSurfer compares that way), `sscanf`/`atoi` readings, the usage and help texts, the four stand-alone options returned to the program; FS-1454's switch kept as FreeSurfer's never-set flag |
| `src/mri_label2label/main.rs` | `mri_label2label/mri_label2label.cpp` 73-131 (`AnnotFillHoles`), 236-903 (`main`), 1180-1239 (the stand-alone `--surf-label2mask`, `--label-cortex`, `--baryfill`, `--annot-fill-holes`) | the surface mapping (fs.surf's `MRISread`, `MRISreadWhiteCoordinates`, `LabelFillUnassignedVertices`, `MRISaverageRadius`, `MRISscaleBrain`, the vertex hash tables and their searches; FreeSurfer's per-vertex `LabelHasVertex` scans as a first-point index, the same answers; `MHTfindClosestVertexNo2` through the table surface's positions taken once, `find_closest_vertex_no_xyz_at`, the same answers), the volume mapping (`DevolveXFM`, `LTAreadEx`, `regio_read_register`, `MatrixInverse`, `MatrixMultiply`), `--direct`, `--label-cortex` (fs.surf's `MRIScortexLabelDECC`), the label writer; standard output buffered as the C library's (`mri_mask`'s `Cout`; lost at a crash or at glibc's abort); `--usepathfiles` (fs.io's `path`), `--srcmask` (fs.surf's `surfvals` and `MaskSurfLabel`), `--baryfill` (fs.surf's `LabelBaryFill`) since relay 67; FS-1454 to FS-1460, FS-1499, FS-1501 |
| `src/defect2seg/main.rs` | `scripts/defect2seg` (387 lines of tcsh; queue item 3.4-31, relay 68 of track C) | the script on the volumes crate's shell model (`src/script.rs`: tcsh 6.21.00, GNU coreutils 8.32, measured; `run_merged_in` runs this crate's `mri_label2label` and `mris_defects_pointset` and the volumes crate's `mri_label2vol` in the process); its options, checks, both forms (`--s`, the explicit `--o --t --lh --rh`), the three steps per hemisphere, the log, the temporary folder, the end lines; FS-1503 to FS-1508 (below); the program `defect2seg` of `larmorx-freesurfer` |
| `src/defect2seg/help.txt` | `scripts/defect2seg`, its lines after `BEGINHELP` | copied as it is (the help's text) |
| `src/cstdout.rs` | glibc's standard output buffer and libstdc++'s tie of `std::cerr` to `std::cout`, as measured (no FreeSurfer code) | the programs' standard output passed on when the C library would write it (full 4,096-byte buffers, flushes, before each C++ error message), so a pipe of both streams gets FreeSurfer's order; used by `mri_label2label` and `mris_defects_pointset` (relay 68) |
| `src/mris_smooth/main.rs` | `mris_smooth/mris_smooth.cpp` 1-517 (the settings, `main` with its `-gt` and `-g` paths, `get_option`, `print_usage`, `print_help`, `print_version`); `include/const.h` (`STRLEN`), `include/mrisurf.h` (`LEFT_HEMISPHERE`) (queue item 3.4-15, relay 66 of track D) | the options (compared without case; then by the first letter), the surface read, smoothed (`MRISaverageVertexPositions`; `-gt`: soap-bubble smoothing of the unmarked vertices; `-g`: the Gaussian curvature smoothing with fs.deform's spring term and momentum step), the curvature and area files and the surface written; standard output kept until the end, lost on the program's own crashes as FreeSurfer's buffer would be (kept on a failed assertion, which FreeSurfer flushes); FS-1137 to FS-1139, FS-134 |
| `src/mris_smooth/curvature.rs` | `mris_smooth/mris_smooth.cpp` 518-912 (`MRISfindCurvatureThreshold`, `MRIShistoThresholdGaussianCurvatureToMarked`, `count_big_curvatures`, `MRISthresholdGaussianCurvatureToMarked`; `MRISthresholdPrincipalCurvatures` not translated: its only call is in `#if 0`) | the threshold of `-gt` from the cumulative histogram of `|K|`, the histogram threshold and the Gaussian thresholds of `-g` (x86-64's conversion of a bin number, FS-1136) |
| `src/mris_smooth/mris_smooth.help.xml` | `mris_smooth/mris_smooth.help.xml` | copied as it is (the help's text) |
| `src/mris_remove_intersection/main.rs` | `mris_fix_topology/mris_remove_intersection.cpp` 1-271 (`main`, `get_option` with its `map` and `remove-hah` branches, `usage_exit`, `print_usage`, `print_help`, `print_version`) (queue item 3.4-33, relay 69 of track C) | the options (compared without case; then by the first letter), the surface read (fs.surf), `mrisMarkIntersections` (fs.surf's `props10`), `MRISremoveIntersections` (fs.deform's `intersect`), `MRISwrite`, the time line; `-map` (`MRIcopyMRIS`, `MRIwrite`), `-remove-hah` (`MRISmarkEdge`, fs.deform's `hinges`); `get_option`'s reads of `argv` past its end (a `NULL`, then the environment strings) as a crash and, past the end, a missing value with `reproduce`; standard output kept until the end, lost on a crash as FreeSurfer's buffer would be; FS-1509 to FS-1512, FS-1515 |
| `src/mris_remove_intersection/notches.rs` | `mris_fix_topology/mris_remove_intersection.cpp` 154-191 (`get_option`'s `notches` branch), 273-485 (`GetNotches`) | the notches: the neighbourhood and the discrete second fundamental form (fs.surf), the projection and its intersections, `MRISlabel2Mask`, the clusters (`sclustMapSurfClusters`, `SortSurfClusterSum`), the per-cluster sums in `double` in vertex order, `sum2stddev`, the point set (fs.labels' `fsPointSet`; its open checked as `mris_defects_pointset` does), the cluster volume with `CTABalloc`/`CTABunique` (fs.io); FreeSurfer's never-read `dotavg` not kept; FS-1511 to FS-1514 |
| `src/mris_remove_intersection/mris_remove_intersection.help.xml` | `mris_fix_topology/mris_remove_intersection.help.xml` | copied as it is (the help's text) |
| `src/mris_euler_number/main.rs` | `mris_euler_number/mris_euler_number.cpp` 1-222 (`main`, `get_option`, `usage_exit`, `print_usage`, `print_help`, `print_version`); `include/const.h` (`STRLEN`), `include/macros.h` (`ISOPTION`) (queue item 3.4-25, relay 70 of track C) | the options (compared without case; then by the first letter), `MRISread` (fs.surf), the counts (fs.surf's `toprest`), the `-o` file, the patch (fs.surf's `valfile::write_patch`); standard output kept until the end, lost on FreeSurfer's crashes and abort as its buffer would be; FS-1516 to FS-1519 |
| `src/mris_euler_number/remove_defects.rs` | `utils/mrisurf_deform.cpp` 44-92 (`MRISremoveTopologicalDefects`); `include/macros.h` (`FZERO`), `include/matrix.h` (`VECTOR_LOAD`, `V3_DOT`) | in this crate, not fs.deform: only this program calls it; the `VECTOR`s as `f32` triples (no allocation), the same `float` operations in order; fs.surf's `compute_tangent_planes` and `remove_link` |
| `src/mris_euler_number/mris_euler_number.help.xml` | `mris_euler_number/mris_euler_number.help.xml` | copied as it is (the help's text) |
| `src/mris_inflate/main.rs` | `mris_inflate/mris_inflate.cpp` 1-716 (the settings, `main`, `get_option`, `print_usage`, `print_help`, `print_version`; `mrisComputeSulcInMM` not translated: its only call is commented out); `include/const.h` (`STRLEN`), `include/mrisurf.h` (`LEFT_HEMISPHERE`, `RIGHT_HEMISPHERE`) (queue item 3.4-16, relay 69 of track D) | the options (compared without case; then by the first letter), the surface read and prepared, inflated (fs.deform's `inflate::inflate_brain`), centred, rescaled and written with its sulcal depth, the resource usage; `-sphere` without `-explode` (`MRISinflateToSphere`) not ported yet; standard output kept until the end, lost on the program's own crashes as FreeSurfer's buffer would be; FS-1305, FS-134 |
| `src/mris_inflate/mris_inflate.help.xml` | `mris_inflate/mris_inflate.help.xml` | copied as it is (the help's text) |
| `src/mris_sphere/main.rs` | `mris_sphere/mris_sphere.cpp` 1-879 (the settings, `main`, `get_option`, `usage_exit`, `print_usage`, `print_help`, `print_version`); `include/macros.h` (`ISOPTION`, `MAX`, `RADIANS`), `include/mrisurf.h` (`DEFAULT_RADIUS`) (queue item 3.4-17, relay 72 of track D) | the options (compared without case; then by the first letter), the surface read and prepared, inflated to a sphere (fs.deform's `inflate::inflate_to_sphere`), projected onto a sphere, unfolded (fs.deform's `integrate::quick_sphere` with `-q`, `integrate::unfold` without), its negative faces smoothed away (`timestep::remove_overlap_with_smoothing`) and written; `-T` and `-expand` end with an error naming them (not ported yet); standard output kept until the end, lost on the program's own crashes as FreeSurfer's buffer would be; FS-1531, FS-1532, FS-1533 |
| `src/mris_sphere/mris_sphere.help.xml` | `mris_sphere/mris_sphere.help.xml` | copied as it is (the help's text) |

Third-party code in these files: none (the audit of CLAUDE.md rule 3: `mri_tessellate.cpp`,
`mris_extract_main_component.cpp` (Florent Segonne's), `mris_smooth.cpp`, `mris_defects_pointset.cpp`, `mris_euler_number.cpp`, `mri_label2label.cpp` and
the tcsh script `defect2seg` are FreeSurfer's own).

## Changes from the originals

- `mri_tessellate`'s defects (`larmorx_core::defects`, `docs/findings/freesurfer-mri-tessellate.md`):
  FS-1337 (an option's value missing: the help, status 1; `reproduce` the crash), FS-1338 (an output
  name starting with `h.`: the byte before it taken as neither letter, in both modes), FS-1339 (a label
  that is not a number: an error; `reproduce` the label 0), FS-1340 (slices past the `int` range of the
  tables' sizes: the tables the program uses; `reproduce` FreeSurfer's end), FS-1395 (a name of 1,024
  bytes or more taken whole; `reproduce` the abort), FS-174 (`Cannot calloc()`: status 1; `reproduce` 0).
- `mris_extract_main_component`'s defects (`docs/findings/freesurfer-mris-extract-main-component.md`):
  FS-1396 (an output that cannot be written: status 1; `reproduce` 0), FS-1397 (fs.deform's: component
  numbers past 32,767 in `short` marks: whole numbers; `reproduce` FreeSurfer's).
- `mris_defects_pointset`'s defects (`docs/findings/freesurfer-mris-defects-pointset.md`): FS-1398 (a
  vertex placed by its truncated defect number, as it is counted; `reproduce` FreeSurfer's places, its
  crash when no defect reaches 1 and the vertex left out past the list), FS-1399 (a label beyond the
  surface: an error, status 1; `reproduce` the crash), FS-1400 (an unwritten point set: status 1;
  `reproduce` 0), FS-17 (values beyond `int`: saturated; `reproduce` `INT_MIN`).
- `mri_label2label`'s defects (`docs/findings/freesurfer-mri-label2label.md`): FS-1454 (`--to-scanner`
  converts; `reproduce` unconverted), FS-1455 (`--label-cortex`'s switch not a number: an error; `reproduce` 0),
  FS-1456 (`--paint`: only the painted points, each its own statistic; `reproduce` FreeSurfer's count and
  places), FS-1457 (`--paint` beyond the source surface: an error; `reproduce` the crash), FS-1458 (`--sample`'s
  message with its arguments; `reproduce` the surface's name first and `(null)`), FS-1459 (an unwritten label:
  status 1; `reproduce` 0), FS-1460 (a missing transform, mask or label: an error; `reproduce` the crash),
  FS-1499 (the path warning only for several paths, no path an error; `reproduce` the warning for one and the
  crash), FS-1501 (`--baryfill`'s delta not a number: an error; `reproduce` 0 printed); fs.surf's FS-1451 to
  FS-1453, FS-1495 to FS-1498, FS-1500, FS-1502; fs.io's FS-1491 to FS-1494.
- `defect2seg`'s defects (`larmorx_core::defects`, `docs/findings/freesurfer-defect2seg.md`): FS-1503 (`--cortex`
  without `--s`: a clear error first; `reproduce` the cortex step without a segmentation, which fails), FS-1504
  (the minutes line: seconds / 60; `reproduce` / 50), FS-1505 (no `SUBJECTS_DIR` without `--s`: its log line
  empty; `reproduce` the stop), FS-1506 (`--sd`: `SUBJECTS_DIR` set; `reproduce` tcsh's `setenv: Too many
  arguments.` and status 0), FS-1507 (`--lh`, `--rh` short: `four arguments`; `reproduce` `three`), FS-1508
  (`--log`, `--nolog` with `--s` honoured; `reproduce` ignored); the shell's FS-1274, FS-1277, FS-1278 (the
  volumes crate's `script.rs`, `docs/findings/freesurfer-seg2cc.md`).
- `mris_smooth`'s defects (`larmorx_core::defects`, `docs/findings/freesurfer-mris-smooth.md`):
  FS-1136 (a curvature 2^31 histogram bins or more above the smallest: marked; `reproduce` unmarked),
  FS-1137 (`-g` with steps that never halve to 2: a count below 2 taken as the last stage; `reproduce`
  an error where FreeSurfer never ends), FS-1138 (an option's value missing: the help, status 1;
  `reproduce` the crash), FS-1139 (a name of 1,024 bytes or more taken whole; `reproduce` the abort).
- `mris_remove_intersection`'s defects (`larmorx_core::defects`, `docs/findings/freesurfer-mris-remove-intersection.md`):
  FS-1509 (an output surface not written: status 1; `reproduce` 0), FS-1510 (an option's values missing: an
  error; `reproduce` the crash, a value past the list's end taken as missing), FS-1511 (a number that does not
  parse: an error; `reproduce` 0), FS-1512 (a stand-alone option's output not written: status 1; `reproduce` 0),
  FS-1513 (`-notches`' label beyond the surface: an error; `reproduce` without the label), FS-1514 (`-notches`'
  pial surface with fewer vertices: an error; `reproduce` 0 for the coordinates past it), FS-1515 (`-remove-hah`
  to STL: status 0 and the last lines; `reproduce` 1).
- `mris_euler_number`'s defects (`larmorx_core::defects`, `docs/findings/freesurfer-mris-euler-number.md`): FS-1516
  (`-t` without its value: an error; `reproduce` the crash), FS-1517 (`-o`'s file that cannot be opened: an error;
  `reproduce` the crash), FS-1518 (`-p`'s patch not written: status 1; `reproduce` 0), FS-1519 (a surface name of
  1,019 bytes or more with `-p`: taken whole; `reproduce` the abort).
