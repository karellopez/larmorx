# Parity: FreeSurfer mri_vol2vol: the clean room

**All cases agree.** 26 cases on the `standard` tier: 26 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_vol2vol (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_vol2vol, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-vol2vol --tier standard`
- **Original programs:** 2476 runs: 0 from the oracle cache, 2476 run (2476 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 1755 chosen lines (every option, registration, way of sampling, morph and chain, with values that are no numbers, missing ones and names of nothing), seeded volumes with options drawn in twos and threes, and the calls of fMRIPrep and recon-all on the recorded heads: exit status, both streams and every file written.

**Time** of its calls on a recorded head, in seconds, the program's start, reading and writing included (a first estimate: the machine's load was 40); FreeSurfer's program works on one thread:

| Call | FreeSurfer | larmorx, 1 thread | 4 threads | 8 threads |
|---|---|---|---|---|
| labels on the first image (fMRIPrep) | 2.40 | 0.14 | 0.09 | 0.10 |
| onto another grid | 2.50 | 0.59 | 0.28 | 0.30 |
| onto a finer grid | 2.75 | 1.11 | 0.39 | 0.29 |
| without compression | 1.34 | 0.44 | 0.27 | 0.25 |
| cubic B-spline | 6.00 | 5.29 | 4.96 | 5.01 |
| a fill | 15.13 | 3.37 | 2.81 | 2.19 |
| a morph | 6.01 | 1.23 | 0.76 | 0.51 |
| a morph's inverse | 43.03 | 6.50 | 2.16 | 1.64 |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 12 | 12 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 12 | 12 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (c3ff42db76f6) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_vol2vol.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, options short of their values, checks |
| `registrations` | pass | 2/2 | every way to register |
| `volumes` | pass | 2/2 | every kind of volume, every way of sampling |
| `ways` | pass | 2/2 | the kernel, the displacement, the fills, the shift map, the grid kept |
| `after` | pass | 2/2 | what follows the resampling |
| `crop` | pass | 2/2 | the crop and its scale |
| `subject` | pass | 2/2 | the subject's volumes, the atlases |
| `cost` | pass | 2/2 | the cost of a boundary |
| `morphs` | pass | 2/2 | the subject's morph, its inverse, the mode filter |
| `gcam` | pass | 2/2 | a chain of transforms, a morph and a shift map |
| `warp` | pass | 2/2 | SPM's warp |
| `points` | pass | 2/2 | one point through a transform |
| `random-smoke` | pass | 2/2 | 60 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 600 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 7/7 | fMRIPrep's and recon-all's calls on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 4/4 | fMRIPrep's and recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 7/7 | fMRIPrep's and recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 4/4 | fMRIPrep's and recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 7/7 | fMRIPrep's and recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 4/4 | fMRIPrep's and recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 7/7 | fMRIPrep's and recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 4/4 | fMRIPrep's and recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 7/7 | fMRIPrep's and recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 4/4 | fMRIPrep's and recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 7/7 | fMRIPrep's and recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 4/4 | fMRIPrep's and recon-all's calls on a recorded head |
