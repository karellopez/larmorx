# `wb_command -create-signed-distance-volume` (Connectome Workbench 2.2.1): behaviour spec

Status: complete. Written by the replica's author (track W, relay 2) as the spec writer. The command
line, the files (volumes in its §9) and the messages are `specs/wb-command.md`'s; this file has what the
command adds.

`-create-signed-distance-volume <surface> <refspace> <outvol> [-roi-out <roi-vol>] [-fill-value <value>]
[-exact-limit <dist>] [-approx-limit <dist>] [-approx-neighborhood <num>] [-winding <method>]`

How far the middle of each voxel is from a surface, in millimetres, negative inside it. fMRIPrep makes
one from the white and one from the pial surface of each hemisphere, in the T1w's grid, with the default
options; the cortical ribbon is where the two signs differ.

## 1. The arguments

- `<refspace>` is a text for the parser: a NIfTI volume whose header alone is read, after the surface.
  Its first three dimensions (1 for those it does not have) and its matrix (`specs/wb-command.md` §9)
  are the output's.
- Defaults: fill 0, exact 5, approximate 20, neighbourhood 2, `EVEN_ODD`. The distances and the fill
  value are taken as `float`, the neighbourhood as the lower 32 bits of the number.
- After the volume's header, in this order: a method that is none of `EVEN_ODD`, `NEGATIVE`,
  `NONZERO`, `NORMALS`: `unrecognized winding method`; an exact limit of 0 or below: `exact limit must
  be positive`; a neighbourhood below 1: `approximate neighborhood must be at least 1`.
- An approximate limit below the exact one only turns the approximation off.
- A volume that does not fit into memory: `std::bad_alloc` and a longer text about memory (not compared).

## 2. The exact distance

The distance of a point to the surface is the one to the nearest point of any triangle. Its sign:

- `EVEN_ODD`: a ray goes up (+z) from the point. Inside when it crosses an odd number of triangles.
- `NEGATIVE`, `NONZERO`: a triangle whose normal looks up counts -1, one whose normal looks down +1
  (vertices in counter-clockwise order seen from outside: a normal out of the surface; a point inside a
  closed surface sums to -1). Inside when the sum is negative, or not 0. A vertical triangle does not
  count. A ray through an edge or a vertex counts as beside it on one side, the same for all triangles
  that share it: by x, "less than" and "not less than", then by the height of the edge there. Bit for bit: the normal is
  the cross product of (3 - 2) and (1 - 2) divided by its length, the two differences in `float`, all else in `double`,
  then `float`. The ray from p crosses the triangle when the normal's z is not 0, (normal . (1 - p)) / that z is above 0
  (`float`, the product added from left to right), and p is in the outline, by the edges' test of
  `specs/wb-volume-to-surface-mapping.md` §4.1. A triangle is asked once, and only from a cell of the search
  (`specs/wb-surface-sphere-project-unproject.md` §5.3) that the ray meets: with x and y within its borders or on them
  and its upper z not below the point's. (Which matters only where rounding says "crossed" for a triangle that is
  elsewhere. For a z of 2^24 or more, (z + 1) - z in `float` is 0, and a cell must hold z too.)
- `NORMALS`: the sign of the vector from the nearest point to the point along the nearest triangle's normal; on an
  edge, along the sum of the normals of its two triangles (of the first two, where it has more). At a vertex: of its
  triangles, the one whose normal is most nearly parallel to the line from the triangle's centre to the point gives
  the sign (the first of its triangles that has an area counts until one is more nearly parallel, even when its own
  product is no number); then the triangle that this line crosses first, coming from the point, replaces it. Bit for bit (`float`): the line goes from the
  point p to the centre (the three corners added, by 3), its direction a unit vector; a triangle is met at N . (corner 1 - p) / N . direction,
  N its normal as above; that triangle itself competes too, only distances strictly below the line's length count, of equal ones the first
  asked. Whether the place lies in the outline is seen along the axis in which the direction is largest (at equal sizes the later one), by the
  edges' test of `specs/wb-volume-to-surface-mapping.md` §4.1 with the two other axes in this order: x's y, z; y's x, z; z's y, x when |x| is above |y|, else x, y. (A
  triangle that this axis lies in is met by rounding or never.) A product
  that is no number, or 0, there says inside; on a face or an edge it says outside, and so does the half-line of
  WB-11, whose triangle has no normal. Whether the nearest point is a corner, on an edge or inside is what the search found
  (`specs/wb-surface-sphere-project-unproject.md` §5.1), not what its shares say: a point 1e-7 mm along an edge is on the edge, though its share rounds to 0.

A distance counts when it is below the limit in use (not equal). A triangle with a coordinate that is no number has none
and is never the nearest. Which triangles are asked, and so whether a half-line (WB-11) or a half-plane (WB-25) is met:
`specs/wb-surface-sphere-project-unproject.md` §5.3, with the limit as the best distance to begin with.

**Which voxels.** Two ways, by cost: with *b* = exact limit + the smallest voxel spacing, the first when
2.9 times the number of voxels is above (number of vertices) times b³ over the product of the voxel's
three heights:

1. Every voxel within *b* of a vertex, with the larger of the two limits; so exact distances beyond the
   exact limit are kept where they are known. Then, from each voxel within the exact limit, its six
   neighbours that were not looked at, and so on outwards: one voxel past the exact limit is still exact.
2. Every voxel, with the exact limit; only those that get a distance count as looked at below. (A voxel is asked for only when some vertex is
   nearer than the root of limit² + l² / 3, l the surface's longest triangle side: no true triangle is missed by that, WB-11's half-line can be. Not in the first way.)

The voxels looked at form a *list*, which §3 goes through: in the first way those within *b* of a vertex, by the third
index, then the second, then the first, and behind them the further ones that got an exact distance, in the order they
were found in (from the first voxel of the list on; the neighbours by the first index up, down, the second up, down,
the third up, down); in the second way those with an exact distance, by their indices as above. With an approximate
limit of at least *b*, as by default, every voxel of the list has an exact distance, and its order does not matter.

fMRIPrep's calls go the first way. A clean room may compute more voxels exactly than Workbench only where
that keeps it within §5.

**WB-11** (`specs/wb-surface-sphere-project-unproject.md`): a triangle whose first two vertices are at one
place is taken for a half-line. Corrected: its edges. **WB-25** (the same file): a triangle whose three corners
lie on one line may be taken for a half-plane. Corrected: its edges.

**WB-14**: with `NORMALS`, at a vertex all of whose triangles have no area, the line still goes, to the point (0, 0, 0), a centre that
was never set: a triangle that it meets gives the sign, and without one the distance is 0. Corrected: positive in place of 0.

**WB-15**: with `NORMALS`, on an edge that has one triangle (the border of an open surface) Workbench
uses memory it never wrote: it crashes or takes some other normal. The one triangle's normal alone is
used, with the notice, in both modes.

**WB-19**: a surface with 50 or more triangles at one place crashes. It gets its answer, with the
notice, in both modes.

## 3. The approximate distance

Only when the approximate limit is above the exact one. The steps: from a voxel to every other one within
the cube of the neighbourhood, but only the shortest in each direction ((1,1,0), not (2,2,0)), each with
its length in millimetres.

Outwards first:

1. Every voxel of the list, in its order, that has a value (an exact one, positive or negative, or one that a voxel
   before it offered it in this pass) offers its value plus a step to each voxel around it that has no exact distance.
   A voxel takes an offer when the sum's size does not exceed the approximate limit and it is less than what the voxel
   has from this pass. When its own value is positive and a neighbour (by a face) was not looked at, the voxel also
   stands on the way, at its turn, with the value it has then.
2. The way goes on from the voxel on it with the least value: that value is final, and the voxel offers it plus a step
   to every voxel around that is neither exact nor final. A step no longer than 1.01 times the longest of the three
   voxel steps also puts the voxel it leads to on the way, with the least value offered to it by then, even when this
   very step's offer was not the least. A voxel put there by a step moves up when it is offered less; one that stands
   there from the list keeps the value of its turn (what it is offered later is its result, but it offers on what it
   had), unless a short step puts it there a second time.

The way's queue is the heap of `specs/wb-surface-sphere-project-unproject.md` §5.3 with its moves: it decides, as many voxels wait
with equal values; "moves up" is from where it stands. A step's length is worked out in `float` from the matrix.

Then inwards, the same with every value's sign turned (so from the negative exact values, with the greatest sum), over
voxels that the way outwards did not make final; what the first pass offered them does not count. A voxel of the list that
the way outwards made final, without an exact distance, offers nothing now; it still counts as "not looked at" where it
was not.

Voxels that no way passes through have the fill value. **WB-40**: Workbench leaves in them what a step offered them
last, in either pass: a voxel some way outside keeps an exact distance of the surface's other side less a long step, a
number of either sign that means nothing (the program itself counts these voxels as not computed: 0 in `-roi-out`).
None where the approximate limit is far above the exact one, as by default with voxels up to 2 mm; one voxel in six of
a volume when the two are close (a ball of 10 mm in voxels of 1 mm, limits 1 and 3). Corrected: the fill value. The
notice gives the number of voxels. `-volume-to-surface-mapping -gaussian` takes its distances from here, with the fill
value it names.

## 4. The outputs

`<outvol>`: one map, type Anatomy. `<roi-vol>`: 1 where the value is final (exact, or passed through by a
way), else 0. Written in the order of the command line.

## 5. Judging a clean room

Decided 2026-12-24 (`specs/wb-command.md` §10): every voxel within 1e-3 mm of Workbench's value, exact and approximate
ones alike, so its sign may differ only within 1e-3 mm of the surface; the region of `-roi-out` the same; in a volume
of whole numbers a value may fall on the next one. With `NORMALS` a sign is a tie where two places of the surface are
equally near, or at a vertex two triangles equally parallel. On the suite's lines and on three recorded heads, both
hemispheres, with a conformed grid, a 0.9 mm one and an oblique one. The ribbon that fMRIPrep makes of the two
volumes: the same voxels, but for those whose middle lies on a surface (within 1e-5 mm). The replica gives Workbench's
values bit for bit, whatever its number of threads: Workbench's own spread is 0.

Speed (first estimates, busy machine, 123,004 vertices, 160 x 192 x 192 voxels, default options):
Workbench 28.7 s on one thread and 8.8 s on four; with 256 x 256 x 256 voxels 48.9, 16.8 and, on eight,
10.7 s. Nearly all of it is §2, voxel by voxel; neighbouring
voxels have the same or a neighbouring nearest triangle, and a ray along a volume's own axis crosses the
same triangles for its whole column. §3 is serial.
