# Parity: FreeSurfer mri_binarize: the clean room

**All cases agree.** 20 cases on the `standard` tier: 20 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_binarize (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_binarize on one thread, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-binarize --tier standard`
- **Original programs:** 2282 runs: 0 from the oracle cache, 2282 run (2282 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 674 chosen lines (every option but the three above, kind of volume, and the failures), seeded volumes with seeded options, and the calls of recon-all's scripts on the six recorded heads: exit status, both streams and every file written.

**Time** of recon-all's calls on a recorded head, 256³ voxels, one thread, the program's start, reading and writing included (medians of 5 calls in turns; a first estimate: the machine's load was 58):

| Call | FreeSurfer, ms | larmorx, ms | processor's time |
|---|---|---|---|
| `--i orig.mgz --min -1 --o out.mgz` | 2136 | 226 | 8.4 times less |
| `--i orig.mgz --min -1 --o out.mgh` | 1632 | 295 | 6.3 times less |
| `--i aseg.mgz --match 3 42 --inv --o out.mgz` | 2834 | 346 | 9.2 times less |
| `--i aseg.mgz --match 3 42 --inv --o out.mgh` | 2472 | 368 | 6.5 times less |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 12 | 12 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 6 | 6 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (8eb5062cfc97) |
| larmorx-testdata | 52e371aab0ac |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_binarize.md` and runs of FreeSurfer's program. Not there yet: `--dilate-vertex` and `--dilate-vertex-sum`, `--surf-smooth`, and `--surf` of a mask that touches itself by an edge or a corner alone.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, versions, unknown options, missing values, the checks |
| `ranges` | pass | 2/2 | every kind of volume in ranges of values |
| `labels` | pass | 2/2 | lists of labels |
| `masks` | pass | 2/2 | masks, merges, edges |
| `changes` | pass | 2/2 | the mask grown, shrunk, cropped, its columns |
| `replace` | pass | 2/2 | labels replaced |
| `tables` | pass | 2/2 | colour tables |
| `rates` | pass | 2/2 | the false discovery rate |
| `alone` | pass | 2/2 | the options that are programs of their own |
| `surfaces` | pass | 2/2 | the mask's surface |
| `topology` | pass | 2/2 | the mask made one sphere |
| `files` | pass | 2/2 | what cannot be read or written, and in place |
| `random-smoke` | pass | 2/2 | 60 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 1500 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 8/8 | the calls of recon-all's scripts on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 8/8 | the calls of recon-all's scripts on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 8/8 | the calls of recon-all's scripts on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 8/8 | the calls of recon-all's scripts on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 8/8 | the calls of recon-all's scripts on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 8/8 | the calls of recon-all's scripts on a recorded head |
