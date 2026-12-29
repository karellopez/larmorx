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
a third of the time (1.30 to 0.42 ms). The numbers do not change: every sum runs over a vertex's own list in its own order.

**Many averages on several threads** (2026-12-28). Each block used to do eight passes by itself on a copy of its surroundings; the eight rings around a block of 4,096 vertices are more vertices than the block, so four threads took twice the
processor time of one. Now the vertices are numbered ring by ring around one of them. A pass over a ring needs only that ring and the two beside it, so sixteen passes go over the surface together, each a ring behind the one before. Each thread has a range
of rings: first it goes in from the range's ends a ring less with every pass, then the triangles left between two ranges are filled. Nothing is computed twice. 1,024 averages of 79,909 vertices, processor time of all threads together on a busy machine: 101 ms before and 58 ms
now on four threads, 107 and 72 on eight (one thread: 47).

## Other formats: what black-box runs showed beyond the specs' text (2026-12-24)

`validation/investigations/freesurfer-cleanroom-surf/forms.py` compares files drawn by seed with FreeSurfer's probe, byte by byte.

- **Icosahedron files (`.tri`, `.ico`):** each vertex line is read by its own count of numbers, 4 or 6; a line with any other count ends the vertices.
- **`.geo` files:** when the number of vertices is odd, the last position's line ends with a blank before its line end.
- **Arrays that no overlay is in a GIFTI file read as one** (FS-521): a file with an array of any other kind beside the overlay's (the vertices' numbers, coordinates) counts as one of several kinds: FreeSurfer then reads every value as 0
  (`mris_register -overlay`: `delta is not finite at vno 0`). The vertices' numbers have the intent 2002 of the format's own header.
- **STL files and `SurfaceCenter`:** the normals and the centre written are those from before the change to the scanner's coordinates; a face that was taken out has the normal 0.
- **GIFTI:** an unknown version is told as `** invalid: gim version = 2.000000, expected 1.000000`; the crash of FS-383 comes after the other arrays were read.
- **A text file is a patch by its vertices' flags alone**; the flags of its faces do not count.
- **`mris_inflate` on a surface with vertices taken out** ends at a failed assertion (`mrisurf_topology.cpp:1246 !v->ripflag`); faces taken out are written as `0 0 0` once a step was made.

## `mris_sphere`: what black-box runs showed beyond the specification's text (2026-12-24)

The program-level clean room of `crates/larmorx-fs-surfaces`; the runs and the numbers: [`validation/investigations/freesurfer-cleanroom-surfaces/`](../../validation/investigations/freesurfer-cleanroom-surfaces/README.md)
(`sphere_energies.py`). FreeSurfer's program prints its energies when `FREESURFER_logSSE` is set.

- **The neighbours' draw rounds:** of a ring of `n` vertices, a number between 0 and `n - 1` is rounded to the next whole one, so the first and the last vertex of the ring come half as often as the others.
- **The energy's distances are scaled by `sqrt(A / (4πR² - F))`**, `F` the area of the folded faces now, and the pull's by `sqrt(A / 4πR²)`. A step that folds more faces makes every distance look longer: the
  line search refuses it, and folds stay rare although their own term is small.
- **`A` is the surface's area as read for the full call**, and the area after the scaling to 75 mm for the quick one (energies 8131.36 and 8131.38; with the area as read 3687.9).
- **The distance between two vertices on the sphere is the chord** up to an angle whose cosine is 0.99, the arc beyond.
- **The pull loses its part along the vertex's own normal**, not along the radius.
- **FreeSurfer fits the parabola of its line search in single precision**, and that decides how the last folds are spread out. Three steps of 0.05 to 0.15 mm and three energies of a thousand or more are too much for a float: the lowest point it finds is off
  by chance, and long steps follow short ones. That takes the squeezed areas of the last stage ("removing remaining folds") apart faster than exact steps do. From FreeSurfer's own positions before that stage, four seeds of ds005454-sub-16's right hemisphere, the areas' error at the end: FreeSurfer 0.2520, its search with an exact fit 0.2727,
  its search with its own fit 0.2555. Since 2026-12-25 the clean room takes FreeSurfer's search with its rounding in that stage alone; in the stages before it changes nothing that chance does not change as well.
- **Folds that cannot be undone:** two faces that share an edge twice enclose a pocket which has no place on a sphere. FreeSurfer keeps smoothing around it (the count stays the same for a thousand steps) and leaves it
  folded; ours lays the pocket flat.

## `mris_register`: what black-box runs showed beyond the specifications' text (2026-12-25)

The runs and the numbers: [`validation/investigations/freesurfer-cleanroom-surfaces/`](../../validation/investigations/freesurfer-cleanroom-surfaces/README.md). With `FREESURFER_logSSE` the program prints the energy of every surface it tries, 30,000 lines for a call on
642 vertices; the way of the crate that goes operation by operation agrees with every one.

- **The atlas's rows stand as they are in the file.** FreeSurfer's atlases are TIFF files whose pages say that their first row is the lowest; the first row is nevertheless row 0 of the map. A page that says the opposite is turned over.
- **The first rotation has more than one place to end.** On ds005454-sub-16's right hemisphere two places 18 to 20 mm apart fit nearly alike, and FreeSurfer's coarse-to-fine search ends in the worse one. The clean room follows every low point of the coarse grid and takes the best; on the twelve recorded hemispheres it finds the angles FreeSurfer finds.
- **A curvature that a float cannot give.** A few dozen vertices of a white surface have neighbours nearly on one line. FreeSurfer's fit in single precision gives them curvatures of thousands per mm (3,440 at one vertex of ds005454-sub-16's left hemisphere, where a fit in double precision says -192), and these numbers set the
  deviation the whole feature is divided by (13.84 with FreeSurfer's fit, 8.22 with the better one). An implementation that computes them better registers that hemisphere less well: the feature's size is part of what the weights were chosen for. The clean room's quick way therefore gives those vertices to FreeSurfer's own fit.
- **The template's file** goes by its name's ending: a TIFF under another ending is no TIFF; what is left when no ending is known is HIPS's reader, which says twice that HIPS is not supported and gives a map without a pixel (a crash), or with `#n` at the name's
  end the words that the frame is out of bounds. `#n` of a TIFF is the page to begin from: `atlas.tif#1` is a whole atlas moved by a page.
- **A template of too few frames** (eight are read of an atlas's nine) is no error in FreeSurfer: it reads on in memory. Seven of nine such calls aborted, one ended with a message about a delta that is not finite, one had not ended after two minutes.
- **What a ripped vertex keeps** (`-keep-label`): its place, and the last number it was given, from one width of the blur to the next and into the file of `-jacobian`.
- **`-topology`** rounds a projection in a way we did not find: the energies differ by 1e-7 of themselves after the first such step.
