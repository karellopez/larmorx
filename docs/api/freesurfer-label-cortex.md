<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/label-cortex.toml: edit that. -->
# label-cortex (the label of the cortex)

`lx.freesurfer.label_cortex` (command line `larmorx freesurfer label-cortex`) is FreeSurfer 8.2.0's `label-cortex`. Makes the label of a hemisphere's cortex: every vertex but those of the midline and around the hippocampus.

A script of FreeSurfer's: the vertices that lie on something other than cortex in the subject's segmentation are left out. recon-all runs it once a hemisphere; in
version 8's stream with `fix_ga`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-label-cortex.md).

It has **a clean room** too (`crates/larmorx-fs-scripts`, Apache-2.0), in `pip install larmorx`, written from
[`specs/label-cortex.md`](../../specs/label-cortex.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-scripts/PROVENANCE.md); [the record](../validation/freesurfer-label-cortex-clean-room.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

The script is a function here: no shell and no other program is started. The label is FreeSurfer's, byte for byte, on the recorded heads of both streams, by
default too, and so is every line of the log (in version 8's stream with `upstream_defects="reproduce"`: see below).

**Speed**, a first estimate on a busy machine: a hemisphere of a recorded head in 0.3 s (FreeSurfer: 10 to 11 s).

`fix_ga` is recon-all's call in version 8's stream: a chain of seven programs that adds the gyrus ambiens, 2 s for a hemisphere on one thread. In it
`mri_vol2surf` leaves out the last point of its line (FS-2356): by default larmorx takes that point too, some counts in the log differ, and the label of the
recorded heads is the same. `--hip-amyg` with a folder of its own (`--o`) makes the second label where FreeSurfer's script forgets it (FS-2514).

## Python

`lx.freesurfer.label_cortex(subject, *, left=False, right=False, fix_ga=None, hip_amyg=None, thresh=None, force=None, log=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.label_cortex("sub-01", left=True, subjects_dir="derivatives/freesurfer")          # recon-all's call
lx.freesurfer.read_label(r.lh).vertices
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `LabelCortexResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `lh` | `Label` or `Path` or `None` | The left hemisphere's label. |
| `rh` | `Label` or `Path` or `None` | The right hemisphere's label. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`label-cortex [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `label-cortex` | Python | Meaning |
|---|---|---|
| `--s` | `subject` | The subject's name in the folder of the subjects. |
| `--lh` | `left=True` | The left hemisphere alone (both without this and `right`). |
| `--rh` | `right=True` | The right hemisphere alone. |
| `--fix-ga`; `--no-fix-ga` | `fix_ga=True`; `False` | Adds the gyrus ambiens, which the segmentation of the hippocampus takes from the cortex (needs `mri/entowm.mgz`). |
| `--hip-amyg`; `--no-hip-amyg` | `hip_amyg=True`; `False` | Also makes the label with the hippocampus and the amygdala (`?h.cortex+hipamyg.label`). |
| `--thresh` | `thresh` | How much a vertex of the gyrus ambiens must face the middle (0.01). |
| `--force`, `--force-update`; `--no-force` | `force=True`; `False` | Makes the labels again even where they are newer than what they are made from. |
| `--log` | `log` | The log's file. |
| `--sd` | `subjects_dir` | |
| `--o` | | Another folder for the labels: use the command line. |
| `--gii` | | Surfaces in GIFTI files: use the command line. |
| `--dontrun`, `--no-run`, `--nolog`, `--no-log`, `--tmp`, `--tmpdir`, `--cleanup`, `--nocleanup`, `--debug` | | For looking at its work. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `label-cortex`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1995**: label-cortex ends with 'FREESURFER: Undefined variable.' (status 1) when the environment does not set FREESURFER, which only the v8 options (FS_V8_XOPTS) need; corrected: FREESURFER_HOME taken for it.
- **FS-1996**: label-cortex --hip-amyg with the v8 options (FS_V8_XOPTS) and their file missing gives the message 'ERROR: cannot find ...' to mri_label2label as its next arguments, which then fails on a volume named ERROR:; corrected: the message, status 1.
- **FS-2514**: label-cortex --o with --hip-amyg looks only at the cortex labels to see whether anything is left to do: where those are newer than what they are made from, the label with the hippocampus and the amygdala is not made though it is not there ('Cortex label update not needed', status 0); corrected: it is made.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
