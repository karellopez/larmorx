# ITK transforms (ITK v5.4.5)

**`CompositeTransform` applies its queue back to front.** `AddTransform` appends to the
queue, and `TransformPoint` walks it from `rbegin()` (`itkCompositeTransform.hxx:61-72`).
So after `AddTransform(A); AddTransform(B)` a point maps to `A(B(x))`. *Read; verified
through antsApplyTransforms (see [ants-cli.md](ants-cli.md)).*
*larmorx:* `Transform::Composite` and `TransformChain` hold the queue and apply it the same
way.

**A composite counts as linear only when every component is linear**
(`CompositeTransform::GetTransformCategory`, `itkCompositeTransform.hxx:27`). That is what
switches `ResampleImageFilter` to its fast scan-line path. *Read.*
*larmorx:* `TransformChain::is_linear`.

**Matrix-offset transforms** map `y = M·x + offset`. `TransformPoint` computes `M·x` as a
row sum starting from 0, then adds the offset. *Read.* *larmorx:* the same, without fused
multiply-add.

**The offset subtracts the centre terms one at a time.** `ComputeOffset`
(`itkMatrixOffsetTransformBase.hxx:627-643`) computes
`offset[i] = ((t[i] + c[i]) − M[i][0]·c[0]) − M[i][1]·c[1] − M[i][2]·c[2]`. Summing `M·c` first
and subtracting once rounds differently whenever the centre is non-zero, as in every affine
antsRegistration writes. *Verified:* with the summed form, fMRIPrep's T1w → MNI `.h5`
resampling differed from ANTs by up to 3e-11 in 24 % of voxels. With ITK's order the output
is bit-identical. Text affines with a zero centre had matched either way.

**Euler angles compose as `Rz·Rx·Ry`, or `Rz·Ry·Rx` when the fourth fixed parameter is
non-zero (`ComputeZYX`).** *Read.*

**Inverses keep the class and set the matrix directly.** `MatrixOffsetTransformBase::GetInverse`
stores `M⁻¹` and `−M⁻¹·offset` without going back through the transform's parameters
(Euler angles, versor), so the inverse is exactly the inverted matrix. *Read.*

**`itk::Matrix::GetInverse` is an SVD inverse** (`vnl_matrix_inverse`, `itkMatrix.h:277`).
It runs LINPACK's `dsvdc` (f2c translation in VXL's `v3p/netlib`, with the reference BLAS
kernels), then `V · diag(1/w) · Uᵀ` through vnl's plain row-sum matrix product. Every point →
index conversion of an image uses it (`m_PhysicalPointToIndex`), and so does every inverted
affine. *Read.*

- **A cofactor inverse is not good enough.** On 200 random oblique direction × spacing
  matrices, 78 % of the entries of a cofactor inverse differed from ITK's in the last bits.
  On axis-aligned matrices the SVD is exact, so there the difference is only an ulp. That
  ulp still decides nearest-neighbour ties on half-voxel grids. *Verified* against
  SimpleITK's `TransformPhysicalPointToContinuousIndex`. Mapping the unit vectors returns
  the columns of ITK's inverse exactly.
- **larmorx ports vnl's SVD inverse operation for operation**
  (`larmorx_core::vnl_svd`). It uses only `sqrt`, which IEEE rounds exactly, so it is the
  same on every platform. 0 of 18,000 entries differ from ITK's, over 2,000 matrices:
  oblique, arbitrary rotations, LPS flips and signed permutations. *Verified.*
- In the antsApplyTransforms parity suite, bit-identical cases rose from 46 to 61 of 79.
  The cases that changed are oblique inputs, displacement fields on oblique grids, and
  inverted transforms. *Validated.*

**Displacement fields** (`DisplacementFieldTransform::TransformPoint`) map `x` to `x + d(x)`,
with `d` read by `VectorLinearInterpolateImageFunction`. That is a weighted sum over the 8
neighbours with indices clamped to the grid, in a fixed order, stopping once the weights
reach 1. Outside the field's buffer, more than half a voxel beyond the grid, the point is
returned unchanged. *Read.* *larmorx:* `field.rs`, unit-tested at the edges.

**Field fixed parameters** are 18 numbers: size (3), origin (3), spacing (3), then the
direction (9, row-major). *Read; seen in fMRIPrep `.h5` files.*

**The inverse of a `ScaleTransform` keeps the identity matrix (ITK-122).** `ScaleTransform::GetInverse`
(`itkScaleTransform.hxx:168`) sets the inverse's scales and leaves its matrix as it was made: the
identity (`ComputeMatrix`, line 241, is not called). `TransformPoint` uses the scales, so points are
right; everything that reads the matrix (a composite's collapse, `TransformVector` in a chain, tensors)
sees no scaling. *Read; verified* (`-t [scale.txt,1] -o Linear[...]` writes the identity). *larmorx:*
the matrix of the scales by default.

**A composite turns vectors and tensors in the wrong order (ANTS-187, ITK-120).** Described with
antsApplyTransforms in [ants-cli.md](ants-cli.md). *Proved without larmorx and without a convention*
(`validation/investigations/ants-directions/chain_truth.py`, after the orchestrator's own check of
2026-12-24): the mapping measured from images of the coordinates, and a rod moved as a picture; the size
of the error for small and large angles is in
[the program's page](../api/ants-apply-transforms.md#how-far-antss-directions-are-off).

**Which inverse matrix an inverse holds.** `MatrixOffsetTransformBase::GetInverse` stores the matrix
it was inverted from as the new transform's inverse matrix, not the inverse of its inverse, which
differs in the last bits. Vectors through an inverted transform use it. *Read; verified.*
*larmorx:* `LinearXfm::known_inverse`. A `CenteredEuler3DTransform`'s inverse is the exception: it
takes the angles from the inverted matrix and computes its matrix again from them.

## Transform files

**ITK's text format** has `#Insight Transform File V1.0`, then a `Transform:`,
`Parameters:` and `FixedParameters:` line for each transform. The **MATLAB v4 format** pairs
each transform's parameters (variable named after the class) with a variable named `fixed`,
little or big endian, single or double. *Read; round-trip tests.*

**HDF5 (`.h5`) composites** written by ITK, such as fMRIPrep's `*_xfm.h5`, contain
`/TransformGroup/0` with `TransformType = CompositeTransform_float_3_3`, then one group per
component, each with `TransformType`, `TransformParameters` and `TransformFixedParameters`.
Float transforms store their parameters as **float32**, chunked and gzip-compressed. One
1 mm MNI warp is 25.6 M values (≈100 MB as float32). Fixed parameters are float64. *Seen in
the testdata (`ds000005-fmriprep`, written by ITK 5.1.0).* ITK reads float32 parameters
into a double transform exactly.
*larmorx:* `ItkTransformParts::parameters` keeps float32 data as float32
(`Parameters::F32`), so a field is not doubled in memory. Values parsed from text are
double, as ANTs reads them in double mode; an earlier draft wrongly narrowed text
`_float_` fields to float32.

**`antsApplyTransforms -o CompositeTransform[out.h5] -t warp -t affine` stores the queue
`[affine, warp]`**: group 1 the affine, group 2 the field. This is the command-line order
reversed, and it is consistent with the mapping `affine(warp(x))`. *Verified*
(larmorx-testdata `transforms/composite-affine-warp.h5`).

**ITK's HDF5 writer stores object modification times**, so writing the same transform twice
gives different bytes and only the datasets are reproducible. The test-data generator
therefore compares `.h5` files by their datasets. *Verified.* larmorx's writer
(`lx.transforms.write`) gives the same bytes every time: two writes of one transform 1.5 s
apart are identical (*verified* 2026-10-11; since 2026-10-16 every object records the time 0
unless told otherwise).

**ANTs reads `.h5` composites written by larmorx.** Since 2026-10-16 `lx.transforms.write`
writes, in Rust, what ITK 5.4.5 writes on HDF5 1.12.1, byte for byte but for the object times
and the compressed chunks' bytes: variable-length ASCII `TransformType` strings, float64
contiguous fixed parameters, parameters in their stored precision in chunks of at most 1 Mi
values compressed at level 5 (as ANTs asks). Everything about ITK's HDF5 files, reading and
writing: [itk-hdf5.md](itk-hdf5.md). *Validated* (`itk-hdf5`; parity cases
`transform/chain-larmorx-written-h5` and `transform/chain-h5-larmorx-dense` of
`ants-apply-transforms`, bit-identical).

**The classes ITK reads.** `TransformFactoryBase::RegisterDefaultTransforms`
(`Modules/IO/TransformFactory/src/itkTransformFactoryBase.cxx`) lists
the classes a file may name, in the dimensions it lists them for. Missing: `Rigid3DTransform`, which
ITK itself writes (ITK-123), and 4D displacement fields (`DisplacementFieldTransform_double_4_4` is
written by antsApplyTransforms and refused by every reader). An `AzimuthElevationToCartesianTransform`
is listed, but its geometry (sample sizes, angular separations) is not among its parameters, so a
file loses it (ITK-125). *Read; verified* class by class, forward and inverted, in 2D, 3D and 4D
(33 class and dimension pairs, parity cases `classes/*`). *larmorx:* all of them, `Rigid3DTransform`
too; the azimuth one is refused, in both modes.

## Found by differential random testing (2026-10-25)

- **Four more classes evaluated.** larmorx read `QuaternionRigidTransform`,
  `ScaleVersor3DTransform`, `ScaleSkewVersor3DTransform` and `ScaleTransform` files but its
  antsApplyTransforms could not apply them (exit 1 where ANTs gives 0;
  `itk-transforms:20261025:282`). Now (`larmorx_transform::linear`): the quaternion's matrix is
  vnl's `rotation_matrix_transpose` of its conjugate, in `R`, the quaternion never normalised
  (`itkQuaternionRigidTransform.hxx`, `ComputeMatrix`); the scaled versors take the versor's
  matrix and add `scale - 1.0` to the diagonal (in double, stored as `R`) and the skews off it
  (in `R`), their versor set as Similarity3D's (`SetParameters`); `ScaleTransform` maps
  `(p - c)·s + c` axis by axis with its own `TransformPoint`, and inverts to the scales `1/s`
  about the same centre (`GetInverse`). Bit-identical to ANTs on the parity image, in double and
  with `--float 1` (permanent cases `difftest/quaternion-and-scaled-versors`,
  `difftest/float-versor-cosine`).
- **A float versor's cosine.** `Versor<float>::Set` takes `sqrt(1.0 - sinangle2 * sinangle2)`
  with `sinangle2` a float: the square in float. larmorx squared it in double, so a float
  `VersorRigid3D`, `Similarity3D` or scaled-versor transform could map points an ulp away from
  ANTs' `--float 1` (`itk-transforms:trial3:85`: 9547 of 26520 voxels up to 0.002 apart).
  Fixed; the registration crate already squared in float.
- **Shortest numbers at a tie.** ITK writes transform parameters with double-conversion's
  `ToShortest`, which at an exact tie between two shortest candidates takes the even one
  (`bignum-dtoa.cc`, "round towards even"); Rust's shortest formatting rounds up. A float
  B-spline parameter of exactly 0.173828125 was written `0.17382812` by ITK and `0.17382813` by
  larmorx (`ants-registration:20261025:165`). `larmorx_io::itk_transform::itk_number` now checks
  the exact decimal expansion of a value whose last digit is odd and takes the even candidate at
  a tie.
