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

The distance of two vertices is the shortest way over steps of two kinds: along an edge (its length), and across an edge
from one of the two vertices opposite it to the other, straight over its two triangles laid into one plane, when that
line crosses the edge between its ends. An edge of more than two triangles counts for the first two.
**WB-26**: when the first of the two vertices lies on the edge's own line (its triangle has no height), Workbench counts only the
part of that step that runs along the edge, so the vertex across seems nearer than it is. Corrected: the whole step. The notice
gives the number of vertices whose value changes.

`-corrected-areas` (areas averaged over the subjects of a group surface): each step's length times (sqrt(A1) + sqrt(A2)) /
(sqrt(a1) + sqrt(a2)), A the given areas of its two ends, a the surface's own (a third of each triangle around).

## 4. The new value of a bad vertex

The *nearest* good vertex at most *distance* away, else the nearest of the good ones that an edge joins to it: "no matter how
small *distance* is". Without one the value is 0. d is its distance.

- `-nearest`: its value. (Of two equally near ones, which is taken depends on Workbench's order of search.)
- otherwise a **weighted mean** of the good vertices within a reach r, each weighted by its area / (d_i / d)^e, with d_i /
  d at least 0.9 (all vertices at distance 0 count alike when d is 0), e `-exponent` (6 without it) and the area from
  `-corrected-areas` or the surface. The reach, with m the mean length of the surface's edges and R = 49^(1 / (e - 2)):
  the smaller of max(R, 1.1) d and L = max(2 *distance*, 2 m), but at least 1.5 m; L itself when e is not above 2 or R is
  100 or more. A sum of weights of 0 gives 0.
  `-legacy-cutoff`: the reach is d times 10^(1 / e), kept between 1.1 and 1.5; 1.5 when that is below 1 or above 1.5.
- `-linear`: among the good vertices at most *distance* away that no good one hides, the two with the steepest slope |a -
  b| / (d_a + d_b), and the value on the straight line between them: a + (b - a) d_a / (d_a + d_b). Fewer than two: the
  nearest one's value. A vertex is hidden when the way to it over edges that keeps closest to the straight line in space
  passes a good vertex. (That way is the shortest one when each step costs its length times 1 + (f1 + f2) / (2 m), f the
  distances of its two ends from the line.)

With `-bad-vertex-roi` and not `-match-maps` the same vertices and weights serve every column.

## 5. The output

*surface*'s structure; each column (or the chosen one) with *metric*'s name and palette. Good vertices keep their values.

## 6. Judging a clean room

Decided 2026-12-24 (`specs/wb-command.md` §10): values within 1e-4 of the column's range, but for ties: two vertices equally near, a vertex exactly as far as
*distance* or the reach, two slopes equally steep (a value counts when some pair of good vertices within *distance* gives it
with the slope of Workbench's pair). At most 1 vertex in 1,000 on real surfaces. The replica gives Workbench's files byte for
byte, whatever the number of threads.

Speed (first estimates, busy machine; 123,004 vertices, 240 columns): fMRIPrep's call: Workbench 142 s on one thread, 26 s
on eight, because it searches anew for every column; columns with zeros at the same places need one search.
