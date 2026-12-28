# Parity: FreeSurfer pctsurfcon: the clean room

**All cases agree.** 37 cases on the `standard` tier: 37 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer pctsurfcon (the clean room, crates/larmorx-fs-scripts)
- **Reference:** FreeSurfer 8.2.0's pctsurfcon, run beside larmorx in a folder made for the case; recon-all's own files
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-28 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-pctsurfcon-clean-room --tier standard`
- **Original programs:** 187 runs: 0 from the oracle cache, 187 run (187 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 59 chosen lines (every option, message and failure of the specification) and drawn ones on a small made subject, and recon-all's steps on the recorded heads: the map of the contrast and the table of its statistics.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files, the log | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the defect named |
| recon-all's step, both modes | every value of the map, every line of the statistics but those that describe the run |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 3 | 3 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 32 | 32 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (dd5a6d267d95) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/pctsurfcon.md` and runs of FreeSurfer's script, which was never opened.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, the version, unknown options, missing values, the checks and their order |
| `runs` | pass | 2/2 | the contrast and its statistics: every option |
| `failures` | pass | 2/2 | what is not there, what cannot be written |
| `random-smoke` | pass | 2/2 | 8 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 120 lines drawn with volumes made for them |
| `head-ds005454-sub-16-classic-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005454-sub-16-classic-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-tp2-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-tp2-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-tp1-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-tp1-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-long-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-long-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000256-sub-CTS203-classic-t2pial-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000256-sub-CTS203-classic-t2pial-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005454-sub-16-v8-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005454-sub-16-v8-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-classic-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-classic-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-v8-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-v8-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-classic-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-classic-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-classic-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-classic-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-v8-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-v8-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-v8-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-v8-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-v8-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-v8-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-classic-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-classic-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-classic-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-classic-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-v8-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-v8-rh` | pass | 3/3 | recon-all's step on a recorded head |
