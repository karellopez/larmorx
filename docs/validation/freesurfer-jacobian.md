# Parity: FreeSurfer mris_jacobian: the clean room

**All cases agree.** 10 cases on the `standard` tier: 10 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_jacobian (the clean room, crates/larmorx-fs-measures)
- **Reference:** FreeSurfer 8.2.0's mris_jacobian, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-jacobian --tier standard`
- **Original programs:** 220 runs: 0 from the oracle cache, 220 run (220 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 60 chosen lines (every option, format and failure) and seeded surfaces with seeded calls: exit status, both streams and the file written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the file written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0 and the last bit of a logarithm, or the spec's answer with the defect named |
| recon-all's calls | every file it left, in both modes |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 2 | 2 | 0 | 0 | 0 |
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

The clean room was written from `specs/mris_jacobian.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `calls` | pass | 2/2 | the areas' ratio, its logarithm and its inverse, with and without the whole areas |
| `messages` | pass | 2/2 | the command line and files that cannot be read |
| `random-smoke` | pass | 2/2 | 10 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 150 lines drawn with volumes made for them |
| `recorded-ds000005-sub-01-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `recorded-ds000228-sub-pixar008-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `recorded-ds002422-sub-02-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `recorded-ds004173-sub-603309-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `recorded-ds005003-sub-RS001-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `recorded-ds005454-sub-16-classic` | pass | 2/2 | recon-all's calls on a recorded head |
