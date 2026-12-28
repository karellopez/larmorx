<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_map_cpdat.toml: edit that. -->
# mri_map_cpdat (control points brought to another space)

`lx.freesurfer.mri_map_cpdat` (command line `larmorx freesurfer mri_map_cpdat`) is FreeSurfer 8.2.0's `mri_map_cpdat`. Maps a file of control points to another volume's space by a linear transform.

`recon-all -long` brings the control points of a time point to its longitudinal run with it. With `tomni305` and `frommni305` the transform is a subject's own to the MNI305
space (`talairach.xfm`); `slf` gathers the points of many subjects there.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-longitudinal.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/freesurfer-longitudinal.md`](../../specs/freesurfer-longitudinal.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-small-transforms.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its points are FreeSurfer's, digit for digit; by default it differs only where a defect below is corrected (points in scanner coordinates with `slf`).

## Python

`lx.freesurfer.mri_map_cpdat(points=None, output=None, *, lta=None, tomni305=None, frommni305=None, slf=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_map_cpdat("tmp/control.dat", "long/tmp/control.dat", lta="tp1_to_tp1.long.base.lta")
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriMapCpdatResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `str` or `Path` | The points in the other space. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_map_cpdat [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_map_cpdat` | Python | Meaning |
|---|---|---|
| `-in`, `--in` | `points` | The points (`tmp/control.dat`). |
| `-out`, `--out` | `output` | The points in the other space. Without a name it comes back in memory. |
| `-lta`, `--lta` | `lta` | The transform. |
| `-tomni305`, `--tomni305` | `tomni305` | A subject, whose points go to the MNI305 space. |
| `-frommni305`, `--frommni305` | `frommni305` | A subject, to whose space points of the MNI305 space go. |
| `-slf`, `--slf` | `slf` | A list of subjects: every point of all of them in the MNI305 space. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_map_cpdat`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-2088**: mri_concatenate_lta (a .xfm output), mri_map_cpdat, mri_fuse_segmentations, mri_compile_edits and mri_diff end as if an output had been written that could not be (status 0, or a crash for some of their text files); larmorx ends with status 1 (reproduce: FreeSurfer's end), noted.
- **FS-2091**: names longer than the room for them: mri_compile_edits cuts a file name at 1,023 bytes and goes on with it, mri_map_cpdat -slf writes past its 2,000 bytes (memory corruption); larmorx keeps the name whole (reproduce: the cut one in mri_compile_edits), noted.
- **FS-2092**: mri_map_cpdat -slf takes control points in scanner coordinates (useRealRAS 1 in the file) for the surfaces' coordinates, so they land away from their place; corrected by default (reproduce: FreeSurfer's places), noted.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
