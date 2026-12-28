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

**Status (relay 37 of the spec writer, 2026-12-20).**

| Part | State | Changed in relay 35 (the user's limits of 2026-12-16, the clean room's items 222 and 223) | Changed in relay 36 (the user's answers of 2026-12-17: rule B, six heads, the first steps, the volumes) | Changed in relay 37 (the whole-trial rule the user chose on 2026-12-17; the clean room's items 226 to 230) |
|---|---|---|---|---|
| §1 Where it runs | READY | | | |
| §2 The command line | READY: the parsing, messages and exit statuses (**observed**, §6.6's cases), `-invert-and-save` (§2.5 with §4.10); the effects of the options recon-all does not use are stated, their methods are not (§2.4), except `-TWM`'s (§4.8) | | | |
| §3 The files | READY (§3.6's format with §4.9) | | | |
| §4 The method | READY: §4.1 to §4.11 (the model, the initial morph and its nearest-class search, the energies, the schedule, the descent, the gradient's terms, the step search, the unfolding and the fold descent, the label term, the renormalisation, the morph's inverse, the other stated options) | §4.5: the renormalisation after registration 1 follows `-align-after` alone, `-NONEG 2` included (223; checked on FreeSurfer's run) | | |
| §5 Standard output | READY | | | |
| §6 The validation plan and FreeSurfer's measured spread | READY: the plan, the tool, the band (§6.4: six perturbed realisations on each of six heads; threads 1/4/8 byte-identical), the acceptance on six heads, seven runs each, against FreeSurfer's six-run average plus a margin (rule B), with the first steps and the structures' volumes (§6.3) | §6.3 item 5 and §6.4: the displacement limits are FreeSurfer's six-run average plus a one-sided 95 % margin (the user's decision of 2026-12-16), the largest kept for reference; §6.3: the first verdicts (the clean room's relay-33 runs: PASS on the three heads); §6.4: what the self-check compares and why it must pass | **§6.3 items 5 and 7 to 10: rule B's limits (average + 1.1210 × sd), six heads, the first steps (`-levels 1 -N 1`, within 3e-4), the structures' volumes (rule B per judged structure); §6.4: the three new heads' band, the limits on six heads, the volumes' limits and the structures left out, the first steps' sensitivity; §6.5: the new commands, the verdicts and the whole battery's chance** | **§6.3 item 11: the whole trial (the user's decision of 2026-12-17, evening): every check shown, the verdict allows the misses chance gives (two heads outside rule B, none outside a wide limit, 11 structures with a miss per head, none on four or more heads); its pass chance (0.957 / 0.951) and power; left and right (FreeSurfer's band is asymmetric, the clean room's misses are 14 of 18 left); the clean room's relay-33/34 runs on six heads: the whole trial passes; §6.4: ds005454-sub-16's first step is the step, not the renormalisation (the clean room's item 228); §6.5: `trial_rule.py`, `asymmetry.py`, `experiment`'s `--without`, `--no-label`, `--candidate`** |
| §7 The speed plan | READY | | | |
| §8 Defects | READY | | | |

The clean room may start from the whole spec: every part is final, and §6's tool runs on FreeSurfer itself and on
the candidate. Relay 37's changes are in bold above (its column): the whole-trial rule the user chose on the
evening of 2026-12-17, designed with its numbers from §6.4's band (`trial_rule.py`; it applies once the orchestrator
has checked its pass chance and power), and the answers to the clean room's items 226 to 230. Earlier relays'
changes: this file's history.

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
3. Fewer than three names left: the help text (§2.8, verbatim) on standard output, status 1. The help letters of
   §2.4 print the same text.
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
by default the messages up to there and `mri_ca_register: option <argument> needs more arguments`
(standard error, status 1); `reproduce`: status 139 and nothing printed (what the options had said was still waiting; relay 58, the second chain's 489). A missing name the option only keeps (FreeSurfer goes on: it prints the name as
`(null)`, **(observed)**: `-mask` alone prints `using MR volume (null) to mask input volume...`, then the help,
status 1; `-L a.m3z` prints `reading previously computed atlas xform a.m3z and applying inverse registration
(null)`, then the help): **by default the same message** `mri_ca_register: option <argument> needs more arguments`,
status 1, after the messages up to there (rule B, as for numbers and files; relay 34, from track A's relay 70: the
replica's default); under `reproduce`, FreeSurfer's `(null)` and what follows (deterministic). Numbers are read as C's `atof` and `atoi` read them (no error: text that is no number
gives 0). Later options override earlier ones (`-regularize 0.2 -align-after` leaves 0.5, **(observed)**).

### 2.3 The long options

Each prints its line (standard output) when it is read. Numbers in messages as the format says.

| Name(s) | Arguments | Message | Effect |
|---|---|---|---|
| `DIST`, `DISTANCE` | `d` | `l_dist = %2.2f` | the distance term's weight (§4.4; 0 by default) |
| `GSMOOTH` | `σ` | `smoothing atlas with a Gaussian with sigma = %2.2f mm` | the atlas's classes smoothed with σ (`specs/mri_ca_label.md` §5.20) |
| `REGULARIZE` | `r` | `regularizing variance to be sigma+%2.1fC(noise)` | the covariance regularisation's weight (§4.2 step 4; 0, the default, or below: no regularisation and no `average std` line) |
| `TWM` | file | `specifying temporal white matter using control points in <file>` | temporal-lobe white-matter control points (§2.4's note) |
| `MAX_GRAD` | `g` | `limiting max grad to be %2.2f (scaling gradients that exceed this norm)` | **the gradient's length limit** (§4.7 step 5; default 0.3; relay 31: an earlier version of this row said "no effect", which was wrong) |
| `LH` | | `removing right hemisphere labels` | the right hemisphere's labels removed from the atlas (§4.11) |
| `RH` | | `removing left hemisphere labels` | the left hemisphere's labels removed from the atlas, and a diagnostic line (§4.11) |
| `FROM_ATLAS` | | `morphing diagnostics from atlas` | diagnostic snapshots only |
| `write_grad` | | `writing gradients each iteration` | diagnostic files only (and the log file) |
| `NOCEREBELLUM` | | `removing cerebellum from atlas` | the labels Brain-Stem (16), Left/Right-Cerebellum-Cortex (8, 47) and -White-Matter (7, 46) removed from the atlas (§4.11) |
| `write_gca` | file | `writing gca to file name <file>` | the renormalised atlas written there after the renormalisation, with `-align-after` only (§4.11) |
| `MIN_AVGS` | `n` | `setting min # of averages to %d` | the schedule stops below `n` averages (§4.5) |
| `REGULARIZE_MEAN` | `m` | `regularizing means to be %2.2f u(global) + %2.2f u(r)` (`m`, `1 - m`) | the mean regularisation's weight (§4.2 step 6; 0, the default, or below: none) |
| `scale_smoothness` | `k` | `%sscaling smooothness coefficient (default=1), and setting npasses=%d` (`""` or `"not "`, then 2) | two passes per registration; `k` 0: no scaling of the smoothness weight by the averages (§4.11) |
| `NOBRIGHT` | | `removing bright non-brain structures...` | bright non-brain voxels removed from the input before the registration |
| `bigventricles` | | `handling expanded ventricles...` | the ventricles' registration before the main one (§4.14) |
| `nobigventricles` | | `not handling expanded ventricles...` | the default |
| `uncompress` | | `parms.uncompress=1...` | squeezed nodes relieved during the descent (§4.12) |
| `secondpassrenorm` | | `performing 2nd-pass renormalization...` | a second renormalisation pass (with `-align`) |
| `RENORM_MAP`, `RENORMALIZE_MAP` | | `renormalizing GCA to MAP estimate of means` | the atlas's means renormalised before the registration |
| `read_lta` | | `reading LTA from <base-name>.lta` | the structures' transforms read from `<base>_array.lta` (with `-align`) |
| `SMOOTH`, `SMOOTHNESS` | `w` | `l_smoothness = %2.2f` | the smoothness weight (default 2) |
| `SAMPLES` | file | `writing control points to <file>...` | stored; nothing written in 8.2.0 |
| `SMALL`, `NSMALL` | `n` | `allowing %d small steps before terminating integration` | §4.6's small-step count (default 1) |
| `FIXED` | | `using fixed time-step integration` | §4.6, fixed steps only |
| `OPTIMAL` | | `using optimal time-step integration` | §4.6, searched steps only |
| `NONEG` | `n` | `%s allowing temporary folds during numerical minimization` (`not` when `n` > 0, else empty) | the folding rule (§4.6; default 1; `n` below 0: folds allowed and never unfolded, §5's `neg=yes+`) |
| `NEG` | `i` | `%s allowing temporary folds during numerical minimization (%d)` (`not` when the rule becomes 1) | the folding rule: `i` 0 gives 1, 1 gives 0, others themselves |
| `ISIZE`, `IMAGE_SIZE` | `n` | `setting diagnostic image size to %d` | diagnostic images only |
| `WM` | | `registering white matter in initial pass...` | a first registration on the white-matter labels only |
| `TL` | file | `reading temporal lobe atlas from <file>...` | a first registration with a temporal-lobe atlas |
| `RELABEL` | `r` | `%srelabeling nodes with MAP estimates` (`""` or `"not "`) | relabelling during the descent (§4.5) |
| `RELABEL_AVGS` | `n` | `relabeling nodes with MAP estimates at avgs=%d` | the averages from which nodes are relabelled (default -1: never) |
| `RESET_AVGS` | `n` | `resetting metric properties at avgs=%d` | the averages at which the original positions are reset (default 0, §4.5; the original volumes of §4.4's barrier are never reset, relay 32) |
| `RESET` | | `resetting metric properties...` | the original positions reset to the current ones before registration 1 and before the last registration (the original volumes stay, §4.4; §4.11) |
| `VF` | file | `writing vector field to <file>...` | the displacements written as text after the last registration (§3.7, §4.11; FS-280) |
| `INSERT` | `label intensity x y z whalf` | `inserting label %d (%s) at (%d, %d, %d) with intensity = %d, in %d voxel nbhd` (the label's name, §3.8) | a label inserted into the atlas; more than 20: `mri_ca_register: too many insertions (%d) specified` (status 1 after the error text, `ERROR_NOMEMORY`) |
| `MASK` | file | `using MR volume <file> to mask input volume...` | §3.2's mask |
| `THREADS` | `n` | (none) | the OpenMP thread count |
| `RUSAGE` | file | (none) | nothing written in 8.2.0 |
| `T2MASK` | file `t` | `using T2 volume <file> thresholded at %f to mask input volume...` | non-brain voxels removed with a T2 volume |
| `AMASK` | aseg file `t` | `using aparc+aseg vol <aseg> and T2 volume <file> thresholded at %f to mask input volume...` | the same with an aparc+aseg volume |
| `DIAG` | file | `opening diag file <file> for writing` (a file that cannot be made: `mri_ca_register: could not open diag file <file> for writing`, status 1 after the error text) | the file is made and left empty |
| `TR` | `t` | `using TR=%2.1f msec` | the inputs' TR |
| `TE` | `t` | `using TE=%2.1f msec` | the inputs' TE |
| `ALPHA` | degrees | `using alpha=%2.0f degrees` | the inputs' flip angle (with `TR` and `TE`: used only by a FLASH or parameter atlas, never recon-all's; **FS-1411**: FreeSurfer's model there keeps the files' values, a clean room uses the given ones, as `mri_ca_normalize` does) |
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
| `read_intensities`, `ri` | file | `reading intensity scaling from <file>...` | label scales and offsets read from §3.6's file (up to 100 such files; their mean is applied to the atlas before registration 1: §4.11; FS-1483) |
| `DEBUG_VOXEL` | `x y z` | `debugging voxel (%d, %d, %d)` | diagnostic lines about that voxel, and `mapping by transform (...) --> (...) for rgb writing` |
| `norm` | file | `intensity normalizing and writing to <file>...` | stored; nothing written in 8.2.0 |
| `avgs` | `n` | `applying mean filter %d times to conditional densities...` (standard error) | stored; no effect in 8.2.0 |
| `cross-sequence`, `cross_sequence` | | `registering sequences, equivalent to:` then `\t-renormalize`, `\t-avgs 2`, `\t-regularize 0.500` | regularisation 0.5 and the MAP renormalisation |
| `align-cross-sequence`, `align`, `align-after` | | `renormalizing sequences with structure alignment, equivalent to:` then `\t-renormalize`, `\t-regularize_mean 0.500`, `\t-regularize 0.500` | regularisation 0.5 of the covariances and of the means; the compression-ratio threshold 1e-6; `align` and `align-cross-sequence` renormalise by structure alignment *before* the registration (with re-initialisation), `align-after` *after* its first registration (§4.5, recon-all's) |
| `no-re-init`, `no-reinit`, `no_re_init` | | (none) | no new linear start after `-align`'s renormalisation (§4.13) |
| `cross-sequence-new`, `cross_sequence_new` | | as `cross-sequence` | the renormalisation by tissue class |
| `area` | `w` | `using l_area=%2.3f` | the area term's weight |
| `rthresh` | `r` | `using compression ratio threshold = %2.3f...` | the compression-ratio threshold |
| `invert-and-save` | in out | §2.5 | §2.5 |
| `histo-norm` | | `using prior subject histograms for initial GCA renormalization` | the atlas renormalised with histograms before the registration |
| `threads` | `n` | (none) | the thread count (§1), read as C's `sscanf` `%d` reads a number (nothing read: unchanged); the start line (§2.1 step 5) and the last line (§5 item 6) report it. The threads never change the result (§6.4) |
| `rusage` | file | (none) | stored; nothing written in 8.2.0 |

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
| `B` | `σ` | `blurring input image with sigma=%2.3f` | the input blurred with σ once, after the mask, before the registration (§4.11) |
| `V` | `n` | (none) | FreeSurfer's diagnostic index (a black-box run must never set it above 0: it prints FreeSurfer's licence) |
| `S` | `σ` | `using sigma=%2.3f as upper bound on blurring.` | the first blurring of each level (default 2, §4.5) |
| `N` | `n` | `niterations = %d` | the steps per level (default 500) |
| `W` | `n` | `write iterations = %d` | diagnostic snapshots every `n` steps and the log file |
| `P` | `f` | `using top %2.1f%% wm points as control points....` (`100 f`) | stored; no effect in 8.2.0 |
| `M` | `m` | `momentum = %2.2f` | the momentum (default 0.9) |

The methods of the options no recorded call uses stand in §4.11 to §4.15. Diagnostic options (`-FROM_ATLAS`, `-write_grad`, `-W`, `-ISIZE`, `-DEBUG_NODE`,
`-DEBUG_VOXEL`, `-SNAPSHOTS`) may print their parsing message and otherwise be ignored (FREE): they write only
diagnostic files.
**Methods stated since**: `-uncompress` §4.12, `-align`'s new linear start §4.13, `-bigventricles` §4.14. **Elsewhere** (the same functions; their place among this program's steps is not stated yet): `-GSMOOTH` (`specs/mri_ca_label.md` §5.20), `-RENORM_MAP` and `-cross-sequence(-new)` (§5.17 there), `-histo-norm` (§5.19), `-align` with an affine (§4.9a here),
`-FLASH`, `-FLASH_PARMS`, `-EXAMPLE`, `-RENORM` (`specs/mri_em_register.md` §2, §2a), `-INSERT` (its §3), `-T2MASK`/`-AMASK` (`specs/freesurfer-filter.md` §37).

### 2.5 `-invert-and-save <morph> <inverse>` (v8's use)

Handled while the options are read: prints `Loading gcam`, reads the morph (§3.5's layout, `.m3z`, or a warp volume
`specs/freesurfer-io.md` reads, with the reader's own lines); unreadable: status 1. `Computing inverse of GCAM`, the
inverse of §4.10 on the grid of the morph's image geometry (its status is always 0). `Filling inverse of GCAM`,
`Allocating inv_gcam...(<w>, <h>, <d>)` (the image's extents) and the inverse morph of §4.10's last paragraph. `Saving
inverse to <inverse>`, written as `specs/freesurfer-io.md` §145 writes a morph (`.m3z`: gzip; `.mgz`/`.nii`: a warp
volume); the program ends with the writer's status (0 on success; its error code otherwise). Options after it are not
read. v8's recon-all runs it inside `fs-synthmorph-reg` (not recorded as a step of its own).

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

### 2.8 The help text (**observed**)

The help (§2.1 step 3, the letters `?`, `H`, `U` of §2.4) prints this text on standard output, then the program ends with status 1. It is FreeSurfer's own help text for the program (its distributed `mri_ca_register` help, as FreeSurfer renders it), reproduced here so that the clean room prints the original's text; §6.6's cases compare it. It is 130 lines, 1,930 bytes, each line ending with a newline (`\n`); its SHA-256 is `b8dbd19efc82b5a5765631caca55dbb8332ea6427d681e7aae8f32f5b8f7f518`. Written below one line per line, with two conventions: `\t` stands for one tab character (the text holds no backslash), and `␣` at the end of a line for one space (five lines end with a space; no line ends with two). The last line is empty. The text is printed as it is, whatever options it names (its option list is not the program's: §2.3 and §2.4 are).

```text
\t\t\t\tHelp

NAME
\tmri_ca_register

SYNOPSIS
\tmri_ca_register <invol> <template> <outvol>

DESCRIPTION
\tThis generates a multi-dimensional talairach transform from a gca file
\tand talairach.lta file

POSITIONAL ARGUMENTS
\tinvol
\t\tinput volume

\ttemplate
\t\ttemplate in gca format

\toutvol
\t\toutput volume in m3d format

REQUIRED FLAGGED ARGUMENTS
\t**********************************************************************
\t********************

OPTIONAL FLAGGED ARGUMENTS
\t-tol
\t\tdefines convergence of registration

\t-mask
\t\tspecifies volume to use as a mask

\t-T
\t\ttransform in lta format

\t-level
\t\tdefines how many surrounding voxels will be used in␣
\t\tinterpolations, default is 6

\t-ri
\t\tallows reading of multiple intensity normalization

\t-align

\t-invert-and-save gcamfile invgcamfile

\t-dist distance

\t-regularize regularize

\t-regularize-mean regularizemean

\t-scale_smoothness smoothness

\t-nobright␣

\t-renormalize_map

\t-renormalize intensity_file

\t-read_lta␣

\t-smoothness smoothness

\t-samples samples

\t-nsmall nsmall

\t-fixed

\t-optimal

\t-noneg noneg

\t-wm

\t-min_avgs <n>

\t-tl

\t-relabel relable

\t-relabel_avgs relable_avgs

\t-reset_avgs reset_avgs

\t-vf vf_fname

\t-diag diagfname

\t-tr tr

\t-te te

\t-example T1 seg

\t-<no>bigventricles

\t-uncompress

\t-secondpassrenorm

\t-threads nompthreads

OUTPUTS
\toutvol
\t\tmultidimensional transform in m3d format

EXAMPLE 1
\tmri_ca_register -levels 6 -mask subject1/mri/brain -T subject1/mri/
\ttransforms/talairach_one.lta subject1/mri/norm_one.mgh single_one.gca␣
\tsubject1/mri/transforms/talairach_one.m3d␣

EXAMPLE 2
\tmri_ca_register -tol 1 -mask subject1/mri/brain -T subject1/mri/
\ttransforms/talairach_multi.lta subject1/mri/norm_multi.mgh multi_
\tone.gca subject1/mri/transforms/talairach_multi.m3d

BUGS
\tNone

REPORTING
\tReport bugs to <freesurfer@nmr.mgh.harvard.edu>

SEE ALSO
\t**********************************************************************
\t******


```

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

The layout as read (big-endian; a name holding `.gcz` anywhere is a gzip file, as `specs/freesurfer-io.md` §132 reads it): `specs/freesurfer-io.md` §132 items 2 to 7 give it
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
(`floor(s_p · p / s_n)` per axis).

**The prior of a label at a prior point (MUST; relay 29, the clean room's item 195).** Wherever this spec weighs
classes or labels by "the prior of a label at a point" (§4.2 step 6, §4.8's regional classifier, §4.9 steps 3.3 and
11), the prior is `specs/freesurfer-io.md` §132 item 6's rule, never 0:

- a label stored at the prior point: its stored prior, except that a stored prior within `1e-15` of 0 (as a
  `double`) counts as `1e-10`;
- a label the point has not stored: `0.1 / t` (single precision), `t` the point's training count (§3.3's per-point
  count) when it is above 0; `1e-10` when it is 0 or below;
- a node-grid point's own prior point is `(int)((double) n · s_n / s_p)` per axis, never checked against the prior
  grid: one outside it is FS-757's case (`specs/freesurfer-io.md` §132 item 6; not with recon-all's atlas, whose
  grids divide evenly).

(**observed**, the clean room's relay 27 on ds000005-sub-01: with this rule its first `init RMS` is FreeSurfer's,
0.777579, and all 44 `gca peak` lines of §4.9 equal FreeSurfer's to the printed digits; with 0 for an absent label,
0.777591, 42 of the peaks' shares differed and label 80's peak stood at 45 instead of 60.) The label assignment of
§4.3 and the structures of §4.9 step 3.1 use the stored priors themselves (the largest stored prior), not this rule.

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
`saving intensity scales to <file>`; `<base>` the output morph's name without its folder and extension). One line
per *computed* label (§4.9 steps 3 to 8), in ascending label order: `%d %s %2.2f %2.1f %2.0f` and a newline (the
label, its name (§3.8), its scale, its offset, its peak `P`);
recorded: `2 Left_Cerebral_White_Matter 1.04 0.0 107`, `1 Left_Cerebral_Exterior 0.68 0.0  0` (`%2.0f` of 0). With
recon-all's atlas the labels are those of the three classes of §4.9 step 8 plus 28 and 60 when computed (**observed**:
47 lines on ds000005-sub-01: 1-5, 7-18, 24, 26, 28, 40-44, 46-54, 58, 60, 72, 75-82, 186, 187). recon-all's
`mri_ca_label -align` does not read it; `-ri` reads files of this form.

### 3.7 `-VF <file>`

Text, one line per node (x outermost, then y, then z; every node): `%f %f %f %f`: the current position minus the
original position (the start of the last level, §3.5), and the node's own class's first-frame mean (0 without a
class). When and what exactly: §4.11.

### 3.8 The label names (MUST; relay 29, the clean room's item 197)

Every line of this program that prints a label's name (§3.6's file, §4.9's lines, `-INSERT`'s message) prints the name FreeSurfer's CMA list gives the label number (an underscore spelling, not the colour table's hyphens). A label the list does not hold prints the **empty** name (so `%s` prints nothing: `9  1.00 0.0 ...` in §3.6's file; **observed**: labels 9, 48, 75, 76, 186 and 187 print empty names in the recorded outputs). The list (329 labels; as text, one `<label> <name>` line per label in ascending order, each ending with a newline, its SHA-256 is `ffed62ff9137e30150f1b6801a4169fac0bc76ccad76418ace43684f8a12a191`):

Below 1000, apart from 500 to 508 and 550 to 558 (below):

| Label | Name | Label | Name | Label | Name | Label | Name |
|---|---|---|---|---|---|---|---|
| 0 | `Unknown` | 1 | `Left_Cerebral_Exterior` | 2 | `Left_Cerebral_White_Matter` | 3 | `Left_Cerebral_Cortex` |
| 4 | `Left_Lateral_Ventricle` | 5 | `Left_Inf_Lat_Vent` | 6 | `Left_Cerebellum_Exterior` | 7 | `Left_Cerebellum_White_Matter` |
| 8 | `Left_Cerebellum_Cortex` | 10 | `Left_Thalamus` | 11 | `Left_Caudate` | 12 | `Left_Putamen` |
| 13 | `Left_Pallidum` | 14 | `Third_Ventricle` | 15 | `Fourth_Ventricle` | 16 | `Brain_Stem` |
| 17 | `Left_Hippocampus` | 18 | `Left_Amygdala` | 19 | `Left_Insula` | 20 | `Left_Operculum` |
| 21 | `Line_1` | 22 | `Line_2` | 23 | `Line_3` | 24 | `CSF` |
| 25 | `Left_Lesion` | 26 | `Left_Accumbens_area` | 27 | `Left_Substancia_Nigra` | 28 | `Left_VentralDC` |
| 29 | `Left_undetermined` | 30 | `Left_vessel` | 31 | `Left_choroid_plexus` | 32 | `Left_F3orb` |
| 33 | `Left_lOg` | 34 | `Left_aOg` | 35 | `Left_mOg` | 36 | `Left_pOg` |
| 37 | `Left_Stellate` | 38 | `Left_Porg` | 39 | `Left_Aorg` | 40 | `Right_Cerebral_Exterior` |
| 41 | `Right_Cerebral_White_Matter` | 42 | `Right_Cerebral_Cortex` | 43 | `Right_Lateral_Ventricle` | 44 | `Right_Inf_Lat_Vent` |
| 45 | `Right_Cerebellum_Exterior` | 46 | `Right_Cerebellum_White_Matter` | 47 | `Right_Cerebellum_Cortex` | 49 | `Right_Thalamus` |
| 50 | `Right_Caudate` | 51 | `Right_Putamen` | 52 | `Right_Pallidum` | 53 | `Right_Hippocampus` |
| 54 | `Right_Amygdala` | 55 | `Right_Insula` | 56 | `Right_Operculum` | 57 | `Right_Lesion` |
| 58 | `Right_Accumbens_area` | 59 | `Right_Substancia_Nigra` | 60 | `Right_VentralDC` | 61 | `Right_undetermined` |
| 62 | `Right_vessel` | 63 | `Right_choroid_plexus` | 64 | `Right_F3orb` | 65 | `Right_lOg` |
| 66 | `Right_aOg` | 67 | `Right_mOg` | 68 | `Right_pOg` | 69 | `Right_Stellate` |
| 70 | `Right_Porg` | 71 | `Right_Aorg` | 72 | `Fifth_Ventricle` | 73 | `Left_Interior` |
| 74 | `Right_Interior` | 77 | `WM_hypointensities` | 78 | `Left_WM_hypointensities` | 79 | `Right_WM_hypointensities` |
| 80 | `non_WM_hypointensities` | 81 | `Left_non_WM_hypointensities` | 82 | `Right_non_WM_hypointensities` | 85 | `Optic_Chiasm` |
| 87 | `Left_future_WMSA` | 88 | `Right_future_WMSA` | 96 | `Left_Amygdala_Anterior` | 97 | `Right_Amygdala_Anterior` |
| 98 | `Dura` | 118 | `Epidermis` | 119 | `Conn_Tissue` | 120 | `SC-Fat/Muscle` |
| 121 | `Cranium` | 122 | `CSF_SA` | 123 | `Muscle` | 124 | `Ear` |
| 125 | `Fatty_Tissue` | 126 | `Spinal_Cord` | 127 | `Soft_Tissue` | 128 | `Nerve` |
| 129 | `Bone` | 130 | `Air` | 131 | `Orbit` | 132 | `Tongue` |
| 133 | `Nasal_Structures` | 134 | `Globe` | 135 | `Teeth` | 189 | `Fat` |
| 190 | `Bright Unknown` | 191 | `Dark Unknown` | 192 | `Corpus_Callosum` | 201 | `alveus` |
| 202 | `perforant_pathway` | 203 | `parasubiculum` | 204 | `presubiculum` | 205 | `subiculum` |
| 206 | `CA1` | 207 | `CA2` | 208 | `CA3` | 209 | `CA4` |
| 210 | `GC_DG` | 211 | `HATA` | 212 | `fimbria` | 213 | `lateral_ventricle` |
| 214 | `molecular_layer_HP` | 215 | `hippocampal_fissure` | 216 | `entorhinal_cortex` | 217 | `molecular_layer_subiculum` |
| 218 | `Amygdala` | 219 | `Cerebral_White_Matter` | 220 | `Cerebral_Cortex` | 221 | `Inf_Lat_Vent` |
| 250 | `Fornix` | 251 | `CC_Posterior` | 252 | `CC_Mid_Posterior` | 253 | `CC_Central` |
| 254 | `CC_Mid_Anterior` | 255 | `CC_Anterior` | 400 | `BA17` | 401 | `BA18` |
| 402 | `BA44` | 403 | `BA45` | 404 | `BA4a` | 405 | `BA4p` |
| 406 | `BA6` | 407 | `BA2` | 408 | `BAun1` | 409 | `BAun2` |
| 600 | `Tumor` | 601 | `Cbm_Left_I_IV` | 602 | `Cbm_Right_I_IV` | 603 | `Cbm_Left_V` |
| 604 | `Cbm_Right_V` | 605 | `Cbm_Left_VI` | 606 | `Cbm_Vermis_VI` | 607 | `Cbm_Right_VI` |
| 608 | `Cbm_Left_CrusI` | 609 | `Cbm_Vermis_CrusI` | 610 | `Cbm_Right_CrusI` | 611 | `Cbm_Left_CrusII` |
| 612 | `Cbm_Vermis_CrusII` | 613 | `Cbm_Right_CrusII` | 614 | `Cbm_Left_VIIb` | 615 | `Cbm_Vermis_VIIb` |
| 616 | `Cbm_Right_VIIb` | 617 | `Cbm_Left_VIIIa` | 618 | `Cbm_Vermis_VIIIa` | 619 | `Cbm_Right_VIIIa` |
| 620 | `Cbm_Left_VIIIb` | 621 | `Cbm_Vermis_VIIIb` | 622 | `Cbm_Right_VIIIb` | 623 | `Cbm_Left_IX` |
| 624 | `Cbm_Vermis_IX` | 625 | `Cbm_Right_IX` | 626 | `Cbm_Left_X` | 627 | `Cbm_Vermis_X` |
| 628 | `Cbm_Right_X` | 999 | `SUSPICIOUS` |  |  |  |  |

From 500 and 550: `500 + k` is `right_<s_k>` and `550 + k` is `left_<s_k>`, `k` = 0 to 8, with `s_k`: 0 `CA2_3`, 1 `alveus`, 2 `CA1`, 3 `fimbria`, 4 `presubiculum`, 5 `hippocampal_fissure`, 6 `CA4_DG`, 7 `subiculum`, 8 `fornix`.

From 1000 and 2000: `1000 + k` is `ctx_lh_<c_k>` and `2000 + k` is `ctx_rh_<c_k>`, `k` = 0 to 35, with `c_k`: 0 `unknown`, 1 `bankssts`, 2 `caudalanteriorcingulate`, 3 `caudalmiddlefrontal`, 4 `corpuscallosum`, 5 `cuneus`, 6 `entorhinal`, 7 `fusiform`, 8 `inferiorparietal`, 9 `inferiortemporal`, 10 `isthmuscingulate`, 11 `lateraloccipital`, 12 `lateralorbitofrontal`, 13 `lingual`, 14 `medialorbitofrontal`, 15 `middletemporal`, 16 `parahippocampal`, 17 `paracentral`, 18 `parsopercularis`, 19 `parsorbitalis`, 20 `parstriangularis`, 21 `pericalcarine`, 22 `postcentral`, 23 `posteriorcingulate`, 24 `precentral`, 25 `precuneus`, 26 `rostralanteriorcingulate`, 27 `rostralmiddlefrontal`, 28 `superiorfrontal`, 29 `superiorparietal`, 30 `superiortemporal`, 31 `supramarginal`, 32 `frontalpole`, 33 `temporalpole`, 34 `transversetemporal`, 35 `insula`.

From 5100: 5100 `Corpus Callosum Forceps Major`, 5101 `Corpus Callosum Forceps Minor`, 5102 `Corpus Callosum - Body`, 5103 `Corpus Callosum - Body - Central`, 5104 `Corpus Callosum - Body - Prefrontal`, 5105 `Corpus Callosum - Body - Premotor`, 5106 `Corpus Callosum - Body - Parietal`, 5107 `Corpus Callosum - Body - Temporal`, 5108 `Corpus Callosum - Genu`, 5109 `Corpus Callosum - Rostrum`, 5110 `Corpus Callosum - Splenium`, 5111 `Anterior Commissure`, 5112 `Middle Cerebellar Peduncle`.

From 5200 and 5300: `5200 + k` is `Left <t_k>` and `5300 + k` is `Right <t_k>`, `k` = 0 to 25, with `t_k`: 0 `Anterior Thalamic Radiation`, 1 `Cingulum - Angular Bundle`, 2 `Cingulum - Cingulate Gyrus`, 3 `Corticospinal Tract`, 4 `Inferior Longitudinal Fasciculus`, 5 `Superior Longitudinal Fasciculus - Parietal`, 6 `Superior Longitudinal Fasciculus - Temporal`, 7 `Uncinate Fasciculus`, 8 `Cingulum Bundle`, 9 `Superior Longitudinal Fasciculus`, 10 `Arcuate Fasciculus`, 11 `Inferior Fronto-Occipital Fasciculus  `, 12 `Fornix`, 13 `Frontal Aslant Tract`, 14 `Optic Radiation`, 15 `Middle Longitudinal Fasciculus`, 16 `Superior Longitudinal Fasciculus - I`, 17 `Superior Longitudinal Fasciculus - II`, 18 `Superior Longitudinal Fasciculus - III`, 19 `Arcuate Fasciculus - Dorsal`, 20 `Arcuate Fasciculus - Ventral`, 21 `Acoustic Radiation`, 22 `Cingulum Bundle - Dorsal`, 23 `Cingulum Bundle - Ventral`, 24 `Extreme Capsule`, 25 `Uncinate Fasciculus`
 (`t_11` ends with **two spaces**, so 5211 and 5311 do too; 5207 and 5225, 5307 and 5325 share their names).

No other label has a name here (labels such as 9, 48, 75, 76 and 193 to 200 have names in FreeSurfer's colour table, `FreeSurferColorLUT.txt`, but not in this list; 186 and 187 in neither).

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
4. **Covariance regularisation** (`-REGULARIZE r`, `r` 0.5 with `-align-after`), **only when `r` is above 0**
   (relay 29, the clean room's item 201: without `-REGULARIZE` and `-align-after` `r` is 0, and with 0 or below this
   step does nothing and prints nothing): the mean of the diagonal variances over the classes "with enough data" (a
   class with no training samples and a covariance determinant above 1, or with `ntraining · ninputs > 2.5 ·
   (ninputs (ninputs + 1) / 2 + ninputs)`), one mean per input `i` (from 0), is printed as `average std[<i>] =
   %2.1f` (its square root), one line per input, and each class's covariance becomes `(1 - r) · Σ + r ·
   diag(mean)`. When no class has enough data no line is printed and the means are 0 (each covariance becomes `(1 -
   r) · Σ`). With step 3 every variance stays 25: recon-all prints `average std[0] = 5.0` (**observed**).
5. The morph's nodes are made (§4.3).
6. **Mean regularisation** (`-REGULARIZE_MEAN m`, `m` 0.5 with `-align-after`), **only when `m` is above 0**: for
   each label, its global mean is the prior-weighted mean of its classes' means over the node grid (each class
   weighted by its label's prior at the node-grid point's own prior point, §3.3's rule: never 0, so every class
   counts, a label the point has not seen with `0.1 / t` or `1e-10`; a label whose weights sum to less than
   `FLT_EPSILON` (2⁻²³) in magnitude is not divided: its "global mean" is the weighted sum itself, near 0); then each
   class of a label above 0 gets the mean `m · global + (1 - m) · own`. Each product prior x mean in single precision, the sums and the division in
   double (MUST for bit-equal output, **observed**: every other mix changes 7,000 to 50,000 means' last bits; MUST the undivided case).

### 4.3 The initial morph (MUST)

- The nodes are the prior grid's points `p = (i, j, k)`, `0 ≤ i < W_p` (and so on). Each node's original and current
  position is `L⁻¹ · (atlas voxel of p)` (§3.3, §3.4): the affine's placement.
- Every node starts valid, the border nodes included (their gradient is their inner neighbour's, §4.7, so they move
  with it).
- **The labels** (MUST), computed right after the nodes are made and again at the start of each registration and
  before registration 4: each node's label is its prior point's label of largest prior (ties: the later label in the
  stored order wins; a label of prior 0 can win); a prior point with no labels gives label 0 (Unknown) with prior 1.
  Its **class** is that label's class at the node-grid point `c` holding the prior point (§3.3); when `c` has none
  (and always for a prior point with no labels), the class of that label found by the **nearest-class search**
  around `c`, below; none found: no class. Position-invalid nodes keep their label and class.
  **The nearest-class search** (MUST; the scan order decides ties): cubes of half-width `w` = 1, 3, 5, ... around
  `c` (each clipped to the node grid; `w` stops growing once it exceeds the grid's largest extent); within a cube the
  points in order x, then y, then z (each ascending; z innermost), skipping those whose Euclidean distance to `c` is
  below `w − 2`; a class of the label with at least one training sample (§3.3's count) is a candidate; the first
  candidate at a distance strictly below the best so far becomes the best, and a candidate at distance exactly 1
  ends the search at once. The first cube that holds a candidate gives the answer (its best, which need not be the
  nearest overall: a cube's corner can beat a nearer point just outside it). When no cube holds one, every
  node-grid point is scanned (x, y, z ascending) for the candidate of smallest distance (strictly smaller wins),
  stopping once a distance of 1 or less is reached. Each computation prints `label assignment complete, <n> changed (%2.2f%%)` on **standard
  error**: `<n>` the nodes whose label changed, the percentage of all nodes (`100 n / (W_p H_p D_p)`). Relabelling by
  the input's likelihood during the descent (`-RELABEL` with `-RELABEL_AVGS`) is not recon-all's.

### 4.4 The energies (MUST)

Sums over the valid nodes; `I` the input (one frame in recon-all's call), sampled trilinearly at continuous voxel
coordinates as `specs/freesurfer-volume.md` §18 samples (MUST: trilinear; positions outside the volume sample as that
section says).

- **Log-likelihood** `E_LL = Σ_p [ (I(φ(p)) − μ_p)ᵀ Σ_p⁻¹ (I(φ(p)) − μ_p) + log det Σ_p ]`, over the nodes with a
  class; a node without a class contributes `|I(φ(p))|² / 4` (a variance of 4). Left out: nodes of label 0 whose 26
  neighbours (clamped to the grid) all have label 0 too (exactly, relay 31: FreeSurfer treats the labels 0, 190, 191
  and 255 alike as "unknown" here and in §4.7 step 2: a node of one of them whose neighbours all have its own label
  is left out), and nodes marked to ignore the likelihood (the label nodes of §4.8, as the last gradient marked them; the zero nodes of option `-Z` are not used in recon-all's call, §4.5).
  The energy uses the input itself; the gradient uses the input blurred by the level's σ (§4.5).
- **Jacobian barrier** `E_J = Σ_p t · [ f(a₁(p) / a₁⁰(p)) + f(a₂(p) / a₂⁰(p)) ]` with `f(r) = log(1 + exp(−k r))`,
  `k` = `exp_k` (20 by default; `-K`), `t` the input's slice thickness (1 mm in recon-all's), where `a₁` and `a₂` are
  the node's two signed parallelepiped volumes (§4.4.1) and `a⁰` the **original volumes**: the same volumes at the
  nodes' positions when the morph is made (the affine's placement, §4.3), computed once and **never recomputed** in
  recon-all's call (MUST; relay 32, the clean room's item 210). The resets of §4.5 step 2 (and `-reset`, §2.3) change
  the original positions `φ⁰` (the smoothness term's reference, below, and the file's original positions, §3.5), not
  these volumes; no unfolding, fold descent, registration or relabelling changes them. So the barrier always measures
  a cell against its size under the affine: with the affine's placement every parallelepiped's original volume is the
  same number up to rounding (FREE: computed per node from the initial positions, as FreeSurfer does in single
  precision, or once from the affine). A term whose original volume is 0 is left out. Where `−k r > 200` FreeSurfer takes `f = 0` for `a₁` and `f = 200` for `a₂`
  (FS-272, below).
- **Smoothness** `E_S = Σ_p (1 / n_p) Σ_q |d(q) − d(p)|²`, `d(p) = φ(p) − φ⁰(p)` the displacement from the original
  position, `q` over the 26 neighbours of `p` with each index clamped to the grid (so a border node counts itself in
  place of a missing neighbour), position-invalid neighbours left out, `n_p` their count; a node with `n_p` = 0 adds
  nothing (MUST: this sum). FreeSurfer stores each displacement as a `float`, takes the neighbour differences in
  `float` and sums their squares in double, in strides of the node grid's x axis whose width depends on its thread
  count, so the energy's last bits change with the thread count (FS-1402; the recorded morphs do not: §1). FREE: the
  precision and the summation order (the last bits of the RMS).
- **Label** `E_L = Σ_p |δ_p|` over the nodes the label term marked (§4.8), `δ_p` the distance it found for `p`.
- **The likelihood's and the label energy's precision** (MUST for `reproduce`; relay 60, the second chain's 519): the node's place is held in double precision, but **each of its three coordinates is rounded to single precision before `I` is sampled there**, and the sample is stored in single precision. With one input `v = I - μ` and `v v / σ²` (a product, then a quotient) are single-precision numbers, `log σ²` is added in double; without a class `I² / 4` in single precision. The sum over the nodes is double. With several inputs the squared distance and the determinant are `specs/mri_ca_label.md` §4.14's items 1 and 2 (the *SVD inverse*, single-precision products); **the direction's `Σ⁻¹` (§4.7 step 2, and `-MAP`'s) is the plain inverse** (`specs/freesurfer-maths.md` §8.8), `e = Σ⁻¹ (μ - I)` and `Σ_i u_i e_i` §8.1's products, each limited `μ_i - I_i` a `float`, and `λ_LL` times each component of that sum is added to `g` in double and stored in single precision. **`E_L` is summed in single precision**, node by node (x outermost, z fastest). `-MAP`'s energy and direction, `-RELABEL`'s densities and the likelihood's direction (`e` of §4.7 step 2) sample `I` at the rounded place too; the blurred input's slope `u` is taken at the place in double.
  These are not last bits where steps are tiny: near rest a step moves a node by some 20 units of its coordinate's last place, so the energy falls by amounts that jump by 5 %, and §4.7's rule for small steps asks whether a step gained more than the one before. **(observed)** `-levels 2 -N 6 -FIXED -M 0 -mask m.mgh -TWM points.dat`, a head whose only voxels left are three points (106, 108 and 107): the samples are those of the rounded places on all 43 energies (exactly; not of the places in double), the energy of three steps in a row falls by 0.036774, 0.037689, 0.036652 (in double places it would fall by 0.037215, 0.037205, 0.037195: never more than before), and the level takes one step more; the same in two other levels, whatever the seventh digit of the affine.
- The weighted energies are summed; the **RMS** of the descent is `sqrt(E / (W_p H_p D_p))` (all nodes counted,
  valid or not: FREE how it is summed; MUST that the stopping rules of §4.6 see this quantity).

**4.4.1 The parallelepipeds.** For a node `p` with all three next neighbours (`p + e_x`, `p + e_y`, `p + e_z`) inside
the grid and valid: `a₁ = (v_y × v_z) · v_x` with `v_x = φ(p + e_x) − φ(p)` (and so on). For a node with all three
previous neighbours valid: `a₂` the same with `v_x = φ(p) − φ(p − e_x)`, `v_y = φ(p − e_y) − φ(p)`, `v_z = φ(p −
e_z) − φ(p)`. The node's **area** is the mean of those it has; a node with neither is area-invalid. A node is
**negative** when one of its volumes is 0 or below while its original one is above 0; `neg` counts them (exactly,
relay 30: the node is valid, neither area- nor position-invalid, one of the volumes it has is 0 or below, and its
original **area**, the mean of its original volumes, is above 0; with the affine's placement every volume of a node
has the same original value, so the two readings agree).

**Precision** (FREE; relay 30, from track A's port): FreeSurfer keeps the volumes in single precision. Each edge
vector's components are the differences of the positions rounded to single precision; the triple product is taken in
single precision (`v_x · (v_y × v_z)`, the dot product summed over `v_x`'s x, y, z components in that order); the
area is the single-precision mean; and **the ratio `a / a⁰` of the barrier (`E_J`) and of its gradient (§4.7 step 4)
is a single-precision quotient** (the stored volume over the stored original volume, rounded to single precision),
from which `f` and its derivative are evaluated in double (the gradient's factor `(k / a⁰) / (1 + exp(…))` stored in
single precision again). A clean room may compute all of it in double: §6.4's band is far wider than these last
bits.

**FS-272**: in `E_J`, a node with `−k a₁/a₁⁰ > 200` (a parallelepiped inverted to −10 times its original volume)
adds nothing for `a₁` but 200 for `a₂` (the barrier's value there is about `−k a / a⁰`, so FreeSurfer under-weights
such inversions). **Measured** (relay 28, `compare.py band`'s folds): the final morphs of FreeSurfer's runs (the
recorded ones and the perturbed realisations on ds000005-sub-01, ds000228-sub-pixar008 and ds005003-sub-RS001) have
no negative node, and their smallest volume ratio against the file's original positions is 0.013 to 0.31, so no
accepted state is near the range. The line search's trial positions can enter it in registrations 3 and 4 (folds
allowed in the search; candidates up to 25,600 times the base step), and a black-box run cannot see those. Rule D:
kept in both modes until the replica (track A) counts the trial states in that range on the recorded heads.

### 4.5 The schedule (MUST)

The program runs **four registrations** in recon-all's call (`-align-after`, `-nobigventricles`, the defaults); each
is the same procedure (below) with these settings:

| Registration | before it | tol | λ_S (base) | λ_L | folding rule | averages at the first level | messages before it |
|---|---|---|---|---|---|---|---|
| 1 | §4.2, §4.3 | 0.25 | 40 | 1 | no folds (1) | 256 | `Starting GCAMregister()` |
| 2 | the renormalisation (§4.9) | 0.05 | 2 | 1 | no folds | 256 | `noneg pre`, `Starting GCAMregister()` |
| 3 | | 0.25 | 2 | 1 | folds allowed (0) | 256 | `********************* ALLOWING NEGATIVE NODES IN DEFORMATION********************************`, `noneg post` |
| 4 | the labels recomputed (`Starting GCAMcomputeMaxPriorLabels()`, §4.3) | 0.25 | 2 | 0 | folds allowed | 256 | `Morphing with label term set to 0 *******************************` |

(the defaults tol 0.05 and λ_S 2, multiplied by 5 and 20 for the first registration; each registration starts from
the previous one's positions. The descent's base step `dt₀` is 0.05 in all four (`dt=5.00e-02` in every settings
line, **observed**); the program's step of 1e-6 from registration 3 on reaches only the fold descent of §4.7, whose
later searches start from 1e-6 in every registration anyway.)

**How the options set the four registrations** (MUST; relay 34, the clean room's item 214; `t` the `-tol` value,
default 0.05; `s` the `-SMOOTH` value, default 2; `n` the `-A` value, default 256; `r` the folding rule of `-NONEG`
or `-NEG`, default 1). Each registration starts from the settings the previous one left: a registration's own
changes during its levels (the averages divided by 4 per level, σ per sub-level, the level's `λ_S`, the base step)
are undone at its end, so the next one starts from the same values.

| Registration | runs when | tol | λ_S (base) | averages at the first level | folding rule | λ_L | base step |
|---|---|---|---|---|---|---|---|
| 1 | always | `5 t` with `-align-after`, else `t` | `20 s` with `-align-after`, else `s` | `n` | `r` | `-LABEL`'s (default 1) | `-DT`'s (default 0.05) |
| 2 (`noneg pre`) | `-align-after`, and `r` below 2 | registration 1's divided by 5 (`t`) | registration 1's divided by 20 (`s`) | `n` | `r` | as 1 | as 1 |
| 3 (`noneg post`) | as 2 | **0.25** | as 2 | **256** | **0** | as 1 | as 1; the fold descent's searches from 1e-6 |
| 4 (`Morphing with label term set to 0`) | `λ_L` above 0 | as the last one run | as the last one run | as the last one run | as the last one run | **0** | as the last one run |

So `-A n` sets registrations 1 and 2 only (**observed** by the clean room, relay 32: `avgs=<n>` in the first two
registrations' settings lines and `avgs=256` in the last two, for `n` = 0, 4, 16 and 64); `-tol` reaches
registrations 1 and 2 (and 4 only when 2 and 3 do not run); with `r` of 2 or more, registrations 2 and 3 are not
run, and registration 4 then keeps registration 1's `5 t`, `20 s`, `n` and `r`. **The renormalisation by structure
alignment (§4.9, and `-write_gca`'s file after it, §4.11) follows `-align-after` alone** (MUST; relay 35, the clean
room's item 223): with `r` of 2 or more it still runs after registration 1, then registration 4 follows directly.
**(Observed**, FreeSurfer's run with `-NONEG 2 -levels 1 -N 1` before recon-all's arguments on ds000005-sub-01's
recorded inputs (§6.8's `experiment`): registration 1 (`tol=2.50e-01`, `avgs=256`), `Starting
GCAmapRenormalizeWithAlignment() without scales` and its lines, no `noneg pre`, no `ALLOWING NEGATIVE NODES` line, no
`noneg post`, then `Morphing with label term set to 0 *******************************` and registration 4
(`tol=2.50e-01`, `avgs=256`); the clean room's candidate prints the same lines in the same order.**)** Without
`-align-after` (not recon-all's): registration 1 with `t` and `s`, no renormalisation, then registration 4. (The first table of this
section gives these values for recon-all's call.)

**One registration** (`npasses = 1, nlevels = 6`, `#pass# 1 of 1 ************************`, `enabling zero nodes`):

1. The labels at its start (§4.3); every node takes part in the likelihood (no zero nodes: `enabling zero nodes`).
2. **Levels** `ℓ` = 5, 4, 3, 2, 1, 0 (six by default, `-LEVELS`). The gradient's averages `a` start at 256 (`-A`) and
   are divided by 4 (integer division) after each level: 256, 64, 16, 4, 1, 0. (`-MIN_AVGS n`: when the divided number is below `n` no level follows, and the registration ends whole, its second pass too though `npasses = 2` was told: with 100 the 256 alone, with 64 256 and 64.) At the start of the level where `a`
   equals the reset averages (0 by default: the last), `resetting metric properties...`: the current positions become
   the original positions (`φ⁰ := φ`: the smoothness term's reference from then on, §4.4, and what the file holds as
   original positions, §3.5). **The original volumes `a⁰` of the barrier are not recomputed** (MUST; relay 32, the
   clean room's item 210; this spec said they were until relay 32): they stay the affine placement's (§4.4), in every
   registration, so a cell that registrations 1 and 2 compressed is still measured against its affine size in
   registrations 3 and 4. Then the level's
   smoothness weight `λ_S = λ_S(base) / (a + 1)` (`setting smoothness cost coefficient to %2.3f`: 0.156, 0.615,
   2.353, 8.000, 20.000, 40.000 for base 40; 0.008, 0.031, 0.118, 0.400, 1.000, 2.000 for base 2, **observed**).
3. Within a level, **sub-levels** of blur: σ starts at 2 (`-S`) and is divided by 4 after each, while it is at least
   0.4: σ = 2, then 0.5 (two sub-levels). **At most as many sub-levels as the schedule has levels** (MUST; relay 34,
   the clean room's item 215): the count of sub-levels is the smaller of the number of levels (`-LEVELS`, default 6)
   and the number of values σ, σ/4, σ/16, ... that are at least 0.4; so `-LEVELS 1` gives one sub-level (σ = 2 only)
   in every level, `-LEVELS 2` or more two, and `-S 8` with the default levels three (8, 2, 0.5). Each level starts
   again from `-S`'s σ. Each sub-level prints `\n#GCAMreg# pass 0 level1 <ℓ> level2 <0 or 1> tsec
   <seconds> sigma <σ>`, the weights line and the settings line (§5), `blurring input image with Gaussian with
   sigma=%2.3f...` (the input blurred with a Gaussian of σ voxels, `specs/freesurfer-filter.md` §9's kernel: MUST
   the σ; FREE the kernel's truncation within the band), then runs one descent (§4.6) and prints nothing more of its
   own. A σ below 1e-15 in magnitude (`-S 0`): no blur and no `blurring` line (the descent's blurred input is the
   input itself), and one sub-level (σ/4 is below 0.4).
   **The blurred input keeps the input's type** (MUST; relay 34, the clean room's item 213): it is
   `specs/freesurfer-filter.md` §9's Gaussian convolution of a volume into one of its own type, three one-dimensional
   passes (x, then y, then z), each storing its result in that type. For recon-all's input, bytes, **each pass rounds
   every value to the nearest integer and stores it as a byte**, so the blurred input is a byte volume: where the
   input changes by less than about half a unit per voxel after the blur, it is exactly constant over several voxels,
   and its gradient there is exactly 0 (§4.7 step 2: no likelihood direction at such nodes). A float input is blurred
   in single precision without rounding; a 16-bit signed or 32-bit integer input is rounded to the nearest integer
   as for bytes; a 16-bit unsigned input is not blurred at all (FS-1486).
4. The registration ends with `GCAMregister done in <minutes> min`.

### 4.6 The descent (MUST unless marked)

One descent on a fixed blur and averages `a`:

1. Momentum cleared. `GCAMRegisterLevel(): init RMS <rms>` (`%g`) with the RMS of §4.4 at the current positions.
2. Up to 500 steps (`-N`). Each step:
   1. the gradient of the energy (§4.7: each term's gradient on the blurred input, the label term's displacement,
      then each node's direction limited to length 0.3 and the whole smoothed by `a` averaging passes over the
      node grid);
   2. the **step size**: "both" integration (the default) alternates between a *searched* step (a line search for
      the step that most lowers the energy, around `dt = (√a + 1) · dt₀`, `dt₀` = 0.05: §4.7) and *momentum* steps
      of the last searched size; `-FIXED` uses only `(√a + 1) · dt₀`, `-OPTIMAL` only the search;
   3. the positions move by the step times the gradient plus the momentum (0.9) times the last move;
   4. **folds**: with the "no folds" rule (`-NONEG` 1, the default; exactly 1), a step that leaves negative nodes is
      retried from the saved positions without momentum (the same `dt`), then, while nodes stay negative, with `dt`
      halved, up to 51 halvings (still negative after the 51st: the saved positions kept); the halved `dt` is the
      step's size from then on (§4.7's end of a descent: a momentum step's size stays halved for the following
      momentum steps). Then, with a rule of 0 or above, negative nodes are unfolded locally (§4.7; its lines `iter
      <n>, gcam->neg = <n>` and `after <n> iterations, nbhd size=<n>, neg = <n>`); a fold that cannot be removed
      restores the saved positions (`---------- unfolding failed - restoring original position
      --------------------`). A rule below 0 neither retries nor unfolds; a rule above 1 unfolds but does not retry;
      the step search's own fold tests are those of §4.7;
   5. the RMS after the step, and its percentage change `c = 100 (rms_last − rms) / rms_last` (0 when `|rms_last| <
      FLT_EPSILON`, 2⁻²³).
3. **Stopping** (MUST): a step whose change is 0 or below is undone (the positions saved before its move restored,
   an unfolding's corrections after the move included: §4.7's "Taking a move back"); small steps
   switch the integration between searched and momentum steps, and the descent ends when neither kind makes progress
   (§4.7's last paragraph gives the exact rule, relay 29).

### 4.7 The gradient's terms, the step search and the unfolding

The descent's direction `g(p)` (a displacement per node; the positions move along `+g`) is built as follows. It is
the negative gradient of §4.4's energy for the smoothness and Jacobian terms, but **not** for the likelihood term,
whose direction is FreeSurfer's own (MUST: it decides where the registration goes).

1. **Label term** `λ_L · δ` (§4.8) first.
2. **Likelihood** (`λ_LL`), at each node with a class or without one, skipping the nodes §4.4's `E_LL` skips: `u` the
   unit vector of the blurred input's spatial gradient at `φ(p)` (central differences of trilinear samples of the
   blurred input, a neighbour past one of the volume's faces taken as 0, **as §4.5 step 3 stores it: bytes, rounded after each pass, for recon-all's input** (MUST; relay
   34, the clean room's item 213), `specs/freesurfer-volume.md` §27's gradient sampler; the gradient is divided by
   its length when that length is at least `FLT_EPSILON` (2⁻²³), and left as it is when shorter, so a gradient of
   exactly 0, where the blurred bytes are flat, adds nothing), `e = Σ⁻¹ (μ −
   I(φ(p)))` with `I` sampled from the **unblurred** input and each component of `μ − I` limited to ±1000 (no class:
   `μ = 0`, `Σ = 4 I`); for a node of label 0 (or 190, 191, 255: §4.4) whose input there is 0 in every frame, `e`'s first component is limited
   to at most 0.5 (a skull-strip difference must not dominate); `g += λ_LL · u · e`. (The magnitude of the image's
   gradient is not used: only its direction, and whether it is 0.) **Why the bytes matter** (**observed** by the
   clean room in its relay 32, item 213, on FreeSurfer's runs with `-levels 1 -N k`): with the blur kept in floating
   point and the unit vector everywhere, FreeSurfer's displacement after four fixed steps is matched deep in the
   brain but is smaller toward the mask's edge (0.6 to 0.83 of the candidate's), and FreeSurfer's first searched
   step reaches a higher RMS (0.832621 against 0.805971); the clean room's empirical `u = ∇B / max(|∇B|, 0.5)` on a
   floating-point blur matched FreeSurfer's field to a correlation of 0.99999. That floor is the average effect of
   the rounding: where the blurred input's slope is small, the rounded bytes are flat over the sampler's span in a
   share of the places that grows as the slope falls, and there the direction is 0 instead of a unit vector. The rule
   is the rounding to bytes, not the floor.
3. **Smoothness** (`λ_S`, the level's): `g += λ_S · (1 / n_p) Σ_q (d(q) − d(p))` over §4.4's neighbours.
4. **Jacobian** (`λ_J`): `g_J(p) = −λ_J ∂E_J/∂φ(p)` without the thickness factor, i.e. over the up to eight
   parallelepipeds `p` belongs to (four `a₁`, at the corners `p`, `p − e_x`, `p − e_y`, `p − e_z`; four `a₂`, at `p`,
   `p + e_x`, `p + e_y`, `p + e_z`; each only when all four of its nodes exist and are not position-invalid and its
   original volume is not 0), each contributes `(k / a⁰) · 1 / (1 + exp(min(k a / a⁰, 200)))` times the derivative of
   its signed volume with respect to `φ(p)` (for `a₂` the left-handed sign). `g += g_J`, **with no limit of its own**
   (MUST): FreeSurfer's rule that would scale `g_J(p)` to length `m` (the largest `|g|` over all nodes after steps 1
   to 3) when `|g_J(p)| > 10 m`, `m > 0` and `|g_J(p)| > 1` never applies in the official build, because the largest
   `|g|` it uses is always 0 (FS-1401). (The whole direction is limited next, step 5.)
5. **The length limit** (MUST; relay 31, the clean room's item 207): every node whose direction `g(p)` (the sum of
   steps 1 to 4) is longer than `g_max` = 0.3 (`-MAX_GRAD`; 0.3 in recon-all's call) is scaled to that length: `g(p)
   := g(p) · g_max / |g(p)|`. Every node is tested, position-invalid ones included (they do not move anyway); a node
   of length exactly `g_max` or less is left as it is. It comes **before** the smoothing, so after step 6 no node's
   direction is longer than 0.3 either. The label term's distances stored for the label energy (§4.4's `E_L`, §4.8)
   are those of step 1, before this limit. It applies to every gradient: the searched and the momentum steps alike,
   in all four registrations, and in the fold descent (§4.7's last part). It cuts the label term's displacements
   (up to `label_dist`, 10 voxels, FS-277) and the barrier's near a fold to 0.3 voxel per node before the smoothing;
   what FreeSurfer's own program does without it is measured in §6.8. FREE: the precision
   (FreeSurfer takes `|g|` in double from the single-precision components, compares it with the single-precision
   0.3, i.e. 0.300000011920928955078125, and scales each component in double, rounding it back to single
   precision).
6. **Smoothing**: each component of `g` over the node grid is convolved with a Gaussian of σ = `sqrt(2a / π)` nodes
   (`a` the level's averages; none when `a` is 0) (`specs/freesurfer-filter.md` §9's kernel; MUST the σ).
7. **Borders**: each border face's nodes take the gradient of their inner neighbour (faces z, then y, then x).

**A step** of size `dt` moves every node that is not position-invalid by `Δ(p) = dt · g(p) + 0.9 · Δ_last(p)` (the
momentum, `-M`; `Δ_last` cleared at the start of each descent, after a fold retry and when the integration
switches).

**Taking a move back** (MUST; relay 32, the clean room's item 209; this paragraph replaces the earlier "undoing a step
subtracts the last `Δ`"), two ways:

- **Restoring the saved positions**: the positions of every node are saved just before a step's move (after its
  search), and three events put them back: a step that is **undone** (§4.6 step 3, its change `c ≤ 0`), an unfolding
  that leaves negative nodes (§4.6 step 4, `unfolding failed`), and the no-folds rule's 51st halving that still folds.
  Whatever moved the nodes after the step's move (the unfolding's rounds, the fold descent) is dropped with it: the
  nodes are exactly where they were before the step. After an undone step the RMS is computed again at the restored
  positions, and that value is the next step's `rms_last` (§4.7's exact rule, item 2: with the label distances of the
  undone step's gradient). A restore leaves `Δ_last` as it was (the restored step's own move); after an undone step
  this does not matter, because a switch or the descent's end, which clear it, always follows (the exact rule).
- **Subtracting the move** (`φ := φ − Δ`, which also clears `Δ_last`): only the step search's trial candidates (§4.7,
  each applied, its RMS taken, taken back) and the no-folds rule's halvings (§4.6 step 4: each halved retry takes the
  previous retry back this way). FREE: in double precision `φ + Δ − Δ` can differ from `φ` in its last bit.

(The clean room's experiment of subtracting instead of restoring an undone step lowered its single-run mean
distances by 0.12, 0.01 and 0.001 mm on three heads, 0.4855 to 0.366 mm on ds000228-sub-pixar008, with its fold
counts unchanged: within what any small change does to a single run, which §6.3's several-runs rule absorbs.
FreeSurfer restores.)

**The searched step** (FreeSurfer's line search; FREE in its mechanics, but the path matters in a non-convex
problem: a clean room that changes it checks the band; relay 29 states it exactly, the values in `double` unless
said). It is given a centre `d` and the averages `a`: in a descent `d = (√a + 1) dt₀`, in the fold descent its base.
Momentum cleared; `r*` := the RMS at the current positions, `dt*` := 0. Then **rounds** (at most 11):

1. The first round scans `dt = b, 4b, 16b, ...` while `dt ≤ B`, with `b = (√a + 1) · d / 2560` and `B = (√a + 1) ·
   d · 25600`. **In a descent the averaging factor counts twice**: `b = (√a + 1)² dt₀ / 2560`, `B = (√a + 1)² dt₀ ·
   25600` (with `a` = 256 and `dt₀` = 0.05: `b` = 17² · 0.05 / 2560 ≈ 0.005645; MUST: it sets the candidates tried). Each candidate is applied,
   its RMS `r` taken, and undone; then, in this order:
   1. it leaves negative nodes and is the round's first candidate (`dt` equal to `b` within 1e-15): `b := b / 10`
      and the **same** candidate is tried again (its folds are the same, so only `b` changes; FS-1481);
   2. it leaves negative nodes and the folding rule is exactly 1 (no folds): the round's scan ends here;
   3. `r < r*` (strictly): `r* := r`, `dt* := dt` (with folds allowed a folding candidate can be the best). The scan is never cut short at a rise: with `-RH`, `-LIKELIHOOD` or the ventricles' pull the RMS along a direction has two minima, and the lower one may be the farther;
   4. `dt*` equals `B` (within 1e-15): `B := 10 B` (the scan goes on).
2. After a round's scan: after the 11th round, the rounds end. Otherwise `B := 10 b` (the round's `b`, after any
   1.1), and a new round follows only while `dt*` equals `b` (within 1e-15), i.e. the best is the round's first
   candidate: `b := b / 100` (no round when `b` is then below 1e-15), scanning `b, 4b, ...` while `dt ≤ B` as above,
   `r*` and `dt*` carried over. (So after 1.1 no new round follows, and a best of 0 ends the rounds.)
3. **The refinement** around `d = dt*` (also when it is 0): the sizes `d − 0.2 d`, `d − 0.4 d`, `d + 0.2 d`, `d + 0.4
   d` in this order (each formed in double precision as written, 0.2 and 0.4 the nearest doubles: `0.8 d` and the like
   can differ from them in the last bit; relay 38), each applied, its RMS taken, undone, and kept (`r* := r`, `dt* :=`
   it) when `r < r*` and no node is negative or the folding rule is 0 or below. Then the parabola `r = α dt² + 2β dt +
   γ` is fitted by least squares through five pairs `(t₁, r₁)` to `(t₅, r₅)`: `(d, r*)` as they stood before the
   refinement, then the four sizes in the order tried, each with its RMS (kept or not).

   **The fit's arithmetic** (MUST; relay 38, the clean room's item 236, from FreeSurfer's source and the replica's
   step search, identical to FreeSurfer's function on the recorded heads' inputs). It decides the path: the vertex is
   often extrapolated (the five sizes within `0.6 d` to `1.4 d`, the vertex beyond them), where the normal equations
   are ill-conditioned in single precision and the order of the float operations moves the vertex by several percent
   (the clean room measured 2.39 to 2.77 for one step's pairs under plausible formulations; with an exact parabola
   whose vertex is 5, sampled at 1.2 to 2.8, FreeSurfer's fit gives 5.6211 and the pseudo-inverse's order 5.6314,
   **observed**, `parabola.py --demo` below). Every number below is a **float** (single precision), every product and
   sum rounded to float as `specs/freesurfer-maths.md` §8.1 states, the sums from 0 in the order given:
   1. **The design and the values**: row `i` of `X` (5 × 3) is `(float)(tᵢ · tᵢ)`, `(float)(2 · tᵢ)`, 1, each product
      formed in double and rounded once; `yᵢ = (float) rᵢ`.
   2. `M = Xᵀ X` (3 × 3): `M(j, k)` = the sum over `i` = 1 to 5 of `X(i, j) · X(i, k)`.
   3. `M⁻¹`: `specs/freesurfer-maths.md` §8.8's inverse of 3 rows (VNL's closed-form inverse in float). **No fit**
      when its determinant is 0 (as when `d` is 0: five equal rows) or an element of the inverse is not finite.
   4. `v = Xᵀ y` (3): `v(j)` = the sum over `i` = 1 to 5 of `X(i, j) · yᵢ`.
   5. `p = M⁻¹ v` (3): `p(j)` = the sum over `k` = 1 to 3 of `M⁻¹(j, k) · v(k)`. **Not** `(M⁻¹ Xᵀ) y` (the
      pseudo-inverse formed first, then its product with the values): that rounds differently.
   6. `α = p(1)`, `β = p(2)` (widened to double exactly). When `α` is finite and `|α| ≥ FLT_EPSILON` (2⁻²³; a negative
      `α` included: the vertex is then the parabola's highest point, tried all the same), the size `−β / α` (in
      double) is tried and kept on the same condition as the four.

   The basis `(t², t, 1)` with the vertex `−β′ / (2α′)` gives the same vertex (a doubling is exact in float, so every
   intermediate is the one above times a power of 2). `validation/investigations/freesurfer-mri-ca-register-compare/
   parabola.py` runs FreeSurfer's own float matrix functions (the maths probe's transpose, product and inverse) in
   this order on any five pairs and prints `α`, `β` and the vertex, beside the pseudo-inverse's order: a clean room
   checks its fit on its own pairs against it (`--dt d --rms r* r₂ r₃ r₄ r₅`).

The step's size is `dt*` (0 when nothing lowered the RMS: the step then moves nothing, and its change `c` comes from
the label energy of the new gradient, §4.8, and from the search's own last-bit drift: "A searched step that finds
nothing" below).

**The momentum steps** (the other half of "both" integration): their size is fixed at the switch from searched
steps (§4.7's last paragraph): the searched step's `dt` as it ended (after any halving of §4.6 step 4), or `(√a + 1)
dt₀` when that is below 1e-15 in magnitude. It stays for every following momentum step (halved again by the fold
retries of §4.6 step 4) until the next switch. Each momentum step moves by `dt · g + 0.9 · Δ_last`; the first after a
switch has no momentum (cleared at the switch).

Re-checked against FreeSurfer's source (MUST; relay 30, the clean room's item 206):

- **The size** is the size the switching step itself used: that searched step's `dt*` (for instance `0.8 dt*` when the
  refinement kept `0.8 dt*`), after any halving by its fold retries; then constant over the momentum steps, except
  that each fold retry of a momentum step halves it for the rest of them.
- **`Δ_last` is the node's whole previous move**: the previous step's `Δ` itself, its own momentum part included (not
  `dt` times the previous gradient). Along a steady direction the moves therefore grow geometrically toward ten times
  `dt · g` (`Σ 0.9ᵏ`: the 5th momentum step about 4.1 times, the 10th about 6.5 times the first one's `dt · g`).
  `Δ_last` is cleared at the start of each descent, by the search (so a searched step moves `dt* · g`), at every
  switch, and by a fold retry; an undone step is always followed by the descent's end or a switch, which clears it.
  The unfolding's corrections are not part of `Δ_last` (only the step's own move is). FREE: FreeSurfer keeps `Δ` per
  node in single precision and forms `dt · g + 0.9 · Δ_last` in single precision (`dt` rounded to float first, `0.9`
  as the nearest float).
- **The change** `c = 100 (rms_last − rms) / rms_last` is measured against the RMS just before the step: `rms_last`
  is the RMS as the previous step ended (with that step's label distances; after an undone step, the RMS recomputed
  at the restored positions), `rms` the RMS after this step with the label distances of this step's own gradient. The
  same for searched and momentum steps; a momentum step's tolerance is `tol / 2` and its allowance `2n` (the exact
  rule below).
- Every momentum step computes its own gradient at the current positions (§4.7 steps 1 to 7, the label term
  included): **the same computation as a searched step's gradient** (relay 31, the clean room's item 207: the same
  terms, the same length limit of step 5, the same smoothing and borders; the only differences between the two kinds
  are the size, the momentum, the tolerance and the allowance).

**The unfolding** (after every step, both folding rules; MUST that no negative node is left where it can be
removed; FREE how, but FreeSurfer's rule follows exactly, relay 30, the clean room's item 203): when the step leaves
negative nodes (§4.4.1's count `n`), `iter 0, gcam->neg = <n>`; then **rounds**, each in this order:

1. **The mask**: the nodes that are not position-invalid and have a volume `a₁ ≤ 0` with `a₁⁰ > 0` or `a₂ ≤ 0` with
   `a₂⁰ > 0`, dilated `h` times by the 3 × 3 × 3 neighbourhood (`h` starts at `max(0, s_p − 2)`: 0 for recon-all's
   spacing 2). **After `-L` or `-X` (FS-2465) every node of the grid's six faces is in it**, in every unfolding and every round: such a node's volumes are 0, never computed, and an earlier morph gives it an original volume above 0 as every other node (without one it is 0 there). So each round draws the whole border inwards, which folds the grid behind it: 19 folds of a ball turned inside out become 2681, 237, 2491, 165, 2655, 219, 13, 160, 802, 377, 208, 388, 174 and 0, `after 13 iterations, nbhd size=2, neg = 0`, whatever
   their number was (a program of these rules gives these fourteen counts and the line; without the faces 2 and 0). The faces' nodes are not counted in `n`. By default (rule A) they are left out of the mask, as in a registration without an earlier morph; `reproduce` FreeSurfer's.
2. **Invalid nodes**: every area- or position-invalid node inside the mask dilated once more takes the mean of the
   positions of the valid nodes among its 26 neighbours inside the grid (none: unchanged).
3. **The means, from a copy**: with the positions as they stand after 2 copied first, every node of the mask, and
   every node with a volume below 0 (`a₁ < 0` or `a₂ < 0`, whatever its original), takes the mean of the **copy's**
   positions over its 3 × 3 × 3 neighbourhood clipped to the grid (itself and invalid nodes included; divided by the
   number of nodes in the clipped window). All means read the copy: the nodes move together, not one after another
   in grid order. FREE: the precision (FreeSurfer's sums are single precision, and every node's position passes
   through single precision when an unfolding starts).
4. The volumes and `n` are recomputed (§4.4.1).
5. **Progress**: `n` below the fewest so far `m` (at the start, the count on entry) sets `m := n` and the no-progress
   count to 0; otherwise the no-progress count grows by one, and at the **sixth** consecutive round without progress
   `h := h + 1` (past 15: `h := 1`), `m := n + 1` and the no-progress count restarts at 0.
6. Another round follows while `n > 0` and (fewer than 1,000 rounds have been made, or this round lowered `n`).

Then `after <r> iterations, nbhd size=<h>, neg = <n>`, where `<r>` is **the number of rounds made minus one** when no
negative node is left (a single round that removes the folds prints `after 0 iterations`), and the number of rounds
when nodes remain (only past 1,000 rounds). **Observed** (ds000005-sub-01's recorded run): 58 unfoldings, every one
ending at `neg = 0`; the 9 that started with 1 or 2 negative nodes printed `after 0 iterations, nbhd size=0`;
`nbhd size=1` or `2` appears only where 9 or more rounds were printed. Nodes still negative then: **the fold descent**, a descent on the Jacobian term alone (not reached on the
recorded heads: no such line in their logs **(observed)**; with the no-folds rule's retries of registrations 1 and 2 a
step there never leaves folds, so in recon-all's call only registrations 3 and 4 can reach it). Exactly (MUST for its
lines; relay 31, the clean room's item 208):

- **Its weights**: every weight 0 but `λ_J` = 1 (the likelihood, label and smoothness weights 0; **`-MAP`'s and `-LIKELIHOOD`'s stay**, in the RMS and in the direction, where the image itself stands in place of the blurred one and the nodes marked by the label term are left out: so in §4.12's relief too), no averaging (`a` =
  0), folds allowed in its search, tolerance 0.01 (%). Its gradient is §4.7's steps 4, 5 and 7: the Jacobian term,
  **the length limit** (0.3 per node) and the borders (no smoothing, `a` being 0). Because its label weight is 0, its
  gradients neither clear nor set the label term's marks and distances (§4.8): those stay exactly as the main
  step's own gradient left them, and so do the likelihood's skipped nodes.
- `starting rms=%2.3f, neg=%d, removing folds in lattice....`: the RMS of §4.4 with those weights, i.e. `sqrt(E_J /
  (W_p H_p D_p))` with `E_J` §4.4's barrier (its thickness factor included) and nothing else (**no label energy**,
  no likelihood, no smoothness); `neg` the negative nodes as the unfolding left them.
- Then **rounds**, numbered from **1**: the gradient; a searched step (the line search above with `a` = 0 and base
  `dt₀`: 0.1 in round 1; in the later rounds the program's base step, which is 1e-6 in registrations 3 and 4 and 0
  in registrations 1 and 2, where the search takes 1e-6 instead and prints `orig dt = 0 in gcamFindOptimalTimeStep`
  as `specs/freesurfer-core.md` §2's C-style error on standard error at each such round, FS-1407; the momentum is
  cleared by the search, so the move is the step times the gradient); the RMS (same weights) and its percentage
  change `100 (r_before − r_after) / r_before` (no guard: the barrier's sum is never 0); and the line `iter %d,
  dt=%2.6f: new neg %d, old_neg %d, delta %d, rms=%2.3f (%2.3f%%)`: the round's number, the step found, the negative
  nodes after the round, before it, **`delta` = before − after** (positive when folds were removed), the RMS after,
  the change.
- After a round with exactly one negative node before and after it, and more than 10 such rounds in a row (from the
  11th), also `neg @ (<x>, <y>, <z>): invalid = <i>, status = <s>, orig_area = %f, area = %f` for **the one negative
  node** (exactly one node is negative there, so it is determined, whatever the thread count): its grid indices; `<i>`
  its validity, always **0** (a negative node is valid by §4.4.1's count); `<s>` its flags as a number: **3** when the
  label term of the main step's gradient marked it as a label node (likelihood ignored, 1, plus label node, 2), else
  **0** (no other flag is set in recon-all's call); its original area and area (§4.4.1's means) as `%f`.
- The rounds stop when no node is negative, when the change is at most 0.01 (%), or after 100 rounds; the descent's
  own weights and settings then return (the label term's marks and distances being untouched, the step's RMS that
  follows, §4.6 step 2.5, holds the label energy of the step's own gradient and skips its label nodes in the
  likelihood, as without a fold descent). If folds
remain after it, the step's saved positions are restored (§4.6).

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

**The exact rule** (MUST; relay 29, the clean room's item 200; it replaces the summary above wherever they seem to
differ). A descent keeps five things: the kind of step `K` (searched at the start; with `-OPTIMAL` always searched,
with `-FIXED` always fixed steps of `(√a + 1) dt₀` with momentum), a small-step count `s` = 0, an **end mark** `e` = 0
(a number), a flag `G` = false (a good step since the last switch) and the previous change `c_prev` = 0. Before each
step, its tolerance `t` and allowance `k` follow `K`: a searched step `t = tol`, `k = n` (`-NSMALL n`, 1 by default); a
momentum step `t = tol / 2`, `k = 2n` (with `-OPTIMAL` or `-FIXED`: `tol` and `n` throughout). After the step, with
`c` its change (§4.6 step 2.5), in this order:

1. **Improving**: `c ≥ c_prev` and `|c| ≥ FLT_EPSILON` (2⁻²³), and `c > 0`: item 2 makes a step with `c ≤ 0` not
   improving whatever `c_prev` was, also after an undone step whose `c` was lower still (relay 37, the clean room's
   item 229: reading this item without item 2 repeats an undone searched step to the 500th step).
2. **Undo**: when `c ≤ 0` the step is not improving; its move is undone (the positions saved before it restored),
   `e := 1` (**set to 1**, whatever it was), and the RMS at the restored positions is computed again (with the label
   term's distances of this step's gradient, §4.8): it is `rms_last` for the next step, not the RMS before this step.
3. **An event**: when `c < t` and the step is not improving: `s := s + 1`; then, when `s ≥ k` or `c ≤ 0`:
   - with "both" integration (the default): when `G` is false, `e := e + 1`. When `e ≥ 2` **the descent ends** here.
     Otherwise the kind switches: searched → momentum (the momentum steps' size as above; this step's `c` is taken as 0,
     so the first momentum step's `c_prev` is 0), or momentum → searched (`c` kept); then `G := false`, `s := 0`, and
     the momentum is cleared;
   - with `-OPTIMAL` or `-FIXED`: **the descent ends** here.
   (`c < t`, not improving, `s < k` and `c > 0`: nothing more.)
4. **A good step**: otherwise, when `c ≥ t`: `G := true`, `e := 0`, `s := 0`. (A step with `c < t` that is improving
   changes none of `s`, `e`, `G`.)
5. `c_prev := c` (0 after a switch from searched to momentum steps) and `rms_last :=` the step's RMS (step 2's when it
   was undone). The step that ends a descent prints no empty line (§5).

The descent also ends after its 500th step (`-N`), which prints its empty line. What this gives (FreeSurfer's runs,
§6.7, **observed**): a first step with `c ≤ 0` ends the descent at once (one step; the next sub-level's `init RMS`
repeats the value, the input being sampled unblurred); a first event without a good step switches the kind, and a
second event without a good step in between ends the descent; **an undone step after a good step switches the kind
with the end mark at 1, so the next event without a good step ends the descent** (the rule the clean room's relay 27
used switched once more there, which lengthens its descents); a good step clears the end mark. The total of steps
equals the gradients computed (629 on ds000005-sub-01's recorded run: its `Calls to gcamComputeGradient` line, §5).

**A searched step that finds nothing** (relay 38, the clean room's item 237; from FreeSurfer's source; FREE as said at
the end). FreeSurfer's search applies each trial to the node positions (double precision) and subtracts it again
(single-precision moves, "Subtracting the move" above), so after the search a node can lie a unit in its last place
away from where the search started; the step starts from where the search left the nodes (its saved positions, the
ones an undo restores, are those). When the search finds nothing (`dt*` 0) the step moves nothing from there, and its
RMS is the RMS at those positions: where no label term enters (registration 4, recon-all's `λ_L` 0) it differs from
`rms_last` only by that drift, so `c` is 0 or a few last bits of either sign (`|c|` far below `FLT_EPSILON`). By the
exact rule: `c ≤ 0`: undone, `e := 1`, an event with `G` false, `e := 2`: **the descent ends after one step**; `c >
0`: not improving (`|c| < FLT_EPSILON`, item 1), not undone, a small step that reaches the allowance (`s` 1 of 1), an
event with `G` false, `e := 1`, a **switch** to momentum steps of `(√a + 1) dt₀` (`dt*` being 0); the momentum step
(its own gradient at the same positions; the scan found every size it tried worse) raises the RMS: undone (with its
unfolding's lines if it left folds), `e := 1`, an event, `e := 2`: **the descent ends after two steps** (a descent of
exactly two steps there means this momentum step was undone). Either way no node moves beyond the drift, the next
`init RMS` prints the same value, and nothing that follows depends on which: only the step count (§5's empty lines,
the `Calls to gcamComputeGradient` count, §6.7's counts) differs. **Observed** (the clean room's relay 36, 42
FreeSurfer runs): registration 4's first descent of level 1 (averages 1, σ 2) takes two such steps in 21 of the 42
runs (also at levels 5 and 4 a few times). In registrations 1 to 3 a null step's `c` comes mainly from the label
term's energy (the label distances of the new gradient, §4.8). FREE: a clean room that evaluates its trials without
moving the nodes (or moves them back exactly) has `c` = 0 there and always ends after one step; one that adds and
subtracts as FreeSurfer does gets FreeSurfer's mix; the trial does not judge step counts (§6.7).

**Re-checked against FreeSurfer's source** (MUST; relay 31, the clean room's item 207):

- **The momentum steps' tolerance and allowance** in recon-all's call: `tol / 2` and `2n` with `n` = 1 (`-NSMALL`
  is not given): a tolerance of 0.125 % in registrations 1, 3 and 4 (their `tol` 0.25) and 0.025 % in registration
  2 (`tol` 0.05), and two small steps allowed; the searched steps `tol` and one small step. Both are set before each
  step from the kind of that step.
- **Nothing else ends or switches a descent**: only the rule above and the 500 steps. No limit on the move, on the
  gradient's size, on `dt` or on a count of anything else enters it; FreeSurfer's other paths (removing compressed
  nodes, `-uncompress`; a Jacobian constraint; regridding) are off in recon-all's call (§2.4: not supported).
- **The RMS that `c` compares** is §4.4's, with all four weighted energies: `λ_LL E_LL + λ_J E_J + λ_S E_S + λ_L
  E_L`, where `E_L` sums `|λ_L · d_p|` over the nodes the label term of **this step's** gradient marked (the
  distance as step 1 of §4.7 found it, before the length limit of step 5) and `E_LL` skips those same nodes (and the
  unknown nodes of §4.4). For a searched and a momentum step alike: the marks of a momentum step are those of its own
  gradient, computed at its start. The descent's `init RMS` (§4.6 step 1) is taken with no node marked (no label
  energy; every node in the likelihood but §4.4's unknown ones).
- **A momentum step's gradient** is computed exactly as a searched step's (§4.7 steps 1 to 7, the length limit
  included).
- The likely cause of a longer momentum phase and a higher final energy in a clean room built from earlier versions
  of this spec is the missing **length limit** (§4.7 step 5; this spec's §2.3 row called `-MAX_GRAD` "no effect"
  until relay 31): §6.8 measures FreeSurfer's own program without it.

**What keeps FreeSurfer's folds and flat cells few in registrations 2 to 4** (MUST; relay 32, the clean room's item
210: a candidate with the length limit made about twice FreeSurfer's unfoldings and about ten times its cells below
0.2 of the median volume, growing from registration to registration). Read from FreeSurfer's source, point by point:

- **The original volumes** (the likely main cause; this spec's own error until relay 32): FreeSurfer's barrier
  measures every cell against its volume under the affine for the whole program (§4.4's `a⁰`, §4.5 step 2): the
  resets at each registration's last level change the original positions only. A barrier re-based at each reset
  measures a cell already compressed to a fraction `q` of its affine size as `1`, so it lets the cell shrink to about
  `0.2 q` before resisting as FreeSurfer's does at 0.2 (`f(r) = log(1 + exp(−20 r))`: 0.018 at `r` = 0.2, 0.127 at
  0.1, 0.693 at 0), and each later reset compounds it: no flat cells after registration 1, more after each later
  one, folds sooner in registration 3, all as the candidate measured. FreeSurfer's cells compressed in registrations
  1 and 2 keep their barrier in registrations 3 and 4.
- **No other test on a step**: nothing limits a node's move, `dt` or the momentum. §4.7 step 5 limits the
  direction `g` only; the move `dt · g + 0.9 Δ_last` has no limit of its own. With folds allowed (registrations 3
  and 4) a step that folds is kept and unfolded (§4.6 step 4), never retried or shortened.
- **The momentum after an unfolding**: the unfolding does not change `Δ_last`. The next momentum step adds 0.9 times
  the step's own move (as it was before the unfolding) at every node, the nodes the unfolding moved included. After
  a fold descent (not reached on the recorded heads) `Δ_last` is the fold descent's last round's move (its search
  clears the momentum, its move sets it: `dt* · g` of its own gradient).
- **The step search with folds allowed**: a candidate's RMS is §4.4's four weighted energies and nothing else; a
  negative node counts only through the barrier (`f(r)` ≈ `−k r` for `r` well below 0; FS-272's limit beyond
  `−k r` = 200). Its fold tests are §4.7's: 1.1 (a first candidate that folds: `b := b / 10`, the same candidate
  again) applies with folds allowed too; 1.2 only under the no-folds rule; the refinement keeps a folding candidate
  when the folding rule is 0 or below.
- **Neither an unfolding nor a reset changes the original volumes** (the first point); the unfolding changes positions
  only (§4.7's unfolding), a reset the original positions only.
- **The positions' precision**: double precision throughout. A step's move is formed in single precision (`dt · g +
  0.9 Δ_last` from single-precision numbers) and added to the double position; the unfolding rounds every node's
  position to single precision when it starts (each time a step leaves negative nodes) and its means are
  single-precision; the volumes are single precision (§4.4.1). FREE: double precision throughout is well within the
  band (whose perturbations, one unit of the input's last digit, move far more).

### 4.8 The label term (MUST unless marked)

Recomputed at every gradient (§4.7 step 1) while `λ_L` is not 0 (registrations 1 to 3; it does nothing in
registration 4). Before every gradient, and at the start of every descent, all *label-node* marks are cleared; so a
descent's `init RMS` holds no label energy, and the label energy of the RMS after a step is the one found at that
step's gradient (the distances are not searched again while the line search moves the nodes). Only the input
itself is sampled (the masked input of §3.2, unblurred; trilinear, §4.4's sampler). Below, `φ(p) = (X, Y, Z)`, `H`
the input's row count, `y` the node-grid's row axis (the conformed volume's inferior direction: row `Y + t` with `t >
0` lies below), and the label sets:

- *white-matter-like* `W`: 2, 41, 7, 46 (cerebral and cerebellar white matter), 186, 187 (temporal white matter),
  251 to 255 (corpus callosum), 28, 60 (ventral diencephalon);
- *hippocampus*: 17, 53; *CSF-like*: 4, 5, 43, 44, 14, 15, 24, 122; *thalamus*: 10, 49.

**1. The nodes searched.** Over the nodes in order (x outermost, then y, then z), a node `p` is searched when it is
not position-invalid, `0 < y_p < H_p − 1`, its current row `Y` is not exactly 0 nor `H − 1`, its label is in `W`, and
the node above it (`p − e_y`) is labelled hippocampus. For it:

- `c` its prior point's node-grid point (§3.3); `wm` = 2 when the node's label is 2, else 41, also for the left
  white-matter-like labels other than 2 (FS-275); `g_wm` = the class of `wm` at `c` itself (no nearest-class
  search); none: the node is not searched further. **FS-275's direction, confirmed** (relay 30, the clean room's
  item 205): `wm` is 2 only for a node labelled 2; every other label of `W` takes 41, the left ones (7, 28, 186) as
  much as the right ones (41, 46, 60, 187) and the corpus callosum's (251 to 255). So in the left hemisphere only
  nodes labelled 2 are searched (a left node of another label goes on only where 41 happens to have a class at its
  `c`), while in the right one nodes labelled 41, 46, 60 and 187 are. The hippocampus above may be either 17 or 53.
  **Nothing else in this section depends on the hemisphere**: the regional classifier (whose 16, 28 and 60 classes
  become the node's own `wm`), the scan, the temporal-white-matter test, the refinement, the outliers and the
  gradient treat both alike.
- **The regional classifier `R`**: the labels of the classes at the up to 27 node-grid points `c + (i, j, k)`, `i, j, k ∈
  {−1, 0, 1}`, inside the node grid; per label, its mean vector and covariance are the averages of that label's
  classes there, each weighted by the label's prior at that node-grid point's own prior point (`floor(s_n n /
  s_p)`; §3.3's rule, relay 29: a label that prior point has not seen weighs `0.1 / t` or `1e-10`, never 0), the
  weights summed in single precision, and its labels kept in ascending number order. A label whose weights sum to 0
  gets undefined (NaN) numbers (FS-276: with §3.3's rule this needs negative stored priors, which no trained atlas
  holds; recon-all's never reaches it). Then every class of `R` labelled 16, 28 or 60 with a first mean above 90 is
  relabelled `wm` ("ventral DC is indistinguishable from temporal white matter").
- **`R`'s most likely label** at a value vector `v`: the label of largest Gaussian density `(2π)^(−n/2) det(Σ)^(−1/2)
  exp(−½ (v − μ)ᵀ Σ⁻¹ (v − μ))` over `R`'s classes in order, a later class winning ties (`≥`); an undefined density
  never wins, except when it is the first class's, which then wins every comparison (FS-276).
- **The temporal-white-matter test** at a point `(X, y, Z)`: `k` = 1 to 5 above (row `y − k`, stopping before a row
  below 0): each sample whose most likely label is in `W` or thalamus counts 1; then `k` = 1 to 5 below (row `y + k`,
  stopping before a row below 0 or at or past `H`): each such sample counts 1, the first other sample stops this
  part. The test passes when the count is at most 3 (more means the main body of the white matter).
- **The scan.** `best = D + 1` (`D` the label distance, 10, `-LDIST`), a count `n_v = 0`, a flag `above` false. For `t` from
  `−D`, adding 0.1 each time (a single-precision sum: FREE how, MUST the 0.1 step) while `t ≤ D`: the row `y = Y + t`;
  if `y ≥ H − 1` or `y ≤ 0` the scan stops. `ℓ` = `R`'s most likely label at the sample `I(X, y, Z)`. When `t < 0`:
  `ℓ` CSF-like adds 1 to `n_v`; any other `ℓ` sets `n_v` to 0 while `n_v` is below 30 (from 30 on it stays). When `ℓ`
  is CSF-like, `n_v > 20` and `t < 0`: `best = D + 1` (a position found above more than two voxels of ventricle is
  dropped). Then, only when `ℓ` equals the node's label: `t < 0` sets `above`; and when `|t| < |best|` and the
  temporal-white-matter test passes at `(X, y, Z)`, `best = t`.
- After the scan, `n_v > 0` with `above` false gives `best = D + 1` (partial volume: not trusted).
- **Refinement.** When `best > D` (nothing found): `best` becomes the `t` of largest log-density `−log √det Σ − ½
  (v − μ)ᵀ Σ⁻¹ (v − μ)` of `g_wm` at `I(X, Y + t, Z)` for `t` from `−D/3` in steps of 0.1 while `t ≤ D/3` (the same
  edge stop; a strictly larger value wins; 0 when no sample is taken). Otherwise the same maximisation for `t` from
  `best − 1` to `best + 1`, the first maximum kept, `best` unchanged when no sample is taken.
- The node's distance `d_p = best`. When `d_p` is not 0 (`|d_p|` at least `FLT_EPSILON`, 2⁻²³): `p` becomes a
  *label node* (the likelihood term skips it, §4.4, §4.7 step 2); so do the node below it, `p + e_y`, when its label
  is in `W`, and the node above it, `p − e_y` (hippocampus), both with the distance `d_p`. In this step each of those
  two neighbours also gets `λ_L · clamp(d_p, ±1)` added to its gradient's `y` component.

**2. Outliers** (rounds, at most 100). The *trusted* nodes are the label nodes. In a round, every node with `d ≠ 0`
gets `s = sqrt(mean over the nonzero d_q of its 5 × 5 × 5 neighbourhood, clipped to the grid and itself included,
of (d_q − d)²)` (single precision). The nodes with `0.001 ≤ s ≤ 1e10`, sorted by `s` descending (ties by x, then y,
then z, each descending), are examined in that order, the first `ceil(5 % of them)`: a label node is removed when a
node `q` of its 5 × 5 × 5 neighbourhood (indices clamped to the grid) has `d_q ≠ 0`, `|d_q − d| > 3`, `|d| > |d_q|` and
the opposite sign, with the distances as they stand at that moment; removed: `d = 0`, untrusted, **the `y` component of its gradient set to
0** (what step 1 had added to it as a neighbour is lost; the label term is the gradient's first, so nothing else stands there yet), and so its node
below and its node above when they are label nodes. (The gradient's part was missing until relay 44: the clean room's item 256, seen in
FreeSurfer's runs and confirmed: it decides signs step 3.2 looks at, 26 of 731 nodes of ds000005-sub-01, and what a filled node removed there keeps.) A round that removes nothing ends the rounds. Then **the fill**
(passes, at most 100): every untrusted label node with at least one trusted or already-filled node in its 3 × 3 × 3
neighbourhood (indices clamped) takes the mean of their `d` (as they stood at the pass's start) and counts as filled
from the next pass; the passes stop when the largest change in one is below 0.05. (Removed nodes stay label nodes.)

**3. The gradient**, in this order:

1. every label node that is neither position- nor area-invalid gets `λ_L · clamp(d, ±1)` added to its `y` component;
2. the **anterior/posterior check**, over the nodes with x from the last to the first, then y, then z: a valid label
   node with `0 < x < W_p − 1` whose neighbours `p ± e_x` are not both label nodes is left alone (its z test too);
   when they are, and `g_y(p − e_x) · g_y(p + e_x) > 0` and `g_y(p − e_x) · g_y(p) < 0`, it stops being a label node
   (`d = 0`). Otherwise, with `0 < z < D_p − 1`, the same with `p ± e_z`: left alone unless **both are label nodes at that moment** (one the
   check itself has just removed is none any more, along x too), removed when `g_y(p + e_z) · g_y(p − e_z) > 0` and
   `g_y(p + e_z) · g_y(p) < 0`. `g_y` is the gradient's `y` component as it stands (steps 1 and 3.1's sums, and the
   removals made so far count). (FreeSurfer exempts manual points by a flag it reads from the morph, never set:
   FS-278);
3. every label node that is neither position- nor area-invalid: `g_y(p) := λ_L · d_p`, replacing steps 1 and 3.1
   (no limit of ±1: FS-277); its label energy `|δ_p| = |λ_L · d_p|`.

What remains (FreeSurfer's, both modes until measured): a node the check of 3.2 removed keeps what steps 1 and 3.1
added to it (FS-278); an area-invalid label node keeps step 1's addition and its distance `d` (unweighted) in the
energy. On recon-all's heads the term acts only at the hippocampus/white-matter boundary; a clean room that
omits it is expected to move outside the band there (§6: Left/Right-Hippocampus, the cerebral white matter).

**`-TWM <file>`** (not recon-all's): the file's control points (read as FreeSurfer reads control-point files; their
voxels, rounded, marked in a byte volume of the input's grid). At every label-term computation FreeSurfer writes
that volume carried to the atlas (nearest neighbour) as `twm.morphed.mgz` in the working folder. In the scan, before
each sample's label, a marked voxel at `(nint X, nint y, nint Z)` ends the scan with `best = t` (the partial-volume rule after the scan still applies) and makes the node a
*manual* one (no refinement, no ±1 limit on its neighbours' additions); in the refinement around a found `best`, a
marked voxel scores a log-density of 0 and makes the node manual. Manual nodes (and their neighbours below and
above, when manual) are never removed as outliers (step 2).

### 4.9 The renormalisation by structure alignment (`-align-after`; MUST unless marked)

After registration 1 (`Starting GCAmapRenormalizeWithAlignment() without scales`), each input voxel mapped to a prior
point and its node-grid point (Fischl et al. 2004).

**The map (MUST; relay 30, the clean room's item 202).** In recon-all's call the map is **the affine's placement**,
not the morph registration 1 made: FreeSurfer makes a map from input voxels to the atlas when it makes the initial
morph (§4.3), each input voxel `v` going to the atlas voxel `L · v` (§3.4's `L`, input voxel to atlas voxel;
continuous), and its request for the morph's inverse after registration 1 finds that map already made and keeps it
(FS-1482, §8). So the prior point of `v` is `nint` of `L · v` over `s_p` through the atlas's coordinates (§3.3; with
recon-all's atlas `nint(L · v / s_p)` per axis, `nint` rounding halves away from zero), clamped to the prior grid (a
voxel whose prior point lies outside the grid before the clamp belongs to no structure), and its node-grid point is
that prior point's (§3.3). FREE: the precision (FreeSurfer holds the map in single precision, as `L · v / s_p` times
`s_p`). Registration 1's morph therefore plays no part in this step: the structures, histograms and fits depend only
on the input, its mask, `L` and the atlas; registration 1's morph is the start of registration 2 (§4.5). **Observed**
(the clean room's relay 28): computed through this map, the scales match FreeSurfer's printed ones to about ±0.01 on
the three heads of §6.4 (ds005003-sub-RS001: 7 and 46 at 0.86, 43 at 1.57, 8 at 1.34, 47 at 1.33, 18 at 1.32, 13 at
0.96; ds000228-sub-pixar008: 13 at 0.93, 28 at 1.01; ds000005-sub-01: 10 at 1.065, printed `1.07`), while computed
through registration 1's morph they differ by up to about 0.2 (ds005003's cerebellar white matter 1.07 against
FreeSurfer's 0.86). Their weight: forcing only ds000005-sub-01's left thalamus scale to FreeSurfer's moved the clean
room's whole morph from 0.70 / 2.10 mm to 0.57 / 1.52 mm (mean / 95th percentile of §6.2), inside the band. With `-L` (not
recon-all's) the morph is read from a file and no such map exists: the renormalisation then uses §4.10's inverse of
the morph as registration 1 left it.

Messages in this order:

1. `renormalizing by structure alignment....`. A voxel of the (masked) input is a *border voxel* when one of its 6
   neighbours (indices clamped) differs from it by 15 or more (frame 0; the difference of the two values in single
   precision). Border voxels never enter a histogram (step 3.2).
2. Per input frame (recon-all: one) `renormalizing input #<f>`; every label's scale 1, offset 0, not *computed*. The
   frame's value range `[v_min, v_max]` (all voxels) gives the **MR histogram**: 256 bins of size `b = (v_max −
   v_min) / 255` (raised to 1 for byte and 16-bit inputs when below 1; `b` held in single precision); a value `v`
   counts in bin `nint((v − v_min) / b)` (the quotient in double) clamped to `[0, 255]`; bin `i` stands at the
   position `(float)(i + 1) ⊗ b`, a single-precision number (MUST where a window's edge falls on a bin: 85 x 0.87058824 is exactly 74 and is cleared by a window from 75) (FS-274: one bin above the values it counts when `v_min` is 0; with recon-all's bytes, bin
   `i` counts the value `i` and stands at `i + 1`). An input type whose range FreeSurfer does not compute (64-bit
   integers, for one; not recon-all's): FS-1412. **Several frames** (not recon-all's; relay 32, track A's facts):
   steps 2 to 11 run for frame 0 to the end, its class means changed (step 11), before frame 1's step 2 begins, so
   frame 1's structures (step 3.1) use frame 1's means, which frame 0's step 11 left unchanged (step 11 changes only
   the renormalised frame's means), and so do its atlas histograms (step 3.3) by default; FreeSurfer (and
   `reproduce`) builds every frame's atlas histograms from the first frame's means, as frame 0's step 11 changed them
   (FS-279); the file of step 10 is written again for each frame (the last frame's remains), and `EXIT_AFTER_INT` ends
   the program after frame 0's.
3. For each label `l` of the **alignment list**, in this order: 4, 43, 52, 13, 53, 17, 41, 2, 3, 42, 50, 11, 8, 47, 7,
   46, 18, 54, 10, 49, 12, 51, 16, 60, 28, 14, 15:
   1. **The structure** `S_l`: the input voxels whose prior point's most probable label (ties: the later stored) is
      `l` and whose node-grid point has a class of `l` whose mean in this frame, stored in the input's type (bytes in
      recon-all's call: clamped to 0..255 and rounded), is at least 1. `S_l` is eroded by the 3 × 3 × 3 minimum
      (`specs/freesurfer-volume.md` §50's erosion, edges clamped) twice for 2 and 41, once for the others.
   2. **The MR histogram** of `l`: the input's values at the voxels of the eroded `S_l` whose value is not 0 and that
      are not border voxels; `n` their count.
   3. **The atlas histogram** of `l`: 256 bins at the positions 0 to 255; every class of `l` in the node grid adds
      the prior of `l` at its node-grid point's own prior point (§3.3's rule: never 0, so every class of `l` adds, `0.1 / t` or `1e-10` where that prior point has not seen `l`) to the bin `nint(mean)` of its mean **in this frame** (by default; FreeSurfer, and `reproduce`, its **first** frame's mean for every input frame: FS-279) clamped to `[0,
      255]`; the sums z outermost, then y, then x (MUST for bit-equal output: one printed peak of 423 runs shows it). Its peak `g`: the first bin of the largest count above 0; none: the label is
      skipped silently. It is normalised to sum 1 (`specs/freesurfer-maths.md` §5.3's density) and `gca peak =
      %2.5f (%2.0f)` printed (the peak's share and position); the label's **peak** `P_l` = `g`'s position.
   4. **The window** `[lo, hi]`: 16, 28, 60: [80, 110]; 11, 50: [50, 100]; 3, 42: [40, 95]; 13, 52: [75, 135]; 10, 49:
      [75, 120]; 17, 53, 18, 54: [50, 90]; 2, 41: [90, 130]; 12, 51: [60, 107]; 4, 43, 14, 15: [0, 55]; others [0,
      256]. The MR histogram's bins whose **position** lies in `[0, lo − 1]` or `[hi + 1, 255]` are cleared (FS-274:
      with recon-all's bytes the values `lo − 1` to `hi − 1` remain, and the value 255 is never cleared). Its peak
      `m`: the first bin of the largest count above 0 (or none); then its holes are filled (`specs/freesurfer-maths.md`
      §5.3) and it is normalised to sum 1; with a peak, `mri peak = %2.5f (%2.0f)` (share, position).
   5. **Rejections**, in order: a CSF-like label (4, 43, 14, 15) whose MR peak's position is above 55: `CSF peak too
      bright - rejecting (label #<l>), h_mri->bins[<m>]=%.6f` (the position); next label. No MR peak, a peak share
      below 0.01, or `n ≤ 50`: next label, printing for the first two cases `uniform distribution in MR -rejecting
      arbitrary fit (label #<l>), peak_threshold=0.010000, h_mri->counts[<m>]=%.6f` (`m` −1 and 0 when none).
   6. **The overlap** `o`: the sum of the atlas histogram's shares over the bins (by index) where the MR histogram's
      share exceeds 0.025. (This program's threshold is −1: no label is rejected by it.)
   7. **The fit**: the scale `a`, offset 0, that maximises `C(a) = Σ_i A_i · M_{nint(i a)} + Σ_j M_j ·
      A_{nint(j / a)}` (`A`, `M` the atlas and MR shares by bin index, 0 outside; `specs/freesurfer-maths.md` §5.6's
      linear fit). **Exactly** (MUST; relay 30, the clean room's item 204): `C(1)` first (`a = 1`, which is not on
      the grid, is the first best); then the grid `a = 0.025`, `a := a + 0.01` while `a ≤ 4`, each sum rounded to
      double (398 values: the `k`-th is `0.025 + 0.01 k` accumulated, the last about 3.995; e.g. the grid's 1.065 is
      the double `1.0650000000000006` and its 1.045 `1.0450000000000006`); a value of `C` strictly larger than the
      best so far wins, so ties keep the earlier (`a = 1` before the grid, then the smaller `a`). The products `i a`
      and quotients `j / a` and the sums are in double, `nint` rounding halves away from zero (`(int)(x + 0.5)` for
      `x ≥ 0`). The winning `a` is then **stored in single precision**, and that float is what is printed and used
      from here on (`P_l · a`, the class means of step 11): the grid's 1.065 becomes `1.06500006` (printed `1.07`) and
      its 1.045 becomes `1.04499996` (printed `1.04`) (**observed** in the recorded output of ds000005-sub-01:
      `Left_Thalamus (10): linear fit = 1.07 x + 0.0`, `Left_Cerebral_White_Matter (2): linear fit = 1.04 x + 0.0`). With
      `val = P_l · a`: when `val` or the MR peak's position lies outside `[lo, hi]`: `<Name>: unreasonable value
      (%2.1f/%2.1f), not in range [%2.0f, %2.0f] - rejecting` (val, the MR peak's position, lo, hi); next label.
      Otherwise `l` is computed and `<Name> (<l>): linear fit = %2.2f x + %2.1f (<n> voxels, overlap=%2.3f)`; then
      for 4 and 43 the scale is clamped to `[0.4, 1.5]`, and for the others a scale outside `[0.67, 1.5]` makes `l`
      not computed again, silently; `P_l := P_l · a` (the clamped `a`; `P_l`, `a` and this product in single precision, as `val`: 14 x 0.025 prints 0.3, 60 x 1.025 prints 62) and `<Name> (<l>): linear fit = %2.2f x + %2.1f
      (<n> voxels, peak = %2.0f), gca=%2.1f` (scale, offset, `n`, `val`, `P_l`), printed in both cases
      (**observed**: ds000005's fourth ventricle, 0.60, printed and then counted as not computed).
4. With the environment variable `FS_USE_HISTO_COMBOS` set (not recon-all's): the MR histograms of 11 and 50 after
   their windows (step 3.4) are pooled, and those of 18, 54, 17, 53 too; 11 and 50 are refitted on the pooled caudate
   histogram (window [50, 100]), then 18, 54, 17, 53 on the pooled one (window [50, 90]), each as step 3.7 (its own
   atlas histogram; the pooled histogram's peak) with the lines `<Name> (<l>): linear fit = %2.2f x + %2.1f (peak =
   %2.0f), gca=%2.1f` or the rejection line; a fit there makes the label computed. A pooled histogram or a label's
   atlas histogram without a peak: FS-1413 (that label's fit is rejected). (**Observed** by track A on its
   renormalisation case: the same output with and without the variable.)
5. Every label not computed (all label numbers in ascending order): scale 1, offset 0; its atlas histogram's peak,
   when it has one: `gca peak <Name> = %2.5f (%2.0f)` and `P_l` := that position (labels without one print nothing
   and keep `P_l`, 0 when never set).
6. `not using caudate to estimate GM means`. The hemisphere pairs in this order: (4, 43), (2, 41), (17, 53), (3, 42),
   (11, 50), (8, 47), (7, 46), (18, 54), (10, 49), (12, 51), (13, 52), (28, 60): when exactly one is computed, the other
   takes its scale, offset and `P`, becomes computed and prints `setting label <other> based on <computed> = %2.2f x
   + %2.0f: %2.0f` (scale, offset, `P`).
7. The **class means** (single-precision sums in the list's order): grey matter over the computed of 17, 53, 18,
   54, 3, 42; white matter 2, 41; CSF 4, 43, 14, 15; the mean scale and the mean offset each (none computed: 1 and 0):
   `estimating mean gm scale to be %2.2f x + %2.1f`, then `wm`, then `csf`.
8. In this order: 3 not computed with 2 computed: 3 takes the grey-matter means, computed, `P_3 := P_3 s + o`. 8 not
   computed: the grey-matter means, `P` likewise, `setting left cbm cortex = %2.2f x + %2.2f`; 47: `setting right cbm
   cortex = ...`. 42 not computed with 41 computed: the grey-matter means. 11 computed: 26 takes 11's scale and
   offset (computed, `P_26` likewise); 50 computed: 58 takes 50's. 5 not computed with 17 computed: 17's; 44 with 53:
   53's. 24 and 72 take the CSF means (computed). Then every label still not computed, by its class: CSF {1, 4, 5,
   14, 15, 24, 40, 43, 44, 72, 75, 76}, white matter {2, 7, 16, 41, 46, 77 to 82, 186, 187}, grey matter {3, 8 to 13,
   17, 18, 26, 42, 47 to 54, 58}: that class's means, computed; every label not computed before this step then gets
   `P := P s + o`.
9. **Too bright**: in label order, 12, 13, 51, 52: a pallidum (13, 52) whose `P` is at least 0.97 `P_2` or 0.97 `P_41`
   gets `P' = 0.97 (P_2 + P_41) / 2` (the sum and `P'` in single precision, `P' / P` in double, the new scale stored in single), a putamen (12, 51) the same with 0.9; `<Name> too bright - rescaling by %2.3f (from
   %2.3f) to %2.1f (was %2.1f)` (`P' / P`, the old scale, `P'`, `P`); its scale times `P' / P`; `P := P'`.
10. `saving intensity scales to <base>.label_intensities.txt` and the file (§3.6); it cannot be made: `mri_ca_register:
    could not open intensity tracking file <file>` (status 255). With the environment variable `EXIT_AFTER_INT` set the
    program ends here, status 0 (**observed**, track A's renormalisation case: right after the file is written).
11. **The atlas's class means change**, per node-grid point (x outermost, then y, then z): each class's mean `μ`
    in this frame (the other frames' means unchanged) becomes `max(0, μ s_l + o_l)` (its label's scale and offset;
    `μ`, `s_l` and `o_l` the single-precision values, the product and sum in double). Then **the order is kept**: the classes sorted by
    their mean before and after (ascending; a stable sort: equal values keep the order they stand in, the class order
    at the first sort, the previous ranking's order at each re-sort). **The ranks compare the means rounded to single
    precision** (MUST; relay 32, track A's relay 69: two classes whose means round to the same `float` are equal,
    although their double values differ; ranking the doubles changed two nodes' corrections on ds000005-sub-01), while
    the means themselves and the corrections below are computed **and kept** in double (a corrected mean stays a
    double from one correction to the next; only the ranking compares it rounded to single precision); scanning the
    ranks from the lowest, at the first rank `r` whose **label** differs before and after (the ranks compare labels
    only: two classes of one label that change places are no change; the ranking before is made once, before any
    correction, and never re-sorted): `i` is the class at rank `r` of the ranking after, and `j` is the class at the
    **lowest rank of the ranking after** (as it stands, scanned from its rank 0) whose label is the label that held
    rank `r` before (MUST; relay 34, the clean room's item 219: when that label has several classes at the node, as
    label 0 has after `-LH`, `-RH` or `-NOCEREBELLUM`, §4.11, `j` may stand below `r`, and it is not necessarily the
    class that held rank `r` before; on recon-all's path a node holds one class per label, so `j` is that class):
    `p_i`, `p_j` the priors of their labels at the node-grid point's own prior point
    (§3.3's rule; both below `FLT_EPSILON` in magnitude: no more corrections at this node); `λ = p_i / (p_i + p_j)`, `δ_j = (μ_j − μ_i) λ`, `δ_i =
    (μ_i − μ_j) (1 − λ)` (so both move to their prior-weighted mean `λ μ_i + (1 − λ) μ_j`), except that when both are
    below 1 in magnitude the larger (`δ_j` when `|δ_j| > |δ_i|` and `|δ_j|` is at least `FLT_EPSILON`, else `δ_i`
    when `|δ_i|` is at least `FLT_EPSILON`) becomes ±1 (its sign kept); **a `δ` below `FLT_EPSILON` (2⁻²³) in
    magnitude counts as 0 here and is never made ±1** (MUST; relay 34, the clean room's item 217: two means moved to
    their weighted mean differ afterwards by a few units of the double's last place, their single-precision ranks
    are equal, and the rescan may stop at them again; the tiny `δ`s then move them by those few units and nothing
    more; read as "not 0", that rescan moved one of them by 1, the clean room's 48 differing class means on
    ds000005-sub-01; rounding each corrected mean to single precision instead hid most of them, 27 left in the last
    bits); `μ_j −= δ_j`, `μ_i −= δ_i` (a non-finite `δ`: no more corrections at this node); re-sort and rescan from
    the lowest rank; after the 11th correction no more at this node. Then each class takes its new mean (a label whose scale is
    below `FLT_EPSILON` in magnitude keeps its old one). Computed in double precision, stored as `float` (the ranks'
    single-precision comparison above is MUST; FREE beyond that). Registrations 2 to 4 use these means.
12. `GCAmapRenormalizeWithAlignment() took <minutes> min` *(time)*.

What moves the result (MUST): the alignment list and its windows, the rejections, the fit's scale (offset 0), the
copy rules and class means, the too-bright rule and the order keeping; FREE: how the histograms are built and searched
(within the band: the scales printed with two decimals should agree on recon-all's heads).

### 4.9a The renormalisation with a linear transform (`mri_ca_label -align <image> <affine>`; the registration program's `-align`)

Not used by recon-all or fMRIPrep. The same function as §4.9, but no morph has been found, so **each structure is first moved onto the image by an affine of its own**, found by a least-squares search (S. Periaswamy and H. Farid (2003), *Elastic registration in the presence of intensity variations*, IEEE Trans Med
Imaging 22:865-874: one affine and one contrast scale for the whole structure, no smoothness term). Everything not named here is §4.9's, its messages included.

**Checked** (relay 49, the spec writer's model `validation/investigations/freesurfer-mri-ca-label-spec-check/linear.cpp`, closed): with the atlas as `mri_ca_label -align` prepares it (`specs/mri_ca_label.md` §4.2: its means averaged twice first), every line of FreeSurfer's program from `renormalizing input #0` to the last structure is
equal, matrices to five decimals and voxel counts included (**observed**: §9a.1 below).

**Two volumes** of the image's type and grid, both 0 at the start: `S`, a structure, and `N`, its voxels' labels, **which keep their voxels from one label to the next** (MUST: where a rule below leaves a voxel alone, it still holds what an earlier label wrote).

**The voxel's place in the atlas, exactly (MUST)**: the atlas voxel `((L_i1 ⊗ x ⊕ L_i2 ⊗ y) ⊕ L_i3 ⊗ z) ⊕ L_i4` per axis, **every product and sum in single precision**, over the spacing, `nint`. (With the sums in double one voxel of a structure of 19,000 falls on the other side, and the matrices of the white matter and of the left cerebellum change in the third decimal.)

**The structure's volume with context `c`** (`B(S, N, l, c)`), each voxel `v` (its prior point and node-grid point as just said, §3.3; the most probable label the later stored of equal ones):
1. outside the prior grid: `S` 0 (`N` alone); a prior point without labels: both alone; a most probable label other than `l`: both 0; no class of `l` at the node-grid point: both alone; else `S` the mean of that class, the **last** one of the node where it has several of `l` (after `-lh`, `-rh`, `-nocerebellum`) (stored in the image's type: rounded, 0 to 255 for bytes) and `N` `l`.
2. For `c > 0`: every voxel that is 0 in `S` after 1 and has a voxel above 0 (as 1 left them) within `c` on every axis (a cube of `2 c + 1`; with several inputs the FIRST input's volume is asked, for every input: seen where a structure's second mean is 0), whose own most probable label, of whatever kind, has a prior of at least 0.25 and a class at the node-grid point: `S` that class's mean, `N` that label (all judged on the state after 1).

**Per label `l`, in place of step 3.1:**

1. `c` = 3 for 17, 53, 18, 54, 11, 50, 12, 51, 13, 52; 0 for 3 and 42; 5 for 2 and 41; 2 for the others. `B(S, N, l, c)`.
2. Every voxel whose `N` is a label already *computed* in this pass: `S` times that label's scale (in double, plus the offset 0, stored as step 1 stores).
3. For 17 and 53: `S` 0 where `N` is 4, 43, 5 or 44. For 2 and 41: `T = B(0, none, l, 2)` on an empty volume; the rim `Q = S - T` (bytes, wrapping: -1 is 255); `T` eroded six times (the 3 x 3 x 3 minimum); `S = T + Q`, cut at 255.
4. `aligning <Name>`; `M` the voxel-to-voxel matrix of a volume to itself (`specs/freesurfer-volume.md`'s `MRIgetVoxelToVoxelXform`: the identity but for the last bits of the two geometry matrices' product, which stay in it). For every label but 3 and 42, `M` refined by **the search** below (3 and 42: `mri_ca_label` leaves `M` as it is; the
   registration program takes the matrix kept for the same side's white matter when that label was computed). With `mri_ca_label -bigventricles`, 4 and 43 first take a start of their own: `specs/mri_ca_label.md` §5.18.
5. `d` = the determinant of `M`; for 4 and 43 a `d` strictly between 4 and 8 counts as 1. `det = %2.3f, M=` and the matrix (`specs/freesurfer-maths.md` §8.6). `d < 0.25` or `d > 4`: `invalid transform detected (det=%2.4f) ` (a blank at the end) and `M` as at the start of step 4.
6. For 2 and 41: `S = B(S, none, l, 0)`, eroded twice. For the others: 17 and 53 get 128 back where step 3 put 0; then `S` eroded `c + 1` times.
7. `S` moved by `M` (`MRIlinearTransform`: each voxel samples `S` trilinearly at `M⁻¹ v`); the voxels at or above 1 are the structure's: step 3.2 goes on with them (values of 0 and border voxels left out).

**The search** (`S` the source, the image `I` the target, `g` the image's largest value):

1. The voxels `p_1 ... p_n` of `S` with a value from 1 to `g + 1`, slices outermost, then rows, then columns; their bounding box, widened by one voxel on each side where the volume goes on.
2. At most 30 rounds, each: (a) `J`, a volume of the image's type: for each voxel of the box, the point `M (x, y, z, 1)` (`float`, §8.1's product); outside `[0, extent - 1)` on an axis 0, else `I` sampled trilinearly there; stored in the image's type (**rounded** to a byte).
   (b) Over the voxels in order, with `s = S(p)`, `j = J(p)`, the halved differences `f_x = (S(x + 1, y, z) - S(x - 1, y, z)) / 2` and likewise `f_y`, `f_z` (a voxel of the structure on the volume's face reads past it: memory), **the differences in single precision**, everything after them in double: the 13 numbers
   `k = (x f_x, y f_x, z f_x, x f_y, y f_y, z f_y, x f_z, y f_z, z f_z, f_x, f_y, f_z, -s)` and `r = ((((s - j) - s) + x f_x) + y f_y) + z f_z`; `A_ab ← (float)(A_ab + k_a k_b)` and `b_a ← (float)(b_a + k_a r)`, from 0; then each divided by `(float) n`. (**The sums are kept in single precision**: with double sums the last matrices differ. MUST for the same lines.)
   (c) `u = A⁻¹ b`: the inverse of the 13 x 13 matrix (`specs/freesurfer-maths.md` §8.8: `vnl_qr<float>`), the products and sums in `float`; no inverse: `u` the identity's (`u_1 = u_5 = u_9 = u_13 = 1`, the others 0).
   (d) `U` the matrix with the rows `(u_1, u_2, u_3, u_10)`, `(u_4, u_5, u_6, u_11)`, `(u_7, u_8, u_9, u_12)`, `(0, 0, 0, 1)`; `M ← M U` (`float`).
   (e) The point `(128, 128, 128)` through `U` (`float`); when its squared distance from itself is below 0.01: `final contrast scaling = %2.2f` (`u_13`), end.
   After the 30th round it ends without a line.

**What else differs from §4.9:** step 3.5's share is 0.03 (`peak_threshold=0.030000`); step 3.6 rejects a label (not 4, 43) whose overlap is not above 0.001: `overlap = %g, overlap_threshold = %g`, `insufficient overlap %2.4f in histograms - rejecting`.

**9a.1 The runs compared**: `mri_ca_label -align norm.mgz transforms/talairach.lta <RB_all_2020-01-02.gca> out.mgz` with `EXIT_AFTER_INT` set, which ends the program after the first renormalisation (status 0; 27 minutes beside other jobs, FreeSurfer's one thread): on ds000005-sub-01 (274 lines) and ds005003-sub-RS001 (273 lines) the model's lines are FreeSurfer's, every one.

**Where the time goes**: the box's samples and the 13 x 13 sums (182 products a voxel) in every round, 27 labels: about a minute and a half in a plain model at one thread. The sums must be made in the voxels' order for the same bits; the samples and the 13 numbers of each voxel may be made on any number of threads, and the 91 different sums side by side (the
matrix is symmetric), each in order.

### 4.10 The morph's inverse (`-invert-and-save`; §4.9 with `-L` only)

Not used in recon-all's call (relay 30: §4.9 uses the affine's map there, FS-1482). Three `float` volumes on the input's grid (its extents) hold, per voxel, a prior-grid index `(i, j, k)` (the node
coordinates, not atlas voxels): every node `p = (i, j, k)` that is not position-invalid (z outermost, then y, then x, the sums in single
precision: MUST for bit-equal output) puts `i`, `j`, `k` and a weight of 1 trilinearly around its current position, clamped into the volume (below 0
to 0, at or past an extent to the extent − 1; **one between extent − ½ and the extent adds nothing**, on any axis: its nearest
voxel is past the last; one between extent − 1 and extent − ½ gives both its corners' shares to the last voxel); each voxel with weight is divided by its weight and is a *control*
voxel unless its weight is below 0.1. The other voxels are filled from the control voxels, each volume on its own: the
Voronoi diagram, then at most 50 passes of the soap bubble with a minimum change of 1 (`specs/freesurfer-filter.md`
§24: layers outward from the controls, then 3 × 3 × 3 means; FREE within the band: any fill that gives each voxel the
index of the atlas point nearest to it in the morph). An input voxel `v` then maps to the atlas voxel `s_p · (i, j, k)`
read at `v` (whole voxels: no interpolation), and to the prior point `nint` of that over `s_p` through the atlas's
coordinates (§3.3; with recon-all's atlas, `nint(i, j, k)`), clamped to the prior grid; a voxel whose prior point
falls outside before the clamp belongs to no structure (§4.9 step 3.1). Its node-grid point: §3.3's.

**`-invert-and-save`** (§2.5) writes these volumes as a morph: a grid of the input's extents (spacing 1, `exp_k` 0,
type 2, every label 0, no affine tag), whose node at voxel `v` has as original and current position the three
volumes' values there and as node coordinates their integer parts; its first geometry is the atlas's, its second the
input's (§3.5's layout, `specs/freesurfer-io.md` §145's writer).

### 4.11 The other stated options' methods (relay 33, the clean room's item 211; MUST unless marked)

None of these is in recon-all's call; each is stated so that a clean room can implement it rather than refuse it. The
places are in the program's order (§4.2, §4.5): the atlas read (§4.2 step 1), the affine (step 2), no variances
(step 3), the covariance regularisation (step 4), the nodes made (step 5), the mean regularisation (step 6), then the
registrations.

**`-LH`, `-RH`: one hemisphere's labels removed from the atlas.** `-LH` keeps the left hemisphere (it removes the
right one's labels), `-RH` keeps the right (it removes the left one's). The left hemisphere's labels are 2, 3, 4, 5,
7, 8, 10, 11, 12, 13, 17, 18, 26, 28, 30, 31 (cerebral white matter and cortex, lateral and inferior lateral
ventricle, cerebellum white matter and cortex, thalamus, caudate, putamen, pallidum, hippocampus, amygdala,
accumbens, ventral DC, vessel, choroid plexus); the right's are their counterparts 41, 42, 43, 44, 46, 47, 49, 50, 51,
52, 53, 54, 58, 60, 62, 63. Right after the atlas is read (before step 1's `freeing gibbs priors...done.`), first the
left hemisphere's removal (`-RH`), then the right's (`-LH`), each as follows (nothing is deleted: labels are
rewritten in place, and every count stays):

1. Every class (node grid, §3.3) whose label is one of the hemisphere's becomes label 0 (Unknown) with every mean 0;
   its covariance and counts are kept. A node-grid point may then hold several classes of label 0.
2. Then every prior point, x outermost, then y, then z: its **most likely label** is the first stored label whose
   prior is strictly larger than every earlier one's, starting from 0 (so the first of equal largest priors wins, and
   a point whose priors are all 0 or below has label 0; unlike §4.3's rule). When that label is one of the
   hemisphere's, the node-grid point holding the prior point (§3.3) is reduced to **one class**: its first stored
   class, given label 0 and every mean 0 (its covariance kept), and the prior point to **one label**: its first stored
   entry, given label 0 (its prior kept). Otherwise each of the prior point's entries whose label is one of the
   hemisphere's becomes label 0 (its prior kept). (A node-grid point holds 8 prior points with recon-all's atlas; one
   of them suffices to reduce it.)
3. The atlas's flags gain the bit `0x20` (`-RH`: no left hemisphere) or `0x40` (`-LH`: no right); they matter only
   to `-write_gca`'s file and to steps that are not stated here.

Every later step sees the rewritten atlas as it stands: a lookup of a label's class at a node-grid point (§3.3, §4.3,
§4.9) takes the **first** class of that label in the stored order; the steps that go over a node's classes (§4.2
steps 4 and 6, §4.3's search, §4.8, §4.9) count the label-0 classes like any other. **`-RH` also prints** (standard
output), once the morph is made or read (after `writing <base>.status.mgz`, before `-INSERT`'s work), `mapping by transform (<a>, -1, -1) --> (<x>, <y>, <z>) for rgb writing` (with `-L` or `-X` the point goes through that morph's inverse, which holds nothing there: `--> (0, 0, 0)`):
`<a>` = `nint(0.4 W)` (`W` the atlas volume's width, §3.3: 102 for recon-all's atlas), and `(<x>, <y>, <z>)` the
input-to-atlas matrix of `-T` (§3.4, as read, not inverted) applied to the point `(<a>, −1, −1)`, each coordinate
rounded to the nearest integer (FREE: the product's precision); nothing else changes.

**`-NOCEREBELLUM`: five labels removed from the atlas**, right after `-LH`/`-RH`'s removals: the labels 16
(brain stem), 8 (left cerebellum cortex), 7 (left cerebellum white matter), 46 (right cerebellum white matter), 47
(right cerebellum cortex), in that order, each as `-LH`'s step 1 (its classes become label 0 with means 0) and every
prior entry of that label becomes label 0 (its prior kept); no node-grid point or prior point is reduced, and no flag
changes.

**`-B <σ>`: the input blurred once**, after step 3 and before step 4 (the input is read and masked by `-mask` before
§4.2, so the blur comes after the mask): the input convolved, each frame, as `specs/freesurfer-filter.md` §9's
Gaussian convolution of a volume into one of its own type, with §9's kernel of σ voxels and at most 100 taps: along
x, then y, then z, each pass storing its result in the input's type (for recon-all's bytes: each value rounded to the
nearest integer after each pass; a byte or float input takes the nearest voxel of the line for the taps past its
ends). Every later step (the registrations, their own blurs of §4.5 step 3, the
renormalisation of §4.9, the label term, `-VF`) reads the blurred input. `|σ|` below `FLT_EPSILON` (2⁻²³): no blur. A negative σ:
the kernel is the single weight 1 (§9), the input unchanged. (FREE within the band: the kernel's truncation, as §4.5
step 3; MUST: σ, the place, and the result stored in the input's type.) **A 16-bit unsigned input is not blurred** (FS-1486; relay 34, the clean room's item 216): each of the three passes refuses that type, printing §2.7's C-style error `MRIconvolve1d: unsupported dst pixel format 10` (standard error), and the input stays as it was, so `-B` changes nothing; every blur of §4.5 step 3 does the same to such an input (three such lines per blur). **(Observed**, `ushort_blur.py`, ds000005-sub-01 with `-levels 1 -N 1`: the 16-bit input's morph with `-B 1` is byte-identical to its morph without it, with 15 error lines against 12: three for `-B`, three for each registration's one blur; and its morph with the default σ of 2 is byte-identical to its morph with `-S 0`, no blur at all, while the byte input's morphs with σ 2 and with `-S 0` differ**)**. The same values given as 16-bit voxels and as bytes, both unblurred (`-S 0`), give different morphs **(observed**, the same runs**)**: another difference between the two types, not stated by this spec (§9).

**`-scale_smoothness <k>`** (`k` read as an integer: `0.5` gives 0): every registration runs **two passes** instead
of one (`npasses = 2`), and `k` sets whether the smoothness weight is scaled by the averages.

- Each pass is §4.5's whole schedule: `#pass# <n> of 2 ************************` (`<n>` 1, then 2), the six levels with
  the averages from 256 again (256, 64, 16, 4, 1, 0), each level's reset of the original positions at the reset
  averages (§4.5 step 2: so once in each pass), its sub-levels (`#GCAMreg# pass <n−1> ...`) and descents. The second
  pass starts from the first's final positions; the labels are not recomputed between the passes (only at the
  registration's start, §4.3), and `enabling zero nodes` is printed in the first pass only.
- `k` other than 0: the smoothness weight `λ_S = λ_S(base) / (a + 1)` at each level, as by default, in both passes.
- `k` 0: `λ_S = λ_S(base)` at every level of the first pass (no division by `a + 1`), and after the first pass the
  base smoothness weight and the elastic weight are divided by 4 and the distance weight by 16 (FS-1484), so the
  second pass runs with `λ_S(base) / 4` at every level. At the registration's end the smoothness and elastic weights
  are restored to their values before it; the distance weight is not (FS-1484; it is 0 unless `-DIST`, §2.3).

**`-RESET`: the original positions reset twice more**, beside §4.5 step 2's resets at each registration's last level:
(1) once before registration 1, after step 6 (and before `-ri`'s scales and the first registration's settings);
(2) before the last registration (the one with the label weight 0, registration 4 in recon-all's order), after its
labels are recomputed (`Starting GCAMcomputeMaxPriorLabels()` and its `label assignment complete` line, §4.3) and
before `Morphing with label term set to 0 ...`; only when that registration runs (a label weight above 0 before it).
Each: the current positions become the original positions (`φ⁰ := φ`); the original volumes of §4.4's barrier stay
the affine placement's (as at every reset); a valid node whose original area (§4.4.1) is 0 or below becomes
area-invalid (none with an affine of positive determinant, whose original volumes are all above 0). Nothing is printed
(the parsing's `resetting metric properties...` only). In recon-all's order the first reset changes no position (no
step moves a node before registration 1).

**`-ri <file>` (`-read_intensities`), up to 100 files: label scales and offsets applied before registration 1**,
after `-RESET`'s first reset and the first registration's settings, before registration 1. For each file in the
command line's order: `reading label scales and offsets from <file>`, then `reading intensity scales from <file>`;
every label 0 to 5,307 starts at scale 1 and offset 0; a file that cannot be opened ends the program
(`mri_ca_register: could not open intensity tracking file <file>`, §2.7's form: a C-style error, so the C library's text for the failed open comes first, e.g. `error: No such file or directory`, as the clean room's item 216 read it; status 255); each line (as
`specs/freesurfer-core.md` §10's line reader gives it, at most 1,023 bytes: empty lines and lines starting with `#`
skipped, `#` and what follows dropped) is read as an integer label, one word (the name, ignored), the scale and the
offset (a fifth number, the peak, may follow and is ignored; §3.6's lines have this form), sets that label's scale and
offset, and prints `label <name> (<label>): %2.2f + %2.1f` (the name as §3.8 gives it for the label read, the scale,
the offset). A line whose fields cannot all be read, or whose label is outside 0 to 5,307: FS-1483. Then per label the
**mean over all the files** (single precision: the scales summed in the files' order, then divided by the file
count; a file without a line for a label contributes 1 and 0), and these scales and offsets are applied to the atlas
as §4.9 step 11 for the first frame (every class mean `μ` of the first frame becomes `max(0, μ s + o)`, then the
order of each node-grid point's classes is kept by step 11's rank correction), with no other message. With
`-align-after`, §4.9's renormalisation after registration 1 then starts from these means.

**`-write_gca <file>`: the atlas written after the renormalisation by structure alignment**, only with
`-align-after` (and `-align`, not stated): right after §4.9 (its `GCAmapRenormalizeWithAlignment() took ...` line),
before registration 2 (`noneg pre`), `writing normalized gca to <file>...`, and the atlas as the program then holds it
(after the removals, §4.2 steps 3, 4 and 6, `-ri`, and §4.9 step 11). Without either option the file is never
written (only the parsing's message); with `EXIT_AFTER_INT` the program ends before it (§4.9 step 10). The layout is
the one §3.3 reads (`specs/freesurfer-io.md` §132 items 2 to 7), written big-endian, as a **gzip** file (RFC 1952, the format zlib's gzip file functions and `gzip` write: it starts with the bytes `1f 8b 08`; not a bare zlib stream; relay 34, the clean room's item 218; the compressed bytes FREE, the content MUST) when the name
holds `.gcz` anywhere:

1. the version `5.0` (`float`), the prior spacing and the node spacing (`float`), the prior grid's three sizes and
   the node grid's three (`int`), the input count and the flags (`int`; bit 0 always set, as the neighbour
   statistics were dropped at §4.2 step 1, and `-LH`/`-RH`'s bit);
2. per node-grid point (x outermost, then y, then z): the class count and the total training count (`int`), then per
   class its label (`int`), its means (one `float` per input) and its covariance's upper triangle (row by row,
   `float`); no neighbour statistics;
3. per prior point (x outermost): the label count and the total training count (`int`), then per entry its label
   (`int`) and its prior (`float`);
4. the tagged section: the tag `0xab2c` (`int`); the type tag 2, the count 1 and the atlas's type (`int`s); for a
   FLASH atlas the parameters tag 1, the count 3, and per input its TR, flip angle and TE (`float`); when the atlas
   held a colour table, the tag 4 and the table in `specs/freesurfer-io.md` §13's binary form; the geometry tag 3 and
   the direction cosines x, y, z (each R, A, S), the centre (R, A, S) (`float`), the atlas volume's width, height
   and depth (`int`) and its voxel sizes (`float`).

A file that cannot be made prints `GCAwrite(<file>): could not open file` as a C-style error without an `errno`
line (`specs/freesurfer-core.md` §2: `error: ` and the text) and the program goes on (no error status).

**`-VF <file>`: the vector field**, written after the last registration, right after `writing output transformation
to <morph>...` and before the morph file (§3.7's layout): one line per node, x outermost, then y, then z (every node,
the invalid ones included), `%f %f %f %f`: the node's current position minus its **original** position (in voxels,
double precision; the original positions are those of the last reset, §4.5 step 2: the start of the last level of
the last registration, so the field is that level's motion, as §3.5's file holds), and the mean of the **node's own
class** (§4.3: the class its label was given at the start of the last registration) in the **first frame**, as the
atlas holds it then (after §4.9 and `-ri`), or 0 when the node has no class. A file that cannot be made: FS-280.

### 4.12 `-uncompress`: squeezed nodes relieved during the descent (relay 56, for the second chain's relay 47)

A node is **squeezed** at the ratio `q` when it is valid (neither position- nor area-invalid) and one of its two volumes (§4.4.1; one whose original volume is below 1e-15 left out) over its original one, a single-precision quotient, is **below** `q`. `q` is `-rthresh`'s number: 0.1 without one, or 0.000001 with `-align`, `-align-after`, `-align-cross-sequence` (whichever of the four stands last on the line decides).

**When a relief runs**: before the RMS of §4.6 item 1; after **every** step's move, before the fold retries of §4.6 step 4 (so a retry starts from the saved positions and what the relief did is gone, and **it moves along the relief's last direction**, which stands in the nodes in place of the step's); at every switch from momentum to searched steps. Likewise what a momentum step takes as `Δ_last` after a relief is the relief's last move. One rule of the descent changes with `-uncompress`: a step with `c ≤ 0` is undone, but the end mark stays as it is (§4.7's exact rule, item 2: no `e := 1`).

**The relief** (nothing, and no line, without a squeezed node):
- Weights, averages and borders as in §4.7's fold descent (the Jacobian term alone with `λ_J` 1, no averaging, the length limit, the borders; `-MAP`'s and `-LIKELIHOOD`'s weights stay as there: **their direction takes the slope of the image itself, not of the blurred one, and leaves out the nodes the label term marked in the step before**, as nothing clears the marks here; `-DIST`, `-area` are 0), but **the folding rule stays the registration's** (1 by default: the search's scan ends at a candidate that folds, and the refinement keeps none that does). The barrier's `k` stays the registration's 20 (`-K`): the function sets a `k` of its own, 5, that nothing reads.
- ` starting rms=%2.5f, compressed=<n>, removing compressions in lattice....` (a blank first).
- Rounds from 1, at most 150; the first is a searched one ("O"):
  1. the direction; its longest length over all nodes, `m` (`double`; below 1e-15: 1);
  2. a searched round: the step search (§4.7, `a` = 0) **around `d = min(0.1 v, 0.01 v / m)`**, `v` the smallest of the atlas's three voxel sizes (1 mm for recon-all's atlas; not the nodes' spacing). As the scan's sizes are `d / 2560` times powers of 4, `m` moves every candidate: **this `d` is what makes FreeSurfer's step sizes** (checked, relay 57: from the second chain's six squeezed morphs, whose longest direction is the limit 0.3, so `d` = 0.0333, scan's best 0.8533; the parabola's place from energies in numpy is within 0.01 to 0.35 % of FreeSurfer's six first steps, 1.084195, 1.356349, 0.889555, 0.890778, 0.875531, 1.119295: an energy that is off by 1e-7 moves it that far); a fixed round ("F"): the step `0.1 v` (1e-6 when that is smaller), with the momentum of §4.6 (0.9 times the last move: only a search clears it);
  3. the move, the RMS (these weights), the count of squeezed nodes. When nodes are negative now, none was when the relief began and the folding rule is exactly 1, the move is taken back (subtracted, the momentum cleared) and RMS and count are the last round's;
     **The count of folded nodes is not made again after that** (FS-2466; relay 60, seen by the second chain): when the relief's LAST round was taken back, the step that called the relief still finds folded nodes in the count, so §4.6 step 4 tries the step again from the saved positions (along the relief's last direction) although nothing is folded: the relief is lost, and often the step with it. A round of the relief after a taken-back one is not touched: each makes the volumes and the count anew.
  4. `  iter <i>, <O or F> dt=%2.6f: new compressed <n>, old_compressed <n>, delta <old - new>, rms=%2.5f`; with no squeezed node left the relief ends;
  5. `c = 100 (r_before - r) / r_before`. **When `c` is below the registration's tolerance and `delta` is 0 or less**: after a searched round `switching integration type to fixed` and fixed rounds follow (their count from 0); after a fixed round the small rounds are counted, and from the third in a row on (a first and a second change nothing, not even the kind of round): when no round since the last switch **to searched rounds** (or the start) was a good one, the relief ends after this round (the switch to fixed rounds does not clear a good one before it); in any case `switching integration type to optimal`, searched rounds follow. Any other round is a good one and sets the small rounds to 0 (a switch does not).
  6. After the eleventh fixed round since the last switch to them: `switching integration type to optimal`, searched rounds, no good round so far (also when item 5 has just said the same).
- Then the registration's own weights, step and settings come back.

With a log file (`-W`): `starting: ` and, when any count is not 0, `<n> nodes compressed > 0.5, <n> > 0.25, <n> > .1, <n> > 0.025` (the squeezed nodes at these four ratios); at the end `ending <i>: ` and the same (an empty rest of the line when all are 0).

### 4.13 `-align` (without `-no-re-init`): a new linear start from the structures' affines (relay 56, for the second chain's relay 47)

After the renormalisation of §4.9a and the array file, **when no `-L`/`-X` morph was given** and `-no-re-init` was not: the nodes are drawn towards where their structures' affines put them. No line says that it begins. `M_l` is the array's transform of label `l` (voxel to voxel, §4.9a: the labels whose fit was kept, without 3 and 42; the first of a label counts).

1. The nodes' spacing becomes the atlas's prior spacing and the log (with `-W`) gets `0000: dt=0.000000, rms=%2.3f, neg=<n>, invalid=<n>`.
2. **The targets**, once: each node whose label (§4.3) has a transform: `t = M_l φ` (the position as `float`s, §8.1's product); the others have none (they are carried along). **FreeSurfer loses them after the first linear step (FS-2460, relay 57)**: it keeps a node's target in the place where it puts positions aside when it computes the barrier's volumes anew (4.1's last paragraph), so from then on every target **is the node's own place at that moment**.
   So of FreeSurfer's start only **one linear step** is left, a tenth of the way (`T` below); the second finds `T` = the identity to seven digits, its gain is below the limit, and what follows (the steps of the nodes on their own, the undone linear steps) moves nodes by the smoothness and the Jacobian term alone: 0.006 voxels at most on the made head, where the linear step moved them by up to 0.12 and the targets lay up to 3.3 away. `reproduce` as FreeSurfer; by default (rule D, measured on 2026-12-27) the targets stay what this item made them, noted. (With the targets kept, where all drawn nodes lie in one plane the plain pseudo-inverse pulls the open direction towards 0: the least change of the identity, `T = I + (V - U) U⁺`, does not; the second chain's default takes that.) Measured with a copy of FreeSurfer's program that keeps them, recon-all's call with `-align` in place of `-align-after`, on the six recorded heads: the RMS that registration 1 starts from is lower on all six (0.777 for 0.781, 0.790 for 0.828, 1.030 for 1.062, 0.890 for 0.926, 0.834 for 0.938, 1.069 for 1.086), no node is turned over in either way; with the targets kept the start takes 6 to 112 steps in place of 4 or 5 and moves nodes by up to 1.7 to 25 voxels (FreeSurfer's: 0 to 2.3; on two heads its only step is undone and nothing moves). Not measured: what the whole registration makes of the better start.
3. The current positions become the original ones, with the volumes at them (`φ⁰`, and `a⁰` for the smoothness; the barrier's as in 5).
4. **Levels**: the averages `a` = 256 (`-A`), divided by 4 after each level (whole numbers), while they are 1 or more and at most `-LEVELS` + 1 levels are done. In a level, over and over:
   1. **Linear steps**, until one gains 0.1 times `-tol` (percent) or less: `T` the least-squares affine from the nodes with a target (their positions now) to their targets: `T = V U⁺`, `U` and `V` the 4 x n matrices with a last row of 1 (n in the nodes' order, x outermost), `U⁺` `specs/freesurfer-maths.md` §17.5's "SVD pseudo-inverse", everything in `float` (another least-squares solution differs in the last digits only); its last row set to `0 0 0 1`; then **`T := 0.9 I + 0.1 T`** (0.9 and 0.1 as `float`s). The RMS before, with the smoothness weight 0; every node (all, whether it has a target or not) `φ := T φ` in `float`; the RMS after, with the same weights;
      `c = 100 (before - after) / before` (`float`s). `c ≤ 0`: `rms increased - undoing step...`, every node moved by `T⁻¹`, the RMS shown is that with **all** weights, and `T` is the identity for the rest of this step (the update of `A` below). The line `<%04d>: dt=0.000000, rms=%2.3f (%2.3f%%), neg=<n>, invalid=<n>, LIN` on standard output (and in the log), its number one higher with each line and each step of 2, from 0. The label energy counts nothing here (no label term has run).
      **During the first level's first run of linear steps only**, after each one: the current positions become the original ones and **the barrier's original volumes `a⁰` are computed anew at them** (the exception to §4.4's "never recomputed"), the morph's affine `A` (what the file's affine tag holds) becomes `T A` (`float`), and `det of total affine transform updated to be %2.3f` (its determinant).
   2. **One step of the nodes on their own**: the direction `t - φ` for a node with a target, 0 for the others, plus the smoothness term with the base weight `λ_S` (2; not divided by the averages) and the Jacobian term; the length limit; the smoothing by `a` averages (the grid's faces keep their own direction, no step 7 of §4.7 here either); the step search with `d = dt₀` and, in its factor `(√a + 1)`, **`-A`'s 256 at every level**; the move; `-uncompress`'s relief. Its change `c = 100 (before - after) / before` with all weights (`float`s). Its line (`..., PA, navgs=<a>`) goes to the log only. While `c` is above `-tol`, back to 1 (its linear steps then never touch the original positions, `a⁰` or `A`).
5. The step `dt₀` is set back; the line numbers go on into registration 1's snapshots. Then the atlas's means are regularised (§4.2 step 6), and what follows is the program's usual way.

**A linear step undone after the first run** (relay 60, the second chain's 520): nothing special becomes of the targets. In `reproduce` they stay the places the nodes had when the first run's last linear step was over (undone or not), and `T` is taken towards them as always. What can follow is large all the same, and it is made of last digits: the nodes then differ from their targets by the rounding of `T φ` and `T⁻¹ φ` alone (1e-6 to 1e-5 voxel), so do the smoothness term's displacements, and the step of the nodes on their own multiplies that by the largest step the search may take (7,798.78 with `-A 256`, FreeSurfer's choice whenever a direction of that size lowers the energy at all): 0.01 voxel after one such step, up to 6 voxels after two.
**(observed)** `-levels 2 -N 2 -FIXED -RH -align ...` on a made head of two images: FreeSurfer's lines go on from `0006 (0.066%)` to `0033`; with the affine's seventh digit changed eleven ways **FreeSurfer itself stops after `0004` in ten and after `0006` in one**: 1 run of 12 goes the long way. **On a head** (ds000228-sub-pixar008, `-FIXED -levels 1 -align -A 4 -N 3`): the plain run takes eight linear lines, to `0010 (0.005%)`; with the seventh digit changed four ways every run stops after `0003`, the nodes 0.36 to 0.37 voxel from the plain run's at the farthest, 0.16 on average, and 0.016 to 0.079 (0.007 to 0.029) from each other. So such a call tells nothing about a rule; a change of `-LL` does not show it, as it moves no node before the search.
**To have FreeSurfer's own way in `reproduce`, `T` must be its bits**: `U` and `V` of the nodes with a target in single precision; `U⁺` by VNL's **single-precision** SVD (`specs/freesurfer-maths.md` §17.5, the main package's `larmorx_core::vnl_svd_f32`) of `U`'s transpose (more rows than columns), its transpose taken; `V U⁺` by §8.1's product (single precision, the terms added in the nodes' order), the last row set, `0.1 T` and `0.9 I` in single precision, added. **(checked)** All twelve numbers of `T` equal FreeSurfer's in the four linear steps looked at (0, 2, 4, 6 of the call above, 125 nodes with a target); a double-precision least-squares solution is off by 2e-6 to 2e-5 and puts nodes 5e-6 to 9e-6 voxel elsewhere, which the next search multiplies.

With `-DIST` the linear steps' RMS leaves that term out; `-area` measures from the volumes of the morph's making, which this start does not move (the second chain's 506).

The morph file's affine tag then holds `A` as 4.1 left it. (Checked against numbers that a copy of FreeSurfer's program prints, relay 57: the targets, `T` and `A` of the first step, the search's centre and the averages.)

### 4.14 `-bigventricles`: the ventricles registered first (relay 56)

Right before registration 1 (after `-ri`'s and `-RENORM`'s changes): the image's voxels and places are mapped to the atlas, in everything below and in all three calls though the nodes move, by **the map of §4.9: the affine's own** (FS-1482: `L v / s_p`); only with `-L` or `-X` by §4.10's inverse of the morph as it was read. Then `registering ventricular system...` and the procedure below **three times**, with these settings: `λ_LL` 0.05, `λ_L` 0, `λ_S` 1, `λ_J` as given, tolerance 0.01 (%), 16,384 averages, searched steps only (no "both"), folding rule 0, no `-uncompress`, squeeze ratio 0.25. After the third: the settings come back, `!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!! resetting metric properties !!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!`, the current positions become the original ones (`φ⁰` and its volumes; the barrier's `a⁰` stay). One setting is **not** set back between the three: the descent's base step `dt₀` of the second and third call is the size of the last step of the call before.

**A. Where the ventricles are.**
1. `V` the mean of the two sides' lateral ventricles' (4, 43) global means (§4.2 step 6's), `C` that of the caudates' (11, 50); `s_V`, `s_C` the roots of the means of the two sides' variances (the label's prior-weighted mean variance; with several inputs the sum of its covariance row from the diagonal on: **FS-2198**, as in `specs/mri_ca_label.md`: `reproduce`; by default the variance alone). `θ = (V + C) / 2` as a `float`. `using threshold %2.1f from atlas ventricle (%2.1f +- %2.1f) and caudate (%2.1f +- %2.1f) distributions for initial ventricular estimate`.
2. **On the node grid**: each node whose label is a ventricle (4, 43, 5, 44, 14, 15) and where the image (trilinear at the node) is at most `θ`: its **most likely label** is the label of its prior point with the largest posterior (the first of equal ones), where the posterior of a label `l` of that prior point is read **where its place maps to**: `y` the nearest node's position **now**, `q` the prior point that the map takes `y` to (`y` as it is, not cut; nearest), `m` the node-grid point it takes `y` cut to whole voxels to; the posterior is `prior(l at q) density(l at m, the image's values at y)` (a class of `l` whose training count is 0 there counts as none: §4.3's nearest trained one; without any: 0), and where `q` does not list `l`: `0.01 / t`, `t` the training count of `q`, **without a density** (0 where
   `t` is 0; §3.3's rule for an unseen label is `0.1 / t`), all in `float` and over one sum that changes no order. In the first of the three calls `q` is the node's own prior point; in the second and third the nodes have moved (with the own point 478 of 1,958 voxels of `v.mgz` are others). A place that maps outside the grid: 0. A node whose most likely label is 4, 43, 5 or 44 goes into that label's own volume. Of each of the four, the largest 6-connected piece (`specs/freesurfer-filter.md` §22) is kept: the atlas's estimate `G` (a label without a node: `error: MRIsegmentFill: invalid segment #0` on standard error, up to four of them, and the program goes on).
3. **In the image**: every voxel, mapped by the inverse to its prior point, **that one rounded** (halves up) and then cut to its node-grid point (`floor(s_p p / s_n)`, clamped): the label whose class there has the largest density at the voxel's value (the first of equal ones; no priors): a ventricle's value goes into the ventricles' histogram, a caudate's (11, 50) into the caudates' (both of `ceil(largest value)` bins of width 1 from 0; **FS-20**: a value exactly at a bin's place is not counted in FreeSurfer, so on whole-numbered images both stay empty). The voxel belongs to the ventricles `X` when its prior point (the **nearest** one, halves up) lies in the grid, is in `G`, and its value is at most `θ`.
4. **The threshold**: both histograms' robust Gaussian fits (`specs/freesurfer-maths.md` §8, share 0.1) give `(V, s_V)` and `(C, s_C)` anew. `C < V + 2 s_V`: `C` is the atlas's again, `θ' = min(V + 3 s_V, (3 V + 2 C) / 5)`, `caudate distribution could not be robustly estimated - using atlas caudate (%2.1f) and ventricle density (%2.1f + 2*%2.1f) to set threshold %2.1f` (C, V, s_V, θ'). Else `θ' = (s_C V + s_V C) / (s_C + s_V)`, `using robust Gaussian fitting - new thresh at %2.1f (V: %2.1f +- %2.1f, C: %2.1f +- %2.1f, )`. `θ'` holds when it is below `θ + 4 s` (`s` item 1's `s_V`); otherwise `θ + 4 s`, `reducing threshold to %2.1f`.
   (With FS-20's empty histograms a fit is `0 +- 0.1`: always the first way, `θ'` 0.3.) (On an image of real numbers the ventricles' fit can reach below the histogram's first bin, FS-1721: FreeSurfer reads what lies in front of it in memory. On ds004173 with real numbers the peak is bin 22 and the window 34 wide, so twelve places below bin 0 are read: all of them 0 but one, which holds what an earlier, small block of the program left there (25). With that one number the fit is FreeSurfer's 22.0 +- 16.8, the same in every run; with empty bins 17.4, with the window cut to the histogram, the default, 13.9 (relay 59, a printing copy and §5.7's fit). It is memory: `reproduce` takes empty bins.)
5. `X` is eroded once (3 x 3 x 3 minimum), then **grown twice**, with `h` = 3 and `h` = 4, the threshold **cut to a whole number**: passes with a window of `w = 2 h + 1`: every voxel of the rim (`X` dilated once, less `X`) whose `w x w x w` neighbourhood (half-width `(w - 1) / 2`, whole; the image's edge repeated) holds no value at or above the threshold joins `X` (all judged on the rim of the pass's start; the largest value cut to a whole number); `pass <n> complete, <k> added` (n from 0); until a pass adds nothing; then one pass each with `w` = 2 h, ..., 1 (an even `w` looks as far as the odd one below it), n going on. Each of the two growths writes `X` to **`v.mgz` in the working folder** (in the input's own voxel type, floats for a float image; values 0 and 1).
6. The histogram of the image under `X` is made and not used, but **with no voxel in `X` the program ends there** (`HISTOalloc(<negative number>): could not allocate histogram`, status 254).

   (Checked, relay 57: a small program from A.1 to A.5 beside FreeSurfer's on four made images with ventricles as large as the atlas's, 3 and 5 mm larger, as bytes and as floats: every `<k> added` and every voxel of `v.mgz` the same.)

**B. The descent.** The nodes' labels as at a registration's start (§4.3). `pass 1 of ventricular alignment` (there is one pass only). Averages `a` = 16384, 4096, ..., 4, 1, 0 (divided by 4), with the smoothness weight `1 / (√a + 1)`; after the first level at or below `-MIN_AVGS` (0) the pass ends. In a level, steps until one's change is at most 0.01 (%) or is a rise:
1. The direction, from 0: **the ventricles' pull** (below); then the likelihood with the image blurred by `-S`'s σ (2; once for the whole call), smoothness, Jacobian, the length limit, the smoothing by `a` (§4.7). **The grid's faces keep their own direction** here: no copy of the inner neighbour's (§4.7's step 7 is left out; it shows with 16,384 averages, where the kernel is far wider than the grid, the edge is repeated and the corners weigh most of all).
   *The pull*: the nodes labelled 4, 43, 5, 44, 14 or 15 make a volume on the node grid (voxel size the atlas's times the spacing); `D` its signed distance (`specs/freesurfer-filter.md` §6, no limit), `∇D` its Sobel gradient (§13 there). A node where `X` (trilinear at the node) is above 0: when its label is none of 4, 43, 5, 44, its direction is `∇D` at the node (outwards: the ventricles grow over it); when it is and the image there is above `V + 2 s_V` of the atlas (`float`s), it is `-∇D`; else, and everywhere else, none. (Then a line with a run time: `<path>/gcamorph.cpp:16792 interval took <n> msec`, on standard output, each time.)
   Only these terms make the direction: the pull, `-LL`'s likelihood, smoothness and Jacobian. `-LIKELIHOOD`, `-MAP`, `-DIST`, `-area` keep their weights and count in every RMS (the search, item 3, the start and the end), **not in the direction** (from the source; the second chain read it otherwise: to be looked at once with `-DIST`).
2. The step: the search with `d = (√a + 1) dt₀` (§4.7, its rounds to the end: along a direction that is no gradient the smallest sizes can raise the RMS and larger ones lower it); when it finds none (below 2⁻²³): `d` itself, and **fixed steps of `d` from here to the level's end**. The move, then §4.7's unfolding (with its fold descent; what cannot be unfolded: the line and the saved positions).
3. The RMS with these weights (`c = 100 (last - rms) / last`): below 0: `rms increased (dt=%2.4f) - undoing step...`, the saved positions, no momentum, **and the level ends**. (`last` is measured anew at **every** level's start, with its own weights. `c` is a single-precision number: a fixed step whose RMS rises by less than about 1e-8 of itself is no rise: no line, the level ends.)
At the end `end_rms %2.3f, pct change = %2.1f%%` (`100 (start - end) / (start + end)`, **`start` measured with the smoothness weight 1**, before it is divided) and `ventricular registration complete`. With `-W` the log's lines are §5's step lines after `expanding ventricular system`, the settings and `ventricle registration, pass 1 of ventricular alignment`.
   (B was written from the source alone in relay 56; the second chain's relay 48 has compared it with FreeSurfer's program: the first level alone gives FreeSurfer's nodes to 0.002 voxel at most on seven made heads and to 0.001 on ds002422; each level more parts them by the last bits of the searched steps: down to 64 averages by 0.0001 to 0.045 voxel, at the end by up to 1.4, as two runs of larmorx part whose affine differs in its last digit. The line `... interval took <n> msec` is a developer's timer that names a builder's folder: a clean room leaves it out.)

### 4.15 The options recon-all does not use, one by one **(observed)** (relay 56; from the second chain's relay 47)

Found by the clean room with black-box runs of FreeSurfer's program on small made data (64³ voxels, 32³ nodes, 95 calls: `validation/investigations/freesurfer-cleanroom-careg/small.py`), where its files are FreeSurfer's with `reproduce` in every case. In the order the program takes them:

- **The order of the options.** inputs; `-mask`; `-T2MASK`/`-AMASK`; "reading GCA"; `-LH`/`-RH`/`-NOCEREBELLUM`; `-GSMOOTH`; FLASH and parameter atlases brought to the inputs; "freeing gibbs priors"; `-RENORM` (first time); `-EXAMPLE`; `-TWM` (its points read, its line, and its voxels set from the atlas as it stands here); `-FLASH_PARMS` (so its new means do not reach `-TWM`'s voxels); `-B`'s blur (so the voxels `-TWM` set are blurred too); the covariances (`-REGULARIZE`, NOVAR); the morph made, or read (`-L`, `-X`); `-RH`'s line; `-INSERT`; `-TL` (then no `-WM`); `-Z`'s line; `-histo-norm`; `-WM`; then one of: labels' histograms (`-cross-sequence`, `-RENORM_MAP`), tissues' (`-cross-sequence-new`), `-align`; the means' regularisation; `-RESET`; `-ri`; `-RENORM` again; `-bigventricles`; registration 1. Of `-align` and `-align-after` the last one given counts.
- The affine's map of voxels to prior points is made in single precision (the printed voxel counts then are FreeSurfer's), and a peak is a single-precision number after its last product. With both, `talairach.label_intensities.txt` is FreeSurfer's on seven recorded heads of seven.
- Without `-T` the morph's file holds the identity as its affine. The names in the file lie over the word `unknown` (a short name leaves its last letters behind the name's zero byte); after `-L`/`-X` over what the earlier file's fields held.
- `-Z 0` prints one line more and has no effect; `-NEG` prints the rule it gives; the weights' line names the weights that are not 0, in the order `l_map l_jacobian l_label l_dist l_log_likelihood l_smoothness l_area` (`-LIKELIHOOD`'s never).
- **A slope beside the volume's faces**: a neighbour past a face samples as 0 (§4.7 step 2).
- **`-L <morph> <lta>`, `-X <morph>`**: positions, starts and grid are the file's; geometry, spacing and labels the input's and the atlas's; the type of the positions stays. `-L`'s transform: its inverse moves the positions (another type is converted first, with its lines). The original volumes: spacing³ over the determinant of the file's affine for every node (each node's own where |det| is about 0, spacing³ without an affine). The nodes on the grid's faces have no volume: no barrier energy, not counted as folds, but their cells push the others. `<base>.invalid.mgz`, `<base>.status.mgz` (all 0) written.
- With `-L`/`-X`: `-RENORM_MAP`, `-cross-sequence` and `-align` find the structures through the morph's inverse; `-cross-sequence-new` finds no voxel (two error lines a voxel) and scales by 1 (FS-2321).
- **`-TWM`**: the input's voxel at each point takes the mean of class 2 or 41 at its node (the side whose labels' priors add up to more there; the right one if equal), 100 where the node has no such class. The label term: a node put by hand and the one above it are never outliers; the one below may be; a node taken away does not take a neighbour put by hand along. `twm.morphed.mgz`: the points at the last label gradient. Without `-T` a crash (FS-2322).
- The label term's energy is weighted twice: λ Σ|λ d|.
- **`-MAP w`**: energy: over all nodes but those the label term has marked (as the likelihood's; its direction takes them all, as the marks are cleared before each gradient), -log of the sum of the densities of the labels listed at the prior point (no priors; a sum below 2⁻²³ counts as 1e-6). Direction: Σ p_l (μ_l - I)/var_l over Σ p_l, times the blurred image's unit slope and w; none where the sum is below 1e-15.
- **`-DIST w`**: energy: Σ over a node's 26 neighbours (held inside the grid) of (|d| - |d0|)², d and d0 the ways now and at the start. Direction: Σ (|d| - |d0|) d/|d| over the neighbours that have a volume.
- **`-area w`**: energy (a - a0)², a the mean of a node's two volumes (the one it has at a face). Direction, s = a - a0 of the cell's own node: + s(p) unit(n1+n2+n3) of the next cell, - s(p) unit(n1+n2+n3) of the previous cell, and for each axis k: - s(p-e_k) unit(n_k of p-e_k's next cell) + s(p+e_k) unit(n_k of p+e_k's previous cell); n the cross products of the cell's edges. Unit vectors, not the gradient.
- The nodes at the six edges between a first and a last face of the grid have no volume: they are no neighbours in `-DIST`'s direction (though pulled themselves), their ways are not in its energy (the ways TO them are), and `-area` neither counts nor pulls them; after `-L`/`-X` it pulls every node.
- **`-LIKELIHOOD w`**: energy: §4.4's likelihood counted once, weighted by the larger of `-LL` and `-LIKELIHOOD`. Direction: minus w times the slope of |I - μ|/sd (the node's own class), taken in a window of the unblurred image: half width R = (nint(4 S) + 1)/2 (whole division; S the sub-level's σ; none for R = 0), centre the nearest voxel (floor(p + 0.5)); the window blurred by §9's kernel with its OWN edge voxels repeated; the central difference at its centre over the voxel's size. Near a first face the window is moved inside (centre max(c, R)); where c + R is past the volume there is no pull (FS-2327). Nodes at empty voxels are pulled too, those of the label term are not. Several inputs: `vector-based likelihood not written yet`, status 253, after the first `init RMS`; the label term has been worked out by then (`-TWM`'s `twm.morphed.mgz` is there), and the line `error: Numerical result out of range` stands on standard error only where that term met a density too small for a number (not with `-LABEL 0`).
- **`-RELABEL r`, `-RELABEL_AVGS n`**: at levels of n averages or fewer (`-RELABEL`: every level; else not a registration's first one) each node takes, before every descent, the label of largest prior times density at its place; every registration starts from the atlas's labels again. The standard error's counts say how many changed.
- **`-TL`**: an ordinary registration to that atlas as read (its own variances); its result is thrown away, but after `-L`/`-X` the whole starts from its end and the earlier morph is lost (FS-2323); its nodes on the grid's faces stay without a volume in both registrations all the same, and the volumes measured against are the new start's own. With `-MAP` that registration reads the temporal lobe's atlas.
- **`-scale_smoothness 0`** divides `-DIST`'s weight by 16 for good (FS-1484's family).
- **`-align`** without an earlier morph: each structure moved by its own affine (§4.9a); the cortex takes its side's white matter's. The transforms of the labels whose fit was kept (without 3 and 42, in the labels' order) go to `<base>_array.lta` (type 0, σ 10000, no geometries), `<n> transforms computed`; then `-write_gca`. Of several inputs only the last one's fits count for the array: 0 on every trial.
- **`-secondpassrenorm`**: the first pass moves the cortex by the identity; `2nd pass renormalization with updated intensity distributions`; the second on the changed atlas, the cortex with the white matter; the products of the scales are written again after `saving sequentially combined intensity scales to <file>`.
- `-read_lta` asks for `<base>_array.lta` and does not use it. `EXIT_AFTER_INT` ends each of these renormalisations' first pass with status 0.
- **Several inputs**: every term, blur, relabelling and renormalisation works on all of them as `mri_ca_label`'s rules say (FS-279, FS-341, FS-1721). `-INSERT` sets the new class's **first** mean (the intensity) and first variance (25) alone; its other means and every other entry of its covariance are 0 (`-align -write_gca`'s file shows it), so the covariance has no inverse: `singular covariance matrix!`, status 252, before the first `init RMS` (FS-2325). `mri_em_register -insert` inserts by the same rule. Derivative atlases: each derivative's copy fails with a line and the registration runs as with the first input.
- **`-GSMOOTH` with `-INSERT`** where the inserted label is new to a point of the smoothed atlas: FreeSurfer writes past the point's classes and aborts (status 134; FS-343); a label that every point has goes well.
- `-FLASH_PARMS`: the flip angle in radians is a single-precision number.
- **The output's name** (GCAMwrite's rules, `freesurfer-io.md` §145): `.m3z`, `.m3d`; `.mgz`, `.mgh`, `.nii`, `.nii.gz` as a warp volume of format 0; any other: `mri_ca_register: GCAMwrite(<name>) failed` with status 0 (FS-2326); a volume that cannot be written: status 0 (FS-856). `-invert-and-save` follows the same rules, status 252 for another ending; it reads warp volumes too.
- `-T2MASK`/`-AMASK`: a missing volume is told as `(null)` (FS-2320); FS-615's crash comes only where a voxel is left.
- `-NOBRIGHT` crashes on every head tried (FS-2324).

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
   sigma=%2.1f,type=%d, relabel=%d, neg=<yes|no|yes+>` (relay 29, the clean room's item 199: `type=` is the
   integration chosen on the command line, not the kind of the current step: 2 for "both", the default and
   recon-all's; 1 with `-FIXED`; 0 with `-OPTIMAL`; `neg=no` when the folding rule is above 0, `yes` when it is 0,
   `yes+` when it is below 0), an empty line, `blurring input image with Gaussian with sigma=%2.3f...`,
   `GCAMRegisterLevel(): init RMS <rms>` *(band)*, then per step of the descent the unfolding lines when the step
   left folds *(band: their count follows the descent)* and an **empty line** (the step's report, whose text
   FreeSurfer prints only with a diagnostic setting), **except the step that ends the descent by §4.7's rule, which
   prints no empty line** (relay 29; a descent ended by its 500th step prints 500); at the end `GCAMregister done in
   <m> min` *(time)*.
5. Between registrations: `Starting GCAmapRenormalizeWithAlignment() without scales`, §4.9's lines *(band)* and
   `GCAmapRenormalizeWithAlignment() took <m> min` *(time)*; `noneg pre`; the folds line and `noneg post`; `Starting
   GCAMcomputeMaxPriorLabels()`, `Morphing with label term set to 0 *******************************`. §4.9's lines
   are *(band)* in their numbers and also in their count: a label fitted in one run can be rejected in another (a
   different number of `gca peak`/`mri peak`/`linear fit` lines and of `gca peak <Name>` lines), so the tool compares
   §4.9's block by its first and last lines and the labels it fits (§6.2).
6. `writing output transformation to transforms/talairach.m3z...`, the writer's line `GCAMwrite(<name>)` (the name
   as given), then **ten call-count lines** (relay 29, the clean room's item 198), in this order and spacing, each
   `Calls to <what> <n> tmin = <m>` with `<n>` an integer (`%d`) and `<m>` minutes (`%g`):

   ```text
   Calls to gcamLogLikelihoodEnergy <n> tmin = <m>
   Calls to gcamLabelEnergy         <n> tmin = <m>
   Calls to gcamJacobianEnergy      <n> tmin = <m>
   Calls to gcamSmoothnessEnergy    <n> tmin = <m>
   Calls to gcamLogLikelihoodTerm <n> tmin = <m>
   Calls to gcamLabelTerm         <n> tmin = <m>
   Calls to gcamJacobianTerm      <n> tmin = <m>
   Calls to gcamSmoothnessTerm    <n> tmin = <m>
   Calls to gcamComputeGradient    <n> tmin = <m>
   Calls to gcamComputeMetricProperties    <n> tmin = <m>
   ```

   (one space after `gcamLogLikelihoodEnergy` and `gcamLogLikelihoodTerm`; the other names padded with spaces as
   shown: 9, 6 and 4 after the other energies' names, 9, 6 and 4 after the other terms', 4 after the last two). Both numbers are
   *(time)*: any value. In FreeSurfer's runs they count its own computations of the energies' terms, the gradients'
   terms, the gradients and the parallelepipeds and their minutes (recorded on ds000005-sub-01: `Calls to
   gcamLogLikelihoodEnergy 4301 tmin = 14.2186`, ..., `Calls to gcamComputeGradient    629 tmin = 48.4066`, `Calls
   to gcamComputeMetricProperties    6477 tmin = 20.7217`); the gradients' count is the number of descent steps
   (§4.7's exact rule, §6.7). FreeSurfer counts each computation it makes (the parallelepipeds every time they are
   computed; a term or an energy not when its weight is 0, so registration 4 adds no `gcamLabelTerm` and no
   `gcamLabelEnergy` calls; relay 31, from the replica). A clean room prints its own counts and minutes (its
   computations need not match FreeSurfer's). Then `mri_ca_register took %d hours, %d minutes and %d seconds.` (the
   elapsed seconds rounded to the nearest, then split) *(time)*, `#VMPC# mri_ca_register VmPeak  %d` (two spaces;
   the peak virtual memory in kB; any value), `FSRUNTIME@ mri_ca_register %7.4f hours %d threads` (the elapsed hours,
   the thread count of §2.3's `threads`) *(time)*.

The exact lists (settings lines' values per registration, the writer's lines) are checked by §6's tool: `compare.py
forms` compares a run's line forms (numbers replaced, the atlas's path masked) with the recorded run's, in order,
leaving out the empty lines and the unfolding lines (their counts are printed: they follow the descent), the lines on
standard error (counted) and §4.9's block (its first and last lines kept; the labels it fitted and its rejections
printed). **(observed**, relay 28**)**: FreeSurfer's own runs on perturbed inputs (§6.4) keep all 325 forms in the
recorded order on ds000005-sub-01, ds000228-sub-pixar008 and ds005003-sub-RS001, with 6 standard-error lines and the
same 26 fitted labels; the empty lines (descent steps) differ, 685 against 678, 710 against 559, 666 against 613, and
so do the unfolding lines (120 against 116, 98 against 108, 76 against 82); eight threads (ds000005-sub-01) give the
recorded counts exactly.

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
- **the label intensities**: largest difference of each number per label, labels missing on either side;
- **the folds**: the final morph's negative nodes (§4.4.1, its current positions against the file's original
  positions), its smallest volume ratio and its ratios below −10 (FS-272's range); FreeSurfer's: no negative node,
  ratios at least 0.013 (relay 28, three heads);
- **the line forms** (`compare.py forms`, §5): the forms in order, the empty-line and unfolding-line counts, the
  standard-error lines and the renormalisation's fitted labels against the recorded run's.

### 6.3 Acceptance: seven runs on each of six heads, each against FreeSurfer's run on the same inputs, judged as a whole trial (the orchestrator's decisions of 2026-12-14 and 2026-12-15, the user's decisions of 2026-12-15, 2026-12-16 and 2026-12-17; written in relays 32 to 37)

A single run's distance from FreeSurfer's morph moves with any small change of the method or of the input: FreeSurfer's
own runs on inputs one unit apart lie 0.33 to 1.09 mm from its recorded morph on average in the brain (§6.4), and a
candidate's run moves by 0.5 to 1 mm wherever one of its descents ends a step earlier or later than FreeSurfer's near a
tie (**observed** by the clean room in its relay 32: with its first steps within 1e-4 of FreeSurfer's RMS, its runs
still ended some descents elsewhere, and its mean over four runs on ds000228-sub-pixar008 moved from 0.326 to 0.581
mm). So one run does not decide, and four did not either: a head's verdict on four runs swung with single descent
ends. The candidate is judged as FreeSurfer's spread was measured, on several runs per head, and each run is compared
with FreeSurfer's run **on the same inputs**: FreeSurfer is deterministic (§6.4), so its runs on the perturbed inputs
differ from its recorded run by the inputs' perturbation alone; a candidate's run on perturbed inputs measured against
the recorded morph would carry that shift on top of the implementation's difference, which FreeSurfer's own runs
never carry. The rule is PLAN.md's (G4, §11): the candidate's differences from FreeSurfer no larger than FreeSurfer's
own variability on average: the candidate's mean over seven runs against FreeSurfer's average over its six perturbed
runs, with a stated margin for chance computed from their scatter, and three checks the means cannot hide (the user's
decision of 2026-12-17): six heads, the first steps, the structures' volumes; every check is made and shown, and the
verdict is the whole trial's (item 11: the misses chance gives are allowed, a structure missing on most heads is not;
the user's decision of the same evening) (MUST: this rule, exactly):

1. **The runs**: seven, on the head's recorded inputs and on each of §6.4's six perturbed realisations `p1` to `p6`
   (the same `norm.mgz` files FreeSurfer's band ran on, which the tool makes from the seeds 1 to 6; the mask and the
   affine unchanged), each with recon-all's arguments (§1), all at one thread count the report names. (The user's
   decision of 2026-12-15: seven runs, where relays 32 and 33 wrote four, the recorded inputs and `p1` to `p3`; the
   seeds 4, 5 and 6 added for both programs, the rule otherwise unchanged.)
2. **Each run's reference: FreeSurfer's run on the same inputs.** The run on the recorded inputs is measured (§6.2)
   against FreeSurfer's recorded morph and the labels `mri_ca_label` gives with it; the run on `p<k>` (k from 1 to 6)
   against the band's run on `p<k>` (§6.4): its morph, the labels `mri_ca_label` gives with it, its label intensities
   and its standard output. The labels are made on both sides as the band made them: recon-all's `mri_ca_label` call
   at one thread on the head's **recorded** `norm.mgz`, with the run's morph. The displacement's brain nodes are the
   reference morph's nodes whose position falls inside the (unchanged) brain mask.
3. **The statistic**: the **mean over the seven runs** of the mean displacement in the brain, of the 95th-percentile
   displacement in the brain, and, per judged structure (item 4), of its Dice (a judged structure absent from both a
   run's labels and that run's reference labels counts as Dice 1 in that run).
4. **The judged structures**: exactly those the band's own smallest Dice counts: the labels holding **at least 100
   voxels** in FreeSurfer's labels on the head's recorded inputs (the band's reference, §6.4; the tool's `dice_min`
   and `MIN_VOXELS`). **(Observed**, relays 33, 34 and 36**)**: 35 structures on ds000005-sub-01 and 36 on each of the
   other five heads; FreeSurfer's labels on `p1` to `p6` hold the same set on every head but in one run (ds005454-sub-16's
   `p5`, whose optic chiasm holds 94 voxels against the recorded labels' 115). A smaller structure (on ds000005-sub-01 the 5th ventricle, 5 voxels, a vessel, 10, the left inferior
   lateral ventricle, 71) is measured and reported, never judged, on either side: a few stray voxels decide its Dice
   (a structure of 2 voxels in a run and none in its reference has Dice 0).
5. **The limits** (rule B, the user's decision of 2026-12-17, in place of the rule of 2026-12-16): for the mean and
   for the 95th-percentile displacement in the brain, FreeSurfer's **average** over its six perturbed runs (§6.4's
   band rows: each perturbed run against the recorded run, the measure of FreeSurfer's own variability) **plus**
   `t(0.95, 5) × √(1/6 + 1/7) × sd` = average + **1.1210** × sd, with `t(0.95, 5) = 2.0150` (Student's t with 5
   degrees of freedom, as the tables give it to four decimals; 2.01505 to five gives 1.1211, which moves no limit by
   more than 3e-5 mm) and `sd` the sample standard deviation of the six values (divisor 5); PLAN.md §11.3's
   registration row, 0.2 and 0.5 mm, where it is wider (on no head). Per judged structure: the band's **smallest**
   Dice over the six (`band.json`'s `dice`), or 0.95 (PLAN.md §11.3's segmentation row) where that is lower
   (unchanged). **Why** (the decision's reason): the candidate's figure is itself an average over seven runs, with a
   spread of its own; the bound compares two averages, FreeSurfer's six and the candidate's seven, so a program
   exactly as good as FreeSurfer passes each measure with a probability of 0.95 (exactly, for normal draws:
   `(mean₇ − avg₆) / (sd₆ × √(1/6 + 1/7))` follows Student's t with 5 degrees of freedom). The rule of 2026-12-16
   (average + `t × sd / √6`, the one-sided 95 % bound of FreeSurfer's average alone) passed such a program with a
   probability of only 0.90 per measure and 0.88 for both (relay 35, `limits_chance.py`); the rule until 2026-12-16
   (FreeSurfer's largest of six) rose with every unusual run (§6.4). **(Observed**, relay 36, `band --write`**)**:
   the limits are 0.6338 / 1.6671 mm on ds000005-sub-01, 0.5806 / 2.1210 on ds000228-sub-pixar008, 0.7455 / 2.6269 on
   ds002422-sub-02, 0.8225 / 2.3133 on ds004173-sub-603309, 0.8744 / 2.6846 on ds005003-sub-RS001 and 0.4349 / 1.1905
   on ds005454-sub-16 (mean / 95th percentile in the brain) (§6.4).
6. **Every run on its own**: the morph's fixed fields equal to its reference's (§6.2: header, geometries, type,
   affine, node coordinates), no negative node in its final morph, and §5's forms kept against its reference's
   standard output (`forms`: the same forms in order; the counts of empty and unfolding lines and the fitted labels
   are band quantities, not judged).
7. **A head passes every check** when both mean displacements are within their limits (item 5), every judged
   structure's mean Dice is at least its limit, the first steps agree (item 9), every judged structure's mean volume
   difference is within its limit (item 10), and all seven runs meet item 6 (printed `every check: PASS` or `FAIL`
   with the families that miss; the trial's verdict is item 11's, which allows the misses chance gives). **No
   verdict** is given for a head with fewer than seven runs or without the first-steps runs (the tool prints
   `INCOMPLETE` and names what is missing), nor for the trial while a head has none.
8. **The heads** (the user's decision of 2026-12-17: six, where there were three): ds000005-sub-01 (an adult),
   ds000228-sub-pixar008 (a 3.5-year-old), ds002422-sub-02 (an older adult at 1.5 T), ds004173-sub-603309 (strong
   instructed head motion), ds005003-sub-RS001 (a glioma) and ds005454-sub-16 (a multiband study's subject), each with its band (§6.4:
   FreeSurfer's six perturbed runs, made on the three new heads in relay 36 exactly as on the first three). **The
   trial passes** by item 11 (until relay 37: when all six heads passed every check).
9. **The first steps** (the user's decision of 2026-12-17): on each head's recorded inputs the candidate runs once
   more, with `-levels 1 -N 1` given before recon-all's arguments (§2: one level, so one descent per registration with
   the first level's settings, averages 256 and σ = 2, §4.5; at most one step per descent), and FreeSurfer's run of
   the same is the reference (at one thread: its values are the same at every thread count, §6.4). **Judged**: the
   first two `GCAMRegisterLevel(): init RMS` values of the run (§5): registration 1's starting energy (the affine
   placement with the atlas's first labels, §4.2 to §4.4) and its energy after its first step (the energy registration
   2's first line prints, with the atlas renormalised after registration 1, §4.9, which follows the affine placement
   alone), each within a relative **3e-4** of FreeSurfer's value (`|c − f| ≤ 3e-4 × f`, the values as printed, `%g`,
   six digits: about four significant digits, the user's words), and the run printing as many `init RMS` lines as
   FreeSurfer's (four). The later two values (the energies after registrations 2 and 3's first steps) and a run with
   `-levels 1 -N 2` (the energy after two steps) are printed beside FreeSurfer's by `compare.py first-steps`, never
   judged. The first step of this run is the first step of recon-all's run (the same level, averages, blur and
   settings: its starting energy is the recorded run's first `init RMS`, **observed** on the six heads). **Why these
   values and this tolerance** **(observed**, relay 36, `compare.py first-steps --fs --affine-seeds 1,2,3,4,5,6`:
   FreeSurfer's runs with the affine's twelve entries each multiplied by `1 ± 2⁻²³`, a change of one or two units of
   their last single-precision digit, the size of the differences two correct implementations make by rounding
   alone**)**: registration 1's first step is where a method difference shows before the descents'
   ends make the runs part (this section's opening), and FreeSurfer's own value there barely moves when only its
   arithmetic's last bits change: over six realisations on each of the six heads (§6.4's table) the energy after the
   first step moved by at most 2.7e-5 on five heads and by up to 1.12e-4 on ds004173-sub-603309, where the step search
   lands on one of three nearly equal steps (its values 0.815189, about 0.81514 and about 0.81510: the recorded run and
   one realisation on the first, the others on the second and third); the starting energy moved by at most 1.2e-6 (the
   sixth printed digit). The tolerance, 3e-4, is the smallest of 1e-4, 2e-4, 3e-4 and 5e-4 that is at least twice
   FreeSurfer's own largest movement, so FreeSurfer's 36 realisations all meet it; at 1e-4 three of ds004173-sub-603309's
   six would fail (1.12e-4, 1.08e-4, 1.03e-4). It still separates a different method: the clean room's relay-31 direction (a unit vector) moved the
   first step by 3.2 %, its relay-32 floor on the gradient's length by 2.8e-4 on ds005003-sub-RS001's `p2` inputs, where
   FreeSurfer's own movement is 1.2e-6 (that one sits just below the tolerance: a method difference of that size can
   pass this check, and the trial's other checks judge it). Later values are not judged: after registrations 2 and 3's
   first steps they move by up to 1.6e-4 in FreeSurfer's own realisations, and after two steps of registration 1 by
   up to 8.9e-5 (two realisations per head), because each later step starts from positions the earlier ones moved.
10. **The structures' volumes** (the user's decision of 2026-12-17): for each judged structure (item 4) and each of
    the seven runs, the absolute difference of its volume in the run's labels from its volume in the run's reference
    labels (item 2: FreeSurfer's run on the same inputs), in mm³ (the voxels holding the label times the voxel's
    volume, 1 mm³ in recon-all's conformed volumes); a judged structure absent from both counts 0. The statistic: the
    mean of the seven differences. The limit: rule B (item 5) on FreeSurfer's six differences, each perturbed run's
    labels against the recorded run's: their average + 1.1210 × their sd (`band.json`'s `volume`). **The structures
    left out** are item 4's, the labels of fewer than 100 voxels: measured (§6.4, relay 36), FreeSurfer's six differences there are a few voxels and
    often 0, a large share of the structure: on ds000005-sub-01 the 5th ventricle (72; 5 voxels) differs by 2 to 5
    voxels, a left vessel (30; 10) by 0 to 6, the left inferior lateral ventricle (5; 71) by 1 to 25; on
    ds000228-sub-pixar008 the left vessel (17 voxels) by 0, 0, 0, 0, 1 and 0, a limit of 0.6 voxel that one stray voxel in
    one run of seven breaks; on ds005003-sub-RS001 the non-white-matter hypointensities (80), absent from the reference,
    appear in two runs (7 and 5 voxels). Single voxels decide there, not a volume; the Dice check leaves them out for
    the same reason. The three new heads' are listed in §6.4 (the volumes' limits): vessels, the 5th
    ventricle and hypointensities of 1 to 22 voxels, where FreeSurfer's six differences are 0 to 24 voxels.
11. **The whole trial** (the user's decision of 2026-12-17, evening, from the orchestrator's recommendations: "Whole
    trial at 95 %": a program as good as FreeSurfer passes the whole six-head trial about 95 % of the time; every
    check stays and is shown in every report; the verdict allows only the misses chance gives; a structure that misses
    on most heads still fails. The design and its numbers: relay 37, `trial_rule.py`.) Every check of items 5, 6, 9
    and 10 is made and printed on every head as before, and **the trial passes** when all four of these hold:
    1. **the displacements**: on at least four of the six heads both measures are within rule B's limit (item 5),
       and on every head both are within the **wide limit**, FreeSurfer's average + `t(0.9995, 5) × √(1/6 + 1/7) ×
       sd` = average + **3.8215** × sd (`t(0.9995, 5)` = 6.8688, four decimals as the tables give it), or PLAN.md
       §11.3's registration row where that is wider (on no head);
    2. **the structures per head**: on every head at most **11** judged structures have a **miss**, a miss being a
       mean Dice below its limit (item 5) or a mean volume difference above its limit (item 10), a structure with
       both counted once;
    3. **repeated misses**: no structure has a miss on **four or more** of the six heads ("most heads"; a structure
       outside a head's judged set has no miss there);
    4. **the first steps and each run's own checks** on every head (items 9 and 6): no miss allowed (FreeSurfer's own
       runs never miss them: its 36 last-digit realisations are within the first steps' tolerance, and its runs keep
       their fixed fields, forms and no negative node by construction).

    The tool prints, below the heads, `WHOLE TRIAL (the rule of §6.3 item 11): PASS` or `FAIL (<the parts that
    fail>)` and one line per part with its numbers (the heads outside rule B and outside the wide limit, the
    structures with a miss per head, the structures with a miss on four or more heads and on two or three, the first
    steps, the runs' own checks), then, for information only, the structures with a miss by side (left, right,
    midline). Its exit status is 0 only for `PASS`.

    **What the rule means** **(observed**, relay 37, `trial_rule.py --draws 200000 --power-draws 40000 --design
    'Dk:2:0.9995 S:11:4'`, from `band.json`: no program is run**)**. *A program as good as FreeSurfer* is, as in
    items 5 and 10, one whose seven runs, each against FreeSurfer's run on the same inputs, scatter as FreeSurfer's
    six perturbed runs do against its recorded run. The tool draws such programs from each check's own six values
    (each displacement measure, each judged structure's Dice and its signed volume difference: their average and sd,
    a normal model per check; the volume checks judge absolute values, so a structure whose six signed differences
    straddle 0 gets the lopsided absolute values of a folded normal and one whose six lie on one side nearly normal
    ones), each draw a new band of six and seven candidate runs judged by items 5, 9, 10 and this rule, the checks
    either independent (but for the two displacement measures, correlated 0.93) or carried by one common factor per
    run and head with the correlations measured over the band's runs (displacements 0.93, Dice 0.31, volumes 0.02).
    - **Pass chance of a program as good as FreeSurfer: 0.957 (independent checks) and 0.951 (one common factor)**;
      with every volume difference drawn as a folded normal centred on 0, the least favourable shape (each volume
      check then passes with 0.910), 0.934 and 0.928. Per head such a program has about 3.3 structures with a miss
      (0.6 by Dice, 2.75 by volume; sd 1.7 with independent checks, 1.9 with one factor) and is outside rule B's
      displacement limits with 0.068. The parts pass with: the displacements 0.990 (at most two heads outside rule B
      0.995, no head of six outside the wide limit 0.995), the counts 0.9996 (independent) and 0.993 (one
      factor), the repeated misses 0.967. Every check on every head (the verdict until relay 37) passes such a
      program with about 2 × 10⁻¹³ to 2 × 10⁻¹¹ (below).
    - **FreeSurfer against itself** (its real runs, no model): each band run judged as a one-run candidate against the
      other five (rule B for five runs and one, `t(0.95, 4) × √(1/5 + 1)`; the wide limit with `t(0.9995, 4)`; Dice
      against the smallest of five or 0.95), one left-out run per head, all 6⁶ = 46,656 choices: the rule passes
      **0.587** of them, where the models predict 0.698 (independent) and 0.549 (one factor) for that configuration (one
      run against five is a harder test than seven against six: a single run's Dice must reach the smallest of five,
      a chance of 5/6 per structure without the 0.95 floor). Per such run 5.31 structures have a miss (sd 3.62),
      against the models' 5.47 (sd 2.28 independent, 3.46 one factor): the one-factor model describes FreeSurfer's
      real runs' scatter of misses, so its 0.951 is the pass chance to quote.
    - **Power: how often a clearly worse program still passes** (one common factor; 40,000 draws each; the candidate's
      seven runs changed, FreeSurfer's band as measured): every difference from FreeSurfer (the displacements, one
      minus the Dice, the signed volume differences) **1.25, 1.5 or 2 times** FreeSurfer's own: **0.000** each (no
      pass in 40,000 draws); the morphs alone 1.25 times as far from FreeSurfer's (the labels as good): **0.215**,
      1.5 times: **0.001**; every left-hemisphere structure's Dice and volume differences 1.25 or 1.5 times
      FreeSurfer's (one hemisphere worse): **0.000**; one structure's volume moved on every head by **2 times**
      FreeSurfer's own average absolute difference for it (in the direction of its band's average signed
      difference): **0.023** on average over the 35 structures judged on every head (0.000 to 0.129; the highest:
      10 left thalamus 0.13, 13 left pallidum 0.10, 63 right choroid plexus 0.10), by **3 times**: **0.000** (at most
      0.001).
    - **The designs compared** (as good, independent / one factor; P(pass) of the morphs 1.25 times as far; of the
      bias of 2 in one structure): every head's displacements at 0.995, 9 structures, four heads: 0.916 / 0.902;
      0.191; 0.022. At most two heads outside rule B, wide limit 0.999, 10 structures, four heads: 0.950 / 0.941;
      0.181; 0.022. **The chosen** (two heads, 0.9995, 11, four): **0.957 / 0.951; 0.215; 0.023**. 12 structures:
      0.957 / 0.954; 0.214; 0.023. Every head's displacements at 0.9995 (no rule-B count), 11, four: 0.962 / 0.957;
      0.693; 0.023. At most one head outside rule B: 0.908 / 0.905. Five heads for a repeated miss: 0.988 / 0.982,
      but the bias of 2 passes 0.147 (up to 0.438); three heads: 0.625 / 0.628. The chosen design is the simplest
      with the one-factor figure at 0.95 and the best power there: 11 structures per head is what the scatter of
      real runs' misses needs, four of six heads is the user's "most heads", and the displacements' two parts keep a
      morph 1.25 times as far below a pass chance of 0.22 (every head at 0.9995 alone: 0.69).
    - **The repeated misses the clean room reported** (its item 227: structures 2, 3, 13, 17 and 26 each with a miss
      on two heads, its relay-34 runs): a program as good as FreeSurfer has on average 3.5 structures with a miss on
      two or more heads, and five or more with a chance of 0.28, so five structures on two heads each is what chance
      gives; none reaches four heads (the model: 0.033 that some structure does). Their sides are not chance: see
      "left and right" below.

    **Left and right** **(observed**, relay 37, `asymmetry.py`; the clean room's item 227**)**. FreeSurfer's band is
    not symmetric: the spread of the six perturbed runs' volumes (their sd, which the recorded run does not enter) is
    smaller on the left than on the right for the cerebral white matter (2 against 41) on **all six heads** (left /
    right 0.31 on average over the heads, geometric mean of the ratios) and for the cerebral cortex (3 against 42) on
    all six (0.55): six heads of six, the strongest a sign-flip test of six heads can show (two-sided 0.031 each);
    the cerebellum's white matter (7/46) on five of six (0.44), the amygdala (18/54) on five of six (0.67); the other
    eleven pairs mixed (the left smaller on one to four heads; ratios 0.60 to 0.95, the inferior lateral ventricle
    1.71). Over the 89 pairs and
    heads the left is smaller in 55 (geometric mean 0.74). So the per-structure limits carry a real asymmetry of
    FreeSurfer's response to its inputs' perturbation, and they judge each side by its own spread correctly for
    FreeSurfer itself: its band runs, each judged as a one-run candidate against the other five, miss 0.073 of their
    left volume checks, 0.070 of the right and 0.079 of the midline. The clean room's relay-34 runs (`cand-r33b`)
    miss 14 left, 3 right and 1 midline volume checks; a program as good as FreeSurfer puts on average 41 % of its
    volume misses on the left and 78 % or more with a chance of **0.0023** (one common factor, 40,000 draws), and the
    five structures with two misses all on the left with about 0.4⁵ ≈ 0.01. The candidate's differences are about the
    same on both sides in total, FreeSurfer's are not (the mean absolute differences in the cerebral white matter,
    left / right per head: the candidate's 129 / 257, 554 / 347, 1,214 / 807, 3,093 / 672, 1,036 / 1,473, 288 / 1,910
    mm³, summed 6,314 / 5,466; FreeSurfer's band 161 / 420, 198 / 557, 340 / 1,374, 2,588 / 14,961, 518 / 2,839, 472 /
    1,678, summed 4,277 / 21,829), so against FreeSurfer's smaller left spread its left structures miss more.
    **The jumps.** FreeSurfer's right cerebral white matter falls run by run into separate groups (the six differences
    from the recorded run, sorted, with the largest step between neighbours 4 to 26 times the median step on five
    heads: ds004173-sub-603309's -18,643, -18,601, -17,785, -17,198, -16,516 and +1,023 mm³; ds005003-sub-RS001's
    -3,123 to -2,253 and +1,196, +5,183; ds005454-sub-16's -2,490 to -2,123 and +825 to +1,268), discrete outcomes
    rather than a spread, while its left white matter varies continuously (the step ratio 1.4 to 2.5); the right
    limits hold those jumps, the left ones do not. **Whether FreeSurfer's own arithmetic shows the same sides**
    (relay 37: twelve whole runs of FreeSurfer on each head's recorded inputs with only the affine's last digit
    changed, `aff1` and `aff2` of `compare.py runs --affine-seeds 1,2`, the same change as item 9's realisations;
    `asymmetry.py` parts 3 and 6) **(observed)**: these runs move the morph about as much as the band's (mean
    displacement in the brain 0.21 to 0.83 mm against the band's averages of 0.34 to 0.64; left and right halves
    0.517 and 0.538 mm, the band's 0.484 and 0.553), they land in the right's groups (ds005003-sub-RS001's first run
    in its group of four, ds005454-sub-16's in its group near -2,400 mm³; ds004173-sub-603309's two in a group the
    band's six did not show, about +3,800 mm³), and, judged each as a one-run candidate against the band (rule B for six
    runs and one, `t(0.95, 5) × √(1/6 + 1)`), **they miss 9 of 178 left volume checks (0.051), 9 of 180 right ones
    (0.050)** and 2 of 72 midline ones: exactly the rate the per-structure limits are built for, on each side. So
    FreeSurfer's asymmetry is its own, in its response to its inputs and to its arithmetic alike, and each
    structure's limit judges each side correctly; pooling a structure's limit with its homologue's would not (it
    passes a program as good as FreeSurfer with only 0.815, `trial_rule.py --pool 2,3`). The clean room's runs,
    judged the same way, miss 65 of 623 left volume checks (0.104), 32 of 630 right ones (0.051) and 12 of 252
    midline ones (0.048): its right and midline structures differ from FreeSurfer's as often as FreeSurfer's own
    arithmetic makes them differ, its left ones twice as often (the white matter and cortex among them: its jumps of
    2,799 mm³ on ds000228-sub-pixar008's recorded inputs and 3,536 on ds002422-sub-02's `p2`, where FreeSurfer's six
    band runs and its two arithmetic-level runs stay within 1,153). That is a real, left-sided difference of the
    candidate, measured; the whole-trial rule allows it (no structure misses on four or more heads, at most six per
    head), and the per-side figures are printed for the clean room to find its cause. The whole-trial rule does not
    judge the sides (no part of it looks at them; the line by side is printed for information).

    **A recorded limitation: `mri_ca_label`'s cerebral fits on ds000228-sub-pixar008** (relay 38, the clean room's
    item 238; the orchestrator's decision of 2026-12-22: **the rule stays as written**, no rule is changed after a
    result). The labels items 4 and 10 judge are `mri_ca_label`'s on each run's morph; with `-align` it fits each
    structure's intensity scale and prints the fits (`<Name> (<label>): linear fit = <scale> x + <offset> ...`, two
    passes). A cerebral fit takes one of a few values two hundredths apart, and one changed fit moves the boundary of
    the white matter and the cortex over a whole hemisphere: on ds000228-sub-pixar008 a left cortex fit of 1.12 in
    place of 1.10 adds about 2,000 mm³ to the left white matter (in about 800 small pieces, the clean room's item
    235), where FreeSurfer's six differences give that structure a limit of about 300 mm³ (item 10). **(Observed**,
    relay 38, the four cerebral labels' fit lines (2, 3, 41, 42; both passes) of every run's `label.log`, each against
    FreeSurfer's run on the recorded inputs**)**: FreeSurfer's runs with recon-all's settings change such a fit on
    ds000005-sub-01 in 0 of 9 (`p1` to `p6`, `aff1`, `aff2`, and `t8` where it was run), **ds000228-sub-pixar008 0 of
    9** (its run without the length limit, §6.8, neither), ds002422-sub-02 3 of 8, ds004173-sub-603309 7 of 8,
    ds005003-sub-RS001 6 of 8, ds005454-sub-16 7 of 8; the clean room's runs on ds000228-sub-pixar008 change one in 2
    of 7 (`r36`, the build that passed the trial; `p4` the left cortex 1.12 then 0.99, `p6` the right cortex 1.13 then
    0.99), 4 of 7 (`r35b`), 1 of 7 (`r33b`), 2 of 4 (`r32e`), 2 of 4 (`r31a`), and the replica with FS-1482's
    correction switched on (§8, a small systematic change of the renormalisation's scales, measured by track A) in 5
    of 7. So **FreeSurfer's own rate of such a change on this head is unknown**: none in its ten runs bounds it below
    about 26 % (95 %: `1 − 0.05^(1/10)` = 0.259). `r36`'s 2 of 7 against FreeSurfer's 0 of 10 is what chance gives
    with 0.15 (one-sided, the counts' exact conditional probability); the clean room's builds together, 11 of 29, with
    0.02, and the replica's corrected variant alone, 5 of 7, with 0.003: the fits on this head turn over under small
    systematic changes of the morph more readily than under FreeSurfer's own perturbations, and whether a candidate's
    flips there are FreeSurfer's chance or a small difference of its morph, invisible in the morphs' node means (the
    clean room's item 235: no systematic difference found on any head), ten runs cannot tell. The cerebral white
    matter and cortex volume checks on this head (2, 3, 41, 42) therefore count such a flip as a miss; the whole-trial
    rule absorbs it as it absorbs any miss (at most 11 per head, none on four or more heads), and the figure stays
    printed. Settling it would need many more FreeSurfer runs on this head (about 30 in all without a change would
    bound the rate below 10 %); none is planned.

`compare.py trial` (§6.5) applies this rule; `trial --freesurfer` is its self-check on FreeSurfer's own runs (§6.4:
what it compares and why it must pass). **What the rule means for a candidate exactly as good as FreeSurfer**: one
whose seven runs, each against FreeSurfer's run on the same inputs, scatter as FreeSurfer's six perturbed runs do
against its recorded run (`limits_chance.py` and `battery_chance.py`, §6.5, from `band.json`; no program is run).
Per check, for normal draws of one spread: each displacement measure passes with a probability of **0.95** exactly
(item 5), both measures of one head with **0.93** (their correlation over FreeSurfer's 36 band runs, each head's
centred and scaled, 0.93); a judged structure's Dice (the mean of seven at least the smallest of six) with
**0.962**; a judged structure's volume with **0.910** (the volume differences are absolute values, so their scatter is
lopsided; normal draws themselves would pass with 0.95; FreeSurfer's own runs, each judged as a one-run candidate
against its other five, fail as many volume checks as the absolute-value model expects, 2.3 to 3.2 per run on
   the six heads against 2.9 to 3.0 expected); the first steps
with about 1 (FreeSurfer's 36 last-digit realisations all within the tolerance, item 9). **The whole battery**:
every check of one head (2 displacements, 35 or 36 Dice and as many volumes, the first
steps: 73 or 75 checks) passes with a probability of about **0.008** when the checks are independent and about
**0.016** with one common factor per run carrying the correlations measured over FreeSurfer's band runs (the
displacements 0.93 between themselves, the Dice 0.31, the volumes 0.02); every check of all six heads (448) with about
**2 × 10⁻¹³ to 2 × 10⁻¹¹**: such a program essentially never passes the whole battery, and is expected to fail about
**28** of its checks (per head about 0.1 displacement, 1.4 Dice and 3.2 volume checks). The displacements alone pass on
all six heads with 0.66, the Dice alone with 2 × 10⁻⁴, the volumes alone with 2 × 10⁻⁹. For information (not the
rule): if each head could have up to `c` judged structures below their Dice limit and up to `c` outside their volume
limit, the whole battery would pass such a program with 0.02 (`c` = 3), 0.35 (5), 0.52 (6) or 0.64 (8), bounded by
the displacements' 0.66. The rule is the user's; these figures are for the orchestrator and the user (relay 36): a FAIL on a few
structures' Dice or volumes is what a program as good as FreeSurfer shows by chance alone, and is no proof of a
difference by itself; so the user chose the whole-trial rule (item 11) for the verdict, every check still shown.
(These relay-36 figures leave out the Dice limit's floor at 0.95, which lowers the Dice limit of the structures whose
six band values are all at least 0.95, between 8 and 27 of the 35 or 36 per head: with the floor, `trial_rule.py`'s models give
0.6 Dice misses per head where these give 1.4; their conclusion, that every check essentially never passes, stands.) (Relay 32 wrote this rule with four runs, each measured against the recorded morph; the
orchestrator corrected item 2 on 2026-12-15; the user raised the runs to seven and the band to six realisations on
2026-12-15, set the limits to FreeSurfer's average plus a margin on 2026-12-16 (rule A: `t × sd / √6`, which passed
such a candidate with 0.90 per measure and 0.88 for both), and on 2026-12-17 to rule B and added the six heads, the
first steps and the volumes. Under the rule until 2026-12-16, FreeSurfer's largest of six, the same candidate passed
each measure with 0.96, but the limit rose with every unusual run.)

**The clean room's relay-33 runs under the whole-trial rule** (relay 37, `compare.py trial --tag r33b` on the six
heads: its seven runs per head, on the first three heads from its relay 33 and on the other three from its relay 34
with the same build, at four threads; its first-steps runs at one thread; log `<workspace>/oracles/logs/
fs-ca-register-r37-trial-r33b-2026-12-20.log` and the re-judgement after item 11 was written; the rule applies once
the orchestrator accepts it)**:**

| Head | displacement, mean of the seven / limit (rule B), mm | Dice: structures below their limit | volumes: structures outside their limit (mean difference > limit, mm³) | first steps: largest relative difference (limit 3e-4) | every check | structures with a miss (item 11: at most 11) |
|---|---|---|---|---|---|---|
| ds000005-sub-01 | 0.3115 / 0.6338 and 0.9253 / 1.6671 (49 %, 56 %) | 0 of 35 | 1 of 35: 17 (left hippocampus) 43.0 > 32.7 | 4.6e-5 | FAIL (volumes) | 1 |
| ds000228-sub-pixar008 | 0.4273 / 0.5806 and 1.5723 / 2.1210 (74 %, 74 %) | 0 of 36 | 5 of 36: 2 (left cerebral white matter) 554.0 > 304.0; 3 (left cerebral cortex) 422.0 > 384.4; 26 (left accumbens) 13.9 > 13.5; 44 (right inferior lateral ventricle) 11.9 > 11.4; 50 (right caudate) 23.9 > 21.9 | 3.0e-5 | FAIL (volumes) | 5 |
| ds002422-sub-02 | 0.6105 / 0.7455 and 2.0260 / 2.6269 (82 %, 77 %) | 0 of 36 | 6 of 36: 2 1213.7 > 578.6; 3 742.3 > 534.7; 4 (left lateral ventricle) 803.3 > 479.1; 13 (left pallidum) 44.6 > 34.3; 15 (4th ventricle) 31.0 > 30.1; 63 (right choroid plexus) 97.7 > 73.9 | 5.5e-5 | FAIL (volumes) | 6 |
| ds004173-sub-603309 | 0.4296 / 0.8225 and 1.2849 / 2.3133 (52 %, 56 %) | 0 of 36 | 1 of 36: 26 10.1 > 3.0 | 7.4e-6 | FAIL (volumes) | 1 |
| ds005003-sub-RS001 | 0.6970 / 0.8744 and 2.1812 / 2.6846 (80 %, 81 %) | 0 of 36 | 1 of 36: 28 (left ventral diencephalon) 44.3 > 42.7 | 2.6e-5 | FAIL (volumes) | 1 |
| ds005454-sub-16 | 0.4006 / 0.4349 and 1.0380 / 1.1905 (92 %, 87 %) | 0 of 36 | 4 of 36: 5 (left inferior lateral ventricle) 45.7 > 43.2; 13 39.1 > 38.4; 17 50.6 > 47.7; 18 (left amygdala) 40.6 > 31.9 | 1.6e-4 | FAIL (volumes) | 4 |

**The whole trial: PASS** (item 11): no head outside rule B's displacement limits (the wide limits, mean / 95th
percentile: 0.7975 / 2.1198, 0.8558 / 3.2374, 1.2818 / 4.6896, 1.2724 / 3.4940, 1.6094 / 5.0796 and 0.6744 / 1.9334
mm), at most 6 structures with a miss on a head (18 in all, about 19.7 expected by chance), no structure with a miss
on four or more heads (2, 3, 13, 17 and 26 on two each), the first steps and every run's own checks on all six heads;
no head passes every check (each fails by its volumes alone). By side 14 of the 18 misses are left, 3 right and 1
midline, which chance gives with about 0.002 (item 11, "left and right"). On ds000228-sub-pixar008 the left white
matter's mean comes from one run: on the recorded inputs the candidate's labels hold 2,799 voxels more of it than
FreeSurfer's (and 1,033 fewer of the left cortex), while its other six runs differ from FreeSurfer's by 36 to 317
voxels, inside FreeSurfer's own differences (104 to 301, its runs on `p1` to `p6` against its recorded run)
**(observed)**. (Relay 36 judged the first three heads by every check, the other three then had no runs: 0 of 6.)

**The first verdicts: the clean room's relay-33 runs under the rule of 2026-12-16** (relay 35, `compare.py trial --tag
r33b`; seven runs per head, the clean room's build at four threads; each cell the mean / 95th-percentile displacement
in the brain in mm against FreeSurfer's run on the same inputs; the limits then rule A)**:**

| Head | recorded | p1 | p2 | p3 | p4 | p5 | p6 | mean of the seven | limits (average + margin) | the band's largest (the limits until 2026-12-16) | verdict |
|---|---|---|---|---|---|---|---|---|---|---|---|
| ds000005-sub-01 | 0.4501 / 1.2846 | 0.3662 / 0.9345 | 0.2127 / 0.5596 | 0.1925 / 0.5367 | 0.1835 / 0.5380 | 0.4503 / 1.6391 | 0.3251 / 0.9846 | **0.3115 / 0.9253** | 0.6157 / 1.6171 | 0.6205 / 1.6562 | **PASS** (both) |
| ds000228-sub-pixar008 | 0.4249 / 1.6112 | 0.4846 / 2.1779 | 0.2747 / 1.0157 | 0.5043 / 1.4375 | 0.5385 / 1.7800 | 0.2610 / 0.6828 | 0.5034 / 2.3010 | **0.4273 / 1.5723** | 0.5502 / 1.9976 | 0.5969 / 2.0877 | **PASS** (both) |
| ds005003-sub-RS001 | 1.0395 / 3.2152 | 0.9499 / 2.7227 | 0.3704 / 1.0559 | 0.5329 / 2.3630 | 1.0558 / 3.3481 | 0.4929 / 1.3492 | 0.4378 / 1.2143 | **0.6970 / 2.1812** | 0.7931 / 2.4199 | 1.0890 / 3.3559 | **PASS** (both) |

On every head no judged structure's mean Dice lies below its limit (35, 36 and 36 structures), and all 21 runs keep
the fixed fields, no negative node and the forms. The means of seven use 51 % / 57 % (ds000005-sub-01), 78 % / 79 %
(ds000228-sub-pixar008) and 88 % / 90 % (ds005003-sub-RS001) of rule A's limits. **The trial passed** under that
rule (on three heads): `compare.py trial --tag r33b` exited 0 with `heads passed: 3 of 3` (logs `<workspace>/oracles/logs/
fs-ca-register-r35-trial-r33b-2026-12-16.log`, the self-check `...-trial-freesurfer-...`).

**Earlier sets, four of the seven runs: observations, never verdicts** (relay 34, `--observe`; the limits then the
band's largest on six; under the new limits r32e's ds000228-sub-pixar008 means, 0.581 / 2.035 mm, would lie above
0.550 / 1.998)**:**

| Head | run set | recorded | p1 | p2 | p3 | mean of the four (the band's largest on six) | judged structures below their limit (mean Dice < limit) |
|---|---|---|---|---|---|---|---|
| ds000005-sub-01 | r31a | 0.507 / 1.408 | 0.316 / 0.980 | 0.498 / 1.529 | 0.278 / 0.852 | 0.400 / 1.193 (0.621 / 1.656) | none |
| | r32e | 0.615 / 1.693 | 0.424 / 1.016 | 0.220 / 0.711 | 0.441 / 1.332 | 0.425 / 1.188 (0.621 / 1.656) | none |
| ds000228-sub-pixar008 | r31a | 0.524 / 1.864 | 0.193 / 0.622 | 0.286 / 1.031 | 0.302 / 0.888 | 0.326 / 1.101 (0.597 / 2.088) | none |
| | r32e | 0.730 / 3.102 | 1.032 / 3.246 | 0.269 / 0.809 | 0.295 / 0.980 | 0.581 / 2.035 (0.597 / 2.088) | five: 26 (left accumbens) 0.9499 < 0.9500; 44 (right inferior lateral ventricle) 0.8550 < 0.8696; 63 (right choroid plexus) 0.8625 < 0.8795; 77 (white-matter hypointensities) 0.8137 < 0.8273; 85 (optic chiasm) 0.8945 < 0.9463 |
| ds005003-sub-RS001 | r31a | 0.362 / 1.123 | 0.589 / 2.463 | 0.990 / 2.918 | 0.578 / 2.682 | 0.630 / 2.296 (1.089 / 3.356) | none |
| | r32e | 0.747 / 2.310 | 0.658 / 2.309 | 0.355 / 0.938 | 0.483 / 1.394 | 0.561 / 1.738 (1.089 / 3.356) | none |

(Each run's cell: the mean / 95th-percentile displacement in the brain in mm, against FreeSurfer's run on the same
inputs. Every run kept the fixed fields, no negative node and the forms. `r31a` is the clean room's relay 31, `r32e`
its relay 32, the one its item 221 reported: ds000005-sub-01 PASS, ds000228-sub-pixar008 and ds005003-sub-RS001 FAIL
under the limits on three realisations.) These sets have no runs on `p4` to `p6`, so no verdict; the clean room's
relay 33 made all seven (`r33b`, above).

### 6.4 FreeSurfer's spread (the band), measured

- **Threads** **(observed)**: the recorded morphs are byte-identical at one and four threads on all six heads
  (`talairach.m3z` SHA-256 `be5c7199...` on ds000005-sub-01, `256a2d66...` ds000228-sub-pixar008, `b81ddeda...`
  ds002422-sub-02, `c17d6f10...` ds004173-sub-603309, `498901c4...` ds005003-sub-RS001, `57502401...`
  ds005454-sub-16; recon-all's four-thread runs had their own `mri_em_register` and `mri_ca_normalize` before it,
  whose voxels gave the same inputs). **Eight threads** **(observed)**: ds000005-sub-01's recorded inputs at eight
  threads give the same `talairach.m3z` byte for byte (`be5c7199...`) and the same `talairach.label_intensities.txt`, in
  1,648 s (2026-12-10, other agents' work beside it); ds000228-sub-pixar008 likewise (`256a2d66...`, 1,537 s, relay 28).
  Threads add nothing to the band.
- **Input perturbations** (the program repeats itself, so the band is measured the porting guide's way): `norm.mgz`
  is unsigned bytes, so "±0.5 of the last stored unit" becomes its equivalent for stored integers: every nonzero voxel
  moves by +1 with probability 1/8 and by −1 with probability 1/8 (kept within 1 to 255; zeros stay 0), which is the
  rounding of a value known to ±0.5 after adding noise of ±0.5 (realisation seeds 1 to 6, `p1` to `p6`: seeds 1, 2
  and 3 in relays 27 and 28, seeds 4, 5 and 6 by the user's decision of 2026-12-15; about 370,000 of 1,484,000 brain
  voxels changed on ds000005). The mask and the affine unchanged. Heads: ds000005-sub-01 (adult),
  ds000228-sub-pixar008 (a 3.5-year-old), ds005003-sub-RS001 (a glioma), and since relay 36 (the user's decision of
  2026-12-17) ds002422-sub-02 (an older adult at 1.5 T), ds004173-sub-603309 (strong instructed head motion) and
  ds005454-sub-16 (a multiband study's subject), their six realisations made with the same seeds. Each run at four
  threads (identical to one thread, above).

**The tool's reference** **(observed)**: FreeSurfer's `mri_ca_label` run by the tool on each head's recorded morph
gives the recorded `aseg.auto_noCCseg.mgz` voxel for voxel on all six heads (the cache and the environment reproduce
recon-all's step). The perturbed runs took 2,015 s at four
threads (ds000005, other agents' work beside them).

**The band** **(observed**, relays 27 and 28 for `p1` to `p3`, relay 34 for `p4` to `p6` (FreeSurfer's runs made by
the orchestrator on 2026-12-15 with `compare.py runs --seeds 4,5,6`), relay 36 for the three new heads (`compare.py
runs --seeds 1,2,3,4,5,6 --threads 4`, log `<workspace>/oracles/logs/careg-band-heads456.log`, three of its `p6` runs
made beside it at one thread); `compare.py band --write`, `band.json`; six realisations per head; the Dice means
recomputed in relay 36 without the background, which the tool had counted as a structure (each mean about 0.002
lower; no limit and no judged set changed)**)**:

| Head | realisation | displacement in the brain, mean / 95th pct / max (mm) | all valid nodes, mean / 95th pct (mm) | labels agree | Dice, smallest / mean (structures ≥ 100 voxels) | label intensities, largest difference |
|---|---|---|---|---|---|---|
| ds000005-sub-01 | p1 | 0.614 / 1.599 / 12.96 | 0.297 / 0.832 | 99.716 % | 0.677 / 0.932 | 2 |
|  | p2 | 0.538 / 1.427 / 10.12 | 0.504 / 1.033 | 99.735 % | 0.694 / 0.940 | 3 |
|  | p3 | 0.560 / 1.431 / 7.28 | 0.576 / 1.080 | 99.722 % | 0.677 / 0.938 | 3 |
|  | p4 | 0.461 / 1.193 / 13.14 | 0.260 / 0.627 | 99.759 % | 0.690 / 0.942 | 2 |
|  | p5 | 0.601 / 1.656 / 10.60 | 0.537 / 1.024 | 99.726 % | 0.738 / 0.941 | 2 |
|  | p6 | 0.620 / 1.568 / 9.17 | 0.546 / 1.072 | 99.710 % | 0.674 / 0.930 | 3 |
| | **band (six)** | **0.620 / 1.656** | | **99.710 %** | **0.674** | |
| ds000228-sub-pixar008 | p1 | 0.330 / 1.065 / 8.46 | 0.452 / 0.767 | 99.799 % | 0.833 / 0.959 | 4 |
|  | p2 | 0.400 / 1.454 / 9.11 | 0.305 / 0.565 | 99.781 % | 0.827 / 0.962 | 2 |
|  | p3 | 0.422 / 1.391 / 8.13 | 0.288 / 0.549 | 99.774 % | 0.781 / 0.954 | 3 |
|  | p4 | 0.597 / 2.088 / 10.31 | 0.461 / 1.089 | 99.740 % | 0.777 / 0.953 | 3 |
|  | p5 | 0.563 / 2.024 / 12.88 | 0.441 / 0.890 | 99.748 % | 0.799 / 0.953 | 4 |
|  | p6 | 0.486 / 1.925 / 12.04 | 0.304 / 0.732 | 99.785 % | 0.818 / 0.960 | 2 |
| | **band (six)** | **0.597 / 2.088** | | **99.740 %** | **0.777** | |
| ds002422-sub-02 | p1 | 0.656 / 1.855 / 8.97 | 0.801 / 1.992 | 99.488 % | 0.736 / 0.925 | 6 |
|  | p2 | 0.724 / 2.755 / 11.52 | 0.887 / 1.415 | 99.526 % | 0.729 / 0.925 | 6 |
|  | p3 | 0.377 / 1.194 / 7.72 | 0.240 / 0.553 | 99.641 % | 0.746 / 0.933 | 2 |
|  | p4 | 0.704 / 2.549 / 14.09 | 0.567 / 0.924 | 99.500 % | 0.746 / 0.928 | 6 |
|  | p5 | 0.247 / 0.822 / 6.10 | 0.441 / 0.817 | 99.718 % | 0.793 / 0.938 | 6 |
|  | p6 | 0.430 / 1.449 / 8.70 | 0.508 / 0.843 | 99.614 % | 0.748 / 0.934 | 2 |
| | **band (six)** | **0.724 / 2.755** | | **99.488 %** | **0.729** | |
| ds004173-sub-603309 | p1 | 0.567 / 1.638 / 9.06 | 0.267 / 0.575 | 99.479 % | 0.844 / 0.944 | 7 |
|  | p2 | 0.425 / 1.161 / 12.94 | 0.586 / 1.126 | 99.677 % | 0.872 / 0.952 | 4 |
|  | p3 | 0.886 / 2.203 / 9.22 | 0.504 / 0.966 | 99.428 % | 0.828 / 0.926 | 7 |
|  | p4 | 0.664 / 2.176 / 15.15 | 0.562 / 1.123 | 99.510 % | 0.810 / 0.945 | 7 |
|  | p5 | 0.750 / 2.203 / 15.15 | 0.629 / 1.232 | 99.443 % | 0.842 / 0.937 | 7 |
|  | p6 | 0.523 / 1.558 / 7.19 | 0.403 / 0.860 | 99.558 % | 0.870 / 0.948 | 7 |
| | **band (six)** | **0.886 / 2.203** | | **99.428 %** | **0.810** | |
| ds005003-sub-RS001 | p1 | 0.507 / 1.702 / 12.48 | 0.941 / 2.591 | 99.582 % | 0.786 / 0.948 | 3 |
|  | p2 | 0.461 / 1.291 / 22.41 | 1.018 / 2.367 | 99.589 % | 0.812 / 0.950 | 2 |
|  | p3 | 0.375 / 1.144 / 22.75 | 0.302 / 0.735 | 99.626 % | 0.779 / 0.954 | 2 |
|  | p4 | 1.089 / 3.356 / 13.12 | 0.397 / 1.152 | 99.325 % | 0.704 / 0.928 | 4 |
|  | p5 | 0.624 / 1.790 / 22.13 | 0.740 / 1.962 | 99.516 % | 0.702 / 0.939 | 2 |
|  | p6 | 0.359 / 0.859 / 7.62 | 0.190 / 0.357 | 99.630 % | 0.766 / 0.940 | 3 |
| | **band (six)** | **1.089 / 3.356** | | **99.325 %** | **0.702** | |
| ds005454-sub-16 | p1 | 0.347 / 0.849 / 5.57 | 0.623 / 2.030 | 99.788 % | 0.761 / 0.947 | 18 |
|  | p2 | 0.286 / 0.765 / 5.17 | 0.329 / 1.077 | 99.793 % | 0.793 / 0.950 | 6 |
|  | p3 | 0.452 / 1.400 / 6.35 | 0.315 / 0.995 | 99.715 % | 0.816 / 0.941 | 5 |
|  | p4 | 0.416 / 0.811 / 5.46 | 0.952 / 2.777 | 99.801 % | 0.814 / 0.956 | 4 |
|  | p5 | 0.210 / 0.582 / 4.16 | 0.249 / 0.871 | 99.819 % | 0.794 / 0.952 | 5 |
|  | p6 | 0.301 / 0.886 / 4.45 | 0.183 / 0.584 | 99.760 % | 0.822 / 0.949 | 5 |
| | **band (six)** | **0.452 / 1.400** | | **99.715 %** | **0.761** | |

The band row is the largest mean and 95th percentile and the smallest agreement and Dice over the six. §6.3 uses
the six runs' **average plus rule B's margin** for the two displacements (`1.1210 × sd`, the user's decision of
2026-12-17; the next table), the smallest Dice **per structure** (`band.json`'s `dice`; the judged structures, §6.3
item 4) and rule B on each judged structure's volume differences (`band.json`'s `volume`; below), as limits for runs
each measured against FreeSurfer's run on the same inputs; the largest stays in `band.json` (`disp_mean_mm`,
`disp_p95_mm`) for reference. On the three new heads too every run keeps the fixed fields, the node coordinates and
labels, no negative node (smallest volume ratio 0.020 to 0.256 in the runs; 0.097, 0.130 and 0.166 in the recorded
morphs), every label in the label intensities and the 325 forms in order (`forms`: 26 fitted labels, but 25 in five of
ds005454-sub-16's six runs, one label the recorded run fits being rejected there, a band quantity, §5); the original
positions differ by up to 3.7 to 12.8 voxels;
FreeSurfer's labels on `p1` to `p6` hold the judged set of the recorded labels on every head but one run: on
ds005454-sub-16 the optic chiasm (85; 115 voxels in the recorded labels) holds 94 in `p5`'s (the judged set is the
recorded labels', §6.3 item 4) **(observed**, `trial --freesurfer`, relay 36**)**.

**The limits (rule B, the user's decision of 2026-12-17)** **(observed**, relay 36, `compare.py band --write`:
`band.json`'s `disp_mean_avg_mm`, `disp_mean_sd_mm`, `limit_mean_mm`, their `p95` kin and `limit_factor` 1.121043;
log `<workspace>/oracles/logs/fs-ca-register-r36-band-2026-12-17.log`**)**:

| Head | average of the six: mean / 95th pct (mm) | standard deviation (divisor 5) | margin (1.1210 × sd) | **limit (rule B)** | the band's largest | six decimals |
|---|---|---|---|---|---|---|
| ds000005-sub-01 | 0.5658 / 1.4792 | 0.0606 / 0.1676 | 0.0680 / 0.1879 | **0.6338 / 1.6671** | 0.6205 / 1.6562 | 0.633767 / 1.667118 |
| ds000228-sub-pixar008 | 0.4663 / 1.6576 | 0.1019 / 0.4134 | 0.1142 / 0.4634 | **0.5806 / 2.1210** | 0.5969 / 2.0877 | 0.580568 / 2.121012 |
| ds002422-sub-02 | 0.5229 / 1.7706 | 0.1986 / 0.7639 | 0.2226 / 0.8563 | **0.7455 / 2.6269** | 0.7242 / 2.7547 | 0.745534 / 2.626902 |
| ds004173-sub-603309 | 0.6358 / 1.8232 | 0.1666 / 0.4372 | 0.1867 / 0.4901 | **0.8225 / 2.3133** | 0.8863 / 2.2032 | 0.822549 / 2.313331 |
| ds005003-sub-RS001 | 0.5692 / 1.6903 | 0.2722 / 0.8869 | 0.3051 / 0.9943 | **0.8744 / 2.6846** | 1.0890 / 3.3559 | 0.874369 / 2.684562 |
| ds005454-sub-16 | 0.3354 / 0.8821 | 0.0887 / 0.2751 | 0.0995 / 0.3084 | **0.4349 / 1.1905** | 0.4518 / 1.4000 | 0.434861 / 1.190493 |

The limits on the first three heads are the orchestrator's (0.6338 / 1.6671, 0.5806 / 2.1210 and 0.8744 / 2.6846 mm, to
four decimals). Rule B's limits lie above rule A's (below) on every head; against the band's largest they lie above
it for both measures on ds000005-sub-01, for the 95th percentile on ds000228-sub-pixar008 and ds004173-sub-603309 and
for the mean on ds002422-sub-02, and below it otherwise, most on ds005003-sub-RS001 (about a fifth: one run, `p4`, set
the largest there). The new
heads' bands: ds002422-sub-02 (1.5 T) and ds004173-sub-603309 (strong motion) move as much as the first three
(averages 0.52 and 0.64 mm), ds005454-sub-16 least (0.34 mm).

**The volumes' limits** **(observed**, relay 36, `band.json`'s `volume`**)**: rule B on FreeSurfer's six absolute
differences per judged structure. Per head, 35 or 36 judged structures; the limits run from 3 mm³ (ds004173-sub-603309's left accumbens, 290 voxels:
FreeSurfer's six differences a few voxels) to 22,671 mm³ (the same head's right cerebral white matter, 216,115
voxels, where five of FreeSurfer's six runs hold 16,516 to 18,643 voxels fewer or more than its recorded run and one
1,023: the recorded run is the odd one there), and from 0.14 % of a structure's volume (the cerebral white matter
and cortex) to 32 % (a choroid plexus), with a median of 1.9 % to 2.9 % per head. The structures left out (below 100
voxels, §6.3 item 10) on the new heads: ds002422-sub-02 a left vessel (15 voxels; FreeSurfer's differences 1, 2, 2, 1,
0, 0), the 5th ventricle (1; 1, 1, 0, 1, 0, 1), a right vessel (2; 1 or 2) and the non-white-matter hypointensities
(80, absent from the reference; 1 voxel in one run); ds004173-sub-603309 a left vessel (6; 0, 0, 2, 0, 0, 0) and a
right vessel (8; 3 to 8); ds005454-sub-16 a left vessel (22; 0 to 8) and a right vessel (21; 3 to 24).

**The limits of 2026-12-16 (rule A, the limits until 2026-12-17)** **(observed**, relay 35, `compare.py band --write`: `band.json`'s
`disp_mean_avg_mm`, `disp_mean_sd_mm`, `limit_mean_mm` and their `p95` kin; the margin `t(0.95, 5) × sd / √6`,
t = 2.0150**)**:

| Head | average of the six: mean / 95th pct (mm) | standard deviation (divisor 5) | margin | **limit (average + margin)** | the band's largest (the limits until 2026-12-16) | the limit against the largest |
|---|---|---|---|---|---|---|
| ds000005-sub-01 | 0.5658 / 1.4792 | 0.0606 / 0.1676 | 0.0499 / 0.1379 | **0.6157 / 1.6171** | 0.6205 / 1.6562 | −0.8 % / −2.4 % |
| ds000228-sub-pixar008 | 0.4663 / 1.6576 | 0.1019 / 0.4134 | 0.0838 / 0.3401 | **0.5502 / 1.9976** | 0.5969 / 2.0877 | −7.8 % / −4.3 % |
| ds005003-sub-RS001 | 0.5692 / 1.6903 | 0.2722 / 0.8869 | 0.2239 / 0.7296 | **0.7931 / 2.4199** | 1.0890 / 3.3559 | −27.2 % / −27.9 % |

(Six decimals, as the orchestrator checked them: 0.615673 / 1.617091, 0.550155 / 1.997646 and 0.793139 / 2.419891
mm.) The new limits lie a little below the largest of six on ds000005-sub-01 and ds000228-sub-pixar008 and about a
quarter below it on ds005003-sub-RS001, where one run (`p4`) set the largest; they lie above the limits on three
realisations that relays 28 to 33 used (the next table) on every head, because the six runs' average and scatter
include `p4` to `p6`.

**The limits on three and on six realisations** **(observed**, relay 34; the band on three is the one relays 28 to 33
used**)**:

| Head | band on `p1` to `p3`: mean / 95th pct (mm), smallest Dice | band on `p1` to `p6` | the runs that set the new values | judged structures whose Dice limit fell |
|---|---|---|---|---|
| ds000005-sub-01 | 0.614 / 1.599, 0.677 | 0.621 / 1.656, 0.674 | mean `p6`, 95th pct `p5`, Dice `p6` | 10 of 35 (most: 44, right inferior lateral ventricle, 0.907 to 0.867) |
| ds000228-sub-pixar008 | 0.422 / 1.454, 0.781 | 0.597 / 2.088, 0.777 | `p4` for all three | 6 of 36 (most: 77, white-matter hypointensities, 0.853 to 0.827) |
| ds005003-sub-RS001 | 0.507 / 1.702, 0.779 | 1.089 / 3.356, 0.702 | mean and 95th pct `p4`, Dice `p5` | 20 of 36 (most: 5, left inferior lateral ventricle, 0.836 to 0.704; 63, right choroid plexus, 0.858 to 0.784; 2, left cerebral white matter, 0.95 to 0.946) |

On ds000005-sub-01 the limits moved by 1 to 4 %; on ds000228-sub-pixar008 by 41 % (mean) and 44 % (95th percentile),
all three new runs lying above the old limits' 95th percentile; on ds005003-sub-RS001 they doubled (mean 2.15 times,
95th percentile 1.97 times), from one run, `p4`, whose labels also differ most (0.68 % of the voxels). `p4` is an
ordinary run of the same perturbation (seed 4: 526,261 voxels moved by one unit, the other five seeds 526,687 to
527,778), and every check of the next paragraph holds for it. On ds005003-sub-RS001 FreeSurfer's own left cerebral
white matter falls below PLAN.md §11.3's 0.95 in one run (`p4`, 0.946). These largest values were §6.3's limits
until 2026-12-16; how strongly one run moved them is why the user chose the average plus a margin that day (the
table above).

On every realisation of every head the morph's fixed fields (header, geometries, type, affine), its node coordinates
and its node labels were identical to the reference's, no label was missing from the label intensities (largest
difference 2 to 4, the peak column), the final morph had no negative node (smallest volume ratio 0.013 to 0.36), the
line forms kept all 325 forms in the recorded order with the same 26 fitted labels and rejections (§5), and the
original positions differed by up to 6.5 to 18.4 voxels (§3.5: the start of the last level). **Eight threads**
(ds000005-sub-01 and ds000228-sub-pixar008, `t8`): the recorded morph and label intensities byte for byte. The
perturbed runs took 1,855 to 2,353 s (`p1` to `p3`) and 1,918 to 2,516 s (`p4` to `p6`) at four threads, the
eight-thread runs 1,648 and 1,537 s, all beside other agents' work (not the speed plan's timings, §7).

**The self-check** (`compare.py trial --freesurfer`; **observed**, relay 34 and again relay 35 under the new limits: 3
of 3 heads PASS, 21 runs): it judges FreeSurfer's own seven runs per head (its recorded morph and the band's `p1` to
`p6`) by §6.3's rule as if they were a candidate's. Each run is measured against FreeSurfer's run on the same
inputs, which is that run itself, so every displacement is 0 and every Dice 1 by construction. What it compares is
the tool's own pairing and checks: that each run is paired with the reference on its own inputs (§6.3 item 2: the
morph, the labels `mri_ca_label` gives with it, the label intensities, the standard output), that the judged set of
structures is the band's (item 4: FreeSurfer's labels on `p1` to `p6` hold the same set as on the recorded inputs),
and FreeSurfer's per-run checks (item 6: the fixed fields, no negative node in the final morph, the forms against
the run's own output). It must pass: a rule that failed FreeSurfer itself would judge a candidate by something
FreeSurfer does not do (a fixed field, a fold or a form its own runs break), or would pair a run with the wrong
reference, and could then fail a candidate as good as FreeSurfer. It does not test the limits (a mean of 0 lies
below any): those are the band's measurement, above.

**The first steps** **(observed**, relay 36, `compare.py first-steps --fs --affine-seeds 1,2,3,4,5,6`, logs
`<workspace>/oracles/logs/fs-ca-register-r36-first-steps*-2026-12-17.log`**)**: FreeSurfer's runs with `-levels 1 -N 1`
and `-levels 1 -N 2` on each head's recorded inputs at one thread (about 4 and 6 minutes), and the same with the
affine's twelve entries each multiplied by `1 ± 2⁻²³` (seeds 1 to 6 for `-N 1`, 1 and 2 for `-N 2`). The recorded full
runs print the same 48 `init RMS` values at one, four (recon-all's run) and eight threads (`t8`, two heads) on all six
heads, and each `-N 1` run's starting energy is the recorded run's first `init RMS`. Relative movements from the
run on the recorded affine; the last two columns are the clean room's relay-33 build (`cand-bin-r33b`, one thread)
against FreeSurfer's run on the same inputs:

| Head | start | after the first step | its movement in the six realisations | the start's largest movement | the later two values' largest | after two steps (its two realisations' movement) | `r33b`: the judged two | `r33b`: after two steps |
|---|---|---|---|---|---|---|---|---|
| ds000005-sub-01 | 0.777579 | 0.746471 | 1.3e-6, 4.0e-6, 1.3e-6, 2.7e-5, 2.4e-5, 0 | 0 | 1.6e-4 | 0.730788 (8.9e-5, 5.2e-5) | 4.6e-5 | 2.2e-4 |
| ds000228-sub-pixar008 | 0.843428 | 0.772501 | 1.0e-5, 1.4e-5, 1.0e-5, 1.9e-5, 5.2e-6, 5.2e-6 | 1.2e-6 | 4.8e-5 | 0.754659 (0, 1.2e-5) | 3.0e-5 | 7.6e-5 |
| ds002422-sub-02 | 1.02636 | 0.980616 | 0, 0, 0, 0, 0, 0 | 0 | 4.2e-5 | 0.949404 (3.2e-6, 1.1e-6) | 5.5e-5 | 2.4e-5 |
| ds004173-sub-603309 | 0.881709 | 0.815189 | 4.4e-5, 1.12e-4, 1.03e-4, 5.9e-5, 0, 1.08e-4 | 1.1e-6 | 1.4e-4 | 0.796552 (2.9e-5, 7.5e-5) | 7.4e-6 | 5.1e-5 |
| ds005003-sub-RS001 | 0.92023 | 0.832739 | 0, 1.2e-6, 1.2e-6, 1.2e-6, 1.2e-6, 0 | 1.1e-6 | 1.3e-5 | 0.804795 (1.9e-5, 2.5e-5) | 2.6e-5 | 1.9e-5 |
| ds005454-sub-16 | 1.0969 | 0.972097 | 0, 1.0e-6, 1.0e-6, 3.1e-6, 0, 4.1e-6 | 0 | 1.9e-5 | 0.910691 (3.3e-6, 3.3e-6) | 1.6e-4 | 6.9e-5 |

The tolerance of §6.3 item 9 follows from the fourth column (its largest, 1.12e-4: 3e-4 is at least twice it). On
ds004173-sub-603309 FreeSurfer's energy after the first step takes one of three values (0.815189 in the recorded run
and one realisation, about 0.81514 in two, about 0.81510 in three): its step search there has nearly equal steps, and a
last-bit change picks another. The clean room's relay-33 build is within the tolerance on all six heads (7.4e-6 to 1.6e-4); its
differences do not follow FreeSurfer's own movements head by head (5.5e-5 on ds002422-sub-02, where FreeSurfer's value
never moved; 1.6e-4 on ds005454-sub-16, where it moved by at most 4.1e-6; 7.4e-6 on ds004173-sub-603309, where it
moved most): an implementation that rounds differently throughout moves the value by more than one change of the
affine does, on most heads up to about 5e-5.

**ds005454-sub-16's first step, 1.6e-4: the step, not the renormalisation** **(observed**, relay 37, the clean room's
item 228; `compare.py experiment ... --candidate`, FreeSurfer through the cache and the clean room's relay-34 build,
both at one thread; logs `<workspace>/oracles/logs/fs-ca-register-r37-item228*-2026-12-20.log`**)**. The judged value
after the first step is measured with the atlas renormalised after registration 1 (§4.9). Four short runs separate
the two: (1) with `-tol 0.25 -SMOOTH 40 -levels 1 -N 1` before recon-all's arguments and without `-align-after`
(registration 1 as recon-all's, no renormalisation, then registration 4: §4.5), registration 4's `init RMS` is the
energy after registration 1's first step with the **original** atlas: FreeSurfer 0.947759, the candidate 0.94778,
relative **2.2e-5** (ds000005-sub-01: 0.712239 and 0.712198, 5.8e-5); (2) `-write_gca` with `-levels 1 -N 1`: the
two programs' renormalised atlases (42,381,584 bytes each) differ in 7 of their single-precision numbers, each by one
unit in the last place; the renormalisation's printed lines differ only in Right_Caudate's `gca=75.2` against
`75.3` and Right_Cerebellum_Cortex's `mri peak = 0.04726` against `0.04727` and 12,689 against 12,688 voxels; (3)
`-NONEG 2 -levels 1 -N 0` (no step: the renormalised atlas's energy at the affine placement, the same positions on
both sides): **1.10319 on both**, all six printed digits; (4) `-NONEG 2 -levels 1 -N 1` (the renormalised atlas's
energy after the first step, registration 4 with `λ_L` 0): 0.973832 against 0.973985, **1.57e-4**. So the
renormalised atlas and its energy are FreeSurfer's, and the difference is the first step's positions: a small,
systematic difference (the candidate's value moves by about 1e-5 under the affine's last-digit changes, the clean
room's measurement, FreeSurfer's by at most 4.1e-6, above) that the renormalised atlas's energy weighs about seven
times as heavily as the original atlas's (a reading, not measured: the step was taken on the original atlas, whose
energy is nearly stationary along it, while the renormalised one is not). Within the tolerance (§6.3 item 9); nothing
in the printed values shows the step's cause.

What the band shows: quantisation-level noise in `norm.mgz` moves FreeSurfer's morph by 0.33 to 1.09 mm on average in
the brain and 0.86 to 3.36 mm at the 95th percentile (largest node moves 7 to 23 mm), beyond PLAN.md §11.3's
registration row (0.2 and 0.5 mm) in every realisation, so the band, not the row, decides; the labels it gives differ
in 0.20 to 0.68 % of the voxels; the smallest Dice are the small structures (ds000005 p1,
Dice and the reference's voxels: label 72 (5th ventricle) 0.29 of 5; 63 (right choroid plexus) 0.68 of 487; 31 (left
choroid plexus) 0.69 of 394; 30 (left vessel) 0.74 of 10; 5 (left inferior lateral ventricle) 0.79 of 71; 85 (optic
chiasm) 0.83 of 150; 77 (white-matter hypointensities) 0.87 of 1,455; 58 (right accumbens) 0.88 of 559; 54 (right
amygdala) 0.90 of 1,554; 44 (right inferior lateral ventricle) 0.91 of 193; 26 (left accumbens) 0.91 of 475;
ds005003 also the left pallidum, 0.87).


### 6.5 The candidate

```sh
python -P validation/investigations/freesurfer-mri-ca-register-compare/compare.py candidate \
  --head ds000005-sub-01 --candidate '<the candidate program>' --threads 1 [--tag <tag>] [--realisation p1]
python -P validation/investigations/freesurfer-mri-ca-register-compare/compare.py trial \
  --tag <tag> [--candidate '<the candidate program>' --threads 8] [--heads <heads>] [--json <file>] [--observe]
python -P validation/investigations/freesurfer-mri-ca-register-compare/compare.py trial --freesurfer
python -P validation/investigations/freesurfer-mri-ca-register-compare/compare.py first-steps \
  [--heads <heads>] [--candidate '<the candidate program>' --tag <tag> --threads 1] [--judge]
python -P validation/investigations/freesurfer-mri-ca-register-compare/battery_chance.py
python -P validation/investigations/freesurfer-mri-ca-register-compare/trial_rule.py \
  [--design 'Dk:2:0.9995 S:11:4'] [--shape folded] [--draws 200000] [--power-draws 40000]
python -P validation/investigations/freesurfer-mri-ca-register-compare/asymmetry.py [--cand <trial json>]
python -P validation/investigations/freesurfer-mri-ca-register-compare/compare.py experiment --head <head> \
  --tag <tag> --extra '<options before recon-all's>' [--without=-align-after] [--no-label] [--threads 1] \
  [--candidate '<the candidate program>' --cand-tag <tag>]
```

The candidate is given recon-all's arguments (§1) after its own, runs in a folder holding the three inputs, and must
write `transforms/talairach.m3z` and `talairach.label_intensities.txt` there. The tool then runs FreeSurfer's
`mri_ca_label` on its morph (served from the cache when the morph is FreeSurfer's own) and prints §6.2's measures
beside §6.3's limits (and the band's largest) with a verdict per measure (one run: a diagnostic). `--realisation p1` (or `p2` to `p6`) runs it on
§6.4's perturbed `norm.mgz` of that seed, in the work folder `cand-<tag>-p1` (the recorded inputs: `cand-<tag>`), and
measures it against FreeSurfer's run on the same inputs (§6.3 item 2: the band's `p1`). **`trial`** is §6.3's
judgement: for each head (by default the three with a band) it reads the candidate's seven runs `cand-<tag>`,
`cand-<tag>-p1` to `-p6`, first making the missing ones with `--candidate` (one after the other, at `--threads`),
measures each against FreeSurfer's run on the same inputs, prints each run's measures and item-6 checks, the judged
structures (item 4, with whether FreeSurfer's `p1` to `p6` labels hold the same set), the means over the seven against
the limits, a line `for the whole-trial rule: displacement within rule B yes|NO, within the wide limit (mean <mm>,
p95 <mm>) yes|NO; structures with a miss <n> (<labels>)` and the head's `every check: PASS` or `FAIL (<the families
that miss>)`, then, below the heads, `heads passing every check: <n> of 6` and the whole trial's verdict and lines
(§6.3 item 11); while a head has fewer than seven runs it gives no verdict, prints `verdict: none, INCOMPLETE (<n> of
7 runs; missing <the runs>)` and makes no means, and the whole trial prints `WHOLE TRIAL: none, INCOMPLETE (heads
without a verdict: <heads>)`. `--observe` prints the
means over the runs there against the limits all the same, as an observation (`verdict: none, an observation on <n>
of 7 runs (missing ...)`), never a verdict. Below each head's displacement means it prints the volumes' line
(`volumes: <n> of <m> judged structures within their limit`, and the structures outside with their mean difference
and limit) and, before them, the first steps' lines (`first steps -N 1: ...`, `-N 2: ...`: FreeSurfer's four values,
the candidate's, the largest relative difference of the first two and of the later two); `trial --candidate` first
makes the first-steps runs it lacks (`cand-<tag>-first-n1`, `-n2`, on the recorded inputs, at `--threads`), and a head
without them gets `verdict: none, INCOMPLETE (the first-steps runs)`. `first-steps` alone runs and prints item 9: with
`--candidate` it makes the candidate's runs where missing and judges them (`--judge` judges runs already made), and
before them it prints FreeSurfer's: the recorded full runs' 48 `init RMS` lines at one thread against recon-all's
four-thread run and the eight-thread run where there is one, FreeSurfer's `-levels 1 -N k` runs (`fs-first-n<k>`; with
`--fs` it makes the missing ones through the cache, and with `--affine-seeds 1,2` also on the affine's last-digit
realisations `fs-first-n<k>-a<seed>`: each of the affine's twelve entries multiplied by `1 ± 2⁻²³`, its sign drawn from
the seed) and each realisation's relative differences from the recorded one. `trial`'s exit status is 0 only when
the whole trial passes (§6.3 item 11; until relay 37: when every head passed every check); `--json` writes each
head's runs, its `summary` (the parts item 11 judges) and `whole_trial`. `--freesurfer` judges
FreeSurfer's own runs (its recorded morph and the band's `p1` to `p6`), each against itself (§6.3: distance 0 by
construction; the per-run checks remain). `trial` prints, below each head's means, the same means against the band's
largest (the limits until 2026-12-16) for reference; the verdict uses only §6.3's limits (rule B). `band` keeps measuring the
band runs against the recorded run (§6.4: FreeSurfer's own variability) and, with `--write`, writes per head the
largest (`disp_mean_mm`, `disp_p95_mm`), the average, the standard deviation (divisor `n − 1`), `t(0.95, n − 1)`, rule
B's factor (`limit_factor`: `t(0.95, n − 1) × √(1/n + 1/7)`) and the limits (`limit_mean_mm`, `limit_p95_mm`), the
judged structures (`judged`) and each structure's volume limit (`volume`: FreeSurfer's six differences, their average,
sd and limit) into `band.json` (a `band.json` without the limits stops `trial` and
`candidate` with a message to rewrite it); it reads FreeSurfer's runs `p1` to `p6` and `t8` only (runs with other
options, candidates and experiments are never the band; FreeSurfer's whole runs with the affine's last digit changed,
`aff<k>`, made by `runs --affine-seeds <k,...>`, are kept beside them in `variants`, never in the limits).
`trial_rule.py` computes item 11's figures from `band.json` (the pass chance of a program as good as FreeSurfer, by
two models and by FreeSurfer's runs against themselves, and the power against the worse programs it names; with no
`--design` it prints the table of designs compared); `asymmetry.py` the left and right figures (FreeSurfer's band,
its runs against themselves, its `aff<k>` runs, and with `--cand` a candidate's trial file). `experiment` runs
FreeSurfer's program with `--extra` before recon-all's arguments (`--without=-align-after` leaves that flag out; the
other arguments stay), in the work folder `exp-<tag>`, through the cache, then its labels and measures (`--no-label`:
neither); with `--candidate` it also runs the candidate on the same arguments in `cand-<cand-tag>-exp-<tag>` and
prints the two programs' `init RMS` values side by side with their relative differences.

### 6.6 The command line

`compare.py cli [--candidate '<command line>'] [--show n]` runs 23 short cases (no registration: the help letters,
`--help`, `--version`, an unknown option, a long option taken by its letter, options without their arguments, an
unreadable transform, input, mask and atlas, a RAS-to-RAS transform, two inputs for a one-input atlas, an unmade
diagnostic file, 21 insertions, 101 `-ri`, `-invert-and-save` of a missing morph, every descent setting with its
message) through the cache and compares status, standard output and standard error with the candidate's. Expected
differences by default: FS-271's crashes (the candidate's message instead), FS-273.

### 6.7 The steps per descent (relay 29)

```sh
python -P validation/investigations/freesurfer-mri-ca-register-compare/compare.py steps \
  --head ds000005-sub-01 [--log <a candidate's run folder name, e.g. cand-1, or a file of its output>]
```

prints, for each of the 48 descents (4 registrations × 6 levels × 2 sub-levels), its registration, level and
sub-level, FreeSurfer's `init RMS` and its **step count** in the recorded run and in each band run of §6.4 (`p1` to
`p3`, `t8`), and the candidate's beside them, marked `OUTSIDE` when it lies outside FreeSurfer's counts; then the
totals. The count is read from the output (§5: one empty line per step, none for the step that ends the descent), so
a candidate's count is right only if its output follows §5. A diagnostic, not a measure of §6.2: the step counts are
not judged; the morph and the labels are.

FreeSurfer's own counts **(observed)** move a great deal under the band's perturbations, although the morphs stay
within §6.4's band:

| Head | Total steps (recorded; perturbed p1 to p6; 8 threads) | Per registration 1 / 2 / 3 / 4 (recorded) | Descents with the same count in every run (in parentheses: with p1 to p3 only) | First descent |
|---|---|---|---|---|
| ds000005-sub-01 | 629; 636, 579, 575, 624, 590, 621; 629 | 70 / 423 / 78 / 58 | 4 of 48 (6) | 32; 9, 9, 11, 9, 11, 9; 32 |
| ds000228-sub-pixar008 | 510; 661, 615, 484, 580, 575, 519; 510 | 91 / 301 / 78 / 40 | 14 of 48 (15) | 22; 26, 22, 22, 22, 22, 19; 22 |
| ds005003-sub-RS001 | 564; 617, 593, 591, 603, 551, 558 | 82 / 351 / 73 / 58 | 6 of 48 (12) | 22; 14, 38, 26, 14, 12, 24 |

(`p4` to `p6` added in relay 34.) The recorded total equals the recorded `Calls to gcamComputeGradient` (629 on
ds000005-sub-01), one gradient per step. The widest single descents: registration 2, level 4, second sub-level on
ds000005-sub-01 (35; 58, 55, 5, 44, 28, 54) and on ds000228-sub-pixar008 (9; 80, 81, 63, 104, 116, 54), registration
2, level 3, first sub-level on ds000228-sub-pixar008 (62; 120, 16, 7, 6, 8, 16). The candidate of the clean room's
relay 27 on ds000005-sub-01 (`cand-r27full2`, run before relay 29's §4.7): 831 steps (114 / 502 / 109 / 106), 31 of
48 descents outside FreeSurfer's counts, its first descent 13 (12 empty lines; as the tool counts them, which assumes §5's rule for the ending step).

### 6.8 FreeSurfer without the length limit (relay 31, the clean room's item 207)

```sh
python -P validation/investigations/freesurfer-mri-ca-register-compare/compare.py experiment \
  --head ds000228-sub-pixar008 --tag maxgrad-off --extra='-MAX_GRAD 1e30' --threads 8
python -P validation/investigations/freesurfer-mri-ca-register-compare/compare.py steps \
  --head ds000228-sub-pixar008 --variants recorded,t8,exp-maxgrad-off [--log <a candidate's run>]
```

runs FreeSurfer's own program on the head's own inputs with the length limit of §4.7 step 5 out of reach (`-MAX_GRAD
1e30`, a documented option; nothing else changed) and measures it like a candidate. **Observed** (2026-12-14, eight
threads, the threads changing nothing, §6.4; track A's replica running beside it):

| ds000228-sub-pixar008 | FreeSurfer (recorded; t8 the same) | FreeSurfer without the limit | the clean room's relay-29 candidate (`cand-r29b-ds000228`) |
|---|---|---|---|
| gradients (`Calls to gcamComputeGradient`, = steps) | 510 | 775 | 852 |
| likelihood energies (`Calls to gcamLogLikelihoodEnergy`) | 3,759 | 3,982 | 4,138 |
| last descent's `init RMS` | 0.400068 (band runs 0.3996 to 0.4016) | 0.40414 | 0.425264 |
| registration 2, first four descents: steps | 39, 29, 33, 9 | 97, 20, 133, 47 | 86, 16, 126, 58 |
| registration 2, descents 2 to 4: `init RMS` | 0.6728, 0.6632, 0.6037 | 0.6589, 0.6570, 0.5752 | 0.6578, 0.6568, 0.5731 |
| registration 4, first descent: `init RMS` | 0.4149 | 0.4324 | 0.4409 |
| displacement in the brain against the recorded morph, mean / p95 | (band 0.4219 / 1.4536 mm) | **0.4506 / 1.5232 mm: outside** | 1.0533 / 2.8732 mm (measured here from its run folder) |
| labels | (band) | agree 99.780 %; 4 structures just below their band (17: 0.9498; 58: 0.9180; 63: 0.8744; 77: 0.8479) | agree 99.612 %, smallest Dice 0.7101 |
| folds of the final morph | none | none (smallest ratio 0.026) | |

| ds000005-sub-01 | FreeSurfer (recorded; t8 the same) | FreeSurfer without the limit | the clean room's relay-29 candidate (`cand-r29b-ds000005`) |
|---|---|---|---|
| gradients (= steps) | 629 (band runs 575 to 636) | 648 | 788 |
| likelihood energies | 4,301 | 4,416 | 4,621 |
| last descent's `init RMS` | 0.384602 (band runs 0.3804 to 0.3870) | 0.386252 | 0.397504 |
| displacement in the brain, mean / p95 | (band 0.6140 / 1.5990 mm) | 0.4593 / 1.2738 mm: inside | 0.7987 / 2.5486 mm |
| labels | (band) | agree 99.772 %; one structure just below its band (17: 0.9415 against 0.9472) | agree 99.672 %, smallest Dice 0.7378 |
| unfolding lines (§5) | 116 | 40 | |

(The band figures in these tables are the band on `p1` to `p3` as it stood in relay 31; on six realisations they are
§6.4's, and §6.3 judges on seven runs, not on one.) On ds000228-sub-pixar008, without the limit FreeSurfer's own program does what the clean room's candidate did: much
longer descents in registration 2's coarse levels (its momentum phases), a lower RMS there, a higher one from
registration 3 on, and a result outside FreeSurfer's band; in registration 2's first levels its step counts and
`init RMS` nearly equal the candidate's. On ds000005-sub-01 the limit changes less (19 more steps, the morph within
the band, the left hippocampus just below). So the length limit is MUST (FreeSurfer leaves its own band without it on
one head of two), and it accounts for most of the candidate's extra steps on ds000228 (265 of its 342) but for little
of them on ds000005 (19 of 159), and for only part of its higher final energy (0.0041 of 0.0252; 0.0017 of 0.0129)
and of its distance from the recorded morph (FreeSurfer without the limit 0.45 and 0.46 mm; the candidate 1.05 and
0.80 mm): a clean room with the limit checks the band again (§6.3) before looking further; `steps` beside a
FreeSurfer run then shows where its descents still part.

## 7. The speed plan

`compare.py speed --heads <heads> --candidate '<command line>' --threads 1,4,8 --repeats 3` times FreeSurfer's
program (never served from the cache) and the candidate in turns (FreeSurfer, candidate, FreeSurfer, ...) on the same
inputs at the same thread count, and prints the medians. FreeSurfer's own times **(observed)**: 5,603 to 6,823 s at
one thread and 2,757 to 3,702 s at four threads on the six heads (recon-all's recorded runs, other work beside them);
on 2026-12-10, beside other agents' work: 2,015 to 2,070 s at four threads (the perturbed runs of three heads) and
1,648 s at eight threads (ds000005-sub-01). These are single runs beside other work, not the plan's timings.
The candidate's goal: faster at every thread count (no target number); the report names the thread counts and what
else ran on the machine.

**The clean room's first timing** (its relay 34, item 230; `compare.py speed --heads ds000005-sub-01 --threads 1,4,8
--repeats 3` under the timing lock, 2026-12-20 03:35-08:31, beside tracks A and C's work, load 8 to 55; log
`<workspace>/oracles/logs/fs-cleanroom-2-r34-speed.log`; its build of 528b2afc, which makes the same 706 gradients and
the same morph as its trial build on that head) **(observed**, medians of three**)**: one thread FreeSurfer 4,067.0 s,
the candidate 848.1 s (4.80 times as fast); four threads 1,903.6 s and 262.0 s (7.27 times); eight threads 1,819.6 s
and 181.9 s (10.0 times). FreeSurfer gains 2.1 times from one to four threads and 2.2 times to eight, the candidate
3.2 and 4.7 times.

## 8. Defects

| ID | What FreeSurfer does | Default | `reproduce` |
|---|---|---|---|
| FS-271 | an option given fewer arguments than it takes: reads past the arguments (a crash for numbers and files read at once; a name the option only keeps printed as `(null)` and the program goes on) | `mri_ca_register: option <argument> needs more arguments`, status 1, for both kinds (rule B; relay 34: the kept names too, as the replica) | status 139 and nothing printed where FreeSurfer crashes (since relay 58); FreeSurfer's `(null)` and what follows for a kept name (not what lies past the arguments, which `-AMASK`, `-EXAMPLE` and `-L` without names print) |
| FS-273 | a 101st `-ri` writes past the table of 100 names; the count's check then does not fire (§2.7) | `mri_ca_register: too many intensity files specified (max 100)`, status 253 | the same (rule B; memory contents) |
| FS-272 | the Jacobian barrier gives 0 for a first parallelepiped inverted beyond −10 times its original volume but 200 for the second (§4.4) | rule D: kept in both modes; no accepted state of FreeSurfer's runs comes near it (relay 28), its trial states wait for the replica's count | the same |
| FS-274 | the renormalisation's MR histogram places bin `i` at `(i + 1) b`, one bin above the values it counts: the windows keep `lo − 1` to `hi − 1` (and the top value), the peak's position used in the range checks and printed is one above its value (§4.9 steps 2 and 3.4) | rule D: FreeSurfer's kept in both modes until measured | the same |
| FS-275 | the label term takes the right white matter's class (41) for every white-matter-like node label other than 2, left ones included; those left nodes then have no such class and are skipped (§4.8 step 1) | rule D: kept in both modes until measured | the same |
| FS-276 | the label term's regional classifier gives a label whose prior weights sum to 0 undefined (NaN) numbers; such a class never wins, or wins every comparison when it is the first (§4.8 step 1). With §3.3's priors (never 0) the weights sum to 0 only with negative stored priors, which no trained atlas holds: not reached by recon-all (relay 29) | rule D: kept in both modes until measured | the same |
| FS-277 | the label term's last step sets the displacement to `λ_L · d` with no limit, discarding the ±1 limit of its earlier step (moves of up to `label_dist`, 10 voxels, per gradient before smoothing) (§4.8 step 3) | rule D: kept in both modes until measured | the same |
| FS-278 | the label term's anterior/posterior check: a node it removes keeps the displacement the earlier steps added (it only stops being a label node), and the manual-point exemption reads a flag from the morph that is never set (§4.8 step 3) | rule D: kept in both modes until measured | the same |
| FS-279 | the renormalisation builds every input frame's atlas histogram (and the peaks of step 5) from the classes' first-frame means, so a second input frame is fitted against the first frame's intensities (§4.9 step 3.3; not recon-all's one-frame call) | rule A: each frame's own means | the first frame's means for every frame |
| FS-280 | `-VF <file>` with a file that cannot be made: the field is written through no stream, a crash after the last registration, before the morph is written (§4.11; not recon-all's call) | `mri_ca_register: could not open vector field file <file> for writing` (§2.7's form), status 255, at the same place (the morph not written) | the same (rule B; the crash is not reproduced) |
| FS-1401 (track A's) | the Jacobian term's limit (scale a node's Jacobian gradient to the largest gradient length when it is more than 10 times that) never applies: the largest length it uses is always 0 (§4.7 step 4) | rule D: kept in both modes (no limit) until measured | the same |
| FS-1402 (track A's) | the smoothness energy's sum depends in its last bits on the thread count (strides of the node grid per thread; §4.4) | the one-thread value at every thread count (one answer for any count) | the one-thread value |
| FS-1407 (track A's) | the fold descent's later rounds search from the program's base step, which is 0 in registrations 1 and 2: the search takes 1e-6 and prints `orig dt = 0 in gcamFindOptimalTimeStep` (standard error) each time (§4.7's fold descent; not reached by recon-all's call, whose first two registrations never keep a fold) | kept (the same step and message) | the same |
| FS-1411 (track A's) | `-TR`, `-TE` and `-alpha` change the inputs' parameters after the program kept the files' values for a FLASH or parameter atlas's model, so that model uses the files' values (§2.3; not recon-all's atlas) | the given values | the files' values |
| FS-1412 (track A's) | the renormalisation (§4.9 step 2) on an input of a type whose value range FreeSurfer does not compute (64-bit integers, for one) builds its histograms from a range of memory contents (not recon-all's bytes) | the input's own range | the same (rule A; memory contents are not reproduced) |
| FS-1413 (track A's) | with `FS_USE_HISTO_COMBOS` set (§4.9 step 4; not recon-all's), a pooled histogram or a label's atlas histogram without a peak is read before its first bin (memory contents) | the value read there is 0, so that label's fit is rejected | the same |
| FS-1414 to FS-1416 (track A's) | the renormalisation's diagnostic file `norm_offset.plt`, written and read only with a diagnostic level this program's validation never sets (§9): a label outside the label table written outside FreeSurfer's tables (FS-1414), the reading ending the program at the end of the file unless its last line is the last label (FS-1415), a file that cannot be opened written through a null stream (FS-1416) | a clear error, status 1 (FS-1414, FS-1416); the reading stops at the end of the file (FS-1415) | the same |
| FS-1481 | the step search: a first candidate that leaves negative nodes lowers the search's lower bound tenfold but is tried again at the same size (the same folds); under the no-folds rule the search then returns no step, so the descent's step moves nothing although a smaller step might not fold (§4.7's searched step, 1.1) | rule D: kept in both modes until measured (whether recon-all's heads reach it: the replica counts it) | the same |
| FS-1482 | the renormalisation by structure alignment (§4.9) is meant to use the morph registration 1 made (the program asks for that morph's inverse after registration 1, and runs registration 1 with a twentyfold smoothness to make it smooth for this use), but the map from input voxels to the atlas made with the initial morph is still there, so the request keeps it: the structures, histograms and scales come from the affine's placement (§4.9's map; with `-L` the morph's inverse is used) | rule D: kept in both modes (the affine's map) until measured: whether the registered morph's structures give better scales and labels on the recorded heads (the clean room's relay 28: they change scales by up to about 0.2) | the same |
| FS-1483 | `-ri`'s files: a line whose label, scale or offset cannot be read keeps the previous line's values for the fields not read (on a file's first line, values never set: memory contents), and a label outside 0 to 5,307 is written outside the tables (§4.11) | `mri_ca_register: could not read a label, scale and offset from line <n> of <file>` or `mri_ca_register: label <label> out of range in <file>` (`<n>` counting the lines the line reader returns, from 1: empty or blank lines and lines whose first character after their leading white space is `#` are not counted, and a line longer than the reader's 1,023 bytes counts as the pieces the reader returns (`specs/freesurfer-core.md` §10); relay 34 confirms the clean room's reading, item 216), status 1, when the file is read (rule B) | FreeSurfer's where it is deterministic (a later line's missing fields take the previous line's values, and its message repeats them); the clear error on a first line and for a label out of range |
| FS-1484 | `-scale_smoothness 0`: after each pass but the last, the distance weight is divided by 16 (twice by 4) while the smoothness and elastic weights are divided by 4, and at the registration's end the distance weight is not restored with the others, so each later registration starts from the reduced weight (§4.11; only with `-DIST`, whose weight is otherwise 0) | rule D: kept in both modes until measured | the same |
| FS-1486 | a 16-bit unsigned input is never blurred: the Gaussian convolution into the input's own type refuses the type in each of its three passes (three C-style errors `MRIconvolve1d: unsupported dst pixel format 10` on standard error per blur) and leaves the input as it was: §4.5 step 3's blurs give the unblurred input and `-B` does nothing (§4.11) | blurred as the other integer inputs are: each pass rounded to the nearest integer and stored as an unsigned 16-bit value, without the messages (rule A) | FreeSurfer's: the input unblurred, the three lines per blur |

## 9. Open items (after relay 38 of the spec writer)

- Relay 31 corrected an error of this spec (`-MAX_GRAD` was "no effect"; it is §4.7 step 5's length limit), relay 32
  another (the barrier's original volumes were said to be recomputed at each reset; they never are, §4.4, §4.5 step
  2). A clean room that stays outside the band with an unexplained cause can test a hypothesis on FreeSurfer's own
  program with §6.8's `experiment` (one documented option changed) before asking the spec writer, and judges every
  change by §6.3's several runs (`trial`), not by one run.
- FS-279 decided (the orchestrator, 2026-12-15, rule A; relay 33): each frame's own means by default, the first
  frame's in `reproduce` (§4.9 steps 2 and 3.3, §8); FS-1417, the replica's ID for the same case, is retired.
- §6.3 corrected (relay 33): each run against FreeSurfer's run on the same inputs; the limits unchanged.
- §6.3 on seven runs (relay 34, the user's decision of 2026-12-15): the recorded inputs and `p1` to `p6` for both
  programs, the band re-measured on FreeSurfer's six perturbed runs (§6.4: the limits on three and on six side by
  side; on ds005003-sub-RS001 they doubled, from one run), no verdict on fewer than seven runs. A candidate's
  existing runs on the recorded inputs and `p1` to `p3` stay valid; its runs on `p4` to `p6` complete the seven.
- §6.3's limits (relay 35, the user's decision of 2026-12-16): FreeSurfer's six-run average plus a one-sided 95 %
  margin replaces the largest of six for the two displacements (§6.4: the old and new limits side by side); the
  Dice limits, the per-run checks and the seven runs unchanged. The clean room's relay-33 runs (`r33b`) are the
  first verdicts: PASS on the three heads. A candidate exactly as good as FreeSurfer passes each displacement measure
  with a probability of 0.90 (both 0.88), so a single FAIL of an unchanged candidate is no proof of a difference.
- §4.5 (relay 35, the clean room's item 223): the renormalisation follows `-align-after` alone (`-NONEG 2` too).
- The clean room's items 213 to 220 (relay 34): 213, the likelihood direction, is §4.5 step 3's byte blur (the
  rounding after each pass makes the blurred input flat where its slope is small; the direction there is 0), not a
  floor on the gradient's length; 214 and 215 are §4.5's settings per registration and its count of sub-levels; 216
  §4.11's `-ri` messages as the clean room read them, and FS-1486 for a 16-bit unsigned input; 217 and 219 are §4.9
  step 11's `FLT_EPSILON` rule and its `j`; 218 the `.gcz` files' gzip; 220 needed no change.
- A 16-bit unsigned input (not recon-all's): besides FS-1486's missing blur, the same values as 16-bit voxels and as
  bytes give different morphs with no blur on either side (`ushort_blur.py`, §4.11's `-B`); where the program treats
  the two types differently is not stated yet. The trial judges only recon-all's byte inputs.

- The rule-D defects (FS-272, FS-274 to FS-278, FS-1401, FS-1481, FS-1482) are measured by the replica (track A): each correction
  switched on alone, its effect on the recorded heads against §6.4's band; until then both modes keep FreeSurfer's
  behaviour, and so does this spec.
- The methods of the options recon-all does not use are stated by their effects only, except `-LH`, `-RH`,
  `-NOCEREBELLUM`, `-B`, `-scale_smoothness`, `-RESET`, `-ri`, `-write_gca` and `-VF` (§4.11, relay 33, the clean
  room's item 211); a clean room may refuse the others (§2.4's list, and `-secondpassrenorm` and `-read_lta`, which
  need `-align`) with a clear message until a later relay of the spec writer states them.
- §6.3 under the user's answers of 2026-12-17 (relay 36): rule B's limits; six heads (the three new heads' band made
  with the same `runs` command and seeds); the first steps (item 9: `-levels 1 -N 1`, the first two `init RMS` values
  within 3e-4, the tolerance from FreeSurfer's own last-digit realisations); the structures' volumes (item 10: rule B
  per judged structure). A candidate needs, per head, its seven runs and one first-steps run; the clean room's
  relay-33 runs fail on the volumes alone on their three heads and have no runs on the new ones. The whole battery's
  chance for a program as good as FreeSurfer (§6.3, `battery_chance.py`) is the user's to weigh: the rule stays as
  decided until the user changes it.
- §6.3 item 11 (relay 37, the user's decision of 2026-12-17, evening: "Whole trial at 95 %"): the verdict is the whole
  trial's; every check stays and is printed. A program as good as FreeSurfer passes it with 0.957 (independent checks)
  or 0.951 (one common factor), a program whose differences are 1.25 times FreeSurfer's in every measure with less than
  1 in 40,000; the morphs alone 1.25 times as far pass with 0.215. The clean room's relay-33 and 34 runs pass it on six
  heads. Their misses fall on left structures 14 times of 18, which chance gives with about 0.002. FreeSurfer's band
  is itself asymmetric (its right white matter jumps between separate volumes, its left varies continuously), and
  FreeSurfer's own whole runs with the affine's last digit changed (twelve, relay 37) miss 5 % of each side's volume
  checks against the band: the asymmetry is FreeSurfer's, the per-structure limits stand. The clean room's runs miss
  10.4 % of the left checks, 5.1 % of the right: a left-sided difference of the candidate, allowed by the whole-trial
  rule, whose cause is the clean room's to find (item 11, "left and right").
- Each step's own numbers (its `dt`, RMS and change) are not observable from FreeSurfer's normal output: its per-step report and log file need its diagnostic settings (`-W`, `-write_grad`), which black-box runs here never set (the licence rule). §6.7's step counts per descent are the observable instead.
- Relay 38 (the clean room's items 236 to 238): §4.7 item 3 states the parabola's float arithmetic as MUST
  (`M⁻¹ (Xᵀ y)`, not the pseudo-inverse's `(M⁻¹ Xᵀ) y`; the rows `(float)(t²)`, `(float)(2t)`, 1; the four sizes
  `d ∓ 0.2 d`, `d ∓ 0.4 d` in double) with `parabola.py`, FreeSurfer's own matrix functions in that order; §4.7 "A
  searched step that finds nothing" states why FreeSurfer's null steps in registration 4 end their descent after one
  or two steps (the search's last-bit drift; nothing moves either way; FREE); §6.3 item 11 records `mri_ca_label`'s
  cerebral fits on ds000228-sub-pixar008 as a limitation (FreeSurfer's rate of changing them there is unknown: none in
  ten runs); the whole-trial rule is unchanged.
