# Parity: FreeSurfer fname2stem, fsr-getxopts, csvprint, rca-config and rca-config2csh: the clean rooms

**All cases agree.** 6 cases on the `standard` tier: 6 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer fname2stem, fsr-getxopts, csvprint, rca-config, rca-config2csh (the clean rooms, crates/larmorx-fs-scripts)
- **Reference:** FreeSurfer 8.2.0's scripts, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-small-scripts-clean-room --tier standard`
- **Original programs:** 1026 runs: 0 from the oracle cache, 1026 run (1026 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 422 chosen lines (every option and message; 180 files of parameters, right and wrong, 36 tables, recon-all's own parameters) and drawn ones, each with a file made for it: the exit status, both streams, every file; of an error of Python's own its words, not the lines before them, which quote the script. In drawn files of parameters that are broken only that both readers find a fault is compared, not which one they name.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical, or the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 5 | 5 | 0 | 0 | 0 |
| random | 1 | 1 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (eb9713f4b974) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean rooms were written from `specs/freesurfer-small-scripts.md`, `specs/fsr-getxopts.md`, the open probe's calls and runs of FreeSurfer's scripts, which were never opened.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `fname2stem` | pass | 2/2 | every option, message and rule of fname2stem |
| `fsr-getxopts` | pass | 2/2 | every option, message and rule of fsr-getxopts |
| `csvprint` | pass | 2/2 | every option, message and rule of csvprint |
| `rca-config` | pass | 4/4 | every option, message and rule of rca-config |
| `rca-config2csh` | pass | 4/4 | every option, message and rule of rca-config2csh |
| `random-standard` | pass | 8/8 | 600 lines drawn, each with a file made for it |
