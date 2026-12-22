# `mris_topo_fixer` (FreeSurfer 8.2.0): behaviour spec

Status: in progress (queue items 3.4-26 to 3.4-28; relays 74 and 75 of track D, part 1 of 3): the command line, the
checks before the defects, their identification and `<hemi>.defects`, and the loop finder's and disks' behaviour as
the replica's unit probe compares them. The correction of each defect and the output follow in parts 2 and 3. Written by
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
   surface) is read with 10 % more room; prints `reading input surface <name>...` first. Unreadable: the read's own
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
   originals back, and only the largest component kept. One: `   The original surface has one component`.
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
        mrisSegmentConnectedComponents`, status 252, as every error of this step);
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

(The replica ends there with `... is not ported yet (larmorx)`; parts 2 and 3 complete this section.)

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
The loop finder (a fast marching front from a seed face over a defect's faces, ordered by the summed distances
between face centroids, smallest first; two fronts' race when it meets itself; the loops extracted, simplified and
ordered) is compared by the unit probe only (its tie order is that of a binary heap with C++'s standard library's
sift rules; the details come with part 2).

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

## 14. Validation plan (for the clean room)

Black-box, against the official program (never with `-V` or `-verbose`, never with `DIAG` in the environment): a
subject folder holding a recorded head's `lh.orig.nofix`, its `lh.qsphere.nofix` as `lh.qsphere`, `brain.mgz` and
`wm.mgz`; recon-all's call (`-orig_name orig.nofix -out_name orig.premesh -mgz -warnings -seed 1234 <subject> lh`:
2.8 minutes at one thread on ds000005-sub-01, 19 defects **(observed)**); a surface of Euler number 2 (fsaverage4's
`lh.white` as `lh.orig`); every option with its message; the three exits of status 1; missing values; an unknown
input; one argument; a self-intersecting surface (one vertex moved to the centroid); no `SUBJECTS_DIR` and a long
one. Every stream, status and file compared (`<hemi>.input`, `<hemi>.defects`, later the output). The overlap case:
the same subject with its surface and sphere renumbered alike (the vertices beyond 18 degrees from a sphere vertex 67
degrees from every defect first, in their order, then the rest by increasing angle) and the sphere folded there (each
vertex turned towards or away from that centre, its distance to the sphere's mean point kept: polar angles 10 to 16
degrees mapped 10 -> 14 -> 12 -> 16 piecewise linearly, and 0 to 4 degrees mapped 0 -> 8/3 -> 4/3 -> 4): a small
defect inside a ring-shaped later one.
