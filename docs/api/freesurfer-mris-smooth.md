<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_smooth.toml: edit that. -->
# mris_smooth (a surface smoothed)

`lx.freesurfer.mris_smooth` (command line `larmorx freesurfer mris_smooth`) is FreeSurfer 8.2.0's `mris_smooth`. Smooths a surface by moving each vertex to the average of its neighbours, and measures its curvature and areas.

recon-all smooths with it the surface that follows the voxels' sides, before its topology is mended, and the white surface, from which
`mris_inflate` starts.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-smooth.md).

It has **a clean room** too (`crates/larmorx-fs-surfaces`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_smooth.md`](../../specs/mris_smooth.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-surfaces/PROVENANCE.md); [the record](../validation/freesurfer-smooth.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

With `upstream_defects="reproduce"` it gives every byte of FreeSurfer's surfaces and maps but their dates, and every line it prints: recon-all's calls
on the recorded heads, and seeded surfaces with seeded options. By default it differs only where a defect below is corrected.

**Speed**, first estimates on a busy machine, one thread on both sides, one adult's white surface smoothed three times: 0.6 s (FreeSurfer 1.8 s).
Memory: 50 MiB (FreeSurfer 144 MiB).

## Python

`lx.freesurfer.mris_smooth(surface, output=None, *, iterations=None, averages=None, surface_alone=False, curvature_name=None, area_name=None, normalize=False, rescale=False, nbrs=None, gaussian_norm=None, momentum=None, gaussian_threshold=None, dilations=None, passes=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_smooth("surf/lh.white", iterations=3)
r.output.vertices, r.curvature
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisSmoothResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Surface` or `Path` | The smoothed surface. The curvature and the areas are written beside the input, as `<hemisphere>.<curvature_name>` and `<hemisphere>.<area_name>`; with the output in memory they come back in memory, and nothing is written. |
| `curvature` | `np.ndarray` or `Path` or `None` | The mean curvature of each vertex; `None` when it is not written. |
| `area` | `np.ndarray` or `Path` or `None` | The area at each vertex; `None` when it is not written. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_smooth [options] <surface> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_smooth` | Python | Meaning |
|---|---|---|
| `-n` | `iterations` | How many times the vertices are averaged (10). |
| `-a` | `averages` | How many times the curvature is averaged (10). |
| `-nw` | `surface_alone=True` | Writes neither the curvature nor the areas. |
| `-c` | `curvature_name` | The curvature's name (`curv`). |
| `-b` | `area_name` | The areas' name (`area`). |
| `-normalize` | `normalize=True` | Normalizes the curvature: a mean of 0 and a standard deviation of 1. |
| `-r` | `rescale=True` | Brings the surface back to its first area. |
| `-nbrs` | `nbrs` | How many rings of neighbours the curvature is measured on (2). |
| `-g` | `gaussian_norm` | Smooths where the Gaussian curvature is above the first number, and averages it so many times. |
| `-m` | `momentum` | The momentum of that smoothing (0). |
| `-gt` | `gaussian_threshold` | Smooths the most curved part of the surface alone: all but this part. |
| `-d` | `dilations` | Adds so many rings of neighbours to that part (5). |
| `-p` | `passes` | How many times over (1). |
| `<surface>` | `surface` | The surface; its name says the hemisphere (`lh.white`). |
| `<output>` | `output` | The smoothed surface. The curvature and the areas are written beside the input, as `<hemisphere>.<curvature_name>` and `<hemisphere>.<area_name>`; with the output in memory they come back in memory, and nothing is written. Without a name it comes back in memory. |
| `-seed`, `-area` | | Read, and without an effect on anything. |
| `-v`, `-w` | | A vertex to report on, and snapshots while the program runs. |
| `--help`, `--usage`, `--version`, `-?`, `-h`, `-u` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_smooth`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-996**: the soap-bubble smoothing of a surface's positions (MRISsoapBubbleVertexPositions: mris_fix_topology, mris_make_surfaces, mris_smooth; the weighted one) reads the diagnostic vertex (Gdiag_no) before each pass without checking that the surface has it: a diagnostic vertex beyond the surface's vertices reads memory outside them (its report printed from there, or a crash).
- **FS-1136**: mris_smooth -g: a vertex whose Gaussian curvature lies 2^31 or more histogram bins above the smallest is never marked for smoothing (its bin number, past the range of int, becomes INT_MIN on x86-64): larmorx marks it by default (reproduce: unmarked), noted.
- **FS-1137**: mris_smooth -g with a count of smoothing steps whose halving never gives exactly 2 (3, 5, 6, 7, ..., 0, 1 or a negative count) never ends: larmorx takes a count below 2 as the last stage by default; reproduce ends with an error where FreeSurfer loops forever.
- **FS-1138**: mris_smooth given an option without its value (the last argument) reads past its arguments and crashes (signal 11): larmorx names the option and prints the help (status 1) by default; reproduce: the crash's status.
- **FS-1139**: mris_smooth copies a curvature or area name (-c, -b) or a -g snapshot's name into a 1,024-byte buffer that the official build checks: 1,024 bytes or more abort it (*** buffer overflow detected ***, exit status 134); larmorx takes the name whole by default (reproduce: FreeSurfer's abort), noted.
- **FS-1884**: mris_smooth whose smoothed surface, curvature or area cannot be written (a folder that is not there) prints the writers' messages and ends with status 0: a script goes on without the file; larmorx prints the same lines and ends with status 1 by default (reproduce: status 0).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
