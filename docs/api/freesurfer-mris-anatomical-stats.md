<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_anatomical_stats.toml: edit that. -->
# mris_anatomical_stats (the cortex measured, region by region)

`lx.freesurfer.mris_anatomical_stats` (command line `larmorx freesurfer mris_anatomical_stats`) is FreeSurfer 8.2.0's `mris_anatomical_stats`. Measures the cortex of a hemisphere, region by region: vertices, area, gray-matter volume, thickness, curvatures.

It reads a subject's folder of recon-all: the surfaces (`white`, `pial`), the thickness and an annotation that says which
region each vertex belongs to. recon-all's `?h.aparc.stats`, `?h.aparc.a2009s.stats` and their like are its tables.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-anatomical-stats.md).

It has **a clean room** too (`crates/larmorx-fs-surfaces`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_anatomical_stats.md`](../../specs/mris_anatomical_stats.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-surfaces/PROVENANCE.md); [the record](../validation/freesurfer-anatomical-stats.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

With `upstream_defects="reproduce"` it gives every line of FreeSurfer's tables but those of the time, the machine and the folder, and every line it
prints: recon-all's calls on the recorded heads, and seeded subjects with seeded options. By default it differs only where a defect below is
corrected. A subject without `stats/brainvol.stats` gets it here too, its numbers FreeSurfer's.

**Speed**, first estimates on a busy machine, recon-all's call on a hemisphere of 119,000 vertices, whole program: 0.38 s on one thread (FreeSurfer
3.2 s), 0.21 s on four and 0.17 s on eight (FreeSurfer 2.6 and 1.8 s); with each vertex's own volume (`th3`) 0.42 s (FreeSurfer 4.2 s).
Memory: 61 MiB (FreeSurfer 167 MiB; with `th3` 398 MiB).

## Python

`lx.freesurfer.mris_anatomical_stats(subject, hemisphere, table=None, *, annotation=None, label=None, cortex=None, color_table=False, th3=None, noglobal=False, nsmooth=None, thickness=None, thickness_range=None, white=None, pial=None, tabular=False, log=None, noheader=False, crosscheck=False, mgz=None, volume=None, histograms=None, surface=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_anatomical_stats("sub-01", "lh", annotation="sub-01/label/lh.aparc.annot",
                                        subjects_dir="derivatives/freesurfer")
r.table.columns["StructName"], r.table.columns["ThickAvg"]
r.table.measures["MeanThickness"].value
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisAnatomicalStatsResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `table` | `StatsTable` or `Path` | The table. |
| `color_table` | `str` or `Path` or `None` | The annotation's names and colours, as a table. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_anatomical_stats [options] <subject> <hemisphere> <surface>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_anatomical_stats` | Python | Meaning |
|---|---|---|
| `-f` | `table` | The table. Without a name it comes back in memory. |
| `-a` | `annotation` | The annotation whose regions are measured; the whole hemisphere without it. |
| `-l` | `label` | A label, by its name in the subject's folder or as a file, measured alone. |
| `-cortex` | `cortex` | The label of the cortex: its vertices, area and mean thickness go into the table's head. |
| `-c` | `color_table` | The annotation's names and colours, as a table. `True`: in memory. |
| `-th3`; `-no-th3` | `th3=True`; `False` | The gray-matter volume between the surfaces, vertex by vertex (it is); else the area times the thickness. |
| `-noglobal` | `noglobal=True` | No measures of the whole brain in the table's head (they need the volumes of the subject). |
| `-nsmooth` | `nsmooth` | Averages the thickness over neighbours so many times first (0). |
| `-t` | `thickness` | The thickness, by its name in the subject's folder (`thickness`). |
| `-i` | `thickness_range` | Only vertices with a thickness in this range count (0 to 20 mm). |
| `-white` | `white` | The name of the inner surface (`white`). |
| `-pial` | `pial` | The name of the outer surface (`pial`). |
| `-b` | `tabular=True` | The printed lines as a table, a region a line. |
| `-log` | `log` | A text file that the printed measures are added to. |
| `-noheader` | `noheader=True` | No head in that text file. |
| `-crosscheck` | `crosscheck=True` | Compares the regions' sum of vertices and area with the cortex's, and prints both. |
| `-mgz`; `-COR` | `mgz=True`; `False` | The volumes' names end in `.mgz` (they do). |
| `-m` | `volume` | The volume of `histograms`, by its name in the subject's folder (`T1`). |
| `-h` | `histograms` | Reads that volume and makes this file, which stays empty, as FreeSurfer's. |
| `<subject>` | `subject` | The subject's name in the folder of the subjects. |
| `<hemisphere>` | `hemisphere` | The hemisphere. |
| `<surface>` | `surface` | The surface that is measured, by its name in the subject's folder (`white`). |
| `-sdir` | `subjects_dir` | |
| `-suffix` | | A warning that the option is gone. |
| `-v` | | A vertex to report on. |
| `--help`, `--usage`, `--version`, `-?`, `-u` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_anatomical_stats`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1635**: mris_anatomical_stats with an option missing its value (or -i its second one) at the end of the arguments reads a NULL argument and crashes (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139).
- **FS-1636**: mris_anatomical_stats goes on when the thickness file cannot be read, after the reader's message, and reports every thickness and volume as 0 with status 0; larmorx ends with a message and status 255 by default (reproduce: the zeros).
- **FS-1637**: mris_anatomical_stats -log with more than one structure (-a) closes the log after the first structure and goes on writing to it: a crash or an abort at the second structure; larmorx writes a line for each structure by default (reproduce: the abort, status 134).
- **FS-1638**: mris_anatomical_stats -i <low> <high> (only thicknesses in that range) has no effect; larmorx takes the mean thickness and its deviation from the vertices whose thickness lies in the range by default (reproduce: from all).
- **FS-1639**: a subject whose white and pial surfaces have different numbers of vertices (mris_anatomical_stats' vertex volumes), or whose segmentation, ribbon and brain mask have different sizes (the brain volume statistics), is read outside its memory; larmorx refuses the surfaces with a message and status 1 by default (reproduce: the origin for the vertices that do not exist, noted) and takes the voxels outside a volume as 0 in both modes, noted.
- **FS-1640**: mris_anatomical_stats with a subjects folder of 1,024 bytes or more (SUBJECTS_DIR or -sdir) aborts (a checked buffer of 1,024 bytes); larmorx keeps the whole name by default (reproduce: the abort).
- **FS-1641**: mris_anatomical_stats -a with an annotation file that holds no colour table reports an error for every vertex and crashes or ends without a result; larmorx ends with the program's own message for it (no color table loaded) and status 251 by default (reproduce: FreeSurfer's end).
- **FS-1642**: mris_anatomical_stats ends with status 0 when -c's colour table cannot be written; larmorx finishes and ends with status 1 by default (reproduce: status 0).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
