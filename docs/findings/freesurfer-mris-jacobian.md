# FreeSurfer 8.2.0 `mris_jacobian`: findings of the replica (track F)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in
`specs/mris_jacobian.md`).

The program is `mris_jacobian/mris_jacobian.cpp` (306 lines: `main`, `get_option`, `compute_area_ratios`,
`log_ratios`, `invert_ratios`); the replica is `crates-freesurfer/larmorx-freesurfer-cortex/src/mris_jacobian/`.

## 1. The arithmetic

- `#define SMALL 0.00001` is a `double`: `v->origarea < SMALL` widens the `float`; `v->origarea = SMALL` stores
  `(float)1e-5`.
- `v->curv = v->area / (v->origarea*area_scale)`: `float` throughout; `area_scale = mris->total_area /
  mris->orig_area` (both `float`).
- `log10(v->curv)` with a `float` argument in a C++ file is `std::log10(float)`, glibc's `log10f`
  (`larmorx_core::math::log10f_glibc`).
- `invert_ratios`: `-1/v->curv` is `float` (`-1` an `int` converted).
- `log_ratios` and `invert_ratios` compute `area_scale` and never use it.

## 2. The defects' mechanisms

- **FS-1611**: `MRISwriteCurvature(mris, out_fname)`'s answer is not read; `exit(0)` follows.
- **FS-1612**: `case 'V': Gdiag_no = atoi(argv[2])` with `argv[argc]` (`NULL`): signal 11.
- **FS-1613**: `MRISread` refuses a non-finite coordinate (`vertex <n> x coordinate nan!`), but
  `MRISreadVertexPositions` does not; the following `MRIScomputeMetricProperties` crashes inside an OpenMP region
  (gdb on the stripped official binary: `GOMP_parallel` in the frame list; measured with NaN in one coordinate, in all
  three, and with +infinity; a finite 1.7e38 runs). Rule B (an input that makes no sense, the original crashes): a
  clear error by default; `reproduce` the crash. Where exactly the metric properties crash is fs.surf's matter (track
  D's module); other programs that read positions and compute the properties would meet it too.

## 3. Validation (relay 1, 2026-12-22)

- Replays: the 36 recorded calls (18 runs, both hemispheres) REPRODUCED in both modes.
- Golden: 21 cases identical to the official program with `reproduce`; the default adds `-v` without its value.
- Extra (Linux): an output in a missing folder (FS-1611).
