# Parity: FreeSurfer mri_edit_wm_with_aseg: the clean room

**All cases agree.** 20 cases on the `standard` tier: 20 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_edit_wm_with_aseg (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_edit_wm_with_aseg, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-23 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-edit-wm --tier standard`
- **Original programs:** 1567 runs: 0 from the oracle cache, 1567 run (1567 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 291 chosen lines (every option, kind of white matter, segmentation and intensities, and the failures), seeded volumes with seeded options, and recon-all's calls on 12 recordings: exit status, both streams and every file written.

**Time** of recon-all's calls on a recorded head, 256³ voxels, one thread, the program's start, reading and writing included (medians of 5 calls in turns; a first estimate: the machine's load was 35):

| Call | FreeSurfer, ms | larmorx, ms | processor's time |
|---|---|---|---|
| `-keep-in wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgz` | 21554 | 328 | 65.2 times less |
| `-keep-in wm.seg.mgz brain.mgz aseg.presurf.mgz out.mgh` | 26560 | 355 | 73.9 times less |
| `-sa-fix-acj aseg.presurf.mgz 255 255 brain.finalsurfs.mgz out.mgz` | 2051 | 204 | 10.0 times less |
| `-sa-fix-acj aseg.presurf.mgz 255 255 brain.finalsurfs.mgz out.mgh` | 2035 | 204 | 8.1 times less |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 6 | 6 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 12 | 12 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (5c316f9a42e9) |
| larmorx-testdata | 52e371aab0ac |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_edit_wm_with_aseg.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options and missing names |
| `values` | pass | 2/2 | options without all their values, and values that do not read |
| `volumes` | pass | 2/2 | every kind of white matter, intensities and segmentation |
| `edits` | pass | 2/2 | the options one by one and together |
| `alone` | pass | 2/2 | the options that are programs of their own |
| `files` | pass | 2/2 | what cannot be read or written, and in place |
| `random-smoke` | pass | 2/2 | 40 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 1200 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 1/1 | recon-all's calls on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 5/5 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 1/1 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 5/5 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 1/1 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 5/5 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 1/1 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 5/5 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 1/1 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 5/5 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 1/1 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 5/5 | recon-all's calls on a recorded head |
