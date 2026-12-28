# Parity: FreeSurfer mri_watershed: the clean room

**All cases agree.** 26 cases on the `standard` tier: 26 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_watershed (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_watershed, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-28 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-watershed --tier standard`
- **Original programs:** 228 runs: 0 from the oracle cache, 228 run (228 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 134 chosen lines (every option, on heads made for the test and on a real one with recon-all's atlas, and the failures), heads made with a seed and seeded options: exit status, both streams and every file written, the surfaces among them.
Recon-all's call on the recorded heads, against what the recordings kept: every byte of the volume and the log's lines, in both modes, on one thread and on four.

**Time** of recon-all's call on a recorded head (`mri_watershed -T1 -brain_atlas average/RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta T1.mgz out.mgz`, 256³ voxels), in seconds, the program's start, reading and writing included (the machine's load was 20: a first estimate unless it is near 0):

| Threads | FreeSurfer | larmorx | FreeSurfer, processor | larmorx, processor |
|---|---|---|---|---|
| 1 | 13.4 | 2.1 | 13.4 | 2.1 |
| 4 | 10.6 | 1.4 | 14.3 | 2.2 |
| 8 | 11.0 | 1.5 | 19.2 | 2.7 |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 6 | 6 | 0 | 0 | 0 |
| random | 3 | 3 | 0 | 0 | 0 |
| recorded | 17 | 17 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (fb3dc349e39d) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_watershed.md` and runs of FreeSurfer's program. Masked: the memory that the search for the largest piece tells, and the main basin's printed size with seed points, which FreeSurfer adds from memory of its own (FS-1656). On two of the recorded heads a defect that larmorx corrects changes the brain by default (FS-1661, FS-1663): there the recorded volume is `reproduce`'s.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options and missing names |
| `values` | pass | 2/2 | options without all their values |
| `files` | pass | 2/2 | what cannot be read or written, copies, and volumes that masks take voxels from |
| `basins` | pass | 2/2 | the watershed alone, and what the masks and edits do to its brain |
| `made` | pass | 2/2 | heads made for the test through to the end |
| `real` | pass | 2/2 | a real head with the atlas: every way that the atlas is used |
| `random-smoke` | pass | 2/2 | 3 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 40 lines drawn with volumes made for them |
| `random-further` | pass | 2/2 | further heads made with a seed |
| `calls-ds000005-sub-01-classic` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | – | recon-all's call on a recorded head |
| `calls-ds000114-sub-01-classic-base` | pass | – | recon-all's call on a recorded head |
| `calls-ds000114-sub-01-classic-long` | pass | – | recon-all's call on a recorded head |
| `calls-ds000114-sub-01-classic-tp1` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds000114-sub-01-classic-tp2` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | – | recon-all's call on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | – | recon-all's call on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 3/3 | recon-all's call on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | – | recon-all's call on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 4/4 | recon-all's call on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | – | recon-all's call on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 3/3 | recon-all's call on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | – | recon-all's call on a recorded head |
