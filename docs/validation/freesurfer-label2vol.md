# Parity: FreeSurfer mri_label2vol: the clean room

**All cases agree.** 16 cases on the `standard` tier: 16 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_label2vol (the clean room, crates/larmorx-fs-cortex)
- **Reference:** FreeSurfer 8.2.0's mri_label2vol, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-label2vol --tier standard`
- **Original programs:** 1149 runs: 0 from the oracle cache, 1149 run (1149 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 489 chosen lines (every option, message and failure of the specification) and drawn ones on two small made subjects; on real heads the parcellated segmentation on a functional image's grid and on the anatomical one, a parcellation along the normals, the ribbon filled, and `recon-all`'s own calls (the surfaces' defects as a volume): every file and every line.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 11 | 11 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 3 | 3 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (026d2ea71bbe) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_label2vol.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, versions, unknown options, missing values, the checks |
| `labels` | pass | 2/2 | labels: thresholds, counts, other coordinates, files that are none |
| `template` | pass | 2/2 | the template: types, frames, tags, grids, headers that say nothing |
| `registration` | pass | 2/2 | the registration: files of every kind, the headers, the inverse |
| `projection` | pass | 2/2 | points along the normals of a label's vertices |
| `annotation` | pass | 2/2 | the regions of an annotation |
| `segmentation` | pass | 2/2 | a segmentation by the most voxels: thresholds, finer steps, kinds of tissue |
| `parts` | pass | 2/2 | the parts of a voxel that a segmentation's labels fill |
| `ribbon` | pass | 2/2 | labels, their numbers and annotations filled into the ribbon |
| `defects` | pass | 2/2 | a surface's defects painted into a volume |
| `outputs` | pass | 2/2 | the outputs: formats, folders that are not there |
| `random-smoke` | pass | 2/2 | 40 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 600 lines drawn with volumes made for them |
| `calls-sub-01` | pass | 2/2 | recon-all's calls and those of people's scripts on a real head |
| `calls-sub-02` | pass | 2/2 | recon-all's calls and those of people's scripts on a real head |
| `calls-sub-16` | pass | 2/2 | recon-all's calls and those of people's scripts on a real head |
