<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_jacobian.toml: edit that. -->
# mris_jacobian (how much a map changed each vertex's area)

`lx.freesurfer.mris_jacobian` (command line `larmorx freesurfer mris_jacobian`) is FreeSurfer 8.2.0's `mris_jacobian`. Measures how much larger or smaller each vertex's area is on one surface than on another with the same vertices.

Between a white surface and its registered sphere it says how much the cortex was stretched to meet the atlas; both areas are taken by the surfaces' whole. recon-all runs it once a
hemisphere (`?h.jacobian_white`).

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-jacobian.md).

It has **a clean room** too (`crates/larmorx-fs-measures`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_jacobian.md`](../../specs/mris_jacobian.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-measures/PROVENANCE.md); [the record](../validation/freesurfer-jacobian.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its values are FreeSurfer's: those of recon-all's calls on the recorded heads, and of every option; by default it differs only where a defect below is corrected,
and in the last bit of some logarithms (the correctly rounded ones; `upstream_defects="reproduce"`: FreeSurfer's).

## Python

`lx.freesurfer.mris_jacobian(surface, mapped, output=None, *, log=False, invert=False, noscale=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_jacobian("surf/lh.white.preaparc", "surf/lh.sphere.reg")
r.output                                                                         # 1 where nothing changed
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisJacobianResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `np.ndarray` or `Path` | The second area by the first. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_jacobian [options] <surface> <mapped> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_jacobian` | Python | Meaning |
|---|---|---|
| `-log` | `log=True` | Its logarithm (to the base 10). |
| `-invert` | `invert=True` | Values below 1 become -1 by the value. |
| `-N` | `noscale=True` | The areas as they are, not by the surfaces' whole. |
| `<surface>` | `surface` | The surface. |
| `<mapped>` | `mapped` | The same vertices elsewhere, a file (`lh.sphere.reg`). |
| `<output>` | `output` | The second area by the first. Without a name it comes back in memory. |
| `-V` | | A vertex to report on. |
| `-help`, `-usage`, `-version`, `-?`, `-H`, `-U` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_jacobian`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1611**: mris_jacobian ends with status 0 when its output curvature cannot be written, after the writer's messages; larmorx ends with status 1 by default (reproduce: status 0).
- **FS-1612**: mris_jacobian -v without its vertex number at the end of the arguments reads a NULL argument and crashes (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139).
- **FS-1613**: mris_jacobian with a mapped surface holding a coordinate that is not finite (NaN or infinity; the reader of positions does not refuse them as the surface reader does) crashes (signal 11) when it computes the surface's areas; larmorx ends with a message and status 1 by default (reproduce: status 139).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
