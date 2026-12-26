# Parity: FreeSurfer mri_robust_template: the clean room

**All cases agree.** 15 cases on the `standard` tier: 15 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_robust_template (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_robust_template, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-25 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-robust-template --tier standard`
- **Original programs:** 494 runs: 5 from the oracle cache, 489 run (489 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 384 chosen lines (every option, initial target, average, type, orientation, plane, known transform, mask and output, with values that are no numbers and names of nothing), seeded sets of two to four images of a made-up head with options drawn in twos and threes, and sMRIPrep's calls (`--longitudinal`'s too) and recon-all's on the three scans of a person: exit status, both streams and every file written.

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
| lines | 8 | 8 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 5 | 5 | 0 | 0 | 0 |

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

The clean room was written from `specs/mri_robust_template.md`, `specs/freesurfer-robust.md` and runs of FreeSurfer's program, which is never started with `--debug`: what it prints is written from the text. FreeSurfer's program takes `cabs`, `csqrt`, `clog` and `acos` as the project has decided them (correctly rounded, `validation/investigations/freesurfer-cleanroom-volumes/decided-libm`). The affine mean space (`--affine` without `--fixtp`) is memory contents in FreeSurfer's program (FS-1311): larmorx's is the method's, checked by the crate's tests.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, options short of their values, checks |
| `first` | pass | 2/2 | the registrations onto the initial target |
| `mean` | pass | 2/2 | the space in the middle, and its grid |
| `drawn` | pass | 2/2 | the initial target that is drawn |
| `iterations` | pass | 2/2 | the registrations onto the template, again and again |
| `given` | pass | 2/2 | transforms and intensities that are known, the averages |
| `frames` | pass | 2/2 | one input of several frames |
| `outputs` | pass | 2/2 | the files written and those that cannot be |
| `random-smoke` | pass | 2/2 | 5 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 100 lines drawn with volumes made for them |
| `smriprep-2-ds004173-sub-603309` | pass | 9/9 | a pipeline's call on the scans of a person |
| `smriprep-3-ds004173-sub-603309` | pass | 11/11 | a pipeline's call on the scans of a person |
| `longitudinal-3-ds004173-sub-603309` | pass | 11/11 | a pipeline's call on the scans of a person |
| `recon-all-2-ds004173-sub-603309` | pass | 9/9 | a pipeline's call on the scans of a person |
| `base-2-ds004173-sub-603309` | pass | 9/9 | a pipeline's call on the scans of a person |
