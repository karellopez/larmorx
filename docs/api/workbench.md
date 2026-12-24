# Connectome Workbench's `wb_command` (surfaces and values on them)

`lx.workbench` (command line `larmorx workbench wb_command -<command> ...`) has the commands of Connectome Workbench
2.2.1 that fMRIPrep runs, one after the other. Today:

| Command | Python | What it does |
|---|---|---|
| [`-create-signed-distance-volume`](#create-signed-distance-volume) | `lx.workbench.create_signed_distance_volume` | how far each voxel is from a surface, negative inside |
| [`-metric-fill-holes`](#metric-fill-holes-and-metric-remove-islands) | `lx.workbench.metric_fill_holes` | fills the holes of a region |
| [`-metric-mask`](#metric-mask) | `lx.workbench.metric_mask` | sets the values outside a region to 0 |
| [`-metric-remove-islands`](#metric-fill-holes-and-metric-remove-islands) | `lx.workbench.metric_remove_islands` | keeps the largest part of a region |
| [`-metric-resample`](#metric-resample) | `lx.workbench.metric_resample` | takes values to another mesh |
| [`-surface-affine-regression`](#surface-affine-regression) | `lx.workbench.surface_affine_regression` | the affine between two surfaces of one mesh |
| [`-surface-apply-affine`](#surface-apply-affine) | `lx.workbench.surface_apply_affine` | moves a surface by an affine transform |
| [`-surface-modify-sphere`](#surface-modify-sphere) | `lx.workbench.surface_modify_sphere` | gives a sphere another radius |
| [`-surface-resample`](#surface-resample) | `lx.workbench.surface_resample` | takes a surface to another mesh |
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
compared ([create-signed-distance-volume](../validation/workbench-create-signed-distance-volume.md),
[metric-fill-holes](../validation/workbench-metric-fill-holes.md), [metric-mask](../validation/workbench-metric-mask.md),
[metric-remove-islands](../validation/workbench-metric-remove-islands.md),
[metric-resample](../validation/workbench-metric-resample.md),
[surface-affine-regression](../validation/workbench-surface-affine-regression.md),
[surface-apply-affine](../validation/workbench-surface-apply-affine.md),
[surface-modify-sphere](../validation/workbench-surface-modify-sphere.md),
[surface-resample](../validation/workbench-surface-resample.md),
[surface-sphere-project-unproject](../validation/workbench-surface-sphere-project-unproject.md)). A volume carries the
time it was written, so two runs never give the same bytes of it; the rest is the same. By default it differs only where a
defect below is corrected.

**Speed.** First estimates, on a busy computer and surfaces of 123,004 vertices, against Workbench at the same number of
threads:

- the distance of every voxel to a surface: 14 times as fast on one thread, 5 times on eight;
- values, surfaces and spheres taken to another mesh: 2.5 to 4 times on one thread, 2 to 4 times on eight;
- the commands that are mostly reading and writing: 1 to 2.4 times on one thread, 1.3 to 5 times on eight.

Files are read side by side and columns compressed side by side; Workbench does both on one thread. The memory is a fifth to
two thirds of Workbench's. The result is the same for any number of threads.

## Python

```python
import larmorx as lx

# a metric masked by a region of interest
masked = lx.workbench.metric_mask("bold.func.gii", "atlasroi.shape.gii", out="masked.func.gii")
masked.data        # float32, a row for each vertex and a column for each map

# fMRIPrep's calls: the distance of every voxel to the white surface, and a run's values taken to fsLR
d = lx.workbench.create_signed_distance_volume("lh.white.surf.gii", "sub-01_desc-preproc_T1w.nii.gz")
d.distance          # an lx.Image, negative inside the surface
fslr = lx.workbench.metric_resample(
    "bold.func.gii", "sub-01_hemi-L_space-fsLR_desc-reg_sphere.surf.gii", "fs_LR.32k.L.sphere.surf.gii", "ADAP_BARY_AREA",
    area_surfs=("lh.midthickness.surf.gii", "lh.midthickness.32k.surf.gii"), current_roi="lh.cortex.shape.gii",
)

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
- `lx.workbench.Affine(matrix)`: four rows of four numbers, from millimetres to millimetres.
- Volumes are `lx.Image` objects or NIfTI files.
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
larmorx --n-threads 4 workbench wb_command -metric-mask bold.func.gii atlasroi.shape.gii masked.func.gii
```

A command without arguments prints its help; `-list-commands` lists the commands. The companion program runs alone too:
`larmorx-gpl workbench wb_command ...`.

Workbench's own options may stand anywhere: `-disable-provenance`, `-logging <level>`, `-nifti-output-datatype`,
`-nifti-output-range` and, checked and without effect here, `-simd` and the three for CIFTI files. `-help`,
`-arguments-help`, `-global-options`, `-gifti-help`, `-volume-help`, `-cifti-help`, `-parallel-help`, `-version`,
`-list-commands`, `-all-commands-help` and `-completion` work.

### create-signed-distance-volume

`-create-signed-distance-volume <surface> <refspace> <outvol> [options]`

| `wb_command` | Python | Meaning |
|---|---|---|
| `<surface>` | `surface` | the surface |
| `<refspace>` | `reference` | a volume with the grid of the output (its header alone counts), or in Python an `lx.Image` |
| `<outvol>` | `out` | the distances in millimetres, negative inside |
| `-roi-out <roi-vol>` | `roi=True`, `roi_out` | also 1 where a distance was computed |
| `-fill-value <value>` | `fill_value=0` | the value of the other voxels |
| `-exact-limit <dist>` | `exact_limit=5` | up to here (mm) the exact distance to the nearest triangle |
| `-approx-limit <dist>` | `approx_limit=20` | from there to here a distance by steps from voxel to voxel |
| `-approx-neighborhood <num>` | `approx_neighborhood=2` | how many voxels a step may go |
| `-winding <method>` | `winding="EVEN_ODD"` | how the inside is found: a ray upwards crosses the surface an odd number of times (`EVEN_ODD`), more often inwards than outwards (`NEGATIVE`), not as often inwards as outwards (`NONZERO`); or the nearest triangles' normals (`NORMALS`, for closed surfaces) |

The global options `-nifti-output-datatype` and `-nifti-output-range` say how the volume is stored.

### metric-fill-holes and metric-remove-islands

`-metric-fill-holes <surface> <metric-in> <metric-out> [-corrected-areas <area-metric>]`, and the same for
`-metric-remove-islands`

| `wb_command` | Python | Meaning |
|---|---|---|
| `<surface>` | `surface` | the surface whose edges join the vertices |
| `<metric-in>` | `metric` | a region: the values above 0 |
| `<metric-out>` | `out` | zeros and ones: the region with everything outside filled but the largest connected part; or the region's largest connected part alone |
| `-corrected-areas` | `corrected_areas` | the vertices' areas from a metric, instead of the surface's |

### metric-mask

`-metric-mask <metric> <mask> <metric-out> [-column <column>]`

| `wb_command` | Python | Meaning |
|---|---|---|
| `<metric>` | `metric` | the values |
| `<mask>` | `mask` | another metric on the same vertices: its first column is kept where it is greater than 0; 0, negative numbers and NaN are outside |
| `<metric-out>` | `out` | the result; every other value is 0 |
| `-column` | `column` | only this column, by its number from 1 or its name |

### metric-resample

`-metric-resample <metric-in> <current-sphere> <new-sphere> <method> <metric-out> [options]`

| `wb_command` | Python | Meaning |
|---|---|---|
| `<metric-in>` | `metric` | the values, on `<current-sphere>`'s mesh |
| `<current-sphere>` | `current_sphere` | a sphere in register with the next one |
| `<new-sphere>` | `new_sphere` | the sphere whose mesh the values go to |
| `<method>` | `method` | `ADAP_BARY_AREA`: every value counts by its vertex's area, also on a coarser mesh (it needs areas); `BARYCENTRIC`: the three vertices of the nearest triangle |
| `<metric-out>` | `out` | the values on the new mesh |
| `-area-surfs <current> <new>` | `area_surfs=(current, new)` | two surfaces the vertices' areas are taken from |
| `-area-metrics <current> <new>` | `area_metrics=(current, new)` | or two metrics that hold them |
| `-current-roi` | `current_roi` | where there are data: the values above 0 |
| `-valid-roi-out` | `valid_roi=True`, `valid_roi_out` | also which new vertices got data |
| `-largest` | `largest=True` | the value of the vertex with the largest weight, not the mean |
| `-bypass-sphere-check` | `bypass_sphere_check=True` | any two surfaces that follow one another |

### surface-affine-regression

`-surface-affine-regression <source> <target> <affine-out>`

| `wb_command` | Python | Meaning |
|---|---|---|
| `<source>` | `source` | the surface to move |
| `<target>` | `target` | a surface on the same mesh |
| `<affine-out>` | `out` | the affine that brings the first nearest to the second (least squares), as a text; in Python an `Affine` that `surface_apply_affine` takes |

### surface-apply-affine

`-surface-apply-affine <in-surf> <affine> <out-surf> [-flirt <source-volume> <target-volume>]`

| `wb_command` | Python | Meaning |
|---|---|---|
| `<in-surf>` | `surface` | the surface |
| `<affine>` | `affine` | a text file of three or four rows of four numbers, or in Python an array: from millimetres to millimetres, as NIfTI's headers mean them |
| `<out-surf>` | `out` | the result |
| `-flirt` | `flirt=(source, target)` | the affine is the matrix that FSL's FLIRT gave for these two volumes; only their headers are read |

### surface-modify-sphere

`-surface-modify-sphere <sphere-in> <radius> <sphere-out> [-recenter]`

| `wb_command` | Python | Meaning |
|---|---|---|
| `<sphere-in>` | `sphere` | the sphere |
| `<radius>` | `radius` | the new distance of every vertex from the origin |
| `<sphere-out>` | `out` | the result |
| `-recenter` | `recenter=True` | the middle of its box goes to the origin first |

### surface-resample

`-surface-resample <surface-in> <current-sphere> <new-sphere> <method> <surface-out> [options]`: a surface instead of
values, with the spheres, the methods and the options `-area-surfs`, `-area-metrics` and `-bypass-sphere-check` of
[`-metric-resample`](#metric-resample). In Python `method` is `"BARYCENTRIC"` when it is not given.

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
- **WB-11**: where the nearest point of a surface is looked for, a triangle whose first two vertices are at one place counts
  as a half-line: a sphere's vertices, distances and resampled values near that line are wrong or NaN. It counts as its edges.
- **WB-12**: NaN in a volume of whole numbers of 32 or 64 bits becomes the type's smallest number (or 2^63): 0.
- **WB-13**: a sheared volume's header can get a qform that contradicts its sform: none.
- **WB-14**: with `-winding NORMALS`, voxels nearest to triangles without area get the distance 0: a positive one.
- **WB-15**: with `-winding NORMALS`, voxels nearest to the border of an open surface make the program crash or take a wrong
  normal: the border triangle's own counts.
- **WB-16**: an empty folder with the name of an affine's output is deleted: an error.
- **WB-17**: `-surface-affine-regression` gives unrelated numbers for a surface that lies in a plane: an error.
- **WB-18**: `-metric-resample` and `-surface-resample` with `ADAP_BARY_AREA` give NaN near vertices whose new area is 0: these
  count 0.
- **WB-19**: a surface with 50 or more triangles at one place crashes the program: it gets its answer.
- **WB-20**: `-metric-fill-holes` and `-metric-remove-islands` compare areas as whole square millimetres and can take a smaller
  part for the largest: the areas as they are.
