# Parity: MultiplyImages

**All cases agree.** 30 cases on the `standard` tier: 26 pass, 4 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** `larmorx ants MultiplyImages` / `lx.ants.multiply_images` (crate larmorx-ants)
- **Reference:** MultiplyImages from ANTs v2.6.5 (fdce4d2f84) on ITK v5.4.5 (f51594ad88), x86_64-conda-linux-gnu-g++ (conda-forge gcc 14.3.0-20) 14.3.0, the binary built by `scripts/build_ants_oracle.sh`
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity ants-multiply-images --tier standard`
- **Original programs:** 30 runs: 24 from the oracle cache, 6 run; cache `<workspace>/oracles/cache`, mode `use`

**Bit-identical: 26 of 26 passing cases** produce exactly the values ANTs writes; 26 of 26 also write exactly its header bytes.
- **D13 fix pass** (larmorx's default, `upstream_defects="fix"`; the comparison above runs `reproduce`): the corrections met
  - ANTS-214: 2 case(s) named it, 2 with changed values (largest difference 1.98e+03): `components/tensors-scalar`, `components/vectors-4d`
  - ANTS-27: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (exit N -> N; outputs not written): `product/scalar-text`, `product/missing-file`
  - ITK-02: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (header pixdim, quatern_c, srow_x): `product/dim1-of-slice`
  - ITK-124: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (exit N -> N; outputs not written): `components/channels`, `components/scalar-vectors`

| Category | Cases | Pass | Both error | Expected divergence | Bit-identical | Most values differing |
|---|---|---|---|---|---|---|
| components | 11 | 11 | 0 | 0 | 11 | 0 |
| difftest | 2 | 1 | 1 | 0 | 1 | 0 |
| errors | 3 | 0 | 3 | 0 | 0 | – |
| product | 14 | 14 | 0 | 0 | 14 | 0 |

## Thresholds

| Quantity | Requirement |
|---|---|
| Exit status | both produce their outputs, or neither does |
| Header | every field of the 348-byte header identical |
| Data type and shape | identical |
| Affine (as nibabel reads it) | max \|diff\| ≤ 1e-06 mm |
| Values | bit-identical, unless the case declares a tolerance in ulps with its cause |
| stdout (where compared) | identical text |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| components | 11 | 11 | 0 | 0 | 0 |
| difftest | 2 | 1 | 1 | 0 | 0 |
| errors | 3 | 0 | 3 | 0 | 0 |
| product | 14 | 14 | 0 | 0 | 0 |

## Rejected by both

| Case | What it tests | Errors |
|---|---|---|
| `errors/no-output-name` | no output name: ANTs prints 'missing output filename' and aborts | ANTs killed by signal 6: terminate called without an active exception; larmorx exit 1: larmorx: MultiplyImages: missing output filename (ANTs aborts: throw wit… |
| `errors/missing-first` | a first image that does not exist | ANTs killed by signal 11: ; larmorx exit 1: larmorx: MultiplyImages: cannot read image '<tmp>/none.nii.gz' (ANTs crashes here) |
| `errors/dimension-5` | dimension 5 | ANTs exit 1: not supported 5; larmorx exit 1: not supported 5 |
| `difftest/singular-direction` | a 2D image whose direction (from a sform rotated 90 degrees about y) is singular: ITK refuses it (ANTs crashes on the null image), larmorx refuses with ITK's message (it read it) | ANTs killed by signal 11: ; larmorx exit 1: Bad direction, determinant is 0. Refusing to change direction from the identity to [[-0.0, 0.0], [0.0, -1.0]] file … |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (293e76772508) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |
| nibabel | 5.4.2 |

## Notes

Both programs get the same arguments and files; ANTs runs as its own binary and larmorx in-process through its Python console entry point, both with `ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS=4`, larmorx with ANTs' defects reproduced (`LARMORX_UPSTREAM_DEFECTS=reproduce`; its default corrects them, and the D13 fix pass reports what that changes). Outputs are read with nibabel (values as stored, before `scl_slope`) and the headers from their raw bytes. Inputs named `gen:<name>` are built by `larmorx_validation.parity.ants_inputs`.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `product/image-image` | pass | 9/9 | the phantom x an operand with zeros and negatives |
| `product/image-mask` | pass | 9/9 | the phantom x a uint8 mask |
| `product/image-scalar` | pass | 9/9 | the phantom x 2.5 |
| `product/image-negative-scalar` | pass | 9/9 | the phantom x -0.5 |
| `product/scalar-text` | pass | 9/9 | a second argument '3abc' that is not a file: atof gives 3 |
| `product/missing-file` | pass | 9/9 | a second file that does not exist: read as a number, atof gives 0 |
| `product/larger-operand` | pass | 9/9 | a larger second image (read at the same indices) |
| `product/int16-scaled` | pass | 9/9 | scaled int16 x the phantom |
| `product/dim2` | pass | 9/9 | a 2D image |
| `product/dim4` | pass | 9/9 | a 4D series |
| `product/real-T1w-mask` | pass | 9/9 | fMRIPrep's T1w x its brain mask |
| `product/real-GM-scalar` | pass | 9/9 | a GM probability map x 0.5 |
| `components/vectors-number` | pass | 9/9 | 3D vectors x 2.5 |
| `components/vectors-vectors` | pass | 9/9 | 3D vectors x themselves |
| `components/vectors-scalar` | pass | 9/9 | 3D vectors x a scalar image |
| `components/tensors-number` | pass | 9/9 | tensors x 1000 |
| `components/tensors-tensors` | pass | 9/9 | tensors x themselves |
| `components/tensors-scalar` | pass | 9/9 | tensors x a scalar image: all 0 in ANTs (ANTS-214) |
| `components/vectors-2d` | pass | 9/9 | 2D vectors x themselves |
| `components/vectors-4d` | pass | 9/9 | 4D vectors of four components x a scalar series (ANTS-214) |
| `components/channels` | pass | 9/9 | five components, which ANTs reads as one gray value (ITK-124) |
| `components/scalar-vectors` | pass | 9/9 | a scalar image x vectors, read as gray values (ITK-124) |
| `errors/no-output-name` | both-error | 1/1 | no output name: ANTs prints 'missing output filename' and aborts |
| `errors/missing-first` | both-error | 1/1 | a first image that does not exist |
| `product/dim1` | pass | 9/9 | a 1D image |
| `product/dim1-of-slice` | pass | 9/9 | a 2D image read in 1D: its first line |
| `components/vectors-1d` | pass | 9/9 | 1D vectors x a 1D image |
| `errors/dimension-5` | both-error | 1/1 | dimension 5 |
| `difftest/sform-qform-equal-voxel-sizes` | pass | 9/9 | the sform or qform choice of ITK's NIfTI reader on a sform with equal voxel sizes: vnl's float SVD (larmorx had double) |
| `difftest/singular-direction` | both-error | 1/1 | a 2D image whose direction (from a sform rotated 90 degrees about y) is singular: ITK refuses it (ANTs crashes on the n… |
