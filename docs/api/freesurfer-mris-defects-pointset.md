<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_defects_pointset.toml: edit that. -->
# mris_defects_pointset (where a surface's defects lie, as points)

`lx.freesurfer.mris_defects_pointset` (command line `larmorx freesurfer mris_defects_pointset`) is FreeSurfer 8.2.0's `mris_defects_pointset`. Makes a file of points, one in the middle of each defect of a surface, to look at them in a viewer.

The defects are those `mris_fix_topology` found. recon-all makes the file through `defect2seg`, for quality control.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-defects-pointset.md).

It has **a clean room** too (`crates/larmorx-fs-topology`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_defects_pointset.md`](../../specs/mris_defects_pointset.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-topology/PROVENANCE.md); [the record](../validation/freesurfer-first-surface.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

With `upstream_defects="reproduce"` it gives FreeSurfer's files and every printed line. By default the same but for defects' numbers that are no whole
numbers (FS-1398: each vertex belongs to the defect of its number's whole part; `mris_fix_topology` writes whole ones), numbers no integer holds
(FS-17), a label that does not fit the surface (FS-1399) and a file that cannot be written (FS-1400), which are errors.

**Speed**, first estimates on a busy machine, one thread: a surface of 80,036 vertices 0.03 s (FreeSurfer 0.8 s).

## Python

`lx.freesurfer.mris_defects_pointset(surface, defects, output=None, *, label=None, control=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

import json
r = lx.freesurfer.mris_defects_pointset("surf/lh.orig.nofix", defects="surf/lh.defect_labels")
json.loads(r.output)["points"][0]["coordinates"]
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisDefectsPointsetResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `str` or `Path` | The points. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_defects_pointset [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_defects_pointset` | Python | Meaning |
|---|---|---|
| `--surf`, `-s` | `surface` | The surface before its topology was corrected (`lh.orig.nofix`). |
| `--defects`, `-d` | `defects` | Each vertex's defect, 0 for none (`lh.defect_labels`). |
| `--out`, `-o` | `output` | The points. Without a name it comes back in memory. |
| `--label`, `-l` | `label` | Only the defects' vertices in this label. |
| `--control`, `-c` | `control=True` | The points in FreeSurfer's older format. |
| `--help`, `-h` | | FreeSurfer's text. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_defects_pointset`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1398**: mris_defects_pointset counts the defects by each vertex's defect number truncated toward zero, but places a vertex by its number minus 1 (in single precision) truncated: a number between 0 and 1 then joins defect 1 (and with no number of 1 or more the program crashes, status 139), and a number of 2^24 or more whose single-precision value minus 1 rounds back up is placed past the last defect and left out; larmorx places every vertex by its truncated number by default (reproduce: FreeSurfer's places, the crash and the vertex left out), noted.
- **FS-1399**: mris_defects_pointset with a label holding a vertex number beyond the surface's vertices prints the mask's error and then crashes (status 139); larmorx gives a clear error by default (status 1).
- **FS-1400**: mris_defects_pointset ends with status 0 (after its last message, done) when its point set cannot be written: larmorx ends with status 1 and an error by default (reproduce: 0).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
