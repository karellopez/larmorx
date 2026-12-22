# Parity: FreeSurfer mri_add_xform_to_header: the clean room

**1 case(s) fail.** 26 cases on the `standard` tier: 25 pass, 0 rejected by both, 0 expected divergences, 1 failures.

- **Validated:** larmorx freesurfer mri_add_xform_to_header (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mri_add_xform_to_header, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-22 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-add-xform --tier standard`
- **Original programs:** 1501 runs: 0 from the oracle cache, 1501 run (1501 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 205 chosen lines (every option, kind of input, transform and output, and the failures), seeded lines on seeded volumes, and recon-all's two calls on the recorded heads: exit status, both streams and every file written.

**Time** of recon-all's calls on a recorded head, 256³ voxels, one thread, the program's start, reading and writing included (medians of 5 calls in turns; a first estimate: the machine's load was 71):

| Call | FreeSurfer, ms | larmorx, ms | processor's time |
|---|---|---|---|
| `-c transforms/talairach.xfm nu.mgz out.mgz` | 1247 | 981 | 1.3 times less |
| `-c transforms/talairach.xfm nu.mgz out.mgh` | 427 | 108 | 4.3 times less |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 6 | 6 | 0 | 0 | 0 |
| random | 2 | 1 | 0 | 0 | 1 |
| recorded | 18 | 18 | 0 | 0 | 0 |

## Failures

### `random-standard`

1200 seeded lines on seeded volumes

- **1200 lines** (count = 5, threshold 0): 'header.xfm r2.mgz empty': reproduce: file empty/COR-.info at 222: b'8\nte 2.250729\nti -1439.760498\nras_good_flag 1\nx_ras -0.000000 -0.000000 -0.000000\ny_ras -1' / b'8\nte 2.250729\nti -1439.760498\nxform header.xfm\nras_good_flag 1\nx_ras -0.000000 -0.000000 -'; 'header.xfm r0.mgz empty': reproduce: file empty/COR-.info at 220: b'747\nte 2.334196\nti -88.928795\nras_good_flag 1\nx_ras -0.962408 0.139320 0.233152\ny_ras -0.2' / b'747\nte 2.334196\nti -88.928795\nxform header.xfm\nras_good_flag 1\nx_ras -0.962408 0.139320 0.'; '-v -v header.xfm r0.mgz empty': reproduce: file empty/COR-.info at 222: b'745\nte 7.570048\nti 703.172974\nras_good_flag 1\nx_ras -0.000000 0.000000 -0.000000\ny_ras -0.' / b'745\nte 7.570048\nti 703.172974\nxform header.xfm\nras_good_flag 1\nx_ras -0.000000 0.000000 -0'; '-v -n 1 missing.xfm r1.mgz empty': reproduce: file empty/COR-.info at 223: b'0\nte 3.780523\nti -2094.736816\nras_good_flag 1\nx_ras -0.500000 0.000000 -1.000000\ny_ras -1.' / b'0\nte 3.780523\nti -2094.736816\nxform missing.xfm\nras_good_flag 1\nx_ras -0.500000 0.000000 -'; '-n 1 word.xfm r5.mgz empty': reproduce: file empty/COR-.info at 222: b'39\nte 4.708872\nti 1019.133484\nras_good_flag 1\nx_ras -0.339659 0.806725 0.483556\ny_ras -0.5' / b'39\nte 4.708872\nti 1019.133484\nxform word.xfm\nras_good_flag 1\nx_ras -0.339659 0.806725 0.48'

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (6f514fda9ee5-dirty) |
| larmorx-testdata | 52e371aab0ac |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_add_xform_to_header.md` and runs of FreeSurfer's program. COR folders are not read yet (the library's reader comes later); a folder as the output gets its `COR-.info`.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: versions, helps, unknown options, names missing |
| `options` | pass | 2/2 | the options |
| `inputs` | pass | 2/2 | the inputs |
| `transforms` | pass | 2/2 | the transforms' files |
| `outputs` | pass | 2/2 | the outputs: files of every format, folders, those that cannot be written |
| `long` | pass | 2/2 | names longer than FreeSurfer's room |
| `random-smoke` | pass | 2/2 | 60 seeded lines on seeded volumes |
| `random-standard` | fail | 1/2 | 1200 seeded lines on seeded volumes |
| `calls-ds000005-sub-01-classic` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds000005-sub-01-classic-1thread` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic-1thread` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds002422-sub-02-classic-1thread` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds004173-sub-603309-classic-1thread` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds005003-sub-RS001-classic-1thread` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds005454-sub-16-classic-1thread` | pass | 4/4 | recon-all's two calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 4/4 | recon-all's two calls on a recorded head |
