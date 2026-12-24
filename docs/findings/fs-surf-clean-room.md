# fs.surfio's clean room: what black-box runs showed (unrestricted)

The clean room of FreeSurfer 8.2.0's surfaces (`crates/larmorx-fs-surf`) was written from [`specs/freesurfer-surfio.md`](../../specs/freesurfer-surfio.md)
alone and checked only against black boxes: the prebuilt probe `fs_surfio_probe` (FreeSurfer's compiled library) through the open folder
[`validation/investigations/freesurfer-surfio-probe/`](../../validation/investigations/freesurfer-surfio-probe/README.md). Nothing here comes from FreeSurfer's
source; this file is open to everyone. The comparison's table, the timings and how to run both:
[`validation/investigations/freesurfer-cleanroom-surf/`](../../validation/investigations/freesurfer-cleanroom-surf/README.md).

## Beyond the spec's text

- **A read moves vertices twice.** The rule of §40 (a vertex whose faces' corner normals add up to nothing is moved, with its neighbours, up to five
  times) is applied twice in one `MRISread`, the second time from round 0 again: a vertex whose two faces lie back to back has no normal wherever it is,
  so it and its neighbours move ten times (up to 0.01 mm an axis). With one application 15 of the 200 quadrangle files differ; with two, none.
- **A geometry whose matrix has no inverse, written** (§76, the space tags): the product ends the program with its own message for an absent second
  factor (`MatrixMultiply: m2 is null`, exit status 252), not with `couldn't obtain MatrixData`.
- **Two fatal errors of `MRISread` end with a newline of their own** (`... MRIS_VOLUME_FILE)`, `... from file <name>!`), so an empty line follows them.
- **`finding surface neighbors...`** (§87) is printed by the read with the verbose diagnostics, before the Talairach transform is looked for.
- **`MRISreadVertexPositions`**' message for another surface's file has six blanks before its name.
- **A folder in a transform's place** (`talairach.xfm/`): it opens, and the reader then finds no `MNI Transform File` line (`Is a directory` before its message).

## The measures (§171): what black-box runs showed beyond the spec's text

- **`MRISscaleBrain` scales around the centre of the box** (the anisotropic scale of §16 with one factor three times), not around the origin.
- **`MRISscaleBrainArea`** (in no section): the factor `sqrt(orig_area / (total_area + neg_area))` in single precision, `MRISscaleBrain` by it, the metric properties again.
- **What a ripped vertex does in the metric properties does not come back:** they work on a copy, a neighbour without a normal moves it there, and only vertices that are not
  ripped are copied back (its border mark either); the same steps on the surface itself (`MRIScomputeNormals`) do move and mark it.
- **A plane's or a patch's vertex without a normal moves alone,** in x and y: its neighbours do not move with it. Its faces' cross products are not made again either
  (`MRIScomputeNormals`; 18 vertices on a grid, kinds 0, 1, 2 and 4, 72 calls: seen only there, because the comparison allows any difference on a line that notes FS-121).
- **A projection onto a sphere turns the faces' stored angles round too** (a 0 becomes -0), and its total area is the sum of the faces that look outwards; `4 pi r^2` comes only
  with the next metric properties.
- **`MRISaverageVertexPositions` with 0 passes** forgets the distances and does nothing else.
- **`MRISresetNeighborhoodSize` returns 0.** `MRIScomputeTriangleProperties` leaves the total of the faces' areas, their normals and angles, the vertices' areas.
- **A neighbour search over a ripped vertex** gives the ring's other vertices in their old order; the list kept in the vertex loses the ripped one, and its count too.
- **Two recorded heads:** `orig`, `smoothwm`, `inflated`, `sphere` and `white` of both hemispheres with the first steps of `mris_inflate`, `mris_sphere` and `mris_register`: every
  list of numbers bit for bit, on 1, 3 and 4 threads and with the vertices in another order.

## `mris_inflate`: what black-box runs showed beyond the specs' text

The program's clean room (`crates/larmorx-fs-surfaces`, 2026-12-23) from [`specs/freesurfer-mris-inflate.md`](../../specs/freesurfer-mris-inflate.md) and
[`specs/mris_inflate.md`](../../specs/mris_inflate.md); the comparison: [`validation/investigations/freesurfer-cleanroom-surfaces/`](../../validation/investigations/freesurfer-cleanroom-surfaces/README.md).

- **The weights of the options are single-precision numbers:** with `-spring 0.3` or `-nspring 0.4` as doubles, 9 of 10 vertices of `fsaverage5` move by some 1e-5 mm; as `float`s
  widened every vertex is FreeSurfer's. The target height (`-f`) is a double: it is printed as given (`0.120000000`).
- **`-sulc` as the last word is no crash:** `sulc name = (null)`, then the help, exit status 1.
- **The file of `-rusage`** holds the sixteen lines without the program's name before them.
- **A valid licence leaves `errno` at 0:** a surface with a coordinate that is no number ends the program with `error: <program>: vertex <v> ... coordinate nan!` alone, where the open
  probe, which skips the licence check, says `error: No such file or directory` first (the GIFTI rule had looked for `<name>.gii`).
- **The exploding form's lines** (`-explode` 1, 2, 3, -1 on `fsaverage5`; six stresses on a sphere of 162 vertices) follow from the specification to the last count.

## What makes it fast

A surface file is one read; its numbers are turned from big-endian in one pass each, and the 10,000 mm limit and the vertex numbers' range are checked a block at a
time without a branch. What FreeSurfer computes at every read (neighbours to 3 hops, distances, areas, normals) is made when a program asks for it. The one
thing a read cannot leave out is whether a vertex has no normal: the corner normals are made for 16 faces at a time in the widest vectors the processor has, and added to
their vertices in the order of the faces, which is the order of each vertex's list in FreeSurfer, so that every sum has the same bits.

**The measures.** A face's formulas are written once and run over sixteen faces side by side. A loop over neighbours is slowed down less by memory than by the end of each vertex's list, which the
processor guesses wrongly every other time (5, 6 or 7 neighbours): with the vertices along a curve and, in blocks of 4,096, in the order of their number of neighbours, an averaging pass over a head's surface takes
a third of the time (1.30 to 0.42 ms). On several threads each block does eight passes by itself on a copy of its surroundings. The numbers do not change: every sum runs over a vertex's own list in its own order.
