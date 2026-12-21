# `mris_topo_fixer` (FreeSurfer 8.2.0): behaviour spec

Status: in progress (queue items 3.4-26 to 3.4-28; relay 74 of track D, part 1 of 3): the command line, the checks
before the defects are identified, and the loop finder's and disks' behaviour as the replica's unit probe compares
them. The defects' identification, the correction of each defect and the output follow in parts 2 and 3. Written by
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

(The replica ends there in part 1 with `... is not ported yet (larmorx)`; parts 2 and 3 complete this section.)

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

## 14. Validation plan (for the clean room)

Black-box, against the official program (never with `-V` or `-verbose`, never with `DIAG` in the environment): a
subject folder holding a recorded head's `lh.orig.nofix`, its `lh.qsphere.nofix` as `lh.qsphere`, `brain.mgz` and
`wm.mgz`; recon-all's call (`-orig_name orig.nofix -out_name orig.premesh -mgz -warnings -seed 1234 <subject> lh`:
2.8 minutes at one thread on ds000005-sub-01, 19 defects **(observed)**); a surface of Euler number 2 (fsaverage4's
`lh.white` as `lh.orig`); every option with its message; the three exits of status 1; missing values; an unknown
input; one argument; a self-intersecting surface (one vertex moved to the centroid); no `SUBJECTS_DIR` and a long
one. Every stream, status and file compared (`<hemi>.input`, later `<hemi>.defects` and the output).
