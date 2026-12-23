# Parity: FreeSurfer AntsDenoiseImageFs: the clean room

**All cases agree.** 11 cases on the `standard` tier: 11 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer AntsDenoiseImageFs (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's AntsDenoiseImageFs, run beside larmorx in a folder made for the case, and recon-all's own output
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-23 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-ants-denoise --tier standard`
- **Original programs:** 1324 runs: 0 from the oracle cache, 1324 run (1324 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 84 chosen lines (every option, kind of volume and the failures), seeded volumes, and recon-all's call on the six recorded heads: exit status, both streams and every file written.

**Time** of recon-all's call on a recorded head (`-i brain.mgz -o out.mgz`, 256³ voxels), in seconds, the program's start, reading and writing included (the machine's load was 59: a first estimate unless it is near 0):

| Threads | FreeSurfer | larmorx | FreeSurfer, processor | larmorx, processor |
|---|---|---|---|---|
| 1 | 35.5 | 9.7 | 29.6 | 7.4 |
| 4 | one thread only | 10.3 | one thread only | 7.3 |
| 8 | one thread only | 13.6 | one thread only | 7.9 |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, both streams (ITK's message at an abort too), the files written | identical with `reproduce` |
| the default | the same, or the spec's answer with the defect named, or the C library's last bits |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 3 | 3 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 6 | 6 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (5c316f9a42e9) |
| larmorx-testdata | 52e371aab0ac |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/AntsDenoiseImageFs.md` and runs of FreeSurfer's program, around larmorx's own filter (a port of ITKAdaptiveDenoising's). Not the same, and left out: `--rician` on a volume that keeps (`FS_LEAVE_NANS=1`) infinite voxels of both signs a few voxels apart.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, missing and wrong words |
| `volumes` | pass | 2/2 | every kind of volume with both noise models |
| `files` | pass | 2/2 | what cannot be read or written, and in place |
| `random-smoke` | pass | 2/2 | 40 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 1200 lines drawn with volumes made for them |
| `head-ds000005-sub-01-classic` | pass | 3/3 | recon-all's call on a recorded head |
| `head-ds000228-sub-pixar008-classic` | pass | 3/3 | recon-all's call on a recorded head |
| `head-ds002422-sub-02-classic` | pass | 3/3 | recon-all's call on a recorded head |
| `head-ds004173-sub-603309-classic` | pass | 3/3 | recon-all's call on a recorded head |
| `head-ds005003-sub-RS001-classic` | pass | 3/3 | recon-all's call on a recorded head |
| `head-ds005454-sub-16-classic` | pass | 3/3 | recon-all's call on a recorded head |
