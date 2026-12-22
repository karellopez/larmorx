# FreeSurfer 8.2.0 `mris_curvature_stats`: findings of the replica (track F)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in
`specs/mris_curvature_stats.md`).

The program is `mris_curvature_stats/mris_curvature_stats.cpp` (3,386 lines, 570 of them the help text); the replica is
`crates-freesurfer/larmorx-freesurfer-cortex/src/mris_curvature_stats/`. Every library function it calls was ported before
(fs.surf's metric properties, principal curvatures and curvature files, fs.io's labels).

## 1. The arithmetic (from the official binary)

- FreeSurfer is C++: `fabs(af_k1)` and `atan(x)` with `float` arguments are the `float` overloads. The folding index is `float`
  throughout, and the shape index is glibc's `atanf` (`reproduce`; correctly rounded by default, GLIBC-07); only `sqrt(0.5 *
  (...))` is `double`, because of its literal. Taking the folding index in `double` changed the last bit of some vertices.
- `assert(maxUlps > 0 && ...)` in `AlmostEqual2sComplement` is not in the official binary (`NDEBUG`): `-q 0` and negative numbers
  go on. Its `abs` is the C library's on the wrapped difference.
- `(long)(x * 1e10)` is `cvttsd2si`: anything beyond the 64-bit range is the most negative integer.
- `comp` gives 1 when one of its values is a NaN: the order is that of glibc's merge sort (`specs/glibc-qsort.md`).

## 2. The defects' mechanisms

- **FS-1623**: `atof(argv[2])`, `strcpy(..., argv[2])` with `argv[argc]`; `-o` and `-l` crash inside `cprints` (`strlen(NULL)`) after
  their left column.
- **FS-1624**: `histogram_wrapper` sets `f_binSize = Gf_binSize` and, unconditionally, `f_binSize = (max - min) / G_bins` below it.
- **FS-1625**: `surface_applyFilter` runs inside the curvature files' loop, and once before `-G`'s maps only when that loop has not
  run it (`b_surfaceFiltered`). The call that filtered per map is commented out in `MRIS_surfaceIntegral_compute`, with the comment
  "is needed since Gaussian curvatures are now available". `MRIS_surfaceRipFlags_filterVertex` returns 0 also for the vertex it
  has just ripped, so the count and the area hold them. With `-G` alone the `curv` tested is the surface read's 0: `--highPassFilter`
  rips every vertex, `--lowPassFilter` none.
- **FS-1626**: `MRISvertexCurvature_set` is called in the curvature files' loop only; `MRIScomputeSecondFundamentalForm[Discrete]`
  writes `K` and `H` after it.
- **FS-1627**: `if (aindex > nvertices)` lets `nvertices` and negative numbers through. Measured on the golden surface (482 vertices):
  `-z 482` status 0, no visible effect; `-z -1` signal 11 (the vertices are a mapping of their own).
- **FS-1628**: `MRISminMaxCurvaturesSearchSOT` starts from vertex 0 before it looks at `ripflag` (as do `MRISvertexAreaPostProcess`
  and FS-375's `MRISusePrincipalCurvatureFunction`); `histogram_create` copies every vertex's `curv`.
- **FS-1629**: `if (f_n > 1)` around both divisions.
- **FS-1630**: `outputFiles_open` opens `raw.hist` on `if (Gb_histogram && curv_fname)`, but `curv_fname` is set later, in the loop;
  and the loop analyses every file as `e_Raw`, never `e_Normal` or `e_Scaled`, whose files stay empty.
- **FS-1632**: `strcpy` into `static char surf_name[65536]` and `Gpch_filterLabel[65536]` (checked); `static double Gpf_means[1000]`
  written at the map's number, read by nothing (measured with 1,002 files: status 0, no other effect).
- **FS-1633**: `case 'P'` lacks `case 'H'`'s test; `calloc` of a negative number gives `NULL`, which no loop touches.
- **FS-1634**: `b_error` compares `(long)((min + n * ((max - min) / n)) * 1e10)` with `(long)(max * 1e10)`: above 2^53 / 1e10 (about 9e5)
  every rounding of the last bit is a difference of integers, and below it by chance. Found on ds000005 sub-01's right hemisphere,
  whose folding index reaches 1e6 (`-G -p 9`: status 250).

## 3. What recon-all's call prints because of FS-375

`MRISusePrincipalCurvatureFunction` starts its extremes from the first vertex's previous map, so recon-all's call warns on standard
error (`WARN:    S lookup   min: ...`) for some maps and then searches the extremes itself: the log and the curvature files are right.
The default starts them from the map itself: no such warnings.

## 4. Behaviour kept (rule C)

- The units printed for C and SI (`mm^-2`; C is in `mm^-1`, SI has none): recon-all's `?h.curv.stats` holds them.
- The mean "across n curvatures" mixes K, H, S, ... : recon-all's log holds it.
- `--help` and every other long option it does not know are passed over; `-s` has no effect.
- The curvature files after one that cannot be read are skipped, with status 0 (its warning says so).

## 5. Validation (relay 2, 2026-12-22)

- Golden: every case identical to the official program with `reproduce`.
- Extra (Linux): `validation/probes/fs-cortex/mris_curvature_stats.py --extra`.
- The recorded calls, the replays, the memory and the speed: `docs/validation/freesurfer-mris-curvature-stats.md`. The default differs in the
  last digits of H and what derives from it (the correctly rounded functions of the C library in fs.surf's discrete curvatures, GLIBC-07): at most
  4.2e-6 of a map's largest value on the recorded heads.
