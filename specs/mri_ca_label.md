# `mri_ca_label` (FreeSurfer 8.2.0): program-level behaviour spec

Status: queue items 3.6-07 to 3.6-10 (track A relays 79 and 80): the whole program, every option. Written by the replica's
author as the spec writer from FreeSurfer 8.2.0's source and black-box runs of the official program: behaviour, maths,
conventions, messages and the validation plan, never code or routines (`docs/porting-guide.md` §1). What black-box runs
confirmed is marked **(observed)**.

**Read as its implementer would by the spec writer's relay 44 (2026-12-23)**: a model written from §4 alone was compared with FreeSurfer's own volumes of
every step (§6.3), five places of the text corrected by what differed (§4.2 item 4, §4.3's nearest class, §4.5's unknown labels, §4.10's marks,
§4.11's order), and the corrected text gives FreeSurfer's labels **bit for bit** on all six recorded heads (§7.4). §7 has the plan, FreeSurfer's spread and the judging rule, decided
and with its final numbers (relay 45): **a clean room is asked for FreeSurfer's labels voxel for voxel**.

It is a **program-level** spec, for a program-level clean room (`docs/porting-guide.md`, "Program-level clean rooms for
the heavy programs"): the clean room is judged on the program's outputs. Each rule of the method is marked:

- **MUST**: the model itself, a default, a tie rule or an order that decides labels: the clean room keeps it.
- **FREE**: how it is computed (order of operations, data layout, threads, caching, precision beyond what decides a label).

**Whoever implements it must not open** FreeSurfer's source, the replica crates (`crates-freesurfer/`), the findings
`docs/findings/freesurfer-*.md`, `docs/freesurfer/`, the closed probes (`validation/probes/fs-*`), nor `docs/parts/`. Allowed:
this file, the other specs, the papers, FreeSurfer's documentation and black-box runs of the official program.

**Papers.** Fischl B, Salat DH, Busa E, et al. (2002), *Whole brain segmentation*, Neuron 33:341-355 (the model: class
densities, priors by place, the neighbours' anisotropic Markov field); Fischl B, Salat DH, van der Kouwe AJW, et al. (2004),
*Sequence-independent segmentation of magnetic resonance images*, NeuroImage 23:S69-S84 (the renormalisation).

**Conventions.** As `specs/freesurfer-mri-ca-register.md`: the atlas and its two grids are its §3.3 (the *prior grid*, whose
points hold labels and priors; the *node grid*, whose nodes hold classes: label, training count, means, covariance and, for each
of six neighbours, the labels seen there with their priors), the label names its §3.8, the renormalisation by structure
alignment its §4.9 and the intensities' file its §3.6. Voxel `(x, y, z)` is column, row, slice. *Down* is towards larger y, *up*
towards smaller y, *posterior* smaller z, *anterior* larger z (the directions of FreeSurfer's conformed volumes; the program
never looks at the header's orientation). A neighbour outside the volume is the nearest voxel inside it (the coordinate clamped),
unless said. Messages go to standard output unless standard error is said.

## 1. Where it runs

recon-all's `CA Label` step (both streams keep it for the classic labels), once a head:

    mri_ca_label -relabel_unlikely 9 .3 -prior 0.5 -align norm.mgz transforms/talairach.m3z \
        RB_all_2020-01-02.gca aseg.auto_noCCseg.mgz

It writes `aseg.auto_noCCseg.mgz` (the subcortical labels) and `aseg.auto_noCCseg.label_intensities.txt`. recon-all's own options add
`-nocerebellum`, `-lh`, `-rh`, `-nowmsa`, `-cblum-from-seg <SynthSeg's labels>`; a longitudinal time point adds `-r` (the fused or the
base's labels) and `-ri` (the base's label intensities); a user's expert options come last.

## 2. The command line

`mri_ca_label [options] <input> [<input> ...] <transform> <atlas.gca> <output>`. The version options first (`--version`,
`--all-info`: `specs/freesurfer-core.md`). Then standard output starts with

    sysname  <system>
    hostname <name>
    machine  <machine>
    <empty line>
    setenv SUBJECTS_DIR <value, or (null)>
    cd <folder>
    <the command line>
    <empty line>

The random generator is started from its fixed seed (**MUST**; no option changes it). Options are read while the next argument
starts with `-`; a name is compared without case (`RENORM` alone exactly as written), and one that matches none of the long names
goes by its first letter. A missing value is an error (FS-271: status 1; FreeSurfer reads past its arguments). After the options:
`\n== Number of threads available to for OpenMP = <n> == ` and a newline; fewer than four arguments left: the help
(`mri_ca_label.help.xml` rendered) and status 1.

### 2.1 The long options

`%` forms are C's. An option without a message prints nothing.

| Option | Effect | Message |
|---|---|---|
| `-nogibbs` | §4.10 is left out, and the second part of `-relabel_unlikely` | `disabling gibbs priors...` |
| `-threads n` | the thread count | `Setting threads to %d` |
| `-pregibbs f` | the labels before §4.10 written to `f` (a failure: status 1) | `Saving pre-gibbs to %s` (here and when written) |
| `-lh`, `-rh` | the other side's labels taken out of the atlas | `removing right hemisphere labels`, `removing left hemisphere labels` |
| `-nocerebellum` | brain stem and cerebellum labels taken out | `removing cerebellum from atlas` |
| `-nowmsa` | hypointensities taken out (§5.1) | `disabling WMSA labels` |
| `-vent_topo_dist v` | §4.11's distance, 3 mm | `setting ventricle topology distance threshold to %2.1fmm (default=3)` |
| `-vent_topo_volume_thresh1 v` | 50 mm³ | `setting ventricle topology volume1 threshold to %2.1fmm^3 (default=50)` |
| `-vent_topo_volume_thresh2 v` | 100 mm³ | `setting ventricle topology volume2 threshold to %2.1fmm^3 (default=100)` |
| `-prior v` | the neighbours' weight in §4.10, 1 | `using Gibbs prior factor = %2.3f` |
| `-insert-from-seg s i [i ...]` | §5.12; `i`: every following argument that starts with a digit | `Inserting from seg %s  ` then each index and a blank, two line ends |
| `-sa-insert-from-seg s i [i ...] in out` | the same on a file, nothing else | the same line, `Inserting from seg`; the exit status is the write's |
| `-cblum-from-seg s` | §5.12 with labels 7, 8, 46, 47, and CSF (24) given as 0 | `Inserting cblum from seg %s  ` and a line end |
| `-sa-cblum-from-seg s in out` | the same on a file | that line, `Inserting from seg`, `Writing to %s`, `mi_ca_label done` |
| `-insert-wm-bet-putctx n` | §5.11 when `n` > 0 | |
| `-sa-insert-wm-bet-putctx in n out [points]` | the same on a file; the voxels changed as a point set | `Writing to %s` |
| `-sa-aqueduct in image out` | §5.14 | `Writing to %s` |
| `-vent-fix i m n` | §5.13 | |
| `-sa-vent-fix i m n in mask out` | the same on a file, with a mask | §5.13's |
| `-fcd` | §5.10 | `checking for focal cortical dysplasias` |
| `-read_intensities f`, `-ri f` | label scales and offsets (§3.6's file) applied to the atlas; several (100 at most): their means | `reading intensity scaling from %s`; later `reading label scales and offsets from %s` |
| `-wm f`, `-fwm f` | §5.4; `-fwm`: the voxels stay | `inserting white matter segmentation from %s`, `inserting fixed white matter segmentation from %s` |
| `-surf d n` | the surfaces of §5.9 | `using surfaces ?h.%s in directory %s` (name, folder) |
| `-sd d` | `SUBJECTS_DIR` | |
| `-rusage f` | the resources used written to `f` | |
| `--help`, `--usage`, `-u`, `-?` | the help, status 0 | |
| `-histo-norm` | the atlas renormalised by the subjects' histograms first | `using prior subject histograms for initial GCA renormalization` |
| `-save_gca f` | §4.5's atlas written after its last step | `saving renormalized gca to %s` |
| `-relabel_unlikely w p` | §4.6 | `relabeling unlikely voxels with window_size = %d and prior threshold %2.2f` |
| `-conform` | each input made 256³, 1 mm | `resampling input volume(s) to be 256^3 and 1mm^3` |
| `-wmsa` | §5.9 | `relabeling wm and wmsa in postprocessing` |
| `-normpd` | §5.3 | `normalizing PD image (2nd input) to GCA means[1]` |
| `-bigventricles`, `-nobigventricles` | §5.8 | `handling expanded ventricles...`, `not handling expanded ventricles...` |
| `-write_probs f` | §5.15, and each Gibbs pass's posteriors | `writing label probabilities to %s` |
| `-write_likelihood f` | §5.15 | `writing image likelihoods unders labeling to %s` |
| `-wmsa_probs f` | §5.15 | `Writing WMSA probabilities to file %s` |
| `-tl f` | §5.5 | `using gca %s to label thin temporal lobe...` |
| `-debug_voxel x y z`, `-debug_node x y z`, `-debug_prior x y z`, `-debug_label l` | reports about one voxel (§6.2) | `debugging voxel (%d, %d, %d)`, `debugging node (...)`, `debugging prior (...)`, `debugging label %d` |
| `-tr v`, `-te v`, `-alpha v` | the inputs' sequence, for `-flash`; `alpha` in degrees | `using TR=%2.1f msec`, `using TE=%2.1f msec`, `using alpha=%2.0f degrees` |
| `-expand` | §5.7 | `expanding ventricles in postprocessing...` |
| `-example t s` | the atlas's intensities scaled so that the labels of `s` have the intensities they have in `t` | `using %s and %s as example T1 and segmentations respectively.` |
| `-pthresh v`, `-niter n` | nothing (read, never used) | `using p threshold %2.2f for adaptive renormalization`, `applying max likelihood for %d iterations...` |
| `-novar` | every class given §4.2 item 4's variance | `not using variance in classification` |
| `-gsmooth s` | the atlas smoothed by a Gaussian | `smoothing atlas with a Gaussian with sigma = %2.2f mm` |
| `-lscale l s` | label `l`'s means times `s` | `scaling label %s by %2.2f` |
| `-regularize v` | §4.2 | `regularizing covariance to be %2.2f Cclass + %2.2f Cpooled` (1 - v, v) |
| `-regularize_mean v` | §4.5 | `regularizing means to be %2.2f u(global) + %2.2f u(r)` (v, 1 - v) |
| `-align`, `-align-cross-sequence`, `-align-after` | §4.5, with `-regularize 0.5 -regularize_mean 0.5 -a 2` | `renormalizing sequences with structure alignment, equivalent to:`, `\t-renormalize`, `\t-renormalize_mean %2.3f`, `\t-regularize %2.3f` |
| `-cross-sequence`, `-cross_sequence` (and with `-new`) | the atlas renormalised by the image's histograms (one pass, window 9; `-new`: by tissue class), `-a 2 -regularize 0.5` | `labeling across sequences, equivalent to:`, `\t-renormalize %d %d`, `\t-a %d`, `\t-regularize %2.3f` |
| `-renormalize_iter w n` | that renormalisation, `n` > 0 | `renormalizing class means %d times after initial labeling using %d window size` (n, w) |
| `-no_old_renormalize` | nothing | |
| `-nohippo` | §4.8 and §4.9 left out | `disabling auto-editting of hippocampus` |
| `-mri f` | the most likely image under the atlas written, status 0, nothing else | `building most likely MR volume and writing to %s` |
| `-heq f` | the input's histogram matched to `f`'s | `reading template for histogram equalization from %s` |
| `-RENORM f`, `-renormalize f` | label intensities (`<label> <intensity>` lines) given to the atlas | `renormalizing using predicted intensity values in %s` |
| `-write_renorm f`, `-read_renorm f` | §4.5's atlas written before its last step; read in its place | `writing renormalized GCA to in %s`, `reading renormalized GCA from %s` |
| `-flash`, `-flash_parms f` | the atlas mapped to the inputs' sequence by the FLASH equation | `using FLASH forward model to predict intensity values...`, `using FLASH forward model and tissue parms in %s to predict intensity values...` |

By first letter: `-v n` the diagnostic number; `-l s t`: `mri_ca_label ERROR: the -l option is currently not supported. Debugging and
testing needed.` and an error; `-r s`: the labels of `s` in place of §4.4 to §4.9 (§4.10 alone follows, and no §4.11),
`reading previously labeled volume from %s`; `-h`: the input scaled to the atlas's histograms, `using GCA to histogram normalize input
image...`; `-a n`: §4.2's smoothing, on standard error `applying mean filter %d times to conditional densities...`; `-w n s`: snapshots
(§6.3), `writing out snapshots of gibbs process every %d iterations to %s`; `-m f`: the labels where `f` is below 1 set to 0, before
§4.11, `using %s to mask final labeling...`; `-e n`: §5.6 for `n` not 0; `-n n`: §4.10's largest number of passes (200), `setting max
iterations to %d...`; `-f`: §5.2; anything else: `unknown option %s` on standard error, status 1.

Environment: `BUILD_GCA_HISTO` set: `reading gca from <first argument>` on standard error, then for each count of labels from 1 to the
largest, `<count> <nodes with that many labels>` (nodes with none, or only the unknown one, left out), status 1; an atlas without
neighbour statistics: `mri_ca_label: gca %s built without markov priors`. `USE_PARTIAL_VOLUME_STUFF` set: §5.16.

### 2.2 Errors

`mri_ca_label: could not read classifier array from %s`, `... could not read input MR volume from %s`, `... gca requires %d inputs, %d
specified on command line` (an atlas's inputs, gradient ones included; not for a FLASH or parameter atlas), `<transform>: could not open
transform`, `... could not read segmentation from %s`, `... wm segmentation from %s`, `... mask volume from %s`, `... temporal lobe GCA
file %s`, `... lh from %s`, `... MRIwrite(%s) failed`: on standard error after `error: `; the statuses are 255 for a file that cannot be
opened and 252 otherwise (`specs/freesurfer-core.md`'s error codes). (**observed**)

## 3. The files

Inputs: volumes of any type FreeSurfer reads, all of the first one's size; each fills one input of the atlas, its first frame. The
transform: a morph (`.m3z`), a linear transform array, or `none` (the identity). The output: an integer volume with the first input's
header, the atlas's colour table, or FreeSurfer's default one when the atlas has none, and the command line added. With `-align`, beside the
output, `<output without its extension>.label_intensities.txt`.

## 4. The method (recon-all's call)

### 4.1 Where a voxel falls in the atlas (MUST)

The transform takes a voxel to a point of the atlas, rounded to the nearest point of the prior grid (a coordinate outside is clamped, and
the voxel then counts as *outside*); its node is the prior point's (prior coordinate times the prior spacing over the node spacing,
truncated). An outside voxel has a node but no prior. **A morph** goes from the atlas to the image: its inverse is
`specs/freesurfer-mri-ca-register.md` §4.10's (three volumes of prior-grid indices on the image's grid; no voxel is outside then). It is also what
`mri_convert`'s library reads as frames 7, 8 and 9 of the `.m3z` (`specs/freesurfer-io.md` §142 item 9), so any official program that reads
volumes shows it: `mri_concat talairach.m3z#7 --o x.mgz` gives each voxel's prior-grid x, `#8` y, `#9` z (**observed**: with
these numbers §4 gives FreeSurfer's labels exactly).

### 4.2 The atlas before the labelling (MUST, in this order)

1. The options that take labels out, `-nowmsa`, `-gsmooth`.
2. `-align` or `-a n`: `n` times (2 with `-align`), every class's means, but unknown labels', become the mean over the 27 nodes around its
   node (inside the grid) of the same label's means, weighted by the label's prior at each node (the prior at the node's own prior
   point; each product prior x mean in single precision, the sums and the division in double). A label whose weights add up to about nothing keeps its mean (FS-1424).
3. `-example`, `-flash_parms`, `-lscale`, `-flash`, `-h`.
4. `-novar` (as `v` = 1); `-regularize v` (0.5 with `-align`): each class's covariance becomes `(1 - v)` times itself, plus, on its diagonal, `v` times **one
   variance per input for every label of the atlas**: the plain mean of the variances of that input over all classes of all nodes that are trained
   enough (the class's training count, `specs/freesurfer-io.md` §132 item 6, times the inputs above `2.5 (n (n + 1) / 2 + n)` for `n` inputs: above 5 for one; or
   no training and a determinant above 1), no priors in it. `average std[<input>] = %2.1f` for each input: its root (7.2 for `RB_all`).
5. `-RENORM`, `-normpd`, `-read_intensities`, `-heq`.
6. Singular covariances regularised: `average std = ...` and `<n> singular and <m> ill-conditioned covariance matrices regularized`
   (`specs/freesurfer-mri-ca-register.md` §4.2's rule).

### 4.3 The posterior of a label (MUST)

For a voxel with values `v` and a label `l`, its *class* is its node's class of `l`; when the node has none, the nearest node's
that has a trained one: the cubes of half width 1, 3, 5, ... nodes around it are looked at in turn, and in the first that holds one the
nearest (Euclidean, in nodes; of equal ones the first with x outermost, then y, then z) is taken. The log density is `-log(sqrt(det C)) - d / 2` with
`d` the squared Mahalanobis distance of `v` from the class's means (no `2 pi` term).

The *Gibbs log posterior* with weight `w` is

    log density + w * sum over the six face neighbours of log p(neighbour's label | class, side) + log prior(l)

- `p` is the class's prior of the neighbour's label on that side (the atlas file's six lists of a class are the sides x + 1, x - 1, y + 1, y - 1, z + 1,
  z - 1, in this order); for a label never seen there, or a prior of about 0, `0.1` over the training count of the voxel's own node (also when the
  class is another node's).
- `prior(l)` is the prior point's prior of `l`; for a label it does not have, `0.1` over the point's training count (`1e-10` without
  training, or for a prior of about 0).
- At a face of the volume the voxel is its own neighbour (with the label tried).
- Outside the prior grid, or where the point has no labels: 0 for the unknown label, `-1e8` for any other; `-1e8` too for a label
  without any class in the atlas.

An atlas without neighbour statistics: the sum is one `log(0.1 / training count)`.

### 4.4 The first labelling (MUST)

`labeling volume...`. Each voxel inside the atlas takes, among its prior point's labels, the one with the largest log density plus log
prior (no neighbours; single precision; the first of equal ones in the point's order); one outside is 0. This labelling is also kept
aside as the *independent* one for §4.6.

### 4.5 The renormalisation (`-align`; MUST)

The atlas's means renormalised twice by structure alignment, the second from the atlas the first left, exactly as the registration
program does it through a morph (`specs/freesurfer-mri-ca-register.md` §4.9, its messages included; the map is §4.1's here, the morph's own inverse, and no mask is
applied to the image). The first writes the file of intensities (its §4.9 step 10); the second writes it too, then prints `saving sequentially combined intensity scales to <file>` and writes it once more with
**both together**, which is what stays: per label computed in either, the scale the product of the two scales, the offset `second scale x first offset + second offset` (0 here), the peak the second's; a label only one of them
computed keeps that one's (`<label> <name> %2.2f %2.1f %2.0f`, labels in increasing order). `EXIT_AFTER_INT` set ends the program with status 0 after a file (the first's: its §4.9); `-write_renorm` writes the atlas here. Then `-regularize_mean v` (0.5): each class's means **but the unknown label's (0)** become `v` times
the label's mean over the atlas (weighted by the label's prior at each node) plus `1 - v` times themselves; `-save_gca` writes the atlas here. Then the voxels are labelled again as §4.4
(the independent labelling of §4.6 stays the first one). **With a linear transform** each structure is first aligned to the image by a search of its own: `specs/freesurfer-mri-ca-register.md` §4.9a (written and checked by a model, relay 49).

### 4.6 Labels unlikely at their place (`-relabel_unlikely w p`; MUST)

After the second labelling (§4.5's: so not without `-align`) with half window `h = (w - 1) / 2`; after §4.10 with half windows `h, h - 1, ..., 1`. Each call:

- A voxel is *unlikely* when it is not a hypointensity (**here 77 to 79 only**, and the future ones, 87 to 89, which no atlas of FreeSurfer's has; 80 to 82 are relabelled as any other), its label is not its prior point's most likely one (the first largest prior; -1
  outside), and that label's prior there is below `p`.
- Up to five rounds; each visits every voxel in a random order (§4.12) that was not marked settled. A visited voxel is marked settled. It is
  left when it is a hypointensity, or its label is both the most likely one and the independent labelling's.
- Otherwise the unlikely voxels of the window (the cube of half width `h`, coordinates clamped) with the visited voxel's label all take
  their most likely labels at once. The change is kept when the mean over the window of the Gibbs log posterior **with weight 1** grew,
  else undone. A kept change unsettles the visited voxel.
- After a round: `<n> voxels changed in iteration <i> of unlikely voxel relabeling` (`n` counts a voxel as often as the clamped window
  holds it); none changed ends the call; else the settled marks are eroded `h` times (a voxel is visited again when an unsettled
  one lies within `h` of it).

The order of the visits decides labels: **MUST** for bit-equal output; a clean room judged by a band may choose its own (§7.3 says how
much that costs).

### 4.7 Cortex against white matter (MUST)

Passes until nothing changes: a voxel labelled cortex or white matter of a side, whose node has both classes of that side and whose prior
point has both labels above 0, takes the label whose class's means are nearer (Euclidean distance, no covariance; white matter when equal)
unless the other label's prior is 0.9 or more (compared in double: a stored 0.9 is 0.89999998 in single precision, below it). `%d gm and wm labels changed (%%%2.0f to gray, %%%2.0f to white out of all changed labels)`
(`-nan` when none changed).

### 4.8 The hippocampus (MUST; not with `-nohippo`)

"Can be `l`" means that the voxel's prior point has `l`. Distances along an axis count steps to the first voxel of a label, the largest
looked at plus one when there is none. Each step reads the labels as said; the scan is z, then y, then x.

1. In voxels whose node has a hippocampus class (either side), reading the labels as they were before the step: the medial neighbour (x - 1 on
   the left, x + 1 on the right) of a lateral or inferior lateral ventricle voxel that is that side's cortex and can be hippocampus
   becomes hippocampus. A hippocampal voxel whose white matter density is at least half its hippocampus density (plain densities; the node's own class when it has
   training, else the nearest trained one, §4.3) becomes white matter where it can be, when white matter lies within 2 both behind and in front, or within 2 on both sides, or
   directly above with white matter directly left or right.
2. Twice, in place: a hippocampal voxel becomes cortex where it can be, when white matter above (within 3) is nearer than hippocampus above,
   and cortex below (within 3) nearer than white matter below (within 2 on the left, 3 on the right); not when a lateral or inferior
   lateral ventricle lies below nearer than the cortex.
3. Three times, reading the labels before each time: cortex with hippocampus within 2 above and white matter within 3 below becomes
   hippocampus where it can be.
4. In place: a hippocampal voxel over a run of 5 unknown voxels within the 8 below (hippocampus restarts the run, any other label ends
   the search) becomes its side's cortex where either cortex can be.
5. In place: a hippocampal voxel with, among the 10 voxels above it going up, a run of 3 white matter voxels and after it a run of 2
   hippocampal ones becomes its side's cortex where either cortex can be.
6. Until nothing changes (the first round reads the labels from before steps 4 and 5, the later ones the round before): cortex that can be
   hippocampus, with 20 or more of that side's hippocampus among the 27 voxels around it, becomes hippocampus.
7. Until nothing changes, in place: left cortex with, on its smaller-x side, a run of 8 left hippocampal voxels becomes hippocampus where it can
   be. (The right side has no such rule in effect.)

`%d hippocampal voxels changed.`

### 4.9 The amygdala (MUST; not with `-nohippo`)

In place: an amygdala voxel with, among the 10 above it, a run of 3 white matter voxels and after it a run of 2 amygdala ones becomes its
side's cortex where it can be. `%d amygdala voxels changed.`

### 4.10 The labels among their neighbours (MUST; not with `-nogibbs`)

`Reclassifying using Gibbs Priors`. Passes over the voxels; in each, one after the other, a voxel that is not fixed (§5.4), is *marked* and
whose prior point has other than one label takes the label of its prior point with the largest Gibbs log posterior of weight `-prior`; its own label
first, another only when larger.

- **The marks.** In the first pass every voxel is marked. After a pass the marked voxels are those within one voxel (the 27 around it) of
  a voxel that the pass changed **or of one whose prior point has a single label**: such a voxel is never looked at, its first mark never goes, and its
  neighbours are looked at in every pass (leaving them out moves 21 voxels of a head: **observed**).

- The first pass goes from the least sure voxel to the surest: the largest over the node's classes of density times prior, divided by
  their sum, times 255, truncated; equal ones by x, then y, then z. The later ones in random orders (§4.12).
- `pass <n>: <k> changed.`; in the first two passes, while more than 10,000 change, `pass %d: %d changed. image ll: %2.3f, PF=%2.3f` (the
  mean Gibbs log posterior of the volume, the weight).
- A pass that changes 5,000 voxels or fewer ends them (`removing fixed flag...` and one more round when voxels were fixed), as does
  `-n`'s number.

### 4.11 Small pieces (MUST; not with `-r`)

Label after label, in increasing order, the labels 1 to 97 and 251 to 254 but the hypointensities (77 to 82) and the
choroid plexus (31, 63): the label's connected pieces (by faces), each with less than 15 % of the label's voxels (counted when the label's turn comes),
are given away voxel by voxel, in place (pieces and voxels in the order of `specs/freesurfer-filter.md` §22's segments: **MUST** for bit-equal output, else FREE; 2 voxels of a head): a voxel takes, among the labels of the 27 voxels around it but its own, the one with the largest
Gibbs log posterior of weight 0.1 (the last of equal ones in increasing order; 0 when there is none). Lateral and inferior lateral
ventricle pieces: one above 100 mm³ stays (` !!!!!!!!! ventricle segment %d with volume %2.0f above threshold %2.0f - not erasing !!!!!!!!!!`),
one above 50 mm³ stays when its first voxel lies in the largest piece of the *dilated label* (the whole label dilated first, 3 times with
1 mm voxels, by the 27 around, then cut into pieces); the others never become choroid plexus. Each piece's number in the message is its place in that order; the
ventricle itself is one of them.

### 4.12 The random orders

A permutation of the voxels drawn with the program's generator (`specs/freesurfer-core.md`, the voxel permutation), one for each round of §4.6 and
each pass of §4.10 after the first, in the order they run. **MUST** for bit-equal output, else FREE.

### 4.13 The exact arithmetic (MUST for bit-equal output)

Found by the clean room in FreeSurfer's own volumes after every step, on the six heads and on 423 labellings of other morphs, and confirmed against the source (relay 48). With it every output of those runs is equal, labels and intensities.

- **The squared distance** `d` of §4.3 (one input): single precision throughout, `((v - m) (v - m)) / variance`, each operation rounded; then widened. The log density in double; the first labelling's sum (§4.4): that density plus the logarithm of the
  prior (rounded to single), the sum rounded to single.
- **The density** (§4.8 step 1, §4.10's first pass): `(1 / (sqrt(2 pi) x sqrt(variance))) x exp(-d / 2)` in double, glibc's `exp`. **The sureness** of the first pass: `255 x largest / sum` in double, in that order, then truncated: where one class holds everything the quotient falls below 255 for one voxel in seven, by the last
  bit. With several entries of one label at a prior point (after `-lh`, `-rh`, `-nocerebellum`) the first one's prior counts, and each of the node's classes of that label counts with its own density.
- **The morph's inverse** (§4.1, §5's `-invert-and-save`): `specs/freesurfer-mri-ca-register.md` §4.10, its order and its edge.
- **A linear transform**: the atlas voxel in single precision, over the spacing, to the nearest whole number.

## 5. The other options

**5.0 Small facts (observed; relay 41 of the clean room, confirmed).**

- `-lh` sets the atlas's flag 64, `-rh` 32 (in the atlas `-save_gca` writes). `-lscale`: all of them at once, through the registration program's §4.9 step 11, the classes' order kept.
- `-ri`: its lines come after the transform's, `average std = ...` after them. `-m`: `reading volume <f> for masking...` before it is read. `none` as the transform: no `reading transform from` line. `-tr`, `-te`, `-alpha` go into the output's header (the angle in radians).
- `-r s`: the output is the given volume with the new labels: its header, not the input's, and no command line added; `Reclassifying using Gibbs Priors` is not printed; no §4.6 after §4.10; `-regularize_mean` is applied.
- `-insert-from-seg`, `-cblum-from-seg`: the segmentation is read while the options are read, before the option's line: a file that cannot be read ends the program there, status 1, with the reader's error alone. `-sa-insert-from-seg` prints no `Writing to`; `-sa-cblum-from-seg` prints its first line without
  its end; `-sa-insert-wm-bet-putctx` does not print `Inserting WM between ...`.
- `-insert-wm-bet-putctx`: FS-332's case (the colour table freed before it is copied): FreeSurfer's output has no colour table and one empty command line, with `error: CTABdeepCopy: ct was NULL` on standard error; corrected by default.
- `-invert-and-save`: reading a morph with its affine prints `setting orig areas to linear transform determinant scaled %2.2f` after `Loading gcam`: the spacing's cube over the determinant of the affine. In the file a geometry's name shorter than 7 letters is followed by the rest of `unknown`, which the field held before
  (`a.gca`, NUL, `n`).
- The statuses: `gca requires ...` and `-l`'s refusal 252, `MRIwrite(...) failed` 252.


**5.1 `-nowmsa`.** (Hypointensity: 77 to 79, as in §4.6.) At each prior point the first hypointensity label's prior becomes 1e-10 and the priors are divided by their sum (in double); at each node the
first hypointensity class's means become -10,000.

**5.2 `-f`.** The first input, a byte volume, is multiplied by 128 times its second derivative along its gradient (both as bytes) and written as
`filtered.mgz`, that derivative (`127 (1 + tanh(d / 30))`, window 5) as `lap.mgz`, in the run's folder; status 1.

**5.3 `-normpd`** (two inputs, a two-input atlas; else a message and nothing done). The second input is multiplied by the ratio of two means over the voxels
whose prior point gives a white matter label (cerebral, corpus callosum, ventral DC, cerebellar) more than 0.5 and whose node has its class:
the class's second mean, and the voxel's second value. `mean PD in volume %2.1f, mean GCA PD %2.1f - scaling by %2.3f`.

**5.4 `-wm f`, `-fwm f`.** After the first labelling: a voxel whose value in `f` is 5 to 199, labelled cortex, white matter, hippocampus or amygdala,
and whose prior point gives white matter 0.1 or more (the last white matter label it lists) becomes white matter of the side with more white
matter and cortex among the 27 around it, the left when equal (in place, z, y, x). `%d labels changed to wm`. With `-align` the second
labelling replaces this one. `-fwm`: these voxels keep the labels they have in §4.10 until its passes first settle.

**5.5 `-tl f`.** After §4.7, with the atlas `f` of the temporal lobe (with `-renormalize_iter` or `-cross-sequence`, its classes first take the means
of the whole atlas's classes at the same place). FreeSurfer's program always crashes here (FS-1440); this is what its source describes.
Each voxel inside `f`'s prior grid with a known label takes part (*sample*), with the first known label of its point; its score is
`min(255, 5100 exp(max(-6, log density + log prior)))` rounded to a byte, 0 elsewhere. For the left then the right side: the voxel of
that side's white matter with the largest sum of its score and the one below's (y + 1) is the seed; the pair is marked; then, over a box
around it that grows by one wherever a pair was marked at its border, each column of voxels (x, z) without a pair marks the pair with the
largest sum, until none is added. Gaps of one voxel across x or z are closed; a step of the sheet along z is filled; three times, unmarked
voxels beside a marked one whose likeliest class of the whole atlas (densities alone) is white matter are marked differently. Within 9
voxels up from the sheet, cortex becomes hippocampus where the whole atlas allows it; within 9 down, hippocampus or lateral ventricle
becomes cortex where `f` allows it. Last, marked samples take their labels of `f`.

**5.6 `-e n`.** Before §4.10, one pass for each pallidum (13, 52): a cerebral white matter voxel that touches it by a face, nearer (Euclidean) to the
pallidum's class than to its own, with a pallidum prior of 0.01 or more at its node, becomes pallidum. After §4.10, up to 11 passes, each from
the labels before it: an unknown, cortex or white matter voxel becomes the nearer of its side's cortex and white matter (an unknown
voxel's side: that of the first cortex or white matter voxel among the 27, z, y, x; without one it stays), when that class is within
1.5 standard deviations, nearer than 3/4 of the distance to its own label's class, and possible there; a class its node lacks is taken
from the last face neighbour of that tissue.

**5.7 `-expand`.** The left, then the right lateral ventricle, in place, up to 31 passes over its box (which grows with it): a voxel beside a plane of
5 x 5 voxels with 12 or more of ventricle (below or above, left or right, behind or in front), whose squared distance to the ventricle's mean over
the atlas, doubled, is less than to its own label's class (10,000 without one), becomes ventricle.

**5.8 `-bigventricles`.** After the mask: the lateral and inferior lateral ventricles grow ten times by the voxels of the 27 around them, but unknown, CSF
and third ventricle ones, whose value lies less than half as many standard deviations from the ventricles' mean in the image as from their own
label's mean over the atlas (in each one's own deviations). `expanding ventricles using %2.1f + 0.5 * %2.1f = %2.1f as threshold`,
`adding %d ventricular labels` (the last growth's). Each voxel added takes the ventricle with the most voxels in the 21 x 21 x 21 around it, in
place (x, y, z; left, right, third, left inferior, right inferior; on equal counts the later). With `-align` and a linear transform, each lateral
ventricle's alignment also starts from a search of its own, and leaves `gv.mgz`, `v.mgz`, `gvd.mgz` and `vd.mgz` in the run's folder.

**5.9 `-wmsa`.** Last, after §4.11. With `-surf`: cortex more than 1.5 mm inside either surface becomes its side's hypointensity where its values are
nearer to the hypointensities' mean in the image than to the cortex's and the white matter's. Then for each side, white matter with 90 % of the
125 voxels around it white matter or hypointensity becomes hypointensity when it is likelier under the hypointensities' Gaussian over the
atlas than under the white matter's, nearer to its mean in both distances (Euclidean, Mahalanobis), and nearer in every input or by more than a
factor 2 in both squared distances; three growths follow into white matter, caudate and unknown voxels that touch one and have no cortex beside them.
An atlas without the two sides' hypointensity classes ends with an error; `RB_all` has none (**observed**).

**5.10 `-fcd`.** Hypointensities become the non-white-matter ones (81, 82; 80 without a side); a white matter voxel whose white matter prior is above its
side's cortex's and whose value lies more than 1.3 times nearer to the cortex's class mean than to the white matter's becomes one of its side.
`checking for FCDS - global means: WM=%2.0f, GM=%2.0f`, `iter 0: %d changed` for each pass (FS-1427, FS-1428: FreeSurfer makes all of them
left, and finds none where the atlas has a cortex class).

**5.11 `-insert-wm-bet-putctx n`.** A putamen voxel with cortex among its neighbours (1: 6, 2: 18, 3: 26) becomes its side's white matter.
`Inserting WM between putamen and cortex topo=%d`, `insert_wm_bet_putctx() topo=%d`, `#INSERT_WM_BET_PUTCTX %d putamen voxels changed to WM`.

**5.12 Labels from another segmentation.** Where the two differ and either label is in the list, the voxel takes the other volume's.
`Inserting from seg`, `MRIinsertFromSeg() changed %d`.

**5.13 `-vent-fix i m n`.** The unlabelled voxels inside the brain mask (the input itself, above 0) in clusters by faces, sorted by size; the left, then the
right lateral ventricle grows into those of every cluster but the largest, through its neighbours (`n` as §5.11's), for `i` steps (the first
only counts; below 1: no limit) or until more than `m` voxels were added. The lines `expandSegIndices for segid %d`, `Iter %3d %6d %6d %6d` (step,
voxels, added, added in all), `Centriod CRS`, `Centriod RAS`, `segid %d niters %d nmax %d topo %d   nc %5d ` (**observed**).

**5.14 `-sa-aqueduct`.** From the highest slice of the fourth ventricle down (left-right, posterior-anterior, inferior-superior order), the ventricle's and brain
stem's voxels inside islands closed by brain stem become the aqueduct (540); above the first such slice the whole ventricle does. Then the brain
stem voxels on the line to the nearest voxel of the third ventricle do, with their dark face neighbours in the slice.

**5.15 Images.** `-wmsa_probs f`: `f.mgz`, each voxel's prior of a hypointensity. After the labels: `-write_probs f`: `f.mgz`, six frames: the three most probable
labels of each voxel among its neighbours as they are labelled, each followed by its share (label -1, share 0 without one; weight 1);
`-write_likelihood f`: `-log10` of the density (with its `2 pi` term, at least 1e-10) of the voxel in its label's class.

**5.16 `USE_PARTIAL_VOLUME_STUFF`.** `using partial volume calculations in labeling...` at each labelling: where the best mixture of two of the point's labels (the density
averaged over 101 shares, means and variances mixed) is likelier than the label found and has not that label, the likelier of the two.

## 6. Standard output

### 6.1 recon-all's call (MUST: the forms)

After §2's head, in order: `reading %d input volumes`, `reading classifier array from %s`, `reading input volume from %s`, `reading transform from %s`,
`Atlas used for the 3D morph was %s` (a morph), §4.2's lines, `labeling volume...`, §4.5's (`renormalizing by structure alignment....` and what
follows), §4.6's, §4.7's, §4.8's, §4.9's, §4.10's, §4.6's again, §4.11's, `writing labeled volume to %s`, the resources used
(`mri_ca_label utimesec    ...`), `mri_ca_label took %d minutes and %d seconds.`, `mri_ca_label done`.

### 6.2 `-debug_voxel`

Diagnostic reports about one voxel at each step (its node, the classes there, each change of its label), FREE for a clean room.

### 6.3 Snapshots (`-w n s`)

`writing snapshot to %s` for each: `<s>_pre.mgz` (after §4.4), `<s>_cortex.mgz` (§4.7), `<s>_temporal.mgz` (§5.5), `<s>000.mgz` (before §4.10), every `n` passes
`<s><pass, three digits>.mgz` (the last pass's too, whatever `n`), `<s>_iter<pass>.mgz` when they settle, `<s>_un.w<h>.mgz` after each last call of §4.6, `<s>_post.mgz` after the mask.

## 7. The validation plan

### 7.1 The tool

`validation/investigations/freesurfer-mri-ca-label-compare/calabel.py` (open; it holds no FreeSurfer code; its README has every command). It runs
FreeSurfer's program as a black box through the oracle-output cache on the six recorded heads' `norm.mgz` and `talairach.m3z` with
`RB_all_2020-01-02.gca`, and a candidate on the same inputs.

- **The original gives one answer**: one fixed seed, one thread's result, the same labels at every run and thread count (**observed**: the recorded step
  of six heads replayed, and 1, 4 and 8 threads). A bit-equal clean room is possible (§7.4): every rule above is exact but for the logarithms' last bits, which moved no label on the
  six heads (glibc's logarithms against correctly rounded ones: 0 voxels in each).
- **Compared besides the labels**: the label intensities' file, the counts printed (§6.1's forms), the exit status, the header and colour table.
- **The steps** (`job --variant steps`): the program's own volumes after each step (§6.3) and its renormalised atlas, to find where a candidate parts.
- **The command line**: every option on a small synthetic atlas and image against the official program (status, both streams, files).

### 7.2 FreeSurfer's spread, measured

FreeSurfer 8.2.0, relays 44 to 46, 2026-12-23 (`calabel.py job` and `band --write`; log `<workspace>/oracles/logs/fs-ca-label-band-2026-12-23.log`). **(observed)**. *Voxels that agree*:
of those labelled in either volume; *mean Dice* and *volume change* (without its sign, per cent of the volume): over the structures of 100 voxels or more in
FreeSurfer's recorded labels (35 or 36 a head). Each line averages the runs against the recorded one and against each other.

<!-- table: calabel.py tables -->
| head | changed input | runs, pairs | voxels that agree | mean Dice | least Dice | volume change, % |
|---|---|---|---|---|---|---|
| ds000005-sub-01 | none: other orders of the visits | 3, 6 | 0.9931 | 0.9854 | 0.837 | 0.75 |
| ds000005-sub-01 | one last bit in the morph | 1, 1 | 1.0000 | 1.0000 | 1.000 | 0.00 |
| ds000005-sub-01 | one unit of noise in the image | 2, 3 | 0.9902 | 0.9814 | 0.896 | 1.23 |
| ds000005-sub-01 | FreeSurfer's morph for that noise | 6, 21 | 0.9648 | 0.9463 | 0.674 | 2.41 |
| ds000228-sub-pixar008 | none: other orders of the visits | 3, 6 | 0.9915 | 0.9838 | 0.869 | 1.11 |
| ds000228-sub-pixar008 | one last bit in the morph | 1, 1 | 1.0000 | 1.0000 | 1.000 | 0.00 |
| ds000228-sub-pixar008 | one unit of noise in the image | 2, 3 | 0.9902 | 0.9874 | 0.936 | 0.54 |
| ds000228-sub-pixar008 | FreeSurfer's morph for that noise | 6, 21 | 0.9663 | 0.9587 | 0.762 | 1.74 |
| ds002422-sub-02 | none: other orders of the visits | 3, 6 | 0.9879 | 0.9830 | 0.851 | 0.84 |
| ds002422-sub-02 | one last bit in the morph | 1, 1 | 1.0000 | 1.0000 | 1.000 | 0.00 |
| ds002422-sub-02 | one unit of noise in the image | 2, 3 | 0.9885 | 0.9789 | 0.897 | 1.11 |
| ds002422-sub-02 | FreeSurfer's morph for that noise | 6, 21 | 0.9436 | 0.9305 | 0.729 | 2.76 |
| ds004173-sub-603309 | none: other orders of the visits | 3, 6 | 0.9889 | 0.9866 | 0.926 | 0.79 |
| ds004173-sub-603309 | one last bit in the morph | 1, 1 | 1.0000 | 1.0000 | 1.000 | 0.00 |
| ds004173-sub-603309 | one unit of noise in the image | 2, 3 | 0.9751 | 0.9750 | 0.890 | 1.99 |
| ds004173-sub-603309 | FreeSurfer's morph for that noise | 6, 21 | 0.9357 | 0.9405 | 0.794 | 2.43 |
| ds005003-sub-RS001 | none: other orders of the visits | 3, 6 | 0.9891 | 0.9829 | 0.829 | 1.13 |
| ds005003-sub-RS001 | one last bit in the morph | 1, 1 | 1.0000 | 1.0000 | 1.000 | 0.00 |
| ds005003-sub-RS001 | one unit of noise in the image | 2, 3 | 0.9839 | 0.9754 | 0.862 | 1.67 |
| ds005003-sub-RS001 | FreeSurfer's morph for that noise | 6, 21 | 0.9515 | 0.9382 | 0.571 | 2.67 |
| ds005454-sub-16 | none: other orders of the visits | 3, 6 | 0.9900 | 0.9854 | 0.874 | 0.81 |
| ds005454-sub-16 | one last bit in the morph | 1, 1 | 1.0000 | 1.0000 | 1.000 | 0.00 |
| ds005454-sub-16 | one unit of noise in the image | 2, 3 | 0.9830 | 0.9777 | 0.858 | 1.21 |
| ds005454-sub-16 | FreeSurfer's morph for that noise | 6, 21 | 0.9536 | 0.9454 | 0.739 | 2.53 |
<!-- end of table -->

What it shows:

- **A last bit of the morph** (1 % of its nodes): nothing. Not one voxel changes on any of the six heads.
- **The same input, other orders of the visits** (§4.6's rounds and §4.10's later passes): one labelled voxel in a hundred changes (0.7 to 1.3 in a hundred by head), the mean Dice is 0.985.
  FreeSurfer draws its orders from a fixed seed that no option changes, so these runs come from the model of §7.4, which gives FreeSurfer's labels voxel for
  voxel with FreeSurfer's own orders. Which order is drawn is arbitrary: this is the program's own variability on one input.
- **One unit of noise in the image, the same morph**: 0.9 to 2.2 times as much by head, two noises each
  (0.985 and 0.979 on average).
- **The morph that noise gives** (`mri_ca_register`'s spread, `specs/freesurfer-mri-ca-register.md` §6.4): nearly five times as much. That is the registration's
  variability, not this program's, and no yardstick for it: a labelling with a wrong rule can hide in it (§4.5's unknown label's means, treated as the others',
  change 3 % of the labelled voxels before §4.10).

### 7.3 The judging rule: DECIDED (2026-12-23, the orchestrator, before any candidate existed)

Proposed by relay 44, accepted in its form with one addition (equality first); the numbers by relay 45 from FreeSurfer's runs alone. **No part of it changes after a result.**

**Equality comes first.** These labels decide the volumes every study reports, and FreeSurfer's orders are known (§4.12: a seeded generator, already a clean room of `larmorx_core`), so a clean room
is asked for **FreeSurfer's labels voxel for voxel**, in both modes, on the six heads' recorded inputs, and their images with one unit of noise, twice (`n1`, `n2`): such a
candidate passes, and nothing else is asked of it but item 1. It may turn to the statistical way below only with **a measurement in its notes that the exact order costs it more than a third of its speed, and
with the orchestrator's word**.

**The statistical way**: 18 runs, at one thread count that the report names: on each of the six heads the recorded input, `n1` and `n2`. Each run is measured against **FreeSurfer's run on the same input**.
The trial is judged once, as a whole; every figure is shown (`calabel.py trial`). It passes when all of these hold:

1. **Each run** ends with status 0; the output's header and geometry are FreeSurfer's; it prints §6.1's forms; the label intensities' file holds the same labels.
2. **Agreement, averaged** over the heads' means of three runs: the voxels that agree, the mean Dice and the volume change are no further from agreement
   than **FreeSurfer's own average with other orders plus a one-sided 99 % margin**, `2.3263 x sqrt(Σ sd² (1/c + 1/3)) / 6`; `sd` is a head's standard deviation over the six pairs of its
   four runs (the recorded one and three other orders), and `c` what the six pairs count for: the largest of 6, 4, 3, 2, 1.5, 1 and 0.5 that keeps a program exactly as good as FreeSurfer
   within each limit in at least 98 % of simulated trials (`calabel.py chance`; the same way of sizing as `specs/freesurfer-mris-sphere.md` §6.3): **0.5**.
3. **No structure off**, for each structure of 100 voxels or more, averaged the same way over the heads that have it: `1 - Dice` at most FreeSurfer's own average with other orders plus
   `K_D` of its deviations, and the **signed** volume change within `K_V` deviations of 0 (`sqrt(Σ sd²) / heads`, `sd` over a head's pairs for the Dice, over its three signed changes for the volume). `K_V` and `K_D` are the smallest quarters
   that keep every structure of a program exactly as good as FreeSurfer within in at least 98 % of simulated trials: **4.0 and 7.0**. A bias that the averages hide (a structure always a little larger) fails here.

| measure | FreeSurfer with other orders: average (least to largest) | limit |
|---|---|---|
| voxels that agree | 0.99008 (0.98735 to 0.99354) | >= 0.98966 |
| mean Dice | 0.98451 (0.97984 to 0.98751) | >= 0.98266 |
| volume change, without its sign | 0.905 % (0.481 to 1.721) | <= 1.222 % |

| label | structure | heads | FreeSurfer's Dice with other orders | limit: at least | volume within, % |
|---|---|---|---|---|---|
| 2 | left cerebral white matter | 6 | 0.9927 | 0.9918 | 0.12 |
| 3 | left cerebral cortex | 6 | 0.9908 | 0.9896 | 0.09 |
| 4 | left lateral ventricle | 6 | 0.9937 | 0.9898 | 0.31 |
| 5 | left inferior lateral ventricle | 5 | 0.9625 | 0.9163 | 4.14 |
| 7 | left cerebellum white matter | 6 | 0.9948 | 0.9922 | 0.21 |
| 8 | left cerebellum cortex | 6 | 0.9946 | 0.9931 | 0.12 |
| 10 | left thalamus | 6 | 0.9928 | 0.9891 | 0.47 |
| 11 | left caudate | 6 | 0.9945 | 0.9894 | 0.42 |
| 12 | left putamen | 6 | 0.9950 | 0.9916 | 0.48 |
| 13 | left pallidum | 6 | 0.9942 | 0.9894 | 0.46 |
| 14 | third ventricle | 6 | 0.9871 | 0.9673 | 1.14 |
| 15 | fourth ventricle | 6 | 0.9886 | 0.9812 | 1.15 |
| 16 | brain stem | 6 | 0.9967 | 0.9955 | 0.14 |
| 17 | left hippocampus | 6 | 0.9830 | 0.9755 | 1.35 |
| 18 | left amygdala | 6 | 0.9863 | 0.9791 | 0.82 |
| 24 | CSF | 6 | 0.9815 | 0.9628 | 2.20 |
| 26 | left accumbens | 6 | 0.9797 | 0.9537 | 2.05 |
| 28 | left ventral DC | 6 | 0.9932 | 0.9890 | 0.50 |
| 31 | left choroid plexus | 6 | 0.9021 | 0.8337 | 13.18 |
| 41 | right cerebral white matter | 6 | 0.9931 | 0.9920 | 0.11 |
| 42 | right cerebral cortex | 6 | 0.9910 | 0.9899 | 0.13 |
| 43 | right lateral ventricle | 6 | 0.9929 | 0.9889 | 0.41 |
| 44 | right inferior lateral ventricle | 6 | 0.9590 | 0.9095 | 3.72 |
| 46 | right cerebellum white matter | 6 | 0.9950 | 0.9931 | 0.24 |
| 47 | right cerebellum cortex | 6 | 0.9948 | 0.9937 | 0.17 |
| 49 | right thalamus | 6 | 0.9930 | 0.9896 | 0.49 |
| 50 | right caudate | 6 | 0.9924 | 0.9861 | 0.93 |
| 51 | right putamen | 6 | 0.9957 | 0.9931 | 0.48 |
| 52 | right pallidum | 6 | 0.9937 | 0.9898 | 0.88 |
| 53 | right hippocampus | 6 | 0.9849 | 0.9707 | 0.72 |
| 54 | right amygdala | 6 | 0.9910 | 0.9835 | 0.88 |
| 58 | right accumbens | 6 | 0.9793 | 0.9601 | 2.74 |
| 60 | right ventral DC | 6 | 0.9920 | 0.9888 | 0.38 |
| 63 | right choroid plexus | 6 | 0.9100 | 0.8651 | 6.59 |
| 77 | white matter hypointensities | 6 | 0.9897 | 0.9841 | 0.59 |
| 85 | optic chiasm | 6 | 0.9872 | 0.9676 | 2.36 |

**What the limits let through** (`calabel.py chance`): a program as far from FreeSurfer as FreeSurfer's other orders are passes; one 1.1 times as far fails (on the voxels that agree). The limits are narrow because
FreeSurfer's orders differ from each other by nearly the same amount every time.

**The three inputs count as three** (the orchestrator, 2026-12-23): until relay 46 the third was `b1`, a last bit of the morph. That changes none of FreeSurfer's labels (§7.2), so its run repeats the recorded input's, and a program exactly as good
as FreeSurfer would have kept every structure's volume within the limits in 91 % of trials only. A run that repeats another is no evidence, and wider limits would have been the wrong cure: a second noise (`n2`) took its place, `c`, `K_V` and `K_D` stay. FreeSurfer's two noises change 0.8 to 3.0 % of the labelled voxels against its recorded labels and 1.2 to 2.1 % against each other (§7.2), so the simulation, which takes three independent runs a head, describes the trial as it now is.

**Why other orders are the yardstick** and not noise in the morph: this is what a clean room with its own orders cannot avoid, it is the smallest honest measure of the program's own variability, and a bit-equal
answer is possible (§7.4), so nothing wider is needed.

### 7.4 The check of this text

A model of §4.2 to §4.11 written from this text (`validation/investigations/freesurfer-mri-ca-label-spec-check/`, **closed** to the clean room: by this text's own writer), in double precision, plain loops, the
renormalised atlas taken from FreeSurfer (`-write_renorm`; the renormalisation is `specs/freesurfer-mri-ca-register.md` §4.9's), on ds005454-sub-16 **(observed)**: compared with FreeSurfer's volume after
every step (`-w 1 step`), the text as it stood before relay 44 gave 11,447 other labels after the first labelling and 27,653 after §4.7; as it stands now **0 after every step**: the first labelling (806,536 labelled voxels), §4.7, §4.8 and §4.9, each of
the three passes of §4.10, the four windows of §4.6 and the last labels (819,285), the counts printed equal too.

**The other five recorded heads (relay 45): 0 voxels of difference in the last labels of each.** So with §4.12's orders the text gives FreeSurfer's labels on all six.

`-align` with a linear transform: `linear.cpp` there (`specs/freesurfer-mri-ca-register.md` §4.9a), FreeSurfer's lines.
What it does not cover: the options of §5, atlases of several inputs, images of other sizes.

## 8. The speed plan

FreeSurfer runs this step on one thread: 1,240 to 2,096 s on the recorded heads. **The goal: considerably faster than FreeSurfer and than the replica at 1, 4
and 8 threads.** (The spec writer's model of §4, plain loops at one thread without any of the savings below, takes 4 to 5 minutes for everything but the
renormalisation, beside other jobs: a first estimate.) The renormalisation takes about a quarter, §4.6's five calls
more than half, §4.10 a tenth (**observed** on one head). What makes them slow is repetition, not the model: the transform is sampled again at every question about a
voxel, and §4.6 evaluates every voxel of its window twice at every visit although a change moves only the voxels changed and their
neighbours. Voxels' places in the atlas, the logarithms of priors and the posteriors can be kept; §4.4, §4.7's passes and the
probabilities of §4.10 run on every thread with one answer.

## 9. Defects

FS-271, FS-1424 to FS-1440, FS-1800 to FS-1804 (`docs/findings/upstream-defects.md`, their open texts). The corrected behaviour is the one described above.
