# Parity: FreeSurfer mri_segreg: the clean room

**All cases agree.** 14 cases on the `standard` tier: 14 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_segreg (the clean room, crates/larmorx-fs-cortex)
- **Reference:** FreeSurfer 8.2.0's mri_segreg, run beside larmorx in a folder made for the case; its results on real heads kept from its own bbregister
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-25 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-segreg --tier standard`
- **Original programs:** 583 runs: 0 from the oracle cache, 583 run (583 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 158 chosen lines (every option, message and failure of the specification) and drawn ones on a small made subject; `bbregister`'s two calls on real heads (functional reference images of fMRIPrep's runs, a T2-weighted image): every file, the summary included, and every line.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 7 | 7 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 5 | 5 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (c3169e23f4c1) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_segreg.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, versions, unknown options, missing values, the checks |
| `start` | pass | 2/2 | the registration to begin with, the changes asked for, the subject |
| `volume` | pass | 2/2 | the volume: its kinds, frames, smoothing, absolute values, every interpolation, a shift map |
| `vertices` | pass | 2/2 | the surfaces, the distances, labels, masks and what is not there |
| `cost` | pass | 2/2 | the cost's forms, contrasts to come near to, zeros |
| `search` | pass | 2/2 | the parameters and the searches before Powell's |
| `reports` | pass | 2/2 | the files asked for, and those that cannot be written |
| `random-smoke` | pass | 2/2 | 25 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 400 lines drawn with volumes made for them |
| `calls-sub-01` | pass | 2/2 | bbregister's two calls on a real head |
| `calls-sub-02` | pass | 2/2 | bbregister's two calls on a real head |
| `calls-sub-16` | pass | 2/2 | bbregister's two calls on a real head |
| `calls-sub-RS001` | pass | 2/2 | bbregister's two calls on a real head |
| `calls-sub-CTS203` | pass | 2/2 | bbregister's two calls on a real head |
