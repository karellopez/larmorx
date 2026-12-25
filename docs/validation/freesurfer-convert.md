# Parity: FreeSurfer mri_convert: the clean room

**All cases agree.** 30 cases on the `standard` tier: 30 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_convert (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_convert, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-convert --tier standard`
- **Original programs:** 3287 runs: 0 from the oracle cache, 3287 run (3287 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 2552 chosen lines (every option alone, with values that are no numbers, missing ones and names of nothing), seeded volumes with options drawn in twos and threes, and recon-all's own calls on the recorded heads: exit status, both streams and every file written.

**Time** of its calls on a recorded head, in seconds, the program's start, reading and writing included (a first estimate: the machine's load was 35); FreeSurfer's program works on one thread:

| Call | FreeSurfer | larmorx, 1 thread | 4 threads | 8 threads |
|---|---|---|---|---|
| conformed (recon-all's orig.mgz) | 2.06 | 0.51 | 0.21 | 0.17 |
| to NIfTI (fMRIPrep) | 1.00 | 0.15 | 0.08 | 0.07 |
| onto another grid, nearest | 2.67 | 0.35 | 0.24 | 0.22 |
| onto another grid | 1.92 | 0.43 | 0.15 | 0.15 |
| to Talairach space | 1.90 | 0.53 | 0.17 | 0.13 |
| cubic B-spline | 5.22 | 3.82 | 3.78 | 3.36 |
| smoothed by 3 mm | 11.43 | 0.52 | 0.32 | 1.73 |
| labels eroded | 4.01 | 2.06 | 0.83 | 0.42 |
| twice as many voxels an axis | 4.16 | 4.16 | 0.28 | 0.32 |
| as text | 2.76 | 1.36 | 2.08 | 3.11 |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 15 | 15 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 13 | 13 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (6f93e6b07eda) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_convert.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, options short of their values, names missing, refused combinations |
| `values` | pass | 2/2 | the options' numbers that are none, or odd ones |
| `reports` | pass | 2/2 | the command line read only, the volumes' reports |
| `input` | pass | 2/2 | the inputs: formats, names, frames, failures |
| `header` | pass | 2/2 | the input's header from the command line |
| `voxels` | pass | 2/2 | the steps on the input |
| `grids` | pass | 2/2 | the template: conformed, of other voxels, another volume's |
| `types` | pass | 2/2 | the change of type |
| `transforms` | pass | 2/2 | linear transforms |
| `arrays` | pass | 2/2 | every kind of transform array, both ways |
| `morphs` | pass | 2/2 | morphs applied, inverted, and as the input |
| `after` | pass | 2/2 | the steps after the grid |
| `output` | pass | 2/2 | the output: names, formats, text, a file a frame |
| `tables` | pass | 2/2 | tables of statistics |
| `outlines` | pass | 2/2 | series of outlines |
| `random-smoke` | pass | 2/2 | 60 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 600 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 13/13 | recon-all's calls on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 14/14 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 13/13 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 14/14 | recon-all's calls on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 21/21 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 13/13 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 14/14 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 13/13 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 14/14 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 13/13 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 14/14 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 13/13 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 14/14 | recon-all's calls on a recorded head |
