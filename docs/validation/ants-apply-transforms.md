# Parity: antsApplyTransforms

**All cases agree.** 550 cases on the `standard` tier: 492 pass, 53 rejected by both, 5 expected divergences, 0 failures.

- **Validated:** `larmorx ants antsApplyTransforms` / `lx.ants.apply_transforms` (crates larmorx-ants, -interp, -transform, -io)
- **Reference:** antsApplyTransforms from ANTs v2.6.5 (fdce4d2f84) on ITK v5.4.5 (f51594ad88), x86_64-conda-linux-gnu-g++ (conda-forge gcc 14.3.0-20) 14.3.0, the binary built by `scripts/build_ants_oracle.sh`, run with 4 threads
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity ants-apply-transforms --tier standard`
- **Original programs:** 883 runs: 868 from the oracle cache, 15 run (3 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Bit-identical to the unmodified antsApplyTransforms, all cases: 185 of 200** passing cases produce exactly the bytes of its output data; with CORE-MATH's correctly rounded functions preloaded into ANTs, 200 of 200.
**Bit-identical to the unmodified antsApplyTransforms, `--float 1` cases: 102 of 102** passing cases produce exactly the bytes of its output data; with CORE-MATH's correctly rounded functions preloaded into ANTs, 102 of 102.
Differing from ANTs as built only through glibc's `exp`, `log`, `sin`, `cos`, `sincos`, `sinf`, `cosf` or `sincosf` (bit-identical with CORE-MATH preloaded; Gaussian and windowed-sinc weights, Euler and versor matrices; docs/findings/platform-math.md): `bspline/lanczos`, `fmriprep/GM-probseg-to-MNI`, `fmriprep/T1w-to-MNI-lanczos`, `fmriprep/bold-series-to-T1w`, `fmriprep/boldref-to-T1w-lanczos`, `geometry/oblique-to-axial-lanczos`, `interpolation/BlackmanWindowedSinc`, `interpolation/CosineWindowedSinc`, `interpolation/Gaussian`, `interpolation/Gaussian[1.5,2]`, `interpolation/Gaussian[1x2x3]`, `interpolation/HammingWindowedSinc`, `interpolation/LanczosWindowedSinc`, `interpolation/WelchWindowedSinc`, `time-series/LanczosWindowedSinc`.
**Transform outputs** (`-o Linear[...]`, `-o CompositeTransform[...]`, `-o DisplacementField[...]`): 52 of 52 cases write ANTs's files: text and MATLAB files byte for byte, NIfTI fields header and vectors bit for bit, HDF5 files dataset for dataset; written with ITK's strings and object times, 15 of 15 HDF5 files are ITK's byte for byte given ITK's compressed chunks, 12 with larmorx's own deflate.
**Beyond 3D scalar images** (every `-e` kind, 2D and 4D, every transform class ITK reads, initializers, menus, messages): 240 of 274 cases pass and 33 are refused by both. 175 of the 175 that do not go through the platform's maths library are bit-identical to ANTs as built, standard output included; of the 65 that do, 65 are bit-identical to ANTs with CORE-MATH's functions (47 to ANTs as built too).
- **Corrections against a result known independently** (D13 correction: the known result): 2 of 2 cases give exactly it: `kinds/vectors/two-rotations` (ANTs through the collapsed chain: max |diff| 6.3e-16 of its largest); `kinds/tensors/two-rotations` (ANTs through the collapsed chain: max |diff| 8.8e-16 of its largest)
- **D13 fix pass** (larmorx's default, `upstream_defects="fix"`; the comparison above runs `reproduce`): the corrections met
  - ANTS-06: 4 case(s) named it, 4 with changed values (largest difference 255): `output/-u-char`, `output/-u-uchar`, `float/output/-u-char`, `float/output/-u-uchar`
  - ANTS-187: 6 case(s) named it, 6 with changed values (largest difference 2.25): `kinds/vectors/chain`, `kinds/vectors/chain-float`, `kinds/vectors/two-rotations`, `kinds/vectors/inverted-scale`, `dimension-2/vectors`, `dimension-4/vectors`
  - ANTS-188: 3 case(s) named it, 1 with changed values (largest difference inf), 3 with other changes (exit N -> N; header dim, pixdim; outputs written; stdout): `kinds/five-dimensional/two-axes`, `dimension-2/five-dimensional`, `dimension-4/five-dimensional`
  - ANTS-189: 1 case(s) named it, 1 with changed values (largest difference 4.64e-10), 1 with other changes (header datatype, bitpix): `kinds/tensors/output-type`
  - ANTS-190: 4 case(s) named it, 0 with changed values (largest difference 0), 4 with other changes (exit N -> N; outputs not written): `kinds/other/scalar-as-vectors`, `kinds/other/channels-as-vectors`, `kinds/other/series-as-channels`, `kinds/other/five-as-series`
  - ANTS-191: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (exit N -> N; outputs not written): `dimension-4/tensor`, `dimension-4/time-series`
  - ANTS-193: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs not written): `command-line/no-output`
  - ANTS-33: 1 case(s) named it, 1 with changed values (largest difference 4): `command-line/multilabel-alpha`
  - ITK-02: 1 case(s) named it, 1 with changed values (largest difference 100), 1 with other changes (header quatern_b, quatern_c, quatern_d, srow_x, srow_y, srow_z): `kinds/other/reference-4d`
  - ITK-120: 3 case(s) named it, 3 with changed values (largest difference 0.0051): `kinds/tensors/chain`, `kinds/tensors/chain-float`, `kinds/tensors/two-rotations`
  - ITK-121: 3 case(s) named it, 2 with changed values (largest difference 87.8), 1 with other changes (exit N -> N; outputs written): `kinds/vectors/scaled`, `kinds/vectors/scaled-int16`, `kinds/vectors/scaled-field`
  - ITK-122: 6 case(s) named it, 2 with changed values (largest difference 0.0164), 4 with other changes (text of t.txt): `kinds/vectors/inverted-scale`, `kinds/tensors/inverted-scale`, `classes/Scale-2/collapsed`, `classes/Scale-3/collapsed`, `classes/Scale-4/collapsed`, `classes/ScaleLogarithmic-3/collapsed`
  - ITK-123: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs written): `classes/Rigid3D-3`
  - ITK-124: 3 case(s) named it, 0 with changed values (largest difference 0), 3 with other changes (exit N -> N; outputs not written): `kinds/other/vectors-as-series`, `kinds/other/channels-as-series`, `initializers/vectors`

## Thresholds

| Quantity | Requirement |
|---|---|
| Exit status | both succeed, or both reject the arguments |
| Output data type and shape | identical |
| Affine (as stored, read by nibabel) | max \|diff\| ≤ 1e-06 mm |
| Label interpolators (NearestNeighbor, MultiLabel, GenericLabel) | identical voxels |
| Other interpolators, float output | max \|diff\| ≤ 0.0001 × max \|ANTs output\| (PLAN.md §11.3, interpolation vs ITK); bit-identity reported for every case |
| Other interpolators, integer output (-u) | max \|diff\| ≤ 1 |
| Transform outputs | text and MATLAB files byte for byte; HDF5 files: every dataset bit for bit (bytes reported, object times set alike); NIfTI fields: header bytes and every vector bit for bit (differing vectors reported) |
| Reported | bit-identity with ANTs as built, and with ANTs with CORE-MATH's correctly rounded functions preloaded (`LD_PRELOAD`, the oracle binary only) |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| bspline | 13 | 13 | 0 | 0 | 0 |
| channels | 4 | 4 | 0 | 0 | 0 |
| classes | 143 | 141 | 1 | 1 | 0 |
| command-line | 11 | 10 | 1 | 0 | 0 |
| dimension-2 | 28 | 23 | 5 | 0 | 0 |
| dimension-3 | 1 | 1 | 0 | 0 | 0 |
| dimension-4 | 26 | 24 | 2 | 0 | 0 |
| errors | 25 | 0 | 25 | 0 | 0 |
| five-dimensional | 2 | 2 | 0 | 0 | 0 |
| float | 106 | 100 | 6 | 0 | 0 |
| fmriprep | 7 | 7 | 0 | 0 | 0 |
| geometry | 13 | 13 | 0 | 0 | 0 |
| initializers | 7 | 7 | 0 | 0 | 0 |
| interpolation | 20 | 20 | 0 | 0 | 0 |
| other-kind | 9 | 7 | 2 | 0 | 0 |
| output | 9 | 9 | 0 | 0 | 0 |
| scalar | 1 | 1 | 0 | 0 | 0 |
| series | 5 | 3 | 2 | 0 | 0 |
| tensors | 8 | 8 | 0 | 0 | 0 |
| time-series | 5 | 5 | 0 | 0 | 0 |
| transform | 33 | 33 | 0 | 0 | 0 |
| transform-output | 64 | 52 | 8 | 4 | 0 |
| vectors | 10 | 9 | 1 | 0 | 0 |

## Expected divergences

| Case | Reason |
|---|---|
| `transform-output/errors/unknown-extension` | ITK's transform writer finds no IO for the extension and throws; antsApplyTransforms does not catch it and aborts. larmorx refuses with a message |
| `transform-output/errors/linear-input-no-reference` | an input image is resampled onto the reference even for a transform output; without one ANTs dereferences a null image and crashes. larmorx refuses |
| `transform-output/errors/gaussian-no-input` | ANTs reads the Gaussian interpolator's default sigmas from the first input image even when there is none (an empty vector) and crashes. larmorx refuses |
| `transform-output/errors/identity-transform-file` | ANTs's CollapseLinearTransforms takes an IdentityTransform for a matrix-offset transform and dereferences a null pointer. larmorx refuses |
| `classes/AzimuthElevation-3` | its geometry is not in the file (ITK-125): ITK maps through a default spherical grid; larmorx refuses the file |

## Rejected by both

| Case | What it tests | Errors |
|---|---|---|
| `errors/4d-as-scalar` | a 4D image with -e 0 | ANTs exit 1; larmorx: Input image dimension does not match. Expected: 3, but got: 4 See -e option for available input types. |
| `errors/invert-field` | inverting a displacement field | ANTs exit 1; larmorx: Inverse does not exist for <larmorx-testdata>/data/synthetic/resampling/transforms/warp-lps-vector.nii.gz: a displacement field cannot be… |
| `errors/invert-bspline` | inverting a B-spline transform: it has no inverse | ANTs exit 1; larmorx: Inverse does not exist for /tmp/lx-aat-9j66b7py/gen-bspline.txt: a B-spline transform has no inverse |
| `errors/invert-bspline-composite` | inverting a composite that holds a B-spline transform | ANTs exit 1; larmorx: Inverse does not exist for /tmp/lx-aat-_ve6c2ik/gen-affine-bspline.h5: a B-spline transform has no inverse |
| `errors/missing-transform` | a transform file that does not exist | ANTs exit 1; larmorx: Transform file does not exist: /tmp/lx-aat-yx_icfxe/missing.mat |
| `errors/unknown-interpolator` | -n Cubic | ANTs exit 1; larmorx: Error: Unrecognized interpolation option. cubic |
| `float/errors/4d-as-scalar` | --float 1: a 4D image with -e 0 | ANTs exit 1; larmorx: Input image dimension does not match. Expected: 3, but got: 4 See -e option for available input types. |
| `float/errors/invert-field` | --float 1: inverting a displacement field | ANTs exit 1; larmorx: Inverse does not exist for <larmorx-testdata>/data/synthetic/resampling/transforms/warp-lps-vector.nii.gz: a displacement field cannot be… |
| `float/errors/invert-bspline` | --float 1: inverting a B-spline transform: it has no inverse | ANTs exit 1; larmorx: Inverse does not exist for /tmp/lx-aat-2lj4gdud/gen-bspline.txt: a B-spline transform has no inverse |
| `float/errors/invert-bspline-composite` | --float 1: inverting a composite that holds a B-spline transform | ANTs exit 1; larmorx: Inverse does not exist for /tmp/lx-aat-826l5y1u/gen-affine-bspline.h5: a B-spline transform has no inverse |
| `float/errors/missing-transform` | --float 1: a transform file that does not exist | ANTs exit 1; larmorx: Transform file does not exist: /tmp/lx-aat-p0y0c45r/missing.mat |
| `float/errors/unknown-interpolator` | --float 1: -n Cubic | ANTs exit 1; larmorx: Error: Unrecognized interpolation option. cubic |
| `transform-output/errors/linear-no-parameter` | -o Linear without a file name | ANTs: An output parameter is required with -o Linear or -o CompositeTransform, see usage; larmorx: An output parameter is required with -o Linear or -o Composi… |
| `transform-output/errors/composite-no-parameter` | -o CompositeTransform without a file name | ANTs: An output parameter is required with -o Linear or -o CompositeTransform, see usage; larmorx: An output parameter is required with -o Linear or -o Composi… |
| `transform-output/errors/linear-with-field` | -o Linear[...] of a chain with a displacement field: not linear | ANTs: The transform or set of transforms is not linear.; larmorx: The transform or set of transforms is not linear. |
| `transform-output/errors/linear-with-bspline` | -o Linear[...] of a chain with a B-spline transform: not linear | ANTs: The transform or set of transforms is not linear.; larmorx: The transform or set of transforms is not linear. |
| `transform-output/errors/inverted-bspline` | -o CompositeTransform[...] -t [bspline,1]: a B-spline transform has no inverse | ANTs: Inverse does not exist for /tmp/lx-aat-iu9q09s0/gen-bspline.txt; larmorx: Inverse does not exist for /tmp/lx-aat-iu9q09s0/gen-bspline.txt: a B-spline tra… |
| `transform-output/errors/field-no-reference` | -o DisplacementField[...] without -r | ANTs: A reference image is required.; larmorx: A reference image is required. |
| `transform-output/errors/image-no-input` | -o [x.nii.gz,0] without -i: an image output needs an input | ANTs: An input image is required.; larmorx: An input image is required. |
| `transform-output/errors/inverted-field` | -o CompositeTransform[...] -t [field,1]: a displacement field has no inverse | ANTs: Inverse does not exist for <larmorx-testdata>/data/synthetic/resampling/transforms/warp-lps-vector.nii.gz; larmorx: Inverse does not exist for <larmorx-t… |
| `kinds/vectors/scaled-int16` | the same in int16 (ITK-121: ITK corrupts its memory and aborts; larmorx's default reads it) | ANTs killed by signal 6: corrupted size vs. prev_size; larmorx exit 1: /tmp/lx-ants-inputs-07kjynm1/at-vectors-int16-scaled.nii.gz: a scaled image of several c… |
| `kinds/series/index-of-a-scalar` | --time-index without -e 3 is not used: a 4D file is refused as a scalar image | ANTs exit 1: See -e option for available input types.; larmorx exit 1: See -e option for available input types. |
| `kinds/series/index-beyond` | --time-index beyond the series | ANTs exit 1: Error: time index to extract is out of range [0, 3]; larmorx exit 1: Error: time index to extract is out of range [0, 3] |
| `kinds/other/channels-as-tensors` | five channels read as tensors: no conversion (ANTs crashes) | ANTs killed by signal 11: file /tmp/lx-ants-inputs-07kjynm1/at-channels.nii.gz; larmorx exit 1: larmorx: antsApplyTransforms: '/tmp/lx-ants-inputs-07kjynm1/at-… |
| `kinds/other/vectors-as-scalar` | a vector image without -e | ANTs exit 1: See -e option for available input types.; larmorx exit 1: See -e option for available input types. |
| `dimension-2/inverted-field` | -d 2: a displacement field has no inverse | ANTs exit 1: Inverse does not exist for /tmp/lx-ants-inputs-07kjynm1/at-2d-field.nii.gz; larmorx exit 1: Inverse does not exist for /tmp/lx-ants-inputs-07kjynm… |
| `dimension-4/inverted-field` | -d 4: a displacement field has no inverse | ANTs exit 1: Inverse does not exist for /tmp/lx-ants-inputs-07kjynm1/at-4d-field.nii.gz; larmorx exit 1: Inverse does not exist for /tmp/lx-ants-inputs-07kjynm… |
| `dimension-2/index-beyond` | -d 2 --time-index beyond the series (ANTS-192: ANTs checks other memory, then throws) | ANTs exit 1: Error: time index to extract is out of range [0, 18446744073709551615]; larmorx exit 1: Error: time index to extract is out of range [0, 4] |
| `dimension-2/five-dimensional` | -d 2 -e 5 (ANTS-188: ANTs crashes; larmorx's default resamples every sub-brick) | ANTs killed by signal 6: Failed to allocate memory for image.; larmorx exit 1: larmorx: antsApplyTransforms: a five-dimensional image with -d 2: ANTs crashes (… |
| `dimension-4/five-dimensional` | -d 4 -e 5 (ANTS-188: ANTs crashes) | ANTs killed by signal 11: Input 5-dimensional image: /tmp/lx-ants-inputs-07kjynm1/at-five-full.nii.gz; larmorx exit 1: larmorx: antsApplyTransforms: a five-dim… |
| `dimension-2/tensors` | -d 2 -e tensor: not implemented in ANTs | ANTs exit 1: antsApplyTransforms is not implemented for 2-D tensor images.; larmorx exit 1: antsApplyTransforms is not implemented for 2-D tensor images. |
| `dimension-5` | -d 5 | ANTs exit 1: Unsupported dimension; larmorx exit 1: Unsupported dimension |
| `dimension-2/three-dimensional-transform` | a 3D transform file with -d 2 | ANTs exit 1: Can't read initial transform <tmp>/Affine-3.txt; larmorx exit 1: Can't read initial transform <tmp>/Affine-3.txt |
| `dimension-3/two-dimensional-image` | a 2D image with -d 3 | ANTs exit 1: See -e option for available input types.; larmorx exit 1: See -e option for available input types. |
| `classes/Rigid3D-3` | -t Rigid3DTransform, -d 3: ITK cannot read the class it writes (ITK-123); larmorx's default can | ANTs exit 1: "VersorTransform_float_3_3"; larmorx exit 1: larmorx: upstream defect ITK-123 (ITK) reproduced: '<tmp>/Rigid3D-3.txt' holds a Rigid3DTransform: no… |
| `command-line/no-arguments` | no argument: the menu, exit status 1 | ANTs exit 1: Print the help menu.; larmorx exit 1: Print the help menu. |
| `command-line/invalid-flag` | an option ANTs does not have | ANTs exit 1: ERROR: Invalid command line flags found! Aborting execution.; larmorx exit 1: ERROR: Invalid command line flags found! Aborting execution. |
| `command-line/unknown-type` | -e 7 | ANTs exit 1: Unrecognized input image type (cf --input-image-type option).; larmorx exit 1: Unrecognized input image type (cf --input-image-type option). |
| `command-line/dimension-text` | -d x: not a number | ANTs killed by signal 6: ERROR: Unable to convert 'x' to type 'j' as unsigned int; larmorx exit 1: ERROR: Unable to convert 'x' to type 'j' as unsigned int |
| `command-line/default-text` | -f abc: not a number | ANTs killed by signal 6: ERROR: Unable to convert 'abc' to type 'd' as double; larmorx exit 1: ERROR: Unable to convert 'abc' to type 'd' as double |
| `command-line/no-reference` | without -r | ANTs exit 1: A reference image is required.; larmorx exit 1: A reference image is required. |
| `command-line/no-input` | without -i | ANTs exit 1: Output is not a transform, and there is no input image. Exiting; larmorx exit 1: Output is not a transform, and there is no input image. Exiting |
| `command-line/no-input-bracket` | -o [file,0] without -i | ANTs exit 1: An input image is required.; larmorx exit 1: An input image is required. |
| `command-line/missing-input` | an input that does not exist | ANTs killed by signal 6: ITK ERROR: ResampleImageFilter(0x592e52951b80): Input Primary is required but not set.; larmorx exit 1: file <tmp>/none.nii.gz does no… |
| `command-line/missing-reference` | a reference that does not exist | ANTs killed by signal 11: file <tmp>/none.nii.gz does not exist .; larmorx exit 1: file <tmp>/none.nii.gz does not exist . |
| `command-line/missing-transform` | a transform that does not exist | ANTs exit 1: Transform file does not exist: <tmp>/none.mat; larmorx exit 1: Transform file does not exist: <tmp>/none.mat |
| `command-line/missing-transform-2d` | a transform that does not exist, -d 2 | ANTs exit 1: Transform file does not exist: <tmp>/none.mat; larmorx exit 1: Transform file does not exist: <tmp>/none.mat |
| `command-line/missing-initializer` | an initializer's image that does not exist | ANTs killed by signal 6: ITK ERROR: CenteredTransformInitializer(0x63f6710c9770): Fixed Image has not been set; larmorx exit 1: Description: ITK ERROR: Centere… |
| `command-line/unknown-interpolator` | -n Bogus | ANTs exit 1: Error: Unrecognized interpolation option. bogus; larmorx exit 1: Error: Unrecognized interpolation option. bogus |
| `command-line/spline-order` | -n BSpline[7] | ANTs killed by signal 6: ITK ERROR: BSplineDecompositionImageFilter(0x5f25b5e33e90): SplineOrder must be between 0 and 5. Requested spline order has not been i… |
| `command-line/linear-without-name` | -o Linear without a file | ANTs exit 1: An output parameter is required with -o Linear or -o CompositeTransform, see usage; larmorx exit 1: An output parameter is required with -o Linear… |
| `command-line/field-without-name` | -o DisplacementField without a file | ANTs killed by signal 6: ITK ERROR: ImageFileWriter(0x58fd406a6700): No filename was specified; larmorx exit 1: larmorx: antsApplyTransforms: -o DisplacementFi… |
| `command-line/linear-of-a-field` | -o Linear of a displacement field, -d 2 | ANTs exit 1: The transform or set of transforms is not linear.; larmorx exit 1: The transform or set of transforms is not linear. |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (8227ce0a5521) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |
| antspyx | 0.6.3 |
| nibabel | 5.4.2 |

## Notes

Both programs read the same files with the same arguments; the outputs are read with nibabel. larmorx runs through its Python console entry point; its command line reads `.h5` transforms in Rust (crate larmorx-hdf5). Where ITK calls the platform's transcendental functions, larmorx uses correctly rounded ones (`larmorx_core::math`; the `libm` crate where none is ported yet), the same bits on every platform, which can differ from glibc in the last bit (docs/findings/platform-math.md). With `--float 1` both compute in single precision as ITK's float instantiation defines it (docs/findings/ants-float.md).

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `interpolation/Linear` | pass | 8/8 | -n Linear: phantom through a centred affine onto an oblique grid |
| `interpolation/NearestNeighbor` | pass | 8/8 | -n NearestNeighbor: phantom through a centred affine onto an oblique grid |
| `interpolation/BSpline` | pass | 8/8 | -n BSpline: phantom through a centred affine onto an oblique grid |
| `interpolation/BSpline[0]` | pass | 8/8 | -n BSpline[0]: phantom through a centred affine onto an oblique grid |
| `interpolation/BSpline[1]` | pass | 8/8 | -n BSpline[1]: phantom through a centred affine onto an oblique grid |
| `interpolation/BSpline[2]` | pass | 8/8 | -n BSpline[2]: phantom through a centred affine onto an oblique grid |
| `interpolation/BSpline[4]` | pass | 8/8 | -n BSpline[4]: phantom through a centred affine onto an oblique grid |
| `interpolation/BSpline[5]` | pass | 8/8 | -n BSpline[5]: phantom through a centred affine onto an oblique grid |
| `interpolation/Gaussian` | pass | 8/8 | -n Gaussian: phantom through a centred affine onto an oblique grid |
| `interpolation/Gaussian[1.5,2]` | pass | 8/8 | -n Gaussian[1.5,2]: phantom through a centred affine onto an oblique grid |
| `interpolation/Gaussian[1x2x3]` | pass | 8/8 | -n Gaussian[1x2x3]: phantom through a centred affine onto an oblique grid |
| `interpolation/CosineWindowedSinc` | pass | 8/8 | -n CosineWindowedSinc: phantom through a centred affine onto an oblique grid |
| `interpolation/HammingWindowedSinc` | pass | 8/8 | -n HammingWindowedSinc: phantom through a centred affine onto an oblique grid |
| `interpolation/LanczosWindowedSinc` | pass | 8/8 | -n LanczosWindowedSinc: phantom through a centred affine onto an oblique grid |
| `interpolation/WelchWindowedSinc` | pass | 8/8 | -n WelchWindowedSinc: phantom through a centred affine onto an oblique grid |
| `interpolation/BlackmanWindowedSinc` | pass | 8/8 | -n BlackmanWindowedSinc: phantom through a centred affine onto an oblique grid |
| `interpolation/labels-NearestNeighbor` | pass | 8/8 | -n NearestNeighbor -u uchar: label image through a centred affine onto an oblique grid |
| `interpolation/labels-MultiLabel` | pass | 8/8 | -n MultiLabel -u uchar: label image through a centred affine onto an oblique grid |
| `interpolation/labels-MultiLabel[0.8]` | pass | 8/8 | -n MultiLabel[0.8] -u uchar: label image through a centred affine onto an oblique grid |
| `interpolation/labels-GenericLabel` | pass | 8/8 | -n GenericLabel -u uchar: label image through a centred affine onto an oblique grid |
| `transform/affine-centered.mat` | pass | 8/8 | -t affine-centered.mat (linear interpolation onto an oblique grid) |
| `transform/affine-centered.txt` | pass | 8/8 | -t affine-centered.txt (linear interpolation onto an oblique grid) |
| `transform/affine-float.mat` | pass | 8/8 | -t affine-float.mat (linear interpolation onto an oblique grid) |
| `transform/euler-centered.mat` | pass | 8/8 | -t euler-centered.mat (linear interpolation onto an oblique grid) |
| `transform/euler-zyx.txt` | pass | 8/8 | -t euler-zyx.txt (linear interpolation onto an oblique grid) |
| `transform/similarity.mat` | pass | 8/8 | -t similarity.mat (linear interpolation onto an oblique grid) |
| `transform/versor-rigid.txt` | pass | 8/8 | -t versor-rigid.txt (linear interpolation onto an oblique grid) |
| `transform/translation.txt` | pass | 8/8 | -t translation.txt (linear interpolation onto an oblique grid) |
| `transform/warp-lps-vector.nii.gz` | pass | 8/8 | -t warp-lps-vector.nii.gz (linear interpolation onto an oblique grid) |
| `transform/warp-ras-dispvect.nii.gz` | pass | 8/8 | -t warp-ras-dispvect.nii.gz (linear interpolation onto an oblique grid) |
| `transform/composite-affine-warp.h5` | pass | 8/8 | -t composite-affine-warp.h5 (linear interpolation onto an oblique grid) |
| `transform/inverse-affine-centered.mat` | pass | 8/8 | -t [affine-centered.mat,1]: the inverse |
| `transform/inverse-affine-centered.txt` | pass | 8/8 | -t [affine-centered.txt,1]: the inverse |
| `transform/inverse-affine-float.mat` | pass | 8/8 | -t [affine-float.mat,1]: the inverse |
| `transform/inverse-euler-centered.mat` | pass | 8/8 | -t [euler-centered.mat,1]: the inverse |
| `transform/inverse-euler-zyx.txt` | pass | 8/8 | -t [euler-zyx.txt,1]: the inverse |
| `transform/inverse-similarity.mat` | pass | 8/8 | -t [similarity.mat,1]: the inverse |
| `transform/inverse-versor-rigid.txt` | pass | 8/8 | -t [versor-rigid.txt,1]: the inverse |
| `transform/inverse-translation.txt` | pass | 8/8 | -t [translation.txt,1]: the inverse |
| `transform/chain-warp-then-affine` | pass | 8/8 | -t warp -t affine: the usual registration output order |
| `transform/chain-three-linear` | pass | 8/8 | -t affine -t [euler,1] -t translation: order and inversion within a chain |
| `transform/chain-composite-then-inverse-affine` | pass | 8/8 | -t composite.h5 -t [affine,1]: a composite file inside a chain |
| `transform/chain-identity-keyword` | pass | 8/8 | -t identity: ANTs' keyword |
| `transform/chain-none` | pass | 8/8 | no -t at all: identity |
| `transform/chain-larmorx-written-h5` | pass | 8/8 | the composite rewritten by lx.transforms.write: ANTs must read larmorx's .h5 |
| `transform/chain-h5-itk-linear` | pass | 8/8 | -t linear.h5: an affine ITK wrote (-o Linear[...]) |
| `transform/chain-h5-itk-linear-inverse` | pass | 8/8 | -t [linear.h5,1]: the inverse of an affine ITK wrote |
| `transform/chain-h5-itk-linear-float` | pass | 8/8 | -t linear-float.h5: float parameters (ITK's --float 1 -o Linear[...]) |
| `transform/chain-h5-itk-types` | pass | 8/8 | -t composite.h5: six transform types in one composite ITK wrote |
| `transform/chain-h5-itk-types-inverse` | pass | 8/8 | -t [composite.h5,1]: the inverse of a composite of six linear transforms |
| `transform/chain-h5-itk-dense` | pass | 8/8 | -t composite.h5: nine affines ITK wrote (a dense group: fractal heap, v2 B-tree) |
| `transform/chain-h5-itk-warp-float` | pass | 8/8 | -t composite.h5: a field and an affine in float (ITK's --float 1 output) |
| `transform/chain-h5-larmorx-dense` | pass | 8/8 | the nine-affine composite rewritten by lx.transforms.write (dense) |
| `bspline/text` | pass | 8/8 | -t bspline.txt: a BSplineTransform_double_3_3 in ITK's text format |
| `bspline/matlab` | pass | 8/8 | -t bspline.mat: the same in ITK's MATLAB format |
| `bspline/hdf5` | pass | 8/8 | -t bspline.h5: the same in HDF5 |
| `bspline/float-class` | pass | 8/8 | -t a BSplineTransform_float_3_3 (float coefficients) |
| `bspline/composite-hdf5` | pass | 8/8 | -t composite.h5: an affine and a B-spline transform in one HDF5 composite (-a 1) |
| `bspline/chain-affine` | pass | 8/8 | -t bspline -t affine: the affine first, then the B-spline transform |
| `bspline/chain-warp` | pass | 8/8 | -t warp -t bspline: the B-spline transform first, then the displacement field |
| `bspline/chain-inverse-affine` | pass | 8/8 | -t [affine,1] -t bspline: an inverted affine after the B-spline transform |
| `bspline/nearest` | pass | 8/8 | -n NearestNeighbor through the B-spline transform |
| `bspline/bspline-interpolation` | pass | 8/8 | -n BSpline through the B-spline transform |
| `bspline/lanczos` | pass | 8/8 | -n LanczosWindowedSinc through the B-spline transform |
| `bspline/time-series` | pass | 8/8 | -e 3: each volume of a 4D series through the B-spline transform |
| `bspline/labels-genericlabel` | pass | 8/8 | -n GenericLabel -u uchar: a label image through the B-spline transform |
| `geometry/oblique-to-axial` | pass | 8/8 | oblique anisotropic input onto an axis-aligned grid |
| `geometry/oblique-to-axial-lanczos` | pass | 8/8 | oblique anisotropic input, Lanczos |
| `geometry/scaled-int16-las` | pass | 8/8 | int16 LAS image with scl_slope/scl_inter (ITK rescales through float32) |
| `geometry/scaled-int16-las-bspline` | pass | 8/8 | scaled int16 LAS image, B-spline |
| `geometry/qform-only-int8` | pass | 8/8 | int8 image with only a qform |
| `geometry/single-slice` | pass | 8/8 | single-slice input onto a single-slice grid |
| `geometry/single-slice-nearest` | pass | 8/8 | single-slice input, nearest neighbour |
| `geometry/ties-nearest` | pass | 8/8 | nearest neighbour where every output voxel is a tie between input voxels |
| `geometry/ties-linear` | pass | 8/8 | linear interpolation on the half-voxel grid |
| `geometry/ties-genericlabel` | pass | 8/8 | GenericLabel ties on the half-voxel grid |
| `geometry/ties-multilabel` | pass | 8/8 | MultiLabel on the half-voxel grid |
| `geometry/outside-default` | pass | 8/8 | wide field of view: voxels outside the input get -f 7.5 |
| `geometry/outside-negative-default` | pass | 8/8 | negative default value -f -3 (parsed as a value, not a flag) |
| `output/-u-char` | pass | 8/8 | -u char: output pixel type (integers truncate toward zero) |
| `output/-u-uchar` | pass | 8/8 | -u uchar: output pixel type (integers truncate toward zero) |
| `output/-u-short` | pass | 8/8 | -u short: output pixel type (integers truncate toward zero) |
| `output/-u-int` | pass | 8/8 | -u int: output pixel type (integers truncate toward zero) |
| `output/-u-float` | pass | 8/8 | -u float: output pixel type (integers truncate toward zero) |
| `output/-u-double` | pass | 8/8 | -u double: output pixel type (integers truncate toward zero) |
| `output/-u-default` | pass | 8/8 | -u default: output pixel type (integers truncate toward zero) |
| `output/float-Linear` | pass | 8/8 | --float 1 with Linear: ANTs' single-precision pipeline |
| `output/float-LanczosWindowedSinc` | pass | 8/8 | --float 1 with LanczosWindowedSinc: ANTs' single-precision pipeline |
| `time-series/Linear` | pass | 8/8 | -e 3 with Linear: each volume of a 4D series |
| `time-series/LanczosWindowedSinc` | pass | 8/8 | -e 3 with LanczosWindowedSinc: each volume of a 4D series |
| `time-series/BSpline` | pass | 8/8 | -e 3 with BSpline: each volume of a 4D series |
| `time-series/time-index` | pass | 8/8 | -e 3 --time-index 2: one volume of the series, written as 3D |
| `time-series/named-type` | pass | 8/8 | -e time-series (the name instead of the number) |
| `errors/4d-as-scalar` | both-error | 1/1 | a 4D image with -e 0 |
| `errors/invert-field` | both-error | 1/1 | inverting a displacement field |
| `errors/invert-bspline` | both-error | 1/1 | inverting a B-spline transform: it has no inverse |
| `errors/invert-bspline-composite` | both-error | 1/1 | inverting a composite that holds a B-spline transform |
| `errors/missing-transform` | both-error | 1/1 | a transform file that does not exist |
| `errors/unknown-interpolator` | both-error | 1/1 | -n Cubic |
| `fmriprep/boldref-to-T1w-lanczos` | pass | 8/8 | boldref → T1w through fMRIPrep's ITK text affine, Lanczos |
| `fmriprep/T1w-to-MNI-linear` | pass | 8/8 | T1w → MNI152NLin2009cAsym 2 mm through fMRIPrep's .h5 composite (affine + warp) |
| `fmriprep/T1w-to-MNI-lanczos` | pass | 8/8 | T1w → MNI through the .h5 composite, Lanczos |
| `fmriprep/GM-probseg-to-MNI` | pass | 8/8 | GM probability map → MNI through the .h5 composite, Gaussian |
| `fmriprep/aseg-to-boldref` | pass | 8/8 | aseg segmentation → boldref grid, GenericLabel -u short |
| `fmriprep/mask-to-MNI-multilabel` | pass | 8/8 | brain mask → MNI through the .h5 composite, MultiLabel -u uchar |
| `fmriprep/bold-series-to-T1w` | pass | 8/8 | the 4D preprocessed BOLD series → T1w, -e 3 Lanczos (fMRIPrep's classic BOLD resampling) |
| `float/interpolation/Linear` | pass | 8/8 | --float 1: -n Linear: phantom through a centred affine onto an oblique grid |
| `float/interpolation/NearestNeighbor` | pass | 8/8 | --float 1: -n NearestNeighbor: phantom through a centred affine onto an oblique grid |
| `float/interpolation/BSpline` | pass | 8/8 | --float 1: -n BSpline: phantom through a centred affine onto an oblique grid |
| `float/interpolation/BSpline[0]` | pass | 8/8 | --float 1: -n BSpline[0]: phantom through a centred affine onto an oblique grid |
| `float/interpolation/BSpline[1]` | pass | 8/8 | --float 1: -n BSpline[1]: phantom through a centred affine onto an oblique grid |
| `float/interpolation/BSpline[2]` | pass | 8/8 | --float 1: -n BSpline[2]: phantom through a centred affine onto an oblique grid |
| `float/interpolation/BSpline[4]` | pass | 8/8 | --float 1: -n BSpline[4]: phantom through a centred affine onto an oblique grid |
| `float/interpolation/BSpline[5]` | pass | 8/8 | --float 1: -n BSpline[5]: phantom through a centred affine onto an oblique grid |
| `float/interpolation/Gaussian` | pass | 8/8 | --float 1: -n Gaussian: phantom through a centred affine onto an oblique grid |
| `float/interpolation/Gaussian[1.5,2]` | pass | 8/8 | --float 1: -n Gaussian[1.5,2]: phantom through a centred affine onto an oblique grid |
| `float/interpolation/Gaussian[1x2x3]` | pass | 8/8 | --float 1: -n Gaussian[1x2x3]: phantom through a centred affine onto an oblique grid |
| `float/interpolation/CosineWindowedSinc` | pass | 8/8 | --float 1: -n CosineWindowedSinc: phantom through a centred affine onto an oblique grid |
| `float/interpolation/HammingWindowedSinc` | pass | 8/8 | --float 1: -n HammingWindowedSinc: phantom through a centred affine onto an oblique grid |
| `float/interpolation/LanczosWindowedSinc` | pass | 8/8 | --float 1: -n LanczosWindowedSinc: phantom through a centred affine onto an oblique grid |
| `float/interpolation/WelchWindowedSinc` | pass | 8/8 | --float 1: -n WelchWindowedSinc: phantom through a centred affine onto an oblique grid |
| `float/interpolation/BlackmanWindowedSinc` | pass | 8/8 | --float 1: -n BlackmanWindowedSinc: phantom through a centred affine onto an oblique grid |
| `float/interpolation/labels-NearestNeighbor` | pass | 8/8 | --float 1: -n NearestNeighbor -u uchar: label image through a centred affine onto an oblique grid |
| `float/interpolation/labels-MultiLabel` | pass | 8/8 | --float 1: -n MultiLabel -u uchar: label image through a centred affine onto an oblique grid |
| `float/interpolation/labels-MultiLabel[0.8]` | pass | 8/8 | --float 1: -n MultiLabel[0.8] -u uchar: label image through a centred affine onto an oblique grid |
| `float/interpolation/labels-GenericLabel` | pass | 8/8 | --float 1: -n GenericLabel -u uchar: label image through a centred affine onto an oblique grid |
| `float/transform/affine-centered.mat` | pass | 8/8 | --float 1: -t affine-centered.mat (linear interpolation onto an oblique grid) |
| `float/transform/affine-centered.txt` | pass | 8/8 | --float 1: -t affine-centered.txt (linear interpolation onto an oblique grid) |
| `float/transform/affine-float.mat` | pass | 8/8 | --float 1: -t affine-float.mat (linear interpolation onto an oblique grid) |
| `float/transform/euler-centered.mat` | pass | 8/8 | --float 1: -t euler-centered.mat (linear interpolation onto an oblique grid) |
| `float/transform/euler-zyx.txt` | pass | 8/8 | --float 1: -t euler-zyx.txt (linear interpolation onto an oblique grid) |
| `float/transform/similarity.mat` | pass | 8/8 | --float 1: -t similarity.mat (linear interpolation onto an oblique grid) |
| `float/transform/versor-rigid.txt` | pass | 8/8 | --float 1: -t versor-rigid.txt (linear interpolation onto an oblique grid) |
| `float/transform/translation.txt` | pass | 8/8 | --float 1: -t translation.txt (linear interpolation onto an oblique grid) |
| `float/transform/warp-lps-vector.nii.gz` | pass | 8/8 | --float 1: -t warp-lps-vector.nii.gz (linear interpolation onto an oblique grid) |
| `float/transform/warp-ras-dispvect.nii.gz` | pass | 8/8 | --float 1: -t warp-ras-dispvect.nii.gz (linear interpolation onto an oblique grid) |
| `float/transform/composite-affine-warp.h5` | pass | 8/8 | --float 1: -t composite-affine-warp.h5 (linear interpolation onto an oblique grid) |
| `float/transform/inverse-affine-centered.mat` | pass | 8/8 | --float 1: -t [affine-centered.mat,1]: the inverse |
| `float/transform/inverse-affine-centered.txt` | pass | 8/8 | --float 1: -t [affine-centered.txt,1]: the inverse |
| `float/transform/inverse-affine-float.mat` | pass | 8/8 | --float 1: -t [affine-float.mat,1]: the inverse |
| `float/transform/inverse-euler-centered.mat` | pass | 8/8 | --float 1: -t [euler-centered.mat,1]: the inverse |
| `float/transform/inverse-euler-zyx.txt` | pass | 8/8 | --float 1: -t [euler-zyx.txt,1]: the inverse |
| `float/transform/inverse-similarity.mat` | pass | 8/8 | --float 1: -t [similarity.mat,1]: the inverse |
| `float/transform/inverse-versor-rigid.txt` | pass | 8/8 | --float 1: -t [versor-rigid.txt,1]: the inverse |
| `float/transform/inverse-translation.txt` | pass | 8/8 | --float 1: -t [translation.txt,1]: the inverse |
| `float/transform/chain-warp-then-affine` | pass | 8/8 | --float 1: -t warp -t affine: the usual registration output order |
| `float/transform/chain-three-linear` | pass | 8/8 | --float 1: -t affine -t [euler,1] -t translation: order and inversion within a chain |
| `float/transform/chain-composite-then-inverse-affine` | pass | 8/8 | --float 1: -t composite.h5 -t [affine,1]: a composite file inside a chain |
| `float/transform/chain-identity-keyword` | pass | 8/8 | --float 1: -t identity: ANTs' keyword |
| `float/transform/chain-none` | pass | 8/8 | --float 1: no -t at all: identity |
| `float/transform/chain-larmorx-written-h5` | pass | 8/8 | --float 1: the composite rewritten by lx.transforms.write: ANTs must read larmorx's .h5 |
| `float/transform/chain-h5-itk-linear` | pass | 8/8 | --float 1: -t linear.h5: an affine ITK wrote (-o Linear[...]) |
| `float/transform/chain-h5-itk-linear-inverse` | pass | 8/8 | --float 1: -t [linear.h5,1]: the inverse of an affine ITK wrote |
| `float/transform/chain-h5-itk-linear-float` | pass | 8/8 | --float 1: -t linear-float.h5: float parameters (ITK's --float 1 -o Linear[...]) |
| `float/transform/chain-h5-itk-types` | pass | 8/8 | --float 1: -t composite.h5: six transform types in one composite ITK wrote |
| `float/transform/chain-h5-itk-types-inverse` | pass | 8/8 | --float 1: -t [composite.h5,1]: the inverse of a composite of six linear transforms |
| `float/transform/chain-h5-itk-dense` | pass | 8/8 | --float 1: -t composite.h5: nine affines ITK wrote (a dense group: fractal heap, v2 B-tree) |
| `float/transform/chain-h5-itk-warp-float` | pass | 8/8 | --float 1: -t composite.h5: a field and an affine in float (ITK's --float 1 output) |
| `float/transform/chain-h5-larmorx-dense` | pass | 8/8 | --float 1: the nine-affine composite rewritten by lx.transforms.write (dense) |
| `float/bspline/text` | pass | 8/8 | --float 1: -t bspline.txt: a BSplineTransform_double_3_3 in ITK's text format |
| `float/bspline/matlab` | pass | 8/8 | --float 1: -t bspline.mat: the same in ITK's MATLAB format |
| `float/bspline/hdf5` | pass | 8/8 | --float 1: -t bspline.h5: the same in HDF5 |
| `float/bspline/float-class` | pass | 8/8 | --float 1: -t a BSplineTransform_float_3_3 (float coefficients) |
| `float/bspline/composite-hdf5` | pass | 8/8 | --float 1: -t composite.h5: an affine and a B-spline transform in one HDF5 composite (-a 1) |
| `float/bspline/chain-affine` | pass | 8/8 | --float 1: -t bspline -t affine: the affine first, then the B-spline transform |
| `float/bspline/chain-warp` | pass | 8/8 | --float 1: -t warp -t bspline: the B-spline transform first, then the displacement field |
| `float/bspline/chain-inverse-affine` | pass | 8/8 | --float 1: -t [affine,1] -t bspline: an inverted affine after the B-spline transform |
| `float/bspline/nearest` | pass | 8/8 | --float 1: -n NearestNeighbor through the B-spline transform |
| `float/bspline/bspline-interpolation` | pass | 8/8 | --float 1: -n BSpline through the B-spline transform |
| `float/bspline/lanczos` | pass | 8/8 | --float 1: -n LanczosWindowedSinc through the B-spline transform |
| `float/bspline/time-series` | pass | 8/8 | --float 1: -e 3: each volume of a 4D series through the B-spline transform |
| `float/bspline/labels-genericlabel` | pass | 8/8 | --float 1: -n GenericLabel -u uchar: a label image through the B-spline transform |
| `float/geometry/oblique-to-axial` | pass | 8/8 | --float 1: oblique anisotropic input onto an axis-aligned grid |
| `float/geometry/oblique-to-axial-lanczos` | pass | 8/8 | --float 1: oblique anisotropic input, Lanczos |
| `float/geometry/scaled-int16-las` | pass | 8/8 | --float 1: int16 LAS image with scl_slope/scl_inter (ITK rescales through float32) |
| `float/geometry/scaled-int16-las-bspline` | pass | 8/8 | --float 1: scaled int16 LAS image, B-spline |
| `float/geometry/qform-only-int8` | pass | 8/8 | --float 1: int8 image with only a qform |
| `float/geometry/single-slice` | pass | 8/8 | --float 1: single-slice input onto a single-slice grid |
| `float/geometry/single-slice-nearest` | pass | 8/8 | --float 1: single-slice input, nearest neighbour |
| `float/geometry/ties-nearest` | pass | 8/8 | --float 1: nearest neighbour where every output voxel is a tie between input voxels |
| `float/geometry/ties-linear` | pass | 8/8 | --float 1: linear interpolation on the half-voxel grid |
| `float/geometry/ties-genericlabel` | pass | 8/8 | --float 1: GenericLabel ties on the half-voxel grid |
| `float/geometry/ties-multilabel` | pass | 8/8 | --float 1: MultiLabel on the half-voxel grid |
| `float/geometry/outside-default` | pass | 8/8 | --float 1: wide field of view: voxels outside the input get -f 7.5 |
| `float/geometry/outside-negative-default` | pass | 8/8 | --float 1: negative default value -f -3 (parsed as a value, not a flag) |
| `float/output/-u-char` | pass | 8/8 | --float 1: -u char: output pixel type (integers truncate toward zero) |
| `float/output/-u-uchar` | pass | 8/8 | --float 1: -u uchar: output pixel type (integers truncate toward zero) |
| `float/output/-u-short` | pass | 8/8 | --float 1: -u short: output pixel type (integers truncate toward zero) |
| `float/output/-u-int` | pass | 8/8 | --float 1: -u int: output pixel type (integers truncate toward zero) |
| `float/output/-u-float` | pass | 8/8 | --float 1: -u float: output pixel type (integers truncate toward zero) |
| `float/output/-u-double` | pass | 8/8 | --float 1: -u double: output pixel type (integers truncate toward zero) |
| `float/output/-u-default` | pass | 8/8 | --float 1: -u default: output pixel type (integers truncate toward zero) |
| `float/time-series/Linear` | pass | 8/8 | --float 1: -e 3 with Linear: each volume of a 4D series |
| `float/time-series/LanczosWindowedSinc` | pass | 8/8 | --float 1: -e 3 with LanczosWindowedSinc: each volume of a 4D series |
| `float/time-series/BSpline` | pass | 8/8 | --float 1: -e 3 with BSpline: each volume of a 4D series |
| `float/time-series/time-index` | pass | 8/8 | --float 1: -e 3 --time-index 2: one volume of the series, written as 3D |
| `float/time-series/named-type` | pass | 8/8 | --float 1: -e time-series (the name instead of the number) |
| `float/errors/4d-as-scalar` | both-error | 1/1 | --float 1: a 4D image with -e 0 |
| `float/errors/invert-field` | both-error | 1/1 | --float 1: inverting a displacement field |
| `float/errors/invert-bspline` | both-error | 1/1 | --float 1: inverting a B-spline transform: it has no inverse |
| `float/errors/invert-bspline-composite` | both-error | 1/1 | --float 1: inverting a composite that holds a B-spline transform |
| `float/errors/missing-transform` | both-error | 1/1 | --float 1: a transform file that does not exist |
| `float/errors/unknown-interpolator` | both-error | 1/1 | --float 1: -n Cubic |
| `float/fmriprep/boldref-to-T1w-lanczos` | pass | 8/8 | --float 1: boldref → T1w through fMRIPrep's ITK text affine, Lanczos |
| `float/fmriprep/T1w-to-MNI-linear` | pass | 8/8 | --float 1: T1w → MNI152NLin2009cAsym 2 mm through fMRIPrep's .h5 composite (affine + warp) |
| `float/fmriprep/T1w-to-MNI-lanczos` | pass | 8/8 | --float 1: T1w → MNI through the .h5 composite, Lanczos |
| `float/fmriprep/GM-probseg-to-MNI` | pass | 8/8 | --float 1: GM probability map → MNI through the .h5 composite, Gaussian |
| `float/fmriprep/aseg-to-boldref` | pass | 8/8 | --float 1: aseg segmentation → boldref grid, GenericLabel -u short |
| `float/fmriprep/mask-to-MNI-multilabel` | pass | 8/8 | --float 1: brain mask → MNI through the .h5 composite, MultiLabel -u uchar |
| `float/fmriprep/bold-series-to-T1w` | pass | 8/8 | --float 1: the 4D preprocessed BOLD series → T1w, -e 3 Lanczos (fMRIPrep's classic BOLD resampling) |
| `float/parse/text-transform` | pass | 8/8 | --float 1: a text affine whose numbers round differently read as float (strtof) and as double then cast |
| `float/parse/default-value` | pass | 8/8 | --float 1 -f 0.1000000052154064178466796874999999999999: the default value read as float (strtof), not as double then c… |
| `transform-output/linear/text` | pass | 3/3 | -o Linear[x.txt]: an Euler transform after a centred affine, collapsed |
| `transform-output/linear/matlab-inverse` | pass | 3/3 | -o Linear[x.mat,1]: collapsed, then inverted (centre 0) |
| `transform-output/linear/hdf5` | pass | 4/4 | -o Linear[x.h5]: Euler, an inverted versor, a translation |
| `transform-output/linear/every-class` | pass | 3/3 | -o Linear[x.txt]: an inverted similarity, a versor, an inverted translation, an Euler with a centre and the identity ke… |
| `transform-output/linear/no-transforms` | pass | 3/3 | -o Linear[x.txt] without -t: the identity ANTs adds |
| `transform-output/linear/with-image` | pass | 3/3 | -o Linear[x.txt] with -i and -r: the image is read (ANTs resamples it and discards the result) |
| `transform-output/linear/float-text` | pass | 3/3 | --float 1 -o Linear[x.txt]: an inverted Euler and a float affine, in single precision |
| `transform-output/linear/float-matlab-inverse` | pass | 3/3 | --float 1 -o Linear[x.mat,1]: float parameters and fixed parameters in the MATLAB file |
| `transform-output/linear/float-hdf5` | pass | 4/4 | --float 1 -o Linear[x.h5]: float parameters in HDF5 |
| `transform-output/linear/fmriprep` | pass | 3/3 | -o Linear[x.txt]: fMRIPrep's BOLD-to-T1w affine (ds000005) after its inverse: the identity, up to rounding |
| `transform-output/composite/text-inverses` | pass | 3/3 | -o CompositeTransform[x.txt]: inverted Euler, translation and similarity (as MatrixOffsetTransformBase, TranslationTran… |
| `transform-output/composite/matlab` | pass | 3/3 | -o CompositeTransform[x.mat]: one CompositeTransform variable, its components' parameters from the last to the first |
| `transform-output/composite/matlab-one` | pass | 3/3 | -o CompositeTransform[x.mat] of one transform: its own parameters |
| `transform-output/composite/hdf5-nested` | pass | 4/4 | -o CompositeTransform[x.h5]: an .h5 composite (affine and field) and an inverted Euler |
| `transform-output/composite/hdf5-field` | pass | 4/4 | -o CompositeTransform[x.h5]: an inverted affine, a NIfTI displacement field, an inverted versor |
| `transform-output/composite/float-text` | pass | 3/3 | --float 1 -o CompositeTransform[x.txt]: float classes, an inverted versor |
| `transform-output/composite/float-hdf5` | pass | 4/4 | --float 1 -o CompositeTransform[x.h5]: the field read in float |
| `transform-output/composite/float-matlab` | pass | 3/3 | --float 1 -o CompositeTransform[x.mat] |
| `transform-output/composite/no-transforms` | pass | 3/3 | -o CompositeTransform[x.txt] without -t |
| `transform-output/composite/bspline-text` | pass | 3/3 | -o CompositeTransform[x.txt]: a B-spline transform after a centred affine |
| `transform-output/composite/bspline-matlab` | pass | 3/3 | -o CompositeTransform[x.mat]: a B-spline transform read from MATLAB |
| `transform-output/composite/bspline-hdf5` | pass | 4/4 | -o CompositeTransform[x.h5]: an affine and B-spline composite and an inverted Euler |
| `transform-output/composite/bspline-float` | pass | 4/4 | --float 1 -o CompositeTransform[x.h5]: a double B-spline transform read in float and a float one |
| `transform-output/composite/fmriprep` | pass | 4/4 | -o CompositeTransform[x.h5]: fMRIPrep's T1w-to-MNI composite (ds000005) after its BOLD-to-T1w affine |
| `transform-output/field/nifti` | pass | 4/4 | -o DisplacementField[x.nii.gz]: a NIfTI field after a centred affine (pointwise) |
| `transform-output/field/legacy-form` | pass | 4/4 | -o [x.nii.gz,1]: a linear chain (scan lines interpolated) |
| `transform-output/field/hdf5-linear` | pass | 4/4 | -o DisplacementField[x.h5]: a DisplacementFieldTransform file |
| `transform-output/field/hdf5-field` | pass | 4/4 | -o DisplacementField[x.h5]: a RAS displacement field (NIFTI_INTENT_DISPVECT) on a grid of exact ties |
| `transform-output/field/float-linear` | pass | 4/4 | --float 1 -o DisplacementField[x.nii.gz]: float transforms on double points |
| `transform-output/field/float-composite` | pass | 4/4 | --float 1 -o DisplacementField[x.nii]: an .h5 composite with a field, uncompressed NIfTI |
| `transform-output/field/bspline` | pass | 4/4 | -o DisplacementField[x.nii.gz]: an affine and B-spline composite (pointwise) |
| `transform-output/field/bspline-float` | pass | 4/4 | --float 1 -o DisplacementField[x.nii.gz]: a B-spline transform in float |
| `transform-output/field/no-transforms` | pass | 4/4 | -o DisplacementField[x.nii.gz] without -t: zero vectors |
| `transform-output/field/fmriprep` | pass | 4/4 | -o DisplacementField[x.nii.gz]: fMRIPrep's T1w-to-MNI composite (ds000005) on its 2 mm MNI grid |
| `transform-output/errors/linear-no-parameter` | both-error | 1/1 | -o Linear without a file name |
| `transform-output/errors/composite-no-parameter` | both-error | 1/1 | -o CompositeTransform without a file name |
| `transform-output/errors/linear-with-field` | both-error | 1/1 | -o Linear[...] of a chain with a displacement field: not linear |
| `transform-output/errors/linear-with-bspline` | both-error | 1/1 | -o Linear[...] of a chain with a B-spline transform: not linear |
| `transform-output/errors/inverted-bspline` | both-error | 1/1 | -o CompositeTransform[...] -t [bspline,1]: a B-spline transform has no inverse |
| `transform-output/errors/field-no-reference` | both-error | 1/1 | -o DisplacementField[...] without -r |
| `transform-output/errors/image-no-input` | both-error | 1/1 | -o [x.nii.gz,0] without -i: an image output needs an input |
| `transform-output/errors/inverted-field` | both-error | 1/1 | -o CompositeTransform[...] -t [field,1]: a displacement field has no inverse |
| `transform-output/errors/unknown-extension` | expected-divergence | 1/1 | -o CompositeTransform[x.foo]: no transform writer for the extension |
| `transform-output/errors/linear-input-no-reference` | expected-divergence | 1/1 | -o Linear[...] with -i and without -r |
| `transform-output/errors/gaussian-no-input` | expected-divergence | 1/1 | -o Linear[...] -n Gaussian without -i |
| `transform-output/errors/identity-transform-file` | expected-divergence | 1/1 | -o Linear[...] of an IdentityTransform read from a file |
| `transform-output/dimension-2/linear.mat` | pass | 3/3 | -d 2 -o Linear[x.mat,1] |
| `transform-output/dimension-2/linear.h5` | pass | 4/4 | -d 2 -o Linear[x.h5] --float 1 |
| `transform-output/dimension-2/composite.mat` | pass | 3/3 | -d 2 -o CompositeTransform[x.mat] |
| `transform-output/dimension-2/composite.h5` | pass | 4/4 | -d 2 -o CompositeTransform[x.h5] of a field and an affine |
| `transform-output/dimension-2/field.nii.gz` | pass | 4/4 | -d 2 -o DisplacementField[x.nii.gz] of a field and an affine |
| `transform-output/dimension-2/field-linear.nii.gz` | pass | 4/4 | -d 2 -o [x.nii.gz,1] of an affine, --float 1 |
| `transform-output/dimension-2/field.h5` | pass | 4/4 | -d 2 -o DisplacementField[x.h5] |
| `transform-output/dimension-2/field.hdf5` | pass | 4/4 | -d 2 -o DisplacementField[x.hdf5] --float 1 |
| `transform-output/dimension-2/no-transforms.mat` | pass | 3/3 | -d 2 -o CompositeTransform[x.mat] without -t |
| `transform-output/dimension-4/linear.mat` | pass | 3/3 | -d 4 -o Linear[x.mat,1] |
| `transform-output/dimension-4/linear.h5` | pass | 4/4 | -d 4 -o Linear[x.h5] --float 1 |
| `transform-output/dimension-4/composite.mat` | pass | 3/3 | -d 4 -o CompositeTransform[x.mat] |
| `transform-output/dimension-4/composite.h5` | pass | 4/4 | -d 4 -o CompositeTransform[x.h5] of a field and an affine |
| `transform-output/dimension-4/field.nii.gz` | pass | 4/4 | -d 4 -o DisplacementField[x.nii.gz] of a field and an affine |
| `transform-output/dimension-4/field-linear.nii.gz` | pass | 4/4 | -d 4 -o [x.nii.gz,1] of an affine, --float 1 |
| `transform-output/dimension-4/field.h5` | pass | 4/4 | -d 4 -o DisplacementField[x.h5] |
| `transform-output/dimension-4/field.hdf5` | pass | 4/4 | -d 4 -o DisplacementField[x.hdf5] --float 1 |
| `transform-output/dimension-4/no-transforms.mat` | pass | 3/3 | -d 4 -o CompositeTransform[x.mat] without -t |
| `kinds/vectors/index` | pass | 10/10 | -e vector through an affine: vectors in index space, turned from the image's axes to the reference's and by the affine'… |
| `kinds/vectors/physical-inverse` | pass | 10/10 | -e physical-vector through an inverted affine |
| `kinds/vectors/chain` | pass | 10/10 | -e physical-vector through a displacement field and an affine (its approximate inverse Jacobian at each voxel; ANTS-187… |
| `kinds/vectors/chain-float` | pass | 10/10 | --float 1: the same chain, a default value and nearest-neighbour interpolation |
| `kinds/vectors/two-rotations` | pass | 13/13 | two rotations that do not commute (ANTS-187): larmorx's default against ANTs through the same chain collapsed to one tr… |
| `kinds/vectors/short` | pass | 10/10 | -u short: the vectors cast |
| `kinds/vectors/scaled` | pass | 10/10 | a vector image with a scale in its header (ITK-121: ITK scales the first third of its values) |
| `kinds/vectors/scaled-int16` | both-error | 1/1 | the same in int16 (ITK-121: ITK corrupts its memory and aborts; larmorx's default reads it) |
| `kinds/vectors/scaled-field` | pass | 10/10 | a displacement field with a scale in its header as a transform (ITK-121) |
| `kinds/vectors/inverted-scale` | pass | 12/12 | a rotation and an inverted ScaleTransform (ITK-122: its matrix stays the identity in ITK) |
| `kinds/tensors/affine` | pass | 12/12 | -e tensor through an affine: interpolated as logarithms, turned by the preservation of the principal direction; -f give… |
| `kinds/tensors/chain` | pass | 12/12 | through a displacement field and an affine (ITK-120: the rotations' order), no background value |
| `kinds/tensors/chain-float` | pass | 12/12 | --float 1: the same chain |
| `kinds/tensors/two-rotations` | pass | 13/13 | two rotations that do not commute (ITK-120): larmorx's default against ANTs through the same chain collapsed to one tra… |
| `kinds/tensors/zeros` | pass | 12/12 | background tensors on an oblique grid: the signs of their zeros are the direction's (random testing, 2026-12-24) |
| `kinds/scalar/permuted` | pass | 10/10 | two permuted grids: the zeros of the output's direction keep the input's signs (random testing, 2026-12-24) |
| `kinds/tensors/output-type` | pass | 12/12 | -u float, which ANTs ignores for tensors (ANTS-189) |
| `kinds/tensors/matrices` | pass | 12/12 | a file of nine values per voxel: the upper triangle of each 3 x 3 matrix |
| `kinds/tensors/inverted-scale` | pass | 12/12 | an inverted ScaleTransform (ITK-122) |
| `kinds/series/verbose` | pass | 10/10 | -e time-series: every volume, listed with --verbose 1 |
| `kinds/series/one-volume` | pass | 10/10 | --time-index 2: one volume of the series |
| `kinds/series/three-dimensional` | pass | 10/10 | -e 3 of a 3D file: a series of one volume |
| `kinds/series/index-of-a-scalar` | both-error | 1/1 | --time-index without -e 3 is not used: a 4D file is refused as a scalar image |
| `kinds/series/index-beyond` | both-error | 1/1 | --time-index beyond the series |
| `kinds/channels/five` | pass | 10/10 | -e multichannel: five channels |
| `kinds/channels/one` | pass | 10/10 | -e 4 of a scalar image: written as a scalar image |
| `kinds/channels/tensors` | pass | 10/10 | -e 4 of a tensor image: ITK's order of its six elements, written as a vector |
| `kinds/channels/int-float` | pass | 10/10 | --float 1 -u int |
| `kinds/five-dimensional/sub-bricks` | pass | 10/10 | -e five-dimensional: AFNI's sub-bricks along the fifth axis |
| `kinds/five-dimensional/two-axes` | pass | 10/10 | three volumes along the fourth axis too (ANTS-188: ANTs keeps the last) |
| `kinds/other/scalar-as-vectors` | pass | 10/10 | a scalar image read as vectors; larmorx's default refuses |
| `kinds/other/channels-as-vectors` | pass | 10/10 | five channels read as 3-component vectors; larmorx's default refuses |
| `kinds/other/series-as-channels` | pass | 10/10 | a series read as channels: its first volume; larmorx's default refuses |
| `kinds/other/vectors-as-series` | pass | 10/10 | a vector image read as a series: gray values (ITK-124); larmorx's default refuses |
| `kinds/other/channels-as-series` | pass | 10/10 | five channels read as a series (ITK-124); larmorx's default refuses |
| `kinds/other/five-as-series` | pass | 10/10 | a five-dimensional image read as a series: its first 4D block; larmorx's default refuses |
| `kinds/other/channels-as-tensors` | both-error | 1/1 | five channels read as tensors: no conversion (ANTs crashes) |
| `kinds/other/vectors-as-scalar` | both-error | 1/1 | a vector image without -e |
| `kinds/other/reference-4d` | pass | 10/10 | a 4D reference: its first volume's grid (ITK-02: with the identity direction) |
| `dimension-2/interpolation/Linear` | pass | 10/10 | -d 2 -n Linear through an affine |
| `dimension-2/interpolation/NearestNeighbor` | pass | 10/10 | -d 2 -n NearestNeighbor through an affine |
| `dimension-2/interpolation/BSpline` | pass | 10/10 | -d 2 -n BSpline through an affine |
| `dimension-2/interpolation/BSpline[2]` | pass | 10/10 | -d 2 -n BSpline[2] through an affine |
| `dimension-2/interpolation/BSpline[5]` | pass | 10/10 | -d 2 -n BSpline[5] through an affine |
| `dimension-2/interpolation/Gaussian` | pass | 12/12 | -d 2 -n Gaussian through an affine |
| `dimension-2/interpolation/Gaussian[1.5,2]` | pass | 12/12 | -d 2 -n Gaussian[1.5,2] through an affine |
| `dimension-2/interpolation/LanczosWindowedSinc` | pass | 12/12 | -d 2 -n LanczosWindowedSinc through an affine |
| `dimension-2/interpolation/CosineWindowedSinc` | pass | 12/12 | -d 2 -n CosineWindowedSinc through an affine |
| `dimension-2/interpolation/HammingWindowedSinc` | pass | 12/12 | -d 2 -n HammingWindowedSinc through an affine |
| `dimension-2/interpolation/WelchWindowedSinc` | pass | 12/12 | -d 2 -n WelchWindowedSinc through an affine |
| `dimension-2/interpolation/BlackmanWindowedSinc` | pass | 12/12 | -d 2 -n BlackmanWindowedSinc through an affine |
| `dimension-2/interpolation/GenericLabel` | pass | 10/10 | -d 2 -n GenericLabel -u uchar: labels |
| `dimension-2/interpolation/MultiLabel` | pass | 10/10 | -d 2 -n MultiLabel -u uchar: labels |
| `dimension-2/interpolation/MultiLabel[0.8]` | pass | 10/10 | -d 2 -n MultiLabel[0.8] -u uchar: labels |
| `dimension-2/chain` | pass | 10/10 | -d 2: a displacement field and an affine |
| `dimension-2/chain-float` | pass | 10/10 | -d 2 --float 1: the same chain, B-spline interpolation |
| `dimension-2/identity` | pass | 10/10 | -d 2 without -t |
| `dimension-2/inverse` | pass | 10/10 | -d 2: an inverted affine, -u short |
| `dimension-2/inverted-field` | both-error | 1/1 | -d 2: a displacement field has no inverse |
| `dimension-2/vectors` | pass | 10/10 | -d 2 -e vector through a chain (ANTS-187) |
| `dimension-2/physical-vectors-float` | pass | 10/10 | -d 2 -e physical-vector --float 1 |
| `dimension-2/channels` | pass | 10/10 | -d 2 -e multichannel |
| `dimension-4/interpolation/Linear` | pass | 10/10 | -d 4 -n Linear through an affine |
| `dimension-4/interpolation/NearestNeighbor` | pass | 10/10 | -d 4 -n NearestNeighbor through an affine |
| `dimension-4/interpolation/BSpline` | pass | 10/10 | -d 4 -n BSpline through an affine |
| `dimension-4/interpolation/BSpline[2]` | pass | 10/10 | -d 4 -n BSpline[2] through an affine |
| `dimension-4/interpolation/BSpline[5]` | pass | 10/10 | -d 4 -n BSpline[5] through an affine |
| `dimension-4/interpolation/Gaussian` | pass | 12/12 | -d 4 -n Gaussian through an affine |
| `dimension-4/interpolation/Gaussian[1.5,2]` | pass | 12/12 | -d 4 -n Gaussian[1.5,2] through an affine |
| `dimension-4/interpolation/LanczosWindowedSinc` | pass | 12/12 | -d 4 -n LanczosWindowedSinc through an affine |
| `dimension-4/interpolation/CosineWindowedSinc` | pass | 12/12 | -d 4 -n CosineWindowedSinc through an affine |
| `dimension-4/interpolation/HammingWindowedSinc` | pass | 12/12 | -d 4 -n HammingWindowedSinc through an affine |
| `dimension-4/interpolation/WelchWindowedSinc` | pass | 12/12 | -d 4 -n WelchWindowedSinc through an affine |
| `dimension-4/interpolation/BlackmanWindowedSinc` | pass | 12/12 | -d 4 -n BlackmanWindowedSinc through an affine |
| `dimension-4/interpolation/GenericLabel` | pass | 10/10 | -d 4 -n GenericLabel -u uchar: labels |
| `dimension-4/interpolation/MultiLabel` | pass | 10/10 | -d 4 -n MultiLabel -u uchar: labels |
| `dimension-4/interpolation/MultiLabel[0.8]` | pass | 10/10 | -d 4 -n MultiLabel[0.8] -u uchar: labels |
| `dimension-4/chain` | pass | 10/10 | -d 4: a displacement field and an affine |
| `dimension-4/chain-float` | pass | 10/10 | -d 4 --float 1: the same chain, B-spline interpolation |
| `dimension-4/identity` | pass | 10/10 | -d 4 without -t |
| `dimension-4/inverse` | pass | 10/10 | -d 4: an inverted affine, -u short |
| `dimension-4/inverted-field` | both-error | 1/1 | -d 4: a displacement field has no inverse |
| `dimension-4/vectors` | pass | 10/10 | -d 4 -e vector through a chain (ANTS-187) |
| `dimension-4/physical-vectors-float` | pass | 10/10 | -d 4 -e physical-vector --float 1 |
| `dimension-4/channels` | pass | 10/10 | -d 4 -e multichannel |
| `dimension-2/series` | pass | 10/10 | -d 2 -e 3: 2D images along a third axis |
| `dimension-2/index-beyond` | both-error | 1/1 | -d 2 --time-index beyond the series (ANTS-192: ANTs checks other memory, then throws) |
| `dimension-2/five-dimensional` | both-error | 1/1 | -d 2 -e 5 (ANTS-188: ANTs crashes; larmorx's default resamples every sub-brick) |
| `dimension-4/five-dimensional` | both-error | 1/1 | -d 4 -e 5 (ANTS-188: ANTs crashes) |
| `dimension-2/tensors` | both-error | 1/1 | -d 2 -e tensor: not implemented in ANTs |
| `dimension-4/tensor` | pass | 3/3 | -d 4 -e tensor: not implemented in ANTs, which ends with exit status 0 (ANTS-191) |
| `dimension-4/time-series` | pass | 3/3 | -d 4 -e time-series: not implemented in ANTs, which ends with exit status 0 (ANTS-191) |
| `dimension-5` | both-error | 1/1 | -d 5 |
| `dimension-2/three-dimensional-transform` | both-error | 1/1 | a 3D transform file with -d 2 |
| `dimension-3/two-dimensional-image` | both-error | 1/1 | a 2D image with -d 3 |
| `dimension-3/two-dimensional-reference` | pass | 10/10 | a 2D reference with -d 3: one slice |
| `classes/Affine-2/apply` | pass | 10/10 | -t AffineTransform, -d 2 |
| `classes/Affine-2/inverse` | pass | 10/10 | -t [AffineTransform,1], -d 2, --float 1 |
| `classes/Affine-2/written` | pass | 4/4 | -o CompositeTransform[...] of AffineTransform and its inverse, -d 2: the classes and parameters ITK writes |
| `classes/Affine-2/collapsed` | pass | 4/4 | -o Linear[...] of an inverted AffineTransform, -d 2 |
| `classes/MatrixOffset-2/apply` | pass | 10/10 | -t MatrixOffsetTransformBase, -d 2 |
| `classes/MatrixOffset-2/inverse` | pass | 10/10 | -t [MatrixOffsetTransformBase,1], -d 2, --float 1 |
| `classes/MatrixOffset-2/written` | pass | 4/4 | -o CompositeTransform[...] of MatrixOffsetTransformBase and its inverse, -d 2: the classes and parameters ITK writes |
| `classes/MatrixOffset-2/collapsed` | pass | 4/4 | -o Linear[...] of an inverted MatrixOffsetTransformBase, -d 2 |
| `classes/Scale-2/apply` | pass | 10/10 | -t ScaleTransform, -d 2 |
| `classes/Scale-2/inverse` | pass | 10/10 | -t [ScaleTransform,1], -d 2, --float 1 |
| `classes/Scale-2/written` | pass | 4/4 | -o CompositeTransform[...] of ScaleTransform and its inverse, -d 2: the classes and parameters ITK writes |
| `classes/Scale-2/collapsed` | pass | 4/4 | -o Linear[...] of an inverted ScaleTransform, -d 2 (ITK-122: the identity) |
| `classes/Translation-2/apply` | pass | 10/10 | -t TranslationTransform, -d 2 |
| `classes/Translation-2/inverse` | pass | 10/10 | -t [TranslationTransform,1], -d 2, --float 1 |
| `classes/Translation-2/written` | pass | 4/4 | -o CompositeTransform[...] of TranslationTransform and its inverse, -d 2: the classes and parameters ITK writes |
| `classes/Translation-2/collapsed` | pass | 4/4 | -o Linear[...] of an inverted TranslationTransform, -d 2 |
| `classes/Identity-2/apply` | pass | 10/10 | -t IdentityTransform, -d 2 |
| `classes/Identity-2/inverse` | pass | 10/10 | -t [IdentityTransform,1], -d 2, --float 1 |
| `classes/Identity-2/written` | pass | 4/4 | -o CompositeTransform[...] of IdentityTransform and its inverse, -d 2: the classes and parameters ITK writes |
| `classes/Affine-3/apply` | pass | 10/10 | -t AffineTransform, -d 3 |
| `classes/Affine-3/inverse` | pass | 10/10 | -t [AffineTransform,1], -d 3, --float 1 |
| `classes/Affine-3/written` | pass | 4/4 | -o CompositeTransform[...] of AffineTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/Affine-3/collapsed` | pass | 4/4 | -o Linear[...] of an inverted AffineTransform, -d 3 |
| `classes/MatrixOffset-3/apply` | pass | 10/10 | -t MatrixOffsetTransformBase, -d 3 |
| `classes/MatrixOffset-3/inverse` | pass | 10/10 | -t [MatrixOffsetTransformBase,1], -d 3, --float 1 |
| `classes/MatrixOffset-3/written` | pass | 4/4 | -o CompositeTransform[...] of MatrixOffsetTransformBase and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/MatrixOffset-3/collapsed` | pass | 4/4 | -o Linear[...] of an inverted MatrixOffsetTransformBase, -d 3 |
| `classes/Scale-3/apply` | pass | 10/10 | -t ScaleTransform, -d 3 |
| `classes/Scale-3/inverse` | pass | 10/10 | -t [ScaleTransform,1], -d 3, --float 1 |
| `classes/Scale-3/written` | pass | 4/4 | -o CompositeTransform[...] of ScaleTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/Scale-3/collapsed` | pass | 4/4 | -o Linear[...] of an inverted ScaleTransform, -d 3 (ITK-122: the identity) |
| `classes/Translation-3/apply` | pass | 10/10 | -t TranslationTransform, -d 3 |
| `classes/Translation-3/inverse` | pass | 10/10 | -t [TranslationTransform,1], -d 3, --float 1 |
| `classes/Translation-3/written` | pass | 4/4 | -o CompositeTransform[...] of TranslationTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/Translation-3/collapsed` | pass | 4/4 | -o Linear[...] of an inverted TranslationTransform, -d 3 |
| `classes/Identity-3/apply` | pass | 10/10 | -t IdentityTransform, -d 3 |
| `classes/Identity-3/inverse` | pass | 10/10 | -t [IdentityTransform,1], -d 3, --float 1 |
| `classes/Identity-3/written` | pass | 4/4 | -o CompositeTransform[...] of IdentityTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/Affine-4/apply` | pass | 10/10 | -t AffineTransform, -d 4 |
| `classes/Affine-4/inverse` | pass | 10/10 | -t [AffineTransform,1], -d 4, --float 1 |
| `classes/Affine-4/written` | pass | 4/4 | -o CompositeTransform[...] of AffineTransform and its inverse, -d 4: the classes and parameters ITK writes |
| `classes/Affine-4/collapsed` | pass | 4/4 | -o Linear[...] of an inverted AffineTransform, -d 4 |
| `classes/MatrixOffset-4/apply` | pass | 10/10 | -t MatrixOffsetTransformBase, -d 4 |
| `classes/MatrixOffset-4/inverse` | pass | 10/10 | -t [MatrixOffsetTransformBase,1], -d 4, --float 1 |
| `classes/MatrixOffset-4/written` | pass | 4/4 | -o CompositeTransform[...] of MatrixOffsetTransformBase and its inverse, -d 4: the classes and parameters ITK writes |
| `classes/MatrixOffset-4/collapsed` | pass | 4/4 | -o Linear[...] of an inverted MatrixOffsetTransformBase, -d 4 |
| `classes/Scale-4/apply` | pass | 10/10 | -t ScaleTransform, -d 4 |
| `classes/Scale-4/inverse` | pass | 10/10 | -t [ScaleTransform,1], -d 4, --float 1 |
| `classes/Scale-4/written` | pass | 4/4 | -o CompositeTransform[...] of ScaleTransform and its inverse, -d 4: the classes and parameters ITK writes |
| `classes/Scale-4/collapsed` | pass | 4/4 | -o Linear[...] of an inverted ScaleTransform, -d 4 (ITK-122: the identity) |
| `classes/Translation-4/apply` | pass | 10/10 | -t TranslationTransform, -d 4 |
| `classes/Translation-4/inverse` | pass | 10/10 | -t [TranslationTransform,1], -d 4, --float 1 |
| `classes/Translation-4/written` | pass | 4/4 | -o CompositeTransform[...] of TranslationTransform and its inverse, -d 4: the classes and parameters ITK writes |
| `classes/Translation-4/collapsed` | pass | 4/4 | -o Linear[...] of an inverted TranslationTransform, -d 4 |
| `classes/Identity-4/apply` | pass | 10/10 | -t IdentityTransform, -d 4 |
| `classes/Identity-4/inverse` | pass | 10/10 | -t [IdentityTransform,1], -d 4, --float 1 |
| `classes/Identity-4/written` | pass | 4/4 | -o CompositeTransform[...] of IdentityTransform and its inverse, -d 4: the classes and parameters ITK writes |
| `classes/CenteredAffine-2/apply` | pass | 10/10 | -t CenteredAffineTransform, -d 2 |
| `classes/CenteredAffine-2/inverse` | pass | 10/10 | -t [CenteredAffineTransform,1], -d 2, --float 1 |
| `classes/CenteredAffine-2/written` | pass | 4/4 | -o CompositeTransform[...] of CenteredAffineTransform and its inverse, -d 2: the classes and parameters ITK writes |
| `classes/CenteredAffine-2/collapsed` | pass | 4/4 | -o Linear[...] of an inverted CenteredAffineTransform, -d 2 |
| `classes/CenteredRigid2D-2/apply` | pass | 12/12 | -t CenteredRigid2DTransform, -d 2 |
| `classes/CenteredRigid2D-2/inverse` | pass | 12/12 | -t [CenteredRigid2DTransform,1], -d 2, --float 1 |
| `classes/CenteredRigid2D-2/written` | pass | 6/6 | -o CompositeTransform[...] of CenteredRigid2DTransform and its inverse, -d 2: the classes and parameters ITK writes |
| `classes/CenteredRigid2D-2/collapsed` | pass | 6/6 | -o Linear[...] of an inverted CenteredRigid2DTransform, -d 2 |
| `classes/CenteredSimilarity2D-2/apply` | pass | 12/12 | -t CenteredSimilarity2DTransform, -d 2 |
| `classes/CenteredSimilarity2D-2/inverse` | pass | 12/12 | -t [CenteredSimilarity2DTransform,1], -d 2, --float 1 |
| `classes/CenteredSimilarity2D-2/written` | pass | 6/6 | -o CompositeTransform[...] of CenteredSimilarity2DTransform and its inverse, -d 2: the classes and parameters ITK writes |
| `classes/CenteredSimilarity2D-2/collapsed` | pass | 6/6 | -o Linear[...] of an inverted CenteredSimilarity2DTransform, -d 2 |
| `classes/Euler2D-2/apply` | pass | 12/12 | -t Euler2DTransform, -d 2 |
| `classes/Euler2D-2/inverse` | pass | 12/12 | -t [Euler2DTransform,1], -d 2, --float 1 |
| `classes/Euler2D-2/written` | pass | 6/6 | -o CompositeTransform[...] of Euler2DTransform and its inverse, -d 2: the classes and parameters ITK writes |
| `classes/Euler2D-2/collapsed` | pass | 6/6 | -o Linear[...] of an inverted Euler2DTransform, -d 2 |
| `classes/Rigid2D-2/apply` | pass | 12/12 | -t Rigid2DTransform, -d 2 |
| `classes/Rigid2D-2/inverse` | pass | 12/12 | -t [Rigid2DTransform,1], -d 2, --float 1 |
| `classes/Rigid2D-2/written` | pass | 6/6 | -o CompositeTransform[...] of Rigid2DTransform and its inverse, -d 2: the classes and parameters ITK writes |
| `classes/Rigid2D-2/collapsed` | pass | 6/6 | -o Linear[...] of an inverted Rigid2DTransform, -d 2 |
| `classes/Similarity2D-2/apply` | pass | 12/12 | -t Similarity2DTransform, -d 2 |
| `classes/Similarity2D-2/inverse` | pass | 12/12 | -t [Similarity2DTransform,1], -d 2, --float 1 |
| `classes/Similarity2D-2/written` | pass | 6/6 | -o CompositeTransform[...] of Similarity2DTransform and its inverse, -d 2: the classes and parameters ITK writes |
| `classes/Similarity2D-2/collapsed` | pass | 6/6 | -o Linear[...] of an inverted Similarity2DTransform, -d 2 |
| `classes/CenteredAffine-3/apply` | pass | 10/10 | -t CenteredAffineTransform, -d 3 |
| `classes/CenteredAffine-3/inverse` | pass | 10/10 | -t [CenteredAffineTransform,1], -d 3, --float 1 |
| `classes/CenteredAffine-3/written` | pass | 4/4 | -o CompositeTransform[...] of CenteredAffineTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/CenteredAffine-3/collapsed` | pass | 4/4 | -o Linear[...] of an inverted CenteredAffineTransform, -d 3 |
| `classes/CenteredEuler3D-3/apply` | pass | 12/12 | -t CenteredEuler3DTransform, -d 3 |
| `classes/CenteredEuler3D-3/inverse` | pass | 12/12 | -t [CenteredEuler3DTransform,1], -d 3, --float 1 |
| `classes/CenteredEuler3D-3/written` | pass | 6/6 | -o CompositeTransform[...] of CenteredEuler3DTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/CenteredEuler3D-3/collapsed` | pass | 6/6 | -o Linear[...] of an inverted CenteredEuler3DTransform, -d 3 |
| `classes/CenteredEuler3D-zyx-3/apply` | pass | 12/12 | -t CenteredEuler3DTransform, -d 3 |
| `classes/CenteredEuler3D-zyx-3/inverse` | pass | 12/12 | -t [CenteredEuler3DTransform,1], -d 3, --float 1 |
| `classes/CenteredEuler3D-zyx-3/written` | pass | 6/6 | -o CompositeTransform[...] of CenteredEuler3DTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/CenteredEuler3D-zyx-3/collapsed` | pass | 6/6 | -o Linear[...] of an inverted CenteredEuler3DTransform, -d 3 |
| `classes/Euler3D-3/apply` | pass | 12/12 | -t Euler3DTransform, -d 3 |
| `classes/Euler3D-3/inverse` | pass | 12/12 | -t [Euler3DTransform,1], -d 3, --float 1 |
| `classes/Euler3D-3/written` | pass | 6/6 | -o CompositeTransform[...] of Euler3DTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/Euler3D-3/collapsed` | pass | 6/6 | -o Linear[...] of an inverted Euler3DTransform, -d 3 |
| `classes/Euler3D-zyx-3/apply` | pass | 12/12 | -t Euler3DTransform, -d 3 |
| `classes/Euler3D-zyx-3/inverse` | pass | 12/12 | -t [Euler3DTransform,1], -d 3, --float 1 |
| `classes/Euler3D-zyx-3/written` | pass | 6/6 | -o CompositeTransform[...] of Euler3DTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/Euler3D-zyx-3/collapsed` | pass | 6/6 | -o Linear[...] of an inverted Euler3DTransform, -d 3 |
| `classes/ComposeScaleSkewVersor3D-3/apply` | pass | 10/10 | -t ComposeScaleSkewVersor3DTransform, -d 3 |
| `classes/ComposeScaleSkewVersor3D-3/inverse` | pass | 10/10 | -t [ComposeScaleSkewVersor3DTransform,1], -d 3, --float 1 |
| `classes/ComposeScaleSkewVersor3D-3/written` | pass | 4/4 | -o CompositeTransform[...] of ComposeScaleSkewVersor3DTransform and its inverse, -d 3: the classes and parameters ITK w… |
| `classes/ComposeScaleSkewVersor3D-3/collapsed` | pass | 4/4 | -o Linear[...] of an inverted ComposeScaleSkewVersor3DTransform, -d 3 |
| `classes/FixedCenterOfRotationAffine-3/apply` | pass | 10/10 | -t FixedCenterOfRotationAffineTransform, -d 3 |
| `classes/FixedCenterOfRotationAffine-3/inverse` | pass | 10/10 | -t [FixedCenterOfRotationAffineTransform,1], -d 3, --float 1 |
| `classes/FixedCenterOfRotationAffine-3/written` | pass | 4/4 | -o CompositeTransform[...] of FixedCenterOfRotationAffineTransform and its inverse, -d 3: the classes and parameters IT… |
| `classes/FixedCenterOfRotationAffine-3/collapsed` | pass | 4/4 | -o Linear[...] of an inverted FixedCenterOfRotationAffineTransform, -d 3 |
| `classes/QuaternionRigid-3/apply` | pass | 10/10 | -t QuaternionRigidTransform, -d 3 |
| `classes/QuaternionRigid-3/inverse` | pass | 10/10 | -t [QuaternionRigidTransform,1], -d 3, --float 1 |
| `classes/QuaternionRigid-3/written` | pass | 4/4 | -o CompositeTransform[...] of QuaternionRigidTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/QuaternionRigid-3/collapsed` | pass | 4/4 | -o Linear[...] of an inverted QuaternionRigidTransform, -d 3 |
| `classes/Rigid3D-3` | both-error | 1/1 | -t Rigid3DTransform, -d 3: ITK cannot read the class it writes (ITK-123); larmorx's default can |
| `classes/ScalableAffine-3/apply` | pass | 10/10 | -t ScalableAffineTransform, -d 3 |
| `classes/ScalableAffine-3/inverse` | pass | 10/10 | -t [ScalableAffineTransform,1], -d 3, --float 1 |
| `classes/ScalableAffine-3/written` | pass | 4/4 | -o CompositeTransform[...] of ScalableAffineTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/ScalableAffine-3/collapsed` | pass | 4/4 | -o Linear[...] of an inverted ScalableAffineTransform, -d 3 |
| `classes/ScaleLogarithmic-3/apply` | pass | 12/12 | -t ScaleLogarithmicTransform, -d 3 |
| `classes/ScaleLogarithmic-3/inverse` | pass | 12/12 | -t [ScaleLogarithmicTransform,1], -d 3, --float 1 |
| `classes/ScaleLogarithmic-3/written` | pass | 6/6 | -o CompositeTransform[...] of ScaleLogarithmicTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/ScaleLogarithmic-3/collapsed` | pass | 6/6 | -o Linear[...] of an inverted ScaleLogarithmicTransform, -d 3 (ITK-122: the identity) |
| `classes/ScaleSkewVersor3D-3/apply` | pass | 10/10 | -t ScaleSkewVersor3DTransform, -d 3 |
| `classes/ScaleSkewVersor3D-3/inverse` | pass | 10/10 | -t [ScaleSkewVersor3DTransform,1], -d 3, --float 1 |
| `classes/ScaleSkewVersor3D-3/written` | pass | 4/4 | -o CompositeTransform[...] of ScaleSkewVersor3DTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/ScaleSkewVersor3D-3/collapsed` | pass | 4/4 | -o Linear[...] of an inverted ScaleSkewVersor3DTransform, -d 3 |
| `classes/ScaleVersor3D-3/apply` | pass | 10/10 | -t ScaleVersor3DTransform, -d 3 |
| `classes/ScaleVersor3D-3/inverse` | pass | 10/10 | -t [ScaleVersor3DTransform,1], -d 3, --float 1 |
| `classes/ScaleVersor3D-3/written` | pass | 4/4 | -o CompositeTransform[...] of ScaleVersor3DTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/ScaleVersor3D-3/collapsed` | pass | 4/4 | -o Linear[...] of an inverted ScaleVersor3DTransform, -d 3 |
| `classes/Similarity3D-3/apply` | pass | 10/10 | -t Similarity3DTransform, -d 3 |
| `classes/Similarity3D-3/inverse` | pass | 10/10 | -t [Similarity3DTransform,1], -d 3, --float 1 |
| `classes/Similarity3D-3/written` | pass | 4/4 | -o CompositeTransform[...] of Similarity3DTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/Similarity3D-3/collapsed` | pass | 4/4 | -o Linear[...] of an inverted Similarity3DTransform, -d 3 |
| `classes/VersorRigid3D-3/apply` | pass | 10/10 | -t VersorRigid3DTransform, -d 3 |
| `classes/VersorRigid3D-3/inverse` | pass | 10/10 | -t [VersorRigid3DTransform,1], -d 3, --float 1 |
| `classes/VersorRigid3D-3/written` | pass | 4/4 | -o CompositeTransform[...] of VersorRigid3DTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/VersorRigid3D-3/collapsed` | pass | 4/4 | -o Linear[...] of an inverted VersorRigid3DTransform, -d 3 |
| `classes/Versor-3/apply` | pass | 10/10 | -t VersorTransform, -d 3 |
| `classes/Versor-3/inverse` | pass | 10/10 | -t [VersorTransform,1], -d 3, --float 1 |
| `classes/Versor-3/written` | pass | 4/4 | -o CompositeTransform[...] of VersorTransform and its inverse, -d 3: the classes and parameters ITK writes |
| `classes/Versor-3/collapsed` | pass | 4/4 | -o Linear[...] of an inverted VersorTransform, -d 3 |
| `classes/AzimuthElevation-3` | expected-divergence | 2/2 | -t AzimuthElevationToCartesianTransform, -d 3: its geometry is not in the file |
| `initializers/centres-3` | pass | 10/10 | -t [fixed,moving,0]: the images' centres, -d 3 |
| `initializers/masses-3` | pass | 10/10 | -t [fixed,moving,1]: the centres of mass |
| `initializers/origins-3-float` | pass | 10/10 | -t [fixed,moving,2] --float 1: the origins |
| `initializers/chain-3` | pass | 4/4 | a chain of a file and two images, written as a composite |
| `initializers/centres-2` | pass | 10/10 | -d 2 |
| `initializers/centres-4` | pass | 10/10 | -d 4 |
| `initializers/vectors` | pass | 10/10 | a vector image as an initializer's (ITK-124: gray values) |
| `command-line/help` | pass | 3/3 | --help: ANTs' menu |
| `command-line/short-help` | pass | 3/3 | -h: the short menu |
| `command-line/no-arguments` | both-error | 1/1 | no argument: the menu, exit status 1 |
| `command-line/default-dimension` | pass | 10/10 | without -d: 3; -z changes nothing |
| `command-line/identity-keyword` | pass | 10/10 | -t identity and -t [identity,1] |
| `command-line/quiet` | pass | 10/10 | -e 0 and -v 0 |
| `command-line/physical-vector` | pass | 10/10 | -e physical-vector by its name |
| `command-line/multilabel-alpha` | pass | 12/12 | -n MultiLabel[sigma,alpha] in 2D: ANTs ignores alpha (ANTS-33) |
| `command-line/generic-label-linear` | pass | 10/10 | -n GenericLabel[Linear] in 2D |
| `command-line/no-output` | pass | 3/3 | without -o ANTs writes nothing and ends with exit status 0 (ANTS-193) |
| `command-line/exponent-default` | pass | 10/10 | -f 1e2 |
| `command-line/invalid-flag` | both-error | 1/1 | an option ANTs does not have |
| `command-line/unknown-type` | both-error | 1/1 | -e 7 |
| `command-line/dimension-text` | both-error | 1/1 | -d x: not a number |
| `command-line/default-text` | both-error | 1/1 | -f abc: not a number |
| `command-line/no-reference` | both-error | 1/1 | without -r |
| `command-line/no-input` | both-error | 1/1 | without -i |
| `command-line/no-input-bracket` | both-error | 1/1 | -o [file,0] without -i |
| `command-line/missing-input` | both-error | 1/1 | an input that does not exist |
| `command-line/missing-reference` | both-error | 1/1 | a reference that does not exist |
| `command-line/missing-transform` | both-error | 1/1 | a transform that does not exist |
| `command-line/missing-transform-2d` | both-error | 1/1 | a transform that does not exist, -d 2 |
| `command-line/missing-initializer` | both-error | 1/1 | an initializer's image that does not exist |
| `command-line/unknown-interpolator` | both-error | 1/1 | -n Bogus |
| `command-line/spline-order` | both-error | 1/1 | -n BSpline[7] |
| `command-line/linear-without-name` | both-error | 1/1 | -o Linear without a file |
| `command-line/field-without-name` | both-error | 1/1 | -o DisplacementField without a file |
| `command-line/linear-of-a-field` | both-error | 1/1 | -o Linear of a displacement field, -d 2 |
