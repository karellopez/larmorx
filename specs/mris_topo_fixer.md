# `mris_topo_fixer` (FreeSurfer 8.2.0): behaviour spec

Status: the whole program (queue items 3.4-26 to 3.4-28; relays 74 to 76 of track D): the command line, the checks
before the defects, their identification and `<hemi>.defects`, the loop finder's and disks' behaviour as the
replica's unit probe compares them, each defect's patch, its cuts, its fitness and the patch kept (§5), the end (§6). Written by
the replica's author (track D) as the spec writer: behaviour, maths, conventions and messages, for the clean room,
which works from this file, the library modules' specs and black-box runs of the official program only:

- `specs/freesurfer-surfio.md`: the surface read with room for more vertices and faces (§85), the Euler number, the
  manifold check (validity), the connected components, the self-intersection test of a face table at 1 mm, the
  averaging of positions (§18), saved positions (§25), the positions read from another surface file, centring a
  sphere, a surface written by its name (§82), the command lines a surface keeps (§8);
- `specs/freesurfer-core.md`: the version options, the random seed, C's `atoi`/`atof`/`atol`, the error messages and
  exit codes.

Conventions: as `specs/freesurfer-surfio.md` §1. "Prints" is standard output; "reports" is standard error.
**(observed)** marks what runs of the official program showed.

## 1. The command line

`mris_topo_fixer [options] <subject> <hemi> [<defect>]` with `SUBJECTS_DIR` set. Options come first and start with
`-`; names are compared without case. No usage text exists: `--help`, `-?` and any option starting with `-U`/`-u`
that is not one below end the program with status 1 and print nothing. An unknown option is skipped silently.

| Option | Effect | Message (reported unless said) |
|---|---|---|
| `-mgz` | none (volumes are `.mgz` anyway) | prints `INFO: assuming .mgz format` |
| `-fast` | mode 1 | `fast mode on` |
| `-verbose` | the diagnostic flags become verbose | none |
| `-write` | write the temporary surfaces | none |
| `-verbose_low` / `-warnings` / `-errors` | verbosity 2 / 3 / 4 (default 1) | `verbose mode on (default+low mode)` / `verbose mode on (medium mode): printing warnings` / `verbose mode on (high mode): exiting when warnings appear` |
| `-mri x`, `-curv x`, `-qcurv x`, `-unmri x` | the four weights (defaults 0, 4, 0, 1; `atof`) | `setting l_mri = %2.2f` (`l_curv`, `l_qcurv`, `l_unmri`) |
| `-pct x` | the share of attempts (default 0.15) | `setting pct of attempts = %2.2f` |
| `-nmin n` | the minimal attempts, at least 1 (default 10) | `setting minimal number of attempts = %d` |
| `-loop_pct x` | the minimal loop share (default 0.4) | `setting loop_pct = %2.2f` |
| `-smooth n` | the smoothing mode (default 0) | `smoothing defect with mode %d` |
| `-match n` | matching on (any non-zero) or off (default on) | `matching mode : %d ` (a space before the line end) |
| `-seed n` | seeds the generator with `atol(n)` | `setting seed for random number genererator to %d` (`atoi(n)`) |
| `-inverted_contrast` / `-detect_contrast` / `-usual_contrast` | contrast -1 / -2 (default) / 1 | `contrast inversion` / `automatically detecting contrast inversion` / `contrast in right direction` |
| `-asc` | the output written as text (`<name>.asc`) | `writting out surface in asci mode` |
| `-int` | no self-intersection checks, no removal at the end | none |
| `-no_intersection` | self-intersection checks on (the default) | `avoiding self-intersecting patches` |
| `-minimal` | minimal mode, 1 attempt, share 0 | `cuting minimal loop only` |
| `-orig_name s`, `-out_name s` | the input's and output's surface names (defaults `orig`, `orig_corrected`) | none |
| `-V n` | the diagnostic vertex (never give it to the official program: its licence check prints the licence file at a diagnostic level above 0) | none |

An option that takes a value, given last without it: FS-1541.

## 2. The checks before the defects

1. The surface `<SUBJECTS_DIR>/<subject>/surf/<hemi>.<orig_name>` (each such name cut at 1,023 bytes with
   `main: Truncation on line <n>` reported, `n` 198 for this one, 246 and 310 for the sphere, 290 for the input
   surface) is read with 10 % more room (by its own name alone: no `.gii` is looked for, nothing is said of it); prints `reading input surface <name>...` first. Unreadable: the read's own
   messages, then `mris_topo_fixer: could not read input surface <name>` (status 255). A missing subject or
   hemisphere is `(null)` in the name (FS-1542 for both missing). No `SUBJECTS_DIR`:
   `mris_topo_fixer: SUBJECTS_DIR not defined in environment.` (and an empty line; status 252); FS-1543 for a long one.
2. Reports `Before topology correction, eno=<X> (nv=<v>, nf=<f>, ne=<e>, g=<(2 - X) / 2>)` (integer division toward
   zero). X = 2: reports `The Euler Number of this surface is 2`, `Nothing to do`, `Program exiting`; status 0.
3. The manifold check with its report (`Surface Diagnostics:` and its counts); not a valid manifold: `The original
   surface is not a valid tessellated manifold!!!`, an empty line, `Abort !!!`; status 255. Else `   The original
   surface is a valid manifold`.
4. `   Counting the number of connected components`; more than one: `The original surface has more than one
   component (<n> components)!!`, `   ->   Extracting the largest component of the initial surface`, the current
   positions saved as the original ones, the positions of `<hemi>.qsphere` (beside the input) read (unreadable:
   `mris_topo_fixer: could not read original surface <orig_name>`, status 255) and saved as the canonical ones, the
   originals back, and only the largest component kept (it has no command lines: `<hemi>.input` shows it). One: `   The original surface has one component`.
5. Unless `-int`: the self-intersection test; intersecting: `The original surface self-intersects!!!`, an empty
   line, `Abort !!!`; status 255. Else `   The original surface does not self-intersect`. Then an empty line.
6. The positions saved as the original ones and averaged twice (each vertex with its neighbours); unless `-int`, if
   that made the surface intersect itself: `Smoothing led to self-intersection: restoring original vertices` and the
   saved positions back. The positions saved again; the surface written as `<hemi>.input` (a failed write is not
   looked at). Reports `The surface has <(2 - X) / 2> loops (X=<X>)` and an empty line.
7. The canonical positions: those of `<hemi>.qsphere` (read now unless step 4 read them; unreadable as in step 4);
   the sphere centred (its report: `Finding true center and radius of Spherical Surface...done`, `Surface centered
   at (...) with radius ... in <n> iterations`) and saved as the canonical positions. Reports `identify defects...`.

8. **The defects identified** (on the canonical positions, restored first):
   1. The ambiguous faces and vertices exactly as `specs/mris_fix_topology.md` §3 step 3 (marks and curvatures
      cleared, the vertices of edges not in two faces marked 1, the overlapping faces of a 1 mm face table, `marking
      ambiguous vertices...`, `<n> ambiguous faces found in tessellation`, `Too many faces`).
   2. Reports `segmenting defects...`. Every vertex's fixed value 0; each vertex marked 1, in vertex order, starts a
      defect numbered by its place (0, 1, ...), its region, centroid, area, values, border and normal as
      `specs/mris_fix_topology.md` §3 step 4; then the defect is **made simply connected**:
      - its vertices and border are forbidden; the other vertices are split into connected regions (1-hop
        neighbours, breadth first, from the lowest-numbered vertex left each time); the largest region (the first of
        equal sizes) is the outside; no region at all ends the program (`0 labels found in
        mrisSegmentConnectedComponents`, status 252, as every error of this step; each ends with a line end of its own before the NUL and the line end);
      - every vertex of the other regions joins the defect (in vertex order, ahead of the defect's own vertices);
        the defect's vertices count as inside, its border as border;
      - a border vertex `b` stays on the border when, for some 1-hop neighbour `p` that is a border vertex, the faces
        around `b` that hold `p` include a corner outside and a corner inside (an inside vertex, or a border vertex
        other than `b` and `p`; a vertex kept on the border earlier counts as border). The edge `b`-`p` is counted
        (from each end) and kept once, oriented: with `o` and `i` the outside and inside corners found in the last
        such faces (in the order of `b`'s faces; in each face the first outside and the first inside corner), `a =
        p - b` and `c = i - o` on the canonical positions, `n = a x c`, and `d = (b + p) . n` (all in single
        precision, sums left to right), the edge runs `b -> p` unless `d < 0` (then `p -> b`);
      - the kept border vertices less the edges (counted from both ends, halved) must be 0, else `mrisSimplyConnected
        Defect : euler number of loop is not 0!`; the border vertices not kept join the defect's vertices (after the
        others, in border order); the border is the kept ones in border order;
      - the edges are ordered into a closed loop: start with the first kept edge `f -> s`; find, from the second edge
        on, the first holding `s` and step to its other end `c`; then repeatedly the first edge (from the first) that
        holds the current vertex and not the previous one, stepping to its other end, until the walk returns to `f`.
        The loop's edges are `f -> s`, `s -> c`, ... in walking order. Its errors (each ends the program):
        `mrisSimplyConnectedDefect : initialization of the closed loop` (no second edge; also with no edge at all),
        `... : propagation of the closed loop` (no next edge), `... : loop self-intersecting` (a vertex met twice),
        `... : loop smaller than border` (the walk's vertices fewer than the border's);
      - every vertex of the defect "kept" and marked 3; the centroid the vertices' current positions summed from 0
        (single precision) and divided by their count; the area the vertices' original areas summed from 0; every
        border vertex unmarked; the normal the border vertices' normals summed, divided by their length (below
        `FLT_EPSILON`: 1).
   3. Reports `analyzing defects for overlaps...`. Repeatedly: every vertex unripped, unmarked, its fixed value and
      both undefined values 0; the defects' vertices marked with their defect's place plus 1, in defect and vertex
      order; the first vertex found already marked (by the defect at place `j`, inside the current one at place `i`) removes
      defect `j`: reports `  -removing defect <j> (overlapping defect <i>)` and starts again on the list without it,
      until no vertex is found twice (FS-1545: the official program keeps the other defects only when `j` is the first
      defect, place 0). The defects keep the numbers they were given.
   4. Marks cleared. (No defect is listed when none is found: the program goes on.)
9. The original positions back, saved as the canonical ones. Prints `reading brain volume from brain...` and reads
   `<SUBJECTS_DIR>/<subject>/mri/brain.mgz` (the name cut at 1,023 bytes as in step 1, `n` 339); unreadable: the read's
   messages, then `mris_topo_fixer: could not read brain volume from <name>` (status 255). Then `reading wm
   segmentation from wm...` and `.../mri/wm.mgz` the same way (`n` 354; `... could not read wm volume from <name>`).
   (`-mgz` changes nothing: the names always end in `.mgz`.)
10. `<hemi>.defects` written beside the input as a curvature file (the binary format: `specs/freesurfer-surfio.md`'s
    curvature writer; name cut as above, `n` 381): every vertex 0, then each defect's vertices and border its place in
    the list plus 1 (a vertex in two lists: the later defect's).

11. The defects' correction: §5; the end: §6.

## 3. The loop finder and the disks (the program's own geometry, for the unit probe)

The program keeps its own copy of a surface: double positions, each vertex's faces in face order with its position
in each, its neighbours in the order its faces' corners first meet them, each face's three neighbours (across the
edges corner 0-1, 1-2, 2-0; -1 at a border; the first face of the first corner, in that corner's order, other than
the face itself, that the second corner also has) and centroid (the corners summed from corner 0, divided by 3).
Its Euler numbers: the whole surface's `v + f - e` with `e` half the neighbour counts' sum; over marked vertices, the
faces whose three corners are marked and the edges of those faces; over a list of faces, each face and edge once.
Its smoothing moves a vertex to `0.7 p + 0.3 m` (`(1 - 0.3) p + (0.3 s) / n`, `s` the neighbours' sum, `n` their
count), all new positions from the old ones. The four disks that close a cut loop have 3, 5, 21 and 33 vertices
(1, 4, 28 and 52 faces), the larger two each with a border ring of 12 vertices; a disk number above 3 is disk 3.

**The loop finder**: from a seed face it finds one or two closed loops of faces along which the surface can be cut open
(a program-level clean room may find its loops another way, §14; this is what the official program does).

1. *The front.* A face is far, waiting or taken; a corner far or taken. The seed is taken with value 0. A taken face
   takes its far corners (each remembers the face that took it); each far neighbour then waits, with the taken face as
   its **way back** and the value of that face plus the distance between the two centroids; a neighbour already waiting
   counts one more taken neighbour. The waiting face with the smallest value is looked at next (equal values in the
   order of a binary heap with C++'s standard library's sift rules). It is taken when one of its corners is far, when
   two or more taken neighbours reached it, or when one of its neighbours waits with two or more (that neighbour is
   then taken too). Otherwise the front has met itself: the face **clashes** with the face that took the corner its
   way back does not have. No waiting face left: no loop.
2. *The two races.* The clashing face is taken all the same (and its far neighbours wait). From each of its neighbours
   that is not taken (at most two; a missing one counts as a race that ended at a border) a race grows over the faces
   not taken, from value 0, both races from one queue by value as in 1, each face remembering its way back in its
   race; a race whose face touches a border of the surface is marked. It ends in one of three ways:
   - a race looks at a face with a neighbour of the other race (waiting or grown; the one of smallest value): **two
     loops**. The first: the way back from the clashing face and the way back from the face it clashed with (step 3). The
     second: the ways back of the two races' meeting faces, and the clashing face;
   - one race has no face left and it is marked, and the other race is marked too (it goes on alone until it touches a
     border or ends): **one loop**, the first of the two above;
   - else that race's faces are a region the front closed round. If their Euler number is 0 or more the region joins the
     front (else the other race's faces do, if that race has ended too): all its faces are taken, their neighbours
     updated; every other face of the races is far for the races again, and the front goes on (1). **Who is asked first** (relay 60, the seventh chain's runs, as every note marked so below): the race that ended just now, also one that touched the border, once the other has ended; when its Euler number is below 0 the OTHER one joins, whatever its number. **What the joining faces keep**: the values the race gave them, in the records the front's queue is ordered by: those of them already waiting stand in the queue with
     keys that no longer fit their places, so other waiting faces come later than their values say; the far ones are taken without ever entering the queue. Not so for a race that touched the border and ended last: its faces have the front's values again. A face that joins so
     while still far has **no way back** (FS-1547, §13).
3. *The first loop*: the two ways back walked from the clash (each stops after the first face with a corner the other
   way back also has, the common corner of the two clashing faces aside; a face next to an earlier face of its own walk
   drops what lies between; the way from the clash ends at its first face with a corner the other way has, the clash's common corner aside, the other way at its first face with THAT corner, and the two ends are joined round it; a gap's length leaves out the step to the last face), then the gap between the two clashing faces, and the gap between the two last faces, closed
   by the faces round a corner they share: of the two ways round, the shorter (the sum of centroid distances), the other
   when one is blocked by the loop. No shared corner: `_FindFacePath: could not find the common vertex! `; both ways
   blocked: `_FindFacePath: could not find path!` (both on standard output): this seed finds no loop **(observed: often
   on small surfaces of high genus)**.
4. *Simplified and ordered*: where a face has all three neighbours in the loop, the shortest ring through the list's first face is taken (it may be three faces round one vertex) and the branch that does not lead round is
   left out; then the faces are listed one after the other from the first, each time the first neighbour not yet listed.
   Fewer than all listed: `e` on standard output and the end of the list unset (FS-1548; not reached by any input tried).
5. *The length* of a loop: the centroid distances between consecutive faces, the last to the first included. The
   shortest of several seeds' loops: a later loop wins only when shorter.

## 4. A defect's patch and its loop cuts (part 2; the unit probe compares them)

The correction of one defect (part 3 assembles it) works on a **patch**: the vertices whose defect mark is the
defect's place plus 1 and the faces whose three corners have it.

- **Euler number of a set of faces**: vertices (corners counted once) less edges (each pair of consecutive corners
  counted once, both directions) plus faces (each counted once). For a defect: its faces as above; none: 0. As side
  effects, every vertex's and face's mark ends 0 and the vertices' edge lists are dropped.
- **The patch**: none when the defect has no vertex, when its faces' Euler number is 1, or when it is even (after
  reporting an empty line, an empty line, ` Surface non Valid <euler>`, an empty line, an empty line). For `k = (1 -
  euler) / 2` loops to cut, room for `nv + k (2 nv + 100)` vertices and `nf + k (4 nv + 150)` faces is allocated and
  then the surface is cut back to exactly `nv` and `nf`; the vertices (in vertex order, their current positions) and
  the faces (in face order, renumbered) copied, with the maps both ways (-1 where none); each face of the source
  marked when it belongs to the defect. **Topology rebuilt**: every vertex unmarked; each vertex's faces in face
  order with its corner in each; its neighbours in the order its faces' corners first meet them (round its faces in order the corner before it, then the one after); the 2- and 3-ring
  counts equal to the 1-ring count.
- **The fixer's own copy** of a surface (§3) is made from the patch; **back to a FreeSurfer surface**: room as the
  copy's, positions rounded to single precision, each face attached to its corners in face order (the missing edges
  added), the topology completed, the normals and triangle properties computed, the positions saved as the original
  ones. The header copied from the patch: type, hemisphere, centre, bounds, curvature range, total and original
  areas, radius, transforms, the three poles, the volume geometry. The **duplicate** of a surface: a full copy, each
  vertex's defect mark, original position and three values kept, its mark and rip flag 0.
- **Putting the patch back**: room for the patch's new vertices and faces (numbered after the surface's, in the
  patch's order); every patch vertex's position becomes the surface vertex's current and original position; every
  patch face's corners mapped; the topology rebuilt as above.

**A loop cut** (the fixer's surface; a loop is a closed list of faces, from the loop finder):

1. The disk: by the loop's face count `n` below 10, 14, 20 (or, for the small-disk mode the program uses, below 40, 80,
   120): disk 0, 1, 2, else 3 (§3). The loop's validity is checked (its failure, as every check below, prints `e` on
   standard output and the cut goes on). Every face unmarked, the loop's faces marked; every vertex unmarked, its edge
   states -1. Room grows (when short) to `2 n + 2 d_v` more vertices and `2 (2 n + d_f + d_r)` more faces (`d_v`,
   `d_f`, `d_r`: the disk's vertices, faces and ring), the existing vertices' lists then exactly their size.
2. For each loop face in order: its first edge (corner `k` to `k+1`, `k` = 0, 1, 2) across which the neighbour is
   missing or not in the loop gives `a = v[k+2]`, `b = v[k]`, `c = v[k+1]`. Four points, each made once per edge and
   shared with the adjacent loop face: `p1` two thirds of the way from `a` to `b` (that is `(2/3) a + (1 - 2/3) b` per
   coordinate, double precision), `p2` from `a` to `c`, `p3` from `b` to `a`, `p4` from `c` to `a`; a new point has
   room for 6 faces and 6 neighbours, the near corner its first neighbour, mark 1. Links: `p1`-`p2`, `p3`-`p4` and
   `p3`->`c` (one way), `c`->`p3`. The face becomes (`a`, `p1`, `p2`); new faces (`b`, `c`, `p3`) and (`c`, `p4`,
   `p3`), the corners' face lists updated (`b`'s and `c`'s entry for the face moved to the first new face; `c` also
   gains the second).
3. Each original corner's neighbour across a split edge becomes the split point. Two rings are walked: from the first
   face's `p2` then `p1`, and from its `p3` then `p4`, each step to the first neighbour still marked 1 (marked 2 when
   taken); each ring must have `n` points.
4. Each ring is **knit** to a copy of the disk: the disk's vertices added at the ring's mean position (mark 4; the
   disk's ring points renumbered), its faces and lists; then the band between the ring (`l` points) and the disk's ring
   (`r` points): from positions 0, 0, while either walk has points left, a face along the disk's ring (corners
   `ring[i mod l]`, `disk[j]`, `disk[j+1 mod r]`, stored in the order (`disk[j+1 mod r]`, `disk[j]`, `ring[i mod l]`))
   when the ring walk is done, or neither is and `|r i - l (j + 1)| < |r (i + 1) - l j|`; else a face along the ring
   (stored as (`disk[j mod r]`, `ring[i]`, `ring[i+1 mod l]`)); each face's first and last stored corners linked both
   ways (appended to their lists).
5. The marks of 4 spread twice to neighbours; vertices whose neighbour and face counts differ unmarked; the vertices
   still marked 4 smoothed 150 times (§3's smoothing over a list); connectivity and Euler number recomputed; the
   result's validity checked.

**A patch cut** (`seed`, `max face`, `attempts`, `small disks`): nothing (result 0) when the Euler number is 1. The
max face is the face count when negative or larger. Up to `attempts` (at least 1) tries: a seed face drawn as
`nint(uniform(0, max face - 1))` from FreeSurfer's random generator (redrawn until below the max face; a given seed
below it replaces the first draw); in the minimal-loop mode (seed -2) the shortest of the loops found from `attempts`
seeds, else the loop(s) from the seed (§3's loop finder). No loop after the tries: -1. With two loops, a draw of
`nint(uniform(0, 1))` picks the second when it is 1. The surface is cut along the loop; result -2 when it is no longer
valid or its Euler number is not 2 more, else the seed face.

## 5. The defects' correction (part 3)

Terms of `specs/mris_fix_topology.md` are used where the two programs share them: its §4's gray/white border means,
contrast detection, curvature and normal-dot distributions, joint gray/white histogram and initial statistics; its
§4.5 white, gray, border and gradient histograms; its §4.6 defect statistics; its §4c's patch face and vertex normals,
tangent planes and second fundamental form. The weights are the program's options: `l_curv` (`-curv`, 4), `l_unmri`
(`-unmri`, 1), `volume_resolution` 3 voxels per mm (no option changes it), `contrast` -2 (`-detect_contrast`; 1
`-usual_contrast`, -1 `-inverted_contrast`); `-mri` and `-qcurv` are read and never used.

1. **The corrected surface**: a copy of the input (its `marked2` the defect numbers of step 10, original positions
   copied, `marked` and rip flags 0; triangle type), the input freed; original positions saved; metric properties.
2. **The surface statistics**, once: the surface-RAS-to-voxel matrix of `brain.mgz` becomes the one every later
   sample uses. With the defects' vertices ripped: the gray/white border means (`val2` white, `val2bak` gray, `val`
   their mean; median filtered); with contrast -2 the contrast detected (`Detecting contrast direction: right direction
   [ GM (<g>) < WM (<w>) ]`, 1, or ` inverted [...]`, -1); unripped. With 2-neighbourhoods (and distances) the
   principal-curvature histograms (100 bins, and their 100 x 100 joint image) and the normal-dot histogram (100 bins);
   1-neighbourhoods again; metric properties; the normals smoothed 10 times. With the defects marked: the joint
   gray/white histogram (256 x 256) and the initial statistics (`Computing Initial Surface Statistics` and its five
   lines); unmarked.
3. **Each defect** in list order (only defect `<d>` when a third word `<d>` > 0 follows the hemisphere): every vertex's
   `marked2` 0, the defect's vertices and border its number `n` (place plus 1); then:
   1. Its Euler number `e` (the faces whose three corners carry `n`: vertices - edges + faces). Reports
      `\nXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX\nCorrecting Topology of defect <n> with euler number <e>
      (<(1-e)/2> loops) \n`. `e` = 1: `   Nothing to correct for defect <n>!!` and the next defect.
   2. **The defect's statistics**: marks cleared, the vertices carrying `n` marked and listed in vertex order; marks
      spread 3 times to 1-hop neighbours; the listed vertices marked 2; the vertices still marked 1 are the convex
      hull. Marks cleared; with every defect of the list marked: the white, gray, border and gradient histograms and
      the defect statistics (printed, `verbose` not 0: `   computing statistics for defect <n>: <v> vertices` and its
      location, intensity and curvature lines: the location is the mean of its vertices' VOXELS, each as the sampler takes it, summed and divided in `float`, then cut; the average intensity and the two means' scatters are `float` sums, `sqrt(sum b b c / n - m m)`; the histograms leave out the vertices of all defects and this one's border; the vertices added for earlier defects count as 0; the joint table's means and scatters `float`, white outermost; `r = -1 / k`); unmarked.
   3. **The defect volume** (unless `l_unmri` is below `FLT_EPSILON`; the weights stay `double`, as `atof` reads them): the box of the original positions of the vertices carrying `n`,
      widened by 1 mm each side (`float`), at `s` = 3 voxels per mm: extent `ceil(s (max - min))` in `float`, voxel
      `i` at `min + (float)i / s`; with `-errors` `      defect volume : <w> by <h> by <d> (scale = 3)`. Every voxel: the
      brain volume sampled (trilinear) at its position (**not** cut to a byte: relay 60); the white term `((val - wm) / sigma)²` and
      the gray term `((val - gm) / sigma)²` (`sigma = |wm - gm| / 2`, `wm`, `gm` the defect's means; contrast 1: the
      white term 0 when `val > wm`, the gray term 0 when `val < gm`; contrast -1 the reverse; `float` results of
      `double` arithmetic); the wm volume sampled the same way. Two more `float` volumes, the signed distances of the
      current and of the initial patch, start at 0.
   4. **The patch**: the faces whose three corners carry `n` and their vertices (part 2, §4). It is measured before it is asked whether it cuts itself: a vertex without a normal moves first (`specs/freesurfer-surfio.md` §40). No patch (its Euler
      number 1 or even): the next defect. The source surface's marks and face marks cleared, its triangle properties
      computed.
   5. **The search's bounds**: `max face` the patch's face count `F`; `attempts = nint(0.15 F + 1)` (`-pct`),
      `minimal attempts = nint(0.4 F + nmin)` (`-loop_pct`, `-nmin` 10); the patch's normals, triangle properties,
      original positions saved; its lists (the inside vertices, those whose neighbour count equals their face count,
      in vertex order, then the others; all faces); **the initial fitness** (4 below) of the patch as it is, its signed
      distance volume kept as the initial one. The fitness and counts reset; `loops = (1 - euler) / 2`; `attempts` at
      most `2000 / loops` (C's integer division).
   6. **Each loop** (`-warnings` or more: `      max face = <F>(<faces now>) - loop = <k> (<loops>)  - ntries =
      [<attempts>,<minimal>]`): up to `attempts` tries (the count read again after every try). With `-errors` each try
      reports `\r      <100 t / attempts, %3.2f>% [<t, %5d>,<attempts, %5d>]`. A try:
      - **A cut copy**: the patch copied into the cutter, its Euler number taken, then cut (part 2's patch cut): try 0
        in the minimal-loop mode (`minimal attempts` seeds, small disks; one random number is drawn before those of the seeds), the others from a drawn seed (10 attempts,
        small disks). A failed cut: `\r      PBM: Euler Number incorrect for surface (defect <n>)` and the next try.
        The cut made a surface (the patch's header copied, positions kept as the inflated ones); its Euler number not
        the patch's plus 2: `\r      PBM: Euler Number incorrect for mris (defect <n>)` and the next try. Its lists
        made as in 5. Each cut counts as a generated patch.
      - If it intersects itself (only checked with `no_self_intersections`, the default; `-int` turns it off): counted,
        with `-errors` `\r      SELF-INTERSECTING PATCH`; a second cut copy made the same way but with the large
        disks; failing: the next try; then checked again.
      - Still intersecting: counted again (and reported); in `-minimal` mode, with no patch kept yet, `attempts`
        becomes at least 50. **Note** (observed behaviour of the official program): the try then goes on to the
        matching below with that intersecting patch.
      - Not intersecting: its **fitness** (4); kept (a copy) when no patch is kept yet or it is strictly better; with
        `-warnings` or more `\r      BEST FITNESS (o)is <f, %3.5f> ` and the patch's terms (7 below); with `-write`
        the patch written as `./defect_<n>_<k>.asc` (`k` a counter of the run, reset to 0 at the end of a defect whose kept patch has the Euler
        number 1, not at the write).
      - Without `-smooth` and `-match` (`-match 0`): the next try. Otherwise **matching**: the vertices the cut added
        marked, marks spread 3 times, the patch's border vertices (its list after the inside ones) unmarked; 40 rounds
        of: each marked vertex, in vertex order, `p` its original position, `n` its normal, `m` the mean of its 1-hop
        neighbours' original positions (`double` sum divided by the count); the brain volume sampled (trilinear) at `p -
        n/2` (white), `p`, `p + n/2` (gray); `g = (white - gray) (mid - mean)` with `mean = (wm + gm) / 2` (`float`);
        `|g| > 0.1`: `g = 0.1 g / |g|` (that expression); the new position `p + 0.5 (0.5 (m - p) + g n)` in `double`,
        rounded to `float` (each sampled place goes through `specs/freesurfer-surfio.md` §113: the surface's coordinates rounded to `float`, the voxel's too, and the sample taken there); all moved after the round, then the face normals of every face of the patch's vertices
        (not ripped, once each) and the vertex normals (`specs/mris_fix_topology.md` §4c). Then the current positions
        are the original ones. Counted as a generated patch. Intersecting itself: counted (reported) and the next try.
        Else its fitness; kept (itself) when strictly better or the first: `\r      BEST FITNESS (M) is <f> ` and the
        terms, `-write` as above.
      After the tries: with `-errors` `\r                             \r`; with `-warnings`
      `      <generated> patches have been generated - <intersecting> self-intersected`. No patch kept: `PBM : Could
      Not Increase Euler Number for defect <n>`, `PBM : Could not correct topology`, and the next defect (uncorrected).
      Else the kept patch replaces the patch; the run's fitness is its fitness (`float`), the counts added.
   7. The patch put back into the corrected surface (part 2, §4); with `verbose` not 0 (the default): `INITIAL
      FITNESS :  0.00000 ` (always 0), `FINAL FITNESS   :  <f, %3.5f> `, `# generated patches : <g> (<i>
      self-intersecting)`.
   8. (After EVERY defect, also after `Nothing to correct`.) Reports `AFTER CORRECTION, EULER IS <Euler number of all faces> `. The surface's validity (verbose with
      `-warnings` or more); not valid: (the validity's report repeated verbosely when it was quiet) `The original surface
      is not a valid tessellated manifold anymore!!!\n` printed as a backslash and an `n`, no line end, then `\nAbort
      !!!\n` and `Defect #<d>: The topology correction generated an invalid surface` (`<d>` the third word, -1 without
      it), status 255.
4. **The fitness** of a patch `P` (the patch, or a cut copy): `P`'s normals and triangle properties computed, its
   positions saved as the original ones; the patch's terms (face, vertex, curvature, quadratic curvature, volume) 0.
   The weights are taken at the first fitness of the run: `l_vol = l_unmri`, `l_surf = l_curv`. With `l_vol` not 0
   (above `FLT_EPSILON`) and a defect volume of at least 5 voxels each way: the signed distance volume (5) and the
   volume term (6); `F = l_vol V`. With `l_surf` not 0: the surface term `S`: `P`'s second fundamental form over its
   list, then `-mean(H²)` over its inside vertices (each square in `float`, summed in `double`; no inside vertex: NaN);
   `F += l_surf S`. The patch's stored terms: volume `-V`, curvature `-S`, quadratic curvature `-2 S` (each as
   `float`; the short curvature terms the same).
5. **The signed distance volume** (into the current distance volume): the source surface's patch faces and vertices
   marked, `P`'s faces unmarked; every voxel 1000. Each face of `P` then each unmarked face of the source surface: its
   corners' original positions; its box in voxels (`(int)(3 (x - min) + 0.5)`, product `float`, sum `double`) widened
   by 3 voxels; a box wholly outside the volume skipped, else clamped. The face normal `n_f` (cached); each edge `e_k`
   (`x1 - x0`, `x2 - x1`, `x0 - x2`), its in-plane normal `n_f x e_k`, its pseudo-normal `n_f + ` the normal of the face
   across it: on `P` the other face of `P` on that edge, or (none, a border edge of `P`) the source's unmarked face
   holding the edge's two vertices; on the source the other face, or (that face marked) `P`'s face holding the edge's
   two vertices (not found: `fn1=-1 in source- should not happen` / `fn1=-1 in defect- should not happen`, §13
   FS-1546). Each corner's pseudo-normal: the sum over its faces of the face normal times the face's angle at the
   corner (`acosf` of the cosine `(v1 . v2) / |v1| / |v2|` in `float` over original positions, the cosine above 1 taken
   as 1 and 0 or below as 0); for a border vertex of `P` (on `P`: neighbour count not equal to face count; on the
   source: a vertex of the patch) the sum runs over its unmarked source faces and then all its faces on `P` (a face
   whose corner order does not match: `error for vno in face <f>` etc., `face <f> (<a>,<b>,<c>) != (<v>)`,
   `vertexPseudoNormal: SHOULD NOT HAPPEN` twice, the second ending the program). A NaN in a corner's first
   component: `.<0 for P, 1 for source> & <face>[<v0>(<mark>) <v1>(<mark>) <v2>(<mark>)][<n0x> <n1x> <n2x>]` and
   status 255. Each voxel of the box, at `q` (`min + i / 3` per axis, `float`), `v_k = q - x_k`, `val_k = v_k . (n_f x
   e_k)`: all three 0 or more: the distance `n_f . ((v0 + v1 + v2) / 3)`; else from 1000, for each edge with `val_k <=
   0` in order: `t = v_k . e_k`; `t < 0`: `|v_k|` signed by the corner's pseudo-normal `. v_k` (positive only above 0);
   `t < |e_k|²`: `sqrt(max(0, |v_k|² - t² / |e_k|²))` signed by the edge's pseudo-normal `. v_k`; else the next
   corner's `|v_{k+1}|` signed by its pseudo-normal; the magnitude is the smallest of the edges asked, **the side the last asked edge's**, whether or not that one was the nearest (`float`
   throughout). The voxel keeps it when its magnitude is below the voxel's. The marks removed. Then: the outer layer
   1000; inside, a value of magnitude times 3 above 1.5 becomes 1000, others times 3 limited to [-1, 1]; then sweeps
   (slice, row, column, in place) until one changes nothing: each inner voxel still 1000 takes 1 or -1 by the sign of
   its first neighbour (-x, +x, -y, +y, -z, +z) below 1000 in magnitude; finally every voxel limited to [-1, 1].
6. **The volume term**: over the inner voxels (the outer layer left out) whose current value `a` and initial value `b`
   are not both 1 or more nor both -1 or less: `E += (b - a) / 2 (white - gray)` (the `float` difference of the two
   terms at the voxel, the rest `double`); the changed volume `|b - a| / 2` counted on the white side when `b > a`, else
   gray, each side from 0.0001. `E` times `1 / 27` (the voxel volume); `V = -E`; the stored volume term (before 4's
   negation) `E / (white + gray)`.
7. **The patch's terms** (`-warnings`; `curv`: `(float)(q' + c')`, then divided by 3 in `double`; `FINAL FITNESS` is the `float`): `         mri =<(f' + v') / 4, %3.3f>   curv = <(q' + c') / 3, %3.3f> unmri =
   <volume, %3.3f>`, then `         ( f=<face> , v=<vertex> , c=<curv> , q= <qcurv>  ) ` and `         ( f=<f'> , v=<v'> ,
   c=<c'> , q= <q'> ) ` (`%2.2f`); the short terms `f'`, `v'` are never set (0).

## 6. The end

1. With `no_self_intersections`: the corrected surface intersecting itself reports `\nThe final surface
   self-intersects !\n` and (unless `-int`) its intersections removed (`specs/freesurfer-surfio.md`); else `\nThe final
   surface does not self-intersect !\n`.
2. `after topology correction, eno=<e> (nv=<v>, nf=<f>, ne=<n>, g=<(2-e)/2>)`; the orientation changes marked
   (curvatures, their lines and `<p> % of the vertices (<n> vertices) exhibit an orientation change`).
3. The surface (without a name or a side: its text form begins `#!ascii version of ` and nothing, no metadata in GIFTI) written as `<SUBJECTS_DIR>/<subject>/surf/<hemi>.<out_name>` (`orig_corrected`, `-out_name`), with
   `-asc` `.asc` added (the name cut as in §2, `n` 470 and 464); `\n\n`; `topology fixing took <minutes, %2.1f>
   minutes`; status 0.

## 12. Coverage

§1 to §6 describe every path the program can reach. The official program also holds an older way of correcting a patch
(all of its loops cut one after the other in the program's own geometry) and of taking a list of faces out as a surface
of its own; it never runs them, and they are not described. The extra output of `-V` and `-verbose` above the levels §1
names was never compared with the official program (a diagnostic level is never given to it).

## 13. The defects (`larmorx_core::defects`)

- **FS-1541** an option that takes a value, given last without it: the numeric ones (`-mri`, `-curv`, `-qcurv`,
  `-unmri`, `-pct`, `-nmin`, `-loop_pct`, `-smooth`, `-match`, `-seed`, `-V`) crash (status 139, standard output not
  written) **(observed for -seed, -mri, -match)**; `-orig_name`/`-out_name` go on with the environment's first
  variables as subject and hemisphere. Default: `mris_topo_fixer: option <opt> needs a value`, status 1;
  `reproduce`: the crash (the two names: the same error, noted).
- **FS-1542** no subject and no hemisphere: the hemisphere is the environment's first variable (e.g.
  `.../(null)/surf/SHELL=/bin/bash.orig` **(observed)**). Default and `reproduce`: `(null)` for both, noted.
- **FS-1543** `SUBJECTS_DIR` of 1,024 bytes or more: `*** buffer overflow detected ***: terminated`, status 134
  **(observed)**. Default: taken whole; `reproduce`: the abort.
- **FS-1544** more than 25,000 defects: the official program writes the later ones past its list (memory it does not
  own). Default and `reproduce`: every defect kept, noted.
- **FS-1545** a defect inside a later one (§2 step 8.3): the official program drops every defect unless the removed
  one is the first (place 0), so nothing is corrected and `<hemi>.defects` is all zeros **(observed: the overlap
  case below; `-removing defect 19 (overlapping defect 20)`)**. Default: the other defects kept (rule A), noted;
  `reproduce`: the empty list. No recorded head reaches it **(observed: the 36 recorded `orig.nofix` surfaces of the six
  heads, both streams, both hemispheres: 11 to 107 defects, no removal)**.
- **FS-1546** no face across an edge where §5.5 expects one (`fn1=-1 in defect- should not happen` or `... in source-
  ...`): the official program takes the normal of the other surface's face carrying the face's own number (an
  unrelated face, or beyond that surface's faces). Default: the face's own normal (rule A), noted; `reproduce`: the
  other surface's face when it exists. It cannot come up: §2 step 3 lets only closed surfaces on, and every edge of a patch in a closed surface has a face across it (relay 60) **(observed: never printed on the six heads)**.
- **FS-1547** a face that joins the front with a closed region while still far (§3, step 2) has no way back of its own:
  a loop traced back through it follows what an earlier seed's search left in its record, or, in the first search of a
  cut, unset memory (the result then depends on the memory; the walk can go round for ever). Default: its way back is
  its race's, and from the race's first face the clashing face (rule A), noted when a loop runs through such a face;
  `reproduce`: the earlier search's number, 0 where never set, and no loop where the walk would never end. Reached by 2
  of 10,400 small surfaces of high genus, by none of the 36 recorded surfaces **(observed)**.
- **FS-1548** a loop whose faces are not one ring: the end of its ordered list is never set, and the cut uses arbitrary
  face numbers. Default: the seed finds no loop (rule A), noted; `reproduce`: face 0 in the unset places. Not reached by
  any input tried **(observed)**.

## 14. Validation plan (for the clean room)

Black-box, against the official program (never with `-V` or `-verbose`, never with `DIAG` in the environment): a
subject folder holding a recorded head's `lh.orig.nofix`, its `lh.qsphere.nofix` as `lh.qsphere`, `brain.mgz` and
`wm.mgz`; recon-all's call (`-orig_name orig.nofix -out_name orig.premesh -mgz -warnings -seed 1234 <subject> lh`:
2.8 minutes at one thread on ds000005-sub-01, 19 defects **(observed)**); a surface of Euler number 2 (fsaverage4's
`lh.white` as `lh.orig`); every option with its message; the three exits of status 1; missing values; an unknown
input; one argument; a self-intersecting surface (one vertex moved to the centroid); no `SUBJECTS_DIR` and a long
one. Every stream, status and file compared (`<hemi>.input`, `<hemi>.defects`, `<hemi>.<out_name>`; the
`topology fixing took` line masked). The overlap case:
the same subject with its surface and sphere renumbered alike (the vertices beyond 18 degrees from a sphere vertex 67
degrees from every defect first, in their order, then the rest by increasing angle) and the sphere folded there (each
vertex turned towards or away from that centre, its distance to the sphere's mean point kept: polar angles 10 to 16
degrees mapped 10 -> 14 -> 12 -> 16 piecewise linearly, and 0 to 4 degrees mapped 0 -> 8/3 -> 4/3 -> 4): a small
defect inside a ring-shaped later one.

The whole correction (§5, §6), black-box: recon-all's call on the six heads' recorded `orig.nofix` of both
hemispheres (with `qsphere.nofix` as `qsphere`, `brain.mgz`, `wm.mgz`; 11 to 107 defects each, 3 to 8 minutes for the
official program at one thread under load **(observed)**): every stream, the status and the three files identical.
A small synthetic subject (a sphere of 98 vertices with a handle, its sphere, a 32^3 brain and wm volume: the
`mris_fix_topology` spec's golden subject): recon-all's call (the surface intersects itself: `The original surface
self-intersects!!!`, status 255), the same with `-int -pct 0` (one defect, one attempt, matched), and `-minimal -asc
-int -errors -seed 7 golden lh 1` (the progress lines with `\r`, the defect volume's size line, the ASCII output).
The loop finder's odd shapes: small closed surfaces of high genus (an icosahedron divided 0 to 3 times, with up to 60
handles: two triangles taken out, their borders joined by six), whole and with half of their faces: every loop found
must be one ring of faces, and no search may crash or go on for ever.
Speed and memory are compared at the same thread count (the official program's library loops follow
`OMP_NUM_THREADS`).
