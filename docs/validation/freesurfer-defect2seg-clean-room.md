# Parity: FreeSurfer defect2seg: the clean room

**All cases agree.** 21 cases on the `standard` tier: 21 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer defect2seg (the clean room, crates/larmorx-fs-scripts)
- **Reference:** FreeSurfer 8.2.0's defect2seg, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-28 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-defect2seg-clean-room --tier standard`
- **Original programs:** 223 runs: 0 from the oracle cache, 223 run (223 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 61 chosen lines (every option, message and failure of the specification) and drawn ones on small made subjects, and recon-all's step on the recorded heads: the labels, the points, every voxel of the volume, every line of the log.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files, the log | identical with `reproduce` |
| the default | identical, or the defect named |
| recon-all's step, both modes | every byte of the labels and points, every voxel, every line of the log |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 3 | 3 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 16 | 16 | 0 | 0 | 0 |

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

The clean room was written from `specs/defect2seg.md` and runs of FreeSurfer's script, which was never opened.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, the help, the version, unknown options, missing values, the checks and their order |
| `runs` | pass | 2/2 | the subject's and the given files |
| `failures` | pass | 2/2 | what ends the script before its second step |
| `random-smoke` | pass | 2/2 | 12 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 150 lines drawn with volumes made for them |
| `head-ds005454-sub-16-classic` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-tp2` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-tp1` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-base` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-v8` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-classic` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds005454-sub-16-v8` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-classic` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-v8` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-classic` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds000256-sub-CTS203-classic-t2pial` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-v8` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-v8` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-classic` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-v8` | pass | 7/7 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-classic` | pass | 7/7 | recon-all's step on a recorded head |
