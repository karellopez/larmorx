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
| `-histo-norm` | §5.19: the atlas renormalised by the histograms of FreeSurfer's own subjects first | `using prior subject histograms for initial GCA renormalization` |
| `-save_gca f` | §4.5's atlas written after its last step | `saving renormalized gca to %s` |
| `-relabel_unlikely w p` | §4.6 | `relabeling unlikely voxels with window_size = %d and prior threshold %2.2f` |
| `-conform` | each input made 256³, 1 mm | `resampling input volume(s) to be 256^3 and 1mm^3` |
| `-wmsa` | §5.9 | `relabeling wm and wmsa in postprocessing` |
| `-normpd` | §5.3 | `normalizing PD image (2nd input) to GCA means[1]` |
| `-bigventricles`, `-nobigventricles` | §5.8 | `handling expanded ventricles...`, `not handling expanded ventricles...` |
| `-write_probs f` | §5.15, and each Gibbs pass's posteriors | `writing label probabilities to %s` |
| `-write_likelihood f` | §5.15 | `writing image likelihoods unders labeling to %s` |
| `-wmsa_probs f` | §5.15 | `Writing WMSA probabilities to file %s` |
| `-tl f` | §5.5; `f` is read only then, after §4.7: `<program>: could not read temporal lobe GCA file f`, status 255 | `using gca %s to label thin temporal lobe...` |
| `-debug_voxel x y z`, `-debug_node x y z`, `-debug_prior x y z`, `-debug_label l` | reports about one voxel (§6.2) | `debugging voxel (%d, %d, %d)`, `debugging node (...)`, `debugging prior (...)`, `debugging label %d` |
| `-tr v`, `-te v`, `-alpha v` | the inputs' sequence, for `-flash`; `alpha` in degrees | `using TR=%2.1f msec`, `using TE=%2.1f msec`, `using alpha=%2.0f degrees` |
| `-expand` | §5.7 | `expanding ventricles in postprocessing...` |
| `-example t s` | the atlas's intensities scaled so that the labels of `s` have the intensities they have in `t` | `using %s and %s as example T1 and segmentations respectively.` |
| `-pthresh v`, `-niter n` | nothing (read, never used) | `using p threshold %2.2f for adaptive renormalization`, `applying max likelihood for %d iterations...` |
| `-novar` | every class given §4.2 item 4's variance | `not using variance in classification` |
| `-gsmooth s` | §5.20: the atlas smoothed by a Gaussian | `smoothing atlas with a Gaussian with sigma = %2.2f mm` |
| `-lscale l s` | label `l`'s means times `s` | `scaling label %s by %2.2f` |
| `-regularize v` | §4.2 | `regularizing covariance to be %2.2f Cclass + %2.2f Cpooled` (1 - v, v) |
| `-regularize_mean v` | §4.5 | `regularizing means to be %2.2f u(global) + %2.2f u(r)` (v, 1 - v) |
| `-align`, `-align-cross-sequence`, `-align-after` | §4.5, with `-regularize 0.5 -regularize_mean 0.5 -a 2` | `renormalizing sequences with structure alignment, equivalent to:`, `\t-renormalize`, `\t-renormalize_mean %2.3f`, `\t-regularize %2.3f` |
| `-cross-sequence`, `-cross_sequence`, `-cross-sequence-new`, `-cross_sequence-new` (these four spellings; `-cross_sequence_new` is unknown) | §5.17: the atlas renormalised by the image's histograms (`...-new`: by tissue class), `-a 2 -regularize 0.5` | `labeling across sequences, equivalent to:`, `\t-renormalize 1 9`, `\t-a 2`, `\t-regularize 0.500` |
| `-renormalize_iter w n` | §5.17, once whenever `n` > 0 (`w`: only `-tl` asks whether it is above 0) | `renormalizing class means %d times after initial labeling using %d window size` (n, w) |
| `-no_old_renormalize` | nothing | |
| `-nohippo` | §4.8 and §4.9 left out | `disabling auto-editting of hippocampus` |
| `-mri f` | the most likely image under the atlas written, status 0, nothing else; made after §4.2 item 1, `-a`, `-example` and `-flash_parms`, before `-lscale` (§5.0) | `building most likely MR volume and writing to %s` |
| `-heq f` | the input's histogram matched to `f`'s | `reading template for histogram equalization from %s` |
| `-RENORM f`, `-renormalize f` | label intensities (`<label> <intensity>` lines) given to the atlas | `renormalizing using predicted intensity values in %s` |
| `-write_renorm f`, `-read_renorm f` | §4.5's atlas written before its last step; read in its place | `writing renormalized GCA to in %s`, `reading renormalized GCA from %s` |
| `-flash`, `-flash_parms f` | §5.21: the atlas mapped to the inputs' sequence by the FLASH equation | `using FLASH forward model to predict intensity values...`, `using FLASH forward model and tissue parms in %s to predict intensity values...` |

By first letter: `-v n` the diagnostic number; `-l s t`: `mri_ca_label ERROR: the -l option is currently not supported. Debugging and
testing needed.` and an error; `-r s`: the labels of `s` in place of §4.4 to §4.9 (§4.10 alone follows, and no §4.11),
`reading previously labeled volume from %s` (§4.10 runs with `-nogibbs` too); `-h`: the input scaled to the atlas's histograms, `using GCA to histogram normalize input
image...`; `-a n`: §4.2's smoothing, on standard error `applying mean filter %d times to conditional densities...`; `-w n s`: snapshots
(§6.3), `writing out snapshots of gibbs process every %d iterations to %s`; `-m f`: the labels where `f` is below 1 set to 0, before
§4.11, `using %s to mask final labeling...`; `-e n`: §5.6 for `n` not 0; `-n n`: §4.10 ends after `n + 1` passes at the latest (200 by default: 201; `-n 0`: one), `setting max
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
4. `-novar` (as `v` = 1); `-regularize v` (0.5 with `-align`; `v` a single-precision number): each class's covariance becomes `(1 - v)` times itself (single precision, rounded), plus, on its diagonal (the product and the sum in double, rounded once), `v` times **one
   variance per input for every label of the atlas**: the plain mean of the variances of that input over all classes of all nodes that are trained
   enough (the class's training count, `specs/freesurfer-io.md` §132 item 6, times the inputs above `2.5 (n (n + 1) / 2 + n)` for `n` inputs: above 5 for one; or
   no training and a determinant above 1), no priors in it. `average std[<input>] = %2.1f` for each input: its root (7.2 for `RB_all`).
5. `-RENORM`, `-normpd`, `-read_intensities`, `-heq`.
6. Singular covariances regularised: `average std = ...` and `<n> singular and <m> ill-conditioned covariance matrices regularized`
   (`specs/freesurfer-mri-ca-register.md` §4.2's rule; the average variance, a double, is added to the class's own in double and the sum rounded once).
7. `-histo-norm` (§5.19).

### 4.3 The posterior of a label (MUST)

For a voxel with values `v` and a label `l`, its *class* is its node's class of `l`; when the node has none, the nearest node's
that has a trained one: the cubes of half width 1, 3, 5, ... nodes around it are looked at in turn, and in the first that holds one the
nearest (Euclidean, in nodes; of equal ones the first with x outermost, then y, then z) is taken. The log density is `-log(sqrt(det C)) - d / 2` with
`d` the squared Mahalanobis distance of `v` from the class's means (no `2 pi` term).

The *Gibbs log posterior* with weight `w` is

    log density + w * sum over the six face neighbours of log p(neighbour's label | class, side) + log prior(l)

- `p` is the class's prior of the neighbour's label on that side (the atlas file's six lists of a class are the sides x + 1, x - 1, y + 1, y - 1, z + 1,
  z - 1, in this order); for a label never seen there, or a prior below 2⁻²³ (only `-gsmooth` makes such), `0.1` over the training count of the voxel's own node (also when the
  class is another node's).
- `prior(l)` is the prior point's prior of `l`; for a label it does not have, `0.1` over the point's training count (`1e-10` without
  training, or for a prior below 1e-15).
- At a face of the volume the voxel is its own neighbour (with the label tried).
- Outside the prior grid, or where the point has no labels: 0 for the unknown label, `-1e8` for any other; `-1e8` too for a label
  without any class in the atlas.

An atlas without neighbour statistics: the sum is one `log(0.1 / training count)`.

**Every logarithm of a prior** (a listed label's, an unlisted one's `0.1 / count`, a neighbour's, a label never seen beside) is the C library's `logf` of the single-precision prior (the quotient too in single precision); the sums with the density are in double.

### 4.4 The first labelling (MUST)

`labeling volume...`. Each voxel inside the atlas takes, among its prior point's labels, the one with the largest log density plus log
prior (no neighbours; single precision; the first of equal ones in the point's order); one outside is 0. This labelling is also kept
aside as the *independent* one for §4.6.

### 4.5 The renormalisation (`-align`; MUST)

The atlas's means renormalised twice by structure alignment, the second from the atlas the first left, exactly as the registration
program does it through a morph (`specs/freesurfer-mri-ca-register.md` §4.9, its messages included; the map is §4.1's here, the morph's own inverse, and no mask is
applied to the image). The first writes the file of intensities (its §4.9 step 10); the second writes it too, then prints `saving sequentially combined intensity scales to <file>` and writes it once more with
**both together**, which is what stays: per label computed in either, the scale the product of the two scales, the offset `second scale x first offset + second offset` (0 here), the peak the second's; a label only one of them
computed keeps that one's (`<label> <name> %2.2f %2.1f %2.0f`, labels in increasing order). `EXIT_AFTER_INT` set ends the program with status 0 after a file (the first's: its §4.9); `-write_renorm` writes the atlas here. Then `-regularize_mean v` (0.5, a single-precision number): each class's means **but the unknown label's (0)** become `v` times
the label's mean over the atlas (weighted by the label's prior at each node; mean and product in double) plus `1 - v` times themselves (this product in single precision), the sum rounded once; `-save_gca` writes the atlas here. Then the voxels are labelled again as §4.4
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

(Each density compared in this section is a **single-precision** number, one input or several: below 7e-46 it is 0, and two zeros make white matter. §4.10's sureness stays in double.)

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
- A pass that changes 5,000 voxels or fewer ends them, as does `-n n`: the count of passes is compared after each, so `n + 1` passes are made at most. With `-fwm` `removing fixed flag...` is printed after the line of a pass that changed 5,000 or fewer (not where `-n` alone ended them), and no pass follows: the fixed voxels keep their labels.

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

### 4.14 Several inputs (MUST for bit-equal output; relay 52)

An atlas of `n` inputs (`n` above 1; `wmsa_new_eesmith.gca`: 3) asks for `n` volumes, which become the frames of one volume of the **first one's** type and header (each later one by `specs/freesurfer-volume.md` §7's frame copy, so its values take the first one's type). A class has `n` means and the upper triangle of an `n` x `n` covariance, row by
row. Everything of §4 and §5 holds with these:

1. **The squared distance** `d` (§4.3): `x_i = m_i ⊖ v_i` (mean less value); `C` the full symmetric matrix. When `C` has no inverse (`specs/freesurfer-maths.md` §8.8: a closed-form determinant of 0) the program ends: `singular covariance matrix!`, status 252. Otherwise the inverse **used is another one**: the *SVD inverse* of §17.5 there, **which drops every singular value
   below 1e-4 of the largest** (so an input whose variance is ten thousand times smaller than another's hardly counts). `y = C⁻¹ x` (float product, §8.1), `d` = the sum of `x_i ⊗ y_i` from 0 in single precision, then widened.
2. **The determinant** (§4.3's `det C`, and wherever a variance stands alone below): §8.8's in single precision, widened. The log density is `-log(sqrt(det)) - 0.5 d` in double; the first labelling's sum as §4.13.
3. **The density** (§4.8 step 1, §4.10's sureness, §5.15): `(1 / (pow(2 π, n / 2) x sqrt(det))) x exp(-0.5 d)` in double.
4. **A Euclidean distance from a class's means** (§4.7, §5.6): the root (double, stored as a `float`) of the sum of `x_i ⊗ x_i` from 0 in single precision; §5.6's first part compares the sums without the root. §5.6's *1.5 deviations*: the root of 1's `d`. §5.7: the sum of `(v_i ⊖ m_i)²`, single precision, likewise.
5. **The atlas before the labelling** (§4.2): the means of `-align`, `-regularize_mean`, `-example`, `-novar` input by input; `-regularize v`: the whole triangle times `(1 - v)`, `v` times input `i`'s pooled variance on the diagonal alone; the repair (item 6) adds input `i`'s to the diagonal alone, its bound the product of the `n` pooled variances over `10ⁿ`; both ask 2's
   determinant. `average std` prints one number for each input.
6. **The renormalisation** (§4.5; it needs an atlas with neighbour statistics: FS-1425): input after input as `specs/freesurfer-mri-ca-register.md` §4.9 item 2 says under *Several frames*, each with its own histograms, scales and class means; the file of intensities is written again for each input, so **the last one's stays**, and what `-align` combines from its two passes is likewise the last input's (FS-279 decides which means make the atlas's
   histograms). Three things pass from one input to the next, or do not (relay 55; the clean room's runs, each looked up in FreeSurfer): the labels' **peaks** are cleared before the first input alone, so a label an input does not fit keeps the peak an earlier one gave it, while its scale and "computed" mark begin
   anew. FreeSurfer's erosion of a volume of **bytes** writes the first frame alone and leaves the others 0: with images of bytes the structures of the second input and the later ones are eroded away whole and nothing of them is ever fitted (FS-341; other types erode every frame). With an **affine** in place of a morph
   (`specs/freesurfer-mri-ca-register.md` §4.9a), the search for each structure takes its voxels from every input's volume (a value from 1 to `g + 1`, `g` the largest of **all** the images), one input's list after the other's, a voxel in two volumes twice in the sums and in that order, but reads the first image and the first means for all of them; the scales already found and the hippocampus' rule on ventricles change the input's own volume alone.
7. **Printed or compared as one number**: §5.6's and §5.7's `+- %2.1f` is the root of the weighted mean of 2's determinants; their means are printed one `%2.1f ` an input. §5.8 (`-bigventricles`) and §5.10 (`-fcd`) look at the **first input alone**: its values, its means; FreeSurfer's deviation of a label in §5.8 is the root of the mean of the first *row's sum*
   (the variance plus its covariances with the other inputs: FS-2198; by default the variance alone; **observed**: two images of two inputs with covariances, 295 and 962 voxels grown, none other than the model's; with the variance alone 93 and 127 would be). With three inputs or more `-fcd` writes past two small tables of its own (FS-2199: the first input's means in both modes).
8. The output's header is the first input's; `-write_likelihood`'s file has `n` frames, the first alone filled. `-normpd` stands where §4.2 item 5 names it, after `-RENORM` and before `-read_intensities`; it wants two inputs and changes the second's values.
9. An atlas with gradient inputs (its flags): the values become real numbers, and frame after frame the x, y or z Sobel derivative (`specs/freesurfer-filter.md`) of each input, smoothed with a Gaussian of 1, follows the inputs (all x derivatives, then all y, then all z; the smoothing with `specs/freesurfer-filter.md`'s kernel of width 1 and length 30, in the input's own type); made after item 3 of §4.2. More than one image with derivatives crashes FreeSurfer where they are made (FS-342). **(observed)**: a model's first labelling with one input and its three derivatives on five images, bytes and real numbers: every label FreeSurfer's, 45 to 138 of them other than without
   the derivatives.

## 5. The other options

**5.0 Small facts (observed; relay 41 of the clean room, confirmed).**

- An atlas file that is none (an MGH volume): after some lines `MRI::Shape::Shape()...` a crash, status 139 (FS-339; an error by default).
- `-lh` sets the atlas's flag 64, `-rh` 32 (in the atlas `-save_gca` writes). `-lscale`: all of them at once, through the registration program's §4.9 step 11, the classes' order kept.
- `-ri`: its lines come after the transform's, `average std = ...` after them. `-m`: `reading volume <f> for masking...` before it is read. `none` as the transform: no `reading transform from` line. `-tr`, `-te`, `-alpha` go into the output's header (the angle in radians).
- `-r s`: the output is the given volume with the new labels: its header, not the input's, its type (bytes stay bytes), and no command line added (as any MGH volume that is read and written, the phase-encoding tag's text grows by its NUL byte); of `-e`, the pallidum's passes (§5.6) are not made, the cortex's are; `Reclassifying using Gibbs Priors` is not printed; no §4.6 after §4.10; `-regularize_mean` is applied.
- `-insert-from-seg`, `-cblum-from-seg`: the segmentation is read while the options are read, before the option's line: a file that cannot be read ends the program there, status 1, with the reader's error alone. `-sa-insert-from-seg` prints no `Writing to`; `-sa-cblum-from-seg` prints its first line without
  its end; `-sa-insert-wm-bet-putctx` does not print `Inserting WM between ...`.
- `-insert-wm-bet-putctx`: FS-332's case (the colour table freed before it is copied): FreeSurfer's output has no colour table and an empty command line for each the input had and for its own (the images written later have them in full), with `error: CTABdeepCopy: ct was NULL` on standard error; corrected by default.
- `-invert-and-save`: reading a morph with its affine prints `setting orig areas to linear transform determinant scaled %2.2f` after `Loading gcam`: the spacing's cube over the determinant of the affine. In the file a geometry's name shorter than 7 letters is followed by the rest of `unknown`, which the field held before
  (`a.gca`, NUL, `n`).
- The statuses: `gca requires ...` (its second number counts the volumes named, not the derivatives made from them) and `-l`'s refusal 252, `MRIwrite(...) failed` 252.
- **The order of the late steps** (confirmed by runs, relay 50): §4.10 and §4.6's last calls; `-expand`; `-e`'s cortex; `-m`'s mask; `-bigventricles`; the snapshot `_post`; §4.11; `-wmsa`; `-wmsa_probs`; `-fcd`; `-insert-wm-bet-putctx`; `-vent-fix`; the labels of another segmentation; the labels written; `-write_probs`; `-write_likelihood`.
- A second `-RENORM`/`-renormalize`: with `-align` the file is applied again after everything of §4.5, before the second labelling; `rescaling <name> from %2.0f --> %2.0f` prints the scale times the old mode in single precision (109.5 from 108 prints 109).
- `-heq f`: the image's histogram between 30 and 170 (`specs/freesurfer-filter.md`'s equalisation); a file that cannot be read: `mri_ca_label: could not read histogram equalization volume f`, status 255.
- `-mri f`: written over the first input, on its grid and in its type, without the transform, with the atlas's axes and centre and the command line: each voxel the mean(s) of the likeliest label (the last of equal priors) of the nearest prior point, that label's last class at the point's node. Where the point has no label, or the node no
  class of it, FreeSurfer leaves the input's own value (FS-2192); by default 0.
- An affine that is not voxel to voxel once read (`-align` or not): after `labeling volume...`, `error: GCAsourceVoxelToPrior: needs vox-to-vox transform`, status 252.
- A morph made for an image of another size: `error: mri passed volume size ( %d %d %d ) is different from the one used to create M3D data ( %d %d %d )`, an empty line, status 252.
- `-debug_voxel`: whenever labels' scales are applied (§4.2 items 3 and 5, §4.5, §5.17), the node whose three *numbers* are the voxel's prints `mri_em_register`'s lines (`specs/mri_em_register.md` §5a, last paragraph).


**5.1 `-nowmsa`.** (Hypointensity: 77 to 79, as in §4.6.) At each prior point the first hypointensity label's prior becomes 1e-10 and the priors are divided by their sum (in double); at each node the
first hypointensity class's means become -10,000. **(observed**: a model's first labelling on five images.)

**5.2 `-f`.** While the first input is read (after `-conform`): `d`, its second derivative along its gradient at every voxel, `specs/freesurfer-volume.md` §44's `MRIvoxelGradientDir2ndDerivative` with a window of 5 (so the voxel's value times 4 less the samples at 1 and 2 voxels forth and back along the
gradient, over 5; the gradient is §44's own difference, whose rows and slices weigh the column before twice). `l = 127 (1 + tanhf(d / 30))`, every operation in single precision, rounded to the nearest for bytes, kept for the other types: `lap.mgz`. The input times it, `v x (l / 128)` in single precision, cut to 0..255, to the nearest:
`filtered.mgz` (FreeSurfer takes another type's voxels as bytes: FS-291, an error by default). Both in the run's folder, no message, status 1. **(observed)**: a model of this gives both files, bytes and `float`, voxel for voxel.

**5.3 `-normpd`** (two inputs, a two-input atlas; else a message and nothing done). The second input is multiplied by the ratio of two means over the voxels
whose prior point gives a white matter label (cerebral, corpus callosum, ventral DC, cerebellar; the first such label it lists) more than 0.5 and whose node has its class:
the average of the class's second mean over that of the voxel's second value (both in double; **observed**: the line, and the densities of the scaled values, on two images). `mean PD in volume %2.1f, mean GCA PD %2.1f - scaling by %2.3f`.

**5.4 `-wm f`, `-fwm f`.** After the first labelling: a voxel whose value in `f` is 5 to 199, labelled cortex, cerebral white matter, hippocampus or amygdala (2, 3, 17, 18, 41, 42, 53, 54 alone),
and whose prior point gives cerebral white matter (2 or 41 alone, not §5.10's wide list) 0.1 or more (where it lists both, **the later one's prior alone decides**: 0.3 for 2 and then 0.05 for 41 is no; a point outside the grid: no) becomes white matter of the side with more white
matter and cortex among the 27 around it, the left when equal (in place, z, y, x). Every voxel that meets the conditions, those that have that label already too; `%d labels changed to wm` counts the ones that change. §4.6's independent labels are the first labels without them. With `-align` the second
labelling replaces this one. `-fwm`: all these voxels keep the labels they have throughout §4.10. A segmentation that is not of bytes: FS-1426 (FreeSurfer reads byte `x` of each row, and marks the voxels to keep the same way: voxel `x` marks voxel `x / size`).

**5.5 `-tl f`.** After §4.7, with the atlas `f` of the temporal lobe (with `-renormalize_iter` or `-cross-sequence`, its classes first take the means
of the whole atlas's classes at the same place). FreeSurfer's program always crashes here (FS-1440); this is what its source describes.
Each voxel inside `f`'s prior grid with a known label takes part (*sample*), with the first known label of its point; its score is
`min(255, 5100 exp(max(-6, log density + log prior)))` rounded to a byte, 0 elsewhere. For the left then the right side: the sample **whose label of `f`** is
that side's white matter (not the present labelling's) with the largest sum of its score and the one below's (y + 1) is the seed; the pair is marked; then, over a box
around it that grows by one wherever a pair was marked at its border, each column of voxels (x, z) without a pair marks the pair with the
largest sum (the first of equals; only a sum above 0; the upper voxel of the pair an unmarked one), until none is added. Then, each until nothing changes, in place (x, z, y):
an unmarked voxel whose two neighbours across x, or across z, **at its own height** are both marked is marked; an unmarked voxel with a marked one below it (y + 1) and a marked one above
and to the side (y - 1, z + 1 or z - 1), or with a marked one above it and one below and to the side, is marked. Three times, in place, an unmarked
voxel with a marked face neighbour whose likeliest class of the whole atlas (densities alone) is white matter is marked otherwise (*second mark*). Within 9
voxels up from each voxel of the first mark, cortex becomes hippocampus where the whole atlas allows it; within 9 down, hippocampus or lateral ventricle
becomes cortex where `f` allows it. Last, the samples with either mark take their labels of `f`.

**5.6 `-e n`.** *Before §4.10* (after §4.8 and §4.9), one pass for the left and one for the right pallidum (13, 52), judged on the labels before the pass: a cerebral white matter voxel (2 or 41) that shares a face with a voxel of the pallidum, whose node has both classes (its own white
matter label's and the pallidum's), whose value lies farther (squared Euclidean distance from the class's means) from its white matter than from the pallidum, and where the pallidum's prior at the node's own prior point (`specs/freesurfer-mri-ca-register.md` §3.3) is 0.01 or more, becomes pallidum. `%d labels changed to <pallidum>` counts the *faces*: a
voxel that touches the pallidum by two is counted twice.

*After §4.10, §4.6's last calls and `-expand`*: `cortex mean - gray %2.1f +- %2.1f, white %2.1f +- %2.1f` (labels 3 and 2 over the atlas: each class weighted by its prior at the node's own prior point times the node's training count; the means and the root of the mean variance), then passes, each judged on the labels before it, over the voxels labelled 0, 2, 3, 41 or 42:

1. *The side*: the label's own; an unknown voxel's is that of the first cortex or white matter voxel among the 27 around it (z outermost, then y, then x). Without one the voxel stays unknown (FS-1432: FreeSurfer goes on with the left side).
2. *The two classes*: that side's white matter and cortex classes of the voxel's node. Where one of them is missing, the seven voxels (itself and its face neighbours, z, y, x) are looked at in turn: the **first** of the missing tissue, of either side, whose own node has a class of its own label gives that label and that class (one of the tissue without such a class is passed by). Neither: the voxel stays.
3. *The distances*: `dw`, `dg` the Euclidean distances from the two classes' means, or 10^10 where the voxel lies more than 1.5 deviations (the root of §4.3's `d`) from the class or there is no class; `d0` three quarters of the distance from the class of the voxel's own label at its node (10^10 without one).
4. When `dw < dg`: white matter if `dw < d0` and the voxel's prior point lists that label. When not: cortex if `dg < d0` and the point lists it.

They end with a pass that changes nothing, or after 11. `%d labels changed to cortex...`: the voxels changed, all passes together.

**`reproduce`** (FS-1431, FS-1432) holds a voxel, in `d0`, not against its own label's class but against that of **the last voxel looked at**: for an unknown voxel the one that gave the side (without any: the last of the 27, and the side is the left); and, where a class was missing (step 2), the last of the seven, the neighbour at z + 1. And in step 4's white
matter branch it counts a voxel that *is* white matter already as changed. So a white matter voxel whose node lacks a class can be given white matter again in every pass: the passes run to 11 and the number printed is mostly made of these (3102 where 56 voxels changed; 198 where none did). **(observed)**: a model of this gives FreeSurfer's labels and both numbers
on nine images, 0 to 22 voxels changed, 77 to 3,443 counted.

**5.7 `-expand`.** After §4.6's last calls, before `-e`'s cortex and `-m`'s mask. The left, then the right lateral ventricle, in place: `ventricle intensity = %2.1f  +- %2.1f` (one `%2.1f ` for each input; the ventricle's mean and deviation over the atlas, weighted as §5.6's), then up to 31 passes over its box
widened by a voxel (z, then y, then x; the box moves out by one wherever a voxel at its border is added, at once): a voxel beside a plane of 5 x 5 voxels with 12 or more of the ventricle (the plane above or below it, then to the left or right, then behind or in front; coordinates clamped), whose squared distance from
the ventricle's mean, doubled, is less than from the class of its own label at its node (10,000 without one), becomes ventricle. `%d labels changed to <name>`: all passes together. (Every sum in single precision. **(observed)**: a model gives FreeSurfer's labels on 14 images.)

**5.8 `-bigventricles`.** (A model of it gives FreeSurfer's labels and lines on four images, 699 to 1,179 voxels added: **observed**.) After the mask (so after `-expand` and `-e`), before §4.11: the lateral and inferior lateral ventricles grow ten times by the voxels of the 27 around them, but unknown, CSF
and third ventricle ones, whose value lies less than half as many standard deviations from the ventricles' mean in the image as from their own
label's mean over the atlas (in each one's own deviations; these means and variances are weighted by the priors at the nodes' own prior points **alone**, without §5.6's training counts). `expanding ventricles using %2.1f + 0.5 * %2.1f = %2.1f as threshold`,
`adding %d ventricular labels` (the last growth's). A voxel is asked by its label before the option; each growth looks at what the growths before added. Each voxel added takes the ventricle with the most voxels in the 21 x 21 x 21 around it (**coordinates clamped**: near the edge a voxel counts as often as it is met), in
place (x outermost, then y, then z: what was given before counts; left, right, third, left inferior, right inferior; on equal counts the later). With `-align` and a linear transform, each lateral
ventricle's alignment also starts from a search of its own, and leaves `gv.mgz`, `v.mgz`, `gvd.mgz` and `vd.mgz` in the run's folder: §5.18.

**5.9 `-wmsa`.** After §4.11. **What the atlas needs**: classes of 78 and 79 (the two sides' hypointensities) with a prior above 0 somewhere, of both white matters, of both caudates and of the unknown label; without one: `<program>: could not compute inverse covariance for <name> (<label>)`, status 252 (`RB_all` has 77 alone: **observed**; a missing caudate is reported as the white matter).

*With `-surf d n`*, first: `<d>/lh.<n>` and `rh.<n>` (`... could not read lh from %s`), their distances on the labels' grid (`specs/freesurfer-surfio.md` §154.7: below 0 inside). The images' mean over each tissue, the average of the left's and the right's means (`specs/freesurfer-volume.md`'s mean of every input in a label): cortex, white matter, hypointensity. A cortex voxel more
than 1.5 mm inside either surface whose squared distance from the hypointensities' mean is less than from the other two becomes its own side's hypointensity (78 for 3, else 79). `%d voxels interior to surface changed from cortex to WMSA`.

*Then the left, then the right side.* `W`, `H`, `C`, `U`: the means of its white matter, hypointensity, caudate and the unknown label over the atlas, each class weighted by its prior at the node's own prior point times the node's training count; `Σ_W`, `Σ_H` the covariances weighted alike (FS-1435: FreeSurfer uses the **caudate's** covariance as `Σ_W`). `D` is a squared Euclidean, `Q` a
squared Mahalanobis distance; densities have their `(2 π)^(n/2)` term. *May be*: the voxel's prior point lists cerebral white matter (2 or 41) with a prior above 0.1, or any hypointensity (77 to 79, 87 to 89) (a point outside the grid: no; FS-1436).

1. Every voxel that was this side's white matter or hypointensity, or unknown, *before the option* (the counts on those labels too), with at least 112.5 of the 125 voxels around it (5 x 5 x 5, coordinates clamped) white matter or hypointensity of this side (an unknown voxel: at least 62.5 of these two, and 112.5 with the unknown ones), and that *may be*: a white matter voxel becomes hypointensity
   when its density under `H` is the larger, `D_W > D_H` and `Q_W > Q_H`, and either every input lies nearer to `H` than to `W` or both `2 D_H < D_W` and `2 Q_H < Q_W`. The others keep the label they had before the option: so the right side's turn gives back to such an unknown voxel what the left side's growth made of it.
2. Three growths, in place (x outermost, then y, then z), the counts of the 125 (and of the cortex) on a copy made before each: a white matter, unknown or caudate voxel of this side with a hypointensity of this side among the 27 around it *now*, that *may be*, with at least 112.5 of the 125 of this side's caudate, white matter, hypointensity or unknown, none of the 27 this side's cortex and
   at least one of the 125 white matter or hypointensity, becomes hypointensity when every input lies nearer to `H` than to the mean of its own label (`C`, `W` or `U`), or, white matter only, when `3 D_H < D_W`.

**(observed)**: a model of steps 1 and 2 gives FreeSurfer's labels on seven images of one input, 312 to 1,194 voxels changed. `-surf`'s step, with FreeSurfer's own distances, on six more (relay 53): 13 to 31 cortex voxels changed by it, every label and the count equal.

**5.10 `-fcd`.** After §4.11, `-wmsa`, `-wmsa_probs`. `checking for FCDS - global means: WM=%2.0f, GM=%2.0f`: each the average of the left's and the right's mean over the atlas (weighted by the priors alone, as §5.8's). Passes in place (x, y, z) until nothing changes, `iter 0: %d changed` after each (the number stays 0):

- a hypointensity (77 to 79, 87 to 89) becomes 81 on the left, 82 on the right, 80 without a side (77); FreeSurfer: 81 for all of them (FS-1427). A voxel already 80 to 82 stays.
- a white matter voxel, **whose list is wide** (2, 41, the temporal lobe's 186 and 187, the cerebellum's 7 and 46, the ventral DC's 28 and 60, the corpus callosum's 251 to 255), whose own label's prior at its prior point is above that of the cortex (3 for label 2, else 42) and for which `1.3 |v - g| < |v - w|` (`g`, `w` the means of its side's cortex and white matter classes at its node, the global means where there is no class), becomes 81
  (label 2) or 82 (any other). FreeSurfer takes the *left cortex's* class for both `g` and `w` (FS-1428): where the node has that class nothing is found; where it has none the two global means decide.

**5.11 `-insert-wm-bet-putctx n`.** A putamen voxel (12, 51) with cortex (3, 42) among its neighbours (1: 6, 2: 18, 3: 26), judged on the labels before the option, becomes its side's white matter. A neighbour beyond the volume is none (FreeSurfer reads what lies there in memory: FS-52, FS-53, `specs/freesurfer-mri.md`).
`Inserting WM between putamen and cortex topo=%d`, `insert_wm_bet_putctx() topo=%d`, `#INSERT_WM_BET_PUTCTX %d putamen voxels changed to WM`.

**5.12 Labels from another segmentation.** Where the two differ and either label is in the list, the voxel takes the other volume's.
`Inserting from seg`, `MRIinsertFromSeg() changed %d`.

**5.13 `-vent-fix i m n`.** `Fixing vents  niters = %d  nmax = %d topo = %d`. The unlabelled voxels inside the brain mask (the input itself, **cut to a whole number, not 0**: a value between -1 and 1 is outside, one of -1 or less inside) in clusters by faces, sorted by size (`specs/freesurfer-filter.md` §22); the left, then the
right lateral ventricle grows into those of every cluster but the largest (what lies outside), through its neighbours (`n` as §5.11's), each step from the labels before it, for `i` steps (the first
only counts; below 1: no limit), until a step adds none or until more than `m` voxels (above 0) were added. The lines: an empty one, `expandSegIndices for segid %d`, `Iter %3d %6d %6d %6d` (the step, **from 1**,
the ventricle's voxels, those added, added in all; the first step's third number is its count of voxels, not 0), `Centriod CRS`, `Centriod RAS` (only when a voxel was added; the second from the first rounded to single precision, the product in single precision), `segid %d niters %d nmax %d topo %d   nc %5d ` (`i`, `m`, `n` as they were given, the voxels added). The right ventricle starts from the left one's result. (**observed**: a model gives the labels and every line on 20 runs.) FreeSurfer has a trace of one voxel left in:
whenever a step looks at column 139, row 153, slice 73 as a neighbour, it prints `#@# 139 153 73 ...` lines (from the source; what they say decides nothing).

**5.14 `-sa-aqueduct in image out`.** On files alone, status 1 when one cannot be read (`ERROR: MRIaqueductSeg(): dimension mismatch` and 1 when their extents differ). `Changing aseg type from uchar to int` (labels of bytes), `Orientation %s`.

1. *Upright.* Labels and image whose axes are not RAS (`Reorientating to RAS`) are taken, by the nearest voxel (0 outside), onto the grid with the labels' **own extents and voxel sizes, axis by axis**, their centre, and axes to the right, the front and the top. (A volume of unequal extents is cut or padded there: 256 x 256 x 176 voxels, left-right, down, front, keep 176 mm of the height.)
2. *The fourth ventricle* (15), the third (14), the brain stem (16): `nv4 = %d, AP=(%d,%d) SI=(%d,%d)` (the first and last rows and slices of 15), `nv3 %d`, `nbs0 = %d, t1bmn = 0`.
3. From the highest slice of 15 down to the lowest: the slice's voxels that are not brain stem in clusters by sides (§22 of `specs/freesurfer-filter.md`, the largest first: what lies outside). In every other cluster the voxels labelled 15 become 540, the aqueduct. **While no closed cluster has given one**, all the slice's voxels of 15 become 540. `s=%d nnotbs=%d nc=%d aqfound=%d nv4r=%d naqtot=%d` (the slice; twice the number just named, 0 once a
   closed one was found; the clusters; 1 once one was found; all so far). After one was found the first slice without a second cluster ends this.
4. *Up to the third ventricle.* The aqueduct voxel and the voxel of 14 nearest to each other (in voxels; the first found, the aqueduct's in the order they were labelled: within a cluster as it grew, else columns outermost; the ventricle's columns, rows, slices): `Aq-V3: %g  (%d,%d,%d)  (%d,%d,%d) (%g,%g,%g) t1aqmn=%g ` (their distance `D`, the two, the unit vector, the image's mean over the
   aqueduct). Along the line, at 0, D/100, 2 D/100, ... below `D` (added up), each coordinate rounded to the nearest: a voxel of brain stem there becomes 540, and so does each of its four side neighbours in the slice that is brain stem and whose image value is at most a tenth of that mean, `recode %d %d %g %g %g %g` (its number, 16, the value, 0, the mean, the limit; columns, then rows). (The limit is meant to lie between the brain stem's mean and the
   aqueduct's, but the brain stem's is never made: 0. Kept: only nearly black voxels join.)
5. Back onto the labels' own grid (`Reorientating back to %s`), both turns by `specs/freesurfer-volume.md` §31's `MRIresample` with the nearest voxel: **its item 6 makes the result's directions and centre anew**, from the resampled volume's voxel-to-RAS matrix times the resampling matrix, so the upright volume's geometry carries that rounding
   and the output's a second one: not the given volume's to the last bits (`-0.997564077` comes back as `-0.997564018`, a centre of 3.7 as 3.69999886: **observed**, two made volumes). Labels that are RAS already keep theirs. Then the entry 540 `Cerebral-Aqueduct` (170, 85, 255, 0) put into their colour table (FS-1439; FreeSurfer's default table where they have none), `#AQ# Found %d aqueduct voxels = %g mm3 thresh = 0.9`, `Writing to %s`; the status is the write's.

Without a third or fourth ventricle: FS-1438. **(observed)**: a model gives every voxel and line on three volumes, one turned and of unequal extents.

**5.15 Images** (none has a colour table).

- `-wmsa_probs f`: before `-fcd` and before the labels are written, `working on WMSA probs now...`, `writing WMSA probability volume to f.mgz....`: `float`, each voxel's prior of a hypointensity: over the hypointensities (77 to 79, 87 to 89) of which the voxel's **node** has a class, the sum of their priors at the voxel's point (an unlisted one: `0.1 / count`); 0 outside the grid and without such a class. FreeSurfer keeps the **last**
  such class of the node alone, not the sum (FS-2191; **observed**: 32,768 voxels of an atlas whose every node has 78 and 79).
- `-write_probs f`: `f000.mgz`, `f001.mgz`, ... one for each pass of §4.10, `writing probabilities to f000.mgz` before the pass's line: minus the log posterior (weight `-prior`) of the label each voxel has after the pass looked at it, the neighbours as they were then; 0 for a voxel it did not look at (a marked voxel whose prior point lists **no** label is looked at: its posterior is 0 and it holds -0). After the labels are written, `writing ordered labels and  probabilities to f.mgz` (two blanks), `float`, six frames: the three most probable
  labels of the voxel's prior point among its neighbours as they are labelled (weight 1), each followed by its share: `e = (float) exp(log posterior)`, over the sum of the `e` in double; when every `e` is 0 the shares are -0. A label without a class at the node counts as label -1 with share 0, after the others; fewer than three: -1 and 0; a voxel outside the grid: 0 in every frame. Equal shares keep the point's order.
- `-write_likelihood f`: under the name as given (one without a known extension: `error: unknown file type for file (f)`, the program goes on), after `f.mgz`, `writing likelihood image to to f`: `float`, as many frames as there are inputs, the first alone filled: `-log10` of the density (with its `2 pi` term; one below 1e-15 counts as 1e-10) of the voxel in its label's class at its own node; 0 where that node has no class of its label.
  With `-m` the image is masked too: `reading volume %s for masking...` once more, before `writing likelihood image to to f`; 0 where the mask is below 1.

**5.16 `USE_PARTIAL_VOLUME_STUFF`.** `using partial volume calculations in labeling...` at each labelling, after §4.4 has a voxel's label and its score `s` (log density plus log prior). For each two labels `i` before `j` of the prior point that both have a class at the node: the logarithm of the sum over the shares `a` = 0, 0.01, 0.02, ... (100 of them, added up in double: the last is 0.99) of
`0.01 v^(-1/2) exp(-(x - u)² / 2v) p_i^a p_j^(1 - a)`, `u = a m_i + (1 - a) m_j`, `v` the variances mixed alike, `p` the point's priors, `x` the first input alone; double, the logarithm stored in single precision. The largest (the first of equals; above -10,000) decides: when it is above `s` and neither of its two labels is the one found, the voxel takes that of the two
with the higher score of §4.4 (`j` when equal). **(observed)**: a model gives FreeSurfer's labels on eight images, 25 to 213 voxels changed on the four with mixed priors.

**5.17 `-renormalize_iter w n` (`n` > 0), `-cross-sequence`, `-cross-sequence-new`: the atlas scaled by the image's histograms** (without `-align`; the functions of `mri_ca_register`'s `-renorm_map`, `-cross-sequence` and `-cross-sequence-new` too). After the first labelling, in place of §4.5: the renormalisation below, `-save_gca`'s atlas, `relabeling volume...`, `-regularize_mean`, and
the voxels labelled again as §4.4; no `-relabel_unlikely` before §4.10. `-cross-sequence` also sets §4.2's two smoothings and `-regularize 0.5`; `-gsmooth`, `-histo-norm` may come before. For each input `f`, `renormalizing input #<f>`:

*The bins*: 256; their width `h = (max - min) / 255` over the input's frame, in single precision, at least 1 for bytes and 16-bit integers; bin `b` (from 0) stands for `(b + 1) h`; a value `v` falls into `nint((v - min) / h)`, cut to 0..255. *The mode* `m` of a label or tissue: `specs/mri_em_register.md` §2 (with several inputs the means of all of them share its one histogram).
The histogram functions are `specs/freesurfer-maths.md` §5 and §21's.

*By label* (`-renormalize_iter`, `-cross-sequence`). For each label `l` of which the atlas has a class, in increasing order: 0, 190, 191, 255, 5 and 44 are passed over. `<Name> (<l>): mode = %2.2f +- %2.1f` (four deviations: the root of the mean variance, input `f`'s own with several inputs, not the determinant's, weighted by the classes' priors at their nodes, times 4). A mode of 0: the next label. Otherwise:
1. every prior point whose prior of `l` is 0.5 or more (one with two labels of exactly 0.5 serves both), taken to the image (`specs/mri_em_register.md` §4's voxel, strictly inside); where the value is not 0, that prior is added to the value's bin. At most 50 such points: the scale stays 1, next label.
2. holes filled (`HISTOfillHoles`), a copy smoothed by 1 (`HISTOsmooth`); `p`, `q` the values of their highest bins; the scale is `q / m`: `<Name> (<l>): peak at %2.2f, smooth at %2.2f (%d voxels), scaling by %2.2f` (`p`, `q`).
3. in the smoothed one, `HISTOfindCurrentPeak` from bin `nint((m - min) / h)`, window 11, share 0.2: bin `b`; none: that scale stays, next label. With fewer than 200 points and a count below 5 at `b`: the previous, then the next peak of `b` (half window 5); one whose count is above 0.9 of `b`'s ends it: `!!!!!!!!!additional peak detected at %2.1f (was %2.1f) - unreliable estimate...` (its value, `b`'s), the scale 1, next label.
4. the scale is `b`'s value over `m`; one below 0.5 or above 1.5, but for the four lateral ventricle labels: `!!!!!!! rejecting excessive scaling %2.2f`, 1. `<Name> (<l>): AFTER PRIOR: peak at %2.2f, smooth at %2.2f (%d voxels), scaling by %2.2f` (`p`, `b`'s value).

Then label 5 gets `0.25 + 0.75 x` label 4's scale, 44 likewise 43's (single-precision numbers, and so is the scale's product with the mode): `<Name> (<l>): scaling by %2.2f = %2.1f (based on %2.2f for lateral ventricle)` (times its mode; the ventricle's). **FreeSurfer crashes here with every atlas of recon-all** (FS-1352: its loop over the labels ends only after one above 100 that got through step 4): neither option can be used with it; an atlas with such a label shows what it computes.

*By tissue* (`-cross-sequence-new`). Every voxel whose value is not 0, whose prior point lies inside the grid and whose node holds more than a single unknown class takes the likeliest of its **node's** classes: the largest density (with its `2 pi` term) times the label's prior at the voxel's point (absent ones by §4.3's rule), the first of equal ones; it counts when that prior is 0.5 or more. For CSF (`(0)`: 4, 43, 24, 122, 14, 15, 72 and
the hippocampal fissures 215, 505, 555), GM (`(1)`: 3, 42, 11, 50), WM (`(2)`: 2, 41): `<tissue> (<k>): mode = %2.2f`; the histogram of the values of the voxels whose label belongs to it, each adding its prior; more than 50: steps 2's holes, smoothing and scale, and its line. Then for each label with a mode above 0, 0 included: the tissue's scale for its own labels; GM's for hippocampus, amygdala, accumbens, cerebellar cortex and the exteriors (1, 6, 40, 45); CSF's for 5 and 44;
WM's for cerebellar white matter and the brain stem; between the two, `a GM + (1 - a) WM` (formed in `double`, kept as a `float`; the told product `scale x mode` a `float` too: 0.85 x 25 is told as 21.2), for the ventral DC (`a` = 0.2), thalamus and pallidum (0.6), putamen (0.8); 1 for any other: `<Name> (<l>): scaling by %2.2f = %2.1f (was %2.1f)`.

*The classes' means* of input `f` times their label's scale, their order kept as `specs/freesurfer-mri-ca-register.md` §4.9 step 11 (offsets 0); by tissue with another correction: at the first rank whose label differs, `i` the class that stands there now, `k` the one that stood there, `j` the lowest-ranked class now of `k`'s label: `c = (μ_i + μ_k) / 2` of the new means, `e = μ_i - μ_k` of the old ones; `μ_i = c + e / 4`, `μ_j = c - e / 4`.

**(observed)**: a model of this text gives FreeSurfer's lines and every class mean bit for bit: 8 images by label, 2 with `-cross-sequence`, 5 by tissue (8,118 classes each).

**5.18 The ventricles' own start** (`-bigventricles -align` with a linear transform; labels 4 and 43 in `specs/freesurfer-mri-ca-register.md` §4.9a, between its `aligning ...` line and its own search, on its `S` and `M`, border `c` = 2). `Handling expanded ventricles... (gca::initialize_ventricle_alignment)`. `I` the image; volumes of bytes.

1. `G`: `S` at or above 1, eroded `c` times (the 3 x 3 x 3 minimum). `V`: `S` eroded once, at or above 1; `t` the largest value of `I` over `V`.
2. `V` grows in rounds over its box, widened by one voxel, on both sides in y and z, in x only towards larger x for 4, smaller x for 43: every voxel outside `V` with at least 49 of the 343 voxels around it (7 x 7 x 7, coordinates clamped) in `V` and at most 2 of them above `t` in `I` joins (judged on `V` before the round). It goes on while a round adds a voxel and no fewer than the round before.
3. `dG`, `dV`: their signed distances (`specs/freesurfer-filter.md` §6, label 1, up to the width). Written to the run's folder: `gv.mgz`, `v.mgz`, `gvd.mgz`, `vd.mgz` (`G`, `V`, `dG`, `dV`; 43's over 4's).
4. `M` by Powell's method (`specs/freesurfer-maths.md` §13.4, with its lines) over the 12 numbers `M_14, M_24, M_34`, then rows 1 to 3 of the 3 x 3 part, unit directions, tolerance 1e-5: the cost is `sqrt((Σ_G (k dG(p) - dV(M p))² + Σ_V (dV(q) - dG(M⁻¹ q))²) / (|G| + |V|))`, the points clamped into `[0, extent - 1]`, trilinear, voxels z, y, x, sums in double, `M p` in single precision, the cost rounded to single. `k` = 1 (FS-1804: in the official program a number never written, **observed** 0).
   Then again from there with unit directions, while the cost falls, by at least 1e-5 of itself.
5. Two searches on the image: the cost `sqrt(Σ (S(p) - I(M p))² / (n_S + n_I))` over the voxels of `S` at or above 1 (`n_S`; `n_I` those of `I`), points and samples as in 4. The candidates are `mri_em_register`'s nine-parameter search's (`specs/freesurfer-mri-em-register.md` §4.6, §4.8's arithmetic), about `S`'s centre of mass (weighted by its values): first angles ±20° (3), scales 0.75 to 1.5 (4), translations ±10 (3), then ±5° (3), 0.8 to 1.2 (3), ±5 (3).
   A round whose best is strictly better than the cost so far moves `M` and is repeated with the same ranges; one without prints `no new mimimum found, reduction %d of %d` (4 in the first search, 3 in the second) and halves every range about its middle (a scale's lower end only while it stays below 1, its upper while above 1); the next one without after these: `terminating search`.

**(observed)**: a model prints FreeSurfer's lines, every Powell step and matrix included: all 348 and 554 of two small images (the searches of step 5 move the second's transform), and the 149 of the two ventricles on a third, whose other structures touch the volume's face (FS-53). FreeSurfer takes minutes for the two ventricles of a 32³ image: the cost's sums are
independent of each other and may be made on any number of threads, their additions in order.

**5.19 `-histo-norm`** (after §4.2 item 6; `mri_ca_register`'s too; **several inputs**: `renormalizing input #1` repeats the first input's lines, its means not yet scaled, and at the end the scales are put into every input's means, after one `saving intensity scales`): the histograms of 148 subjects of five acquisition types, `label_scales.dat` in the run's folder, else in `$FREESURFER_HOME/average`. The file (blank lines and lines from `#` left out): `nsubjects = %d`, `ntypes = %d`, `nlabels = %d`, the labels on a line; per subject `subject = %s type = %d`, its histogram (256 whole numbers), and for each label `label = %d` and its histogram
(made shares: `HISTOmakePDF`). `reading label histos for %d subjects with %d labels each`.

1. *The most alike type.* The image's values of 1 and more in 256 bins from their smallest to their largest (`specs/freesurfer-volume.md` §52's `MRIhistogramLabel`); its likeness to a subject: `Σ a_b c_b / (sqrt(Σ a_b²) sqrt(Σ c_b²))`, `c_b` the subject's count at the bin's value cut to a whole number, in double; a sum of squares below 2⁻²³ counts as 1 (so `sim = 0.000000` for an image whose values no subject has). `subject %s (%d): sim = %f` for the first, `type %d, subject %s, (%d): sim = %f` for the others; `type %d (%d subjects): avg corr = %2.3f` (the first subject is
   left out of its type's average: FS-1355); `best matching acquisition = %d`: the largest average above 0, the first of equal ones.
2. `renormalizing by  histogram matching....`, `renormalizing input #0`. For each label of the file: the atlas's histogram (its classes' priors at their first means' bins, cut to 0..255), made shares; against each subject of that type the scale `a` from 0.025 to 4 in steps of 0.01 (added up), or 1, with the largest correlation (`specs/freesurfer-maths.md`'s `HISTOfindLinearFit`; 1 first, another only when larger); the label's scale is their mean, in single precision, its offset 0.
   With a class of the label: `<Name>: gca peak = %2.5f (%2.0f), scaling to %2.1f` (the highest share, its bin, that times the scale).
3. `saving intensity scales to ca_label.label_intensities.txt`: in the run's folder, `specs/freesurfer-mri-ca-register.md` §3.6's lines for every label from 0 to 5,307, the peak column the atlas's highest bin. The means scaled (its §4.9 step 11). A label the file does not list: scale 1 (FS-1354: in FreeSurfer the first `nlabels` *numbers*, 0 to 34 for the shipped file, have scale 1 and offset 0; any other label's are memory never written: 0 in every run of `mri_ca_label` and of `mri_ca_register` where nothing registered before it; after `-TL` whose registration takes a step the offsets of the labels the file does not list are what that left (14.6, -2.7e15, 2.1e26 in three runs; other numbers in every run), and the first `init RMS` of the whole brain moves with them, `inf` in two runs of nine: `reproduce` keeps 0).

**(observed)**: a model gives FreeSurfer's 170 lines, and with `-cross-sequence-new` after it 190 lines and every mean.

**5.20 `-gsmooth s`** (§4.2 item 1; `mri_ca_register`'s `-GSMOOTH`): `s` in millimetres. A window's weights: `σ = s /` the node spacing (then the prior spacing), in single precision; half width `ceil(3 σ)` nodes on each axis; `exp(-r² / (2 σ²))`, those below 2⁻²³ left out, divided by their sum over the places inside the grid (again those below 2⁻²³ left out).

- *Each node*: the labels that a class with a training count of at least 1 has in the window, in increasing order. Their means, covariances and training counts: sums of weight times (training count times the value, this product in single precision; the weight's in double, each running sum rounded to single), over the sum of weight times training count (in double); the training count `nint` of that sum, at least 1; the node's own count the `nint` of its weighted sum. **The first input's variance is then 25 for every class.** The neighbour
  statistics: each side's labels are those that such classes of the label list in the window; their values are sums, over **every** class of the label in the window, trained or not, of the window's weight alone times the prior (no training count), divided by their total over the listed labels. A node without such a label: one unknown class, mean 0, variance 25, no training.
- *Each prior point*: the labels in its window of which **its own node, smoothed,** has a class, in increasing order, with the weighted sums of their priors divided by their total; none: label 0 with prior 1. The point's training count: the weighted mean of the window's (one of 0 counts 1), `nint`, at least 1. FreeSurfer loses it: 0 at every point, so that a label a point does not list has the prior 1e-10 in place of `0.1 / count` (FS-2190).

The smoothed atlas has no colour table (the labels get FreeSurfer's default one). **(observed)**: a model gives FreeSurfer's atlas bit for bit (every mean, variance, count, neighbour's prior and prior) for `s` of 1.5 and 3.

**5.21 Sequences** (§4.2 item 3, after `-lscale`; the FLASH equation and its two fits: `specs/mri_em_register.md` §2a). An atlas of T1 and proton density, or `-flash`: brought to the inputs' sequences (as given by `-tr`, `-te`, `-alpha`; the angle in double from the option's degrees, not the header's rounded number), 1 added to every variance (the first `average std = ...` line, alone), the covariances repaired (the second, with the count's line), no line `mapping GCA into ...`. An atlas of FLASH images whose count of inputs or any sequence differs from the inputs':
`mapping %d-dimensional flash atlas into %d-dimensional input space`, brought to theirs, the covariances repaired (nothing added). Then, for both kinds and whether anything was mapped or not, the inputs scaled as `-h` does: `mri_em_register`'s histogram scaling (`specs/freesurfer-mri-em-register.md` §4.3 and the options spec's §4a; its lines without `MRImask(): AllowDiffGeom = 1`), whatever the number of inputs. `-flash` on an atlas of intensities:
`error: GCAcreateFlashGCAfromParameterGCA: input gca must be T1/PD (ninputs=1, should be 2`, status 252. The count of inputs is not checked against these two kinds of atlas (§2.2).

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

`-align` with a linear transform: `linear.cpp` there (`specs/freesurfer-mri-ca-register.md` §4.9a; with §5.18's start), FreeSurfer's lines.
**The late edits** (relay 53): `options/late.py` there, models of §5.1, §5.4, §5.8, §5.10 to §5.13 and §5.16, each on FreeSurfer's own labels before the step: 86 comparisons on images of whole and of real numbers and on files, every voxel outside the volume's edge, and the printed counts: 0 differ. `-fcd` with FreeSurfer's rules (FS-1427, FS-1428), 904 to 2,176 voxels changed.
**The options** (relay 50): `options/check.py` there, models of §5.2, §5.3, §5.6, §5.7, §5.9, §5.14, §5.15 and §5.17 to §5.20 against FreeSurfer's own runs on small images of noise: 50 comparisons, every voxel, class mean and printed line equal.
Not covered by a model: §5.5 (FreeSurfer crashes there); of several inputs (§4.14) the renormalisation's numbers. **Several inputs (relay 52)**: a model of §4.14 beside FreeSurfer's program on images of real numbers, atlases of two and of three inputs (one whose third variance is about 1e-4 of the others', one whose second is 400 times larger): the first labelling with §4.7
(259,512 voxels, 2,420 of them changed by §4.7), the densities of `-write_likelihood` (262,144 numbers; with the plain inverse in place of the SVD's 1,479 to 20,741 of each 32,768 would differ), §5.6's cortex and §5.7's ventricles with their lines: 0 differ.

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
