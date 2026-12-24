# Parity: FreeSurfer mri_cc: the clean room

**All cases agree.** 19 cases on the `standard` tier: 19 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_cc (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_cc, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-cc --tier standard`
- **Original programs:** 208 runs: 0 from the oracle cache, 208 run (208 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 124 chosen lines (every option, both ways to the callosum, kinds of volume, and the failures), seeded heads with seeded options: exit status, both streams and every file written.
Recon-all's call on 12 recordings, against what the recordings kept: every byte of the segmentations, the transforms and the log's lines, in both modes, on one thread and on four.

**Time** of recon-all's call on a recorded head (`mri_cc -aseg aseg.auto_noCCseg.mgz -o aseg.auto.mgz -lta transforms/cc_up.lta head`, 256³ voxels), in seconds, the program's start, reading and writing included (the machine's load was 47: a first estimate unless it is near 0):

| Threads | FreeSurfer | larmorx | FreeSurfer, processor | larmorx, processor |
|---|---|---|---|---|
| 1 | 26.4 | 1.1 | 25.8 | 1.1 |
| 4 | 23.8 | 1.1 | 24.6 | 1.3 |
| 8 | 25.6 | 1.1 | 26.2 | 1.4 |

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
| larmorx | 0.1.0rc1 (8eb5062cfc97) |
| larmorx-testdata | 52e371aab0ac |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_cc.md` and runs of FreeSurfer's program. Not compared: a slab past the volume's last column (FS-1215: FreeSurfer reads on into other memory) and its tables written past their ends (FS-1201, FS-1206).

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options, names |
| `values` | pass | 2/2 | options without all their values |
| `segmentation` | pass | 2/2 | the callosum by the segmentation |
| `white` | pass | 2/2 | the callosum by the white matter |
| `files` | pass | 2/2 | what cannot be read or written |
| `random-smoke` | pass | 2/2 | 4 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 80 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 6/6 | recon-all's call on a recorded head |
