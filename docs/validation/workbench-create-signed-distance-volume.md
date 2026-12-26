# Parity: Connectome Workbench's wb_command -create-signed-distance-volume

**All cases agree.** 18 cases on the `standard` tier: 18 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx-gpl workbench wb_command -create-signed-distance-volume (the replica, crates-gpl/larmorx-gpl-workbench)
- **Reference:** Connectome Workbench 2.2.1, the official Linux build (GCC 9.4), one thread, in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity workbench-create-signed-distance-volume --tier standard`
- **Original programs:** 1047 runs: 61 from the oracle cache, 986 run (422 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 613 chosen lines and the drawn ones; each in both modes: exit status, both streams and every file, byte for byte.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical, or a defect of the original named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| difftest | 2 | 2 | 0 | 0 | 0 |
| lines | 11 | 11 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| real | 3 | 3 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (5e0aab31ee86) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

Masked: the program's own path, and in the files `ProgramProvenance` (larmorx's names larmorx, in both modes) and `WorkingDirectory`.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `calls` | pass | 2/2 | fMRIPrep's call |
| `surfaces` | pass | 2/2 | surfaces of every kind |
| `files` | pass | 2/2 | surface files of every kind |
| `winding` | pass | 2/2 | every way to find the side |
| `grids` | pass | 2/2 | volumes of every kind |
| `limits` | pass | 2/2 | the exact and the approximate limits |
| `neighbourhood` | pass | 2/2 | the steps of the approximation |
| `fill` | pass | 2/2 | the value of the other voxels |
| `types` | pass | 2/2 | volumes of every type |
| `outputs` | pass | 2/2 | names of outputs |
| `arguments` | pass | 2/2 | wrong arguments |
| `random-smoke` | pass | 2/2 | 20 lines drawn with files made for them |
| `random-standard` | pass | 2/2 | 400 lines drawn with files made for them |
| `real-adult` | pass | 2/2 | a recorded head (ds000005-sub-01-classic), both hemispheres |
| `real-child` | pass | 2/2 | a recorded head (ds000228-sub-pixar008-classic), both hemispheres |
| `real-moved` | pass | 2/2 | a recorded head (ds004173-sub-603309-classic), both hemispheres |
| `difftest/between-two-limits` | pass | 1/1 | the defect's own case: two limits close to each other |
| `difftest/inside-by-rounding` | pass | 1/1 | random testing: default: file out.nii.gz |
