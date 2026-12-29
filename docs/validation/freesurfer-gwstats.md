# Parity: FreeSurfer mris_autodet_gwstats: the clean room

**All cases agree.** 24 cases on the `standard` tier: 24 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_autodet_gwstats (the clean room, crates/larmorx-fs-surfaces)
- **Reference:** FreeSurfer 8.2.0's mris_autodet_gwstats, run beside larmorx in a folder made for the case; recon-all's own files and log
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-29 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-gwstats --tier standard`
- **Original programs:** 344 runs: 0 from the oracle cache, 344 run (344 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 138 chosen lines on 6 made heads seeded heads with seeded limits, and recon-all's calls on the recorded heads: exit status, both streams and the file written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the file written | identical with `reproduce` |
| the default | identical, or the spec's answer with the defect named |
| recon-all's calls | every byte of the file and every line of the log |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 6 | 6 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 16 | 16 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (b14ccfe395eb) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mris_autodet_gwstats.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options, missing values, the checks in their order |
| `calls` | pass | 2/2 | recon-all's call on every kind of head, one surface or two |
| `formats` | pass | 2/2 | volumes in other formats |
| `limits` | pass | 2/2 | limits given, sensible or not |
| `endless` | pass | 2/2 | limits without end, or that are no numbers |
| `volumes` | pass | 2/2 | volumes and files that are not what they should be |
| `random-smoke` | pass | 2/2 | 8 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 150 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-base` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp1` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp2` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 4/4 | recon-all's calls on a recorded head |
