# Parity: FreeSurfer mri_pretess: the clean room

**All cases agree.** 19 cases on the `standard` tier: 19 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_pretess (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_pretess, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-23 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-pretess --tier standard`
- **Original programs:** 1836 runs: 0 from the oracle cache, 1836 run (1836 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 240 chosen lines (every option, kind of label, segmentation and intensities, and the failures), seeded volumes with seeded options, and recon-all's three calls on 12 recordings: exit status, both streams (every pass's counts) and every file written.

**Time** of recon-all's calls on a recorded head, 256³ voxels, one thread, the program's start, reading and writing included (medians of 5 calls in turns; a first estimate: the machine's load was 60):

| Call | FreeSurfer, ms | larmorx, ms | processor's time |
|---|---|---|---|
| `wm.asegedit.mgz wm norm.mgz out.mgz` | 2742 | 203 | 14.9 times less |
| `wm.asegedit.mgz wm norm.mgz out.mgh` | 3154 | 217 | 14.3 times less |
| `filled.mgz 255 norm.mgz out.mgz` | 2116 | 166 | 12.1 times less |
| `filled.mgz 255 norm.mgz out.mgh` | 1861 | 187 | 11.2 times less |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 5 | 5 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 12 | 12 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (ba9f7d514a21) |
| larmorx-testdata | 52e371aab0ac |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_pretess.md` and runs of FreeSurfer's program. Not the same, and left out: a segmentation of floats that keeps (`FS_LEAVE_NANS=1`) a NaN as its first voxel, before which FreeSurfer prints two lines of warning.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options and missing names |
| `labels` | pass | 2/2 | labels as words and numbers |
| `volumes` | pass | 2/2 | every kind of segmentation and of intensities |
| `edits` | pass | 2/2 | the edits kept, the test edge |
| `files` | pass | 2/2 | what cannot be read or written, and in place |
| `random-smoke` | pass | 2/2 | 60 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 1500 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 3/3 | recon-all's calls on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 3/3 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 3/3 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 3/3 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 3/3 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 3/3 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 3/3 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 3/3 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 3/3 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 3/3 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 3/3 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 3/3 | recon-all's calls on a recorded head |
