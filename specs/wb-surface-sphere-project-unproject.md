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

1. The vertices of the three spheres are brought to a distance of 100 from the origin (each coordinate divided by
   the length, then times 100, in `float`).
2. For each vertex p of *sphere-in*: the point q of *project-to*'s triangles nearest to p (a straight
   distance, not one along the sphere), and q's weights in its triangle: for a point inside, each
   vertex's share is the area of the triangle that q makes with the two others; on an edge, by the
   distance along it; at a vertex, 1.
3. The new place is the mean of the same triangle's vertices in *unproject-from*, with these weights,
   brought to a distance of 100 from the origin (all in `float`).

Where two triangles are equally near, q lies on their common edge or vertex, and the same three
places come out of either but for the rounding, so the choice does not matter. It does where
*project-to* is folded: then a point may have two nearest triangles that are not neighbours.

**WB-11**: when the first two vertices of a triangle of *project-to* are at one place, Workbench takes
the whole half-line from there through the third vertex for the triangle. Vertices of *sphere-in* near
that line go to a wrong place or to NaN. Corrected: a triangle without an inside is its edges. The
notice gives the number of vertices whose place changes.

**WB-25**: of the other triangles without an inside (the last two vertices at one place, three on one line) Workbench
takes nearly all as their edges too, because their height comes out as 0 or its direction as no right angle. In a few
in a thousand the rounding of single precision passes for a height, and the triangle is then taken for a half-plane: a
point can be "nearest" to it at its distance from that plane, far from the triangle itself. Corrected: its edges,
whenever a triangle's height is no more than a millionth of its longest side. The notice as for WB-11.

## 3. The output

*sphere-in* with the new coordinates and everything else as it was (metadata, label table, triangles),
but for the structure, which is *unproject-from*'s (`AnatomicalStructurePrimary` of the coordinates;
`Invalid` when it has none).

## 4. Judging a clean room

Decided 2026-12-24 (`specs/wb-command.md` §10): every coordinate within 1e-3 mm, on the suite's lines and on
fMRIPrep's call with three recorded heads, both hemispheres. A tie: two triangles of *project-to* equally near that
are no neighbours there (a fold); the answer must then be that of one of them. The replica gives Workbench's files
byte for byte. With `reproduce` also a vertex as near, within 1e-5 mm, to the half-line of WB-11 as to the triangle
beside it, as those between the half-line's two places are: which one counts hangs on the order of the search (§5.3),
and either one's answer is accepted; beyond its second place only the half-line's is. Workbench's own spread is 0: it
computes this on one thread. Speed: 123,004 vertices against 327,680 triangles take it 2.7 s on any number of threads
(busy machine); the nearest triangle of neighbouring vertices is the same or a neighbour, which a clean room can use.

## 5. The nearest triangle, bit for bit

For `reproduce`, and wherever two triangles are equally near. Every command that looks for the nearest place of a
surface looks for it so (`-surface-resample`, `-metric-resample`, `-create-signed-distance-volume`,
`-volume-to-surface-mapping -gaussian`). A model that gives Workbench's bits: `validation/investigations/workbench/
bits.py nearest`.

Everything is `float`; a product of two directions a . b is a1 b1 + a2 b2 + a3 b3, a length the square root of a . a, both
added from left to right; the *direction* of a vector is each of its coordinates divided by its length, and a vector
of length 0 is its own direction. A comparison with what is no number is false.

### 5.1 The nearest place on one triangle

Corners 1, 2, 3 in the file's order, the point p.

1. *The frame.* X is the direction of 2 - 1. With d = 3 - 1 and k = X . d, Y is the direction of d - X k. The triangle has
   **no inside** when the length of d - X k is 0 or the size of X . Y is above 0.01.
2. A place q has the two coordinates X . (q - 1) and Y . (q - 1): the point's, and each corner's.
3. *The edges* are asked in the order 1 to 3, 2 to 1, 3 to 2, "from" one corner "to" another, in these coordinates. With e
   the direction from *from* to *to* and l their distance, the edge looks inwards along n = (third corner - *from*) less
   e times its product with e (without that part when l is 0). The point is outside the edge when (p - *from*) . n is
   below 0. Then, with a = (p - *from*) . e:
   - l is 0: the nearest place is the corner *from*, and nothing more is asked;
   - a is at most 0: it may be the corner *from*; at least l: the corner *to*. The first such corner waits for the edges
     that follow. At a second one the nearer of the two in the frame's coordinates, by the squared distance, is the
     place; the first when they are equal;
   - else it is *from* + e a, on this edge, and nothing more is asked.
   After three edges the corner that waits is the place, or, when the point is outside of none, the point itself (the
   *inside*).
4. A place (x, y) of the frame stands in space at (X x + Y y) + corner 1; a corner where the file has it. The distance
   is the length of p less that place.

*Without an inside* (step 1): the edges, in the same order and direction, each in space: with e the direction and l the
length of *to* - *from* and a = e . (p - *from*), the corner *from* when l is not above 0 or a at most 0, the corner *to*
when a is at least l, else *from* + e a. The least squared distance counts, the first of equal ones.

(So WB-11: for corners 1 and 2 at one place X is 0, and Y runs from there to corner 3. No edge has the point outside when its
second coordinate is at least 0: the inside is the half-line, however far.)

### 5.2 The shares of the corners

- Inside, at the place q: the length of the cross product of (2 - q) and (3 - q) for corner 1, of (1 - q) and (3 - q)
  for 2, of (1 - q) and (2 - q) for 3, each divided by their sum. (On WB-11's half-line, 1/2, 1/2 and 0, but for
  rounding; no numbers where all three are 0, as at corner 3.)
- On an edge: with e the direction and l the length of *to* - *from* in space, *to* has e . (q - *from*) / l and *from* 1
  less that.
- At a corner: 1. A share below 0 is 0.

### 5.3 Which triangles are asked, and in which order

A triangle's distance is its own (§5.1), but it is asked only from a **cell** that comes near enough. That decides which
of two equally near triangles counts, and whether a half-line (WB-11) or a half-plane (WB-25) is met at all, since these
reach far out of the cells their triangle stands in.

*The cells.* The first one is the box of all vertices that a triangle uses. A cell is divided at the middle of each axis,
(low + high) times 0.5, into eight. A triangle stands in every cell that its own box (the least and greatest coordinates of
its corners) reaches: in the lower half of an axis unless its least coordinate is above the middle, in the upper half unless
its greatest one is below it; so a triangle that touches the middle is in both. (Its box begins with its first corner: a
coordinate that is no number there stays, and reaches both halves; at another corner it is passed over.)

A cell with fewer than 50 triangles stays whole. Else its triangles are counted in the order of their numbers, and at
50, 100, 150, ... the count so far decides: a triangle *takes* 2 halves of an axis when its least coordinate is below
the middle and its greatest one is not, else 1, and 1 to 8 parts of the cell by the product over the axes. The cell is
divided as soon as, at one of these counts n, not every one of the n triangles takes 8 parts and all together take
fewer than 3 n. Its parts are looked at in the same way. (WB-19: around a place that many triangles share the cells
get smaller until the middle of an axis is one of its ends; the division then leaves a cell as it was, with the same
triangles, and goes on without end. A triangle that is nothing but that place takes 1 part, one that only touches it
up to 8: so 50 of the first kind do it, or 45 with 5 of the second, but not 30 with 20.)

*The search.* A cell's distance is the length of the vector whose coordinates are, by axis, low - p below the cell, high - p
above it, 0 within. The best distance begins at the limit of the command, or at none. The cells wait in a heap, first
the whole box; the nearest is taken out:

- it is passed over unless its distance is below the best one (without a limit and before the first triangle, always
  taken);
- a divided one gives those of its eight parts whose distances are below the best one to the heap: the lower half of the
  first axis before the upper one, within these the second axis's, then the third's;
- the triangles of a whole one that this search has not asked yet are asked in the order of their numbers, and one that is
  nearer than the best (not equally near) is the best from then on. Without a limit the first one asked is the best
  whatever its distance; when that is no number, no other one is nearer, and the search ends without an answer.

*Equally near cells*, as those a point lies in, come in the order of a binary heap: a cell that is added stands at the
end, at place n (from 0), and changes places with the one at (n - 1) / 2, rounded down, as long as it is nearer than
that one. When the first is taken, the last one takes its place and goes down: at place n it changes places with the
nearer of those at 2 n + 1 and 2 n + 2 (the former when they are equal), as long as that one is nearer than itself.
