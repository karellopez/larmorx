# `mris_convert` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-22). Written by the replica's author (track F, relay 3) as the spec writer, for the clean room, which works from this file, the library modules' specs
and black-box runs of the official program only: `specs/freesurfer-surfio.md` (every surface, patch, overlay, annotation and GIFTI format read and written, `lh.x` names completed, metric properties, the volumes
between two surfaces), `specs/freesurfer-io.md` (volumes, labels, colour tables), `specs/freesurfer-core.md` (the version options, the command line's text, matrices, the help).

"Prints" is standard output; "reports" is standard error. recon-all runs it inside `vertexvol` (`mris_convert --volume <subject> <hemi> <output>`); sMRIPrep runs `mris_convert <surface> <hemi>.x.gii`, `--to-scanner`, and
`mris_convert -c <overlay> <surface> <output>.gii`.

## 1. The command line

`mris_convert [options] <input> <output>`; with `--combinesurfs` `<input> <second input> <output>`. Prints its command line (the name and every argument, a blank after each) first. The version options; then the options while the next argument starts with `-` (any
case; `--` options need their whole name, the others only their first letter). Nothing left: the help, status 1. Another number of files: prints `ERROR in-file out-file are required!!!` (or `--combinesurfs option is specified.` and `ERROR in-file in2-file out-file are
required!!!`), status 1. An unknown option reports `unknown option <option>`, status 1; `--version` prints it, `--help`, `-?`, `-u`, `-h` the help, status 1.

**Options that do their work and end the program** with their writer's status (a file that cannot be read: 1): `--label2mask <surface> <label> <output>` (a volume, 1 at the label's vertices); `--area <surface> <output>` (prints `Writing vertex area to <output>`; for a group surface first
`group surface, scaling area by <%g>`); `--max-edge-stat <surface> <metric> <output>` (prints `Writing vertex max edge stat to <output>`); `--angle <surface> <output>` (section 3); `--volume <subject> <hemi> <output>` and `--volume2 <white> <pial> <label or nolabel> <output>` (section 3);
`--to-curv <volume> <surface> <output>` (the volume's first frame as a curvature file; `ERROR: dim mismatch <vertices> <columns>`, status 1).

**Settings:**

| Option | Meaning |
|---|---|
| `-c <overlay> ...` | overlays: the arguments up to the next `--` option or the last two; with `--mergegifti` in one GIFTI file |
| `--annot <annotation>`, `--ctab <table>`, `--da_num <n>`, `--no-writect`, `--parcstats <text>` | an annotation (GIFTI: that data array, that table); without its table; a number per structure |
| `--label <label> <name>`, `--labelstats <output>` | a label as an annotation of one structure; its values |
| `-f <volume>` | a volume copied |
| `-p`; `-o <surface>` | the input is a patch; its original positions from this surface |
| `-n`; `-v`; `-a` | normals, neighbours, coordinates only |
| `--splitgifti`, `--giftioutdir <folder>` | each overlay of a GIFTI file in a file of its own |
| `--to-scanner`, `--userealras`; `--to-tkr`, `--usesurfras` | the coordinates' space |
| `--cras_add`, `--cras_correction`; `--cras_subtract`, `--cras_remove` | moved by the volume's centre, or back (each of these four and of `--to-scanner`, `--to-tkr` takes back the ones before it of the other kind) |
| `--to-surf <surface>` | another surface's coordinates (read at once) |
| `--vol-geom <volume>`; `--remove-vol-geom` | the volume's geometry in the output, none |
| `--center`; `--left-right-rev`; `--upsample <times> <order>`; `-s <x>`; `-r`; `-t <subject>`; `--delete-cmds` | section 2 |

What does not go together, printed, status 1, in this order: `ERROR: more than one overlay are specified. Use --mergegifti to combine them into single GIFTI output.`; `ERROR: --mergegifti only works with GIFTI output`; `ERROR: --splitgifti only works with GIFTI input`; `ERROR: use
--giftioutdir to specify output directory for generated GIFTI files`; `ERROR: --combinesurf and -c are mutually exclusive. `; `ERROR: --to-scanner/--userealras and --to-tkr/--usesurfras are mutually exclusive. `; `ERROR: cannot specify -t and -c`; `ERROR: cannot specify --labelstats without
--label`; `ERROR: cannot specify --parcstats without --annot`.

## 2. The run

1. **Paint files.** An output named `*.w`: reports `writing w file <output>...`; the text's first line passed over, the second the number of vertices, then a vertex and a value on each line (a line that is not: `<prog>: could not scan parms from line <n>: <line>.`, its value 0); the file: 0 (2 bytes), the number (3), and
   for each line the vertex (3) and the value (a `float`), big-endian. An input named `*.w`: reports `writing ascii w file <output>...`; the first number a tenth of the file's as `%2.3f`, the number, `<vertex>  <%f>` lines. Neither file open: `<prog>: Can't create file <file>`, status 255. Status 0.
2. **The input.** Prints `Reading in <input>`; read as it is (scanner coordinates kept; failure: `<prog>: could not read surface file <file>`, status 255); `--left-right-rev`: prints `Reversing faces`, x negated and each face turned; `--center` (prints `centering surface`). With `-p` instead: `<folder>/<hemi>.orig` read (`hemi`: the two letters before the
   name's first dot, `lh` without one), the patch on it, `-o`'s positions; with `--splitgifti` the file's surface, its overlays written first as `<folder>/<name>.gii` (without a name `intent-dataarray-<n>.gii`).
3. **Changes, in this order:** `--upsample` (prints `Upsampling <n> times, SortType <order>`): each time, the edges in the order they are found (0), or by length then larger area of their faces, longest (1) or shortest (2) first, or by area then length, largest (3) or smallest (4) first, ties in the order found; each edge
   whose two faces are both whole is cut at its middle, and each of its faces becomes two. `--delete-cmds` (reports `Deleting <n> commands from surface header`). The run's command line added. `Adding scanner CRAS to surface xyz`, `Subtracting ...`; `Converting to coords of --to-surf surface` (another number of
   vertices: status 1). To scanner or tkregister space: `Converting surface XYZ coordinates from tkr to scanner space.`, or `Surface XYZ coordinates are already in scanner space. No conversion needed.`, or without a geometry `Invalid volume geometry. Cannot convert ...`. `-t`: the subject's Talairach transform (prints `Applying
   talairach transform` and it). `-r`: scaled to the group's area (`ERROR: cannot rescale a non-group surface`, status 1); `-s`, above 0: prints `scale = <%f>`.
4. **The output,** the first asked for of: overlays (in the output's format; several, or any with `--mergegifti`, one data array each); the annotation (failures: `ERROR: failed to read annotation <file>`, `... write ...`, status 1), or with `--parcstats` each structure's number at its vertices (prints `label: <name>, val: <%9.9f>` for a structure
   with vertices), 0 elsewhere; the label (its colour that of its name in `FreeSurferColorLUT.txt`, else 220, 20, 20; to an annotation or GIFTI file only: `ERROR: unknown file annot file type specified for output: <file>`, status 1; `--labelstats` GIFTI only); the volume (`ERROR: unable to to read <file>`, status 1); a patch (GIFTI, text or binary);
   normals (prints `Outputting normals <file>`; §2a); neighbours (`%6d %2d   ` and `%6d ` each); coordinates (prints `Printing only XYZ to ascii file <file>`; `%9.4f %9.4f %9.4f`); the two surfaces as one (§2a); else the surface: prints `Saving <file> as a surface in <SCANNER or TKREGISTER> space`, or for a volume's name `Saving
   surface xyz <file> as a volume format` (three frames).

Status 0 (FS-1964).

### 2a. The normals and the two surfaces as one (relay 57; the eighth chain's 54 and 55; every sentence tried with the official program)

- **`-n`**: the output's name decides. `.asc` (capitals or not): text: `#!ascii version of <the surface's name> (vertices are surface normals)`, `<vertices> <faces>`, for each vertex `%f  %f  %f  %d` (its normal, its left-out flag), for each face `%d %d %d %d` (its corners and its flag). Any other name: a **volume** of `<vertices>` x 1 x 1 voxels of `float` with **three frames**, the normal's x, y and z, written as its ending says; an ending that is no volume's: `error: unknown file type for file (<file>) ` and status 0 with nothing written.
  The normals are those of the metric properties of the surface **as read**; they are made anew after a conversion between tkregister and scanner space (`--to-scanner`, `--to-tkr`, `--userealras`, `--usesurfras`, when one takes place) and after `-s` and `-r`, **not** after `-t`, `--cras_add`, `--cras_subtract` and `--to-surf`: with those the normals are the ones from before.
- **`--combinesurfs`**: the second surface is read **after** all that step 3 does to the first one, and nothing of step 3 is done to it. Then, in this order: the two volume geometries differ: `ERROR: MRISunion() - VolGeom of both surface are not the same!!!`; one is in scanner and the other in tkregister space (so always with `--to-scanner` when the second file is in tkregister space): `ERROR:  MRISunion() - input surfaces are not in the same space!!!` (two blanks); each on standard output, nothing written, **status 0**.
  Else the vertices of the first, then of the second; the faces of the first, then the second's with their corners' numbers raised by the first's count; the first one's geometry and space; written by the output's name. Nothing else goes along (no command lines, no group's area, no labels).
  **A name that asks for no format of its own (`lh.both`) becomes the OLD quadrangle file** (`specs/freesurfer-surfio.md` §77), not the triangle file that every other output of this program is: pairs of neighbouring triangles are stored as one quadrangle, a lone one with a corner twice, and FreeSurfer's own reader loses lone ones (FS-353) and cuts pairs along the other diagonal: two surfaces of 5,120 faces each come back with 7,669 faces in place of 10,240, 5,093 of them the right ones. **FS-2462** (rule A): the triangle file by default; `reproduce` the quadrangle file. `.gii`, `.asc` and the other formats hold all faces.

## 3. `--volume`, `--volume2`, `--angle`

- The volume of each vertex between the white and pial surfaces (`specs/freesurfer-surfio.md`), inside a label (`--volume`: the subject's `<hemi>.cortex.label`, prints `masking with <file>`; `--volume2`: prints `Loading label <file>` without a new line). Prints `#@# <subject> <hemi> <%g>` (the sum), or `#@# mris_convert totalvol <%g>`. Written as a volume
  when the name has a volume's extension (`--volume` only), else as a curvature file.
- `--angle`: prints a warning of nine lines; six frames: the angle in degrees between each vertex's normal (made of face normals that are not made unit vectors) and the three axes of the volume (the columns of the inverse of its voxel-to-scanner matrix, unit length, double), then the x, y and z axes (`float` arc cosine).

## 4. The defects (`larmorx_core::defects`)

- FS-1962: an option whose value is missing at the end of the arguments and is read at once (`--da_num`, `--upsample`, `--to-surf`, `--vol-geom`, `-s`, the options of section 1's first list): a crash (status 139 **(observed)**; `--volume` with a missing hemisphere: `(null)` in the names, status 1); larmorx reports what it needs, status 1.
- FS-1963: an overlay that cannot be read: zeros written, status 0; larmorx prints an error, status 1.
- FS-1964: an output that cannot be written: status 0 (`-a`: a crash); larmorx status 1.
- FS-1965: `--label` that cannot be read: a crash; a vertex outside the surface: memory; larmorx prints an error, status 1.
- FS-1966: a line of `--parcstats` without a name and a number: the line before's; larmorx passes over it.
- FS-1967: `--splitgifti` of a file without a surface: a crash; larmorx as any surface that cannot be read.
- FS-394, FS-2145: `--splitgifti` and the file's statistics (arrays that are neither surface, shape, label, vector, colour nor matrix; `specs/freesurfer-surfio.md` §107.4): FreeSurfer keeps the first array of each run of one intent, never the last run, and writes what it keeps as `<folder>/<the input's name as given>.gii`, one file over the other, with the surface's metadata and no data array **(observed)**; larmorx writes each run whole, one array a frame with its intent, as `<folder>/<the input's last name without .gii>.<intent without NIFTI_INTENT_, small letters>.gii`, `...-2.gii`, `-3` where an intent comes again.
- FS-1968: a patch's name of 100 bytes or more, or without two letters before its first dot: memory.
- FS-1969: a text of fewer than two lines into a paint file: a crash; larmorx reports an error, status 255.
- FS-1970: `--angle` without a geometry: a crash; larmorx prints an error, status 1.
- FS-2462: `--combinesurfs` to a FreeSurfer surface file: the old quadrangle format, which loses faces when it is read (§2a); larmorx writes the triangle file.
- FS-1971: `--upsample`: the surface comes back from a temporary file and keeps its name (random) and no hemisphere, so a GIFTI output says neither; larmorx keeps the input's.

## 5. Validation plan (for the clean room)

- `vertexvol`'s call on the recorded runs against the files they left; sMRIPrep's calls and the forms of section 1 on their surfaces: the official program's status, streams and files (a GIFTI file's user, date and command line's versions aside).
- Black-box cases on a surface of 482 vertices with a volume geometry: every format, every option, the failures.
- Speed at 1, 4 and 8 threads against the official program, alternating; memory against its peak.
