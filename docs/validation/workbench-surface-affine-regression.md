# Parity: Connectome Workbench's wb_command -surface-affine-regression

**All cases agree.** 9 cases on the `standard` tier: 9 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx-gpl workbench wb_command -surface-affine-regression (the replica, crates-gpl/larmorx-gpl-workbench)
- **Reference:** Connectome Workbench 2.2.1, the official Linux build (GCC 9.4), one thread, in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity workbench-surface-affine-regression --tier standard`
- **Original programs:** 283 runs: 71 from the oracle cache, 212 run (212 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 67 chosen lines and the drawn ones; each in both modes: exit status, both streams and every file, byte for byte.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical, or a defect of the original named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 4 | 4 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| real | 3 | 3 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (217e53b9eb08) |
| larmorx-testdata | 52e371aab0ac |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

Masked: the program's own path, and in the files `ProgramProvenance` (larmorx's names larmorx, in both modes) and `WorkingDirectory`.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `calls` | pass | 2/2 | fMRIPrep's kind of call |
| `meshes` | pass | 2/2 | meshes that match and that do not |
| `shapes` | pass | 2/2 | surfaces without a thickness, tiny, huge and far ones |
| `arguments` | pass | 2/2 | wrong arguments and files |
| `random-smoke` | pass | 2/2 | 10 lines drawn with files made for them |
| `random-standard` | pass | 2/2 | 200 lines drawn with files made for them |
| `real-adult` | pass | 2/2 | a recorded head (ds000005-sub-01-classic), both hemispheres |
| `real-child` | pass | 2/2 | a recorded head (ds000228-sub-pixar008-classic), both hemispheres |
| `real-moved` | pass | 2/2 | a recorded head (ds004173-sub-603309-classic), both hemispheres |
