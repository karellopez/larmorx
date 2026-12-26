# Parity: Connectome Workbench's wb_command -create-signed-distance-volume

**All cases agree.** 16 cases on the `standard` tier: 16 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx workbench wb_command -create-signed-distance-volume (the clean room, crates/larmorx-workbench)
- **Reference:** Connectome Workbench 2.2.1, the official Linux build (GCC 9.4), one thread, in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-25 on Linux x86_64, with `python -m larmorx_validation parity workbench-create-signed-distance-volume-clean-room --tier standard`
- **Original programs:** 1045 runs: 61 from the oracle cache, 984 run (420 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 613 chosen lines and the drawn ones; each in both modes: exit status, messages and every file, by value (`specs/wb-command.md` §10).

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, messages, the files written, everything in them but the numbers of arrays | the same content |
| regions, masks, lists of vertices or voxels without data | the same numbers |
| other numbers | the threshold of `specs/wb-create-signed-distance-volume.md`, or a proven tie (at most 1 vertex in 1,000 of a real surface) |
| the default | the same, or a defect of the original named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 11 | 11 | 0 | 0 | 0 |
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
