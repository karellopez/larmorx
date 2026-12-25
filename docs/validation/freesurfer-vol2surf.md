# Parity: FreeSurfer mri_vol2surf: the clean room

**All cases agree.** 14 cases on the `standard` tier: 14 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_vol2surf (the clean room, crates/larmorx-fs-cortex)
- **Reference:** FreeSurfer 8.2.0's mri_vol2surf, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-25 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-vol2surf --tier standard`
- **Original programs:** 1123 runs: 0 from the oracle cache, 1123 run (1123 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 470 chosen lines (every option, message and failure of the specification, the programs of their own among them) and drawn ones on two small made subjects; fMRIPrep's calls (a functional reference image, a whole series) and recon-all's (inside `pctsurfcon`) on real heads: every file and every line.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 8 | 8 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 4 | 4 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (a3ca70410287) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_vol2surf.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, versions, unknown options, missing values, the checks |
| `registration` | pass | 2/2 | the registration: every kind of file, the headers, turns and shifts, tkregister's voxels |
| `volume` | pass | 2/2 | the volume: its types and tags, frames, smoothing, noise, what cannot be read |
| `points` | pass | 2/2 | the points along the normals, every way of reading, the shift map |
| `vertices` | pass | 2/2 | the surfaces, other subjects and icosahedra, smoothing on a surface, masks |
| `optimal` | pass | 2/2 | the grey matter by least squares: every subject, options that go with it, volumes that lack something |
| `alone` | pass | 2/2 | the programs of their own: --closest-vertex, --norm-pointset, --profile, --vol2surf, --v2slabel |
| `outputs` | pass | 2/2 | the outputs: formats, paint files, shapes, the voxels hit, what cannot be written |
| `random-smoke` | pass | 2/2 | 40 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 600 lines drawn with volumes made for them |
| `calls-sub-01` | pass | 2/2 | fMRIPrep's and recon-all's calls on a real head |
| `calls-sub-02` | pass | 2/2 | fMRIPrep's and recon-all's calls on a real head |
| `calls-sub-16` | pass | 2/2 | fMRIPrep's and recon-all's calls on a real head |
| `calls-series` | pass | 2/2 | fMRIPrep's and recon-all's calls on a real head |
