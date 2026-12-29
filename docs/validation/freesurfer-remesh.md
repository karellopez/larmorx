# Parity: FreeSurfer mris_remesh: the clean room

**All cases agree.** 50 cases on the `standard` tier: 50 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_remesh (the clean room, crates/larmorx-fs-surfaces)
- **Reference:** FreeSurfer 8.2.0's mris_remesh, run beside larmorx in a folder made for the case; recon-all's own surfaces
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-28 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-remesh --tier standard`
- **Original programs:** 365 runs: 0 from the oracle cache, 365 run (365 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 53 chosen calls (every target, option and failure, on cubes whose many equal edges test the order of the steps), seeded surfaces with seeded targets, and recon-all's call on the recorded heads.

## Thresholds

| Quantity | Requirement |
|---|---|
| every option, target and failure: exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |
| recon-all's call on the recorded heads, both modes, on one thread and on four | every coordinate and face of the surface it kept |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 4 | 4 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 44 | 44 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (6f48edf2ee74) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mris_remesh.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `even` | pass | 2/2 | --remesh: every edge a little shorter than they are |
| `count` | pass | 2/2 | --nvert and --desired-face-area: a count of vertices |
| `length` | pass | 2/2 | --edge-len |
| `messages` | pass | 2/2 | the command line, and files that are not there or cannot be written |
| `random-smoke` | pass | 2/2 | 12 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 300 lines drawn with volumes made for them |
| `head-ds005454-sub-16-classic-lh-sub-16` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005454-sub-16-classic-rh-sub-16` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005454-sub-16-classic-1thread-lh-sub-16` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005454-sub-16-classic-1thread-rh-sub-16` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000114-sub-01-classic-tp1-lh-sub-01_ses-test` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000114-sub-01-classic-tp1-rh-sub-01_ses-test` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000114-sub-01-classic-base-lh-sub-01_base` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000114-sub-01-classic-base-rh-sub-01_base` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000114-sub-01-classic-tp2-lh-sub-01_ses-retest` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000114-sub-01-classic-tp2-rh-sub-01_ses-retest` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000256-sub-CTS203-classic-t2pial-lh-sub-CTS203` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000256-sub-CTS203-classic-t2pial-rh-sub-CTS203` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005454-sub-16-v8-lh-sub-16` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005454-sub-16-v8-rh-sub-16` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000228-sub-pixar008-v8-lh-sub-pixar008` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000228-sub-pixar008-v8-rh-sub-pixar008` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000005-sub-01-classic-lh-sub-01` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000005-sub-01-classic-rh-sub-01` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000005-sub-01-classic-1thread-lh-sub-01` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000005-sub-01-classic-1thread-rh-sub-01` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000228-sub-pixar008-classic-lh-sub-pixar008` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000228-sub-pixar008-classic-rh-sub-pixar008` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000228-sub-pixar008-classic-1thread-lh-sub-pixar008` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000228-sub-pixar008-classic-1thread-rh-sub-pixar008` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds004173-sub-603309-classic-lh-sub-603309` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds004173-sub-603309-classic-rh-sub-603309` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds004173-sub-603309-classic-1thread-lh-sub-603309` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds004173-sub-603309-classic-1thread-rh-sub-603309` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000005-sub-01-v8-lh-sub-01` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds000005-sub-01-v8-rh-sub-01` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds004173-sub-603309-v8-lh-sub-603309` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds004173-sub-603309-v8-rh-sub-603309` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds002422-sub-02-v8-lh-sub-02` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds002422-sub-02-v8-rh-sub-02` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds002422-sub-02-classic-lh-sub-02` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds002422-sub-02-classic-rh-sub-02` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds002422-sub-02-classic-1thread-lh-sub-02` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds002422-sub-02-classic-1thread-rh-sub-02` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005003-sub-RS001-classic-lh-sub-RS001` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005003-sub-RS001-classic-rh-sub-RS001` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005003-sub-RS001-classic-1thread-lh-sub-RS001` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005003-sub-RS001-classic-1thread-rh-sub-RS001` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005003-sub-RS001-v8-lh-sub-RS001` | pass | 2/2 | recon-all's call on a recorded head |
| `head-ds005003-sub-RS001-v8-rh-sub-RS001` | pass | 2/2 | recon-all's call on a recorded head |
