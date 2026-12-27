# `mri_surf2volseg` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-02). Written by the replica's author (track F, relay 3) as the spec writer, for the clean room, which works from this file, the library modules' specs
and black-box runs of the official program only: `specs/freesurfer-surfio.md` (the surface read, vertex normals, annotations, labels' marks, the table of vertices by cells and its closest vertex),
`specs/freesurfer-io.md` (volumes, colour tables, labels), `specs/freesurfer-core.md` (the version options, the help, option messages).

"Prints" is standard output; "reports" is standard error. recon-all runs it five times a subject, in `mri`: `aseg.mgz` from `aseg.presurf.hypos.mgz` and the ribbon; `aparc+aseg.mgz`, `aparc.a2009s+aseg.mgz` and
`aparc.DKTatlas+aseg.mgz` from `aseg.mgz` and an annotation; `wmparc.mgz` from `aparc+aseg.mgz`.

Labels: cortex 3 (left), 42 (right); cerebral white matter 2, 41; white matter hypointensities 77 (no side), 78, 79, and the "future WMSA" labels (`IS_HYPO` in `specs/freesurfer-volume.md`); cerebellar cortex 8, 47; unknown 0.

## 1. The command line

The version options first; no argument: the help, status 1; `SUBJECTS_DIR` not set: prints `ERROR: SUBJECTS_DIR not defined in environment`, status 1. Options in order; those marked * in any case:

| Option | Meaning |
|---|---|
| `--i <volume>`, `--o <volume>` | the segmentation, the output |
| `--fix-presurf-with-ribbon <ribbon>`, `--label-cortex`, `--label-wm` | the task (one). The first also takes `--rip-unknown` back; the other two set it; `--label-wm` sets `--hypo-as-wm` |
| `--lh-white`, `--lh-pial`, `--rh-white`, `--rh-pial <surface>`; `--lh-cortex-mask`, `--rh-cortex-mask <label>` | the surfaces, the cortex's label |
| `--lh-annot`, `--rh-annot <annotation> <offset>` | the annotation and what its numbers are added to (1000, 2000) |
| `--lh`*, `--rh`* | one hemisphere (FS-1951) |
| `--hypo-as-wm`*, `--no-hypo-as-wm`*; `--rip-unknown`* | hypointensities treated as white matter; vertices outside the cortex's label left out |
| `--label-wm-unknown <lh> <rh>` (5001, 5002), `--wmparc-dmax <mm>` (5), `--nhops <n>` (5), `--hashres <mm>` (16) | step 3 below |
| `--src <volume>` | written over instead of a new volume (read at once; status 1 when it cannot) |
| `--ctab <table>` | the table put in the output instead of FreeSurfer's `FreeSurferColorLUT.txt`; read where it stands among the options (its reader's message, status 1). FreeSurfer's own is read right after the segmentation all the same (none there: a crash, FS-416); with `--src` it is not, and the volume keeps its own table unless `--ctab` gives one |
| `--sd <folder>`, `--threads`*, `--nthreads`* `<n>` (1) | |
| `--crs-test <c> <r> <s>` | one voxel only, with `--debug`'s lines, nothing written |
| `--debug`* | lines for every voxel (section 3) |
| `--help`*, `-h`*, `--usage`*, `-u`*, `--version`* | status 1 (`--version` after other options: `8.2.0` alone on standard output) |

A missing value reports `ERROR: <option> flag needs <n> argument(s)`, status 255; an unknown option prints `ERROR: Option <option> unknown` (after one dash also `       Did you really mean -<option> ?`), status 255. Numbers that
cannot be read change nothing. The checks, each printed with status 1, in this order: `ERROR: must specify an output with --o`; `ERROR: must specify an input segmentation with --i`; `ERROR: you must include lh white and pial surfaces`, the
same for `rh`; `ERROR: you must include an lh cortex mask ` (a blank at the end), `rh`; `ERROR: must select one of --fix-presurf-with-ribbon, --label-cortex, or --label-wm`; `ERROR: can only do one of ...`; with the ribbon `ERROR: do not
include annotations when fixing presurf with ribbon`, `ERROR: do not use --rip-unknown when fixing presurf with ribbon`; else `ERROR: you must include annotations when labeling cortex or WM`.

## 2. The run

1. Prints `SUBJECTS_DIR <folder>`, `outvol <output>`, `<processors> avail.processors, using <threads>`, then `Loading <file>` before each file: the segmentation (FS-1947); the ribbon; for `lh`, then `rh`: white, pial, the cortex's label
   (its vertices are *masked*; one beyond the surface: a crash, FS-2433; with `--rip-unknown` prints `Ripping lh vertices labeled not in lh.cortex.label`, a fixed text whatever the file's name, and `  ripped <n> vertices from lh hemi`: the others are out of every search), the annotation (`ERROR: MRISreadAnnotation() white failed
   <file>`, or `pial`). A file that cannot be read: status 1. Prints `Done loading`. (Standard output is flushed after every `Loading ...`, `Done loading` and every column's number.)
2. The output: a new volume of `int` with the segmentation's geometry, or `--src`'s, in which only voxels whose new label differs from the segmentation's are written.
3. **Each voxel**, on its own. Its position `p` is the tkregister RAS of its indices (a `float` product, used in double).

   *With the ribbon* (`R`: its label there, `V`: the segmentation's): a label other than cortex, white matter, cerebellar cortex, hypointensity or 0 stays. Else:

   | `V` | `R` = 0 | `R` cortex | `R` white matter |
   |---|---|---|---|
   | 0 | 0 | the search | the search |
   | cortex | 0 | `V` | `R` |
   | cerebellar cortex | `V` | `R` | `R` |
   | hypointensity | 0 | `R` | `V`, or `R` with `--hypo-as-wm` |
   | white matter | the search | `R` | `V` |

   Every pair left goes to the search: the closest vertex of all the surfaces loaded (no check of sides); none: 0; masked: `R`; not masked (the medial wall): `V`.

   *Cortex* (`V` 3 or 42): the closest vertex on that side's white and pial surfaces, the voxel expected outside the white one and inside the pial one. *White matter* (2, 41, hypointensities; 77 and the labels without a side: left where `x <= 0`): on that side's
   white surface, the voxel expected inside. The vertex's annotation as its place in the annotation's table `a` (-1: not in it; without a table, FreeSurfer's own `Simple_surface_labels2009.txt`). `a` = -1: that of the first annotated vertex around it, ring by ring up to
   `--nhops` - 1 links away, in the order the rings are found (each vertex's neighbours in the surface's order); none: 0. No vertex found: 0 for the cortex.
   (An annotation without a table: FreeSurfer's own table is read at the first vertex asked for its region, its line behind the column's number; with several threads the threads read it at once: the counts it prints are wrong and the run mostly crashes, signal 6 or 11 (**FS-2461**); larmorx, in both modes: one thread's volume and one thread's messages. When it cannot be read, a message at every look, two for the voxel's vertex and one for every vertex of the rings: FS-2434.)
   - Cortex: `a` + the hemisphere's offset; 0 when `a` is 0.
   - White matter: `a` + the offset; the hemisphere's **unknown label** (`--label-wm-unknown`: 5001, 5002) when `a` is 0, when the distance is above `--wmparc-dmax` and when no vertex is found.

   **The closest vertex** of a surface: within `--hashres` of `p` (`specs/freesurfer-surfio.md`, the table's search; none: the surface is not used), its distance in `float`. When a side is expected and the way from the vertex to `p` has a cosine with the vertex's normal of the wrong
   sign (FS-1952; each component of the way is divided by that length first, in double, then the three products are added in x, y, z order: the sign of an angle of 0 follows from those roundings), the closest vertex over the whole surface whose dot product (normal . way, in double) has the right sign or is 0 takes its place (the first of equal distances); **with none such the surface takes no part**; in both cases the voxel counts as *checked*. Of the surfaces the least distance wins, in the order left white,
   left pial, right white, right pial.
4. Prints each column's number as it is begun (`%3d `, a new line after every 20th): with several threads FreeSurfer's order is the threads'. Then a new line, `nrelabeled = 0` (FS-1950), `ndotcheck = <the checks made for the voxels whose label changed>`.
5. The output written; prints `Starting Surf2VolSeg free`, `free done`, `#VMPC# mri_surf2volseg VmPeak  <kB>`, `mri_surf2volseg done`; status 0 (FS-1948).

## 3. `--debug` and `--crs-test`

`--crs-test` prints `Running crs test with <c> <r> <s> 1` first and `Done test` last. For each voxel (numbers as `%g`):

    RelabelSegVox(): <c> <r> <s>   <ribbon> <cortex> <white matter>   <V>
    RelabelSegVoxWithRibbon(): <c> <r> <s>   <V> <R> 
    RelabelSegVoxWithSurf(): LabelType <1 cortex, 2 white matter> volsegid <V>, LabelHypoAsWM <0|1>, crs <c> <r> <s>, xyz <x> <y> <z>
      Allow LH <0|1> RH <0|1> White 1 Pial <0|1>, WDD <1|-1>, PDD <-1|0>
    voxxyz = [<x> <y> <z>]
    lh white dot check failed dot = <cosine>, vtxno <v> 
    lh pial dot check failed dot = <cosine>, vtxno <v>
    rh white dot check failed dot = <cosine>, vtxno <v>, d=<distance>
      new dot = <cosine>, vtxno <v>, d=<distance>
    lhwvtx <v> dlhw <distance>        (then lhp, rhw, rhp; -1 and 1e+10 when not used)
    <c> <r> <s>   <v> <1 white, 2 pial> <1 left, 2 right> <distance>   <masked>        (the ribbon's search)
      Closest Surf is NULL, hemi set to <1|2>
      vtxno <v> vtxxyz = [<x>,<y>,<z>] annot <annotation>   annotid <a>
      nearest annot <annotation>   annotid <a> (nHopsMax <n>)
    RelabelSegVox(): <c> <r> <s>   <V> <new>   <checks> <hemisphere> <surface> <distance>

## 4. Threads

FreeSurfer labels the columns on OpenMP's threads; every voxel's label depends on nothing the run changes: the same volume for any count.

## 5. The defects (`larmorx_core::defects`)

- FS-1947: a segmentation that cannot be read, without `--src`: a crash (status 139 **(observed)**); larmorx status 1.
- FS-1948: an output that cannot be written: status 0; larmorx status 1.
- FS-1949: a ribbon or `--src` volume smaller than the segmentation, surfaces of different sizes: memory outside them; larmorx prints an error, status 1.
- FS-1950: `nrelabeled` is always 0; larmorx prints the number of voxels whose label changed.
- FS-1951: with `--lh` (`--rh`), the other side's cortex becomes 0 and its white matter 5002 (5001); larmorx leaves them.
- FS-1952: the cosine's length is `sqrt(dx^2 + dy^2 dz^2)`: 0, and so no check, when `dx` is 0 and `dy` or `dz` is; larmorx uses the length. No recorded head has a voxel that changes.
- FS-1953: `--label-wm --no-hypo-as-wm`: hypointensities become 0; larmorx leaves them.
- FS-1954: `--debug`: the right hemisphere's `new dot` when no vertex has the voxel on its right side, and the last line's three values before the first search, are memory contents; larmorx prints `nan` and 0.
- `--nhops` below 1 crashes at the first vertex without an annotation (FS-530); larmorx looks at no neighbour.

## 6. Validation plan (for the clean room)

- The 90 recorded calls (60 without the one-thread runs): the volume each run left (its bytes uncompressed), and the official program's streams at one thread.
- Black-box cases on a volume of 32 by 20 by 20 voxels with every kind of label, two small surfaces whose corners lie on quarters of a millimetre (ties, voxels along an axis), annotations with vertices without a structure: every option, one voxel's lines, the failures.
- Speed at 1, 4 and 8 threads against the official program, alternating: FreeSurfer takes 1 to 5 minutes for a cortex call at one thread, nearly all of it in the searches (every vertex of some 10,000 around each voxel, and the whole surface for each check); a
  spatial index gives the same vertices in about a second.
