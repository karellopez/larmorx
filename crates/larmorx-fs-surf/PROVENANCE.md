# Provenance: larmorx-fs-surf

**Clean-room implementation. No FreeSurfer code was used.**

Written from [`specs/freesurfer-surfio.md`](../../specs/freesurfer-surfio.md) (FreeSurfer 8.2.0's surface structure and its files,
`fs.surfio`) as of the commits `38b79bb59` (files) and `e65d3c33a` (measures, §171; both 2026-12-23), the sections its spec writer made ready for clean rooms, by the third FreeSurfer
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
| the same specification (since relay 9) §4, §15, §16, §18 to §21, §25 to §28, §38 to §43, §87, §88, §90, §104.1, §152.2 and §171; [`specs/mris_smooth.md`](../../specs/mris_smooth.md) §3 (the area rescaled); [`specs/freesurfer-maths.md`](../../specs/freesurfer-maths.md) §8.5 (the angle along a sphere) | what a program measures on a surface: neighbours to 3 hops, distances, normals, areas, orientation, averages, projections, kept sets; FS-03, FS-06, FS-113 to FS-115, FS-120, FS-121, FS-357, GLIBC-07 with their corrections and `reproduce` |
| larmorx's own Apache-2.0 code: `larmorx-fs-core` (the same clean room: messages, tags, matrices, geometries, transforms), `larmorx_core::wide`, `larmorx_core::defects`, `larmorx_core::cscan` | the services every module uses |

The surface in memory (positions in columns or four floats a vertex, faces, corners and neighbours in flat lists, one mesh for the surfaces that share it, an
order beside the file's; the order along a curve, the runs of vertices with the same number of neighbours, the tiles that do several averaging
passes at once) is larmorx's own design, chosen by measuring layouts; nothing of it follows FreeSurfer's records or comes from another program's code.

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
| `src/shape.rs`, `src/rings.rs`, `src/real.rs`, `src/lanes.rs`, `src/threads.rs` | the design; §2 to §4, §87, §88; the sums' ranges of §41 |
| `src/distance.rs` | §15, §20, §88 |
| `src/measure.rs` | §16 (the box), §38 to §43 |
| `src/moves.rs` | §16, §19 to §21, §25, §26, §28, §90, §152.2 |
| `src/average.rs` | §18, §104.1 |
| `src/terms.rs`, `src/energy.rs` (relay 10) | [`specs/mris_inflate.md`](../../specs/mris_inflate.md) §4, §5; [`specs/mris_smooth.md`](../../specs/mris_smooth.md) §5; §22 (the zero mean), §94's tangent planes |
| `src/values.rs` (relay 10) | §80, §122.1; since relay 11 the text, VTK and GIFTI values of §122, §107 |
| `src/forms/` (relay 11): `ascii.rs`, `vtk.rs`, `byu.rs`, `ico.rs`, `stl.rs`, `gifti.rs` | §54, §62, §63, §66, §67, §70, §71, §79, §82, §86, §89, §107, §109, §140, §172 (XML and base64 by `larmorx-io`, larmorx's own); every blank and message compared with the prebuilt probe |
| `src/links.rs` (relay 11) | §144.2 (the links across quadrangles removed) |
| `src/sample.rs` (relay 12): neighbours far away, drawn | [`specs/freesurfer-surfio.md`](../../specs/freesurfer-surfio.md) §140; the probe's group `scsamp` |
| `src/areas.rs` (relay 12): the faces' areas and angles kept, the penalty of folded faces, their energies | [`specs/mris_sphere.md`](../../specs/mris_sphere.md) §5; black-box runs of FreeSurfer's `mris_sphere` with `FREESURFER_logSSE` |
| `src/globe/` (relay 11): `reach.rs` (the neighbours to seven rings, eight drawn from each of the outer four), `pairs.rs` (their distances and pull), `faces.rs` (folded and sharp faces), `mod.rs` | the design; what is computed: [`specs/freesurfer-mris-sphere.md`](../../specs/freesurfer-mris-sphere.md) §4 and black-box runs of FreeSurfer's `mris_sphere` with `FREESURFER_logSSE` (the draw's ends, the energy's area: `validation/investigations/freesurfer-cleanroom-surfaces/`) |
| `src/average.rs`'s sum of few averages for many (relay 11) | the design: Chebyshev polynomials (textbook mathematics; the coefficients of xⁿ are binomial) |
| `src/average/levels.rs` (relay 17): many averages on several threads, ring by ring | the design: passes over a few levels of a breadth-first numbering together, ranges first inwards and then what is left between them (split tiling, textbook) |
| `src/summary.rs` (relay 17): the four lines about a surface's triangles, corners, edges and folds in doubles with a bound on every error | what is computed: [`specs/freesurfer-surfio.md`](../../specs/freesurfer-surfio.md) §115, §116, [`specs/freesurfer-core.md`](../../specs/freesurfer-core.md)'s list statistics; the design: a forward error analysis, the arc sine's series |
| `src/patches.rs`, `src/around.rs` (relay 10) | the design: a surface in patches, sixteen vertices side by side, all that a step asks of the neighbours in one pass; the arithmetic of §40, §41 and of `specs/mris_inflate.md` §4 |
| `src/crossing.rs`, `src/closeby.rs` (the fifth FreeSurfer clean-room chain, relay 1, 2026-12-24) | §136.1 to §136.6 as far as the marks and the removal of crossings need them, §146.1, §154.6; which faces may meet: the design |
| `src/images.rs` (the eighth chain's relay 3, 2026-12-27): pictures with their pixels, for the maps on a sphere | [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §122, §146, §148; black-box runs of FreeSurfer's `mrisp_paint` on made pictures (which pages are looked at how often, where a tile's rows land); `larmorx_io`'s TIFF and JPEG |
| `src/forms/gifti/parts.rs` (`larmorx_fs_surf::gifti_parts`; the eighth chain's relay 4, 2026-12-27): a GIFTI file's overlays one by one, regions from one array or with another table, colours, statistics, a surface with overlays | §107, §109; `specs/mris_convert.md` §2, §4; black-box runs of FreeSurfer's `mris_convert` (`validation/src/larmorx_validation/parity/freesurfer_surface_convert.py`) |
| `src/nearest.rs`, `src/release.rs` (the fifth chain's relay 3, 2026-12-25) | §148.1, §148.2: the vertex nearest to a point, larmorx's own search; vertices that take part again |
| `src/brain.rs` (relay 15, 2026-12-27): the volume inside a surface, the brain's older volumes | [`specs/mri_brainvol_stats.md`](../../specs/mri_brainvol_stats.md) §3, §5, [`specs/freesurfer-volume.md`](../../specs/freesurfer-volume.md) §23; black-box runs of FreeSurfer's `mris_anatomical_stats` on subjects without `stats/brainvol.stats` |
| `src/fundamental.rs`'s fit (the fifth chain's relay 5, 2026-12-26, with the third chain's word): every vertex by itself, on every thread, over any list of neighbours; it took the place of three | §94's tangent planes, §103; `specs/freesurfer-maths.md` §17 |
| `src/patch.rs`, `src/discrete.rs` (the fifth chain's relay 5) | §34's bar, §60, §99, §144.5, §156; black-box runs of FreeSurfer's `mris_curvature` (`validation/src/larmorx_validation/parity/freesurfer_curvature.py`) |
| `src/face_table.rs` (the fifth chain's relay 5): the face a point belongs to | §96's corner weights, §136.1, §136.2, §148.1, §148.4; one flat list of the faces by their voxels: the design |
| `src/follow.rs` (the fifth chain's relay 6): the same answers for points that move a little at a time, without the voxels: a tree of the centroids, and which faces have no rival | larmorx's own design; the answers are `face_table.rs`'s (§148.4), beside which its test runs it |
| `src/spacing.rs` (the fifth chain's relay 6): the mean distance between neighbours alone, each pair measured once | larmorx's own design; the number is `measure.rs`'s (§41), beside which its test runs it |
