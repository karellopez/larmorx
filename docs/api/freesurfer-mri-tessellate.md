<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_tessellate.toml: edit that. -->
# mri_tessellate (a surface around the voxels of one value)

`lx.freesurfer.mri_tessellate` (command line `larmorx freesurfer mri_tessellate`) is FreeSurfer 8.2.0's `mri_tessellate`. Makes a surface of triangles that follows the sides of a volume's voxels of one value.

recon-all makes the first surface of each hemisphere with it, around the filled white matter (`?h.orig.nofix`), which is then smoothed,
unfolded and corrected.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-tessellate.md).

It has **a clean room** too (`crates/larmorx-fs-topology`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_tessellate.md`](../../specs/mri_tessellate.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-topology/PROVENANCE.md); [the record](../validation/freesurfer-first-surface.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

With `upstream_defects="reproduce"` it gives FreeSurfer's files byte for byte (the time and the user in its command-line record aside) and every
printed line. By default the same but for a label that is not a number (FS-1339: an error; FreeSurfer goes around the voxels of 0), an STL file
of `new` that is told as a failure though it was written (FS-2401), and the failures FS-1337, FS-1340, FS-1395 and FS-174. A row of corners is looked
at whole, many at a time, where FreeSurfer looks at twelve faces around each corner.

**Speed**, first estimates on a busy machine, one thread: a head's filled white matter 0.06 s (FreeSurfer 1.3 s).

## Python

`lx.freesurfer.mri_tessellate(image, value, output=None, *, all_values=False, hippocampus=False, scanner_coordinates=False, new=None, max_vertices=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_tessellate("mri/filled-pretess255.mgz", 255, "surf/lh.orig.nofix")      # recon-all's call
r = lx.freesurfer.mri_tessellate("mri/aseg.mgz", 17)                                          # the left hippocampus, in memory
r.output.faces
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriTessellateResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Surface` or `Path` | The surface. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_tessellate [options] <image> <value> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_tessellate` | Python | Meaning |
|---|---|---|
| `-A` | `all_values=True` | Goes around the voxels of every value, wherever it changes. |
| `-H` | `hippocampus=True` | The same for the hippocampus's values, in scanner coordinates. |
| `-N` | `scanner_coordinates=True` | Writes the surface in scanner coordinates. |
| `-new`; `-no-new` | `new=True`; `False` | Another way of FreeSurfer's to make the surface, which numbers its vertices otherwise. |
| `-maxv`, `-max_vertices` | `max_vertices` | The most vertices it may have. |
| `<image>` | `image` | The volume. |
| `<value>` | `value` | The value of the voxels the surface goes around (recon-all: 255 for the left hemisphere, 127 for the right one). |
| `<output>` | `output` | The surface. Without a name it comes back in memory. |
| `-seed` | | Read, and without an effect on anything. |
| `-help`, `-usage`, `-version`, `-?`, `-U` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_tessellate`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1337**: mri_tessellate -seed, -maxv or -max_vertices given as its last argument, without its value, reads past its arguments and crashes (exit status 139; what it printed to a file or pipe is lost): larmorx prints that the option needs its value and the help, exit status 1.
- **FS-1338**: mri_tessellate without a label value takes the hemisphere from the letter before the first 'h.' of the output's file name; when the name starts with 'h.' it reads the byte before the name (memory the name does not own); larmorx takes it as neither letter, in both modes: the error that the output must name a hemisphere.
- **FS-1339**: mri_tessellate given a label value that is not a number tessellates the label 0 (the background) without a word: larmorx ends with an error (exit status 1) by default (reproduce: FreeSurfer's).
- **FS-1340**: mri_tessellate sizes two of its tables as 600 and 800 times a slice's voxels in int arithmetic: for slices of more than 3,579,139 voxels the size wraps, so the program stops with 'Cannot calloc()' (a negative size) or writes past a table too small (a crash); larmorx's tables are what the program uses by default, noted (reproduce: FreeSurfer's end).
- **FS-1395**: mri_tessellate copies the output's file name into a 1,024-byte buffer that the official build checks: a name of 1,024 bytes or more aborts it (*** buffer overflow detected ***, exit status 134); larmorx takes the name whole by default (reproduce: FreeSurfer's abort), noted.
- **FS-2401**: mri_tessellate -new to an STL file (<name>.stl) writes the file and ends with status 1, without its last line, as if it had failed; corrected: status 0 and the line.
- **FS-1835**: recon-all loses the expert options of a program when they are -n alone (mri_tessellate -n, mri_watershed -n): the program runs without them; corrected: it gets -n.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
