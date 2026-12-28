<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_matrix_multiply.toml: edit that. -->
# mri_matrix_multiply (matrices of files multiplied)

`lx.freesurfer.mri_matrix_multiply` (command line `larmorx freesurfer mri_matrix_multiply`) is FreeSurfer 8.2.0's `mri_matrix_multiply`. Multiplies the matrices of transform files, each as it is or inverted, and writes the product.

The product is taken in the order given, first `im`, then the inverses of `iim`; the command takes the two in any order. It reads tkregister's `.dat` and `.reg`, MINC's `.xfm`,
FSL's matrices (`fsl`) and MATLAB's files. FreeSurfer's scripts of the Talairach transform run it.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-classic-small.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/freesurfer-classic-small.md`](../../specs/freesurfer-classic-small.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-small-transforms.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its files are FreeSurfer's, digit for digit; by default it differs only where a defect below is corrected (the translations before an `.xfm`).

## Python

`lx.freesurfer.mri_matrix_multiply(output=None, *, im=(), iim=(), fsl=False, bin=False, subject=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_matrix_multiply("product.dat", im=["a.dat", "b.dat"], iim=["c.dat"])
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriMatrixMultiplyResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Path` | The product, a `.dat` or a `.xfm` (any name with `fsl`). |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_matrix_multiply [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_matrix_multiply` | Python | Meaning |
|---|---|---|
| `-im` | `im` | The matrices. As many as wanted. |
| `-iim` | `iim` | The matrices whose inverses follow them. As many as wanted. |
| `-fsl` | `fsl=True` | Every file is one of FSL's. |
| `-bin` | `bin=True` | The product's directions as 1, 0 and -1. |
| `-s` | `subject` | The subject's name in a `.dat`. |
| `-om` | `output` | The product, a `.dat` or a `.xfm` (any name with `fsl`). |
| `-v` | | Says each file as it is read and written. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_matrix_multiply`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1675**: mri_matrix_multiply with a .xfm input: the file holds three rows, and FreeSurfer leaves the fourth as the last matrix read had it, zeros for the first: the translations of the matrices before it are lost from the product, and it cannot be inverted (-iim); larmorx takes the fourth row as 0 0 0 1 by default (rule A), noted; reproduce: FreeSurfer's product.
- **FS-1676**: mri_matrix_multiply with a matrix that cannot be inverted: FreeSurfer's message names what lies before its arguments in memory instead of the file, and it ends with status 0 without an output; larmorx names the file and ends with status 1 by default, noted; reproduce: status 0.
- **FS-1677**: mri_matrix_multiply with -im, -iim or -om as its last argument (a crash), or with more than 100 inputs or outputs (written past its tables); larmorx ends with an error, or takes them all, by default, noted; reproduce: the crash's status, 139, for the missing file.
- **FS-1678**: mri_matrix_multiply with a file that does not hold a whole matrix (an empty one, say): the numbers it lacks stay those of the matrix read before it, and a wrong product is written with status 0; avi2talxfm then writes a wrong talairach.xfm when its vox2vox file is missing; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's product.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
