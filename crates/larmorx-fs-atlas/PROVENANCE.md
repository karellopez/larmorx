# Provenance: larmorx-fs-atlas

**Clean-room implementation. No FreeSurfer code was used.**

A program-level clean room of FreeSurfer 8.2.0's `mri_ca_register`, written from
[`specs/freesurfer-mri-ca-register.md`](../../specs/freesurfer-mri-ca-register.md) (one specification of the whole
program: its command line, files, model, energies, schedule and validation plan) with its own design built for
speed, by a clean-room implementer (FreeSurfer's second clean room, relay 27 onwards, from 2026-12-13) who never
opened FreeSurfer's source (`<workspace>/tags/freesurfer-8.2.0`, `<workspace>/freesurfer/`, GitHub's repository,
the installed package's scripts, Python and libraries), the unit oracle's build tree, glibc's or libstdc++'s
source, the code FreeSurfer borrows (GSL, Burkardt's and EPFL's code, Washington University's 4dfp tools), the
replica crates (`crates-freesurfer/`, `crates-gpl/`, `crates-nc/`, `crates/larmorx-afni-replica`), the documents and
tools written from FreeSurfer's source (`docs/freesurfer/`, `docs/findings/freesurfer-*.md`, `docs/parts/`, the
replica tracks' probes `validation/probes/fs-*` and the preparation's tools), nor other agents' scratch folders.

Allowed and used besides the spec: the specs it names (`specs/freesurfer-io.md`, `specs/freesurfer-volume.md`,
`specs/freesurfer-mri.md`, `specs/freesurfer-filter.md`, `specs/freesurfer-maths.md`, `specs/freesurfer-core.md`),
the papers the spec names (Fischl et al. 2002 and 2004), and black-box runs of the official program through the
open comparison tool `validation/investigations/freesurfer-mri-ca-register-compare/` and the oracle-output cache
(its outputs, logs and the recorded heads' outputs).

It is judged on the program's outputs against FreeSurfer's own measured spread (the spec's §6), not call by call:
`docs/porting-guide.md`, "Program-level clean rooms for the heavy programs" (the user, 2026-12-10).
Since relay 50 (2026-12-29) its arithmetic with `--upstream-defects reproduce` is FreeSurfer's step by step, found by black-box runs on made
images, grids and heads (`validation/investigations/freesurfer-cleanroom-careg/tools/bits/`, the README's section "To the last bit"): most whole
registrations give FreeSurfer's morph byte for byte. Since relay 51 (2026-12-30) recon-all's options go a quick way by default (`quick/`): the
same model, terms, schedule and rules, the numbers made by this crate's own design, judged by the spread.

## Pieces

| Piece | Spec | Relay |
|---|---|---|
| the command line: options, messages, statuses (`cli.rs`, `program.rs`) | §2 | 27 |
| the input volumes and the mask (`mgh.rs`), the atlas (`gca.rs`), the morph and the label intensities written (`morph.rs`) | §3 | 27 |
| the atlas's model before the registration and the initial morph, the labels and the nearest-class search (`model.rs`) | §4.2, §4.3 | 27 |
| the label names (`names.rs`: §3.8's list of 329) | §3.6, §3.8, §2.3 (`-INSERT`) | 27, 28 |
| the help text (`help.rs`: §2.8's 130 lines) | §2.1, §2.8 | 28 |
| the input's samplers, gradient and Gaussian blur (`image.rs`; `specs/freesurfer-volume.md` §15, §18, §28, `specs/freesurfer-filter.md` §9) | §4.4, §4.5, §4.7 | 27 |
| the energies, the gradient's terms, its length limit, smoothing and borders (`reg.rs`; relay 30: the length limit of §4.7 step 5, `-MAX_GRAD`; §4.4's unknown labels 0, 190, 191, 255; the label marks left as they were by a gradient whose label weight is 0; relay 31: the barrier's original volumes computed once, at the affine's placement, a reset changing the original positions only) | §4.4, §4.5 step 2, §4.7 | 27, 30, 31 |
| the descent, the searched and momentum steps, the switches, the folds and the unfolding, the schedule (`descent.rs`; relay 28: §4.7's exact end rule, the search's range and rounds, the parabola in single precision; relay 29: the unfolding's exact rounds, the fold descent, §4.4.1's negative count by the original area; relay 30: the fold descent's lines, base step (FS-1407) and label state; relay 31: §4.7's "Taking a move back", the fold descent's last round as the last move; relay 36: the parabola's rows from the double products; relay 37: a round of the search stops at its first candidate whose RMS is above the one before it, FREE; the parabola's fit in the order of §4.7's "The fit's arithmetic", the refinement's sizes as it writes them) | §4.4.1, §4.5 to §4.7 | 27, 28, 29, 30, 31, 37 |
| the quick way (`quick/`, own design): energy and direction in one pass (`mod.rs`, `cells.rs`, `pull.rs`), a search's sizes in one pass by the cells' cubics (`cells.rs`), the smoothness energy as one product with the direction's sum, the directions' smoothing on a coarser grid by the cubic B-spline nearest to §4.7's kernel (`smoothing.rs`) | §4.4 to 4.7 | 51 |
| the label term (`label.rs`) | §4.8 | 27 |
| the smoothness sums over the 26 neighbours from box sums (`smooth.rs`; relay 38, in place of relay 37's sums node by node: `S(d) - 27 d`, and the same for the products; FREE) | §4.4, §4.7 step 3 | 38 |
| the volume barrier and its direction in single precision relative to the start's grid, a row of nodes at a time in the copy compiled for the processor's vectors (`barrier.rs`, with `larmorx_core::wide`; the plain forms are in its tests; FREE); the gradient's end (`lanes.rs`) | §4.4, §4.7 steps 4 and 5 | 38, 39 |
| the direction, the moves and the momentum in single precision, the positions in double (`reg.rs`, `descent.rs`) | §4.7 "The momentum steps" (FreeSurfer's own precisions) | 39 |
| the label term's outliers lose what the search added to their gradient (observed in FreeSurfer's runs, HANDOFF 256; the spec does not say it yet) | §4.8 step 2 | 39 |
| the step search's rounds from the last best on (`descent.rs`, `bracket`; FREE: the same best) | §4.7 "The searched step" | 39 |
| the likelihood over the lists of the nodes that have one (`likelihood.rs`; FREE) | §4.4, §4.7 step 2 | 38 |
| the unfolding's rounds on the folded nodes and their surroundings alone (`unfold.rs`; the rounds of relay 30 over the whole grid are in its tests; FREE) | §4.7 "The unfolding" | 30, 38 |
| the developers' switches, read only in builds with the feature `diagnostics` (`diag.rs`) | none | 38 |
| the wall time of the program's parts (`prof.rs`, relay 37: `LARMORX_CAREG_PROFILE=1`, a diagnostic outside FreeSurfer's behaviour) | none | 37 |
| the morph's inverse and the renormalisation by structure alignment, the label intensities written (`renorm.rs`; `specs/freesurfer-maths.md` §5.3; relay 29: the affine's map of §4.9 (FS-1482), the fit's grid accumulated in double and its scale stored as a float; relay 31: step 11's ranks on the means in single precision, step 2's bin size in single precision) | §4.9, §4.10, §3.6 | 27, 29, 31 |
| `-invert-and-save`: a morph file read, its inverse written as a morph (`invert.rs`) | §2.5, §4.10 | 27 |
| the other stated options (relay 32, the spec's relay 33): `-LH`, `-RH` and `-NOCEREBELLUM`'s removals (`model.rs`), `-RH`'s mapping line, `-ri`'s label scales (FS-1483), `-write_gca`'s atlas and `-VF`'s vector field (FS-280) (`options.rs`), `-B`'s blur in the input's type (`image.rs`), `-scale_smoothness`'s two passes (FS-1484: `-DIST` refused, so only the smoothness weight; `descent.rs`), `-RESET`'s two resets and `EXIT_AFTER_INT` (`program.rs`) | §4.11, §3.7, §4.9 step 10 | 32 |
| the precisions and orders of FreeSurfer's sums, observed in its runs: the likelihood at single-precision places (§4.4), the slope from six whole samples, the smoothness neighbour by neighbour, the barrier's weights and the order of its eight parts, each term kept in single precision (`likelihood.rs`, `smooth.rs`, `barrier.rs`, `lanes.rs`, `reg.rs`); the label term's scan, classifier and outliers (`label.rs`); the drift of the places with every size a search tries, the energies taken where it leaves them (`descent.rs`); the unfolding's rounding before its count, its means (`unfold.rs`) | §4.4, §4.7, §4.8 and HANDOFF 522 to 552 | 50 |

Measured on FreeSurfer's own program where the spec's text gave another result (relay 32, black-box runs with
`-levels 1 -N k` and `-FIXED` through the open tool's runner; for the spec writer to confirm): the likelihood
direction is the blurred input's gradient over `max(|gradient|, 0.5)` (a unit vector only where the gradient is
longer than 0.5 per voxel; §4.7 step 2 says the unit vector everywhere), and registrations 3 and 4 start from 256
averages whatever `-A` gives (§4.5). `LARMORX_CAREG_UFLOOR=<f>` sets another floor (a diagnostic; 0: the unit
vector).

The options recon-all does not use whose methods the specification does not state (`src/careg/`, relay 47) were found by
black-box runs of the official program on the small atlas and heads of
`validation/investigations/freesurfer-cleanroom-careg/small.py`, one step or one voxel at a time (the trials:
`.../freesurfer-cleanroom-careg/tools/options/`), and checked there against its files:

| Piece | Relay |
|---|---|
| the order of the program's steps; the inputs of any format, the masks, the blur (`careg/inputs.rs`) | 47 |
| an earlier morph (`-L`, `-X`): what is taken from its file, its nodes without a volume (`careg/given.rs`) | 47 |
| the changes of the atlas before the registration (`careg/atlas.rs`; the methods are `mri_ca_label`'s and `mri_em_register`'s) | 47 |
| the renormalisation by structure alignment before the registration, twice, and the transforms' file (`careg/align.rs`, `ca/aligned.rs`) | 47 |
| control points (`careg/temporal.rs`), the temporal lobes' atlas (`careg/lobe.rs`), the labels taken anew (`careg/relabel.rs`) | 47 |
| the terms `-MAP`, `-DIST`, `-area` and `-LIKELIHOOD` (`careg/terms.rs`, `careg/slopes.rs`) | 47 |
| several images (`careg/forms.rs`) | 47 |
| the morph written and read as a warp volume (`morph.rs`, `invert.rs`, through `larmorx-fs-core`) | 47 |

The last three options follow the specification's §4.12 to §4.14 (relay 48): squeezed nodes relieved
(`careg/uncompress.rs`), `-align`'s new linear start (`careg/start.rs`), the ventricles registered first
(`careg/ventricles.rs`). Black-box runs on made heads with larger ventricles (`.../freesurfer-cleanroom-careg/made.py`)
then settled what the text left open: a voxel's class point is the one that holds its rounded prior point, the grid's
faces keep their own direction in the ventricles' descent and in the new start's own steps, the change of a step is
taken in single precision, and the first number of a ventricles' call is measured with the whole smoothness.
Runs on whole heads (relay 49, `.../freesurfer-cleanroom-careg/tools/ventricles/`) settled where the ventricles are looked
for: `v.mgz` is FreeSurfer's voxel for voxel in every call once the voxels follow the affine's own map, a class without
training counts as none, a label's prior is read at the prior point that the node's place maps to, and a label not listed there
counts `0.01 / total`. The other terms keep their weights in those descents, and a search along a direction that is no gradient
tries every size until one lowers the energy. Random testing (`difftest/tools/freesurfer_careg_clean_room.py`) found the
place of `-RH`'s line and the precision of the scale between two tissues.

The prior of a label at a prior point is weighed by `specs/freesurfer-io.md` §132 item 6's rule (an unseen label
`0.1 / total`; the spec's §3.3 since its relay 29).

The renormalisation's structures (§4.9) come from the affine's map (FS-1482, the spec's relay 30; observed first by
this clean room's relay 28): computed so, the fitted peaks equal FreeSurfer's recorded ones on ds000005-sub-01 and
ds000228-sub-pixar008 and all but one label of ds005003-sub-RS001.

Diagnostics outside FreeSurfer's behaviour (environment variables, read only in builds with the crate's feature
`diagnostics`: the candidate program's, never larmorx's; standard error only): `LARMORX_CAREG_TRACE` (a line
per descent step and per gradient), `LARMORX_CAREG_FITDUMP`, `LARMORX_CAREG_FORCE_SCALE=<label>:<scale>`,
`LARMORX_CAREG_RENORM_REGISTERED` (the renormalisation through registration 1's morph, FS-1482's intent),
`LARMORX_CAREG_START=<k>:<morph>` (registration `k` from a morph file's positions), `LARMORX_CAREG_EVAL=<morph>` (the
energies at a morph file's original and final positions, then the end), `LARMORX_CAREG_X=MOMTOL|MOMBASE|NOQUAD|UNDOSUB|UNFOLDCLR|ONESUB` (momentum
steps with the searched steps' tolerance, or of the base size; the line search's smoothness evaluated in full rather
than as its quadratic in `dt`: experiments of relay 29; an undone step that subtracts its move, keeping an
unfolding's corrections, and UNFOLDCLR, no momentum after a step that folds: relay 30; ONESUB, one blur sub-level
per level, as FreeSurfer's runs with `-N 1` or `-N 2` show: relay 32), `LARMORX_CAREG_JACSCALE=<f>` (the Jacobian term's direction scaled; relay 30).

## `mri_em_register` (`src/em/`)

**Clean-room implementation. No FreeSurfer code was used.**

A second program-level clean room on the same atlas: FreeSurfer 8.2.0's `mri_em_register` (the affine registration of a
head to the atlas), written from [`specs/freesurfer-mri-em-register.md`](../../specs/freesurfer-mri-em-register.md) and,
for the options recon-all does not use, [`specs/mri_em_register.md`](../../specs/mri_em_register.md), by the same
clean-room chain (relay 40, 2026-12-23) under the same rules as above. Also used: the library's behaviour specs those two
name, the open tool `validation/investigations/freesurfer-mri-em-register-compare/`, FreeSurfer's own runs of it (their
transforms, logs and output) and black-box runs of the official program on the small atlas of
`validation/investigations/freesurfer-cleanroom-emreg/small.py`, through the oracle-output cache.

| Piece | Spec | Relay |
|---|---|---|
| the command line, the help (`em/cli.rs`, `em/help.rs`), the run and its messages (`em/program.rs`) | §2, §3, §5; the options spec's §1 | 40 |
| the variances' repair, the most likely labels, the points near other labels as bits, the labels' modes, the atlas's centre (`em/model.rs`) | §4.2, §4.3 item 1, §4.4, §4.6 | 40 |
| the thinned samples and every sample (`em/samples.rs`) | §4.4 | 40 |
| the intensities' scale (`em/intensity.rs`), the head's box (`em/head.rs`; `specs/freesurfer-volume.md` §20) | §4.3 | 40 |
| the criterion of many candidates at once in whole numbers, with bounds (`Columns`, `Bricks` of `em/criterion.rs`, with `larmorx_core::wide`; FREE), and in FreeSurfer's single precision for the few that are nearly equal (`Single`) | §4.5 | 40 |
| the search: FreeSurfer's candidates, decided in two looks (`em/search.rs`); the products in single precision (`em/affine.rs`) | §4.6 | 40 |
| the alignments (`em/align.rs`, the library's L-BFGS) | §4.7; the options spec's §4a | 40, 42 |
| the other criteria: `-robust`, `-var`, `-exvivo`, `-ctx` and the label sets (`em/criteria.rs`, `em/exvivo.rs`) | the options spec's §4 | 42 |
| the atlas changed first: `-baby`, `-renorm`, `-example`, `-flash_parms`, `-insert` (`em/change.rs`); its brightness for the inputs' sequences (`em/flash.rs`) | the options spec's §2, §2a, §2b, §3 | 42 |
| the samples' volumes, the mean image, `-norm` (`em/files.rs`), the snapshots and their TIFF views (`em/snapshots.rs`, `larmorx-io`'s writer) | the options spec's §5, §6 | 42 |
| what a T2 image shows to be outside the brain: `-t2mask`, `-amask` (`t2mask.rs`) | the options spec's §3 | 42 |

Observed in FreeSurfer's runs, where the specs do not say it (HANDOFF 265 to 270): the criterion is the sum over the
count, both in single precision; every product of transforms in single precision, `T ((S R) L)`; the grids' ends and steps
in single precision, their sums in double; one step of angles is no turn; the last alignment's class is the one at the
node of the voxel's nearest prior point, a sample whose own place is beyond the outermost voxels' centres has no part in
its gradient, and the gradient is scaled by the mean inverse variance over the samples that had one; unknown samples
beside one another are refused at a stride of one point only; a real-valued input's peak is cut to a whole number and its
atlas image not rounded; with a starting transform the output keeps that file's array and the first call is held against
the criterion before the intensities were scaled. For the other options (HANDOFF 315 to 340): a sample outside the image by
the strict rule is left out by `-robust` and `-exvivo` only; the ex vivo criterion is in double precision; the covariances'
products are summed in double and kept in single; `-rigid` repeats the whole alignment while its value gets worse;
`-scales`' number ends the search.

## `mri_ca_label` (`src/ca/`)

**Clean-room implementation. No FreeSurfer code was used.**

A third program-level clean room on the same atlas: FreeSurfer 8.2.0's `mri_ca_label` (every voxel of a head given its
structure's label), written from [`specs/mri_ca_label.md`](../../specs/mri_ca_label.md) by the same clean-room chain
(relay 41, 2026-12-23) under the same rules as above. Also used: `specs/freesurfer-mri-ca-register.md` §4.9 and §4.10,
`specs/freesurfer-io.md` §142, `specs/freesurfer-filter.md` §22 and §24, `specs/freesurfer-core.md` §9,
`specs/freesurfer-volume.md` §38, the open tool `validation/investigations/freesurfer-mri-ca-label-compare/`, FreeSurfer's
own runs of it (the volumes the program writes after each step, its renormalised atlas, its output) and black-box runs of
the official program on the small atlas of `validation/investigations/freesurfer-cleanroom-calabel/small.py`, through the
oracle-output cache.

| Piece | Spec | Relay |
|---|---|---|
| the command line, the help (`ca/cli.rs`, `ca/help.rs`), the run, its files and its messages (`ca/program.rs`) | §2, §3, §6 | 41 |
| where each voxel falls in the atlas: the morph's inverse to FreeSurfer's last bit, an affine in single precision (`ca/map.rs`; the voxels filled in cells of four numbers, the last means by rows: FREE) | §4.1 | 41 |
| the atlas before the labelling (`ca/model.rs`; the removals, the variances and the means are `model.rs`'s) | §4.2, §5.1 | 41 |
| the classes chosen and the logarithms made once (`ca/table.rs`; FREE), the posterior among the neighbours, the first labelling, the image's likelihood (`ca/field.rs`) | §4.3, §4.4 | 41 |
| the renormalisation, shared with `mri_ca_register`: every structure and its erosion found in one pass (`renorm.rs`; FREE) | §4.5 | 41 |
| labels unlikely at their place, with what each unlikely voxel adds kept per cube of 4³ voxels and label (`ca/unlikely.rs`; FREE) | §4.6 | 41 |
| cortex against white matter, the hippocampus, the amygdala (`ca/edits.rs`) | §4.7 to §4.9 | 41 |
| the passes among the neighbours as events (`ca/gibbs.rs`; FREE) | §4.10 | 41 |
| the small pieces, joined as lists (`ca/pieces.rs`) | §4.11 | 41 |
| the random orders: the generator's words two at a time, only the voxels asked about followed (`ca/order.rs`, with `larmorx_core::vnl_random`; FREE) | §4.12 | 41 |
| labels from another segmentation, white matter beside the putamen (`ca/insert.rs`) | §5.11, §5.12 | 41 |
| the ventricles grown and their holes filled, white matter from another segmentation, the edges of pallidum and cortex, dysplasias, the images of how likely the labels are (`ca/more.rs`) | §5.4, §5.6 to §5.8, §5.10, §5.13, §5.15 | 42 |
| the structures moved onto the image by an affine of their own (`ca/moved.rs`; the least squares' matrix summed and inverted once a structure: FREE) | `specs/freesurfer-mri-ca-register.md` §4.9a | 43 |
| the atlas smoothed by a Gaussian (`ca/gaussian.rs`), scaled by other subjects' histograms (`ca/acquisition.rs`; `label_scales.dat` is read from FreeSurfer's installation, never shipped) and by the image's (`ca/sequence.rs`) | §5.20, §5.19, §5.17 | 43 |
| the hypointensities found once more (`ca/wmsa.rs`), the aqueduct (`ca/aqueduct.rs`), the input weighted by its second derivative (`ca/laplacian.rs`) | §5.9, §5.14, §5.2 | 43 |
| the expanded ventricles' own start: every voxel's part of a cost sixteen at a time, one alignment for the two renormalisations (`ca/ventricles.rs`; FREE) | §5.18 | 45 |
| cortex well inside a surface (`ca/interior.rs`: the surface's interior and the distances from it), the temporal lobe's thin white matter (`ca/lobe.rs`; compared with nothing: FreeSurfer crashes) | §5.9, §5.5; `specs/freesurfer-filter.md` §33, `specs/freesurfer-surfio.md` §118, §154.7 | 45 |
| atlases of several images: their volumes, the derivatives, the densities, `-normpd` (`ca/several.rs`); a voxel that holds two labels (`ca/field.rs`) | §4.14, §5.3, §5.16; `specs/freesurfer-maths.md` §8.8, §17.5, `specs/freesurfer-filter.md` §9, §13 | 46 |
| the atlas's brightness by example, list and FLASH equation, the input scaled (`mri_em_register`'s `em/change.rs`, `em/flash.rs`, `em/intensity.rs`), its histogram matched, resampled (the library's `volume/`) | §4.2 | 42 |

Observed in FreeSurfer's runs, where the spec does not say it (HANDOFF 282 to 300): the means' smoothing and their
regularisation multiply in single precision and add in double; a structure's peak is a single-precision number; the
hypointensities §4.6 leaves alone and `-nowmsa` takes out are 77 to 79, not 80; §4.6's first call only follows a
renormalisation; the hippocampus's rule 1 takes a class only when it has training, else the nearest trained one; the
0.9 of §4.7 is compared in double; the density is `1 / (sqrt(2 pi) sqrt(v)) exp(-d / 2)` with `d` in single precision, and
the first pass's order shows its last bit; with `-r` the output has the header of the labels given. And (HANDOFF 341 to
358, seen in the images of `-write_probs`): every logarithm of a prior is the C library's single-precision `logf`; a
voxel's likelihood is `-log10` of its density in its own node's class, a density below 1e-15 taken as 1e-10; the shares are
single-precision numbers divided by their sum in double; the peak a too bright pallidum or putamen is rescaled from is a
single-precision number.

And of several images (HANDOFF-r46, from runs on the small atlases of `small.py`): images of bytes lose the structures of the second one
and the later ones (FS-341); with an affine every input's search looks at the first image, a voxel counted once for each input whose
own volume holds it, the scales and the hippocampus's rule in the input's own volume alone; a label's peak stays from one input to the
next; the hippocampus's density is a single-precision number; `-histo-norm` gives every input the first one's scales.

## `mri_ca_normalize` (`src/canorm/`)

**Clean-room implementation. No FreeSurfer code was used.**

A fourth program-level clean room on the same atlas: FreeSurfer 8.2.0's `mri_ca_normalize` (a head's intensities evened by a
field through control points the atlas finds in its white matter), written from
[`specs/mri_ca_normalize.md`](../../specs/mri_ca_normalize.md) by the same clean-room chain (relay 44, 2026-12-24) under the
same rules as above. Also used: the library's behaviour specs it names, the open probe
`validation/investigations/freesurfer-mri-ca-normalize-probe/`, recon-all's recorded files and log of the step, and black-box runs of the
official program (`validation/investigations/freesurfer-cleanroom-canorm/`), through the oracle-output cache.

| Piece | Spec | Relay |
|---|---|---|
| the command line, the help (`canorm/cli.rs`, `canorm/help.rs`), the run, its files, its messages and what a crash loses of its output (`canorm/program.rs`) | §1, §2, §3, §7, §11, §12, §15 | 44 |
| the mask as bits (`canorm/mask.rs`; another type or grid: the library's; FREE) | §3 | 44 |
| the atlas changed first, mapped to the inputs' sequences, the inputs scaled (`mri_em_register`'s `em/change.rs`, `em/flash.rs`, `em/intensity.rs`; the removals and means `model.rs`'s) | §2, §4 | 40, 42 |
| every sample (`em/samples.rs`), the ways between the head and the atlas (`canorm/space.rs`) | §6 | 40, 44 |
| the control points: the even voxels by the smallest and largest value around each (FREE), the regions' peaks, the ranks, the unlikely ones (`canorm/points.rs`) | §8, §9 | 44 |
| the field: the layers by rows of bits and sixteen voxels at once, the smoothings for the head's box alone (`canorm/spread.rs`, with `larmorx_core::wide`; FREE), its use (`canorm/field.rs`) | §5, §10; `specs/freesurfer-filter.md` §9, §10, §24 | 44 |

Observed in FreeSurfer's runs, where the spec does not say it: HANDOFF 385 to 398 (the relay's `HANDOFF-canorm.md`); the main ones in
`validation/investigations/freesurfer-cleanroom-canorm/README.md`.

## `mris_ca_label` (`src/cortex/`)

**Clean-room implementation. No FreeSurfer code was used.**

A fifth program-level clean room, on FreeSurfer's surface atlases: FreeSurfer 8.2.0's `mris_ca_label` (every vertex of a
cortical surface given its region), written from [`specs/mris_ca_label.md`](../../specs/mris_ca_label.md) by the same
clean-room chain (relay 45, 2026-12-25) under the same rules as above. Also used: `specs/freesurfer-surfio.md` (§16, §22, §58, §80,
§81, §94, §103, §116, §122, §124, §142.3, §148.1, §152.2), the clean room of FreeSurfer's surfaces (`crates/larmorx-fs-surf`), the open probe
`validation/investigations/freesurfer-mris-ca-label-probe/`, recon-all's recorded annotations and logs, and black-box runs of the
official program (`validation/investigations/freesurfer-cleanroom-mris-ca-label/`), through the oracle-output cache.

| Piece | Spec | Relay |
|---|---|---|
| the command line, the help (`cortex/cli.rs`, `cortex/help.txt`: the program's own text, printed by it), the run and its messages, `-ml-annot` (`cortex/program.rs`) | §1, §3, §7, §8 | 45 |
| the atlas in flat lists, its covariances made usable and solved once (`cortex/gcs.rs`; FREE) | §2 | 45 |
| the atlas's spheres and the nearest of their vertices, by cells in one flat list (`cortex/nodes.rs`; FREE) | §3.4 | 45 |
| the mean curvature and the principal directions, one decomposition a vertex (`cortex/bend.rs`; FREE) | §3.2 | 45 |
| the likelihoods: a region's class and the logarithms known from the start, a neighbour's share looked up once a vertex, every vertex judged beforehand on all threads and again only where a label it depends on has changed (`cortex/work.rs`; FREE) | §4, §5 | 45 |
| the islands, the mode filter on the vertices that can change, the cortex label (`cortex/work.rs`, `cortex/program.rs`) | §6, §7 | 45 |
| curvature and annotation files (`cortex/files.rs`; GIFTI's labels through `larmorx-fs-surf`) | `specs/freesurfer-surfio.md` §81, §122, §124 | 45 |

Observed in FreeSurfer's runs, where the spec does not say it: HANDOFF 403 and later (the relay's `HANDOFF-cortex.md`).
