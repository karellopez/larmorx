# `wb_command -volume-to-surface-mapping` (Connectome Workbench 2.2.1): behaviour spec

Status: complete. Written by the replica's author (track W, relay 3) as the spec writer. The command line, the
files, volumes with their values (§9.1, §9.2) and the messages are `specs/wb-command.md`'s; this file has what the
command adds.

`-volume-to-surface-mapping <volume> <surface> <metric-out>`, one method:
`-trilinear` | `-enclosing` | `-cubic` |
`-ribbon-constrained <inner-surf> <outer-surf> [-volume-roi <roi-volume> [-weighted]] [-dilate-missing <dist>
[-nearest]] [-voxel-subdiv <subdiv-num>] [-thin-columns] [-gaussian <scale>] [-interpolate <method>]
[-bad-vertices-out <roi-out>] [-output-weights <vertex> <weights-out>] [-output-weights-text <text-out>]` |
`-myelin-style <ribbon-roi> <thickness> <sigma> [-legacy-bug]`,
and `[-subvol-select <subvol>]`.

fMRIPrep maps every functional series this way, once a hemisphere: `-ribbon-constrained <white> <pial>`, *surface*
the midthickness, `-volume-roi` with the voxels it trusts.

## 1. What is refused, in this order

After every file is read:

1. `-subvol-select`: no such map: `invalid column specified`.
2. Two methods: `more than one mapping method specified`; none: `no mapping method specified`.
3. Of `-ribbon-constrained`: a distance below 0 or NaN: `dilate distance must not be negative or NaN`;
   *subdiv-num* (its lower 32 bits) below 1: `invalid number of subdivisions specified`; *scale* not above 0:
   `gaussian scale must be positive`; `-interpolate` other than `CUBIC`, `TRILINEAR`, `ENCLOSING_VOXEL`:
   `unrecognized volume interpolation method`; with either `-output-weights` option: `-output-weights options are
   incompatible with -interpolate`; *surface* and *outer-surf*, or *inner-surf*, not of one mesh (the same triangles,
   or as many triangles and the same neighbours for every vertex): `all surfaces must have vertex correspondence`;
   the region on another grid: `roi volume is not in the same volume space as input volume`; a vertex that is not
   there: `invalid vertex for voxel weights output`.
4. Of `-myelin-style`: the region's grid, as above. **WB-24**: *thickness* with another number of vertices is not
   noticed, and missing values are read from the memory behind them. Corrected: `thickness metric has a different
   number of vertices than the surface`.

## 2. The columns

A column for each map and component, the components of a map together, or for the chosen map alone. *metric-out* has
*surface*'s structure. A column's name is the map's, then ` component <c>` (from 0) when voxels have several, then
` trilinear`, ` enclosing voxel`, ` cubic`, ` ribbon constrained`, ` myelin style`; nothing with `-interpolate`. So a
map without a name gives a name that begins with a blank, and with `-interpolate` an empty `Name`.

## 3. `-trilinear`, `-enclosing`, `-cubic`

The value at each vertex (`wb-command.md` §9.2).

## 4. `-ribbon-constrained`

### 4.1 A vertex's polyhedron

The solid between the triangles around the vertex on *inner-surf* and the same ones on *outer-surf*: the two caps, and
a side face over each edge opposite the vertex. A side face has four corners that lie in no plane; the two ways to
cut it into two triangles are both looked at, and a point between them counts half, as soon as one side face has it
between its cuts and whatever the other faces say.

`-thin-columns`: each triangle gives the vertex only the quarter next to it: the corners are the vertex, the
midpoints of its two edges and the triangle's centroid, so the polyhedra of neighbours share faces and do not overlap.

Whether a point is inside: the number of faces that a ray from the point upwards (+z) crosses is odd. A face counts
when the point lies below its plane and inside its outline seen along z; a vertical face never counts; a vertex or
edge exactly on the ray counts by "less than" against "not less than", so that a point on the border of two faces
belongs to one. (A vertex of a mesh's border has an open polyhedron, for which the same count is taken.)

**The test bit for bit** (a model that gives Workbench's counts: `validation/investigations/workbench/bits.py
ribbon`). Everything is `float`, sums are added from left to right.

- *The triangles*, by their corners in this order, which decides between equal pivots below. For each triangle of the
  vertex, turned so that it begins at the vertex p, with a and b its next corners; ' marks the outer surface: the caps
  (p, b, a) and (p', a', b'); the side face a, b, b', a', cut one way into (a, b, b') and (a, b', a'), the other way
  into (a, b, a') and (b, b', a'). With `-thin-columns`, h = (p + a) / 2, k = (b + p) / 2 and the centre m = (u + v +
  w) / 3 with u, v, w the corners as the file has them: the caps (p, k, m), (p, m, h), (p', h', m'), (p', m', k'), and
  two side faces: h, m, m', h' and m, k, k', m', each cut as above.
- *The plane* z = A x + B y + C of a triangle: the three equations A x + B y + C = z, one a corner, are solved by
  elimination over the whole system. Column by column (x, y, 1, and z where one of these has no pivot): among the rows
  without a pivot yet, the element of the largest size, the first of equal ones, is the pivot; its row changes places
  with the first of the rows without one. A column whose elements there are all 0 is passed over. The row is divided
  by the pivot; then from every other row, those with a pivot too, this row times the row's element in the column is
  subtracted, element by element. A, B and C are the last elements of the first, second and third row. When their sum
  is no finite number the triangle is never hit.
- *A point (x, y, z) is under a triangle* when z is not at or above x A + y B + C, and an odd number of its edges pass
  above it in y. An edge does when one of its ends has a first coordinate below x and the other has not, and (y1 - y2)
  / (x1 - x2) * (x - x2) + y2 is above y, with 1 the end of the lower x and 2 the other one.
- *A point of the solid*: when for any side face the numbers of triangles it is under differ, by being even or odd,
  between the two cuts, it is half inside, whatever the other faces are. Else it is inside when the triangles of the
  caps and of one cut of each side face that it is under are odd in number.
- *The points of a voxel* (i, j, k): s1, s2, s3 are the matrix's three columns, each divided by n. The voxel's corner
  is the matrix's place of (i - 1/2, j - 1/2, k - 1/2), each coordinate the three products and the offset added from
  left to right; to it is added (s1 / 2 + s2 / 2) + s3 / 2. The point (a, b, c), each from 0 to n - 1, is ((corner +
  s1 a) + s2 b) + s3 c.
- *The box of voxels* (§4.2): the vertices' indices are the products of the inverse matrix (`wb-command.md` §9) and
  the place, added from left to right with the offset last; the first voxel is the least one - 0.5 rounded up, the
  last one the greatest + 0.5 rounded down.

### 4.2 The weights

The box of voxels looked at for a vertex: from the least to the greatest index, along each axis, of the vertex and its
neighbours on both surfaces, half a voxel wider, inside the volume (it begins with the vertex's own inner place, so a place
that is no number at a neighbour is passed over). **WB-23**: an index beyond a 32-bit integer makes
the box empty; corrected: the box ends where the volume does.

Each voxel of the box (with `-volume-roi`, only one whose value in the region's first map is above 0) is asked at
n x n x n evenly spread points, the middles of its n x n x n parts (n: `-voxel-subdiv`, 3 without it). Its weight is
the number of points inside, a half one as a half, over n^3.

- `-weighted`: times the region's value.
- `-gaussian <scale>`: times expf(-(x x) / 2), x = d / s (`float`), s the vertex's thickness (the distance between its places on the two
  surfaces) times *scale*, d the distance of the voxel's centre to *surface*: exact up to 3 times the largest s,
  farther ones as `specs/wb-create-signed-distance-volume.md` approximates them (exact limit 3 times the largest s,
  approximate limit 20 mm, 3 times the largest s for the rest). At a vertex whose own s is 0 every voxel away from the
  surface counts 0, and one whose middle lies on it NaN, and so the vertex. When the largest s is 0: `exact limit must
  be positive`.

### 4.3 The values

The weighted mean of the voxels with a point inside, added up in their order in `float` (so values near the largest
one give an infinite sum), and divided by the sum of the weights; one whose weight the region or the bell made 0 stays
among them, in the tables of §4.4 too, so an infinite value there still spoils the mean. A vertex whose weights add up
to 0 has no data: its value is 0, and 1 in `-bad-vertices-out` (a metric of one column without a name, *surface*'s
structure; 0 elsewhere).

`-interpolate <method>`: instead, the mean over the *points* inside the polyhedron, each with weight 2 (1 between the
two cuts of a side face), of the volume's value at the point (§9.2 of the frame). `-weighted`: times the region's value
at the point, trilinear, or the enclosing voxel's with `ENCLOSING_VOXEL`; `-gaussian`: times the same bell with the
distance of the point itself. The products in `float`, both sums in `double`. A vertex whose weights do not add up to more than 0 has no data. The region without
`-weighted` still chooses whole voxels.

`-dilate-missing <dist>`: then every column goes through `-metric-dilate` (`specs/wb-metric-dilate.md`) on *surface*
with the vertices without data as the bad ones, exponent 6, or `-nearest`. *metric-out* then has a palette for each
column (all settings at their defaults).

### 4.4 The weights as files

- `-output-weights`: a volume on *volume*'s grid (one map, `wb-command.md` §9.3) with the vertex's weights, 0 elsewhere.
- `-output-weights-text`: a line for each vertex: its number, the count of its voxels, and for each voxel its three
  indices and its weight (6 significant digits, C's `%g`), all separated by a comma and a blank; the voxels by their first,
  then second, then third index. Written after everything is computed and before the other outputs; `failed to open
  output textfile '<x>'`.

## 5. `-myelin-style`

For each vertex the voxels of *ribbon-roi*'s first map above 0 whose centre is, from the vertex, less than half the
thickness along the vertex's normal and less than the thickness across it. The normal is the sum of the unit normals
of the vertex's triangles, brought to length 1 (the distance across it is the length of a cross product). Weights: expf(r² (-1 / (2 sigma²))), r the distance to the vertex,
divided by their sum (`double`, then rounded); the value is the weighted sum (products in `float`, their sum in `double`), 0 without a voxel. *sigma* 0 gives NaN. The voxels' places come
from *ribbon-roi*'s own header, which may differ from *volume*'s by a thousandth. A thickness or a normal that is no
number (the vertex of a triangle with such a corner) lets no voxel in. The box of indices that is looked at reaches,
along each axis, sqrt(5) / 2 times the thickness from the vertex's index (times the voxels in a millimetre at right
angles to the other two axes), and ends as in §4.2, WB-23 included. At a vertex without a triangle the normal is 0,
and every voxel of the box counts.

`-legacy-bug`: without the condition across the normal; the voxels are instead those of the smallest box of indices
that holds a ball of the thickness's radius around the vertex.

## 6. Judging a clean room

Decided 2026-12-24 (`specs/wb-command.md` §10), on the suite's lines and three functional series: `-enclosing` the
same; `-trilinear`, `-cubic` and `-myelin-style` within 1e-5 of the column's range; `-ribbon-constrained` within 1e-4
of it; the same vertices without data. In the files of §4.4 the same voxels and weights (to their six digits). Ties: a
point of a voxel that stands on a face of the polyhedron may fall either way (within 1e-5 mm; or in the face's plane
and, seen from above, in its outline, both within half a last place of single precision, 2^-24 times the numbers that
the point's coordinates are added up from: so also a point above or below a face that is vertical, or that has no
area, but for rounding, as those of `-thin-columns` often are where vertices stand at whole numbers; and at a vertex of a
mesh's border a point as exactly under an edge where its solid is open, or a voxel that the box of §4.2 reaches as
exactly, since an open solid counts points below it). A weight is then one of those that these
points can give, from none to all of them by halves, and the value one of the means that such weights give; a place
exactly at the end of the volume (0.01 voxels beyond the outermost centre) has a value or 0; for `-myelin-style` a
voxel exactly at one of the two limits; after `-dilate-missing` those of `-metric-dilate`. At most 1 vertex, and 1
voxel in a table of weights, in 1,000. The replica gives Workbench's files byte for byte, whatever the number of
threads.

Speed (first estimates, busy machine; 123,004 vertices, 240 volumes of 50 x 54 x 39 voxels): fMRIPrep's call: Workbench
21.4 s on one thread, 10.8 s on eight; most of it is the polyhedra (12 s on one thread, asked point by point), then
reading the volume and compressing the metric. What a fast one can use: points above each other meet the same faces;
the weights serve every map; maps are independent.
