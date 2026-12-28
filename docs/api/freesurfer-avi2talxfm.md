<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/avi2talxfm.toml: edit that. -->
# avi2talxfm (a registration between voxels as a talairach.xfm)

`lx.freesurfer.avi2talxfm` (command line `larmorx freesurfer avi2talxfm`) is FreeSurfer 8.2.0's `avi2talxfm`. Makes a `talairach.xfm` of a transform between the voxels of two volumes.

The matrix is the one that Washington University's registration leaves (`talairach_avi`): from the target's voxels to the volume's.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-classic-small.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/freesurfer-classic-small.md`](../../specs/freesurfer-classic-small.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-small-transforms.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its transforms are FreeSurfer's, digit for digit; by default it ends with an error where FreeSurfer writes a wrong transform (a volume or a matrix that is not there).

## Python

`lx.freesurfer.avi2talxfm(volume, target, vox2vox, output=None, *, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.avi2talxfm("orig_nu.mgz", "mni305.cor.mgz", "vox2vox.txt", "talairach.auto.xfm")
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `Avi2talxfmResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `str` or `Path` | From the volume's scanner coordinates to the target's. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`avi2talxfm [options] <volume> <target> <vox2vox> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `avi2talxfm` | Python | Meaning |
|---|---|---|
| `<volume>` | `volume` | The volume that was registered. |
| `<target>` | `target` | What it was registered to. |
| `<vox2vox>` | `vox2vox` | The matrix, four rows of numbers; lines with a `#` are passed over. |
| `<output>` | `output` | From the volume's scanner coordinates to the target's. Without a name it comes back in memory. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `avi2talxfm`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1678**: mri_matrix_multiply with a file that does not hold a whole matrix (an empty one, say): the numbers it lacks stay those of the matrix read before it, and a wrong product is written with status 0; avi2talxfm then writes a wrong talairach.xfm when its vox2vox file is missing; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's product.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
