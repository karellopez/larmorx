# `AntsN4BiasFieldCorrectionFs` (FreeSurfer 8.2.0): behaviour spec

Status: queue item 3.2-18 (track C relay 53): the whole program. Written by the replica's author as
the spec writer: behaviour, conventions and messages, for the clean room (`larmorx-fs-volumes`,
C3.2-12), which works from this file, the library modules' specs (`specs/freesurfer-core.md` for
FreeSurfer's argument parser of its newer programs, its help renderer, `fs::fatal` and `atoi`;
`freesurfer-io.md` for the volumes read and written; `freesurfer-mri.md` for `MRIgetVoxVal`,
`MRIsetVoxVal`, `MRIallocSequence` and `MRIcopyHeader`; `freesurfer-volume.md` for
`MRIchangeType`, `MRIbinarize` and `MRImask`), the published N4 algorithm and the behaviour spec of
ITK's N4 filter as larmorx's ITK clean room will have it (queue CP-12), and black-box runs of the
official program only.

Conventions: `%d`, `%f` are C's `printf` conversions; "prints" means standard output unless said
otherwise; numbers are IEEE binary32 (`float`) where named, else binary64 (`double`). `logf`,
`expf` and `exp` are the C library's: glibc 2.35's bits with `reproduce`, correctly rounded by
default (GLIBC-07, no notice: an iterative filter cannot tell whether a last bit moved its output).

## 1. What it does

N4 intensity non-uniformity correction (Tustison et al., *N4ITK: Improved N3 Bias Correction*,
IEEE TMI 29(6), 2010) of one 3D volume, as ITK 4.13.2's `N4BiasFieldCorrectionImageFilter`
computes it on a shrunk copy, with the bias field then evaluated on the full grid and divided out.
recon-all runs it through `mri_nu_correct.mni --ants-n4`: `-i orig.mgz -o <tmp>/nu0.mgz --dtype
uchar`.

## 2. The command line

FreeSurfer's argument parser of its newer programs (`freesurfer-core.md`): flags with a short and a
long name; its messages and statuses for a missing required input (the help, then `missing required
input '<name>'`, status 2), a missing value, an unexpected argument, a number it cannot read;
`-h`/`--help` prints the help below (status 0); `--version` and `--all-info` as alone.

| Option | Values | Meaning |
|---|---|---|
| `-i`, `--input` | 1 text, required | the input volume |
| `-o`, `--output` | 1 text, required | the output volume |
| `-m`, `--mask` | 1 text | a mask volume |
| `-s`, `--shrink` | 1 int | the shrink factor (default 4) |
| `-t`, `--iters` | 1 or more ints | the iterations of each fitting level (default `50 50 50 50`) |
| `-d`, `--dtype` | 1 text | the output type: `float` (default), `uchar`, `int`, in any case |
| `-r`, `--replace-zeros` | 3 floats | offset, scale, remask |
| `-e`, `--threads-nondetermistic` | 1 int | threads (default 1) |
| `-c`, `--rescale` | 1 or more texts | target value, segmentation, ids... |
| `--rescale-only` | none | rescale without the correction |

The help: FreeSurfer's XML help renderer on the program's help text (name
`AntsN4BiasFieldCorrectionFs`; synopsis `AntsN4BiasFieldCorrectionFs [options] -i <invol> -o
<outvol>`; the options above with the texts of the official program's `--help`, which the clean room
reads from a black-box run).

## 3. The order of the steps and their messages

1. `--rescale-only` without `--rescale`: prints `ERROR: --rescale-only specified but --rescale options
   not set`, status 1.
2. `--rescale` with fewer than 3 values: prints `--rescale requires at least 3 options`, status 1.
   Else the target is the first value read as `%lf` (0 when it does not read), the segmentation the
   second (read as a volume: status 1 after the reader's message when it cannot be read), the ids
   the others (`atoi`); prints `Rescaling <target %f> <segmentation as given> ` then each id and a
   space, then a new line.
3. `-e <n>`: above 1 prints `threads <n> > 1 -- ITK routines may be non-deterministic` (FS-1332).
4. `-d`: the value in lower case; another word than the three: `error: unrecognized target dtype
   '<lower-cased value>'` on standard error, status 1.
5. The mask is read (when given), then the input. An unreadable one: FS-1328.
6. `--rescale-only`: the rescale (§5) of the input with the mask as read (no binarisation; none when
   it could not be read, `reproduce`); `NULL`: status 1. Else the result is written (a writer's
   failure ends with its status), prints `Input rescaled. Rescaling only specified, so exiting now`
   and `AntsN4BiasFieldCorrectionFs done`, status 0.
7. `-r <offset> <scale> <remask>`: prints `Replacing zeros: offset=<offset %f> scale=<scale %f>`.
   A volume not of type `float` is converted (`MRIchangeType(..., float, 0, 1, no-scale)`) and
   `Changing type from <type code> to MRI_FLOAT` printed first. A mask of the non-zero voxels is made
   (`MRIbinarize(volume, threshold 1e-6, low 0, high 1)`: every frame). The C library's `drand48` is
   seeded with `srand48(53)`; for x, then y, then z (x outermost), each voxel of frame 0 whose mask
   value is not above 0.5 becomes `offset + scale * drand48()` (in `double`, stored as `float`), and
   is counted. Prints `Replaced <count> voxels`.
8. More than one frame: `error: input cannot be 4D (has <n> frames)` on standard error, status 1.
9. The correction (§4). ITK's refusals: FS-1330.
10. The output: a volume of the `-d` type, the input's extent, one frame, the input's header
    (`MRIcopyHeader`), each voxel `MRIsetVoxVal` of the corrected `float` (the type's clipping and
    rounding).
11. With `-r`: when voxels were replaced and the remask value is not 0, prints `Remasking <count>`
    and sets the output to 0 where the non-zero mask is 0 (`MRImask(out, mask, out, 0, 0)`); when
    voxels were replaced and it is 0, `Not remasking`; when none was, `No voxels to remask`.
12. With `--rescale`: the rescale (§5) of the output with the mask as binarised in §4; `NULL`:
    status 1.
13. Written; a writer's failure ends with its status. Prints `AntsN4BiasFieldCorrectionFs done`,
    status 0.

## 4. The correction

**The images.** The input's frame 0 as a `float` image (`MRIgetVoxVal`), index `(x, y, z)` with x
fastest; spacing the voxel sizes (as `double` of their `float`), origin 0, identity direction (the
volume's orientation is not used). With `-m`, the mask's frame 0 is first binarised in place (1
where the value is above 0, else 0; NaN gives 0) and made an image the same way (its own extent and
voxel sizes). Without `-m` every voxel is used.

**The shrink** (`ShrinkImageFilter`, one factor `f` for all axes: the `-s` int taken as `unsigned`,
0 made 1): for each axis, spacing `spacing · f`, size `floor(size / f)` (at least 1), start index
0, origin chosen so that the physical centres of the input region (`(size − 1)/2`) and the output
region coincide; output voxel `o` copies input voxel `o · f + offset`, the offset found by mapping
the output's first voxel back to an input index (rounding half up), at least 0. The mask is shrunk
the same way on its own grid.

**ITK's checks** before N4 runs (each an exception, FS-1330), in this order:
1. the shrunk image's and the shrunk mask's origins and spacings must agree within `1e-6 · ` the
   shrunk image's first spacing (absolute, per component);
2. the shrunk mask must be at least as large as the shrunk image on every axis (a larger mask is
   read at the image's indices);
3. a first fitting level of 0 iterations;
4. a shrunk axis 1 voxel long (the first fit's lattice spacing is then 0).
A voxel size of 0 in the input or the mask is refused when its image is made (before the shrink).

**N4** on the shrunk image and mask, ITK's defaults but: the levels' maximum iterations from `-t`
(negative values as `unsigned`), as many fitting levels as values, convergence threshold 0. So:
200 histogram bins, Wiener noise 0.01, bias field FWHM 0.15, cubic B-splines, 4 control points per
axis at the first level, the lattice refined to twice its resolution after every level but the
last. The voxels used are those where the mask is 1. The filter's arithmetic is ITK 4.13.2's (the
same as 5.4.5's for these computations), including its defects ANTS-38 (the histogram's range) and
ANTS-39 (the histogram's padding; 200 bins pad to 512 either way), corrected by default as
larmorx's ANTs port corrects them, reproduced with `reproduce`; and ITK's handling of the voxels
used whose value has no logarithm (0, negative, NaN), ANTS-40, which this program keeps in both
modes (FS-1335): those voxels take part in the histogram, the fit and the convergence measure with
their value as it is (0, the log of an intensity of 1); the logarithm is taken only of the values
above 0. The one-thread result whatever `-e` says.

**The full-resolution field.** The final lattice of the log bias field is evaluated as a cubic
B-spline (ITK's `BSplineControlPointImageFilter`) on the input's full grid (its size and spacing,
origin 0): each axis's parametric coordinate spans the lattice's domain from the first voxel to the
last. Each voxel: `b = (float) exp((double) field)`; the corrected value is `input / b` in `float`,
or `FLT_MAX` where `b` is within ITK's float tolerance of 0 (4 ulps or `0.1 · FLT_EPSILON`).

## 5. The rescale (`MRIrescaleBySeg`)

Of a volume `in` by a segmentation `seg` (frame 0), ids and a target, with an optional mask (frame 0):
`seg` of another width, height or depth than `in`: prints `ERROR: MRIrescaleBySeg() input/seg
dimension mismatch`, `NULL`. For x, y, z (x outermost), voxels where the mask is below 0.5 are
skipped; the label is `(int)` of `seg`'s value (FS-12 outside `int`); where it is one of the ids
the voxel is counted and each frame's value added to that frame's sum (`double`, from 0). No voxel:
prints `ERROR: MRIrescaleBySeg() no voxels found`, `NULL`. Prints `MRIrescaleBySeg() nhits=<n>`.
Each frame: `|sum| < 10e-10`: prints `ERROR: MRIrescaleBySeg(): frame <f> has 0 mean`, `NULL`; else
its scale is `target / (sum / n)`. The result has `in`'s type, extent, frames, header and pulse
parameters; each voxel `MRIsetVoxVal(value · scale)` (`double` product); voxels where the mask is
below 0.5 are 0 (FS-1329).

## 6. Defects

- **FS-1328** (an unreadable input or mask): FreeSurfer goes on without it and crashes (status 139)
  after the reader's message; with `--rescale-only` an unreadable mask is simply not used. Default:
  status 1 right after the reader's message (input or mask). `reproduce`: status 139, standard
  output only what was flushed (the reader's message on the C++ error stream flushes it).
- **FS-1329** (the rescale's mask): FreeSurfer gives the voxels outside the mask the rescaled value
  too, so the mask changes only the mean. Default: they stay 0, noted. `reproduce`: FreeSurfer's.
- **FS-1330** (ITK's exceptions): FreeSurfer aborts (status 134) with libstdc++'s message for an
  uncaught exception: `terminate called after throwing an instance of '<type>'`, a new line,
  `  what():  <file>:<line>:`, a new line, `itk::ERROR: <class>(<address>): <description>` (the
  region error without the `itk::ERROR` part), on standard error; standard output keeps only what
  was flushed. Default: `error: ITK's <class>: <description>` (or `error: ITK: <description>`),
  status 1. The exceptions (the files are the official build's, the address changes from run to
  run; larmorx's `reproduce` prints it as `0x0`):
  - origin or spacing: type `itk::ExceptionObject`, file
    `/usr/pubsw/packages/itk/4.13.2_ubuntu20/include/ITK-4.13/itkImageToImageFilter.hxx`, line 241,
    class `N4BiasFieldCorrectionImageFilter`, description `Inputs do not occupy the same physical
    space! ` and a new line, then for a differing origin `InputImage Origin: [o0, o1, o2],
    InputImage_1 Origin: [m0, m1, m2]`, a new line, a tab, `Tolerance: <t>`, a new line, then the
    same for the spacing (`InputImage Spacing: ...`), the numbers as `%.7e` (the shrunk images');
  - a smaller mask: type `itk::InvalidRequestedRegionError`, file
    `/home/rd521/4.13.2_ubuntu20/itk/4.13.2/src/ITK/Modules/Core/Common/src/itkDataObject.cxx`,
    line 393, description `Requested region is (at least partially) outside the largest possible
    region.`;
  - a first level of 0 iterations: file `.../Modules/Core/Common/src/itkProcessObject.cxx` (the same
    source tree), line 1424, class `BSplineControlPointImageFilter`, description `Input Primary is
    required but not set.`;
  - a spacing of 0: file `.../include/ITK-4.13/itkImageBase.hxx`, line 200, class `Image`,
    description `A spacing of 0 is not allowed: Spacing is [s0, s1, s2]` (`%g`): for a shrunk axis
    of 1 voxel the first lattice's spacings, each `float(shrunk spacing · (size − 1))` (0 for that
    axis); for a voxel size of 0 the image's spacings.
- **FS-1331** (a negative `-t` count): FreeSurfer runs that many iterations taken as `unsigned`
  (about 4.3 billion; with threshold 0 the level ends only if the field stops changing exactly).
  Default: `error: --iters <n>: the number of iterations cannot be negative`, status 1.
- **FS-1332** (`-e` above 1): FreeSurfer's output then depends on the thread count (the bias
  field's fit adds its points' contributions per thread). Both modes give the one-thread output,
  noted.
- **FS-1335** (ITK's ANTS-40): the zero and negative voxels used stay in N4's log image as they
  are (§4), in both modes (rule C until its effect on recon-all's later steps is measured), noted
  whenever such voxels are used; larmorx's own N4 corrects ANTS-40 by default (they are left out of
  the histogram, the fit and the measure), and the program's Rust interface can ask for that
  correction with the default mode (never the command line).
- ANTS-38, ANTS-39 (§4).

## 7. Validation plan (black box)

- The command lines: every option alone and together, values missing, unreadable files, the three
  types and others, the help; FreeSurfer's statuses and both streams.
- Small volumes of every type (zero backgrounds, constant, negative, NaN and infinite values, one
  slice, two frames), masks of the same, a larger, a smaller and another grid, every shrink factor
  from -1 to 6, one to three levels of 0 to 6 iterations, the zero replacement and the rescale:
  every byte of the output against the official program with `reproduce` (identical), and with the
  default (only where a defect named above, or the C library's last bits, change it; FS-1335 never
  does).
- The recorded heads: `-i orig.mgz -o nu0.mgz --dtype uchar` and with a `float` output, every byte
  against the official program; `mri_nu_correct.mni`'s recorded steps with the program standing in.
- `-e 4` and `-e 8` on a head: the official program's outputs differ from its one-thread output
  (FS-1332); the clean room's must not.
