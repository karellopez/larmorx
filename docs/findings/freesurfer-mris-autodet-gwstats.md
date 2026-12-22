# FreeSurfer 8.2.0 `mris_autodet_gwstats`: findings of the replica (track F)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in
`specs/mris_autodet_gwstats.md`).

The program is `mris_make_surfaces/mris_autodet_gwstats.cpp` with the class `AutoDetGWStats`
(`include/mrisurf.h` 2554-2612; `utils/mrisurf_mri.cpp` 7833-8054) and `MRIScomputeClassModes`
(`utils/mrisurf_mri.cpp` 6703-6861); the replica is `crates-freesurfer/larmorx-freesurfer-cortex`
(`src/autodet.rs`, `src/mris_autodet_gwstats/`).

## 1. The arithmetic's types

The class's limits and means are `float` members; the placement values `double`. Each expression keeps C's types,
with GCC 8.4's SSE2 code (no fused operations):

- `max_csf = gray_mean - MAX(.5, (variablesigma-1.0))*gray_std`: `variablesigma - 1.0` is `double`, so the whole
  expression is `double`, then stored as `float`;
- `max_gray_at_csf_border = gray_mean-1.0*gray_std`: `double` (GCC folds `1.0 * x` to `x`), stored as `float`;
- `min_gray_at_csf_border = gray_mean - variablesigma*gray_std`: `float` throughout (two roundings);
- the sanity floors compare the `float` (widened) with `max_scale_down * <float default>` in `double` (0.2 x 70 =
  14.000000000000002), and the replacement is `nint` of that product;
- `MID_GRAY = ((max_gray + min_gray_at_csf_border) / 2.0)`: a `float` sum halved in `double`;
- `pial_outside_hi = (max_csf+max_gray_at_csf_border)/2`: `float` divided by the `int` 2, so in `float`;
- `white_outside_hi = (max_border_white + max_gray_scale*max_gray) / (max_gray_scale+1.0)`: `double`; with
  `max_gray_scale` 0 it is `max_border_white` unless `max_gray` is infinite (NaN);
- in `MRIScomputeClassModes`, `nbins = ceil(max_val - min_val) + 1`: the `.cpp` file's `<math.h>` brings C++'s
  `float` overload of `ceil`, so the `+ 1` is a `float` addition before the conversion to `int`; `bins[b] = min_val +
  b` in `float`; `bin = nint(val - min_val)` in `double`; the deviations `HISTOcomputeFWHM(...) / 2.3` divide a
  `float` in `double` and store it as `float`.

## 2. FS-1600: samples outside the class histograms

`MRIScomputeClassModes` counts `h->counts[bin]++` after only a `DiagBreak()` when `bin` is outside `[0, nbins)`.
`MRIvalRange` starts its minimum at 10000 and its maximum at -10000 (`volume` spec §8), so for a volume whose
voxels are all above 10000 the minimum stays at 10000; `MRIclipBrightWM` has already lowered the white matter to 110,
so every white sample's bin is about -9890: the count lands 39,560 bytes before the white histogram's counts, in
memory of the earlier allocations (the other histograms' arrays among them). Measured with the probe's `high.mgh`
(a float T1 of 20,015 to 20,120): the official program ends with status 0 and writes limits unlike the data
(`white_border_low 97`, `pial_outside_hi 87.76`; `validation/probes/fs-autodet-gwstats/prog.py --extra`). A NaN
sample would give `nint`'s `INT_MIN` (FS-12) and a write far outside; MGH volumes never give one, as the reader makes
NaN voxels 0 (measured: `nan.mgh`, a compared golden case). larmorx leaves an outside sample out in both modes (rule:
memory contents are never reproduced), noted.

## 3. FS-1601: the working folder

`main` declares its own `char cwd[2000]` (shadowing the global of the same name), never initialized, and ignores
`getcwd`'s failure: a working folder of 2,000 bytes or more (with its terminating zero over the buffer) leaves the
stack's bytes there. Measured: 8 bytes of binary after `cd ` in a 2,000-byte folder; the whole name in a 1,999-byte
one. Default: the whole name; `reproduce`: nothing (a deterministic stand-in for memory contents).

## 4. FS-1602: `--s` paths

`check_options` builds the four paths with `sprintf(tmpstr, ...)` into the global `char tmpstr[2000]`; the official
build's `_FORTIFY_SOURCE` makes it `__sprintf_chk`, which aborts when a path needs 2,000 bytes or more (measured: at
2,000 bytes, status 134, the `using ... as SUBJECTS_DIR...` line lost with the unflushed standard output). At 1,999
bytes the paths fit, and the first read (`MRIread`, whose `FileNameFromWildcard` copies the name into a 1,024-byte
stack buffer) crashes instead: that is fs.io's FS-249 (the port reads the name whole in both modes), so the probe's
1,999-byte case differs by design.

## 5. FS-1603: an output that cannot be written

`AutoDetGWStats::Write` returns 1 when `fopen` fails, and `main` ignores the value: nothing is written, the program
prints its `VmPeak` and `done` lines and ends with status 0. Rule A (the input makes sense and the result is
wrong: a run that claims success without its output): by default `ERROR: could not open <file> for writing:
<reason>` and status 1; `reproduce` as FreeSurfer. The precedent is FS-1518 (`mris_euler_number -p`).

## 6. Other behaviour kept (rule C)

- `--threads` reads its value with `sscanf("%d")` and calls `omp_set_num_threads(nthreads)` whether it read or not
  (a value that does not read keeps 1, or the previous count).
- `--surf` sets the hemisphere code from `fio_basename(path)`'s first two letters; the code of `--lh-surf` and
  `--rh-surf` is set at their reads in `main` (1, then 2), and 3 only when both are given (in `AutoDetectStats`).
- The usage names `-seg-wlo` and `-seg-ghi`; the options are `-wlo` and `-ghi`.
- `MRIScomputeClassModes` with `pcsf_mode == NULL` (this program) skips the CSF branch: only the white and gray
  histograms are cleared and searched. The replica ports the CSF branch too (`compute_class_modes(.., csf: true)`),
  reachable from `mris_make_surfaces` only (not in recon-all 8.2.0); no test reaches it yet.
- A histogram without a peak (a T1 of zeros: every sample in bin 0, cleared) reads `h->bins[-1]`: the 4 bytes
  before the bins' allocation, the upper half of glibc's chunk-size word, 0 for these sizes (FS-22's 0; the golden
  case `zero.mgh` matches the official program).

## 7. Validation (relay 1, 2026-12-22)

- Replays: the 36 recorded calls (18 runs, both hemispheres) REPRODUCED in both modes (`rsafe.sh`, one thread; the
  classic runs were recorded at 4 threads).
- Golden: 40 cases identical to the official program with `reproduce` (`prog.py --golden --compare`); the default
  adds `high.mgh` (FS-1600).
- Extra (Linux): working folders of 1,999 and 2,000 bytes; `--s` paths of 1,999 (FS-249) and 2,000 bytes (FS-1602).
- Memory (`tests/parity/test_memory_peak.py`, one thread): 205 and 204 MiB for larmorx against 210 and 208 MiB for
  FreeSurfer on ds000005's and ds004173's left hemispheres.
