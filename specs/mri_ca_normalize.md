# `mri_ca_normalize` (FreeSurfer 8.2.0): behaviour spec

Status: complete for the replica's scope (queue item 3.3-14: the command line, the atlas's edits, the inputs, the
segmentation-driven and the atlas-driven normalisations, what it prints and writes, every message, the exit statuses,
the defects with their switches and the validation plan, §14), a voxel-to-voxel transform or a nonlinear morph (a
`.m3z` file, §6.1; track D's relay 64). Written by the replica's author (track D, relays 63 and 64) as the spec writer:
behaviour, maths, conventions and messages, for the clean room, which works from this file, the library modules'
specs and black-box runs of the official program only:

- `specs/mri_em_register.md`: the atlas's edits shared with that program (§2: the hemispheres, the cerebellum, the
  renormalisation's file and its modes, `-example`; §2a: FLASH and parameter atlases, the FLASH file of `-flash`;
  §4a: the histogram scaling, every sample of the atlas; §6: the samples' volume);
- `specs/freesurfer-mri-ca-register.md` §3.3: the atlas's grids and coordinates, the prior of a label at a point;
- `specs/freesurfer-io.md`: the volume files, §88 one frame written, §132 the atlas file and its prior points, §136
  the command lines, §144 the transforms;
- `specs/freesurfer-volume.md`: the volume functions (named below by their section);
- `specs/freesurfer-filter.md`: §9-10 the Gaussian kernel and convolution, §24 the Voronoi diagram and the soap
  bubble, §26 the control points (from a file, the gentle search), §37 the T2 mask;
- `specs/freesurfer-maths.md`: §2.5 and §3 the matrix products, §5 the histograms;
- `specs/freesurfer-core.md`: the version options, the help, `nint`, the error messages and exit codes;
- `specs/glibc-qsort.md`: the C library's sort.

The atlas's own computations are stated here as behaviour (§6 to §10): there is no separate atlas spec yet.

Conventions: as `specs/mri_em_register.md` (C's `printf` conversions; "prints" is standard output; `double` unless
named `float`; sums from 0 in the order written; `float` arithmetic single precision with one rounding per
operation; a `float` widened to `double` is exact). `nint` is `specs/freesurfer-core.md`'s (halves away from 0;
beyond the `int` range FS-12). "Truncated" is C's conversion to `int`. `exp` and `log` are the C library's
(glibc 2.35's bits with `reproduce`, correctly rounded by default: GLIBC-07). WM = 110 (the desired white matter
intensity). The structures of the atlas pass, in this order: left cerebral white matter (2), right cerebral white
matter (41), left cerebellar white matter (7), right cerebellar white matter (46), brain stem (16); their names as
FreeSurfer's colour table gives them (`Left_Cerebral_White_Matter`, ..., `Brain_Stem`).

## 1. The command line

`mri_ca_normalize [options] <input> ... <atlas.gca> <transform> <output> ...`. The version options first
(`--version`, `--all-info`: `specs/freesurfer-core.md` §13; alone they end with status 0). Then, while the next
argument starts with `-`, one option: the text after the first dash is upper-cased in place (so every name below
matches in any case and later messages that print the option print it upper-cased), compared with the names of the
table in order, and when none matches, by its first character (the last rows). The values are the arguments after
the option, taken as given; numbers read as C's `atof` / `atoi` read them.

| Option | Values | Effect | Message (at once) |
|---|---|---|---|
| `-fsamples` | f | the samples' files (§7, §8) | `writing control points to <f>...` |
| `--help`, `--usage` | | the help, status 0 | |
| `-t2mask` | f t | the T2 mask (§3) | `using T2 volume <f> thresholded at %f to mask input volume...` |
| `-extra_norm` | e | widens the intensity limits (§9) | `expanding norm range to [%2.1f --> %2.1f]` with `(1 - e) × 0.8 × WM` and `(1 + e) × 1.2 × WM` |
| `-amask` | a f t | the T2 mask with an aparc+aseg (§3) | `using aparc+aseg vol <a> and T2 volume <f> thresholded at %f to mask input volume...` |
| `-mask` | f | the brain mask (§3) | `using MR volume <f> to mask input volume...` |
| `-aseg` | f t | the segmentation is read at once (none: `<prog>: could not read aseg volume from <f>`, `ERROR_NOFILE`); its normalisation (§5) runs before the atlas's; `t` is printed only | `using top %2.2f%% of white matter aseg volume <f> to do first pass normalization...` (`100 t`) |
| `-seg` | f | the segmentation's normalisation (§5) instead of the atlas's (no atlas, no transform read) | `using segmentation volume <f> to generate control points...` |
| `-long` | f | the control points from a segmentation (§2, §7) | `using longitudinal segmentation volume <f> to generate control points...` |
| `-noedit` | n | `n` nonzero: the mask's edited-off voxels kept (§3) | `removing edited off voxels in the mask`, with `not ` before it for a nonzero `n` |
| `-lh` | | the right hemisphere removed from the atlas | `removing right hemisphere labels` |
| `-rh` | | the left hemisphere removed | `removing left hemisphere labels` |
| `-nocerebellum` | | the cerebellum and brain stem removed (§2) | `removing cerebellum from atlas` |
| `-fonly` | f | the control-point file, and only its points (§10) | `only using control points from file <f>` |
| `-sigma` | s | the bias field's smoothing with a control-point file (§10; default 4) | `smoothing bias field with sigma = %2.1f` |
| `-dilate`, `-dilate_mask` | n | the mask dilated `n` times (`atof` truncated to an `int`) | `dilating brain mask %d times` |
| `-diag` | f | a file opened for writing and closed at the end (nothing written; none: `<prog>: could not open diag file <f> for writing`, `ERROR_NOFILE`) | `opening diag file <f> for writing` |
| `-debug_voxel` | x y z | a voxel printed (§7) | `debugging voxel (%d, %d, %d)` |
| `-debug_node` | x y z | nothing visible | `debugging node (%d, %d, %d)` |
| `-tr` | v | every input's TR replaced (§3) | `using TR=%2.1f msec` |
| `-example` | t1 seg | the atlas renormalised to an example (§4) | `using <t1> and <seg> as example T1 and segmentations respectively.` |
| `-te` | v | every input's TE replaced | `using TE=%2.1f msec` |
| `-alpha` | d | every input's flip angle replaced (degrees, kept in radians: `d × π / 180`) | `using alpha=%2.0f degrees` (the radians times `180 / π`) |
| `-nsamples` | f | the passes' samples written (§7) | `writing  transformed normalization control points to <f>...` (two blanks) |
| `-renorm`, `-renormalize` | f | the atlas renormalised to a file's intensities (§2) | `renormalizing using predicted intensity values in <f>...` |
| `-flash` | f | the atlas renormalised to FLASH tissue parameters (§4) | `using FLASH forward model and tissue parms in <f> to predict intensity values...` |
| `-prior` | p | the samples' smallest prior (default 0.6, kept as `float`) | `using prior threshold %2.2f` |
| `-novar` | | every class's covariance made 25 on the diagonal and 0 off it (§2) | `not using variance estimates` |
| first letter `R` | f | a control-point volume read (§2, §7) | `reading control point volume from <f>` |
| first letter `C` | f | the control-point volume written (§11) | `writing control point volume to <f>` |
| first letter `W` | | the passes' volumes written (§11) | |
| first letter `N` | n | the number of passes and regions per side (default 3) | `using %d regions/struct for normalization` |
| first letter `F` | f | the control-point file (§10) | `reading manually defined control points from <f>` |
| first letter `V` | n | a debugging number (nothing visible; never give it to the official program: §14) | |
| first letter `?`, `H`, `U` | | the help, status 0 | |
| first letter `P` | p | printed only | `using top %2.1f%% wm points as control points....` (`100 p`) |
| anything else | | `unknown option <the option, upper-cased, with its dash>` on standard output, status 1 | |

So `-uns` or `-hello` give the help, `-n`, `-nfoo` set the passes, `-r`, `-rx` read a control-point volume; a lone
`-` is an unknown option (`unknown option -`). Later options win over earlier ones of the same kind (one value each).

**The help** (`--help`, `--usage`, `-?`, `-h`, `-u` and the letters above): FreeSurfer's help file for this program,
rendered as `specs/freesurfer-core.md`'s help, status 0; the text is §15's **(observed)**.

**An option without its values.** An option whose values run past the end of the arguments: FreeSurfer reads its
argument list's end marker as the first missing value (a name then prints `(null)`; `atof`/`atoi` of it and the
reads of a missing file name crash) and past it the environment's strings (FS-1465, FS-1474). By default: `<prog>:
option <OPTION> needs <n> value(s)` on standard error (the option upper-cased, `n` the table's count), status 1;
`reproduce`: FreeSurfer's (names `(null)`, numbers crash with status 139, the environment's strings as empty
strings).

**The arguments after the options.** Fewer than four: `usage: <prog> [<options>] <inbrain1> <inbrain2> ... <atlas>
<transform file> <output1> <output2> ...` and a newline, as `specs/freesurfer-core.md`'s error (`ERROR_BADPARM`,
status 252; `<prog>` the program's name as invoked). The input count is `(k - 1) / 2` (integer division, `k` the
count of arguments after the options); prints `reading <n> input volume` and `s` when `n` is above 1. The inputs are
the first `n` arguments, then the atlas, the transform, then the `n` outputs. With an odd `k` (5, 7, ...) the last
output's name is missing (FS-1473): by default `<prog>: <k> arguments after the options: expected the inputs, the atlas, the
transform and as many outputs as inputs` on standard error, status 1, before anything is read; `reproduce`: the run
goes on and ends with status 139 when it writes that output (§11).

## 2. The atlas and its edits

In this order:

1. `-R`: the control-point volume read (`<prog>: could not read precomputed control points from <f>`,
   `ERROR_NOFILE`).
2. `reading atlas from '<atlas>'...` (flushed).
3. `-long f`: the segmentation read (`<prog>: could not read segmentation volume <f>`, `ERROR_NOFILE`); the
   control-point volume becomes (replacing `-R`'s) a volume of the segmentation's type, extent and header, zero,
   holding for each of the five structures, in order, the segmentation's label at the voxels of that structure's
   mask eroded twice (the mask: the segmentation's voxels of that label, binarised to 1; `freesurfer-volume.md`
   §50's erosion), added into it (`freesurfer-volume.md` §10's sum, in the segmentation's type).
4. Without `-seg`: the atlas read (`specs/freesurfer-io.md` §132's file, its messages; none: `<prog>: could not open
   GCA <atlas>.` and a newline, `ERROR_NOFILE`); `reading transform from '<transform>'...`; an atlas whose input
   count is not the inputs': `gca has <its count> frames, but <n> inputs specified` and a newline (`ERROR_BADPARM`);
   then (flushed) the transform read (§144; none: `<prog>: could not open xform file <transform>`,
   `ERROR_BADPARM`). Then `-novar`: every class's covariance 25 on the diagonal, 0 off it; `-rh`: the left
   hemisphere's labels removed, then `-lh`: the right's (`specs/mri_em_register.md` §2 item 2's removal; both may be
   given); `-nocerebellum`: labels 16, 8, 7, 46, 47 removed in that order (§2 item 3's removal) and the atlas marked as
   without cerebellum; `-renorm f`: the file read and the atlas renormalised as `specs/mri_em_register.md` §2 item 6
   says (its messages: `reading <n> labels from <f>...`, `rescaling <name> from %2.0f --> %2.0f`), each line read as
   two numbers (a label and an intensity). A line that does not give both: FreeSurfer keeps the previous line's
   numbers (FS-1471) or, on the first line, numbers never set (FS-1477); by default `<prog>: <f>: line <i> does not
   hold a label and an intensity` on standard error, status 1 (`i` from 1); `reproduce`: the previous numbers, or 0
   and 0 on the first line.
5. With `-seg` no atlas and no transform are read (the names are still required).
6. `-long`: the atlas's class means regularised (below, §6.4) with weight 0.5. With `-seg` there is no atlas:
   FreeSurfer crashes (FS-1468); by default the step is skipped (`-seg`'s normalisation uses no atlas); `reproduce`:
   status 139.

## 3. The inputs

For each input `i` in order: `reading input volume from <f>...`; the volume read (none: `<prog>: could not read input
MR volume from <f>`, `ERROR_NOFILE`); made positive (`freesurfer-volume.md` §35: its smallest value subtracted when it
is negative); when it is not the first, is not of bytes and the first is of bytes, changed to bytes
(`freesurfer-volume.md` §25's change of type, range 0 to 255, **with** the scaling: its lines `MRIchangeType: Building histogram ...` are printed). For the first input with `-C` and no
control-point volume yet (`-R`, `-long`): the control-point volume made: `float`, the input's extent, `2 n` frames
(`n` the passes, `-N`), the input's header. Then `-alpha`, `-tr`, `-te` (each when above 0) replace the input's flip
angle, TR, TE; the three are kept for the input's output (§11). The first input also makes the combined volume: the
input's type and extent, one frame per input, its header.

`-mask f` (for every input, the mask read again: `<prog>: could not open mask volume <f>.` and a newline,
`ERROR_NOFILE`): unless `-noedit` gave a nonzero number, its voxels equal to 1 (edited off) become 0
(`freesurfer-volume.md` §31's replacement); the mask closed (§50: one dilation, then one erosion); `-dilate n`:
`dilating mask %d times` and `n` dilations (§50); the input's voxels where the mask is 0 set to 0 (§50's mask with
value 0).

`-t2mask` / `-amask` (for every input): the T2 volume read (none: `<prog>: could not open T2 mask volume <name>.` and
a newline, `ERROR_NOFILE`; FreeSurfer names `-mask`'s file there, `(null)` without one: FS-1470; by default the T2
volume's name; `reproduce` FreeSurfer's); with `-amask` the aparc+aseg read (`<prog>: could not open aparc+aseg
volume <a>.` and a newline, `ERROR_NOFILE`); `freesurfer-filter.md` §37's T2 mask of the input with the threshold
and 5 mm from the exterior; then both freed (without an aparc+aseg, `MRIfree: null pointer` on standard error, as
`specs/mri_em_register.md` §2 says; FS-615 inside the mask without one).

The input then goes into frame `i` of the combined volume (`freesurfer-volume.md` §7's frame copy). After the last
input the command line (`specs/freesurfer-io.md` §136) is added to the combined volume.

## 4. The atlas mapped to the inputs, the intensity scaling

Without `-seg`:

- a parameter atlas (T1 and PD): `mapping T1/PD atlas into <frames>-dimensional FLASH space atlas`, the FLASH atlas
  made for the inputs' TRs, flip angles and TEs (`specs/mri_em_register.md` §2a's mapping, noise parameter 1: the
  new atlas with its variances raised and its singular covariances repaired, nothing more), then the histogram
  scaling (below);
- a FLASH atlas: when its input count differs from the inputs' or any input's TR, flip angle or TE differs from the
  atlas's by more than `FLT_EPSILON` (in `double`): `mapping <atlas inputs>-dimensional flash atlas into
  <n>-dimensional input space` and the atlas made for the inputs' sequences (§2a's mapping, the repair of the
  variances with it and its two lines: `average std = ...`, `... covariance matrices regularized`; with several inputs
  it finds singular covariances to repair); then `-novar` again (as §2), then the histogram scaling;
- otherwise the histogram scaling.

The histogram scaling is `specs/mri_em_register.md` §4a's, in its brain-only form (mri_em_register's default
without `-skull`): the real-data threshold is at most a quarter of the frame's largest value. Its messages: `resetting
wm mean[0]: <old> --> <new>`, ..., `scaling channel <i> by %g`. An atlas with no class of the white matter or cortex
label it measures (`-lh -rh` together remove both hemispheres) has an empty label histogram: FreeSurfer reads the
bin before its histogram (FS-22, memory contents; **(observed)** the official program then goes on and ends with
status 0); both modes read 0, noted.

Then `-example t1 seg`: the segmentation, then the T1 read (`<prog>: could not read example segmentation from <seg>`,
`<prog>: could not read example T1 from <t1>`, `ERROR_NOFILE`), `scaling atlas intensities using specified
examples...`, the segmentation's border planes (1 voxel) erased and the atlas renormalised to the example
(`specs/mri_em_register.md` §2's `-example`). Then `-flash f`: the FLASH renormalisation of §2a's `-flash_parms`
with the combined volume's TR and flip angle (the first input's, after `-tr` and `-alpha`; its messages, going
on after its errors).

## 5. The segmentation's normalisation (`-seg`, `-aseg`)

With `-seg f` (the volume read here: `<prog>: could not read segmentation volume <f>...` and a newline,
`ERROR_NOFILE`) or `-aseg`'s volume:

1. The white-matter mask: for labels 2 and 41, each label's voxels binarised to 1, eroded twice and added into a
   volume of the segmentation's type (zero at first); that volume opened **in place** (`freesurfer-volume.md` §50: one erosion,
   one dilation). The dilation writes only the box of what the erosion left, grown by one voxel, so what the mask held
   outside that box stays, thin or not (FS-338: by default a real opening, that goes; `reproduce`: it stays).
2. The destination: a zero volume like the combined volume. Each frame `f` normalised from the mask (below) into the
   destination's frame `f`, reading the combined volume.
3. The gentle control points (`freesurfer-filter.md` §26) of the destination with WM 110, 20 above, 10 below, into
   the mask (the mask's voxels equal to 1 stay; the result binarised; a mask of another type than bytes, as from a
   `float` or `int` segmentation, is read and written byte by byte: FS-587, its steps in `freesurfer-filter.md` §26). Then every voxel of the mask that rounds
   (`nint`) to a nonzero value and whose segmentation label is none of 2, 41, 7, 46, 16, 28, 60 becomes 0.
4. Each frame normalised again from this mask, in place in the destination. The destination replaces the combined
   volume. `-seg` stops here (§11: the outputs); `-aseg` goes on to §7.

**Normalising a frame from a mask** (each frame in order):

- the control voxels: the mask's voxels of value 1 or more (the rest not);
- a bias field (16-bit integers, the volume's extent): 1000 everywhere, and at each control voxel `(short) nint((float)
  (110000 / v))` (`v` the frame's value as `double`; a value of 0 gives an infinite quotient: `nint` beyond the `int`
  range, FS-12);
- over the control voxels (z, y, x order; without any only `0 of 0 control points discarded` is printed): the count, the sum of the biases (`double`) and the sum of their squares
  (each square in `float`, the sum in `double`); with any: `mean = sum / count`, `sd = sqrt(squares / count -
  mean^2)` and `bias field = %2.3f +- %2.3f` (`mean / 1000`, `sd / 1000`); each control voxel whose bias differs from
  the mean by more than `2 sd` (`fabs`, `double`) stops being a control voxel and its bias becomes 1000; `<removed> of
  <total> control points discarded`;
- the field filled by the Voronoi diagram from the control voxels (`freesurfer-filter.md` §24, 16-bit), downsampled by
  2 (`freesurfer-volume.md` §25), convolved with the Gaussian kernel of sigma 16 (at most 100 taps:
  `freesurfer-filter.md` §9-10), upsampled by 2, convolved with the kernel of sigma 2;
- each voxel (z, y, x order): `b = (float) field / 1000` (`float` division), `v × b` (`double`) written by the
  volume's type: bytes clamped to 0..255 then `nint`; 16-bit signed and unsigned: `nint` then the low 16 bits; `float`:
  the value narrowed; any other type: `GCAnormalizeSamples: unsupported input type <t>` (an error message, the
  frame not written; standard output is flushed before it, so the lines up to `... control points discarded` are kept) and FreeSurfer then crashes (FS-1476: by default, after that message, `<prog>: a volume of type
  <t> cannot be normalized from a segmentation` on standard error and status 1; `reproduce` status 139).

A volume of odd extent: the field after the down- and upsampling is one voxel short on that axis, and FreeSurfer
reads past its end for the last plane (FS-1475: by default the field's nearest voxel). `reproduce`: an odd height or depth
crashes FreeSurfer (status 139); with an odd width the field's memory lies in one piece, so the last column reads the next
row's first voxel, and 0 after the last row **(observed)**.

With both `-aseg` and `-seg`, `-aseg`'s volume is used and `-seg`'s file is never read (a name that does not exist does no
harm); the rest is `-seg`'s: no atlas, no transform, the end after this normalisation.

## 6. The atlas's coordinates and its tables

### 6.1 Voxels and prior points

The transform is an array of one voxel-to-voxel transform (`specs/freesurfer-io.md` §144) from the input's voxels to
the atlas template's, or a GCA morph (a `.m3z` file: §142, §144 item 2); its inverse is computed when it is first
needed (§144 item 4; no message): a morph's inverse index volumes on the combined volume's grid (its image's extent
must be the input's, else the program ends with item 4's message). The prior grid and the template:
`specs/freesurfer-mri-ca-register.md` §3.3. The rules below are the voxel-to-voxel transform's; **a morph** changes
only how a point crosses between the input and the template (the parts marked *Morph*).

- **A voxel to its prior point:** the voxel through the transform's matrix (§144 item 9: `float` coordinates through
  the first three rows in `float`, widened to `double`), narrowed to `float`; that template point to the prior grid
  (`specs/freesurfer-io.md` §132's rule for a template voxel: the prior grid's RAS-to-voxel matrix times the
  template's voxel-to-RAS matrix, both `float`, multiplied in `float`, applied in `float`), each coordinate rounded
  (`nint`). A point outside the prior grid is clamped into it and is "outside" (no prior there where the rule says
  so). **Its node:** the clamped prior point's node (`(int)((double) p × prior spacing / node spacing)` per axis), never
  outside. *Morph:* the voxel's coordinates (as `float`s) through the morph (§144 item 6: its inverse index volumes
  sampled trilinearly, times the spacing), that template point to the prior grid as above.
- **A prior point to a voxel:** the matrix `M` = the inverse transform's matrix times (the template's RAS-to-voxel
  matrix times the prior grid's voxel-to-RAS matrix), each product as `specs/freesurfer-maths.md` §8.1's (`float`
  matrices and sums); `(xp, yp, zp, 1)` through `M` (§8.1: each row's sum `a x + b y + c z + d` from the left in **single** precision; in double four of 246,437 samples of a head fall in another voxel) gives `float` coordinates. **Mapped strictly:** outside when a
  coordinate is below 0 or above the extent minus 1 (as `float`), the voxel `nint` of each coordinate. **Mapped by
  rounding:** the voxel `nint` of each coordinate, outside when that index lies outside the volume. *Morph:* the prior
  point to the template's voxel (the template's RAS-to-voxel matrix times the prior grid's voxel-to-RAS matrix, as
  above, applied as §144 item 9 applies a matrix: `float` coordinates through its first three rows in `float`, widened
  to `double`), each coordinate converted to `int` (truncated toward zero; NaN or a value outside the `int` range gives
  the smallest `int`, as the official x86-64 build converts), that atlas voxel through the morph (§144 item 7: its
  node's position, the node's validity **ignored**), its `float` coordinates mapped strictly or by
  rounding as above. A morph of spacing 0 or without nodes ends the program at the first point mapped (§144's FS-857
  and FS-861, both modes).
- **The prior of a label at a point** (and "no point": 1e-10): `specs/freesurfer-mri-ca-register.md` §3.3's rule
  (never 0).
- **A class at a voxel or a prior point:** the class of that label at the node (none when the node has no class of
  it).
- **The covariance's variance** of a class with one input: its single covariance; several: the diagonal.

### 6.2 Every sample

`specs/mri_em_register.md` §4a's every sample with no excluded label and an unknown spacing of 1 (each prior point
whose most likely label is not unknown alone: its prior point, label, prior (and its logarithm), class means and
covariance; `those with gc cannot be found = %d` between two lines of 38 stars when some class is missing). Each sample's voxel starts
as its prior point times the prior spacing over the template's voxel size (truncated) per axis. `using <n> sample
points...`.

### 6.3 The sample coordinates

The inverse made; with a voxel-to-voxel transform `INFO: compute sample coordinates transform`, the transform's
matrix as `specs/freesurfer-maths.md` §8.6's print gives it (5 decimals), `INFO: transform used` (a morph: only `INFO: transform used`); then each sample whose prior point maps strictly
inside the combined volume takes that voxel (the others keep theirs). A transform that is not voxel to voxel: only `INFO: transform used`, and the first mapping ends the program with
`GCApriorToSourceVoxelFloat: needs vox-to-vox transform` (`ERROR_BADPARM`; as every such error, after the C
library's message for the last error number: **(observed)** with the probe's RAS-to-RAS transform `Numerical result
out of range`, left by an earlier `exp` that underflowed, `specs/freesurfer-core.md` §2).

### 6.4 The class means regularised (`-long`)

For each label, the weighted mean of its classes' means: over the nodes (z, then y, then x) and each class of label
`l`, the weight `w` = the prior of `l` at the node's prior point (`(int)((double) node × node spacing / prior
spacing)` per axis; a point outside the prior grid: 1e-10), `float`; `W[l] += w`, `S[r][l] += m_r × w` (the product in
`float`, the sums in `double`). For each label up to the largest met whose `W` is not within `FLT_EPSILON` of 0,
`S[r][l] /= W[l]`. Then every class of a label above 0 gets `m_r = (float)(S[r][l] × 0.5 + (float)(m_r × 0.5f))`
(the first product in `double`, the second in `float`). Labels of 1000 or more (FS-1467): FreeSurfer's tables end at
999; both modes use tables that hold every label, noted.

## 7. The samples and the passes (without `-seg`)

1. Every sample (§6.2), their coordinates (§6.3).
2. `-fsamples f`: the samples' volume written to `f` (`specs/mri_em_register.md` §6's: a byte volume of the combined
   volume's extent and header, at each sample's strictly mapped voxel its label, 29 for the unknown label, 0 below;
   the sample takes that voxel); `writing samples to <f>` (flushed). The structures' own files (§8 item 5) are written anew
   at every pass: they end as the last pass leaves them.
3. `-debug_voxel x y z` (x at least 0): `source voxel (x, y, z) maps to prior (<i>, <j>, <k>)`, where `(i, j, k)` is
   the voxel's **node** (kept as FreeSurfer prints it: rule C). A voxel outside the head has its node all the same: a linear
   transform takes any coordinates.
4. For each pass `n` from 1 to `N`:
   - with `-long`: the control points read from the control-point volume's frame 0 (below), each one's means then
     set to its class's at its prior point (when the class exists; else its read mean stays);
   - with `-R`: from frame `n - 1`;
   - otherwise, for each structure in order: `finding control points in <name>....`, the structure's control points
     with `n` regions per side (§8), then the unlikely ones discarded (§9); with `-C`, the points written into the
     control-point volume's frames `n - 1` (each point's label at its voxel, in order) and `n - 1 + h` (its first
     mean), `h` = half the volume's frame count (integer division); the structures' points concatenated in order.
   - No point: `skipping region <n> with no control points detected` and the next pass. Otherwise `using <count> total
     control points for intensity normalization...`; `-nsamples f`: the points' volume written to `f` (as item 2);
     the combined volume normalised from them (§10; with `-fonly`, from the file's points only); with `-W`: `writing
     normalized volume to norm<n>.mgz...`, the result written there and the points' volume as `norm_samples<n>.mgz`
     (item 2's form, the pass's input as the volume); the result becomes the combined volume.

**Control points from a volume** (`-long`, `-R`): every voxel (x, then y, then z) whose value in the frame, truncated,
is above 0 is a control point: that label, its first mean the volume's value in frame `frame + h` (`h` = half the
frame count, integer division; with `-long` the volume has one frame, so the mean is the label's value), its voxel,
and its prior point when the voxel maps inside the prior grid (§6.1; else the point (0, 0, 0)). A frame beyond the
volume's: `specs/freesurfer-mri.md` §5 (FS-52, FS-53).

## 8. The control points of a structure

Given the pass's region count `n` and the structure's label `L`:

1. The structure's samples: every sample (§6.2) of label `L`, in order, copied (a sample moved below moves in the
   copy only); `found <k> control points for structure...`; none: nothing more (no points). With `-fsamples f`: a
   two-frame `float` volume of the combined volume's extent and header, frame 0 set to 1 at each structure sample's
   voxel, frame 1 at every voxel (x, then y, then z) the prior of `L` at that voxel's prior point (§6.1; outside:
   1e-10).
2. Their bounding box (the smallest and largest voxel coordinates; from 1000000 and -1): `bounding box (%d, %d, %d)
   --> (%d, %d, %d)`.
3. A histogram of `nbins = (int)(max - min + 1)` bins (`min`, `max` the combined volume's value range over all its
   frames, `freesurfer-volume.md` §8, `float`), and a second one for its smoothing.
4. For each region `(rx, ry, rz)` (x outermost, then y, then z; each 0 to `n - 1`), with `s` = 1 at first:
   1. The region's samples: each structure sample in order whose region `((int)(n (x - xmin) / (xmax - xmin + 1)), ...)`
      (integer arithmetic; the sample's place as it stands, moved or not, in the box of item 2, which is not made again) is this one, whose prior is at least `-prior`'s (as `double`), and:
      - the smallest prior of `L` over the prior points within `w` of its own (a cube of `2 w + 1`, the points outside the grid left out,
        its own included; `w` = 4 / (2 × the prior spacing) cut to a whole number: 1 for recon-all's atlas, whose prior points lie 2 mm apart, 2 for a spacing of 1, 0 for 4) is at least 0.5 (else frame 0 of `-fsamples`' volume gets 2 at its voxel);
      - its frame-0 value (the voxel's value) is within `[0.75 × 0.8 × WM, 1.25 × 1.2 × WM]` = `[66.00000000000001,
        165]` (`double`, so 66 is out) with one input, `[88, 132]` with several (else 3 there);
      - its neighbourhood is uniform (below) with `s`, or else the first of its 26 neighbours (and itself) in the order
        x - 1 to x + 1 outermost, then y, then z is: the sample then moves there and keeps that voxel for the rest of
        this structure's search (later tries and regions). FreeSurfer moves it by the neighbour's x and y offsets but
        gives its z the **y** offset (FS-1461), so it lands where the test did not look; by default the neighbour
        found; `reproduce` FreeSurfer's voxel. None uniform: 4 in `-fsamples`' frame 0, the sample is skipped.
      - Accepted: 5 there.
      The region's samples are tried again with `s × 1.1` (in `double`) while fewer than 8 qualified and `s < 3`
      (at most 12 tries: `s` = 1, 1.1, 1.21, ...). Fewer than 8 after the last try: the region gives nothing.
   2. **Uniform** at voxel `(x, y, z)` with `s` (`float`): the class of `L` at the voxel's node (none: not uniform);
      for each input `r`: `sigma = sqrt(variance)`, `v0` the voxel's value (the volume spec's sampler at whole
      coordinates: `freesurfer-volume.md` §18), `sigma` raised to `0.05 v0` and then lowered to `0.1 v0` when outside
      them; `t = s × sigma`; over the 3 x 3 x 3 window (x outermost, positions clamped into the volume) each value `v`
      updates the running minimum and maximum (from `v0`); not uniform as soon as `|v - v0| > t` or `max - min > t`.
   3. For each input `r` in order: the histogram cleared, its bins' values set as `specs/freesurfer-maths.md` §5.2's
      initialisation with 0 and 255 (they are not used); each region sample's value (at its voxel; a value within
      `FLT_EPSILON` of 0 removes the sample from the region, the rest keeping their order) counted in bin `(int)
      value` (FS-1462: a bin at or past `nbins`, which a volume whose smallest value is above 0 reaches, is written past
      the histogram; by default the histogram grows to hold it; `reproduce` the count dropped. That write often ends
      FreeSurfer: `double free or corruption`, status 134. **(observed)** on small heads without a voxel of 0, whatever the spacing of
      the atlas's points; the same heads with one voxel of 0 end with status 0, and every recorded head has voxels of 0); the histogram smoothed
      with sigma 2 (§5.4) and its highest peak between bins 1 and `nbins` (§5.5) is the region's mean of input `r`: **the bin's number** (from 0), not its value;
      no peak (-1): the inputs' loop stops (FS-1463: the later inputs keep the previous region's means, 0 at first,
      both modes).
   4. Every region sample takes these means. Their log probabilities: each sample's voxel becomes its prior point
      mapped by rounding (§6.1); inside: with one input `-log(sqrt(var)) - 0.5 d^2 + log(prior)` (`d^2 = (v - mean)^2 /
      var`, the difference and the quotient in `float`; several inputs: `specs/mri_em_register.md` §2a's density with
      the full covariance), clamped below at -6; outside: -1000000 (the voxel kept). Standard output is flushed.
   5. The samples ranked by log probability: the C library's sort (`specs/glibc-qsort.md`) of (index, log
      probability) pairs in increasing probability, read from the end (so equal values come in decreasing index order).
   6. The outliers: each sample of a label above 0 whose prior point maps strictly inside the volume, with its
      Mahalanobis distance there (one input: `sqrt` of `(v - mean)^2 / var` in `float`; several: `sqrt(d^T C^-1 d)`,
      a singular covariance `singular covariance matrix!`, `ERROR_BADPARM`) at least 3: label 0, log probability
      -10000000.
   7. In rank order: a sample of label 0 is skipped (with `-fsamples`, frame 0 gets 1 at the voxel of the sample at
      that **position in the region's order**, not the skipped sample's: FS-1469; by default the skipped sample's
      voxel; `reproduce` FreeSurfer's); the others are appended to the structure's control points. None used: `forcing
      use of sample <i> @ (%d, %d, %d)` (the best-ranked sample's index in the region and voxel) and that sample (label
      0) is appended.
5. With `-fsamples f`: `writing initial sample points for <name> to <base>_init_label<L>.labels.mgz` (frame 0) and
   `writing initial label priors for <name> to <base>_init_label<L>.priors.mgz` (frame 1), `<base>` = `f` without its
   extension (`specs/freesurfer-core.md` §10); each written as one frame (`specs/freesurfer-io.md` §88). The files are
   rewritten at every pass.
6. The atlas's class means put back: each control point whose label has a class at its prior point's node takes that
   class's means and covariance; the others keep the region's means. (FreeSurfer copies `k (k + 1) / 2` means for `k`
   inputs, past the arrays' ends for several inputs: FS-1472; both modes copy the `k` means and the covariance,
   noted.)

## 9. The unlikely control points discarded

For the structure's control points (none: nothing printed), `lo = (1 - e) × 0.8 × WM` and `hi = (1 + e) × 1.2 × WM`
(`e` = `-extra_norm`, 0 by default: 88 and 132; `double`, left to right). For each input `r` in order:

1. A histogram of `nint(max - min) + 1` bins over `[min, max]` (`max`, `min` the frame's value range,
   `freesurfer-volume.md` §8, `float`;
   §5.2's initialisation: `bin_size = (max - min) / (nbins - 1)`); each point's value `v` in frame `r` (with `r` above 0
   only the points whose frame-0 value lies within `[lo, hi]`) counted in bin `nint(v - min)`. Smoothed with sigma 2.
2. Repeated: the peak (one input: the last peak with a window of 7 and 0.15 of the largest count; several: the highest
   peak over every bin), its end and start (§5.5 with 0.01); `ratio` = the mean over the points of `bins[peak] /
   mean_r` (`float` quotient, `double` sum, divided by the count); the bins whose values lie between the start's and
   the end's bin values (each truncated to an `int`) cleared; after the 7th time the loop stops; it stops earlier when
   `ratio` lies within `[0.5, 2]`. No peak: FS-1463 (FreeSurfer reads before the histogram; both modes read 0).
3. When `min + start` (`float`) is below `lo`, `start = (int)(lo - min)`; when `min + end` is above `hi`, `end =
   (int)(hi - min)`; `<name>: limiting intensities to %2.1f --> %2.1f` (`min + start`, `min + end`, `float`).
4. Each point whose `v - min` (`double`) lies below `start` or above `end` gets label 0 (counted); with several inputs,
   else, each whose frame-0 value lies outside `[lo, hi]` gets label 0 (counted).

`<count> of <k> (%2.1f%%) samples deleted` (the count over every input, `100 × count / k` in `float`).

## 10. The normalisation of a pass

A copy of the combined volume; each input `r` in order normalised in place in the copy (a one-input atlas with
several frames, unreachable here, normalises each frame alone):

1. A control volume (bytes, the extent, the header) and a bias field (16-bit, the extent, the header).
2. With a control-point file (`-F`/`-fonly`): its points read and marked (`freesurfer-filter.md` §26's control points
   from a file and their adding, value 1; their messages; the file is read again for every input and pass); `c` = the
   count added. The points' values are asked of the control volume, which is still empty, so each prints `unlikely control
   point <i> - (...) =  0` (and `FS_THRESH_CTRL` would drop them all).
3. Every voxel (z, y, x order): bias 1000; at a marked voxel: with `-fonly` (the pass's points not given): `(short)
   nint((float)(110000 / v))` (`v` the frame's value); otherwise the voxel's node (§6.1) and its prior point (outside:
   the voxel left at 1000, still marked); among the node's classes whose label is 2, 41, 186, 187, 251 to 255, 28,
   60, 7, 46 or 16, the one whose prior at that point is largest (`>=`, so the last of equal ones; from 0); none: left
   at 1000; else `v` (1 when within `FLT_EPSILON` of 0), `b = (float)(1000 × ((double) mean_r / v))` (the class's
   mean `r`; the quotient and the product in `double`), clamped to `[750, 1250]`, `(short) nint(b)`.
4. The inverse transform made. Each point (in order; none with `-fonly`) whose voxel lies in the volume: label 29 or 61 become 0 (the
   point keeps it for the later inputs); a label above 0 marks the voxel and sets its bias `(short) nint(b)`, `b =
   (float)(1000 × ((double) mean_r / v))` (`v` as above, 1 for 0; no clamp); a label of 0 or below unmarks the
   voxel.
5. Over the marked voxels: `bias field = %2.3f +- %2.3f` as §5 (any marked; else only `0 of 0 control points discarded`), the voxels beyond **4** deviations
   unmarked and reset to 1000, `<removed> of <total> control points discarded`.
6. The Voronoi diagram from the marked voxels (§24). Without file points (`c` = 0): downsampled by 2, the Gaussian of
   16 (at most 100 taps), upsampled by 2; on an axis of odd extent this is one voxel short: it is copied into a zero
   field of the volume's extent (FS-1466: FreeSurfer's last plane is then 0; by default the field's last plane
   repeated; `reproduce` 0); the Gaussian of 2. With file points: the soap bubble (§24, 10 passes, no change limit) and
   the Gaussian of `-sigma` (at most 100 taps).
7. Each voxel: `b = (float) field / 1000`, `v × b` (`double`); bytes clamped to 0..255 (in `double`); the value
   narrowed to `float` and written with the volume spec's voxel setter (`freesurfer-mri.md` §5: clipped to the type's
   range, `nint` of the `float` for integer types).

## 11. The outputs

Each input's frame of the combined volume: `writing normalized volume to <output>...`; the volume's TR, flip angle and
TE set to that input's (§3), frame `i` written (`specs/freesurfer-io.md` §88; it carries the command line); failure:
`<prog>: could not write normalized volume to <output>` (`ERROR_BADFILE`). FS-1473's missing name (`reproduce`):
FreeSurfer crashes here, status 139, after the earlier outputs. Then `-C`: `writing control points to <f>` and the
control-point volume written (all its frames; `-R`'s or `-long`'s volume as read or built when they gave it; with
`-N 0` a volume of no frames: `specs/freesurfer-io.md`'s writer, FS-441). Then
`freeing GCA...` and `done.` on one line, `normalization took <m> minutes and <s> seconds.` (`s` = `nint((float) ms /
1000.0f)` of the run's milliseconds from just before the atlas's line, `m = s / 60`, `s % 60`); status 0.

`-W` writes in the working folder; `-fsamples`' extra files beside its name. `-W` also shows the library's lines of a diagnostic
setting: `MRImask(): AllowDiffGeom = 1` at the mask of §3, at the T2 mask's (`freesurfer-filter.md` §37), in the histogram scaling
(§4) and once for each of the five structures of `-long` (§2 item 3). Without `-W` none of them is printed.

## 12. Exit statuses, threads, standard output

0 on success and for the help; 1 for an unknown option and the clear errors of the default; the library's errors as
`specs/freesurfer-core.md` gives them (`ERROR_NOFILE` 255, `ERROR_BADPARM` 252, `ERROR_BADFILE` 251); `reproduce`'s
crashes 139. Standard output is the C library's buffer (4096 bytes to a pipe), flushed after the atlas's and the
transform's lines, the samples' log probabilities and every samples' volume written; a crash keeps what was flushed.
Threads: FreeSurfer runs the mask's erosions and dilations and its Gaussian convolutions of `float` volumes on several
threads; its results do not depend on the count, and neither may the clean room's.

## 13. The defects (`larmorx_core::defects`)

FS-1461 to FS-1477 (FS-1464 unused; the register's texts) and FS-338, with FS-12, FS-22, FS-52, FS-53, FS-615 and GLIBC-07
from the library modules. Each defect's `reproduce` and default as above. Kept as FreeSurfer (rule C): `-debug_voxel`
prints the node's coordinates as "prior"; `-p` is printed only; `-lh` removes the right hemisphere and `-rh` the
left; the mask is read and closed again for every input; a forced sample of label 0.

## 14. Validation plan (for the clean room)

- **The open probe** `validation/investigations/freesurfer-mri-ca-normalize-probe/` (its README): it writes its own
  small atlas (16^3 prior points of 2 voxels and 8^3 nodes of 4 over a 32^3 template, in the atlas file format of
  `specs/freesurfer-io.md` §132), a 32^3 head of the same pattern with bright vessel voxels in the white matter, a
  `float` head, a mask, a T2-like volume, a segmentation, voxel-to-voxel and RAS-to-RAS transforms, a control-point
  file, control-point volumes, renormalisation files; runs the official program (`FS_DISABLE_LANG=1`, one thread,
  through the oracle-output cache) and a candidate in both modes on every option above, the command line's failures
  and seeded combinations; `--heads` adds recon-all's call on the recorded heads, and the same call with each
  classic head's nonlinear morph (`transforms/talairach.m3z`) in place of the linear transform, with four of the
  options on one head. Never a diagnostic setting:
  `-v`/`-V`, `DIAG*` (the licence check prints the licence file from a diagnostic level of 1), nor `-diag`.
  **(observed)** the replica, 2026-12-14: seed 1 with the heads 122 cases (104 identical, 18 counted as undefined in
  FreeSurfer), seed 2 125 cases (100 identical, 25 counted); none different, the default's differences all with a
  notice (the probe's README). **(observed)** 2026-12-15, the morph's 10 cases: all identical; the default's
  differences all with a notice.
- **recon-all's recorded calls** (six classic, six v8 runs: `mri_ca_normalize -c ctrl_pts.mgz -mask brainmask.mgz
  nu.mgz <atlas> transforms/talairach.lta norm.mgz`): `norm.mgz` and `ctrl_pts.mgz` byte for byte (their command
  lines aside) in `reproduce`; standard output as recon-all's log (the time masked). The default differs by FS-1461
  and GLIBC-07 (the histogram smoothing's `exp`): on ds000005 about 4 % of the brain's voxels by 1 (the replica,
  relay 62).
- **Speed** at 1, 4 and 8 threads on the recorded call (the replica: about 16 s where FreeSurfer takes 32-33 s, the
  same at each count). **Memory** near FreeSurfer's (about 690 MiB on that call; the replica 588 MiB).

## 15. The help text **(observed)**

The official program's standard output for `-u` (the same for `--help`, `--usage`, `-h`, `-?`, `-uns`), status 0,
between the lines of `~~~` (tabs as in the output):

~~~
				Help

NAME
	mri_ca_normalize

SYNOPSIS
	mri_ca_normalize [<options>] <inbrain1> <inbrain2> ... <atlas> <xform>
	<output1> <output2> ...

DESCRIPTION
	This program creates a normalized volume using the brain volume and an
	input gca file.

POSITIONAL ARGUMENTS
	inbrain1
		input volume

	inbrain2
		input volume

	atlas
		atlas file in gca format

	xform
		tranform file in lta format

	output1
		output volume

	output2
		output volume

REQUIRED FLAGGED ARGUMENTS
	None

OPTIONAL FLAGGED ARGUMENTS
	-seg <filename>
		aseg file, to help normalization

	-sigma <bias sigma>
		smoothing sigma for bias field if control points specified 
		(def=4)

	-fsamples <filename>
		write control points to filename

	-dilate <niters>
		dilate the brain mask niters times before masking

	-nsamples <filename>
		write transformed normalization control points to filename

	-mask <mri_vol>
		use mri_vol to mask input

	-f <filename>
		define control points from filename

	-fonly <filename>
		only use control points from filename

	-diag <filename>
		write to log file

	-debug_voxel <x> <y> <z>
		debug voxel

	-debug_node <x> <y> <z>
		debug node

	-tr <float n>
		set TR in msec

	-te <float n>
		set TE in msec

	-alpha <float n>
		set alpha in radians

	-example <mri_vol> <segmentation>
		use T1 (mri_vol) and segmentation as example

	-novar
		do not use variance estimates

	-renorm <norm text file>
		renormalize using predicted intensity values in mri_vol

	-extra_norm <pctl>
		use 1+pct and 1-pct to widen the range of T1 values and reduce
		the number of rejected control points

	-flash
		use FLASH forward model to predict intensity values

	-prior <float t>
		use prior threshold t (default=.6)

	-w
		write normalized volume each nregion iteration to 
		norm(n).mgh(see -n)

	-n <int n>
		use n regions/struct for normalization

	-v <int n>
		used for debugging and diagnostics

	-p <float p>
		use top p percent(default=.25) white matter points as control 
		points

OUTPUTS
	outvol
		output volume in either mgh or mgz format

EXAMPLE 1
	mri_ca_normalize -mask -p 0.25 subject1/mri/brain subject1/mri/nu 
	single_one.gca subject1/mri/transforms/talairach_one.lta subject1/mri/
	norm_one.mgh

BUGS
	None

REPORTING
	Report bugs to <freesurfer@nmr.mgh.harvard.edu>

SEE ALSO
	**********************************************************************


~~~
