# Parity: FreeSurfer mri_cor2label: the clean room

**All cases agree.** 15 cases on the `standard` tier: 15 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_cor2label (the clean room, crates/larmorx-fs-scripts)
- **Reference:** FreeSurfer 8.2.0's mri_cor2label, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-cor2label-clean-room --tier standard`
- **Original programs:** 604 runs: 0 from the oracle cache, 604 run (604 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 132 chosen lines (every option, message and failure of the specification) and drawn ones on small volumes and overlays, and calls on the recorded heads' thickness: the label and the overlay, every byte.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 6 | 6 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 7 | 7 | 0 | 0 | 0 |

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

The clean room was written from `specs/mri_cor2label.md` and runs of FreeSurfer's program. `--v` and `--verbose` are written from the specification and compared with nothing: the rule that keeps FreeSurfer's programs from options of that name holds here too.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, the version, unknown options, missing values, the checks and their order |
| `volumes` | pass | 2/2 | points of voxels |
| `surfaces` | pass | 2/2 | points of vertices |
| `shaped` | pass | 2/2 | a label grown, eroded, cleaned |
| `best threshold` | pass | 2/2 | the threshold looked for |
| `defects` | pass | 2/2 | options that FreeSurfer reads wrong, files that are not there |
| `random-smoke` | pass | 2/2 | 20 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 400 lines drawn with volumes made for them |
| `head-ds005454-sub-16-classic` | pass | 1/1 | label-cortex's call and others on a recorded head's thickness |
| `head-ds000114-sub-01-classic-long` | pass | 1/1 | label-cortex's call and others on a recorded head's thickness |
| `head-ds004173-sub-603309-classic` | pass | 1/1 | label-cortex's call and others on a recorded head's thickness |
| `head-ds000228-sub-pixar008-classic` | pass | 1/1 | label-cortex's call and others on a recorded head's thickness |
| `head-ds000005-sub-01-classic` | pass | 1/1 | label-cortex's call and others on a recorded head's thickness |
| `head-ds002422-sub-02-classic` | pass | 1/1 | label-cortex's call and others on a recorded head's thickness |
| `head-ds005003-sub-RS001-classic` | pass | 1/1 | label-cortex's call and others on a recorded head's thickness |
