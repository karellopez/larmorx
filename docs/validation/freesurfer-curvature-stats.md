# Parity: FreeSurfer mris_curvature_stats: the clean room

**All cases agree.** 15 cases on the `standard` tier: 15 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_curvature_stats (the clean room, crates/larmorx-fs-measures)
- **Reference:** FreeSurfer 8.2.0's mris_curvature_stats, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-curvature-stats --tier standard`
- **Original programs:** 494 runs: 0 from the oracle cache, 494 run (494 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 279 chosen lines (every option, kind of curvature, label and failure) and seeded surfaces with seeded calls: exit status, both streams and the files written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0 and the last bits that correctly rounded angles give, or the spec's answer with the defect named |
| recon-all's calls | every file it left with `reproduce`, by default at most one line in ten of the table with other last digits, and some hundred curvatures; every line it said, but by default the warnings of FS-375 |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 7 | 7 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 6 | 6 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (ad6623af3de7) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mris_curvature_stats.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options, what is lacking |
| `files` | pass | 2/2 | curvature files: read, averaged, scaled, normalized |
| `surface` | pass | 2/2 | the surface's own curvatures |
| `written` | pass | 2/2 | the table in a file, the curvatures' files |
| `label` | pass | 2/2 | a label's vertices alone |
| `filters` | pass | 2/2 | vertices left out by their values |
| `histograms` | pass | 2/2 | histograms |
| `random-smoke` | pass | 2/2 | 15 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 200 lines drawn with volumes made for them |
| `recorded-ds000005-sub-01-classic` | pass | 5/5 | recon-all's calls on a recorded head |
| `recorded-ds000228-sub-pixar008-classic` | pass | 5/5 | recon-all's calls on a recorded head |
| `recorded-ds002422-sub-02-classic` | pass | 5/5 | recon-all's calls on a recorded head |
| `recorded-ds004173-sub-603309-classic` | pass | 5/5 | recon-all's calls on a recorded head |
| `recorded-ds005003-sub-RS001-classic` | pass | 5/5 | recon-all's calls on a recorded head |
| `recorded-ds005454-sub-16-classic` | pass | 5/5 | recon-all's calls on a recorded head |
