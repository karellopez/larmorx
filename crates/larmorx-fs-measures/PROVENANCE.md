# Provenance: larmorx-fs-measures

**Clean-room implementation. No FreeSurfer code was used.**

Clean rooms of the FreeSurfer 8.2.0 programs that turn the finished surfaces into the cortical ribbon, the labels and the tables, each written
from its behaviour spec in [`specs/`](../../specs/) and from black-box runs of the official program, by the eighth FreeSurfer clean-room chain (from
2026-12-25). The specs were written by the replicas' authors as spec writers (`docs/porting-guide.md` §1): behaviour, conventions and
messages, never code. The implementers never opened FreeSurfer's source (`<workspace>/tags/freesurfer-8.2.0`, `<workspace>/freesurfer/`, GitHub's
repository), the installed package's scripts, Python or libraries, the unit oracle's build tree, the replica crates (`crates-freesurfer/`,
`crates-gpl/`, `crates-nc/`, `crates/larmorx-afni-replica`), the documents and tools written from those sources (`docs/freesurfer/`,
`docs/findings/freesurfer-*.md`, `docs/parts/`, `validation/probes/fs-*`, the preparation's tools, the spec writers' models), nor other agents'
scratch folders. The inputs were:

| Input | What it gave |
|---|---|
| The specs named below | each program's command line, messages, order, arithmetic, files, exit statuses and defects |
| Black-box runs of FreeSurfer 8.2.0's programs through the open comparison tools (`validation/investigations/freesurfer-mris-volmask-probe/`, `freesurfer-cleanroom-measures/`) | the help's text as the program prints it, which numbers are kept in single precision |
| larmorx's own Apache-2.0 code: `larmorx_core::defects`, `larmorx_core::wide`; `larmorx-fs-core` and `larmorx-fs-surf` (clean rooms too) | the process, its messages and files; volumes; the surfaces |

## Pieces

| Piece | Spec | Relay |
|---|---|---|
| `mris_volmask` (`mris_volmask/`; its help as the program prints it, `help.txt`): the voxels near a surface (`near.rs`), the sides by groups of voxels (`sides.rs`), the faces sorted by the direction they are seen in (`view.rs`), all larmorx's own design; `--edit_aseg` (`edit.rs`) | `specs/mris_volmask.md`; `specs/freesurfer-filter.md` §23, §33; `specs/freesurfer-io.md` §87; `specs/freesurfer-surfio.md` §118; `specs/freesurfer-core.md` §13 | 1 |
| `mri_label2label` (`mri_label2label/`; its usage and help as the program prints them): the nearest vertex (`nearest.rs`, a grid of cubes that fit the surface), the reverse mapping's reach (`mri_label2label/surface.rs`), the cortex label on a bit volume (`mri_label2label/cortex.rs`, `bits.rs`), all larmorx's own design; annotations read and written (`annotation.rs`), labels on surfaces (`on_surface.rs`). Not finished: `--annot-fill-holes` | `specs/mri_label2label.md`; `specs/freesurfer-surfio.md` §81, §89, §90, §94, §122, §124.4 to §124.11, §128, §136, §148; `specs/freesurfer-io.md` §77, §78, §87 | 1 |

Published methods used where black-box runs showed that they alone give FreeSurfer's last bits: D. Eberly, "Distance Between Point and Triangle in 3D"
(Geometric Tools, 1999), for a voxel's distance; D. Badouel, "An Efficient Ray-Polygon Intersection" (Graphics Gems, 1990), for a crossing.
