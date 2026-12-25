# Parity: FreeSurfer mri_robust_register: the clean room

**All cases agree.** 17 cases on the `standard` tier: 17 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_robust_register (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_robust_register, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-25 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-robust-register --tier standard`
- **Original programs:** 720 runs: 6 from the oracle cache, 714 run (714 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 556 chosen lines (every option, model, measure, type, orientation, plane, level of the pyramids, known transform, mask and output, with values that are no numbers and names of nothing), seeded pairs of images of a made-up head with options drawn in twos and threes, and fMRIPrep's call on six recorded heads: exit status, both streams (every iteration's change among them) and every file written.

**Time** in seconds, the program's start, reading and writing included, each program on the same count of threads (a first estimate: the machine's load was 65):

| Call | Threads | FreeSurfer | larmorx | |
|---|---|---|---|---|
| `mri_robust_template`, two T1-weighted images (sMRIPrep) | 1 | 41.0 | 14.1 | 2.9 times faster |
| `mri_robust_template`, two T1-weighted images (sMRIPrep) | 4 | 47.5 | 6.8 | 7.0 times faster |
| `mri_robust_template`, two T1-weighted images (sMRIPrep) | 8 | 35.8 | 7.2 | 5.0 times faster |
| `mri_robust_template`, three of them (sMRIPrep) | 1 | 74.8 | 21.8 | 3.4 times faster |
| `mri_robust_template`, three of them (sMRIPrep) | 4 | 45.2 | 14.9 | 3.0 times faster |
| `mri_robust_template`, three of them (sMRIPrep) | 8 | 44.7 | 16.5 | 2.7 times faster |
| `mri_robust_template`, three, unbiased (sMRIPrep `--longitudinal`) | 1 | 236.4 | 68.3 | 3.5 times faster |
| `mri_robust_template`, three, unbiased (sMRIPrep `--longitudinal`) | 4 | 155.2 | 45.2 | 3.4 times faster |
| `mri_robust_template`, three, unbiased (sMRIPrep `--longitudinal`) | 8 | 194.7 | 47.1 | 4.1 times faster |
| `mri_robust_template`, two time points (recon-all `-base`) | 1 | 52.0 | 16.9 | 3.1 times faster |
| `mri_robust_template`, two time points (recon-all `-base`) | 4 | 57.1 | 16.0 | 3.6 times faster |
| `mri_robust_template`, two time points (recon-all `-base`) | 8 | 56.2 | 14.4 | 3.9 times faster |
| `mri_robust_register`, a head's `T1.mgz` onto its scan (fMRIPrep) | 1 | 97.3 | 34.1 | 2.9 times faster |
| `mri_robust_register`, a head's `T1.mgz` onto its scan (fMRIPrep) | 4 | 101.8 | 21.8 | 4.7 times faster |
| `mri_robust_register`, a head's `T1.mgz` onto its scan (fMRIPrep) | 8 | 125.2 | 30.4 | 4.1 times faster |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 9 | 9 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 6 | 6 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (174198ff14d6) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_robust_register.md`, `specs/freesurfer-robust.md` and runs of FreeSurfer's program, which is never started with `--debug` or `--verbose`: what they print is written from the text (`--verbose 2`'s lines are those of `--test`, which is compared). FreeSurfer's program takes `cabs`, `csqrt`, `clog` and `acos` as the project has decided them (correctly rounded, `validation/investigations/freesurfer-cleanroom-volumes/decided-libm`).

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, options short of their values, checks |
| `robust` | pass | 2/2 | the robust registration and its settings |
| `levels` | pass | 2/2 | the levels of the pyramids |
| `images` | pass | 2/2 | types, orientations, extents and planes |
| `start` | pass | 2/2 | transforms and intensities that are known, masks |
| `outputs` | pass | 2/2 | the files written and those that cannot be |
| `entropy` | pass | 2/2 | the entropy images |
| `powell` | pass | 2/2 | the measures that Powell's method minimizes |
| `test` | pass | 2/2 | the test mode, whose registration tells all it does |
| `random-smoke` | pass | 2/2 | 8 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 150 lines drawn with volumes made for them |
| `head-ds000005-sub-01-classic` | pass | 5/5 | fMRIPrep's call on a recorded head |
| `head-ds004173-sub-603309-classic` | pass | 5/5 | fMRIPrep's call on a recorded head |
| `head-ds005003-sub-RS001-classic` | pass | 5/5 | fMRIPrep's call on a recorded head |
| `head-ds000228-sub-pixar008-classic` | pass | 5/5 | fMRIPrep's call on a recorded head |
| `head-ds002422-sub-02-classic` | pass | 5/5 | fMRIPrep's call on a recorded head |
| `head-ds005454-sub-16-classic` | pass | 5/5 | fMRIPrep's call on a recorded head |
