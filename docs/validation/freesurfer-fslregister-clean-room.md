# Parity: FreeSurfer fslregister and mni152reg: the clean rooms

**All cases agree.** 8 cases on the `standard` tier: 8 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer fslregister, mni152reg (the clean rooms, crates/larmorx-fs-cortex)
- **Reference:** FreeSurfer 8.2.0's scripts, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-28 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-fslregister-clean-room --tier standard`
- **Original programs:** 125 runs: 0 from the oracle cache, 125 run (125 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 79 chosen lines (every option, message and failure of the specification but those that need the user's own FSL, which the open probe `validation/investigations/freesurfer-fslregister-probe` holds) and drawn ones on a small made subject; the whole search on a recorded head.
**The default** runs larmorx's own FLIRT: its registrations are compared by how far they move the points of a head from where FreeSurfer's put them.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files, the logs | identical with `reproduce` |
| the default | identical, the defect named, or a registration that moves the head's points at most 2 mm from FreeSurfer's on average (voxels of 3 mm, one start of the search) |
| a recorded head by default | 0.5 mm on average with 6 parameters, 1 with 12 |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 4 | 4 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 2 | 2 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (50d01ffb4a90) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean rooms were written from `specs/fslregister.md` and runs of FreeSurfer's scripts, which were never opened.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, the version, unknown options, missing values, the checks and their order |
| `runs` | pass | 2/2 | registrations: the start, FLIRT's words, what is written |
| `failures` | pass | 2/2 | what is not there, what a step says no to |
| `standard` | pass | 2/2 | FSL's standard brain: every option, the messages |
| `random-smoke` | pass | 2/2 | 4 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 40 lines drawn with volumes made for them |
| `head-6` | pass | 5/5 | fMRIPrep's BOLD reference and a recorded head, 6 parameters |
| `head-12` | pass | 5/5 | fMRIPrep's BOLD reference and a recorded head, 12 parameters |
