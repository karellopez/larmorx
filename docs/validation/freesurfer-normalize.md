# Parity: FreeSurfer mri_normalize: the clean room

**All cases agree.** 24 cases on the `standard` tier: 24 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_normalize (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_normalize, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-normalize --tier standard`
- **Original programs:** 1107 runs: 0 from the oracle cache, 1107 run (1107 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 483 chosen lines (every option but those below, kind of volume, segmentation, control points, and the failures), seeded heads with seeded options: exit status, both streams and every file written.
Recon-all's two calls on 12 recordings, against what the recordings kept: every byte of the volumes, in both modes, on one thread and on four.

**Not yet:** `-surface` and `-interior` (they need surfaces): one line says so, status 1.

**Time** of recon-all's call on a recorded head (`mri_normalize -g 1 -seed 1234 -mprage nu.mgz T1.mgz`, 256³ voxels), in seconds, the program's start, reading and writing included (the machine's load was 29: a first estimate unless it is near 0):

| Threads | FreeSurfer | larmorx | FreeSurfer, processor | larmorx, processor |
|---|---|---|---|---|
| 1 | 77.5 | 2.7 | 76.9 | 2.7 |
| 4 | 66.9 | 1.3 | 79.0 | 3.4 |
| 8 | 71.7 | 1.2 | 86.1 | 4.5 |

**Time** of recon-all's call on a recorded head (`mri_normalize -seed 1234 -mprage -aseg aseg.presurf.mgz -mask brainmask.mgz norm.mgz brain.mgz`, 256³ voxels), in seconds, the program's start, reading and writing included (the machine's load was 46: a first estimate unless it is near 0):

| Threads | FreeSurfer | larmorx | FreeSurfer, processor | larmorx, processor |
|---|---|---|---|---|
| 1 | 128.9 | 3.7 | 128.0 | 3.6 |
| 4 | 105.1 | 2.5 | 121.5 | 4.1 |
| 8 | 99.0 | 2.1 | 116.3 | 4.4 |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 9 | 9 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 13 | 13 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (5eded58ca4ec) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_normalize.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options and missing names |
| `values` | pass | 2/2 | options without all their values |
| `volumes` | pass | 2/2 | every kind of volume |
| `passes` | pass | 2/2 | the passes and the limits of their searches |
| `points` | pass | 2/2 | control points from files and labels |
| `segmentations` | pass | 2/2 | the first normalisation from a segmentation |
| `alone` | pass | 2/2 | the options that are programs of their own |
| `atlas` | pass | 2/2 | control points only where an atlas has brain |
| `files` | pass | 2/2 | what cannot be read or written, and in place |
| `random-smoke` | pass | 2/2 | 24 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 600 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 8/8 | recon-all's two calls on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 8/8 | recon-all's two calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 8/8 | recon-all's two calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 8/8 | recon-all's two calls on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 8/8 | recon-all's two calls on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 8/8 | recon-all's two calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 8/8 | recon-all's two calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 8/8 | recon-all's two calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 8/8 | recon-all's two calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 8/8 | recon-all's two calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 8/8 | recon-all's two calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 8/8 | recon-all's two calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 8/8 | recon-all's two calls on a recorded head |
