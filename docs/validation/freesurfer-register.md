# Parity: FreeSurfer mris_register: the clean room

**All cases agree.** 70 cases on the `standard` tier: 70 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_register (the clean room, crates/larmorx-fs-surfaces)
- **Reference:** FreeSurfer 8.2.0's mris_register, run beside larmorx in a folder made for the case; recon-all's own files
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-28 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-register --tier standard`
- **Original programs:** 448 runs: 0 from the oracle cache, 448 run (448 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 292 chosen lines (every option the clean room has, kinds of sphere and failures), seeded subjects, maps and options, every energy the program computes among them, and recon-all's call on the recorded heads.

## Thresholds

| Quantity | Requirement |
|---|---|
| every option, on the exact way: exit status, standard output (every energy), standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |
| recon-all's call with `reproduce` | every coordinate and face of the spheres it kept |
| recon-all's call by default | the same faces; on average no farther from FreeSurfer's sphere than twice the farthest of its own runs with a last bit of the input changed (2.89 mm; 5 mm on the one hemisphere where FreeSurfer's runs end in two places); no more folded faces. The judgement of the whole is the 84-run trial of `validation/investigations/freesurfer-mris-register-compare` |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 14 | 14 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 54 | 54 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (906e8e844688) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/freesurfer-mris-register.md`, `specs/mris_register.md` and runs of FreeSurfer's program. Never run here: `-v` and `-w` (FreeSurfer's licence check could print the licence file), and `-inflated` or `-infname` with averages that are no power of four times 256 (FreeSurfer's never ends).

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options, missing names and values |
| `failures` | pass | 2/2 | files that are not there or are something else |
| `options` | pass | 2/2 | every option with a value, every energy told |
| `flags` | pass | 2/2 | the options without a value, and several together |
| `subject` | pass | 2/2 | another subject's sphere as the target |
| `label` | pass | 2/2 | a label's vertices alone |
| `surfaces` | pass | 2/2 | recon-all's call on every kind of sphere, and other maps |
| `transform` | pass | 2/2 | the rotation of a transform first (-reg) |
| `templates` | pass | 2/2 | the average brain's map in other files, and with too few frames (larmorx: an error, FreeSurfer: memory past the map) |
| `fields` | pass | 2/2 | several fields: files by their numbers, overlays, distances, each with a place in the atlas and its weights |
| `regions` | pass | 2/2 | the medial wall left out (-annot), labels a classifier holds in place (-L, -E) |
| `older` | pass | 2/2 | the older search for the first rotation, which the environment asks for |
| `unasked` | pass | 2/2 | the exact way without an energy told: it then works out only what a step needs |
| `files` | pass | 2/2 | names, and what cannot be written |
| `random-smoke` | pass | 2/2 | 6 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 150 lines drawn with volumes made for them |
| `near-ds005454-sub-16-classic-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds005454-sub-16-classic-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `exact-ds005454-sub-16-classic` | pass | 1/1 | recon-all's call on a recorded head, with reproduce |
| `near-ds005454-sub-16-classic-1thread-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds005454-sub-16-classic-1thread-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000114-sub-01-classic-tp1-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000114-sub-01-classic-tp1-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `exact-ds000114-sub-01-classic-tp1` | pass | 1/1 | recon-all's call on a recorded head, with reproduce |
| `near-ds000256-sub-CTS203-classic-t2pial-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000256-sub-CTS203-classic-t2pial-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `exact-ds000256-sub-CTS203-classic-t2pial` | pass | 1/1 | recon-all's call on a recorded head, with reproduce |
| `near-ds000114-sub-01-classic-base-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000114-sub-01-classic-base-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000114-sub-01-classic-long-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000114-sub-01-classic-long-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000114-sub-01-classic-tp2-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000114-sub-01-classic-tp2-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds005454-sub-16-v8-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds005454-sub-16-v8-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000228-sub-pixar008-v8-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000228-sub-pixar008-v8-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `exact-ds000228-sub-pixar008-v8` | pass | 1/1 | recon-all's call on a recorded head, with reproduce |
| `near-ds004173-sub-603309-classic-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds004173-sub-603309-classic-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `exact-ds004173-sub-603309-classic` | pass | 1/1 | recon-all's call on a recorded head, with reproduce |
| `near-ds004173-sub-603309-classic-1thread-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds004173-sub-603309-classic-1thread-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000228-sub-pixar008-classic-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000228-sub-pixar008-classic-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000228-sub-pixar008-classic-1thread-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000228-sub-pixar008-classic-1thread-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000005-sub-01-classic-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000005-sub-01-classic-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `exact-ds000005-sub-01-classic` | pass | 1/1 | recon-all's call on a recorded head, with reproduce |
| `near-ds000005-sub-01-classic-1thread-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000005-sub-01-classic-1thread-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000005-sub-01-v8-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds000005-sub-01-v8-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds004173-sub-603309-v8-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds004173-sub-603309-v8-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds002422-sub-02-v8-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds002422-sub-02-v8-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `exact-ds002422-sub-02-v8` | pass | 1/1 | recon-all's call on a recorded head, with reproduce |
| `near-ds002422-sub-02-classic-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds002422-sub-02-classic-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds002422-sub-02-classic-1thread-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds002422-sub-02-classic-1thread-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds005003-sub-RS001-classic-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds005003-sub-RS001-classic-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `exact-ds005003-sub-RS001-classic` | pass | 1/1 | recon-all's call on a recorded head, with reproduce |
| `near-ds005003-sub-RS001-classic-1thread-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds005003-sub-RS001-classic-1thread-rh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds005003-sub-RS001-v8-lh` | pass | 4/4 | recon-all's call on a recorded head |
| `near-ds005003-sub-RS001-v8-rh` | pass | 4/4 | recon-all's call on a recorded head |
