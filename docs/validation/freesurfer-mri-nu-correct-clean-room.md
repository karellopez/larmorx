# Parity: FreeSurfer mri_nu_correct.mni: the clean room

**All cases agree.** 25 cases on the `standard` tier: 25 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_nu_correct.mni (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_nu_correct.mni, run beside larmorx in a folder made for the case; recon-all's recorded volumes
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-mri-nu-correct-clean-room --tier standard`
- **Original programs:** 171 runs: 0 from the oracle cache, 171 run (171 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 99 chosen lines (every option, kind of volume, folder and failure), seeded volumes and options, and recon-all's own calls on the recorded heads: exit status, both streams, the script's log and every file written.

**Time** of recon-all's call on a recorded head (`mri_nu_correct.mni --i orig.mgz --o nu.mgz --uchar transforms/talairach.xfm --n 2 --ants-n4`, 256³ voxels), in seconds, the program's start, reading and writing included (the machine's load was 29: a first estimate unless it is near 0):

| Threads | FreeSurfer | larmorx | FreeSurfer, processor | larmorx, processor |
|---|---|---|---|---|
| 1 | 159.3 | 4.2 | 157.7 | 4.2 |
| 4 | one thread only | 2.4 | one thread only | 7.3 |
| 8 | one thread only | 2.0 | one thread only | 9.5 |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the log, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named, or the C library's last bits as N4 shows them on a few voxels |
| recon-all's calls | the recorded volumes, every byte of header and voxels, with `reproduce`; by default 1 in 100,000 voxels by 3 at most: FreeSurfer's own with correctly rounded maths |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 6 | 6 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 17 | 17 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (9418fb5c9c08) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_nu_correct.mni.md` and runs of FreeSurfer's script. What says when and where a run was made is masked: the date, the machine, the process number in the temporary folder's name. MNI's `nu_correct` is not installed here, as with FreeSurfer 8.2.0 itself.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: no argument, the help, the version, wrong and missing words |
| `calls` | pass | 2/2 | recon-all's two calls and the options with ANTs' N4 |
| `folders` | pass | 2/2 | the log, the temporary folder, outputs in other folders and formats |
| `volumes` | pass | 2/2 | the kinds of volume |
| `masks` | pass | 2/2 | a mask |
| `mni` | pass | 2/2 | without ANTs, where MNI's nu_correct is not installed |
| `random-smoke` | pass | 2/2 | 4 seeded volumes and options |
| `random-standard` | pass | 2/2 | 60 seeded volumes and options |
| `calls-ds000005-sub-01-classic` | pass | 7/7 | recon-all's calls on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-base` | pass | 7/7 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-long` | pass | 7/7 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp1` | pass | 7/7 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp2` | pass | 7/7 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 7/7 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 7/7 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 7/7 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 7/7 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 7/7 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 4/4 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 7/7 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 4/4 | recon-all's calls on a recorded head |
