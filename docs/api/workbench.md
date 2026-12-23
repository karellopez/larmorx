# Connectome Workbench's `wb_command` (surfaces and values on them)

`lx.workbench` (command line `larmorx workbench wb_command -<command> ...`) has the commands of Connectome Workbench
2.2.1 that fMRIPrep runs, one after the other. Today:

| Command | Python | What it does |
|---|---|---|
| [`-metric-mask`](#metric-mask) | `lx.workbench.metric_mask` | sets the values outside a region to 0 |
| [`-surface-apply-affine`](#surface-apply-affine) | `lx.workbench.surface_apply_affine` | moves a surface by an affine transform |
| [`-surface-sphere-project-unproject`](#surface-sphere-project-unproject) | `lx.workbench.surface_sphere_project_unproject` | moves a sphere as a registration moved another one |

A *surface* is a file of vertices and triangles (`.surf.gii`); a *metric* has a value, or a column of values for each
map, on every vertex (`.func.gii`, `.shape.gii`).

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica** in the `larmorx-gpl` package (`crates-gpl/larmorx-gpl-workbench`,
[PROVENANCE](../../crates-gpl/larmorx-gpl-workbench/PROVENANCE.md)). Workbench is under the GNU GPL (version 2 or later),
and the replica under version 3: it is a program of its own, which `larmorx` runs, and
`larmorx.ReplicaNotFoundError` says how to install it when it is missing. A clean room is planned: until then
`implementation="clean-room"` raises `NotImplementedError` in Python and ends the command with an error.

With `upstream_defects="reproduce"` it gives Workbench's exit status, messages and files, byte for byte, on every case
compared ([metric-mask](../validation/workbench-metric-mask.md),
[surface-apply-affine](../validation/workbench-surface-apply-affine.md),
[surface-sphere-project-unproject](../validation/workbench-surface-sphere-project-unproject.md)). By default it differs only
where a defect below is corrected.

**Speed.** Files are read side by side and columns compressed side by side, on as many threads as given; Workbench does
both on one. First estimates, on a busy computer and surfaces of 123,004 vertices: 1.3 to 2.4 times Workbench's speed on
one thread and 1.3 to 4.2 times on eight, with a fifth to a third of its memory. The result is the same for any number of
threads.

## Python

```python
import larmorx as lx

# a metric masked by a region of interest
masked = lx.workbench.metric_mask("bold.func.gii", "atlasroi.shape.gii", out="masked.func.gii")
masked.data        # float32, a row for each vertex and a column for each map

# a surface moved by an affine: a file, or an array
moved = lx.workbench.surface_apply_affine("lh.white.surf.gii", "world.txt")

# fMRIPrep's call: a subject's sphere.reg, aligned with fsaverage, brought to fsLR
sphere = lx.workbench.surface_sphere_project_unproject(
    "sub-01_hemi-L_desc-reg_sphere.surf.gii",
    "fsaverage.L.sphere.164k_fs_L.surf.gii",
    "fs_L-to-fs_LR_fsaverage.L_LR.spherical_std.164k_fs_L.surf.gii",
)
```

Every function takes files or objects in memory and returns an object:

- `lx.workbench.Metric(data, names=(), structure=None, metadata={})`: `data` has a row for each vertex and a column for
  each map (one column may be a plain list of values); `names` are the columns' names, `structure` the part of the brain
  (`"CortexLeft"`, `"CortexRight"`, ...). A function takes an array too.
- `lx.workbench.Surface(coordinates, triangles, structure=None, metadata={})`: x, y, z in millimetres for each vertex, and
  three vertices, counted from 0, for each triangle.
- `Metric.load(path)`, `metric.save(path)`, `Surface.load(path)`, `surface.save(path)` read and write GIFTI files.
- A result also has `implementation` (what made it) and `log` (the program's messages).

The options that every function has:

| Python | Command line | Meaning |
|---|---|---|
| `out` | the output's name | also writes the result to this file |
| `provenance=True` | without `-disable-provenance` | the file says how it was made |
| `n_threads=0` | `--n-threads` before `workbench` (or `OMP_NUM_THREADS`) | threads; 0: every logical CPU |
| `implementation="auto"` | `--implementation` | `auto` or `replica` |
| `upstream_defects="fix"` | `--upstream-defects` | `fix` or `reproduce` |

## The command line

`larmorx workbench wb_command` takes what `wb_command` takes: the same arguments, options, exit status (0, or 255 for
any failure), messages and help.

```bash
larmorx workbench wb_command -metric-mask bold.func.gii atlasroi.shape.gii masked.func.gii
larmorx --n-threads 4 workbench wb_command -metric-mask           # the command's help
larmorx-gpl workbench wb_command -list-commands                   # the companion program alone
```

Workbench's own options may stand anywhere: `-disable-provenance`, `-logging <level>`, `-nifti-output-datatype`,
`-nifti-output-range` and, checked and without effect here, `-simd` and the three for CIFTI files. `-help`,
`-arguments-help`, `-global-options`, `-gifti-help`, `-volume-help`, `-cifti-help`, `-parallel-help`, `-version`,
`-list-commands`, `-all-commands-help` and `-completion` work.

### metric-mask

`-metric-mask <metric> <mask> <metric-out> [-column <column>]`

| `wb_command` | Python | Meaning |
|---|---|---|
| `<metric>` | `metric` | the values |
| `<mask>` | `mask` | another metric on the same vertices: its first column is kept where it is greater than 0; 0, negative numbers and NaN are outside |
| `<metric-out>` | `out` | the result; every other value is 0 |
| `-column` | `column` | only this column, by its number from 1 or its name |

### surface-apply-affine

`-surface-apply-affine <in-surf> <affine> <out-surf> [-flirt <source-volume> <target-volume>]`

| `wb_command` | Python | Meaning |
|---|---|---|
| `<in-surf>` | `surface` | the surface |
| `<affine>` | `affine` | a text file of three or four rows of four numbers, or in Python an array: from millimetres to millimetres, as NIfTI's headers mean them |
| `<out-surf>` | `out` | the result |
| `-flirt` | `flirt=(source, target)` | the affine is the matrix that FSL's FLIRT gave for these two volumes; only their headers are read |

### surface-sphere-project-unproject

`-surface-sphere-project-unproject <sphere-in> <sphere-project-to> <sphere-unproject-from> <sphere-out>`

| `wb_command` | Python | Meaning |
|---|---|---|
| `<sphere-in>` | `sphere_in` | the sphere to move, aligned with the next one |
| `<sphere-project-to>` | `sphere_project_to` | the registration's sphere before it |
| `<sphere-unproject-from>` | `sphere_unproject_from` | the registration's sphere after it, on the same mesh |
| `<sphere-out>` | `out` | `sphere_in`'s mesh after the registration, at a radius of 100 mm |

Each vertex goes where the nearest triangle of `sphere_project_to` went. So two registrations can be put one after the
other, or one turned round.

## What differs from Workbench on purpose

- `ProgramProvenance` in an output names larmorx, with the version of Workbench it follows.
- Addresses (`https://...`) are refused: larmorx opens no network connection.
- `-list-commands`, `-all-commands-help` and `-completion` know the commands that larmorx has.
- A GIFTI file may be in UTF-8, UTF-16, UTF-32, ISO-8859-1 or ISO-8859-15; other encodings, which Workbench reads
  through its library, are refused with a message.
- Levels of `-logging` below `INFO` print nothing more: Workbench's own traces are left out.

## Defects of `wb_command`

Corrected by default, each named by a line on standard error and by a `larmorx.UpstreamDefectWarning` in Python:

- **WB-01**: a long dash or an accent in a file's name is rewritten, so the file is not found.
- **WB-02**: characters that are not ASCII are dropped from names and metadata in the output.
- **WB-03**: a name with `]]>` makes an output that no program can read.
- **WB-04**: a surface read as big-endian text is written with that label and little-endian bytes: other programs read
  wrong coordinates.
- **WB-05**: base64 with line breaks, which the format allows, is refused.
- **WB-06**: a vertex number or label that no 32-bit integer holds (NaN, 3e9) becomes -2147483648: the nearest number.
- **WB-07**: an output whose name is not ASCII is written under another name, and a file of the given name is deleted.
- **WB-08**: `-metric-mask` crashes on a mask without columns: an error, exit status 255.
- **WB-09**: base64 is decoded past the end of its memory, which can crash the program.
- **WB-10**: a file with a negative number of rows gives an error in the C++ library's words: a readable one.
- **WB-11**: in `-surface-sphere-project-unproject`, a triangle whose first two vertices are at one place catches vertices
  far from it, which go to a wrong place or to NaN: it counts as its edges.
