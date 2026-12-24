# Parity: FreeSurfer mri_convert: the clean room

**All cases agree.** 29 cases on the `standard` tier: 29 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_convert (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_convert, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-convert --tier standard`
- **Original programs:** 3262 runs: 0 from the oracle cache, 3262 run (3262 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 2532 chosen lines (every option alone, with values that are no numbers, missing ones and names of nothing), seeded volumes with options drawn in twos and threes, and recon-all's own calls on the recorded heads: exit status, both streams and every file written.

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
| recorded | 12 | 12 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (d65d1e3923ad) |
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
| `calls-ds002422-sub-02-classic` | pass | 13/13 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 14/14 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 13/13 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 14/14 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 13/13 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 14/14 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 13/13 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 14/14 | recon-all's calls on a recorded head |
