# Parity: FreeSurfer mri_concat: the clean room

**All cases agree.** 12 cases on the `standard` tier: 12 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_concat (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_concat, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-23 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-concat --tier standard`
- **Original programs:** 3265 runs: 0 from the oracle cache, 3265 run (3265 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 673 chosen lines (every option on volumes of several types and frames, with values that are no numbers; matrices, weights, masks, lists, names and failures), seeded volumes with seeded options, and calls on the volumes of recorded heads: exit status, both streams and every file written.

**Time** of recon-all's calls on a recorded head, 256³ voxels, one thread, the program's start, reading and writing included (medians of 5 calls in turns; a first estimate: the machine's load was 82):

| Call | FreeSurfer, ms | larmorx, ms | processor's time |
|---|---|---|---|
| `norm.mgz orig.mgz brainmask.mgz --mean --o out.mgz` | 11346 | 769 | 13.3 times less |
| `norm.mgz orig.mgz brainmask.mgz --mean --o out.mgh` | 7380 | 514 | 15.1 times less |
| `norm.mgz orig.mgz brainmask.mgz nu.mgz --std --o out.mgz` | 22440 | 1095 | 21.2 times less |
| `norm.mgz orig.mgz brainmask.mgz nu.mgz --std --o out.mgh` | 24537 | 1090 | 27.8 times less |
| `aseg.mgz wmparc.mgz --sum --o out.mgz` | 10115 | 867 | 15.4 times less |
| `aseg.mgz wmparc.mgz --sum --o out.mgh` | 9256 | 637 | 15.2 times less |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 7 | 7 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 3 | 3 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (803ec77f9fd4) |
| larmorx-testdata | 52e371aab0ac |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_concat.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, options short of their values, refused combinations |
| `work` | pass | 2/2 | every option on volumes of several frames and of one |
| `values` | pass | 2/2 | the options that take a number, a matrix or weights |
| `inputs` | pass | 2/2 | the inputs: their number, sizes, types, signs, tables; lists of them |
| `masks` | pass | 2/2 | the mask |
| `output` | pass | 2/2 | the output's name |
| `zconcat` | pass | 2/2 | two slabs one after the other |
| `random-smoke` | pass | 2/2 | 80 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 2500 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 4/4 | volumes of a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 4/4 | volumes of a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 4/4 | volumes of a recorded head |
