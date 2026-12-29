# Parity: FreeSurfer seg2cc: the clean room

**All cases agree.** 29 cases on the `standard` tier: 29 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer seg2cc (the clean room, crates/larmorx-fs-scripts)
- **Reference:** FreeSurfer 8.2.0's seg2cc, run beside larmorx in a folder made for the case; recon-all's own files
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-29 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-seg2cc-clean-room --tier standard`
- **Original programs:** 316 runs: 0 from the oracle cache, 316 run (316 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 101 chosen lines (every option, message and failure of the specification) and drawn ones on small made subjects, and recon-all's steps on the recorded heads: the segmentation with the callosum, every voxel, the transform, every line of the log.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files, the log | identical with `reproduce` |
| the default | identical, or the defect named |
| recon-all's step, both modes | the segmentation it kept, every voxel; the transform; every line of the log |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 9 | 9 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 18 | 18 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (5500aefb5e0c) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/seg2cc.md` and runs of FreeSurfer's script, which was never opened.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, the help, the version, unknown options, missing values, the checks and their order |
| `options` | pass | 2/2 | every option, on a segmentation that is copied |
| `ages` | pass | 2/2 | what is made already |
| `experts` | pass | 2/2 | the file of options that nothing uses |
| `folders` | pass | 2/2 | the log and the temporary folder, relative names |
| `callosum` | pass | 2/2 | a head whose callosum is found |
| `other path` | pass | 2/2 | segmentations that are not conformed |
| `a head not conformed` | pass | 2/2 | a head whose callosum is found in volumes made to conform |
| `random-smoke` | pass | 2/2 | 12 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 200 lines drawn with volumes made for them |
| `home` | pass | 9/9 | FreeSurfer's folder not named or not there; no FreeSurfer |
| `head-cut` | pass | 9/9 | a recorded head with a slice taken off: volumes that are not conformed |
| `head-ds000114-sub-01-classic-long` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds005454-sub-16-classic` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-classic` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-base` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-tp1` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-tp2` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-classic` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds000256-sub-CTS203-classic-t2pial` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-classic` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-classic` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-classic` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-v8` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds005454-sub-16-v8` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-v8` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-v8` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-v8` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-v8` | pass | 4/4 | recon-all's step on a recorded head |
