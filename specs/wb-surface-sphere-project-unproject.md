# `wb_command -surface-sphere-project-unproject` (Connectome Workbench 2.2.1): behaviour spec

Status: complete. Written by the replica's author (track W, relay 1) as the spec writer. The command
line, the files and the messages are `specs/wb-command.md`'s; this file has what the command adds.

`-surface-sphere-project-unproject <sphere-in> <sphere-project-to> <sphere-unproject-from> <sphere-out>`

A registration is a pair of spheres of one mesh: before it (*project-to*) and after it
(*unproject-from*). The command moves another sphere, *sphere-in*, as the registration moved the
places its vertices lie at. fMRIPrep's call takes a subject's `sphere.reg`, aligned with fsaverage, to
fsLR, with fsaverage's sphere before and after its registration to fsLR (164 k vertices).

## 1. What is refused

After the three files are read, in this order:

1. *project-to* and *unproject-from* must have the same mesh: as many vertices, as many triangles, and
   either the same triangles in the same order or, for every vertex, the same set of neighbours (so
   triangles may stand in another order, begin at another vertex or be turned over). Else `projection
   sphere and unprojection sphere do not have vertex correspondence`.
2. Each input, in the order of the command line, is a sphere around the origin: the least distance of a
   vertex from the origin times 1.001 is greater than the largest (`float`; distances overflow above
   about 1e19 and vanish below about 1e-23, and such a surface is no sphere, like one at the origin).
   Else `all inputs must be spheres centered around the origin`; the inputs after it are not looked
   at. A coordinate that is NaN: `found NaN coordinate in an input sphere`. Vertices that no triangle
   uses count here too.

## 2. What it computes

1. The vertices of the three spheres are brought to a distance of 100 from the origin (divided by
   their length, then times 100).
2. For each vertex p of *sphere-in*: the point q of *project-to*'s triangles nearest to p (a straight
   distance, not one along the sphere), and q's weights in its triangle: for a point inside, each
   vertex's share is the area of the triangle that q makes with the two others; on an edge, by the
   distance along it; at a vertex, 1.
3. The new place is the mean of the same triangle's vertices in *unproject-from*, with these weights,
   brought to a distance of 100 from the origin.

Where two triangles are equally near, q lies on their common edge or vertex, and the same three
places come out of either but for the rounding, so the choice does not matter. It does where
*project-to* is folded: then a point may have two nearest triangles that are not neighbours.

**WB-11**: when the first two vertices of a triangle of *project-to* are at one place, Workbench takes
the whole half-line from there through the third vertex for the triangle. Vertices of *sphere-in* near
that line go to a wrong place or to NaN. Corrected: a triangle without an inside is its edges. The
notice gives the number of vertices whose place changes.

**WB-25**: of the other triangles without an inside (the last two vertices at one place, three on one line) Workbench takes nearly
all as their edges too, because their height comes out as 0 or its direction as no right angle. In a few in a thousand the rounding
of single precision passes for a height, and the triangle is then taken for a half-plane: a point can be "nearest" to it at its
distance from that plane, far from the triangle itself. Corrected: its edges, whenever a triangle's height is no more than a
millionth of its longest side. The notice as for WB-11.

## 3. The output

*sphere-in* with the new coordinates and everything else as it was (metadata, label table, triangles),
but for the structure, which is *unproject-from*'s (`AnatomicalStructurePrimary` of the coordinates;
`Invalid` when it has none).

## 4. Judging a clean room

Decided 2026-12-24 (`specs/wb-command.md` §10): every coordinate within 1e-3 mm, on the suite's lines and on fMRIPrep's call with three recorded heads, both
hemispheres. A tie: two triangles of *project-to* equally near that are no neighbours there (a fold); the answer must then be
that of one of them. The replica gives Workbench's files byte for byte; Workbench's own spread is 0: it computes this on one
thread. Speed: 123,004 vertices
against 327,680 triangles take it 2.7 s on any number of threads (busy machine); the nearest triangle
of neighbouring vertices is the same or a neighbour, which a clean room can use.
