# Parity: FreeSurfer mris_expand: the clean room

**All cases agree.** 14 cases on the `standard` tier: 14 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_expand (the clean room, crates/larmorx-fs-surfaces)
- **Reference:** FreeSurfer 8.2.0's mris_expand, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-expand --tier standard`
- **Original programs:** 234 runs: 3 from the oracle cache, 231 run (231 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 147 chosen lines on made surfaces of 258 and 1,026 vertices, seeded surfaces with seeded options, and sMRIPrep's call on recorded heads: exit status, both streams and every file written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, every file | identical with `reproduce` |
| the default | identical, or the spec's answer with the defect named |
| sMRIPrep's call on recorded heads | every vertex's coordinates and every line identical, in both modes |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 9 | 9 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 3 | 3 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (2d52a180a2f1) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mris_expand.md` and runs of FreeSurfer's program. Not compared: `-w` (snapshots) and `-v`, with which FreeSurfer's licence check may print the licence file (`-v` prints its own line here and nothing about the vertex, `-w` writes the targets, how far they are, and snapshots, but no log); a run without a sphere (FS-2380: an error by default; with `reproduce` the program goes on as FreeSurfer does, and its surface is not FreeSurfer's to the last bit); the calls FreeSurfer never ends (`-t 0`, `-navgs 0 0` with a share, `-n` with `-a` and a distance, a label of a few vertices with a share); `-tmap random` with a deviation above 0, whose seed is the clock's.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `share` | pass | 2/2 | a share of the thickness: sMRIPrep's call, other shares, names, averages, weights |
| `map` | pass | 2/2 | each vertex's own share |
| `distance` | pass | 2/2 | a distance in mm, also inwards and where walls meet |
| `weights` | pass | 2/2 | every weight alone and all together |
| `label` | pass | 2/2 | a label's vertices alone |
| `several` | pass | 2/2 | several surfaces on the way |
| `intensity` | pass | 2/2 | vertices that stop where a volume falls to a value |
| `files` | pass | 2/2 | what is read and written |
| `messages` | pass | 2/2 | the command line: the usage, versions, unknown options, missing values |
| `random-smoke` | pass | 2/2 | 4 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 80 lines drawn with volumes made for them |
| `call-ds000005-sub-01-classic-lh` | pass | 2/2 | sMRIPrep's call on a recorded head |
| `call-ds000005-sub-01-v8-rh` | pass | 2/2 | sMRIPrep's call on a recorded head |
| `call-ds000114-sub-01-classic-base-lh` | pass | 2/2 | sMRIPrep's call on a recorded head |
