# `mri_em_register` (FreeSurfer 8.2.0): behaviour spec

Status: queue items 3.3-11 to 3.3-13 (track C relays 57 and 58): the program but `-exvivo`, `-w`, `-flash`,
`-flash_parms` and FLASH or parameter atlases (relay 59). Written by the replica's author as the spec writer:
behaviour, conventions and messages, for the clean room, which works from this file, the library modules' specs
(`specs/freesurfer-core.md`: the version options, `nint`, the C library's numbers, the histograms;
`freesurfer-maths.md`: the matrices, `OpenDFPMin`'s L-BFGS; `freesurfer-mri.md` and `freesurfer-volume.md`: the
volumes, the linear transform arrays and their files, the voxel/RAS conversions, translation and rotation of a
volume, the masks; `freesurfer-filter.md`: the Gaussian kernel and convolution, the T2 mask, the control points,
the Voronoi fill; `freesurfer-io.md`: the volume files and the atlas file), the C library's `rand` (`specs/
glibc-random.md`) and black-box runs of the official program only. The atlas's own computations are stated here as
behaviour (there is no separate atlas spec yet).

Conventions: as `specs/mri_coreg.md` (C's `printf` conversions; "prints" is standard output; `double` unless named
`float`; sums from 0 in the order written). `float` arithmetic is single precision with one rounding per operation
(SSE); a `float` widened to `double` is exact. `log`, `exp`, `sqrt` as `mri_coreg.md` says (`exp` and `log` the C
library's: glibc 2.35's bits with `reproduce`, correctly rounded by default: GLIBC-07).

## 1. The command line

`mri_em_register [options] <input> ... <atlas.gca> <output>`. The version options first (`--version`,
`--all-info`: `freesurfer-core.md`). Then, while the next argument starts with `-`, one option: its name after the
dash is upper-cased in place, then compared as below (exactly, or without case where marked *, or by its first letter
at the end); standard output is flushed after each option. Fewer than three arguments left: the help text
(`mri_em_register.help.xml` rendered as `freesurfer-core.md`'s help) and status 1. The inputs are the arguments
before the last two. Then:

- `\n== Number of threads available to mri_em_register for OpenMP = <n> == ` and a newline (`n`: `OMP_NUM_THREADS`,
  or `-threads`' value);
- `reading <ninputs> input volumes...`;
- the output's base name: its file name without folder and extension; 100 characters or more: the official build
  aborts at once (FS-1374: `*** buffer overflow detected ***: terminated` on standard error, status 134); by
  default the whole name is used;
- `logging results to <base>.log`; the program's diagnostic level gains `DIAG_WRITE` (the log file is written).

The options (values parsed by `atof`/`atoi`; `<v>` printed with the conversion shown):

| Option | Effect, message |
|---|---|
| `-dist`, `-distance v` | `l_dist`; `l_dist = %2.2f` |
| `--help`, `--usage` | the help, status 1 |
| `-nomap` | nothing visible (a FLASH option) |
| `-bigvent` | the ventricles' spacing 30: `handling expanded ventricles with vent_spacing = 30` |
| `-var` | the searches' criterion is the labels' intensity variance (§4): `minimizing within-label intensity variance` |
| `-lscale l s` | label `l`'s scale `s` (`scaling label <name> by %2.2f`), then every scale that is 0 becomes 1; a label outside 0..`MAX_CMA_LABELS-1`: FS-1375 |
| `-clamp v` | the clamp (default 6; 2000 for a multi-input atlas without `-clamp`): `setting robust clamp to %2.3f` |
| `-robust` | the searches' criterion is the count of well-fitting samples (§4; wins over `-var`); no message |
| `-flash`* | relay 59 |
| `-max_angle d`* | the largest angle (default 30 degrees, in radians): `using %2.2f deg as max angle for rotational search` |
| `-max_scale p`* | the scale range (default 0.15): `using %2.2f%% as max scaling delta ([%2.3f %2.3f])` (`100p`, `1-p`, `1+p`) |
| `-lh`* | the right hemisphere removed (§2): `removing right hemisphere labels` |
| `-rh`* | the left hemisphere removed: `removing left hemisphere labels` |
| `-exvivo`* | relay 59 |
| `-baby`* | `using baby brain intensity model` (§2) |
| `-insert l i x y z w`* | an insertion (at most 20: the 21st ends with `mri_em_register: too many insertions (20) specified`, `ERROR_NOMEMORY`): `inserting label %d (%s) at (%d, %d, %d) with intensity = %d` |
| `-t2mask f t`* | the T2 mask: `using T2 volume %s thresholded at %f to mask input volume...` |
| `-amask a f t`* | the T2 mask with an aparc+aseg: `using aparc+aseg vol %s and T2 volume %s thresholded at %f to mask input volume...` |
| `-threads n`* | OpenMP's count (`sscanf("%d")`; nothing read: unchanged): `threads %d` |
| `-mask f` | the input mask: `using MR volume %s to mask input volume...` |
| `-skull` | the unknown samples' spacing 5 only (FS-1376): `aligning to atlas containing skull, setting unknown_nbr_spacing = 5` |
| `-rusage f`* | nothing visible |
| `-nocerebellum`* | brain stem and cerebellum removed (§2): `removing cerebellum from atlas` |
| `-rigid` | scales fixed at 1: `constraining transform to be rigid` |
| `-uns n` | the unknown samples' spacing: `setting unknown_nbr_spacing = %d` |
| `-vent_spacing n` | `disallowing WM voxels within %d mm of ventricles in atlas (useful for big ventricles)` |
| `-diag f` | a file opened for writing (`could not open diag file %s for writing`, `ERROR_NOFILE`): `opening diag file %s for writing`; nothing written to it |
| `-debug_voxel x y z` | `debugging voxel (%d, %d, %d)` |
| `-debug_label l` | `debugging label %s (%d)` |
| `-tr v`, `-te v` | `using TR=%2.1f msec`, `using TE=%2.1f msec`: the input's TR/TE replaced |
| `-alpha d` | the flip angle in radians: `using alpha=%2.0f degrees` |
| `-example t1 seg` | `using %s and %s as example T1 and segmentations respectively.` (§2) |
| `-samples f` | `writing control points to %s...` (§5) |
| `-fsamples f`, `-isamples f` | `writing transformed control points to %s...` (§6) |
| `-nsamples f` | (matched before the case-insensitive `nsamples` below, which is never reached) `writing  transformed normalization control points to %s...` (two blanks) |
| `-contrast` | `using contrast to find labels...` (§5: FS-1383) |
| `-renorm`*, `-renormalize f`* | `renormalizing using predicted intensity values in %s...` (§2) |
| `-flash_parms f` | relay 59 |
| `-transonly` | `only computing translation parameters...` (nothing else changes) |
| `-write_mean f` | `writing gca means to %s...` (§4) |
| `-prior v` | the stable samples' prior threshold (0.5): `using prior threshold %2.2f` |
| `-spacing n` | the first spacing (8): `using max GCA spacing %d...` |
| `-scales n`* | the number of scales (1): `finding optimal linear transform over %d scales...` |
| `-nscales n`* | the scale samples: `sampling scaling %d times at each scale` |
| `-novar`* | `not using variance estimates` (§2) |
| `-dt v`, `-tol v` | `dt = %2.2e`, `tol = %2.2e` |
| `-center` | `using GCA centroid as origin of transform` (already the default) |
| `-noscale`, `-noiscale`, `-iscale v`* | `disabling scaling...`; `disabling intensity scaling...`; `scaling image intensities by %2.3f` (§4) |
| `-num n`, `-area v`, `-nlarea v`, `-levels n`, `-intensity`/`-corr v`, `-reduce n`* | messages only (`finding a total of %d linear transforms`, `l_area = %2.2f`, `l_nlarea = %2.2f`, `levels = %d`, `l_intensity = %2.2f`, `reducing input images %d times before aligning...`) |
| `-norm f`* | `intensity normalizing and writing to %s...` (§6) |
| `-trans v`* | the translation range (30): `setting max translation search range to be %2.1f` |
| `-steps n`* | the angle steps: `taking %d angular steps...` |
| `-l xform reg` | `reading previously computed atlas xform %s and applying registration %s`; both read as transforms; the first's matrix times the inverse of the second's is the starting transform; a morph: FS-1382 |
| `-f file` | control points for `-norm`: `reading manually defined control points from %s` |
| `-d x y z`, `-r x y z` | a translation (voxels) and rotations (degrees) of the input (§3); no message |
| `-t file` | the starting transform (voxel to voxel only: otherwise `mri_em_register: must be LINEAR_VOX_TO_VOX (=0), but <type>`, `ERROR_BADFILE`, FS-1381); `using previously computed transform %s` |
| `-b s` | a Gaussian blur of the input: `blurring input image with sigma=%2.3f` |
| `-v n` | the diagnostic number |
| `-s n` | angle, translation and scale steps, and scale samples: `examining %2.0f different trans/rot/scale values...` |
| `-?`, `-h`, `-u` | the help, status 1 |
| `-n n` | the EM's iterations: `niterations = %d` |
| `-w n` | relay 59 (`write iterations = %d`; the snapshots) |
| `-p v` | `-norm`'s control-point fraction (0.25): `using top %2.1f%% wm points as control points....` |
| `-m v` | momentum: `momentum = %2.2f` |
| other | `unknown option <the upper-cased option>`, status 1 |

An option without its values: FreeSurfer reads past its arguments and crashes (FS-1375: `reproduce` status 139); by
default `mri_em_register: option <opt> needs <n> value(s)`, status 1. The files of `-t`, `-l` are read when the
option is met (`could not read xform from %s`, `could not read transform from %s`, `could not read registration from
%s`: `ERROR_NOFILE`).

## 2. The atlas and the inputs

`reading '<atlas>'...`; the atlas read (`freesurfer-io.md`'s atlas file; `GCAread took <m> minutes and <s> seconds.`
from the read's milliseconds, `nint(ms / 1000)` in `float`); none: `could not open GCA <atlas>.\n` (`ERROR_NOFILE`).
More than one input in the atlas without `-clamp`: `disabling robust clamp for multispectral data` and clamp 2000.
In order:

1. `-baby`: the CSF class rescaled (below) by `float(240/190)`.
2. `-lh` (`Gvx = nint(width * 0.4)`), then the left hemisphere removed; `-rh`: the left removed (`-lh` removes the
   right). Removing a hemisphere: every node class of a label of that hemisphere (`IS_LH_CLASS` / `IS_RH_CLASS` of
   `cma.h`) becomes the unknown label with zero means; then every prior point whose most likely label (the first of
   the largest priors; 0 when none above 0) is of that hemisphere gets the unknown label alone, and so does its node
   (its first class's label unknown with zero means; FS-1379 for a node without classes); at other prior points the
   hemisphere's labels become unknown; the atlas is marked as missing that hemisphere.
3. `-nocerebellum`: labels 16, 8, 7, 46, 47 removed (each: its node classes unknown with zero means, its prior
   labels unknown).
4. `-novar`: every class's covariance regularized with weight 1 (`freesurfer-mri.md`'s atlas covariance rules).
5. The singular covariances repaired (every class whose determinant is below the average variance's product over 10
   per input gets the average variance added to its diagonal), then the label scales and offsets applied.
6. `-renorm f`: the file's lines (comments after `#` and blank lines dropped, lines read in pieces of 198 bytes) are
   counted (`reading <n> labels from <f>...`), then each read as two numbers (`%e  %e`: a label, its integer part, and
   an intensity; FS-1384, FS-1386 for lines without two numbers); a file that cannot be opened: `could not read <f>`
   (`ERROR_NOFILE`, after the operating system's message). Then the atlas renormalized to the intensities: one input
   only (`GCArenormalizeIntensities: can only renormalize scalars`); each label's scale is its intensity over its
   mode (below; the left lateral ventricle's prior-weighted mean when the mode is not above 0; 1 when the intensity
   is not above 0 or no mode), printed `rescaling <name> from %2.0f --> %2.0f`; then every node class (z, then y,
   then x) of a listed label (its first entry) has its first mean scaled (`float`), or set to a third of the
   intensity where the class is the unknown label with a mean below 1.

The mode of a label (or a tissue class: white `2, 41`; gray `IS_GRAY_CLASS`; CSF `IS_CSF_CLASS`): a 256-bin
histogram of whole intensities (bin `b` is `b`); each node class of the label (z, y, x order; for a tissue class each
node class of its labels, the node's first class of that label) adds the label's prior at the node's prior point to
the bin `nint(mean)` of each input's mean (FS-1377 outside 0..255); the mode is the first bin of the largest count
(above 0; FS-1378 when none: 0). Rescaling a class (`-baby`): `scale = float(scale_to_wm * wm_mode / class_mode)`,
printed `current wm/csf ratio = %2.2f (%2.0f/%2.0f), scaling by %2.3f` (`wm/class`, `wm`, `class`, `scale`), every
input mean of every class of the class's labels (CSF: `IS_FLUID`, gray: `IS_GRAY_MATTER`, white: `IS_WHITE_MATTER`)
times it.

Each input: `reading '<f>'...`, read (`could not open input volume <f>.\n`, `ERROR_NOFILE`); its TR, flip angle and TE
kept; with `-mask`: the mask read for each input (`could not open mask volume <f>.\n`), and five `MRImask` passes
(values 0 to 4 cleared to 0, each printing `MRImask(): AllowDiffGeom = 1`); with `-t2mask`/`-amask`: the T2 volume
(`could not open T2 mask volume <name>.\n`: FS-1380) and the aparc+aseg (`could not open aparc+aseg volume %s.\n`)
read, `freesurfer-filter.md`'s T2 mask with 5 mm from the exterior, both freed (without an aparc+aseg the free
prints `MRIfree: null pointer` on standard error; FS-615 inside the mask without one). The inputs become one volume
of `ninputs` frames with the first's header. `-alpha`, `-tr`, `-te` replace its values. An atlas whose input count
differs: `must specify <n> input volumes, not <m> for this atlas\n` (`ERROR_BADPARM`). Then `freeing gibbs
priors...done.` (the neighbour statistics dropped).

`-example t1 seg`: the segmentation then the T1 read (`could not read example segmentation from %s`, `could not read
example T1 from %s`, `ERROR_NOFILE`), `scaling atlas intensities using specified examples...`, the segmentation's
border planes (1 voxel) erased, then each label's example intensity (the T1's values at the label's voxels; FS-1390:
FreeSurfer walks the segmentation's rows' count of slices; a label above the table: `GCArenormalizeToExample: bad
label %d`, FS-1391 below 0): more than 20 voxels: the mode of `MRIhistogramLabel` (256 bins); 11 to 20: the mean
(`float` sum over `float` count); fewer: none; the unknown label none; then the renormalization above over every label
below `MAX_CMA_LABEL`.

## 3. The input's moves and the starting transform

`-d x y z` (not all zero within `FLT_EPSILON`): `translating second volume by (%2.1f, %2.1f, %2.1f)` and the input
translated (`freesurfer-volume.md`). `-r`: the Z rotation first, then X, then Y, each nonzero one printing `rotating
second volume by %2.1f degrees around <Z|X|Y> axis` (the degrees as a `float`) and the input rotated about its axis
(`MRIrotate*_I`). Without `-t`/`-l`: the starting transform is voxel to voxel, the identity scaled by the input's voxel
sizes (`accounting for voxel sizes in initial transform`). `-b s` (nonzero): the input convolved with a Gaussian of
`s` (`float`), kernel of at most 100. `-insert`: every insertion (`inserting label %d (%s) at (%d, %d, %d) with
intensity = %d` again), each voxel of the cube of half-width `w` around the point (clamped to the volume; FS-1392)
mapped through the starting transform to the atlas's node and prior point: a node without the label gains a class of
it (mean the intensity, variance 25, the node's training count, which doubles; the node's other classes keep means,
covariances and training counts and lose their prior-only counts and regularization flags; `inserting label %s at
node (%d, %d, %d)`; FS-1393), a prior point without it holds it alone with prior 1 (`inserting label %s at prior (%d,
%d, %d)`).

## 4. The scales, the searches and the EM

For each scale (`-scales`, spacing from `-spacing`, halved after each): the stable samples (a grid of stride
`spacing / prior_spacing` over the prior grid, each point's region statistics, the most likely label's best class, the
C library's `rand` thinning labels already sampled often; the full rules in this spec's relay 59 revision), their
tissue classes, `************************************************`,
`spacing=%d, using %d sample points, tol=%2.2e...`, the stars again; with `-samples` the samples written (§5); the
criterion before (§ below), `register_mri: find_optimal_transform`, the search, the EM alignment of the search's
transform (with a clamp of 0, its result discarded: FS-1371), `Resulting transform:` and the matrix, the criterion
after, `pass %d, spacing %d: log(p) = %2.3f (old=%2.3f)`; the tolerance times 10.

The criterion of the searches: by default the samples' mean log probability (each sample's prior point to the
input's voxel through the transform's inverse, `nint`; inside: `-log(sqrt(var)) - 0.5 (v - mean)^2 / var + log(prior)`
with the distance in `float`, clamped below at `-clamp`; outside: -1000000; the mean in `float` of a `double` sum
added in at most 128 ranges in order); `-robust`: minus, for each sample inside, 1 for each of 1, 2, 3, 4 its
Mahalanobis distance (`sqrt` of the squared one) exceeds, and 1 for each sample outside (the sample keeps its
unclamped log density, -1000000 outside), as a `float`; `-var`: each label's count, sum and sum of squares (`float`
squares) of the first input at its samples inside (1000000 added to both sums for a sample outside, and 1000000 to the
total for a sample of a label above 0 on a value below 20), then the total plus each counted label's variance (sum of
squares / count - mean^2, labels 0 to the largest met), the result `-sqrt(total / labels)` as a `float`. The samples
keep the voxel they last fell in.

The search: the first pass (without `-t`/`-l`) scales the input's intensities to the atlas's white matter (or with
`-noiscale` none, `-iscale v` times `v`) and, with `-write_mean f`, writes the atlas's mean volume on the input's
grid (`writing gca volume to %s...`, `done`), prints `initial log_p = %2.3f`, the translation search (±200 voxels, 19
steps, 7 refinements), `Found translation: (%2.1f, %2.1f, %2.1f): log p = %2.3f`; then the nine-parameter search
(3 scales x 5 angles x 3 translations per axis around the current transform, the ranges halved twice per call, the
scale range quartered when an iteration fails to improve by `tol`; the full rules in this spec's relay 59 revision). The EM alignment: L-BFGS (`freesurfer-maths.md`'s `OpenDFPMin`) of minus
the mean log probability over the transform's first three rows; an error inside its function (a transform that cannot
be inverted: `TransformInvert: xform noninvertible`, `ERROR_BADPARM`, after `Numerical result out of range` when the
C library's `exp` last underflowed to 0) ends the program at once.

`-contrast`: before the first scale `GCAfindContrastSamples: no longer supported` (`ERROR_UNSUPPORTED`) and
FreeSurfer crashes (FS-1383: by default `mri_em_register: -contrast is no longer supported`, status 1).

## 5. Every sample, the final EM, the output

Every sample (each prior point whose most likely label is not excluded and is not unknown away from other labels),
their classes, `transform before final EM align:`, the matrix, a blank line, `**************************************************`,
` EM alignment process ...`, ` Computing final MAP estimate using %d samples. `, the stars; the EM with the clamp;
`final transform:`, the matrix, a blank line, `writing output transformation to %s...`. The output: an array of one
transform, source the input's geometry, destination the atlas's (its file name the atlas's name); a name whose last
three characters are `xfm` (any case): `converting xform to RAS...`, `initial:`, the matrix, the RAS-to-RAS matrix,
`final:`, the matrix, written as RAS to RAS, then `converting xform back to voxel...` and the matrix converted back
(used by §6); otherwise voxel to voxel. Then `#VMPC# mri_em_register VmPeak  <kB>`, `FSRUNTIME@ mri_em_register %7.4f
hours <n> threads`, `registration took <m> minutes and <s> seconds.`; status 0.

`-samples f`: FreeSurfer first writes samples it does not have and crashes (FS-1387); by default only each scale's
samples are written (after the spacing line: `samples written`): a byte volume of the input's extent and header with
the atlas's geometry, each sample's voxel (its prior point's position plus half the prior spacing, floored) set to its
label (29 for the unknown label).

## 6. `-fsamples`, `-norm`

`-fsamples f`: `writing transformed samples to <f> and pvals to <base>.pvals.mgz...`; a byte volume of the input's
extent and header, each sample whose prior point maps inside through the final transform's inverse set to its label
(29 for unknown, 0 below), `writing samples to <f>`; `samples written`; then a `float` volume (the input's extent, its
header with the transform's destination geometry) of each such sample's posterior: its Gaussian density
`exp(-d) / sqrt(det)` (`d` the squared Mahalanobis distance) times its label's prior, over the same density times the
sum of its prior point's priors (unless that sum is below 1e-15); `writing sample pvals to <base>.pvals.mgz`.

`-norm f`: the criterion under the final transform, then every sample not of the four white matter labels (2, 41, 7,
46) gets log probability -100000 and label -1; the samples of a label above 0 whose Mahalanobis distance at their
voxel is at least 2 become unknown with -1000000; the samples ranked by log probability (a stable sort, read from the
largest: equal values in decreasing index order); `sorting %d (%d/%d l/r cerebellum) white matter points by
likelihood`; the first `nint(nused * p)` kept, and after them the cerebellar white matter samples up to `nint(n * p +
0.9)` of each side; every other sample -1; `%d/%d (l/r) cerebellar points initially in top %d%%, min (%d,%d)`. No
control point: `mri_em_register: too few control points (%d) for normalization` (`ERROR_BADPARM`, the program goes
on). Otherwise `-nsamples`' file written as `-fsamples`' first volume, the input normalized
(`GCAnormalizeSamples`: below), `writing normalized volume to %s...`, written (`could not write normalized volume to
%s`, `ERROR_BADFILE`).

The normalization: a bias field (short, thousandths, 1000 by default) of the input's extent; `-f`'s control points
(`freesurfer-filter.md`) get the most likely white matter, cerebellar white matter or brain stem class's
`1000 * mean / value` (value 0 taken as 1; clamped to 750..1250); every kept sample (labels 29 and 61 made unknown)
marks its voxel with `1000 * mean / value` averaged over the inputs (in `float`, rounded by `nint` to a short); the
marked voxels' mean and deviation (`bias field = %2.3f +- %2.3f` in units of 1000), the voxels beyond 4 deviations
reset (`%d of %d control points discarded`); the field filled by the Voronoi rule, downsampled by 2, smoothed with a
Gaussian of 16, upsampled by 2, smoothed with a Gaussian of 2 (FS-1388 for an odd extent); each input voxel times its
bias (bytes clamped to 0..255, bytes, shorts and unsigned shorts rounded by `nint` and wrapped; `float` kept); another
type: FS-1389.

## 7. Exit statuses, threads, standard output

0 on success; 1 for the help, an unknown option, a missing value (default) and the clear errors; the library's
`ErrorExit` codes as `freesurfer-core.md` gives them (`ERROR_NOFILE` 255, `ERROR_BADPARM` 252, `ERROR_BADFILE` 251,
`ERROR_UNSUPPORTED` 253); `reproduce`'s crashes 139 and the abort 134. Standard output is the C library's buffer
(4096 bytes to a pipe): a crash keeps what was flushed (every option, the reads, the searches' headers and each EM
step flush). Threads: the result is the same for any count (FreeSurfer's own outputs do not depend on it). The log
file `<base>.log` (in the working folder): the EM's parameters and each step's line.

## 8. The defects (`larmorx_core::defects`)

FS-1371 to FS-1393 (the register's texts), with FS-22, FS-37, FS-286, FS-615, FS-01 and GLIBC-07 from the library
modules. Each defect's `reproduce` and default as the register says.

## 9. Validation plan (for the clean room)

- The replica's probe `validation/probes/fs-emreg/` is closed (it runs the replica); the clean room checks against the
  official program as a black box with the same kinds of cases: a small atlas written in the atlas file format (16^3
  priors of 2 mm and 8^3 nodes of 4 mm over a 32^3 head of 1 mm: white matter, cortex, ventricles, CSF, cerebellum and
  brain stem in both hemispheres), head volumes of the same pattern moved by a few voxels, with bright vessel voxels
  in the white matter (without them the histogram fit reads past its histogram: FS-22), every option above, the
  command line's failures and output names of 99 to 110 characters; the official program at one thread with
  `FS_DISABLE_LANG=1`, never a diagnostic level above 0 (the licence check prints the licence file). The times, the
  `#VMPC#` and `FSRUNTIME@` lines masked.
- recon-all's recorded calls (six classic runs: `-skull` then `-uns 3 -mask brainmask.mgz`; six v8 runs: the second)
  byte for byte: the transform (but its creation line), the log, standard output (the times masked).
