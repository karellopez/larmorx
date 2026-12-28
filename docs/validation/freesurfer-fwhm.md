# Parity: FreeSurfer mri_fwhm: the clean room

**All cases agree.** 15 cases on the `standard` tier: 15 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_fwhm (the clean room, crates/larmorx-fs-cortex)
- **Reference:** FreeSurfer 8.2.0's mri_fwhm, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-28 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-fwhm --tier standard`
- **Original programs:** 1139 runs: 0 from the oracle cache, 1139 run (1139 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 483 chosen lines (every option, message and failure of the specification) and drawn ones on small made series of every type, with values that are no numbers among them; two functional series of fMRIPrep's runs measured, smoothed within their masks and smoothed to a width, two heads' anatomical volumes smoothed and filtered: every file, bit for bit, and every line.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical, or the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 9 | 9 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 4 | 4 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (4719fc24fe8b) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_fwhm.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, versions, unknown options, missing values, what is checked at once and at the end |
| `input` | pass | 2/2 | the input: every kind of volume, few frames and few voxels, values that are no numbers |
| `mask` | pass | 2/2 | the mask: every kind, thresholds, automatic, turned round, eroded, written, what cannot be used |
| `trend` | pass | 2/2 | the trend: orders, regressors, what has no inverse, what is saved |
| `smooth` | pass | 2/2 | the smoothings before a measurement: widths, single axes, mixtures, over the frames, squares, within the mask or everyw… |
| `alone` | pass | 2/2 | --smooth-only: every smoothing alone and together, the median, the motion blurs, the values brought to one scale |
| `to` | pass | 2/2 | --to-fwhm: tolerances, counts of trials, what cannot be reached, the file, with smoothings before it |
| `outputs` | pass | 2/2 | the measurements' files, every one alone, further distances, what cannot be written |
| `soap` | pass | 2/2 | --soap: the values between control points, what cannot be read |
| `random-smoke` | pass | 2/2 | 40 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 600 lines drawn with volumes made for them |
| `series-sub-01` | pass | 2/2 | fMRIPrep's functional series measured and smoothed |
| `series-sub-02` | pass | 2/2 | fMRIPrep's functional series measured and smoothed |
| `volumes-sub-01` | pass | 2/2 | a head's volumes smoothed and filtered |
| `volumes-sub-16` | pass | 2/2 | a head's volumes smoothed and filtered |
