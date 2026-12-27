<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_seg_diff.toml: edit that. -->
# mri_seg_diff (what was changed in a segmentation, and the changes put into another)

`lx.freesurfer.mri_seg_diff` (command line `larmorx freesurfer mri_seg_diff`) is FreeSurfer 8.2.0's `mri_seg_diff`. Finds what was changed by hand from one segmentation to another, or puts such changes into a segmentation.

With `seg2` and `diff` it writes where the two differ; with `diff_in` and `merged` it applies such a volume to a segmentation made anew. A voxel of 256 is one that was not
changed. recon-all keeps the edits of `aseg.mgz` in this way when it makes the segmentation again (`aseg.manedit.mgz`).

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-recon-all.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/freesurfer-small-scripts.md`](../../specs/freesurfer-small-scripts.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-small-volumes.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its volumes are FreeSurfer's, byte for byte.

## Python

`lx.freesurfer.mri_seg_diff(segmentation, *, seg2=None, diff=False, diff_force=False, diff_in=None, merged=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_seg_diff("aseg.auto.mgz", seg2="aseg.mgz", diff="aseg.manedit.mgz")
r.diff                                                                  # None where nothing was changed
r = lx.freesurfer.mri_seg_diff("aseg.auto.new.mgz", diff_in="aseg.manedit.mgz", merged="aseg.mgz")
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriSegDiffResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `diff` | `Image` or `Path` or `None` | Its value where the two differ, 256 elsewhere; not written where they are the same. |
| `merged` | `Image` or `Path` or `None` | The segmentation with the changes of `diff_in`. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_seg_diff [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_seg_diff` | Python | Meaning |
|---|---|---|
| `--seg1`, `--seg` | `segmentation` | The segmentation without the changes. |
| `--seg2` | `seg2` | The one with them. |
| `--diff` | `diff` | Its value where the two differ, 256 elsewhere; not written where they are the same. `True`: in memory. |
| `--diff-force` | `diff_force=True` | Written all the same. |
| `--diff-in` | `diff_in` | Such changes. |
| `--merged` | `merged` | The segmentation with the changes of `diff_in`. `True`: in memory. |
| `--checkopts`, `--nocheckopts`, `--debug`, `--help`, `--version` | | For the command line. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_seg_diff`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1807**: mri_seg_diff does not compare the sizes of its two volumes: the voxels one of them does not have are read from other memory, or crash the program; corrected: an error, status 1 (reproduce reads those voxels as 0).
- **FS-1808**: mri_seg_diff ends with status 0 when its output volume cannot be written; corrected: status 1 after the writer's messages.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
