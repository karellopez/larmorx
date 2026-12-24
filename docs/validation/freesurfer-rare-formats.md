# Parity: FreeSurfer's rarer volume formats: the clean rooms

**All cases agree.** 6 cases on the `standard` tier: 6 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_convert and mri_info (the clean rooms, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's programs, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-rare-formats --tier standard`
- **Original programs:** 472 runs: 0 from the oracle cache, 472 run (472 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 472 lines on small files of 6 formats, whole and damaged: exit status, both streams and every file written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| format | 6 | 6 | 0 | 0 | 0 |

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

The readers were written from `specs/freesurfer-io.md` and runs of FreeSurfer's programs.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `roi` | pass | 2/2 | GE region-of-interest files |
| `minc` | pass | 2/2 | MINC 1 files |
| `gifti` | pass | 2/2 | GIFTI files as volumes |
| `afni` | pass | 2/2 | AFNI datasets |
| `gdf` | pass | 2/2 | GDF volumes |
| `nrrd` | pass | 2/2 | NRRD files |
