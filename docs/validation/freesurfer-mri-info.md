# Parity: FreeSurfer mri_info: the clean room

**1 case(s) fail.** 30 cases on the `standard` tier: 29 pass, 0 rejected by both, 0 expected divergences, 1 failures.

- **Validated:** larmorx freesurfer mri_info (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_info, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-22 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-mri-info --tier standard`
- **Original programs:** 3657 runs: 0 from the oracle cache, 3657 run (3657 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 342 chosen lines (every option, message and voxel type), seeded lines on seeded volumes, and recon-all's own calls on the recorded heads, the last also with recon-all's log.

**Time** of one call by the clock, FreeSurfer's and larmorx's, one thread, 256³ voxels, the program's start included (medians of 7 calls in turns, other jobs on the machine): `orig.mgz` 64 and 81 ms; `orig.mgz --stats` 446 and 156 ms; `orig.mgz --voxvolsum` 631 and 127 ms; `orig.mgz --entropy` 452 and 146 ms; `float.mgh` 6 and 3 ms; `float.mgh --stats` 645 and 141 ms; `float.mgh --voxvolsum` 884 and 710 ms; `float.mgh --entropy` 591 and 150 ms.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| defects | 1 | 1 | 0 | 0 | 0 |
| lines | 9 | 9 | 0 | 0 | 0 |
| random | 2 | 1 | 0 | 0 | 1 |
| recorded | 18 | 18 | 0 | 0 | 0 |

## Failures

### `random-standard`

3000 seeded lines on seeded volumes

- **3000 lines** (count = 6, threshold 0): '--slicedirection --diag-debug v1.mgz --sres': reproduce: out at 337: 'maining taglen = -1 (tag = 0)\n[DEBUG] mghRead() mri->intent = 3, mri->version = 769\n[DEBUG' / 'maining taglen = -1 (tag = 0)\nInput file is a 3D morph.\nVolume information for v1.mgz\n    '; '--diag-debug cut.mgz --xsize v3.mgz --tkr2scanner v1.mgz': reproduce: out at 305: 'maining taglen = -1 (tag = 0)\n[DEBUG] mghRead() mri->intent = 3, mri->version = 769\n[DEBUG' / 'maining taglen = -1 (tag = 0)\nInput file is a 3D morph.\nVolume information for cut.mgz\n   '; '--width v1.mgz cut.mgz --rdc --cdc': default: err at 0: '' / 'error: CTABreadFromBinaryV2: Duplicate structure 0\x00\n'; '--ori v3.mgh --p0 cut.mgz v1.mgz': default: err at 0: '' / 'error: CTABreadFromBinaryV2: Duplicate structure 0\x00\n'; 'v3.mgz v1.mgh v0.mgh --diag-debug --ras2vox': reproduce: out at 500: 'maining taglen = -1 (tag = 0)\n[DEBUG] mghRead() mri->intent = 3, mri->version = 769\n[DEBUG' / 'maining taglen = -1 (tag = 0)\nInput file is a 3D morph.\nVolume information for v3.mgz\n    '

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (6f514fda9ee5-dirty) |
| larmorx-testdata | 52e371aab0ac |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_info.md` and runs of FreeSurfer's program. Lines that crash FreeSurfer, or that it answers from memory outside the volume, are counted and not compared.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `report` | pass | 2/2 | the report of every kind of header |
| `answers` | pass | 2/2 | each answer flag on six volumes |
| `types` | pass | 2/2 | every voxel type, in the answers that read voxels |
| `order` | pass | 2/2 | several answers asked at once |
| `tags` | pass | 2/2 | the tag report and the file of the tags |
| `nans` | pass | 2/2 | voxels that are not finite |
| `messages` | pass | 2/2 | the usage, the help, the versions and the errors |
| `nifti` | pass | 2/2 | NIfTI files, compressed files and pairs, with and without FreeSurfer's extension |
| `diagnostics` | pass | 2/2 | --diag-debug: the library's lines and the report's digits |
| `defects` | pass | 1/1 | FS-1146, FS-1147, FS-1149 to FS-1152 |
| `random-smoke` | pass | 2/2 | 150 seeded lines on seeded volumes |
| `random-standard` | fail | 1/2 | 3000 seeded lines on seeded volumes |
| `recon-all-ds000005-sub-01-classic` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds000005-sub-01-classic-1thread` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds000005-sub-01-v8` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds000228-sub-pixar008-classic` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds000228-sub-pixar008-classic-1thread` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds000228-sub-pixar008-v8` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds002422-sub-02-classic` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds002422-sub-02-classic-1thread` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds002422-sub-02-v8` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds004173-sub-603309-classic` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds004173-sub-603309-classic-1thread` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds004173-sub-603309-v8` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds005003-sub-RS001-classic` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds005003-sub-RS001-classic-1thread` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds005003-sub-RS001-v8` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds005454-sub-16-classic` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds005454-sub-16-classic-1thread` | pass | 10/10 | recon-all's calls on a recorded head |
| `recon-all-ds005454-sub-16-v8` | pass | 10/10 | recon-all's calls on a recorded head |
