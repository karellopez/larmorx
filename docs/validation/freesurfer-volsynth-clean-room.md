# Parity: FreeSurfer mri_volsynth: the clean room

**All cases agree.** 10 cases on the `standard` tier: 10 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_volsynth (the clean room, crates/larmorx-fs-scripts)
- **Reference:** FreeSurfer 8.2.0's mri_volsynth, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-volsynth-clean-room --tier standard`
- **Original programs:** 728 runs: 0 from the oracle cache, 728 run (728 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 296 chosen lines (every distribution, option, message and failure of the specification) and drawn ones, each with a seed: the volume, every byte. Smoothing with `--fft`, whose bits are those of FreeSurfer's own transform in single precision: every value, to 2 hundred-thousandths of the largest.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the defect named |
| `--fft` with `reproduce` | the same lines; every value within 2e-5 of the largest |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 8 | 8 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (9167a69bb5b3) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_volsynth.md` and runs of FreeSurfer's program. A seed that the clock gives is hidden. `--debug` is written from the specification and compared with nothing: FreeSurfer's program is never run with it.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, unknown options, missing values, the checks and their order |
| `distributions` | pass | 2/2 | every distribution, on a grid of its own and on a volume's |
| `shapes` | pass | 2/2 | the shapes and their numbers |
| `grids` | pass | 2/2 | the size, the voxels, the directions, the place |
| `afterwards` | pass | 2/2 | what is done to the values |
| `surfaces` | pass | 2/2 | values of a surface's vertices |
| `residuals` | pass | 2/2 | noise like a series' residuals |
| `random-smoke` | pass | 2/2 | 25 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 400 lines drawn with volumes made for them |
| `fourier` | pass | 14/14 | smoothing through the Fourier transform |
