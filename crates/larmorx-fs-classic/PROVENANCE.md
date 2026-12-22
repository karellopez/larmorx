# Provenance: larmorx-fs-classic

**Clean-room implementation. No FreeSurfer code and no code of Washington University's 4dfp tools was used.**

Clean rooms of programs of FreeSurfer 8.2.0's classic recon-all stream. The first is the Talairach registration:
`talairach_avi` and the programs it runs (`mpr2mni305`, `avi2talxfm` and Washington University's `analyzeto4dfp`,
`gauss_4dfp`, `imgreg_4dfp`, `compute_vox2vox`), which gets a clean room only (the user, 2026-11-12: the 4dfp source
forbids reproduction without the university's written permission; there is no replica). It was written from
[`specs/freesurfer-talairach.md`](../../specs/freesurfer-talairach.md), which the same clean-room implementers (the
fourth FreeSurfer clean-room chain, from 2026-12-22) wrote themselves **from black-box runs and public documents
only**. They never opened FreeSurfer's source (`<workspace>/tags/freesurfer-8.2.0`, `<workspace>/freesurfer/`,
GitHub's repository), the installed package's scripts (`talairach_avi` and the others are scripts: run, never opened),
Python or libraries, the 4dfp tools' source at any place, the unit oracle's build tree, the replica crates
(`crates-freesurfer/`, `crates-gpl/`, `crates-nc/`, `crates/larmorx-afni-replica`), the documents and tools written from
those sources (`docs/freesurfer/`, `docs/findings/freesurfer-*.md`, `docs/parts/`, `validation/probes/fs-*`, the
preparation's tools), nor other agents' scratch folders. The inputs were:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-talairach.md`](../../specs/freesurfer-talairach.md) | the command line, files, messages, the method and its numbers, the judging rule, the defects FS-1730 to FS-1734 and FS-1736 |
| Black-box runs of FreeSurfer 8.2.0's programs, their logs and output files, and the recorded heads' volumes and transforms, through [`validation/investigations/freesurfer-cleanroom-talairach/`](../../validation/investigations/freesurfer-cleanroom-talairach/README.md) | everything the spec marks **(observed)**: the frame, the blur, the similarity and its lattices, the local search and its schedule, the `.xfm`, the log's lines |
| The atlases as data (`711-2C_as_mni_average_305`, its mask, `mni305.cor.mgz`'s geometry), which FreeSurfer distributes and larmorx fetches, never ships | the target image |
| Public documents: the programs' own usage texts, Buckner et al. 2004 (NeuroImage 23:724-738), the Analyze 7.5 and NIfTI-1 formats, MINC's `.xfm` text form, FreeSurfer's public description of the MGH format | the blur's half frequency and formula, the eTIV's scale, the files' layouts |
| larmorx's own Apache-2.0 code: `larmorx_core::math` (the correctly rounded functions), `larmorx_core::defects`, `larmorx_core::parallel`; `larmorx-fs-core` (a clean room: the environment, the local time, the linear transform text) | the elementary functions, the defect switches, threads, the LTA's text |

## Pieces

| Piece | Spec | Relay |
|---|---|---|
| the first frame and geometry of an MGH or MGZ volume (`mgh.rs`; until `larmorx-fs-core`'s general reader is published) | §3.1 | 2 |
| matrices and the registration's frame (`talairach/mat.rs`) | §4.2 | 2 |
| the blur (`talairach/blur.rs`): three passes of the transfer function's direct kernel over the image's nonzero box, each axis a ring with the third's fading planes | §4.3 | 2 |
| the atlases found, checked by SHA-256, and only their lattice points kept (`talairach/atlas.rs`); an atlas on another grid (FS-1736), what a first use has to fetch | §3.2, §4.4, §4.5 | 2, 3 |
| the cosine, the intensity ratio and the rank over a lattice (`talairach/similarity.rs`) | §4.5 | 2 |
| the translation grids, the rigid and affine searches, their log lines and the final report (`talairach/search.rs`); the lattice's extent for any grid of the head | §4.5, §5 | 2, 3 |
| the volume's axes in the conformed order (FS-1730), the voxel map, the `.xfm`, the `.lta`, the messages and the log (`talairach/program.rs`), the command line and help (`talairach/cli.rs`, `talairach/help.rs`) | §2, §3.4, §4.6, §5, §8 | 2 |

The command `larmorx freesurfer talairach_avi` (`crates/larmorx-cli/src/freesurfer.rs`), its binding
(`crates/larmorx-py/src/freesurfer.rs`), the Python function and the download of the atlases
(`python/larmorx/freesurfer/`, `python/larmorx/_fetch.py`) are larmorx's own code, by the same implementers (relay 3,
2026-12-22).
