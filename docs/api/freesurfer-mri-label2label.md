<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_label2label.toml: edit that. -->
# mri_label2label (a label of one subject on another)

`lx.freesurfer.mri_label2label` (command line `larmorx freesurfer mri_label2label`) is FreeSurfer 8.2.0's `mri_label2label`. Takes a label, some vertices of a subject's surface, to another subject, by the registered spheres or by a transform of the volumes.

By the surface, each vertex of the label goes to the target's vertex nearest to it on the registered spheres, and each target vertex whose nearest one is in the
label joins it (`revmap`). By the volume, the label's points go through a transform.

recon-all takes `fsaverage`'s labels of Brodmann's areas and of the visual cortex to each subject with it.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-label2label.md).

It has **a clean room** too (`crates/larmorx-fs-measures`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_label2label.md`](../../specs/mri_label2label.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-measures/PROVENANCE.md); [the record](../validation/freesurfer-label2label.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its files are FreeSurfer's: every label of recon-all's calls on the recorded heads, and those of every option; by default it differs only where a defect below
is corrected.

**Speed.** FreeSurfer reads four surfaces, builds two tables of their vertices and asks for the nearest vertex of each of the target's 130,000. Here only those
near the label's own vertices are asked for. A label of `fsaverage` on a head, whole program, a first estimate on a busy machine: 0.09 s (FreeSurfer: 5), and
the cortex's label 0.4 s on one thread, 0.3 on four (FreeSurfer: 10).

## Python

`lx.freesurfer.mri_label2label(label, srcsubject=None, trgsubject=None, output=None, *, regmethod=None, hemisphere=None, srchemi=None, trghemi=None, subject=None, trgsurface=None, surfreg=None, srcsurfreg=None, trgsurfreg=None, srcsurfreg_file=None, trgsurfreg_file=None, srcicoorder=None, trgicoorder=None, revmap=None, hash=None, hashres=None, projabs=None, projfrac=None, src_invert=False, trg_invert=False, dilate=None, erode=None, open=None, close=None, ring=None, srcmask=None, srcmasksign=None, srcmaskframe=None, reg=None, xfm=None, xfm_invert=False, to_scanner=None, to_tkr=None, scanner=False, outmask=False, outstat=False, sample=None, paint=None, dminmin=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_label2label("lh.BA1_exvivo.label", "fsaverage", "sub-01", hemisphere="lh",
                                  regmethod="surface", subjects_dir="derivatives/freesurfer")
r.output.vertices
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriLabel2labelResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Label` or `Path` | The label on the target. |
| `outmask` | `np.ndarray` or `Path` or `None` | 1 at the target label's vertices, 0 elsewhere. |
| `outstat` | `np.ndarray` or `Path` or `None` | The label's values at its vertices. |
| `dminmin` | `np.ndarray` or `Path` or `None` | With `paint`, the vertex nearest to any point. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_label2label [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_label2label` | Python | Meaning |
|---|---|---|
| `--srclabel` | `label` | The label. |
| `--srcsubject` | `srcsubject` | The subject it is of, or `ico` for an icosahedron. |
| `--trgsubject` | `trgsubject` | The subject it goes to, or `ico`. |
| `--trglabel` | `output` | The label on the target. Without a name it comes back in memory. |
| `--regmethod` | `regmethod` | By the registered spheres, or by the volumes. This or `reg` is needed. |
| `--hemi` | `hemisphere` | The hemisphere. |
| `--srchemi` | `srchemi` | The source's, when it is another. |
| `--trghemi` | `trghemi` | The target's. |
| `--s` | `subject` | One subject for both. |
| `--trgsurface`, `--trgsurf` | `trgsurface` | The surface whose positions the label gets (`white`). |
| `--surfreg` | `surfreg` | The registered spheres' name (`sphere.reg`). |
| `--srcsurfreg` | `srcsurfreg` | The source's, when it is another. |
| `--trgsurfreg` | `trgsurfreg` | The target's. |
| `--srcsurfreg-file` | `srcsurfreg_file` | The source's sphere, by its file. |
| `--trgsurfreg-file` | `trgsurfreg_file` | The target's. |
| `--srcicoorder` | `srcicoorder` | The order of the source's icosahedron. |
| `--trgicoorder` | `trgicoorder` | The order of the target's. |
| `--revmap`; `--norevmap` | `revmap=True`; `False` | Target vertices whose nearest source vertex is in the label join it (they do). |
| `--hash`; `--nohash` | `hash=True`; `False` | Finds the nearest vertices with a table (it does). |
| `--hashres` | `hashres` | That table's cells, in mm (16). |
| `--projabs` | `projabs` | Moves the label's points along the target's normals, by so many mm. |
| `--projfrac` | `projfrac` | Moves them by this part of the thickness. |
| `--src-invert` | `src_invert=True` | The vertices that are not in the source's label. |
| `--trg-invert` | `trg_invert=True` | The vertices that are not in the target's. |
| `--dilate` | `dilate` | Adds so many rings of neighbours to the result. |
| `--erode` | `erode` | Takes so many off. |
| `--open` | `open` | Takes so many off, then adds them. |
| `--close` | `close` | Adds so many, then takes them off. |
| `--ring` | `ring` | So many rings around the label, without it. |
| `--srcmask` | `srcmask` | The source vertices where these values pass this threshold, instead of a label. |
| `--srcmasksign` | `srcmasksign` | Which values pass: the size's (`abs`), above, or below 0. |
| `--srcmaskframe` | `srcmaskframe` | The frame of those values (0). |
| `--reg` | `reg` | The transform of the volumes, a registration; the method is the volume's then. |
| `--xfm` | `xfm` | The same, by a transform between scanner coordinates. |
| `--xfm-invert` | `xfm_invert=True` | Its inverse. |
| `--to-scanner` | `to_scanner` | Writes the positions in scanner coordinates, by this volume. |
| `--to-tkr` | `to_tkr` | Takes the label's positions from this volume's scanner coordinates to FreeSurfer's surface coordinates first. |
| `--scanner` | `scanner=True` | Says in the file that the positions are scanner coordinates. |
| `--outmask` | `outmask` | 1 at the target label's vertices, 0 elsewhere. `True`: in memory. |
| `--outstat` | `outstat` | The label's values at its vertices. `True`: in memory. |
| `--sample` | `sample` | Fills the label up on this surface. |
| `--paint` | `paint` | Finds each point's nearest vertex on this surface, up to so many mm away, instead of the spheres'. |
| `--dminmin` | `dminmin` | With `paint`, the vertex nearest to any point. `True`: in memory. |
| `--sd` | `subjects_dir` | |
| `--usepathfiles` | | Reads and writes paths of an older program: use the command line. |
| `--direct`, `--surf-label2mask`, `--label-cortex`, `--baryfill`, `--annot-fill-holes` | | Programs of their own: use the command line. |
| `--debug`, `--Gdiag_no` | | What the program says of its options, and of a vertex. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_label2label`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-902**: removing a surface label's islands (LabelRemoveIslandsSurf; also its hole removal, LabelRemoveHolesSurf, and both, LabelRemoveHolesAndIslandsSurf; mri_label2label --annot-fill-holes) crashes the program for a label without points, and so the hole removal for a label that covers every vertex of the surface.
- **FS-997**: the closest-vertex search of the surface hash table within one voxel (MHTfindClosestVertexNoXYZ: mri_surf2volseg, mri_vol2surf, mri_label2label, mris_ca_label, mris_place_surface, mris_register) returns no vertex (-1, at 1000 mm) for a point with no vertex within one voxel of the table, although its description promises a full search then; the programs take that answer as far from the surface, so it is kept.
- **FS-850**: removing a label's overlap with another (LabelRemoveOverlap, mri_label2label and mri_cor2label --ring): points without a surface vertex match each other, so every such point is removed when the other label has one (kept: the programs that call it pass surface labels, whose points all have vertices).
- **FS-1451**: mri_label2label --label-cortex crashes (status 139) when no vertex of the surface lies on cortex by the segmentation; larmorx gives a clear error by default (status 1).
- **FS-1452**: mri_label2label --label-cortex crashes (status 139) when, after its cortex label is eroded and dilated, no connected piece of the label has an area of 1 mm2 or more; larmorx gives a clear error by default (status 1).
- **FS-1453**: mri_label2label reports a source label point whose vertex number equals the surface's vertex count as unassigned (it builds its lookup table and says it is assigning vertex numbers) but leaves it as it is, then stops at it with its error for a vertex the surface does not have (status 1); larmorx assigns it the closest vertex as the other unassigned points by default (reproduce: FreeSurfer's), noted.
- **FS-1454**: mri_label2label --to-scanner reads its template volume but never converts the label to scanner coordinates; larmorx converts it by default as the option's help says (reproduce: unconverted), noted.
- **FS-1455**: mri_label2label --label-cortex with a hippocampus-and-amygdala switch that is not a number uses a value it never set; larmorx gives a clear error by default (status 1; reproduce: 0, noted).
- **FS-1456**: mri_label2label --paint leaves out the points farther than its distance but keeps the source label's point count, so the target label is written with an extra point at vertex -1 (0, 0, 0), and gives each painted point the statistic of the source point at its own place in the shorter list; larmorx writes only the painted points, each with its own statistic, by default (reproduce: FreeSurfer's), noted.
- **FS-1457**: mri_label2label --paint onto a surface with more vertices than the source registration surface (or with no vertex found) reads outside the registration surface's vertices; larmorx gives a clear error by default (status 1; reproduce: status 139).
- **FS-1458**: mri_label2label --sample with a surface that cannot be read prints its error message with an argument missing (the surface's name in the program's place, then what the missing argument reads); larmorx prints the program's name and the surface's by default (status 255 in both modes).
- **FS-1459**: mri_label2label ends with status 0 (after ERROR: writing label file and its last message) when the target label cannot be written; larmorx ends with status 1 by default (reproduce: 0).
- **FS-1460**: mri_label2label crashes (status 139) when a transform, mask or label its next step needs is missing: an --xfm file that cannot be read, a --surf-label2mask or --outmask label with a vertex beyond the surface, an inversion or --annot-fill-holes label that cannot be made; larmorx gives a clear error by default (status 1).
- **FS-1491**: mri_label2label --usepathfiles with a path whose point line does not read (or ends the file) frees the path twice and glibc aborts the program (status 134, its double-free message, the program's buffered output lost) before the error message; larmorx prints the error and ends with status 1 by default (reproduce: the abort).
- **FS-1492**: mri_label2label --usepathfiles with a path of a negative point count prints an error message whose line number is the low bits of an address (it changes from run to run); larmorx prints the line number, in both modes, noted.
- **FS-1493**: mri_label2label --usepathfiles with a path before any VERSION line reads the path with a version it never set; larmorx gives a clear error by default (status 1; reproduce: the official build's reading), noted.
- **FS-1494**: mri_label2label --usepathfiles with a path file that is empty checks a line buffer it never wrote, and with a folder in its place reads it forever (an error line each time); larmorx takes the empty buffer as empty and stops a folder with a clear error (status 1), in both modes, noted.
- **FS-1495**: mri_label2label --srcmask without its format crashes (status 139) while loading the mask; larmorx reads the mask in the format its file's name says by default (reproduce: the crash), noted.
- **FS-1496**: mri_label2label --srcmask <name> <thresh> curv looks for the curvature file under a folder named (null) instead of the subjects folder; larmorx looks in SUBJECTS_DIR by default (reproduce: (null)), noted.
- **FS-1497**: mri_label2label --srcmask <file> <thresh> paint (or w) with a values file that cannot be read goes on with the vertices' values as they were (zeros), so the mask is built from them; larmorx gives a clear error by default (status 1; reproduce: the zeros), noted.
- **FS-1498**: mri_label2label --srcmask gives each point it keeps the position and statistic of the source label's point at the kept count (its vertex number its own), so after a point is left out the kept points carry other points' positions and statistics; larmorx keeps each point's own by default (reproduce: FreeSurfer's), noted when they differ.
- **FS-1499**: mri_label2label --usepathfiles prints WARNING: Multiple paths read, only using first one. for any path file with one path or more, and crashes (status 139) on a path file with no path; larmorx prints the warning only for more than one path by default (reproduce: always) and gives a clear error for no path (status 1; reproduce: the crash).
- **FS-1500**: mri_label2label --baryfill prints its delta but always fills the faces at barycentric steps of 0.1; larmorx fills them at steps of delta by default (reproduce: 0.1), noted when they differ; a delta that is not above 0 is an error in both modes.
- **FS-1501**: mri_label2label --baryfill with a delta that is not a number prints delta = and a value it never set; larmorx gives a clear error by default (status 1; reproduce: 0.000000 printed, noted).
- **FS-1502**: mri_label2label --baryfill with a label point at a negative vertex (a volume label's) writes into the memory before its vertex mask, and glibc aborts the program when the mask is freed (status 134, double free or corruption (out) measured for a surface of fewer than 32,768 vertices; the program's buffered output lost); larmorx leaves such points out of the mask by default (reproduce: the abort).
- **FS-2023**: FreeSurfer's scripts (bbregister, mri_nu_correct.mni, vertexvol, pctsurfcon, seg2cc and others) and mri_vol2vol, mri_surf2surf and mri_label2label end at once where FREESURFER_HOME is not set (mri_vol2vol and mri_label2vol also without SUBJECTS_DIR), or the folder holds no sources.csh, although most calls read nothing there; larmorx asks for a folder only where it reads one of its files by default, without a notice (reproduce: FreeSurfer's messages and status 1).
- **FS-1996**: label-cortex --hip-amyg with the v8 options (FS_V8_XOPTS) and their file missing gives the message 'ERROR: cannot find ...' to mri_label2label as its next arguments, which then fails on a volume named ERROR:; corrected: the message, status 1.
- **FS-2432**: mri_label2label --annot-fill-holes with an annotation (or volume) of another number of vertices than the surface's: with fewer FreeSurfer crashes, with more it takes the first ones, status 0; corrected: an error, status 1; reproduce: the crash, or the first vertices.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
