# Provenance: larmorx-freesurfer-core

**Replica: translated from FreeSurfer's source.** This crate holds `fs.core` (queue item 3.1-22) and `fs.maths` (3.1-23, 3.1-24) of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): FreeSurfer's messages, diagnostics, program name, environment, version stamps, the ROMP switch, timers, paths, signals and the licence check's messages (`fs.core`); its matrices (float and long double), the numerics wrappers over VNL and Cephes, `fs_powell`, `fs_lbfgs`, histograms, statistics, PDFs and random fields (`fs.maths`). It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

| Rust module | FreeSurfer file | Functions and data |
|---|---|---|
| `globals` | `utils/Progname.cpp`, `utils/diag.cpp` 47-68, `utils/log.cpp` 55-58, `utils/hips.cpp` 4-5 | `Progname`; `Gprofile`, `Gvx` ... `Gvz`, `Gsx` ... `Gsz`, `Gdiag`, `Gdiag_no`, `Gdiag_no2`, `Gx` ... `Gz2`, `IMAGE_SIZE`; `errorlog`, `exceptions`, `Gerror`; `hips_cplxtor`, `hips_rtocplx`; the `static` memories of `DiagHeartbeat` and `DiagShowPctDone`; the C library's `errno`; since 3.1-27 (relay 14) `include/mri.h`'s `MRIIO_Strip_Pound` and the DICOM format probe's process state (CTN's condition stack as `larmorx_io::dicom::CondStack`, `IsDICOM`'s static name and answer; the code is fs.io's `dicom_probe`) |
| `log` | `include/log.h`, `utils/log.cpp` | the error codes, `fs::fatal`, `fs::error`, `fs::warning`, `fs::debug`, `setErrorLog` and `throwExceptions` (as `Globals` fields), `writeToErrorLog`, `errorExit`, `ErrorPrintf`, `ErrorExit` (`ErrorReturn` is `ErrorPrintf` and a return); glibc's `strerror` texts (from glibc's documented messages); the `term` colours are always empty (`termAllowsColor` returns false); `TrackedErr`, `perror_errno` and `Globals::stderr` (track A relay 47): the C library's `perror` as seen from outside (glibc 2.35 run as a black box: `EINVAL` in `errno` after the first `perror` on a write-only standard error nothing was written to), larmorx's own code, not translated; `StderrState::cxx_messages` (track D relay 52): `fs::error`'s messages counted (`std::cerr` is tied to `std::cout`, which shares C's standard output, so each flushes it: a program models what a crash keeps of standard output; libstdc++'s documented `tie`, observed with `mri_mask`), larmorx's own code |
| `diag` | `include/diag.h`, `utils/diag.cpp`, `utils/fsinit.cpp` | the `DIAG_*` bits, `DIAG_VERBOSE_ON`, `assertFailed`, `DiagInit`, `DiagPrintf`, `DiagBreak`, `DiagHeartbeat`, `DiagShowPctDone`, `check_finite`; `FSinit` and `setLocale` as far as they are seen (below) |
| `machine` | `utils/machine.cpp` | `swapDouble`, `swapLong32`, `swapFloat`, `swapShort`, `swapInt`; `swapLong64` (37-53, with fs.io's 64-bit readers, 3.1-25; FS-176); `swapUShort`, `ByteSwapBuf` (215), `ByteSwap2` (240), `ByteSwap4` (258), `ByteSwap8` (286) (track A relay 12, from track E's report; FS-261) |
| `cmdargs` | `utils/cmdargs.cpp` | `CMDargNErr`, `CMDisFlag`, `CMDsingleDash`, `CMDnthIsArg` |
| `base` | `include/base.h` | `squaref`, `squared` |
| `random` | `utils/utils.cpp` 73-162, 1557-1573; `utils/numerics.cpp` 1256-1279 | `seedHasBeenSet`, `idum`, `nrgcalls`, `setRandomSeed`, `getRandomSeed`, `getRandomCalls`, `randomNumber` (with its `static laterTime`), `compute_permutation`; `OpenRan1` (its `static` seed and generator; item 3.1-24's file, brought forward: `randomNumber`'s only source) |
| `utils` | `utils/utils.cpp` 284-306, 347-488, 711-720, 788-808, 838-849, 930-1009, 1011-1149, 1169-1490, 1521-1580, 1582-1697, 1699-1744, 1749-1830, 1881-1968, 1990-1998 | `fgetl` (with `fgets`), `StrUpper`, `StrLower`, `FileNameOnly`, `FileExists`, `FileName`, `stricmp`, `FileNamePath`, `deltaAngle`, `devIsinf`, `devIsnan`, `devFinite`, `FileNameRemoveExtension`, `FileNameExtension`, `FileNameFromWildcard`, `getMemoryUsed`, `strcpyalloc` (a `String`'s copy), `ItemsInString`, `deblank`, `str_toupper` (as `StrUpper`), `sum2stddev`, `compare_ints`, `compare_floats`, `nunqiue_int_list`, `unqiue_int_list`, `most_frequent_int_list`, `CountItemsInString`, `GetNthItemFromString`, `kth_smallest`, `quick_select`, `median`, `nint`, `nint2`, `global_progress_range` and `exec_progress_callback` (no callback is ever installed on the programs' paths: not translated beyond that), `GetVmPeak`, `GetMemUsage`, `PrintRUsage`, `WriteRUsage`, `Pi`, `halfPi`, `fastApproxAtan2fWkr`, `fastApproxAtan2f`, `ReportEntry`, `reportEntry`, `spendTimeCheckingForLogicProblem`, `copeWithLogicProblem2`, `getEnvironVar`, `directoryExists`, `directoryIsWritable`, `getBaseTempDir`, `makeTempFile`, `makeTempDir` (the file and folder made with glibc's `mkstemps` and `mkdtemp` modes, 0600 and 0700, on Unix: track A relay 52), `FindFirstMatch`; `include/const.h`'s `STR_LEN` |
| `version` | `utils/version.cpp` | `PLATFORM`, `COMPILER_NAME`, `COMPILER_VERSION` (the official build's), `ver_string`'s result, `argv2cmdline`, `VERuser`, `VERfileTimeStamp`, `VERcurTimeStamp`, `getVersion`, `getBuildStamp`, `handleVersionOption` (also as a program that keeps `argc` after it sees it: `handle_version_option_whole`, relay 53), `getAllInfo`; `FS_VERSION`, `FS_BUILD_STAMP` and `__DATE__ __TIME__` as the official programs print them |
| `fsenv` | `utils/fsenv.cpp`, `include/fsenv.h`; `include/mri.h` 80-81 | `FSENV`, `FSENVgetenv` (the colour table read by the caller's function), `FSENVfree` (dropping the value), `FSENVgetSUBJECTS_DIR`, `FSENVsetSUBJECTS_DIR`; `BVEC_SPACE_SCANNER`, `BVEC_SPACE_VOXEL` |
| `timer` | `include/timer.h`, `utils/timer.cpp` | `Timer` and its methods, `TIMER_INTERVAL_END`'s line, `currentDateTime` |
| `romp` | `utils/romp_support.cpp` (with `ROMP_SUPPORT_ENABLED` off, as built), `include/base.h` 70 | `before_main`'s thread limit, `romp_omp_get_thread_num`, `ROMP_main_started`, `initMainTimer` and `rompExitHandler` (nothing seen); `_MAX_FS_THREADS`; since relay 60 of track D `run_threads` (larmorx's: `omp_get_max_threads()` of a run's settings, stored in `Globals::threads` for the library loops FreeSurfer runs on OpenMP's threads) |
| `chklc` | `utils/chklc.cpp` | no translation: the replica checks no licence key (decision log 2026-10-19); `chklc`'s valid-key result only, and what its first call leaves in `errno` (`chklc_env`: 0, as it reads the licence file to its end with `fscanf`, unless `SURFER_SIDEDOOR` is set; measured, track A relay 53) |
| `xdebug` | `utils/xDebug.cpp`, `include/xDebug.h` | `xDbg_PushStack`, `xDbg_PopStack`, `xDbg_SetStackDesc`, `xDbg_SetCurrentNote`, `xDbg_Printf` (output off), `DebugEnterFunction`, `DebugExitFunction`; `xDbg_knMaxStackDepth`, `xDbg_knMaxDescLength`, `mCurrentStackDepth`, the stack's arrays |
| `fnv` (track A relay 14, FreeSurfer's side of the FNV hashes) | `include/fnv_hash.h` 22-44 (Bevin Brett), `include/fnvhash.h` 9-47 | `fnv_init`, `fnv_add`, `fnv_hash`; `FnvHash` (`add`, `write` twice, `operator<<`); on `larmorx_core::fnv::fnv1a_32_wide` (the algorithm's public description, main package); spec `specs/freesurfer-fnv.md` |
| `fio` | `include/fio.h` 95-112 | `TSV`'s fields (the names as byte strings), `ncols`, `nrows` (its reading and writing: `larmorx-freesurfer-io::fio`, 3.1-25) |
| `matrix` | `include/matrix.h`; `utils/matrix.cpp` 61-147, 150-181, 298-587, 587-710 | `MATRIX`, `VECTOR`, `MatrixBuffer`, `MATRIX_RELT`, `MATRIX_CELT`, `MATRIX_REAL`, `MATRIX_COMPLEX`, `MATRIX_SYM`/`UPPER`/`LOWER`; `MatrixStats`, `stats_compare`, `matrixStatsExitHandler`, `noteMatrixAlloced` (nothing seen: it returns at once), `MatrixCopy`, `MatrixAlloc_old`, `MatrixAlloc_new`, `use_new_MatricAlloc` (as `Globals::matrix_alloc_old`), `MatrixAlloc_wkr`, `MatrixAlloc2_wkr`, `MatrixFree`, `MatrixMultiplyD`; FS-13 to FS-16 |
| `affine` | `include/affine.h` | `AffineVector`, `AffineMatrix`, `SetAffineVector`, `GetAffineVector`, `GetFloorAffineVector`, `SetAffineMatrix`, `GetAffineMatrix`, `AffineMatrixFree`, `AffineMatrixAlloc`, `AffineMatrixCopy`, `AffineMV`, `AffineMM` (the SSE branch, as built); FS-17's conversion |
| `dmatrix` | `include/dmatrix.h`; `utils/dmatrix.cpp` 290-850 | `DMATRIX`, `DVECTOR`, `DMatrixCheckDims`, `DMatrixAlloc`, `DMatrixFree`, `DMatrixMultiply`, `DVectorDot` (x87 `long double` through `larmorx_core::x87::F80`), `DMatrixPrintFmt`, `DMatrixPrint`, `DMatrixCompareFMatrix`, `DMatrixCopyFMatrix`, `DMatrixCopy`, `DMatrixTranspose`, `DMatrixAddMul`, `DMatrixScalarMul`, `DMatrixSubtract`, `DMatrixAdd`, `DMatrixConstVal`, `DMatrixZero`, `DMatrixMaxAbs` |
| `histo` | `include/histo.h`; `utils/histo.cpp` | `HISTOGRAM`, `HISTOGRAM2D`, `MAX_BINS`; the 55 reached functions: `HISTOfree`, `HISTOrealloc`, `HISTOalloc`, `HISTOcopy`, `HISTOclear`, `HISTOclearCounts`, `HISTOadd`, `HISTOsubtract`, `HISTOclearBins`, `HISTOsmooth`, `HISTOfindLastPeak`, `HISTOfindFirstPeak`, `HISTOfindValley`, `HISTOfindLastPeakInRegion`, `HISTOfindHighestPeakInRegion`, `HISTOplot`, `HISTOaddSample`, `HISTOfindPreviousValley`, `HISTOfindNextValley`, `HISTOfindNextPeak`, `HISTOfindPreviousPeak`, `HISTOfindStartOfPeak`, `HISTOfindEndOfPeak`, `HISTOfindCurrentPeak`, `HISTOfillHoles`, `HISTOtotalInRegion`, `HISTOtotal`, `HISTOclearZeroBin`, `HISTOfindBinWithCount`, `HISTOfindBin`, `HISTOgetCount`, `HISTOcorrelate`, `histoComputeLinearFitCorrelation`, `HISTOfindLinearFit`, `HISTOlinearScale`, `HISTOthreshSum`, `HISTOmakePDF`, `HISTObins`, `HISTOcount`, `HISTOvalToBin`, `HISTOinit`, `HISTOfindMedian`, `HISTOmakeReverseCDF`, `HISTOmakeCDF`, `HISTOrobustGaussianFit`, `HISTOabs`, `HISTOgetEntropy`, `HISTOsoapBubbleZeros`, `HISTO2DfindBin1`, `HISTO2DfindBin2`, `HISTO2DgetCount`, `HISTOcomputeFWHM`, `HISTOwriteTxt`, `HISTOsumNorm`, `HISTOcumsum`; `include/macros.h`'s `MIN`, `MAX`, `EVEN`, `FZERO`, `DZERO` as they evaluate; FS-17 to FS-24, FS-50, FS-51 |
| `matrix` (3.1-24) | `utils/matrix.cpp` 717-842 | `MatrixMultiply_wkr` (`MatrixMultiply`; the product's body shared with `MatrixMultiplyD`) |
| `matrix_ops` | `include/matrix.h` 193-297; `utils/matrix.cpp` 844-880, 892-926, 1072-1195, 1232-1272, 1359-1543, 1586-1602, 1673-1690, 1931-1963, 2289-2313, 2342-2356, 2444-2462, 2530-2551, 2582-2602, 2638-2774, 2848-2911, 3039-3065, 3162-3172, 3428-3501, 3543-3612 | `MatrixPrint`, `MatrixPrintFmt`, `MatrixIdentity`, `MatrixTranspose`, `MatrixAdd`, `MatrixSubtract`, `MatrixScalarMul`, `MatrixClear`, `MatrixSquareElts`, `MatrixDiag`, `MatrixCopyRegion`, `MatrixCopyRealRegion`, `MatrixCopyImagRegion`, `MatrixRealToComplex`, `MatrixIsSymmetric`, `MatrixReallocRotation`, `MatrixAllocRotation`, `VectorLen`, `VectorDot`, `VectorDistance`, `MatrixIsZero`, `VectorCrossProduct`, `VectorTripleProduct`, `Vector3Angle`, `XYZ_NORMALIZED_LOAD`, `XYZApproxAngle_knownLength`, `MatrixCheck`, `MatrixReshape`, `MatrixTrace`, `MatrixConstVal`, `MatrixZero`, `MatrixSumElts`, `MatrixNormalizeColScale`, `MatrixNormalizeCol`, `MatrixSimilarityTransform`, `GaussianMatrix2`, `GaussianMatrix`; the macros `VECTOR_ELT`, `RVECTOR_ELT`, `V3_X`/`Y`/`Z`, `V3_DOT`, `MatrixClone`, `VectorClone`, `X_ROTATION`/`Y`/`Z`, `XYZ`; FS-25 to FS-28, FS-31 |
| `matrix_ops` (relay 59 of track D) | `utils/matrix.cpp` 878 | `MatrixPrint`'s last `fflush(stdout)`: standard output (`out`) flushed after the matrix (it flushed the matrix's own file) |
| `matrix_ops` (3.1-23) | `utils/matrix.cpp` 183-296, 1604 | `MatrixQRdecomposition`, `MatrixInverse` (real and complex), `MatrixDeterminant`; FS-33 |
| `numerics` | `utils/numerics.cpp` 1091-1219 | `OpenLUMatrixInverse`, `OpenQRdecomposition`, `OpenMatrixDeterminant` (on the main package's `float` VNL: `larmorx_core::vnl_fixed`, `larmorx_core::vnl_qr::Qr<f32>`, item 3.1-07); FS-33 |
| `numerics` (3.1-23, 3.1-24) | `utils/numerics.cpp` 69-110, 846-926, 980-1089, 1683-1727; `include/numerics.h` | `ConvertFromFloatToVNLDouble`, `ConvertFromVNLDoubleToFloat` (vector and matrix forms), `OpenDFPMin`, `OpenPowell`, `OpenPowell2`, `vector`, `matrix`, `free_vector`, `free_matrix` (`NrVector`, `NrMatrix`; the frees are their drop), `NR_END`; FS-34, FS-35, FS-36, FS-38, FS-39 |
| `fs_vnl` (3.1-23) | `utils/fs_cost_function.cpp`, `utils/fs_powell.cpp`, `utils/fs_lbfgs.cpp`, `utils/fs_lbfgs_subject.cpp`, `utils/fs_lbfgs_observer.cpp`; `include/fs_vnl/*.h` | `fs_cost_function` (both constructors, `f`, `gradf`, `copyFromVNLToFloat`; `compute` as VNL's base class has it), `fs_powell` (`minimize` with `fs_powell_1dfun`, `set_linmin_xtol`, `set_initial_step`, `pub_report_eval`; relay 46 of track C: a subclass's own `f` in `double`, `FsCostFunction::with_double`, as `mri_robust_register`'s `my_cost_function`, and the minimizer's return when such a cost ends the program), the global `powell_iteration_func` (as `FsFunctions::powell_iteration`), `fs_lbfgs` (`init_parameters`, `minimize`), `fs_lbfgs_subject` (its one observer), `fs_lbfgs_observer` (`update`, the step function and user callback as `FsFunctions` methods, `getNumberOfOptimalUpdates`); on the main package's VNL (`larmorx_core::vnl_minimize`, `larmorx_core::vnl_lbfgs`, item 3.1-07): this crate contains no VXL code; FS-35, FS-37 |
| `matrix_decomp` (3.1-24) | `utils/matrix.cpp` 1611-1697, 1779-1919, 2464-2524, 2792-2825, 3613-3658 | `compare_evalues` (with `qsort` as a stable merge sort), `EIGEN_VALUE`, `MatrixCalculateEigenSystemHelper`, `MatrixEigenSystem`, `MatrixSVD`, `MatrixSVDEigenValues`, `MatrixSVDInverse` (`TOO_SMALL`), `MatrixConditionNumber`, `MatrixNSConditionNumber`, `MatrixPseudoInverse`, `MatrixSVDPseudoInverse`; FS-40, FS-43 to FS-46 |
| `numerics` (3.1-24) | `utils/numerics.cpp` 930-978, 1225-1248 | `OpenEigenSystem`, `OpenNonSymmetricEigenSystem`, `OpenSvdcmp` (on `larmorx_core::vnl_eigen` and `larmorx_core::vnl_svd_f32`; VNL's `vnl_svd.hxx` failure lines with the official build's ITK path); FS-41, FS-42, FS-47, FS-48 |
| `matrix_io` (3.1-24) | `utils/matrix.cpp` 991-1050, 2179-2287, 2775-2790; `utils/fio.cpp` 169-193 | `MatrixReadTxt`, `MatrixAsciiWriteInto`, `MatrixAsciiReadFrom`, `MatrixReadFrom`, `MatrixWriteTxt`; `freadInt`, `freadDouble` (as `MatrixReadFrom` reads; `fio.cpp`'s readers on C streams are `larmorx-freesurfer-io::fio`, 3.1-25); FS-49 |
| `randomfields` (3.1-24) | `include/randomfields.h`; `utils/randomfields.cpp` 34-45, 73-87, 100-108 | `RFS`, `RF_UNIFORM` ... `RF_CHI2`, `RFname2Code`, `RFspecInit`, `RFspecSetSeed` (the generator through `RfGenerator`: GSL's code never comes here) |
| `cscan` | none (larmorx's own) | the C library's `scanf` conversions `%f`, `%lf` (3.1-25: the same scanner, rounded to double; `validation/probes/fs-io/scanf_lf.c`) and `%d` as glibc 2.35 behaves, written from the C standard and black-box measurements (`validation/probes/fs-maths/scanf/`), no glibc code; a whole call's directives (`Scanf`: text, white space, `%d`, `%f`, `%lf`, `%s`) with glibc's return values and `errno` at the end of the input, measured by the open `validation/investigations/glibc-scanf-probe/` (track D's) and `validation/investigations/glibc-stdio-probe/scanf_end.c` (relay 14; its 2,120 lines in `tests/data/glibc_scanf_end.txt`); a read that fails (a directory's `EISDIR`) leaves its `errno` as the call's (`Stream::read_error`, relay 37: observed through the fs.io probe's `sxl` on a folder) |
| `prime` | `utils/prime.cpp` 20-235 | `GetPrimes`, `GetPrimeFactors`, `CompareFactors` (as a sort of integers), `GetClosestPrimeFactor`, `GetClosestPrimeFactorLess`; FS-32 |
| `pdf` | `utils/pdf.cpp` 26-61 | `PDFtodSeed`, `PDFgaussian`; FS-29, FS-30 |
| `spline` (3.1-54, `fs.spline`) | `utils/numerics.cpp` 1287-1312, 1417-1535, 1572-1611, 1648-1680; `include/numerics.h` 28-30 | `OpenSpline`, `OpenSplint`, `SplineCubicSet`, `SplineCubicValue`, `d3_np_fs` (John Burkardt's routines, below), `SPLINE_USE_QUADRATIC`, `SPLINE_USE_FIRST_DERIVATIVE`, `SPLINE_USE_SECOND_DERIVATIVE`; FS-103 |
| `sse` | none (larmorx's own) | SSE2's NaN rules for the official build's arithmetic (the porting guide's "NaN bits are part of the output") |
| `argparse` (3.1-21, track A relay 18) | `utils/argparse.cpp`, `include/argparse.h` (FreeSurfer's own, derived from Hilton Bristow's argparse; 23 % of its tokens shared with hbristow/argparse 43edb8ac, track C's count) | `ArgumentParser` (`addArgument` twice, `addHelp`, `parse`, `exists`, `retrieve`, `unstrip`, `insertArgument`), `Argument` (its constructors, `validate`, `canonicalName`, `typeName`), `verifyOption`, `strip`, `stob`; libstdc++'s `std::stoi` and `std::stof` (from the C++ standard and glibc's documented `strtol`/`strtof`, the scanner of `cscan`); FS-411 |
| `ret` | none (larmorx's own) | the result of a function with an optional output (`T *F(..., T *dst)`) |
| `cstd` | none (larmorx's own) | the C library's `atoi`, `atof`, `sscanf`'s `%lx`, `printf`'s `%W.Pf` and one `double` conversion `%f`, `%e`, `%g` with flags (`%e`/`%g` with 3.1-25's `TSV::print`), x86-64's double-to-int conversion, written from the C standard and glibc's documented behaviour |
| `cglob`, `ctime`, `system` | none (larmorx's own) | the C library's `glob` and `fnmatch` (from POSIX), `gmtime_r`, `localtime` (with its zone's abbreviation, `tm_zone`: RFC 8536's abbreviation table, POSIX's `TZ` names; track A relay 58, for `date`'s C-locale text) and `strftime("%c")` in the C locale (from POSIX's `TZ`, RFC 8536's TZif files and two behaviours of glibc 2.35 measured against it, `validation/investigations/freesurfer-core/ctime_probe.py`: 180,240 cases, 0 differ; the zone's first read and the `errno` it leaves, relay 79, observed with `validation/investigations/glibc-zone-errno/`), `getpwuid(geteuid())`, `uname`, `getcwd` (from `/proc`, `/etc/passwd` and the environment); no C library source |
| `run` | none (larmorx's own) | what `larmorx-freesurfer` gives a program (queue item 3.1-01); since relay 44 of track A, on Windows a variable's name in any ASCII case is the same variable (Windows' own rule) |
| `pathsep` | none (larmorx's own; relay 44 of track A) | the folder separator of file names: `/` everywhere, `\` too on Windows only (FreeSurfer runs where `/` is the only one), used by every name function that splits a name at its folders (`utils`' `FileNameOnly`, `FileName`, `FileNamePath`, argparse's program name; fs.io's and fs.surf's name functions) |
| `alloc` (track A relay 36) | none (larmorx's own) | the C library's `calloc` as the port models it: sizes past the address space fail, zeros not touched until written (glibc's fresh pages), the machine-dependent size (16 GiB) of FS-756 and FS-760; since 2026-11-22 (track A's relay 48 and track C's relay 42, which found it each; merged in batch 76) the fallibility probe runs only for more than 32 MiB, above glibc's largest dynamic mmap threshold, so a freed probe never moves later buffers onto the heap (memory only, the same results) |

Third-party code in these files (CLAUDE.md rule 3): none; each carries MGH's notice
(`Copyright © 2021 The General Hospital Corporation (Boston, MA) "MGH"`) or none (`Progname.cpp`,
`hips.cpp`, `fsinit.cpp`: FreeSurfer's own, Part B as far as MGH holds the rights,
`docs/freesurfer/third-party.md` §2).

Third-party code in the part 2 files: `kth_smallest` and `quick_select` are N. Devillard's 1998
public-domain code (Wirth's algorithm; Numerical Recipes' description; TP-07, the placement table's
P-06), translated here from FreeSurfer's copy as part of `utils.cpp`; the placement table puts
Devillard's own code in the main package (the permissive track, from its own upstream), which this
translation may then be checked against or replaced by. `OpenRan1`
calls VXL's `vnl_random` (TP-01, BSD-3-Clause), which this crate does not contain: it reaches the
main package's port (`larmorx_core::vnl_random`, queue item 3.1-04) through `random::Ran1Source`
(relay 82 of track D: `fill_unit` and `OpenRan1::draw_many`, many draws at once, the same numbers).

`utils.cpp`'s `DListStats` (lines 1832-1865) is in `utils` (`dlist_stats`, its sums in x87 `long
double` through `larmorx_core::x87::F80`); `OpenRan1` draws from `larmorx_core::vnl_random` by
default (`random::vnl_source`). Still to translate in `fs.core` (each comes with the module or
item that needs it): the unreached functions of these files (static reach, `code.md` §6:
`IntSqrt`, `StrReplace`, `FileType`, `FileNumber`, `mad`, `FindMatches`, `GetVmSize`,
`PrintMemUsage`, `SetProgressCallback`, `FSENVprintenv`, `xDbg_Init` and the other `xDbg_*`, ROMP's
statistics, ...).

`cname` (larmorx's own, 3.1-25 piece 2): a C `char[STRLEN]` name field with ISO C's `strcpy`,
`memset` and `strlen` (the bytes after a name kept), for `VOL_GEOM::fname` and `MRI_FRAME::name`.

Third-party code in `spline` (item 3.1-54; `docs/freesurfer/third-party.md` TP-04, the placement
P-09): `SplineCubicSet`, `SplineCubicValue` and `d3_np_fs` are **John Burkardt's** (Florida State
University) spline routines of about 2006, which FreeSurfer's file credits ("Original Author: John
Burkardt, http://www.csit.fsu.edu/~burkardt/cpp_src/spline/spline.html", his comments kept), as
FreeSurfer converted them to `float` and made `SplineCubicValue` constant outside the knots;
`OpenSpline` and `OpenSplint` are FreeSurfer's wrappers. Burkardt's page and code of 2006 state no
licence; his releases of about 2010 to 2022 are under the GNU LGPL, his current one under the MIT
licence (read 2026-11-12; `d3_np_fs` is identical in all of them, the 2006 `SplineCubicSet` in the
2012 one; third-party.md §9, P-09). The user decided (2026-11-12) that this replica is published with
FreeSurfer's code, crediting Burkardt here and in `crates-freesurfer/NOTICE`. Translated from
FreeSurfer 8.2.0's copy (`utils/numerics.cpp`, SHA-256
`a40443aad70cd37f1ccd6c75a7891d2bf8760a16dafe594ef03c50c0a0039009`), with the official build's
code (the unit oracle's `numerics.cpp.o`, disassembled) for what C leaves open: `float` divisions by
the `double` constants 3.0 and 6.0 (the source's `double` steps, the same bits as the `float`
division the build makes), `SplineCubicValue`'s mixed steps, and the operand order of each operation
where two NaNs can meet (the source's order, but `d3_np_fs`'s products with the super-diagonal,
`a[0 + i * 3] * xmult` and `x[i + 1] * a[0 + (i + 1) * 3]` in the build). Not reproduced (reached by
no FreeSurfer caller): `SplineCubicValue` with one knot and a NaN point reads `t[-1]` (here the
point, quieted, as larmorx's clean room gives it), `d3_np_fs` of order 0 divides `x[-1]` (here the
empty solution). Validation: `validation/investigations/freesurfer-spline-replica-check/`.

## Changes from the originals

- Process-wide globals are fields of `Globals`, one value per program run.
- Where FreeSurfer exits, the functions return `log::Fatal`, which the program turns into its exit
  status (the code's low 8 bits).
- Variadic messages are formatted by the callers; the functions take the formatted text.
- (`fs.maths`) A function with an optional output takes it as `Option<&mut T>` and returns
  `ret::Ret` (the new object, the caller's, or `NULL`); where FreeSurfer's callers pass one object
  as input and output and the aliasing changes the arithmetic (`HISTOsmooth`), an `_in_place` form
  does what the C code does. Matrices keep FreeSurfer's array layout (two unused floats, one-based
  rows, complex pairs), so a mixed real/complex access reads the floats FreeSurfer's does.
- (`fs.maths`) `exp`, `log` and `pow` go through `larmorx_core::math::Libm` (correctly rounded by
  default, glibc 2.35's with `reproduce`); in the C++ files a function of a `float` argument is
  C++'s `float` overload (`expf`, `sinf`, `cosf`, `sqrtf`), as `<cmath>` makes it (`GaussianMatrix`,
  `MatrixReallocRotation`). `acos` is larmorx's correctly rounded one in both modes until glibc's is
  ported (queue item 3.1-08).
- (`fs.maths`, 3.1-24) The float matrices' arithmetic follows SSE2's NaN rules on every platform
  (`sse`); `PDFgaussian` draws from the C library's 48-bit generator through
  `larmorx_core::drand48` (POSIX's definition, `Globals::drand48`). Item 3.1-24's remaining
  pieces: `OpenSpline` and `OpenSplint` (with Burkardt's spline: item 3.1-54, `spline`, 2026-11-13),
  `numerics.cpp`'s GSL functions (item 3.1-53 in `larmorx-gpl`, never here), `randomfields.cpp`'s
  `RFsynth` and `RFdrawVal` (GSL's distributions: items 3.1-05 and 3.1-53) and `RFglobalStats`
  (`MRI` volumes: `fs.volume`).
- (`fs.maths`, 3.1-24) `MatrixMultiply`'s float sums keep the official build's operand order where
  two NaNs meet (`m2`'s element first in each product; blocks of four sums `val + p0`, `p1 + val`,
  `p2 + val`, `val + p3`: GCC 8.4.0's vectorised loop, from the unit oracle's `matrix.cpp.o`).
- (`fs.maths`, 3.1-23) The histograms' arithmetic follows SSE2's NaN rules where a NaN can reach an
  output, in the official build's operand order (`HISTOadd`'s blocks of four and its swapped tail,
  `HISTOtotalInRegion`'s and `HISTOmakePDF`'s vectorised sums, `HISTOlinearScale`'s `offset + max
  scale`, the soap bubble's middle bins, the correlations' products first: from the unit oracle's
  `histo.cpp.o`; `specs/freesurfer-maths.md` §21); `HISTOadd(h1, h2, h1)` and `HISTOadd(h1, h2, h2)`
  are `histo_add_into_first` and `histo_add_into_second` (the official build adds those one bin at a
  time). FS-50 (`HISTOabs`' impossible bin count: an error, rule B) and FS-51 (the robust fit's search
  over sigma that cannot advance: both modes an error) are new.
- (`fs.maths`, 3.1-24) The eigensystems and the SVD refuse matrices with infinite or NaN entries in
  both modes (FS-47, FS-48; ITK-112 for the non-symmetric one): VNL never returns on many of them,
  and the main package's ports cannot yet tell such a loop from a failure.
- (`fs.maths`) Not translated: the unreached functions of these files (static reach: `HISTOdump`,
  `HISTOcrunch`, `HISTOinvert`, `HISTOnormalize`, `HISTOcompose*`, `HISTOfillZeros`, `HISTOmul`,
  `HISTO*PeakRelative`, `HISTOfindFirstPeakInRegion`, `HISTOcountPeaksInRegion`,
  `HISTOaddFractionalSample`, `HISTOclearBG`, `HISTOvalToBinDirect`, `HISTOvalToCount`,
  `HISTOwriteInto`, `HISTOreadFrom`, `HISTOgaussian*`, `HISTOscalarMul`, `HISTOscalarAdd`,
  `HISTOfindMaxDerivative`, the other `HISTO2D*`, `HISTOrmsDifference`, `HISTOearthMoversDistance`,
  `HISTOksDistance`, `HISTOerase*`, `HISTOisPeak`, `HISTOwrite`; `DMatrixTest`). Item 3.1-23 is
  complete (`fs_vnl`, 2026-11-13). `fs_lbfgs`'s `check_derivatives_` branch (a finite-difference
  check of the gradient) is not translated: FreeSurfer's only caller never sets it.
- (`fs.maths`, 3.1-23) The double matrices' `double` arithmetic follows SSE2's NaN rules in the
  official build's measured operand order (`DMatrixAddMul`, `DMatrixMultiply`'s products,
  `DListStats`' squares), and `DVectorDot` takes `v1`'s element as the x87 multiplication's memory
  operand (a signalling NaN kept signalling), as GCC 8.4.0 compiled it.
- (`fs.maths`, 3.1-23) The C function pointers the minimizers take (cost, gradient,
  `powell_iteration_func`, the observer's step function with its `void *` data, the user callback)
  are one trait, `fs_vnl::FsFunctions`, so a program's functions can share their state; the
  parameter arrays keep Numerical Recipes' 1-based indexing, their unset element 0 given as 0.
  FS-37's crash is not reproduced: `reproduce` gives the starting point there and `OpenDFPMin` stops.
- The defects FS-01 (a NUL byte after the C-style error messages), FS-02 (`PROFILE`'s undefined
  conversion) and FS-03 (`assertFailed`'s deliberate segmentation fault) are corrected by default
  and reproduced with `reproduce` (`docs/findings/freesurfer-core.md`).
- `FSinit`'s locale is not set (numbers are written as in the C locale, which FreeSurfer's chosen
  locales keep) and its warning about a missing locale is not printed; its one-thread default is
  reported (`diag::fs_init`) for the programs whose arithmetic depends on their thread count.
- `assertFailed`'s endless loop under `FREESURFER_HANG_ON_ASSERT` is not reproduced.
- Part 2: the defects FS-04 (unseeded numbers from the clock), FS-05 (`FREESURFER_SEED`'s
  uncaught exception), FS-07 (the version options' argument loop), FS-10 (empty integer lists) and
  FS-12 (`nint`'s undefined conversion) are corrected by default and reproduced with `reproduce`;
  FS-06 (the arctangent's lookup outside its table), FS-08 (`FSENVgetenv`'s unset memory), FS-09
  (the median of an empty list) and FS-11 (fixed stack buffers) are memory errors, filled
  deterministically in both modes with a notice (`docs/findings/freesurfer-core.md`).
- `OpenRan1`'s generator is installed by the program (`random::Random::set_source`) rather than
  being a `static` object; its thread-0 check is not needed (the replica draws on one thread).
- `Timer` reads the monotonic clock (FreeSurfer's `high_resolution_clock` is libstdc++'s wall
  clock); `getMemoryUsed` reads `/proc/self/status` itself instead of running `grep` and `cut`
  through a shell; `PrintRUsage` reads `getrusage`'s counters from `/proc`; the temporary names'
  six characters come from larmorx's own unpredictable choice instead of glibc's.
- The licence check is not translated (decision log 2026-10-19).
- (track A relay 12) `log::error_exit_code` (`fs::detail::errorExit` as `fs::fatal`'s destructor calls
  it) takes the error stream and mutable `Globals`: FS-263 (exceptions on, a nonzero code: FreeSurfer
  terminates from the destructor; by default `Fatal::Throw(code)` reaches the caller, `reproduce`
  writes libstdc++'s `terminate called after throwing an instance of 'int'` and ends with 134);
  `log::fatal` and `utils::get_base_temp_dir`, `make_temp_file`, `make_temp_dir` take `&mut Globals`
  with it. `matrix_ops::xyz_approx_angle_known_length`'s third product is `z2 * n.z`, the official
  build's order (`docs/findings/freesurfer-maths.md`).

## Relay 16 (track A)

- `matrix.rs`: `MatrixMultiply`'s float sum reads a row of fewer than 17 elements onto the stack (track D
  relay 32, speed only: the same `dot_float` on the same values). `Matrix::negative`, FS-13 under `reproduce` (`utils/matrix.cpp`'s `MatrixAlloc_new` 394-516: the block
  size's arithmetic for negative sizes, measured with `validation/probes/fs-maths/matrixalloc_negative.cpp`).
- `matrix_io.rs`: `MatrixReadFrom`'s FS-49 under `reproduce` (`Slot`: `utils/fio.cpp`'s `freadInt` and `freadDouble`
  as the official build lays out their variables, track E's amended spec §18.2).
- `numerics.rs`: `OpenEigenSystem`'s FS-47 and `OpenSvdcmp`'s FS-48 under `reproduce` (the main package's
  `vnl_eigen::symmetric_eigensystem_f32_full`, `vnl_svd_f32::vnl_svd_f32_full`).

## Relay 18 (track A)

- `argparse.rs`: the name index (`std::unordered_map`) kept in the order the names are added: FreeSurfer's order is
  libstdc++'s hash buckets (the system's C++ library decides them), which only the duplicate-name message and
  `unstrip`'s choice between two names that strip alike depend on (no configuration of the seven programs has two;
  the probe compares those lines apart). `Any`'s held values as `Value`, `castTo`'s `bad_cast` as a type check;
  `outputHelpXml` passed in (`HelpFn`; `output_help_xml` is `help_xml`'s renderer); `exit(0)` as `Fatal::Exit(0)`.

## The XML help renderer (relay 21 of track A): `src/help_xml.rs`

`utils/fsPrintHelp.cpp` (FreeSurfer 8.2.0): `outputHelpDoc`, `outputHelp`, `outputHelpXml`, `printName`,
`printContents`, `tagNameIs`, `wrdLen`, `toUpperCase`, `replaceUnderscore`, translated. libxml2 2.7.7
(FreeSurfer's `packages/xml2`, MIT: Daniel Veillard) is not translated: a pure-Rust reader written from its
behaviour (the tree `xmlParseMemory` builds for a well-formed document: `parser.c`'s entity override,
SAX2's text and CDATA nodes, `xmlNodeListGetString`, `xmlDocGetRootElement`, the encodings it converts)
gives the same values; libxml2's error messages for texts that are not well formed are not reproduced
(a line of larmorx's instead). FS-434 (both modes print nothing), FS-435 and FS-436 (corrected by
default) are larmorx's choices.

Changes in relay 24 of track A (2026-11-14): `utils::median`'s even mean in the official build's
order (`(q2 + q) * 0.5f` through `sse`'s NaN rule: of two NaNs the second selection's; from the
disassembly track D read and the open core probe's observed bits); `histo_alloc` and `histo_realloc`
of a negative count set `errno` to ENOMEM as glibc's failing `calloc` does (FreeSurfer's message then
starts `error: Cannot allocate memory`); FS-450 (`utils/numerics.cpp` 1225-1247 through
`utils/matrix.cpp` 1779-1830: `MatrixSVD` and `MatrixSVDEigenValues` of a matrix without columns
crash in VNL's LINPACK `ssvdc`): by default the empty decomposition, `reproduce` the program's end
with status 139 (`docs/findings/freesurfer-maths.md`, "Relay 24").

Changes for relay 33 of track A: `VERuser` and `getAllInfo` set `errno` 0 (glibc 2.35's `getpwuid`,
whether it finds the user or not; `system::passwd_name`); their callers (`FSENVgetenv`,
`handleVersionOption`, argparse's `--all-info`) pass the program's globals.

## Relay 41 (track A)

- `matrix.rs`: FS-926: `MatrixAlloc_new`'s one block (`utils/matrix.cpp` 394-516: the header, `rows + 1` row
  pointers and the numbers, each part rounded to 64 bytes) noted above 256 MiB and refused above `MACHINE_BYTES`
  (the port keeps no row pointers; `docs/findings/freesurfer-io.md` Part 36).
- `matrix_io.rs`: FS-924: `MatrixReadFrom` (`utils/matrix.cpp` 2255-2287) under `reproduce` stops at the first number
  past the file's end when 2^20 or more follow (FreeSurfer prints `freadDouble: fread failed` for each).

## Relay 43 (track A)

`VectorCrossProduct` and `VectorTripleProduct` (`matrix_ops`) follow `matrix.cpp.o`'s operand orders, which decide
which NaN a product or sum of two keeps: the cross product's second element `z1*x2 - z2*x1`, each triple-product term
the cross term times its element of `v3`, the second term plus the first, then the third plus that (new `pub fn
triple_product` on the nine elements, used by fs.gca's node volumes). `DMatrixAddMul`'s order (`dmatrix.cpp.o`) was
checked for track C: unchanged.

## Relay 59 (track A)

- `matrix.rs`: `mul4x4_vec4`, `rows4x4`, `mul_rows4`: `MatrixMultiply` of a 4 x 4 real matrix and a 4 x 1
  real vector for loops over many voxels (speed only: the same `dot_float` on the same values, the rows
  read once). `utils.rs`: `nint`'s conversion inline, `x as i32` for `x.trunc() as i32` within the int
  range (the same values, no `trunc` call).

## Relay 68 (track A)

- `globals.rs`: `GcamCalls` and `gcam_call` (`include/gcamorph.h` 50 and the counters' definitions it
  declares: `gcamLogLikelihoodEnergy_nCalls` and `_tsec` and the nine others, 0 at start), shared by the
  copies of the globals that threads take; `mri_ca_register` prints them at its end.

## Relay 83 (track A)

- `cstdout.rs` (moved here from the topology crate, track C's relay 68; no FreeSurfer code): a program's standard output passed on
  when the C library would write it, for every program; on a terminal line by line (`by_lines`).
