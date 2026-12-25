<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_sphere.toml: edit that. -->
# mris_sphere (a surface of the cortex spread over a sphere)

`lx.freesurfer.mris_sphere` (command line `larmorx freesurfer mris_sphere`) is FreeSurfer 8.2.0's `mris_sphere`. Spreads a closed surface of the cortex over a sphere, and keeps the distances along it as well as a sphere allows.

An inflated surface goes onto a sphere of radius 100 mm and unfolds there: a term for the distances to some of each vertex's
neighbours and one for the triangles' areas move the vertices, coarsely first, and the last folds are smoothed out. recon-all
runs it twice a hemisphere: quickly (`quick=True, max_passes=6, averages=128, seed=1234`) on `?h.inflated.nofix`, where the
places that stay folded show the holes of the surface that `mris_fix_topology` repairs; and in full (`seed=1234`) on
`?h.inflated`, which gives `?h.sphere`, the start of the registration to the average brain. The full call also reads the
surface before its inflation, `?h.smoothwm`, beside the input.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-sphere.md).

It has **a clean room** too (`crates/larmorx-fs-surfaces`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_sphere.md`](../../specs/mris_sphere.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-surfaces/PROVENANCE.md); [the record](../validation/freesurfer-sphere.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

FreeSurfer's sphere changes with the seed that draws the neighbours: the same vertex lies 1.3 mm from its place under
another seed, on average. For recon-all's two calls the clean room finds a sphere in its own, faster way, judged against
that spread by a rule fixed before it was written: 72 spheres of six heads, each followed by FreeSurfer's own next programs.

| | larmorx's to FreeSurfer's | FreeSurfer's to itself, other seeds |
|---|---|---|
| full call: the same vertex on the two spheres | 1.29 mm | 1.33 mm |
| the same vertex after the registration to the average brain | 0.60 mm | 0.64 mm |
| vertices with the same label of `aparc`; of `aparc.a2009s` | 98.3 %; 95.8 % | 98.2 %; 95.7 % |
| triangles still folded, 36 spheres | 117 | 819 |
| quick call: the same vertex on the two spheres | 0.46 mm | 0.41 mm |
| the surface with its holes repaired | 0.008 mm | 0.009 mm |

The sphere is the same for any number of threads, and on every system.

**With `upstream_defects="reproduce"`** recon-all's two calls give FreeSurfer's own sphere, bit for bit, at FreeSurfer's pace:
the kept spheres of one hemisphere of each of the six heads, for both calls.

**Every other option** is worked out operation by operation as FreeSurfer does, and gives FreeSurfer's sphere bit for bit; by
default it differs only where a defect below is corrected. So do recon-all's calls when the variable `FREESURFER_logSSE` is
set, which prints every energy.

**Speed**, first estimates on a busy machine, whole program, one thread on both sides. A hemisphere of 123,000 vertices: the
full call 17 to 22 s (FreeSurfer 286 to 1,713 s on the recorded heads), the quick call 4.4 s (FreeSurfer 91 s). FreeSurfer's exact
sphere of a full call: 147 s on 80,000 vertices (FreeSurfer 522 to 1,027 s). Memory for the full call at 120,000 vertices:
223 MiB (FreeSurfer 237).

`-expand`, whose steps FreeSurfer counts wrongly (its program crashes), leaves those steps out by default. What `-V`, `-W` and
`-debug` say and write is FreeSurfer's too, compared with its library: its own program is never run with them.

## Python

`lx.freesurfer.mris_sphere(surface, output=None, *, quick=False, max_passes=None, averages=None, steps=None, tol=None, seed=None, original=None, neighbors=None, nbrs=None, remove_negative=None, dist=None, area=None, nlarea=None, parea=None, nldist=None, angle=None, curv=None, spring=None, tspring=None, radius=None, area_radius=False, lm=False, momentum=None, adaptive=False, dt=None, shortest_step=None, error_ratio=None, dt_inc=None, dt_dec=None, inflate=False, inflation_steps=None, inflation_averages=None, inflation_dt=None, inflation_tol=None, inflation_area=None, inflation_nlarea=None, inflation_spring=None, inflation_tspring=None, spring_norm=None, convex=None, sphere=None, expand=None, avgs=None, rotate=None, transform=None, talairach=None, left_right_reverse=False, disturb=None, remove_vol_geom=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_sphere("surf/lh.inflated", "surf/lh.sphere", seed=1234)             # recon-all's full call
r = lx.freesurfer.mris_sphere("surf/lh.inflated.nofix", quick=True, max_passes=6, averages=128, seed=1234)
r.output.vertices.shape
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisSphereResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Surface` or `Path` | The sphere. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_sphere [options] <surface> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_sphere` | Python | Meaning |
|---|---|---|
| `-q` | `quick=True` | The quick form: the surface is inflated to a sphere first, only folded triangles are pushed apart, and folds may stay. |
| `-p` | `max_passes` | How many times the unfolding is repeated at most (1; 3 in the quick form, on which it has no effect). |
| `-a` | `averages` | How many times the first steps are averaged over neighbours (1024; 32 in the quick form). |
| `-n` | `steps` | The steps at each number of averages (25). |
| `-tol` | `tol` | How little the error must fall for a stage to end (0.5; 0.1 in the quick form). |
| `-seed` | `seed` | The seed that draws the neighbours; without it, another sphere at every run. |
| `-O` | `original` | The surface whose distances and areas are kept, by its name without the hemisphere (`smoothwm`). |
| `-vnum`, `-distances` | `neighbors` | How many rings of neighbours the distances are drawn from, and how many vertices of each (7 and 8). |
| `-nbrs` | `nbrs` | How many rings around a vertex are taken whole (2; 1 in the quick form). |
| `-remove_negative` | `remove_negative` | 0 leaves the triangles that stay folded (1; 0 in the quick form). |
| `-dist` | `dist` | The weight of the distances (1; 0 in the quick form). |
| `-area` | `area` | The weight of the triangles' areas (1; 0 in the quick form). |
| `-NLAREA` | `nlarea` | The weight of a term that pushes folded triangles apart (0; 1 in the quick form). |
| `-PAREA` | `parea` | The weight of the areas' part along the sphere (0). |
| `-NLDIST` | `nldist` | The weight of a term for distances that became too short or too long (0). |
| `-angle` | `angle` | The weight of the triangles' angles (0). |
| `-curv` | `curv` | The weight of a term that makes the curvature even (0). |
| `-spring` | `spring` | The weight of springs between neighbours (0). |
| `-tspring` | `tspring` | The weight of the springs' part along the surface (0). |
| `-RADIUS` | `radius` | The sphere's radius in mm (100). |
| `-RA` | `area_radius=True` | The radius of the sphere that has the surface's own area. |
| `-lm` | `lm=True` | Each step's length is found by a binary search. |
| `-m` | `momentum` | Steps with this momentum, each of one length. |
| `-adaptive` | `adaptive=True` | Steps whose length grows and shrinks with the error. |
| `-dt` | `dt` | The length of a step (0.05). |
| `-B` | `shortest_step` | With adaptive steps: the shortest step, as a part of `-dt` (1). |
| `-error_ratio` | `error_ratio` | With adaptive steps: how much the error may grow before a step is taken back (1.03). |
| `-dt_inc` | `dt_inc` | With adaptive steps: how a step grows after a good one (1.01). |
| `-dt_dec` | `dt_dec` | With adaptive steps: how it shrinks after a bad one (0.99). |
| `-i` | `inflate=True` | The surface is inflated to a sphere first, as in the quick form. |
| `-in` | `inflation_steps` | The inflation's steps (1000; 300 in the quick form). |
| `-iavgs` | `inflation_averages` | The inflation's averages (0). |
| `-idt` | `inflation_dt` | The length of the inflation's steps (0.9). |
| `-itol` | `inflation_tol` | The inflation's tolerance (1). |
| `-iarea` | `inflation_area` | The inflation's weight of the areas (0). |
| `-inlarea` | `inflation_nlarea` | The inflation's weight of the folded triangles (0). |
| `-ispring` | `inflation_spring` | The inflation's weight of the springs (0). |
| `-itspring` | `inflation_tspring` | The inflation's weight of the springs along the surface (0). |
| `-spring_norm` | `spring_norm` | The inflation's weight of springs relative to the surface's size (1). |
| `-convex` | `convex` | The inflation's weight of a term that pushes hollows out (1). |
| `-sphere` | `sphere` | The inflation's weight of the pull to a sphere (0.025). |
| `-expand` | `expand` | The inflation's weight of an outward push. |
| `-avgs` | `avgs` | How many times the original surface is smoothed before it is measured (0). |
| `-rotate` | `rotate` | Turns the surface first by these angles in degrees. |
| `-T` | `transform` | Moves the surface first by a transform, whose space the volume gives. |
| `-talairach`; `-notal` | `talairach=True`; `False` | Moves the surface first to Talairach space, where it knows its transform. |
| `-left-right-reverse` | `left_right_reverse=True` | Mirrors the surface first, left to right. |
| `-D` | `disturb` | Moves every vertex by chance first, by up to this many mm. |
| `-remove-vol-geom`, `-no-vol-geom` | `remove_vol_geom=True` | The sphere without the geometry of the volume the surface comes from. |
| `<surface>` | `surface` | The inflated surface; its name says the hemisphere (`lh.inflated`). |
| `<output>` | `output` | The sphere. Without a name it comes back in memory. |
| `-threads`, `-openmp` | `n_threads` | |
| `-rusage`, `-R`, `-S` | | Read, and without an effect on the sphere. |
| `-L` | | Nothing is unfolded and nothing written. |
| `-V`, `-W`, `-name`, `-debug` | | A vertex to report on, snapshots and their name, and more messages, while the program runs. |
| `--help`, `--usage`, `-h`, `-u`, `-?`, `--version` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_sphere`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-120**: after the default computation of a surface's metric properties (at every surface read and every deformation step) the faces' angles are not updated: they keep the values they had before (0 for a new surface), while the older and the faster computations update them (kept until its effect on mris_register's results is measured: mris_sphere's default results never read the angles; the correction is on request).
- **FS-1011**: sampling a surface's coordinates at a point through its canonical (spherical) positions (MRISsampleFaceCoordsCanonical and the sampled energies of the surface deformation: mris_expand, mris_inflate, mris_place_surface, mris_register, mris_sphere) crashes the program when the point has no face within 1,000 mm (a point that is not finite, a face table without faces).
- **FS-1012**: the sampled spring and parallel energies of the surface deformation (mris_expand, mris_register, mris_sphere, mris_place_surface) sample a face whose number is outside the surface's faces when no face is found within 1,000 mm, or when a vertex's assigned face is unset (-1) or beyond the faces; the walks through a face table's buckets (the ray along a vertex's normal: mris_expand, mris_sphere; the faces overlapping a face: mris_fix_topology, mris_topo_fixer) given a table of vertices read its vertex numbers as faces: they read memory outside the faces (memory contents or a crash).
- **FS-974**: sampling a surface's long-range neighbours (MRISsampleDistances: mris_register, mris_sphere, mris_curvature) with the progress report on (Gdiag's heartbeat bit) divides by zero on a surface of fewer than 10 vertices: the program crashes (signal 8).
- **FS-941**: moving a surface through a RAS-to-RAS linear transform with a volume given (mris_sphere's transform option): the warning that the volume's centre differs from the centre of the volume the surface was made on never appears for different centres (only for a centre that is not a finite number), though the surface is then shifted.
- **FS-1531**: mris_sphere given an option without its value (the last argument) reads past its arguments and crashes (signal 11; -rusage, -T and -O alone end with the help instead): larmorx names the option and prints the help (status 1) by default; reproduce: the crash's status.
- **FS-1532**: mris_sphere -vnum (or -distances) converts its two sizes from decimal numbers to integers without a range check: a value beyond the 32-bit integer range, or not a number, gives -2147483648 on x86-64 (C leaves it undefined); larmorx clamps it to the range (NaN: 0) by default with a notice (reproduce: x86-64's value).
- **FS-1533**: mris_sphere copies its -name value into a 1,024-byte buffer that the official build checks: a name of 1,024 bytes or more aborts it (*** buffer overflow detected ***, exit status 134); larmorx takes the name whole by default (reproduce: FreeSurfer's abort), noted.
- **FS-1534**: a surface deformation's error sum taken while the surface's current distances are freed (mris_sphere -adaptive without -q: the adaptive step's error after its momentum step) reads the missing distances and crashes (signal 11); larmorx computes them first by default (the correction FREESURFER_fix_mrisComputeDistanceError gives), with a notice; reproduce: the crash's status.
- **FS-1535**: a surface deformation's error sum with a nonlinear distance weight (mris_sphere -NLDIST) counts the tangential spring energy in place of the nonlinear distance error (the error's routine returns the other term), so the steps chosen by the error sum ignore the distances it weighs: larmorx counts the nonlinear distance error by default (rule A); reproduce: the tangential spring energy.
- **FS-1536**: mris_sphere -expand: the expansion before the inflation has no target weight, so its step count is not a number (-2147483648 on x86-64), and with no inflation averages (the default) its spring weight becomes NaN (0 x sqrt(0/0)): the inflation then moves every vertex to NaN and the program crashes (signal 11); with -iavgs of 1 or more the step count wraps the start time and the next round runs 2^31 steps (practically endless): larmorx takes no expansion step and keeps the spring weight by default (rule A), noted; reproduce: FreeSurfer's numbers, the crash's status, an error where the endless round begins.
- **FS-1537**: mris_sphere -T: when the transform or the volume cannot be read, the error message's format has two %s but is given only the file's name, so the second prints whatever the next argument's register holds ((null) in every observed run: <file>: could not load (null)): larmorx prints mris_sphere: could not load <file> by default, noted (reproduce: the observed message).
- **FS-1538**: mris_sphere -vnum with 200 rings or more: the official build writes the per-ring sample counts past the end of a 200-entry table; from 458 rings the quick sphere (-q) without -dist computes the whole sphere and then aborts (*** stack smashing detected ***, exit status 134, no output surface), and from 2,110 rings (2,118 with -dist; 2,112 without -q, where 100 rings or more otherwise end in the sampling's own error) it crashes (signal 11) before the computation (observed with a count of 4; other counts can change the crash); larmorx runs the sphere by default (rule A: the ring counts beyond the array change nothing below those sizes), noted; reproduce: the abort and the crash at those sizes.
- **FS-1539**: mris_sphere without -name takes the base name from the output file's name after its first dot, copied into a 1,024-byte buffer that the official build checks: a base name of 1,024 bytes or more aborts it before the surface is read (*** buffer overflow detected ***, exit status 134); larmorx takes the name whole by default (the output's own name then fails as FS-126 says), noted; reproduce: the abort.
- **FS-1540**: mris_sphere without -name copies the output file's last name part into a 1,024-byte buffer with no check: a part of 1,024 bytes or more overruns it; below about 2,400 bytes nothing observed changes (the run continues, and the output's name then fails as FS-126 says), beyond that (a length that depends on the environment and the other arguments) the program crashes (signal 11) or aborts; larmorx copies the name whole, and reproduce gives the shorter names' outcome, noted.
- **FS-1882**: mris_sphere -expand with -debug and then -w crashes (status 139): the expansion writes its status line into a log that is opened only later; larmorx writes no line there by default (reproduce: the crash), noted.
- **FS-1751**: mris_sphere whose output surface cannot be written (a folder that is not there) prints the writer's messages, then its usual last lines (mris_sphere done), and ends with status 0: a script goes on without the file; larmorx prints the same lines and ends with status 1 by default (reproduce: status 0).
- **FS-2197**: mris_sphere and mris_register -adaptive judge a step by an energy that still has the areas of before the step, so a bad step is seldom undone and the step's length hardly changes; larmorx measures the moved surface first by default (reproduce: as FreeSurfer).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
