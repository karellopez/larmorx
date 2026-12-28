<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_add_new_tp.toml: edit that. -->
# mri_add_new_tp (a time point added to a finished base)

`lx.freesurfer.mri_add_new_tp` (command line `larmorx freesurfer mri_add_new_tp`) is FreeSurfer 8.2.0's `mri_add_new_tp`. Adds a time point to a subject's finished longitudinal base without making the base again.

The new time point is registered to the base, and its transforms and its name are added to the base's folder; the base's volumes stay as they are. How much the mean volume
would have changed is said in `mri/norm.with_<time point>.ssd.txt`. `recon-all -long <time point> <base> -addtp` runs it.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-recon-all.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/freesurfer-small-scripts.md`](../../specs/freesurfer-small-scripts.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-small-volumes.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

The programs it runs are larmorx's clean rooms, in one process; its files are FreeSurfer's, byte for byte.

## Python

`lx.freesurfer.mri_add_new_tp(base, time_point, *, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_add_new_tp("sub-01_base", "sub-01_ses-4", subjects_dir="derivatives/freesurfer")
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriAddNewTpResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `mean` | `Image` or `Path` or `None` | The mean of all time points with the new one, which the base does not use. |
| `to_base` | `LinearTransform` or `Path` or `None` | From the time point to the base. |
| `from_base` | `LinearTransform` or `Path` or `None` | From the base to the time point. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_add_new_tp [options] <base> <time_point>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_add_new_tp` | Python | Meaning |
|---|---|---|
| `<base>` | `base` | The base. |
| `<time_point>` | `time_point` | The time point, whose recon-all is finished. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_add_new_tp`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-2083**: mri_add_new_tp looks for the new time point's norm.mgz twice and never for the base's: without it the first registration fails instead; corrected: ERROR: cannot find <base>/mri/norm.mgz.
- **FS-2201**: mri_add_new_tp keeps the last / of a name (a folder's name completed by the shell) in the files' names (three_to_b/.lta, two/_to_b.lta): the first registration's transform cannot be written, and a time point that is in the base already is not found there; corrected: the names without their last /.
- **FS-2202**: mri_add_new_tp adds the time point's name to the base's list before its last step: when mri_concatenate_lta fails, the next try is refused (already contained in base); corrected: the name last.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
