<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_remove_intersection.toml: edit that. -->
# mris_remove_intersection (a surface that does not pass through itself)

`lx.freesurfer.mris_remove_intersection` (command line `larmorx freesurfer mris_remove_intersection`) is FreeSurfer 8.2.0's `mris_remove_intersection`. Moves the vertices of a surface where it passes through itself, until it does not.

The vertices of the triangles that cross others are smoothed, with more and more of their neighbours, until no triangles cross or nothing more helps;
the rest of the surface stays as it is. recon-all runs it once a hemisphere, on `?h.orig`, in place.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-remove-intersection.md).

It has **a clean room** too (`crates/larmorx-fs-topology`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_remove_intersection.md`](../../specs/mris_remove_intersection.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-topology/PROVENANCE.md); [the record](../validation/freesurfer-remove-intersection.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

With `upstream_defects="reproduce"` it gives FreeSurfer's surface and every printed line. By default the same but for an output that cannot be written
(FS-1509, FS-1512, FS-1515), values that are missing, no numbers or do not fit (FS-1510, FS-1511, FS-1513, FS-1514), which are errors told clearly.
`-map`, `-notches` and `-remove-hah` are in the command too.

**Speed**, first estimates on a busy machine, one thread: recon-all's call on recorded heads 0.1 to 0.3 s where nothing or little crosses (FreeSurfer
3 to 6 s), 0.6 to 2 s where many steps are needed (FreeSurfer 20 to 57 s): after the first look only the faces near vertices that moved are looked at.

## Python

`lx.freesurfer.mris_remove_intersection(surface, output=None, *, fill_holes=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_remove_intersection("surf/lh.orig", "surf/lh.orig")      # recon-all's call, in place
r = lx.freesurfer.mris_remove_intersection("surf/lh.pial")
r.output.vertices
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisRemoveIntersectionResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Surface` or `Path` | The surface without crossing triangles. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_remove_intersection [options] <surface> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_remove_intersection` | Python | Meaning |
|---|---|---|
| `-fill-holes`; `-no-fill-holes` | `fill_holes=True`; `False` | Small patches inside the crossing parts are smoothed too. |
| `<surface>` | `surface` | The surface. |
| `<output>` | `output` | The surface without crossing triangles. Without a name it comes back in memory. |
| `-map`, `-notches`, `-remove-hah` | | Programs of their own: a map of the crossings, and two repairs of thin places; use the command line. |
| `-V` | | A vertex to report on. |
| `--help`, `--usage`, `--version`, `-?`, `-H`, `-U` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_remove_intersection`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-901**: growing a cluster on a surface (sclustMapSurfClusters, sclustGrowSurfCluster, sclustGrowByDist; mri_surfcluster, mri_glmfit's simulations, label hole and island removal, mris_remove_intersection's hole filling, mri_fieldsign) crashes the program (a stack overflow, signal 11) when the cluster is large enough: its growth's path through the vertices passes what the program's 8 MiB stack holds (about 104,000 vertices; a whole hemisphere's cluster on a surface of 120,000 to 150,000 vertices goes 71,000 to 87,000 deep, so high-resolution surfaces of more than about 175,000 vertices crash).
- **FS-909**: the surface hash table of faces (mrisMarkIntersections, the intersection removal of mris_fix_topology, mris_place_surface, mris_remesh and mris_remove_intersection, the self-intersection tests) given a resolution that is not above 0, or a surface coordinate that is not finite or so far from the origin that its voxel number passes the int range, stores the faces in the table's first bucket and looks them up nowhere: intersections are missed without a word; a closest-vertex or closest-face search from a point that is not finite or that far finds nothing.
- **FS-914**: the hole counts printed when holes are filled are not the number of holes: marking a surface's intersections with hole filling (mrisMarkIntersections, mris_remove_intersection --fill-holes) prints Found N holes counting the unmarked region around the holes as one, and MRISfillHoles prints found -1 holes when no vertex is below its threshold.
- **FS-1509**: mris_remove_intersection ends with status 0 (after its last message) when its output surface cannot be written: larmorx ends with status 1 after the writer's messages by default (reproduce: 0).
- **FS-1510**: mris_remove_intersection's options -V, -map, -notches and -remove-hah given fewer values than they read: FreeSurfer reads past its arguments and crashes (status 139) or, past the end of the list, takes the process's environment strings as names; larmorx gives a clear error by default (status 1; reproduce: the crash, a name past the list's end taken as missing, noted).
- **FS-1511**: mris_remove_intersection -notches and -remove-hah with a number that does not parse (a distance, threshold, cluster size, dilation or smoothing count) use a value that was never set; larmorx gives a clear error by default (status 1; reproduce: 0, noted).
- **FS-1512**: mris_remove_intersection -notches and -remove-hah end with status 0 when an output (the point set, the cluster volume, the hinge mask) cannot be written: larmorx ends with status 1 after the same messages by default (reproduce: 0).
- **FS-1513**: mris_remove_intersection -notches with a label holding a vertex number beyond the surface's vertices prints the mask's error and goes on as if no label were given; larmorx gives a clear error by default (status 1; reproduce: FreeSurfer's).
- **FS-1514**: mris_remove_intersection -notches with a pial surface of fewer vertices than the white surface reads past the pial surface's vertices for a notch's centroid; larmorx gives a clear error by default (status 1; reproduce: those coordinates taken as 0, noted).
- **FS-1515**: mris_remove_intersection -remove-hah with an STL output surface writes it and ends with status 1 without its last lines (the STL writer answers 1 when it succeeds); larmorx ends with status 0 after them by default (reproduce: 1).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
