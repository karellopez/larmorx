# Parity: FreeSurfer mri_coreg: the clean room

**All cases agree.** 15 cases on the `standard` tier: 15 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_coreg (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_coreg, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-coreg --tier standard`
- **Original programs:** 757 runs: 3 from the oracle cache, 754 run (754 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 499 chosen lines (every option, schema of parameters, mask, dither, separation and output, with values that are no numbers, missing ones and names of nothing), seeded pairs of volumes of a made-up head with options drawn in twos and threes, fMRIPrep's call on three recorded heads with their functional runs, and recon-all's on a head with a T2-weighted image: exit status, both streams (every step of the search with its cost) and every file written.

**Time** in seconds on recorded heads, the program's start, reading and writing included, each program on the same count of threads (a first estimate: the machine's load was 39):

| Call | Threads | FreeSurfer | larmorx | |
|---|---|---|---|---|
| a functional reference (fMRIPrep) | 1 | 63.3 | 2.66 | 24 times faster |
| a functional reference (fMRIPrep) | 4 | 31.7 | 1.14 | 28 times faster |
| a functional reference (fMRIPrep) | 8 | 36.2 | 1.12 | 32 times faster |
| a T2-weighted image (recon-all's bbregister) | 1 | 82.3 | 4.21 | 20 times faster |
| a T2-weighted image (recon-all's bbregister) | 4 | 41.4 | 1.41 | 29 times faster |
| a T2-weighted image (recon-all's bbregister) | 8 | 28.2 | 0.96 | 30 times faster |
| a functional reference, FreeSurfer's own settings | 1 | 209.5 | 6.56 | 32 times faster |
| a functional reference, FreeSurfer's own settings | 4 | 89.1 | 2.53 | 35 times faster |
| a functional reference, FreeSurfer's own settings | 8 | 65.0 | 2.03 | 32 times faster |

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
| recorded | 4 | 4 | 0 | 0 | 0 |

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

The clean room was written from `specs/mri_coreg.md` and runs of FreeSurfer's program. FreeSurfer's program is never started with `--debug` or `--diag`, which can print its licence file: these are compared with nothing.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, versions, options short of their values, checks |
| `cost` | pass | 2/2 | the cost before a search |
| `masks` | pass | 2/2 | the masks and the subject |
| `start` | pass | 2/2 | the first registration |
| `search` | pass | 2/2 | whole registrations |
| `powell` | pass | 2/2 | the search's settings |
| `outputs` | pass | 2/2 | the files written and those that cannot be |
| `limits` | pass | 2/2 | what FreeSurfer has no room for, or never ends |
| `alone` | pass | 2/2 | the options that are programs of their own |
| `random-smoke` | pass | 2/2 | 12 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 250 lines drawn with volumes made for them |
| `fmriprep-ds000005-sub-01-classic` | pass | 11/11 | fMRIPrep's call on a recorded head |
| `fmriprep-ds005003-sub-RS001-classic` | pass | 11/11 | fMRIPrep's call on a recorded head |
| `fmriprep-ds002422-sub-02-classic` | pass | 11/11 | fMRIPrep's call on a recorded head |
| `bbregister-ds000256-sub-CTS203-classic-t2pial` | pass | 2/2 | bbregister's call on a recorded head |
