# `mri_tessellate` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.4-13: the command line, the tessellation, what it prints and writes,
every message, the exit statuses, the defects with their switches, and the validation plan, §7).
Written by the replica's author (track C, relay 63) as the spec writer: behaviour, maths,
conventions and messages, for the clean room (`larmorx-fs-topology`), which works from this file,
the library modules' specs (`specs/freesurfer-io.md` for reading volumes, the tags and the
command line recorded in a file; `specs/freesurfer-volume.md` for `MRIchangeType` and the
volume's tkregister and scanner vox2ras; `specs/freesurfer-core.md` for the version options, the
help's rendering, error messages and the matrix printing; the surface library's specs for the
library's tessellation and `MRISwrite`, used only with `-new` or `FS_GII`) and black-box runs of
the official program only.

Conventions: those of `specs/mri_mask.md` (C's formats; an **error** is FreeSurfer's error message
on standard error; `ErrorExit(code)` that message and the end with `code`'s status: -1 gives 255,
-2 254, -3 253, -4 252). "Standard output" is buffered: what was printed before a crash is lost
when the output is a file or a pipe.

## 1. The command line

`mri_tessellate [options] <invol> [<labelvalue>] <outsurf>`.

1. The full command line is kept first (the `--all-info` text: program name, arguments, version,
   time stamp, user, machine, platform, compiler) for the surface's command-line tag (§4).
2. The version options (`--version`, `--all-info`) as every FreeSurfer program handles them; when
   they were the only arguments, status 0.
3. The variable `FS_GII` with the value `.gii` selects the library's tessellation (as `-new`).
4. While the next argument starts with `-`, it is an option; the text after the dash is compared
   without case:
   - `-help` or `-usage` (that is, `--help`, `--usage`): the help (§1.1), status 0;
   - `-version` (reached only by spellings the version handling does not take, such as
     `--VERSION`): `Version: ##version##` on standard error, status 0;
   - `seed <n>`: the random generator seeded with `strtol(n)` (nothing in the program draws from
     it); `setting seed for random number generator to <atoi(n)>` on standard error;
   - `maxv <n>` or `max_vertices <n>`: the vertex limit `strtol(n)` and the quadrangle limit twice
     it (64-bit, wrapping); `setting max vertices = <n>, and max faces = <2n>` (`%ld`) on standard
     error;
   - `new`: the library's tessellation; `no-new`: the program's own (§3);
   - otherwise by the first character after the dash, uppercased: `H` (any option starting with
     `h`, `-help` with one dash included): the hippocampus mode and the scanner's RAS, `tessellating
     the surface of all hippocampal voxels with different labels` on standard output; `A`: every
     change of value, `tessellating the surface of all voxels with different labels`; `N`: the
     scanner's RAS, `surface saved uses coordinates in the real RAS where c_(r,a,s) != 0`; `?` or
     `U`: the help, status 1; anything else (an argument `-` alone included): `unknown option
     <argument>` on standard error, status 1.
   - `seed`, `maxv` and `max_vertices` as the last argument (no value): FS-1337 (§6).
5. Fewer than two arguments left: the help, status 1.
6. Two arguments left (`<invol> <outsurf>`): the label from the output's file name (its part after
   the last `/`): the character before the first `h.` in it, `r` 127 and `l` 255, then `input fill
   value assumed to be <value> based on output name` on standard output; no `h.`, or another
   character: `ErrorExit(-3)` with `mri_tessellate: if no fillval is specified, then output hemi
   must be` (one line). A name starting with `h.`: FS-1338.
7. Three or more (`<invol> <labelvalue> <outsurf>`; more are ignored): the label is the decimal
   number at the start of `<labelvalue>` (white space, a sign, digits; as `sscanf("%d")`, the
   number cut to 32 bits as `atoi`); one that is not a number: FS-1339.
8. An output name of 1,024 bytes or more: FS-1395.
9. With the library's tessellation: `Using MRIStessellate())` (one bracket too many **(observed)**; after the two version lines of §2), and with `FS_GII` also `FS_GII set to
   .gii`, on standard output.

### 1.1 The help

The help is the rendering of the program's help text (FreeSurfer's `mri_tessellate.help.xml`,
rendered as every FreeSurfer program renders its help: `specs/freesurfer-core.md`) on standard
output.

## 2. The input

- The volume is read (any format FreeSurfer reads). It cannot be read: the reader's messages, then
  `ErrorExit(-1)` with the message `could not open <invol>` and a new line of its own (as FreeSurfer's
  error printing shows a message that ends with one).
- A volume that is not of bytes: `changing type of input volume to 8 bits/voxel...` on standard
  output, then the volume changed to bytes without scaling (`MRIchangeType` to bytes with the
  fractions 0 and 0.999 and no scaling: values rounded and clamped to 0 to 255).
- The hippocampus mode: every voxel whose label is not one of the hippocampal labels set to 0. In a
  byte volume the hippocampal labels are 17 and 53 (the others, 500 to 507 and 550 to 557, cannot
  be bytes). Then every change of value is tessellated (as `-a`).
- Then the version, `8.2.0` and `  8.2.0` (two spaces), on standard output, flushed.

## 3. The tessellation

With the library's tessellation: the library's (`MRIStessellate` of the label and the `-a` flag)
written by `MRISwrite` to the output's name (a triangle file, or GIFTI as `FS_GII` says); a write
that fails ends with status 1; else `mri_tessellate done`, status 0. The metric properties are computed before it is written: a vertex without a normal is moved (surfio §40), and so it is written; the centre a GIFTI file holds is the box's. To an STL file: the file is written, but no `mri_tessellate done`, status 1 (FS-2401, §6).

The program's own, on the volume of bytes `V` (width `W`, height `H`, depth `D`; `V(z, y, x)`):

- Allocations first, in this order, each of zeroed memory: the quadrangles (`maxfaces` of 36 bytes;
  default 20,000,000), two tables of `600 * H * W` `int`s, the vertices (`maxvertices` of 52 bytes;
  default 10,000,000), a table of `800 * H * W` `int`s; the counts of the tables are 32-bit products
  (FS-1340). An allocation the system refuses (a count above what a size can hold, a negative
  `-maxv`, or more than the machine gives) prints `Cannot calloc()` on standard output and ends
  with status 0 (FS-174). Only the memory used becomes resident.
- A *face* between two voxels `a` and `b` adjacent along one axis, both inside the volume, *counts*
  when `V(a) != V(b)` and one of them is the label (or `-a`). It is *oriented from* `a` when
  `V(a)` is the label and `V(b)` is not (with `-a`: whenever `V(a) != V(b)`, so both orientations
  exist).
- The corners `(z, y, x)` with `0 <= z <= D`, `0 <= y <= H`, `0 <= x <= W` are visited slice by slice
  (`z`), row by row (`y`), column by column (`x`). Before each slice `z` that is a multiple of 10,
  once any vertex or quadrangle exists: `slice <z>: <vertices> vertices, <quadrangles> faces` on
  standard output.
- A corner is a *vertex* (numbered in the order found) when one of the 12 faces between the 8
  voxels `(z - dz, y - dy, x - dx)`, `dz, dy, dx` in {0, 1}, counts. Reaching `maxvertices - 1`
  vertices: `ErrorExit(-2)` with `mri_tessellate: max vertices <maxvertices as int> exceeded`.
- Each oriented face of a voxel `(z0, y0, x0)` is a *quadrangle* with a direction `f`: 0 towards
  `z0 - 1`, 1 towards `z0 + 1`, 2 towards `y0 - 1`, 3 towards `y0 + 1`, 4 towards `x0 - 1`, 5 towards
  `x0 + 1`; its four corners `n = 0..3` are, as offsets from `(z0, y0, x0)`:
  f 0: (0,0,0), (0,0,1), (0,1,1), (0,1,0); f 1: (1,0,0), (1,1,0), (1,1,1), (1,0,1);
  f 2: (0,0,0), (1,0,0), (1,0,1), (0,0,1); f 3: (0,1,0), (0,1,1), (1,1,1), (1,1,0);
  f 4: (0,0,0), (0,1,0), (1,1,0), (1,0,0); f 5: (0,0,1), (1,0,1), (1,1,1), (0,1,1).
  A quadrangle is numbered (in the order made) when its corner 0 is reached as a vertex, which is
  the first of its four corners in the visiting order; its corner `n` is the number of the vertex
  at that corner. Reaching `maxfaces - 1` quadrangles: `ErrorExit(-2)` with `mri_tessellate: max
  faces <maxfaces as int> exceeded`.
- At a vertex, the quadrangles are completed in this order (direction, corner): (0,2), (0,3),
  (0,0), (0,1), (2,2), (2,1), (2,0), (2,3), (4,2), (4,3), (4,0), (4,1), (1,2), (1,1), (1,0), (1,3),
  (3,2), (3,3), (3,0), (3,1), (5,2), (5,1), (5,0), (5,3); a quadrangle is made at its (·,0) entry.
  The order matters only for the numbering of the quadrangles.

## 4. The output and the exit statuses

1. `using the conformed surface RAS to save vertex points...` (or, with the scanner's RAS, `using
   real RAS to save vertex points...`) on standard output.
2. The output opened for writing; it cannot be: `ErrorExit(-4)` with `mri_tessellate: could not write
   a file <outsurf>` (and the system's reason, as FreeSurfer's errors give it). Else `writing
   <outsurf>`.
3. The file, big-endian: the 3-byte integer -3 (`ff ff fd`), the number of vertices and of
   quadrangles (3-byte integers); each vertex's position as three `float`s: the 4-vector
   `(x - 0.5, y - 0.5, z - 0.5, 1)` held as `float`s, times the volume's tkregister vox2ras (the
   scanner's vox2ras with the scanner's RAS), the matrix product computed as FreeSurfer's
   `MatrixMultiply` computes in `float`; each quadrangle's four vertex numbers (3-byte integers).
   Before the positions, `using vox2ras matrix:` and the matrix (FreeSurfer's matrix printing,
   five decimals) on standard output.
4. The tags: the "use real RAS" tag (the bytes `00 00 00 04`, then the length `00 00 00 00 00 00 00 04`, then the `int` 0 or 1 in the host's byte order, 4 bytes); with
   the conformed RAS, the old surface-geometry tag (an `int`) followed by the volume's geometry text
   (`valid = 1  # volume info valid`, whatever the volume's own flag says, `filename = <the volume's name as read>`, the extent, voxel
   sizes, direction cosines and centre); the command-line tag with the text of §1.1 and its final
   NUL.
5. Status 0.

## 5. Observed (the official program)

- recon-all's 24 recorded calls (12 runs, both hemispheres): 0.58 to 0.72 s each; peak memory
  34 MiB on a 256^3 head (observed).
- `-maxv 40` on a 32^3 ball: status 254 (`max vertices 40 exceeded`); `-max_vertices -1`: `Cannot
  calloc()`, status 0; an output into a missing folder: status 252 (observed).

## 6. Defects and switches

The default corrects; `reproduce` (`--upstream-defects reproduce`) gives the official program's
behaviour:

- **FS-1337**: `seed`, `maxv` or `max_vertices` without a value: FreeSurfer crashes (status 139,
  standard output lost); by default `mri_tessellate: option <option> needs a value` on standard
  error, the help, status 1.
- **FS-1338**: no label and an output name starting with `h.`: FreeSurfer reads the byte before the
  name; observed: the hemisphere error. Both modes: the hemisphere error (status 253).
- **FS-1339**: a label that is not a number: FreeSurfer tessellates the label 0 (the background),
  status 0; by default `mri_tessellate: the label '<arg>' is not a number` on standard error,
  status 1.
- **FS-1340**: slices of more than 3,579,139 voxels (`600 * H * W` past 2^31 - 1): FreeSurfer's
  table counts wrap; a negative one gives `Cannot calloc()` and status 0 (observed on 2,048 x
  2,048), a positive one too small makes it write past the table (a crash, 139). By default the
  program runs (its tables hold what it uses), noted.
- **FS-2401**: `-new` to an STL file: the writer's 1 is taken for a failure: status 1 and no `mri_tessellate done`, though the file is whole; by default status 0 and the line (rule A).
- **FS-1395**: an output name of 1,024 bytes or more: FreeSurfer aborts (`*** buffer overflow
  detected ***: terminated` on standard error, status 134). By default the name is taken whole
  (the system's own name limits then apply).
- **FS-174**: `Cannot calloc()` ends with status 0; by default status 1.

## 7. Validation plan

- The 24 recorded calls (the replay tool on `oracles/freesurfer-8.2.0/runs/`): every surface the
  same as FreeSurfer's but the command-line tag, in both modes; standard output the same as the
  recorded one.
- Black-box cases against the official program (one thread, the oracle-output cache): every option
  and both label forms, `-a`, `-n`, `-h` on a segmentation, a `float` input, `-new` and `FS_GII`,
  a label without voxels (an empty surface: 0 vertices, 0 quadrangles, the tags), the two limits,
  each failure of §1 to §4 and each defect of §6; compare the exit status, both streams (the
  reader's messages hold the folder of the input: mask it) and each file's bytes up to the
  command-line tag (whose time stamp, user and machine vary) plus its arguments.
- Golden cases on every platform (32^3 volumes made with integer arithmetic).
- Speed at 1, 4 and 8 threads against the official program (`OMP_NUM_THREADS`), alternating, on
  recorded calls; memory against the official program's peak (`tests/parity/test_memory_peak.py`'s
  rule).
