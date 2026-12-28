# Parity: FreeSurfer mris_sphere: the clean room

**All cases agree.** 76 cases on the `standard` tier: 76 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_sphere (the clean room, crates/larmorx-fs-surfaces)
- **Reference:** FreeSurfer 8.2.0's mris_sphere, run beside larmorx in a folder made for the case; recon-all's own files
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-sphere --tier standard`
- **Original programs:** 486 runs: 0 from the oracle cache, 486 run (486 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 224 chosen lines (every option, kind of surface and failure), seeded surfaces with seeded options, every energy the program computes among them, and recon-all's calls on the recorded heads.

## Thresholds

| Quantity | Requirement |
|---|---|
| every option, on the exact way: exit status, standard output (every energy), standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |
| recon-all's calls with `reproduce` | every coordinate and face of the spheres it kept |
| recon-all's calls by default | the same faces; on average no farther from FreeSurfer's sphere than twice the farthest of its own seeds (3.45 mm quick, 7.09 mm full); at most 21 folded faces more. The judgement of the whole is the 72-run trial of `validation/investigations/freesurfer-mris-sphere-compare` |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 7 | 7 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 67 | 67 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (22f718c2e6ae) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/freesurfer-mris-sphere.md`, `specs/mris_sphere.md` and runs of FreeSurfer's program. Never run here: `-v`, `-w` and `-debug` (FreeSurfer's licence check could print the licence file) and `-expand` with `-iavgs` (FreeSurfer's run makes 2^31 steps).

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options, missing names and values |
| `options` | pass | 2/2 | every option with a value, on the exact way |
| `flags` | pass | 2/2 | the options without a value, and several together |
| `unasked` | pass | 2/2 | options that take the exact way by themselves, no energy told: it then works out only what a step needs |
| `surfaces` | pass | 2/2 | recon-all's two calls and others on every kind of surface: folded, inside out, a ring, quadrangles, vertices at one pla… |
| `transforms` | pass | 2/2 | the surface moved through a linear transform first (`-t`) |
| `files` | pass | 2/2 | names, and what cannot be written |
| `random-smoke` | pass | 2/2 | 12 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 250 lines drawn with volumes made for them |
| `near-quick-ds005454-sub-16-classic` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds005454-sub-16-classic` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds005454-sub-16-classic` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds005454-sub-16-classic-1thread` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds005454-sub-16-classic-1thread` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds005454-sub-16-classic-1thread` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds000114-sub-01-classic-tp1` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds000114-sub-01-classic-tp1` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds000114-sub-01-classic-tp1` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds000114-sub-01-classic-base` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds000114-sub-01-classic-base` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds000114-sub-01-classic-base` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds000114-sub-01-classic-tp2` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds000114-sub-01-classic-tp2` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds000114-sub-01-classic-tp2` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds000228-sub-pixar008-v8` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds000228-sub-pixar008-v8` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds000228-sub-pixar008-v8` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds000005-sub-01-classic` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds000005-sub-01-classic` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds000005-sub-01-classic` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds000005-sub-01-classic-1thread` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds000005-sub-01-classic-1thread` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds000005-sub-01-classic-1thread` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds000228-sub-pixar008-classic` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds000228-sub-pixar008-classic` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds000228-sub-pixar008-classic` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds000228-sub-pixar008-classic-1thread` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds000228-sub-pixar008-classic-1thread` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds000228-sub-pixar008-classic-1thread` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds005454-sub-16-v8` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds005454-sub-16-v8` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds005454-sub-16-v8` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds000005-sub-01-v8` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds000005-sub-01-v8` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds000005-sub-01-v8` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds004173-sub-603309-classic` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds004173-sub-603309-classic` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds004173-sub-603309-classic` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds004173-sub-603309-classic-1thread` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds004173-sub-603309-classic-1thread` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds004173-sub-603309-classic-1thread` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds000256-sub-CTS203-classic-t2pial` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds000256-sub-CTS203-classic-t2pial` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds000256-sub-CTS203-classic-t2pial` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds004173-sub-603309-v8` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds004173-sub-603309-v8` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds004173-sub-603309-v8` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds002422-sub-02-v8` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds002422-sub-02-v8` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds002422-sub-02-v8` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds002422-sub-02-classic` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds002422-sub-02-classic` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds002422-sub-02-classic` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds002422-sub-02-classic-1thread` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds002422-sub-02-classic-1thread` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds002422-sub-02-classic-1thread` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds005003-sub-RS001-classic` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds005003-sub-RS001-classic` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds005003-sub-RS001-classic` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds005003-sub-RS001-classic-1thread` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds005003-sub-RS001-classic-1thread` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds005003-sub-RS001-classic-1thread` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `near-quick-ds005003-sub-RS001-v8` | pass | 3/3 | recon-all's quick call on a recorded head |
| `near-full-ds005003-sub-RS001-v8` | pass | 4/4 | recon-all's full call on a recorded head |
| `exact-quick-ds005003-sub-RS001-v8` | pass | 1/1 | recon-all's quick call on a recorded head, with reproduce |
| `exact-full` | pass | 1/1 | recon-all's full call on the smallest recorded head, with reproduce |
