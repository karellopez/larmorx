# Parity: FreeSurfer mris_label2annot: the clean room

**All cases agree.** 11 cases on the `standard` tier: 11 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_label2annot (the clean room, crates/larmorx-fs-measures)
- **Reference:** FreeSurfer 8.2.0's mris_label2annot, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-label2annot --tier standard`
- **Original programs:** 330 runs: 0 from the oracle cache, 330 run (330 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 110 chosen lines (every option, kind of label and failure) and seeded labels with seeded calls: exit status, both streams and the files written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |
| recon-all's calls | every file it left, in both modes |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 3 | 3 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 6 | 6 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (96a39075e411) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mris_label2annot.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, the help, versions, unknown options, missing values, what is lacking |
| `options` | pass | 2/2 | the labels and what decides between them |
| `table` | pass | 2/2 | the labels that the table names |
| `random-smoke` | pass | 2/2 | 20 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 200 lines drawn with volumes made for them |
| `recorded-ds000005-sub-01-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `recorded-ds000228-sub-pixar008-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `recorded-ds002422-sub-02-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `recorded-ds004173-sub-603309-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `recorded-ds005003-sub-RS001-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `recorded-ds005454-sub-16-classic` | pass | 2/2 | recon-all's calls on a recorded head |
