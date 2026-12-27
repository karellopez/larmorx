# Parity: FreeSurfer mri_surf2surf: the clean room

**All cases agree.** 15 cases on the `standard` tier: 15 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_surf2surf (the clean room, crates/larmorx-fs-cortex)
- **Reference:** FreeSurfer 8.2.0's mri_surf2surf, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-surf2surf --tier standard`
- **Original programs:** 1243 runs: 0 from the oracle cache, 1243 run (1243 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 588 chosen lines (every option, message and failure of the specification) and drawn ones on three small made subjects; on real heads the thickness and the areas on `fsaverage`, its parcellation on a head, a surface in a functional image's space, `recon-all -qcache`'s smoothing: every file and every line.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 9 | 9 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 4 | 4 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (bd1878b6a002) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_surf2surf.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, versions, unknown options, missing values, the checks |
| `values` | pass | 2/2 | the values: volumes, paint and curvature files, other counts, factors, noise, ones, what cannot be read |
| `surfaces` | pass | 2/2 | what a surface itself holds: positions, normals, areas, annotations; registrations and projections; surfaces as outputs |
| `rms` | pass | 2/2 | how far a registration moves the vertices: masks, what is missing |
| `mapping` | pass | 2/2 | the way between two surfaces: forward, both ways, shared out, every search, icosahedra, reports |
| `smoothing` | pass | 2/2 | averages with the neighbours', by a count and by a width, masks, pruning, the Gaussian on the sphere |
| `patches` | pass | 2/2 | patches: every kind of file, the edge grown, what cannot be read or written |
| `alone` | pass | 2/2 | a surface moved along its normals: by a distance, by values |
| `outputs` | pass | 2/2 | the outputs: formats, frames, shapes, colour tables, what cannot be written |
| `random-smoke` | pass | 2/2 | 40 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 600 lines drawn with volumes made for them |
| `calls-sub-01` | pass | 2/2 | the calls of FreeSurfer's group analysis on a real head |
| `calls-sub-02` | pass | 2/2 | the calls of FreeSurfer's group analysis on a real head |
| `calls-sub-16` | pass | 2/2 | the calls of FreeSurfer's group analysis on a real head |
| `calls-fsaverage` | pass | 2/2 | the calls of FreeSurfer's group analysis on a real head |
