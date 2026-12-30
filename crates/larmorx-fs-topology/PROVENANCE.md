# Provenance: larmorx-fs-topology

**Clean-room implementation. No FreeSurfer code was used.**

Clean rooms of FreeSurfer 8.2.0's programs that make the first surface of a cortex a sphere without holes, each written from its behaviour
spec in [`specs/`](../../specs/) and from black-box runs of the official program, by the seventh FreeSurfer clean-room chain (from
2026-12-25). The specs were written by the replicas' author and the spec writer (`docs/porting-guide.md` §1): behaviour, conventions and
messages, never code. The implementers never opened FreeSurfer's source (`<workspace>/tags/freesurfer-8.2.0`, `<workspace>/freesurfer/`,
GitHub's repository), the installed package's scripts, Python or libraries, the unit oracle's build tree, the replica crates
(`crates-freesurfer/`, `crates-gpl/`, `crates-nc/`, `crates/larmorx-afni-replica`), the documents and tools written from those sources
(`docs/freesurfer/`, `docs/findings/freesurfer-*.md`, `docs/parts/`, `validation/probes/fs-*`, the preparation's tools, the spec writers'
models), nor other agents' scratch folders. The inputs were:

| Input | What it gave |
|---|---|
| The specs named below | each program's command line, messages, order, arithmetic, files, exit statuses and defects |
| Black-box runs of FreeSurfer 8.2.0's programs through the oracle-output cache, the open comparison tool `validation/investigations/freesurfer-mris-fix-topology-compare/` and recon-all's recorded files | the lines and files each step is compared with; the help's text; everything marked **(observed)** |
| larmorx's own Apache-2.0 code: `larmorx_core` (`defects`, `glibc_qsort`, `math`, `wide`, its ports of VNL's `vnl_svd_f32`, `vnl_eigen` and `vnl_random`); `larmorx-fs-core`, `larmorx-fs-surf` and `larmorx-fs-volumes` (the same clean room, other chains) | the process, its messages, draws and files; the surfaces; the volumes' files, the newer programs' command lines |

## Pieces

| Piece | Spec | Relay |
|---|---|---|
| `mris_fix_topology`: the command line, `options.rs`; the way in, `mod.rs`, `defects.rs`, `walk.rs`; the statistics, `learn.rs`, `statistics.rs` | `specs/mris_fix_topology.md` §1 to §3; `specs/freesurfer-surfio.md` | 1 |
| The edge table, `table.rs`; the crossing of two arcs, `arcs.rs`; the bench and its patches, `bench.rs`, `patch.rs`; the first orders, `clusters.rs` | `specs/mris_fix_topology.md` §4 step 7, §4b; `specs/freesurfer-surfio.md` §36 | 1 |
| A patch smoothed and fitted, `moves.rs`; its fitness, `fitness.rs`, `distance.rs`, `bend.rs`, `grid.rs` | `specs/mris_fix_topology.md` §4c; `specs/freesurfer-volume.md` §18; `specs/freesurfer-surfio.md` §113 | 1 |
| Edges asked sixteen at a time whether one crosses another, `laid.rs`; the greedy and the random search, the kinds of vertices, divided edges, the soap bubble, `greedy.rs`, `kinds.rs`, `finish.rs` | `specs/mris_fix_topology.md` §4b step 9, §4f, §4h | 2, 3 |
| The search, `search.rs`, `draws.rs`; the corrected surface, `corrected.rs`, `correct.rs`; `-save`'s files, `save.rs` | `specs/mris_fix_topology.md` §4 steps 1 and 5 to 7, §4d, §4e, §4g; `specs/freesurfer-core.md` §9 | 1 |
| `mri_tessellate`, with the surface of squares, `squares.rs` | `specs/mri_tessellate.md`; `specs/mri_binarize.md` §5 (`-new`) | 3 |
| `mris_extract_main_component` | `specs/mris_extract_main_component.md` | 3 |
| `mris_euler_number` | `specs/mris_euler_number.md`; `specs/freesurfer-surfio.md` §124.1, §144.1, §144.2 | 3 |
| `mris_defects_pointset` | `specs/mris_defects_pointset.md` | 3 |
| `mris_remove_intersection`, with the crossing faces followed as vertices move, `crossed.rs`, `listed.rs`; groups of vertices and holes, `groups.rs`; the folds at a surface's edges, `folds.rs`; vertices drawn to their neighbours' middle, `bubble.rs` | `specs/mris_remove_intersection.md`; `specs/freesurfer-surfio.md` §99, §115, §120.4, §128.4, §130.1, §132, §136, §146.1, §154.6; `specs/freesurfer-io.md` §69, §81 | 4 |
| `mris_topo_fixer`, `mris_topo_fixer/`: the defects made simply connected, `enclosed.rs`; the loops of faces, `loops.rs`; the cuts and the four disks that close them, `cut.rs`, `cloth.rs`; the patches, `sheet.rs`; what is learned of the image and the surface, `known.rs`; the volume term, `volume.rs`; the search, `correct.rs` | `specs/mris_topo_fixer.md`; `specs/mris_fix_topology.md` §3, §4; `specs/freesurfer-surfio.md` §82, §136, §144.4; runs of the official program on made subjects (the disks' triangles, what the races leave to the front, the order of the sums) and on recorded heads (which race's faces join the front) | 4, 5 |

Where the specs leave a rounding, an order or a tie open, the official program's runs decided it: one term of the fitness at a time, one
defect at a time, and the surfaces `-save` leaves (`validation/investigations/freesurfer-cleanroom-topology/`).
