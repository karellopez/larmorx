# `mris_remesh` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.4-32: the command line, the remeshing, what it prints and writes, every message, the exit
statuses, the defects with their switches and the validation plan, §13). Written by the replica's author (track C, relay
71) as the spec writer: behaviour, maths, conventions and messages, for the clean room, which works from this file, the
library modules' specs and black-box runs of the official program only:

- `specs/freesurfer-argparse.md`: the command-line parser (its help, its messages, the statuses 0, 1 and 2, numbers);
- `specs/freesurfer-surfio.md`: the surface read (§85), the faces attached and the neighbour lists (§87), the metric
  properties (§38 to §45, §94 to §97), the edges, corners, their metrics and the quality summary (§115, §116), the
  removal of self-intersections (§154.6), the surface written by its name (§82), the original coordinates (§16);
- `specs/freesurfer-core.md`: the error lines (`error: <text>`, status 1).

Conventions: as `specs/freesurfer-surfio.md` §1. Here everything the remesher computes is `double`, one rounding per
operation in the order written, no fused operations; a vector `u` times a number `s` is `(u0*s, u1*s, u2*s)`; `u - v`,
`u + v` componentwise; `u . v = u0*v0 + u1*v1 + u2*v2` (left to right); `u x v = (u1*v2 - u2*v1, u2*v0 - u0*v2, u0*v1 -
u1*v0)`; `|u| = sqrt(u0*u0 + u1*u1 + u2*u2)`. A number printed "as `%g`" is C's `%g` (six significant digits: C++'s
stream default). "Prints" is standard output (every line ends with a flush: what was printed before a crash is kept
unless the line says otherwise); "reports" is standard error. **(observed)** marks text taken from runs of the official
program.

recon-all runs it twice per subject (both streams): `mris_remesh --remesh --iters 3 --input <sd>/surf/lh.orig.premesh
--output <sd>/surf/lh.orig` and the same with `rh`.

## 1. The command line

FreeSurfer's argument parser (`specs/freesurfer-argparse.md`), configured in this order: the help (`-h`, `--help`), `-i`
`--input` (one string, required), `-o` `--output` (one string, required), `--remesh` (a flag), `--nvert` (one integer),
`--edge-len` (one float), `--desired-face-area` (one float), `--iters` (one integer). The parser's own behaviour holds:
`-h` prints the help (§12) and ends with status 0; `--version` or `--all-info` alone print and end with status 0; a
missing required argument prints the help and reports `missing required input '<name>'`, status 2; an unknown option, a
value that is not a number, a missing value: the parser's messages and statuses. The library's messages name the program
`no name` (it never sets its name).

## 2. The run

1. The input surface read (`MRISread`, surfio §85, with the tkregister conversion); none: `error: could not read input
   surface <name>`, status 1.
2. `iters = <n>` printed (`--iters`' value, else 5).
3. The input's metric properties computed (surfio §38).
4. The remesher built from the input (§3: its tables made; this may report the non-manifold line).
5. More than one of `--remesh`, `--nvert`, `--edge-len`, `--desired-face-area`: `error: must only specify one
   remeshing target`, status 1.
6. The target, first that applies:
   - `--nvert n`: prints `target vertices = <n>`; the remeshing to a vertex count (§9) with `iters`.
   - `--remesh`: prints `standard remeshing without target`; the remeshing to an edge length (§8) with no length given.
   - `--edge-len x`: prints `target edge length = <x as %g>`; §8 with the length `x` (the float widened).
   - `--desired-face-area x`: `A = (float)(input's total area / (float)face count)` (single precision), widened to
     double; `D = A / x`; `n = (int) round(vertex count * D)` (round half away from zero). Prints `target face area =
     <x as %g>`, `average source face area = <A as %g>`, `decimation level = <D as %g>`, `target vertices = <n>`; §9 with
     `n`. A count outside the `int` range (`x` 0, a negative zero, NaN, or too small): FS-1521 (§11).
   - none: `error: must specify target edge length, number of vertices, or face area`, status 1.
   `iters` reaches the remeshing as an unsigned 32-bit count (a negative value is 2^32 plus it).
7. The remeshed surface made (§10), the input's kind, status, hemisphere, volume geometry, transforms and Talairach
   matrices copied to it.
8. Prints `Removing intersections`; the self-intersections removed (surfio §154.6, holes not filled).
9. (The one line of the program that is not written out at once: a crash behind it loses it.) Prints `Remeshed surface quality stats nv0 = <input's vertex count>  nv = <new count>  <new/input as %g>`; the
   surface's edges, corners, their metrics and the quality summary printed (surfio §115, §116: its four lines).
10. The surface written to the output name (surfio §82). An unwritable output: FS-1522 (§11).
11. Prints `mris_remesh done`, status 0.

FreeSurfer has no threads of its own here: the read's and the metric properties' loops run on the program's threads (one
answer for any count).

## 3. The remesher's tables and their rebuild

The remesher holds: the points (double triples; from the surface's current coordinates, widened), the triangles
(three point numbers each, in the surface's face order and vertex order), and tables made from them. **The rebuild**
(at the start and wherever §5 to §9 say) is, in order:

1. **Free points removed:** a point used by no triangle is removed; the others keep their order and are renumbered
   0, 1, ... (the triangles' numbers changed with them).
2. **Each point's triangles:** for each triangle in order, for its positions 0, 1, 2: the triangle (with the position)
   is added to the list of the point at that position, unless the triangle is already that list's last entry.
3. **The edges**, numbered from 0 by first appearance: for each triangle in order, for its positions k = 0, 1, 2, the
   pair (T[k], T[k+1 mod 3]) taken as (smaller, larger). A new pair is a new edge (its two points kept in that order,
   its triangle list starting with this triangle); a known one gets the triangle appended to its list. The
   triangle's edge k is that edge. A triangle whose two positions give the same edge twice (a repeated point) reports
   an empty line, `Tria <t> found in e_to_t[ <e> ] : [<list>]` and ` Maybe tria has double vertex? tria : [<a>, <b>,
   <c>, ]` and fails the check of §11 (FS-1520). (Lists print as `[x, y, ]`, a trailing comma and blank after each
   entry; an empty list prints nothing.) The **map** from a pair of points to its edge is kept in both directions.
4. **The border:** a point is on the border when an edge with exactly one triangle ends at it. No edge at all fails the
   check. If some edge has more than two triangles, reports `NOT Manifold: e.g. edge <e> ( <a> , <b> )  has <n>
   triangles: [<list>]` for the first edge with the largest count, and the mesh is non-manifold (§6 then fails its
   check).
5. **Qualities:** for each triangle (p1, p2, p3): `d1 = p2 - p1`, `d2 = p3 - p2`, `d3 = p3 - p1`, `s = |d1|^2 + |d2|^2
   + |d3|^2` (each `|d|^2` as the sum of the three squares; the three added left to right), `a = 0.5 * |d1 x d3|`, `q =
   (4 * sqrt(3)) * a / s`; the average quality is the sum of `|q|` in triangle order divided by the triangle count.

**Measures used below:** an edge's length is `|p[first] - p[second]|`; the average edge length the sum of the lengths
in edge order divided by the edge count; a triangle's area `|(p1 - p0) x (p2 - p0)| / 2`; the total area the sum of
`|(p1 - p0) x (p2 - p0)|` in triangle order, divided by 2; a triangle's unit normal `n = (p1 - p0) x (p2 - p0)`, zero
when `|n| < 1e-11`, else `n * (1 / |n|)`.

**The two queues** hold (length, edge number) pairs, ordered by length, then by edge number (pairs compared as C++'s
`std::pair`: `a < b` when `a.len < b.len`, or neither length is below the other and `a.edge < b.edge`). They are binary
heaps in an array as libstdc++ keeps them: adding appends and moves the new pair up while its parent ((i - 1) / 2) is
"before" it; taking the top moves the last pair out, the top to the end, then walks a hole down from the root, each step
to the second child (2i + 2) unless it is "before" the first (2i + 1), to a leaf (an even length's last single child
included), and moves the taken-out pair up from there as when adding; the end is dropped. ("before" is `<` for the queue
of the longest first, `>` for the shortest first.) With distinct lengths this is plain order; it decides only for NaN
lengths.

## 4. Splitting the long edges (one pass with limit `L`)

All edges are queued (longest first) with their lengths, in edge order. While the queue is not empty and its top's
length is greater than `L`: the top is taken; an edge without triangles is skipped; its length now, `l'`, is computed;
if `l'` is less than the queued length, (`l'`, edge) is queued again; otherwise the edge is split (§4.1) and counted.
Edges made during the pass are not queued. The pass returns the count. Nothing is rebuilt between passes.

**4.1 Splitting edge e** (points x, y in its stored order): `a = min(x, y)`, `b = max(x, y)`; the new point `P = p[a] *
0.5 + p[b] * 0.5` (a NaN first coordinate: reports ` createVertexOnEdge ERROR point nan? [<x>, <y>, <z>]` (each as `%g`)
and ends with status 1) gets the next point number `n`; it is on the border when e has exactly one triangle. In e's
point pair, the entry equal to b becomes n (the pair keeps its order). A new edge `en = (n, b)` gets the next edge
number; the map: (b, n) and (n, b) to en, (a, n) and (n, a) to e, (a, b) and (b, a) removed. Then, for each triangle T of
e in its list's order: `o` = T's first vertex (in T's order) that is neither a nor b; "reversed" when the vertex after o
in T is b (then the next must be a), else the vertex after o must be a and the next b (otherwise the check of §11 fails).
A new edge `g = (o, n)` gets the next number (the map both ways). A new triangle `U = (n, o, T[after o])` is appended,
its edges (g, T's edge at o's position, reversed ? en : e); in the triangle list of T's edge at o's position, T becomes U
(exactly once). g's triangles are (T, U). T's vertex after o becomes n; T's edge at o's position becomes g and at the
next position (reversed ? e : en). Reversed: U is appended to en's list and T to e's new list; else T to en's list and U
to e's new list. e's list becomes its new list. (The points' triangle lists are not updated until the next rebuild.)

## 5. Contracting the short edges (one pass with limit `L`, at most `M` contractions; `M` = -1: no limit)

Every triangle's unit normal is computed (kept for the whole pass). Queued (shortest first), in edge order: every edge
with at least two triangles whose two points are not on the border. While the queue is not empty, its top's length is
below `L` and the count is not `M`: the top is taken; an edge without triangles is skipped; its length now `l'`; if `l'`
is greater than the queued length, (`l'`, edge) is queued again; otherwise the contraction is tried (§6) and counted when
it is done. After the loop the emptied triangles are removed (scanning from the first: an emptied one is replaced by the
last triangle, which is examined in its place, and the table shrinks), then the tables rebuilt (§3: free points removed
first). The pass returns the count.

## 6. Contracting edge e

e's points `a` (stored first, kept) and `b` (stored second, removed). The mesh must be manifold and e must have exactly
two triangles `T0`, `T1` (its list's order) (else the check of §11 fails). The tips: `c0` = the first vertex of T0 that is
neither a nor b, `c1` likewise in T1. Not contracted when:

1. **A larger triangle would collapse:** b's map entries (neighbours in increasing number) are walked; for each, its
   edge's other point `y` (the stored point that is not b); skipped when y is a, c0 or c1; counted when a already has an
   edge to y. A count above 0: not contracted.
2. **A triangle would turn:** `m = (p[a] + p[b]) * 0.5`. For each triangle T in a's list (its order), but T0 and T1, with
   a at position k: `t = (p[T[k+1]] - m) x (p[T[k+2]] - m)`; if `(t . nT) / |t| < cos(pi/3)` (nT its unit normal of the
   pass; `cos(pi/3)` the double 0x1.0000000000001p-1, the correctly rounded cosine of the double `pi/3`): not
   contracted. Then the same for b's list. (A NaN does not stop it.)

Otherwise: `p[a] = m`. In T0, then in T1, with e at T's edge position k: `e0` = T's edge at k+2, `e1` at k+1 (each must
have exactly two triangles; e0 != e1); `X1` = e1's triangle that is not T (its other must be T), and in e0's list the
entry T becomes X1 (X0 != X1 required); in X1's edges, e1 becomes e0; e1 leaves the map (both directions; they must hold
the same edge, e1) and its triangles and points are cleared. Then every triangle in b's list gets a at b's position.
T0 and T1 are taken out of the lists of a, b (T0 then T1 for each), T0 out of c0's and T1 out of c1's list (taking out:
an entry equal to the triangle is replaced by the list's last, the list shortened, the next entry examined). b's list
is appended to a's, b's emptied. e leaves the map. Then b is replaced by a in b's edges: b's map entries (as they are now,
in increasing neighbour number) are walked: its edge's other point y; skipped when y is a; the stored b becomes a (in
place); (b, y) and (y, b) leave the map; if a has no edge to y, (y, a) and (a, y) map to this edge; else the existing
edge `g` absorbs it (§6.1) and a special case is counted. e's triangles and points, and T0's and T1's points and edges,
are cleared. Then the collapsed triangles are removed from `c0` on, then from `c1` on (§6.2); their number must equal the
special cases' (else the check fails). The contraction is done.

**6.1 Edge g absorbs edge f** (nothing when they are the same edge): their point pairs must be the same two points (else
prints `Remesher::mergeEdges( <g> , <f> )`, ` e_to_v[<g>] : [<list>]`, ` e_to_v[<f>] : [<list>]` and the check fails);
in each of f's triangles' edges, f becomes g (at least once per triangle); each of f's triangles not yet in g's list is
appended to it; the map's (g's first, g's second) and its reverse set to g; f's triangles and points cleared.

**6.2 Collapsed triangles from point x** (with m the kept point a), repeated with the point it returns until it returns
none: if x has more than two triangles: none. One triangle: prints ` tria: [<its points>]`, then the check fails. Two,
P (x at i) and Q (x at j): unless `Q[j+2] = P[i+1]` and `Q[j+1] = P[i+2]` (one triangle turned over onto the other):
none. Otherwise prints ` Remesher::removeCollapsedTrias( <x> , <m> )`, ` v_to_t[vidx] : [<x's triangles>]`, ` Trias
are identical : ... removing ... `; checks (each failing as §11): P's edges at i and i+2 and Q's at j and j+2 have two
triangles; P's edge at i is Q's at j+2 and Q's at j is P's at i+2; `f0` = P's edge at i+1 and `f1` = Q's at j+1 join
the same two points, one of them m. The point returned: f0's point that is not m. f0 absorbs f1 (§6.1); Q is removed,
then P (§6.3); prints ` NEXTIDX : <the point>`.

**6.3 Removing triangle t:** prints `Remesher::removeTria( <t> )`; a triangle already cleared: nothing more. For each
of its edges in order: prints ` e_to_t[ <edge> ] before: [<list>]` (the list must not be empty); t taken out of the
list (each entry equal to t replaced by the last, the same place examined again; exactly one); prints ` e_to_t[
<edge> ] after: [<list>]`; an edge left without triangles leaves the map (both directions must hold it: else reports `
hanging edge: <e> e_to_v: [<pair>] but e <found>` and the check fails) and its points are cleared. Then t is taken out
of its three points' lists the same way (exactly once each). t's points and edges are cleared.

## 7. Tangential smoothing (two runs)

Each run: every point's area weight `A[v]` = the sum over triangles in order of `(area / 3)` for each of its three
points; every triangle's unit normal (§3); every point's normal = the sum of its triangles' unit normals (triangles in
order, each added to its three points in position order), then times `1 / |sum|`; a length below 1e-7 prints
`Remesher.createVertexN <v>: normal length is zero!`, `  tn : [<its triangles>]` and per triangle ` tria <t> : [<points>]
tnormal: [<normal>]`, and the scaling still happens (infinite or NaN normal: FS-2341, §11). Then for each point i in order, not on the
border: its neighbours (the map's entries of i, increasing number); none of i's edges may have more than two triangles
(else i is left); `G = 0, d = 0`, for each neighbour j in order `d = d + A[j]`, `G = G + p[j] * A[j]`; `G = G * (1 / d)`;
with the normal `N` of i, the matrix `R(r, c) = (r == c ? 1 : 0) - N[r] * N[c]`, `v = G - p[i]`, `w(r) = R(r,0) * v0 +
R(r,1) * v1 + R(r,2) * v2`, `p[i] = p[i] + w * 0.99`. Points move in place (later points see the moved ones); weights
and normals are those of the run's start.

## 8. Remeshing to an edge length `l` (`--remesh`: none given; `--edge-len`)

The average quality kept (`q0`). A negative `l` (or none): `l = 0.8 * average edge length`, prints `   adjusted l: <l as
%g>`. Prints `remeshing to edge length <l as %g> with <iters> iterations`. Each iteration: splitting passes (§4) with `L
= l * 4 / 3` (evaluated as `(l * 4) / 3`) until one splits nothing; the rebuild; contraction passes (§5) with `L = l * 4
/ 5`, no limit, until one contracts nothing; the smoothing (§7). Then the rebuild and the tables' consistency check (a
failure: the program ends silently with the failed test's number, 1 to 26, as its status; never observed); prints an
empty line, `avg qual before   : <q0 as %g>  after: <average quality as %g>`, an empty line (the average quality of the last rebuild, §3 item 5: here the one just made). (An `l` of 0 splits without
end until memory runs out; NaN only smooths.)

## 9. Remeshing to a vertex count `vn` (`--nvert`, `--desired-face-area`)

Prints ` Remesher::remeshBKV( <iters> , <vn> )`. A negative `vn`: reports `Error: specify number of target vertices!`,
status 1. `c` = point count, `avel` = average edge length, `area` = total area; `s0 = sqrt(2 * area / (sqrt(3) * c))`,
`st = sqrt(2 * area / (sqrt(3) * vn))`; prints `vcount = <c>  vnum: <vn>`, `area   = <area as %g>  avel: <avel as
%g>`, `s0     = <s0 as %g>  st:   <st as %g>`. `maxndown = -1`. For iteration `i` (0 to `iters` - 1), `I = iters`, `k = i +
1` (doubles): `targetn = (int)(((I - k) / I) * c + (k / I) * vn)` (truncation), `targetl = ((I - k) / I) * avel + (k /
I) * st`; prints an empty line, `Targetn: <targetn>`, `points: <point count>`, `Targetl: <targetl as %g>  avg l:
<average edge length as %g>`; splitting passes with `L = targetl * 4 / 3` until one splits nothing; the rebuild;
`maxndown = point count - targetn`; negative: `(int)(0.1 * |maxndown|)`, else `(int)(1.1 * maxndown)`; in the last
iteration instead `maxndown = point count - vn` (negative: reports `Error, too small before last shrinking step: <point
count>`, status 1). Prints an empty line, ` points: <point count> Maxndown:<maxndown>`. While the last pass contracted
something and `maxndown` is not 0: a contraction pass with `L = targetl * 4 / 5` and at most `maxndown`, `maxndown`
reduced by its count. The smoothing (§7); prints ` Points: <point count>`, `  avg edge: <average as %g>`. After the
iterations `maxndown` must be 0, else the check fails (FS-1520: a target the contractions cannot reach; no iterations).
Prints `Final Points: <point count>`, `final avg edge: <average as %g>`, an empty line, `avg qual before   : <q0 as %g>
after: <average quality as %g>`, an empty line. (**No rebuild follows the last smoothing here**: the quality told is the one of the tables' last rebuild, before that smoothing.)

## 10. The remeshed surface

A surface of the point count and triangle count (surfio's allocation); each point's current and original coordinates
set to its coordinates rounded to `float`; each triangle in order attached to its three points (the missing neighbour
links added, as the surface spec's face attachment does); the neighbour lists completed (surfio §87); the metric
properties computed. A GIFTI output's `SurfaceCenterX/Y/Z` are the new surface's: the middle of its box after the last faces that cut others were smoothed away.

## 11. Failures, defects and their switches (`larmorx_core::defects`)

- **The remesher's checks** (the "check fails" above): FreeSurfer reports `mris_remesh: <build>/mris_remesh/remesher.cpp:
  <line>: <function>: Assertion `<test>' failed.` and aborts (status 134; printed lines not yet passed on by the C
  library are lost: with every line flushed, only text after the last line; `<build>` as in surfio §1; the other checks' texts and lines are those the official program holds). **FS-1520**, by default: the same line,
  status 1. (Observed: `--nvert 200 --iters 1` on the dented cube of the golden cases: line 517, `void
  Remesher::remeshBKV(unsigned int, int, bool)`, `maxndown == 0`; `--nvert 100 --iters 0`: the same.) Where an
  internal table lookup would read outside the tables (never seen), FreeSurfer's behaviour is undefined.
- **FS-1521** (`--desired-face-area` whose count is outside the `int` range): FreeSurfer converts it to -2147483648,
  prints the four lines with `target vertices = -2147483648`, then §9's negative message, status 1. By default: `error:
  --desired-face-area <x as %g> gives a vertex count outside the int range`, status 1, before the four lines.
- **FS-1522** (the output not written: an existing file's folder missing, no permission): FreeSurfer goes on and ends
  with `mris_remesh done`, status 0. By default: after the writer's own messages, `error: could not write <out>`, status 1.
- A surface with a border (an open mesh) is remeshed (border points never move or contract); the edge and corner
  statistics of §2.9 then stop at the border as surfio §115 says (by default its errors and an empty quality summary;
  FreeSurfer **always** crashes here, status 139, and the line of §2.9 is lost with it: FS-535, nine runs of nine).
- **FS-2341** (§7: a point whose triangles' unit normals cancel out): FreeSurfer prints the lines, the point becomes NaN, then in the same run its neighbours, and the program crashes (139) while it measures the surface it made; `avg qual ... after: nan` is its last line. Class a, rule A: by default the point stays where it is in that run. Never seen on a head (54 hemispheres).

## 12. The help text **(observed)**

`-h` prints the parser's rendering of the program's help (synopsis `mris_remesh [options] -i <insurf> -o <outsurf>`;
the description "Remeshes a surface to a desired edge length, number of vertices, or average face area. One of the
following mutually exclusive options must be specified on the commandline."; required flagged `-i, --input insurf`
(input surface), `-o, --output outsurf` (output surface); mutually exclusive `--edge-len length` (target average edge
length in mm for remeshed surface), `--nvert nvertices` (target number of vertices for remeshed surface),
`--desired-face-area area` (control the decimation by specifying the desired average face area in mm2), `--remesh`
(improve the quality while only reducing vertices by a small amount); optional flagged `--iters niters` (number of
remeshing iterations (default is 5))).

## 13. Validation plan (for the clean room)

1. **Black-box golden runs:** the official program (`$FREESURFER_HOME/bin/mris_remesh`, one thread, `FS_DISABLE_LANG=1`,
   never with `DIAG` or `DIAG_NO` set) on binary triangle files made with exact arithmetic (coordinates in quarter
   steps): the surface of a 6 x 6 x 6 cube (two triangles per unit square), the cube with one vertex pushed through the
   opposite face, two overlapping cubes, the cube with one unit square open, the cube with a vertex in no triangle, a surface with an edge of three triangles (`NOT Manifold`; then `--remesh` fails a check or goes on); the
   cases: `--remesh --iters 3` on the first three; `--remesh` (5 iterations), `--iters 0`; `--nvert` 150 (2 iterations),
   300, 200 with one iteration on the dented cube (FS-1520), -5, 100 with `--iters 0` (FS-1520), 12 (2 iterations);
   `--edge-len` 0.6 (2 iterations), 1.7, -1 (1 iteration, the dent), `nan`; `--desired-face-area` 0.8 (2 iterations),
   -1, 0 (FS-1521); the open cube, the free vertex (2 iterations each); output to `.asc`, into a missing folder
   (FS-1522); two targets, none, a missing input, `--iters two`, an unknown option, `-h`, no argument, no output,
   `--version`. Compare status, both streams and the written surfaces' bytes (the `created by` line aside) with the
   clean room in `reproduce`: the cube's many equal edge lengths make the queues' order (§3) decide the result, so
   these cases test it.
2. **The recorded steps:** recon-all's `mris_remesh` steps of the reference runs (six heads, classic and v8 streams, both
   hemispheres), replayed with the replay tool; the written surfaces must be the recorded ones (provenance aside), in
   both modes.
3. **Speed and memory:** the recorded calls timed against FreeSurfer's at 1, 4 and 8 threads (equal counts on both
   sides; FreeSurfer's threads are its read's and metric properties' loops); the memory peak at most 10 % above
   FreeSurfer's plus 8 MiB.
