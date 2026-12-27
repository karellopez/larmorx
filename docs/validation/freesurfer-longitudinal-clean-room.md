# Parity: FreeSurfer make_upright, longmc, rca-base-init and rca-long-tp-init: the clean rooms

**All cases agree.** 7 cases on the `standard` tier: 7 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer make_upright, longmc, rca-base-init, rca-long-tp-init (the clean rooms, crates/larmorx-fs-scripts)
- **Reference:** FreeSurfer 8.2.0's scripts, run beside larmorx in a folder made for the case; recon-all's recording of a time point
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-longitudinal-clean-room --tier standard`
- **Original programs:** 163 runs: 0 from the oracle cache, 163 run (163 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 103 chosen lines and drawn ones on small made heads with FreeSurfer's own programs: the exit status, both streams, every volume, transform and log; and how recon-all began a recorded time point.
**Not compared here yet:** what needs `mri_concatenate_lta`, `mri_diff` or `mri_map_cpdat`, which have no clean room: a base (`rca-base-init` but for its messages and `-nobase-init`), a time point of several runs, `-conf2hires`, control points. Those lines end with larmorx's message that names the program (counted apart in "how they compare"). With FreeSurfer's own programs in the place of the missing ones every volume, transform and log line of the probe's real calls is FreeSurfer's, and recon-all's recorded base (ds000114) too.
**The commands** that each option gives (some 300 calls: every option, message, failing program and file that cannot be written) are compared with stand-ins in the programs' place, by the open probe `validation/investigations/freesurfer-small-scripts-probe/` and by `validation/investigations/freesurfer-cleanroom-scripts/`.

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
| recorded | 2 | 2 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (88fa4840d2f6) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean rooms were written from `specs/freesurfer-small-scripts.md`, the open probe's calls and runs of FreeSurfer's scripts, which were never opened. FreeSurfer's programs take `cabs`, `csqrt`, `clog` and `acos` as the project has decided them (`validation/investigations/freesurfer-cleanroom-volumes/decided-libm`), as in the record of `mri_robust_register`.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `make_upright` | pass | 2/2 | every option and message of make_upright, and its work on small heads |
| `longmc` | pass | 2/2 | every option and message of longmc, and its work on small heads |
| `rca-base-init` | pass | 2/2 | every option and message of rca-base-init, and its work on small heads |
| `rca-long-tp-init` | pass | 2/2 | every option and message of rca-long-tp-init, and its work on small heads |
| `random-standard` | pass | 8/8 | 60 lines drawn, on heads made for them |
| `head-ds000114-sub-01-classic-long-reproduce` | pass | 15/15 | how recon-all began a recorded time point |
| `head-ds000114-sub-01-classic-long-fix` | pass | 15/15 | how recon-all began a recorded time point |
