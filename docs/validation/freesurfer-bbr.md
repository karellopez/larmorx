# Parity: FreeSurfer bbregister: the clean room

**All cases agree.** 14 cases on the `standard` tier: 14 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer bbregister (the clean room, crates/larmorx-fs-cortex)
- **Reference:** FreeSurfer 8.2.0's bbregister, run beside larmorx in a folder made for the case; its results on real heads kept
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-25 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-bbr --tier standard`
- **Original programs:** 217 runs: 0 from the oracle cache, 217 run (217 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 133 chosen lines (every option, message and failure of the specification larmorx has the programs for) and drawn ones on a small made subject; whole runs on five real heads as fMRIPrep and sMRIPrep call it (functional reference images of fMRIPrep's runs, a T2-weighted image): every file, the log and the summaries included, and every line.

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
| larmorx | 0.1.0rc1 (3710a497276d) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/bbregister.md` and runs of FreeSurfer's script.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, versions, unknown options, missing values, the checks |
| `first` | pass | 2/2 | the first registration: every way larmorx has, one given, an intermediate volume, the one written |
| `volume` | pass | 2/2 | the volume: its kinds, frames, smoothing, a map of shifts, the target |
| `vertices` | pass | 2/2 | the surfaces, the distances, labels and masks |
| `passes` | pass | 2/2 | the cost's form and the two searches |
| `reports` | pass | 2/2 | the files asked for, where they go and where they cannot |
| `feat` | pass | 2/2 | an FSL folder |
| `random-smoke` | pass | 2/2 | 4 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 80 lines drawn with volumes made for them |
| `whole-sub-01.coreg` | pass | 2/2 | a whole run on a real head |
| `whole-sub-02.header9` | pass | 2/2 | a whole run on a real head |
| `whole-sub-16.array` | pass | 2/2 | a whole run on a real head |
| `whole-sub-RS001.reports` | pass | 2/2 | a whole run on a real head |
| `whole-sub-CTS203.t2w` | pass | 2/2 | a whole run on a real head |
