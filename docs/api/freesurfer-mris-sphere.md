<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_sphere.toml: edit that. -->
# mris_sphere (a surface unfolded onto a sphere)

`lx.freesurfer.mris_sphere` (command line `larmorx freesurfer mris_sphere`) is FreeSurfer 8.2.0's `mris_sphere`. Unfolds an inflated surface of the cortex onto a sphere, with as little change of its distances and areas as it can.

The inflated surface is pushed onto a sphere of 100 mm; then its vertices slide on it, against folded triangles first and then towards
the distances and areas of the original surface (`?h.smoothwm`), which is read from the surface's folder. The sphere is where
subjects are compared (`mris_register`).

recon-all runs it twice a hemisphere: quickly (`quick`) for the topology's correction, which gives `?h.qsphere.nofix`, and in full, which
gives `?h.sphere`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own. Without that package the function raises
`larmorx.ReplicaNotFoundError` and the command ends with status 127; both say how to install it. A clean room is to be written from
[`specs/mris_sphere.md`](../../specs/mris_sphere.md). How the replica was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-sphere.md).

## Python

`lx.freesurfer.mris_sphere(surface, output=None, *, quick=False, seed=None, original=None, passes=None, averages=None, steps=None, inflate=False, load_only=False, radius=None, area_radius=False, dist=None, area=None, curv=None, spring=None, tspring=None, angle=None, nlarea=None, parea=None, nldist=None, distances=None, nbrs=None, tol=None, dt=None, step_scale=None, momentum=None, lm=False, adaptive=False, error_ratio=None, dt_inc=None, dt_dec=None, remove_negative=None, smooth_original=None, rotate=None, talairach=None, transform=None, left_right_reverse=False, disturb=None, scale=None, inflation_steps=None, inflation_averages=None, inflation_tolerance=None, inflation_dt=None, inflation_sphere=None, inflation_spring_norm=None, inflation_spring=None, inflation_tspring=None, inflation_area=None, inflation_nlarea=None, inflation_convexity=None, inflation_expansion=None, remove_vol_geom=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_sphere("surf/lh.inflated", "surf/lh.sphere", seed=1234, n_threads=4)              # recon-all's call
r = lx.freesurfer.mris_sphere("surf/lh.inflated.nofix", quick=True, passes=6, averages=128, seed=1234)   # its quick one
r.output.vertices                                                                                        # 100 mm from the centre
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
| `-q` | `quick=True` | The quick form: triangles unfolded, distances left; it reads no other surface. |
| `-seed` | `seed` | The seed of the random choice of the distances that are compared (recon-all: 1234); the clock without it. |
| `-O` | `original` | The original surface's name in the surface's folder (`smoothwm`). |
| `-P` | `passes` | How many passes the unfolding makes (1; 3 with `quick`). |
| `-A` | `averages` | Over how many neighbours the movement is averaged at first (1024; 32 with `quick`). |
| `-N` | `steps` | The steps of each round (25). |
| `-I` | `inflate=True` | Inflates the surface to a sphere first, as `quick` does. |
| `-L` | `load_only=True` | Reads and prepares only, and writes nothing. |
| `-RADIUS` | `radius` | The sphere's radius (100 mm). |
| `-RA` | `area_radius=True` | The radius of the sphere that has the surface's area. |
| `-dist` | `dist` | The weight of the distances between neighbours (1). |
| `-area` | `area` | The weight of the triangles' areas (1). |
| `-curv` | `curv` | The weight of the curvature (0). |
| `-spring` | `spring` | The weight of springs between neighbours (0). |
| `-tspring` | `tspring` | The weight of the springs' part along the surface (0). |
| `-angle` | `angle` | The weight of the triangles' angles (0). |
| `-NLAREA` | `nlarea` | The weight of the areas that counts folded triangles most (0; 1 with `quick`). |
| `-PAREA` | `parea` | The weight of the areas compared as a whole (0). |
| `-NLDIST` | `nldist` | The weight of the distances that counts the short ones most (0). |
| `-vnum`, `-distances` | `distances` | The distances that are compared: over so many rings of neighbours, and so many vertices a ring (7 and 8). |
| `-nbrs` | `nbrs` | How many rings of neighbours the vertices next to each other are (2). |
| `-tol` | `tol` | The tolerance: how small a gain ends a round (0.5; 0.1 with `quick`). |
| `-dt` | `dt` | The size of a step (0.05). |
| `-B` | `step_scale` | Multiplies the step. |
| `-M` | `momentum` | Steps with this momentum instead of the search for each step's length. |
| `-lm` | `lm=True` | Each step's length is searched for by halving. |
| `-adaptive` | `adaptive=True` | Steps that grow while the error falls. |
| `-error_ratio` | `error_ratio` | The rise of the error at which such a step is cut (1.03). |
| `-dt_inc` | `dt_inc` | The growth of such a step (1.01). |
| `-dt_dec` | `dt_dec` | Its cut (0.99). |
| `-remove_negative` | `remove_negative` | Smooths away the triangles that are still folded at the end (1), or not (0). |
| `-avgs` | `smooth_original` | Smooths the original surface so many times before its distances are measured (0). |
| `-rotate` | `rotate` | Turns the surface first, by three angles (degrees). |
| `-talairach`; `-notal` | `talairach=True`; `False` | First moves the surface to Talairach space, where it knows its transform. |
| `-T` | `transform` | Moves the surface through a transform first, with the volume it belongs to. |
| `-left-right-reverse` | `left_right_reverse=True` | Mirrors the surface first. |
| `-D` | `disturb` | Shakes the vertices by so many mm first. |
| `-S` | `scale` | A scale of the brain that the unfolding counts with (1). |
| `-in` | `inflation_steps` | The steps of the inflation (1000; 300 with `quick`). |
| `-iavgs` | `inflation_averages` | Its averages (0). |
| `-itol` | `inflation_tolerance` | Its tolerance (1). |
| `-idt` | `inflation_dt` | Its step (0.9). |
| `-sphere` | `inflation_sphere` | The inflation's weight of the pull towards the sphere (0.025). |
| `-spring_norm` | `inflation_spring_norm` | Its weight of the springs, relative to the surface's size (1). |
| `-ispring` | `inflation_spring` | Its weight of plain springs (0). |
| `-itspring` | `inflation_tspring` | Its weight of the springs' part along the surface (0). |
| `-iarea` | `inflation_area` | Its weight of the triangles' areas (0). |
| `-inlarea` | `inflation_nlarea` | The same, folded triangles most (0). |
| `-convex` | `inflation_convexity` | Its weight of a push outwards where the surface is hollow (1). |
| `-expand` | `inflation_expansion` | Its weight of a push outwards everywhere (0). |
| `-remove-vol-geom`, `-no-vol-geom` | `remove_vol_geom=True` | Writes the sphere without the geometry of its volume. |
| `<surface>` | `surface` | The inflated surface; its name says the hemisphere. In memory it has no folder, so only `quick` can use it. |
| `<output>` | `output` | The sphere. Without a name it comes back in memory. |
| `-openmp`, `-threads` | `n_threads` | |
| `-R`, `-rusage` | | Read, and without an effect on anything. |
| `-debug`, `-V`, `-W`, `-name` | | What the program says or writes while it runs. |
| `--help`, `--usage`, `--version`, `-?`, `-H`, `-U` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto` or `replica`. |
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

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
