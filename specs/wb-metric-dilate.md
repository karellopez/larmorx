# `wb_command -metric-dilate` (Connectome Workbench 2.2.1): behaviour spec

Status: complete. Written by the replica's author (track W, relay 3) as the spec writer. The command line, the files
and the messages are `specs/wb-command.md`'s; this file has what the command adds.

`-metric-dilate <metric> <surface> <distance> <metric-out> [-bad-vertex-roi <roi-metric> [-match-maps]]
[-data-roi <roi-metric>] [-column <column>] [-nearest] [-linear] [-exponent <exponent>]
[-corrected-areas <area-metric>] [-legacy-cutoff]`

*Bad* vertices get new values from the *good* ones near them along the surface. fMRIPrep: `-metric-dilate <series>
<midthickness> 10 <out> -nearest`, after `-volume-to-surface-mapping`.

## 1. What is refused, in this order

After every file is read: `invalid column specified`; `-nearest and -linear may not be specified together`; numbers of
vertices that differ from *surface*'s: `surface and metric number of vertices do not match`, `bad vertex roi number of
vertices does not match`, then **WB-22**: `-match-maps` with another number of maps than *metric*'s is not noticed, and a
map that is not there is read from memory (corrected: `match bad vertex maps was specified, but the number of maps in the
bad vertex roi file doesn't match the number of maps in the data`), `data roi number of vertices does not match`,
`corrected areas metric number of vertices does not match`; `distance cannot be negative` (NaN passes, and reaches the
neighbours alone).

## 2. Which vertices

- *bad*: those whose value in the column is 0; with `-bad-vertex-roi`, those above 0 in the region's first map, or with
  `-match-maps` in its map of the column's number. **WB-21**: with `-match-maps` and without `-column` Workbench takes a
  map number -1 and crashes; corrected.
- *good*: not bad and, with `-data-roi`, above 0 in that metric's first column. A vertex of value 0 outside the data
  region is bad all the same (the help says otherwise).

Values that are no numbers are good values, and spread.

## 3. Ways along the surface

The distance of two vertices is the shortest way over steps of two kinds: along an edge (its length), and across an
edge from one of the two vertices opposite it to the other, straight over its two triangles laid into one plane, when
that line crosses the edge between its ends. A way may pass any vertex, good, bad or neither. An edge of more than two
triangles counts for the first two.

The step across an edge bit for bit (`float`, sums from left to right, "direction" and "length" as in
`specs/wb-surface-sphere-project-unproject.md` §5): a and b the edge's ends, a with the lower number, p the vertex
opposite in the edge's first triangle, q in the second. With e the direction and l the length of b - a, the foot of q
is f = a + e (e . (q - a)), and its height H the length of f - q. With c = a - p, u is the direction and h the length
of c - e (e . c). The step is w = (f + u H) - p, and it crosses the edge at s = (w h / (h + H) - c) . e. There is none
when s is at most 0 or at least l; else its length is w's.

**WB-26**: when p lies on the edge's own line, u is no direction towards the edge: 0 when h comes out as exactly 0, so
that only the part of the step that runs along the edge counts and q seems nearer than it is, else whatever rounding
left. Corrected: the whole step, from p's place on the edge to q (none when that place is not between the ends). The
notice gives the number of vertices whose value changes.

`-corrected-areas` (areas averaged over the subjects of a group surface): each step's length times (sqrt(A1) + sqrt(A2)) /
(sqrt(a1) + sqrt(a2)) (one factor, worked out first), A the given areas of its two ends, a the surface's own (a third of each triangle around).

*Steps without a length*: at a vertex whose place is no number, or whose given area is below 0 or no number. No way within
a limit goes over one. Areas of 0 at both ends make steps of length 0; where the surface's own areas are 0, infinite ones
or none.

## 4. The new value of a bad vertex

The *nearest* good vertex at most *distance* away, else the nearest of the good ones that an edge joins to it: "no
matter how small *distance* is" (by their distance along the surface, which may be less than the edge). Without one
the value is 0. d is its distance.

Among those neighbours the first one counts until another has a distance below its own; so when the first one's step
has no length, it stays, and d is no number. *The order of a vertex's neighbours*: those with a lower number,
ascending; then the others as its triangles name them, in the order of the triangles, each from the vertex on (its
next corner, then the last one).

**`-nearest`**: its value. (Of two equally near ones, which is taken depends on Workbench's order of search.)

**Without `-nearest` and `-linear`**, a weighted mean of the good vertices within a reach r:

- each weighs its area / powf(max(d_i / d, 0.9), e) (`float`; d always the way along the surface, also for a single neighbour), so d_i / d at least 0.9 (all vertices at distance 0 count alike when d is 0, and all
  whatever their distance when d is no number), e `-exponent` (6 without it) and the area from `-corrected-areas` or
  the surface, taken as it is (0, below 0 or no number too);
- the reach, with m the mean length of the surface's edges and R = 49^(1 / (e - 2)): the smaller of max(R, 1.1) d and
  L = max(2 *distance*, 2 m), but at least 1.5 m; L itself when e is not above 2 or R is 100 or more;
- m is the mean over the edges whose length is a finite number, always without corrected areas. When *distance* is no
  number the reach has no upper end L, and where it would be L itself nothing is within it. When d is no number nothing
  is within the reach either, unless it is L;
- `-legacy-cutoff`: the reach is d times 10^(1 / e), kept between 1.1 and 1.5; 1.5 when that is below 1 or above 1.5;
- weights that add up to 0, or none: 0;
- the weights, their sum and each product of a value and a weight are `float`, so a product may become infinite (values from
  about 1e37 on); the products are added in `double` when one region of bad vertices serves every column, else in
  `float`. Infinite values, and weights that are no numbers, spread as in any sum.

**`-linear`**: among the good vertices at most *distance* away that no good one hides, the two with the steepest slope
|a - b| / (d_a + d_b), and the value on the straight line between them, a + (b - a) d_a / (d_a + d_b). Fewer than two:
the nearest one's value.

- A vertex is *hidden* when the way to it over edges that keeps closest to the straight line in space passes a good
  vertex. That way is the shortest one when each step costs its length times 1 + (f1 + f2) / (2 m), f the distances of
  its two ends from the nearest place of the straight line between the two vertices, and m here the mean of all edges'
  corrected lengths. The search takes the vertex with the least cost plus its straight distance to the end (times the least ratio of
  a corrected length to its own, with areas); a step's cost is added as (cost + length) + length (0.5 / m) (f1 + f2), `float`; the queue is
  the heap of `specs/wb-surface-sphere-project-unproject.md` §5.3. (Two ways of exactly the same cost may still be taken the other way round: 10 of 187,336 pairs.)
- The vertices stand in the order of their distance, equally far ones in the heap's order (a vertex's steps by its edges first, then those across edges in the
  order of the edges' lower ends), and a pair goes from the nearer one, a, to the farther one, b. The first
  pair with the largest slope counts, so with infinite values the first pair whose slope is infinite. A slope that is
  no number (two infinite values of one sign; two equal values at distance 0) never counts; when no other is there, the
  nearest one's value.
- The value is worked out in `float` as a + ((b - a) d_a) / (d_a + d_b): no number when a is infinite or both
  distances are 0, infinite when b is, and where the product is beyond a `float`.
- **WB-27**: when a single edge of the surface has no length, m is no number, nor is any cost, and the way is what the
  search's bookkeeping leaves: a list that begins with the bad vertex; its head is taken (the other vertex: done), the
  last one of the list takes the head's place, and the neighbours by an edge that were not reached before go to its end,
  in their order, each reached from the one taken. So a broken vertex anywhere decides which vertices are hidden
  everywhere. Corrected: m without such edges, and no way over them. The notice gives the number of vertices whose
  value changes. (An infinite length only makes the second factor 1.)

With `-bad-vertex-roi` and not `-match-maps` the same vertices and weights serve every column.

## 5. The output

*surface*'s structure; each column (or the chosen one) with *metric*'s name and palette. Good vertices keep their values.

## 6. Judging a clean room

Decided 2026-12-24 (`specs/wb-command.md` §10): values within 1e-4 of the column's range, but for ties: two vertices
equally near, a vertex exactly as far as *distance* or the reach, two slopes equally steep, and with `-linear` two
ways to a vertex that cost the same within 1e-5 mm, one past a good vertex and one not, so that it is hidden or not:
the value is then that of a pair that is the steepest with some of these vertices and all that are there for certain.
With a large exponent also what the last places of the distances' ratios do (8 units of 2^-24). At most 1 vertex in
1,000 on real surfaces. With `reproduce`, WB-27's answers are Workbench's own: exact. The replica gives Workbench's
files byte for byte, whatever the number of threads.

Speed (first estimates, busy machine; 123,004 vertices, 240 columns): fMRIPrep's call: Workbench 142 s on one thread, 26 s
on eight, because it searches anew for every column; columns with zeros at the same places need one search.
