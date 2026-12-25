# `mris_smooth` (FreeSurfer 8.2.0): behaviour spec

Status: complete for the replica's scope (queue item 3.4-15: the command line, the three smoothing paths, what it
prints and writes, every message, the exit statuses, the defects with their switches and the validation plan, §11).
Written by the replica's author (track D, relay 67) as the spec writer: behaviour, maths, conventions and messages,
for the clean room, which works from this file, the library modules' specs and black-box runs of the official
program only:

- `specs/freesurfer-surfio.md`: the surface record (§2), the averaging of positions (§18), the metric properties
  (§38-46; stored, §28), the vertex spacing statistics and the curvature's normalisation (§94), the saved positions
  and the smoothed normals (§97, §102.1), the marks and their dilation (§99.2, §138), the curvature choices (§102),
  the second fundamental form (§103), the gradients' averaging (§104.1), the curvature averaging (§116), the
  neighbourhood sizes and their distances (§88), the surface read (§85, §86) and written by its name (§82), the
  curvature, area and mark files (§122, §134.3), the soap bubbles (§146.1), the command lines a surface keeps (§8),
  the triangle links (§144), the distances freed (§15), the projection back onto a surface's kind (§154);
- `specs/freesurfer-core.md`: the version options, the help, the random seed, C's `atoi`/`atof`, `nint`, the error
  messages and exit codes, the failed assertion;
- `specs/freesurfer-maths.md`: §5 the histograms.

Conventions: as `specs/freesurfer-surfio.md` §1 (`float` arithmetic single precision with one rounding per operation
in the order written; `double` unless named `float`; sums from 0 in vertex or neighbour order; C's `printf`
conversions). "Prints" is standard output; "reports" is standard error. A vertex's 1-hop neighbours are the first
`vnum` entries of its neighbour list, all its neighbours in use the first `vtotal` (§5 of the surface spec).
**(observed)** marks numbers taken from runs of the official program.

recon-all runs it four times per subject: `mris_smooth -nw -seed 1234 ../surf/lh.orig.nofix
../surf/lh.smoothwm.nofix` and `mris_smooth -n 3 -nw -seed 1234 ../surf/lh.white.preaparc ../surf/lh.smoothwm`, and
the same for `rh`.

## 1. The command line

`mris_smooth [options] <input surface> <output surface>`. The program first keeps its whole command line for the
output surface's list of command lines (§8 of the surface spec, added after the read). Then the version options
(`specs/freesurfer-core.md`: `--version` or `--all-info` as the only argument print and end with status 0). Then,
while the next argument starts with `-`, one option: the text after the first dash is compared, without regard to
case and not changed, with the names of the table in order; when none matches, its first character (upper-cased)
decides (the last rows). Values are the arguments after the option, read with C's `atoi`/`atof`.

| Option | Values | Effect | Message (at once) |
|---|---|---|---|
| `--help`, `--usage` | | the help (§12) on standard output, status 1 | |
| `--version` (not as the only argument) | | the version line (`specs/freesurfer-core.md`) reported, status 1 | |
| `-nbrs` | n | the neighbourhood size (default 2) | reports `using neighborhood size = <n>` |
| `-normalize` | | the mean curvature normalised before it is written (§3) | |
| `-nw` | | no curvature or area file written | |
| `-gt` | t | the Gaussian threshold path (§4) for `t > 0` | prints `applying Gaussian smoothing to %2.5f% of the surface` (`100 - 100 t`) |
| `-seed` | n | the random seed set (`specs/freesurfer-core.md`; nothing in the run draws from it) | reports `setting seed for random number generator to <atoi(n)>` |
| `-area` | | nothing else | prints `normalizing area after smoothing` |
| first letter `M` | m | the momentum of the `-g` path (default 0, kept as `float`) | prints `using momentum = %2.2f` |
| first letter `G` | norm steps | the Gaussian curvature path (§5) for `norm > 0`; `steps` its averages | prints `using Gaussian curvature smoothing with norm %2.2f with %d smooth steps` |
| first letter `D` | n | the marks' dilations of the `-gt` path (default 5) | prints `dilating smoothing neighborhood <n> times before smoothing` |
| first letter `V` | n | the vertex to debug (a diagnostic setting: never give it to the official program, §11) | prints `debugging vertex <n>` |
| first letter `W` | n | snapshots every `n` iterations of the `-g` path, and the diagnostic bit that writes files (never give it to the official program, §11) | prints `writing out snapshots every <n> iterations` |
| first letter `?`, `H`, `U` | | the help, status 1 | |
| first letter `R` | | the brain's area rescaled after smoothing (§3) | reports `rescaling brain area after smoothing...` |
| first letter `B` | name | the area file's name (default `area`) | |
| first letter `C` | name | the curvature file's name (default `curv`) | |
| first letter `N` | n | the iterations (default 10) | reports `smoothing for <n> iterations` |
| first letter `P` | n | the passes of the `-gt` path (default 1) | reports `smoothing for <n> passes` |
| first letter `A` | n | the curvature's averages (default 10) | reports `averaging curvature for <n> iterations` |
| anything else | | reports `unknown option <the argument as given>`, status 1 | |

So `-uns` and `-help` (one dash) give the help, `-n`, `-nfoo` set the iterations, `-c`, `-curv` the curvature name;
a lone `-` is an unknown option (`unknown option -`). Later options win over earlier ones of the same kind. Each
message is printed when its option is read, in the order of the options.

**An option without its value** (`-n`, `-g 20`, ... as the last arguments): FreeSurfer reads past its arguments and
crashes (status 139, standard output lost: FS-1138). By default: `mris_smooth: option <the argument as given> needs a
value` reported, then the help (§12), status 1; `reproduce`: status 139 and nothing on standard output.

**A name of 1,024 bytes or more** for `-b` or `-c`: FreeSurfer aborts at once (`*** buffer overflow detected ***:
terminated` reported, status 134, standard output lost: FS-1139). By default the name is taken whole; `reproduce`
the abort.

**The arguments after the options.** Fewer than two: the help (§12), status 1. The first is the input surface, the
second the output; anything after them is ignored. The output's folder is the part of its name before the last `/`
(`.` when there is none); it is used only in the "writing smoothed ..." lines (§3). An output name of 1,024 bytes or
more: FreeSurfer copies its folder past a 1,024-byte buffer (FS-134); both modes take it whole, with a notice.

## 2. The surface read

The input is read as `specs/freesurfer-surfio.md` §85 reads a surface (any format it takes; the neighbourhood the
read gives). None: `mris_smooth: could not read surface file <name>` as `specs/freesurfer-core.md`'s error
(`ERROR_NOFILE`, status 255; the reader's own lines before it). Then the command line is added to the surface's
list, the triangle links removed (§144), and `smoothing surface tessellation for <iterations> iterations...` reported.
Then: the metric properties computed (§38) and stored (§28), the neighbourhood set to `nbrs` hops with its distances
(§88; a size outside 1 to 3 is the library's failed assertion `1 <= nsize && nsize < 4`, which ends the program:
status 1 by default, 139 with `reproduce`, FS-03), the second fundamental form computed (§103, no outlier removal).

## 3. The default path

Without `-gt` (a threshold of 0 or less) and without `-g` (a norm of 0 or less):

1. The positions averaged `iterations` times with each vertex itself included (§18, the first form: nothing for 0
   or less).
2. `smoothing complete - recomputing first and second fundamental forms...` reported; the metric properties computed;
   with `-r` the surface scaled about the middle of its box (`specs/freesurfer-surfio.md` §16) by `s = sqrt(orig_area ⊘ (total_area ⊕ neg_area))` (in `float`; the
   surface's totals, `orig_area` the total area the stored metric properties of §2 kept, §28) on each axis, then the
   metric properties computed again.
3. The second fundamental form computed (§103); the mean curvature made the vertices' curvature (§102); the
   curvature averaged `averages` times (§116; nothing for 0 or less); with `-normalize` the curvature normalised with
   the mean norm (§94's normalisation, its first kind). With `-nw` too, though nothing is written: the normalisation's line is printed.
4. Unless `-nw`: the curvature file and the area file written beside the **input** surface (§122 and §134.3 with a
   name without a folder: the surface's own folder), named `<hemi>.<curvature name>` and `<hemi>.<area name>`, where
   `<hemi>` is `lh` for a surface of the left hemisphere and `rh` for any other (a surface whose name holds neither
   gives `rh`). Before each, reported: `writing smoothed curvature to <output folder>/<file name>` and `writing
   smoothed area to <output folder>/<file name>` (the output's folder, although the file goes beside the input: kept,
   rule C). A `<hemi>.<name>` of 1,024 bytes or more is cut to its first 1,023 bytes with `main: Truncation on line
   348` (the curvature; with `-nw` too) or `main: Truncation on line 358` (the area; not with `-nw`) reported first.
5. The surface written to the output name in the format its name gives (§82). Status 0.

A curvature or area file that cannot be written is the library's failure (its message, its status). A **surface** that cannot be written gives its writer's messages and status 0 in FreeSurfer (FS-1884; observed): status 1 by default (rule A), 0 with `reproduce`.

## 4. The Gaussian threshold path (`-gt t`, `t > 0`)

After §2: the Gaussian curvature made the vertices' curvature (§102). The threshold `kthresh` (below) printed as
`setting curvature threshold to %2.3f`. Then `passes` times: every mark cleared, the second fundamental form
computed, the Gaussian curvature made the curvature, each vertex (ripped ones too) whose `|K|` (the `float`
magnitude, as a double) is at least `kthresh` marked 1 and counted, `smoothing <count> marked vertices` printed; the
marks dilated `dilates` times (§99.2); the marks inverted (§138: marked vertices unmarked and the others marked 1);
the soap bubble of the vertex positions, 1000 rounds (§146.1). Then `writing smoothed surface to <output>` printed,
the surface written (§82), status 0: no curvature or area file.

**The threshold** (with `pct = t`): over the unripped vertices, the smallest and
largest `|K|`, each taken as at most 100 (`min`, `max`, from `1e10` and `-1e10`); a 1,000-bin histogram initialised
over `[min, max]` (`specs/freesurfer-maths.md` §5, its init); every unripped vertex's `|K|` (as a `float`, not
limited) added as one sample (its add-sample rule, including FS-20); the histogram's cumulative form made; the
value of the bin whose cumulative count is nearest `pct` (its find-bin-with-count rule) is `kthresh`.

## 5. The Gaussian curvature path (`-g norm steps`, `norm > 0`)

After §2. The iteration number `i` runs on from pass to pass (starting at 0); the averages `a` start at `steps`.
Each pass runs `iterations` iterations; each iteration:

1. The metric properties computed; the positions saved (§97's temporary set).
2. Five times: the positions averaged twice (§18), the metric properties computed, the second fundamental form, the
   histogram threshold (below) with `pct = (nvertices - 20) ⊘ nvertices` (in `float`).
3. The positions restored; the metric properties computed; the normals smoothed `a` times (§102.1); every mark
   cleared; the Gaussian threshold (below) with 10 and 50; the second fundamental form; the histogram threshold as in
   2; the Gaussian threshold with 10 and 50 again.
4. With `-w n` (`n > 0`) and `i` a multiple of `n`: a snapshot (below).
5. 11 steps (`5 × nint(1 / 0.5) + 1`), each: the marked spring term (below, weight 1); the gradients averaged `a`
   times (§104.1); the momentum time step (below; `dt` 0.5, the momentum, `n_averages = a`); the gradients cleared
   (`dx dy dz` 0); the metric properties computed; the normals smoothed `a` times; every vertex's `K` set to `1 /
   marked` (in double, stored as `float`) when it is marked above 0, else 0.

After the pass the gradients are cleared and:

- when `a` is exactly 2 (a last-stage pass): the first five such passes each print five lines,
  `------------------------------------------------------` twice, `------------------ pass <k> (num=<count>)
  ------------------` (`k` 1 to 5, `count` the vertices, ripped ones too, whose `|k1|` and `|k2|` both exceed 2),
  and the rule twice again, and set `a` back to `steps`; the sixth ends the path;
- otherwise `a` is halved (C's integer division) and `----------------- setting avgs to <a> -----------------`
  printed.

So `steps` 2 gives six passes, all with averages 2; `steps` 4 gives twelve, alternating 4 and 2 (six lines `setting
avgs to 2`, five pass blocks); 8 gives eighteen, the cycle 8, 4, 2 six times; and so on. A start whose halving never
gives exactly 2 (3, 5, 6, 7, 0, 1, a negative count) never ends in FreeSurfer (FS-1137): by default a count below 2
is taken as a last-stage pass (as 2, with a notice); with `reproduce` an error `mris_smooth: -g with <steps>
smoothing steps: FreeSurfer's passes never end (they halve the steps to <a> without reaching 2)` (`ERROR_BADPARM`,
status 252) where FreeSurfer would loop for ever. Then §3 from its step 2 (the recomputation and the files).

**The histogram threshold** (with a fraction `pct`): the vertex spacing statistics
computed (§94, which computes the metric properties; their answer unused). Each unripped vertex's `d` set to the mean
of its `vtotal` neighbour distances (summed in `float` in neighbour order, divided by `vtotal`); `dmean` the mean of
those `d` (double). Over the unripped vertices with `d ≥ 0.01 dmean` (the others counted as skipped): the smallest
and largest `|K|` (from `1e8` and `-1e8`; the largest taken as 1000 unless it is below 1000); with `n = nvertices -
skipped` (ripped vertices counted). A 1,000-bin histogram initialised over `[min, max]`; each such vertex counted in
bin `b = trunc_x86((float)(|K| - min) ⊘ (float)bin_size)` (the difference in double rounded to `float`, the quotient
in `float`, x86-64's truncation: out of the `int` range or a NaN gives `INT_MIN`), a `b` outside 0..999 counted in
the last bin. Walking bins 0 to 998, the running total (double) over `n` first reaching `pct` at bin `j` sets the
threshold `j + 1`; none: nothing is marked. Every unripped vertex whose `b` is at least the threshold is marked 1
(the skipped ones too); a vertex whose `b` is `INT_MIN` because its quotient is 2^31 or more is never marked by
FreeSurfer (FS-1136): marked by default (a notice), left with `reproduce`. Then each unmarked vertex among the
`vtotal` neighbours of an unripped vertex marked 1 is marked 2, in vertex order.

**The Gaussian threshold** (with `low` and `high`): each unripped vertex not marked 2,
in vertex order, with `k = |k1 ⊗ k2|` (in `float`): below `low` it is unmarked and its `vtotal` neighbours marked 2
are unmarked; above `high` it is marked 1. Then each unmarked `vtotal` neighbour of an unripped vertex marked 1 is
marked 2, in vertex order.

**The marked spring term** (weight `l`; nothing when `l` is 0): each unripped vertex marked above 0, in vertex
order: the sum of its unripped 1-hop neighbours' offsets `neighbour - vertex` (in `float`, neighbour by neighbour,
each axis), divided by their count when there are any, times `l` (in double, stored as `float`), added to the
vertex's gradient `dx dy dz`.

**The momentum time step** (`dt`, momentum `m`, `n_averages`): `Δ = dt × sqrt(n_averages + 1)` (double; `dt` and `m` are `float`s, widened: 0.9 is 0.89999997615814208984375). The
distances freed (§15). Each unripped vertex, in vertex order: its step `o = Δ × d + (float)(m ⊗ o_previous)` per axis
(the second product in `float`, the sum in double, stored as `float`; `d` its gradient, `o` its previous step); when
the step's length `sqrtf(o·o)` (the dot product and the root in `float`, then widened to double; corrected in
relay 69: `specs/mris_inflate.md` §4) exceeds 1 mm the step is multiplied
by `1 / length` (double, stored as `float`); for the diagnostic vertex `g` two lines on standard output: `moving v <g> by (%2.2f, %2.2f, %2.2f) dot=%2.2f-->(%2.1f, %2.1f, %2.1f)`
(the step after its limit; its dot product with the normal, `(o.x ⊗ n.x ⊕ o.y ⊗ n.y) ⊕ o.z ⊗ n.z`; the position **before** the move) and `n = (%2.1f,%2.1f,%2.1f), total dist=%2.3f, total dot = %2.3f` (the normal; the length and the
dot product with the normal, both in `float`, of the position before the move less the original one: §28's `orig` positions) **(observed)**; the vertex moved by its step (`x ⊕ ox`, ...; the surface's coordinate setter
with its bounding box). Then the surface projected back onto its kind (§154). A spherical patch's step is not part of
this program's reach.

**A snapshot** (iteration `i`): `writing snapshot to <output><i as %04d>...` printed and the surface written to
that name (§82); then (the `-w` option's diagnostic bit) the Gaussian curvature made the curvature, `writing curvature
to <output>_K<i %04d>...` printed and the curvature written to that name (§122), `writing marks to
<output>_marked<i %04d>...` printed and the marks written to that name (§134.3). A snapshot name of 1,024 bytes or
more aborts FreeSurfer (FS-1139; taken whole by default).

## 6. Standard output and standard error

Standard error is written at once. Standard output is the C library's buffer (4,096 bytes to a pipe or a file): what
was not written out is lost when FreeSurfer crashes (FS-1138, FS-1139 with `reproduce`); a failed assertion of the
library writes it out first. The surface writer's own line for a group surface (`writing group avg surface area <n>
cm^2 into surface file`, `specs/freesurfer-surfio.md` §73/§76) is printed when the output surface is written.

## 7. Exit statuses

0 on success and for `--version` alone; 1 for the help (every form), `--version` among other arguments, an unknown
option, a missing value (by default), the failed assertion of `-nbrs` (by default); 255 when the input cannot be read
(`ERROR_NOFILE`); 252 for FS-1137 with `reproduce`; the library's errors as `specs/freesurfer-core.md` gives them;
`reproduce`'s crashes 139 (FS-1138, FS-03) and aborts 134 (FS-1139).

## 8. Threads

FreeSurfer runs the vertex normals of the metric properties on several threads (OpenMP); its results do not depend
on the count, and neither may the clean room's. Every other step is serial in FreeSurfer.

## 9. The defects (`larmorx_core::defects`)

FS-1136 to FS-1139 (the register's texts; their defaults and `reproduce` as above), with FS-01 (an error message's
NUL byte), FS-03 (a failed assertion's status), FS-20 (the histogram's add-sample rule) and FS-134 (the output's
folder) from the library modules. Kept as FreeSurfer (rule C): the curvature and area files go beside the input
while the messages name the output's folder; `-area` is printed only; `-seed` draws nothing; `--help` ends with
status 1; the `-gt` path writes no curvature or area file.

## 10. What a run leaves

The output surface; unless `-nw` or `-gt`, `<hemi>.<curvature name>` and `<hemi>.<area name>` beside the input; with
`-w` the snapshots of §5. Nothing else (no temporary files).

## 11. Validation plan (for the clean room)

- **The open probe** `validation/investigations/freesurfer-mris-smooth-probe/` (its README): `compare.py` runs the
  official program (`FS_DISABLE_LANG=1`, one thread, through the oracle-output cache) and a candidate on the same
  command lines, each in a copy of its inputs (fsaverage5's `lh.white` as `lh.in`, `rh.in` and `surf.in`: 10,242
  vertices), and compares the exit status, both streams (the candidate's `larmorx:` notices set apart) and every file
  the run leaves; `{mode}` in the candidate's command becomes `reproduce` (FreeSurfer's results, which it must give)
  and then `fix` (the default, which may differ only where it prints a notice). Its cases: recon-all's two calls, the
  defaults, every option (`-a`, `-normalize`, `-n` 0/1/2, `-c`/`-b`, `-r`, `-nbrs` 0/1/3/4, `-area`, `-m`, `-d`, `-p`,
  `-gt` 0.9 and 2, `-g 20 2` and `-g 20 4`), `rh` and a name with neither hemisphere, the help options, the version
  options, an unknown option, `-`, each value-taking option given last, a missing input, the 1,100-byte names of
  `-c`/`-b` and a 1,021-byte one (the truncation line); `-g 20 3` (FS-1137) on the candidate only. `--heads` adds
  recon-all's four calls on the recorded heads' surfaces. Never a diagnostic setting: neither `-v` nor `-w` (both set
  a diagnostic level or bit; the official program's licence check prints the licence file from a diagnostic level
  of 1), nor any `DIAG*` variable; the probe refuses such a case.
  **(observed)** the replica, 2026-12-16, with `--heads`: 44 cases; `reproduce` 43 identical and `-g 20 3` on the
  candidate only; the default 35 identical and 8 different with a notice (the probe's README).
- **recon-all's recorded calls** (six classic and six v8 runs, the four calls each): the output surface byte for byte
  (its command lines aside) in both modes (no defect is reached), standard error as recon-all's log.
- **Speed** at 1, 4 and 8 threads on the recorded calls (FreeSurfer: about 1.3 to 1.9 s per call on these heads).
  **Memory** near FreeSurfer's (about 184 MiB on ds000005's calls).

## 12. The help text **(observed)**

The official program's standard output for `--help` (the same for `--usage`, `-u`, `-h`, `-?`, `-uns`, and for fewer
than two arguments), status 1, between the lines of `~~~` (tabs as in the output; the description's first line ends
with a blank):

~~~
				Help

NAME
	mris_smooth

SYNOPSIS
	mris_smooth [options] <input surface> <output surface>

DESCRIPTION
	This program smooths the tessellation of a cortical surface and write 
	out the first and second order properties after smoothing to the files
	$hemi.curv (mean curvature) and $hemi.area (area).

POSITIONAL ARGUMENTS
	input surface

	output surface

REQUIRED FLAGGED ARGUMENTS
	None

OPTIONAL FLAGGED ARGUMENTS
	-a <avgs>
		specify # of curvature averaging iterations (def=10).

	-n <niter>
		specify # of smoothing iterations (def=10).

	-nw
		disable writing of curvature and area estimates

	-c curvname
		write curv to ?h.curvname (default 'curv')

	-b areaname
		write area to ?h.areaname (default 'area')

	-g <norm> <steps>
		use Gaussian curvature smoothing with norm <norm> and <steps> 
		smoothing steps(-g 20 8 works well for hippo)

	-area
		normalize area after smoothing

	-m momentum

	-w nwrite
		write snapshot every nwrite iterations

REPORTING
	Report bugs to <freesurfer@nmr.mgh.harvard.edu>


~~~
