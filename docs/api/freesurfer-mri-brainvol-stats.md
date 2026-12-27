<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_brainvol_stats.toml: edit that. -->
# mri_brainvol_stats (the volumes of the whole brain and its large parts)

`lx.freesurfer.mri_brainvol_stats` (command line `larmorx freesurfer mri_brainvol_stats`) is FreeSurfer 8.2.0's `mri_brainvol_stats`. Measures the volumes of the brain and its large parts: cortex, white matter, ventricles, cerebellum.

It needs a subject whose surfaces and segmentation (`aseg.mgz`) are finished. The volumes of the cortex and the white matter are those between and inside the
surfaces, the others are counts of voxels. recon-all runs it once a head; the tables of `mri_segstats` and `mris_anatomical_stats` take their first lines from its file.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-brainvol-stats.md).

It has **a clean room** too (`crates/larmorx-fs-measures`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_brainvol_stats.md`](../../specs/mri_brainvol_stats.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-measures/PROVENANCE.md); [the record](../validation/freesurfer-brainvol-stats.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its table is FreeSurfer's, to the last of its twelve decimals: that of recon-all's call on the recorded heads, and of made heads with every kind of label. The
voxels are counted once, a slice a thread, and the counts are whole numbers: the same table for any number of threads.

## Python

`lx.freesurfer.mri_brainvol_stats(subject, *, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_brainvol_stats("sub-01", subjects_dir="derivatives/freesurfer")
lx.freesurfer.read_stats(r.table).measures["TotalGrayVol"].value                          # cubic mm
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriBrainvolStatsResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `table` | `StatsTable` or `Path` or `None` | The volumes. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_brainvol_stats [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_brainvol_stats` | Python | Meaning |
|---|---|---|
| `--subject`, `-s` | `subject` | The subject's name in the folder of the subjects. |
| `--sd` | `subjects_dir` | |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_brainvol_stats`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-411**: a newer-style FreeSurfer program without a help text (mri_brainvol_stats) run without a required input prints, before its error, a help line chosen by memory never written: No xml string passed. when that memory holds 0, otherwise an XML parser's message.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
