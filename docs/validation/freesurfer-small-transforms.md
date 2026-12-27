# Parity: FreeSurfer's small programs of linear transforms: the clean rooms

**All cases agree.** 38 cases on the `standard` tier: 38 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_concatenate_lta, mri_map_cpdat, mri_matrix_multiply, avi2talxfm, talairach_afd (the clean rooms, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's programs, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-small-transforms --tier standard`
- **Original programs:** 2396 runs: 0 from the oracle cache, 2396 run (2396 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 796 chosen lines (every option, kind of file and failure) and seeded files with seeded calls: exit status, both streams and the files written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 21 | 21 | 0 | 0 | 0 |
| random | 10 | 10 | 0 | 0 | 0 |
| recorded | 7 | 7 | 0 | 0 | 0 |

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

The clean rooms were written from `specs/freesurfer-longitudinal.md` and `specs/freesurfer-classic-small.md` and runs of FreeSurfer's programs.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `mri_concatenate_lta-messages` | pass | 2/2 | mri_concatenate_lta: the command line: versions, help, unknown options, missing values, names |
| `mri_concatenate_lta-first` | pass | 2/2 | mri_concatenate_lta: each kind of file as the first transform |
| `mri_concatenate_lta-second` | pass | 2/2 | mri_concatenate_lta: each kind of file as the second transform |
| `mri_concatenate_lta-outputs` | pass | 2/2 | mri_concatenate_lta: the types and files of the output |
| `mri_concatenate_lta-talairach` | pass | 2/2 | mri_concatenate_lta: an .xfm as the second transform, and the volumes it goes between |
| `mri_concatenate_lta-distance` | pass | 2/2 | mri_concatenate_lta: the distance between two transforms |
| `mri_concatenate_lta-random-smoke` | pass | 2/2 | mri_concatenate_lta: 20 lines drawn with volumes made for them |
| `mri_concatenate_lta-random-standard` | pass | 2/2 | mri_concatenate_lta: 300 lines drawn with volumes made for them |
| `mri_map_cpdat-messages` | pass | 2/2 | mri_map_cpdat: the command line: versions, unknown options, missing values, what is lacking |
| `mri_map_cpdat-points` | pass | 2/2 | mri_map_cpdat: files of points |
| `mri_map_cpdat-transforms` | pass | 2/2 | mri_map_cpdat: each kind of transform |
| `mri_map_cpdat-subjects` | pass | 2/2 | mri_map_cpdat: a subject's transform to and from MNI305, and lists of subjects |
| `mri_map_cpdat-outputs` | pass | 2/2 | mri_map_cpdat: files that cannot be written |
| `mri_map_cpdat-random-smoke` | pass | 2/2 | mri_map_cpdat: 20 lines drawn with volumes made for them |
| `mri_map_cpdat-random-standard` | pass | 2/2 | mri_map_cpdat: 300 lines drawn with volumes made for them |
| `mri_matrix_multiply-messages` | pass | 2/2 | mri_matrix_multiply: the command line: unknown words, what is lacking, missing files, names |
| `mri_matrix_multiply-files` | pass | 2/2 | mri_matrix_multiply: each kind of file, first, second and inverted |
| `mri_matrix_multiply-fsl` | pass | 2/2 | mri_matrix_multiply: FSL's matrices |
| `mri_matrix_multiply-options` | pass | 2/2 | mri_matrix_multiply: the options |
| `mri_matrix_multiply-random-smoke` | pass | 2/2 | mri_matrix_multiply: 20 lines drawn with volumes made for them |
| `mri_matrix_multiply-random-standard` | pass | 2/2 | mri_matrix_multiply: 300 lines drawn with volumes made for them |
| `avi2talxfm-messages` | pass | 2/2 | avi2talxfm: the command line, and files that are not there or cannot be made |
| `avi2talxfm-matrices` | pass | 2/2 | avi2talxfm: volumes and matrices |
| `avi2talxfm-random-smoke` | pass | 2/2 | avi2talxfm: 20 lines drawn with volumes made for them |
| `avi2talxfm-random-standard` | pass | 2/2 | avi2talxfm: 300 lines drawn with volumes made for them |
| `talairach_afd-messages` | pass | 2/2 | talairach_afd: the command line: versions, help, unknown options, missing values, what is lacking |
| `talairach_afd-transforms` | pass | 2/2 | talairach_afd: each kind of transform |
| `talairach_afd-thresholds` | pass | 2/2 | talairach_afd: the threshold |
| `talairach_afd-training` | pass | 2/2 | talairach_afd: training sets of the user's |
| `talairach_afd-random-smoke` | pass | 2/2 | talairach_afd: 20 lines drawn with volumes made for them |
| `talairach_afd-random-standard` | pass | 2/2 | talairach_afd: 300 lines drawn with volumes made for them |
| `talairach_afd-recorded-ds000005-sub-01-classic` | pass | 4/4 | talairach_afd: recon-all's calls on a recorded head |
| `talairach_afd-recorded-ds000228-sub-pixar008-classic` | pass | 4/4 | talairach_afd: recon-all's calls on a recorded head |
| `talairach_afd-recorded-ds002422-sub-02-classic` | pass | 4/4 | talairach_afd: recon-all's calls on a recorded head |
| `talairach_afd-recorded-ds004173-sub-603309-classic` | pass | 4/4 | talairach_afd: recon-all's calls on a recorded head |
| `talairach_afd-recorded-ds005003-sub-RS001-classic` | pass | 4/4 | talairach_afd: recon-all's calls on a recorded head |
| `talairach_afd-recorded-ds005454-sub-16-classic` | pass | 4/4 | talairach_afd: recon-all's calls on a recorded head |
| `mri_concatenate_lta-recorded-ds000114-sub-01-classic-base` | pass | 4/4 | mri_concatenate_lta: recon-all's calls on a recorded head |
