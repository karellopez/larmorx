# Parity: FreeSurfer mri_fill: the clean room

**All cases agree.** 28 cases on the `standard` tier: 28 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_fill (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_fill, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-fill --tier standard`
- **Original programs:** 1097 runs: 0 from the oracle cache, 1097 run (1097 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 249 chosen lines (every option, kind of volume, segmentation, transform and seed, and the failures), seeded volumes with seeded options: exit status, both streams and every file written.
Recon-all's call on 12 recordings, against what the recordings kept: every byte of the volumes, in both modes, on one thread and on four, and the log.

**Time** of recon-all's call on a recorded head (`mri_fill -a cut.log -xform transforms/talairach.lta -segmentation aseg.presurf.mgz -ctab SubCorticalMassLUT.txt wm.mgz out.mgz`, 256³ voxels), in seconds, the program's start, reading and writing included (the machine's load was 65: a first estimate unless it is near 0):

| Threads | FreeSurfer | larmorx | FreeSurfer, processor | larmorx, processor |
|---|---|---|---|---|
| 1 | 61.0 | 1.7 | 59.3 | 1.5 |
| 4 | 64.5 | 1.3 | 61.5 | 1.7 |
| 8 | 49.9 | 4.3 | 46.8 | 1.4 |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 7 | 7 | 0 | 0 | 0 |
| random | 3 | 3 | 0 | 0 | 0 |
| real | 1 | 1 | 0 | 0 | 0 |
| recorded | 17 | 17 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (cc1f31165f29) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_fill.md` and runs of FreeSurfer's program. `-atlas`'s ventricles are compared on a recorded head with an atlas and a morph made for the test (FreeSurfer ships none). Without a segmentation (no call of recon-all or fMRIPrep) one volume in about two thousand is cut elsewhere through the pons.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `topology` | pass | 2/2 | `-topofix`, and fill values that are equal or do not fit in a byte |
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options and missing names |
| `values` | pass | 2/2 | options without all their values |
| `segmentation` | pass | 2/2 | the fill with a segmentation |
| `planes` | pass | 2/2 | the fill between the cutting planes of the volume itself |
| `alone` | pass | 2/2 | the options that are programs of their own, and the edits |
| `files` | pass | 2/2 | what cannot be read or written, and in place |
| `random-smoke` | pass | 2/2 | 24 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 500 lines drawn with volumes made for them |
| `random-planes` | pass | 2/2 | seeded volumes without a segmentation |
| `atlas` | pass | 2/2 | the ventricles from an atlas made of a recorded head |
| `calls-ds000005-sub-01-classic` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds000114-sub-01-classic-base` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds000114-sub-01-classic-long` | pass | – | recon-all's call on a recorded head |
| `calls-ds000114-sub-01-classic-tp1` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds000114-sub-01-classic-tp2` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 6/6 | recon-all's call on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 6/6 | recon-all's call on a recorded head |
