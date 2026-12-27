# Parity: FreeSurfer's small programs of volumes: the clean rooms

**All cases agree.** 38 cases on the `standard` tier: 38 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_diff, mri_seg_diff, mri_compile_edits, mri_fuse_segmentations, mri_add_new_tp (the clean rooms, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's programs, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-small-volumes --tier standard`
- **Original programs:** 2193 runs: 0 from the oracle cache, 2193 run (2193 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 789 chosen lines (every option, kind of file and failure) and seeded volumes with seeded calls: exit status, both streams and the files written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 28 | 28 | 0 | 0 | 0 |
| random | 10 | 10 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (6d30f80ebe24) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean rooms were written from `specs/freesurfer-longitudinal.md` and `specs/freesurfer-small-scripts.md` and runs of FreeSurfer's programs.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `mri_diff-messages` | pass | 2/2 | mri_diff: the command line: versions, help, unknown options, missing values, names |
| `mri_diff-headers` | pass | 2/2 | mri_diff: volumes that differ in their headers |
| `mri_diff-checks` | pass | 2/2 | mri_diff: the checks turned off and on |
| `mri_diff-values` | pass | 2/2 | mri_diff: the values, their measures and the files |
| `mri_diff-kinds` | pass | 2/2 | mri_diff: volumes of every type |
| `mri_diff-unwritten` | pass | 2/2 | mri_diff: files that cannot be written |
| `mri_diff-labels` | pass | 2/2 | mri_diff: --segdiff |
| `mri_diff-tables` | pass | 2/2 | mri_diff: --diff-ctab |
| `mri_diff-edits` | pass | 2/2 | mri_diff: --merge-edits |
| `mri_diff-morphs` | pass | 2/2 | mri_diff: two morphs |
| `mri_diff-random-smoke` | pass | 2/2 | mri_diff: 20 lines drawn with volumes made for them |
| `mri_diff-random-standard` | pass | 2/2 | mri_diff: 400 lines drawn with volumes made for them |
| `mri_seg_diff-messages` | pass | 2/2 | mri_seg_diff: the command line: versions, help, unknown options, missing values, what is lacking and what is too much |
| `mri_seg_diff-difference` | pass | 2/2 | mri_seg_diff: a difference |
| `mri_seg_diff-merge` | pass | 2/2 | mri_seg_diff: a difference put into a segmentation |
| `mri_seg_diff-outputs` | pass | 2/2 | mri_seg_diff: kinds of output and files that cannot be written |
| `mri_seg_diff-random-smoke` | pass | 2/2 | mri_seg_diff: 20 lines drawn with volumes made for them |
| `mri_seg_diff-random-standard` | pass | 2/2 | mri_seg_diff: 300 lines drawn with volumes made for them |
| `mri_compile_edits-messages` | pass | 2/2 | mri_compile_edits: the command line: versions, the usage, unknown options, missing values, what is lacking |
| `mri_compile_edits-subjects` | pass | 2/2 | mri_compile_edits: subjects with edits of every kind, without, and with volumes that do not fit |
| `mri_compile_edits-outputs` | pass | 2/2 | mri_compile_edits: kinds of output and files that cannot be written |
| `mri_compile_edits-random-smoke` | pass | 2/2 | mri_compile_edits: 20 lines drawn with volumes made for them |
| `mri_compile_edits-random-standard` | pass | 2/2 | mri_compile_edits: 300 lines drawn with volumes made for them |
| `mri_fuse_segmentations-messages` | pass | 2/2 | mri_fuse_segmentations: the command line: versions, help, unknown options, missing values, what does not match |
| `mri_fuse_segmentations-votes` | pass | 2/2 | mri_fuse_segmentations: the votes of one time point and of several, at several widths |
| `mri_fuse_segmentations-odd` | pass | 2/2 | mri_fuse_segmentations: labels and volumes that are out of the ordinary |
| `mri_fuse_segmentations-transforms` | pass | 2/2 | mri_fuse_segmentations: time points in other spaces |
| `mri_fuse_segmentations-outputs` | pass | 2/2 | mri_fuse_segmentations: kinds of output and files that cannot be written |
| `mri_fuse_segmentations-random-smoke` | pass | 2/2 | mri_fuse_segmentations: 20 lines drawn with volumes made for them |
| `mri_fuse_segmentations-random-standard` | pass | 2/2 | mri_fuse_segmentations: 300 lines drawn with volumes made for them |
| `mri_add_new_tp-messages` | pass | 2/2 | mri_add_new_tp: the command line, and what is not there |
| `mri_add_new_tp-work` | pass | 2/2 | mri_add_new_tp: a time point added to a base, and steps that fail |
| `mri_add_new_tp-random-smoke` | pass | 2/2 | mri_add_new_tp: 1 lines drawn with volumes made for them |
| `mri_add_new_tp-random-standard` | pass | 2/2 | mri_add_new_tp: 6 lines drawn with volumes made for them |
| `mri_diff on a head-calls` | pass | 2/2 | mri_diff on a head: calls on recorded heads, volumes of 256³ voxels |
| `mri_seg_diff on a head-calls` | pass | 2/2 | mri_seg_diff on a head: calls on recorded heads, volumes of 256³ voxels |
| `mri_compile_edits on a head-calls` | pass | 2/2 | mri_compile_edits on a head: calls on recorded heads, volumes of 256³ voxels |
| `mri_fuse_segmentations on a head-calls` | pass | 2/2 | mri_fuse_segmentations on a head: calls on recorded heads, volumes of 256³ voxels |
