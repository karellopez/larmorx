<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_curvature.toml: edit that. -->
# mris_curvature (how a surface bends at each vertex)

`lx.freesurfer.mris_curvature` (command line `larmorx freesurfer mris_curvature`) is FreeSurfer 8.2.0's `mris_curvature`. Measures how a surface bends at each vertex: its mean and Gaussian curvatures, and others made from them.

The program writes its files beside the surface's, with an ending for each (`lh.white.H`, `lh.white.K`); given a surface in memory the values come back
in memory. recon-all runs it twice a hemisphere: on the white surface, and on the inflated one, whose mean curvature is the first map that spheres are
registered by.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-curvature.md).

It has **a clean room** too (`crates/larmorx-fs-surfaces`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_curvature.md`](../../specs/mris_curvature.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-surfaces/PROVENANCE.md); [the record](../validation/freesurfer-curvature.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

With `upstream_defects="reproduce"` it gives every value of FreeSurfer's files and every line it prints: recon-all's calls on the recorded heads, and
seeded surfaces with seeded options. By default it differs only where a defect below is corrected.

**Not in it yet**, each refused by its name: `patch` (`-p`), `map` (`-param`), and on the command line `-curvs`, `-H`, `-K`, `-k1`, `-k2` and `-k1k2`.

**Speed**, first estimates on a busy machine, one thread on both sides, recon-all's two calls: 0.24 s on the white surface (FreeSurfer 1.3 s) and 2.5 s
on the inflated one (FreeSurfer 32 to 51 s).

## Python

`lx.freesurfer.mris_curvature(surface, *, write=False, larger=False, smaller=False, between=False, quotient=False, by_sum=False, stretched=False, folded=False, averages=None, normalize=False, median=False, thresh=None, nbrs=None, distances=None, within=None, seed=None, map=None, patch=False, suffix=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_curvature("surf/lh.white.preaparc", write=True)                     # recon-all's call: lh.white.preaparc.H and .K
r = lx.freesurfer.mris_curvature(lx.freesurfer.read_surface("surf/lh.white"), write=True)
r.mean, r.gaussian                                                                         # arrays
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisCurvatureResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `mean` | `np.ndarray` or `Path` or `None` | The mean curvature. |
| `gaussian` | `np.ndarray` or `Path` or `None` | The Gaussian curvature. |
| `maximum` | `np.ndarray` or `Path` or `None` | The larger principal curvature. |
| `minimum` | `np.ndarray` or `Path` or `None` | The smaller one. |
| `difference` | `np.ndarray` or `Path` or `None` | Their distance. |
| `ratio` | `np.ndarray` or `Path` or `None` | Their ratio. |
| `contrast` | `np.ndarray` or `Path` or `None` | Their difference by their sum. |
| `stretch` | `np.ndarray` or `Path` or `None` | The stretch. |
| `negative` | `np.ndarray` or `Path` or `None` | The curvature at folded triangles. |
| `parameterized` | `np.ndarray` or `Path` or `None` | The values read from `map`. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_curvature [options] <surface>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_curvature` | Python | Meaning |
|---|---|---|
| `-w` | `write=True` | The mean and the Gaussian curvature. |
| `-max` | `larger=True` | The larger of the two principal curvatures. |
| `-min` | `smaller=True` | The smaller one. |
| `-diff` | `between=True` | How far the two lie apart. |
| `-ratio`, `-defect` | `quotient=True` | The one by the other. |
| `-contrast` | `by_sum=True` | Their difference by their sum. |
| `-stretch` | `stretched=True` | How far each vertex's neighbours lie from where they were on `?h.smoothwm` beside the surface. |
| `-neg` | `folded=True` | The curvature at folded triangles. |
| `-A` | `averages` | Averages the values over neighbours so many times (0). |
| `-N` | `normalize=True` | Brings the values to a mean of 0 and a standard deviation of 1. |
| `-median` | `median=True` | Does so by the median. |
| `-thresh` | `thresh` | Cuts the values off at the level that this part of the vertices stays below (0.999). |
| `-nbrs` | `nbrs` | How many rings of neighbours the curvature is measured on (2). |
| `-distances`, `-vnum` | `distances` | Also takes neighbours further away: up to so many rings, so many of each. |
| `-distance` | `within` | Or all within so many mm, on a sphere. |
| `-seed` | `seed` | The seed of the random choice of those neighbours (recon-all: 1234). |
| `-param` | `map` | Reads the values from a map on the sphere instead (an atlas's `.tif`, or a file of `mrisp_paint`). |
| `-P` | `patch=True` | The surface is a patch. |
| `-suffix` | `suffix` | Put into the files' names before the ending. |
| `<surface>` | `surface` | The surface; its name begins with the hemisphere (`lh.white`). |
| `-mgz`, `-mgh`, `--mgz`, `--mgh` | | The same values as volumes. |
| `-curvs`, `-H`, `-K`, `-k1`, `-k2`, `-k1k2` | | Programs of their own: one curvature of another way of measuring, as a volume; use the command line. |
| `-nparam` | | A frame of `map` other than the first: use the command line. |
| `-V` | | A vertex to report on. |
| `--help`, `--usage`, `-?`, `-U`, `--version` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_curvature`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-364**: MRIShistoThresholdCurvature (mris_curvature's outlier removal) of a surface whose unripped curvatures are all equal, or one of which is not finite (NaN, infinite), writes far outside its 1,000-bin histogram: a segmentation fault.
- **FS-372**: the discrete curvatures (MRIScomputeSecondFundamentalFormDiscrete, mris_curvature's), at a vertex whose faces do not form one fan around it (a vertex on the surface's border, two fans meeting at one vertex), read before the vertex's face list and can write past their own list (an undefined result or a crash) before reporting the vertex.
- **FS-377**: the principal curvatures' outlier removal (MRIScomputeSecondFundamentalFormThresholded with a threshold of 0 or more; mris_curvature -thresh) of a surface whose unripped principal curvatures k1 (or k2) are all equal, or one of which is not finite (NaN, infinite), writes far outside its 1,000-bin histogram: a segmentation fault.
- **FS-1006**: reading a patch from a GIFTI file name (MRISreadPatch, MRISreadPatchNoRemove: mris_convert, mri_surf2surf, mris_curvature and other programs given a patch) reads the file as a new surface that it never returns: the program's surface is left whole (not a patch) and the read reports success; a GIFTI file that cannot be read crashes the program.
- **FS-974**: sampling a surface's long-range neighbours (MRISsampleDistances: mris_register, mris_sphere, mris_curvature) with the progress report on (Gdiag's heartbeat bit) divides by zero on a surface of fewer than 10 vertices: the program crashes (signal 8).
- **FS-2260**: mris_curvature -stretch without the smoothwm surface beside the input crashes (status 139) after the reader's messages; larmorx ends with status 1 there by default (reproduce: status 139).
- **FS-2261**: mris_curvature -distance without the sphere beside the input goes on: every vertex lies at the origin, is moved a little for want of a normal, and the neighbours are those that chance puts near; larmorx ends with the message for a sphere that does not read and its status by default (reproduce: FreeSurfer's neighbours).
- **FS-1604**: mris_curvature -distance with a neighbourhood that reaches 5,000 vertices goes on writing neighbours past its room for 5,000 (memory the program does not own); larmorx stops the list at 5,000, in both modes, noted.
- **FS-1605**: mris_curvature on a surface name without a dot ends with the message 'could not scan hemisphere from' followed by memory contents instead of the name; larmorx names the input by default and leaves the name empty in reproduce, noted.
- **FS-1606**: mris_curvature -p with a patch name whose first dot is its first or second character takes the hemisphere from memory before the name (memory contents) to find the surface beside it; larmorx takes the part before the dot, in both modes, noted.
- **FS-1607**: mris_curvature ends with status 0 when an output other than the mean curvature (.K, .diff, .ratio, .contrast, .neg, .max, .min, .stretch, .param) cannot be written, after the writer's messages; larmorx ends with status 1 there by default (reproduce: goes on).
- **FS-1608**: mris_curvature with an option missing a numeric value (-distances, -distance, -thresh, -nbrs, -seed, -a, -v, -nparam, -curvs and its kin) at the end of the arguments reads a NULL argument and crashes (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139).
- **FS-1609**: mris_curvature -curvs (and -H, -K, -k1, -k2, -k1k2) with a neighbourhood size that is not a number uses a value never set (memory contents); larmorx ends with a message and status 1 by default and uses 0 in reproduce, noted.
- **FS-1610**: mris_curvature -curvs (and its kin) with an output name of 2,000 bytes or more aborts (a checked buffer of 2,000 bytes); larmorx uses the whole name by default (reproduce: the abort).
- **FS-1614**: a map on the sphere (mrisp_paint's template, mris_curvature -param's file) sampled at a frame it does not have (a number after # or -f outside it, or, with -n, the one after the last) is read outside the image's memory: values that depend on the process, or a crash for a negative or a far frame; larmorx ends with a message and status 1 by default (reproduce: zeros there, noted, and status 139 for a negative frame of a map of 128 KiB or more).
- **FS-1615**: a map on the sphere (mrisp_paint, mris_curvature -param) whose image does not hold float values (an 8-bit or colour TIFF or JPEG image) is read as if it did, past its end; larmorx ends with a message and status 1 by default (reproduce: the bytes that exist, zeros past them, noted).
- **FS-1616**: a surface without usable angles on the sphere (every vertex at one place, coordinates so large that their squares overflow) given to mrisp_paint or mris_curvature -param makes the sampling read far outside the map: a crash (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139).
- **FS-1622**: mris_curvature -param with a file that cannot be read goes on without a map after the reader's messages and crashes (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
