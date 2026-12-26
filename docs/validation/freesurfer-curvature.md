# Parity: FreeSurfer mris_curvature: the clean room

**All cases agree.** 22 cases on the `standard` tier: 22 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_curvature (the clean room, crates/larmorx-fs-surfaces)
- **Reference:** FreeSurfer 8.2.0's mris_curvature, run beside larmorx in a folder made for the case; recon-all's own files and log
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-25 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-curvature --tier standard`
- **Original programs:** 400 runs: 0 from the oracle cache, 400 run (400 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 138 chosen lines on 6 made surfaces, seeded surfaces with seeded options, and recon-all's calls on the recorded heads: exit status, both streams and every file written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, every file | identical with `reproduce` |
| the default | identical, or the spec's answer with the defect named |
| recon-all's calls | every byte of the maps and every line of the log |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 7 | 7 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 13 | 13 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (964121e624fc) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/freesurfer-mris-curvature.md`, `specs/mris_curvature.md` and runs of FreeSurfer's program. Not in it yet, refused by name: `-p` (patches), `-param`, and the `-curvs`, `-H`, `-K`, `-k1`, `-k2`, `-k1k2` volumes.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options, missing values, names |
| `maps` | pass | 2/2 | the maps on every kind of surface |
| `sizes` | pass | 2/2 | neighbourhoods of other sizes |
| `share` | pass | 2/2 | the extremes cut |
| `sampled` | pass | 2/2 | neighbours drawn from far rings |
| `sphere` | pass | 2/2 | neighbours by their distance on the sphere |
| `names` | pass | 2/2 | other places and names |
| `random-smoke` | pass | 2/2 | 12 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 250 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 8/8 | recon-all's calls on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 8/8 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 8/8 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 8/8 | recon-all's calls on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 8/8 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 8/8 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 8/8 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 8/8 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 8/8 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 8/8 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 8/8 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 8/8 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 8/8 | recon-all's calls on a recorded head |
