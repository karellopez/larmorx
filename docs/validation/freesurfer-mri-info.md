# Parity: FreeSurfer mri_info: the clean room

**All cases agree.** 33 cases on the `standard` tier: 33 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_info (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_info, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-mri-info --tier standard`
- **Original programs:** 5473 runs: 0 from the oracle cache, 5473 run (5473 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 400 chosen lines (every option, message and voxel type), seeded lines on seeded volumes, and recon-all's own calls on the recorded heads, the last also with recon-all's log.

**Time** of one call by the clock, FreeSurfer's and larmorx's, one thread, 256³ voxels, the program's start included (medians of 7 calls in turns, other jobs on the machine): `orig.mgz` 64 and 34 ms; `orig.mgz --stats` 274 and 96 ms; `orig.mgz --voxvolsum` 413 and 83 ms; `orig.mgz --entropy` 298 and 102 ms; `float.mgh` 3 and 2 ms; `float.mgh --stats` 548 and 117 ms; `float.mgh --voxvolsum` 574 and 456 ms; `float.mgh --entropy` 474 and 116 ms.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| defects | 1 | 1 | 0 | 0 | 0 |
| lines | 10 | 10 | 0 | 0 | 0 |
| random | 4 | 4 | 0 | 0 | 0 |
| recorded | 18 | 18 | 0 | 0 | 0 |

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
| `morphs` | pass | 2/2 | the report of a morph, by its name |
| `diagnostics` | pass | 2/2 | --diag-debug: the library's lines and the report's digits |
| `defects` | pass | 1/1 | FS-1146, FS-1147, FS-1149 to FS-1152 |
| `random-smoke` | pass | 2/2 | 150 seeded lines on seeded volumes |
| `random-standard` | pass | 2/2 | 3000 seeded lines on seeded volumes |
| `damaged-smoke` | pass | 2/2 | 40 seeded volumes damaged after their voxels |
| `damaged-standard` | pass | 2/2 | 500 seeded volumes damaged after their voxels |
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
