<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_register.toml: edit that. -->
# mris_register (a spherical surface laid on the average brain's folds)

`lx.freesurfer.mris_register` (command line `larmorx freesurfer mris_register`) is FreeSurfer 8.2.0's `mris_register`. Moves a subject's spherical surface until its folds lie on those of an average brain.

The sphere is turned as a whole to where the sulcal depth fits the average one best; then its vertices move along it, coarsely
first, so that the sulcal depth and after it the curvature of the smoothed white surface fit the atlas's maps at four widths of
blurring, while the distances and areas of the cortex change as little as possible. recon-all runs it once a hemisphere on
`?h.sphere` and FreeSurfer's folding atlas, which gives `?h.sphere.reg`: the parcellations and every map between subjects go
through it. Beside the sphere it reads the subject's `?h.sulc` and `?h.smoothwm`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-register.md).

It has **a clean room** too (`crates/larmorx-fs-surfaces`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_register.md`](../../specs/mris_register.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-surfaces/PROVENANCE.md); [the record](../validation/freesurfer-register.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

FreeSurfer's registered sphere changes when a last bit of its input does: the same vertex then lies 0.29 mm away, on average. For
recon-all's call the clean room registers the sphere in its own, faster way, judged against that spread by a rule fixed before it was
written: 84 spheres of six heads, each followed by FreeSurfer's own next programs.

| | larmorx's to FreeSurfer's | FreeSurfer's to itself |
|---|---|---|
| the same vertex on the two spheres | 0.28 mm | 0.29 mm |
| vertices with the same label of `aparc`; of `aparc.a2009s` | 98.9 %; 97.0 % | 98.9 %; 97.0 % |
| the correlation with the atlas's sulcal depth, less FreeSurfer's | -0.0006 | 0.0001 |

Every condition on these averages holds. One condition does not: on one hemisphere, where FreeSurfer's own runs end in either of two
places, no sphere may fit the atlas less well than FreeSurfer's worst of eleven runs (0.614), and two of our seven do (0.612, 0.610);
on average ours have 0.620 there and FreeSurfer's 0.625. The sphere is the same for any number of threads, and on every system.

**With `upstream_defects="reproduce"`** recon-all's call gives FreeSurfer's own registered sphere, bit for bit.

**Every other option** is worked out operation by operation as FreeSurfer does, and gives FreeSurfer's sphere bit for bit; by default
it differs only where a defect below is corrected. Three exceptions: `scales` above 1 and `neighbors` above 3 rings draw their
neighbours by the clock in FreeSurfer, and `keep_topology` agrees to a ten-millionth of the error it lowers.

**Speed**, first estimates on a busy machine, whole program, one thread on both sides, the six heads' hemispheres: 7 to 46 s, half of
them within 14 s (FreeSurfer 234 to 1,044 s). FreeSurfer's exact sphere: 147 to 207 s. Memory: 77 to 153 MiB.

## Python

`lx.freesurfer.mris_register(surface, template, output=None, *, curv=None, averages=None, steps=None, tol=None, no_rotation=False, min_degrees=None, max_degrees=None, angles=None, dist=None, parea=None, nlarea=None, area=None, spring=None, correlation=None, sigma=(), remove_negative=None, jacobian=False, no_sulc=False, inflated=None, inflated_name=None, curv0=None, curv1=None, sulc=None, curv2=None, features=None, original=None, canonical=None, start=None, rotate=None, reverse=False, trinarize=None, median=False, nonorm=False, neighbors=None, nbrs=None, subject=False, subject_surface=None, map_scale=None, keep_label=None, scales=None, keep_topology=False, varying_smoothness=False, laplacian=None, search=False, momentum=None, adaptive=False, dt=None, dt_inc=None, dt_dec=None, error_ratio=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

atlas = "average/lh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif"          # in FreeSurfer's folder
r = lx.freesurfer.mris_register("surf/lh.sphere", atlas, "surf/lh.sphere.reg", n_threads=4)
r.output.vertices.shape
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisRegisterResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Surface` or `Path` | The registered sphere. |
| `jacobian` | `np.ndarray` or `Path` or `None` | How much larger every vertex's area became. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_register [options] <surface> <template> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_register` | Python | Meaning |
|---|---|---|
| `-curv`; `-nocurv` | `curv=True`; `False` | The curvature of the smoothed white surface as the second feature (as without it). |
| `-a` | `averages` | How many times the first steps at each width are averaged over neighbours (1024). |
| `-n` | `steps` | The steps at each number of averages (25); 0: the first rotation alone. |
| `-tol` | `tol` | How little the error must fall for a stage to end (0.5). |
| `-norot` | `no_rotation=True` | Without the first rotation. |
| `-min_degrees` | `min_degrees` | The first rotation's smallest step in degrees (0.5). |
| `-max_degrees` | `max_degrees` | The largest angle looked at, in degrees, with 0 in the middle (64). |
| `-nangles` | `angles` | How many angles are looked at around the best at a time (8). |
| `-dist` | `dist` | The weight of the distances (5). |
| `-parea` | `parea` | The weight of the triangles' areas (0.2; 0.1 once any weight is given). |
| `-nlarea` | `nlarea` | The weight of a term that pushes folded triangles apart (1). |
| `-area` | `area` | The weight of the folded triangles' areas (0). |
| `-spring` | `spring` | The weight of springs between neighbours (0; 0.5 for the last feature). |
| `-corr` | `correlation` | The weight of the fit to the atlas (1; a twentieth of it for the last feature). |
| `-sigma` | `sigma` | A width of blurring in pixels of the atlas's maps, in place of 4, 2, 1 and 0.5; up to ten. As many as wanted. |
| `-remove_negative` | `remove_negative` | 0 leaves the triangles that stay folded (1). |
| `-jacobian` | `jacobian` | How much larger every vertex's area became. `True`: in memory. |
| `-nosulc` | `no_sulc=True` | Without the sulcal depth and the first rotation. |
| `-inflated`; `-noinflated` | `inflated=True`; `False` | The curvature of the inflated surface (`?h.inflated.H`) as the first feature. |
| `-infname` | `inflated_name` | The inflated surface's name; its curvature `?h.<name>.H` is the first feature. |
| `-curv0` | `curv0` | The file of the inflated surface's curvature, without the hemisphere (`inflated.H`). |
| `-curv1` | `curv1` | The file of the sulcal depth, without the hemisphere (`sulc`). |
| `-sulc` | `sulc` | The same as `-curv1`. |
| `-curv2` | `curv2` | The file of the last feature, in place of the smoothed white surface's curvature. |
| `-nsurfaces` | `features` | The features end before this number (3). |
| `-O` | `original` | The surface whose distances, areas and curvature are used, by its name without the hemisphere (`smoothwm`). |
| `-canon` | `canonical` | The canonical surface read, by its name without the hemisphere (`sphere`). |
| `-sreg` | `start` | A surface of the same folder whose positions are the start. |
| `-rotate` | `rotate` | Turns the surface first by these angles in degrees. |
| `-reverse` | `reverse=True` | Mirrors the surface first, left to right. |
| `-trinarize` | `trinarize` | Features that are files cut to -1, 0 and 1 at this size. |
| `-median` | `median=True` | Features less their median, in place of their mean. |
| `-nonorm` | `nonorm=True` | Features as they are. |
| `-vnum`, `-distances` | `neighbors` | How many rings of neighbours distances are drawn from, and how many vertices of each. |
| `-nbrs` | `nbrs` | How many rings around a vertex are in use before the registration (1). |
| `-1` | `subject=True` | The template is another subject's sphere, whose folder holds its features, in place of an atlas. |
| `-surf2` | `subject_surface` | With `subject`: the other subject's surface whose curvature is the last feature (`smoothwm`). |
| `-s` | `map_scale` | With `subject`: the size of its maps over 256 columns (1). |
| `-keep-label` | `keep_label` | A label: only its vertices are registered, the others stay where they are. |
| `-multi_scale` | `scales` | So many registrations first, whose distances weigh five times less each time, then as many less one with distances over ten rings. |
| `-topology` | `keep_topology=True` | Each step moves one vertex after the other and turns no triangle over. |
| `-vsmooth` | `varying_smoothness=True` | The distances weigh less, and the fit more, where a vertex's surroundings hold their distances badly. |
| `-lap` | `laplacian` | The weight of a term that lets neighbours move alike (0). |
| `-search` | `search=True` | Each step's length is found by a binary search. |
| `-m` | `momentum` | Steps with this momentum, each of one length. |
| `-adaptive` | `adaptive=True` | Steps whose length grows and shrinks with the error. |
| `-dt` | `dt` | The length of a step (0.9). |
| `-dt_inc` | `dt_inc` | With adaptive steps: how a step grows after a good one (1). |
| `-dt_dec` | `dt_dec` | With adaptive steps: how it shrinks after a bad one (1). |
| `-error_ratio` | `error_ratio` | With adaptive steps: how much the error may grow before a step is taken back (1.1). |
| `<surface>` | `surface` | The subject's sphere; its name says the hemisphere (`lh.sphere`), and its folder holds the subject's other surfaces. |
| `<template>` | `template` | The atlas: a TIFF file with a page for every map (FreeSurfer's `?h.folding.atlas...tif`), or a volume with a slice for each. |
| `<output>` | `output` | The registered sphere. Without a name it comes back in memory. |
| `-threads` | `n_threads` | |
| `-lm` | | Each step's length by a parabola: what the program does without an option. |
| `-p`, `-e`, `-ocorr`, `-rusage`, `-surf0`, `-surf1`, `-c`, `-nonmax` | | Read, and without an effect on a registration to an atlas (`-nonmax`: rounding alone). |
| `-L`, `-annot`, `-addframe`, `-overlay`, `-distance`, `-overlay-dir`, `-init`, `-reg` | | A label held in place, an annotation, several fields at once and what goes with them, a transform first: on the command line, by the replica. |
| `-V`, `-W`, `-vector` | | A vertex to report on, snapshots while the program runs, and a list of the fields. |
| `--help`, `--usage`, `-h...`, `-u...`, `-?`, `--version` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_register`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-111**: setting the inflated surface's name (mris_register -inflated) builds the name of its curvature file in a buffer of 1,024 bytes: a name of 1,022 bytes or more ends the program with a buffer-overflow abort (signal 6).
- **FS-120**: after the default computation of a surface's metric properties (at every surface read and every deformation step) the faces' angles are not updated: they keep the values they had before (0 for a new surface), while the older and the faster computations update them (kept until its effect on mris_register's results is measured: mris_sphere's default results never read the angles; the correction is on request).
- **FS-997**: the closest-vertex search of the surface hash table within one voxel (MHTfindClosestVertexNoXYZ: mri_surf2volseg, mri_vol2surf, mri_label2label, mris_ca_label, mris_place_surface, mris_register) returns no vertex (-1, at 1000 mm) for a point with no vertex within one voxel of the table, although its description promises a full search then; the programs take that answer as far from the surface, so it is kept.
- **FS-1011**: sampling a surface's coordinates at a point through its canonical (spherical) positions (MRISsampleFaceCoordsCanonical and the sampled energies of the surface deformation: mris_expand, mris_inflate, mris_place_surface, mris_register, mris_sphere) crashes the program when the point has no face within 1,000 mm (a point that is not finite, a face table without faces).
- **FS-1012**: the sampled spring and parallel energies of the surface deformation (mris_expand, mris_register, mris_sphere, mris_place_surface) sample a face whose number is outside the surface's faces when no face is found within 1,000 mm, or when a vertex's assigned face is unset (-1) or beyond the faces; the walks through a face table's buckets (the ray along a vertex's normal: mris_expand, mris_sphere; the faces overlapping a face: mris_fix_topology, mris_topo_fixer) given a table of vertices read its vertex numbers as faces: they read memory outside the faces (memory contents or a crash).
- **FS-974**: sampling a surface's long-range neighbours (MRISsampleDistances: mris_register, mris_sphere, mris_curvature) with the progress report on (Gdiag's heartbeat bit) divides by zero on a surface of fewer than 10 vertices: the program crashes (signal 8).
- **FS-1581**: mris_register -sigma: the widths given on the command line are used for the first blur only; after the first epoch FreeSurfer puts its own list back (4, 2, 1 and 0.5), so every other width given is ignored; larmorx uses the widths given throughout by default (reproduce: FreeSurfer's list after the first epoch), noted.
- **FS-1582**: a blur of a map on the sphere (mris_register) keeps its weights while the map's size and the kernel's length stay the same, whatever the width: a width whose kernel has the length of the one before (such as 2 and 2.05) is blurred with the other width's weights; larmorx makes the weights for each width by default (reproduce: the weights kept), noted.
- **FS-1583**: mris_register's rigid search never ends when the largest angle is at most as many times the smallest as the number of angles (such as -min_degrees 8 with -max_degrees 64 and 8 angles): its step across the grid is 0; larmorx takes a step of 1 there, in both modes, noted.
- **FS-1584**: mris_register with an option missing its value at the end of the arguments reads a NULL argument and crashes (status 139); larmorx names the option, prints the help and ends with status 1 by default (reproduce: status 139).
- **FS-1585**: mris_register copies some names (the output's last part, -C's file, -infname's surface) into 1,024-byte buffers that the official build checks: a longer name aborts it (*** buffer overflow detected ***, exit status 134); larmorx takes the name whole by default (reproduce: the abort).
- **FS-1586**: mris_register -nonmax suppresses nothing: after finding the curvature's local maxima and minima it stores the curvature again, as its map on the sphere gives it, so the option only smooths the curvature a little; kept in both modes (what the suppression would do to a registration is not measured), noted.
- **FS-1587**: mris_register -vnum with 200 rings or more writes past its list of 200 rings (memory the program does not own); larmorx ends with an error, in both modes, named.
- **FS-1588**: mris_register -annot with an annotation that has no colour table looks for the medial wall with entries never set, so the vertices it leaves out depend on memory; larmorx ends with an error, in both modes, named.
- **FS-1589**: mris_register -keep-label with a label that holds a vertex the surface does not have prints an error and then crashes (status 139); larmorx ends with the message and status 1 by default (reproduce: status 139).
- **FS-1590**: mris_register -inflated (or -infname) with a number of averages other than 256, 1,024, 4,096, ... (such as -a 512) never ends: its rounds take a quarter of the averages each time and wait for exactly 256; larmorx ends after the last round with at least 256 averages (or the first), in both modes, noted.
- **FS-1760**: mris_register with long-range distances (-vnum above 3 rings, or -multi_scale) keeps each vertex's current distances in a list too short for the neighbours it sampled: they are written over other vertices' distances and over the memory between them. On a small surface it crashes (status 134 or 139), on a whole hemisphere it ends with a result that depends on where its memory lies; larmorx gives every neighbour its place, in both modes, noted.
- **FS-1761**: mris_register -vsmooth: the rigid search writes each vertex's error into one place past the end of the list it was given (memory the program does not own), so on a small surface the program aborts at its end (munmap_chunk(): invalid pointer, status 134) after writing its result; larmorx writes nothing there, in both modes, noted.
- **FS-1762**: mris_register -vsmooth weighs each vertex's distance error by a smoothness that varies over the surface, but not the distances' pull on the vertex (the weight is computed and not used); the step taken is still the one that lowers the weighted error; kept in both modes, noted.
- **FS-1763**: mris_register with several fields (-addframe, -overlay, -distance) takes the sphere itself for the original surface, so every original distance is lost: with a distance weight (5 unless -dist changes it) the program ends with 'mrisComputeDistanceError: Too many errors!'; larmorx keeps the original surface and its distances by default, as the registration by one field does (reproduce: FreeSurfer's end), noted.
- **FS-1764**: mris_register with several fields crashes (status 139) when the sphere's bounding box is centred more than 0.1 from the origin: the fields are looked for in a copy of the surface that has none; larmorx samples the sphere moved to the origin, as with one field, by default (reproduce: the crash), noted.
- **FS-1765**: mris_register -overlay and -distance: the averages asked for an overlay are announced and never made (the count is read from the field after the last); larmorx averages each overlay as often as asked by default (reproduce: none), noted.
- **FS-1766**: mris_register -addframe with a field computed from a surface (0, the inflated surface's curvature, and 2, the smoothed white surface's) stops with a failed assertion (status 139); larmorx computes the curvature over the neighbourhood of 3, as the registration by one field does, by default (reproduce: FreeSurfer's end).
- **FS-1767**: mris_register -addframe with a polar weight (l_pcorr above 0) replaces the pull of every other term on every vertex by one and the same vector, the angles of a turn of the whole sphere read as a shift; kept in both modes (nothing tells what a corrected term should weigh), noted.
- **FS-1768**: mris_register with more than 50 fields (-addframe, -overlay, -distance) writes past its table of 50 (memory the program does not own); larmorx ends with an error, in both modes, named.
- **FS-1769**: mris_register's older search for the best rotation (FREESURFER_MRISrigidBodyAlignGlobal_useOld in the environment) adds the centre of its grid of angles twice, so from the second level on it looks around twice the rotation it found; kept in both modes (a variable for looking for errors; the search in use does not), noted.
- **FS-2020**: mris_register -L with a name its classifier does not have: the error names the classifier's file instead of the name; larmorx names both by default; reproduce: FreeSurfer's message.
- **FS-2021**: mris_register -L with a classifier that has no colour table: FreeSurfer prints two errors and goes on with the label numbered 0, whatever name was given; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's registration.
- **FS-2022**: mris_register -L with a label that holds a vertex the surface does not have (or one far from the classifier's sphere): FreeSurfer reads outside its tables; larmorx ends with an error that names the vertex by default (rule B), noted; reproduce: a crash's status, 139.
- **FS-1752**: mris_register whose curvature file cannot be read (?h.sulc missing) says so, writes no surface and ends with status 0: a script goes on without the registration; larmorx prints the same message and ends with status 1 by default (reproduce: status 0).
- **FS-2335**: mris_register -sreg with a file that cannot be read ends without a message of its own, writes no surface and ends with status 0; larmorx names the file and ends with status 1 by default (reproduce: status 0).
- **FS-2336**: mris_register with a template that is neither a TIFF nor a volume says 'hips is not supported', goes on without a map and crashes (a segmentation fault); larmorx ends with an error that names the template by default (reproduce: status 139).
- **FS-2137**: rca-surfreg with the v8 options and their file missing gives the message 'ERROR: cannot find ...' to mris_register as its next arguments, which then fails on a surface or an atlas named so; corrected: the message, status 1.
- **FS-2138**: rca-surfreg puts the options an expert-options file gives mris_register after the sphere's name, where mris_register takes the first for the atlas (could not open template file -..., status 1): no such file has ever an effect; corrected: before the names.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
