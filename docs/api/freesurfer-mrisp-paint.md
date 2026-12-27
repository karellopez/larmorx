<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mrisp_paint.toml: edit that. -->
# mrisp_paint (an atlas's map seen from a subject's vertices)

`lx.freesurfer.mrisp_paint` (command line `larmorx freesurfer mrisp_paint`) is FreeSurfer 8.2.0's `mrisp_paint`. Reads a map on the sphere, such as an atlas's folding, at the vertices of a registered sphere.

recon-all reads with it the average folding of the atlas at each vertex of the subject (`?h.avg_curv`).

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mrisp-paint.md).

It has **a clean room** too (`crates/larmorx-fs-measures`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mrisp_paint.md`](../../specs/mrisp_paint.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-measures/PROVENANCE.md); [the record](../validation/freesurfer-paint.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its values are FreeSurfer's: those of recon-all's calls on the recorded heads, and of every option; by default they differ only where a defect below is corrected, and in their last bits
(the vertices' angles correctly rounded: at most some millionths; `upstream_defects="reproduce"`: FreeSurfer's).

## Python

`lx.freesurfer.mrisp_paint(map, sphere, output=None, *, frame=None, averages=None, normalize=False, square_root=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

atlas = "average/lh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif"                     # in FreeSurfer's folder
r = lx.freesurfer.mrisp_paint(atlas, "surf/lh.sphere.reg", frame=6, averages=5)          # recon-all's call
r.output
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrispPaintResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `np.ndarray` or `Path` | The map's values. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mrisp_paint [options] <map> <sphere> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mrisp_paint` | Python | Meaning |
|---|---|---|
| `-F` | `frame` | Which of the map's pages (0; the atlas of folding has three for each of its measures). |
| `-A` | `averages` | Averages the values over neighbours so many times (0). |
| `-N` | `normalize=True` | Divides them by the root of the next page, the spread between subjects. |
| `-S` | `square_root=True` | Their square roots. |
| `<map>` | `map` | The map, a `.tif` of FreeSurfer's atlases. |
| `<sphere>` | `sphere` | The registered sphere. |
| `<output>` | `output` | The map's values. Without a name it comes back in memory. |
| `-coords`, `-variance`, `-SDIR` | | A map of positions, and a comparison with a subject's own values: use the command line. |
| `-NFRAMES` | | Not made by FreeSurfer either. |
| `-W`, `-V` | | For looking at its work. |
| `-help`, `-usage`, `-version`, `-?`, `-H`, `-U` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mrisp_paint`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1614**: a map on the sphere (mrisp_paint's template, mris_curvature -param's file) sampled at a frame it does not have (a number after # or -f outside it, or, with -n, the one after the last) is read outside the image's memory: values that depend on the process, or a crash for a negative or a far frame; larmorx ends with a message and status 1 by default (reproduce: zeros there, noted, and status 139 for a negative frame of a map of 128 KiB or more).
- **FS-1615**: a map on the sphere (mrisp_paint, mris_curvature -param) whose image does not hold float values (an 8-bit or colour TIFF or JPEG image) is read as if it did, past its end; larmorx ends with a message and status 1 by default (reproduce: the bytes that exist, zeros past them, noted).
- **FS-1616**: a surface without usable angles on the sphere (every vertex at one place, coordinates so large that their squares overflow) given to mrisp_paint or mris_curvature -param makes the sampling read far outside the map: a crash (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139).
- **FS-1617**: mrisp_paint with an option missing its value (-coords, -SDIR, -NFRAMES, -a, -f, -v, -variance's field number) at the end of the arguments reads a NULL argument and crashes (signal 11); -variance with fewer values takes the environment's strings for them and ends with the help; larmorx ends with a message and status 1 by default (reproduce: status 139, or the help).
- **FS-1618**: mrisp_paint -variance with a field computed from the surface (0, the inflated surface's mean curvature, or 2, the smoothed white surface's) always stops with a failed assertion (signal 11); larmorx computes it on the surface's largest neighbourhood, as the program means to, by default (reproduce: the assertion).
- **FS-1619**: mrisp_paint -variance with a subject's file that cannot be read crashes (signal 11) while it writes its error message, which names a value never given; larmorx writes the message with the file's name and ends with status 252 by default (reproduce: status 139).
- **FS-1620**: mrisp_paint ends with status 0 when its output (the curvature file, or -coords' surface) cannot be written, after the writer's messages; larmorx ends with status 1 by default (reproduce: status 0).
- **FS-1621**: mrisp_paint with a subjects folder of 1,024 bytes or more (-SDIR, or SUBJECTS_DIR with -variance) aborts (a checked buffer of 1,024 bytes); larmorx keeps the whole name by default (reproduce: the abort).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
