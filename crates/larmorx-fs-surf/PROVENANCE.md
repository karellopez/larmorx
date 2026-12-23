# Provenance: larmorx-fs-surf

**Clean-room implementation. No FreeSurfer code was used.**

Written from [`specs/freesurfer-surfio.md`](../../specs/freesurfer-surfio.md) (FreeSurfer 8.2.0's surface structure and its files,
`fs.surfio`) as of commit `38b79bb59` (2026-12-23), the sections its spec writer made ready for clean rooms, by the third FreeSurfer
clean-room chain (from 2026-12-22), under the restrictions of [`larmorx-fs-core`](../larmorx-fs-core/PROVENANCE.md): its implementers
never opened FreeSurfer's source (`<workspace>/tags/freesurfer-8.2.0`, `<workspace>/freesurfer/`, GitHub's repository, the installed
package's scripts, Python and libraries), the unit oracle's build tree (apart from running its prebuilt probes), glibc's or
libstdc++'s source, the code FreeSurfer borrows, the replica crates (`crates-freesurfer/`, `crates-gpl/`, `crates-nc/`,
`crates/larmorx-afni-replica`), the documents and tools written from those sources (`docs/freesurfer/`,
`docs/findings/freesurfer-*.md`, `validation/probes/fs-*`, the preparation's tools), or `docs/parts/`. Its only inputs were:

| Input | What it gave |
|---|---|
| [`specs/freesurfer-surfio.md`](../../specs/freesurfer-surfio.md) §60, §73 to §79, §82, §83, §85, §86, §90, §92, §124.6 and §170, with what they cite: §2 (what a surface holds), §16 and §30 (a new surface, a product with a matrix), §40 (vertices without a normal), §64 (the Talairach matrix), §68, §69 (a triangle file's positions, two triangles' quadrangle), §87 (the neighbours' order), §124.12 (a group's areas), §144.1 (the counts) | the behaviour, the messages, the defects FS-126, FS-147 to FS-149, FS-156, FS-346 to FS-348, FS-352 to FS-354, FS-356, FS-359 with their corrections and `reproduce` |
| The open probe folder [`validation/investigations/freesurfer-surfio-probe/`](../../validation/investigations/freesurfer-surfio-probe/README.md) (its README, `compare.py`, and `fs_surfio_probe.cpp`'s calls and print forms) and black-box runs of the prebuilt probe `fs_surfio_probe` (FreeSurfer 8.2.0's compiled functions) | the comparison of §170 ([`validation/investigations/freesurfer-cleanroom-surf/`](../../validation/investigations/freesurfer-cleanroom-surf/README.md)) and what it showed beyond the text ([`docs/findings/fs-surf-clean-room.md`](../../docs/findings/fs-surf-clean-room.md)) |
| larmorx's own Apache-2.0 code: `larmorx-fs-core` (the same clean room: messages, tags, matrices, geometries, transforms), `larmorx_core::wide`, `larmorx_core::defects`, `larmorx_core::cscan` | the services every module uses |

The surface in memory (positions in columns, faces, corners and neighbours in flat lists, one mesh for the surfaces that share it, an
order beside the file's) is larmorx's own design; nothing of it follows FreeSurfer's records.

| File | Sections |
|---|---|
| `src/columns.rs`, `src/mesh.rs`, `src/surface.rs` | the design; §2, §30, §87, §144.1 |
| `src/names.rs` | §79, §60 |
| `src/tags.rs` | §73 |
| `src/triangle.rs` | §74, §68 |
| `src/quadrangle.rs` | §75, §69 |
| `src/settle.rs` | §40, for a read (§86, step 7) |
| `src/space.rs`, `src/talairach.rs` | §90; §92, §64 |
| `src/read.rs` | §85, §86 |
| `src/positions.rs` | §83, §68, §124.6 |
| `src/write.rs` | §82, §76, §77 |
