# Parity: FreeSurfer fscalc: the clean room

**All cases agree.** 9 cases on the `standard` tier: 9 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer fscalc (the clean room, crates/larmorx-fs-scripts)
- **Reference:** FreeSurfer 8.2.0's fscalc, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-fscalc-clean-room --tier standard`
- **Original programs:** 421 runs: 0 from the oracle cache, 421 run (421 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 154 chosen lines (every operation, option, message and failure of the specification) and drawn ones on small volumes of every type: the output, every byte, the temporary volume where it is kept, the log.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical, or the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 7 | 7 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (8150c6809713) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/fscalc.md` and runs of FreeSurfer's script, which was never opened. Hidden before the comparison: dates, the random part of a temporary folder's name, the largest memory that `mris_calc` tells.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, the help, the version, missing values, what is missing |
| `operations` | pass | 2/2 | every operation |
| `chains` | pass | 2/2 | several operations, inputs of every type |
| `numbers` | pass | 2/2 | a number as the first input |
| `folders` | pass | 2/2 | the temporary folder, the log, the output's folder |
| `wrong` | pass | 2/2 | inputs that are no volumes, operations that fail |
| `random-smoke` | pass | 2/2 | 15 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 250 lines drawn with volumes made for them |
| `home` | pass | 3/3 | FreeSurfer's folder not named or not there |
