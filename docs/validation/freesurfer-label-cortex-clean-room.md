# Parity: FreeSurfer label-cortex: the clean room

**All cases agree.** 54 cases on the `standard` tier: 54 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer label-cortex (the clean room, crates/larmorx-fs-scripts)
- **Reference:** FreeSurfer 8.2.0's label-cortex, run beside larmorx in a folder made for the case; recon-all's own files
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-28 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-label-cortex-clean-room --tier standard`
- **Original programs:** 394 runs: 0 from the oracle cache, 394 run (394 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 129 chosen lines (every option, message and failure of the specification) and drawn ones on small made subjects, and recon-all's steps on the recorded heads, version 8's with `--fix-ga`: the label, every byte, and every line of the log.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files, the log | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the defect named |
| recon-all's step, both modes | the label it kept, every byte; every line of the log |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 6 | 6 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 46 | 46 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (f35cf88c1f1c) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/label-cortex.md` and runs of FreeSurfer's script, which was never opened. With `--fix-ga` (version 8's call) `mri_vol2surf` leaves out the last point of its line (FS-2356): by default larmorx takes it, some lines of the log count other voxels, and the label is recon-all's all the same; with `reproduce` every line is. One line of that log has no fixed place in FreeSurfer's own runs (`mris_calc`'s on standard error, inside `fscalc`) and is compared without its place. On one hemisphere `mri_label2label` prints another number of vertices than FreeSurfer's (7,689, 7,683), the label being the same, every byte: that line is named, not compared.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, the version, unknown options, missing values, the checks and their order |
| `dry` | pass | 2/2 | every option without the work |
| `ages` | pass | 2/2 | what is made already |
| `variables` | pass | 2/2 | the environment |
| `log` | pass | 2/2 | where the log goes |
| `runs` | pass | 2/2 | the labels |
| `random-smoke` | pass | 2/2 | 15 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 250 lines drawn with volumes made for them |
| `head-ds005454-sub-16-classic-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005454-sub-16-classic-rh` | pass | 4/4 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-tp2-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-tp2-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-tp1-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-tp1-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-base-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-base-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-long-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-long-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000256-sub-CTS203-classic-t2pial-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000256-sub-CTS203-classic-t2pial-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-classic-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-classic-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-classic-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-classic-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-classic-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-classic-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-classic-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-classic-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-classic-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-classic-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005454-sub-16-v8-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005454-sub-16-v8-lh-default` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005454-sub-16-v8-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005454-sub-16-v8-rh-default` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-v8-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-v8-lh-default` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-v8-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-v8-rh-default` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-v8-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-v8-lh-default` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-v8-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-v8-rh-default` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-v8-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-v8-lh-default` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-v8-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-v8-rh-default` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-v8-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-v8-lh-default` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-v8-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-v8-rh-default` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-v8-lh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-v8-lh-default` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-v8-rh` | pass | 3/3 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-v8-rh-default` | pass | 3/3 | recon-all's step on a recorded head |
