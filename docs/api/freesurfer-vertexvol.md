<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/vertexvol.toml: edit that. -->
# vertexvol (the cortex's volume at each vertex)

`lx.freesurfer.vertexvol` (command line `larmorx freesurfer vertexvol`) is FreeSurfer 8.2.0's `vertexvol`. Measures the volume of the cortex at each vertex of a hemisphere, between the white and the outer surface.

A script of FreeSurfer's, which recon-all runs once a hemisphere: it makes `?h.volume`, and `?h.area.mid`, the area half way between the two surfaces.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own. Without that package the function raises
`larmorx.ReplicaNotFoundError` and the command ends with status 127; both say how to install it. A clean room is to be written from
[`specs/vertexvol.md`](../../specs/vertexvol.md). How the replica was compared with FreeSurfer's program: [the record](../validation/freesurfer-vertexvol.md).

## Python

`lx.freesurfer.vertexvol(subject, *, left=False, right=False, th3=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.vertexvol("sub-01", left=True, subjects_dir="derivatives/freesurfer")
lx.freesurfer.read_values(r.lh_volume)                                                               # cubic mm
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `VertexvolResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `lh_volume` | `np.ndarray` or `Path` or `None` | The left hemisphere's volume. |
| `rh_volume` | `np.ndarray` or `Path` or `None` | The right hemisphere's. |
| `lh_area` | `np.ndarray` or `Path` or `None` | The left hemisphere's area half way. |
| `rh_area` | `np.ndarray` or `Path` or `None` | The right hemisphere's. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`vertexvol [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `vertexvol` | Python | Meaning |
|---|---|---|
| `--s` | `subject` | The subject's name in the folder of the subjects. |
| `--lh` | `left=True` | The left hemisphere. |
| `--rh` | `right=True` | The right hemisphere. |
| `--th3`; `--no-th3` | `th3=True`; `False` | The volume of the space between the surfaces, vertex by vertex (it is); else the area times the thickness. |
| `--o` | | Another name for the volume: use the command line. |
| `--log`, `--nolog`, `--no-log`, `--tmp`, `--tmpdir`, `--cleanup`, `--nocleanup` | | Read, and without an effect on anything. |
| `--debug` | | For looking at its work. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto` or `replica`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `vertexvol`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-2023**: FreeSurfer's scripts (bbregister, mri_nu_correct.mni, vertexvol, pctsurfcon, seg2cc and others) and mri_vol2vol, mri_surf2surf and mri_label2label end at once where FREESURFER_HOME is not set (mri_vol2vol and mri_label2vol also without SUBJECTS_DIR), or the folder holds no sources.csh, although most calls read nothing there; larmorx asks for a folder only where it reads one of its files by default, without a notice (reproduce: FreeSurfer's messages and status 1).
- **FS-1976**: vertexvol with a relative SUBJECTS_DIR runs mris_convert inside the subject's surf folder, where the relative name does not lead to the subject: it fails (status 1); corrected: the subjects folder's absolute name.
- **FS-1977**: vertexvol --no-th3 without --o adds the extension of FS_GII twice to its output (lh.volume.gii.gii); corrected: lh.volume.gii.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
