<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_register.toml: edit that. -->
# mris_register (a subject's sphere registered to an atlas of folding)

`lx.freesurfer.mris_register` (command line `larmorx freesurfer mris_register`) is FreeSurfer 8.2.0's `mris_register`. Moves the vertices of a subject's sphere so that its folding lies on that of an atlas, the average of many subjects.

The sphere is first turned as a whole to where the subject's folds meet the atlas's best; then the vertices move on it, from the large
folds to the small ones: the inflated surface's curvature, the sulcal depth and the curvature of the smoothed white surface, each blurred less
and less, held together by the distances and areas of the subject's own surface. All of these are read from the sphere's folder.

recon-all runs it once a hemisphere with FreeSurfer's atlas of 40 subjects; `?h.sphere.reg`, the result, is what
`mri_surf2surf` and the labels of the cortex use.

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
written: 84 spheres of six heads, each followed by FreeSurfer's own next programs. Every condition holds.

| | larmorx's to FreeSurfer's | FreeSurfer's to itself |
|---|---|---|
| the same vertex on the two spheres | 0.26 mm | 0.29 mm |
| vertices with the same label of `aparc`; of `aparc.a2009s` | 99.0 %; 97.2 % | 98.9 %; 97.0 % |
| the correlation with the atlas's sulcal depth, less FreeSurfer's | -0.0003 | 0.0001 |

Two trials before failed in one condition, on the one hemisphere where FreeSurfer's own runs end in either of two places: no sphere of
ours was to fit the atlas less well than the worst of FreeSurfer's, which FreeSurfer's own runs do in a third of the cases. That condition was
worded anew, from FreeSurfer's runs alone, before this trial on other spheres. The sphere is the same for any number of threads, and on every system.

That hemisphere stays the one to look at: in a later check, with a sphere changed in another way, larmorx's registration ended 1.80 mm from
FreeSurfer's, whose own second run ended 0.28 mm from its first; 95.8 % of the vertices had the same label of `aparc` (FreeSurfer's two runs:
99.0 %). On the other hemisphere of that check larmorx's was as near to FreeSurfer's as FreeSurfer's own (1.16 and 1.28 mm).

**With `upstream_defects="reproduce"`** recon-all's call gives FreeSurfer's own registered sphere, bit for bit.

**Every other option** is worked out operation by operation as FreeSurfer does, and gives FreeSurfer's sphere bit for bit; by default
it differs only where a defect below is corrected. Two exceptions: `scales` above 1 and `distances` above 3 rings draw their
neighbours by the clock in FreeSurfer. What `-W` writes (a log, the features as they are compared, the surface every so many steps) is written
from the specification alone: FreeSurfer's program is never run with it, as it would print its licence file.

**Speed**, first estimates on a busy machine, whole program, one thread on both sides, the six heads' hemispheres: 7 to 46 s, half of
them within 14 s (FreeSurfer 234 to 1,044 s). FreeSurfer's exact sphere: 147 to 207 s. Memory: 77 to 153 MiB.

## Python

`lx.freesurfer.mris_register(surface, template, output=None, *, single_subject=False, curv=None, inflated=None, nosulc=False, norot=False, min_degrees=None, max_degrees=None, nangles=None, sigmas=(), scales=None, averages=None, steps=None, tol=None, corr=None, dist=None, area=None, parea=None, nlarea=None, spring=None, laplacian=None, distances=None, nbrs=None, map_scale=None, dt=None, dt_inc=None, dt_dec=None, error_ratio=None, momentum=None, lm=False, search=False, adaptive=False, topology=False, remove_negative=None, jacobian=False, annotation=None, keep_label=None, held_label=None, held_label_weight=None, rotate=None, rotation=None, reverse=False, start=None, inflated_name=None, sulc_name=None, sphere_name=None, original=None, curv0=None, curv1=None, curv2=None, surf0=None, surf1=None, surf2=None, nsurfaces=None, median=False, nonorm=False, trinarize=None, nonmax=False, curvature=None, overlays=(), distance_overlays=(), overlay_folder=None, overlay_weight=None, frames=(), initial=False, vsmooth=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

atlas = "average/lh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif"                          # in FreeSurfer's folder
r = lx.freesurfer.mris_register("surf/lh.sphere", atlas, "surf/lh.sphere.reg", n_threads=4)   # recon-all's call
r = lx.freesurfer.mris_register("sub-01/surf/lh.sphere", "sub-02/surf/lh.sphere", single_subject=True)   # one subject to another
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisRegisterResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Surface` or `Path` | The registered sphere. |
| `jacobian` | `np.ndarray` or `Path` or `None` | How much larger each vertex's area became. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_register [options] <surface> <template> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_register` | Python | Meaning |
|---|---|---|
| `-1` | `single_subject=True` | The template is another subject's sphere, beside its other surfaces. |
| `-curv`; `-nocurv` | `curv=True`; `False` | Ends with the curvature of the smoothed white surface (it does). |
| `-inflated`; `-noinflated` | `inflated=True`; `False` | Begins with the inflated surface's curvature, or not. |
| `-nosulc` | `nosulc=True` | Neither turns the sphere as a whole nor uses the sulcal depth: the last surface alone. |
| `-norot` | `norot=True` | Does not turn the sphere as a whole first. |
| `-min_degrees` | `min_degrees` | The smallest angle of that search (0.5). |
| `-max_degrees` | `max_degrees` | Its largest angle (64). |
| `-nangles` | `nangles` | The angles tried on each side at every scale (8). |
| `-sigma` | `sigmas` | The blurs of the maps, one after the other (4, 2, 1 and 0.5 mm). As many as wanted. |
| `-multi_scale` | `scales` | How many scales the movement is made at. |
| `-A` | `averages` | Over how many neighbours the movement is averaged at first (1024). |
| `-N` | `steps` | The steps of each round (25); 0: only the turn as a whole. |
| `-tol` | `tol` | The tolerance: how small a gain ends a round (0.5). |
| `-corr` | `corr` | The weight of the folding (1). |
| `-dist` | `dist` | The weight of the distances between neighbours (5). |
| `-area` | `area` | The weight of the triangles' areas. |
| `-parea` | `parea` | The weight of the areas compared as a whole (0.2). |
| `-nlarea` | `nlarea` | The weight of the areas that counts folded triangles most (1). |
| `-spring` | `spring` | The weight of springs between neighbours (0). |
| `-lap` | `laplacian` | The weight of a smooth movement (0). |
| `-vnum`, `-distances` | `distances` | The distances that are compared: over so many rings of neighbours, and so many vertices a ring. |
| `-nbrs` | `nbrs` | How many rings of neighbours the vertices next to each other are. |
| `-S` | `map_scale` | With `single_subject`: the size of the other subject's maps over 256 columns (1). |
| `-dt` | `dt` | The size of a step (0.9). |
| `-dt_inc` | `dt_inc` | The growth of an adaptive step (1). |
| `-dt_dec` | `dt_dec` | Its cut (1). |
| `-error_ratio` | `error_ratio` | The rise of the error at which it is cut (1.1). |
| `-M` | `momentum` | Steps with this momentum. |
| `-lm` | `lm=True` | Each step's length is searched for (it is). |
| `-search` | `search=True` | Each step's length is searched for by halving. |
| `-adaptive` | `adaptive=True` | Steps that grow while the error falls. |
| `-topology` | `topology=True` | No step that folds a triangle. |
| `-remove_negative` | `remove_negative` | Smooths away the triangles that are still folded at the end (1), or not (0). |
| `-jacobian` | `jacobian` | How much larger each vertex's area became. `True`: in memory. |
| `-annot` | `annotation` | An annotation: its medial wall takes no part. |
| `-keep-label` | `keep_label` | Only the vertices of this label take part. |
| `-L` | `held_label` | A label held at its place by a classifier (its file) under this name. |
| `-E` | `held_label_weight` | The weight of that label (10,000). |
| `-rotate` | `rotate` | Turns the sphere first, by three angles (degrees). |
| `-reg` | `rotation` | Turns the sphere first, by the rotation of a transform. |
| `-reverse` | `reverse=True` | Mirrors the sphere first. |
| `-sreg` | `start` | Starts from the positions of this sphere. |
| `-infname` | `inflated_name` | The inflated surface's name in the folder (`inflated`); begins with it. |
| `-sulc` | `sulc_name` | The sulcal depth's name in the folder (`sulc`). |
| `-canon` | `sphere_name` | The name of the sphere whose distances are kept (`sphere`). |
| `-O` | `original` | The name of the surface whose distances and areas are kept (`smoothwm`). |
| `-curv0` | `curv0` | Another file of values in the place of the inflated surface's curvature. |
| `-curv1` | `curv1` | Another in the place of the sulcal depth. |
| `-curv2` | `curv2` | Another in the place of the white surface's curvature. |
| `-surf0` | `surf0` | With `single_subject`: the surface whose curvature is the first map of the other subject. |
| `-surf1` | `surf1` | The same for the second map. |
| `-surf2` | `surf2` | The same for the third map. |
| `-nsurfaces` | `nsurfaces` | Ends before this one of the three (0: uses all). |
| `-median` | `median=True` | Divides the values by their median. |
| `-nonorm` | `nonorm=True` | Leaves the values as they are. |
| `-trinarize` | `trinarize` | Makes the values -1, 0 or 1, at this height. |
| `-nonmax` | `nonmax=True` | Blurs the folding a little first (meant to keep its ridges alone: FS-1586). |
| `-C` | `curvature` | Values read first; without an effect on the result. |
| `-overlay` | `overlays` | Registers by this file of values, averaged so many times, instead of the folding. As many as wanted. |
| `-distance` | `distance_overlays` | The same with a map of distances. As many as wanted. |
| `-overlay-dir` | `overlay_folder` | The folder of those files beside the surfaces' (`label`). |
| `-ocorr` | `overlay_weight` | The weight of the overlays after it (1). |
| `-addframe` | `frames` | Registers by one more map: its number, its place in the atlas, its weight and the weight of its angles. As many as wanted. |
| `-init` | `initial=True` | With several maps, registers twice. |
| `-vsmooth` | `vsmooth=True` | Holds the vertices together where that matters most, not equally everywhere. |
| `<surface>` | `surface` | The subject's sphere, in its folder with the other surfaces; its name says the hemisphere. |
| `<template>` | `template` | The atlas (a `.tif` of FreeSurfer's), or another subject's sphere with `single_subject`. |
| `<output>` | `output` | The registered sphere. Without a name it comes back in memory. |
| `-threads` | `n_threads` | |
| `-p`, `-rusage` | | Read, and without an effect on anything. |
| `-v`, `-w` | | A vertex to report on, and snapshots while the program runs. |
| `--help`, `--usage`, `-?`, `-h`, `-u`, `--version`, `-vector` | | FreeSurfer's texts. |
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
- **FS-2337**: mris_register -addframe with a place the average brain's file does not hold (three frames a place) reads frames that are not there and crashes (a segmentation fault); larmorx ends with an error that names the place and status 1 by default (reproduce: FreeSurfer's end, status 139).
- **FS-2338**: mris_register with two fields at one place of the average brain's file (-addframe 1 0 1 0 -overlay x 0: an overlay's places are counted from 0, whatever -addframe said) adds the two fields' numbers up in one map and compares both with it; larmorx keeps each field's own by default.
- **FS-2197**: mris_sphere and mris_register -adaptive judge a step by an energy that still has the areas of before the step, so a bad step is seldom undone and the step's length hardly changes; larmorx measures the moved surface first by default (reproduce: as FreeSurfer).
- **FS-2339**: mris_register told to use no feature at all (-nosulc -nocurv, or -nsurfaces 1) crashes (a segmentation fault) when the sphere has folded faces: their removal compares with a map nobody made; larmorx takes the folds out without a map by default (reproduce: status 139).
- **FS-2340**: mris_register -nonmax with a label (-keep-label) of which no two vertices are neighbours crashes (status 139): the mean distance between neighbours, by which it looks for a curvature's peaks, is then 0 divided by 0; larmorx goes on by default, as with any other label (rule A), noted; reproduce: a crash's status.
- **FS-2342**: mris_register with a template of fewer frames than the features it compares need (three a feature: eight are read of an atlas's nine; a volume of fewer slices, a TIFF's name with #n) reads memory past the map: a message about a delta that is not finite, an abort, or a sphere from whatever lay there; larmorx ends with an error that names the template, its frames and those needed, status 251, in both modes (rule B).
- **FS-2137**: rca-surfreg with the v8 options and their file missing gives the message 'ERROR: cannot find ...' to mris_register as its next arguments, which then fails on a surface or an atlas named so; corrected: the message, status 1.
- **FS-2138**: rca-surfreg puts the options an expert-options file gives mris_register after the sphere's name, where mris_register takes the first for the atlas (could not open template file -..., status 1): no such file has ever an effect; corrected: before the names.
- **FS-2510**: rca-surfreg --threads with anything but a number above 0: mris_register's thread library takes it for a count of billions and ends the program ('libgomp: Out of memory allocating ...', then ERROR:, status 1) after the log was begun; larmorx says so before anything is written, in both modes (rule B).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
