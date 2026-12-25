# Parity: FreeSurfer mri_segment: the clean room

**All cases agree.** 22 cases on the `standard` tier: 22 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_segment (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_segment, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-segment --tier standard`
- **Original programs:** 879 runs: 0 from the oracle cache, 879 run (879 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 255 chosen lines (every option, kind of volume, threshold, segmentation and mask, and the failures), seeded brains with seeded options: exit status, both streams and every file written.
Recon-all's call on 12 recordings, against what the recordings kept: every byte of the volumes, in both modes, on one thread and on four.

**Time** of recon-all's call on a recorded head (`mri_segment -wsizemm 13 -mprage -dat segment.dat antsdn.brain.mgz wm.seg.mgz`, 256³ voxels), in seconds, the program's start, reading and writing included (the machine's load was 31: a first estimate unless it is near 0):

| Threads | FreeSurfer | larmorx | FreeSurfer, processor | larmorx, processor |
|---|---|---|---|---|
| 1 | 45.3 | 3.8 | 44.6 | 3.6 |
| 4 | 41.7 | 2.0 | 41.9 | 4.1 |
| 8 | 43.7 | 2.0 | 44.0 | 4.3 |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 7 | 7 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 13 | 13 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (77b900105816) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_segment.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options and missing names |
| `values` | pass | 2/2 | options without all their values |
| `volumes` | pass | 2/2 | every kind of volume |
| `thresholds` | pass | 2/2 | the thresholds and the statistics |
| `steps` | pass | 2/2 | each step of the segmentation |
| `segmentations` | pass | 2/2 | the labels of a segmentation |
| `files` | pass | 2/2 | what cannot be read or written, in place, and the edits kept |
| `random-smoke` | pass | 2/2 | 24 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 600 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 4/4 | recon-all's call on a recorded head |
