# antsApplyTransforms

`lx.ants.apply_transforms`, `lx.ants.apply_transforms_to_points`, `lx.ants.combine_transforms`
and `lx.transforms` (command line `larmorx ants antsApplyTransforms`): resampling through ITK
transforms and the transform outputs, as ANTs 2.6.5's `antsApplyTransforms` computes them.

The port comes first, then the program's section, the source of its reference page on the
documentation site (`python -m larmorx_validation reference`), with its options table checked
against the code; then the transform outputs, the other Python functions (points, combined
transforms, transform files), the Rust API, ANTs' and ITK's defects as the port corrects them,
the differences and the performance.

## Ports

`antsApplyTransforms` has one port, in `pip install larmorx`: **the replica** (Rust crates
`larmorx-ants`, `larmorx-interp`, `larmorx-transform`, `larmorx-io`; Apache-2.0), translated from
ANTs 2.6.5 on ITK 5.4.5. Its result does not depend on the thread count.

## `antsApplyTransforms`

<!-- reference
program: antsApplyTransforms
group: ants
original: ANTs 2.6.5
python: larmorx.ants.apply_transforms
command-line: crates/larmorx-ants/src/cli/apply_transforms.rs
records: {replica: [ants-apply-transforms]}
evidence: ants-apply-transforms
-->

`antsApplyTransforms` resamples an image onto the grid of a reference image through a chain of
ITK transforms (linear transforms, displacement fields, B-spline transforms and composites of
them), or writes the chain itself as one transform. [Transform outputs](#transform-outputs)
says how it writes the chain. fMRIPrep runs it for the masks, references, tissue maps and segmentations it moves to the
templates and the T1w, its confounds' masks and its reports' images.

### Python (`antsApplyTransforms`)

`lx.ants.apply_transforms(image, reference, transforms=(), *, invert=None, interpolation="linear", sigma=None, alpha=None, order=3, time_series=None, image_type=None, dimension=3, default_value=0.0, dtype=None, precision="float64", n_threads=1, upstream_defects="fix")`

Resamples `image` onto the grid of `reference`. Returns an `lx.Image`: float64 data (float32
with `precision="float32"`) on the reference grid, plus a time axis for a series, or a
components axis for the kinds below.

**What the image holds.** `image_type` is ANTs' `-e`:

| `image_type` | `-e` | The image | How it is resampled |
|---|---|---|---|
| `"scalar"`, `"time-series"` (the default, by the number of axes) | 0, 3 | one value per voxel, or a series of them | each volume by itself |
| `"vector"` | 1 | `dimension` components per voxel, on the image's index axes | each component, then each vector turned from the image's axes to the reference's and by the transforms' rotation |
| `"physical-vector"` | 6 | the same in physical space (LPS millimetres) | each component, then turned by the transforms' rotation |
| `"tensor"` | 2 | six components, a symmetric 3 × 3 diffusion tensor (3D only) | the six components of the tensor's logarithm, then turned so that the principal direction follows the transforms (preservation of the principal direction, Alexander et al. 2001) |
| `"multichannel"` | 4 | any number of components | each channel by itself, nothing turned |
| `"five-dimensional"` | 5 | two further axes, as AFNI's statistics have | each volume by itself |

An array holds the components along its last axis, `(x, y, z, c)` or `(x, y, z, 1, c)` as a
NIfTI file does, a tensor's six as the lower triangle row by row (`xx, yx, yy, zx, zy, zz`, NIfTI's
order). The result has the file's form, with the NIfTI intent in its header, so `.save(path)` writes
the file ANTs writes. A tensor that is exactly 0 is background: it stays out of the logarithms
and comes out as `default_value` times the identity.

**Dimensions.** `dimension=2` takes 2D images and 2D transforms (a series has its images along the
third axis); `dimension=4` takes a 4D image as *one* image, resampled in space and time through 4D
transforms. ANTs does not implement tensors in 2D, nor tensors, series and 5D images in 4D.

**Precision.** `precision="float64"` (the default) computes in double, as ANTs does by
default; `precision="float32"` computes in single precision exactly as
`antsApplyTransforms --float 1` does: the image is read as float32, transform files are read as
ITK's float reader reads them (a text file's numbers rounded once to float), points, transform
arithmetic and continuous indices are float, and the result is float32. What is float and what
stays double, step by step: [ants-float.md](../findings/ants-float.md).

**Transform order.** As with `-t`, for each point of the output grid the *first* transform
acts first. So `[warp, affine]` maps an output point `x` to `affine(warp(x))`. Equivalently,
the image moves by the affine first, then the warp; that is ANTs' "last transform is applied
first". `apply_transforms_to_points` maps points the same way.

**Files and in-memory images.** Paths are read as ITK reads them: ITK's choice between qform
and sform, and ITK's rescaling of scaled integer data through float32. This is what makes the
output match ANTs bit for bit. `lx.Image` objects, nibabel images and `(array, affine)` pairs
are placed by their affine.

```python
import larmorx as lx

# fMRIPrep's T1w → MNI (an .h5 composite: affine + warp), onto the 2 mm template grid
mni = lx.ants.apply_transforms(
    "sub-01_desc-preproc_T1w.nii.gz",
    "tpl-MNI152NLin2009cAsym_res-02_T1w.nii.gz",
    ["sub-01_from-T1w_to-MNI152NLin2009cAsym_mode-image_xfm.h5"],
    interpolation="lanczos",
    n_threads=8,
)
mni.save("sub-01_space-MNI_T1w.nii.gz")

# A 4D BOLD series into T1w space, labels with GenericLabel
bold_t1 = lx.ants.apply_transforms(bold_path, t1w_path, [xfm_txt], interpolation="lanczos")
aseg = lx.ants.apply_transforms(aseg_path, boldref_path, [xfm_txt], interpolation="genericlabel", dtype="int16")
```

### Options of `antsApplyTransforms`

| ANTs option | Python | Notes |
|---|---|---|
| `-d 2/3/4`, `--dimensionality` | `dimension=3` | ANTs' default is 3 too |
| `-i file`, `--input` | `image` | path, `lx.Image`, nibabel image or `(array, affine)` |
| `-r file`, `--reference-image` | `reference` | only its grid is used |
| `-o file`, `--output` | the result | the returned image (its `.save(path)` writes it) |
| `-o Linear[file,<invert=0>]` | (another function) | `lx.ants.combine_transforms(..., output="linear", invert_linear=...)`: [Transform outputs](#transform-outputs) |
| `-o CompositeTransform[file]` | (another function) | `lx.ants.combine_transforms(..., output="composite")`: [Transform outputs](#transform-outputs) |
| `-o DisplacementField[file]`, `-o [file,1]` | (another function) | `lx.ants.combine_transforms(..., output="displacement_field", reference=...)`: [Transform outputs](#transform-outputs) |
| `-t file` / `-t [file,1]`, `--transform` | `transforms=[file]`, `invert=[True]` | files or `lx.transforms.read(...)` lists: linear transforms, displacement fields, B-spline transforms (`BSplineTransform_double_3_3`, `_float_3_3`, as antsRegistration's `BSpline` stage writes them) and composites of them; linear transforms only can be inverted (a field or a B-spline transform has no inverse: `[file,1]` fails, as in ANTs). **Nothing is inverted by default**, unlike ANTsPy, which inverts the first of `[.mat, warp]` |
| `-t [fixed,moving,feature]` | (command line only) | a translation between the images' centres (0), intensity centroids (1) or origins (2) |
| `-t identity` | `transforms=()` | |
| `-n Linear`, `--interpolation` | `interpolation="linear"` | default |
| `-n NearestNeighbor` | `interpolation="nearest"` | |
| `-n BSpline[order]` | `interpolation="bspline"`, `order=3` | orders 0–5 |
| `-n Gaussian[sigma,alpha]` | `interpolation="gaussian"`, `sigma=`, `alpha=` | sigma in mm (one value or three); defaults: input spacing, 1 |
| `-n MultiLabel[sigma,alpha]` | `interpolation="multilabel"`, `sigma=`, `alpha=` | alpha default 4 (ANTs ignores the command line's, ANTS-33 in [Upstream defects](#upstream-defects-d13)) |
| `-n GenericLabel[Linear]` | `interpolation="genericlabel"` | `GenericLabel[NearestNeighbor]` interpolates each label's mask by nearest neighbour (ANTs ignores the parameter, ANTS-33) |
| `-n LanczosWindowedSinc` (and Cosine, Hamming, Welch, Blackman) | `interpolation="lanczos"`, `"cosine"`, `"hamming"`, `"welch"`, `"blackman"` | ANTs' names are accepted too |
| `-e 0` / `-e 3`, `--input-image-type` | `time_series=None/False/True`, or `image_type="scalar"`, `"time-series"` | 4D images are resampled volume by volume by default; `False` with 4D is an error, as `-e 0` is |
| `-e 1`, `2`, `4`, `5`, `6` (`vector`, `tensor`, `multichannel`, `five-dimensional`, `physical-vector`) | `image_type="vector"`, ... | the table above |
| `--time-index t` | `image.data[..., t]` | |
| `-f value`, `--default-value` | `default_value=` | value outside the input |
| `-u type`, `--output-data-type` | `dtype=` | `char`, `uchar`, `short`, `int`, `float`, `double`; default: the computation type (float64, or float32 with `precision="float32"`). Integers truncate toward zero; out-of-range values clamp (ANTs wraps them, ANTS-06 in [Upstream defects](#upstream-defects-d13); [finding](../findings/ants-cli.md)) |
| `--float 1` | `precision="float32"` | single precision exactly as ANTs computes it ([finding](../findings/ants-float.md)); `--float 0` is `"float64"`, the default |
| `-z`, `--static-cast-for-R` | (command line only) | accepted; it changes nothing the port writes |
| `-v 1`, `--verbose` | – | |
| `-h`, `--help` | (command line only) | ANTs' help |
| `ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS` (or `NSLOTS`, as ITK reads them) | `n_threads=1` (0 = all CPUs) | the result does not depend on it |
| `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce` ([Upstream defects](#upstream-defects-d13)) |

Images and displacement fields may be NIfTI or [another of ITK's formats](ants-image-formats.md); not
yet MINC, JPEG 2000, DICOM, Bruker and GE Signa files. MINC transform files (`.xfm`) are refused as in
ANTs, whose build has no reader or writer of them.

**The order of `-t A -t B`.** ANTs applies the last transform first *to the image*, which means that an
output point `x` takes its value from the input at `B(A(x))`: the point goes through `A`, then through
`B`. (Measured on ANTs, not assumed: images holding each voxel's own coordinate, sent through the chain,
give `B A` to 4e-16.) So a warp to the template after an affine is written `-t warp -t affine`, with the
template as the reference.

### Examples of `antsApplyTransforms`

<!-- inputs: t1w.nii.gz=head -->

```python example
import larmorx as lx

# No transform (the identity), Lanczos interpolation, onto the image's own grid.
out = lx.ants.apply_transforms("t1w.nii.gz", "t1w.nii.gz", interpolation="lanczos")
out.data.dtype  # -> dtype('float64')
```

```python example
import numpy as np
import larmorx as lx

# Three channels resampled together, onto a grid of half the voxels.
channels = np.random.default_rng(0).normal(size=(16, 16, 10, 3)).astype("float32")
grid = lx.Image(np.zeros((8, 8, 10), "uint8"), np.diag([2.0, 2.0, 1.0, 1.0]))
out = lx.ants.apply_transforms((channels, np.eye(4)), grid, image_type="multichannel")
out.shape  # -> (8, 8, 10, 1, 3)
```

```bash example
larmorx ants antsApplyTransforms -d 3 -i t1w.nii.gz -r t1w.nii.gz -t identity -n LanczosWindowedSinc -o out.nii.gz --float 1
```

### Ports of `antsApplyTransforms`

**The replica: status `validated`** against antsApplyTransforms itself (its
[record](../validation/ants-apply-transforms.md), 2026-12-24). The record covers 550 cases:
- every interpolator, in 2D, 3D and 4D;
- every kind of image `-e` names, in every dimension ANTs has it for;
- every transform type and file format, `.h5` files written by ITK (linear, inverted, float,
  six types in one composite, a dense group of nine affines, a float field) and by larmorx
  included, B-spline transforms (antsRegistration's `BSpline` stage output: text,
  MATLAB and HDF5 files, float coefficients, inside composites and chains, the inverse refused), and
  every class of linear transform ITK reads, forward and inverted, in each dimension;
- awkward geometries, output types and time series;
- real fMRIPrep derivatives;
- the 3D scalar cases again with `--float 1`, ANTs' single-precision pipeline;
- the transform outputs, every form and format, in 2D, 3D and 4D, and the errors around them;
- ANTs' menus, messages and `--verbose` text.

All 550 agree: 492 pass, 53 are errors both programs report, 5 are expected divergences (ANTs
crashes and larmorx refuses, ANTS-48, or larmorx refuses a class whose file loses its geometry,
ITK-125). Of the 200 cases of 3D scalar images and series, 185 are byte-identical to the unmodified
ANTs program, among them all 102 `--float 1` cases; the other 15 differ only where ITK calls the
platform's `exp`, `log`, `sin` or `cos` (Gaussian and windowed sinc in double), by at most about 1e-15
relative ([why](../findings/platform-math.md)). With correctly rounded maths preloaded into ANTs, all
200 are byte-identical. Of the other kinds, dimensions and classes, 240 cases compared: the 175 that
do not call the platform's maths are bit-identical to ANTs as built, the 65 that do to ANTs with
correctly rounded maths, headers and printed text included. The 52 transform-output cases write
ANTs' files: text and MATLAB byte for byte, NIfTI fields bit for bit, HDF5 dataset for dataset.
The corrected order of a chain's rotations (ANTS-187, ITK-120) is checked against ANTs itself, through
the one affine transform it collapses the chain to, and against the mapping measured from ANTs' own
resampling ([how far ANTs's directions are off](#how-far-antss-directions-are-off)). All 14 of fMRIPrep's
`--float 1` outputs in the ds000005 oracle run are byte-identical to fMRIPrep's own
([stage record](../validation/fmriprep-stages.md)). Compared with ANTs' defects reproduced
(`LARMORX_UPSTREAM_DEFECTS=reproduce`); the record's "D13 fix pass" lists what larmorx's
default changes.

**On the data panel** ([record](../validation/ants-apply-transforms-panel.md), 2026-10-26):
every antsApplyTransforms node of the fourteen finished fMRIPrep oracle runs, each replayed from
its own command line with its inputs (421 calls: masks, references, tissue maps and
segmentations to the templates and the T1w, the confounds' masks, the reports' images; 179
through fMRIPrep's `.h5` composites, 166 with `--float 1`; `Gaussian`, `MultiLabel`,
`LanczosWindowedSinc`, `Linear` and `NearestNeighbor`), and four
calls fMRIPrep never makes (the 600-volume multiband-8 series to the T1w, the raw 7 T MP2RAGE to
MNI, the stroke's lesion mask to MNI, the 82-year-old's FLAIR onto its T1w): **425 of 425
bit-identical with CORE-MATH, 329 to the unmodified ANTs**, all 167 `--float 1` calls among them
(the others where ITK calls glibc's `exp`, `log`, `sin` or `cos` in double).

## Transform outputs

`-o Linear[file,<invert>]`, `-o CompositeTransform[file]` and `-o DisplacementField[file]`
(or the older `-o [file,1]`) write the chain of `-t` transforms instead of a warped image, as
ANTs builds it (added 2026-10-16, A4 part 2). In Python, `lx.ants.combine_transforms` returns
the same transforms as `ItkTransform` objects, which `lx.transforms.write` writes.

- **The chain** holds each transform with the class ITK reads it as, in the computation type
  (`_double_3_3`, or `_float_3_3` with `--float 1`). An inverted transform (`-t [file,1]`) has
  the class ITK's inverse makes: an `AffineTransform` stays one, a `TranslationTransform` is the
  opposite translation, and every other matrix-offset class (Euler, versor, similarity, rigid)
  becomes a `MatrixOffsetTransformBase` with the inverted transform's fixed parameters (four for an
  Euler transform: its centre and its ZYX flag). A chain without parameters (no `-t`) gets the
  identity `MatrixOffsetTransformBase` ANTs adds.
- **`CompositeTransform[file]`** writes a `CompositeTransform` and the chain's transforms in
  queue order: in HDF5 (`.h5`), ITK text (`.txt`) or MATLAB (`.mat`, where ITK writes the
  composite as one variable: the components' parameters from the last to the first, then their
  fixed parameters).
- **`Linear[file,<invert>]`** collapses a chain of linear transforms into one `AffineTransform`
  (ANTs's `CollapseLinearTransforms`: centred on the last matrix-offset transform of the
  queue); with `invert` 1, its inverse, centred at 0. A chain with a displacement field or a
  B-spline transform is refused ("The transform or set of transforms is not linear.").
- **`DisplacementField[file]`** samples the chain on the reference grid (`-r`, required):
  `T(p) − p` for every voxel (ITK's `TransformToDisplacementFieldFilter`, with points in
  double; a linear chain maps each scan line's two ends and interpolates). `.h5` and `.hdf5`
  give a `DisplacementFieldTransform` file, any other name a NIfTI vector image
  (`x × y × z × 1 × 3`, intent `NIFTI_INTENT_VECTOR`, LPS vectors), as ITK writes them.
- Numbers in text files are written as ITK writes them (the shortest decimal that reads back
  to the same value: `1`, `0.1`, `1.5e-7`), a float transform's as floats; a float
  transform's MATLAB file holds its fixed parameters as floats too.
- An input image (`-i`) is read and checked as ANTs reads it, but not resampled: ANTs resamples
  it onto the reference and discards the result, so the outputs are the same.

Validated against antsApplyTransforms: the record's `transform-output` cases, every file
byte for byte (text, MATLAB), header and vectors bit for bit (NIfTI) or dataset for dataset
(HDF5, whose bytes differ only as [transforms-hdf5.md](transforms-hdf5.md) describes).

## `lx.ants.apply_transforms_to_points(points, transforms=(), *, invert=None, coordinates="lps", n_threads=1)`

Maps an `(n, 3+)` array of points (extra columns kept) through the transforms, like
`antsApplyTransformsToPoints`. ANTs works in LPS millimetres; `coordinates="ras"` takes and
returns RAS+. To move points from the moving image to the fixed one, give the inverse
transforms, as with ANTs. The points are mapped on one thread; `n_threads` (0 = all) is taken as
by every other call, and the result does not depend on it.

## `lx.ants.combine_transforms(transforms=(), *, invert=None, output="composite", ...)`

`output="composite"`, `"linear"` (with `invert_linear=`) or `"displacement_field"` (with
`reference=`, an image or a path); `precision="float32"` is `--float 1`. Returns a list of
`ItkTransform`: the `CompositeTransform` entry and the chain, the collapsed affine, or the
`DisplacementFieldTransform` (its parameters the interleaved vectors, its fixed parameters the
reference grid). `n_threads` and `upstream_defects` as for `apply_transforms`.

## `lx.transforms`

`lx.transforms.read(path)` returns the transforms stored in an ITK file as `ItkTransform`
objects (`name`, `parameters`, `fixed_parameters`). A leading `CompositeTransform` entry
nests the ones after it. `lx.transforms.write(path, transforms)` writes them.

| Format | Read | Write |
|---|---|---|
| ITK text `.txt`, `.tfm` | ✓ | ✓, numbers as ITK writes them |
| MATLAB `.mat` (ANTs' `*GenericAffine.mat`) | ✓ | ✓ (a composite as ITK writes it: one variable) |
| HDF5 `.h5` (fMRIPrep's `*_xfm.h5`) | ✓, in Rust (Python and command line) | ✓, composites and fields included, laid out as ITK 5.4.5 lays them out ([transforms-hdf5.md](transforms-hdf5.md)) |
| Displacement field `.nii`, `.nii.gz` | ✓ (LPS vectors; RAS→LPS for intent DISPVECT, as ITK) | – |

Linear classes: `AffineTransform`, `MatrixOffsetTransformBase`, `Rigid3DTransform`,
`Euler3DTransform`, `VersorRigid3DTransform`, `Similarity3DTransform`, `TranslationTransform`,
`IdentityTransform`, in float or double. Float32 parameters, as float registrations write
them, stay float32, so a 1 mm warp takes 100 MB instead of 200 MB.

## Rust

```rust
use larmorx_ants::{ApplyTransformsOptions, apply_transforms};
use larmorx_core::Precision;
use larmorx_core::defects::UpstreamDefects;
use larmorx_interp::{Interpolation, Window};
use larmorx_io::itk_transform::read_itk_transform;
use larmorx_io::nifti::{self, itk::{ItkVoxels, itk_geometry, read_itk_image}};
use larmorx_transform::TransformChain;

let image = read_itk_image("in.nii.gz", 0)?;                       // as ITK reads it
let input_grid = image.geometry.grid3().expect("non-singular grid");
let reference = itk_geometry(&nifti::read_header("ref.nii.gz")?)?;
let reference_grid = reference.grid3().expect("non-singular grid");
let chain = TransformChain::new([(read_itk_transform("xfm.mat".as_ref())?, false)])?;
let options = ApplyTransformsOptions {
    interpolation: Interpolation::WindowedSinc(Window::Lanczos),
    default_value: 0.0,
    n_threads: 0,
    precision: Precision::Double, // Precision::Float is --float 1
    upstream_defects: UpstreamDefects::Fix, // Reproduce gives ANTs' defects (D13, below)
};
// f64 values on the reference grid, x fastest (one block per volume for a series); with
// Precision::Float they are the f32 values of ANTs' float output; and the notices of the
// upstream defects met. Text transform files are read for the precision with
// larmorx_io::itk_transform::read_itk_transform_with.
let (values, notices) = match &image.voxels {
    ItkVoxels::F32(v) => apply_transforms(v, &input_grid, &reference_grid, &chain, &options)?,
    ItkVoxels::F64(v) => apply_transforms(v, &input_grid, &reference_grid, &chain, &options)?,
};
```

## Upstream defects (D13)

ANTs' and ITK's deterministic defects are corrected by default and reproduced bit for bit on
request: `upstream_defects="reproduce"` in Python, `LARMORX_UPSTREAM_DEFECTS=reproduce` on the
command line, `ApplyTransformsOptions::upstream_defects` in Rust. A warning (on the command line
a line on standard error) names the entry wherever it changed the result
([upstream-defects.md](upstream-defects.md); each entry in the
[register](../findings/upstream-defects.md)).

| ID | ANTs (what `reproduce` gives) | larmorx's default |
|---|---|---|
| ANTS-33 | an unknown `-u` name keeps the default output type; `MultiLabel[sigma,alpha]` ignores alpha (always 4); `GenericLabel[...]` ignores its parameter (always linear) | an unknown `-u` name is an error; alpha is used; `GenericLabel[Linear]` and `GenericLabel[NearestNeighbor]` interpolate each label's mask that way, any other parameter is an error |
| ANTS-06 | `-u` integer types: values out of the type's range, and NaN, are converted as x86-64 converts them (they wrap around; C++ leaves it undefined): `-u uchar` turns 400.7 into 144 and −3.7 into 253 | clamped to the range, NaN to 0, with a warning (Python's `dtype=` likewise) |
| ITK-01 | ITK's floor of a continuous index just below 0 is 0, not −1 (x86-64), in the displacement-field and windowed-sinc lookups | the exact floor; each output voxel whose lookups met a differing floor is computed again with ITK's, and the warning counts those whose value changed |
| ITK-10 | with `--float 1`, a versor transform whose axis has a norm of at least 1 can fail to load: rounded to float, the scaled axis exceeds 1 and ITK refuses it (exit 1) | the versor is computed in double and stored as float, so the transform loads |
| ANTS-187, ITK-120 | the vectors (`-e 1`, `-e 6`) and tensors (`-e 2`) of a chain of transforms are turned by the transforms' rotations in the opposite order of the mapping, so a chain and the one affine it collapses to give different directions (two rotations of about 35°: a median error of 17°) | each is turned by the chain's own rotation; a chain and its collapsed transform agree to 4e-15 |
| ANTS-188 | `-e 5` keeps, for each sub-brick, only the last volume along the fourth axis | every volume |
| ANTS-189 | `-u` is ignored for a tensor image | the tensors are written in that type |
| ANTS-190 | with `-e` other than 0, a file of another kind (a scalar image given as vectors, a series given as channels) has its first block read as if it were the kind asked for | an error that says what the file holds |
| ANTS-191 | `-d 4` with a tensor image or a series writes nothing and ends with exit status 0 | an error (exit status 1) |
| ANTS-192 | `-d 2 --time-index t` is checked against memory beyond the image's size: a valid index can be refused | the index is checked against the series, in both modes |
| ANTS-193 | without `-o`: nothing written, exit status 0 | an error |
| ITK-35 | the Jacobian of a B-spline transform is not implemented: vectors and tensors through one abort | the B-spline's own Jacobian |
| ITK-121 | the scale of a NIfTI file (`scl_slope`, `scl_inter`) with several components is applied to the first part of its voxels only (integer files: ITK works outside its memory and aborts) | to all of them |
| ITK-122 | the inverse of a `ScaleTransform` has the identity as its matrix: right for points, wrong when collapsed (`Linear[...]`) and for vectors and tensors | the inverse's own matrix |
| ITK-123 | a `Rigid3DTransform` file, which ITK writes, is not read | read |
| ITK-124 | a vector or tensor image read as a scalar image (`-e 0`, `-e 3`) gives one gray value of its first three or four components | an error |
| ANTS-03, ITK-02, ITK-08 | as for every ANTs program ([ImageMath](ants-image-math.md#upstream-defects-d13)) | as there |

### How far ANTs's directions are off

The vectors and tensors of a chain of two rotations (ANTS-187, ITK-120), beside the truth: the mapping
is measured from ANTs, by sending images of each voxel's own coordinate through the chain, and a
direction of the input must be seen turned by its inverse. The error grows with the product of the two
angles, so a warp's small local turns after a rigid step hardly show it, and two large rotations do
(`validation/investigations/ants-directions/chain_truth.py`):

| Each rotation | ANTs, vectors | ANTs, tensors | larmorx, both |
|---|---|---|---|
| 5° | 0.37° | 0.39° | 0.00° |
| 10° | 1.48° | 1.51° | 0.00° |
| 20° | 6.02° | 5.63° | 0.00° |
| 35° | 18.70° | 15.12° | 0.00° |

Without any convention of rotations: a rod drawn in an image along the vectors' direction and moved as
a picture by ANTs' chain (35° and 40°) lies 21.3° beside the direction ANTs gives the vectors, and 1.2°
beside larmorx's (the voxels' own coarseness).

## Deliberate and known differences

- **Not reproduced:** `Rigid3DTransform`'s orthogonality check (ITK refuses a non-orthogonal
  matrix; larmorx reads it as an affine), and `GenericLabel`'s merging of `−0.0` and `+0.0` into
  one label ([ants-float.md](../findings/ants-float.md), last section).
- **GenericLabel** evaluates only the labels among the 8 neighbours (ANTS-34): ITK evaluates
  every distinct value in the image and practically never finishes on an intensity image. The
  result is the same.
- **Transform outputs where ANTs crashes or aborts** (ANTS-48): larmorx refuses with a
  message, exit 1, in both D13 modes: an unknown transform file extension (ANTs aborts on an
  uncaught ITK exception), an input image without a reference, a Gaussian or MultiLabel
  interpolator without an input image, an `IdentityTransform` file collapsed by `Linear[...]`
  (ANTs crashes on each), a singular collapsed affine inverted.
- **`-e five-dimensional` with `-d 2` or `-d 4`** (ANTs crashes) is refused; so is an
  `AzimuthElevationToCartesianTransform` file (ITK-125), in both modes.
- **`-n Gaussian[0]`** and other widths of 0 are not reproduced: ANTs divides by 0 and writes what
  that leaves.
- **What ANTs does with a chain's vectors at the edges of its method**, kept (rule C): a displacement
  field turns a vector by the inverse of its Jacobian computed to first order; a five-dimensional
  output has spacing 1 along its last two axes.
- **HDF5 transform outputs** name larmorx as the system (`/OSName`, `/OSVersion`) and record
  object time 0; ITK names the machine and stamps the time ([transforms-hdf5.md](transforms-hdf5.md)).

## Performance

See [docs/benchmarks/ants-apply-transforms.md](../benchmarks/ants-apply-transforms.md).

Vectors and tensors, first estimates of 2026-12-24 on a busy machine (whole program, best of three, one
thread and four; the [benchmark suite](../benchmarks/README.md) `ants-image-math` measures them again
on a quiet one): 128 × 144 × 112 vectors through a displacement field applied twice 6.7 s and 2.4 s
against 7.6 s and 6.8 s for ANTs (which turns the vectors on one thread), tensors 4.7 s and 2.2 s
against 6.8 s and 5.3 s.
