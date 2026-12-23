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

Measured on FreeSurfer's own program where the spec's text gave another result (relay 32, black-box runs with
`-levels 1 -N k` and `-FIXED` through the open tool's runner; for the spec writer to confirm): the likelihood
direction is the blurred input's gradient over `max(|gradient|, 0.5)` (a unit vector only where the gradient is
longer than 0.5 per voxel; §4.7 step 2 says the unit vector everywhere), and registrations 3 and 4 start from 256
averages whatever `-A` gives (§4.5). `LARMORX_CAREG_UFLOOR=<f>` sets another floor (a diagnostic; 0: the unit
vector).

Not yet: a warp volume (`.mgz`, `.nii`) read or written by `-invert-and-save`, the methods of the options §2.4 lists
as not stated (`-secondpassrenorm` and `-read_lta`, which need `-align`, included), several inputs (so FS-279's
frames are not reached), the old atlas layout (version below 4), an atlas's colour table tag (so `-write_gca` never
writes one).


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
