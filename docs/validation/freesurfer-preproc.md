# Parity: FreeSurfer mris_preproc: the clean room

**All cases agree.** 12 cases on the `standard` tier: 12 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_preproc (the clean room, crates/larmorx-fs-cortex)
- **Reference:** FreeSurfer 8.2.0's mris_preproc, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-preproc --tier standard`
- **Original programs:** 582 runs: 0 from the oracle cache, 582 run (582 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 326 chosen lines (every option, message and failure of the specification, FS-FAST's sessions too) and drawn ones on small made subjects; three real heads on `fsaverage`: their thickness as `recon-all -qcache` asks for it, the group's mean smoothed, areas, functional images by their registrations: every file and every line, the log's too.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written, the log | identical with `reproduce` |
| the default | identical, or the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 9 | 9 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 1 | 1 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (38ce98165863) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, versions, unknown options, missing values, the checks |
| `lists` | pass | 2/2 | the subjects by every list, the registrations' subjects, mirrored subjects |
| `options` | pass | 2/2 | what each option passes on, which of two wins |
| `sessions` | pass | 2/2 | FS-FAST's sessions |
| `maps` | pass | 2/2 | the maps of measures, labels, surfaces and files |
| `volumes` | pass | 2/2 | the maps of volumes with their registrations |
| `together` | pass | 2/2 | the maps in one file: means, spreads, pairs, smoothing, the outputs' formats |
| `caches` | pass | 2/2 | each subject's map kept, made only where it is missing |
| `folders` | pass | 2/2 | temporary folders, logs, outputs' folders, those that cannot be |
| `random-smoke` | pass | 2/2 | 12 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 240 lines drawn with volumes made for them |
| `group` | pass | 2/2 | a group of real heads |
