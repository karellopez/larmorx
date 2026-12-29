# `mrisp_paint` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-16: the command line, the map on the sphere and its sampling, the comparison with a
subject's own field, every message, the exit statuses, the defects with their switches and the validation plan, §8).
Written by the replica's author (track F, relay 1) as the spec writer: behaviour, maths, conventions and messages, for
the clean room, which works from this file, the library modules' specs and black-box runs of the official program only:

- `specs/freesurfer-surfio.md`: the surface read and write, a copy of a surface, the bounding box and the move of the
  origin, the mean radius, the curvature reader and writer, averaging curvatures over neighbours, normalizing them;
- `specs/freesurfer-io.md`: naming a file's format, reading an image (TIFF: every page, with a line printed per page),
  reading a volume;
- `specs/freesurfer-core.md`: the version options (§13), the help's rendering, C's `atoi`, the error messages (`ErrorPrintf`,
  `ErrorExit`: an `error: ` prefix, the `errno` text first when it is set), the diagnostic settings.

Conventions: as `specs/freesurfer-surfio.md` §1 (`float` arithmetic, one rounding per operation in the order written).
"Prints" is standard output; "reports" is standard error. **(observed)** marks text taken from runs of the official
program.

recon-all runs it twice per subject in the subject's `scripts` folder: `mrisp_paint -a 5
$FREESURFER_HOME/average/lh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif#6 ../surf/lh.sphere.reg ../surf/lh.avg_curv` and the
same with `rh`: the folding atlas's mean curvature (its seventh page) seen from the subject's registered sphere.

## 1. The command line

`mrisp_paint [options] <template>[#<frame>] <surface> <output>`. The version options first (`--version` or
`--all-info`; alone: the version report and status 0). Then the options while the next argument starts with `-`, the
option being the argument without its first `-`, compared without case:

| Option | Value | Effect |
|---|---|---|
| `-help`, `-usage` | | (as `--help`, `--usage`) the help, status 1 |
| `-version` | | (as `--version` after other arguments) the version reported, status 1 |
| `coords` | `white` or `pial` (without case) | the map holds a surface's positions: §4; prints `writing coords <value> (<9 or 7>) into parameterizaton` (sic); any other value: `Unknown coords value <value>`, `ErrorExit` with `ERROR_UNSUPPORTED` (status 253) |
| `SDIR` | a folder | the subjects folder for `-variance` (FS-1621); prints `using <folder> as subjects directory` |
| `NFRAMES` | `<n>` | prints `writing out <n> frames - NOT IMPLEMENTED YET`, status 1 |
| `variance` | `<subject> <hemi> <field>` | compares with the subject's own field: §5; a field below 0: reports `Incorrect Field Number` with a new line, status 255 (with fewer values after it: the subject or `(null)`; the hemisphere `(null)` after a subject, the environment's first variable, `NAME=value`, without one; no `reading surface` before the help **(observed)**); a field over 15: reports an empty line and `ERROR: unknown field`, status 255; else reports `generating variance map for with field <field> (<subject>/surf/<hemi>.<name>) ` (sic, with the last space; `(null)` for the fields without a file) |

Otherwise by the first character, upper-cased: `A <n>` (averages; reports `averaging curvature patterns <n> times...`),
`F <n>` (the frame; prints `writing out frame <n>`), `N` (normalize; reports `normalizing curvature by variance.`), `W`
(the diagnostic write bit), `S` (the square root at the end; prints `taking sqrt before writing...`), `V <n>` (the diagnostic
vertex), `?`, `H`, `U` (the help, status 1); anything else reports `unknown option <argument>`, status 1. Numbers are
read by `atoi`. An option without its value: FS-1617. Fewer than three arguments left: the help, status 1.
Arguments after the third are ignored.

## 2. The run

1. Reports `reading surface from <surface>...`; reads it (failure: `<prog>: could not read surface file <name>`,
   `ErrorExit` with `ERROR_NOFILE`, status 255).
2. The template's name is cut at its **first** `#`; `atoi` of what follows is the frame (it wins over `-f`; no number: 0).
   Without `#`: `-f`'s frame, 0 by default. Reports `reading template parameterization from <name>...`; reads the map (§3;
   failure: `<prog>: could not open template file <name>`, `ErrorExit` with `ERROR_NOFILE`, status 255).
3. With `-coords`: §4, and nothing else.
4. The frame sampled at every vertex (§3), or with `-n` normalized: each vertex's curvature. Then averaged `-a` times over
   the neighbours.
5. With `-variance`: §5.
6. Reports `writing curvature file to <output>...`. With `-s` each curvature of a vertex not ripped is replaced by its square
   root through the values' set (`MRISsqrtVal`: a value that is not positive stays as it is). The curvature written
   (`MRISwriteCurvature`: a name without a hemisphere gets the surface's, or the format its extension names); status 0
   whatever the write answers (FS-1620).

## 3. The map on the sphere (also `mris_curvature -param`)

**Reading.** The file's format is identified by its name and content. An MGH or NIfTI volume: prints `reading MRISP from mgh
file`, read whole (failure: `ErrorPrintf`: `MRISPread(<name>): could not read MGH file`); its columns, rows and slices are the
map's columns, rows and frames (its first volume frame), a voxel that is not finite read as 0. Any other file is read as an
image, every page of a TIFF a frame (failure: `MRISPread(<name>): could not open file`).

**Geometry.** `cols` columns span the angle from the +z pole (0 to pi), `rows` rows the angle around z (0 to 2 pi). The
atlases have 256 columns and 512 rows.

**Sampling frame `f` at a surface.** The bounding box's centre is computed; when it lies more than 0.1 from the origin
(the distance in float), `warning: Sphere is not centered (distance = <%g>). Moving center to origin - this might be
unstable.` is reported and the surface is taken moved by minus that centre for the sampling (its own positions stay). `r` is
the mean radius, as float. For every vertex (ripped ones too), all in float unless said:

- `theta = atan2f(y / r, x / r)`; below 0, `2 pi` added in double and stored as float;
- `d = r r - z z`, 0 when below 0; `phi = atan2f(sqrtf(d), z)`;
- `uf = cols phi / pi` and `vf = rows theta / 2 pi` (the product in float, the division in double, stored as float);
- `u0`, `u1` the floor and ceiling of `uf`; `v0`, `v1` those of `vf`; `du = uf - u0`, `dv = vf - v0`;
- a column at or past `cols` becomes `cols - (u - cols + 1)`; a row at or past `rows` becomes `v - rows`;
- the sample is `(1-du) dv P(u0,v1) + du dv P(u1,v1) + (1-du)(1-dv) P(u0,v0) + du (1-dv) P(u1,v0)`, each weight's product
  first, the terms added in the order written (the order of the first two matters only for which NaN is kept).

A variance below 0 has no root: the text of `errno` it leaves (`Numerical argument out of domain`) is what the next error's first line says (`-variance` without `SUBJECTS_DIR`).

Note the column of a vertex at the pole's far side: a column is folded, its row is not turned by half a turn (FreeSurfer's
behaviour, kept: it matters only within the last column).

**Normalized** (`-n`): the sample of frame `f` over the float square root of the sample of frame `f + 1`, that sample taken
as 0.00001 when its size is below `FLT_EPSILON`.

**Refusals.** A frame below 0 or past the last, the next one's too when normalizing: FS-1614. An image that is not of
32-bit floats: FS-1615. A vertex whose `theta` or `phi` is NaN: FS-1616.

`atan2f` is glibc 2.35's in FreeSurfer; correctly rounded functions change the result in its last bits
(§8 gives the size).

## 4. `-coords white`

Frames 0, 1 and 2 sampled in turn (each reporting its own warning for a sphere away from the origin) are every vertex's
white x, y and z; the surface is put at them; prints `writing surface to <output>`; the surface written; status 0 whatever the
write answers (FS-1620). A frame after `#` is read and not used. `-coords pial`: after the reads, `ErrorExit` with
`ERROR_UNSUPPORTED` (status 253), `MRIScoordsToParameterizationBarycentric: unsupported which_vertices 7`.

**What the clean room saw from outside (observed)** (relay 57; the eighth chain's 40 to 42):

- §3, reading: any file but MGH and NIfTI goes through the pictures' reader by its extension: `.mat` (a real matrix is a map of one frame, its rows the map's rows; `error: hips is not supported` once, twice for a complex one), `.rgb` (a name that does not open: a crash), `.jpg` (`JPEGReadImage:  Input file does not exist`), `.pgm` (`pgm not supported`), any other (HIPS: two lines, then a crash for the picture without pixels). FS-1614 and FS-1615 hold for all of them.
- §3: the off-centre warning is given once for `-n` (two frames), three times for `-coords`.
- §4: the surface written by `-coords` has the centre of the box around its new positions (seen in a GIFTI file's `SurfaceCenterX`).

## 5. `-variance <subject> <hemi> <field>`

The fields: 1 `sulc`, 3 `graymid`, 4 `T1mid`, 5 `T2mid`, 6 `PDmid`, 7 `amygdala_dist`, 8 `hippocampus_dist`, 9
`pallidum_dist`, 10 `putamen_dist`, 11 `caudate_dist`, 12 `latventricle_dist`, 13 `inflatventricle_dist`, 14 `overlay`, 15
`distance_transform`: a curvature file; 0 (the inflated surface) and 2 (`smoothwm`): computed from a surface. 7 to 13 and 15
are distances.

1. The subjects folder: `-SDIR`'s, else `SUBJECTS_DIR` (missing: `<prog>: SUBJECTS_DIR not defined in environment`,
   `ErrorExit` with `ERROR_BADPARM`, status 252).
2. On a copy of the surface: the file `<subjects>/<subject>/surf/<hemi>.<name>` read as curvatures (cut at 1,023 bytes with
   `main: Truncation on line 187` reported); or, for the fields 0 and 2, the positions of `<hemi>.inflated` or
   `<hemi>.smoothwm` (`... line 199`), the surface's largest neighbourhood in use (FS-1618), the metric properties, the second
   fundamental form, the mean curvature averaged `-a` times, the neighbourhood back to 1, the positions back. A file that
   cannot be read: FS-1619.
3. The copy's curvatures, then the surface's own (the map's), normalized (`MRISnormalizeField` by the mean; a distance by its
   largest value): this changes what is written.
4. The map's **next** frame sampled on the copy: the variances. For every vertex `(own - map)^2 / max(variance, 0.01)` in
   float, summed in float in vertex order.
5. Reports `XXXXXXXXXXXXXXXXXXX`, an empty line, `The SSE for this field is <%f>` (the float square root of the sum over the
   vertex count), an empty line, `XXXXXXXXXXXXXXXXXXX`, an empty line.

## 6. Threads

FreeSurfer runs the surface read's loops on its OpenMP threads (`OMP_NUM_THREADS`); the sampling and the averages are
serial. Its results do not depend on the count **(observed: the files of recon-all's calls recorded at 4 threads equal the
replica's at one)**, and neither may the clean room's.

## 7. The defects (`larmorx_core::defects`)

- FS-1614: a frame the map does not have: FreeSurfer reads outside the image's memory **(observed on the atlas, 9 pages:
  frames 9 to 100 give unrelated values and status 0, 500 and more and -1 a crash, status 139; on an 8 by 16 map frame -1
  gives values)**; larmorx reports `<function>: the map has no frame <n> (it has <m> frames)`, status 1; `reproduce` reads
  zeros there, noted, and ends with status 139 for a negative frame of an image of 128 KiB or more.
- FS-1615: an image that is not of floats: read as if it were, past its end; larmorx reports `<function>: the map's image does
  not hold float values`, status 1; `reproduce` reads the bytes that exist, zeros past them, noted.
- FS-1616: a vertex without angles (every vertex at one point; coordinates of 1e20, whose squares overflow): FreeSurfer
  crashes (status 139); larmorx reports `<function>: vertex <vno> has no angle on the sphere (its position or the mean radius is
  not usable)`, status 1; `reproduce` the crash.
- FS-1617: an option without its value at the end of the arguments: FreeSurfer crashes (status 139); `-variance` with none or
  one of its values takes the environment's strings (field 0) and ends with the help; larmorx reports `mrisp_paint: option
  <option> needs <what>`, status 1; `reproduce` FreeSurfer's ends.
- FS-1618: `-variance` with the field 0 or 2: FreeSurfer always stops with a failed assertion (status 139); larmorx computes the
  field on the surface's largest neighbourhood; `reproduce` the assertion.
- FS-1619: a subject's file that cannot be read: FreeSurfer crashes writing its message (status 139, after the reader's own
  messages); larmorx writes `<prog>: could not load file <file>`, status 252; `reproduce` the crash.
- FS-1620: an output that cannot be written: FreeSurfer ends with status 0 after the writer's messages; larmorx with status 1;
  `reproduce` 0.
- FS-1621: a subjects folder of 1,024 bytes or more: FreeSurfer aborts (status 134); larmorx keeps it whole; `reproduce` the
  abort.

Kept as FreeSurfer (rule C): `--help` ends with status 1; `-NFRAMES` does nothing but end the program; the messages' wording;
a column folded without turning its row (§3).

## 8. Validation plan (for the clean room)

- The 36 recorded calls (six classic and six v8 runs, the six classic runs again at one thread; both hemispheres): the
  file each run left, byte for byte with glibc's `atan2f` **(observed: 36 of 36 for the replica with `reproduce`)**; the
  official program's streams and file on every run, and `-n ...#3`, `-s -f 7`, `-variance` with the subject's `sulc` on every
  third.
- Black-box cases against the official program (one thread, the oracle-output cache) on surfaces made with exact arithmetic
  (the boundary of a ball of unit voxels of radius 5; a rounder copy in quarter steps; that copy 3 to the side, at one point,
  and times 1e20) and 8 by 16 maps of seven frames (a TIFF of 32-bit floats, an MGH volume, one with a NaN voxel, a variance
  frame with zeros near a pole): every option, the frame's three ways, the maps' formats, the comparison with a file, a distance,
  a computed field, the missing files, the help forms, the errors **(observed: 53 of 53 identical for the replica with
  `reproduce`)**. Never `-v` (the diagnostic vertex: FreeSurfer's licence check takes it as a diagnostic level).
- Linux-only: outputs in a missing folder (FS-1620), a missing volume, a subjects folder of 1,024 bytes (FS-1621), a file name
  cut at 1,023 bytes.
- Speed at 1, 4 and 8 threads against the official program, alternating, on recorded calls; memory against the official
  program's peak.

## 9. The help text **(observed)**

The official program's standard output for `-?`:

````
				Help

NAME
	mrisp_paint

SYNOPSIS
	mrisp_paint [options] <template file> <input surface> <output name>

DESCRIPTION
	This program is useful for extracting one of the arrays ("a variable")
	from a surface-registration template file. The output is a file 
	containing a surface-worth of per-vertex values, saved in "curvature" 
	format. Because the template data is sampled to a particular surface 
	mesh, this conjures the idea of "painting to a surface".
	
	Extra Notes:
	1. I (GW) am fairly certain that it only makes sense to use a sphere 
	as the input surface to which to resample the template data. At that, 
	it probably only produces a useful result to resample the data to the 
	?h.sphere.reg file of a subject that's been registered to this 
	template. (Of course, once that's done, the output curv-format file 
	can be displayed on any of the same subject's surfaces.)
	
	2. The ?h.sphere (and ?h.sphere.reg) of subject fsaverage is an 
	evenly-gridded icosahedron which would make a particularly regular 
	surface to use with mris_paint, if the objective is simply to 
	visualize a template variable. (I think). The files {fshome}/average/
	surf/?h.sphere.reg look to be the same thing, and all of these may be 
	the same thing as ic7.tri.

POSITIONAL ARGUMENTS
	<template_fname>
		Full path to template_file. Template file is usually a tif 
		file (not a picture image; tif format is just used to contain 
		FreeSurfer array data). Template may contain more than one 
		parameter, typically 3 as in the standard template. To select 
		a particular parameter, append '#' followed by frame number. 
		Eg: 'somepath/mytemplate.tif#1'. Numbering starts at 0, which 
		is the default.

	<surf_fname>
		Full path to surface file which will provide the grid 
		(vertices) onto which the template data is to be sampled or 
		'painted'. (See note below on what kind of surface is 
		suitable.)

	<out_fname>
		Output file name. Can be full path, or if directory omitted 
		then will save to same directory as surf_fname

REQUIRED FLAGGED ARGUMENTS
	None.

OPTIONAL FLAGGED ARGUMENTS
	-SDIR <subjects_dir>
		Set SUBJECTS_DIR. Default: use environment variable/

	-coords <which_vertices>
		Treat overlay as a surface and write it into a 3 frame 
		parameterization

	-A <navgs>
		Average curvature patterns navgs times

	-N
		Normalize curvature by variance.

	-f <frame_number>
		Paint frame number frame_number to output file. Default: 0

	-S
		Take square-root of output variable

	-variance <subject_name hemi field_no>
		Generate variance map. This selects from the template the 
		second frame of the selected parameter, and invokes some other
		computations.

	-?,-U
		Print usage

	--all-info, -all-info
		Prints BIRN-standard program information

	--help
		Prints help message

	-V <vertex_num (int)>
		Invoke diagnostics for vertex number vertex_num

	--version, -version
		Prints version information

	-W
		Write some diagnostics (DIAG_WRITE)

OUTPUTS
	<output name>
		the output specified as an argument. This is a file containing
		a surface-worth of per-vertex values, saved in "curvature" 
		format. The per-vertex values are the selected variable from 
		the template file, sampled to the given surface.

REPORTING
	Report bugs to <freesurfer@nmr.mgh.harvard.edu>

SEE ALSO
	mris_make_template

````
