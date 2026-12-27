# Parity: FreeSurfer mris_anatomical_stats: the clean room

**All cases agree.** 44 cases on the `standard` tier: 44 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_anatomical_stats (the clean room, crates/larmorx-fs-surfaces)
- **Reference:** FreeSurfer 8.2.0's mris_anatomical_stats, run beside larmorx in a folder made for the case; recon-all's own tables
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-anatomical-stats --tier standard`
- **Original programs:** 257 runs: 0 from the oracle cache, 257 run (257 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 129 chosen lines on made subjects, seeded subjects with seeded options, and recon-all's calls on the recorded heads: exit status, both streams and every file written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, every file | identical with `reproduce`, but for the times |
| the default | identical, or the spec's answer with the defect named |
| recon-all's calls | every line of the tables but those of the time, the machine and the folder; every byte of the colour tables |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 8 | 8 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 34 | 34 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (1163faa4b9eb) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mris_anatomical_stats.md`, `specs/mri_brainvol_stats.md` and runs of FreeSurfer's program. Never run here: `-v`, with which FreeSurfer's licence check may print the licence file.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options, missing names and values |
| `whole` | pass | 2/2 | the hemisphere as a whole |
| `regions` | pass | 2/2 | an annotation's regions |
| `label` | pass | 2/2 | a label alone |
| `thickness` | pass | 2/2 | the thickness: another file, smoothed, a range; other surfaces between which the volume lies |
| `volumes` | pass | 2/2 | the brain's volumes without the subject's cache, and the histogram nobody fills |
| `failures` | pass | 2/2 | files that are not there, a group's surface |
| `names` | pass | 2/2 | long names |
| `random-smoke` | pass | 2/2 | 8 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 120 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000005-sub-01-classic-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000005-sub-01-v8-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000005-sub-01-v8-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-base-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-base-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-long-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-long-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp1-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp1-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp2-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp2-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-classic-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-classic-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-v8-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-v8-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-classic-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-classic-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-v8-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-v8-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-v8-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-v8-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-classic-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-classic-rh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-v8-lh` | pass | 12/12 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-v8-rh` | pass | 12/12 | recon-all's calls on a recorded head |
