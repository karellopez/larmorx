# `mris_extract_main_component` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.4-14: the command line, the components, what it prints and writes,
every message, the exit statuses, the defects with their switches, and the validation plan, §7).
Written by the replica's author (track C, relay 64) as the spec writer: behaviour, maths,
conventions and messages, for the clean room (`larmorx-fs-topology`), which works from this file,
the library modules' specs (`specs/freesurfer-surfio.md` for reading and writing surfaces, the
neighbour counts and the kinds of surface file; `specs/freesurfer-core.md` for the help's rendering
and error messages) and black-box runs of the official program only.

Conventions: those of `specs/mri_mask.md` (C's formats; an **error** is FreeSurfer's error message
on standard error; `ErrorExit(code)` that message and the end with `code`'s status: -1 gives 255,
-5 251).

## 1. The command line

`mris_extract_main_component <input_surface> <output_surface>`.

- Fewer than two arguments: the help (§1.1) on standard output, status 255. Arguments after the
  second are ignored. There are no options: `--help`, `--version` and the like are taken as file
  names (with fewer than two arguments, the help).
- The program's name in its messages is `argv[0]` as given (recon-all gives
  `mris_extract_main_component`).

### 1.1 The help

The text FreeSurfer's help renderer makes of the program's help (name, synopsis
`mris_extract_main_component input_surface output_surface`, the description of 60 asterisks, the
two positional arguments, the reporting line), exactly as the official program prints it with no
argument (observed).

## 2. The input

The surface is read as every FreeSurfer program reads one (`specs/freesurfer-surfio.md`: any of
its formats by name or magic number, a quadrangle file split into triangles, scanner coordinates
moved to tkregister space, the 1-, 2- and 3-hop neighbours). A surface that cannot be read: the
reader's own messages, then the error `<argv[0]>: could not load surface <input>` (`ErrorExit` with
-1: status 255). A volume's name (`.mgz`, `.nii`, ...): the reader's error `MRISread(): input
<input> does not appear to be a surface (ext=<extension>, MRIS_VOLUME_FILE)`, status 251. A surface without a face: `ASSERTION FAILED: .../utils/mrisurf_metricProperties.cpp:4260 mris->dist_nsize == 0`, status 139; a text file with a vertex taken out: `ASSERTION FAILED: .../utils/mrisurf_topology.cpp:1246 !v->ripflag`, 139; faces taken out are read (FS-03: by default the message, status 1; `mris_euler_number`, `mris_defects_pointset` and `mri_tessellate`'s kin read the same way).

## 3. The components

All on standard error, in this order (each piece starts with a new line, `\n`, and has none at its
end):

1. `\ncounting number of connected components...`
2. The components, numbered from 1 in the order of their lowest vertex index. Vertex `u` belongs to
   the component of vertex `s` when `s` is among `u`'s own 1-hop neighbours (the read's neighbour
   lists), taken to closure: a component is the smallest set holding its first vertex and every
   vertex not in an earlier component that names one of its members as a 1-hop neighbour. (The
   read's neighbour lists are symmetric, so this is the ordinary connected component through
   edges.) A vertex without faces is a component of its own.
3. For each component `k`, `\n   <n> voxel in cpt #<k>: X=<x> [v=<v>,e=<e>,f=<f>] located at
   (<cx>, <cy>, <cz>)` with `n` and `v` its vertex count; `e` the sum over its vertices of their
   1-hop neighbour counts, then halved (integer division); `f` the faces whose **first** vertex is
   in it; `x = v - e + f`; the centre the sums of its vertices' current `x`, `y`, `z` in `float`
   (single precision, added in increasing vertex order), each divided by `v` (as a `float`),
   printed with `%f` (six decimals; a NaN as `nan` or `-nan` by its sign).
4. `\nFor the whole surface: X=<sum of x> [v=<sum of v>,e=<sum of e>,f=<sum of f>]`.
5. With one component or none: `\nOne single component has been found` then `\nnothing to do`.
   With more: `\n<count> components have been found` then `\nkeeping component #<k> with <n>
   vertices`, the first component with the most vertices.

## 4. The output and the exit statuses

The main component is written as a new triangle surface (`specs/freesurfer-surfio.md`'s writer,
the format from the output's name: binary triangle file by default; ASCII, GIFTI, STL, VTK, ...
by their names; `FS_GII` as the writer takes it): its vertices in their order (current
coordinates), the faces all of whose vertices are in it, in their order, renumbered. The new surface
keeps the input's volume geometry and real-RAS flag; it carries **no** command-line records (the
input's are not kept, none is added). Even with one component the surface is written again this
way (a quadrangle input comes out as triangles). Its faces have no normals: an STL file holds zeros there.

Then `\ndone\n\n` on standard error and status 0. An output that cannot be written: the writer's
messages (for the binary triangle file `MRISwriteTriangularSurface(<name>): can't create file`
after `No such file or directory`; an STL file says nothing), then still `\ndone\n\n` and status 0
(FS-1396). An output name of 1,024 bytes or more: the writer's buffer check aborts (`*** buffer
overflow detected ***: terminated`, status 134; the surface library's FS-126).

## 5. Observed (the official program)

- recon-all's 24 recorded calls (12 runs, both hemispheres, written in place): one component each
  (observed; `X=-14` and 119,308 vertices on ds000005 sub-01's left hemisphere); 0.46 s per
  recorded call at 4 threads.
- The help with no argument and with one: status 255; a missing input: the reader's GIFTI attempt,
  `No such file or directory`, the error, status 255; a volume as the input: status 251 (observed).

## 6. Defects and switches

The default corrects; `reproduce` (`--upstream-defects reproduce`) gives the official program's
behaviour:

- **FS-1396**: an output that cannot be written ends with status 0 after `done`; by default the
  program ends with status 1 after the writer's messages (no `done`).
- **FS-1397**: the component numbers are kept in 16-bit signed vertex marks. From the 32,768th
  component on, the number stored no longer equals the component's: no vertex joins it, so every
  later vertex is a component of its own (`1 voxel in cpt #<k>: X=0 [v=0,e=0,f=0] located at
  (-nan, -nan, -nan)`: nothing counted, the centre 0/0; each piece is counted when it is found, so a later vertex whose mark comes round to an earlier piece's number is not in that piece's counts, though it is in the file); from the 65,536th the stored numbers wrap
  (the 65,536th component's vertex keeps the mark 0; from the 65,537th they equal earlier
  components' numbers, and a vertex whose stored number equals the kept component's is kept with
  it). The kept component is then the largest of the first 32,767 (observed: 32,769 tetrahedra
  then an octahedron: FreeSurfer reports 32,781 components and keeps the first tetrahedron). By
  default the numbers are whole: 32,770 components, the octahedron kept; noted.

## 7. Validation plan

- The 24 recorded calls (the replay tool on `oracles/freesurfer-8.2.0/runs/`): every surface the
  same as FreeSurfer's but the triangle file's `created by` line, in both modes.
- Black-box cases against the official program (one thread, the oracle-output cache): a
  quadrangle surface of several pieces (pieces touching at an edge and at a corner, a ring), one
  piece, scanner coordinates, a triangle file with a lone vertex and a tie, the ASCII, GIFTI, STL
  and VTK outputs, the call in place, the help, a missing input, a volume as the input, the
  outputs that cannot be written, an argument more, NaN coordinates (built from their bits), a
  long output name, `FS_GII`, more than 32,767 components; compare the exit status, both streams
  and each output's bytes (a triangle file's `created by` line and a GIFTI file's `UserName` and
  `Date` left out).
- Golden cases on every platform (surfaces made with integer arithmetic).
- Speed at 1, 4 and 8 threads against the official program (`OMP_NUM_THREADS`), alternating, on
  recorded calls; memory against the official program's peak (`tests/parity/test_memory_peak.py`'s
  rule).
