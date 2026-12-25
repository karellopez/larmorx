# Parity: antsRegistration: the values and names the help and the source know

**All cases agree.** 23 cases on the `standard` tier: 23 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** `larmorx ants antsRegistration` / `lx.ants.registration` (crates larmorx-registration, larmorx-ants)
- **Reference:** antsRegistration from ANTs v2.6.5 (fdce4d2f84) on ITK v5.4.5 (f51594ad88), x86_64-conda-linux-gnu-g++ (conda-forge gcc 14.3.0-20) 14.3.0, the binary built by `scripts/build_ants_oracle.sh`, run with one thread and ANTS_RANDOM_SEED=42
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity ants-registration-values --tier standard`
- **Original programs:** 24 runs: 24 from the oracle cache, 0 run; cache `<workspace>/oracles/cache`, mode `use`

23 cases compared: 22 identical to the unmodified ANTs (exit status, standard output with every DIAGNOSTIC line, standard error, every file), 1 identical once ANTs uses CORE-MATH's correctly rounded `exp`, `log`, `sin` and `cos` (glibc's are not always correctly rounded).

- **D13 fix pass** (larmorx's default, `upstream_defects="fix"`; the comparison above runs `reproduce`): the corrections met
  - ANTS-78: 1 case(s) named it, 1 with changed values (largest difference 1.25): `values/dmffd`

## Thresholds

| Quantity | Requirement |
|---|---|
| Exit status | identical |
| Standard output | identical after masking addresses, times and output paths |
| Standard error | identical (larmorx's D13 notices aside) |
| Files | the same files; transforms byte for byte (HDF5: every dataset), images bit for bit |
| glibc's maths | where ANTs as built differs, ANTs with CORE-MATH preloaded must be identical |
| Thread band | reported: ANTs at 2, 4, 8 threads against 1 |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| values | 23 | 23 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (8227ce0a5521) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |
| nibabel | 5.4.2 |
| scipy | 1.15.3 |

## Notes

Inputs named `gen:<name>` are built by this suite (seeded phantoms); the real cases re-run fMRIPrep 25.2.6's own command lines from the oracle runs.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `values/no-composite` | pass | 8/8 | -a 0 |
| `values/collapse` | pass | 8/8 | -z 1 |
| `values/per-stage-0` | pass | 8/8 | -i 0 |
| `values/Linear` | pass | 8/8 | -n Linear |
| `values/CosineWindowedSinc` | pass | 15/15 | -n CosineWindowedSinc |
| `values/MultiLabel` | pass | 8/8 | -n MultiLabel[0.8,3] |
| `values/GenericLabel` | pass | 8/8 | -n GenericLabel[Linear] on label images |
| `values/restricted` | pass | 8/8 | -g 1x1x0 |
| `values/mi-gradient-filter` | pass | 8/8 | MI with a gradient filter |
| `values/meansquares-gradient-filter` | pass | 8/8 | MeanSquares with a gradient filter |
| `values/gc-gradient-filter` | pass | 8/8 | GC with a gradient filter |
| `values/iterations-alone` | pass | 8/8 | -c 4: no threshold, no window |
| `values/minc-0` | pass | 8/8 | --minc 0 |
| `values/random-seed` | pass | 8/8 | --random-seed 7 |
| `values/quiet` | pass | 8/8 | -v 0 |
| `values/msq` | pass | 8/8 | msq: MeanSquares by its other name |
| `values/ssd` | pass | 8/8 | ssd: MeanSquares by its other name |
| `values/compaff` | pass | 8/8 | compaff: CompositeAffine by its other name |
| `values/ffd` | pass | 7/7 | ffd: BSpline by its other name |
| `values/gdf` | pass | 7/7 | gdf: GaussianDisplacementField by its other name |
| `values/dmffd` | pass | 7/7 | dmffd: BSplineDisplacementField by its other name |
| `values/tvdmffd` | pass | 9/9 | tvdmffd: TimeVaryingBSplineVelocityField by its other name |
| `values/symmetricnormalization` | pass | 9/9 | symmetricnormalization: SyN by its other name |
