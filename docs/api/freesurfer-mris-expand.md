<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_expand.toml: edit that. -->
# mris_expand (a surface moved outwards, such as the one in the middle of the cortex)

`lx.freesurfer.mris_expand` (command line `larmorx freesurfer mris_expand`) is FreeSurfer 8.2.0's `mris_expand`. Moves a surface outwards by a distance, or by a part of the cortex's thickness, without letting it pass through itself.

sMRIPrep, and so fMRIPrep, makes the surface in the middle of the cortex with it: half the thickness from the white one. The thickness, the outer surface
and the sphere are read from the surface's folder.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-expand.md).

It has **a clean room** too (`crates/larmorx-fs-surfaces`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_expand.md`](../../specs/mris_expand.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-surfaces/PROVENANCE.md); [the record](../validation/freesurfer-expand.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

With `upstream_defects="reproduce"` it gives every value of FreeSurfer's files and every line it prints: sMRIPrep's call on recorded heads, made surfaces
with every option, and seeded heads with seeded options. By default it differs only where a defect below is corrected.

**Speed**, first estimates on a busy machine, one hemisphere of a real head (123,004 vertices), both programs in turns: sMRIPrep's call 17 s on one thread
and 7 s on four (FreeSurfer 826 and 631 s); 2 mm outwards 29 and 9 s (563 and 344 s).

## Python

`lx.freesurfer.mris_expand(surface, distance, output=None, *, thickness=False, parts=None, thickness_name=None, pial_name=None, label=None, intensity=None, averages=None, stages=None, smoothing=None, dt=None, nbrs=None, original=None, spring=None, location=None, nspring=None, tspring=None, spring_norm=None, curv=None, angle=None, convex=None, norm=None, max_spring=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_expand("surf/lh.white", 0.5, "surf/lh.midthickness", thickness=True)      # fMRIPrep's call
r = lx.freesurfer.mris_expand("surf/lh.white", 1.0)                                              # 1 mm outwards, in memory
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisExpandResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Surface` or `Path` | The moved surface. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_expand [options] <surface> <distance> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_expand` | Python | Meaning |
|---|---|---|
| `-thickness` | `thickness=True` | The distance is a part of the cortex's thickness. |
| `-tmap` | `parts` | Another part for each vertex. |
| `-thickness_name` | `thickness_name` | The thickness's name in the surface's folder (`thickness`). |
| `-pial` | `pial_name` | The outer surface's name in the surface's folder (`pial`). |
| `-label` | `label` | Only the vertices of this label move. |
| `-intensity` | `intensity` | A vertex stops where this volume falls to the number. |
| `-navgs` | `averages` | Over how many neighbours the movement is averaged at first and at the end (16 and 0). |
| `-N` | `stages` | Goes in so many stages (1). |
| `-A` | `smoothing` | Smooths the surface so many times after each (0). |
| `-T` | `dt` | The size of a step (0.25). |
| `-nbrs` | `nbrs` | How many rings of neighbours the curvature and the distances are measured on (2). |
| `-O` | `original` | The surface whose areas and angles are kept, by its name. |
| `-S` | `spring` | The weight of springs between neighbours (0.05). |
| `-location` | `location` | The weight of the pull to where the vertex should go (1). |
| `-nspring` | `nspring` | The weight of the springs' part along the normal (0). |
| `-tspring` | `tspring` | The weight of their part along the surface (0). |
| `-spring_norm` | `spring_norm` | The weight of springs relative to the surface's size (0). |
| `-curv` | `curv` | The weight of a smooth curvature (0). |
| `-angle` | `angle` | The weight of the triangles' angles (0). |
| `-convex` | `convex` | The weight of a push outwards where the surface is hollow (0). |
| `-norm` | `norm` | The weight of even normals (0). |
| `-max_spring` | `max_spring` | The weight of the longest springs (0). |
| `<surface>` | `surface` | The surface; for `thickness` a file in the subject's folder. |
| `<distance>` | `distance` | How far: mm, or with `thickness` a part of the cortex's thickness. |
| `<output>` | `output` | The moved surface. Without a name it comes back in memory. |
| `-wd` | | Random parts for `-tmap random`: use the command line. |
| `-pangle`, `-nltspring`, `-surf_repulse`, `-R` | | Read, and without an effect on anything. |
| `-V`, `-W` | | A vertex to report on, and snapshots while the program runs. |
| `-?`, `-U` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_expand`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1011**: sampling a surface's coordinates at a point through its canonical (spherical) positions (MRISsampleFaceCoordsCanonical and the sampled energies of the surface deformation: mris_expand, mris_inflate, mris_place_surface, mris_register, mris_sphere) crashes the program when the point has no face within 1,000 mm (a point that is not finite, a face table without faces).
- **FS-1012**: the sampled spring and parallel energies of the surface deformation (mris_expand, mris_register, mris_sphere, mris_place_surface) sample a face whose number is outside the surface's faces when no face is found within 1,000 mm, or when a vertex's assigned face is unset (-1) or beyond the faces; the walks through a face table's buckets (the ray along a vertex's normal: mris_expand, mris_sphere; the faces overlapping a face: mris_fix_topology, mris_topo_fixer) given a table of vertices read its vertex numbers as faces: they read memory outside the faces (memory contents or a crash).
- **FS-2057**: mris_expand -thickness (or -tmap) reads FreeSurfer's icosahedron of 163,842 vertices, which it never uses, and stops when it is not there; larmorx does not ask for it by default (reproduce: FreeSurfer's messages and status 1).
- **FS-2058**: mris_expand -thickness (or -tmap) of a surface without volume information crashes: it sorts the sphere's faces into voxels of 0 mm and finds none; larmorx takes voxels of 1 mm by default (reproduce: status 139), noted.
- **FS-2059**: mris_expand -label with -thickness (or -tmap) expands the whole surface: the marks of the vertices outside the label are taken back before the expansion; larmorx leaves them where they are by default (reproduce: FreeSurfer's surface), noted.
- **FS-2060**: mris_expand -navgs 0 0 makes the spring's weight and the count of its rounds from a logarithm and a quotient of 0: a distance in mm is then not expanded at all, a share of the thickness gives coordinates that are not numbers; larmorx makes its one round without averages by default (reproduce: FreeSurfer's), noted.
- **FS-2061**: mris_expand takes -R, -surf_repulse, -nltspring and -pangle, and prints their weights, but none of them changes the expansion; kept in both modes, noted.
- **FS-2062**: an option of mris_expand given fewer values than it reads crashes it (a NULL argument); larmorx says what is missing by default, status 1 (reproduce: status 139), noted.
- **FS-2063**: mris_expand -N with 0 or fewer surfaces expands nothing, writes no surface and ends with status 0; larmorx says so and ends with status 1 by default (reproduce: status 0), noted.
- **FS-2064**: mris_expand ends with status 0 when its surface cannot be written; larmorx ends with status 1 by default (reproduce: status 0), noted.
- **FS-2065**: mris_expand -intensity with a volume it cannot read prints its message from one argument too few (memory); larmorx names the program and the volume, in both modes, noted.
- **FS-2066**: mris_expand -thickness with a sphere that has no face within a metre of a vertex (every face left out by -label) reads memory before its list of faces and crashes; larmorx stops with a message by default, status 1 (reproduce: status 139), noted.
- **FS-2067**: mris_expand -thickness replaces the pial position of each vertex in turn while the later ones still read their neighbours': a few vertices' targets are made from positions already replaced; kept in both modes (on a whole head 125 of 123,004 vertices, 0.00001 mm on average), noted.
- **FS-2068**: mris_expand -n (several surfaces) with -a and a distance in mm starts from positions it never read, all 0: the surface is lost and the program does not end; larmorx smooths the surface given by default, noted.
- **FS-2380**: mris_expand -thickness (or -tmap) goes on when there is no sphere beside the surface: its positions were never set (all 0), and the surface ends millimetres from where it belongs, status 0; larmorx says that the sphere is missing by default, status 1 (reproduce: FreeSurfer's surface), noted.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
