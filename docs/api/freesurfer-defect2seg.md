<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/defect2seg.toml: edit that. -->
# defect2seg (a surface's defects as a volume)

`lx.freesurfer.defect2seg` (command line `larmorx freesurfer defect2seg`) is FreeSurfer 8.2.0's `defect2seg`. Makes a volume of the defects that the topology's correction found, each with a number of its own.

A script of FreeSurfer's for quality control: the defects of the left hemisphere are 1001, 1002, ..., those of the right one 2001, 2002, .... recon-all runs it once a head.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-defect2seg.md).

It has **a clean room** too (`crates/larmorx-fs-scripts`, Apache-2.0), in `pip install larmorx`, written from
[`specs/defect2seg.md`](../../specs/defect2seg.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-scripts/PROVENANCE.md); [the record](../validation/freesurfer-defect2seg-clean-room.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

The script is a function here: no shell and no other program is started. On the recorded heads of both streams the labels and the points are FreeSurfer's, byte for byte, every voxel
of the volume is, and every line of the log. The colours in the volume's table are drawn: the same ones at every run here, others at every run of FreeSurfer's (FS-04; both the same
with `FREESURFER_SEED`).

**Speed**: a recorded head in 0.7 s on one thread and 0.6 s on four or eight (FreeSurfer: 13 s on the same quiet machine).

## Python

`lx.freesurfer.defect2seg(subject, *, cortex=None, lh_only=False, rh_only=False, log=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.defect2seg("sub-01", cortex=True, subjects_dir="derivatives/freesurfer")          # recon-all's call
lx.load(r.volume).data
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `Defect2segResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `volume` | `Image` or `Path` or `None` | The defects. |
| `lh_points` | `Path` or `None` | The middle of each defect of the left hemisphere, as `mris_defects_pointset` writes it. |
| `rh_points` | `Path` or `None` | Those of the right one. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`defect2seg [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `defect2seg` | Python | Meaning |
|---|---|---|
| `--s`, `--subject` | `subject` | The subject's name in the folder of the subjects. |
| `--cortex`; `--no-cortex` | `cortex=True`; `False` | Only what lies in the cortex. |
| `--lh-only` | `lh_only=True` | The left hemisphere alone. |
| `--rh-only` | `rh_only=True` | The right hemisphere alone. |
| `--log` | `log` | The log's file. |
| `--sd` | `subjects_dir` | |
| `--o`, `--t`, `--lh`, `--rh` | | Each file by its own name, instead of a subject's: use the command line. |
| `--nolog`, `--no-log`, `--tmp`, `--tmpdir`, `--cleanup`, `--nocleanup`, `--debug` | | For looking at its work. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `defect2seg`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1503**: defect2seg --cortex without --s cannot work: no option names the segmentation the cortex label is made from, so the cortex step runs without one and fails (ERROR:, status 1) after the output and temporary folders and the log are made; larmorx gives a clear error first by default.
- **FS-1504**: defect2seg's log line Defect2seg-Run-Time-Min gives the run's seconds divided by 50, not 60; larmorx divides by 60 by default.
- **FS-1505**: defect2seg without --s stops with 'SUBJECTS_DIR: Undefined variable.' (status 1) when SUBJECTS_DIR is not set, after making its output folder, temporary folder and the log's first lines, although it never uses the subjects folder; larmorx leaves the log line 'setenv SUBJECTS_DIR' empty and goes on by default.
- **FS-1506**: defect2seg --sd <dir> always ends the script with 'setenv: Too many arguments.' and exit status 0, before anything is done: a caller sees success and no outputs; larmorx sets SUBJECTS_DIR to <dir> by default.
- **FS-1507**: defect2seg --lh and --rh with fewer than their four words say 'requires three arguments'; larmorx says four by default.
- **FS-1508**: defect2seg --s ignores --log and --nolog: the log is always <subject>/scripts/defect2seg.log; larmorx honours them by default.
- **FS-2203**: fs_temp_dir --base (which fscalc, mergeseg and defect2seg run on their output's folder) with a folder that does not exist, cannot be written or is a file makes its folder elsewhere without a message: in the next of TMPDIR, TMP, TEMP and TEMPDIR that is set and writable, else in /tmp; corrected: Can not write to temporary directory <base>, status 1.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
