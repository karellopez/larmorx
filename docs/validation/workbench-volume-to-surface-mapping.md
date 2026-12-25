# Parity: Connectome Workbench's wb_command -volume-to-surface-mapping

**All cases agree.** 21 cases on the `standard` tier: 21 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx-gpl workbench wb_command -volume-to-surface-mapping (the replica, crates-gpl/larmorx-gpl-workbench)
- **Reference:** Connectome Workbench 2.2.1, the official Linux build (GCC 9.4), one thread, in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity workbench-volume-to-surface-mapping --tier standard`
- **Original programs:** 1468 runs: 0 from the oracle cache, 1468 run (421 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 1011 chosen lines and the drawn ones; each in both modes: exit status, both streams and every file, byte for byte.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical, or a defect of the original named, or the last bits that `exp` and `pow` move (GLIBC-07) |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| difftest | 1 | 1 | 0 | 0 | 0 |
| lines | 15 | 15 | 0 | 0 | 0 |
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
| `methods` | pass | 2/2 | a value at each vertex |
| `types` | pass | 2/2 | volumes of every type, scale and byte order |
| `headers` | pass | 2/2 | headers of every kind |
| `extensions` | pass | 2/2 | Caret's extension |
| `select` | pass | 2/2 | one map of several |
| `ribbon` | pass | 2/2 | the ribbon and its options |
| `surfaces` | pass | 2/2 | surfaces of every kind |
| `gaussian` | pass | 2/2 | less weight away from the surface |
| `interpolate` | pass | 2/2 | values at points inside the ribbon |
| `dilate` | pass | 2/2 | values for vertices that miss |
| `weights` | pass | 2/2 | the weights of one vertex and of all |
| `myelin` | pass | 2/2 | the cylinder around each vertex |
| `outputs` | pass | 2/2 | names of outputs |
| `arguments` | pass | 2/2 | wrong arguments |
| `random-smoke` | pass | 2/2 | 20 lines drawn with files made for them |
| `random-standard` | pass | 2/2 | 400 lines drawn with files made for them |
| `real-adult` | pass | 2/2 | 6 volumes of a functional series on its head (ds000005-sub-01-classic), both hemispheres |
| `real-child` | pass | 2/2 | 6 volumes of a functional series on its head (ds000228-sub-pixar008-classic), both hemispheres |
| `real-multiband` | pass | 2/2 | 6 volumes of a functional series on its head (ds005454-sub-16-classic), both hemispheres |
| `difftest/bell-without-width` | pass | 1/1 | random testing: reproduce: file out.func.gii |
