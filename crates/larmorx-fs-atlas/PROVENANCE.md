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
| the energies, the gradient's terms, its smoothing and borders (`reg.rs`) | §4.4, §4.7 | 27 |
| the descent, the searched and momentum steps, the switches, the folds and the unfolding, the schedule (`descent.rs`; relay 28: §4.7's exact end rule, the search's range and rounds, the parabola in single precision) | §4.5 to §4.7 | 27, 28 |
| the label term (`label.rs`) | §4.8 | 27 |
| the morph's inverse and the renormalisation by structure alignment, the label intensities written (`renorm.rs`; `specs/freesurfer-maths.md` §5.3) | §4.9, §4.10, §3.6 | 27 |
| `-invert-and-save`: a morph file read, its inverse written as a morph (`invert.rs`) | §2.5, §4.10 | 27 |

Not yet: a warp volume (`.mgz`, `.nii`) read or written by `-invert-and-save`, the fold descent (§4.7, not reached on the recorded heads),
the methods of the options §2.4 lists as not stated and of the stated ones this relay refuses (`-LH`, `-RH`,
`-NOCEREBELLUM`, `-write_gca`, `-VF`, `-RESET`, `-scale_smoothness`, `-secondpassrenorm`, `-read_lta`, `-ri`'s
files, `-B`), several inputs, the old atlas layout (version below 4), an atlas's colour table tag.


The prior of a label at a prior point is weighed by `specs/freesurfer-io.md` §132 item 6's rule (an unseen label
`0.1 / total`; the spec's §3.3 since its relay 29).

**Observed, not yet in the spec** (relay 28, an item for the spec writer): the renormalisation's structures (§4.9)
are taken from the initial morph's placement (the affine's), not from the morph after registration 1: that
reproduces FreeSurfer's fitted scales on the three heads of the spec's §6.4 to about 0.01, where the morph after
registration 1 does not (ds005003-sub-RS001's cerebellar white matter 1.07 against FreeSurfer's 0.86).
