# Parity: FreeSurfer's mris_remove_intersection: the clean room

**All cases agree.** 29 cases on the `standard` tier: 29 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_remove_intersection (the clean room, crates/larmorx-fs-topology)
- **Reference:** FreeSurfer 8.2.0's mris_remove_intersection, run beside larmorx in a folder made for the case; recon-all's own surfaces
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-29 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-remove-intersection --tier standard`
- **Original programs:** 471 runs: 0 from the oracle cache, 471 run (471 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 152 chosen lines and seeded ones of every option on small made surfaces, and recon-all's calls on the recorded heads, on one and on four threads.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, every file | identical with `reproduce` |
| the default | identical, or the specification's answer with the defect named |
| recon-all's calls | every byte of the surface but its date and user |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 5 | 5 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 22 | 22 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (afa7db04d083) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mris_remove_intersection.md`, the library's texts and runs of FreeSurfer's program. The hours in the line `intersection removal took` are hidden. `-V`, which tells one vertex's way, is an option of debugging, by which FreeSurfer's programs may print their licence file: larmorx's is written from the specification and compared with nothing.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `lines-usage` | pass | 2/2 | the help, versions, options that lack a value or are unknown, names |
| `lines-surfaces` | pass | 2/2 | crossing faces of every kind, holes filled, every kind of file, in place |
| `lines-map` | pass | 2/2 | maps of the crossing faces, moved along the normals, holes filled, every kind of volume |
| `lines-notches` | pass | 2/2 | notches by every value, labels, a pial surface, outputs that cannot be written |
| `lines-folds` | pass | 2/2 | sharp folds smoothed by every value, maps and surfaces of every kind |
| `lines-random-smoke` | pass | 2/2 | 20 lines drawn with volumes made for them |
| `lines-random-standard` | pass | 2/2 | 300 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds000005-sub-01-classic-1thread` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds000005-sub-01-v8` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds000114-sub-01-classic-base` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds000114-sub-01-classic-tp1` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds000114-sub-01-classic-tp2` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds000228-sub-pixar008-classic` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds000228-sub-pixar008-classic-1thread` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds000228-sub-pixar008-v8` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds002422-sub-02-classic` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds002422-sub-02-classic-1thread` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds002422-sub-02-v8` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds004173-sub-603309-classic` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds004173-sub-603309-classic-1thread` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds004173-sub-603309-v8` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds005003-sub-RS001-classic` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds005003-sub-RS001-classic-1thread` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds005003-sub-RS001-v8` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds005454-sub-16-classic` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds005454-sub-16-classic-1thread` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
| `calls-ds005454-sub-16-v8` | pass | 7/7 | recon-all's calls on a recorded head, both hemispheres |
