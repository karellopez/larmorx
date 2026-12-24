# Parity: FreeSurfer's volume programs on COR, ANALYZE, bshort, bfloat and NIfTI volumes: the clean rooms

**All cases agree.** 18 cases on the `standard` tier: 18 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer <program> (the clean rooms, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's programs, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-formats --tier standard`
- **Original programs:** 985 runs: 0 from the oracle cache, 985 run (985 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 619 lines: 12 programs, each of their inputs in 13 forms, their output in 10; and 366 lines: 6 programs on a surface's files of one number a vertex (`lh.thickness`, ...) in 11 forms.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| program | 18 | 18 | 0 | 0 | 0 |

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

Each program's own suite compares its options on MGH volumes; the library's own comparisons hold every form of these formats.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `lta_convert` | pass | 2/2 | every input and output in the formats other than MGH |
| `mri_add_xform_to_header` | pass | 2/2 | every input and output in the formats other than MGH |
| `mri_binarize` | pass | 2/2 | every input and output in the formats other than MGH |
| `mri_edit_wm_with_aseg` | pass | 2/2 | every input and output in the formats other than MGH |
| `mri_info` | pass | 2/2 | every input and output in the formats other than MGH |
| `mri_make_uchar` | pass | 2/2 | every input and output in the formats other than MGH |
| `mri_mask` | pass | 2/2 | every input and output in the formats other than MGH |
| `mri_pretess` | pass | 2/2 | every input and output in the formats other than MGH |
| `mri_normalize` | pass | 2/2 | every input and output in the formats other than MGH |
| `mri_segment` | pass | 2/2 | every input and output in the formats other than MGH |
| `AntsDenoiseImageFs` | pass | 2/2 | every input and output in the formats other than MGH |
| `AntsN4BiasFieldCorrectionFs` | pass | 2/2 | every input and output in the formats other than MGH |
| `values-mri_concat` | pass | 2/2 | every input as a surface's file of one number a vertex |
| `values-mri_info` | pass | 2/2 | every input as a surface's file of one number a vertex |
| `values-mri_binarize` | pass | 2/2 | every input as a surface's file of one number a vertex |
| `values-mri_mask` | pass | 2/2 | every input as a surface's file of one number a vertex |
| `values-mri_segstats` | pass | 2/2 | every input as a surface's file of one number a vertex |
| `values-mris_calc` | pass | 2/2 | every input as a surface's file of one number a vertex |
