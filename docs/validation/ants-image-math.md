# Parity: ImageMath

**All cases agree.** 771 cases on the `standard` tier: 676 pass, 95 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** `larmorx ants ImageMath` / `lx.ants.image_math` and the typed `lx.ants` wrappers (crates larmorx-ants, larmorx-image)
- **Reference:** ImageMath from ANTs v2.6.5 (fdce4d2f84) on ITK v5.4.5 (f51594ad88), x86_64-conda-linux-gnu-g++ (conda-forge gcc 14.3.0-20) 14.3.0, the binary built by `scripts/build_ants_oracle.sh`
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity ants-image-math --tier standard`
- **Original programs:** 785 runs: 708 from the oracle cache, 77 run (10 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Bit-identical: 612 of 618 passing cases** produce exactly the values ANTs writes; 618 of 618 also write exactly its header bytes.
Not bit-identical (each within its declared tolerance; the cause is in the case's reason): `arithmetic/^-image`, `arithmetic/^-scalar-2`, `arithmetic/^-scalar-0.37`, `grayscale-morphology/GD-signed-zeros`, `grayscale-morphology/GC-signed-zeros`, `dimensions/^-4d`.
Values not compared, as ANTs' depend on memory it never wrote (larmorx reproduces the rest: exit code, header, type, shape, affine): `fill-holes/hole-first-slice-0.5`, `comp-corr/still-voxels`.
- **D13 fix pass** (larmorx's default, `upstream_defects="fix"`; the comparison above runs `reproduce`): the corrections met
  - ANTS-04: 18 case(s) named it, 0 with changed values (largest difference 0), 18 with other changes (exit N -> N): `neighborhood-stats/unknown`, `correlation-update/one-image`, `majority-voting/one-image`, `extract-slice/beyond`, `extract-slice/negative`, `stack/other-grid`, `stack/other-direction`, `translate/one-number` …
  - ANTS-05: 4 case(s) named it, 0 with changed values (largest difference 0), 4 with other changes (exit N -> N; outputs not written): `arithmetic/operand-no-operand`, `arithmetic/operand-exponent-only`, `arithmetic/operand-lone-minus`, `arithmetic/operand-huge`
  - ANTS-06: 4 case(s) named it, 4 with changed values (largest difference 1.84e+19): `extract-contours/negative-values`, `extract-contours/int32-large`, `extract-contours/float-labels-known`, `extract-contours/float-labels-faces-known`
  - ANTS-07: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (exit N -> N; outputs not written): `series-mask/other-size`, `three-tissues/smaller-labels`
  - ANTS-08: 5 case(s) named it, 5 with changed values (largest difference 3.49e+11): `arithmetic//-image`, `arithmetic//-scalar--2`, `arithmetic/real-divide-T1w`, `dimensions//-2d`, `dimensions//-4d`
  - ANTS-09: 9 case(s) named it, 9 with changed values (largest difference 1.51e+07): `arithmetic/total-scalar`, `arithmetic/total-image`, `arithmetic/mean-scalar`, `arithmetic/mean-image`, `arithmetic/real-total-boldref`, `dimensions/total-2d`, `dimensions/total-4d`, `dimensions/mean-2d` …
  - ANTS-10: 3 case(s) named it, 0 with changed values (largest difference 0), 3 with other changes (exit N -> N; outputs not written): `arithmetic/vtotal`, `dimensions/vtotal-2d`, `dimensions/vtotal-4d`
  - ANTS-12: 1 case(s) named it, 1 with changed values (largest difference 11.1): `truncate/first-voxel-max`
  - ANTS-14: 2 case(s) named it, 2 with changed values (largest difference inf): `G/huge-variance`, `corrupt/large-variance`
  - ANTS-15: 3 case(s) named it, 0 with changed values (largest difference 0), 3 with other changes (exit N -> N; outputs not written): `G/no-sigma`, `G/wrong-length`, `G/trailing-x`
  - ANTS-16: 12 case(s) named it, 11 with changed values (largest difference 2.1e+04), 1 with other changes (exit N -> N; outputs written): `laplacian/phantom`, `laplacian/flag-ignored`, `laplacian/negative-sigma`, `laplacian/leading-point`, `laplacian/tiny`, `laplacian/constant`, `laplacian/outliers`, `laplacian/negative-pixdim` …
  - ANTS-164: 10 case(s) named it, 0 with changed values (largest difference 0), 10 with other changes (exit N -> N; stdout): `min-max-mean/head`, `min-max-mean/2d`, `min-max-mean/4d`, `min-max-mean/zeros`, `where/value`, `where/mask-tolerance`, `where/2d`, `where/4d` …
  - ANTS-165: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (exit N -> N): `set-or-get-pixel/outside`, `set-or-get-pixel/negative`
  - ANTS-167: 11 case(s) named it, 11 with changed values (largest difference 0.682): `p-value/dof-1`, `p-value/dof-2`, `p-value/dof-7`, `p-value/dof-19`, `p-value/dof-20`, `p-value/dof-21`, `p-value/dof-120`, `p-value/dof-100000` …
  - ANTS-168: 1 case(s) named it, 0 with changed values (largest difference 0): `majority-voting/fraction-nii`
  - ANTS-169: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (exit N -> N; outputs written): `average-labels/three`, `average-labels/2d`
  - ANTS-17: 8 case(s) named it, 8 with changed values (largest difference 2): `binary-morphology/ME-labels`, `binary-morphology/ME-value-2`, `binary-morphology/ME-fractional`, `binary-morphology/ME-dim2`, `binary-morphology/ME-labels-known`, `binary-morphology/ME-value-0.3-known`, `binary-morphology/MO-value-0`, `binary-morphology/MO-value-0-known`
  - ANTS-171: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs not written): `p-value/dof-0`
  - ANTS-172: 6 case(s) named it, 0 with changed values (largest difference 0), 6 with other changes (stdout; text of o.txt): `pearson/pair`, `pearson/masked`, `pearson/constant`, `pearson/larger-second`, `pearson/probability-maps`, `count-voxel-difference/mask`
  - ANTS-173: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (exit N -> N; outputs not written): `window/empty-window`, `window/reversed`
  - ANTS-174: 4 case(s) named it, 0 with changed values (largest difference 0), 4 with other changes (header qoffset_x, qoffset_y, qoffset_z, srow_x, srow_y, srow_z; header qoffset_z, srow_z; header quatern_d, qoffset_y, srow_x, srow_y): `simplified-header/oblique`, `simplified-header/45-degrees`, `simplified-header/sagittal`, `simplified-header/4d`
  - ANTS-175: 1 case(s) named it, 1 with changed values (largest difference 99.3): `shift-slices/negative`
  - ANTS-176: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs not written): `mresample/number`
  - ANTS-177: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs written): `image-to-file/no-mask`
  - ANTS-178: 1 case(s) named it, 1 with changed values (largest difference 180): `tile/different-sizes`
  - ANTS-179: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs not written): `project/unknown`
  - ANTS-180: 7 case(s) named it, 7 with changed values (largest difference 30.2): `series-subtraction/mean`, `average-over-dimension/axis-0`, `average-over-dimension/axis-1`, `average-over-dimension/axis-2`, `average-over-dimension/axis-3`, `average-over-dimension/3d-input`, `interpolation-subtraction/mean`
  - ANTS-181: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs not written): `series-assemble/smaller-second`
  - ANTS-182: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs not written): `pcasl/nothing`
  - ANTS-183: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs not written): `series-subset/none`
  - ANTS-184: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs written): `series-split/five`
  - ANTS-185: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (header quatern_d, qoffset_y, srow_x, srow_y): `simplified-header/45-degrees`
  - ANTS-186: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs written): `majority-voting/negative-label`
  - ANTS-19: 2 case(s) named it, 1 with changed values (largest difference 1): `fill-holes/param-0.99`, `fill-holes/hole-first-slice-0.5`
  - ANTS-194: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (outputs written): `series-matrix/two-dots`
  - ANTS-195: 1 case(s) named it, 1 with changed values (largest difference inf): `staple/gap`
  - ANTS-196: 7 case(s) named it, 0 with changed values (largest difference 0), 7 with other changes (text of o.csv): `series-leverage/k-1`, `series-leverage/k-2`, `series-leverage/k-4`, `series-leverage/k-5`, `series-leverage/k-40`, `series-leverage/flat`, `series-leverage/bold`
  - ANTS-197: 7 case(s) named it, 5 with changed values (largest difference 14.5), 2 with other changes (exit N -> N; outputs written): `interpolation-subtraction/linear`, `interpolation-subtraction/sinc`, `interpolation-subtraction/bspline`, `interpolation-subtraction/default`, `interpolation-subtraction/mean`, `interpolation-subtraction/odd`, `interpolation-subtraction/control-only`
  - ANTS-198: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (exit N -> N; outputs written): `interpolation-subtraction/odd`, `interpolation-subtraction/control-only`
  - ANTS-199: 7 case(s) named it, 0 with changed values (largest difference 0), 7 with other changes (exit N -> N; outputs written): `slice-timing/linear`, `slice-timing/bspline`, `slice-timing/bspline-5`, `slice-timing/sinc`, `slice-timing/sinc-7`, `slice-timing/default`, `slice-timing/too-long`
  - ANTS-20: 3 case(s) named it, 3 with changed values (largest difference 1): `largest-component/min-size-above-all`, `largest-component/empty`, `largest-component/min-size-negative`
  - ANTS-200: 6 case(s) named it, 6 with changed values (largest difference 0.000216): `perfusion/pasl/m0`, `perfusion/pasl/one-slice`, `perfusion/pcasl/m0`, `perfusion/pcasl/one-slice`, `perfusion/pasl/truth`, `perfusion/pcasl/truth`
  - ANTS-201: 9 case(s) named it, 9 with changed values (largest difference 0.000216): `perfusion/pasl/control-first`, `perfusion/pasl/m0`, `perfusion/pasl/one-slice`, `perfusion/pcasl/control-first`, `perfusion/pcasl/m0`, `perfusion/pcasl/one-slice`, `perfusion/pasl/odd`, `perfusion/pasl/truth` …
  - ANTS-202: 6 case(s) named it, 6 with changed values (largest difference inf): `perfusion/pasl/m0`, `perfusion/pasl/one-slice`, `perfusion/pcasl/m0`, `perfusion/pcasl/one-slice`, `transfer-ratio/whole`, `transfer-ratio/mask`
  - ANTS-203: 3 case(s) named it, 0 with changed values (largest difference 0), 3 with other changes (exit N -> N; outputs written): `pasl-quantify/defaults`, `pasl-quantify/parameters`, `pasl-quantify/truth`
  - ANTS-204: 2 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs written): `comp-corr/other-labels`, `comp-corr/still-voxels`
  - ANTS-205: 3 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (exit N -> N; outputs not written): `perfusion/pasl/parameter-list`, `pasl-quantify/unknown-parameter`, `interpolation-subtraction/unknown`
  - ANTS-206: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (text of o.txt): `label-stats/fractions`, `label-stats/aseg`
  - ANTS-207: 4 case(s) named it, 4 with changed values (largest difference 110): `label-thickness/3d`, `label-thickness/2d`, `label-thickness/4d`, `label-thickness/dseg`
  - ANTS-208: 3 case(s) named it, 3 with changed values (largest difference 4): `label-interfaces/remove-3d`, `label-interfaces/remove-2d`, `label-interfaces/remove-4d`
  - ANTS-209: 2 case(s) named it, 2 with changed values (largest difference 4): `correlation-voting/default-radius`, `correlation-voting/constant`
  - ANTS-210: 1 case(s) named it, 1 with changed values (largest difference 2): `cluster-threshold/27`
  - ANTS-211: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs written): `label-interfaces/enumerate`
  - ANTS-212: 3 case(s) named it, 3 with changed values (largest difference 2.98), 1 with other changes (header regular, datatype, pixdim, descrip, srow_x, srow_y, srow_z): `tissue-order/132`, `tissue-order/231`, `tissue-order/312`
  - ANTS-213: 5 case(s) named it, 0 with changed values (largest difference 0), 5 with other changes (text of o.csv): `roi-statistics/values`, `roi-statistics/few-names`, `roi-statistics/gap`, `roi-statistics/2d`, `roi-statistics/4d`
  - ANTS-22: 5 case(s) named it, 5 with changed values (largest difference inf), 5 with other changes (header dim): `pad-image/pad-fraction`, `pad-image/depad-fraction`, `pad-image/pad-fraction-known`, `pad-image/depad-fraction-known`, `pad-image/depad-to-one`
  - ANTS-23: 6 case(s) named it, 6 with changed values (largest difference 1.84e+19): `extract-contours/fractional`, `extract-contours/negative-values`, `extract-contours/int32-large`, `extract-contours/dim2`, `extract-contours/float-labels-known`, `extract-contours/float-labels-faces-known`
  - ITK-02: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (header quatern_b, quatern_c, quatern_d, srow_x, srow_y, srow_z): `arithmetic/dim3-of-4d`
  - ITK-118: 13 case(s) named it, 0 with changed values (largest difference 0), 13 with other changes (header qoffset_x, qoffset_y, qoffset_z, srow_x, srow_y, srow_z; header qoffset_x, qoffset_y, srow_x, srow_y; header qoffset_y, srow_y; header qoffset_z, srow_z; header toffset): `project/sum-0`, `project/maximum-0`, `project/minimum-0`, `project/sum-1`, `project/maximum-1`, `project/minimum-1`, `project/sum-2`, `project/maximum-2` …
  - ITK-119: 4 case(s) named it, 0 with changed values (largest difference 0), 4 with other changes (header quatern_b, quatern_c, quatern_d, srow_x, srow_y, srow_z; header quatern_d, srow_x, srow_y): `stack2/3d`, `stack2/different-sizes`, `stack2/4d`, `stack2/2d`
- **Corrections against a result known independently** (D13 correction: the known result): 69 of 69 cases give exactly it: `binary-morphology/ME-labels-known` (the eroded foreground: 0 of 16000 values differ from it); `binary-morphology/ME-value-0.3-known` (the eroded foreground: 0 of 16000 values differ from it); `binary-morphology/MO-value-0-known` (the opening of the zeros: 0 of 32768 values differ from it); `pad-image/pad-fraction-known` (2 voxel(s) on each side: 0 of 50688 values differ from it; origin off by 9.7e-07 mm); `pad-image/depad-fraction-known` (-2 voxel(s) on each side: 0 of 24192 values differ from it; origin off by 8.3e-07 mm); `extract-contours/float-labels-known` (the contours of the values: 0 of 7680 values differ from it); `extract-contours/float-labels-faces-known` (the contours of the values: 0 of 7680 values differ from it); `p-value/dof-1` (SciPy's p-values, 1 degrees of freedom: at most 3.0e-08 of its largest value away); `p-value/dof-2` (SciPy's p-values, 2 degrees of freedom: at most 3.2e-08 of its largest value away); `p-value/dof-7` (SciPy's p-values, 7 degrees of freedom: at most 3.0e-08 of its largest value away); `p-value/dof-19` (SciPy's p-values, 19 degrees of freedom: at most 3.4e-08 of its largest value away); `p-value/dof-20` (SciPy's p-values, 20 degrees of freedom: at most 3.1e-08 of its largest value away); `p-value/dof-21` (SciPy's p-values, 21 degrees of freedom: at most 3.1e-08 of its largest value away); `p-value/dof-120` (SciPy's p-values, 120 degrees of freedom: at most 5.8e-08 of its largest value away); `p-value/dof-100000` (SciPy's p-values, 100000 degrees of freedom: at most 2.1e-06 of its largest value away); `average-labels/three` (the share with label 1: at most 2.0e-08 of its largest value away); `project/sum-0` (the origin is 9.1e-07 mm from the middle of the projected axis); `project/maximum-0` (the origin is 9.1e-07 mm from the middle of the projected axis); `project/minimum-0` (the origin is 9.1e-07 mm from the middle of the projected axis); `project/sum-1` (the origin is 1.4e-06 mm from the middle of the projected axis); `project/maximum-1` (the origin is 1.4e-06 mm from the middle of the projected axis); `project/minimum-1` (the origin is 1.4e-06 mm from the middle of the projected axis); `project/sum-2` (the origin is 4.8e-07 mm from the middle of the projected axis); `project/maximum-2` (the origin is 4.8e-07 mm from the middle of the projected axis); `project/minimum-2` (the origin is 4.8e-07 mm from the middle of the projected axis); `shift-slices/negative` (NumPy's roll: 0 of 22400 values differ from it); `series-split/five` (the even and the odd volumes, each with twice the repetition time); `average-over-dimension/axis-0` (NumPy's mean along axis 0: at most 1.8e-07 of its largest value away); `average-over-dimension/axis-1` (NumPy's mean along axis 1: at most 2.0e-07 of its largest value away); `average-over-dimension/axis-2` (NumPy's mean along axis 2: at most 1.6e-07 of its largest value away); `average-over-dimension/axis-3` (NumPy's mean along axis 3: at most 1.2e-07 of its largest value away); `series-leverage/k-1` (the leverage with NumPy: max |diff| 5.5e-07 of the largest); `series-leverage/k-2` (the leverage with NumPy: max |diff| 5.5e-07 of the largest); `series-leverage/k-4` (the leverage with NumPy: max |diff| 5.5e-07 of the largest); `series-leverage/k-5` (the leverage with NumPy: max |diff| 5.5e-07 of the largest); `series-leverage/k-40` (the leverage with NumPy: max |diff| 5.5e-07 of the largest); `series-leverage/flat` (the leverage with NumPy: max |diff| 2.1e-07 of the largest); `perfusion/pasl/control-first` (the model with NumPy: max |diff| 3.5e-08 of the largest); `perfusion/pasl/m0` (the model with NumPy: max |diff| 4.9e-08 of the largest); `perfusion/pasl/one-slice` (the model with NumPy: max |diff| 3.0e-08 of the largest); `perfusion/pcasl/control-first` (the model with NumPy: max |diff| 3.4e-08 of the largest); `perfusion/pcasl/m0` (the model with NumPy: max |diff| 4.6e-08 of the largest); `perfusion/pcasl/one-slice` (the model with NumPy: max |diff| 4.7e-08 of the largest); `perfusion/pasl/odd` (the model with NumPy: max |diff| 3.1e-08 of the largest); `pasl-quantify/defaults` (NumPy: max |diff| 4.0e-08 of the largest); `pasl-quantify/parameters` (NumPy: max |diff| 5.0e-08 of the largest); `perfusion/pasl/truth` (a flow of 20 to 80 ml/100 g/min found with an error of 1.69 (the noise alone gives 1.76) and a mean +0.033 beside it; ANTs' flow is 13 times the true one); `perfusion/pcasl/truth` (a flow of 20 to 80 ml/100 g/min found with an error of 0.95 (the noise alone gives 0.97) and a mean +0.043 beside it; ANTs' flow is -0.33 times the true one); `pasl-quantify/truth` (a flow of 20 to 80 ml/100 g/min found with an error of 3.10 (the noise alone gives 3.30) and a mean -0.026 beside it); `interpolation-subtraction/linear` (linear interpolation with NumPy: max |diff| 3.6e-06 of the largest); `interpolation-subtraction/odd` (linear interpolation with NumPy: max |diff| 3.6e-06 of the largest); `slice-timing/linear` (at most 0.869 beside the courses' true values of 90 to 110 (before: 6.2)); `slice-timing/bspline` (at most 0.0172 beside the courses' true values of 90 to 110 (before: 6.2)); `slice-timing/bspline-5` (at most 0.047 beside the courses' true values of 90 to 110 (before: 6.2)); `slice-timing/sinc` (at most 0.374 beside the courses' true values of 90 to 110 (before: 6.2)); `slice-timing/sinc-7` (at most 0.361 beside the courses' true values of 90 to 110 (before: 6.2)); `label-thickness/3d` (NumPy: max |diff| 2.1e-08 of the largest); `label-thickness/2d` (NumPy: max |diff| 4.1e-08 of the largest); `label-thickness/4d` (NumPy: max |diff| 2.6e-08 of the largest); `label-interfaces/remove-3d` (NumPy: max |diff| 0.0e+00 of the largest); `label-interfaces/remove-2d` (NumPy: max |diff| 0.0e+00 of the largest); `label-interfaces/remove-4d` (NumPy: max |diff| 0.0e+00 of the largest); `correlation-voting/three` (0 voxels differ from NumPy's correlations); `tissue-order/123` (the labels and the three posteriors: [True, True, True, True]); `tissue-order/132` (the labels and the three posteriors: [True, True, True, True]); `tissue-order/213` (the labels and the three posteriors: [True, True, True, True]); `tissue-order/321` (the labels and the three posteriors: [True, True, True, True]); `tissue-order/231` (the labels and the three posteriors: [True, True, True, True]); `tissue-order/312` (the labels and the three posteriors: [True, True, True, True])

| Category | Cases | Pass | Both error | Expected divergence | Bit-identical | Most values differing |
|---|---|---|---|---|---|---|
| G | 15 | 15 | 0 | 0 | 15 | 0 |
| arithmetic | 58 | 58 | 0 | 0 | 55 | 35 |
| average-labels | 3 | 1 | 2 | 0 | 0 | – |
| average-over-dimension | 8 | 5 | 3 | 0 | 5 | 0 |
| binary-morphology | 41 | 40 | 1 | 0 | 40 | 0 |
| byte | 8 | 8 | 0 | 0 | 8 | 0 |
| center | 5 | 5 | 0 | 0 | 5 | 0 |
| cluster-threshold | 6 | 6 | 0 | 0 | 6 | 0 |
| comp-corr | 6 | 4 | 2 | 0 | 3 | 0 |
| coordinates | 3 | 3 | 0 | 0 | 3 | 0 |
| correlation-update | 8 | 7 | 1 | 0 | 7 | 0 |
| correlation-voting | 5 | 5 | 0 | 0 | 5 | 0 |
| corrupt | 6 | 6 | 0 | 0 | 6 | 0 |
| count-voxel-difference | 5 | 4 | 1 | 0 | 0 | – |
| danielsson | 13 | 13 | 0 | 0 | 13 | 0 |
| dimensions | 36 | 36 | 0 | 0 | 35 | 14 |
| dispatch | 11 | 2 | 9 | 0 | 1 | 0 |
| extract-contours | 12 | 11 | 1 | 0 | 11 | 0 |
| extract-slice | 11 | 8 | 3 | 0 | 8 | 0 |
| fill-holes | 17 | 17 | 0 | 0 | 16 | 0 |
| finite | 4 | 4 | 0 | 0 | 4 | 0 |
| flatten | 6 | 6 | 0 | 0 | 6 | 0 |
| grad | 9 | 8 | 1 | 0 | 8 | 0 |
| grayscale-morphology | 30 | 30 | 0 | 0 | 28 | 832 |
| histogram-match | 10 | 10 | 0 | 0 | 10 | 0 |
| image-to-file | 5 | 4 | 1 | 0 | 0 | – |
| interpolation-subtraction | 8 | 6 | 2 | 0 | 6 | 0 |
| label-interfaces | 4 | 3 | 1 | 0 | 3 | 0 |
| label-overlap | 8 | 7 | 1 | 0 | 7 | 0 |
| label-stats | 7 | 7 | 0 | 0 | 0 | – |
| label-surface | 4 | 4 | 0 | 0 | 4 | 0 |
| label-thickness | 4 | 4 | 0 | 0 | 4 | 0 |
| laplacian | 20 | 18 | 2 | 0 | 18 | 0 |
| largest-component | 16 | 15 | 1 | 0 | 15 | 0 |
| majority-voting | 9 | 7 | 2 | 0 | 7 | 0 |
| make-image | 4 | 3 | 1 | 0 | 3 | 0 |
| maurer | 13 | 13 | 0 | 0 | 13 | 0 |
| min-max-mean | 4 | 3 | 1 | 0 | 0 | – |
| most-likely | 7 | 6 | 1 | 0 | 6 | 0 |
| mresample | 5 | 5 | 0 | 0 | 5 | 0 |
| neighborhood-stats | 25 | 23 | 2 | 0 | 23 | 0 |
| normalize | 11 | 11 | 0 | 0 | 11 | 0 |
| nvols | 1 | 1 | 0 | 0 | 0 | – |
| p-value | 12 | 12 | 0 | 0 | 12 | 0 |
| pad-image | 19 | 16 | 3 | 0 | 16 | 0 |
| pasl-quantify | 4 | 0 | 4 | 0 | 0 | – |
| pcasl | 1 | 1 | 0 | 0 | 0 | – |
| pearson | 9 | 9 | 0 | 0 | 0 | – |
| perfusion | 12 | 10 | 2 | 0 | 10 | 0 |
| project | 15 | 14 | 1 | 0 | 13 | 0 |
| pure-tissue | 5 | 5 | 0 | 0 | 5 | 0 |
| replace-voxel-value | 5 | 4 | 1 | 0 | 4 | 0 |
| replicate | 6 | 3 | 3 | 0 | 3 | 0 |
| rescale | 10 | 8 | 2 | 0 | 8 | 0 |
| roi-statistics | 8 | 7 | 1 | 0 | 0 | – |
| series-assemble | 5 | 3 | 2 | 0 | 3 | 0 |
| series-disassemble | 2 | 2 | 0 | 0 | 2 | 0 |
| series-leverage | 8 | 7 | 1 | 0 | 0 | – |
| series-mask | 4 | 3 | 1 | 0 | 3 | 0 |
| series-matrix | 5 | 2 | 3 | 0 | 0 | – |
| series-split | 1 | 0 | 1 | 0 | 0 | – |
| series-subset | 3 | 3 | 0 | 0 | 2 | 0 |
| series-subtraction | 4 | 3 | 1 | 0 | 3 | 0 |
| set-or-get-pixel | 9 | 6 | 3 | 0 | 5 | 0 |
| set-time-spacing | 6 | 4 | 2 | 0 | 4 | 0 |
| shift-slices | 6 | 6 | 0 | 0 | 6 | 0 |
| sigmoid | 7 | 7 | 0 | 0 | 7 | 0 |
| simplified-header | 6 | 6 | 0 | 0 | 6 | 0 |
| slice-timing | 7 | 0 | 7 | 0 | 0 | – |
| stack | 6 | 4 | 2 | 0 | 4 | 0 |
| stack2 | 5 | 4 | 1 | 0 | 4 | 0 |
| staple | 5 | 4 | 1 | 0 | 4 | 0 |
| three-tissues | 5 | 2 | 3 | 0 | 0 | – |
| threshold-at-mean | 6 | 5 | 1 | 0 | 5 | 0 |
| tile | 5 | 3 | 2 | 0 | 3 | 0 |
| tissue-order | 8 | 7 | 1 | 0 | 7 | 0 |
| transfer-ratio | 3 | 2 | 1 | 0 | 2 | 0 |
| translate | 8 | 6 | 2 | 0 | 6 | 0 |
| tri-planar | 6 | 6 | 0 | 0 | 6 | 0 |
| truncate | 21 | 20 | 1 | 0 | 20 | 0 |
| unsharp | 8 | 6 | 2 | 0 | 6 | 0 |
| vector-to-image | 3 | 3 | 0 | 0 | 3 | 0 |
| where | 4 | 4 | 0 | 0 | 0 | – |
| window | 8 | 7 | 1 | 0 | 7 | 0 |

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
| G | 15 | 15 | 0 | 0 | 0 |
| arithmetic | 58 | 58 | 0 | 0 | 0 |
| average-labels | 3 | 1 | 2 | 0 | 0 |
| average-over-dimension | 8 | 5 | 3 | 0 | 0 |
| binary-morphology | 41 | 40 | 1 | 0 | 0 |
| byte | 8 | 8 | 0 | 0 | 0 |
| center | 5 | 5 | 0 | 0 | 0 |
| cluster-threshold | 6 | 6 | 0 | 0 | 0 |
| comp-corr | 6 | 4 | 2 | 0 | 0 |
| coordinates | 3 | 3 | 0 | 0 | 0 |
| correlation-update | 8 | 7 | 1 | 0 | 0 |
| correlation-voting | 5 | 5 | 0 | 0 | 0 |
| corrupt | 6 | 6 | 0 | 0 | 0 |
| count-voxel-difference | 5 | 4 | 1 | 0 | 0 |
| danielsson | 13 | 13 | 0 | 0 | 0 |
| dimensions | 36 | 36 | 0 | 0 | 0 |
| dispatch | 11 | 2 | 9 | 0 | 0 |
| extract-contours | 12 | 11 | 1 | 0 | 0 |
| extract-slice | 11 | 8 | 3 | 0 | 0 |
| fill-holes | 17 | 17 | 0 | 0 | 0 |
| finite | 4 | 4 | 0 | 0 | 0 |
| flatten | 6 | 6 | 0 | 0 | 0 |
| grad | 9 | 8 | 1 | 0 | 0 |
| grayscale-morphology | 30 | 30 | 0 | 0 | 0 |
| histogram-match | 10 | 10 | 0 | 0 | 0 |
| image-to-file | 5 | 4 | 1 | 0 | 0 |
| interpolation-subtraction | 8 | 6 | 2 | 0 | 0 |
| label-interfaces | 4 | 3 | 1 | 0 | 0 |
| label-overlap | 8 | 7 | 1 | 0 | 0 |
| label-stats | 7 | 7 | 0 | 0 | 0 |
| label-surface | 4 | 4 | 0 | 0 | 0 |
| label-thickness | 4 | 4 | 0 | 0 | 0 |
| laplacian | 20 | 18 | 2 | 0 | 0 |
| largest-component | 16 | 15 | 1 | 0 | 0 |
| majority-voting | 9 | 7 | 2 | 0 | 0 |
| make-image | 4 | 3 | 1 | 0 | 0 |
| maurer | 13 | 13 | 0 | 0 | 0 |
| min-max-mean | 4 | 3 | 1 | 0 | 0 |
| most-likely | 7 | 6 | 1 | 0 | 0 |
| mresample | 5 | 5 | 0 | 0 | 0 |
| neighborhood-stats | 25 | 23 | 2 | 0 | 0 |
| normalize | 11 | 11 | 0 | 0 | 0 |
| nvols | 1 | 1 | 0 | 0 | 0 |
| p-value | 12 | 12 | 0 | 0 | 0 |
| pad-image | 19 | 16 | 3 | 0 | 0 |
| pasl-quantify | 4 | 0 | 4 | 0 | 0 |
| pcasl | 1 | 1 | 0 | 0 | 0 |
| pearson | 9 | 9 | 0 | 0 | 0 |
| perfusion | 12 | 10 | 2 | 0 | 0 |
| project | 15 | 14 | 1 | 0 | 0 |
| pure-tissue | 5 | 5 | 0 | 0 | 0 |
| replace-voxel-value | 5 | 4 | 1 | 0 | 0 |
| replicate | 6 | 3 | 3 | 0 | 0 |
| rescale | 10 | 8 | 2 | 0 | 0 |
| roi-statistics | 8 | 7 | 1 | 0 | 0 |
| series-assemble | 5 | 3 | 2 | 0 | 0 |
| series-disassemble | 2 | 2 | 0 | 0 | 0 |
| series-leverage | 8 | 7 | 1 | 0 | 0 |
| series-mask | 4 | 3 | 1 | 0 | 0 |
| series-matrix | 5 | 2 | 3 | 0 | 0 |
| series-split | 1 | 0 | 1 | 0 | 0 |
| series-subset | 3 | 3 | 0 | 0 | 0 |
| series-subtraction | 4 | 3 | 1 | 0 | 0 |
| set-or-get-pixel | 9 | 6 | 3 | 0 | 0 |
| set-time-spacing | 6 | 4 | 2 | 0 | 0 |
| shift-slices | 6 | 6 | 0 | 0 | 0 |
| sigmoid | 7 | 7 | 0 | 0 | 0 |
| simplified-header | 6 | 6 | 0 | 0 | 0 |
| slice-timing | 7 | 0 | 7 | 0 | 0 |
| stack | 6 | 4 | 2 | 0 | 0 |
| stack2 | 5 | 4 | 1 | 0 | 0 |
| staple | 5 | 4 | 1 | 0 | 0 |
| three-tissues | 5 | 2 | 3 | 0 | 0 |
| threshold-at-mean | 6 | 5 | 1 | 0 | 0 |
| tile | 5 | 3 | 2 | 0 | 0 |
| tissue-order | 8 | 7 | 1 | 0 | 0 |
| transfer-ratio | 3 | 2 | 1 | 0 | 0 |
| translate | 8 | 6 | 2 | 0 | 0 |
| tri-planar | 6 | 6 | 0 | 0 | 0 |
| truncate | 21 | 20 | 1 | 0 | 0 |
| unsharp | 8 | 6 | 2 | 0 | 0 |
| vector-to-image | 3 | 3 | 0 | 0 | 0 |
| where | 4 | 4 | 0 | 0 | 0 |
| window | 8 | 7 | 1 | 0 | 0 |

## Rejected by both

| Case | What it tests | Errors |
|---|---|---|
| `dispatch/too-few-arguments` | three arguments: the usage, exit 1 | ANTs exit 1: Usage : KinematicTensor displacementField whichTensor ['d'=DeformationFieldGradient, 'l'=Lagrangian, 'e'=Eulerian, 'rc'=RightCauchyGreen, 'lc'=Lef… |
| `dispatch/unknown-operation` | an operation ANTs does not have: 'not found', exit 1 | ANTs exit 1: Operation Bogus not found or not supported for dimension 3; larmorx exit 1: Operation Bogus not found or not supported for dimension 3 |
| `dispatch/case-sensitive` | operation names are case-sensitive ('neg' is not 'Neg') | ANTs exit 1: Operation neg not found or not supported for dimension 3; larmorx exit 1: Operation neg not found or not supported for dimension 3 |
| `dispatch/dimension-5` | dimension 5: 'not supported', exit 1 | ANTs exit 1: Dimension 5 is not supported; larmorx exit 1: Dimension 5 is not supported |
| `dispatch/dimension-not-a-number` | dimension 'three': std::stoi throws (ANTs aborts; larmorx exits 1) | ANTs killed by signal 6: what(): stoi; larmorx exit 1: larmorx: ImageMath: the dimension 'three' is not a number (ANTs aborts: std::stoi throws) |
| `dispatch/2d-only-operation-in-3d` | TileImages exists for 2D only: 'not found' in 3D | ANTs exit 1: Operation TileImages not found or not supported for dimension 3; larmorx exit 1: Operation TileImages not found or not supported for dimension 3 |
| `dispatch/missing-input` | a missing input file: ANTs prints 'does not exist' and crashes; larmorx exits 1 | ANTs killed by signal 11: file <tmp>/none.nii.gz does not exist .; larmorx exit 1: larmorx: cannot read image '<tmp>/none.nii.gz' (ANTs crashes here: it uses t… |
| `dispatch/missing-operand-image` | an operand that is neither a number nor a readable image (ANTs crashes) | ANTs killed by signal 11: file <tmp>/none.nii.gz does not exist .; larmorx exit 1: larmorx: '<tmp>/none.nii.gz' is neither a number nor a readable image (ANTs … |
| `truncate/bins-not-a-number` | bins 'many': std::stoi throws (ANTs aborts) | ANTs killed by signal 6: what(): stoi; larmorx exit 1: larmorx: TruncateImageIntensity: the number of bins 'many' is not a number (ANTs aborts: std::stoi throw… |
| `rescale/reversed` | minimum above maximum: ITK throws (ANTs aborts) | ANTs killed by signal 6: ITK ERROR: RescaleIntensityImageFilter(0x5c38f29cb2f0): Minimum output value cannot be greater than Maximum output value.; larmorx exi… |
| `rescale/too-few-arguments` | no maximum: ANTs throws std::exception | ANTs killed by signal 6: what(): std::exception; larmorx exit 1: larmorx: RescaleImage needs an input image, a minimum and a maximum (ANTs aborts: it throws st… |
| `laplacian/leading-point` | sigma '.5': std::stoi throws (ANTs aborts) | ANTs killed by signal 6: what(): stoi; larmorx exit 1: larmorx: Laplacian: '.5' is not a number (ANTs aborts: std::stoi throws) |
| `laplacian/thin` | an axis of 3 voxels: ITK throws (ANTs aborts) | ANTs killed by signal 6: ITK ERROR: RecursiveGaussianImageFilter(0x5d8bac9a6440): The number of pixels along direction 2 is less than 4. This filter requires a… |
| `grad/bad-flag` | a normalize flag that is not a number: std::stoi throws | ANTs killed by signal 6: what(): stoi; larmorx exit 1: larmorx: Grad: 'yes' is not a number (ANTs aborts: std::stoi throws) |
| `unsharp/negative-threshold` | a negative threshold: ITK throws (ANTs aborts) | ANTs killed by signal 6: ITK ERROR: UnsharpMaskImageFilter(0x61277ae47280): Threshold must be non-negative!; larmorx exit 1: larmorx: UnsharpMask: Threshold mu… |
| `unsharp/bad-amount` | an amount that is not a number: std::stof throws | ANTs killed by signal 6: what(): stof; larmorx exit 1: larmorx: UnsharpMask: 'abc' is not a number (ANTs aborts: std::stof throws) |
| `binary-morphology/MD-radius-negative` | MD -1: a radius near 2^64; ANTs aborts (std::bad_alloc), larmorx refuses | ANTs killed by signal 6: what(): std::bad_alloc; larmorx exit 1: larmorx: MD: a radius of -1 is not supported (ANTs converts it to a radius near 2^64 and canno… |
| `pad-image/depad-to-zero` | PadImage -14: an axis of 0 voxels; ANTs crashes (munmap_chunk), larmorx refuses | ANTs killed by signal 6: malloc_consolidate(): invalid chunk size; larmorx exit 1: larmorx: PadImage: padding by -14 gives an axis of 0 voxels (ANTs cannot all… |
| `pad-image/depad-negative` | PadImage -20: a negative size wraps to 2^32 - 8; ANTs crashes, larmorx refuses | ANTs killed by signal 11: ; larmorx exit 1: larmorx: PadImage: padding by -20 gives an axis of 4294967288 voxels (ANTs cannot allocate or write such an image) |
| `pad-image/no-pad` | no pad argument: ANTs reads argv[5] (null) and crashes | ANTs killed by signal 11: ; larmorx exit 1: larmorx: ImageMath PadImage needs at least 2 operand(s) (ANTs reads past the arguments here) |
| `largest-component/min-size-not-a-number` | minimum size 'big': std::stoi throws (ANTs aborts) | ANTs killed by signal 6: what(): stoi; larmorx exit 1: larmorx: GetLargestComponent: the minimum size 'big' is not a number (ANTs aborts: std::stoi throws) |
| `extract-contours/flag-not-a-number` | a flag that is not a number: std::stoi throws (ANTs aborts) | ANTs killed by signal 6: what(): stoi; larmorx exit 1: larmorx: ExtractContours: 'yes' is not a number (ANTs aborts: std::stoi throws) |
| `threshold-at-mean/above-maximum` | fraction 100: the lower threshold exceeds the maximum; ITK throws (ANTs aborts) | ANTs killed by signal 6: ITK ERROR: BinaryThresholdImageFilter(0x610d68ec94e0): Lower threshold cannot be greater than upper threshold.; larmorx exit 1: larmor… |
| `replace-voxel-value/missing-value` | no replacement value: ANTs reads argv[7] (null) and crashes | ANTs killed by signal 11: ; larmorx exit 1: larmorx: ImageMath ReplaceVoxelValue needs at least 4 operand(s) (ANTs reads past the arguments here) |
| `window/three-numbers` | three numbers: ANTs throws std::exception | ANTs killed by signal 6: what(): std::exception; larmorx exit 1: larmorx: WindowImage needs an input image and four numbers (ANTs aborts: it throws std::except… |
| `neighborhood-stats/unknown` | statistic 9: 'Unrecognized option', exit 0 and nothing written | ANTs exit 0: Unrecognized option: 9; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath NeighborhoodStats failed and wrote noth… |
| `neighborhood-stats/no-radius` | no radius: ANTs reads past the arguments | ANTs killed by signal 6: what(): basic_string: construction from null is not valid; larmorx exit 1: larmorx: ImageMath NeighborhoodStats needs at least 3 opera… |
| `correlation-update/one-image` | one image: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath CorrelationUpdate failed and wrote nothing, and exits 0 as AN… |
| `count-voxel-difference/no-mask` | no mask: ANTs uses a null image | ANTs killed by signal 11: ; larmorx exit 1: larmorx: CountVoxelDifference needs two images and a mask (ANTs crashes here: it uses the null image) |
| `min-max-mean/zeros` | an image of zeros: ITK throws (a total mass of 0) | ANTs killed by signal 6: ITK ERROR: ImageMomentsCalculator(0x647a18865c60): Compute(): Total Mass of the image was zero. Aborting here to prevent division by z… |
| `set-or-get-pixel/outside` | a voxel outside the image: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-165 (ImageMath) reproduced: the voxel [300, 4, 5] is outside the image: nothing is done, as in ANT… |
| `set-or-get-pixel/negative` | a negative index | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-165 (ImageMath) reproduced: the voxel [-1, 4, 5] is outside the image: nothing is done, as in ANTs… |
| `set-or-get-pixel/4d` | it exists in 2D and 3D only | ANTs exit 1: Operation SetOrGetPixel not found or not supported for dimension 4; larmorx exit 1: Operation SetOrGetPixel not found or not supported for dimensi… |
| `majority-voting/one-image` | one image: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath MajorityVoting failed and wrote nothing, and exits 0 as ANTs … |
| `majority-voting/negative-label` | a negative label | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ANTS-186 (ImageMath) reproduced: a negative label: refused (ANTs' result depends on memory… |
| `most-likely/no-image` | a threshold alone: ITK cannot write an empty image | ANTs killed by signal 6: Size: [0, 0, 0]; larmorx exit 1: larmorx: MostLikely needs a threshold and at least one image (ANTs aborts: ITK cannot write an empty … |
| `average-labels/three` | label images: ANTs crashes at the first label | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ANTS-169 (ImageMath) reproduced: AverageLabels stops at the first label, as in ANTs [LARMO… |
| `average-labels/2d` | 2D images | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ANTS-169 (ImageMath) reproduced: AverageLabels stops at the first label, as in ANTs [LARMO… |
| `values/missing-input` | a missing image | ANTs killed by signal 6: ITK ERROR: RescaleIntensityImageFilter(0x5ec4ab817b20): Input Primary is required but not set.; larmorx exit 1: larmorx: cannot read i… |
| `extract-slice/sagittal` | a sagittal volume: the slice's direction is singular, ITK throws | ANTs killed by signal 6: ITK ERROR: ExtractImageFilter(0x5757b85db8a0): Invalid submatrix extracted for collapsed direction.; larmorx exit 1: larmorx: ExtractS… |
| `extract-slice/beyond` | a slice beyond the last: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath ExtractSlice failed and wrote nothing, and exits 0 as ANTs do… |
| `extract-slice/negative` | slice -1 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath ExtractSlice failed and wrote nothing, and exits 0 as ANTs do… |
| `set-time-spacing/zero` | a spacing of 0: ITK throws | ANTs killed by signal 6: Refusing to change spacing from [1.5, 1.2, 2, 2] to [1.5, 1.2, 2, 0]; larmorx exit 1: larmorx: SetTimeSpacing: Zero-valued spacing is … |
| `set-time-spacing/negative` | a negative spacing: ITK throws | ANTs killed by signal 6: Refusing to change spacing from [1.5, 1.2, 2, 2] to [1.5, 1.2, 2, -2]; larmorx exit 1: larmorx: SetTimeSpacing: Negative spacing is no… |
| `make-image/missing-size` | two sizes in 3D: the third is 0 | ANTs killed by signal 6: Size: [10, 11, 0]; larmorx exit 1: larmorx: MakeImage: sizes [10, 11, 0]: it needs 3 positive sizes (ANTs aborts: it cannot allocate o… |
| `stack/other-grid` | another grid: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath stack failed and wrote nothing, and exits 0 as ANTs does [LAR… |
| `stack/other-direction` | another direction: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath stack failed and wrote nothing, and exits 0 as ANTs does [LAR… |
| `stack2/one-image` | one image: ANTs reads past its arguments | ANTs killed by signal 6: what(): basic_string: construction from null is not valid; larmorx exit 1: larmorx: ImageMath stack2 needs at least 2 operand(s) (ANTs… |
| `tile/no-columns` | 0 columns | ANTs killed by signal 8: bigimage 5 size [32, 40]; larmorx exit 1: larmorx: TileImages: 0 columns (ANTs crashes: it needs at least 1) |
| `tile/no-image` | no image | ANTs killed by signal 11: file ImageMath does not exist .; larmorx exit 1: larmorx: TileImages needs at least one image (ANTs crashes here: it uses the null im… |
| `project/no-axis` | axis 3 of a 3D image: ITK throws | ANTs killed by signal 6: ITK ERROR: SumProjectionImageFilter(0x6247f01b42c0): Invalid ProjectionDimension. ProjectionDimension is 3 but input ImageDimension is… |
| `translate/two-numbers` | two numbers in 3D: ANTs reads past its arguments | ANTs killed by signal 11: ; larmorx exit 1: larmorx: ImageMath Translate needs at least 4 operand(s) (ANTs reads past the arguments here) |
| `translate/one-number` | one number in 3D: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath Translate failed and wrote nothing, and exits 0 as ANTs does … |
| `replicate/two-numbers` | no origin: ANTs reads past its arguments | ANTs killed by signal 11: ; larmorx exit 1: larmorx: ImageMath ReplicateImage needs at least 4 operand(s) (ANTs reads past the arguments here) |
| `replicate/one-number` | one number: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath ReplicateImage failed and wrote nothing, and exits 0 as ANTs … |
| `replicate/zero-spacing` | a spacing of 0: ITK throws | ANTs killed by signal 6: Refusing to change spacing from [1, 1, 1, 1] to [1.5, 1.2, 2, 0]; larmorx exit 1: larmorx: ReplicateImage: Zero-valued spacing is not … |
| `image-to-file/no-mask` | without its optional mask ANTs crashes | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ANTS-177 (ImageMath) reproduced: ConvertImageToFile stops without a mask, as in ANTs [LARM… |
| `series-mask/no-mask` | no mask: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath TimeSeriesMask failed and wrote nothing, and exits 0 as ANTs … |
| `series-assemble/zero-spacing` | a TR of 0: ITK throws | ANTs killed by signal 6: Refusing to change spacing from [1, 1, 1, 1] to [1.5, 1.2, 2, 0]; larmorx exit 1: larmorx: TimeSeriesAssemble: Zero-valued spacing is … |
| `series-assemble/no-volume` | no volume: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath TimeSeriesAssemble failed and wrote nothing, and exits 0 as A… |
| `series-subtraction/one-volume` | one volume: no pair | ANTs killed by signal 6: Size: [8, 9, 7, 0]; larmorx exit 1: larmorx: TimeSeriesSimpleSubtraction: a series of one volume has no pair (ANTs aborts: ITK cannot … |
| `series-split/five` | five volumes: ANTs aborts for every series | ANTs killed by signal 6: ITK ERROR: SplitAlternatingTimeSeriesImageFilter(0x58ae0ee97cd0): Subclass should override this method!!! If old behavior is desired i… |
| `average-over-dimension/no-axis` | no axis: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath AverageOverDimension failed and wrote nothing, and exits 0 as… |
| `average-over-dimension/axis-9` | axis 9: the filter throws | ANTs killed by signal 6: ITK ERROR: AverageOverDimensionImageFilter(0x61876787a290): Averaging dimension is larger than input image dimension; larmorx exit 1: … |
| `average-over-dimension/singular` | the mean of a sagittal series along z: a singular block | ANTs killed by signal 6: ITK ERROR: AverageOverDimensionImageFilter(0x5f9f3752a290): Invalid submatrix extracted for collapsed direction.; larmorx exit 1: larm… |
| `series-matrix/two-dots` | a name with another dot: ANTs takes the extension from the first one and writes nothing (ANTS-194) | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath TimeSeriesToMatrix failed and wrote nothing, and exits 0 as A… |
| `series-matrix/other-extension` | neither .csv nor .mha: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath TimeSeriesToMatrix failed and wrote nothing, and exits 0 as A… |
| `series-matrix/empty-mask` | an empty mask: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath TimeSeriesToMatrix failed and wrote nothing, and exits 0 as A… |
| `series-leverage/no-k` | no number of neighbours: ANTs aborts | ANTs killed by signal 6: what(): basic_string: construction from null is not valid; larmorx exit 1: larmorx: ImageMath ComputeTimeSeriesLeverage needs at least… |
| `three-tissues/no-csf` | no voxel of the CSF's label: ANTs writes outside its memory and crashes | ANTs killed by signal 11: ; larmorx exit 1: larmorx: ThreeTissueConfounds: no voxel has the CSF's label 7 (ANTs writes its table outside its memory and crashes) |
| `three-tissues/no-white-matter` | no voxel of the white matter's label: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath ThreeTissueConfounds failed and wrote nothing, and exits 0 as… |
| `three-tissues/smaller-labels` | labels of 4 x 4 x 4 voxels (ANTS-07) | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath ThreeTissueConfounds failed and wrote nothing, and exits 0 as… |
| `comp-corr/other-labels` | labels 0 to 3: ANTs writes them outside its memory (ANTS-204) | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ANTS-204 (ImageMath) reproduced: 247 voxels have other labels than 1: an error; ANTs write… |
| `comp-corr/no-brain` | no voxel of label 1: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath CompCorrAuto failed and wrote nothing, and exits 0 as ANTs do… |
| `perfusion/pasl/no-flag` | without the flag of the first volume: ANTs aborts | ANTs killed by signal 6: what(): basic_string: construction from null is not valid; larmorx exit 1: larmorx: ImageMath PASL needs at least 2 operand(s) (ANTs r… |
| `perfusion/pcasl/no-flag` | without the flag of the first volume: ANTs aborts | ANTs killed by signal 6: what(): basic_string: construction from null is not valid; larmorx exit 1: larmorx: ImageMath pCASL needs at least 2 operand(s) (ANTs … |
| `pasl-quantify/defaults` | a 4D difference, the help's parameters: ANTs aborts for every image (ANTS-203) | ANTs killed by signal 6: ITK ERROR: PulsedArterialSpinLabeledCerebralBloodFlowImageFilter(0x57bab0844d20): Subclass should override this method!!! If old behav… |
| `pasl-quantify/parameters` | a 3D difference, TI2 and SliceDelay given | ANTs killed by signal 6: ITK ERROR: PulsedArterialSpinLabeledCerebralBloodFlowImageFilter(0x55c0fee63e30): Subclass should override this method!!! If old behav… |
| `pasl-quantify/unknown-parameter` | a parameter ANTs does not know and ignores (ANTS-205) | ANTs killed by signal 6: ITK ERROR: PulsedArterialSpinLabeledCerebralBloodFlowImageFilter(0x5841f5cc8db0): Subclass should override this method!!! If old behav… |
| `pasl-quantify/truth` | a known flow, 100 pairs with noise: ANTs aborts for every image (ANTS-203) | ANTs killed by signal 6: ITK ERROR: PulsedArterialSpinLabeledCerebralBloodFlowImageFilter(0x644cb5757d60): Subclass should override this method!!! If old behav… |
| `transfer-ratio/one-image` | one image: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath MTR failed and wrote nothing, and exits 0 as ANTs does [LARMO… |
| `interpolation-subtraction/odd` | an odd number of volumes: ANTs writes outside its memory (ANTS-198) | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ANTS-198 (ImageMath) reproduced: an odd number of volumes stops here, as in ANTs [LARMORX_… |
| `interpolation-subtraction/control-only` | the control series without the label's: ANTs aborts (ANTS-198) | ANTs killed by signal 6: what(): basic_string: construction from null is not valid; larmorx exit 1: larmorx: upstream defect ANTS-198 (ImageMath) reproduced: a… |
| `slice-timing/linear` | 0.3: ANTs writes nothing for any series (ANTS-199) | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath SliceTimingCorrection failed and wrote nothing, and exits 0 a… |
| `slice-timing/bspline` | 0.3 bspline: ANTs writes nothing for any series (ANTS-199) | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath SliceTimingCorrection failed and wrote nothing, and exits 0 a… |
| `slice-timing/bspline-5` | 0.3 bspline 5: ANTs writes nothing for any series (ANTS-199) | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath SliceTimingCorrection failed and wrote nothing, and exits 0 a… |
| `slice-timing/sinc` | 0.3 sinc: ANTs writes nothing for any series (ANTS-199) | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath SliceTimingCorrection failed and wrote nothing, and exits 0 a… |
| `slice-timing/sinc-7` | 0.3 sinc 7: ANTs writes nothing for any series (ANTS-199) | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath SliceTimingCorrection failed and wrote nothing, and exits 0 a… |
| `slice-timing/default` | no delay: the TR over the slices | ANTs exit 0: Slice Dimension Size = 7; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath SliceTimingCorrection failed and wrot… |
| `slice-timing/too-long` | slices that do not fit in the TR: ANTs prints the times | ANTs exit 0: Slice Dimension Size = 7; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath SliceTimingCorrection failed and wrot… |
| `roi-statistics/no-image` | without an image: ANTs prints its usage and aborts | ANTs killed by signal 6: what(): std::exception; larmorx exit 1: larmorx: ROIStatistics needs a file of names and a label image (ANTs aborts here) |
| `label-overlap/one-image` | one image: ANTs crashes | ANTs killed by signal 11: ; larmorx exit 1: larmorx: ImageMath DiceAndMinDistSum needs at least 2 operand(s) (ANTs reads past the arguments here) |
| `label-interfaces/enumerate` | an output in a folder: ANTs writes it, then aborts (ANTS-211) | ANTs killed by signal 6: ITK ERROR: NiftiImageIO(0x647aa16c9410): ERROR: nifti library failed to write image: face<tmp>/ants/out.nii.gz; larmorx exit 1: larmor… |
| `staple/other-size` | segmentations of two sizes: ITK throws | ANTs killed by signal 6: Requested region is (at least partially) outside the largest possible region.; larmorx exit 1: larmorx: STAPLE: '/tmp/lx-ants-inputs-k… |
| `tissue-order/few-operands` | two priors: nothing is written, exit 0 | ANTs exit 0: ; larmorx exit 0: larmorx: upstream defect ANTS-04 (ImageMath) reproduced: ImageMath Check3TissueLabeling failed and wrote nothing, and exits 0 as… |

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

Both programs get the same arguments and files; ANTs runs as its own binary and larmorx in-process through its Python console entry point, both with `ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS=4`, larmorx with ANTs' defects reproduced (`LARMORX_UPSTREAM_DEFECTS=reproduce`; its default corrects them, and the D13 fix pass reports what that changes). Outputs are read with nibabel (values as stored, before `scl_slope`) and the headers from their raw bytes. Inputs named `gen:<name>` are built by `larmorx_validation.parity.ants_inputs`. Real images come from `larmorx-testdata` (OpenNeuro ds000005, its fMRIPrep derivatives, TemplateFlow); the panel tier's from the data panel (`larmorx_testdata.panel()`) and the fMRIPrep 25.2.6 oracle runs.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `dispatch/help` | pass | 2/2 | ImageMath --help: the usage, exit 0 |
| `dispatch/too-few-arguments` | both-error | 1/1 | three arguments: the usage, exit 1 |
| `dispatch/unknown-operation` | both-error | 1/1 | an operation ANTs does not have: 'not found', exit 1 |
| `dispatch/case-sensitive` | both-error | 1/1 | operation names are case-sensitive ('neg' is not 'Neg') |
| `dispatch/dimension-5` | both-error | 1/1 | dimension 5: 'not supported', exit 1 |
| `dispatch/dimension-not-a-number` | both-error | 1/1 | dimension 'three': std::stoi throws (ANTs aborts; larmorx exits 1) |
| `dispatch/2d-only-operation-in-3d` | both-error | 1/1 | TileImages exists for 2D only: 'not found' in 3D |
| `dispatch/missing-input` | both-error | 1/1 | a missing input file: ANTs prints 'does not exist' and crashes; larmorx exits 1 |
| `dispatch/missing-operand-image` | both-error | 1/1 | an operand that is neither a number nor a readable image (ANTs crashes) |
| `dispatch/dimension-with-trailing-text` | pass | 9/9 | dimension '3d': std::stoi reads 3 |
| `arithmetic/m-image` | pass | 9/9 | m with an image operand (zeros, ±1e-9, -0.0, negatives) on the phantom |
| `arithmetic/+-image` | pass | 9/9 | + with an image operand (zeros, ±1e-9, -0.0, negatives) on the phantom |
| `arithmetic/--image` | pass | 9/9 | - with an image operand (zeros, ±1e-9, -0.0, negatives) on the phantom |
| `arithmetic//-image` | pass | 9/9 | / with an image operand (zeros, ±1e-9, -0.0, negatives) on the phantom |
| `arithmetic/max-image` | pass | 9/9 | max with an image operand (zeros, ±1e-9, -0.0, negatives) on the phantom |
| `arithmetic/addtozero-image` | pass | 9/9 | addtozero with an image operand (zeros, ±1e-9, -0.0, negatives) on the phantom |
| `arithmetic/overadd-image` | pass | 9/9 | overadd with an image operand (zeros, ±1e-9, -0.0, negatives) on the phantom |
| `arithmetic/Decision-image` | pass | 9/9 | Decision with an image operand (zeros, ±1e-9, -0.0, negatives) on the phantom |
| `arithmetic/exp-image` | pass | 9/9 | exp with an image operand (zeros, ±1e-9, -0.0, negatives) on the phantom |
| `arithmetic/^-image` | pass | 9/9 | ^ with an image operand |
| `arithmetic/m-scalar-2.5` | pass | 9/9 | m 2.5 on the phantom |
| `arithmetic/^-scalar-2` | pass | 9/9 | ^ 2 on the phantom |
| `arithmetic/m-scalar--0.5` | pass | 9/9 | m -0.5 on the phantom |
| `arithmetic/+-scalar--3.25` | pass | 9/9 | + -3.25 on the phantom |
| `arithmetic/--scalar-1e-3` | pass | 9/9 | - 1e-3 on the phantom |
| `arithmetic//-scalar-0.5` | pass | 9/9 | / 0.5 on the phantom |
| `arithmetic//-scalar-0` | pass | 9/9 | / 0 on the phantom |
| `arithmetic//-scalar--2` | pass | 9/9 | / -2 on the phantom |
| `arithmetic/exp-scalar-0.01` | pass | 9/9 | exp 0.01 on the phantom |
| `arithmetic/exp-scalar--0.5` | pass | 9/9 | exp -0.5 on the phantom |
| `arithmetic/max-scalar-50` | pass | 9/9 | max 50 on the phantom |
| `arithmetic/Decision-scalar-2` | pass | 9/9 | Decision 2 on the phantom |
| `arithmetic/addtozero-scalar-7` | pass | 9/9 | addtozero 7 on the phantom |
| `arithmetic/overadd-scalar-7` | pass | 9/9 | overadd 7 on the phantom |
| `arithmetic/overadd-scalar-0` | pass | 9/9 | overadd 0 on the phantom |
| `arithmetic/^-scalar-0.37` | pass | 9/9 | ^ 0.37 on the phantom |
| `arithmetic/exp-overflow` | pass | 9/9 | exp with no operand (x 1): values above 88 overflow to inf |
| `arithmetic/operand-no-operand` | pass | 9/9 | m with operand no operand: the number keeps its initial value 1 |
| `arithmetic/operand-plus-sign` | pass | 9/9 | m with operand '+5' |
| `arithmetic/operand-leading-point` | pass | 9/9 | m with operand '.5' |
| `arithmetic/operand-trailing-point` | pass | 9/9 | m with operand '5.' |
| `arithmetic/operand-exponent-only` | pass | 9/9 | m with operand '1e': the stream reaches its end but strtof fails: 0 |
| `arithmetic/operand-lone-minus` | pass | 9/9 | m with operand '-': 0 |
| `arithmetic/operand-huge` | pass | 9/9 | m with operand '1e40': overflow gives FLT_MAX |
| `arithmetic/abs` | pass | 9/9 | abs on the phantom with negative and non-finite outliers |
| `arithmetic/Neg` | pass | 9/9 | Neg on the phantom (writes the read image: descrip kept) |
| `arithmetic/Neg-constant` | pass | 9/9 | Neg on a constant image (min = max: 1 - v) |
| `arithmetic/Neg-outliers` | pass | 9/9 | Neg with NaN and -inf voxels |
| `arithmetic/total-scalar` | pass | 10/10 | total 1: the running sum in every voxel; the printed value compared |
| `arithmetic/total-image` | pass | 10/10 | total with an image weight |
| `arithmetic/mean-scalar` | pass | 10/10 | mean 1: the running sum in every voxel; the printed value compared |
| `arithmetic/mean-image` | pass | 10/10 | mean with an image weight |
| `arithmetic/vtotal` | pass | 9/9 | vtotal: dispatched but not implemented in ANTs (zeros) |
| `arithmetic/larger-operand` | pass | 9/9 | an operand image larger than the first (read at the same indices; geometry ignored) |
| `arithmetic/int16-scaled` | pass | 9/9 | scaled int16 input (ITK scales in float32) |
| `arithmetic/int32-large` | pass | 9/9 | int32 beyond 2^24 (rounded to float on reading) |
| `arithmetic/negative-pixdim` | pass | 9/9 | qform-only input with a negative pixdim: the header ITK writes |
| `arithmetic/las-sform-only` | pass | 9/9 | sform-only LAS input: the header ITK writes |
| `arithmetic/dim2` | pass | 9/9 | ImageMath 2 on a 2D image |
| `arithmetic/dim4` | pass | 9/9 | ImageMath 4 on a 4D series |
| `arithmetic/dim3-of-4d` | pass | 9/9 | ImageMath 3 on a 4D series: its first volume, with an identity direction |
| `arithmetic/dim3-of-2d` | pass | 9/9 | ImageMath 3 on a 2D image: one slice deep |
| `arithmetic/real-mask-T1w` | pass | 9/9 | fMRIPrep T1w x its brain mask |
| `arithmetic/real-addtozero-GM-WM` | pass | 9/9 | addtozero: GM probability where WM is zero (as fMRIPrep combines tissue maps) |
| `arithmetic/real-total-boldref` | pass | 10/10 | total of the boldref (printed sum and volume) |
| `arithmetic/real-Neg-boldref` | pass | 9/9 | Neg of the boldref |
| `arithmetic/real-bold-4d` | pass | 9/9 | ImageMath 4 m on fMRIPrep's preprocessed BOLD series (28 MB) |
| `arithmetic/real-divide-T1w` | pass | 9/9 | T1w / GM probability (zeros keep the previous voxel's value) |
| `truncate/defaults` | pass | 9/9 | no options: 0.025, 1 - 0.025, 64 bins |
| `truncate/fmriprep` | pass | 9/9 | 0.01 0.999 256, as fMRIPrep calls it |
| `truncate/lower-only` | pass | 9/9 | only the lower quantile (the upper is 1 - lower) |
| `truncate/wide` | pass | 9/9 | quantiles 0 and 1 |
| `truncate/one-bin` | pass | 9/9 | a single histogram bin |
| `truncate/int16-scaled` | pass | 9/9 | scaled int16 input |
| `truncate/outliers` | pass | 9/9 | hot, negative, NaN and -inf voxels (excluded from the histogram; NaN stays) |
| `truncate/first-voxel-max` | pass | 9/9 | the brightest voxel first in memory: ANTs' range loop misses it as the maximum |
| `truncate/posinf` | pass | 9/9 | one +inf voxel: it becomes the histogram maximum |
| `truncate/constant` | pass | 9/9 | a constant image: a histogram of zero width |
| `truncate/mask` | pass | 9/9 | with a brain mask (uint8) |
| `truncate/fractional-mask` | pass | 9/9 | a float mask read as int (0.999 is 0, 1.7 is 1, 2 counts too) |
| `truncate/missing-mask` | pass | 9/9 | a mask file that does not exist (message, then no mask) |
| `truncate/bins-not-a-number` | both-error | 1/1 | bins 'many': std::stoi throws (ANTs aborts) |
| `truncate/negative-pixdim` | pass | 9/9 | qform-only input with a negative pixdim |
| `truncate/dim2` | pass | 9/9 | a 2D image (ImageMath 2) |
| `truncate/dim4` | pass | 9/9 | a 4D series (ImageMath 4) |
| `truncate/real-T1w-raw` | pass | 9/9 | fMRIPrep's call on a raw T1w (ds000005) |
| `truncate/real-T1w-preproc-mask` | pass | 9/9 | fMRIPrep's preprocessed T1w with its brain mask |
| `truncate/real-MNI-1mm` | pass | 9/9 | the MNI152NLin2009cAsym 1 mm template |
| `truncate/real-boldref` | pass | 9/9 | a boldref, defaults |
| `normalize/range` | pass | 9/9 | to [0, 1] (max starts at 0, min at 1e9) |
| `normalize/option-zero` | pass | 9/9 | option 0: to [0, 1] |
| `normalize/mean` | pass | 9/9 | option 1: divided by the mean (a float sum in voxel order) |
| `normalize/mask` | pass | 9/9 | divided by the mean inside a mask |
| `normalize/fractional-mask` | pass | 9/9 | a float mask (every non-zero value counts) |
| `normalize/missing-mask` | pass | 9/9 | a mask name that does not exist: message, then option atof(name) = 0 |
| `normalize/constant` | pass | 9/9 | a constant image (0/0) |
| `normalize/outliers` | pass | 9/9 | NaN and -inf voxels |
| `normalize/int16-scaled` | pass | 9/9 | scaled int16 |
| `normalize/real-boldref-mask` | pass | 9/9 | a boldref by its brain mask |
| `normalize/real-T1w` | pass | 9/9 | fMRIPrep's T1w to [0, 1] |
| `rescale/unit` | pass | 9/9 | onto [0, 1] |
| `rescale/signed` | pass | 9/9 | onto [-1, 1] |
| `rescale/int16-scaled` | pass | 9/9 | scaled int16 onto [100, 200] |
| `rescale/point` | pass | 9/9 | onto [5, 5] |
| `rescale/constant` | pass | 9/9 | a constant image (scale = range / value) |
| `rescale/outliers` | pass | 9/9 | NaN and -inf voxels |
| `rescale/reversed` | both-error | 1/1 | minimum above maximum: ITK throws (ANTs aborts) |
| `rescale/too-few-arguments` | both-error | 1/1 | no maximum: ANTs throws std::exception |
| `rescale/real-MNI-2mm` | pass | 9/9 | the MNI 2 mm template onto [0, 1] |
| `rescale/real-MNI-2mm-mask` | pass | 9/9 | the MNI 2 mm brain mask onto [0, 255] |
| `G/sigma-1.5` | pass | 9/9 | sigma 1.5 mm on the oblique anisotropic phantom |
| `G/sigma-vector` | pass | 9/9 | one sigma per axis (1x2x0.5) |
| `G/sigma-0` | pass | 9/9 | sigma 0: kernels [0, 1, 0], the image unchanged |
| `G/no-sigma` | pass | 9/9 | no sigma: 'Incorrect sigma vector size', variance 0 (unchanged) |
| `G/wrong-length` | pass | 9/9 | two sigmas in 3D: 'Incorrect sigma vector size', variance 0 |
| `G/trailing-x` | pass | 9/9 | '1.5x': ConvertVector reuses the last value for the empty piece (1.5, 1.5) |
| `G/kernel-width-cap` | pass | 9/9 | sigma 20 mm: the kernel reaches the 32-voxel cap on x and y |
| `G/huge-variance` | pass | 9/9 | sigma 41 mm: a variance over 709 voxels² overflows e^t in I0; ITK's kernel is NaN |
| `G/int16-scaled` | pass | 9/9 | scaled int16 input |
| `G/outliers` | pass | 9/9 | hot and negative voxels (NaN and -inf read as 0) |
| `G/thin` | pass | 9/9 | an axis of 3 voxels (fine for the discrete filter) |
| `G/las-sform-only` | pass | 9/9 | an sform-only LAS image |
| `G/dim2` | pass | 9/9 | ImageMath 2 on a 2D image |
| `G/dim4` | pass | 9/9 | ImageMath 4: smoothed along time too (TR 2 s) |
| `G/real-T1w` | pass | 9/9 | the raw T1w of ds000005, sigma 2 mm |
| `laplacian/fmriprep-T1w` | pass | 9/9 | Laplacian 1.5 1 on the raw T1w, as fMRIPrep and sMRIPrep call it (normalised: stoi('1.5')) |
| `laplacian/fmriprep-boldref` | pass | 9/9 | Laplacian 1.5 1 on the boldref, as fMRIPrep's coregistration calls it |
| `laplacian/fmriprep-T1w-preproc` | pass | 9/9 | Laplacian 1.5 1 on fMRIPrep's preprocessed T1w |
| `laplacian/fmriprep-mni` | pass | 9/9 | Laplacian 1.5 1 on the 2 mm MNI template |
| `laplacian/phantom` | pass | 9/9 | sigma 1.5 (normalised: stoi('1.5') is 1) |
| `laplacian/not-normalized` | pass | 9/9 | sigma 0.8: stoi('0.8') is 0, so not normalised |
| `laplacian/flag-ignored` | pass | 9/9 | '1.5 0' normalises anyway: the flag is read from the sigma argument |
| `laplacian/no-sigma` | pass | 9/9 | no sigma: 1, not normalised |
| `laplacian/sigma-0` | pass | 9/9 | sigma 0 becomes 0.5 (stoi('0') is 0) |
| `laplacian/negative-sigma` | pass | 9/9 | sigma -1 becomes 0.5; stoi('-1') is -1, so normalised |
| `laplacian/leading-point` | both-error | 1/1 | sigma '.5': std::stoi throws (ANTs aborts) |
| `laplacian/tiny` | pass | 9/9 | a 4 x 4 x 4 image, the smallest ITK accepts |
| `laplacian/thin` | both-error | 1/1 | an axis of 3 voxels: ITK throws (ANTs aborts) |
| `laplacian/constant` | pass | 9/9 | a constant image, normalised |
| `laplacian/outliers` | pass | 9/9 | hot and negative voxels |
| `laplacian/negative-pixdim` | pass | 9/9 | a qform-only image with a negative pixdim |
| `laplacian/int16-scaled` | pass | 9/9 | scaled int16 input |
| `laplacian/dim2` | pass | 9/9 | ImageMath 2 on a 2D image |
| `laplacian/dim4` | pass | 9/9 | ImageMath 4: the second derivative along time too |
| `laplacian/real-bold-4d` | pass | 9/9 | ImageMath 4 on fMRIPrep's preprocessed BOLD series |
| `grad/default` | pass | 9/9 | no options: sigma 1, not normalised |
| `grad/sigma-1.5` | pass | 9/9 | sigma 1.5 |
| `grad/normalized` | pass | 9/9 | sigma 2, normalised to [0, 1] |
| `grad/sigma-0` | pass | 9/9 | sigma 0 becomes 0.5 |
| `grad/bad-flag` | both-error | 1/1 | a normalize flag that is not a number: std::stoi throws |
| `grad/real-boldref` | pass | 9/9 | sigma 1 on the boldref |
| `grad/real-T1w` | pass | 9/9 | sigma 1, normalised, on the raw T1w |
| `grad/dim2` | pass | 9/9 | ImageMath 2 on a 2D image |
| `grad/dim4` | pass | 9/9 | ImageMath 4 on a 4D series |
| `unsharp/defaults` | pass | 9/9 | amount 0.5, radius 1 voxel, threshold 0 |
| `unsharp/threshold` | pass | 9/9 | amount 1, radius 2 voxels, threshold 5 |
| `unsharp/physical-radius` | pass | 9/9 | radius 1.5 mm (spacing units) |
| `unsharp/negative-threshold` | both-error | 1/1 | a negative threshold: ITK throws (ANTs aborts) |
| `unsharp/bad-amount` | both-error | 1/1 | an amount that is not a number: std::stof throws |
| `unsharp/dim2` | pass | 9/9 | ImageMath 2 on a 2D image |
| `unsharp/dim4` | pass | 9/9 | ImageMath 4 on a 4D series |
| `unsharp/real-T1w` | pass | 9/9 | defaults on the raw T1w |
| `binary-morphology/MD-components` | pass | 9/9 | MD 2 on components of 1 to 343 voxels |
| `binary-morphology/MD-default-radius` | pass | 9/9 | MD without a radius: 1 |
| `binary-morphology/MD-radius-0` | pass | 9/9 | MD 0: the ball is the centre voxel only |
| `binary-morphology/MD-radius-fraction` | pass | 9/9 | MD 2.9: static_cast<unsigned long> truncates to 2 |
| `binary-morphology/MD-radius-minus-half` | pass | 9/9 | MD -0.5: truncates to 0 |
| `binary-morphology/MD-radius-negative` | both-error | 1/1 | MD -1: a radius near 2^64; ANTs aborts (std::bad_alloc), larmorx refuses |
| `binary-morphology/MD-labels-value-2` | pass | 9/9 | MD 2 2: label 2 of a 3-tissue map dilates |
| `binary-morphology/MD-value-0` | pass | 9/9 | MD 1 0: the background (0) is the foreground and grows |
| `binary-morphology/MD-fractional-value` | pass | 9/9 | MD 1 0.6 on a mask with values 0.3, 0.6, 0.999, 1, 1.7, 2 |
| `binary-morphology/MD-real-T1w-mask-2` | pass | 9/9 | MD 2 on fMRIPrep's T1w brain mask (sMRIPrep) |
| `binary-morphology/MD-real-T1w-mask-5` | pass | 9/9 | MD 5 on fMRIPrep's T1w brain mask (sMRIPrep's superstep 7) |
| `binary-morphology/MD-real-bold-mask` | pass | 9/9 | MD 4 on a BOLD brain mask |
| `binary-morphology/MD-dim2` | pass | 9/9 | ImageMath 2: a 2D ball (radius 1 is the full 3 x 3) |
| `binary-morphology/MD-dim4` | pass | 9/9 | ImageMath 4: a 4D ball, across time too |
| `binary-morphology/ME-components` | pass | 9/9 | ME 1 on components (the border one stays) |
| `binary-morphology/ME-holes` | pass | 9/9 | ME 2 around holes |
| `binary-morphology/ME-labels` | pass | 9/9 | ME 1 on a 3-tissue map: labels 2 and 3 are not the foreground but above 0.5, so ANTs keeps them as 1 (ANTS-17, correcte… |
| `binary-morphology/ME-value-2` | pass | 9/9 | ME 2 2: label 2 erodes, the output is 0/1 |
| `binary-morphology/ME-fractional` | pass | 9/9 | ME 1 on a fractional mask |
| `binary-morphology/ME-brain-mask` | pass | 9/9 | ME 3 on a brain mask |
| `binary-morphology/ME-real-T1w-mask-10` | pass | 9/9 | ME 10 on fMRIPrep's T1w brain mask (sMRIPrep's CSF step) |
| `binary-morphology/ME-real-T1w-mask-2` | pass | 9/9 | ME 2 on fMRIPrep's T1w brain mask (sMRIPrep's superstep 7) |
| `binary-morphology/ME-real-mni-mask` | pass | 9/9 | ME 5 on the MNI 2 mm brain mask |
| `binary-morphology/ME-dim2` | pass | 9/9 | ImageMath 2 on a 2D image |
| `binary-morphology/ME-dim4` | pass | 9/9 | ImageMath 4: eroded across time too |
| `binary-morphology/ME-labels-known` | pass | 10/10 | ME 1 1 on cubes of labels 1 and 2 and of 0.3: by default the eroded label-1 cube only (SciPy's erosion); ANTs makes the… |
| `binary-morphology/ME-value-0.3-known` | pass | 10/10 | ME 1 0.3: by default the eroded 0.3 cube (SciPy's erosion); ANTs' 0.5 threshold drops it and keeps the labels 1 and 2 |
| `binary-morphology/MO-components` | pass | 9/9 | MO 1: objects smaller than the ball vanish |
| `binary-morphology/MO-holes` | pass | 9/9 | MO 2 around holes |
| `binary-morphology/MO-value-0` | pass | 9/9 | MO 1 0: ANTs' opening sets its eroded voxels to 0, the foreground itself, so it dilates only (ANTS-17, corrected by def… |
| `binary-morphology/MO-value-0-known` | pass | 10/10 | MO 1 0 on a mask with a one-voxel and a 5^3 hole: by default the opening of the zeros (the small hole filled, the large… |
| `binary-morphology/MO-labels-value-3` | pass | 9/9 | MO 1 3 on a 3-tissue map |
| `binary-morphology/MO-dim4` | pass | 9/9 | ImageMath 4 opening |
| `binary-morphology/MC-holes-1` | pass | 9/9 | MC 1 closes the one-voxel hole |
| `binary-morphology/MC-holes-2` | pass | 9/9 | MC 2 (SafeBorder: padded by the radius first) |
| `binary-morphology/MC-value-0` | pass | 9/9 | MC 1 0: the foreground is 0, so the pad value is FLT_MAX |
| `binary-morphology/MC-labels-value-3` | pass | 9/9 | MC 2 3: closing label 3 of a 3-tissue map |
| `binary-morphology/MC-components-border` | pass | 9/9 | MC 3 with an object on the border |
| `binary-morphology/MC-real-T1w-mask` | pass | 9/9 | MC 4 on fMRIPrep's T1w brain mask |
| `binary-morphology/MC-dim2` | pass | 9/9 | ImageMath 2 closing |
| `binary-morphology/MC-dim4` | pass | 9/9 | ImageMath 4: holes closed across time |
| `grayscale-morphology/GD-phantom-1` | pass | 9/9 | GD 1: grayscale dilation of the phantom |
| `grayscale-morphology/GD-phantom-2` | pass | 9/9 | GD 2 |
| `grayscale-morphology/GD-outliers` | pass | 9/9 | GD 1 with hot and negative voxels |
| `grayscale-morphology/GD-dim2` | pass | 9/9 | ImageMath 2 GD 2 |
| `grayscale-morphology/GD-dim4` | pass | 9/9 | ImageMath 4 GD 1 (across time too) |
| `grayscale-morphology/GD-real-T1w` | pass | 9/9 | GD 2 on the raw T1w |
| `grayscale-morphology/GE-phantom-1` | pass | 9/9 | GE 1: grayscale erosion of the phantom |
| `grayscale-morphology/GE-phantom-2` | pass | 9/9 | GE 2 |
| `grayscale-morphology/GE-outliers` | pass | 9/9 | GE 1 with hot and negative voxels |
| `grayscale-morphology/GE-dim2` | pass | 9/9 | ImageMath 2 GE 2 |
| `grayscale-morphology/GE-dim4` | pass | 9/9 | ImageMath 4 GE 1 (across time too) |
| `grayscale-morphology/GE-real-T1w` | pass | 9/9 | GE 2 on the raw T1w |
| `grayscale-morphology/GO-phantom-1` | pass | 9/9 | GO 1: grayscale opening of the phantom |
| `grayscale-morphology/GO-phantom-2` | pass | 9/9 | GO 2 |
| `grayscale-morphology/GO-outliers` | pass | 9/9 | GO 1 with hot and negative voxels |
| `grayscale-morphology/GO-dim2` | pass | 9/9 | ImageMath 2 GO 2 |
| `grayscale-morphology/GO-dim4` | pass | 9/9 | ImageMath 4 GO 1 (across time too) |
| `grayscale-morphology/GO-real-T1w` | pass | 9/9 | GO 2 on the raw T1w |
| `grayscale-morphology/GC-phantom-1` | pass | 9/9 | GC 1: grayscale closing of the phantom |
| `grayscale-morphology/GC-phantom-2` | pass | 9/9 | GC 2 |
| `grayscale-morphology/GC-outliers` | pass | 9/9 | GC 1 with hot and negative voxels |
| `grayscale-morphology/GC-dim2` | pass | 9/9 | ImageMath 2 GC 2 |
| `grayscale-morphology/GC-dim4` | pass | 9/9 | ImageMath 4 GC 1 (across time too) |
| `grayscale-morphology/GC-real-T1w` | pass | 9/9 | GC 2 on the raw T1w |
| `grayscale-morphology/GD-radius-0` | pass | 9/9 | GD 0: the image unchanged |
| `grayscale-morphology/GE-int16-scaled` | pass | 9/9 | GE 1 on scaled int16 input |
| `grayscale-morphology/GO-radius-4` | pass | 9/9 | GO 4 (a 9-voxel ball) |
| `grayscale-morphology/GE-signed-zeros` | pass | 9/9 | GE 1 with -0.0 and +0.0 side by side |
| `grayscale-morphology/GD-signed-zeros` | pass | 9/9 | GD 1 with -0.0 and +0.0 side by side: the sign of a zero maximum |
| `grayscale-morphology/GC-signed-zeros` | pass | 9/9 | GC 1 with -0.0 and +0.0 side by side |
| `fill-holes/default` | pass | 9/9 | no parameter: 2, every hole filled |
| `fill-holes/param-2` | pass | 9/9 | FillHoles 2, as sMRIPrep calls it |
| `fill-holes/param-almost-2` | pass | 9/9 | 2.0000001 is within FloatAlmostEqual of 2: every hole |
| `fill-holes/param-1.5` | pass | 9/9 | between 1 and 2: every hole (the ratio is not computed) |
| `fill-holes/param-3` | pass | 9/9 | above 2: no hole |
| `fill-holes/param-1` | pass | 9/9 | 1: holes whose object-edge ratio exceeds 1 (none can) |
| `fill-holes/param-0.99` | pass | 9/9 | 0.99: holes bounded by the object only (the border hole's out-of-image neighbours wrap to other rows) |
| `fill-holes/param-0.5` | pass | 9/9 | 0.5 |
| `fill-holes/components-0.3` | pass | 9/9 | 0.3 on separate components |
| `fill-holes/labels` | pass | 9/9 | a 3-tissue map: every label ≥ 0.5 is object |
| `fill-holes/fractional` | pass | 9/9 | values 0.3 (background) and 0.6 (object) |
| `fill-holes/real-T1w-mask` | pass | 9/9 | fMRIPrep's T1w brain mask |
| `fill-holes/real-mni-mask` | pass | 9/9 | the MNI 2 mm brain mask |
| `fill-holes/dim2` | pass | 9/9 | ImageMath 2: 2D components |
| `fill-holes/dim4` | pass | 9/9 | ImageMath 4: 4D components, holes closed across time |
| `fill-holes/hole-first-slice-2` | pass | 9/9 | a pocket touching the first slice is a hole |
| `fill-holes/hole-first-slice-0.5` | pass | 8/8 | 0.5 with a hole on the first slice: ANTs reads neighbours outside the image's memory |
| `pad-image/pad-10` | pass | 9/9 | PadImage 10, as sMRIPrep pads before Atropos |
| `pad-image/depad-5` | pass | 9/9 | PadImage -5 crops |
| `pad-image/pad-value` | pass | 9/9 | PadImage 3 7: the new voxels are 7 |
| `pad-image/pad-fraction` | pass | 9/9 | PadImage 2.5: ANTs grows the size by 5 but shifts the image by 2 (ANTS-22, corrected by default) |
| `pad-image/depad-fraction` | pass | 9/9 | PadImage -2.5 |
| `pad-image/pad-fraction-known` | pass | 10/10 | PadImage 2.5: by default 2 voxels on each side (NumPy's pad, the origin moved by 2 voxels); ANTs adds 2 before and 3 af… |
| `pad-image/depad-fraction-known` | pass | 10/10 | PadImage -2.5: by default 2 voxels removed on each side; ANTs removes 2 before and 3 after, moves the voxels by one mor… |
| `pad-image/pad-0` | pass | 9/9 | PadImage 0: a copy (a new image without descrip) |
| `pad-image/depad-to-one` | pass | 9/9 | PadImage -13.5: one voxel on the shortest axis |
| `pad-image/depad-to-zero` | both-error | 1/1 | PadImage -14: an axis of 0 voxels; ANTs crashes (munmap_chunk), larmorx refuses |
| `pad-image/depad-negative` | both-error | 1/1 | PadImage -20: a negative size wraps to 2^32 - 8; ANTs crashes, larmorx refuses |
| `pad-image/no-pad` | both-error | 1/1 | no pad argument: ANTs reads argv[5] (null) and crashes |
| `pad-image/int16-scaled` | pass | 9/9 | scaled int16 input |
| `pad-image/las-sform-only` | pass | 9/9 | an sform-only LAS image: the origin moves along -x |
| `pad-image/negative-pixdim` | pass | 9/9 | a qform image with a negative pixdim |
| `pad-image/real-T1w-mask-pad` | pass | 9/9 | fMRIPrep's T1w brain mask padded by 10 |
| `pad-image/real-T1w-depad` | pass | 9/9 | the raw T1w cropped by 10 (sMRIPrep's de-padding) |
| `pad-image/dim2` | pass | 9/9 | ImageMath 2 PadImage -3 1 |
| `pad-image/dim4` | pass | 9/9 | ImageMath 4: time is padded too |
| `largest-component/components` | pass | 9/9 | the 343-voxel block of seven components |
| `largest-component/min-size-0` | pass | 9/9 | minimum size 0: every component is a candidate |
| `largest-component/min-size-above-all` | pass | 9/9 | minimum size 400 (above every component): nothing is kept, so every voxel becomes 1 |
| `largest-component/empty` | pass | 9/9 | an empty mask: every voxel becomes 1 |
| `largest-component/ties` | pass | 9/9 | two components of the same size: both are kept |
| `largest-component/min-size-negative` | pass | 9/9 | minimum size -1 (unsigned long: near 2^64): nothing is kept, every voxel becomes 1 |
| `largest-component/min-size-not-a-number` | both-error | 1/1 | minimum size 'big': std::stoi throws (ANTs aborts) |
| `largest-component/labels` | pass | 9/9 | a 3-tissue map: every label is object |
| `largest-component/fractional` | pass | 9/9 | values 0.3 and above are object (0.25 is the threshold) |
| `largest-component/holes` | pass | 9/9 | a block with holes and a separate border block |
| `largest-component/brain-mask` | pass | 9/9 | a brain mask |
| `largest-component/real-T1w-mask` | pass | 9/9 | fMRIPrep's T1w brain mask (sMRIPrep) |
| `largest-component/real-WM-probseg` | pass | 9/9 | fMRIPrep's WM probability map (sMRIPrep calls it on the WM class) |
| `largest-component/real-bold-mask` | pass | 9/9 | a BOLD brain mask |
| `largest-component/dim2` | pass | 9/9 | ImageMath 2: 2D components |
| `largest-component/dim4` | pass | 9/9 | ImageMath 4: 4D components, connected across time |
| `danielsson/components` | pass | 9/9 | distance to seven components (oblique 1.5 x 1.2 x 2 mm) |
| `danielsson/brain-mask` | pass | 9/9 | distance to a brain mask |
| `danielsson/sparse-points` | pass | 9/9 | scattered points on an anisotropic grid: Danielsson's propagation is order-dependent |
| `danielsson/labels` | pass | 9/9 | a 3-tissue map: every non-zero voxel is object |
| `danielsson/zeros-and-signed-zeros` | pass | 9/9 | 30 % exact zeros, some -0.0 (background too: ANTs tests !value) |
| `danielsson/empty` | pass | 9/9 | no object: every voxel keeps its initial offset (2·max size) |
| `danielsson/all-object` | pass | 9/9 | no background: zeros everywhere |
| `danielsson/negative-pixdim` | pass | 9/9 | a qform image with a negative pixdim |
| `danielsson/int16-scaled` | pass | 9/9 | scaled int16 input |
| `danielsson/real-bold-mask` | pass | 9/9 | a BOLD brain mask (64 x 64 x 34) |
| `danielsson/real-T1w-mask` | pass | 9/9 | fMRIPrep's T1w brain mask (160 x 192 x 192) |
| `danielsson/dim2` | pass | 9/9 | ImageMath 2 |
| `danielsson/dim4` | pass | 9/9 | ImageMath 4: distances across time (TR 2 s) |
| `maurer/components` | pass | 9/9 | signed distance to seven components |
| `maurer/brain-mask` | pass | 9/9 | a brain mask |
| `maurer/foreground-2` | pass | 9/9 | foreground 2: the GM label of a 3-tissue map |
| `maurer/foreground-0.6` | pass | 9/9 | foreground 0.6 on a fractional mask (exact float equality) |
| `maurer/sparse-points` | pass | 9/9 | scattered points on an anisotropic grid |
| `maurer/empty` | pass | 9/9 | no object voxel: sqrt(FLT_MAX) everywhere |
| `maurer/all-object` | pass | 9/9 | every voxel is the foreground: -sqrt(FLT_MAX) everywhere |
| `maurer/foreground-0` | pass | 9/9 | foreground 0 on an image with exact zeros and -0.0 (equal to 0 in float) |
| `maurer/negative-pixdim` | pass | 9/9 | a qform image with a negative pixdim |
| `maurer/real-T1w-mask` | pass | 9/9 | fMRIPrep's T1w brain mask |
| `maurer/real-mni-mask` | pass | 9/9 | the MNI 2 mm brain mask |
| `maurer/dim2` | pass | 9/9 | ImageMath 2, foreground 0 |
| `maurer/dim4` | pass | 9/9 | ImageMath 4: distances across time |
| `extract-contours/labels` | pass | 9/9 | the contours of a 3-tissue map (fully connected) |
| `extract-contours/labels-faces` | pass | 9/9 | face connectivity (flag 0) |
| `extract-contours/fractional` | pass | 9/9 | values 0.3 to 2: 0.3, 0.6 and 0.999 are label 0, 1 and 1.7 are label 1 |
| `extract-contours/negative-values` | pass | 9/9 | negative values wrap to labels near 2^64 (written as 1.8446744e19) |
| `extract-contours/int32-large` | pass | 9/9 | labels up to ±2^30 |
| `extract-contours/components` | pass | 9/9 | binary components, face connectivity |
| `extract-contours/flag-not-a-number` | both-error | 1/1 | a flag that is not a number: std::stoi throws (ANTs aborts) |
| `extract-contours/real-T1w-mask` | pass | 9/9 | fMRIPrep's T1w brain mask |
| `extract-contours/dim2` | pass | 9/9 | ImageMath 2 |
| `extract-contours/dim4` | pass | 9/9 | ImageMath 4: contours across time |
| `extract-contours/float-labels-known` | pass | 10/10 | regions of 1.2 and 1.7 touching, 0.6, 0.6 against 2, and -1.5: by default every value is a label (the contours computed… |
| `extract-contours/float-labels-faces-known` | pass | 10/10 | the same with face connectivity (flag 0) |
| `threshold-at-mean/default` | pass | 9/9 | fraction 1: 1 at or above the mean |
| `threshold-at-mean/fraction-1.5` | pass | 9/9 | fraction 1.5 |
| `threshold-at-mean/fraction-0` | pass | 9/9 | fraction 0: every voxel at or above 0 |
| `threshold-at-mean/above-maximum` | both-error | 1/1 | fraction 100: the lower threshold exceeds the maximum; ITK throws (ANTs aborts) |
| `threshold-at-mean/real-T1w` | pass | 9/9 | the raw T1w |
| `threshold-at-mean/dim4` | pass | 9/9 | ImageMath 4 |
| `replace-voxel-value/labels` | pass | 9/9 | labels 1 to 2 become 7 |
| `replace-voxel-value/range` | pass | 9/9 | values in [40, 80] become -1 |
| `replace-voxel-value/empty-range` | pass | 9/9 | low above high: nothing changes (a new image without descrip) |
| `replace-voxel-value/missing-value` | both-error | 1/1 | no replacement value: ANTs reads argv[7] (null) and crashes |
| `replace-voxel-value/dim2` | pass | 9/9 | ImageMath 2 |
| `byte/head` | pass | 9/9 | the head's range stretched to 0-255, truncated |
| `byte/int16-scaled` | pass | 9/9 | a scaled int16 image |
| `byte/outliers` | pass | 9/9 | negative values and values up to 1e6 |
| `byte/constant` | pass | 9/9 | a constant image: every voxel 0 |
| `byte/zeros` | pass | 9/9 | an image of zeros |
| `byte/2d` | pass | 9/9 | a 2D image |
| `byte/4d` | pass | 9/9 | a 4D series |
| `byte/t1w` | pass | 9/9 | a raw T1w |
| `window/head` | pass | 9/9 | 20-90 mapped to 0-1 |
| `window/int32` | pass | 9/9 | large int32 values |
| `window/empty-window` | pass | 9/9 | a window of one value: values equal to it are NaN (0 / 0) |
| `window/2d` | pass | 9/9 | a 2D image |
| `window/4d` | pass | 9/9 | a 4D series |
| `window/reversed` | pass | 9/9 | a window minimum above its maximum |
| `window/reversed-output` | pass | 9/9 | an output minimum above its maximum: the contrast turned round |
| `window/three-numbers` | both-error | 1/1 | three numbers: ANTs throws std::exception |
| `sigmoid/defaults` | pass | 9/9 | alpha 1, beta 0 |
| `sigmoid/alpha-beta` | pass | 9/9 | alpha 12.5, beta 55 |
| `sigmoid/negative-alpha` | pass | 9/9 | a negative alpha: a falling sigmoid |
| `sigmoid/zero-alpha` | pass | 9/9 | alpha 0: 0, 1 and NaN where the value is beta |
| `sigmoid/2d` | pass | 9/9 | a 2D image |
| `sigmoid/4d` | pass | 9/9 | a 4D series |
| `sigmoid/t1w` | pass | 9/9 | a preprocessed T1w |
| `flatten/half` | pass | 9/9 | values above half the maximum |
| `flatten/default` | pass | 9/9 | no fraction: 1, the image itself |
| `flatten/outliers` | pass | 9/9 | outliers, a tenth of the maximum |
| `flatten/negative-fraction` | pass | 9/9 | a negative fraction |
| `flatten/2d` | pass | 9/9 | a 2D image |
| `flatten/4d` | pass | 9/9 | a 4D series |
| `finite/outliers` | pass | 9/9 | NaN and -inf (ITK's NIfTI reader makes them 0 first) |
| `finite/replacement` | pass | 9/9 | a replacement value, which ANTs ignores |
| `finite/2d` | pass | 9/9 | a 2D image |
| `finite/4d` | pass | 9/9 | a 4D series |
| `corrupt/defaults` | pass | 9/9 | noise 1, smoothing 1 (rand() is never seeded: the same noise in every run) |
| `corrupt/noise-only` | pass | 9/9 | noise 25, no smoothing: the image read is written |
| `corrupt/smoothing` | pass | 9/9 | noise 10, a variance of 2.5 voxels squared |
| `corrupt/large-variance` | pass | 9/9 | a variance of 800 voxels squared: ITK's kernel is NaN (ANTS-14) |
| `corrupt/2d` | pass | 9/9 | a 2D image |
| `corrupt/4d` | pass | 9/9 | a 4D series, smoothed along time too |
| `p-value/dof-1` | pass | 10/10 | t values from -45 to 45, 1 degrees of freedom |
| `p-value/dof-2` | pass | 10/10 | t values from -45 to 45, 2 degrees of freedom |
| `p-value/dof-7` | pass | 10/10 | t values from -45 to 45, 7 degrees of freedom |
| `p-value/dof-19` | pass | 10/10 | t values from -45 to 45, 19 degrees of freedom |
| `p-value/dof-20` | pass | 10/10 | t values from -45 to 45, 20 degrees of freedom |
| `p-value/dof-21` | pass | 10/10 | t values from -45 to 45, 21 degrees of freedom |
| `p-value/dof-120` | pass | 10/10 | t values from -45 to 45, 120 degrees of freedom |
| `p-value/dof-100000` | pass | 10/10 | t values from -45 to 45, 100000 degrees of freedom |
| `p-value/default` | pass | 9/9 | no degrees of freedom given: 1 |
| `p-value/dof-0` | pass | 9/9 | 0 degrees of freedom: a step (refused by default) |
| `p-value/2d` | pass | 9/9 | a 2D image |
| `p-value/4d` | pass | 9/9 | a 4D series |
| `histogram-match/defaults` | pass | 9/9 | 255 bins, 64 points |
| `histogram-match/bins-points` | pass | 9/9 | 32 bins, 5 points |
| `histogram-match/at-mean` | pass | 9/9 | only values above the mean |
| `histogram-match/other-grid` | pass | 9/9 | a reference of another size |
| `histogram-match/constant-source` | pass | 9/9 | a constant source |
| `histogram-match/constant-reference` | pass | 9/9 | a constant reference |
| `histogram-match/no-points` | pass | 9/9 | 0 match points |
| `histogram-match/2d` | pass | 9/9 | 2D images |
| `histogram-match/4d` | pass | 9/9 | 4D series |
| `histogram-match/t1w` | pass | 9/9 | a raw T1w to a preprocessed one |
| `neighborhood-stats/mean` | pass | 9/9 | the mean in a radius of 1 |
| `neighborhood-stats/mean-tissues` | pass | 9/9 | the mean of labels in a radius of 2 |
| `neighborhood-stats/minimum` | pass | 9/9 | the minimum in a radius of 1 |
| `neighborhood-stats/minimum-tissues` | pass | 9/9 | the minimum of labels in a radius of 2 |
| `neighborhood-stats/maximum` | pass | 9/9 | the maximum in a radius of 1 |
| `neighborhood-stats/maximum-tissues` | pass | 9/9 | the maximum of labels in a radius of 2 |
| `neighborhood-stats/variance` | pass | 9/9 | the variance in a radius of 1 |
| `neighborhood-stats/variance-tissues` | pass | 9/9 | the variance of labels in a radius of 2 |
| `neighborhood-stats/sigma` | pass | 9/9 | the sigma in a radius of 1 |
| `neighborhood-stats/sigma-tissues` | pass | 9/9 | the sigma of labels in a radius of 2 |
| `neighborhood-stats/skewness` | pass | 9/9 | the skewness in a radius of 1 |
| `neighborhood-stats/skewness-tissues` | pass | 9/9 | the skewness of labels in a radius of 2 |
| `neighborhood-stats/kurtosis` | pass | 9/9 | the kurtosis in a radius of 1 |
| `neighborhood-stats/kurtosis-tissues` | pass | 9/9 | the kurtosis of labels in a radius of 2 |
| `neighborhood-stats/entropy` | pass | 9/9 | the entropy in a radius of 1 |
| `neighborhood-stats/entropy-tissues` | pass | 9/9 | the entropy of labels in a radius of 2 |
| `neighborhood-stats/radius-0` | pass | 9/9 | radius 0: the variance of one value is NaN |
| `neighborhood-stats/radius-0-skewness` | pass | 9/9 | radius 0: skewness 0 |
| `neighborhood-stats/constant` | pass | 9/9 | a constant image: kurtosis 0 |
| `neighborhood-stats/large-radius` | pass | 9/9 | a radius of 5 on a 4-voxel cube |
| `neighborhood-stats/2d` | pass | 9/9 | a 2D image |
| `neighborhood-stats/4d` | pass | 9/9 | a 4D series: neighbours along time too |
| `neighborhood-stats/unknown` | both-error | 1/1 | statistic 9: 'Unrecognized option', exit 0 and nothing written |
| `neighborhood-stats/no-radius` | both-error | 1/1 | no radius: ANTs reads past the arguments |
| `neighborhood-stats/boldref` | pass | 9/9 | entropy of a boldref in a radius of 2 |
| `correlation-update/defaults` | pass | 9/9 | radius 2 |
| `correlation-update/radius-1` | pass | 9/9 | radius 1, an operand with zeros |
| `correlation-update/radius-0` | pass | 9/9 | radius 0: 0 everywhere |
| `correlation-update/too-large` | pass | 9/9 | a radius larger than the image: nothing changes |
| `correlation-update/larger-second` | pass | 9/9 | a larger second image, read at the first's indices |
| `correlation-update/2d` | pass | 9/9 | 2D images |
| `correlation-update/4d` | pass | 9/9 | 4D series |
| `correlation-update/one-image` | both-error | 1/1 | one image: nothing is written, exit 0 |
| `pearson/pair` | pass | 3/3 | two images |
| `pearson/masked` | pass | 3/3 | inside a mask |
| `pearson/itself` | pass | 3/3 | an image and itself |
| `pearson/empty-mask` | pass | 3/3 | an empty mask: -nan |
| `pearson/constant` | pass | 3/3 | a constant image |
| `pearson/larger-second` | pass | 3/3 | a larger second image |
| `pearson/2d` | pass | 3/3 | 2D images |
| `pearson/4d` | pass | 3/3 | 4D series |
| `pearson/probability-maps` | pass | 3/3 | real grey- and white-matter maps |
| `count-voxel-difference/mask` | pass | 3/3 | inside a mask |
| `count-voxel-difference/empty-mask` | pass | 3/3 | an empty mask: zeros |
| `count-voxel-difference/2d` | pass | 3/3 | 2D images |
| `count-voxel-difference/4d` | pass | 3/3 | 4D series |
| `count-voxel-difference/no-mask` | both-error | 1/1 | no mask: ANTs uses a null image |
| `min-max-mean/head` | pass | 3/3 | computed and not printed |
| `min-max-mean/2d` | pass | 3/3 | a 2D image |
| `min-max-mean/4d` | pass | 3/3 | a 4D series |
| `min-max-mean/zeros` | both-error | 1/1 | an image of zeros: ITK throws (a total mass of 0) |
| `where/value` | pass | 3/3 | the voxels of value 3 |
| `where/mask-tolerance` | pass | 3/3 | inside a mask, within 0.5 |
| `where/2d` | pass | 3/3 | a 2D image |
| `where/4d` | pass | 3/3 | a 4D series |
| `set-or-get-pixel/set` | pass | 9/9 | one voxel set |
| `set-or-get-pixel/set-2d` | pass | 9/9 | one voxel set in 2D |
| `set-or-get-pixel/fractional-index` | pass | 9/9 | a fractional index is truncated |
| `set-or-get-pixel/physical` | pass | 9/9 | a position in mm (an oblique grid) |
| `set-or-get-pixel/physical-2d` | pass | 9/9 | a position in mm in 2D |
| `set-or-get-pixel/get` | pass | 3/3 | Get prints nothing |
| `set-or-get-pixel/outside` | both-error | 1/1 | a voxel outside the image: nothing is written, exit 0 |
| `set-or-get-pixel/negative` | both-error | 1/1 | a negative index |
| `set-or-get-pixel/4d` | both-error | 1/1 | it exists in 2D and 3D only |
| `majority-voting/three` | pass | 9/9 | three label images |
| `majority-voting/ties` | pass | 9/9 | two images: every disagreement is a tie |
| `majority-voting/four` | pass | 9/9 | four images |
| `majority-voting/2d` | pass | 9/9 | 2D images |
| `majority-voting/4d` | pass | 9/9 | 4D images |
| `majority-voting/fraction` | pass | 16/16 | a fraction of 0.9: other voxels 0, marked in a second image |
| `majority-voting/one-image` | both-error | 1/1 | one image: nothing is written, exit 0 |
| `majority-voting/negative-label` | both-error | 1/1 | a negative label |
| `majority-voting/fraction-nii` | pass | 9/9 | a fraction with an uncompressed output: ANTs names the mask ou_Maskt.nii |
| `most-likely/three` | pass | 9/9 | three probability maps above 0.2 |
| `most-likely/zero-threshold` | pass | 9/9 | a threshold of 0 |
| `most-likely/negative-threshold` | pass | 9/9 | a negative threshold: values must still be above 0 |
| `most-likely/2d` | pass | 9/9 | 2D images |
| `most-likely/4d` | pass | 9/9 | 4D images |
| `most-likely/tissues` | pass | 9/9 | real tissue maps |
| `most-likely/no-image` | both-error | 1/1 | a threshold alone: ITK cannot write an empty image |
| `average-labels/three` | both-error | 2/2 | label images: ANTs crashes at the first label |
| `average-labels/no-label` | pass | 3/3 | images without a label: nothing to write |
| `average-labels/2d` | both-error | 1/1 | 2D images |
| `values/missing-input` | both-error | 1/1 | a missing image |
| `mresample/larger-to-head` | pass | 9/9 | an image of another size stretched over the head's extent |
| `mresample/same-grid` | pass | 9/9 | an image of the same size |
| `mresample/tiny-to-series` | pass | 9/9 | 4D: a series resampled to itself (ITK's floor, ITK-01) |
| `mresample/2d` | pass | 9/9 | 2D images |
| `mresample/number` | pass | 9/9 | a number: an image of zeros |
| `extract-slice/first` | pass | 9/9 | slice 0 of an oblique volume |
| `extract-slice/middle` | pass | 9/9 | slice 13 |
| `extract-slice/volume` | pass | 9/9 | a volume of a 4D series |
| `extract-slice/row` | pass | 9/9 | a row of a 2D image: a 1D image |
| `extract-slice/row-reversed` | pass | 9/9 | a row of a 2D image whose first axis runs to the left: the unused direction of the 1D image stays +0 |
| `extract-slice/row-reversed-x` | pass | 9/9 | a row of a 2D image whose first axis runs to the left: the unused direction of the 1D image stays +0 |
| `extract-slice/las` | pass | 9/9 | a left-handed grid |
| `extract-slice/sagittal` | both-error | 1/1 | a sagittal volume: the slice's direction is singular, ITK throws |
| `extract-slice/beyond` | both-error | 1/1 | a slice beyond the last: nothing is written, exit 0 |
| `extract-slice/negative` | both-error | 1/1 | slice -1 |
| `extract-slice/bold` | pass | 9/9 | a volume of a real BOLD series |
| `set-time-spacing/series` | pass | 9/9 | a TR of 0.8 s |
| `set-time-spacing/default` | pass | 9/9 | no spacing: 1 |
| `set-time-spacing/3d` | pass | 9/9 | 3D: the slice thickness |
| `set-time-spacing/2d` | pass | 9/9 | a 2D image |
| `set-time-spacing/zero` | both-error | 1/1 | a spacing of 0: ITK throws |
| `set-time-spacing/negative` | both-error | 1/1 | a negative spacing: ITK throws |
| `simplified-header/oblique` | pass | 9/9 | an oblique head: the nearest axes, the origin at two decimals |
| `simplified-header/45-degrees` | pass | 9/9 | a rotation of 45 degrees: four elements round to 1 or -1, no direction |
| `simplified-header/negative-pixdim` | pass | 9/9 | a flipped axis |
| `simplified-header/sagittal` | pass | 9/9 | a sagittal volume |
| `simplified-header/4d` | pass | 9/9 | a 4D series |
| `simplified-header/2d` | pass | 9/9 | a 2D image |
| `coordinates/head` | pass | 23/23 | the coordinates of a 3D image, one image per axis |
| `coordinates/series` | pass | 30/30 | the coordinates of a 4D image, one image per axis |
| `coordinates/slice` | pass | 16/16 | the coordinates of a 2D image, one image per axis |
| `make-image/3d` | pass | 9/9 | 10 x 11 x 12 zeros |
| `make-image/2d` | pass | 9/9 | 10 x 11 zeros |
| `make-image/4d` | pass | 9/9 | 4D zeros |
| `make-image/missing-size` | both-error | 1/1 | two sizes in 3D: the third is 0 |
| `stack/3d` | pass | 9/9 | three volumes along z |
| `stack/4d` | pass | 9/9 | two series of different lengths |
| `stack/2d` | pass | 9/9 | two 2D images |
| `stack/one` | pass | 9/9 | one image |
| `stack/other-grid` | both-error | 1/1 | another grid: nothing is written, exit 0 |
| `stack/other-direction` | both-error | 1/1 | another direction: nothing is written, exit 0 |
| `stack2/3d` | pass | 9/9 | two volumes: the output's direction is the identity |
| `stack2/different-sizes` | pass | 9/9 | a larger second image: each at the start of the axes |
| `stack2/4d` | pass | 9/9 | two series |
| `stack2/2d` | pass | 9/9 | two 2D images of different sizes |
| `stack2/one-image` | both-error | 1/1 | one image: ANTs reads past its arguments |
| `tile/same-size` | pass | 10/10 | five images in two columns |
| `tile/different-sizes` | pass | 10/10 | images of different sizes: tiles by the last one's |
| `tile/largest-last` | pass | 10/10 | the largest image last |
| `tile/no-columns` | both-error | 1/1 | 0 columns |
| `tile/no-image` | both-error | 1/1 | no image |
| `tri-planar/defaults` | pass | 9/9 | the middle slices, a tenth of the grey levels cut at each end |
| `tri-planar/options` | pass | 9/9 | 0.02 and 0.3 cut, slices 10, 11 and 12 |
| `tri-planar/slices-outside` | pass | 9/9 | slices beyond the image: an empty panel |
| `tri-planar/crossed-clamps` | pass | 9/9 | clamps that cross |
| `tri-planar/4d` | pass | 9/9 | a series: its last volume |
| `tri-planar/template` | pass | 9/9 | the MNI template at 2 mm |
| `project/sum-0` | pass | 10/10 | the sum along axis 0 |
| `project/maximum-0` | pass | 10/10 | the maximum along axis 0 |
| `project/minimum-0` | pass | 10/10 | the minimum along axis 0 |
| `project/sum-1` | pass | 10/10 | the sum along axis 1 |
| `project/maximum-1` | pass | 10/10 | the maximum along axis 1 |
| `project/minimum-1` | pass | 10/10 | the minimum along axis 1 |
| `project/sum-2` | pass | 10/10 | the sum along axis 2 |
| `project/maximum-2` | pass | 10/10 | the maximum along axis 2 |
| `project/minimum-2` | pass | 10/10 | the minimum along axis 2 |
| `project/4d` | pass | 9/9 | the maximum over time |
| `project/2d` | pass | 9/9 | the sum of a 2D image's rows |
| `project/negative-values` | pass | 9/9 | the maximum of negative values |
| `project/unknown` | pass | 3/3 | projection 3: nothing is written, exit 0 |
| `project/no-axis` | both-error | 1/1 | axis 3 of a 3D image: ITK throws |
| `project/t1w` | pass | 9/9 | the maximum of a raw T1w along z |
| `translate/3d` | pass | 9/9 | 3.7, -2.2 and 5 mm on an oblique grid |
| `translate/zero` | pass | 9/9 | no translation |
| `translate/axis-aligned` | pass | 9/9 | along one axis of an aligned grid |
| `translate/2d` | pass | 9/9 | a 2D image |
| `translate/4d` | pass | 9/9 | a 4D series, in time too |
| `translate/beyond` | pass | 9/9 | beyond the image: zeros |
| `translate/two-numbers` | both-error | 1/1 | two numbers in 3D: ANTs reads past its arguments |
| `translate/one-number` | both-error | 1/1 | one number in 3D: nothing is written, exit 0 |
| `center/head` | pass | 9/9 | a head centred on a larger grid |
| `center/finer` | pass | 9/9 | onto a finer grid: gaps between the voxels |
| `center/2d` | pass | 9/9 | 2D images |
| `center/4d` | pass | 9/9 | 4D series |
| `center/empty` | pass | 9/9 | an image of zeros has no centre: zeros |
| `replicate/3d` | pass | 9/9 | a volume 4 times, a TR of 2.5 s |
| `replicate/2d` | pass | 9/9 | a 2D image to 3D |
| `replicate/4d` | pass | 9/9 | a series to 5D |
| `replicate/two-numbers` | both-error | 1/1 | no origin: ANTs reads past its arguments |
| `replicate/one-number` | both-error | 1/1 | one number: nothing is written, exit 0 |
| `replicate/zero-spacing` | both-error | 1/1 | a spacing of 0: ITK throws |
| `shift-slices/default` | pass | 9/9 | one volume later |
| `shift-slices/axis` | pass | 9/9 | 7 voxels along y |
| `shift-slices/more-than-once` | pass | 9/9 | a shift longer than the axis |
| `shift-slices/negative` | pass | 10/10 | -1: ANTs shifts by 4294967295 modulo the axis |
| `shift-slices/negative-power-of-two` | pass | 9/9 | -1 on an axis of 32: the same either way |
| `shift-slices/2d` | pass | 9/9 | a 2D image |
| `vector-to-image/mask` | pass | 9/9 | a 2D image's values in a mask |
| `vector-to-image/2d` | pass | 9/9 | 2D |
| `vector-to-image/4d` | pass | 9/9 | 4D |
| `image-to-file/mask` | pass | 3/3 | the values in a mask |
| `image-to-file/outliers` | pass | 3/3 | large, negative and small values |
| `image-to-file/2d` | pass | 3/3 | 2D |
| `image-to-file/4d` | pass | 3/3 | 4D |
| `image-to-file/no-mask` | both-error | 1/1 | without its optional mask ANTs crashes |
| `nvols/series` | pass | 3/3 | the number of volumes, which ANTs does not print |
| `pcasl/nothing` | pass | 3/3 | an operation whose call is commented out |
| `series-mask/mask` | pass | 9/9 | a mask of fractions and zeros |
| `series-mask/other-size` | pass | 9/9 | a mask of 4 x 4 x 4 voxels: only the voxels they share |
| `series-mask/no-mask` | both-error | 1/1 | no mask: nothing is written, exit 0 |
| `series-mask/bold` | pass | 9/9 | a real BOLD series in its brain mask |
| `series-assemble/three` | pass | 9/9 | three volumes, a TR of 2.2 s, from 0.7 s |
| `series-assemble/one` | pass | 9/9 | one volume |
| `series-assemble/smaller-second` | pass | 9/9 | a second volume of 4 x 4 x 4 voxels: zeros around it |
| `series-assemble/zero-spacing` | both-error | 1/1 | a TR of 0: ITK throws |
| `series-assemble/no-volume` | both-error | 1/1 | no volume: nothing is written, exit 0 |
| `series-disassemble/series` | pass | 37/37 | five volumes |
| `series-disassemble/sagittal` | pass | 16/16 | sagittal volumes: a regular block of the direction |
| `series-subset/three-of-five` | pass | 23/23 | volumes 0, 1 and 3 of 5 |
| `series-subset/more-than-there-are` | pass | 37/37 | 9 of 5: every volume |
| `series-subset/none` | pass | 3/3 | 0 volumes: nothing is written, exit 0 |
| `series-subtraction/pairs` | pass | 9/9 | five volumes: two pairs, the last volume left out |
| `series-subtraction/mean` | pass | 9/9 | the mean of the pairs, which ANTs divides by 3 |
| `series-subtraction/mean-0` | pass | 9/9 | a mean flag of 0 |
| `series-subtraction/one-volume` | both-error | 1/1 | one volume: no pair |
| `series-split/five` | both-error | 2/2 | five volumes: ANTs aborts for every series |
| `average-over-dimension/axis-0` | pass | 10/10 | the mean along axis 0, which ANTs divides by one too many |
| `average-over-dimension/axis-1` | pass | 10/10 | the mean along axis 1, which ANTs divides by one too many |
| `average-over-dimension/axis-2` | pass | 10/10 | the mean along axis 2, which ANTs divides by one too many |
| `average-over-dimension/axis-3` | pass | 10/10 | the mean along axis 3, which ANTs divides by one too many |
| `average-over-dimension/no-axis` | both-error | 1/1 | no axis: nothing is written, exit 0 |
| `average-over-dimension/axis-9` | both-error | 1/1 | axis 9: the filter throws |
| `average-over-dimension/singular` | both-error | 1/1 | the mean of a sagittal series along z: a singular block |
| `average-over-dimension/3d-input` | pass | 9/9 | a 3D image read as one volume |
| `series-matrix/mask` | pass | 3/3 | a mask with fractions (0.5 and more is inside) |
| `series-matrix/two-dots` | both-error | 1/1 | a name with another dot: ANTs takes the extension from the first one and writes nothing (ANTS-194) |
| `series-matrix/other-extension` | both-error | 1/1 | neither .csv nor .mha: nothing is written, exit 0 |
| `series-matrix/empty-mask` | both-error | 1/1 | an empty mask: nothing is written, exit 0 |
| `series-matrix/oblique` | pass | 3/3 | an oblique series in a mask of fractions |
| `series-leverage/k-1` | pass | 4/4 | 1 neighbours: ANTs leaves out the last one (ANTS-196) |
| `series-leverage/k-2` | pass | 4/4 | 2 neighbours: ANTs leaves out the last one (ANTS-196) |
| `series-leverage/k-4` | pass | 4/4 | 4 neighbours: ANTs leaves out the last one (ANTS-196) |
| `series-leverage/k-5` | pass | 4/4 | 5 neighbours: ANTs leaves out the last one (ANTS-196) |
| `series-leverage/k-40` | pass | 4/4 | 40 neighbours: ANTs leaves out the last one (ANTS-196) |
| `series-leverage/flat` | pass | 4/4 | a series where one voxel changes |
| `series-leverage/no-k` | both-error | 1/1 | no number of neighbours: ANTs aborts |
| `series-leverage/bold` | pass | 3/3 | a real BOLD series |
| `three-tissues/labels` | pass | 3/3 | CSF 1, white matter 3 |
| `three-tissues/defaults` | pass | 3/3 | CSF 3, white matter 1 by default |
| `three-tissues/no-csf` | both-error | 1/1 | no voxel of the CSF's label: ANTs writes outside its memory and crashes |
| `three-tissues/no-white-matter` | both-error | 1/1 | no voxel of the white matter's label: nothing is written, exit 0 |
| `three-tissues/smaller-labels` | both-error | 1/1 | labels of 4 x 4 x 4 voxels (ANTS-07) |
| `comp-corr/default` | pass | 17/17 | four components of the most variable voxels |
| `comp-corr/two` | pass | 17/17 | two components |
| `comp-corr/other-labels` | both-error | 1/1 | labels 0 to 3: ANTs writes them outside its memory (ANTS-204) |
| `comp-corr/still-voxels` | pass | 15/15 | voxels that never change: random numbers in ANTs (ANTS-204) |
| `comp-corr/no-brain` | both-error | 1/1 | no voxel of label 1: nothing is written, exit 0 |
| `comp-corr/bold` | pass | 17/17 | a real BOLD series in its brain mask |
| `perfusion/pasl/control-first` | pass | 13/13 | the control first, no M0 image: 2800 |
| `perfusion/pasl/m0` | pass | 13/13 | the label first, an M0 image with zeros: ANTs uses its zeros only and writes NaN there (ANTS-200 to 202) |
| `perfusion/pasl/one-slice` | pass | 13/13 | a series of one slice (-d 3) and an odd number of volumes |
| `perfusion/pasl/no-flag` | both-error | 1/1 | without the flag of the first volume: ANTs aborts |
| `perfusion/pcasl/control-first` | pass | 13/13 | the control first, no M0 image: 2800 |
| `perfusion/pcasl/m0` | pass | 13/13 | the label first, an M0 image with zeros: ANTs uses its zeros only and writes NaN there (ANTS-200 to 202) |
| `perfusion/pcasl/one-slice` | pass | 13/13 | a series of one slice (-d 3) and an odd number of volumes |
| `perfusion/pcasl/no-flag` | both-error | 1/1 | without the flag of the first volume: ANTs aborts |
| `perfusion/pasl/odd` | pass | 13/13 | an odd number of volumes: the last one has no pair |
| `perfusion/pasl/parameter-list` | pass | 12/12 | the parameter list of ANTs' help, which ANTs ignores (ANTS-205) |
| `pasl-quantify/defaults` | both-error | 2/2 | a 4D difference, the help's parameters: ANTs aborts for every image (ANTS-203) |
| `pasl-quantify/parameters` | both-error | 2/2 | a 3D difference, TI2 and SliceDelay given |
| `pasl-quantify/unknown-parameter` | both-error | 1/1 | a parameter ANTs does not know and ignores (ANTS-205) |
| `perfusion/pasl/truth` | pass | 13/13 | a known flow, 100 pairs with noise (ANTS-200, ANTS-201) |
| `perfusion/pcasl/truth` | pass | 13/13 | a known flow, 100 pairs with noise (ANTS-200, ANTS-201) |
| `pasl-quantify/truth` | both-error | 2/2 | a known flow, 100 pairs with noise: ANTs aborts for every image (ANTS-203) |
| `transfer-ratio/whole` | pass | 9/9 | ratios below 0 and above 1, both images 0 (ANTS-202) |
| `transfer-ratio/mask` | pass | 9/9 | with a mask |
| `transfer-ratio/one-image` | both-error | 1/1 | one image: nothing is written, exit 0 |
| `interpolation-subtraction/linear` | pass | 28/28 | linear: the difference, the control and the label (ANTS-197: ANTs' label stands one TR too late) |
| `interpolation-subtraction/sinc` | pass | 27/27 | sinc: the difference, the control and the label (ANTS-197: ANTs' label stands one TR too late) |
| `interpolation-subtraction/bspline` | pass | 27/27 | bspline: the difference, the control and the label (ANTS-197: ANTs' label stands one TR too late) |
| `interpolation-subtraction/default` | pass | 9/9 | no interpolation named: linear |
| `interpolation-subtraction/mean` | pass | 11/11 | the mean of the differences |
| `interpolation-subtraction/unknown` | pass | 9/9 | an unknown interpolation, linear in ANTs (ANTS-205) |
| `interpolation-subtraction/odd` | both-error | 2/2 | an odd number of volumes: ANTs writes outside its memory (ANTS-198) |
| `interpolation-subtraction/control-only` | both-error | 1/1 | the control series without the label's: ANTs aborts (ANTS-198) |
| `slice-timing/linear` | both-error | 3/3 | 0.3: ANTs writes nothing for any series (ANTS-199) |
| `slice-timing/bspline` | both-error | 3/3 | 0.3 bspline: ANTs writes nothing for any series (ANTS-199) |
| `slice-timing/bspline-5` | both-error | 3/3 | 0.3 bspline 5: ANTs writes nothing for any series (ANTS-199) |
| `slice-timing/sinc` | both-error | 3/3 | 0.3 sinc: ANTs writes nothing for any series (ANTS-199) |
| `slice-timing/sinc-7` | both-error | 3/3 | 0.3 sinc 7: ANTs writes nothing for any series (ANTS-199) |
| `slice-timing/default` | both-error | 1/1 | no delay: the TR over the slices |
| `slice-timing/too-long` | both-error | 2/2 | slices that do not fit in the TR: ANTs prints the times |
| `label-stats/values` | pass | 3/3 | volumes, masses and positions |
| `label-stats/no-values` | pass | 3/3 | without values: masses of 0 |
| `label-stats/fractions` | pass | 3/3 | labels with fractions, below 0 too |
| `label-stats/2d` | pass | 3/3 | a 2D image |
| `label-stats/4d` | pass | 3/3 | a 4D image |
| `label-stats/none` | pass | 3/3 | no label: the header alone |
| `label-stats/aseg` | pass | 3/3 | FreeSurfer's segmentation of a real T1w: float sums (ANTS-206) |
| `roi-statistics/values` | pass | 3/3 | four named regions |
| `roi-statistics/no-values` | pass | 3/3 | without values: the labels themselves |
| `roi-statistics/few-names` | pass | 3/3 | two names for four regions |
| `roi-statistics/gap` | pass | 3/3 | a region without a voxel: 0/0 |
| `roi-statistics/no-file` | pass | 3/3 | no file of names: the header alone |
| `roi-statistics/2d` | pass | 3/3 | a 2D image |
| `roi-statistics/4d` | pass | 3/3 | a 4D image |
| `roi-statistics/no-image` | both-error | 2/2 | without an image: ANTs prints its usage and aborts |
| `label-thickness/3d` | pass | 10/10 | five regions that touch (-d 3): ANTs counts border voxels for other labels (ANTS-207) |
| `label-thickness/2d` | pass | 10/10 | five regions that touch (-d 2): ANTs counts border voxels for other labels (ANTS-207) |
| `label-thickness/4d` | pass | 10/10 | five regions that touch (-d 4): ANTs counts border voxels for other labels (ANTS-207) |
| `label-thickness/dseg` | pass | 9/9 | a real tissue segmentation |
| `label-surface/default` | pass | 9/9 | a radius of 1 |
| `label-surface/radius-2` | pass | 9/9 | a radius of 2 |
| `label-surface/2d` | pass | 9/9 | a 2D image |
| `label-surface/4d` | pass | 9/9 | a 4D image |
| `label-overlap/dice` | pass | 18/18 | the overlaps of two segmentations |
| `label-overlap/distances` | pass | 25/25 | with the distances and their image |
| `label-overlap/2d` | pass | 25/25 | 2D images |
| `label-overlap/4d` | pass | 25/25 | 4D images |
| `label-overlap/missing-label` | pass | 18/18 | a label only one of them has |
| `label-overlap/fractions` | pass | 18/18 | labels with fractions and below 0 |
| `label-overlap/nothing-shared` | pass | 17/17 | no label in both: no table |
| `label-overlap/one-image` | both-error | 1/1 | one image: ANTs crashes |
| `label-interfaces/remove-3d` | pass | 10/10 | -d 3: ANTs removes only one side of each interface (ANTS-208) |
| `label-interfaces/remove-2d` | pass | 10/10 | -d 2: ANTs removes only one side of each interface (ANTS-208) |
| `label-interfaces/remove-4d` | pass | 10/10 | -d 4: ANTs removes only one side of each interface (ANTS-208) |
| `label-interfaces/enumerate` | both-error | 1/1 | an output in a folder: ANTs writes it, then aborts (ANTS-211) |
| `cluster-threshold/27` | pass | 9/9 | clusters of exactly the smallest size, which ANTs removes too (ANTS-210) |
| `cluster-threshold/9` | pass | 9/9 | a size no cluster has |
| `cluster-threshold/default` | pass | 9/9 | 50 voxels by default |
| `cluster-threshold/all-smaller` | pass | 9/9 | more than any cluster has: the largest stays |
| `cluster-threshold/2d` | pass | 9/9 | a 2D image |
| `staple/three` | pass | 30/30 | three segmentations |
| `staple/confidence` | pass | 30/30 | a confidence weight of 1 |
| `staple/2d` | pass | 30/30 | 2D segmentations |
| `staple/gap` | pass | 30/30 | a label nobody drew: NaN in ANTs (ANTS-195) |
| `staple/other-size` | both-error | 1/1 | segmentations of two sizes: ITK throws |
| `correlation-voting/three` | pass | 10/10 | three images, a radius of 2: ANTs leaves a product out (ANTS-209) |
| `correlation-voting/default-radius` | pass | 9/9 | a radius of 5 by default |
| `correlation-voting/2d` | pass | 9/9 | 2D images |
| `correlation-voting/constant` | pass | 9/9 | a constant image: ANTs divides by 0 and its label wins (ANTS-209) |
| `tissue-order/123` | pass | 31/31 | the tissues called 123, the priors 123 (ANTS-212: ANTs mixes three posteriors up, and leaves the labels when the first … |
| `tissue-order/132` | pass | 31/31 | the tissues called 132, the priors 123 (ANTS-212: ANTs mixes three posteriors up, and leaves the labels when the first … |
| `tissue-order/213` | pass | 31/31 | the tissues called 213, the priors 123 (ANTS-212: ANTs mixes three posteriors up, and leaves the labels when the first … |
| `tissue-order/321` | pass | 31/31 | the tissues called 321, the priors 123 (ANTS-212: ANTs mixes three posteriors up, and leaves the labels when the first … |
| `tissue-order/231` | pass | 31/31 | the tissues called 231, the priors 123 (ANTS-212: ANTs mixes three posteriors up, and leaves the labels when the first … |
| `tissue-order/312` | pass | 31/31 | the tissues called 312, the priors 123 (ANTS-212: ANTs mixes three posteriors up, and leaves the labels when the first … |
| `tissue-order/few-operands` | both-error | 1/1 | two priors: nothing is written, exit 0 |
| `pure-tissue/three` | pass | 9/9 | three probabilities |
| `pure-tissue/one` | pass | 9/9 | one probability: itself |
| `pure-tissue/2d` | pass | 9/9 | 2D images |
| `pure-tissue/real` | pass | 9/9 | a real T1w's tissue maps |
| `cluster-threshold/4d` | pass | 9/9 | a 4D image |
| `correlation-voting/4d` | pass | 9/9 | 4D images |
| `pure-tissue/4d` | pass | 9/9 | 4D images |
| `tissue-order/2d` | pass | 30/30 | 2D images |
| `dimensions/+-2d` | pass | 9/9 | + in 2D |
| `dimensions/+-4d` | pass | 9/9 | + in 4D |
| `dimensions/--2d` | pass | 9/9 | - in 2D |
| `dimensions/--4d` | pass | 9/9 | - in 4D |
| `dimensions//-2d` | pass | 9/9 | / in 2D |
| `dimensions//-4d` | pass | 9/9 | / in 4D |
| `dimensions/^-2d` | pass | 9/9 | ^ in 2D |
| `dimensions/^-4d` | pass | 9/9 | ^ in 4D |
| `dimensions/exp-2d` | pass | 9/9 | exp in 2D |
| `dimensions/exp-4d` | pass | 9/9 | exp in 4D |
| `dimensions/max-2d` | pass | 9/9 | max in 2D |
| `dimensions/max-4d` | pass | 9/9 | max in 4D |
| `dimensions/abs-2d` | pass | 9/9 | abs in 2D |
| `dimensions/abs-4d` | pass | 9/9 | abs in 4D |
| `dimensions/addtozero-2d` | pass | 9/9 | addtozero in 2D |
| `dimensions/addtozero-4d` | pass | 9/9 | addtozero in 4D |
| `dimensions/overadd-2d` | pass | 9/9 | overadd in 2D |
| `dimensions/overadd-4d` | pass | 9/9 | overadd in 4D |
| `dimensions/total-2d` | pass | 10/10 | total in 2D |
| `dimensions/total-4d` | pass | 10/10 | total in 4D |
| `dimensions/mean-2d` | pass | 10/10 | mean in 2D |
| `dimensions/mean-4d` | pass | 10/10 | mean in 4D |
| `dimensions/vtotal-2d` | pass | 9/9 | vtotal in 2D |
| `dimensions/vtotal-4d` | pass | 9/9 | vtotal in 4D |
| `dimensions/Decision-2d` | pass | 9/9 | Decision in 2D |
| `dimensions/Decision-4d` | pass | 9/9 | Decision in 4D |
| `dimensions/Neg-2d` | pass | 9/9 | Neg in 2D |
| `dimensions/Neg-4d` | pass | 9/9 | Neg in 4D |
| `dimensions/Normalize-2d` | pass | 9/9 | Normalize in 2D |
| `dimensions/Normalize-4d` | pass | 9/9 | Normalize in 4D |
| `dimensions/ThresholdAtMean-2d` | pass | 9/9 | ThresholdAtMean in 2D |
| `dimensions/ThresholdAtMean-4d` | pass | 9/9 | ThresholdAtMean in 4D |
| `dimensions/RescaleImage-2d` | pass | 9/9 | RescaleImage in 2D |
| `dimensions/RescaleImage-4d` | pass | 9/9 | RescaleImage in 4D |
| `dimensions/ReplaceVoxelValue-2d` | pass | 9/9 | ReplaceVoxelValue in 2D |
| `dimensions/ReplaceVoxelValue-4d` | pass | 9/9 | ReplaceVoxelValue in 4D |
