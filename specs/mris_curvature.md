# `mris_curvature` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-12: the command line, the surface and patch reads, the
neighbourhoods, the curvatures and their outputs, the `-curvs` family, every message, the exit statuses, the defects
with their switches and the validation plan, §10; `-param`, §6, reads the map as `specs/mrisp_paint.md` §3 says). Written by the replica's author (track F, relay 1) as the spec writer: behaviour, maths, conventions and
messages, for the clean room, which works from this file, the library modules' specs and black-box runs of the
official program only:

- `specs/freesurfer-surfio.md`: the surface read and its formats' messages, the patch read, the neighbourhood sizes
  and distances, the sampled long-range neighbourhoods (`MRISsampleAtEachDistance`, with the random draws of
  `specs/freesurfer-core.md`), the canonical and original coordinates, the second fundamental form (§103: the
  thresholded form, its `[####]` progress lines and `deltaViolations`; the discrete form, §0 of its section), the
  curvature indices, the total variation, the curvature selections (ratio, contrast, difference, maximum, minimum,
  stretch, negative, Gaussian, mean), the averaging, the normalization (mean or median), the histogram threshold,
  the curvature writer (new curvature format, or a volume for `.mgz`), the surface's fields copied into a volume;
- `specs/freesurfer-io.md`: writing a volume (`.mgz`);
- `specs/freesurfer-core.md`: the version options (§13), the help's rendering, C's `atoi`, `atol`, `atof`,
  `sscanf("%d")`, the random seed (`setRandomSeed`; `FREESURFER_SEED`; an unseeded draw: FS-04), the error messages
  and exit codes (`ErrorExit`), the diagnostic settings from the environment (§4).

Conventions: as `specs/freesurfer-surfio.md` §1. "Prints" is standard output; "reports" is standard error.
**(observed)** marks text taken from runs of the official program.

recon-all runs it four times per subject: `mris_curvature -w -seed 1234 lh.white.preaparc` (after the white surface)
and `mris_curvature -seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 lh.inflated` (after the inflation), and the
same with `rh`, in the subject's `surf` folder. They write `<surf>.H` and `<surf>.K`.

## 1. The command line

The version options first (`--version` or `--all-info` among the arguments: the version report; when they were the
only arguments, status 0). Then the options while the next argument starts with `-`; each option is the argument
without its first `-` (so `--x` is `-x`'s option `-x`), compared **without case**:

| option | values | effect |
|---|---|---|
| `-help`, `-usage` (as `--help`, `--usage`) | | the help (§11), status 1 |
| `distances`, `vnum` | `<n> <k>` | `atoi` each: sample `k` neighbours at each of `1..n` hops (`MRISsampleAtEachDistance`); reports `sampling <k> neighbors out to a distance of <n> mm` |
| `distance` | `<mm>` | `atof` (kept as float): the neighbours within that distance on the sphere (§4); reports `sampling neighbors out to <mm %f> mm` |
| `diff`, `ratio` (or `defect`), `contrast`, `neg`, `max`, `min`, `stretch` | | the output of that kind (§5) |
| `mgh`, `-mgh`, `mgz`, `-mgz` | | the Gaussian and mean curvatures written as `.mgz` volumes; prints `appending .mgz to output files to change type` |
| `suffix` | `<s>` | a suffix inserted after the input's name in every output name; prints `appending suffix <s> to output names` (`(null)` when missing) |
| `median` | | median normalization; prints `using median normalization for curvature` |
| `thresh` | `<p>` | `atof`: the curvature threshold (§5); prints `thresholding curvature at <100 p %2.2f>% level` |
| `param` | `<file>` | reports `using parameterization file <file>` (`(null)` when missing); §6 |
| `curvs`, `H`, `K`, `k1`, `k2`, `k1k2` | `<surf> <nbrhdsize> <base>` | a program of its own (§7) |
| `nparam` | `<arg>` | its argument is cut at its first `#` in place (the number after it is the parameterization's frame) and **not taken**: the cut argument is looked at next as an option or the surface (rule C) |
| `-version` | | the version reported, status 1 |
| `nbrs` | `<n>` | `atoi`: the neighbourhood size (2 by default); reports `using neighborhood size=<n>` |
| `seed` | `<n>` | `setRandomSeed(atol(n))`; reports `setting seed for random number generator to <atoi(n)>` |

Otherwise by the option's first character (upper-cased): `N` normalize (reports `normalizing curvature values.`),
`P` the input is a patch, `A <n>` average the curvatures `atoi(n)` times (reports `averaging curvature patterns <n>
times.`), `V <n>` the diagnostic vertex, `W` write the Gaussian and mean curvatures, `?`, `H`, `U` the help (status 1);
anything else reports `unknown option <argument>`, status 1 (`-` alone too). So `-h` and `-k` are `-H` and `-K` of the
`-curvs` family, not the help. An option's values are the next arguments whatever they are; a missing numeric value:
FS-1608 (§8). Options after the surface are not looked at; arguments after the surface are ignored.

No surface left: the help, status 1.

## 2. The input

The surface name's folder (`path`, `.` when it has none) and last part (`name`). `name` without a dot: FS-1605.
The hemisphere is the two characters before `name`'s first dot (FS-1606 when the dot is one of the first two).
Without `-p` the surface is read (failure: `<prog>: could not read surface file <name>`, status as `ErrorExit`). With
`-p`, `<path>/<hemi>.orig` is read fast (failure: the same message naming the patch), then the patch (failure:
`<prog>: could not read patch file <name>`). A name of 1,024 bytes or more is cut to 1,023 with `main: Truncation on
line 125` reported (FreeSurfer's behaviour, kept).

## 3. The neighbourhoods

The neighbourhood size and distances set (`-nbrs`, 2 by default). With `-distances n k` (n > 0) the long-range
neighbours sampled (random draws: with `-seed` reproducible; without, FS-04; once the smallest angle between a ring's accepted draws is below 2^-23, every further draw is taken, one in the same place as another too).

## 4. `-distance <mm>` (when above 0)

The metric properties stored; the canonical coordinates read from `<path>/<hemi>.sphere` (failure: `<prog>: could
not read canonical coordinates from ?h.sphere`, `ErrorExit` with `ERROR_NOFILE`); the current coordinates saved as
original, the canonical made current, the metric properties computed, the brain scaled by `sqrt(orig_area /
total_area)` (both `float`, the quotient and its square root in `float`; about the middle of its box), saved as canonical, the original made
current again, the properties computed; then for every vertex not ripped: the neighbourhood reset to its largest
size (3 hops at most; what `-distances` drew before is gone), its current neighbours (all `vtotal`) listed and marked, then repeatedly every unmarked direct neighbour
(`vnum`) of a listed vertex whose canonical distance (`sqrt(dx*dx + dy*dy + dz*dz)` in `float`) is below `mm`
appended and marked, in the listed neighbours' order and each one's own (a vertex appended is itself looked at in the same pass), until a pass adds none. The vertex itself is reached through its neighbours and listed too
(rule C, kept). A list reaching 5,000 prints `max nbrs 5000 exceeded at vertex <vno>` (the first time only) and stops
(FS-1604). **A sphere that is not there** (FS-2261): FreeSurfer does not stop: after the reader's messages every canonical place is the origin (moved a little for want of a normal, `specs/freesurfer-surfio.md` §40), so chance decides the neighbours, status 0; by default the message above, status 255. The list replaces the vertex's neighbours; the marks are cleared.

## 5. The curvatures and the outputs

Without `-param`: the second fundamental form thresholded at `-thresh`'s value (-1 by default); reported `total
integrated curvature = <(float)(Ktotal / 4pi) %2.3f>*4pi (<(float)Ktotal %2.3f>) --> <nint(1 - Ktotal / 4pi)>
handles` (4pi in double); the curvature indices and the total variation, reported `ICI = <%2.1f>, FI = <%2.1f>,
variation=<%2.3f>`. Then, in this order, each kind asked for (the curvature selected, averaged `-a` times, normalized
where marked * and `-n` is given, written; a name `<path>/<name><suffix>.<kind>`, cut at 1,023 bytes with `main:
Truncation on line <L>`):

| kind | selection | normalized | reports | line L |
|---|---|---|---|---|
| `diff` | `|k1 - k2|` | no | `writing curvature difference to <file>...`, `done.` | 230 |
| `ratio` | the curvature ratio | * | `writing curvature ratio to ...`, `done.` | 246 |
| `contrast` | the curvature contrast | * | `writing curvature contrast to ...`, `done.` | 262 |
| `neg` | (a patch's status set to plane first; the metric properties computed; negative faces counted) the negative curvature | no | `writing negative vertex curvature to ...`, `<n> negative triangles`, `done.`; then **prints** each unripped vertex with a face of negative area, one number per line | 281 |
| `max`, `min` | the larger, smaller principal curvature (`max` prints the range the library reports, `kmin = ..., kmax = ...`; `min` nothing) | * | `writing curvature maxima to ...` / `minima`, `done.` | 325, 342 |
| `stretch` | (the original properties read: the `smoothwm` surface beside it; none: FS-2260) the stretch, with a scale of 1: the total area kept is the present surface's (`smoothwm` is measured as a patch: a vertex without a normal is moved within a plane, no face turned round) | * | `writing curvature stretch to ...`, `done.` | 360 |
| `-w` | the Gaussian curvature; with `-thresh` above 0 its histogram threshold; averaged; reported `writing Gaussian curvature to <path>/<name><suffix>.K<type>...`; normalized with `-n`; written twice (with and without the curvature name `<name><suffix>.K<type>`); then the mean curvature the same way, reported `done.` and `writing mean curvature to ...H<type>...`, its curvature name **printed**, written (a failure ends with status 1) | | | 377, 401 |

`<type>` is `.mgz` with `-mgz`, else nothing. Each `writing ...` line ends with a new line, `done.` stands on its own. Each write that fails (other than the mean curvature's): FS-1607 (the Gaussian map is written twice, so what its writer says comes twice).

Last, prints `mris_curvature done.`; status 0.

## 6. `-param <file>`

The map on the sphere in `<file>` is read (`specs/mrisp_paint.md` §3: a TIFF's pages or a volume's slices as frames; **for a TIFF alone** the last `#<n>`
of the name is cut off: the pages from `n` on are the frames, all of them for `n` below 0, none for `n` equal to their count, and beyond it `ImageAlloc: could not allocate <rows>x<cols> buffer`, status 0: FS-864; any other name is used whole) and sampled at the surface's vertices (§3 there): its frame 0, or with
`-nparam`'s `#<n>` the frame `n`, normalized by the root of the next frame's sample when `-nparam` was given; then normalized
with `-n` (or `-median`), not averaged. Reports `writing parameterized curvature to <path>/<name><suffix>.param...` (with a line end), writes it
(FS-1607), reports `done.`; prints `mris_curvature done.`; no other output is written. A file that cannot be read: FS-1622. The
map's own refusals: FS-1614 to FS-1616.

## 7. The `-curvs` family

`-curvs`, `-H`, `-K`, `-k1`, `-k2`, `-k1k2 <surf> <nbrhdsize> <base>`: the surface read (none: status 1); the size read
with `sscanf("%d")` (FS-1609 when it does not read), printed `nbrhdsize <n>`; the neighbourhood set to it; the
discrete second fundamental form (unsigned); then the volumes `<base>.H.mgz` (`curvs`, `H`), `<base>.K.mgz`
(`curvs`, `K`), `<base>.k1.mgz` (`curvs`, `k1`, `k1k2`), `<base>.k2.mgz` (`curvs`, `k2`, `k1k2`): the field copied
into a volume of one voxel per vertex and written (a write that fails ends with its error code as the status).
Status 0. A name of 2,000 bytes or more: FS-1610.

## 8. The defects (`larmorx_core::defects`)

- FS-1604: `-distance`'s list stops at 5,000 in both modes (FreeSurfer writes past its room), noted.
- FS-1605: a name without a dot: FreeSurfer's message `<prog>: could not scan hemisphere from '<bytes>'` holds memory
  contents **(observed: two bytes)**; larmorx names the input by default, nothing in `reproduce`. Status as
  `ErrorExit(ERROR_BADPARM)` (252).
- FS-1606: with `-p`, a first dot at byte 0 or 1: FreeSurfer's hemisphere holds bytes from before the name (observed:
  none, so `./.orig` is read); larmorx takes the part before the dot, in both modes, noted.
- FS-1607: an output other than the mean curvature that cannot be written: FreeSurfer goes on (status 0); larmorx ends
  with status 1 by default after the writer's messages; `reproduce` goes on.
- FS-1608: a numeric value missing at the end of the arguments (`-distances` with one or none, `-distance`,
  `-thresh`, `-nbrs`, `-seed`, `-a`, `-v`, `-nparam`, the `-curvs` family's surface or size): FreeSurfer crashes
  (status 139, its standard output lost); larmorx reports `mris_curvature: option <opt> needs <what>`, status 1;
  `reproduce` the crash. A missing `-curvs` base name: FreeSurfer writes `(null).<kind>.mgz`; larmorx's default
  reports it, status 1.
- FS-1609: `-curvs`'s size that does not read: FreeSurfer uses memory contents; larmorx reports `mris_curvature:
  <opt>: the neighbourhood size <s> is not a number`, status 1; `reproduce` uses 0, noted.
- FS-2260: `-stretch` without the `smoothwm` surface: FreeSurfer crashes (status 139) after the reader's messages; larmorx ends with
  status 1; `reproduce` the crash.
- FS-2261: `-distance` without the sphere (§4).
- FS-1622: `-param` with a file that cannot be read: FreeSurfer crashes (status 139) after the reader's messages; larmorx
  reports `mris_curvature: could not read the parameterization <file>`, status 1; `reproduce` the crash.
- FS-1610: a `-curvs` output name of 2,000 bytes or more: FreeSurfer aborts (status 134); larmorx uses it whole;
  `reproduce` the abort.
- The library's: FS-04 (unseeded draws: the clock in FreeSurfer, -1 by default in larmorx), FS-221 and FS-249 (long
  file names), the sampled distances' FS-974 to FS-977.

Kept as FreeSurfer (rule C): `-nparam` not taking its argument; `-h`/`-k` being curvature options; a vertex listed in
its own `-distance` neighbourhood; truncated output names; `-suffix`/`-param` without a value ending with the help.

## 9. Threads

FreeSurfer runs the surface read's and the metric properties' loops on its OpenMP threads (`OMP_NUM_THREADS`); the
sampled distances and the curvatures are serial. Its results do not depend on the count **(observed: the files of
recon-all's calls recorded at 4 threads equal the replica's at one)**, and neither may the clean room's.

## 10. Validation plan (for the clean room)

- The 72 recorded calls (six classic and six v8 runs, the six classic runs again at one thread; both hemispheres;
  both calls): the files each run left, byte for byte **(observed: 72 of 72 reproduced by the replica)**; the
  official program's two streams on the white call of every run and the inflated call of every sixth run.
- Black-box cases against the official program (one thread, the oracle-output cache) on surfaces made with exact
  arithmetic: the boundary of a ball of unit voxels (radius 5, corners in whole steps; two triangles per face,
  outward), the same with each corner moved onto the sphere of radius 5 in quarter steps, a patch of it without the
  top cap; recon-all's two calls; `-diff -ratio -contrast -neg -max -min -suffix .s`; `-defect -a 2 -N -median -max
  -MIN`; `-stretch -w` (with `lh.smoothwm` beside); `-mgz -w -thresh 0.9`; `--mgh -w -n -thresh 0`; `-nbrs 3`; `-vnum 4
  6 -seed -7`; `-distance 2.5` (with `lh.sphere` beside); `-p -w -neg` on the patch (with `lh.orig`); `-curvs`, `-k`,
  `-k1K2` (with an extra argument), `-H` of a missing surface; `-nparam lh.ball#2 -w`; `-param` on 8 by 16 maps (a TIFF of four
  float pages, from its page 2 too; an MGH volume normalized with `-nparam -n#4`; a missing file; no value); the help forms (no argument,
  `-?`, `-u`, `--help`, `-help`, `--usage`); `--version` alone and before a surface; `---version`; `-x`; `-`; a
  missing surface; `-w` alone; `-suffix` alone; extra arguments; `-a` after the surface (ignored), `-a`, `-distances
  3` and `-curvs lh.ball` without their values (FS-1608: crashes). Compare the exit status, both streams and each
  output's bytes. **(observed: 41 of 41 identical for the replica with `reproduce`)**. Unseeded sampled distances are
  not comparable (FS-04: FreeSurfer's clock).
- Linux-only cases: a suffix through a file (FS-1607, with `-diff` and with `-w`), `-H` names of 1,023 and 2,000 bytes
  made of `./` (FS-1610 at 2,000); FreeSurfer's text for a name without a dot (FS-1605) and a patch name `.patch`
  (FS-1606), shown.
- Speed at 1, 4 and 8 threads against the official program (`OMP_NUM_THREADS`), alternating, on recorded calls;
  memory against the official program's peak (`tests/parity/test_memory_peak.py`'s rule).

## 11. The help text

The help is FreeSurfer's `mris_curvature.help.xml` rendered as `specs/freesurfer-core.md` says (`outputHelpXml`); its
text **(observed)**, the official program's standard output for `-?` (tabs as printed):

````
				Help

NAME
	mris_curvature

SYNOPSIS
	mris_curvature [<options>] insurf

DESCRIPTION
	This program will compute the second fundamental form of a cortical 
	surface. It will create two new files <hemi>.<surface>.H and 
	<hemi>.<surface>.K with the mean and Gaussian curvature respectively. 
	When neighrhood size is asked for below, typical value is 2.

POSITIONAL ARGUMENTS
	<insurf>
		input surface file

REQUIRED FLAGGED ARGUMENTS
	None.

OPTIONAL FLAGGED ARGUMENTS
	-w
		save curvature files (will only generate screen output without
		this option)

	-max
		save  1st (max) principal curvature in ?h.<surface>.max file

	-mgh
		save outputs in .mgz format

	-min
		save  2nd (min) principal curvature in ?h.<surface>.min file

	-a <avgs>
		perform <avgs> iterative averages of curvature measure before 
		saving

	-nbrs <nbrs>
		set neighborhood size to nbrs 

	-seed N
		set random number generator to seed N

	-curvs surf nbrhdsize stem
		Stand-alone option to save H (mean), K (gaussian), k1, and k2 
		curvatures to stem.{curvname}.mgz

	-H surf nbrhdsize stem
		Stand-alone option to save H mean curvature to stem.H.mgz

	-K surf nbrhdsize stem
		Stand-alone option to save K gaussian curvature to stem.K.mgz

	-k1 surf nbrhdsize stem
		Stand-alone option to save k1 (primary principle) curvature to
		stem.k1.mgz. nbrhdsize typically is 2.

	-k2 surf nbrhdsize stem
		Stand-alone option to save k2 (secondary principle) curvature 
		to stem.k2.mgz. nbrhdsize typically is 2. 

	-k1k2 surf nbrhdsize stem
		Stand-alone option to save k1 and k2 curvature to 
		stem.{k1,k2}.mgz 

OUTPUTS
	insurf.h
		mean curvature file

	insurf.K
		gaussian curvature file

EXAMPLE 1
	mris_curvature lh.pial
	Compute the curvature and do not produce output files. 

EXAMPLE 2
	mris_curvature -w -a 10 lh.pial
	Smooth 10 iterations and produce output files.

REPORTING
	Report bugs to <freesurfer@nmr.mgh.harvard.edu>


````
