# Parity: FreeSurfer mri_make_uchar: the clean room

**1 case(s) fail.** 25 cases on the `standard` tier: 24 pass, 0 rejected by both, 0 expected divergences, 1 failures.

- **Validated:** larmorx freesurfer mri_make_uchar (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_make_uchar, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-22 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-make-uchar --tier standard`
- **Original programs:** 1162 runs: 0 from the oracle cache, 1162 run (1162 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 268 chosen lines (every option, kind of volume and transform, and the failures), seeded volumes with seeded transforms and options, and `mri_nu_correct.mni`'s call on the recorded heads: exit status, both streams and every file written.

**Time** of recon-all's calls on a recorded head, 256³ voxels, one thread, the program's start, reading and writing included (medians of 5 calls in turns; a first estimate: the machine's load was 27):

| Call | FreeSurfer, ms | larmorx, ms | processor's time |
|---|---|---|---|
| `nu.mgz transforms/talairach.xfm out.mgz` | 4575 | 316 | 15.0 times less |
| `nu.mgz transforms/talairach.xfm out.mgh` | 3735 | 213 | 17.3 times less |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 5 | 5 | 0 | 0 | 0 |
| random | 2 | 1 | 0 | 0 | 1 |
| recorded | 18 | 18 | 0 | 0 | 0 |

## Failures

### `random-standard`

800 seeded volumes, transforms and options

- **800 lines** (count = 1, threshold 0): '-f 0.006 r.mgz r.xfm r.mgz': default: files [] / ['r.mgz']

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (00dfae12a4e2-dirty) |
| larmorx-testdata | 52e371aab0ac |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_make_uchar.md` and runs of FreeSurfer's program. The real call's input, a volume of floats between two steps, is not kept by recon-all: the conformed volume scaled as the step before scales it stands for it.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: versions, the usage, unknown options, options without a value |
| `volumes` | pass | 2/2 | every kind of volume with two transforms |
| `transforms` | pass | 2/2 | every kind of transform |
| `options` | pass | 2/2 | the percentiles, the radius, the two files |
| `files` | pass | 2/2 | the inputs and outputs that cannot be read or written, and in place |
| `random-smoke` | pass | 2/2 | 40 seeded volumes, transforms and options |
| `random-standard` | fail | 1/2 | 800 seeded volumes, transforms and options |
| `calls-ds000005-sub-01-classic` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds000005-sub-01-classic-1thread` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds000228-sub-pixar008-classic-1thread` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds002422-sub-02-classic-1thread` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds004173-sub-603309-classic-1thread` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds005003-sub-RS001-classic-1thread` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds005454-sub-16-classic-1thread` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 3/3 | mri_nu_correct.mni's call on a recorded head |
