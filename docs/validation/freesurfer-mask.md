# Parity: FreeSurfer mri_mask: the clean room

**All cases agree.** 35 cases on the `standard` tier: 35 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_mask (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_mask, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-mask --tier standard`
- **Original programs:** 5227 runs: 0 from the oracle cache, 5227 run (5227 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 1965 chosen lines (every option, kind of volume, mask and transform, and the failures), seeded lines, and recon-all's calls on the recorded heads: exit status, both streams and every file written.

**Time** of recon-all's calls on a recorded head, 256³ voxels, one thread, the program's start, reading and writing included (medians of 5 calls in turns; a first estimate: the machine's load was 27):

| Call | FreeSurfer, ms | larmorx, ms | processor's time |
|---|---|---|---|
| `-T 5 brain.mgz brainmask.mgz out.mgz` | 947 | 133 | 6.8 times less |
| `-T 5 brain.mgz brainmask.mgz out.mgh` | 856 | 166 | 5.2 times less |
| `T1.mgz synthstrip.mgz out.mgz` | 769 | 123 | 6.3 times less |
| `T1.mgz synthstrip.mgz out.mgh` | 748 | 126 | 6.0 times less |
| `-bb 3 orig.mgz orig.mgz out.mgz` | 1704 | 242 | 7.2 times less |
| `-bb 3 orig.mgz orig.mgz out.mgh` | 735 | 137 | 5.4 times less |
| `-oval 1 -invert brain.finalsurfs.mgz vsinus.mgz out.mgz` | 1648 | 294 | 5.6 times less |
| `-oval 1 -invert brain.finalsurfs.mgz vsinus.mgz out.mgh` | 1637 | 263 | 6.0 times less |
| `-T .001 -crop-to-fov-mm 80 80 80 nu.mgz mca-dura.mgz out.mgz` | 1206 | 451 | 2.7 times less |
| `-T .001 -crop-to-fov-mm 80 80 80 nu.mgz mca-dura.mgz out.mgh` | 1341 | 450 | 2.9 times less |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 10 | 10 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 23 | 23 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (1ce9bc285e56) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_mask.md` and runs of FreeSurfer's program. Where recon-all kept no input of a call of its v8 stream, a volume like it stands for it.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: versions, the help, unknown options, the count of arguments |
| `values` | pass | 2/2 | every option with a value given last, or with too few |
| `volumes` | pass | 2/2 | every kind of volume with every kind of mask |
| `masks` | pass | 2/2 | what is done to a mask |
| `values-out` | pass | 2/2 | the values written, the edits, the noise |
| `boxes` | pass | 2/2 | the crops |
| `transforms` | pass | 2/2 | the mask moved by every kind of transform |
| `morphs` | pass | 2/2 | a GCA morph onto the volume, or inverted to meet it |
| `singular` | pass | 2/2 | a transform between voxels that does not invert, with each later step |
| `files` | pass | 2/2 | the inputs and outputs that cannot be read or written, and in place |
| `random-smoke` | pass | 2/2 | 150 seeded lines |
| `random-standard` | pass | 2/2 | 3000 seeded lines |
| `calls-ds000005-sub-01-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds000005-sub-01-classic-1thread` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 9/9 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-base` | pass | 3/3 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-long` | pass | 5/5 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp1` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp2` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic-1thread` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 9/9 | recon-all's calls on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-classic-1thread` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 9/9 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-classic-1thread` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 9/9 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic-1thread` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 9/9 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-classic-1thread` | pass | 2/2 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 9/9 | recon-all's calls on a recorded head |
