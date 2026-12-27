# Parity: FreeSurfer mri_label2label: the clean room

**All cases agree.** 43 cases on the `standard` tier: 43 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_label2label (the clean room, crates/larmorx-fs-measures)
- **Reference:** FreeSurfer 8.2.0's mri_label2label, run beside larmorx in a folder made for the case; recon-all's own files
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-label2label --tier standard`
- **Original programs:** 641 runs: 0 from the oracle cache, 641 run (641 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 311 chosen lines (every option, kind of label and failure), seeded labels with seeded options, and recon-all's calls on the recorded heads, on 1 to 8 threads: exit status, both streams and every file written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |
| recon-all's calls | every point of the labels it kept, in both modes |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 12 | 12 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 29 | 29 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (9af5ce37b6ef) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_label2label.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, the help, versions, unknown options, missing values, what does not go together |
| `options` | pass | 2/2 | every option with a value |
| `flags` | pass | 2/2 | the options without a value, and several together |
| `labels` | pass | 2/2 | labels with and without vertices, beyond the surface, empty |
| `paint` | pass | 2/2 | labels painted onto a surface |
| `paths` | pass | 2/2 | tksurfer's path files |
| `masks` | pass | 2/2 | source masks |
| `volume` | pass | 2/2 | the volume mapping |
| `ico` | pass | 2/2 | the icosahedron as source and target |
| `direct` | pass | 2/2 | an annotation taken from one head to another, and its regions' holes filled |
| `cortex` | pass | 2/2 | the label of the cortex from a segmentation |
| `alone` | pass | 2/2 | the options that are programs of their own |
| `random-smoke` | pass | 2/2 | 30 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 300 lines drawn with volumes made for them |
| `recorded-ds000005-sub-01-classic` | pass | 4/4 | recon-all's calls on a recorded head |
| `recorded-ds000228-sub-pixar008-classic` | pass | 4/4 | recon-all's calls on a recorded head |
| `recorded-ds002422-sub-02-classic` | pass | 4/4 | recon-all's calls on a recorded head |
| `recorded-ds004173-sub-603309-classic` | pass | 4/4 | recon-all's calls on a recorded head |
| `recorded-ds005003-sub-RS001-classic` | pass | 4/4 | recon-all's calls on a recorded head |
| `recorded-ds005454-sub-16-classic` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds000005-sub-01-classic` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds000005-sub-01-classic-1thread` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds000114-sub-01-classic-base` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds000114-sub-01-classic-long` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds000114-sub-01-classic-tp1` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds000114-sub-01-classic-tp2` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds000228-sub-pixar008-classic-1thread` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds002422-sub-02-classic-1thread` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds004173-sub-603309-classic-1thread` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds005003-sub-RS001-classic-1thread` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds005454-sub-16-classic-1thread` | pass | 2/2 | labels of fsaverage on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 2/2 | labels of fsaverage on a recorded head |
