# mris_inflate (a cortical surface inflated, and its sulcal depth)

`lx.freesurfer.mris_inflate` (command line `larmorx freesurfer mris_inflate`) is FreeSurfer 8.2.0's `mris_inflate`: it
smooths a folded surface into a balloon-like one, while vertices that were near stay as far apart as they were, and adds
up how far each vertex moved along its normals: the **sulcal depth** (`?h.sulc`), below 0 on the gyri and above 0 in the
sulci. recon-all runs it twice a hemisphere: on `?h.smoothwm.nofix`, for the topology's correction, and on
`?h.smoothwm`, which gives `?h.inflated` and `?h.sulc`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-surfaces`, Apache-2.0) in `pip install larmorx`, written from
[`specs/freesurfer-mris-inflate.md`](../../specs/freesurfer-mris-inflate.md),
[`specs/mris_inflate.md`](../../specs/mris_inflate.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-surfaces/PROVENANCE.md)). `implementation="auto"` (the default) and `"clean-room"`
run it. Its replica belongs to a package of its own, `larmorx-freesurfer`, which is not released yet: until then
`"replica"` raises `NotImplementedError` in Python and ends the command with exit status 127.

Its files are FreeSurfer's bit for bit: every coordinate and every depth of recon-all's calls on the recorded heads, and
of every option ([the record](../validation/freesurfer-inflate.md)); by default the program differs only where a defect
below is corrected. The files are the same for any number of threads.

**Speed.** FreeSurfer goes over every vertex's neighbours, or its faces, about ten times a step, for sixty steps. Here one
pass over the neighbours gives all a step needs, for sixteen vertices side by side, and the surface is cut into patches
that stay in the processor's own memory. A hemisphere of 123,000 vertices, a first estimate on a busy machine, whole
program: 0.8 s on one thread, 0.4 on four, 0.3 on eight (FreeSurfer: about 6, 3.8 and 3.4 s). It holds about 70 MiB
(FreeSurfer: 184).

## Python

`lx.freesurfer.mris_inflate(surface, output=None, *, sulc="sulc", hemisphere=None, steps=10, averages=16, distance=0.1, normalized_spring=1.0, spring=0.0, normal_spring=0.0, tangential_spring=0.0, curvature=0.0, sphere=0.0, target=0.015, dt=0.9, momentum=0.9, line_minimization=False, hops=2, smoothing=0, rescale=True, zero_mean=True, talairach=False, n_threads=1, implementation="auto", upstream_defects="fix")`

```python
import larmorx as lx

# recon-all's call: writes surf/lh.inflated and surf/lh.sulc
done = lx.freesurfer.mris_inflate("surf/lh.smoothwm", "surf/lh.inflated", n_threads=4)
done.coordinates, done.faces, done.sulc

# a surface in memory
done = lx.freesurfer.mris_inflate((coordinates, faces), hemisphere="lh")
```

It returns an `InflatedSurface`: `coordinates` (one row a vertex, mm), `faces`, and `sulc` (mm; `None` when it was not
asked for).

## Options

`mris_inflate [options] <surface> <output>`

| `mris_inflate` | Python | Meaning |
|---|---|---|
| `-n <n>`, `-a <n>` | `steps`, `averages` | the steps of a pass (10), and the averages of the gradient in the first pass (16), halved from pass to pass down to 0 |
| `-dist <w>` | `distance` | the pull towards the original distances (0.1) |
| `-spring_norm`, `-spring` (`-s`), `-nspring`, `-tspring <w>` | `normalized_spring`, `spring`, `normal_spring`, `tangential_spring` | the springs between neighbours (1, 0, 0, 0) |
| `-curv <w>` | `curvature` | each vertex towards the quadratic surface through its neighbours |
| `-sphere <w>` | `sphere` | inflates to a sphere of 128 mm instead |
| `-f <height>` | `target` | ends once the surface's height over its tangent planes is below it (0.015) |
| `-dt <t>`, `-m <m>`, `-lm` | `dt`, `momentum`, `line_minimization` | the time step and what is kept of the last step (0.9, 0.9), or steps found by line minimization |
| `-nbrs <n>`, `-avgs <n>` | `hops`, `smoothing` | the neighbours within 1, 2 or 3 edges (2); averages of the positions before |
| `-sulc <name>`, `-no-save-sulc`, `-mm` | `sulc="<name>"`, `sulc=None`, `zero_mean=False` | the depth's file; no file; its mean kept |
| `-scale 0` (`-scale_brain 0`) | `rescale=False` | not brought back to the original area |
| `-lh`, `-rh` | `hemisphere` | the side, whatever the file says |
| `-T` | `talairach=True` | moved to Talairach space first, when it has a transform |
| `-threads <n>` | `n_threads` | the same files for any number |
| `-rusage <file>` | | the resource usage in a file too |
| `-explode <stress>` | | the exploding form: FreeSurfer's program stops at its first step (FS-1307), and so does this one |
| `-angle`, `-area`, `-tol`, `-seed`, `-b`, `-e`, `-error_ratio`, `-dt_inc`, `-dt_dec`, `-hvariable`, `-name` | | taken, and without effect on the files |
| `-v <vertex>` | | the lines about a vertex: what each term adds to its step, and the files `v<vertex>_dist_<n>.log` and `qcurv.dat` in the current folder |
| `-w <n>`, `-name <base>` | | a log `<base>.out` in the current folder and, for `n` above 0, the surface every `n` steps as `<hemisphere>.<base><step>` beside the input (not with `-explode`: an error) |
| `--help`, `--usage`, `-h`, `-u`, `-?`; `--version`, `--all-info` | | FreeSurfer's texts |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto` or `clean-room` |

Surfaces are read and written in every format FreeSurfer chooses by a file's name or first bytes: its binary triangles and quadrangles, GIFTI (`.gii`), VTK (`.vtk`), text (`.asc`), `.geo`, `.tri`/`.ico` and STL (`.stl`).

## Defects of FreeSurfer's `mris_inflate`

- **FS-1305**: an option without its value at the end of the line crashes it. An error, the help, exit status 1.
- **FS-1307**: `-explode` ends at its first step with a failed assertion. The same lines, exit status 1 instead of a crash.
- **FS-1308**: `-explode` removes only every other link of a torn vertex. All of them.
- **FS-1310**: a `-name` of 1,024 bytes or more aborts it. The name is taken.
- **FS-1303**: the list before `Too many errors!` names other vertices' distances. Each vertex's own.
- Kept: the curvature's error is left out of the energy, so `-lm` ignores it (FS-1306).
