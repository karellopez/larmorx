# Parity: FreeSurfer tkregister2_cmdl: the clean room

**All cases agree.** 9 cases on the `standard` tier: 9 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer tkregister2_cmdl (the clean room, crates/larmorx-fs-cortex)
- **Reference:** FreeSurfer 8.2.0's tkregister2_cmdl, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-25 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-tkreg --tier standard`
- **Original programs:** 870 runs: 0 from the oracle cache, 870 run (870 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 230 chosen lines (every option, message and failure of the specification; every source of a registration with every form it is written in, on three kinds of targets) and drawn ones, on volumes that hold headers only.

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

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (3710a497276d) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/tkregister2_cmdl.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, versions, unknown options, missing values, the checks |
| `sources` | pass | 2/2 | every source of a registration, on three kinds of targets, written in every form |
| `files` | pass | 2/2 | a registration's file read: its methods, endings and faults |
| `outputs` | pass | 2/2 | where the results go, and those that cannot be written |
| `volumes` | pass | 2/2 | the two volumes: names, formats, orientations |
| `talairach` | pass | 2/2 | the talairach mode, the atlas's transforms, FSL's folders |
| `fsl` | pass | 2/2 | FSL's templates and output types |
| `random-smoke` | pass | 2/2 | 40 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 600 lines drawn with volumes made for them |
