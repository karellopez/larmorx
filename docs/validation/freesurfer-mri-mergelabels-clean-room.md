# Parity: FreeSurfer mri_mergelabels: the clean room

**All cases agree.** 5 cases on the `standard` tier: 5 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_mergelabels (the clean room, crates/larmorx-fs-scripts)
- **Reference:** FreeSurfer 8.2.0's mri_mergelabels, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-28 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-mri-mergelabels-clean-room --tier standard`
- **Original programs:** 383 runs: 0 from the oracle cache, 383 run (383 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 62 chosen lines (every option, message and failure of the specification, files that are no labels) and drawn ones: every byte of the merged label.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical, or the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 3 | 3 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (01a9f1a21d92) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_mergelabels.md` and runs of FreeSurfer's script, which was never opened.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 3/3 | the usage, the version, options that are none, what is missing |
| `merges` | pass | 2/2 | labels one after the other |
| `wrong` | pass | 2/2 | files that are no labels, outputs that are inputs or cannot be written |
| `random-smoke` | pass | 2/2 | 20 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 300 lines drawn with volumes made for them |
