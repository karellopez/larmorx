# `mri_em_register` (FreeSurfer 8.2.0): program-level behaviour spec

**A program-level spec**, the second after `specs/freesurfer-mri-ca-register.md` (the trial the user decided on
2026-12-10, whose form this file keeps). It describes the whole program: what it reads, what it writes, the quantity
it maximises and how FreeSurfer looks for it, so that a clean room can design its own, much faster implementation and
be judged on the program's output against FreeSurfer's own spread (`docs/porting-guide.md` §3 and "Program-level clean
rooms for the heavy programs"; PLAN.md §11.3). Written by the spec writer (FreeSurfer's foundations, track E, relay
41) from FreeSurfer 8.2.0's source, its documentation, black-box runs of the official program and the replica author's
`specs/mri_em_register.md` (below); behaviour, maths, conventions, messages and the validation plan, never code or
routines (`docs/porting-guide.md` §1). What black-box runs confirmed is marked **(observed)**.

Each rule of the method is marked:

- **MUST**: the model itself, a default, or a detail measured to move the result: the clean room keeps it.
- **FREE**: how it is computed (order of operations, data layout, threads, how the best transform is found, caching,
  precision beyond what §6 needs): the clean room chooses.

**The two specs of this program.** `specs/mri_em_register.md` (the replica author's) states every option's effect in
full, the rare ones included (the FLASH and parameter atlases, `-exvivo`, `-example`, `-renorm`, `-insert`, `-norm`,
`-w`'s snapshots). This file states recon-all's two calls completely, says of every other option what holds, and
points there for its rules (**"the options spec"** below, with its section). Where the two differ, this file is right;
the options spec was corrected in relay 41 where the check of §6.5 showed an error.

**Status (relay 41 of the spec writer, 2026-12-22).**

| Part | State |
|---|---|
| §1 Where it runs, §2 The command line, §3 The files | READY |
| §4 The method | READY: §4.2 to §4.6 checked by a model written from this text (§6.5) |
| §5 Standard output and the log | READY |
| §6 The validation plan and FreeSurfer's measured spread | READY: the tool, the spread, **the judging rule (§6.3), decided 2026-12-22** (item 5's two label limits filled in on 2026-12-23 in the form decided before) |
| §7 The speed plan, §8 Defects, §9 Open items | READY |

## 1. Where it runs

`mri_em_register` finds the affine transform (12 numbers) that places a head in a probabilistic atlas (Fischl et al.
2002, Neuron 33:341-355; 2004, NeuroImage 23:S69-S84). recon-all runs it twice in the classic stream and once in the
v8 stream, always in the subject's `mri` folder:

| Call | Stream | Command | Reads | Writes |
|---|---|---|---|---|
| **skull** | classic | `mri_em_register -skull nu.mgz <average>/RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta` | `nu.mgz`, the atlas with skull | the transform, `talairach_with_skull.log` |
| **brain** | classic, v8 | `mri_em_register -uns 3 -mask brainmask.mgz nu.mgz <average>/RB_all_2020-01-02.gca transforms/talairach.lta` | `nu.mgz`, `brainmask.mgz`, the atlas | the transform, `talairach.log` |

`<average>` is `$FREESURFER_HOME/average`, given as an absolute path. Who reads the outputs:

- `talairach_with_skull.lta`: `mri_watershed -T1 -brain_atlas <atlas with skull> transforms/talairach_with_skull.lta
  T1.mgz brainmask.auto.mgz` (the skull stripping's prior);
- `talairach.lta`: `mri_ca_normalize`, `mri_ca_register` (`-T`), `mri_ca_label`'s and `mri_cc`'s chain, and the
  statistics' head size (`mri_segstats --etiv`-like steps read `talairach.xfm`, another file: not this program's).

FreeSurfer's times **(observed)**, seconds, both programs timed in turns by the replica's track: ds000005-sub-01's
brain call 353.4 / 94.3 / 60.8 at 1 / 4 / 8 threads, ds000228-sub-pixar008's 428.6 / 140.5 / 99.1; the replica 160.9 /
43.5 / 29.5 and 196.2 / 54.2 / 35.6. Its peak memory on these calls: 614 to 628 MB.

## 2. The command line

### 2.1 The form

`mri_em_register [options] <input> [<input> ...] <atlas.gca> <output transform>`

First the version options (`--version`, `--all-info`: `specs/freesurfer-core.md`; alone: status 0). Then options are
taken while the next argument starts with `-`; the first that does not ends them (MUST). Fewer than three arguments
left: the help text (§2.6) on standard output and status 1. The last argument is the output, the one before it the
atlas, all before them inputs. After the options (MUST, in this order): the thread line,
`reading <n> input volumes...`, `logging results to <base>.log` (§5), `<base>` the output's file name without its
folder and extension.

A `<base>` of 100 characters or more: FreeSurfer aborts (FS-1374, §8).

### 2.2 How an option is matched (MUST)

The name after the dash is put in upper case, so options are accepted in any case and an unknown one is printed in
upper case. It is compared with the names of §2.3 as a whole; when none matches, its **first letter** alone decides:
`D R T B S V N W P M L F` are the single-letter options of the options spec's §1 (`-nonsense 3` is `-n 3`,
`-mAnything 0.3` is `-m 0.3`, **observed**), `H U ?` the help; any other letter:
`unknown option <the argument in upper case>` on standard output and status 1. Values are read with the C library's
`atof` and `atoi` (text that is not a number: 0). A missing value: FS-1375 (§8).

### 2.3 The options

What each option sets, its default and its message (one line, `\n` after it). The full effect of those marked *(opt)*
is in the options spec's §1 to §3, §5a and §6 (MUST: the effect; FREE: how).

| Option | Value and default | Message | Effect |
|---|---|---|---|
| `-skull` | | `aligning to atlas containing skull, setting unknown_nbr_spacing = 5` | the unknown samples' neighbourhood 5 (§4.4); nothing else (FS-1376) |
| `-uns n` | 1 | `setting unknown_nbr_spacing = %d` | that neighbourhood `n` |
| `-mask f` | none | `using MR volume %s to mask input volume...` | §3.2 |
| `-clamp v` | 6 | `setting robust clamp to %2.3f` | the log probability's lower bound `-v` (§4.5) |
| `-prior v` | 0.5 | `using prior threshold %2.2f` | the thinned samples' prior threshold (§4.4) |
| `-spacing n` | 8 | `using max GCA spacing %d...` | the first pass's sample spacing, mm |
| `-scales n` | 1 | `finding optimal linear transform over %d scales...` | the number of passes, the spacing halved after each |
| `-max_angle d` | 30 | `using %2.2f deg as max angle for rotational search` | FreeSurfer's search (§4.6): the largest angle, degrees (the help says radians) |
| `-max_scale p` | 0.15 | `using %2.2f%% as max scaling delta ([%2.3f %2.3f])` | its scale range `1 ± p` |
| `-trans v` | 30 | `setting max translation search range to be %2.1f` | its translation range `v x spacing / 16` |
| `-steps n` | 5 | `taking %d angular steps...` | its angle steps |
| `-nscales n` | 3 (5 at spacing 16 and more) | `sampling scaling %d times at each scale` | its scale steps |
| `-s n` | | `examining %2.0f different trans/rot/scale values...` | its angle and scale steps `n` |
| `-tol v` | search 0.001, alignment 1e-5 | `tol = %2.2e` | both (§4.6, §4.7) |
| `-rigid` | off | `constraining transform to be rigid` | no scales, no shears (§4.6) |
| `-noiscale`, `-iscale v` | histogram scaling | `disabling intensity scaling...`; `scaling image intensities by %2.3f` | §4.3 without the scaling, or with `v` after `-noiscale` |
| `-t f`, `-l f g` | the identity | `using previously computed transform %s`; `reading previously computed atlas xform %s and applying registration %s` | the starting transform (§3.4); no translation search (§4.6) |
| `-var`, `-robust` | mean log probability | `minimizing within-label intensity variance`; (none) | another criterion *(opt §4)* |
| `-novar` | off | `not using variance estimates` | every covariance the average one *(opt §2)* |
| `-b s`, `-d x y z`, `-r x y z` | none | *(opt §3)* | the input blurred, moved, turned before the start |
| `-tr v`, `-te v`, `-alpha d` | the files' | `using TR=%2.1f msec`, `using TE=%2.1f msec`, `using alpha=%2.0f degrees` | FLASH atlases only *(opt §2a)* |
| `-threads n` | `OMP_NUM_THREADS` | `threads %d` | the thread count (the result does not depend on it: §6.4) |
| `-n n`, `-dt v`, `-m v` | 25, 5e-6, 0.8 | `niterations = %d`, `dt = %2.2e`, `momentum = %2.2f` | printed again in the log and by §4.7 (§5); the result does not depend on `-n`, `-m` |
| `-lh`, `-rh`, `-nocerebellum`, `-baby`, `-lscale l s`, `-renorm f`, `-example t1 seg`, `-insert ...`, `-bigvent`, `-vent_spacing n`, `-flash`, `-flash_parms f`, `-nomap`, `-t2mask f t`, `-amask a f t` | off | *(opt §1)* | the atlas or the input changed before §4 *(opt §2, §2a, §3)* |
| `-exvivo` | off | `assuming input is ex vivo image with unknown conditional distributions` | *(opt §2b)* |
| `-fsamples f`, `-nsamples f`, `-samples f`, `-norm f`, `-f f`, `-p v`, `-write_mean f`, `-w n` | off | *(opt §1)* | more files written *(opt §4 to §6)* |
| `-center`, `-noscale`, `-transonly`, `-num n`, `-area v`, `-nlarea v`, `-levels n`, `-intensity v`, `-reduce n`, `-dist v`, `-rusage f`, `-diag f`, `-debug_voxel x y z`, `-debug_label l`, `-v n` | | *(opt §1)* | the message only (`-diag`: an empty file) |
| `-contrast` | | `using contrast to find labels...` | no longer supported (FS-1383) |

A clean room may refuse the rows of the atlas or input changes, `-exvivo`, and the rows of more files with a clear
message until a later part builds them (the trial's rule); recon-all uses none.

### 2.4 Exit statuses (MUST)

0 on success. 1: the help, an unknown option, a missing value (default), the clear errors of §8. The fatal errors:

| Status | When | Message (standard error, after the operating system's message where there is one) |
|---|---|---|
| 255 | the atlas cannot be read | `mri_em_register: could not open GCA <name>.` and an empty line, after the reader's own error |
| 255 | an input, the mask cannot be read | `mri_em_register: could not open input volume <name>.`; `... could not open mask volume <name>.` |
| 255 | `-t`'s, `-l`'s files | `mri_em_register: could not read xform from <name>`; `... could not read transform from <name>`; `... could not read registration from <name>` |
| 252 | the inputs' count is not the atlas's | `mri_em_register: must specify <atlas's> input volumes, not <given> for this atlas` |
| 252 | no white matter peak in the input (§4.3) | `GCAhistoScaleImageIntensities: could not find wm peak` |
| 251 | `-t` of another type than voxel to voxel | `mri_em_register: must be LINEAR_VOX_TO_VOX (=0), but <type>` |

### 2.5 An output that cannot be written

`LTAwrite(<name>): can't create file` (standard error), then the program goes on to its last lines and ends with
status 0 (**(observed)**: a folder that does not exist). By default larmorx ends with status 1 after the same message
(rule A: a registration whose result is lost is not a success); `reproduce` keeps 0 (FS-1488).

### 2.6 The help text (**observed**)

Printed for `--help`, `--usage`, `-h`, `-u`, `-?` and for fewer than three arguments, on standard output, status 1; a
tab is written `\t`:

```
\t\t\t\tHelp

NAME
\tmri_em_register

SYNOPSIS
\tmri_em_register [options] <in brain volume> <template gca> <output 
\ttransform name>

DESCRIPTION
\tThis program creates a tranform in lta format

POSITIONAL ARGUMENTS
\t<in brain volume>
\t\tinput volume

\t<template gca>
\t\ttemplate gca

\t<output transform name>
\t\toutput transform

REQUIRED FLAGGED ARGUMENTS
\tNone

OPTIONAL FLAGGED ARGUMENTS
\t-dist distance

\t-nomap

\t-flash
\t\tuse FLASH forward model to predict intensity values

\t-mask <volname>
\t\tuse volname as a mask

\t-skull
\t\talign to atlas containing skull (uns=5)

\t-uns nbrspacing
\t\talign to atlas containing skull setting unknown_nbr_spacing = 
\t\tnbrspacing

\t-diag diagfile
\t\topen diagfile for writing

\t-debug_voxel x y z
\t\tdebug voxel (x, y, z)

\t-debug_label label
\t\tdebug label (label)

\t-tr TR
\t\tuse TR msec

\t-te TE
\t\tuse TE msec

\t-alpha alpha
\t\tuse alpha degrees

\t-example T1 seg
\t\tuse T1 and seg as example T1 and segmentations respectively

\t-samples fname
\t\twrite control points to fname

\t-fsamples fname
\t\twrite transformed control points to fname

\t-nsamples fname
\t\twrite transformed normalization control points to fname

\t-contrast
\t\tuse contrast to find labels

\t-flash_parms parameterfile
\t\tuse FLASH forward model and tissue parms in parameterfile to 
\t\tpredict intensity values

\t-transonly
\t\tonly compute translation parameters

\t-write_mean fname
\t\twrite gca means to fname

\t-prior min_prior
\t\tuse prior threshold min_prior

\t-spacing <int>
\t\tuse max GCA spacing

\t-scales <int>
\t\tfind optimal linear transform over int scales

\t-novar
\t\tdo not use variance estimates

\t-dt dt

\t-tol tol

\t-center
\t\tuse GCA centroid as origin of transform

\t-noscale
\t\tdisable scaling

\t-noiscale
\t\tdisable intensity scaling

\t-num num_xforms
\t\tfind a total of num_xforms linear transforms

\t-area area

\t-nlarea nlarea

\t-levels levels

\t-intensity intensity

\t-reduce nreductions
\t\treduce input images nreductions times before aligning

\t-nsamples nsamples
\t\tusing n samples of GCA

\t-norm fname
\t\tnormalize intensity and write to fname

\t-trans max_trans
\t\tsetting max translation search range to be max_trans

\t-steps max_angles
\t\ttaking max_angles angular steps

\t-l xform long_reg
\t\tLongitudinal: read previously computed atlas xform and apply 
\t\tregistration long_reg

\t-f cpfile
\t\tread manually defined control points from cpfile

\t-d tx ty tz

\t-r rx ry rz

\t-t xform
\t\tusing previously computed transform xform

\t-b blur_sigma
\t\tblurring input image with sigma=blur_sigma

\t-v diagno

\t-s max_angles

\t-max_angle max_angle
\t\tmax_angle for rotational search in radians (def=15 deg)

\t-n niters
\t\tniterations = niters

\t-w write_iters
\t\twrite iterations = write_iters

\t-p ctl_point_pct
\t\tuse top pct percent wm points as control points

\t-m momentum
\t\tset momentum

\t-threads nompthreads

OUTPUTS
\ttranform
\t\ttransform in lta format

EXAMPLE 1
\tmri_em_register -mask subject1/mri/brain subject1/mri/nu single_
\tone.gca subject1/mri/transforms/talairach_one.lta

BUGS
\tNone

REPORTING
\tReport bugs to <freesurfer@nmr.mgh.harvard.edu>


```

## 3. The files

### 3.1 The input volumes

Read as `specs/freesurfer-mri-ca-register.md` §3.1 says (MGH/MGZ in recon-all's calls, any format FreeSurfer reads
accepted; several inputs become the frames of one volume of the first's type and header; the first frame of each is
taken). recon-all's `nu.mgz`: 256 x 256 x 256 voxels of 1 mm, unsigned bytes, one frame (LIA). Its header names
`transforms/talairach.xfm` by its absolute path; the reader reads that file, the program does not use it (FREE).

### 3.2 The mask (`-mask`, MUST)

Read once per input. Every input voxel whose mask voxel holds a value **below 5** (0, 1, 2, 3 or 4: five passes, each
printing `MRImask(): AllowDiffGeom = 1`) becomes 0. The mask is read at the input's voxel indices. This happens before
everything of §4: the mask changes the image, not the samples: a sample falling where the mask is low meets the value
0 and is scored with it (§4.5).

### 3.3 The atlas (`.gca`)

The file and its coordinates: `specs/freesurfer-mri-ca-register.md` §3.3, whole (the layout is
`specs/freesurfer-io.md` §132 items 2 to 7, the coordinates, the prior of a label at a point with its rule for an
absent label). MUST here too:

- prior point `p` (three whole numbers) lies at atlas voxel `s_p p`; a prior point's node is `(int)(p s_p / s_n)` per
  axis;
- a **node's** own prior point is `(int)(n s_n / s_p)` per axis; a class's **training count** is `(int)(t P)`, `t` its
  node's total training count and `P` its label's prior at that prior point (the rule above, never 0).

The two atlases **(observed)**: version 5.0, one input, prior grid 128³ (`s_p` = 2), node grid 64³ (`s_n` = 4), 256³
voxels of 1 mm: `RB_all_withskull_2020_01_02.gca` 76,631,396 bytes, 344,615 classes, 2,626,408 stored priors;
`RB_all_2020-01-02.gca` 71,651,552 bytes, 324,992 and 2,450,897.

The neighbour statistics are not used (`freeing gibbs priors...done.`; FREE: skip them when reading).

### 3.4 The starting transform

Without `-t` and `-l`: voxel to voxel, the input's voxel sizes on the diagonal (the identity for recon-all's), printed
as `accounting for voxel sizes in initial transform` (MUST). `-t f`: the file read as `specs/freesurfer-volume.md` §21
reads a linear transform; voxel to voxel only (§2.4). `-l f g`: `F G⁻¹`, `F` and `G` the matrices of the two files.

### 3.5 The output transform (`.lta`, MUST)

A text file, written as `specs/freesurfer-volume.md` §62's `LTAwriteEx` writes an array of one transform (the name's
extension decides: `.xfm` gives MINC's form after the messages of the options spec's §5; `.dat`, `.reg`, `.fslmat`
their forms). recon-all's, line by line **(observed)**:

- `# transform file <output name as given>`, `# created by <user> on <date>`, an empty line;
- `type      = 0 # LINEAR_VOX_TO_VOX`, `nxforms   = 1`;
- `mean      = %2.4f %2.4f %2.4f`: the centre `specs/freesurfer-mri.md` §20 gives a new array for the input **after
  §3.2's mask** and before §4.3's scaling (the box of the voxels above 70, corner plus half the extent in whole
  numbers): 131, 142 and 106 for ds000005-sub-01's brain call;
- `sigma     = 10000.0000`, `1 4 4`;
- the matrix, four rows of four `%.15e` each followed by a blank: `L`, from the input's voxels to the atlas's voxels,
  as `float`s;
- `src volume info` and the input's geometry (`filename = nu.mgz`: the first input's name as given), `dst volume info`
  and the atlas's (`filename = <the atlas as given>`), each `valid = 1  # volume info valid`, `filename`, `volume`,
  `voxelsize`, `xras`, `yras`, `zras`, `cras` as §62 prints a geometry.

Everything but the second line and the matrix must equal FreeSurfer's on the same input (§6.2).

### 3.6 The log (`<base>.log`)

In the **working folder** (not the output's), opened for appending when each alignment of §4.7 starts: an earlier
run's log stays above. One that cannot be opened ends the program: `mri_em_register: could not open log file <name>`
(status 255). Its lines: §5.

## 4. The method

### 4.1 Overview (MUST)

The program looks for the affine voxel-to-voxel map `L` (input to atlas; three rows of four numbers) under which the
input's intensities are most likely given the atlas. The atlas gives a set of **samples** (§4.4): prior points `p_i`,
each with a label, that label's Gaussian class (mean `μ_i`, variance `σ_i²`) and its prior `π_i`. The **criterion**
(§4.5) is the mean over the samples of the log probability of the input's value at the voxel where `L⁻¹` puts each
sample. `L` is found from coarse to fine (§4.6) and polished (§4.7).

Two sample sets are used: a **thinned** set of about 3,000 for the search, and **all** samples (about 300,000) for the
last polish. **The thinned set decides the result.** Measured with the model of §6.5 on recon-all's twelve calls
**(observed)**: from FreeSurfer's transform, the nearest maximum of the criterion lies 0.26 mm away in the brain (the
average displacement, mean of the twelve; 0.00 to 1.50) over the thinned set, and 3.9 mm (2.2 to 7.4) over all
samples; FreeSurfer's last step, which works on all samples, moves the transform by only 0.08 mm (0.00 to 0.63, §4.7).
So maximising over all samples, or over another thinning, gives another registration: the thinning is part of the
model (§4.4).

### 4.2 The atlas's model (MUST, in this order)

1. The atlas is read (§3.3).
2. The options that change it, in the options spec's order (`-baby`, `-lh`, `-rh`, `-nocerebellum`, `-novar`).
3. **The variances' repair.** With `N = n (n + 1) / 2 + n` for `n` inputs (2 for one input): the average variance `v̄`
   over the classes with enough data (a training count of 0 and a covariance determinant above 1, or
   `count x n > 2.5 N`); the message `average std = %2.1f   using min determinant for regularization = %2.1f` (`√v̄`;
   `m = v̄ / 10`; with several inputs one `%2.1f ` each and the variances' product over `10ⁿ`). Then every class whose
   determinant is 0 or below (or whose covariance has no inverse) is *singular*, and every other one with
   `count x n < 2 N` and a determinant below 0.1, or with a determinant below `m`, is *ill-conditioned*: both get `v̄`
   **added** to their variance. The message
   `<singular> singular and <ill-conditioned> ill-conditioned covariance matrices regularized` **(observed**: the
   skull atlas 23.0, 52.8, 0 and 9,205; the other 7.2, 5.2, 0 and 884**)**.
4. `-lscale`'s label scales, `-renorm` (the options spec's §2).

### 4.3 The input's intensities (MUST)

Once, at the start of the first pass (after §4.5's first criterion value, §5), the input is multiplied by one number
that puts its white matter where the atlas's is. The histogram functions named are `specs/freesurfer-maths.md`'s (§5
and §21), `MRIhistogram` and `MRIhistogramRegion` `specs/freesurfer-volume.md` §52's, the head's box its §20.

1. **The atlas's modes.** Per label a histogram of 256 bins of whole intensities: every class of the label adds its
   prior (§3.3's rule at its node's prior point) to the bin of its mean rounded to the nearest whole number (clamped
   to 0..255); the highest bin (`HISTOfindHighestPeakInRegion` over all bins) is the mode. The white matter mode `W`
   from label 2, the gray matter's from label 3 (41 and 42 for an atlas without the left hemisphere).
   `resetting wm mean[0]: %2.0f --> %2.0f`: before the arrow the label's mean (its classes' means weighted by the same
   priors), after it `W`; `resetting gm mean[0]: ...` prints the mode twice. With several inputs, one pair each, then
   the input with the largest white minus gray difference is the T1-like one (`input volume #%d is the most T1-like`,
   from 1).
2. **The real-data threshold.** The T1-like input smoothed by a 5 x 5 x 5 mean (`specs/freesurfer-filter.md` §11); its
   histogram of `nint(max - min + 1)` bins, the zero bin cleared, smoothed with sigma 2; the first peak
   (`HISTOfindFirstPeak(h, 5, 0.1)`); the end of that peak (`HISTOfindEndOfPeak(h, peak, 0.25)`); when more than 40
   bins past the peak, the next valley (`HISTOfindNextValley(h, peak)`), and when that is still more than 40 bins past
   it, the peak plus 39. The threshold is that bin's value, at most a quarter of the smoothed input's maximum
   (FreeSurfer uses the stripped head's bound in both calls: FS-1376): `using real data threshold=%2.1f`.
3. **The white matter's box.** The head's box above the threshold in the smoothed input:
   `skull bounding box = (%d, %d, %d) --> (%d, %d, %d)` (first and last voxels). The line
   `finding center of left hemi white matter`, then the point `x0 = x + dx / 3`, `y0 = y + dy / 3`, `z0 = z + dz / 2`
   (`x`, `dx`, ... the box's corner and extents, whole-number divisions), or `x0 = x + 2 dx / 3` when the atlas's most
   likely labels hold more than twice as many voxels of label 2 as of label 41;
   `using (%.0f, %.0f, %.0f) as brain centroid of <label name>...` (the right white matter, 41, for both atlases). The
   box: each extent divided by 4 (whole numbers), its corner `(int)(x0 - extent / 2)` (the half in whole numbers), and
   so on.
4. **The white matter's peak.** In the unsmoothed input with the voxels below the threshold (in the smoothed one) set
   to 0 (`MRImask(): AllowDiffGeom = 1`):
   `mean wm in atlas = %2.0f, using box (%d,%d,%d) --> (%d, %d,%d) to find MRI wm`; the box's histogram; for one input
   the bins from 0 to the threshold cleared; the zero bin cleared; when the input is conformed (256³ of 1 mm) the bins
   from 0 to 50 and from 241 to 255 cleared (`HISTOclearBins`); the last peak (`HISTOfindLastPeak(h, 14, 0.15)`), its
   bin's value printed (`before smoothing, mri peak at %d`; 0 when there is none, after a warning, below); smoothed
   with sigma 2, the last peak again with a window of 7. (Of several inputs one that is not the T1-like one: the
   highest peak from bin 1.)
5. **The fit's check.** `HISTOrobustGaussianFit(smoothed, 0.3)`: `robust fit to distribution - %2.0f +- %2.1f`. When
   its standard deviation is above `10 x mean / W` (`FS_HISTO_STD_THRESH` in the environment replaces the 10 and is
   printed, `FS_HISTO_STD_THRESH found in the environment resetting from 10 to %2.1f`, before the fit's line; voxels below 0.9 mm double it): `distribution too broad for accurate scaling - disabling`, and the peak is
   the bin of `W` (`specs/freesurfer-maths.md` §5.5's find bin on the smoothed histogram), its **value** then the peak as in item 6: a scale of 1 where that value is `W` cut to a whole number
   **(observed**: ds004173-sub-603309, both calls**)**, but not where the bins are wider or the input holds fractions (105 / 104 = 1.0096). Where that bin lies outside the histogram (bins of size 1, `W` past the last): `WARNING2: ...` with that
   bin as `mri_peak`, the peak 0, `after smoothing, mri peak at 0, scaling input intensities by inf`, and the program ends (§2.4) **(observed)**.
6. **The scale** `s = W / peak` (`float`; the peak a whole number, cut: a `float` input's bin of 98.6 gives 98): `after smoothing, mri peak at %d, scaling input intensities by %2.3f`,
   `scaling channel 0 by %g`. A peak of 0 ends the program (§2.4); a peak outside the histogram prints
   `WARNING: gca.c::GCAhistoScaleImageIntensities: h_mri->nbins=%d, mri_peak=%d` (`WARNING2: ...` for the second peak)
   and counts as 0.
7. Every voxel becomes `v x s`: for bytes the product in `float` cut to 0..255 and **truncated** (not rounded:
   rounding moves the criterion by about 0.01, **observed**); for floats the product; for 16-bit integers rounded to
   the nearest.

### 4.4 The samples (MUST)

**A prior point's most likely label**: the one of its largest stored prior, the last of equal ones. A point is **near
other labels** when at least one prior point within `u` points of it on every axis (a cube of `2u + 1`; `u` = 5 for
the skull call, 3 for the brain call, else 1) has a most likely label other than 0.

**The thinned set** of a pass with spacing `s` (8 mm). The stride is `s / s_p` points (4), the half-window `h` its
half, truncated (2). The grid points `g` are the multiples of the stride on each axis below the prior grid's extent
(32³), taken with `x` outermost and `z` innermost. At each:

1. Over the prior points within `h` of `g` on every axis (the 5³ window, cut at the grid's edge): for each stored
   label **that has a class at that point's node**, the weight `w = prior x t` (`t` the point's training count) is
   summed per label; the training counts of all the window's points are summed too. A label's **share** is its weight
   over that total.
2. The **candidate label**. Label 0 is the candidate when `g` is near other labels, its share is at least `P` (0.5,
   `-prior`) and at least half its largest stored prior anywhere in the atlas. Then each label from 1 up, in order, is
   admitted when its share is at least `P`, or at least `f` times its largest stored prior anywhere (`f` = 0.5 for a
   stride of 2.5 or more, 0.75 from 1.5, else 0.9), and in either case at least `P / 2`; an admitted label replaces
   the candidate when the candidate is label 0, or when its share is larger, or when the shares are equal within 2⁻²³
   and it has been sampled fewer times so far. (`-vent_spacing`, `-bigvent`: the options spec's §4a.)
3. **The thinning.** From the second sample on, one random number `r` between 0 and 1 is drawn at **every** grid point
   (whether or not it has a candidate); the point is passed over when `r < c / n`, `c` the times the candidate has
   been sampled so far, `n` the samples so far. So a label that already fills most of the set is seldom taken again:
   the set balances the labels.
4. Without a candidate the point is passed over. Otherwise the sample is the window's prior point with the **largest
   stored prior** of the candidate label among those with a class of it at their node (`x` outermost, `z` innermost;
   the first of equal ones); it takes that prior and that class's mean and (repaired) variance, and the counts grow.
   (An unknown sample is also refused where the grid point of an earlier one lies within 2 atlas voxels on every axis: only at a stride of 1 point,
   spacing 2; at a stride of 2, spacing 4, none is refused, not even a prior point taken twice. FS-1373: the intensity test FreeSurfer means to make on unknown samples always passes.)

**The random numbers** (MUST): `specs/freesurfer-core.md` §9's stream seeded with **-1** when the program starts (the
generator is the main package's `larmorx_core::vnl_random`; not the C library's `rand`), its number between 0 and 1.
**Why a MUST**: the stream costs nothing and is deterministic, and another one gives another registration: the same
rule with other seeds moves FreeSurfer's result by 4.5 mm (skull calls) and 2.9 mm (brain calls) on average in the
brain (36 searches with three other seeds, 1.3 to 8.9 mm; §6.4), about three times what one unit of noise in the input
does.

The lines: `bounding unknown intensity as < %2.1f or > %2.1f ` (over the classes of labels other than 0 whose prior at
their node is at least 0.1: the smallest mean, and the largest of mean plus half the variance),
`total sample mean = %2.1f (%d zeros)` (the average over the samples of labels other than 0 of their windows' weighted
mean of that label; the count of samples of label 0).

**(observed)** With this rule the skull call has **3,292** samples (1,403 of label 0; 2,879 different prior points:
neighbouring windows share their borders, and a point drawn twice counts twice), sample mean 77.3; the brain call
**2,841** (1,017; 2,630), 79.1; the same for every head (the image plays no part). `emreg.py snapshot` shows
FreeSurfer's set: the samples' labels and class means as volumes, at the identity transform (sample `p` at voxel
`2 p`; label 0 written as 29).

**All samples**: every prior point with a stored label, except those whose most likely label is 0 and that are not
near other labels: its most likely label, that label's stored prior and its class at the point's node, else at the
nearest node that has one with a positive variance. (A label without any class: mean 0, variance 1, counted in
`those with gc cannot be found = %d` between two lines of 38 stars.) **(observed)**: 364,986 (skull) and 315,638
(brain), none without a class.

### 4.5 The criterion (MUST)

`C(L) = (1 / n) Σ_i c_i`, over the `n` samples:

- the sample's voxel `q_i = L⁻¹ (s_p p_i)`, each coordinate rounded to the nearest whole number (halves away from 0),
  no interpolation;
- inside the volume, with `v` the input's value there: `c_i = max(-K, log π_i - ½ log σ_i² - ½ (v - μ_i)² / σ_i²)`,
  `K` the clamp (6): the log of the class's density without its constant `-½ log 2π`, plus the log of the prior;
- outside: `c_i = -1,000,000`.

Larger is better. Precision beyond about 1e-6 of `C` is FREE (FreeSurfer: coordinates and matrices in `float`; a
sample whose coordinate is within rounding of a half may fall either side: the model of §6.5, in `double`, agrees with
96 values FreeSurfer printed with six decimals, ten of them but for one unit of the last). With several inputs
`(v - μ)² / σ²` is the squared Mahalanobis distance and `σ²` the determinant (FS-1450).

Check values, ds000005-sub-01 **(observed)**, `nu.mgz` as recorded (the brain call masked, §3.2), `C` of the thinned
set at the translation `L = (I | t)`:

| Call | `t` = 0 | `-10.526, -10.526, -10.526` (exactly `-200 + 9 x 400/19`) | the translation search's result |
|---|---|---|---|
| skull | -4.507 | -4.325045 | -4.127159 at (-4.27632, -18.09211, -0.98685) |
| brain | -4.143 | -4.001673 | -3.722311 at (-4.27632, -15.46053, -6.25000) |

### 4.6 Finding the best transform (FREE; FreeSurfer's way, and what it means for a clean room)

What must hold: the result is a transform whose criterion over the thinned set (§4.4) is as high as FreeSurfer's
(§6.3), found from the starting transform of §3.4. How is FREE. FreeSurfer's way is given in full because its **path**
decides where it lands: the criterion has several maxima of nearly equal height, millimetres apart (§6.4), and a
different search can end in another one.

**The translation search** (first pass, not with `-t` or `-l`), eight rounds. Round 1 scans the translations `t` with
each coordinate in `-200 + k x 400/19`, `k` = 0 to 19 (8,000 candidates `T(t) L`); the best one, if strictly better
than the current `L`, replaces `L`; every later round halves the range around 0 (±100, ±50, ...). First found wins
among equals (`x` outermost, `z` innermost), here and below. One line per round (§5).

**The nine-parameter search.** About the origin `O`, the centre of mass of the atlas's mean image: a byte volume of
the input's extents whose voxel `v` holds the sum over the labels stored at the prior point `nint(v / s_p)` (at most
the last point) of prior times class mean at that point's node (labels without a class there: 0), rounded; for both
recon-all calls the input's extents are the atlas's **(observed**: O = (125.1024, 142.1101, 111.1674) for the skull
atlas; (126.8021, 119.2903, 105.4209) for the other**)**. A candidate is

`T(t) · O S(s) O⁻¹ · O R_z(c) R_y(b) R_x(a) O⁻¹ · L`

with `S` the three scales on the diagonal and, for an angle `θ` with `c = cos θ`, `s = sin θ`: `R_x` rows
`(1, 0, 0), (0, c, s), (0, -s, c)`, `R_y` rows `(c, 0, -s), (0, 1, 0), (s, 0, c)`, `R_z` rows
`(c, s, 0), (-s, c, 0), (0, 0, 1)`. One **call** scans, for a scale factor `k` (1 at first): three scales per axis
over `[1 - e, 1 + e]` (`e` = 0.15 at first), five angles per axis over `±30° k`, three translations per axis over
`±(s / 16) 30 k` mm (±15 at `k` = 1): 91,125 candidates (scales outermost, then angles, then translations, `x` before
`y` before `z`); the best, if strictly better, replaces `L`; then every range is halved around its middle and the scan
is made once more: 182,250 candidates a call. (Grid values are made by adding the step while the value is not above
the maximum.)

The **loop** of calls: a call whose best criterion is below `C_old + 0.001 |C_old|` (`C_old` before the call; `-tol`)
took no step: `k` is divided by 4; when `k` is then below 0.025 (0.1 at spacings below 8) the search ends; else `e`
becomes `e k`, the search is `done` if the calls since the last division had no good step either, and the division is
counted. A call above it is a good step (`k` unchanged). After each call the loop goes on while fewer than 3 divisions
were counted or the search is not done. recon-all's calls end at the third division
(`min search scale 0.025000 reached`), after 5 to 9 calls **(observed)**.

**The model of §6.5, written from this text, gives FreeSurfer's printed matrices after every call and its printed
final search matrix to the fourth decimal and better** (all twelve recorded calls: the largest difference of an entry
0.00006, §6.5).

**For a clean room.** Following FreeSurfer's candidates costs about 1 to 1.6 million evaluations of 3,000 samples:
with the 256 possible log probabilities of each sample tabulated once (the inputs are bytes) and one voxel lookup per
sample, an implementation in plain numpy needs 80 to 125 s on one thread where FreeSurfer needs 350 to 430, so the
full path is affordable, lands on FreeSurfer's own transform, and leaves room for bounds, reordering and threads. A
search that visits other candidates is allowed; it is judged like any other (§6.3).

`-scales n`: the whole of §4.4 and this section again per pass with half the spacing (and `x 10` on §4.7's tolerance),
without the translation search. `-rigid`: scales 1.

### 4.7 The alignments that follow (FREE)

After the search, and once more at the end over **all samples**, FreeSurfer runs a quasi-Newton minimiser (L-BFGS,
`specs/freesurfer-maths.md`'s `OpenDFPMin`) on minus the criterion over the twelve numbers of `L`. What it does to the
result:

- after each pass's search: nothing (it runs with a clamp of 0, and its result is discarded: FS-1371);
- at the end (tolerance 1e-7, the clamp `K`): its gradient is not the criterion's own (the options spec's §4a, "The EM
  alignment"), its line search fails after 0 to 8 small steps **(observed)**, and the transform moves by 0.00 to 0.63
  mm on average in the brain: by less than 0.05 mm in nine of recon-all's twelve calls, by 0.15, 0.18 and 0.63 mm (the
  brain calls of ds004173-sub-603309, ds000228-sub-pixar008 and ds005454-sub-16) in the others, where it lowers the
  thinned set's criterion by 0.02 to 0.05 **(observed)**.

FREE: a clean room may leave the last alignment out, or polish `L` by its own means over the thinned set, at the cost
of those distances from FreeSurfer's transform in §6.3; it must **not** polish to convergence over all samples, whose
maximum lies 2 to 7 mm away (§4.1). The lines it prints stay (§5).

### 4.8 FreeSurfer's arithmetic, for its transform to the last digit

FREE like the rest of how it is computed, but known: a clean room that follows these gives FreeSurfer's transform bit for bit (**observed** by the
clean room's relay 40, 2026-12-23: 84 of 84 runs of §6.3's trial; each rule confirmed from the source).

- **The criterion** (§4.5) compared and printed is `(float)sum / (float)n`, the sum in `double` in the samples' order. A sample's place is the `float` matrix product of VNL's
  `float` inverse of `L` (with the prior spacing) and the point, then `nint`.
- **The candidates** (§4.6): every product of matrices in `float`, a sum's terms in the inner index's order. `S = O (S O⁻¹)`, `R = O ((R_z (R_y R_x)) O⁻¹)`, the candidate and
  the transform kept `T ((S R) L)`; the rotations' `cosf` and `sinf` of the `float` angle. A grid's ends and step are made in `float`; its values are the start and `v += step` in `double` while `v <= end`, so an even
  number of steps can lose its last value; the translation search alike with the step `(max - min) / 19`. One step of angles is the angle 0, one step of scales the lower end alone.
- **The origin** `O`: the mean image has the input's extents **and voxel sizes**, its middle on the atlas's middle: voxel `v` lies at the atlas voxel `(float)((v - W/2) size + W_atlas/2)`, its prior point `nint` of that over `s_p`,
  when that lies within the grid (recon-all's 256³ of 1 mm: `v` itself). Its voxels have the **input's** type: rounded for bytes, not for a `float` input.
- **The last alignment** (§4.7; the options spec's §4a): the class a sample's term uses is the one at the node of the voxel's **nearest prior point** (`nint(v / s_p)`, then that point's node), not at the node nearest to the voxel.
  A sample whose own (`float`) place lies outside `[0, extent - 1]` on an axis has no term, although the criterion scores it at the nearest voxel. The whole gradient is multiplied by `dt x l_intensity / (d x n)`, `d` the mean
  of the inverse variances over the samples that had a term, `n` **all** samples: so `-intensity`'s weight does change the result. With `-rigid` nothing is restrained during the rounds;
  the three columns are made orthonormal once, when the rounds have ended, and the whole alignment may begin again (the options spec's §4a, "The EM alignment").

### 4.9 The other options

As the options spec says (§2.3's table names the sections). With `-exvivo`, `-var` and `-robust` the search maximises
another criterion; `-exvivo` has no alignments inside the passes. Beside it **(observed)**:

- `-novar`: the average variance over the classes with enough data becomes **every** class's variance before §4.2's repair, with its own line `average std[0] = %2.1f`.
- `-iscale x` replaces the histogram scaling of §4.3 altogether (as `-noiscale` leaves it out).
- `-t` and `-l` (a transform read): no `initial log_p` line, no translation search, and the first call's `C_old` is the criterion **before** the intensity scaling. The output keeps the array read: its
  `mean`, its `sigma` and a line `fscale 0.150000`.
- `-dist`, `-area`, `-nlarea` add their lines (`l_dist = %2.4f` and so on) to the alignments' (on standard output also `l_compression = 0.0000` before the distance's).

## 5. Standard output and the log (MUST: the forms)

One line each unless said, in this order; `<*>` a line of stars (48 unless said). The lines of the options come first
(§2.3). Numbers that follow the search (the candidate transforms, the criterion after each step, the counts of rounds,
calls and steps) are the program's own; a clean room that searches otherwise prints the same kinds of lines for its
own steps, or leaves out the lines marked (search).

1. an empty line, `== Number of threads available to mri_em_register for OpenMP = %d == `;
   `reading %d input volumes...`; `logging results to <base>.log`; `reading '<atlas>'...`;
   `GCAread took %d minutes and %d seconds.`; §4.2's two lines.
2. Per input `reading '<name>'...` (and §3.2's five mask lines); `freeing gibbs priors...done.`;
   `accounting for voxel sizes in initial transform`.
3. Per pass: §4.4's `bounding ...` and `total sample mean ...`; `<*>`,
   `spacing=%d, using %d sample points, tol=%2.2e...`, `<*>`; `register_mri: find_optimal_transform`;
   `find_optimal_transform: nsamples %d, passno %d, spacing %d`; in the first pass §4.3's lines, then
   `initial log_p = %2.3f` (the criterion at the start, **before** the scaling), `<*>`,
   `First Search limited to translation only.`, `<*>`, eight lines `max log p = %12.6f @ (%4.3f, %4.3f, %4.3f)`
   (search; the criterion after the round and its translation),
   `Found translation: (%2.1f, %2.1f, %2.1f): log p = %4.3f` (the matrix's fourth column).
4. (search) Per call: 40 stars, `Nine parameter search.  iteration %d nscales = %d ...`, 40 stars,
   `Result so far: scale %2.3f: max_log_p=%2.3f, old_max_log_p =%2.3f (thresh=%2.1f)`, the matrix (below), then
   `reducing scale to %2.4f` when `k` was divided, and `iteration took %d minutes and %d seconds.`; the last call ends
   with `min search scale %f reached` instead.
5. 47 stars, `Computing MAP estimate using %d samples...`, 47 stars, the alignment's lines (6),
   `Resulting transform:`, the matrix, an empty line, `pass %d, spacing %d: log(p) = %2.3f (old=%2.3f)` (the criterion
   after and before the pass).
6. An alignment: `dt = %2.2e, momentum=%2.2f, tol=%2.2e`, `l_intensity = %2.4f`, `Aligning input volume to GCA...`,
   `Transform matrix`, the matrix, `nsamples %d`, `Quasinewton: input matrix`, the matrix; (search) the minimiser's
   steps and rounds: `dfp_em_step_func: %03d: -log(p) = %2.1f`, `after pass:transform: ( %2.2f, %2.2f, %2.2f, %2.2f)`
   and two more rows, `pass %d through quasi-newton minimization...`, the line-search library's own message
   (` IFLAG= -1  LINE SEARCH FAILED. ...`, without a newline: the next line follows on it);
   `outof QuasiNewtonEMA: %03d: -log(p) = %6.1f  tol %f` (two blanks before `tol`). **The steps' numbers**: 0 at the start, 1 more for the translation search, 1 for
   each call, an alignment's steps, 2 before the last alignment; an alignment that starts at `k` prints `k`, `k + 1`, ... for its steps (the log `k + 1`, ...) and `k` plus its steps plus 1 in
   its last line. Without a sample of a known label: `total sample mean = -nan`.
7. `transform before final EM align:`, the matrix, an empty line; 50 stars, ` EM alignment process ...`,
   ` Computing final MAP estimate using %d samples. `, 50 stars; the last alignment (6); `final transform:`, the
   matrix, an empty line; `writing output transformation to <name>...`.
8. `#VMPC# mri_em_register VmPeak  <kB>`; `FSRUNTIME@ mri_em_register %7.4f hours %d threads`;
   `registration took %d minutes and %d seconds.`

A matrix is four rows of four numbers, each row ending with `;`, as `specs/freesurfer-maths.md` prints one with five
decimals. Standard error stays empty in recon-all's calls **(observed)**.

**The log** (§3.6): per alignment `dt=%2.2e, momentum=%2.2f, tol=%2.2e, niteratons=%d` (sic), `l_intensity = %2.4f`,
`aligning input volume to GCA.`, then per step of the minimiser `%3.3d: rms = %2.3f` (minus the criterion; search).

`emreg.py forms` compares a run's line forms with FreeSurfer's and counts the (search) lines apart.

## 6. The validation plan

### 6.1 The tool

`validation/investigations/freesurfer-mri-em-register-compare/emreg.py` (open; it holds no FreeSurfer code; its README
has every command). It runs FreeSurfer's programs as black boxes through the oracle-output cache on the six recorded
heads' own inputs (`<workspace>/oracles/freesurfer-8.2.0/runs/<head>-classic-1thread/subjects/<subject>/mri/`), and a
candidate on the same inputs. The criterion of a transform is computed by
`../freesurfer-mri-em-register-spec-check/score.py`, which the tool runs and the clean room does not read.

### 6.2 The measures

For a transform `L'` against FreeSurfer's `L` **on the same input**:

- **displacement in the brain**: `|L⁻¹ L' x - x|` in mm over the voxels `x` of the head's recorded `brainmask.mgz`
  (nonzero), for both calls: how far apart, in the head, the two transforms put the same atlas place; mean, 95th
  percentile, largest;
- **the criterion**: `C(L')` and `C(L)` (§4.5) over the thinned set, on that input with FreeSurfer's intensity scale
  for it (its printed peak);
- **the file's other fields**: every line but the second and the matrix (§3.5): equal;
- **the line forms** (§5): equal apart from the lines marked (search);
- **downstream**: the skull call's transform given to recon-all's `mri_watershed`, its brain mask against the recorded
  one (Dice, volume); the brain call's given to `mri_ca_normalize`, its `norm.mgz` against the recorded one (mean
  absolute difference in the brain); and, on two heads, `mri_ca_register` and `mri_ca_label` after it, the labels
  against those FreeSurfer's transform gives (`specs/freesurfer-mri-ca-register.md` §6.2's measures).

### 6.3 The judging rule: DECIDED (2026-12-22 and 2026-12-23, the orchestrator, before any candidate existed)

Proposed by relay 41 with §6.4's figures and decided on the same day; on 2026-12-23, still before any candidate, the label
limits were set and the pooled margins of items 2 and 5 went from 95 % to 99 % ("The rule's chances" says why). No part of
it changes after a result.

**A candidate runs once per head, call and input: six heads, both calls, seven inputs** (the recorded one and §6.4's
`p1` to `p6`): 84 runs, at one thread count that the report names. Each is measured (§6.2) against **FreeSurfer's run
on the same input**. The trial is judged once, as a whole; every figure is shown. It passes when all of these hold:

1. **Each run** ends with status 0, and equals FreeSurfer's run in the file's other fields, in the line forms, and in
   the numbers that do not depend on the search: the lines `average std ...`, `... regularized`, `bounding ...`,
   `total sample mean ...`, `spacing=..., using ... sample points` and §4.3's lines as printed, `initial log_p` within
   0.001.
2. **Agreement, pooled.** The average over the twelve head-and-call pairs of the pair's mean over its seven runs is at
   most **1.8556 mm** for the mean displacement and at most **3.4374 mm** for the 95th percentile: FreeSurfer's own
   averages over the same pairs (1.3400 and 2.3983 mm) plus a one-sided 99 % margin,
   `2.3263 x sqrt(Σ sd² (1/6 + 1/7)) / 12`, cut at the fourth decimal.
3. **No pair far off.** No pair's mean over its seven runs is beyond its wide limit in §6.4's table: FreeSurfer's
   average plus 3.8215 standard deviations (the trial's wide limit), or PLAN.md §11.3's 0.2 / 0.5 mm where that is
   wider (ds005454-sub-16's skull call, where FreeSurfer is steady: a candidate must be steady there too).
4. **As good a registration.** `C(L') - C(L)` (§6.2), averaged over the 84 runs, is at least **-0.005** (FreeSurfer's
   runs against each other: standard deviation 0.013 per run).
5. **Downstream, pooled over the six heads, seven runs each**: the skull call's brain mask against the one
   FreeSurfer's transform for the same input gives: average Dice at least **0.9872** and average volume difference at
   most **18.7369 cm³**; the brain call's normalised volume: average absolute difference at most **0.6989** units.
   (FreeSurfer's 0.9913, 9.3916 and 0.5380 with item 2's margin.) **And the labels**, on ds000005-sub-01 and
   ds005003-sub-RS001, one run each (the recorded input): the candidate's brain-call transform taken through
   FreeSurfer's `mri_ca_normalize`, `mri_ca_register` and `mri_ca_label` (`emreg.py labels`), against the recorded
   labels: the average over the two heads of the mean Dice (the structures of 100 voxels or more) and of the share of
   voxels that agree, each at least its limit: **mean Dice 0.9004, agreement 0.9909**. They are FreeSurfer's averages
   over §6.4's four chains (0.9281 and 0.99539) less `2.3534 x sd x sqrt(1/4 + 1/2)` (Student's t for four values,
   one-sided 95 %; the form was set before the numbers existed: 0.90048 and 0.99099, cut at the fourth decimal;
   `emreg.py labels-limit`).

**A duty to report, not a part of the verdict**: when item 2's average mean displacement is above **0.67 mm** (half of
FreeSurfer's own), the report says where the candidate's path parts from FreeSurfer's.

**Why pooled** and not pair by pair as the trial's displacement limits: a pair's six runs are a mixture of "the same"
and "another maximum", so its average and deviation from six runs say little, while the average over twelve pairs is
steady.

**The rule's chances** (`whole_chance.py`, from FreeSurfer's own runs; no program is run). How often does a program exactly as
good as FreeSurfer pass? On each input the program is given what FreeSurfer gave on another of the head's seven inputs,
taken at random, and is measured against FreeSurfer's on this one, all measures of a run together; which of the seven counts as
"the recorded run" when the limits are computed is drawn too; the labels are drawn from the four chains' averages, deviations and
correlation. **With 95 % margins, as decided on 2026-12-22, it passes items 2 to 5 in 82 % of trials** (74 % against the limits
as they stood): seven averaged measures at once, each with its 5 %, and two of FreeSurfer's runs on changed inputs lie further from
each other (1.57 mm on average over the pairs of runs the rule measures) than from the recorded one (1.34 mm), which the
limits are computed from. The orchestrator had decided, before this was computed, that under 90 % the margins become 99 % by the same formula. **With 99 %
for the five pooled measures of items 2 and 5, and the label limits as set, it passes in 92 %** (97 % against the limits as they
stand). (With 99 % for the labels too, Student's t 4.5407, the limits would be 0.8747 and 0.9869 and the chance 97 %: not
taken, because 92 % is enough and those limits would let labels pass that differ 1.7 times (Dice) and 2.8 times (agreement) as much as FreeSurfer's own.) **It still tells a worse program**: every distance from
FreeSurfer 1.1 times as large passes the five pooled measures in 70 % of trials, 1.25 times in 3 %, 1.5 times in none. `rule_chance.py`
draws the displacements alone, from the distances to the recorded run (items 2 and 3): 1.25 times FreeSurfer's passes with
0.85, 1.5 times with 0.23, twice with 0.00; a constant 0.5 mm more never passes (item 3's steady pair).

**What a clean room should expect.** One that follows FreeSurfer's candidates (§4.6) lands on FreeSurfer's own
transform: §6.5's model, in `double`, did so before the last alignment on all twelve recorded inputs and on ten of the
twelve `p2` ones; on the other two it ended 0.03 and 0.06 mm away. Its averages in item 2 should then be well under
0.3 mm, and an average near the limit means the paths differ. A search
that finds **better** maxima elsewhere fails item 2 by design: by the project's rule for improvements (D11) it is an
option the user asks for, not the default, until its gain is shown on the programs that follow.

### 6.4 FreeSurfer's spread, measured

FreeSurfer 8.2.0, relay 41, 2026-12-22 (`emreg.py runs` and `band --write`; logs
`<workspace>/oracles/logs/fs-em-register-band-2026-12-22.log` and `...-band-table-...`). **(observed)**:

- **Threads: no effect.** recon-all's recorded runs at one and at four threads gave the same transform on all six
  heads and both calls (12 of 12, all digits), and so did runs at four and at eight threads on ds000005-sub-01 and
  ds000228-sub-pixar008 (8 of 8).
- **One unit of noise in the input.** Six changed copies of each head's `nu.mgz`, `p1` to `p6` (every nonzero voxel
  moved by +1 with probability 1/8 and by -1 with probability 1/8, kept within 1 to 255, seeds 1 to 6: the trial's
  rule; the mask unchanged), both calls: 72 runs. Displacement in the brain from the recorded transform, mm (mean /
  95th percentile in the last three columns):

| Head | Call | the six runs' mean displacement | average | largest | wide limit (§6.3) |
|---|---|---|---|---|---|
| ds000005-sub-01 | skull | 0.04, 2.62, 0.04, 2.61, 0.04, 2.61 | 1.33 / 2.58 | 2.62 / 5.12 | 6.70 / 13.18 |
| ds000005-sub-01 | brain | 0.03, 1.02, 0.00, 0.00, 0.00, 0.03 | 0.18 / 0.30 | 1.02 / 1.67 | 1.76 / 2.87 |
| ds000228-sub-pixar008 | skull | 1.32, 3.95, 1.32, 1.32, 0.00, 0.09 | 1.33 / 2.15 | 3.95 / 5.70 | 6.78 / 10.04 |
| ds000228-sub-pixar008 | brain | 0.87, 0.05, 0.56, 0.20, 0.80, 0.01 | 0.42 / 0.59 | 0.87 / 1.30 | 1.87 / 2.77 |
| ds002422-sub-02 | skull | 5.24, 3.95, 4.51, 3.95, 0.39, 5.24 | 3.88 / 6.38 | 5.24 / 8.80 | 10.78 / 18.39 |
| ds002422-sub-02 | brain | 0.00, 1.32, 0.09, 0.00, 0.07, 0.00 | 0.25 / 0.41 | 1.32 / 2.12 | 2.26 / 3.62 |
| ds004173-sub-603309 | skull | 0.62, 0.06, 0.00, 0.74, 0.62, 7.53 | 1.59 / 3.49 | 7.53 / 17.25 | 12.78 / 29.35 |
| ds004173-sub-603309 | brain | 1.69, 1.21, 0.00, 2.17, 1.56, 1.13 | 1.29 / 2.18 | 2.17 / 3.60 | 4.11 / 6.86 |
| ds005003-sub-RS001 | skull | 3.01, 1.62, 0.00, 3.01, 0.08, 1.67 | 1.57 / 2.84 | 3.01 / 5.79 | 6.66 / 12.66 |
| ds005003-sub-RS001 | brain | 2.15, 2.14, 3.72, 2.06, 2.14, 1.22 | 2.24 / 4.01 | 3.72 / 6.53 | 5.34 / 9.37 |
| ds005454-sub-16 | skull | 0.00, 0.00, 0.00, 0.06, 0.00, 0.00 | 0.01 / 0.02 | 0.06 / 0.14 | 0.20 / 0.50 |
| ds005454-sub-16 | brain | 0.16, 3.17, 0.15, 0.68, 4.04, 3.80 | 2.00 / 3.83 | 4.04 / 7.41 | 9.11 / 17.94 |
| **all** | | | **1.34 / 2.40** | 7.53 / 17.25 | pooled limit **1.8556 / 3.4374** |

What it shows:

- **The spread is a mixture.** In 15 of the 72 runs the search visits the same candidates' winners and the transform
  is the recorded one to the last digits, in 30 it is within 0.2 mm; in the others one early choice between two nearly
  equal candidates falls the other way and the search ends in another maximum, 0.2 to 7.5 mm away. The noise moves a
  candidate's criterion by about 0.002, as much as such candidates differ. The averages are 1.6 mm for the skull calls
  and 1.1 mm for the brain calls, far above PLAN.md §11.3's 0.2 / 0.5 mm; only ds005454-sub-16's skull call is steady.
- **The maxima are equally good.** The changed runs' transforms score on the recorded input 0.005 more than the
  recorded ones on average (standard deviation 0.013, from -0.019 to +0.065; a criterion is about -3 to -4).
- **One recorded transform is a poor maximum**: ds004173-sub-603309's skull call (strong motion). `p6`'s transform,
  7.5 mm away, scores 0.065 more on the recorded input, and all three searches with other samples end 8.4 to 8.9 mm
  away, at 0.04 to 0.08 more on FreeSurfer's own samples.
- **Other random draws for the thinned set** (the model of §6.5, seeds 1, 2 and 3): 2.0 to 8.9 mm, 4.5 / 8.9 on
  average for the skull calls, 1.3 to 5.0 mm, 2.9 / 5.5 for the brain calls: outside the spread of the same samples.
  Hence §4.4's MUST.
- **The programs after it** (`emreg.py downstream`, every other input the recorded one; the recorded transforms give
  the recorded outputs voxel for voxel). `mri_watershed`'s brain mask against the recorded one, over the 36 runs: Dice
  0.991 on average (lowest 0.958), volume 9.4 cm³ apart on average (largest 99 cm³). The mask jumps by itself: on
  ds005454-sub-16 a transform 0.06 mm away gives a mask 99 cm³ smaller; on ds000005-sub-01 one 0.04 mm away the same
  Dice (0.993) as one 2.6 mm away. `mri_ca_normalize`'s volume: 0.54 units (of 255) apart on average in the brain
  (largest 1.68), its mean within 2.4 %.
- **The labels after it**: four of FreeSurfer's own changed transforms taken through `mri_ca_normalize`,
  `mri_ca_register` and `mri_ca_label` (`emreg.py labels`, 2026-12-22 and 23, log `...-labels-2026-12-22.log`), the
  labels against the recorded ones:

| Head and input | the transform moved by (mean, mm) | voxels that agree | mean Dice, structures of 100 voxels or more | smallest Dice | `mri_ca_register`'s own spread, same head: agreement / mean Dice |
|---|---|---|---|---|---|
| ds000005-sub-01, `p2` | 1.0 | 0.9970 | 0.939 | 0.711 | 0.9976 / 0.944 |
| ds005003-sub-RS001, `p3` | 3.7 | 0.9928 | 0.910 | 0.627 | 0.9954 / 0.943 |
| ds005454-sub-16, `p5` | 4.0 | 0.9973 | 0.937 | 0.754 | 0.9978 / 0.950 |
| ds004173-sub-603309, `p4` | 2.2 | 0.9944 | 0.926 | 0.818 | 0.9951 / 0.940 |
| **average** | | **0.9954** | **0.928** | | 0.9965 / 0.944 |

  A transform 1 to 4 mm away costs little: the labels move about as much as one unit of noise in `mri_ca_register`'s
  own input moves them, but for ds005003-sub-RS001 (the glioma), where they move clearly more.

### 6.5 The check of this text

A model of §3.3 and §4.2 to §4.6, written from this text alone
(`validation/investigations/freesurfer-mri-em-register-spec-check/`, **closed** to the clean room: written by this
spec's writer), gives on the recorded calls **(observed)**:

- §4.2's average deviations, thresholds and counts, and §4.4's numbers of samples, of unknown samples and the sample
  means, as printed;
- the criterion after each of the eight rounds of the translation search on the twelve calls: 96 printed values with
  six decimals, 86 equal, ten different by one unit of the last;
- the search's result on the twelve calls: every entry of the printed matrix (five decimals) within 0.00006 of the
  model's; on FreeSurfer's twelve `p2` runs (§6.4) ten the same way, two (ds000228-sub-pixar008's skull call,
  ds004173-sub-603309's brain call) at a neighbouring candidate, 0.06 and 0.03 mm away on average in the brain;
- over all samples, the criterion of the final transform as the log prints it (4.144 for ds000005-sub-01's skull
  call).

It showed two errors of the options spec (corrected there): the thinning's random numbers are not the C library's
`rand`, and a label's share is its weight over the window's training counts.

### 6.6 The candidate

```sh
T=validation/investigations/freesurfer-mri-em-register-compare/emreg.py
python -P $T candidate --head ds000005-sub-01 --candidate '<the candidate program>' --threads 1 [--realisation p1]
python -P $T trial --tag <tag> --candidate '<the candidate program>' --threads 4 [--json <file>]
python -P $T downstream --heads <heads> --variants cand-<tag>,cand-<tag>-p1
python -P $T cli --candidate '<the candidate program>'
```

The candidate is given recon-all's arguments (§1) after its own, in a folder holding the call's inputs and an empty
`transforms`. `trial` runs it on seven inputs per head and call (the recorded one and §6.4's six changed ones) and
prints every measure beside FreeSurfer's spread and, once every run exists, §6.3's verdict item by item (item 5's
masks and volumes after `downstream` on the candidate's variants, its labels after `labels`).

### 6.7 The command line

`emreg.py cli [--candidate '<command line>'] [--show n]`: 25 short cases without a registration (the help in its six
forms, `--version`, an unknown option, an option taken by its letter, missing values, unreadable and wrong files, two
inputs for a one-input atlas, 21 insertions, every option once) through the cache: status, standard output and
standard error against the candidate's. Expected differences: the crashes of a missing value and the type printed for
`-t`'s refused file (§8: FS-1375, FS-1381).

## 7. The speed plan

`emreg.py speed --heads <heads> --candidate '<command line>' --threads 1,4,8 --repeats 3` times FreeSurfer's program
(never served from the cache) and the candidate in turns on the same inputs at the same thread count, and prints the
medians. FreeSurfer's and the replica's times: §1. **The candidate's goal: clearly faster than the replica at every
thread count**, not only than FreeSurfer; the report names the thread counts and what else ran. FreeSurfer's threads
share one candidate's samples (3,000 of them: little work per thread), a clean room can share the candidates.

### 7.1 What the `mri_ca_register` clean room already has

The clean room of `specs/freesurfer-mri-ca-register.md` was judged on the same atlas and volumes. Named by behaviour,
what its crate must already do and this program needs too:

- the volumes read (that spec's §3.1), the mask rule "below 5 is 0" (§3.2), a linear transform read (§3.4), its
  geometry kept;
- the atlas read whole (§3.3: versions 4.0 and 5.0, the grids, the classes, the priors, the tagged geometry), a `.gcz`
  one too, a prior point's node, the prior of an absent label, a class's training count, the average variance over the
  classes with enough data (there §4.2 step 4; here §4.2 step 3 uses it differently: it is **added** to the poor
  classes only);
- the label names (§3.8), option matching by whole name then letter (§2.2; other letters here), the statuses and the
  form of a fatal error (§2.6, §2.7);
- histograms of an input against an atlas's label modes (§4.9; here §4.3's are the library's).

New here: the `.lta` writer (§3.5), the seeded random stream (open in the main package), §4.3 to §4.6. Both programs
belong in one crate of atlas programs, with one atlas reader.

## 8. Defects

| ID | What FreeSurfer does | Default | `reproduce` |
|---|---|---|---|
| FS-1371 | the alignment after each search runs with a clamp of 0 and its result is discarded (§4.7) | kept (rule C): the lines only; FREE | the same |
| FS-1373 | the intensity test meant for unknown samples always passes (§4.4) | kept (rule C): 1,403 and 1,017 samples of recon-all's calls depend on it | the same |
| FS-1374 | an output whose name without folder and extension has 100 characters or more: `*** buffer overflow detected ***: terminated`, status 134 | the whole name | the message and the status |
| FS-1375 | an option without its value: a crash (status 139) where the value is read at once; a name only kept is printed as `(null)` and the program goes on (`-mask` alone: `using MR volume (null) to mask input volume...`, then the help and status 1; `-diag` alone:
`could not open diag file (null) for writing`, status 255, **observed**); `-lscale` with a label outside the table |
`mri_em_register: option <opt> needs <n> value(s)`, status 1, for both kinds (rule B) | status 139; `(null)` and what
follows |
| FS-1376 | `-skull` only widens the unknown samples' neighbourhood; the parts meant for a head with skull (the brain labels left out, the neck removed, another intensity bound) never run | kept (rule C): recon-all's transforms depend on it | the same |
| FS-1381 | the refused type of `-t`'s file printed as a number from a memory address | the type | the type, noted |
| FS-1383 | `-contrast`: says it is no longer supported, then crashes | a clear error, status 1 | status 139 |
| FS-1394 | a criterion that is not a number: the search never ends | such a call counts as no improvement | a clear error, status 1 |
| FS-1444 | `-w`: the snapshots make each pass keep the alignment's result it otherwise discards | the transform as without `-w` | FreeSurfer's |
| FS-1450 | several inputs: half of each covariance left at 0 | the whole covariance | FreeSurfer's |
| FS-1488 | an output that cannot be written: the message `LTAwrite(<name>): can't create file`, then the last lines and status **0** (§2.5) | the same message, status 1 (rule A) | status 0 |

The others of the options spec (its §8) belong to options recon-all does not use: their texts are in the register.

## 9. Open items (after relay 44)

- A better search as an option (D11): FreeSurfer's path misses higher maxima (§6.4: ds004173-sub-603309's skull call
  by 0.04 to 0.08, 8 mm away). A clean room can afford several starts; whether the brain masks and labels gain is not
  measured.
- The last alignment (§4.7) moves three brain calls by 0.15 to 0.63 mm; a clean room that leaves it out carries that
  distance in item 2 (0.08 mm on the twelve pairs' average).
- The options recon-all does not use are stated in the options spec; its cases against the official program are
  described there in words, without an open tool yet.
