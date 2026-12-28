<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_mergelabels.toml: edit that. -->
# mri_mergelabels (labels put together into one)

`lx.freesurfer.mri_mergelabels` (command line `larmorx freesurfer mri_mergelabels`) is FreeSurfer 8.2.0's `mri_mergelabels`. Puts the vertices of several labels together into one.

A script of FreeSurfer's. A vertex that two labels hold stands twice in the result. `label-cortex` runs it.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-mergelabels.md).

It has **a clean room** too (`crates/larmorx-fs-scripts`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_mergelabels.md`](../../specs/mri_mergelabels.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-scripts/PROVENANCE.md); [the record](../validation/freesurfer-mri-mergelabels-clean-room.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

One reading of each file and one writing of the result; FreeSurfer's script starts some twenty programs. The merged label is FreeSurfer's, byte for byte;
by default it differs only where a file is no label (an error, FreeSurfer writes a label without a count), where a file does not end with a new line (the next
file's first vertex keeps a line of its own) and where the result replaces one of the labels it is made from (it is read first).

**Speed**, a first estimate on a busy machine: two labels in 2 ms (FreeSurfer: 0.1 s).

## Python

`lx.freesurfer.mri_mergelabels(output=None, *, labels=(), folder=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_mergelabels(labels=["lh.V1_exvivo.label", "lh.V2_exvivo.label"])
r.output.vertices
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriMergelabelsResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Label` or `Path` | The label. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_mergelabels [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_mergelabels` | Python | Meaning |
|---|---|---|
| `-i` | `labels` | The labels, two or more. As many as wanted. |
| `-o` | `output` | The label. Without a name it comes back in memory. |
| `-d` | `folder` | Every label of this folder too. |
| `-verbose`, `-echo`, `-debug` | | For looking at its work. |
| `-version` | | FreeSurfer's text. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_mergelabels`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1972**: mri_mergelabels says 'getpwdcmd: Command not found.' on standard error in every run without FreeSurfer's fsfast/bin on the PATH (it asks for a program of that folder, and does not use the answer); corrected: nothing said.
- **FS-1973**: mri_mergelabels joins the last line of a label file that ends without a new line and the first vertex of the next one in one line: one vertex wrong and one lost; corrected: each file's lines start on their own line.
- **FS-1974**: mri_mergelabels merges a file that is not a label (its second line no number of vertices, one line, a folder): the shell's calculator complains, the output's number of vertices is empty or wrong, the end is Done with status 0; corrected: an error that names the file, nothing written (status 1).
- **FS-1975**: mri_mergelabels with an output that is one of its inputs empties the file before it reads it: that label's vertices are lost and still counted; corrected: every input is read first.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
