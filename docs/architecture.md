# Architecture

How the code is organised and the conventions every tool follows. The plan behind it is [PLAN.md](../PLAN.md) §2 and §4–§5; decisions are in [decision-log.md](decision-log.md).

## Layers

```
 Python users / larmorprepx
        │  lx.Image, lx.load/save, lx.<family>.<tool>(...)        python/larmorx (pure Python)
        ▼
 larmorx._core (PyO3, abi3)   numpy arrays in and out, no copies, GIL released    crates/larmorx-py
        ▼
 Rust crates                                                                       crates/larmorx-*
   larmorx-core      Affine, Grid3, Image<T, D>, DynArray/DynImage, element types, thread pools,
                     small linear algebra (incl. vnl's SVD inverse, bit-exact with ITK, and
                     vnl's float SVD solve), correctly rounded math (CORE-MATH ports) and
                     glibc 2.35's own functions for `reproduce` (`math::*_glibc`)
   larmorx-io        file formats: NIfTI (nibabel and ITK semantics), ITK transform files
   larmorx-transform ITK transforms: matrix-offset family, displacement fields, composites, -t chains;
                     nitransforms chains (RAS) and fMRIPrep's one-shot BOLD resampler
   larmorx-interp    the ITK interpolators (linear, nearest, B-spline, Gaussian, label, windowed sinc);
                     SciPy's map_coordinates and spline prefilter (ndimage)
   larmorx-image     ITK image filters on D-dimensional volumes: thresholds, Otsu, histograms
                     and quantiles, intensity rescaling, recursive and discrete Gaussians
                     (smoothing, Laplacian, gradient magnitude), median, binary and grayscale
                     morphology with ITK's ball, connected components and relabelling, label
                     contours, Danielsson and signed Maurer distance maps, ITK's float
                     comparisons, ITK grids with start indices, ShrinkImageFilter, B-spline
                     lattices (scattered-data fit, evaluation, refinement), vnl's FFT, N4,
                     box mean and variance, adaptive non-local means denoising
   larmorx-ants      ANTs tools (antsApplyTransforms, ImageMath, ThresholdImage, MultiplyImages,
                     SmoothImage, ResampleImageBySpacing, ResampleImage,
                     N4BiasFieldCorrection, DenoiseImage), images as ANTs
                     programs read and write them, ITK's identity resampling in 2-4D (double
                     or float coordinates), the original command lines
   larmorx-afni      AFNI-compatible tools, clean-room (3dTshift, 3dAutomask, 3dUnifize), AFNI's
                     NIfTI rules, an FFT, connected clusters, a sliding window of ranked values
   larmorx-cli       the multicall `larmorx`/`lx` command line (original tool syntax), and
                     `replica`: running a tool's replica from another package as a separate
                     program
   larmorx-mri       clean-room MRI tools named by function: head-motion correction
                     (mcflirt-compatible `hmc`)
   larmorx-optim     SciPy's optimizers: curve_fit with bounds (least_squares' trust-region
                     reflective method, approx_derivative, the covariance)
   larmorx-workbench Connectome Workbench's surface commands (`wb_command`), clean-room: GIFTI as Workbench
                     reads and writes it, metrics, surfaces, the nearest triangle of a surface (a tree of
                     boxes, single-precision arithmetic with Workbench's bits), a compressor for arrays
                     of numbers
   larmorx-surface-registration  larmorx's own registration of cortical surfaces on the sphere, in
                     MSM's place: nested icosahedral meshes, a continuous energy that cannot fold,
                     Gauss-Newton steps; `larmorx surface register`, `lx.surface.register`
   (next)            larmorx-mesh
```

- **The Rust crates know nothing about Python.** Bindings live only in `larmorx-py`, so the same code serves the standalone CLI and Rust users.
- **No Rust objects cross into Python.** The extension takes and returns numpy arrays and plain dicts; the Python layer turns them into dataclasses (`Image`, `NiftiHeader`). This keeps the separate `larmorx-freesurfer` wheel interoperable (PLAN.md §2.2) and keeps Python objects picklable and inspectable.
- **Format-independent types in `larmorx-core`; formats in `larmorx-io`.** An `Image` is data plus an affine; format headers (`NiftiHeader`) live with their format, and the Python `Image` carries the header only as metadata.
- **Replicas from other licence families are separate programs** (`docs/licensing.md`). `crates-nc/` and `crates-gpl/` (tedana's `t2smap` since 2026-11-08; later Workbench) build their own command-line program; the main package runs it as a child process and exchanges files with it, and never links or imports it. **Replicas the main package's licence allows are built in** (the AFNI replicas since 2026-10-29, `crates/larmorx-afni-replica`): the command line runs them in its own process, the Python wrappers through `larmorx._core.replica_run_builtin`, with the same arguments, directory and environment table a separate program would get. The registry (`Location::Builtin` or `Location::Program`), the search for a program and the choice between implementations live once in Rust (`larmorx_cli::replica`); the Python wrappers use them through `larmorx._core` (`larmorx/_replica.py`).

## Data conventions

| Topic | Convention |
|---|---|
| World space | RAS+ millimetres (x → Right, y → Anterior, z → Superior), as NIfTI and nibabel. LPS+ (ITK/ANTs) only at the `lx.ants` boundary: `Affine::ras_to_lps` |
| Indexing | `data[i, j, k, t, ...]`, as nibabel; arrays read from files are Fortran-ordered (i fastest), so they map to disk without copies |
| Affines | f64, row-major `[[f64; 4]; 4]` in Rust, `(4, 4)` float64 read-only arrays in Python |
| Element types | `u8 i8 u16 i16 u32 i32 u64 i64 f32 f64 c64 c128`; returned in native byte order |
| Images in Rust | `Image<T, D>` over an ndarray (`Image3`, `Image4`, or dynamic); `DynImage` when the type is known only at run time |

## Behaviour conventions

- **Threads:** every entry point takes `n_threads` (0 = all logical CPUs); the library has no global or environment setting. The command line takes it from `--n-threads N` before the family, else the family's thread variable (`ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS` or `NSLOTS` for ANTs, `OMP_NUM_THREADS` for AFNI, FSL, `mri hmc` and the replica programs), else every logical CPU; a tool whose original takes its own thread option (tedana's `t2smap --n-threads`, topup's `--nthr`, sdcflows' `--nprocs` and `--omp-nthreads`) uses it when it is given. Work runs in a pool of exactly that size (`larmorx_core::parallel::with_threads`; pools are cached per size). Results never depend on the thread count: reductions use fixed chunking, and compressed output uses fixed block boundaries.
- **GIL:** released for all file and compute work.
- **Errors:** typed in Rust (`thiserror`), mapped to Python exceptions: missing files → `FileNotFoundError`, other I/O → `OSError`, bad arguments → `ValueError`, malformed files → `larmorx.io.NiftiError` (a `ValueError`).
- **Safety:** `#![forbid(unsafe_code)]` in every crate but `larmorx-core`, which denies it except in audited modules: the CPU-feature dispatch (`larmorx_core::math`'s `fma`, the copies of the maths kernels compiled with FMA, and `numpy`'s `dot` and `gemm` kernels, each call guarded by `is_x86_feature_detected!`; CORE-MATH's since 2026-10-09, glibc's permissive functions' copies through `glibc_dispatch!` since 2026-11-04), since 2026-12-22 `larmorx_core::wide` (`wide::run`: a loop, written as a `Kernel`, in the copy compiled for AVX2 or AVX-512 when the processor has them, the same bits in every copy, the one place where new code gets wide vectors) and, since 2026-12-17, `larmorx_core::thinlist` (`ThinList<T>`, a list owned through one pointer with its length before the values, for records that hold many short lists: FreeSurfer's per-vertex lists at FreeSurfer's record sizes; its invariant written on the type and at each `unsafe` block, its own tests); pure-Rust dependencies only (CLAUDE.md rule 5).
- **Compatibility:** a re-implementation reproduces its reference's results (nibabel for I/O; ANTs, AFNI, FreeSurfer for the tool families). Deliberate differences are listed in the tool's docs page and in its validation record, with the reason.
- **Maths** (`larmorx_core::math`, [findings/platform-math.md](findings/platform-math.md)): by default every transcendental function is correctly rounded (`exp`, `sinf`, ...: CORE-MATH ports, the same bits on every platform). Where an original program's result depends on the C library's last bit, `reproduce` uses the functions with glibc 2.35's x86-64 bits, also the same on every platform: `sinf_glibc`, `cosf_glibc`, `sincosf_glibc`, `logf_glibc`, `expf_glibc`, `powf_glibc`, `exp_glibc`, `log_glibc`, `pow_glibc` (Arm's Optimized Routines, MIT), `atanf_glibc`, `atan2f_glibc`, `tanh_glibc` (fdlibm, Sun's notice), `cbrtf_glibc` (clean-room, from `specs/cbrtf.md`). There is one translation of each: the FSL replicas (`larmorx-nc-core`'s `glibc_float`, `glibc_double`, `fdlibm`) and the AFNI replicas (`sincosf`) re-export the core's; only glibc's SVID-compatible wrappers of old symbols (`logf_compat`, `log_compat`) and fdlibm's double `tanh` and `expm1` as the FSL replicas translate them stay in `larmorx-nc-core`. glibc's LGPL functions (IBM's double `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, GLIBC-07) are never copied; the replicas' verification tools that keep earlier translations of LGPL code are in `crates-gpl/tools/`.
- **Upstream defects (D13):** a deterministic defect of the original is corrected by default; `upstream_defects="reproduce"` (Python), `--upstream-defects reproduce` before the family or `LARMORX_UPSTREAM_DEFECTS=reproduce` (command line) or `UpstreamDefects::Reproduce` (Rust options) gives the original's result bit for bit. Tools return `larmorx_core::defects::Notice`s for the defects that changed a result; Python raises them as `lx.UpstreamDefectWarning`, the command line prints them on standard error ([api/upstream-defects.md](api/upstream-defects.md)).

- **larmorx's own command-line options** (the user, 2026-11-11): `larmorx [--n-threads N] [--implementation auto|replica|clean-room] [--upstream-defects fix|reproduce] <family> <tool> <the original's arguments>` (and `lx`), the Python arguments' names with dashes, one spelling each, `--opt value` or `--opt=value`. They stand before the family, so they never clash with an original program's options (after the family an option is the tool's), and each wins over the environment variable it replaces (the thread variables above, `LARMORX_IMPLEMENTATION`, `LARMORX_UPSTREAM_DEFECTS`), which keeps working. They are parsed once, in Rust (`larmorx_core::cli::parse`, `larmorx_cli::parse_globals`), for the console script and the standalone program alike, and reach the families as an explicit settings overlay (`larmorx_core::cli::Overrides`), never by changing the process environment; a wrong value is `error: ...`, the usage line and exit status 2. `implementation="original"` (Python), `--implementation original` and `LARMORX_IMPLEMENTATION=original` are 0.1.0rc1's spelling of `clean-room`, still accepted (Python warns). **Every package's program takes them** (decision of 2026-11-11): `larmorx-nc` and `larmorx-gpl` before the family through `larmorx_core::cli::parse` with `ReplicaOnly` (`--n-threads`, `--upstream-defects`; `--implementation replica` changes nothing, `auto`, `clean-room` and `original` are refused), with the same messages and exit status, and every future one (`larmorx-freesurfer`, reached as `larmorx freesurfer <program>`) from its first tool. `larmorx` passes its own options to them through the variables they replace only, so an older companion keeps working.

- **`--rounding auto|exact|original`** (the user, 2026-12-23; `LARMORX_ROUNDING`, Python's `rounding`, `larmorx_core::math::Rounding`): whose last bits the exponentials, logarithms, powers, sines and the like have in FreeSurfer's exact replicas: the exactly rounded functions of `larmorx_core::math`, or those of the C library FreeSurfer was built with. `auto`, the default: the C library's with `reproduce`; with `fix` the exactly rounded ones, but in `mri_watershed`, `mris_fix_topology` and `mris_register`, whose searches end elsewhere for one last bit and which therefore take the C library's. `exact` and `original` hold in both modes. It stands with the other options before the family; `larmorx-freesurfer` and `larmorx-nc-tkregister2` take it (`larmorx_core::cli::FreesurferReplicas`), the other programs only its `auto` (the rest is a usage error that says where it belongs). In the code a program makes its state from its settings (`Globals::of`, or `Globals::of_original_rounding` for the three programs), the choice travels in the settings' environment, so the programs a script runs get it too, and every site asks the run for its functions (`Globals::libm`, `libm_quiet`, `original_rounding`), never the defects' mode; a test names a site that does not (`validation/tests/test_freesurfer_rounding.py`). The clean rooms keep their own arithmetic.

- **`--personal-details keep|remove`** (the user, 2026-12-24; `LARMORX_PERSONAL_DETAILS`, `larmorx_core::personal`): what becomes of what a DICOM file tells of its person. `keep`, the default: as in the originals. `remove` means one list, said in one place of the code (`larmorx_io::itk_image::identifies_person`, `gdcm/person.rs`): DICOM's groups of the patient, the request and the visit, every name of a person, date and time, every text and identifier of a trial, a procedure, an order or a report, and institutions, stations, serial numbers, identifiers, comments and descriptions as DICOM's basic confidentiality profile (PS 3.15) lists them. The ANTs programs leave these elements out of the headers they write ([ants-image-formats.md](api/ants-image-formats.md)); `dcm2niix` leaves them out of sidecars, headers and what it prints, and refuses a call that asks for them in a name ([dcm2niix.md](api/dcm2niix.md)); FreeSurfer's exact replicas print `removed` in their place (`Globals::personal_details`). Every other program takes `keep` only: a usage error says where it belongs. No full anonymisation: a face stays in the image, and a name in a free text that stays (a series' description in an image's name) or in the names of files and folders.

- **Files from outside** (the user, 2026-12-27; [api/fetch.md](api/fetch.md)): atlases, standard images and templates that LARMORX does not hold are in
  one table (`larmorx_core::assets::table`: set, family, path, size, SHA-256, address, owner, licence) and come by one service
  (`larmorx_core::assets`), for every program, in Rust and in Python alike: a program calls `assets::need(family, path, env, talk)` (Python:
  `larmorx._fetch.need`), or `assets::freesurfer_home` for FreeSurfer's whole folder. The order of places: a folder the call names (alone),
  an installed original, the data cache (`LARMORX_DATA_DIR`), the download. An address anywhere else in the code makes
  `validation/tests/test_assets_table.py` fail. `LARMORX_OFFLINE=1` forbids downloads.

## Testing and validation

| Level | Where | Runs |
|---|---|---|
| Rust unit and property tests (round trips, fuzzed inputs, thread-count invariance) | `crates/*/src/**` | `cargo test`, all six platforms |
| Python API tests (no external data) | `tests/python/` | pytest, all six platforms |
| Golden tests: every platform reproduces larmorx's own Linux x86-64 output, bit for bit ([validation/golden.md](validation/golden.md)) | `tests/golden/`, `crates/larmorx-cli/tests/afni_replica_golden.rs` (the AFNI replicas), `crates-nc/larmorx-nc-cli/tests/golden.rs`, `crates-gpl/larmorx-gpl-cli/tests/golden.rs` | pytest on the release wheel and `cargo test` in the root workspace, `crates-nc/` and `crates-gpl/`, all six platforms |
| Parity with reference tools, case by case on the test-data catalog | `validation/` suites, `tests/parity/` | locally (smoke or standard tier); in CI on all platforms once the test data are published |
| Benchmarks against reference tools | `validation/` (`bench`) | on demand; reports in `docs/benchmarks/` |

Test data live in a separate repository, `larmorx-testdata` (github.com/karellopez/larmorx-testdata, next to this one in the workspace; its data panel, `docs/panel.md` there, is the fixed set every tool is validated on): a catalog of every file (source, licence, SHA-256, properties), small generated edge cases committed in the repo, and a downloader that verifies hashes into a content-addressed cache. larmorx never commits image data.

## Adding a tool (the per-tool contract, PLAN.md §4)

Read [porting-guide.md](porting-guide.md) first: which track the upstream's licence allows and who may read what, the source as the specification, measuring the original's own variability, oracle data that cover every path, the pipeline's real parameters, separating the causes of every difference, the validation record, what to do about upstream defects (D13; the register is [findings/upstream-defects.md](findings/upstream-defects.md)) and the checklist below with the models to copy. Then:

1. Rust API in the family crate, on `Image`/`Affine` types, with an explicit `n_threads`.
2. Binding in `larmorx-py` and an idiomatic wrapper in `python/larmorx/<family>/` (typed, dataclass results), with `.pyi` stubs.
3. CLI parser for the original program's arguments (in the family crate's `cli` module, dispatched by `larmorx-cli`). ANTs image programs read and write through `larmorx_ants::image::ImageStore`, so the same command-line code also runs on in-memory images from Python (`lx.ants.image_math`).
4. Docs page in `docs/api/` with the option-mapping table and the deliberate differences.
5. A parity suite in `validation/` against the original tool, its report in `docs/validation/`, and the tool's status (`experimental` → `validated` → `stable`).
6. `PROVENANCE.md` entries for ported code.
7. For each defect of the original that larmorx corrects (D13): an entry in `larmorx_core::defects`, the `upstream_defects` option and its notices, a parity fix pass and a `*.reproduce` golden case ([api/upstream-defects.md](api/upstream-defects.md), "For tool authors").
8. A golden case for each new CLI tool, ImageMath operation and public function: a function in `tests/golden/registry.py` (or `CASES` in `crates/larmorx-cli/tests/afni_replica_golden.rs` for an AFNI replica, `crates-nc/larmorx-nc-cli/tests/golden.rs` for an FSL one, `crates-gpl/larmorx-gpl-cli/tests/golden.rs` for a GPL one), recorded on Linux x86-64 with `scripts/record_golden.py` ([validation/golden.md](validation/golden.md), "Adding a golden case").

## The Python functions of FreeSurfer's programs

FreeSurfer's programs are nearly ninety, so their functions are written from descriptions, not by hand (2026-12-24): `validation/wrappers/freesurfer/<program>.toml` says what a program does, what its arguments are (the kind of each value, a sentence, the option's spellings), what it writes and which options the function leaves out and why. `python -m larmorx_validation wrappers` writes from it the function `lx.freesurfer.<program>` with its types, docstring and typed result (`python/larmorx/freesurfer/_programs/<program>.py`), the package that gathers them and the program's page in `docs/api/`; [its README](../validation/wrappers/README.md) says what each field is. `validation/tests/test_wrappers.py` fails when a written file differs from its description, when a description leaves out an option of the program's specification or names one it does not have, and when a program of `crates-freesurfer/` has no line in the replica registry. The rules, the same for every program:

- **Names.** A function has its program's name (`mri_nu_correct.mni`: `mri_nu_correct_mni`), an argument its option's (`--ref-mask`: `ref_mask`); a one-letter option gets a word. Inputs a program does not run without come first, then `output`; the rest by name only. `n_threads`, `implementation`, `rounding` and `upstream_defects` end every function, `subjects_dir` before them where a program reads a subject's folder.
- **Values.** A volume is a file or an image in memory, a surface a file or a `Surface`, values of vertices a file or an array (`(n,)`, or `(n, frames)`), a label a file or a `Label`, an annotation a file or an `Annotation`, a transform a file or a matrix. An output without a name comes back in memory; one with a name is written there and comes back as its `Path`.
- **Results.** One dataclass a function, with a field for each output, `log`, `messages` and `implementation`.
- **One run** (`larmorx/freesurfer/_engine.py`, `_run.py`): the replica's program or, once it exists, the clean room in this process, with the same words; the caller's environment never reaches it, but the few variables that say where data are.

- **Without FreeSurfer installed.** By default a program asks for FreeSurfer's folder (`FREESURFER_HOME`) only where it reads one of its files (an atlas, an icosahedron, the table of names and colours), and then says which; FreeSurfer's scripts end without it on every call (FS-2023; `reproduce` as they do).

The functions written by hand for the first clean rooms (`mri_mask`, `mri_binarize`, ...) run the replicas through the same `_run.run`.

## Adding a replica

A tool whose upstream licence keeps its bit-exact replica out of the main package (Workbench: GPL; FSL: the FSL Licence) has two implementations: the clean-room original in `crates/` and the replica in its licence family's workspace; mcflirt is the example: `crates/larmorx-mri` and `crates-nc/larmorx-nc-mcflirt`. A replica the main package's licence allows is built in instead (step 1b): AFNI's, since AFNI 26.3.05 released its MCW code under CC BY 4.0 (`crates/larmorx-afni` and `crates/larmorx-afni-replica`, 2026-10-29).

1. **The replica's program** (a replica of another licence family). Add the tool to the family's command line (`larmorx-nc <family> <tool> <original arguments>`, `crates-nc/larmorx-nc-cli`), with the same arguments, output conventions and exit codes as `larmorx <family> <tool>`. It takes larmorx's own options before the family, as `larmorx` does (`larmorx-nc [--n-threads N] [--upstream-defects fix|reproduce] [--implementation replica] <family> <tool> ...`: `larmorx_core::cli::parse` with `ReplicaOnly`), each winning over the variable it replaces (`OMP_NUM_THREADS`, 0 or unset every logical CPU; `LARMORX_UPSTREAM_DEFECTS`); its tests show that each option gives the bytes of its variable, that it wins over it, and the refusals; with `-verbose` (or the tool's own verbose option) its first line names the implementation, as the original's does. A new licence family also needs its own program, wheel (`bindings = "bin"`) and `Package` entry in `larmorx_cli::replica` (`larmorx-gpl` is the second, 2026-11-08: `crates-gpl/larmorx-gpl-cli`, `LARMORX_GPL`, `LARMORX_GPL_BIN`; a tool whose original takes its own thread option, as tedana's `--n-threads` or topup's `--nthr`, uses it when it is given, else the run's thread count, and `--help` lists it).
   **1b. A built-in replica** instead: its command line's `run(tool, args, out, err)` (the process's environment) and `run_in(tool, args, env, dir, out, err)` (an environment table and a working directory given, for a caller's process), dispatched from `larmorx_cli::replica::run_builtin` and `run_builtin_in` (`larmorx_afni_replica::cli` is the model: its settings table carries the directory relative names start in, and its threads come from that table's `OMP_NUM_THREADS`).
2. **One line in the registry:** `REPLICAS` in `crates/larmorx-cli/src/replica.rs`, e.g. `Replica { family: "fsl", tool: "mcflirt", location: Location::Program(&LARMORX_NC), original: true }` or `Replica { family: "afni", tool: "3dTshift", location: Location::Builtin { licence: AFNI_REPLICA_LICENCE }, original: true }`. From then on, `larmorx <family> <tool>` runs the replica when it is built in or its program is found (`--implementation` before the family, or `LARMORX_IMPLEMENTATION`, overrides), and `larmorx._replica.registry()` lists it.
3. **The Python wrapper** takes `implementation: ImplementationName = "auto"` and asks `_replica.select(family, tool, implementation)`. `None` means: run the original and return `Image(..., implementation=_replica.ORIGINAL)`. Otherwise, in a temporary directory:
   - write in-memory inputs as the original would read them, and pass paths as absolute paths;
   - translate the keyword arguments into the tool's options (use relative file names in the temporary directory: some upstream programs refuse blanks in names);
   - `_replica.run(selected, args, cwd=tmp, n_threads=n_threads, upstream_defects=...)` (raises `ReplicaError` if the program fails; never fall back to the original); the replica program reads D13's choice from `LARMORX_UPSTREAM_DEFECTS`, as the original's command line does, and writes its notices as `upstream defect ...` lines, which the wrapper turns into warnings (`larmorx._defects.parse_line`);
   - read the outputs, and return them with `implementation=selected.implementation()`.
   Validate the arguments that do not need the image before choosing, so both implementations raise the same `ValueError`s.
   **Data an original script reads** (FSL's `${FSLDIR}/data/standard/...`): the replica looks for each file in larmorx's explicit directory first (`LARMORX_FSL_DATA`, laid out as `${FSLDIR}/data`; when set, nothing else is searched), then the upstream's own place (`${FSLDIR}/data`), then the copy its wheel installs (`<prefix>/share/larmorx-nc/fsl-data`, from `crates-nc/wheel-data/`, maturin's wheel data, with the files' licence, notice and checksum manifest: the user's decision of 2026-11-04, only the small files the programs read), and refuses before it runs anything, naming the file and every place looked (`larmorx_nc_core::fsldata`); the Python wrapper takes `fsl_data=` and passes it as `LARMORX_FSL_DATA`. The clean-room original reads the same files as input data: larmorx-nc's copy when installed, else `${FSLDIR}/data`, else a checksum-verified download from the upstream's package site, cached.
4. **Tests that run in CI without the replica:** a stub program written by the test (`tests/python/test_mri_replica.py` shows one), and the tool's other tests with the `no_replica` fixture, so that they test the original whatever is installed; for a built-in replica, the `builtin_stub` fixture records what the wrappers give it, and `clean_room` makes `auto` choose the original (`tests/python/test_replica.py`, `test_afni.py`). Golden cases call the clean-room original explicitly (`implementation="clean-room"`); the replica has its own golden cases (the AFNI replicas' in `crates/larmorx-cli/tests/afni_replica_golden.rs`, the FSL replicas' in their workspace).
5. **Parity through both paths:** the tool's parity suite takes `implementation` (`suite("replica")`), runs the command line with it forced and checks that the Python API reproduces the command line's output; the replica gets its own validation record.
