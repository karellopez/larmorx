# Parity: FreeSurfer fs_temp_dir and extract_talairach_avi_QA.awk: the clean rooms

**All cases agree.** 4 cases on the `standard` tier: 4 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer fs_temp_dir, extract_talairach_avi_QA.awk (the clean rooms, crates/larmorx-fs-scripts)
- **Reference:** FreeSurfer 8.2.0's own, run beside larmorx in a folder made for the case; recon-all's own logs
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-28 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-classic-scripts-clean-room --tier standard`
- **Original programs:** 465 runs: 0 from the oracle cache, 465 run (465 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 20 calls on logs right and odd, drawn ones and those of every recorded head; 29 calls of `fs_temp_dir`.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the folders | identical with `reproduce` |
| the default | identical, or the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 2 | 2 | 0 | 0 | 0 |
| random | 1 | 1 | 0 | 0 | 0 |
| recorded | 1 | 1 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (50d01ffb4a90) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean rooms were written from `specs/freesurfer-classic-small.md` and runs of FreeSurfer's, which were never opened.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `answers` | pass | 2/2 | the last answer of logs, right and odd; files that are not there |
| `folders` | pass | 2/2 | a temporary folder: every option, variable and failure |
| `random-400` | pass | 2/2 | 400 logs drawn |
| `recorded` | pass | 2/2 | the logs of recon-all's recorded heads, and the numbers it kept |
