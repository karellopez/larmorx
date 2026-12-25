# Parity: Connectome Workbench's wb_command -volume-to-surface-mapping

**All cases agree.** 20 cases on the `standard` tier: 20 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx workbench wb_command -volume-to-surface-mapping (the clean room, crates/larmorx-workbench)
- **Reference:** Connectome Workbench 2.2.1, the official Linux build (GCC 9.4), one thread, in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-25 on Linux x86_64, with `python -m larmorx_validation parity workbench-volume-to-surface-mapping-clean-room --tier standard`
- **Original programs:** 1467 runs: 0 from the oracle cache, 1467 run (420 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 1011 chosen lines and the drawn ones; each in both modes: exit status, messages and every file, by value (`specs/wb-command.md` §10).

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, messages, the files written, everything in them but the numbers of arrays | the same content |
| regions, masks, lists of vertices or voxels without data | the same numbers |
| other numbers | the threshold of `specs/wb-volume-to-surface-mapping.md`, or a proven tie (at most 1 vertex in 1,000 of a real surface) |
| the default | the same, or a defect of the original named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 15 | 15 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| real | 3 | 3 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (300b05dac04a) |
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
