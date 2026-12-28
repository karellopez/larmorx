<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_remesh.toml: edit that. -->
# mris_remesh (a surface with other triangles)

`lx.freesurfer.mris_remesh` (command line `larmorx freesurfer mris_remesh`) is FreeSurfer 8.2.0's `mris_remesh`. Makes the triangles of a surface even in size, or fewer or more of them, without changing its shape.

Long edges are cut, short ones closed, neighbours exchanged and the vertices moved along the surface, a few times over. One of `remesh`, `nvert`,
`edge_len` and `desired_face_area` says what is wanted.

recon-all runs it once a hemisphere after the topology's correction: `?h.orig` from `?h.orig.premesh`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-remesh.md).

It has **a clean room** too (`crates/larmorx-fs-surfaces`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_remesh.md`](../../specs/mris_remesh.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-surfaces/PROVENANCE.md); [the record](../validation/freesurfer-remesh.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

It gives FreeSurfer's surface, every coordinate and every triangle, by default and with `upstream_defects="reproduce"`: recon-all's call on 54
recorded hemispheres, and made surfaces with every option. The two differ only where a defect below is corrected: an open surface, a count of
vertices that is not reached, an area that asks for no count, an output that cannot be written, a point whose triangles' normals cancel out.

**Speed**, first estimates on a busy machine, recon-all's call on a hemisphere of 79,909 vertices, whole program: 2.3 s on one thread
(FreeSurfer 23.0 s), 1.6 s on eight. Memory: 102 MiB on one thread, 115 on eight.

## Python

`lx.freesurfer.mris_remesh(surface, output=None, *, remesh=False, nvert=None, edge_len=None, desired_face_area=None, iters=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_remesh("surf/lh.orig.premesh", "surf/lh.orig", remesh=True, iters=3)       # recon-all's call
r = lx.freesurfer.mris_remesh("surf/lh.pial", nvert=10000)                                       # a coarse one, in memory
len(r.output.vertices)
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisRemeshResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Surface` or `Path` | The surface with its new triangles. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_remesh [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_remesh` | Python | Meaning |
|---|---|---|
| `--input`, `-i` | `surface` | The surface. |
| `--output`, `-o` | `output` | The surface with its new triangles. Without a name it comes back in memory. |
| `--remesh` | `remesh=True` | Edges of about the mean length it has. |
| `--nvert` | `nvert` | About so many vertices. |
| `--edge-len` | `edge_len` | Edges of about this length (mm). |
| `--desired-face-area` | `desired_face_area` | Triangles of about this area (square mm). |
| `--iters` | `iters` | How many times over (5; recon-all: 3). |
| `-h`, `--help` | | FreeSurfer's text. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_remesh`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-909**: the surface hash table of faces (mrisMarkIntersections, the intersection removal of mris_fix_topology, mris_place_surface, mris_remesh and mris_remove_intersection, the self-intersection tests) given a resolution that is not above 0, or a surface coordinate that is not finite or so far from the origin that its voxel number passes the int range, stores the faces in the table's first bucket and looks them up nowhere: intersections are missed without a word; a closest-vertex or closest-face search from a point that is not finite or that far finds nothing.
- **FS-1520**: mris_remesh aborts (status 134, its output lines not yet written out lost) when one of its remesher's internal checks fails (seen: a --nvert target the edge contractions cannot reach, --nvert with --iters 0); larmorx ends with status 1 after the same message by default (reproduce: the abort).
- **FS-1521**: mris_remesh --desired-face-area with an area of 0, a negative zero, NaN or one so small that the vertex count it asks for is outside the int range converts that count without a defined result (x86-64 gives INT_MIN, so the remesher stops with its message about the target vertex count, status 1); larmorx gives a clear error by default (reproduce: FreeSurfer's message).
- **FS-1522**: mris_remesh ends with status 0 and mris_remesh done when its output surface cannot be written; larmorx ends with status 1 after the write's message by default (reproduce: status 0).
- **FS-2341**: mris_remesh moves each point along the plane its triangles' normals give; where these cancel out (their sum has no length) the point gets no place (NaN), its neighbours after it, and the program crashes on the surface it has made; larmorx leaves such a point where it is by default (reproduce: status 139).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
