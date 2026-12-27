# Parity: FreeSurfer mri_relabel_hypointensities: the clean room

**All cases agree.** 22 cases on the `standard` tier: 22 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_relabel_hypointensities (the clean room, crates/larmorx-fs-scripts)
- **Reference:** FreeSurfer 8.2.0's mri_relabel_hypointensities, run beside larmorx in a folder made for the case; recon-all's own files
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-relabel-hypointensities-clean-room --tier standard`
- **Original programs:** 368 runs: 0 from the oracle cache, 368 run (368 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 48 chosen lines (every message and failure of the specification, volumes of every type, surfaces of several sizes) and drawn ones, and recon-all's calls on the recorded heads: the segmentation, every voxel, every line of the log.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the volume | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the defect named |
| recon-all's call, both modes | the segmentation it kept, every voxel; every line of the log |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 3 | 3 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 17 | 17 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (8150c6809713) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_relabel_hypointensities.md` and runs of FreeSurfer's program. The option of a watched voxel, which has no effect on the labels, is written from the specification and compared with nothing: FreeSurfer's program is never run with it.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, the version, unknown options, what is missing |
| `runs` | pass | 2/2 | the labels, on surfaces of several sizes |
| `failures` | pass | 2/2 | files that are not there, are no volumes or surfaces, or cannot be written |
| `random-smoke` | pass | 2/2 | 20 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 300 lines drawn with volumes made for them |
| `head-ds000114-sub-01-classic-long` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005454-sub-16-classic` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000228-sub-pixar008-classic` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000114-sub-01-classic-base` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000114-sub-01-classic-tp1` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000114-sub-01-classic-tp2` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000005-sub-01-classic` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000256-sub-CTS203-classic-t2pial` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds004173-sub-603309-classic` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds002422-sub-02-classic` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000228-sub-pixar008-v8` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005003-sub-RS001-classic` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005454-sub-16-v8` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000005-sub-01-v8` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds004173-sub-603309-v8` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds002422-sub-02-v8` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005003-sub-RS001-v8` | pass | 1/1 | recon-all's call on a recorded head |
