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
| larmorx's own Apache-2.0 code: `larmorx_core::defects`, `larmorx_core::wide`; `larmorx-fs-core`, `larmorx-fs-surf` and `larmorx-fs-volumes` (clean rooms too) | the process, its messages and files; volumes of every format; the surfaces |

## Pieces

| Piece | Spec | Relay |
|---|---|---|
| `mris_volmask` (`mris_volmask/`; its help as the program prints it, `help.txt`): the voxels near a surface (`near.rs`), the sides by groups of voxels (`sides.rs`), the faces sorted by the direction they are seen in (`view.rs`), all larmorx's own design; `--edit_aseg` (`edit.rs`) | `specs/mris_volmask.md`; `specs/freesurfer-filter.md` §23, §33; `specs/freesurfer-io.md` §87; `specs/freesurfer-surfio.md` §118; `specs/freesurfer-core.md` §13 | 1 |
| `mri_label2label` (`mri_label2label/`; its usage and help as the program prints them): the nearest vertex (`nearest.rs`, a grid of cubes that fit the surface), the reverse mapping's reach (`mri_label2label/surface.rs`), the cortex label on a bit volume (`mri_label2label/cortex.rs`, `bits.rs`), all larmorx's own design; annotations read and written (`annotation.rs`), labels on surfaces (`on_surface.rs`).; an annotation's holes filled (`mri_label2label/alone.rs`) | `specs/mri_label2label.md`; `specs/freesurfer-surfio.md` §81, §89, §90, §94, §122, §124.4 to §124.11, §128, §136, §148; `specs/freesurfer-surfio.md` §126.2, §132; `specs/freesurfer-io.md` §77, §78, §87, §119 | 1, 2 |
| `mri_surf2volseg` (`mri_surf2volseg/`; its help as the program prints it): each voxel's question asked of vertices sorted into cubes from the inside out, begun with what its neighbour found (`voxels.rs`, `nearest.rs`), a second look only among the vertices that have the voxel on their right side, all larmorx's own design; the files read side by side (`loading.rs`) | `specs/mri_surf2volseg.md`; `specs/freesurfer-surfio.md` §124.8 to §124.10, §136.1, §148 | 2 |
| `mris_label2annot` (`mris_label2annot/`; its usage and help as the program prints them) | `specs/mris_label2annot.md`; `specs/freesurfer-surfio.md` §81, §124.11 | 2 |
| `mris_jacobian` (`mris_jacobian/`; its help as the program prints it) | `specs/mris_jacobian.md` | 2 |
| `mri_brainvol_stats` (`mri_brainvol_stats.rs`) | `specs/mri_brainvol_stats.md`; `specs/freesurfer-volume.md` (the statistics' file) | 2 |
| `mrisp_paint` (`mrisp_paint/`; its help as the program prints it): a map in a file of any kind (`chart.rs`, on `larmorx_fs_surf::images` and `map`) | `specs/mrisp_paint.md`; `specs/freesurfer-io.md` §122, §146, §148; `specs/freesurfer-surfio.md` §22, §116 | 3 |
| `mris_convert` (`mris_convert/`; its help as the program prints it): regions and labels (`regions.rs`), patches (`patch.rs`, on `larmorx_fs_surf::patch`), a GIFTI file's overlays (`split.rs`, on `larmorx_fs_surf::gifti_parts`), finer surfaces and their edges (`finer.rs`, in `larmorx_core::x87`'s extended precision), the angles with the volume's axes (`angles.rs`), what FreeSurfer keeps of a surface's earlier places (`earlier.rs`), paint files (`paint.rs`) | `specs/mris_convert.md`; `specs/freesurfer-surfio.md` §16, §40, §41, §63, §83, §107, §109, §115, §116, §124, §156; `specs/glibc-qsort.md` | 3, 4 |
| `mris_curvature_stats` (`mris_curvature_stats/`; its help as the program prints it): the table (`table.rs`), the histograms (`histogram.rs`), the files (`files.rs`) | `specs/mris_curvature_stats.md`; `specs/freesurfer-surfio.md` §22, §34, §99, §102, §103, §116, §150.1; `specs/glibc-qsort.md` | 3 |

Published methods used where black-box runs showed that they alone give FreeSurfer's last bits: D. Eberly, "Distance Between Point and Triangle in 3D"
(Geometric Tools, 1999), for a voxel's distance; D. Badouel, "An Efficient Ray-Polygon Intersection" (Graphics Gems, 1990), for a crossing.
