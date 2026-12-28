<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_inflate.toml: edit that. -->
# mris_inflate (a surface of the cortex inflated, and how deep each vertex lay)

`lx.freesurfer.mris_inflate` (command line `larmorx freesurfer mris_inflate`) is FreeSurfer 8.2.0's `mris_inflate`. Inflates a surface of the cortex: the folds open, and each vertex says how deep it lay in them.

The vertices move under springs that make the surface smooth and a term that keeps the distances between neighbours.
How far each vertex moves along the surface's normal is its sulcal depth, `?h.sulc`. recon-all runs it on
`?h.smoothwm.nofix`, for the topology's correction, and on `?h.smoothwm`, which gives `?h.inflated` and `?h.sulc`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-inflate.md).

It has **a clean room** too (`crates/larmorx-fs-surfaces`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_inflate.md`](../../specs/mris_inflate.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-surfaces/PROVENANCE.md); [the record](../validation/freesurfer-inflate.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its files are FreeSurfer's bit for bit: every coordinate and every depth of recon-all's calls on the recorded heads, and
of every option; by default it differs only where a defect below is corrected. The files are the same for any number of threads.

**Speed.** FreeSurfer goes over every vertex's neighbours, or its faces, about ten times a step, for sixty steps. Here one
pass over the neighbours gives all a step needs, for sixteen vertices side by side, and the surface is cut into patches
that stay in the processor's own memory. A hemisphere of 123,000 vertices, a first estimate on a busy machine, whole
program: 0.8 s on one thread, 0.4 on four, 0.3 on eight (FreeSurfer: about 6, 3.8 and 3.4 s). It holds about 70 MiB
(FreeSurfer: 184).

It reads and writes surfaces in FreeSurfer's binary triangles and quadrangles, GIFTI, VTK, text (`.asc`), `.geo`, `.tri` and
`.ico` and STL. The snapshots of `-explode` (a surface, a patch and a curvature file) are written from the specification alone.

## Python

`lx.freesurfer.mris_inflate(surface, output=None, *, steps=None, averages=None, target_height=None, dist=None, spring_norm=None, spring=None, nspring=None, tspring=None, curv=None, angle=None, area=None, sphere=None, explode=None, dt=None, momentum=None, lm=False, tol=None, avgs=None, nbrs=None, sulc=None, save_sulc=None, mm=False, scale=None, lh=False, rh=False, talairach=False, rusage=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_inflate("surf/lh.smoothwm", "surf/lh.inflated")      # recon-all's call: also surf/lh.sulc
r = lx.freesurfer.mris_inflate("surf/lh.smoothwm")                          # both in memory
r.output.vertices.shape, r.sulcal_depth.shape
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisInflateResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Surface` or `Path` | The inflated surface. The sulcal depth is written beside it, as `<hemisphere>.<sulc>`. |
| `sulcal_depth` | `np.ndarray` or `Path` or `None` | The sulcal depth of each vertex; `None` when it is not written. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_inflate [options] <surface> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_inflate` | Python | Meaning |
|---|---|---|
| `-n` | `steps` | The steps of each pass (10). |
| `-a` | `averages` | How many times the first pass averages the gradient over neighbours (16); each pass halves it. |
| `-f` | `target_height` | The height above its neighbours, relative to their distance, at which a surface counts as smooth and the run ends (0.015). |
| `-dist` | `dist` | The weight of the distances between neighbours (0.1). |
| `-spring_norm` | `spring_norm` | The weight of the springs, relative to the surface's size (1). |
| `-spring`, `-s` | `spring` | The weight of plain springs (0). |
| `-nspring` | `nspring` | The weight of the springs' part along the normal (0). |
| `-tspring` | `tspring` | The weight of the springs' part along the surface (0). |
| `-curv` | `curv` | The weight of a term that makes the curvature even (0). |
| `-angle` | `angle` | The weight of the triangles' angles in the reported error (0). |
| `-area` | `area` | The weight of the triangles' areas in the reported error (0). |
| `-sphere` | `sphere` | Inflates to a sphere with this weight. |
| `-explode` | `explode` | Lets the surface tear where the stress passes this threshold. |
| `-dt` | `dt` | The size of a step (0.9). |
| `-m` | `momentum` | The momentum, how much of a step the next one keeps (0.9). |
| `-lm` | `lm=True` | Each step's length is searched for instead. |
| `-tol` | `tol` | The tolerance of the inflation to a sphere (0.0001). |
| `-avgs` | `avgs` | How many times the vertices are averaged over their neighbours before the inflation (0). |
| `-nbrs` | `nbrs` | How many rings of neighbours the distances are kept to (2). |
| `-sulc` | `sulc` | The sulcal depth's name (`sulc`). |
| `-save-sulc`; `-no-save-sulc` | `save_sulc=True`; `False` | The sulcal depth is written (it is). |
| `-mm` | `mm=True` | The sulcal depth without the subtraction of its mean. |
| `-scale`, `-scale_brain` | `scale` | The surface is brought back to its first area at the end (1), or not (0). |
| `-lh` | `lh=True` | The surface is of the left hemisphere, whatever its name says. |
| `-rh` | `rh=True` | The surface is of the right hemisphere, whatever its name says. |
| `-T` | `talairach=True` | First moves the surface to Talairach space, where it knows its transform. |
| `-rusage` | `rusage` | A file for what the run used of the machine. |
| `<surface>` | `surface` | The surface; its name says the hemisphere (`lh.smoothwm`). |
| `<output>` | `output` | The inflated surface. The sulcal depth is written beside it, as `<hemisphere>.<sulc>`. Without a name it comes back in memory. |
| `-threads` | `n_threads` | |
| `-seed`, `-error_ratio`, `-dt_inc`, `-dt_dec`, `-hvariable`, `-b`, `-e` | | Read, and without an effect on anything. |
| `-v`, `-w`, `-name` | | A vertex to report on, and snapshots and their name, while the program runs. |
| `--help`, `--usage`, `-h`, `-u`, `-?`, `--version` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_inflate`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-987**: renumbering a surface without its ripped faces and vertices (MRISrenumberRemovingRippedFacesAndVertices: mris_inflate's tearing) pairs each vertex's kept faces after a removed one with the vertex's place in the face before: the vertex's place in its faces is wrong from there.
- **FS-990**: removing a link between two vertices (the tearing of mris_inflate and mris_flatten) rips the faces that hold both but removes no other link of those faces, so a link no face holds any more stays; removing a face removes a link that a face of the other direction still holds.
- **FS-1011**: sampling a surface's coordinates at a point through its canonical (spherical) positions (MRISsampleFaceCoordsCanonical and the sampled energies of the surface deformation: mris_expand, mris_inflate, mris_place_surface, mris_register, mris_sphere) crashes the program when the point has no face within 1,000 mm (a point that is not finite, a face table without faces).
- **FS-1303**: a surface deformation that weighs the distance error (mris_inflate's) ends after more than 100 original distances of 0 beyond its allowance, first listing up to 31 of them; FreeSurfer's list reads each vertex's entries at the position of the distance that failed rather than its own, so it names wrong entries and reads past the end of a vertex's shorter list: larmorx lists each vertex's own zero distances by default (reproduce: FreeSurfer's positions, a position past a vertex's list taken as no zero distance), noted.
- **FS-1305**: mris_inflate given an option without its value (the last argument) reads past its arguments and crashes (signal 11; -rusage alone ends with the help instead): larmorx names the option and prints the help (status 1) by default; reproduce: the crash's status.
- **FS-1306**: a surface deformation's quadratic curvature weight (mris_inflate -curv) never counts in its error sum: the curvature's error is computed and then dropped (0 is added), so a step chosen by the error sum (mris_inflate -lm -curv) ignores the curvature: kept (rule D: measured when the programs that weigh the curvature in their steps are ported).
- **FS-1307**: mris_inflate -explode stops at its first step with a failed assertion (exit status 139, after the tear's report): the torn surface is renumbered while it still holds its vertex distances, which the renumbering refuses, so the exploding inflation never produces a surface unless no step runs (-n 0, a negative -a): larmorx stops at the same place with status 1 by default (FS-03), noted; reproduce: 139.
- **FS-1308**: mris_inflate -explode removes only every other link of each vertex it tears (its first neighbour's, its third's, ...: the list shortens under the walk): larmorx removes all of them by default (reproduce: every other), noted.
- **FS-1309**: mris_inflate with a diagnostic vertex (-V) writes that vertex's distance log (v<vno>_dist_<call>.log) and, with -curv, its fit (qcurv.dat) in the current folder without checking that the file could be created: where it cannot, the program crashes (signal 11): larmorx writes nothing there by default, noted (reproduce: the crash's status).
- **FS-1310**: mris_inflate copies its -name value into a 1,024-byte buffer that the official build checks: a name of 1,024 bytes or more aborts it (*** buffer overflow detected ***, exit status 134); larmorx takes the name whole by default (reproduce: FreeSurfer's abort), noted.
- **FS-1883**: mris_inflate whose inflated surface or sulcal depths cannot be written (a folder that is not there) prints the writers' messages, then its usual last lines, and ends with status 0: a script goes on without the file; larmorx prints the same lines and ends with status 1 by default (reproduce: status 0).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
