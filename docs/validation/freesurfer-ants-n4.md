# Parity: FreeSurfer AntsN4BiasFieldCorrectionFs: the clean room

**All cases agree.** 16 cases on the `standard` tier: 16 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer AntsN4BiasFieldCorrectionFs (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's AntsN4BiasFieldCorrectionFs (ITK 4.13.2 inside) on one thread, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-23 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-ants-n4 --tier standard`
- **Original programs:** 1639 runs: 18 from the oracle cache, 1621 run (1621 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 381 chosen lines (every option, kind of volume and mask, and the failures), seeded volumes with seeded options, and recon-all's call on the six recorded heads, with bytes and with floats: exit status, both streams and every file written.

**On the heads**, `reproduce` gives every byte of FreeSurfer's one-thread output, with bytes and with floats, on one and on four threads. The default, whose logarithms and exponentials are correctly rounded, is nearer to it than FreeSurfer's own program is on four threads (of 16,777,216 voxels: how many differ; the largest difference; the mean one):

| Head | larmorx's default, bytes | larmorx's default, floats | FreeSurfer on 4 threads, floats |
|---|---|---|---|
| ds000005-sub-01 | 103; 1; 6.1e-06 | 9,729,078; 0.000122; 6.2e-06 | 9,729,078; 0.00241; 0.00016 |
| ds000228-sub-pixar008 | 115; 1; 6.9e-06 | 4,226,385; 0.000122; 5.5e-06 | 4,204,011; 0.000824; 1.6e-05 |
| ds002422-sub-02 | 0; 0; 0 | 0; 0; 0 | 8,197,265; 0.0009; 6.3e-05 |
| ds004173-sub-603309 | 0; 0; 0 | 0; 0; 0 | 8,582,297; 0.00201; 0.00012 |
| ds005003-sub-RS001 | 0; 0; 0 | 0; 0; 0 | 8,831,017; 0.000519; 2e-05 |
| ds005454-sub-16 | 0; 0; 0 | 0; 0; 0 | 5,407,270; 0.000504; 2.4e-05 |

**Time** of recon-all's call on a recorded head (`-i orig.mgz -o out.mgz --dtype uchar`, 256³ voxels), in seconds, the program's start, reading and writing included (the machine's load was 62: a first estimate unless it is near 0):

| Threads | FreeSurfer | larmorx | FreeSurfer, processor | larmorx, processor |
|---|---|---|---|---|
| 1 | 180.0 | 4.1 | 144.3 | 3.4 |
| 4 | 89.1 | 4.3 | 149.2 | 3.5 |
| 8 | 71.3 | 5.7 | 150.4 | 4.0 |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, both streams (ITK's messages at an abort too), the files written | identical with `reproduce` |
| the default | the same, or the spec's answer with the defect named, or the C library's last bits: in a head at most 1 (bytes) or 0.05 (floats) |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 8 | 8 | 0 | 0 | 0 |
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

The clean room was written from `specs/AntsN4BiasFieldCorrectionFs.md` and runs of FreeSurfer's program, around larmorx's own N4 filter (a port of ITK 5.4.5's). With `reproduce` its output is that of FreeSurfer's ITK 4.13.2 byte for byte on every volume here: the two versions of ITK compute the same.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, missing and wrong words |
| `volumes` | pass | 2/2 | every kind of volume, the three types of output |
| `masks` | pass | 2/2 | every kind of mask, on the volume's grid and others |
| `levels` | pass | 2/2 | the shrink factor and the iterations |
| `zeros` | pass | 2/2 | the zeros replaced by noise |
| `rescale` | pass | 2/2 | the scaling by a segment's mean |
| `files` | pass | 2/2 | what cannot be read or written, and in place |
| `threads` | pass | 2/2 | several threads asked for (FreeSurfer runs on one: its output changes with them) |
| `random-smoke` | pass | 2/2 | 40 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 1200 lines drawn with volumes made for them |
| `head-ds000005-sub-01-classic` | pass | 9/9 | recon-all's call on a recorded head |
| `head-ds000228-sub-pixar008-classic` | pass | 9/9 | recon-all's call on a recorded head |
| `head-ds002422-sub-02-classic` | pass | 9/9 | recon-all's call on a recorded head |
| `head-ds004173-sub-603309-classic` | pass | 9/9 | recon-all's call on a recorded head |
| `head-ds005003-sub-RS001-classic` | pass | 9/9 | recon-all's call on a recorded head |
| `head-ds005454-sub-16-classic` | pass | 9/9 | recon-all's call on a recorded head |
