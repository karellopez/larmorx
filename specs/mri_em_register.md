# `mri_em_register` (FreeSurfer 8.2.0): behaviour spec, every option in full

**The clean room starts from `specs/freesurfer-mri-em-register.md`**, the program-level spec (what must hold, what is
free, how a candidate is judged); this file is its reference for the options recon-all does not use. Where the two
differ, that file is right (relay 41 of the spec writer corrected here what its check showed: the random numbers, the
labels' shares, the variances' repair, the fit's check, the values kept unread).

Status: queue items 3.3-11 to 3.3-13 (track C relays 57 to 59): the whole program, every option (relay 59 added
`-exvivo`, `-w`, `-flash`, `-flash_parms`, FLASH and parameter atlases, several inputs, and the full rules of §4a). Written by the replica's author as the spec writer:
behaviour, conventions and messages, for the clean room, which works from this file, the library modules' specs
(`specs/freesurfer-core.md`: the version options, `nint`, the C library's numbers, the histograms;
`freesurfer-maths.md`: the matrices, `OpenDFPMin`'s L-BFGS; `freesurfer-mri.md` and `freesurfer-volume.md`: the
volumes, the linear transform arrays and their files, the voxel/RAS conversions, translation and rotation of a
volume, the masks; `freesurfer-filter.md`: the Gaussian kernel and convolution, the T2 mask, the control points,
the Voronoi fill; `freesurfer-io.md`: the volume files and the atlas file), the library's random stream
(`freesurfer-core.md` §9) and black-box runs of the official program only. The atlas's own computations are stated here as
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
| `-max_angle d`* | the largest angle (default 30 degrees, in radians): `using %2.2f deg as max angle for rotational search`; 0: §4a, FS-1759 |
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
| `-tr v`, `-te v` | `using TR=%2.1f msec`, `using TE=%2.1f msec`: the input's TR/TE replaced (of what follows only `-flash_parms` reads them: §2a) |
| `-alpha d` | the flip angle in radians: `using alpha=%2.0f degrees` |
| `-example t1 seg` | `using %s and %s as example T1 and segmentations respectively.` (§2) |
| `-samples f` | `writing control points to %s...` (§5) |
| `-fsamples f`, `-isamples f` | `writing transformed control points to %s...` (§6) |
| `-nsamples f` | (matched before the case-insensitive `nsamples` below, which is never reached) `writing  transformed normalization control points to %s...` (two blanks); without `-norm` nothing is written |
| `-contrast` | `using contrast to find labels...` (§5: FS-1383) |
| `-renorm`*, `-renormalize f`* | `renormalizing using predicted intensity values in %s...` (§2) |
| `-flash_parms f` | relay 59 |
| `-transonly` | `only computing translation parameters...` (nothing else changes) |
| `-write_mean f` | `writing gca means to %s...` (§4) |
| `-prior v` | the stable samples' prior threshold (0.5): `using prior threshold %2.2f` |
| `-spacing n` | the first spacing (8): `using max GCA spacing %d...` |
| `-scales n`* | the number of scales (1), and the search's least number of divisions (§4a: 3 without the option): `finding optimal linear transform over %d scales...` |
| `-nscales n`* | the scale samples: `sampling scaling %d times at each scale` |
| `-novar`* | `not using variance estimates` (§2) |
| `-dt v`, `-tol v` | `dt = %2.2e`, `tol = %2.2e` |
| `-center` | `using GCA centroid as origin of transform` (already the default) |
| `-noscale`, `-noiscale`, `-iscale v`* | `disabling scaling...`; `disabling intensity scaling...`; `scaling image intensities by %2.3f` (§4) |
| `-num n`, `-area v`, `-nlarea v`, `-levels n`, `-intensity`/`-corr v`, `-reduce n`* | messages only (`finding a total of %d linear transforms`, `l_area = %2.2f`, `l_nlarea = %2.2f`, `levels = %d`, `l_intensity = %2.2f`, `reducing input images %d times before aligning...`) |
| `-norm f`* | `intensity normalizing and writing to %s...` (§6) |
| `-trans v`* | the translation range (30): `setting max translation search range to be %2.1f`; 0: §4a, FS-1759 |
| `-steps n`* | the angle steps: `taking %d angular steps...`; 0: §4a, FS-1759 |
| `-l xform reg` | `reading previously computed atlas xform %s and applying registration %s`; both read as transforms; the first's matrix times the inverse of the second's is the starting transform; a morph: FS-1382 |
| `-f file` | control points for `-norm`: `reading manually defined control points from %s` |
| `-d x y z`, `-r x y z` | a translation (voxels) and rotations (degrees) of the input (§3); no message |
| `-t file` | the starting transform (voxel to voxel only: otherwise `mri_em_register: must be LINEAR_VOX_TO_VOX (=0), but <type>`, `ERROR_BADFILE`, FS-1381); `using previously computed transform %s` |
| `-b s` | a Gaussian blur of the input: `blurring input image with sigma=%2.3f` |
| `-v n` | the diagnostic number |
| `-s n` | angle, translation and scale steps, and scale samples: `examining %2.0f different trans/rot/scale values...` |
| `-?`, `-h`, `-u` | the help, status 1 |
| `-n n` | the EM's iterations: `niterations = %d` |
| `-w n` | `write iterations = %d`; the snapshots (§5a) |
| `-p v` | `-norm`'s control-point fraction (0.25): `using top %2.1f%% wm points as control points....` |
| `-m v` | momentum: `momentum = %2.2f` |
| other | `unknown option <the upper-cased option>`, status 1 |

An option without its values: FreeSurfer reads past its arguments (FS-1375): a value read at once is a crash
(`reproduce` status 139), a name that is only kept is printed as `(null)` and the program goes on (`-mask` alone,
**observed**); by default `mri_em_register: option <opt> needs <n> value(s)`, status 1. The files of `-t`, `-l` are read when the
option is met (`could not read xform from %s`, `could not read transform from %s`, `could not read registration from
%s`: `ERROR_NOFILE`).

## 2. The atlas and the inputs

`reading '<atlas>'...`; the atlas read (`freesurfer-io.md`'s atlas file; `GCAread took <m> minutes and <s> seconds.`
from the read's milliseconds, `nint(ms / 1000)` in `float`); none: `could not open GCA <atlas>.\n` (`ERROR_NOFILE`).
More than one input in the atlas without `-clamp`: `disabling robust clamp for multispectral data` and clamp 2000.
In order:

1. `-baby`: the CSF class rescaled (below) by `float(240/190)`.
2. `-rh`: the left hemisphere removed, and the sagittal views (§5a) take the slice `nint(0.4 x the atlas's width)` from here on; then `-lh`: the
   right one removed. Removing a hemisphere: every node class of a label of that hemisphere (`IS_LH_CLASS` / `IS_RH_CLASS` of
   `cma.h`) becomes the unknown label with zero means; then every prior point whose most likely label (the first of
   the largest priors; 0 when none above 0) is of that hemisphere gets the unknown label alone, and so does its node
   (its first class's label unknown with zero means; FS-1379 for a node without classes); at other prior points the
   hemisphere's labels become unknown; the atlas is marked as missing that hemisphere.
3. `-nocerebellum`: labels 16, 8, 7, 46, 47 removed (each: its node classes unknown with zero means, its prior
   labels unknown).
4. `-novar`: every class's covariance regularized with weight 1 (`freesurfer-mri.md`'s atlas covariance rules).
5. The singular covariances repaired (`specs/freesurfer-mri-em-register.md` §4.2 item 3: every class whose determinant is
   0 or below, or below 0.1 with little training, or below the average variances' product over 10 per input, gets the
   average variances added to its diagonal), then the label scales and offsets applied.
6. `-renorm f`: the file's lines (comments after `#` and blank lines dropped, lines read in pieces of 198 bytes) are
   counted (`reading <n> labels from <f>...`), then each read as two numbers (`%e  %e`: a label, its integer part, and
   an intensity; FS-1384, FS-1386 for lines without two numbers: a line with one number gives its label and keeps the intensity of the line
   before); a file that cannot be opened: `could not read <f>`
   (`ERROR_NOFILE`, after the operating system's message). Then the atlas renormalized to the intensities: one input
   only (`GCArenormalizeIntensities: can only renormalize scalars`); each label's scale is its intensity over its
   mode (below; the left lateral ventricle's prior-weighted mean when the mode is not above 0; 1 when the intensity
   is not above 0 or no mode), printed `rescaling <name> from %2.0f --> %2.0f` (the mode or mean `b`, and `b s` with
   `s = intensity / b`, quotient and product in single precision: 109 for 109.5 from 108). That mean: over every node
   class of label 4 (z, then y, then x; x fastest) `Σ w μ / Σ w`, `w` the label's prior at the node's prior point,
   **`0.1 / t` where that point does not list the label** (`t` its training count, a single-precision quotient; 1e-10
   for a count of 0), never left out; `w μ` and its sum in single precision, `Σ w` in double. (**checked**, relay 60:
   249 lines of 249, every half intensity from 1.5 to 249.5 with labels the atlas lacks; without the unlisted
   points 221 of 498 numbers, with `0.01 / t` 215.); then every node class (z, then y,
   then x) of a listed label (its first entry) has its first mean scaled (`float`), or set to a third of the
   intensity where the class is the unknown label with a mean below 1.

The mode of a label (or a tissue class: white `2, 41`; gray `IS_GRAY_CLASS`; CSF `IS_CSF_CLASS`): a 256-bin
histogram of whole intensities (bin `b` is `b`); each node class of the label (z, y, x order; for a tissue class each
node class of its labels, the node's first class of that label) adds the label's prior at the node's prior point to
the bin `nint(mean)` of each input's mean (FS-1377 outside 0..255); the mode is the first bin of the largest count
(above 0; FS-1378 when none: 0). Rescaling a class (`-baby`): `scale = float(scale_to_wm * wm_mode / class_mode)`,
printed `current wm/csf ratio = %2.2f (%2.0f/%2.0f), scaling by %2.3f` (`wm/class`, `wm`, `class`, `scale`; the same words for the gray matter,
§2b), every input mean of every class of the class's labels (CSF: `IS_FLUID`, gray: `IS_GRAY_MATTER`, white: `IS_WHITE_MATTER`)
times it. With an atlas of several inputs FreeSurfer ends here (`*** stack smashing detected ***: terminated`, status 134: FS-336).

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
(`float` sum over `float` count); 1 to 10: the sum itself, not divided (FS-333: 8 voxels of 30 to 33 give 254, **observed**); no voxel, and the unknown label: none; then the renormalization above over every label
below `MAX_CMA_LABEL`.

## 2a. FLASH and parameter atlases, `-flash`, `-flash_parms` (after the inputs, before the input count's check)

Each input's TR, flip angle (radians) and TE are taken when it is read (before the masks; `-alpha`, `-tr`, `-te` do
not change them). The FLASH signal of T1 and PD for a sequence: `PD sin(a) (1 - E) / (1 - cos(a) E)` with `E =
exp(-TR / T1)` (`PD sin(a)` alone when |T1| < 1e-7; TE unused); its derivatives `dS/dT1 = e PD TR (cos a - 1) sin a /
(T1 (e - cos a))^2` and `dS/dPD = (e - 1) sin a / (e - cos a)` with `e = exp(TR / T1)` (a denominator below 1e-7 in
size replaced by 0.0001); all in `double` with the C library's `exp`, `sin`, `cos`.

- With `-flash`, or an atlas of type "parameters" (two inputs: T1 and PD): `mapping GCA into <n>-dimensional FLASH
  space...` (`n` the input's frames). An atlas without two inputs: `GCAcreateFlashGCAfromParameterGCA: input gca must
  be T1/PD (ninputs=<k>, should be 2` (`ERROR_BADPARM`). A new atlas of `n` inputs on the same grids (its default
  geometry, then the source's direction cosines, centre and grids; type FLASH; its TRs, flip angles and TEs 0): each
  prior point copied; each class keeps its label, training counts and neighbour statistics (FS-1445 for an atlas
  without them); a T1 below 0 prints `WARN: ******************************************`, `WARN: (<x>, <y>, <z>) has
  T1 = %f < 0 and PD = %f`, `WARN: nlabels = %d`, `WARN: <i>: label = %d` for each class, `WARN: make T1 = 10 msec`
  and the stars; T1 then at least 10 and PD at least 0 (a NaN becomes 10 and 0); the means are the signals of each
  input's sequence (`float`); the covariance the identity for a T1 below 50, else `J C J^T` (`J` the n x 2 Jacobian
  in T1 and PD, stored as `float`, `C` the class's 2 x 2 covariance; the products as `freesurfer-maths.md`'s
  `MatrixMultiply`; off the diagonal **the lower triangle's** number is the one kept: its last bit is not always the upper one's). At the diagnostic voxel (`-debug_voxel`, and `-debug_label`'s label if one is given) each mean
  prints `gcan(<x>, <y>, <z>) <name>: image[<i>] (fa=%2.1f) predicted mean (%2.1f,%2.1f) --> %2.1f` (degrees, T1,
  PD, mean) and then `predicted covariance matrix:` and the matrix (5 decimals). With `-debug_label l` at the end
  `label <name> (<l>): means = ` and each input's mean over that label's classes (`%2.1f `; FS-1448). Then every
  variance gets 1 added (the averages of the classes with enough training, `average std = %2.1f ...  using min
  determinant for regularization = %2.1f`, are printed only) and the singular covariances repaired (§2 item 5).
  Then, for several inputs, every class's means scaled to a length of 100 (left alone when within `FLT_EPSILON` of 0)
  and each input frame normalized to 100 (`freesurfer-volume.md`'s sequence normalization); for one input the
  histogram scaling (§4a); an input count other than the new atlas's: `must specify <n> inputs, not <m> for this
  atlas\n`; `-novar`: the covariances regularized again (§2 item 4).
- An atlas of type FLASH: when its input count or any input's TR, flip angle or TE (each within `FLT_EPSILON`)
  differs from the inputs' and without `-nomap`: `GCAcreateFLASHGCAfromFlashGCA...` and a new atlas for the inputs'
  sequences (their TR, flip angle and TE recorded): each class's T1 and PD fitted to its means (below), at least 10
  and 0, its means the new signals, its covariance the identity for a T1 below 50, else `Jd (P C P^T) Jd^T` with `P`
  the pseudo-inverse of the source sequences' Jacobian (FS-1446 when there is none) and `Jd` the new sequences'; the
  singular covariances repaired (no regularization). Then the histogram scaling (§4a) and `-novar` as above.
- The T1/PD fit (`compute_T1_PD`): tables of the signal at PD 1 for each source sequence, T1 from 10 to 10000 ms in
  steps of 5 (a sequence's table found by TR and flip angle within `FLT_EPSILON`; the signal at T1 is the table's entry
  `nint((T1 - 10) / 5)`, clamped to the table, times PD); the norms of the table vectors (sequences' entries) for T1 =
  10, 15, ..., 9995, made once per run (a norm within `FLT_EPSILON` of 0: `norms[<j>] is zero!` and the program
  stops, FS-1449). The class's means (squares in `float`, the sum in `double`) of length 0: T1 = PD = 10. Otherwise the
  means divided by their length (`float`); starting at T1 = 4995 with range 4995: the sum of squared differences of
  the normalized table vector and the normalized means at `mid`, `mid + range/2` and `mid - range/2` (clamped to 10000
  and 10); the lower point wins if it is not above the other two, else the upper if below `mid`'s; PD = the means'
  length over the winning norm; the range halved; until the two points' table indices are at most 3 apart. (A PD not
  finite: `best_PD is not finite at <j> (%2.1f)` and the stop, FS-1449.)
- `-flash_parms f` (after `-example`): each line of `f` (`#` comments and blank lines dropped) read as `%d %f %f` (a
  label, T1, PD); its intensity is the signal for the input's TR and flip angle (`float` values; TE 3); then the
  renormalization of §2 item 6 with these intensities. A file that cannot be opened: `GCArenormalizeToFlash: could not
  open tissue parms file <f>` (`ERROR_NOFILE`, the program goes on); a line that does not read three values:
  `GCArenormalizeToFlash: could not parse <n>th line <line> in <f>` (`ERROR_BADFILE`, nothing renormalized; the
  program goes on). FS-1447 beyond 1000 lines.
- Several inputs: the clamp is 2000 (§2), the samples' log densities use the full covariance (FS-1450: FreeSurfer
  leaves the lower triangle of a sample's covariance 0; `-log(sqrt(det)) - 0.5 d^2` with `det` the determinant and `d^2`
  `(m - v)^T C^-1 (m - v)` through `freesurfer-maths.md`'s `MatrixInverse`; a singular one: `singular covariance
  matrix!`, `ERROR_BADPARM`). `m - v`, the rows of `C^-1 (m - v)` and the last sum of products are all made in `float`, every product and every sum rounded, wherever
  this distance is used: the criterion, `-robust`, §6's volume, `-norm` (measured with FreeSurfer's own function on 200,000 random samples: all equal; with the rows summed in `double`
  12 % of them differ).

## 2b. `-exvivo`

`assuming input is ex vivo image with unknown conditional distributions`. After `-baby`, the gray matter class
rescaled by `float(180/140)` (§2); with `DIAG_WRITE` and `DIAG_VERBOSE` (the environment's diagnostics) `writing
test.gca` and the atlas written to `test.gca`. The neighbour statistics are kept (no `freeing gibbs priors`). The
searches' criterion (every search and the passes' `log(p)` lines; not the EM alignments): the samples' tissue means
(each sample's prior point to its voxel as in §4; inside, its first input's value added, in `double`, to its class's
sum: gray matter, white matter or fluid; each sum over its count, 1 when none) give `(gm - wm)^2 + (gm - fluid)^2 +
(fluid - wm)^2 + gm^2 - fluid^2` (`double`, compared and printed so by the searches; `log(p)` and `old` of the line `pass ...` are its `float`); a sample is inside when its own
place, before the rounding, lies within 0 and extent - 1 on every axis; the samples keep their voxels. In the nine-parameter search each
improvement prints `current estimates G=<gm>, W=<wm>, F=<fluid>` (the means as `float`, converted to `int` by
truncation) from that candidate's own evaluation. No EM alignment inside the passes (the three lines `Computing MAP estimate using %d samples...` are printed all the same). After every sample's classes are
set (and `-w`'s snapshot there): the atlas's means from the image (below), then the atlas written to `exvivo.gca` in the
working folder (FS-1443). The update: each node's voxel in the input (the node's centre in the atlas's template, then
through the transform's inverse; FS-1441: FreeSurfer uses an inverse never computed, the identity unless an earlier
step filled it), inside the volume (checked in `double` and after narrowing to `float`; then `nint`) its most likely
label (the largest prior of that voxel's prior point, the first on ties; 0 for a point without labels; FS-1442 when
the voxel's point lies outside the prior grid) and its first input's value; for each label from 0 to the largest
label, in order, with at least one node: the median of its values (of an even number the mean of the middle two), `updating label <name> to use
median %f`, and every class of that label at every node inside the volume takes it as its first mean.

The atlas file written (also `test.gca`): `freesurfer-io.md`'s atlas format, version 5 (labels as `int`s), the
grids, the inputs and flags, each node's classes (label, means, covariance's upper triangle, and unless the atlas has
no neighbour statistics the six neighbours' counts, labels and priors), each prior point, then the tagged section: the
type, for a FLASH atlas each input's TR, flip angle and TE, the colour table when there is one, the geometry. A name
containing `.gcz` is compressed. A file that cannot be made: `GCAwrite(<name>): could not open file`
(`ERROR_BADPARM`, the program goes on).

## 3. The input's moves and the starting transform

`-d x y z` (not all zero within `FLT_EPSILON`): `translating second volume by (%2.1f, %2.1f, %2.1f)` and the input
translated (`freesurfer-volume.md`; of several inputs only the first is moved, by `-d` and by `-r`, and the others are 0 everywhere after it: FS-337). `-r`: the Z rotation first, then X, then Y, each nonzero one printing `rotating
second volume by %2.1f degrees around <Z|X|Y> axis` (the degrees as a `float`) and the input rotated about its axis
(`MRIrotate*_I`). Without `-t`/`-l`: the starting transform is voxel to voxel, the identity scaled by the input's voxel
sizes (`accounting for voxel sizes in initial transform`). `-b s` (nonzero): the input convolved with a Gaussian of
`s` (`float`), kernel of at most 100. `-insert`: every insertion (`inserting label %d (%s) at (%d, %d, %d) with
intensity = %d` again), each voxel of the cube of half-width `w` around the point (clamped to the volume; FS-1392)
mapped through the starting transform to the atlas's prior point (outside the grid: the nearest one, for the node only), and the node is that point's (`(int)(point x prior spacing / node spacing)`,
not a rounding of its own): a node without the label gains a class of
it (mean the intensity, variance 25, the node's training count, which doubles; the node's other classes keep means,
covariances and training counts and lose their prior-only counts and regularization flags; in an atlas that keeps
its neighbour statistics (`-exvivo`) the others keep theirs and the new class's six neighbours each list the node's
labels and the new one, each with prior `float(1 / count)`; `inserting label %s at node (%d, %d, %d)`; FS-1393), a prior point without it holds it alone with prior 1 (`inserting label %s at prior (%d,
%d, %d)`).

## 4. The scales, the searches and the EM

For each scale (`-scales`, spacing from `-spacing`, halved after each): the stable samples (a grid of stride
`spacing / prior_spacing` over the prior grid, each point's region statistics, the most likely label's best class, a
random number thinning labels already sampled often; §4a), their
tissue classes, `************************************************`,
`spacing=%d, using %d sample points, tol=%2.2e...`, the stars again; with `-samples` the samples written (§5); the
criterion before (§ below), `register_mri: find_optimal_transform`, the search, the EM alignment of the search's
transform (with a clamp of 0, its result discarded: FS-1371), `Resulting transform:` and the matrix, the criterion
after, `pass %d, spacing %d: log(p) = %2.3f (old=%2.3f)`; the tolerance times 10.

The criterion of the searches: by default the samples' mean log probability (each sample's prior point to the
input's voxel through the transform's inverse, `nint`; inside: `-log(sqrt(var)) - 0.5 (v - mean)^2 / var + log(prior)`
with the distance in `float`, clamped below at `-clamp`; outside: -1000000; the mean in `float` of a `double` sum
added in at most 128 ranges in order); `-robust`: minus, for each sample inside, 1 for each of 1, 2, 3, 4 its
Mahalanobis distance (`sqrt` of the squared one) exceeds (strictly), and 1 for each sample outside (the sample keeps its
unclamped log density, -1000000 outside), as a `float`; outside is stricter here than for the default criterion and for `-var`: the sample's own place, before the rounding, below 0 or above
extent - 1 on an axis, though the nearest voxel may exist; `-var`: each label's count, sum and sum of squares (`float`
squares) of the first input at its samples inside (1000000 added to both sums for a sample outside, and 1000000 to the
total for a sample of a label above 0 on a value below 20), then the total plus each counted label's variance (sum of
squares / count - mean^2, labels 0 to the largest met), the result `-sqrt(total / labels)` as a `float`. The samples
keep the voxel they last fell in.

The search: the first pass (without `-t`/`-l`) scales the input's intensities to the atlas's white matter (or with
`-noiscale` none, `-iscale v` times `v`) and, without `-t`/`-l` and with `-write_mean f`, writes the atlas's mean volume on the input's
grid (the input's extent and voxel sizes, the atlas's axes and centre; `writing gca volume to %s...`, `done`), prints `initial log_p = %2.3f`, the translation search (±200 voxels, 19
steps, 7 refinements), `Found translation: (%2.1f, %2.1f, %2.1f): log p = %2.3f`; then the nine-parameter search
(3 scales x 5 angles x 3 translations per axis around the current transform, the ranges halved twice per call, the
scale range quartered when an iteration fails to improve by `tol`; §4a). The EM alignment: L-BFGS (`freesurfer-maths.md`'s `OpenDFPMin`) of minus
the mean log probability over the transform's first three rows; an error inside its function (a transform that cannot
be inverted: `TransformInvert: xform noninvertible`, `ERROR_BADPARM`, after `Numerical result out of range` when the
C library's `exp` last underflowed to 0) ends the program at once.

`-contrast`: before the first scale `GCAfindContrastSamples: no longer supported` (`ERROR_UNSUPPORTED`) and
FreeSurfer crashes (FS-1383: by default `mri_em_register: -contrast is no longer supported`, status 1).

## 4a. The rules in full (relay 59)

**The intensity bounds** (printed `bounding unknown intensity as < <m0> <m1>... or > <M0> <M1>... ` with `%2.1f `
each, then a newline): over every node class of a known label whose prior (the node's prior point's prior of the
label) is at least 0.1: each input's smallest mean (`m`, from 100000) and largest `mean + 0.5 det^(1/ninputs)`
(`M`, from -100000; `det` the covariance's determinant, the power the C library's `pow`, the half narrowed to `float`).

**The stable samples** of a spacing `s`: the stride `s / prior_spacing` (`float`); the prior factor 0.5 for a stride of
at least 2.5, 0.75 from 1.5, else 0.9; the half-window `(int)(stride / 2)`. For each grid point `(x, y, z)` = 0,
stride, 2 stride, ... (`float` steps, truncated) below the prior grid's extent, in x, then y, then z order (z
innermost): the region statistics over the prior points within the half-window (inside the grid): for each label
found with a class at the point's node, its weight `prior * total_training` (`float`) summed (`priors[l]`), its means
weighted, its covariance's determinant weighted (`double` product added to a `float` sum), then means and variances
divided by the weight, and the weight itself divided by the training counts of every point of the window (all of them,
with the label or without; the "weight" below is this share). The label chosen: unknown (0) when at least one prior point within `unknown_nbr_spacing` has
another most likely label, unknown is not excluded, its weight is at least `min_prior` and at least half its largest
prior anywhere; then each label from 1 up whose weight is not (below `min_prior` and below `factor x` its largest
prior), not below `min_prior / 2`, not excluded, and (for white matter, thalamus and caudate labels with
`-vent_spacing`) at least that distance from the atlas's lateral ventricles (a signed distance transform of its most
likely labels), replaces the choice when the choice is unknown, or its weight is larger, or equal within
`FLT_EPSILON` with fewer samples of it so far. From the second sample on, a draw of `randomNumber(0, 1)`
(`freesurfer-core.md` §9's stream, seeded with -1 when the program starts; one draw at every grid point, with a label or
without) below `count[label] / nfound` skips the point (no label: skipped).
A spacing below the prior spacing (`-spacing 1`, or `-scales 4` from 8) makes more samples than FreeSurfer has room for: it crashes there (status 139: FS-335;
**observed**, with `-scales 5` too, whose last spacing would be 0).
A sample of unknown: the best prior point of unknown within the half-window (largest prior with a class at its node;
none: `could not find GC1D for label 0 at (x,y,z)`, `ERROR_BADPARM`, nothing) whose image voxel (the point's position
plus half the prior spacing, floored) has not been taken by another unknown sample (a 5-voxel cube is then marked),
and only when the region's first mean lies outside the intensity bounds (FS-1373: FreeSurfer always passes this test).
Another label: its best prior point the same way. Each sample keeps the prior point, label, prior (and its
logarithm), the class's means and covariance; `count[label]` and `nfound` grow. Then `total sample mean = %2.1f (%d
zeros)` (the samples' first means' average; `%d` the samples of mean 0). With `GCA_WRITE_CLASS` in the environment
`classes.dat` (each label sampled and its count).

**Every sample** (`GCAfindAllSamples`): each prior point (x, then y, then z) whose most likely label (the last of the
largest priors) is not excluded and is not unknown without another label within `unknown_nbr_spacing`; its class
at the point's node, else the nearest valid one (`GCAfindClosestValidGC`: the class of that label at the nearest node,
by `specs/mri_ca_label.md` §4.3's rule: cubes of half width 1, 3, 5, ... nodes, the nearest of the first cube that has one; a class counts when its training count is at least 1, its
covariance is not asked about); none: mean 0 and unit
covariance, counted in `**************************************`, `those with gc cannot be found = %d`, the stars.

**The histogram scaling** (`GCAhistoScaleImageIntensities`, at the first pass and after a FLASH mapping): the atlas's
white and gray matter modes for each input (`resetting wm mean[r]: <old> --> <new>`, `resetting gm mean[r]: ...`:
the means of its white and gray matter labels' histograms' peaks); the most T1-like input (`input volume #%d is the
most T1-like`: the largest white minus gray difference in `float`, the first on ties; that input smoothed by a mean
of 5 voxels; with several inputs the bins below the threshold are kept, and after the smoothing of the histogram every input's peak, the T1-like one's too, is
the highest from bin 1; so is a single input's with an atlas of parameters, or of FLASH images where the input's flip angle is 15 degrees or less); its real-data threshold (the end of the first histogram
peak, `using real data threshold=%2.1f`), the skull's bounding box (`skull bounding box = (...) --> (...)`), the left
or right hemisphere's white matter centroid in the atlas (`finding center of left hemi white matter`, `using (%d, %d,
%d) as brain centroid of <label>...`), a box around it in each input (masked, `MRImask(): AllowDiffGeom = 1`; `mean wm in
atlas = %d, using box (...) --> (...) to find MRI wm`), the histogram's last peak (`before smoothing, mri peak at
%d`), the robust Gaussian fit (`robust fit to distribution - %2.0f +- %2.1f`; too wide a fit disables the scaling:
`specs/freesurfer-mri-em-register.md` §4.3 item 5; a box without a value above 0: `MRIhistogramRegion: input mri <name> is blank`, and the scaling ends there: no line follows, no input
is scaled, the program goes on), after smoothing (`after smoothing, mri
peak at %d, scaling input intensities by %2.3f`), then each input frame scaled (`scaling channel %d by %g`; the
values' type kept, `freesurfer-volume.md`'s scalar multiply). A peak of 0: `GCAhistoScaleImageIntensities: could not
find wm peak` (`ERROR_BADPARM`).

**The translation search**: the criterion at the current transform; then `nreductions + 1` times: `delta = (max -
min) / steps` (`float`); within `FLT_EPSILON` of 0: done; the grid `t = min, min + delta, ...` while `t <= max` on each axis (x
outer, z inner); each grid point's transform is the translation (as `float`) times the current one; the largest
criterion (strictly larger than the best so far, first found wins) gives the translation, applied to the transform;
the criterion again; `max log p = %12.6f @ (%4.3f, %4.3f, %4.3f)`; the range halved around its centre (`(max + min) /
2 ± (max - min) / 4`, `float`). Called with -200, 200, 19 steps, 7 reductions.

**The nine-parameter search** (`find_optimal_linear_xform`, inside the loop of §4): the scales `min, min + d, ...`
(`d = (max - min) / (steps - 1)`, the maximum itself when `d` is within `FLT_EPSILON` of 0 or with `-rigid`), the angles
(`(max - min) / (steps - 1)`; one step: angle 0 and step 1), the translations (`(max - min) / (trans_steps - 1)`); for
each x scale, y scale, z scale (outermost), the scale matrix about the origin `O` (the atlas's mean volume's centre of
mass times `-center`'s value: `O S O^-1`), for each x angle, y angle, z angle the rotation `O (Rz (Ry Rx)) O^-1`, then
`S R L` (L the current transform), for each x, y, z translation `T (S R L)`: the largest criterion (strictly larger)
wins (the first is held against the criterion of the call's own start, so after the intensity scaling also with `-t`, where the test of a gain below uses the value from before it);
afterwards the winning scale, rotation and translation applied to `L` in that order, and every range halved
around its centre. A step of 0 never reaches a range's end: `-trans 0`, `-max_angle 0` and `-steps 0` make FreeSurfer search for ever (FS-1759, **observed**; by default the range's one value is
taken once, and fewer than 1 step is refused with a clear error; `-max_scale 0` ends). Each call with `max_angles` angle steps (5; `-max_angles`), `scale_samples` scale steps (`-scale_samples`, else 5 at spacing 16
and above, else 3), 3 translation steps and 2 reductions. The loop: `****************************************`,
`Nine parameter search.  iteration %d nscales = %d ...`, the stars; the call with angles ±`MAX_ANGLE x scale`, scales
`1 ± max_scale_pct` (shrunk as below), translations ±`scale x spacing / 16 x MAX_TRANS`; `Result so far: scale %2.3f:
max_log_p=%2.3f, old_max_log_p =%2.3f (thresh=%2.1f)` and the matrix; an iteration that does not beat `old + |tol x
old|` (or whose criterion is NaN: FS-1394) quarters `scale` (below the minimum search scale, `MIN_SEARCH_SCALE`
quartered at spacing 8 and above: `min search scale %f reached` and the loop ends), shrinks the scale range by the
same factor around 1, sets `done` when the previous scale had no good step, `reducing scale to %2.4f`; `iteration
took %d minutes and %d seconds.`; the loop goes on while fewer than `MIN_SCALES` scales were taken or not `done`.
`MIN_SCALES` is 3 without `-scales`, else that option's own number: with 1 the search ends after the first call when it gains nothing, with 2 (at a spacing of 8 or more) after the second division
when nothing was found since the first; with 3 and more the least scale comes first. `start_t` grows by the iterations taken; one that ends at the least scale is not counted.

**The EM alignment** (`MRIemAlign`): `Aligning input volume to GCA...`, `Transform matrix` and the matrix (5
decimals), `nsamples %d`, `Quasinewton: input matrix` and the matrix; then up to 6 rounds of `OpenDFPMin` (`freesurfer-maths.md`) over the transform's first three
rows (12 parameters) with tolerance `tol`, minimizing minus the mean log probability (§4, with the alignment's
clamp), each round after the first printing `pass %d through quasi-newton minimization...`; each step prints
`dfp_em_step_func: %03d: -log(p) = %2.1f` and writes the log's line; each round goes on from the minimiser's best point and value, in both modes (the other reading of FS-37 does not show in this program: 53
option sets of the clean room's, **observed**); each round ends with `after pass:transform: (
%2.2f, ...)` (three rows); the rounds stop when `(old - new) / old` (`float`) is not above `tol`. **`-rigid`** restrains nothing while the rounds run: when they have ended, the transform's rotation
part is made orthonormal (Gram-Schmidt of the columns, `double`; the fourth column stays). **Then, in every mode**, minus the criterion is computed once more, `outof QuasiNewtonEMA: %03d: -log(p) = %6.1f  tol %f`
printed with it (the number: the steps so far plus 1, plus 2 after a repetition, ...), and the whole alignment begins again, from the line `Quasinewton: input matrix`, as long as `(new - old) / old`
(`float`, `old` the value before) is above `tol`: for values above 0 that is while it got *worse*, which only `-rigid`'s correction brings about. The gradient:
for each sample (in order) its voxel (the prior point through the inverse, `float`, `nint`; outside: no term), the
class of its label at that voxel's node through the forward transform (none: mean 0, inverse variance 1, no
determinant), the inverse covariance (one input: `1/variance` narrowed; 0 or not finite: no term), the image's
central differences at the voxel over twice the voxel size (outside the volume: the volume's outside value) and 1
for the fourth coordinate, `d = mean - value`; the term `D^T (C^-1 (d x^T))` (`x` = (x, y, z, 0) the voxel, `D` the
inputs' gradient rows; `float` dot products), the terms added in order (`float`), the inverse covariances'
determinants averaged (`double`); the gradient is the terms' first three rows times `dt * l_intensity / (avg_det x
ninputs x nsamples)` (`float`).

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

## 5a. `-w n` (the snapshots)

`main` always sets `DIAG_WRITE`, so a nonzero `n` writes, in the working folder, under the output's base name `b`:
after `-insert` the atlas's most likely volume on the input's grid, its views `b_target` and `writing target volume to
b_target.mgz...` (flushed) and the volume; at the first pass (a positive `n`, without `-noiscale`) before the histogram
scaling `writing snapshot to b_before_intensity.mgz...` (flushed) and the aligned input (below), and after it
(positive `n`) `writing snapshot to b000.mgz...`, the aligned input, its views `b000` and the samples' volumes
`b000_fsamples.mgz`, `b000_pvals.mgz`, `b000_means.mgz` (§6's writers at the current transform: `writing samples to
...`, `writing sample pvals to ...`, and for the means a `float` volume of the atlas's inputs as frames holding each
sample's class means, printed `writing sample pvals to ...`); after the translation search (without `-t`/`-l`) the
views `bNNN` (`NNN` the step number `%03d`), `writing image after centering to bNNN.mgz...` (flushed), the volume, the
three sample volumes `bNNN_*.mgz` and the input resampled through the inverse transform `bNNN.inv.mgz` (every input); after each
nine-parameter iteration (step `start_t + iteration + 1`) the views, `writing bNNN.mgz`, the volume and the labels and
means volumes (`%3.3d`); within each EM alignment (positive `n`) every `n`-th step, counted from the start of each round: the transform taken to world
coordinates and back (the input's geometry both times) and applied as a linear transform array without geometries (whose `INFO:` lines about the missing ones appear on standard error,
`specs/freesurfer-volume.md`), **every input** resampled through it (trilinear; on the input's own grid and axes; the atlas's
extent, voxel sizes and axes when the input's voxels are smaller), its views and `bNNN.mgz`, `writing transformed samples
to bNNN_fsamples.mgz....` and the labels volume, flushed; after every sample's classes are set (step `start_t`) the
views, `bNNN.mgz` and the three sample volumes; after the final EM the views and `bNNN.mgz`. After `-insert` a voxel of `b_target` takes the last class of its label in its node. The aligned input: its
first frame resampled through the voxel transform (trilinear) with the atlas's geometry; when its voxels are smaller
than the atlas's, the atlas's extent from the corner with the atlas's voxel sizes; else the input's extent and voxel sizes stay. Its views are made of the volume with the atlas's axes.

The views (`MRIwriteImageViews`): `cor_<name>.tif`, `sag_<name>.tif`, `hor_<name>.tif`: a coronal slice at `Gsz` (for
a coronal volume; `Gsx` for others), else `Gvz`, else the middle; sagittal at `Gsx` (or `Gsz`), else `Gvx`, else the
middle; horizontal at `Gsy`, else `Gvy` when inside, else the middle (*the middle* is the image view's slice -1: `nint(0.4 d)` where the volume's slices run along the view, `nint(0.6 d)`
for the other two; in this program `Gvx` is set by `-rh` alone (§2), and by the environment's `DIAGVX`, `DIAGVY`, `DIAGVZ`; `-debug_voxel` and `-lh` set none); each made an image of bytes (scaled from its
smallest to its largest value: `freesurfer-volume.md`), rescaled to `IMAGE_SIZE` rows (512, or the environment's
`IMAGE_SIZE`) unless the factor is within `FLT_EPSILON` of 1, written as TIFF (`freesurfer-io.md`; FS-874's labels).
The snapshots do not change the transform (FS-1444: FreeSurfer's do, keeping each pass's EM result).

**`-debug_voxel x y z`** beside its own line: whenever labels' scales are applied to the atlas (in every run: §2 item 5, with `-lscale` or without, where every scale is 0), the **node** with these three
numbers reports. A line for each change of the order of its classes' means (at most 11): `ordering of labels <a> and <b> changed, modifying means by %2.0f (%2.1f) and %2.0f (%2.1f)`: `<b>` the label that stood
at the first rank whose label changed, `<a>` the one that stands there now; the first and third numbers are the means after the change of the classes whose *index* in the node is that rank and the rank `<b>` has now; the second
and fourth both the change of `<a>`. Then for each class whose label has a scale other than 0 `scaling gc for label <name> at (x, y, z) from %2.1f to %2.1f`. With `-debug_label l` the lines of other labels are left out.
`mri_ca_register` and `mri_ca_label` apply scales by the same step and print the same lines with their own `-debug_voxel`.

## 6. `-fsamples`, `-norm`

`-fsamples f`: `writing transformed samples to <f> and pvals to <base>.pvals.mgz...`; a byte volume of the input's
extent and header, each sample whose prior point maps inside through the final transform's inverse (strictly: its place before the rounding within 0 and extent - 1) set to its label
(29 for unknown, 0 below), `writing samples to <f>`; `samples written`; then a `float` volume (the input's extent with the atlas's voxel sizes, axes and centre) of each such sample's posterior: its Gaussian density
`exp(-d) / sqrt(det)` (`d` the squared Mahalanobis distance) times its label's prior, over the same density times the
sum of its prior point's priors (unless that sum is below 1e-15); `writing sample pvals to <base>.pvals.mgz`.

`-norm f`: the criterion under the final transform, then every sample not of the four white matter labels (2, 41, 7,
46) gets log probability -100000 and label -1; the samples of a label above 0 whose Mahalanobis distance at their
voxel is at least 2 become unknown with -1000000; the samples ranked by log probability (a stable sort, read from the
largest: equal values in decreasing index order); `sorting %d (%d/%d l/r cerebellum) white matter points by
likelihood` (the counts hold every white matter sample, inside the volume or not); the first `nint(nused * p)` kept, and after them the cerebellar white matter samples up to `nint(n * p +
0.9)` of each side; every other sample -1; `%d/%d (l/r) cerebellar points initially in top %d%%, min (%d,%d)`. No
control point: `mri_em_register: too few control points (%d) for normalization` (`ERROR_BADPARM`, the program goes
on; after `Numerical result out of range` when an earlier search left that error). Otherwise `-nsamples`' file written as `-fsamples`' first volume, the input normalized
(`GCAnormalizeSamples`: below), `writing normalized volume to %s...`, written (`could not write normalized volume to
%s`, `ERROR_BADFILE`).

The normalization: a bias field (short, thousandths, 1000 by default) of the input's extent; `-f`'s control points
(`freesurfer-filter.md`) get the most likely white matter, cerebellar white matter or brain stem class's
`1000 * mean / value` (value 0 taken as 1; clamped to 750..1250); every kept sample (labels 29 and 61 made unknown)
marks its voxel with `1000 * mean / value` averaged over the inputs (in `float`, rounded by `nint` to a short); the
marked voxels' mean and deviation (`bias field = %2.3f +- %2.3f` in units of 1000), the voxels beyond 4 deviations
reset (`%d of %d control points discarded`); the field filled by the Voronoi rule, downsampled by 2, smoothed with a
Gaussian of 16, upsampled by 2, smoothed with a Gaussian of 2 (FS-1388 for an odd extent); each input voxel times its
bias (the short over 1000 in `float`, the product in `double`; bytes clamped to 0..255, bytes, shorts and unsigned shorts rounded by `nint` and wrapped; `float` kept); another
type: FS-1389.

## 7. Exit statuses, threads, standard output

0 on success; 1 for the help, an unknown option, a missing value (default) and the clear errors; the library's
`ErrorExit` codes as `freesurfer-core.md` gives them (`ERROR_NOFILE` 255, `ERROR_BADPARM` 252, `ERROR_BADFILE` 251,
`ERROR_UNSUPPORTED` 253); `reproduce`'s crashes 139 and the abort 134. Standard output is the C library's buffer
(4096 bytes to a pipe): a crash keeps what was flushed (every option, the reads, the searches' headers and each EM
step flush). Threads: the result is the same for any count (FreeSurfer's own outputs do not depend on it). The log
file `<base>.log` (in the working folder): the EM's parameters and each step's line.

## 8. The defects (`larmorx_core::defects`)

FS-1371 to FS-1394 and FS-1441 to FS-1450 (the register's texts), with FS-22, FS-37, FS-286, FS-615, FS-874, FS-01 and
GLIBC-07 from the library modules. Each defect's `reproduce` and default as the register says.

## 9. Validation plan (for the clean room)

- recon-all's two calls, the short command lines and the judging: `specs/freesurfer-mri-em-register.md` §6, with its open tool.
- The options here, against the official program as a black box: a small atlas written in the atlas file format (16^3
  priors of 2 mm and 8^3 nodes of 4 mm over a 32^3 head of 1 mm: white matter, cortex, ventricles, CSF, cerebellum and
  brain stem in both hemispheres), head volumes of the same pattern moved by a few voxels, with bright vessel voxels
  in the white matter (without them the histogram fit reads past its histogram: FS-22), the same atlas with neighbour
  statistics, as a parameter atlas (T1 and PD means) and as FLASH atlases of one and two sequences, inputs carrying
  TR, flip angle and TE (`-exvivo` reaches FreeSurfer's atlas update without its crash with `-t` of the identity and
  `-scales 0`; `-w` with small `IMAGE_SIZE` values), every option above, the
  command line's failures and output names of 99 to 110 characters; the official program at one thread with
  `FS_DISABLE_LANG=1`, never a diagnostic level above 0 (the licence check prints the licence file). The times, the
  `#VMPC#` and `FSRUNTIME@` lines masked.
- recon-all's recorded calls (six classic runs: `-skull` then `-uns 3 -mask brainmask.mgz`; six v8 runs: the second)
  byte for byte: the transform (but its creation line), the log, standard output (the times masked).
