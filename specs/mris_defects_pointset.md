# `mris_defects_pointset` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.4-30: the command line, the inputs, the centroids, what it prints
and writes, every message, the exit statuses, the defects with their switches, and the validation
plan, §8). Written by the replica's author (track C, relay 65) as the spec writer: behaviour,
maths, conventions and messages, for the clean room (`larmorx-fs-topology`), which works from this
file, the library modules' specs (`specs/freesurfer-surfio.md` for reading surfaces,
`specs/freesurfer-io.md` for reading volumes, labels and writing point sets,
`specs/freesurfer-core.md` for the argument parser, the help's rendering, error messages and the
matrix product) and black-box runs of the official program only.

Conventions: those of `specs/mri_mask.md` (C's formats; an **error** `error: <text>` on standard
error, the program's fatal end with status 1 unless said otherwise).

## 1. The command line

`mris_defects_pointset -s <surface> -d <defects> -o <pointset> [-l <label>] [-c]`, read by
FreeSurfer's argument parser (`specs/freesurfer-core.md`):

| Short | Long | Values | Required | Meaning |
|---|---|---|---|---|
| `-s` | `--surf` | 1 | yes | the surface |
| `-d` | `--defects` | 1 | yes | the defect numbers, one value per vertex |
| `-o` | `--out` | 1 | yes | the point set written |
| `-l` | `--label` | 1 | no | only the vertices of this label |
| `-c` | `--control` | 0 | no | the old control-point format instead of JSON |
| `-h` | `--help` | 0 | no | the help (status 0) |

plus the parser's own `--version` (`mris_defects_pointset freesurfer 8.2.0` on standard output,
status 0) and `--all-info`. A required option missing: the help on standard output, then the error
`missing required input '--out'` (the first missing one, long name), status 2; an unknown argument:
the error `unexpected argument '<arg>'`, status 2 (observed). No argument at all is three missing
options: the help, `missing required input '--surf'`, status 2.

### 1.1 The help

The text FreeSurfer's help renderer makes of the program's help: name, synopsis
`mris_defects_pointset [options] -s <surface> -d <defects> -o <pointset>`, the description
`Produces a pointset file containing the locations of each topological defect in a surface`, the
required options (`-s, --surf FILE` Input surface; `-d, --defects FILE` Input defect label (must
match the surface dimensions); `-o, --out FILE` Output pointset file (json)), the optional ones
(`-l, --label FILE` Restrict pointset to this label (must be in input surface space); `-c,
--control` Save output in old control point format (v6 compatible)) and the reporting line,
exactly as the official program prints it with `-h` (observed).

The program never sets the program name the library's messages carry: they say `no name` (for
example the label reader's `no name: could not open label file <name>`).

## 2. The inputs

All messages of this section on standard output, each followed by a flush:

1. `Reading in surface <surface>` (the name as given), then the surface read as every FreeSurfer
   program reads one (`specs/freesurfer-surfio.md`: by name or magic number, scanner coordinates
   moved to tkregister space). Unreadable: the reader's messages, then the error `could not read
   surface`.
2. `Reading in defect segmentation <defects>`, then the defect numbers read as a volume
   (`specs/freesurfer-io.md`: any volume format by name, a curvature file by its magic number;
   recon-all's `?h.defect_labels` is a curvature file). Unreadable: the reader's messages, then the
   error `could not read defect segmentation`. The value of vertex `v` is the volume's voxel
   (`v`, 0, 0), frame 0, as a `float`.
3. The volume's width must equal the surface's vertex count; otherwise the error `error: defect
   overlay (<width> points) does not match surface (<n> vertices)` (the word `error:` twice).
4. With `--label`: `Reading in label <label>`, the label read (unreadable: the reader's messages, for a file that is not there `No such file or directory`, then `error: Invalid argument`, then `error: no name: could not open label file <name>`;
   then the error `could not read label`). Every vertex the label does not hold gets the value 0. A
   label point whose vertex number is the surface's vertex count or more: the mask's message
   `ERROR: MRISlabel2Mask(): label vertex <v> is >= nvertices <n>` on standard output (flushed),
   then FS-1399 (§7). A negative vertex number is a voxel write outside the mask (FS-53 of
   `specs/freesurfer-mri.md`'s voxel access; no recorded label has one).

## 3. The defects

- The number of defects `N` is the largest `(int) value` over the vertices (0 when there is none
  above 0); `(int)` truncates toward zero, and a value beyond the `int` range or NaN gives
  `INT_MIN` (x86-64's conversion).
- Each vertex with `k = (int) value` of 1 or more belongs to defect `k` (by default; FreeSurfer's
  own placement in FS-1398, §7).
- Defects are taken in increasing number; a defect without vertices is skipped (no point).

## 4. The centroids

For each defect with vertices: the sums, in `double`, of its vertices' current `x`, `y`, `z`
(`float` values, added in increasing vertex order, starting from 0), each divided by the vertex
count (in `double`). When the surface holds a valid volume geometry, the centroid is taken from
tkregister RAS to scanner RAS: the matrix `vox2ras · inverse(tkregister vox2ras)` of a volume with
the surface's geometry (its dimensions, voxel sizes, direction cosines, centre;
`specs/freesurfer-core.md`'s matrices, in `float`), made once at the first centroid; the point's
coordinates rounded to `float`, multiplied as the column `(x, y, z, 1)` by that matrix in `float`,
the result's first three elements back to `double`. A geometry whose tkregister vox2ras cannot be
inverted (a voxel size of 0) ends the program in that product: `MatrixMultiply(): m2 is null ` and
a line ` break <FreeSurfer's build path>/utils/matrix.cpp:729` on standard output, the error
`MatrixMultiply: m2 is null` (after the error stream's `error: No such file or directory`) and
status 252 (observed). Without a valid geometry nothing is converted.

Each point carries the value 1, index 0, count 0, no label name.

## 5. The output

The points in defect order, written to `<pointset>`:

- by default as a JSON point set (`specs/freesurfer-io.md`'s point-set writer: `data_type`
  `fs_pointset`, each point's coordinates with `%g`, index, value, count and `legacy_stat` 1, then
  `vox2ras`): `vox2ras` is `scanner_ras` when the surface holds a valid volume geometry, else
  `tkreg`;
- with `-c` as control points: each point `x y z` (`%g`), then `info`, `numpoints <n>`,
  `useRealRAS 1`.

A file that cannot be created is not written, silently (FS-1400). Then `#VMPC#
mris_defects_pointset <VmPeak>` (the process's peak virtual memory in kB, from
`/proc/self/status`) and `mris_defects_pointset done` on standard output, status 0.

## 6. Observed (the official program)

- recon-all's 24 calls inside `defect2seg` (12 runs, both hemispheres, `--label
  ?h.nofix.cortex.label`): every point set the same as the recorded one; 10 defects on ds000005
  sub-01's left hemisphere (observed).
- A defect number of 16,777,220 on a 13-vertex surface: FreeSurfer makes a list of 16,777,220
  defects (about 400 MB) and leaves that vertex out (3 points; the default 4).

## 7. Defects and switches

The default corrects; `reproduce` (`--upstream-defects reproduce`) gives the official program's
behaviour:

- **FS-1398**: FreeSurfer counts the defects by `(int) value` but places each vertex in the defect
  `(int)(value - 1) + 1`, the subtraction in `float`. A value strictly between 0 and 1 is in no
  defect for the count but in defect 1 for the centroids (when some vertex reaches 1; with none,
  the program crashes: status 139, standard output's unflushed part lost); a value of 2^24 or more
  whose `float` minus 1 rounds back up to the value is placed one past the last defect and left
  out. By default every vertex is placed by `(int) value`; noted where the two places differ.
- **FS-1399**: a label with a vertex number beyond the surface: after the mask's message the
  official program crashes (status 139); by default the error `the label <label> does not fit the
  surface <surface>`, status 1.
- **FS-1400**: a point set that cannot be written ends with status 0 after `done`; by default the
  error `could not write <pointset>`, status 1 (no `#VMPC#`, no `done`).
- FS-17: a value beyond the `int` range or NaN: by default saturated (`INT_MAX` or `INT_MIN`, NaN
  0), so a value above `INT_MAX` is a defect of its own; `reproduce` `INT_MIN` (in no defect).

## 8. Validation plan

- The 24 calls `defect2seg` makes in the recordings (`oracles/freesurfer-8.2.0/runs/`, the subject's
  `surf/?h.orig.nofix`, `surf/?h.defect_labels`, `label/?h.nofix.cortex.label`): every point set
  equal to the recorded `surf/?h.defects.pointset` byte for byte; on three runs also without
  `--label` and with `-c` against the official program.
- Black-box cases against the official program (one thread, the oracle-output cache): a tessellated
  surface with a valid geometry and numbers 1, 2 and 4 (3 empty), the same with a label, an `int`
  volume with `-c`, a 13-vertex triangle surface without geometry with a curvature file, values
  between 0 and 1 with and without whole defects, NaN (from its bits), 3e9, -5, 2.5, -0.5, a short
  overlay, a label beyond the surface, an output in a missing folder, a missing surface, overlay and
  label, no argument, `-h`, a missing `-o`, an unknown option, `--control` without geometry,
  `--version`, a geometry with voxel size 0; compare the exit status, both streams (the `#VMPC#`
  number and a missing overlay's folder masked) and each output's bytes.
- Golden cases on every platform (the same cases; inputs made with integer arithmetic).
- Speed at 1, 4 and 8 threads against the official program (`OMP_NUM_THREADS`), alternating, on
  recorded calls; memory against the official program's peak (`tests/parity/test_memory_peak.py`'s
  rule).
