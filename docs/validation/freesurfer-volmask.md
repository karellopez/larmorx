# Parity: FreeSurfer mris_volmask: the clean room

**All cases agree.** 27 cases on the `standard` tier: 27 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_volmask (the clean room, crates/larmorx-fs-measures)
- **Reference:** FreeSurfer 8.2.0's mris_volmask, run beside larmorx in a folder made for the case; recon-all's own files
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-25 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-volmask --tier standard`
- **Original programs:** 591 runs: 0 from the oracle cache, 591 run (591 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 161 chosen lines (every option, kind of surface and failure), seeded heads with seeded options, and recon-all's call on the recorded heads, on 1 to 8 threads: exit status, both streams and every file written, the distances to the last bit.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |
| recon-all's call | every voxel, the header and the tags of the three masks it kept, in both modes |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 6 | 6 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 19 | 19 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (3f5a490ed76b) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mris_volmask.md` and runs of FreeSurfer's program. Never run here: `--verbose`. Not compared: a small surface with a face whose corners coincide, at which FreeSurfer's tree of boxes mostly ends the run (FS-2431, which the specification leaves out); the sign of a distance of exactly 0, where a voxel's centre lies on a surface of round coordinates (34 of 36 such voxels equal; no mask depends on it).

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options, missing names and values |
| `options` | pass | 2/2 | every option with a value |
| `flags` | pass | 2/2 | the options without a value, and several together |
| `surfaces` | pass | 2/2 | surfaces that cross themselves, lie across and outside the volume, are turned inside out, have another geometry or none |
| `planes` | pass | 2/2 | surfaces in, or a hair's breadth from, the voxels' centres |
| `edit` | pass | 2/2 | the segmentation's cortex set from the surfaces |
| `random-smoke` | pass | 2/2 | 30 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 400 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds000005-sub-01-classic-1thread` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds000228-sub-pixar008-classic-1thread` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds002422-sub-02-classic-1thread` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds004173-sub-603309-classic-1thread` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds005003-sub-RS001-classic-1thread` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds005454-sub-16-classic-1thread` | pass | 2/2 | recon-all's call on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 2/2 | recon-all's call on a recorded head |
