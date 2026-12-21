# `mris_remove_intersection` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.4-33: the command line, the removal, the three stand-alone options, what it prints and
writes, every message, the exit statuses, the defects with their switches and the validation plan, §9). Written by the
replica's author (track C, relay 69) as the spec writer: behaviour, maths, conventions and messages, for the clean
room, which works from this file, the library modules' specs and black-box runs of the official program only:

- `specs/freesurfer-surfio.md`: the surface read (§85) and written by its name (§82; the STL writer's answer, §70),
  the command lines a surface keeps (§8), the saved positions (§25), the neighbourhood sizes and their distances (§88),
  the discrete second fundamental form (§99), the marks, their dilation and inversion (§99, §138), the edge marks
  (§120.4), MRISlabel2Mask (§128.4), a vertex field into a volume (§130.1), the clusters (§132, their sorting §132.4),
  the self-intersection test and the marking of the intersections (§136.4, §136.5), the soap bubbles (§146), the
  removal of the intersections (§154.6);
- `specs/freesurfer-io.md`: the labels read (part 10), the tables of random colours (§69), the point sets (§81), the
  volumes written by name (MGZ and the others);
- `specs/freesurfer-core.md`: the version options (§13), the help's rendering, C's `atoi` and `sscanf`, the error
  messages and exit codes (`ErrorExit`), the diagnostic settings from the environment (§4).

Conventions: as `specs/freesurfer-surfio.md` §1 (`float` arithmetic single precision with one rounding per operation in
the order written; `double` unless named `float`; sums from 0 in vertex order; C's `printf` conversions). "Prints" is
standard output; "reports" is standard error. **(observed)** marks text taken from runs of the official program.

recon-all runs it twice per subject, after the topology fixer: `mris_remove_intersection ../surf/lh.orig
../surf/lh.orig` and the same with `rh` (the surface corrected in place).

## 1. The command line

`mris_remove_intersection [options] <surface in-file> <corrected surface out-file>`. The program first keeps its whole
command line for the output surface's list of command lines (added after the read). Then the version options
(`specs/freesurfer-core.md` §13: `--version` or `--all-info` as the only argument print and end with status 0; among
other arguments they print and are removed, and the run goes on; `-version` is taken as one too). The diagnostic flags
are set to "show" (`DIAG_SHOW`: the library's messages that depend on it are printed, §5) and the clock starts; then the
diagnostic settings from the environment (core §4). Then, while the next argument starts with `-`, one option: the text
after the first dash is compared, without regard to case, with the names of the table in order; when none matches,
its first character (upper-cased) decides (the last rows).

| Option | Values | Effect |
|---|---|---|
| `--help`, `--usage` | | the help (§10) on standard output, status 1 |
| `--version` | | the version line reported (`specs/freesurfer-core.md` §13), status 1 (reached only when the version options left it) |
| `-fill-holes` | | the holes of the intersection marks filled (§2), also for `-map` |
| `-no-fill-holes` | | the holes not filled (the default) |
| `-map` | surface map [mm] | stand-alone: §3 (the program ends there) |
| `-notches` | 8 to 10 values | stand-alone: §4 |
| `-remove-hah` | 6 values | stand-alone: §5 |
| first letter `V` | n | the diagnostic vertex (C's `atoi`; a diagnostic setting: never above 0 for the official program, §9) |
| first letter `?`, `H`, `U` | | the help, status 1 |
| anything else | | reports `unknown option <the argument as given>`, status 1 |

So `-verbose` and `-v` set the diagnostic vertex from the next argument, `-u`, `-h`, `-usage` (one dash) give the help, a lone `-` is an unknown option. The options apply in
order; a later `-fill-holes`/`-no-fill-holes` wins. With the diagnostic vertex `n >= 0`, the soap bubbles print their
per-vertex lines for that vertex (§146 of the surface spec).

**An option without its values** (`-V` last; `-map` with fewer than two values; `-notches` with fewer than eight;
`-remove-hah` with fewer than six): FS-1510. By default: `mris_remove_intersection: option <the argument as given>
needs <what it needs>` reported, status 1, nothing done. `reproduce`: FreeSurfer's order of work up to the first value it
dereferences and does not have, then a crash (status 139, standard output not yet written out lost: §6): `-V`: at once;
`-map` with no value: at once (the surface name missing); `-map surface`: after the marking and its line (the map's
name missing); `-notches` and `-remove-hah`: at the first missing value in the order of §4 and §5. Where FreeSurfer
reads a value past the end of the argument list (`-notches` with seven values: the cluster volume's name; `-remove-hah`
with four: the mask's name), it takes the process's environment strings; `reproduce` takes such a value as missing
(noted): `-notches` with seven values then writes neither output and prints `(null)` for both names; `-remove-hah` with
four crashes at the mask's write.

**The arguments after the options.** Fewer than two: the help, status 1. The first is the input surface, the second
the output; anything after them is ignored. The program's name in its messages is `argv[0]` as given (recon-all gives
`mris_remove_intersection`).

## 2. The default path

1. The surface read (surface spec §85, to tkregister space). None: the reader's messages, then the error
   `mris_remove_intersection: could not read surface file <input>` (`ErrorExit` with `ERROR_NOFILE`: status 255).
2. The command line added to the surface's list (surface spec §8).
3. The intersections marked (§136.5, holes filled with `-fill-holes`), then prints `Found <n> intersections` with `n`
   the vertices marked (not the faces).
4. The intersections removed (§154.6, holes filled with `-fill-holes`; nothing printed when none).
5. Prints `writing corrected surface to <output>`; the surface written by its name (§82). Its answer is not read: an
   output that cannot be written leaves the writer's messages and status 0 (FS-1509; by default status 1, after the
   line of step 6).
6. Reports `intersection removal took <h> hours` with `h` the milliseconds since the clock started, as an `int`,
   divided in `float` by `1000 * 60 * 60` and printed `%2.2f`.
7. Status 0.

Nothing else is written. The output may be the input's own name (recon-all's calls).

## 3. `-map <surface> <map> [<mm>]`

The surface read (§85; none: the reader's messages, status 1). With a third value (any argument after the map's name,
taken by C's `sscanf("%lf")`; a value it cannot read gives 0): prints `Projecting surface <mm %g> mm`, and each vertex
moves `mm` along its normal (`x = (float)(x + mm * nx)` in `double`, the same for `y`, `z`; the normals of the read).
The intersections marked (§136.5, holes filled when `-fill-holes` came before), then prints `Found <n> intersections`
(the vertices marked); the marks as a volume of one voxel per vertex (§130.1, field `marked`: a `float` volume of
`nvertices x 1 x 1`) written to `<map>` by its name; the writer's answer (0 on success) is the exit status. A fourth
value and beyond are ignored.

## 4. `-notches <surface> <mm> <k1> <label> <nmin> <nmax> <std> <point set> [<ocn> [<pial>]]`

In this order: the surface read (none: status 1); `<mm>`, `<k1>` (`%lf`); the label read (part 10 of the io spec; none:
its messages, status 1); `<nmin>`, `<nmax>` (`%d`; `<nmax>` -1 when it reads none); `<std>` (`%lf`). A number that
`sscanf` cannot read (for `<mm>`, `<k1>`, `<nmin>`, `<std>`) leaves a value that was never set (FS-1511): by default
`mris_remove_intersection: option -notches: <value> is not a number` reported, status 1; `reproduce` takes 0 (noted).
With a tenth value, the pial surface read (none: status 1). Then the notches (below). Then prints an empty line,
`fsvglrun freeview --hide-3d-slices -neuro-view -rotate-around-cursor -f <surface>:annot=<ocn> `, with a pial surface
also `-f <pial>:annot=<ocn> `, then `-c <point set>` and a new line, then an empty line; status 0 (a missing `<ocn>`
prints `(null)`). FS-1512: an output (the point set or the cluster volume) that cannot be written leaves status 0 (the
volume writer's messages; the point set's failure is silent); by default status 1 after the same lines.

**The notches.** In this order:

1. Prints `GetNotches(): <mm %g> <k1 %g> <nmin> <nmax> <std %g>`.
2. The neighbourhood set to 2 hops with their distances (§88); the discrete second fundamental form, unsigned (§99:
   each vertex's `k1`).
3. The positions saved; prints `Projecting surface <mm %g> mm`; each vertex moved `mm` along its normal (as in §3);
   the intersections marked with the holes filled (§136.5, always, whatever `-fill-holes` says); prints `Found <n>
   vertices with intersections` (the marked vertices); the positions restored.
4. The label's mask (§128.4, frame 0). A label vertex beyond the surface's: the mask's error on standard output and
   no mask (FS-1513): FreeSurfer goes on as if no label were given; by default `mris_remove_intersection: the label
   does not fit the surface (a vertex beyond its <n> vertices)` reported, status 1.
5. Every vertex's `val` set to 0; each marked vertex whose mask value (a `float`) is below 0.5, or whose `-k1` (a
   `float`, compared as a `double`) is below `<k1>`, unmarked; the others get `val` 1 and are counted; prints `Found <n>
   vertices with intersections`.
6. The clusters of `val` (§132: threshold 0.5, no upper threshold, positive sign, no minimum area); prints `Found <c>
   clusters`. Each vertex's cluster number (1 to `c`, 0 for none) is kept.
7. Per cluster, in `double`, over its vertices in vertex order: the sums of the normals (`nx`, `ny`, `nz`) and of the
   positions (from the pial surface's vertex of the same number when given). The normal sum divided by its length
   (`sqrt(nx*nx + ny*ny + nz*nz)`, in that order); the position sums divided by the member count: the centroid, kept
   in the cluster's summary as `float`s. A cluster vertex whose number the pial surface does not have (fewer vertices):
   FreeSurfer reads past the pial surface's vertices (FS-1514): by default `mris_remove_intersection: the pial surface
   has <m> vertices, fewer than the surface's <n>` reported, status 1; `reproduce` takes those coordinates as 0
   (noted).
8. Per cluster, in vertex order: `dot = nx*vx + ny*vy + nz*vz` (the unit normal sum against the vertex's normal); the
   sums of `dot` and `dot*dot`. The deviation: with more than two members, `sqrt((s2 - 2*m*s + n*m*m) / (n - 1))` with
   `m = s / n` (in that order: core's `sum2stddev`), else 0; kept as the cluster's `maxval` (a `float`); its clusterwise
   p-value `1 / (deviation + FLT_EPSILON)` (a `double`, `FLT_EPSILON` = 2^-23).
9. The summaries sorted (§132.4: by the clusterwise p-value, ascending, ties as §132.4 says).
10. In that order, each cluster with at least `<nmin>` members, at most `<nmax>` when `<nmax> > 0`, and `maxval` not
    below `<std>` (compared as `double`): prints `%3d %3d %4d  %6.4lf %6.4lf  %6.2lf %6.2lf %6.2lf` (its rank from 1,
    its cluster number, members, `maxval`, p-value, the centroid) and adds a point (index its rank from 0, count its
    members, value its `maxval`, coordinates the centroid's `float`s) to a point set whose space is `tkreg` (io §81).
11. The point set written to `<point set>` (io §81's JSON; when it cannot be opened, nothing written, silently).
12. With `<ocn>`: a volume of `int` voxels `nvertices x 1 x 1`, each vertex's voxel the rank (from 1) of its cluster
    among those kept, 0 elsewhere; a table of `kept + 1` random colours (io §69: made, then made unique with `kept + 1`
    tries; the random numbers drawn from the seed, `FREESURFER_SEED` when set, else the clock); written to `<ocn>` by
    its name (with an MGZ name, the table goes into the file).

## 5. `-remove-hah <surface> <angle> <ndil> <nsmooth> <out surface> <out mask>`

In this order: the surface read (none: status 1); `<angle>` (`%lf`), `<ndil>`, `<nsmooth>` (`%d`; a value `sscanf` cannot
read: FS-1511 as in §4); the edges whose hinge angle (degrees) is above `<angle>` marked (§120.4, metric 2, no mask,
holes filled: its messages); a negative answer ends with status 1. The marks as a volume (§130.1) written to `<out
mask>` (its answer not read: FS-1512 as in §4). Then the hinges removed:

1. Prints `MRISremoveHighAngleHinges(): <angle %g> 1 <ndil> <nsmooth> 5 100`.
2. The marks cleared; the edges marked again (as above); prints ` Found <n> vertices with high angle hinges` (`n` the
   edge marking's answer); 0: the end of the removal.
3. With `<ndil> > 0` the marks dilated `<ndil>` times. `old` = the surface's vertex count, `k` = 0, `stalls` = 0.
4. While `n > 0`: prints `k=<k> num=<n> =================================`. When `n >= old`: `stalls` + 1, prints `step
   <stalls> with no progress (num=<n>, old_num=<old>)`, and with `stalls > 5` the loop ends; otherwise `stalls` = 0.
   With `k > 100` the loop ends. Prints `  000: <n> high angle hinges ` (always `000`, a trailing blank); the marks
   inverted, the soap bubbles of the positions `<nsmooth>` times (§146: the marked vertices fixed); the marks cleared;
   `old = n`; the edges marked again (`n` its answer); dilated as in 3; `k` + 1.
5. Prints `  terminating search with <n> high angle hing vertices remaining`.

Standard output is flushed at each step of 4. Then the surface written to `<out surface>` by its name (§82): an answer
other than 0 is the exit status (the STL writer answers 1 when it succeeds: FS-1515, by default that is taken as
success). Then prints an empty line, `fsvglrun freeview --hide-3d-slices -neuro-view -rotate-around-cursor `, `-f
<surface>:overlay=<out mask> `, `-f <out surface>:overlay=<out mask> ` and a new line; status 0 (by default 1 when the mask
was not written).

## 6. Standard output and standard error

Standard error is written at once. Standard output is the C library's buffer (4,096 bytes to a pipe or a file): what was
not written out is lost when FreeSurfer crashes (FS-1510 with `reproduce`); a failed assertion of the library writes it
out first. So in a log of both streams the time line of §2 comes before the printed lines.

## 7. Exit statuses

0 on success (and for the version options alone; `-map` when the map was written); 1 for the help (every form),
`--version` among other arguments, an unknown option, a stand-alone option's surface or label that cannot be read, a
negative edge marking, and by default FS-1509 to FS-1514; 255 when the default path's input cannot be read; `-map`'s
writer's answer; `-remove-hah`'s surface writer's answer; the library's errors as `specs/freesurfer-core.md` gives them;
`reproduce`'s crashes 139 (FS-1510) and FS-1515's 1.

## 8. Threads

FreeSurfer runs the vertex normals of the read's metric properties on several threads (OpenMP); its results do not
depend on the count, and neither may the clean room's. Every other step is serial in FreeSurfer.

## 9. The defects (`larmorx_core::defects`)

FS-1509 to FS-1515 (the register's texts; their defaults and `reproduce` as above), with the library's FS-01 (an error
message's NUL byte), FS-03 (a failed assertion's status), FS-362 (an unreadable file taken as an icosahedron),
FS-914 and FS-916 (the hole filling's count and the ripped vertices' marks). Kept as FreeSurfer (rule C): `Found <n>
intersections` counts vertices, the removal's lines count faces; `-remove-hah` always fills holes and its step number
stays `000`; `-notches` always fills holes; `-map`'s projection takes 0 for a value it cannot read; `--help` ends with
status 1; `-version` is a version option.

## 10. What a run leaves

The output surface (the default path), the map (`-map`), the point set and the cluster volume (`-notches`), the output
surface and the mask (`-remove-hah`). Nothing else.

## 11. Validation plan (for the clean room)

- The 36 recorded calls (six classic and six v8 runs, the six classic runs again at one thread; both hemispheres; the
  replay tool on `oracles/freesurfer-8.2.0/runs/`): every surface the same as FreeSurfer's but its creation stamp and
  command-line records, in both modes (no defect is reached). One call (ds004173's left hemisphere) removes 156 faces'
  intersections without progress for 16 steps and restores the best positions **(observed)**.
- Black-box cases against the official program (one thread, `FREESURFER_SEED=1234`, the oracle-output cache): the
  surface of a 6 x 6 x 6 cube (two triangles per unit square), the cube with its top face's centre pushed through its
  bottom face, two such cubes overlapping; the default path on each, with `-fill-holes`, with `-V 0` and `-V -1`, to
  ASCII, in place; `-map` without and with a projection, without its map name and alone; `-notches` with a label of
  every vertex, with cluster limits and a pial surface, without the cluster volume, with a label beyond the surface, a
  missing label, outputs into a missing folder; `-remove-hah` to a triangle file, to STL, without the mask's name, with
  the mask into a missing folder, a missing surface; the help in five spellings, no argument, one, an unknown option,
  `-version`, `--version`, `-V` without its value, a missing input, an output into a missing folder. Compare the exit
  status, both streams (the time line's hours aside) and each output's bytes (a triangle file's `created by` line and
  its command-line record but the arguments aside). Never a diagnostic vertex above 0 (`-V` with 0, -1 or a name only),
  never `DIAG` or `DIAG_NO`. **(observed)** 38 of 38 identical for the replica with `reproduce`.
- Speed at 1, 4 and 8 threads against the official program (`OMP_NUM_THREADS`), alternating, on recorded calls; memory
  against the official program's peak (`tests/parity/test_memory_peak.py`'s rule).

## 12. The help text **(observed)**

The official program's standard output for `--help` (the same for `--usage`, `-h`, `-u`, `-?`, and for fewer than two
arguments), status 1, between the lines of `~~~` (tabs as in the output; several lines end with a blank):

~~~
				Help

NAME
	mris_remove_intersection

SYNOPSIS
	mris_remove_intersection [options] <surface in-file> <corrected 
	surface out-file>

DESCRIPTION
	

POSITIONAL ARGUMENTS
	<surface in-file>

	<corrected surface out-file>

OPTIONAL FLAGGED ARGUMENTS
	-fill-holes
		Fill any holes in the intersection mark map (and include them 
		in the fix); also applies to -map.

OPTIONAL FLAGGED ARGUMENTS
	-map surface mapfile.mgz (projdistmm) 
		Stand-alone flag to create a binary map of intersections. If 
		projdistmm is specified, then the surface is projected along 
		the normal 

OPTIONAL FLAGGED ARGUMENTS
	-notches insurf projdist(1) k1thresh(.05) label(cortex) nmin(3) 
	nmax(-1) stdthresh(.2) pointset ocn pial 
		Stand-alone option to map surface notches. pial optional 

OPTIONAL FLAGGED ARGUMENTS
	-remove-hah insurf anglethresh(100deg) ndil(3) nsmooth(75) outsurf 
	outmask 
		Stand-alone option to remove high-angle hinges. Suggested 
		params have not been optimized 

REPORTING
	Report bugs to <freesurfer@nmr.mgh.harvard.edu>


~~~
