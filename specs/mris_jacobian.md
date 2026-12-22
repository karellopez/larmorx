# `mris_jacobian` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-15: the command line, the area ratios and their options, every message, the exit
statuses, the defects with their switches and the validation plan, §7). Written by the replica's author (track F,
relay 1) as the spec writer: behaviour, maths, conventions and messages, for the clean room, which works from this
file, the library modules' specs and black-box runs of the official program only:

- `specs/freesurfer-surfio.md`: the surface read (its formats' messages; a coordinate that is not finite refused
  with `<prog>: vertex <n> x coordinate nan!` and the like), the metric properties (vertex and total areas), storing
  them as the original ones, the saved coordinate sets, reading another surface's positions into the surface
  (`MRISreadVertexPositions`: no check of finiteness), the curvature writer;
- `specs/freesurfer-core.md`: the version options (§13), the help's rendering, C's `atoi`, the error messages
  (`ErrorPrintf`, `ErrorExit`: an `error: ` prefix, the `errno` text first when it is set), the diagnostic settings.

Conventions: as `specs/freesurfer-surfio.md` §1 (`float` arithmetic, one rounding per operation in the order written).
"Prints" is standard output; "reports" is standard error. **(observed)** marks text taken from runs of the official
program.

recon-all runs it twice per subject in the subject's `scripts` folder: `mris_jacobian ../surf/lh.white.preaparc
../surf/lh.sphere.reg ../surf/lh.jacobian_white` and the same with `rh`.

## 1. The command line

The version options first (`--version` or `--all-info`; alone: the version report and status 0). The diagnostic
show bit is set. Then the options while the next argument starts with `-`, the option being the argument without its
first `-`, compared without case: `-help`, `-usage` (as `--help`, `--usage`: the help, status 1), `-version` (as
`--version` after other arguments: the version reported, status 1), `log` (reports `computing log of jacobian...`),
`invert` (reports `computing inverse of jacobian<1 locations...`); otherwise by the first character, upper-cased: `N`
(no area scaling; prints `not scaling by total surface area`), `V <n>` (the diagnostic vertex, `atoi`; FS-1612 when
missing), `?`, `H`, `U` (the help, status 1); anything else reports `unknown option <argument>`, status 1. Fewer than
three arguments left: the help, status 1. Arguments after the third are ignored.

## 2. The run

1. Reports `reading surface from <original>...`; reads it (failure: `<prog>: could not read surface file <name>`,
   `ErrorExit` with `ERROR_NOFILE`).
2. The metric properties computed and stored as the original ones; the positions saved as the original set.
3. The mapped surface's positions read into it (failure, e.g. a missing file or another vertex count: `<prog>: could
   not read target surface <name>`, `ErrorExit` with `ERROR_BADPARM`, status 252). A position that is not finite:
   FS-1613.
4. The metric properties computed again.
5. For every vertex not ripped: its original area raised to `0.00001` when below it (compared in double, stored as
   float); its curvature `area / (origarea * scale)` in float, `scale = total_area / orig_area` (float), or 1 with
   `-noscale`. A ratio that is not finite: `ErrorPrintf(ERROR_BADPARM, "vertex <vno> not finite (area <%2.1f>,
   origarea <%2.1f>, scale <%2.1f>")` (sic: no closing parenthesis), and the run goes on.
6. With `-log`: each such curvature raised to `0.00001`, then `log10` of it in float (glibc's `log10f`); not finite:
   `vertex <vno> log not finite` as above.
7. With `-invert` (after `-log` when both): each raised to `0.00001`; below 1 it becomes `-1 / c` (float); not
   finite: `vertex <vno> log not finite` (sic).
8. The curvature written to the output name (`MRISwriteCurvature`: new curvature format, or by the name's extension);
   status 0 whatever the write answers (FS-1611).

Nothing is printed on standard output except `-noscale`'s line and the help.

## 3. Threads

FreeSurfer runs the surface read's and the metric properties' loops on its OpenMP threads (`OMP_NUM_THREADS`); its
results do not depend on the count **(observed: the files of recon-all's calls recorded at 4 threads equal the
replica's at one)**, and neither may the clean room's.

## 4. The defects (`larmorx_core::defects`)

- FS-1611: an output that cannot be written: FreeSurfer ends with status 0 after the writer's messages; larmorx with
  status 1 by default; `reproduce` 0.
- FS-1612: `-v` without its number at the end of the arguments: FreeSurfer crashes (status 139); larmorx reports
  `mris_jacobian: option -v needs a vertex number`, status 1; `reproduce` the crash.
- FS-1613: a mapped surface with a NaN or infinite coordinate: FreeSurfer crashes (status 139) computing the areas
  **(observed: NaN in one coordinate, NaN in three, +infinity; 1.7e38 does not)**; larmorx reports `mris_jacobian:
  the mapped surface <name> holds a coordinate that is not finite (vertex <vno>)`, status 1; `reproduce` the crash.

Kept as FreeSurfer (rule C): `--help` ends with status 1; `-v` is the diagnostic vertex; the messages' wording.

## 5. What a run leaves

The output curvature. Nothing else.

## 6. The help text

The help is FreeSurfer's `mris_jacobian.help.xml` rendered as `specs/freesurfer-core.md` says (`outputHelpXml`); see
§8 for its text.

## 7. Validation plan (for the clean room)

- The 36 recorded calls (six classic and six v8 runs, the six classic runs again at one thread; both hemispheres): the
  file each run left, byte for byte **(observed: 36 of 36 reproduced by the replica)**; the official program's
  streams and file on every run, and `-log`, `-invert`, `-noscale` on every third.
- Black-box cases against the official program (one thread, the oracle-output cache) on surfaces made with exact
  arithmetic (the boundary of a ball of unit voxels of radius 5, its corners in whole steps; a rounder copy in quarter
  steps; the round copy scaled by 2; the ball with one corner NaN; the first 12 corners as a smaller surface):
  recon-all's form; `-log`, `-invert`, `-noscale -LOG -Invert`, `-n` with an extra argument; the NaN surface mapped
  (FS-1613) and read; the help forms, `--version` alone and before the arguments, `---version`, `-x`, `-`, two
  arguments, missing surfaces, a mapped surface of another size. **(observed: 21 of 21 identical for the replica with
  `reproduce`)**. Never `-v` (the diagnostic vertex: FreeSurfer's licence check takes it as a diagnostic level).
- Linux-only: an output in a missing folder (FS-1611).
- Speed at 1, 4 and 8 threads against the official program, alternating, on recorded calls; memory against the
  official program's peak.

## 8. The help text **(observed)**

The official program's standard output for `-?`:

````
				Help

NAME
	mris_jacobian

SYNOPSIS
	mris_jacobian [options] <original surface> <mapped surface> <jacobian 
	file name>

DESCRIPTION
	This program computes the Jacobian of a surface mapping.

POSITIONAL ARGUMENTS
	*****************************************************

REQUIRED FLAGGED ARGUMENTS
	****************************************************

OPTIONAL FLAGGED ARGUMENTS
	-log
		compute and write out log of jacobian

	-noscale
		don't scale jacobian by total surface areas

	-invert
		compute -1/jacobian for jacobian < 1

REPORTING
	Report bugs to <freesurfer@nmr.mgh.harvard.edu>


````
