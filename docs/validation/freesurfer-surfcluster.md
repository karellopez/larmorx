# Parity: FreeSurfer mri_surfcluster: the clean room

**All cases agree.** 14 cases on the `standard` tier: 14 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_surfcluster (the clean room, crates/larmorx-fs-cortex)
- **Reference:** FreeSurfer 8.2.0's mri_surfcluster, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-surfcluster --tier standard`
- **Original programs:** 1116 runs: 0 from the oracle cache, 1116 run (1116 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 460 chosen lines (every option, message and failure of the specification) and drawn ones on small made subjects with made files of simulations; on real heads and `fsaverage` the clusters of the thickness and of the depth of the folds, with simulations and with random fields: the table, every map, label and annotation, every line.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical, or the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 8 | 8 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 4 | 4 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (b3c2d7075683) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mri_surfcluster.md`, `specs/freesurfer-surfio.md` §132 and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, versions, unknown options, missing values, the checks, the settings |
| `values` | pass | 2/2 | the values: volumes, curvature and paint files, frames, what cannot be read |
| `surface` | pass | 2/2 | the surface: a file of its own, a group's areas, the vertices' halves, the transform, what cannot be read |
| `search` | pass | 2/2 | where it looks: labels, masks, the others, what the surface does not have |
| `threshold` | pass | 2/2 | the thresholds: signs, upper ones, one-sided tests, false discovery rates, small clusters, only the largest |
| `simulations` | pass | 2/2 | probabilities by simulations: files put together, written, spread, refused; limits, corrections, pruning, each vertex's… |
| `fields` | pass | 2/2 | probabilities by the theory of random fields, maps of the smoothness |
| `outputs` | pass | 2/2 | the outputs: maps in every format, numbers with colours, labels, annotations, what cannot be written |
| `random-smoke` | pass | 2/2 | 40 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 600 lines drawn with volumes made for them |
| `calls-sub-01` | pass | 2/2 | clusters of a real head's own measures |
| `calls-sub-02` | pass | 2/2 | clusters of a real head's own measures |
| `calls-sub-16` | pass | 2/2 | clusters of a real head's own measures |
| `calls-fsaverage` | pass | 2/2 | clusters of a real head's own measures |
