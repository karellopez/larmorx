# `mri_ca_register` (FreeSurfer 8.2.0): program-level behaviour spec

**A program-level spec** (a trial the user decided on 2026-12-10). FreeSurfer's other specs in `specs/` describe
library functions so a clean room matches each call. This one describes the whole program: what it reads, what it
writes, the quantity it optimises and the schedule it follows, so that a clean room can design its own, much faster
implementation and be judged on the program's outputs against FreeSurfer's own spread (`docs/porting-guide.md` §3,
"Measure the original's own variability first", and "Clean-room originals: the same behaviour, built for speed";
PLAN.md §11.3). Written by the spec writer (FreeSurfer's foundations, track E) from FreeSurfer 8.2.0's source, its
documentation and black-box runs of the official program; behaviour, maths, conventions, messages and the validation
plan, never code or routines (`docs/porting-guide.md` §1). What black-box runs confirmed is marked **(observed)**.

Each rule of the method is marked:

- **MUST**: the model itself, a default, or a detail measured to move the result: the clean room keeps it.
- **FREE**: how it is computed (order of operations, data layout, threads, solver mechanics that reach the same
  optimum, caching, precision beyond what the band needs): the clean room chooses.

A clean room is judged by §6: its morph and the labels made from it must lie within FreeSurfer's own spread on the
recorded heads, its messages must keep their form (§5), and its command line must behave as §2 says.

**Status (relay 27 of the spec writer, 2026-12-10).**

| Part | State |
|---|---|
| §1 Where it runs | READY |
| §2 The command line | READY: the parsing, messages and exit statuses (**observed**, §6.6's cases); the effects of the options recon-all does not use are stated, their methods are not (§2.4) |
| §3 The files | READY |
| §4 The method: the model, the initial morph, the schedule, the descent loop, the energies | READY for §4.1 to §4.7 (the Jacobian-only fold descent's detail aside); §4.8 (the label term) NOT READY: relay 28 |
| §4.9 The renormalisation | NOT READY: relay 28 |
| §5 Standard output | READY for the line forms; the renormalisation's lines with §4.9 |
| §6 The validation plan and FreeSurfer's measured spread | the plan READY; the band: one realisation per head on three heads, threads 1/4/8 identical (§6.4); seeds 2 and 3 being measured |
| §7 The speed plan | READY |

The clean room may start from §1, §2, §3 and §4.1 to §4.6 (the reading, the writing, the model and the outer
schedule), and run §6's tool on FreeSurfer itself; the descent's terms and the renormalisation follow.

**Whoever implements it must not open:** FreeSurfer's source (`<workspace>/tags/freesurfer-8.2.0`, any other copy),
the replica crates (`crates-freesurfer/`), the findings written from FreeSurfer's source (`docs/findings/freesurfer-*.md`),
`docs/freesurfer/`, the replica tracks' closed probes (`validation/probes/fs-*`), nor `docs/parts/`
(`docs/porting-guide.md` §1 lists all). The papers below, FreeSurfer's documentation (its `mri_ca_register` help) and
black-box runs of the official program are allowed.

**Papers.** Fischl B, Salat DH, Busa E, et al. (2002), *Whole brain segmentation: automated labeling of
neuroanatomical structures in the human brain*, Neuron 33:341-355; Fischl B, Salat DH, van der Kouwe AJW, et al.
(2004), *Sequence-independent segmentation of magnetic resonance images*, NeuroImage 23:S69-S84 (the renormalisation
by structure alignment); Fischl B, van der Kouwe A, Destrieux C, et al. (2004), *Automatically parcellating the
human cerebral cortex*, Cereb Cortex 14:11-22 (for the atlas's form only).

**Conventions.** Volumes are FreeSurfer volumes (`specs/freesurfer-mri.md`): voxel `(x, y, z)` is column, row,
slice; "voxel coordinates" are continuous coordinates in that index space. The atlas (§3.3) has two grids: the
*prior grid* (the morph's nodes, spacing `s_p` atlas voxels, 2 in recon-all's atlas) and the *node grid* (the
classes, spacing `s_n`, 4 in recon-all's atlas). A *node* of the morph is a prior-grid point; its *original
position* and *current position* are points in the input volume's voxel coordinates. Messages go to standard output
unless standard error is said; `%2.2f` and its kin are C's formats.

## 1. Where it runs

- **recon-all's classic stream** (`-no-v8`, and FreeSurfer 7's recon-all), step "CA Reg" (`-careg`), in the subject's
  `mri/` folder, after `mri_ca_normalize` and before `mri_ca_label`:

  `mri_ca_register -nobigventricles -T transforms/talairach.lta -align-after -mask brainmask.mgz norm.mgz
  $FREESURFER_HOME/average/RB_all_2020-01-02.gca transforms/talairach.m3z`

  with `OMP_NUM_THREADS` (and `FS_OMP_NUM_THREADS`) set to recon-all's `-openmp` count. It reads `norm.mgz` (the
  intensity-normalised T1, bytes, 256³ conformed), `brainmask.mgz` (the skull-stripped T1, bytes) and
  `transforms/talairach.lta` (`mri_em_register`'s affine, voxel to voxel), and the atlas; it writes
  `transforms/talairach.m3z` (the morph) and `talairach.label_intensities.txt` (the renormalisation's scales, §3.6).
  The next step, `mri_ca_label -relabel_unlikely 9 .3 -prior 0.5 -align norm.mgz transforms/talairach.m3z <atlas>
  aseg.auto_noCCseg.mgz`, turns the morph into the subcortical labels.
- **Its share of recon-all** **(observed)**, the six recorded heads (`<workspace>/oracles/freesurfer-8.2.0/runs/`):
  5,603 to 6,823 s at one thread (ds000005: 113.7 of 254 minutes, 45 % of the whole classic run), 2,757 to 3,702 s
  at four threads. Peak memory about 2.0 GB (`#VMPC#` line: 2,021,500 kB on ds000005).
- **recon-all's v8 stream** does not register with it: it runs only `-invert-and-save` (§2.5) inside
  `fs-synthmorph-reg`, which the recordings do not hold as a step of its own.
- **Threads.** FreeSurfer runs parts of the registration on OpenMP threads (`OMP_NUM_THREADS`, `-threads`). The
  recorded morph is **byte-identical at one and at four threads on all six heads, and at eight threads on
  ds000005-sub-01 (observed**, §6.4**)**: the threads do not change the result.

## 2. The command line

### 2.1 The form

`mri_ca_register [options] <input volume>... <atlas.gca> <output morph>`.

1. The version options first (`specs/freesurfer-core.md`, the version report): when they are the only arguments the
   program ends there with status 0.
2. Then every argument that starts with `-` is an option (§2.2), read with the arguments it takes, until the first
   argument that does not start with `-`.
3. Fewer than three names left: the help (the program's help text, `mri_ca_register.help.xml`, FreeSurfer's,
   rendered as `specs/freesurfer-core.md`'s help renderer does) on standard output, status 1.
4. Otherwise the names are `n` input volumes (`n` = the count of names minus 2), the atlas and the output morph; one
   input in recon-all's call. Arguments after the names are not read: the options must come first.
5. The program then prints `\n== Number of threads available to <argv[0]> for OpenMP = <n> == ` (the space before
   the newline included), `reading <n> input volumes...` and `logging results to <base>.log`, where `<base>` is the
   output's name without its folders and without its last extension (`talairach` for `transforms/talairach.m3z`).
   No log file is written unless `-W` or `-write_grad` is given (§2.4).

### 2.2 How an option is matched

The option's name is the argument without its first `-`, compared without case with the long names of §2.3. A name
that matches none is taken by its **first character alone**, upper-cased, as one of the single letters of §2.4:
`-nonsense 5` is `-N 5`, `-Tfoo x` is `-T x`, `-Help` is `-H`. A first character that is none of them prints
`unknown option <argument>` (standard output) and ends the program with status 1; so does `--help` (its first
character is `-`).

Each option takes a fixed count of arguments (the tables) and takes them as they come: an option's argument may
itself start with `-`. **FS-271**: an option given fewer arguments than it takes (necessarily the last argument):
FreeSurfer reads past the arguments. Where the missing argument is a number or a file read at once (`-T`, `-DIAG`,
`-invert-and-save`) it crashes (**(observed)**: `-dt` alone and `-T` alone end with signal 11 and print nothing);
both modes print the messages up to there and end with `mri_ca_register: option <argument> needs more arguments`
(standard error, status 1). A missing name the option only keeps prints as `(null)` and the program goes on as
FreeSurfer's does (**(observed)**: `-mask` alone prints `using MR volume (null) to mask input volume...`, then the
help, status 1; `-L a.m3z` prints `reading previously computed atlas xform a.m3z and applying inverse registration
(null)`, then the help). Numbers are read as C's `atof` and `atoi` read them (no error: text that is no number
gives 0). Later options override earlier ones (`-regularize 0.2 -align-after` leaves 0.5, **(observed)**).

### 2.3 The long options

Each prints its line (standard output) when it is read. Numbers in messages as the format says.

| Name(s) | Arguments | Message | Effect |
|---|---|---|---|
| `DIST`, `DISTANCE` | `d` | `l_dist = %2.2f` | the distance term's weight (§4.4; 0 by default) |
| `GSMOOTH` | `σ` | `smoothing atlas with a Gaussian with sigma = %2.2f mm` | the atlas's classes smoothed with σ (atlas smoothing; method NOT READY) |
| `REGULARIZE` | `r` | `regularizing variance to be sigma+%2.1fC(noise)` | the covariance regularisation's weight (§4.2 step 4) |
| `TWM` | file | `specifying temporal white matter using control points in <file>` | temporal-lobe white-matter control points (§2.4's note) |
| `MAX_GRAD` | `g` | `limiting max grad to be %2.2f (scaling gradients that exceed this norm)` | stored; no effect on the registration in 8.2.0 |
| `LH` | | `removing right hemisphere labels` | the right hemisphere's labels removed from the atlas |
| `RH` | | `removing left hemisphere labels` | the left hemisphere's labels removed from the atlas |
| `FROM_ATLAS` | | `morphing diagnostics from atlas` | diagnostic snapshots only |
| `write_grad` | | `writing gradients each iteration` | diagnostic files only (and the log file) |
| `NOCEREBELLUM` | | `removing cerebellum from atlas` | the labels Brain-Stem (16), Left/Right-Cerebellum-Cortex (8, 47) and -White-Matter (7, 46) removed from the atlas |
| `write_gca` | file | `writing gca to file name <file>` | the renormalised atlas written there after the renormalisation |
| `MIN_AVGS` | `n` | `setting min # of averages to %d` | the schedule stops below `n` averages (§4.5) |
| `REGULARIZE_MEAN` | `m` | `regularizing means to be %2.2f u(global) + %2.2f u(r)` (`m`, `1 - m`) | the mean regularisation's weight (§4.2 step 5) |
| `scale_smoothness` | `k` | `%sscaling smooothness coefficient (default=1), and setting npasses=%d` (`""` or `"not "`, then 2) | scaling of the smoothness weight by the averages (§4.5), and 2 passes |
| `NOBRIGHT` | | `removing bright non-brain structures...` | bright non-brain voxels removed from the input before the registration |
| `bigventricles` | | `handling expanded ventricles...` | the ventricles' extra registration before the main one (method NOT READY) |
| `nobigventricles` | | `not handling expanded ventricles...` | the default |
| `uncompress` | | `parms.uncompress=1...` | compressed nodes removed during the descent (method NOT READY) |
| `secondpassrenorm` | | `performing 2nd-pass renormalization...` | a second renormalisation pass (with `-align`) |
| `RENORM_MAP`, `RENORMALIZE_MAP` | | `renormalizing GCA to MAP estimate of means` | the atlas's means renormalised before the registration |
| `read_lta` | | `reading LTA from <base-name>.lta` | the structures' transforms read from `<base>_array.lta` (with `-align`) |
| `SMOOTH`, `SMOOTHNESS` | `w` | `l_smoothness = %2.2f` | the smoothness weight (default 2) |
| `SAMPLES` | file | `writing control points to <file>...` | stored; nothing written in 8.2.0 |
| `SMALL`, `NSMALL` | `n` | `allowing %d small steps before terminating integration` | §4.6's small-step count (default 1) |
| `FIXED` | | `using fixed time-step integration` | §4.6, fixed steps only |
| `OPTIMAL` | | `using optimal time-step integration` | §4.6, searched steps only |
| `NONEG` | `n` | `%s allowing temporary folds during numerical minimization` (`not` when `n` > 0, else empty) | the folding rule (§4.6; default 1) |
| `NEG` | `i` | `%s allowing temporary folds during numerical minimization (%d)` (`not` when the rule becomes 1) | the folding rule: `i` 0 gives 1, 1 gives 0, others themselves |
| `ISIZE`, `IMAGE_SIZE` | `n` | `setting diagnostic image size to %d` | diagnostic images only |
| `WM` | | `registering white matter in initial pass...` | a first registration on the white-matter labels only |
| `TL` | file | `reading temporal lobe atlas from <file>...` | a first registration with a temporal-lobe atlas |
| `RELABEL` | `r` | `%srelabeling nodes with MAP estimates` (`""` or `"not "`) | relabelling during the descent (§4.5) |
| `RELABEL_AVGS` | `n` | `relabeling nodes with MAP estimates at avgs=%d` | the averages from which nodes are relabelled (default -1: never) |
| `RESET_AVGS` | `n` | `resetting metric properties at avgs=%d` | the averages at which the original positions are reset (default 0, §4.5) |
| `RESET` | | `resetting metric properties...` | the original positions reset to the current ones before the registration and before the last |
| `VF` | file | `writing vector field to <file>...` | the displacements written as text (§3.7) |
| `INSERT` | `label intensity x y z whalf` | `inserting label %d (%s) at (%d, %d, %d) with intensity = %d, in %d voxel nbhd` (the label's name, `specs/freesurfer-io.md`'s colour-table names) | a label inserted into the atlas; more than 20: `mri_ca_register: too many insertions (%d) specified` (status 1 after the error text, `ERROR_NOMEMORY`) |
| `MASK` | file | `using MR volume <file> to mask input volume...` | §3.2's mask |
| `THREADS` | `n` | (none) | the OpenMP thread count |
| `RUSAGE` | file | (none) | nothing written in 8.2.0 |
| `T2MASK` | file `t` | `using T2 volume <file> thresholded at %f to mask input volume...` | non-brain voxels removed with a T2 volume |
| `AMASK` | aseg file `t` | `using aparc+aseg vol <aseg> and T2 volume <file> thresholded at %f to mask input volume...` | the same with an aparc+aseg volume |
| `DIAG` | file | `opening diag file <file> for writing` (a file that cannot be made: `mri_ca_register: could not open diag file <file> for writing`, status 1 after the error text) | the file is made and left empty |
| `TR` | `t` | `using TR=%2.1f msec` | the inputs' TR |
| `TE` | `t` | `using TE=%2.1f msec` | the inputs' TE |
| `ALPHA` | degrees | `using alpha=%2.0f degrees` | the inputs' flip angle |
| `EXAMPLE` | T1 seg | `using <T1> and <seg> as example T1 and segmentations respectively.` | the atlas's intensities scaled to an example |
| `FSAMPLES`, `ISAMPLES` | file | `writing transformed control points to <file>...` | stored; nothing written in 8.2.0 |
| `NSAMPLES` | file | `writing  transformed normalization control points to <file>...` (two spaces) | stored; nothing written in 8.2.0 |
| `CONTRAST` | | `using contrast to find labels...` | stored; no effect in 8.2.0 |
| `RENORM`, `RENORMALIZE` | file | `renormalizing using predicted intensity values in <file>...` | the atlas's means set from a text file of label and intensity pairs |
| `FLASH` | | `using FLASH forward model to predict intensity values...` | a parametric atlas mapped to the inputs' FLASH parameters |
| `FLASH_PARMS` | file | `using FLASH forward model and tissue parms in <file> to predict intensity values...` | the atlas renormalised by a FLASH model |
| `TRANSONLY` | | `only computing translation parameters...` | stored; no effect in 8.2.0 |
| `WRITE_MEAN` | file | `writing gca means to <file>...` | stored; nothing written in 8.2.0 |
| `PRIOR` | `p` | `using prior threshold %2.2f` | stored; no effect on the registration in 8.2.0 |
| `NOVAR` | | `not using variance estimates` | the default (§4.2 step 3) |
| `USEVAR` | | `using variance estimates` | the atlas's own covariances kept |
| `DT` | `dt` | `dt = %2.2e` | the base time step (default 0.05) |
| `TOL` | `t` | `tol = %2.2e` | the tolerance (default 0.05; `-align-after` makes it 0.25 for its first registration) |
| `CENTER` | | `using GCA centroid as origin of transform` | stored; no effect in 8.2.0 |
| `NOSCALE` | | `disabling scaling...` | stored; no effect in 8.2.0 |
| `LEVELS` | `n` | `levels = %d` | the schedule's levels (default 6; below 0: 3; 20 or more: 20) |
| `LIKELIHOOD` | `w` | `l_likelihood = %2.2f` | the plain likelihood term's weight (default 0) |
| `LOGLIKELIHOOD`, `LL` | `w` | `l_log_likelihood = %2.2f` | the log-likelihood weight (default 0.2) |
| `LABEL` | `w` | `l_label = %2.2f` | the label term's weight (default 1) |
| `MAP` | `w` | `l_map = %2.2f` | the MAP term's weight (default 0) |
| `LDIST`, `LABEL_DIST` | `d` | `label_dist = %2.2f` | the label term's search distance (default 10) |
| `REDUCE` | `n` | `reducing input images %d times before aligning...` | stored; no effect in 8.2.0 |
| `DEBUG_NODE` | `x y z` | `debugging node (%d, %d, %d)` | diagnostic lines about that node |
| `SNAPSHOTS` | `x y z` | `writing snapshots of planes through (%d, %d, %d)` | diagnostic only |
| `read_intensities`, `ri` | file | `reading intensity scaling from <file>...` | label scales and offsets read from §3.6's file (up to 100 such files; their mean is applied to the atlas) |
| `DEBUG_VOXEL` | `x y z` | `debugging voxel (%d, %d, %d)` | diagnostic lines about that voxel, and `mapping by transform (...) --> (...) for rgb writing` |
| `norm` | file | `intensity normalizing and writing to <file>...` | stored; nothing written in 8.2.0 |
| `avgs` | `n` | `applying mean filter %d times to conditional densities...` (standard error) | stored; no effect in 8.2.0 |
| `cross-sequence`, `cross_sequence` | | `registering sequences, equivalent to:` then `\t-renormalize`, `\t-avgs 2`, `\t-regularize 0.500` | regularisation 0.5 and the MAP renormalisation |
| `align-cross-sequence`, `align`, `align-after` | | `renormalizing sequences with structure alignment, equivalent to:` then `\t-renormalize`, `\t-regularize_mean 0.500`, `\t-regularize 0.500` | regularisation 0.5 of the covariances and of the means; the compression-ratio threshold 1e-6; `align` and `align-cross-sequence` renormalise by structure alignment *before* the registration (with re-initialisation), `align-after` *after* its first registration (§4.5, recon-all's) |
| `no-re-init`, `no-reinit`, `no_re_init` | | (none) | no re-initialisation after `-align`'s renormalisation |
| `cross-sequence-new`, `cross_sequence_new` | | as `cross-sequence` | the renormalisation by tissue class |
| `area` | `w` | `using l_area=%2.3f` | the area term's weight |
| `rthresh` | `r` | `using compression ratio threshold = %2.3f...` | the compression-ratio threshold |
| `invert-and-save` | in out | §2.5 | §2.5 |
| `histo-norm` | | `using prior subject histograms for initial GCA renormalization` | the atlas renormalised with histograms before the registration |

### 2.4 The single letters

`?`, `H`, `U`: the help (§2.1 step 3), status 1. Any other letter not in this table: `unknown option <argument>`,
status 1.

| Letter | Arguments | Message | Effect |
|---|---|---|---|
| `L` | morph lta | `reading previously computed atlas xform <morph> and applying inverse registration <lta>` | longitudinal: the registration starts from a previous morph (moved by the inverse of `lta` unless it is `identity.nofile`) |
| `J` | `w` | `using l_jacobian=%2.3f` | the Jacobian weight (default 1) |
| `A` | `n` | `smoothing gradient with %d averages...` | the averages at the first level (default 256) |
| `Z` | `k` | `%sdisabling zero nodes` (`""` when `k` is 0, else `"NOT "`) | `k` 0: nodes whose input voxel is 0 ignored in the first pass |
| `F` | file | `reading manually defined control points from <file>` | stored; no effect in 8.2.0 |
| `X` | morph | `reading previous transform from <morph>...` | the registration starts from a previous morph |
| `K` | `k` | `setting exp_k to %2.2f (default=%2.2f)` (`k`, 20) | the Jacobian barrier's sharpness (default 20) |
| `T` | file | `using previously computed transform <file>` | the affine (§3.4); a file that cannot be read: `mri_ca_register: could not read transform file <file>`; a RAS-to-RAS transform: `mri_ca_register: transform <file> is RAS to RAS, cannot be used` and a newline; both status 1 after the error text |
| `B` | `σ` | `blurring input image with sigma=%2.3f` | the input blurred with σ once before the registration |
| `V` | `n` | (none) | FreeSurfer's diagnostic index (a black-box run must never set it above 0: it prints FreeSurfer's licence) |
| `S` | `σ` | `using sigma=%2.3f as upper bound on blurring.` | the first blurring of each level (default 2, §4.5) |
| `N` | `n` | `niterations = %d` | the steps per level (default 500) |
| `W` | `n` | `write iterations = %d` | diagnostic snapshots every `n` steps and the log file |
| `P` | `f` | `using top %2.1f%% wm points as control points....` (`100 f`) | stored; no effect in 8.2.0 |
| `M` | `m` | `momentum = %2.2f` | the momentum (default 0.9) |

The options whose methods this spec does not state yet (`-GSMOOTH`, `-bigventricles`, `-uncompress`, `-NOBRIGHT`,
`-TL`, `-WM`, `-TWM`, `-L`/`-X`, `-FLASH`, `-FLASH_PARMS`, `-EXAMPLE`, `-RENORM`, `-RENORM_MAP`, `-align`,
`-cross-sequence(-new)`, `-histo-norm`, `-T2MASK`/`-AMASK`, `-INSERT`, `-area`, `-DIST`, `-LIKELIHOOD`, `-MAP`): no
recorded call uses them; a clean room accepts them (their messages and arguments as above) and, until a later part
of this spec gives their methods, ends with `mri_ca_register: <option> is not supported yet` (standard error, status
1) after the parsing's messages. Diagnostic options (`-FROM_ATLAS`, `-write_grad`, `-W`, `-ISIZE`, `-DEBUG_NODE`,
`-DEBUG_VOXEL`, `-SNAPSHOTS`) may print their parsing message and otherwise be ignored (FREE): they write only
diagnostic files.

### 2.5 `-invert-and-save <morph> <inverse>` (v8's use)

Handled while the options are read: prints `Loading gcam`, reads the morph (§3.5's layout, `.m3z`, or a warp volume
`specs/freesurfer-io.md` reads); unreadable: status 1. `Computing inverse of GCAM`, the inverse (each image voxel's
atlas position: method NOT READY, relay 28); a failure ends with its error code. `Filling inverse of GCAM`, a morph on
the image's grid holding the inverse; none: status 1. `Saving inverse to <inverse>`, written (§3.5); the program ends
with the writer's status (0 on success). Options after it are not read.

### 2.6 Exit statuses

0 after the morph is written; 1 for the help, an unknown option and FS-271; otherwise a fatal error (§2.7) with its
code's status.

### 2.7 Fatal errors

FreeSurfer's fatal errors print their text as `specs/freesurfer-core.md` §2 says (the C-style message, on standard
error) and end with the code's status (§3 there: `c mod 256`): no file (-1) 255, no memory (-2) 254, unsupported (-3)
253, bad parameter (-4) 252, bad file (-5) 251. The program's own:

| Case | Text (each ends with a newline) | Status |
|---|---|---|
| an input that cannot be read | `mri_ca_register: could not open input volume <name>.` (after the reader's own messages) | 255 |
| the mask that cannot be read | `mri_ca_register: could not open mask volume <name>.` | 255 |
| the atlas that cannot be read | `mri_ca_register: could not open GCA <name>.` (after the atlas reader's message) | 255 |
| an atlas of another input count | `mri_ca_register: must specify <atlas's> inputs, not <given> for this atlas` | 252 |
| `-T` unreadable / RAS to RAS | §2.4 | 251 / 252 |
| `-DIAG` file not made | `mri_ca_register: could not open diag file <file> for writing` | 255 |
| `-INSERT` a 21st time | `mri_ca_register: too many insertions (20) specified` | 254 |
| more than 100 `-ri` | `mri_ca_register: too many intensity files specified (max 100)` | 253 |
| the morph not written | `mri_ca_register: GCAMwrite(<name>) failed` | the writer's error code |

Each text is printed as `specs/freesurfer-core.md` §2's C-style error (`error: <text>` and its NUL line on standard
error), after the messages of the reader that failed (`error: No such file or directory`, `error: ltaReadFile(<name>):
can't open file `, `error: mghRead(<absolute name>, -1): could not open file `, `error: GCAread(<name>): could not
open file `: their specs). **(observed)**, §6.6's cases: the statuses 251, 252, 254 and 255 above; `--version`
prints `mri_ca_register freesurfer 8.2.0`, status 0; the help is 130 lines, status 1. **FS-273**: a 101st `-ri`
writes its name past the table of 100 and the count check then fails to fire in the official build (**(observed)**:
101 `-ri` print their 101 messages and go on, here to the help, status 1); both modes end with the table's error
above (status 253) at the 101st (rule B; what FreeSurfer does after the write depends on its memory's layout).

## 3. The files

### 3.1 The input volumes

Read as `specs/freesurfer-io.md` reads volumes (MGH/MGZ in recon-all's call: the header, the voxels, the tags; any
format FreeSurfer reads is accepted). recon-all's `norm.mgz`: 256 × 256 × 256 voxels of 1 mm, unsigned bytes, one
frame, conformed (LIA). With several inputs they become the frames of one volume of the first's type and header
(MUST). The inputs' TR, flip angle and TE are kept (the atlas's FLASH options use them). The volumes' tags may name
a linear transform file (`norm.mgz` names `transforms/talairach.xfm` by its absolute path); the reader reads it, the
program does not use it (FREE: a clean room need not read it).

### 3.2 The mask (`-mask`)

Read the same way. Every input voxel whose mask voxel is **below 5** (FreeSurfer's lowest white-matter value; the mask
read at the input's voxel indices, the mask's own grid assumed equal) becomes 0, in every frame (MUST). recon-all's
`brainmask.mgz` holds 0 outside the brain and the T1's intensities (at least 5 except where they are lower) inside.

### 3.3 The atlas (`.gca`)

The layout as read (big-endian; `.gcz` names zlib-compressed): `specs/freesurfer-io.md` §132 items 2 to 7 give it
byte by byte; what this program uses of it:

- the **version** (4.0 or 5.0 for current atlases; recon-all's is 5.0), the **prior spacing** `s_p` and the **node
  spacing** `s_n` (in atlas voxels), the node grid's extents, the **input count** (must equal the inputs', else the
  error of §2.6) and the flags (gradient frames: not in recon-all's atlas);
- per **node** (x outermost, then y, then z): its classes, each a label, `ninputs` means and the upper triangle of its
  covariance (`ninputs (ninputs + 1) / 2` floats, row by row), a training count; and (unless the flags say none) the
  six-neighbour label statistics, which this program frees unread (FREE: a clean room may skip them);
- per **prior point**: its labels with their priors (floats) and a training count;
- the tagged section: the atlas's **geometry** (direction cosines, centre, the atlas volume's extents and voxel
  sizes: 256³ of 1 mm in recon-all's), its type (normal, FLASH or parametric) and MR parameters.

recon-all's atlas `RB_all_2020-01-02.gca`: 71,651,552 bytes; prior grid 128³ (`s_p` = 2), node grid 64³ (`s_n` = 4),
one input (**observed**: the morph written has 128³ nodes and spacing 2).

**The atlas's coordinates (MUST).** The atlas volume's voxel-to-RAS matrix follows FreeSurfer's convention from its
geometry (`specs/freesurfer-mri.md` §3: the centre at voxel (W/2, H/2, D/2)). The prior grid's voxel-to-RAS matrix is
the atlas's with the voxel sizes times `s_p` and the extents divided by `s_p` (rounded up), the same centre; so prior
point `p` lies at atlas voxel `s_p · p` when the extents divide evenly (recon-all's). The node grid likewise with
`s_n`. A prior point's **class** for a label is the class of that label at the node-grid point holding it
(`floor(s_p · p / s_n)` per axis); the label's **prior** at a prior point is its stored prior there, 0 when absent.

### 3.4 The affine (`-T`)

Read as `specs/freesurfer-volume.md` §21 reads a linear transform (an `.lta`; `.xfm` and other types as it says).
recon-all's: one voxel-to-voxel matrix `L` from the input volume's voxels to the atlas volume's voxels (type 0,
`LINEAR_VOX_TO_VOX`). A RAS-to-RAS transform is refused (§2.4). Without `-T` the identity (voxel to voxel). The
program uses `L⁻¹` (atlas voxel to input voxel) to place the nodes (§4.3).

### 3.5 The output morph (`.m3z`)

Written when the registration ends (`writing output transformation to <name>...`). A name holding `.m3z` anywhere is
gzip-compressed (zlib's stream), any other morph name (`.m3d`) plain; an `.mgz` or `.nii(.gz)` name writes a warp
volume instead (`specs/freesurfer-io.md` §145 item 4; not recon-all's). The layout, all big-endian **(observed** on
the recorded `talairach.m3z`, 83,888,912 bytes uncompressed for 128³ nodes**)**:

1. the version `1.0` (`float`); the width, height and depth of the node grid (the prior grid's: 128³) and the spacing
   `s_p` (`int`s: 2); `exp_k` (`float`, 20.0, §4.4);
2. per node, x outermost, then y, then z (36 bytes each): the original position `origx, origy, origz` and the current
   position `x, y, z` (`float`s, input voxel coordinates), the node's own grid coordinates `xn, yn, zn` (`int`s);
3. tag `10` (`int`), then two geometries of 588 bytes each, the input volume's and the atlas's: `valid` (`int`, 1),
   width, height, depth (`int`s), the voxel sizes (3 `float`s), the direction cosines `x_r x_a x_s y_r y_a y_s z_r z_a
   z_s` (9 `float`s), the centre `c_r c_a c_s` (3 `float`s), and the file name in 512 bytes (NUL-padded): the input's
   name as read (`norm.mgz`) for the first, the atlas's name as given on the command line for the second;
4. tag `11` and the morph's type: `2` (voxel coordinates);
5. tag `12` and each node's label (`int`s, x outermost): the node's label at the end (§4.3);
6. tag `31`, then a matrix block: an `int` 0, a 64-bit length 1,600, and 1,600 bytes of text: `Matrix` and the
   sixteen numbers of the affine `L` as FreeSurfer prints a matrix (recorded: `Matrix   1.031167  -0.011075 ...`, each
   `%10.6f`-like, padded with NULs to 1,600 bytes). The exact text: `specs/freesurfer-io.md` §12's matrix tag.

What `mri_ca_label` and the other readers use: the current positions, the grid, the spacing, the labels, the
geometries and the affine. The **original positions in the file are the current positions at the start of the last
level of the last registration** (§4.5's reset), not the affine's points (**observed**: they differ from `L⁻¹ ·
(s_p p)` by up to several voxels). Validation compares the current positions and the labels within the band (§6), and
the header, geometries, type and affine exactly (MUST).

### 3.6 The label intensities (`<base>.label_intensities.txt`)

Written by the renormalisation (§4.9) into the working folder (`talairach.label_intensities.txt` in recon-all's call;
`saving intensity scales to <file>`). One line per label of the colour table that has a class in the atlas: `<label>
<name> <scale> <offset> <peak>` (recorded: `2 Left_Cerebral_White_Matter 1.04 0.0 107`): the scale and offset as
`%2.2f`/`%2.1f`-like numbers, the peak an integer. The exact formats and which labels appear: with §4.9 (relay 28).
recon-all's `mri_ca_label -align` does not read it; `-ri` reads files of this form.

### 3.7 `-VF <file>`

Text, one line per node (x outermost): `%f %f %f %f`: the current position minus the original position, and the
node's class mean (0 without a class).

## 4. The method

### 4.1 Overview (MUST)

The program finds a dense, smooth, invertible map from the atlas's prior grid to the input volume: each node
`p` gets a current position `φ(p)` in the input's voxel coordinates. It minimises, by gradient descent with
momentum on a coarse-to-fine schedule of gradient smoothing (§4.5), the energy

`E(φ) = λ_LL · E_LL(φ) + λ_J · E_J(φ) + λ_S · E_S(φ) + λ_L · E_L(φ)`

(recon-all's weights: `λ_LL` 0.2, `λ_J` 1, `λ_L` 1 except in the last registration, `λ_S` per level, §4.5), where
`E_LL` is the input's misfit to each node's Gaussian class (§4.4), `E_J` a barrier against folding and collapse,
`E_S` the smoothness of the displacements and `E_L` the label term's distances (Fischl et al. 2002). Between its
first and second registrations the atlas's class means are renormalised to the input's intensities by structure
alignment (§4.9; Fischl et al. 2004).

### 4.2 The atlas's model before the registration (MUST, in this order)

1. The atlas is read (§3.3); `freeing gibbs priors...done.` (the neighbour statistics are not used).
2. The affine is inverted (§3.4).
3. **No variances** (the default; `-USEVAR` skips this step): every class's covariance becomes `25 · I` (variance 25,
   standard deviation 5, on the diagonal; 0 off it).
4. **Covariance regularisation** (`-REGULARIZE r`, `r` 0.5 with `-align-after`): the mean of the diagonal variances
   over the classes "with enough data" (a class with no training samples and a covariance determinant above 1, or
   with `ntraining · ninputs > 2.5 · (ninputs (ninputs + 1) / 2 + ninputs)`) is printed as `average std[<r>] =
   %2.1f` (its square root, per input) and each class's covariance becomes `(1 - r) · Σ + r · diag(mean)`. With step
   3 every variance stays 25: recon-all prints `average std[0] = 5.0` (**observed**).
5. The morph's nodes are made (§4.3).
6. **Mean regularisation** (`-REGULARIZE_MEAN m`, `m` 0.5 with `-align-after`): for each label, its global mean is
   the prior-weighted mean of its classes' means over the node grid (each class weighted by its label's prior at the
   node's own prior point, `specs`-wise the prior at prior point `floor(s_n n / s_p)`; classes of prior 0 left out);
   then each class of a label above 0 gets the mean `m · global + (1 - m) · own`. Computed in double precision (FREE
   beyond that).

### 4.3 The initial morph (MUST)

- The nodes are the prior grid's points `p = (i, j, k)`, `0 ≤ i < W_p` (and so on). Each node's original and current
  position is `L⁻¹ · (atlas voxel of p)` (§3.3, §3.4): the affine's placement.
- Every node starts valid, the border nodes included (their gradient is their inner neighbour's, §4.7, so they move
  with it).
- **The labels** (MUST), computed right after the nodes are made and again at the start of each registration and
  before registration 4: each node's label is its prior point's label of largest prior (ties: the later label in the
  stored order wins; a label of prior 0 can win); a prior point with no labels gives label 0 (Unknown) with prior 1.
  Its **class** is that label's class at the node-grid point holding the prior point (§3.3); when that point has
  none, the class of that label at the nearest node-grid point that has one (the search's rule: NOT READY, relay
  28); none: no class. Each computation prints `label assignment complete, <n> changed (%2.2f%%)` on **standard
  error**: `<n>` the nodes whose label changed, the percentage of all nodes (`100 n / (W_p H_p D_p)`). Relabelling by
  the input's likelihood during the descent (`-RELABEL` with `-RELABEL_AVGS`) is not recon-all's.

### 4.4 The energies (MUST)

Sums over the valid nodes; `I` the input (one frame in recon-all's call), sampled trilinearly at continuous voxel
coordinates as `specs/freesurfer-volume.md` §18 samples (MUST: trilinear; positions outside the volume sample as that
section says).

- **Log-likelihood** `E_LL = Σ_p [ (I(φ(p)) − μ_p)ᵀ Σ_p⁻¹ (I(φ(p)) − μ_p) + log det Σ_p ]`, over the nodes with a
  class; a node without a class contributes `|I(φ(p))|² / 4` (a variance of 4). Left out: nodes of label 0 whose 26
  neighbours (clamped to the grid) all have label 0 too, and nodes marked to ignore the likelihood (§4.6's zero nodes).
  The energy uses the input itself; the gradient uses the input blurred by the level's σ (§4.5).
- **Jacobian barrier** `E_J = Σ_p t · [ f(a₁(p) / a₁⁰(p)) + f(a₂(p) / a₂⁰(p)) ]` with `f(r) = log(1 + exp(−k r))`,
  `k` = `exp_k` (20 by default; `-K`), `t` the input's slice thickness (1 mm in recon-all's), where `a₁` and `a₂` are
  the node's two signed parallelepiped volumes (§4.4.1) and `a⁰` the same at the original positions; a term whose
  original volume is 0 is left out. Where `−k r > 200` FreeSurfer takes `f = 0` for `a₁` and `f = 200` for `a₂`
  (FS-272, below).
- **Smoothness** `E_S = Σ_p (1 / n_p) Σ_q |d(q) − d(p)|²`, `d(p) = φ(p) − φ⁰(p)` the displacement from the original
  position, `q` over the 26 neighbours of `p` with each index clamped to the grid (so a border node counts itself in
  place of a missing neighbour), position-invalid neighbours left out, `n_p` their count.
- **Label** `E_L = Σ_p |δ_p|` over the nodes the label term marked (§4.8), `δ_p` the distance it found for `p`.
- The weighted energies are summed; the **RMS** of the descent is `sqrt(E / (W_p H_p D_p))` (all nodes counted,
  valid or not: FREE how it is summed; MUST that the stopping rules of §4.6 see this quantity).

**4.4.1 The parallelepipeds.** For a node `p` with all three next neighbours (`p + e_x`, `p + e_y`, `p + e_z`) inside
the grid and valid: `a₁ = (v_y × v_z) · v_x` with `v_x = φ(p + e_x) − φ(p)` (and so on). For a node with all three
previous neighbours valid: `a₂` the same with `v_x = φ(p) − φ(p − e_x)`, `v_y = φ(p − e_y) − φ(p)`, `v_z = φ(p −
e_z) − φ(p)`. The node's **area** is the mean of those it has; a node with neither is area-invalid. A node is
**negative** when one of its volumes is 0 or below while its original one is above 0; `neg` counts them.

**FS-272**: in `E_J`, a node with `−k a₁/a₁⁰ > 200` (a parallelepiped inverted to −10 times its original volume)
adds nothing for `a₁` but 200 for `a₂`. Rule C (both modes keep it: the descent with the default folding rule never
reaches it; recorded runs give no such node); measured in relay 28 on the band's runs.

### 4.5 The schedule (MUST)

The program runs **four registrations** in recon-all's call (`-align-after`, `-nobigventricles`, the defaults); each
is the same procedure (below) with these settings:

| Registration | before it | tol | λ_S (base) | λ_L | folding rule | averages at the first level | messages before it |
|---|---|---|---|---|---|---|---|
| 1 | §4.2, §4.3 | 0.25 | 40 | 1 | no folds (1) | 256 | `Starting GCAMregister()` |
| 2 | the renormalisation (§4.9) | 0.05 | 2 | 1 | no folds | 256 | `noneg pre`, `Starting GCAMregister()` |
| 3 | | 0.25 | 2 | 1 | folds allowed (0) | 256 | `********************* ALLOWING NEGATIVE NODES IN DEFORMATION********************************`, `noneg post` |
| 4 | the labels recomputed (`Starting GCAMcomputeMaxPriorLabels()`, §4.3) | 0.25 | 2 | 0 | folds allowed | 256 | `Morphing with label term set to 0 *******************************` |

(the defaults tol 0.05 and λ_S 2, multiplied by 5 and 20 for the first registration; registration 3 also starts its
descent with `dt₀` = 1e-6 as its base step; each registration starts from the previous one's positions.)

**One registration** (`npasses = 1, nlevels = 6`, `#pass# 1 of 1 ************************`, `enabling zero nodes`):

1. The labels at its start (§4.3); every node takes part in the likelihood (no zero nodes: `enabling zero nodes`).
2. **Levels** `ℓ` = 5, 4, 3, 2, 1, 0 (six by default, `-LEVELS`). The gradient's averages `a` start at 256 (`-A`) and
   are divided by 4 (integer division) after each level: 256, 64, 16, 4, 1, 0. At the start of the level where `a`
   equals the reset averages (0 by default: the last), `resetting metric properties...`: the current positions become
   the original positions (`φ⁰ := φ`) and the original parallelepipeds are recomputed from them. Then the level's
   smoothness weight `λ_S = λ_S(base) / (a + 1)` (`setting smoothness cost coefficient to %2.3f`: 0.156, 0.615,
   2.353, 8.000, 20.000, 40.000 for base 40; 0.008, 0.031, 0.118, 0.400, 1.000, 2.000 for base 2, **observed**).
3. Within a level, **sub-levels** of blur: σ starts at 2 (`-S`) and is divided by 4 after each, while it is at least
   0.4: σ = 2, then 0.5 (two sub-levels). Each sub-level prints `\n#GCAMreg# pass 0 level1 <ℓ> level2 <0 or 1> tsec
   <seconds> sigma <σ>`, the weights line and the settings line (§5), `blurring input image with Gaussian with
   sigma=%2.3f...` (the input blurred with a Gaussian of σ voxels, `specs/freesurfer-filter.md` §9's kernel: MUST
   the σ; FREE the kernel's truncation within the band), then runs one descent (§4.6) and prints nothing more of its
   own.
4. The registration ends with `GCAMregister done in <minutes> min`.

### 4.6 The descent (MUST unless marked)

One descent on a fixed blur and averages `a`:

1. Momentum cleared. `GCAMRegisterLevel(): init RMS <rms>` (`%g`) with the RMS of §4.4 at the current positions.
2. Up to 500 steps (`-N`). Each step:
   1. the gradient of the energy (§4.7: each term's gradient on the blurred input, the label term's displacement,
      then the gradient smoothed by `a` averaging passes over the node grid);
   2. the **step size**: "both" integration (the default) alternates between a *searched* step (a line search for
      the step that most lowers the energy, around `dt = (√a + 1) · dt₀`, `dt₀` = 0.05: §4.7) and *momentum* steps
      of the last searched size; `-FIXED` uses only `(√a + 1) · dt₀`, `-OPTIMAL` only the search;
   3. the positions move by the step times the gradient plus the momentum (0.9) times the last move;
   4. **folds**: with the "no folds" rule, a step that leaves negative nodes is retried from the saved positions
      without momentum, then with the step halved up to 50 times until no node is negative (none found: the saved
      positions kept); then (rule 0 or 1) negative nodes are unfolded locally (§4.7; its lines `iter <n>,
      gcam->neg = <n>` and `after <n> iterations, nbhd size=<n>, neg = <n>`); a fold that cannot be removed restores
      the saved positions (`---------- unfolding failed - restoring original position --------------------`);
   5. the RMS after the step, and its percentage change `100 (rms_last − rms) / rms_last`.
3. **Stopping** (MUST): a step whose change is 0 or below is undone (the saved positions restored); small steps
   switch the integration between searched and momentum steps, and the descent ends when neither kind makes progress
   (§4.7's last paragraph gives the exact rule).

### 4.7 The gradient's terms, the step search and the unfolding

The descent's direction `g(p)` (a displacement per node; the positions move along `+g`) is built as follows. It is
the negative gradient of §4.4's energy for the smoothness and Jacobian terms, but **not** for the likelihood term,
whose direction is FreeSurfer's own (MUST: it decides where the registration goes).

1. **Label term** `λ_L · δ` (§4.8) first.
2. **Likelihood** (`λ_LL`), at each node with a class or without one, skipping the nodes §4.4's `E_LL` skips: `u` the
   unit vector of the blurred input's spatial gradient at `φ(p)` (central differences of trilinear samples of the
   blurred input, `specs/freesurfer-volume.md` §27's gradient sampler; the zero vector left as it is), `e = Σ⁻¹ (μ −
   I(φ(p)))` with `I` sampled from the **unblurred** input and each component of `μ − I` limited to ±1000 (no class:
   `μ = 0`, `Σ = 4 I`); for a node of label 0 whose input there is 0 in every frame, `e`'s first component is limited
   to at most 0.5 (a skull-strip difference must not dominate); `g += λ_LL · u · e`. (The magnitude of the image's
   gradient is not used: only its direction.)
3. **Smoothness** (`λ_S`, the level's): `g += λ_S · (1 / n_p) Σ_q (d(q) − d(p))` over §4.4's neighbours.
4. **Jacobian** (`λ_J`): `g_J(p) = −λ_J ∂E_J/∂φ(p)` without the thickness factor, i.e. over the up to eight
   parallelepipeds `p` belongs to (four `a₁`, at the corners `p`, `p − e_x`, `p − e_y`, `p − e_z`; four `a₂`, at `p`,
   `p + e_x`, `p + e_y`, `p + e_z`; each only when all four of its nodes exist and are not position-invalid and its
   original volume is not 0), each contributes `(k / a⁰) · 1 / (1 + exp(min(k a / a⁰, 200)))` times the derivative of
   its signed volume with respect to `φ(p)` (for `a₂` the left-handed sign). Then, with `m` the largest `|g|` over all
   nodes after steps 1 to 3: when `|g_J(p)| > 10 m`, `m > 0` and `|g_J(p)| > 1`, `g_J(p)` is scaled to length `m`.
   `g += g_J`.
5. **Smoothing**: each component of `g` over the node grid is convolved with a Gaussian of σ = `sqrt(2a / π)` nodes
   (`a` the level's averages; none when `a` is 0) (`specs/freesurfer-filter.md` §9's kernel; MUST the σ).
6. **Borders**: each border face's nodes take the gradient of their inner neighbour (faces z, then y, then x).

**A step** of size `dt` moves every node that is not position-invalid by `Δ(p) = dt · g(p) + 0.9 · Δ_last(p)` (the
momentum, `-M`; `Δ_last` cleared at the start of each descent, after a fold retry and when the integration
switches); undoing a step subtracts the last `Δ`.

**The searched step** (FreeSurfer's line search; FREE in its mechanics, but the path matters in a non-convex
problem: a clean room that changes it checks the band): momentum cleared; `r₀` the RMS; candidates `dt = b, 4b, 16b,
...` up to `B`, with `b = (√a + 1) dt₀ / 2560` and `B = (√a + 1) dt₀ · 25600`, each tried (applied, its RMS taken,
undone); a candidate that leaves negative nodes ends the scan under the no-folds rule (at the first candidate, the
scan restarts ten times smaller once); the best candidate so far is kept, and when it is `B`, `B` grows tenfold. While
the best is the first candidate, the scan restarts with `b` a hundred times smaller (up to ten times). Then the best
`dt*` is refined: `0.8 dt*`, `0.6 dt*`, `1.2 dt*`, `1.4 dt*` tried, and the parabola `r = α dt² + 2β dt + γ` fitted by
least squares through the five pairs (`dt*` and those four) gives `−β / α` (when α is finite and not 0), tried too;
a refinement is kept only when it lowers the RMS and leaves no negative node (or folds are allowed). The step is the
best `dt` found (0 when none lowered the RMS).

**The momentum steps** (the other half of "both" integration) use the last searched `dt` with the momentum.

**The unfolding** (after every step, both folding rules; MUST that no negative node is left where it can be
removed, FREE how): when the step leaves negative nodes, `iter 0, gcam->neg = <n>`; then repeatedly, over the node
grid: the negative nodes (dilated `max(0, s_p − 2)` times: none for recon-all's spacing 2, more after no progress)
each take the mean of the current positions in their 3 × 3 × 3 node neighbourhood (the positions of position-invalid
nodes first replaced from their neighbours'), and the parallelepipeds are recomputed; after five rounds without fewer
negative nodes than the fewest so far the neighbourhood grows by one (past 15 it starts again at 1); this stops when
none is left, or after 1,000 rounds unless the count is still falling; `after <rounds> iterations, nbhd size=<n>, neg
= <n>`. Nodes still negative then: a descent on the Jacobian term alone (`starting rms=%2.3f, neg=%d, removing folds in
lattice....` and its `iter <i>, dt=...` lines; tol 0.01, base step 0.1, no averaging; NOT READY in detail, relay 28;
not reached on the recorded heads: no such line in their logs **(observed)**); if folds remain after it, the step's
saved positions are restored (§4.6).

**The switches and the end of a descent** (FreeSurfer's rule; the reference for MUST: a clean room may use another
stopping rule only if the band holds): the descent starts with a searched step (tolerance `tol`, one small step
allowed); after a switch to momentum steps it allows two small steps with tolerance `tol / 2`. After each step, with
`c` the RMS's percentage change and `c_prev` the previous step's: the step is *improving more* when `c ≥ c_prev` and `c
≠ 0` (else not). A step with `c ≤ 0` is undone and marks the descent as about to end. A step with `c < tol` that is not
improving more counts as small; when the small steps reach the allowance (or `c ≤ 0`): if no good step (`c ≥ tol`)
was taken since the last switch, a second such event ends the descent; otherwise the integration switches (searched
→ momentum steps of the last searched size, or of `(√a + 1) dt₀` if the search found none; momentum → searched), the
small-step count and the momentum are cleared. A good step (`c ≥ tol`) clears the end mark and the small steps. The
descent also ends after 500 steps.

### 4.8 The label term

**Outline (MUST in its targets; the exact rules NOT READY: relay 28).** Recomputed at every gradient (§4.7 step 1),
with weight `λ_L` (1; 0 in registration 4). It moves only nodes at the **hippocampus / white-matter boundary below
it**: a node labelled hippocampus whose node below it (the next node-grid row, `y + 1`: inferior in the conformed
orientation) is white matter, or a node labelled white matter whose node above it is hippocampus; not on the grid's
first or last row, nor where the node's image row is the volume's first or last. For such a node it searches along
the input's row axis (the image `y`), within `±label_dist` voxels (10, `-LDIST`) in fixed sub-voxel steps, for the
nearest position where the most likely label of a regional classifier (the atlas's classes within 3 node-grid points
of the node's, ventral diencephalon and brain-stem classes brighter than 90 counted as white matter) equals the
node's label and the column there looks like temporal white matter; positions where the search passes through the
ventricles (CSF) without white matter above make the estimate untrusted (no move); the found position is refined to
the most likely white-matter value within ±1 voxel (or, with no position found, within `±label_dist / 3`), and
limited to a largest distance. A node with a nonzero distance `δ_p` ignores the likelihood term in that step and is
marked a *label node* (§4.4's `E_L` sums `|δ_p|` over them). The distances are then cleaned: outliers among
neighbouring label nodes removed (a local standard-deviation test over a 5 × 5 × 5 neighbourhood, threshold 3),
copied to the nodes, made consistent between each node and the nodes above and below it, and added to the gradient
as `λ_L · δ_p` along the image's row axis.

recon-all's heads: the term acts only on the temporal lobes' few hundred boundary nodes; a clean room that omits it is
expected to move outside the band there (§6's Dice of Left/Right-Hippocampus and the cerebral white matter show it).

### 4.9 The renormalisation by structure alignment (`-align-after`)

NOT READY (relay 28): after registration 1, `Starting GCAmapRenormalizeWithAlignment() without scales`,
`renormalizing by structure alignment....`, `renormalizing input #0`; per structure the atlas's and the input's
histogram peaks (`gca peak = %2.5f (%d)`, `mri peak = ...`) and a linear fit of the class means (`<Name> (<label>):
linear fit = %2.2f x + %2.1f (<n> voxels, overlap=%2.3f)`), the tissue-class means (`estimating mean gm scale to be
%2.2f x + %2.1f`, wm, csf), the file of §3.6, `GCAmapRenormalizeWithAlignment() took <minutes> min`. Its scales
multiply the atlas's class means used by registrations 2 to 4.

## 5. Standard output (MUST: the forms)

The lines in their order for recon-all's call (**observed**, ds000005; numbers shown as `<n>`). Lines marked *(time)*
hold elapsed times: any value. Lines marked *(band)* hold numbers of the optimisation (RMS, counts, the
renormalisation's fits): their values may differ within the band; their form, order and count per sub-level must
not, except the unfolding lines, whose count depends on the descent.

1. The options' messages (§2.3, §2.4): `not handling expanded ventricles...`, `using previously computed transform
   transforms/talairach.lta`, `renormalizing sequences with structure alignment, equivalent to:`, `\t-renormalize`,
   `\t-regularize_mean 0.500`, `\t-regularize 0.500`, `using MR volume brainmask.mgz to mask input volume...`.
2. `\n== Number of threads available to mri_ca_register for OpenMP = <n> == `, `reading 1 input volumes...`,
   `logging results to talairach.log`, `reading input volume 'norm.mgz'...`, `reading GCA '<atlas>'...`.
3. `label assignment complete, 0 changed (0.00%)` (standard error) *(band)*, `freeing gibbs priors...done.`,
   `average std[0] = 5.0`.
4. Per registration: `Starting GCAMregister()`, `label assignment complete, <n> changed (<pct>%)` (standard error)
   *(band)*, `npasses =
   1, nlevels = 6`, `#pass# 1 of 1 ************************`, `enabling zero nodes`; per level `setting smoothness
   cost coefficient to <w>` (and at the last level first `resetting metric properties...`); per sub-level an empty
   line, `#GCAMreg# pass 0 level1 <ℓ> level2 <0|1> tsec <s> sigma <σ>` *(time)*, the weights line `l_jacobian=%2.2f
   l_label=%2.2f l_log_likelihood=%2.2f l_smoothness=%2.2f ` (`l_label` left out when it is 0; trailing space), the
   settings line `tol=%2.2e, dt=%2.2e, exp_k=%2.1f, momentum=%2.2f, levels=%d, niter=%d, lbl_dist=%2.2f, avgs=%d,
   sigma=%2.1f,type=%d, relabel=%d, neg=<yes|no>` (`neg=no` with the no-folds rule), an empty line, `blurring input
   image with Gaussian with sigma=%2.3f...`, `GCAMRegisterLevel(): init RMS <rms>` *(band)*, the unfolding lines
   *(band)*; at the end `GCAMregister done in <m> min` *(time)*.
5. Between registrations: §4.9's lines *(band)* and `GCAmapRenormalizeWithAlignment() took <m> min` *(time)*;
   `noneg pre`; the folds line and `noneg post`; `Starting GCAMcomputeMaxPriorLabels()`, `Morphing with label term set
   to 0 *******************************`.
6. `writing output transformation to transforms/talairach.m3z...`, the writer's lines, `mri_ca_register took <h>
   hours, <m> minutes and <s> seconds.` *(time)*, `#VMPC# mri_ca_register VmPeak  <kB>` (the peak virtual memory; any
   value), `FSRUNTIME@ mri_ca_register <hours> hours <n> threads` *(time)*.

The exact lists (settings lines' values per registration, the writer's lines) are checked by §6's tool, which prints
the line forms of the official run and the candidate side by side.

## 6. The validation plan

### 6.1 The tool

`validation/investigations/freesurfer-mri-ca-register-compare/` (open: it holds no FreeSurfer code; its README has
every command). It runs FreeSurfer's `mri_ca_register` and `mri_ca_label` as black boxes through the oracle-output
cache on the recorded heads' inputs (`<workspace>/oracles/freesurfer-8.2.0/runs/<head>-classic-1thread/subjects/
<subject>/mri/`: `norm.mgz`, `brainmask.mgz`, `transforms/talairach.lta`, and the recorded outputs there as the
reference), and a candidate on the same inputs; it prints the measures (§6.2) beside FreeSurfer's band (§6.3).

### 6.2 The measures

For a morph `φ'` against the reference morph `φ` (FreeSurfer's one-thread output on the same inputs):

- **displacement in the brain**: `|φ'(p) − φ(p)|` in mm (voxel differences times the input's voxel sizes) over the
  valid nodes whose reference position falls inside the brain mask (`brainmask.mgz` nonzero at the nearest voxel):
  mean, 95th percentile and maximum; the same over every valid node;
- **labels**: `mri_ca_label` (recon-all's call, one thread, on the head's own `norm.mgz`) run with `φ'`, against the
  labels it gives with `φ`: the fraction of voxels with the same label; Dice per structure (each label present in
  either); the smallest Dice over the structures of at least 100 voxels, and their mean;
- **the morph's other fields**: the header (version, grid, spacing, `exp_k`) and the geometries, type and affine
  tags: the same (MUST); the node coordinates: the same; the nodes' labels: count of differences; the original
  positions: largest difference (they are the start of the last level, §3.5: within the band);
- **the label intensities**: largest difference of each number per label, labels missing on either side.

### 6.3 Acceptance

Per head, the candidate passes when, against FreeSurfer's reference on that head:

- its mean and 95th-percentile displacement in the brain are within the band's largest (over the realisations of
  §6.4), or within PLAN.md §11.3's registration row (0.2 mm and 0.5 mm), whichever is wider;
- every structure's Dice is at least the band's smallest for that structure, or at least 0.95 (PLAN.md §11.3's
  segmentation row), whichever is lower;
- the morph's fixed fields are equal (§6.2);
- its messages keep §5's forms.

### 6.4 FreeSurfer's spread (the band), measured

- **Threads** **(observed)**: the recorded morphs are byte-identical at one and four threads on all six heads
  (`talairach.m3z` SHA-256 `be5c7199...` on ds000005-sub-01, `256a2d66...` ds000228-sub-pixar008, `b81ddeda...`
  ds002422-sub-02, `c17d6f10...` ds004173-sub-603309, `498901c4...` ds005003-sub-RS001, `57502401...`
  ds005454-sub-16; recon-all's four-thread runs had their own `mri_em_register` and `mri_ca_normalize` before it,
  whose voxels gave the same inputs). **Eight threads** **(observed)**: ds000005-sub-01's recorded inputs at eight
  threads give the same `talairach.m3z` byte for byte (`be5c7199...`) and the same `talairach.label_intensities.txt`, in
  1,648 s (2026-12-10, other agents' work beside it); ds000228-sub-pixar008 at eight threads follows in relay 28.
  Threads add nothing to the band.
- **Input perturbations** (the program repeats itself, so the band is measured the porting guide's way): `norm.mgz`
  is unsigned bytes, so "±0.5 of the last stored unit" becomes its equivalent for stored integers: every nonzero voxel
  moves by +1 with probability 1/8 and by −1 with probability 1/8 (kept within 1 to 255; zeros stay 0), which is the
  rounding of a value known to ±0.5 after adding noise of ±0.5 (realisation seeds 1, 2, 3; about 370,000 of 1,484,000
  brain voxels changed on ds000005). The mask and the affine unchanged. Heads: ds000005-sub-01 (adult),
  ds000228-sub-pixar008 (a 3.5-year-old), ds005003-sub-RS001 (a glioma). Each run at four threads (identical to one
  thread, above).

**The tool's reference** **(observed)**: FreeSurfer's `mri_ca_label` run by the tool on each head's recorded morph
gives the recorded `aseg.auto_noCCseg.mgz` voxel for voxel on ds000005-sub-01, ds000228-sub-pixar008 and
ds005003-sub-RS001 (the cache and the environment reproduce recon-all's step). The perturbed runs took 2,015 s at four
threads (ds000005, other agents' work beside them).

**The band so far** **(observed**, relay 27; `compare.py band`; the rest of the realisations in relay 28**)**:

| Head | realisations | displacement in the brain, mean / 95th pct / max (mm) | all valid nodes, mean / 95th pct (mm) | labels agree | Dice, smallest / mean (structures ≥ 100 voxels) |
|---|---|---|---|---|---|
| ds000005-sub-01 | p1 | 0.614 / 1.599 / 12.96 | 0.297 / 0.832 | 99.716 % | 0.677 / 0.934 |
| ds000228-sub-pixar008 | p1 | 0.330 / 1.065 / 8.46 | 0.452 / 0.767 | 99.799 % | 0.833 / 0.960 |
| ds005003-sub-RS001 | p1 | 0.507 / 1.702 / 12.48 | 0.941 / 2.591 | 99.582 % | 0.786 / 0.949 |

Being measured (relay 28 completes the table and `band.json`): seeds 2 and 3 on the three heads, and
ds000228-sub-pixar008 at 8 threads. The perturbed runs took
2,015 s (ds000005), 2,070 s (ds000228) and 2,062 s (ds005003) at four threads beside other agents' work. On every head
the morph's fixed fields, node coordinates and node labels were identical; the original positions differed by up to
7.2 to 12.1 voxels and the label intensities by up to 2.0 to 4.0 (the peak column); the smallest Dice were the small
structures (choroid plexus, vessels, inferior lateral ventricles, the fifth ventricle, the optic chiasm, white-matter
hypointensities; ds005003 also the left pallidum, 0.87).

What the first realisation shows: quantisation-level noise in `norm.mgz` moves FreeSurfer's morph by 0.6 mm on
average in the brain and 1.6 mm at the 95th percentile, three times PLAN.md §11.3's registration row, so the band, not
the row, decides; the labels it gives differ in 0.28 % of the voxels; the smallest Dice are the small structures
(ds000005 p1, Dice and the reference's voxels: label 72 (5th ventricle) 0.29 of 5; 63 (right choroid plexus) 0.68 of
487; 31 (left choroid plexus) 0.69 of 394; 30 (left vessel) 0.74 of 10; 5 (left inferior lateral ventricle) 0.79 of
71; 85 (optic chiasm) 0.83 of 150; 77 (white-matter hypointensities) 0.87 of 1,455; 58 (right accumbens) 0.88 of 559;
54 (right amygdala) 0.90 of 1,554; 44 (right inferior lateral ventricle) 0.91 of 193; 26 (left accumbens) 0.91 of
475). The morph's fixed fields (header, geometries, type, affine), its node coordinates and its node labels are
identical; its original positions differ by up to 12.1 voxels (§3.5); the label intensities by up to 2.0 (the peak
column).

### 6.5 The candidate

```sh
python -P validation/investigations/freesurfer-mri-ca-register-compare/compare.py candidate \
  --head ds000005-sub-01 --candidate '<the candidate program>' --threads 1
```

The candidate is given recon-all's arguments (§1) after its own, runs in a folder holding the three inputs, and must
write `transforms/talairach.m3z` and `talairach.label_intensities.txt` there. The tool then runs FreeSurfer's
`mri_ca_label` on its morph (served from the cache when the morph is FreeSurfer's own) and prints §6.2's measures
beside the band with a verdict per measure.

### 6.6 The command line

`compare.py cli [--candidate '<command line>'] [--show n]` runs 23 short cases (no registration: the help letters,
`--help`, `--version`, an unknown option, a long option taken by its letter, options without their arguments, an
unreadable transform, input, mask and atlas, a RAS-to-RAS transform, two inputs for a one-input atlas, an unmade
diagnostic file, 21 insertions, 101 `-ri`, `-invert-and-save` of a missing morph, every descent setting with its
message) through the cache and compares status, standard output and standard error with the candidate's. Expected
differences: FS-271's crashes (the candidate's message instead), FS-273.

## 7. The speed plan

`compare.py speed --heads <heads> --candidate '<command line>' --threads 1,4,8 --repeats 3` times FreeSurfer's
program (never served from the cache) and the candidate in turns (FreeSurfer, candidate, FreeSurfer, ...) on the same
inputs at the same thread count, and prints the medians. FreeSurfer's own times **(observed)**: 5,603 to 6,823 s at
one thread and 2,757 to 3,702 s at four threads on the six heads (recon-all's recorded runs, other work beside them);
on 2026-12-10, beside other agents' work: 2,015 to 2,070 s at four threads (the perturbed runs of three heads) and
1,648 s at eight threads (ds000005-sub-01). These are single runs beside other work, not the plan's timings.
The candidate's goal: faster at every thread count (no target number); the report names the thread counts and what
else ran on the machine.

## 8. Defects

| ID | What FreeSurfer does | Default | `reproduce` |
|---|---|---|---|
| FS-271 | an option given fewer arguments than it takes: reads past the arguments (a crash for numbers and files read at once) | `mri_ca_register: option <argument> needs more arguments`, status 1 | the same (rule B; FreeSurfer's crash is not reproduced) |
| FS-273 | a 101st `-ri` writes past the table of 100 names; the count's check then does not fire (§2.7) | `mri_ca_register: too many intensity files specified (max 100)`, status 253 | the same (rule B; memory contents) |
| FS-272 | the Jacobian barrier gives 0 for a first parallelepiped inverted beyond −10 times its original volume but 200 for the second (§4.4) | rule C: kept in both modes (measured in relay 28) | the same |

## 9. Next (relay 28 of the spec writer)

§4.7, §4.8, §4.9 and §2.5's inverse as maths; §2.7's error codes and §6.6's command-line cases observed; the band
completed (§6.4) and written into this file and `band.json`; the line forms of §5 checked against the band runs'
outputs.
