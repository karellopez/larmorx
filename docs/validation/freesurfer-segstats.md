# Parity: FreeSurfer mri_segstats: the clean room

**All cases agree.** 34 cases on the `standard` tier: 34 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_segstats (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_segstats, run beside larmorx in a folder made for the case; the tables of the recorded recon-all runs
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-29 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-segstats --tier standard`
- **Original programs:** 2324 runs: 0 from the oracle cache, 2324 run (2324 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 771 chosen lines (every option, kind of segmentation and input, the partial volumes, waveforms, a subject's volumes and holes, the failures), seeded segmentations with seeded options, and recon-all's `aseg.stats`, `wmparc.stats` and `vsinus.stats` of 12 recordings: every digit.

**Time** of recon-all's call on a recorded head (`aseg.stats`, 256³ voxels), in seconds, the program's start, reading and writing included (the machine's load was 54: a first estimate unless it is near 0):

| Threads | FreeSurfer | larmorx | FreeSurfer, processor | larmorx, processor |
|---|---|---|---|---|
| 1 | 136.3 | 0.29 | 116.2 | 0.25 |
| 4 | 37.8 | 0.25 | 104.9 | 0.27 |
| 8 | 25.4 | 0.20 | 103.0 | 0.31 |

**Time** of recon-all's call on a recorded head (`wmparc.stats`, 256³ voxels), in seconds, the program's start, reading and writing included (the machine's load was 44: a first estimate unless it is near 0):

| Threads | FreeSurfer | larmorx | FreeSurfer, processor | larmorx, processor |
|---|---|---|---|---|
| 1 | 219.4 | 0.32 | 204.1 | 0.28 |
| 4 | 96.0 | 0.14 | 174.6 | 0.31 |
| 8 | 102.5 | 0.16 | 193.4 | 0.35 |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 15 | 15 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 17 | 17 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (3e0e39e7742c) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_segstats.md` and runs of FreeSurfer's program. A subject without `stats/brainvol.stats` has its brain volumes worked out from its surfaces (group `fresh`: subjects made for the test; besides, by hand, the six recorded heads without that file: every digit).

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options, options short of their values, the checks |
| `volumes` | pass | 2/2 | every kind of segmentation and of input |
| `ids` | pass | 2/2 | the labels reported: from the segmentation, a table, the command line; those left out |
| `statistics` | pass | 2/2 | the input's statistics and how it is changed first |
| `mask` | pass | 2/2 | the mask |
| `partial` | pass | 2/2 | the volumes corrected for partial volumes |
| `waves` | pass | 2/2 | the waveforms |
| `seg` | pass | 2/2 | the segmentation changed first: labels replaced, eroded, one voxel |
| `registration` | pass | 2/2 | the input on the segmentation's grid |
| `subject` | pass | 2/2 | a subject's intracranial volume, brain volumes and holes |
| `fresh` | pass | 2/2 | a subject's brain volumes worked out from its surfaces |
| `surfaces` | pass | 2/2 | the regions and labels of a surface, their areas |
| `alone` | pass | 2/2 | the options that are programs of their own |
| `atlas` | pass | 2/2 | the colours of an atlas's labels |
| `output` | pass | 2/2 | the outputs' names |
| `random-smoke` | pass | 2/2 | 60 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 1500 lines drawn with volumes made for them |
| `tables-ds000005-sub-01-classic` | pass | 4/4 | recon-all's tables of a recorded head |
| `tables-ds000005-sub-01-v8` | pass | 6/6 | recon-all's tables of a recorded head |
| `tables-ds000114-sub-01-classic-base` | pass | 4/4 | recon-all's tables of a recorded head |
| `tables-ds000114-sub-01-classic-long` | pass | 4/4 | recon-all's tables of a recorded head |
| `tables-ds000114-sub-01-classic-tp1` | pass | 4/4 | recon-all's tables of a recorded head |
| `tables-ds000114-sub-01-classic-tp2` | pass | 4/4 | recon-all's tables of a recorded head |
| `tables-ds000228-sub-pixar008-classic` | pass | 4/4 | recon-all's tables of a recorded head |
| `tables-ds000228-sub-pixar008-v8` | pass | 6/6 | recon-all's tables of a recorded head |
| `tables-ds000256-sub-CTS203-classic-t2pial` | pass | 4/4 | recon-all's tables of a recorded head |
| `tables-ds002422-sub-02-classic` | pass | 4/4 | recon-all's tables of a recorded head |
| `tables-ds002422-sub-02-v8` | pass | 6/6 | recon-all's tables of a recorded head |
| `tables-ds004173-sub-603309-classic` | pass | 4/4 | recon-all's tables of a recorded head |
| `tables-ds004173-sub-603309-v8` | pass | 6/6 | recon-all's tables of a recorded head |
| `tables-ds005003-sub-RS001-classic` | pass | 4/4 | recon-all's tables of a recorded head |
| `tables-ds005003-sub-RS001-v8` | pass | 6/6 | recon-all's tables of a recorded head |
| `tables-ds005454-sub-16-classic` | pass | 4/4 | recon-all's tables of a recorded head |
| `tables-ds005454-sub-16-v8` | pass | 6/6 | recon-all's tables of a recorded head |
