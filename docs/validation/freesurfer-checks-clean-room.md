# Parity: FreeSurfer UpdateNeeded, fsr-checkxopts, fs-check-os and fs-check-version: the clean rooms

**All cases agree.** 5 cases on the `standard` tier: 5 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer UpdateNeeded, fsr-checkxopts, fs-check-os, fs-check-version (the clean rooms, crates/larmorx-fs-scripts)
- **Reference:** FreeSurfer 8.2.0's scripts, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-checks-clean-room --tier standard`
- **Original programs:** 477 runs: 0 from the oracle cache, 477 run (477 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 247 chosen lines (every option and message, and every combination of `fs-check-version`'s rule: the variable, the list of versions, the subject's version) and drawn ones: the exit status, both streams, every file; `fs-check-version --test`, the script's own test of its rule, line for line.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical, or the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 4 | 4 | 0 | 0 | 0 |
| random | 1 | 1 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (9167a69bb5b3) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean rooms were written from `specs/freesurfer-small-scripts.md`, the open probe's calls and runs of FreeSurfer's scripts, which were never opened.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `UpdateNeeded` | pass | 2/2 | every option, message and rule of UpdateNeeded |
| `fsr-checkxopts` | pass | 2/2 | every option, message and rule of fsr-checkxopts |
| `fs-check-os` | pass | 2/2 | every option, message and rule of fs-check-os |
| `fs-check-version` | pass | 2/2 | every option, message and rule of fs-check-version |
| `random-standard` | pass | 8/8 | 300 lines drawn |
