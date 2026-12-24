# Parity: Connectome Workbench's wb_command -surface-apply-warpfield

**All cases agree.** 6 cases on the `standard` tier: 6 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx workbench wb_command -surface-apply-warpfield (the clean room, crates/larmorx-workbench)
- **Reference:** Connectome Workbench 2.2.1, the official Linux build (GCC 9.4), one thread, in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity workbench-surface-apply-warpfield-clean-room --tier standard`
- **Original programs:** 394 runs: 93 from the oracle cache, 301 run (210 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 184 chosen lines and the drawn ones; each in both modes: exit status, messages and every file, by value (`specs/wb-command.md` §10).

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, messages, the files written, everything in them but the numbers of arrays | the same content |
| regions, masks, lists of vertices or voxels without data | the same numbers |
| other numbers | the threshold of `specs/wb-surface-apply-warpfield.md`, or a proven tie (at most 1 vertex in 1,000 of a real surface) |
| the default | the same, or a defect of the original named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 4 | 4 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (c7555d3f31da) |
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
| `calls` | pass | 2/2 | a field in millimetres |
| `fnirt` | pass | 2/2 | FNIRT's field |
| `surfaces` | pass | 2/2 | surfaces of every kind |
| `arguments` | pass | 2/2 | wrong arguments and files |
| `random-smoke` | pass | 2/2 | 10 lines drawn with files made for them |
| `random-standard` | pass | 2/2 | 200 lines drawn with files made for them |
