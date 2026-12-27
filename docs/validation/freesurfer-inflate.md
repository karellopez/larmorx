# Parity: FreeSurfer mris_inflate: the clean room

**All cases agree.** 32 cases on the `standard` tier: 32 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_inflate (the clean room, crates/larmorx-fs-surfaces)
- **Reference:** FreeSurfer 8.2.0's mris_inflate, run beside larmorx in a folder made for the case; recon-all's own files
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-inflate --tier standard`
- **Original programs:** 898 runs: 0 from the oracle cache, 898 run (898 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 258 chosen lines (every option, kind of surface and failure), seeded surfaces with seeded options, and recon-all's four calls on the recorded heads, on 1 to 8 threads: exit status, both streams and every file written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |
| recon-all's calls | every coordinate, face, tag and sulcal depth of the files it kept, in both modes |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 8 | 8 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 22 | 22 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (82649a7d8175) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/freesurfer-mris-inflate.md`, `specs/mris_inflate.md` and runs of FreeSurfer's program. Never run here: `-v` and `-w` (FreeSurfer's licence check would print the licence file). They are compared with a prebuilt program that makes the same calls of FreeSurfer's library: 17 calls in `validation/investigations/freesurfer-mris-inflate-compare` and the cases of `crates/larmorx-fs-surfaces/tests/inflate_told.rs`, all the same.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options, missing names and values |
| `options` | pass | 2/2 | every option with a value |
| `flags` | pass | 2/2 | the options without a value, and several together |
| `sphere` | pass | 2/2 | the inflation to a sphere |
| `explode` | pass | 2/2 | the exploding form, which stops at its first step |
| `surfaces` | pass | 2/2 | recon-all's calls on every kind of surface |
| `files` | pass | 2/2 | names, and what cannot be read or written |
| `forms` | pass | 2/2 | surfaces of quadrangles, in GIFTI and in text, read and written |
| `random-smoke` | pass | 2/2 | 40 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 600 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds000005-sub-01-classic-1thread` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds000114-sub-01-classic-base` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp1` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp2` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic-1thread` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds002422-sub-02-classic-1thread` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds004173-sub-603309-classic-1thread` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds005003-sub-RS001-classic-1thread` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds005454-sub-16-classic-1thread` | pass | 8/8 | recon-all's four calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 8/8 | recon-all's four calls on a recorded head |
