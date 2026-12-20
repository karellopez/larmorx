# `mri_label2label` (FreeSurfer 8.2.0): behaviour spec

Status: in progress (queue item 3.4-29: the command line, the surface and volume mappings, the
direct annotation mapping, the four stand-alone options, what it prints and writes, the exit
statuses, the defects with their switches, the validation plan; not yet specified: `--usepathfiles`,
`--srcmask`, `--baryfill`, which the replica does not run yet either). Written by the replica's
author (track C, relay 66) as the spec writer: behaviour, maths, conventions and messages, for the
clean room (`larmorx-fs-topology`), which works from this file, the library modules' specs
(`specs/freesurfer-surfio.md` for reading surfaces, their vertex hash tables and their searches,
`specs/freesurfer-io.md` for volumes, labels and transforms, `specs/freesurfer-core.md` for the
version options, error messages and matrices) and black-box runs of the official program only.

Conventions: those of `specs/mri_mask.md` (C's formats: `%g`, `%d`, `%lf` six decimals; an **error**
`error: <text>` on standard error with the given status). Standard output is fully buffered (a crash
loses what was not flushed); standard error is not.

## 1. The command line

`mri_label2label [options]`. First the version options (`specs/freesurfer-core.md`): `--version`
alone prints the version line and ends with status 0. Then an empty line on standard output. No
argument left: the usage (§1.2), status 1.

The options are read left to right. `--help`, `--version`, `--debug`, `--hash`, `--nohash`,
`--norevmap`, `--revmap` and `--usepathfiles` are compared ignoring case; every other option
exactly. An option missing its arguments: `ERROR: <option> flag needs <n> argument` (`arguments`
when n is not 1) on standard error, status 255 (`--direct` says 1 though it needs 2). An unknown
option: `ERROR: Option <option> unknown`, then for a word of at least two characters starting with
one dash and not two `       Did you really mean -<option> ?`, standard error, status 255. A number
that does not read (C `sscanf` of `%d`, `%f`, `%lf`) leaves the setting as it was; `atoi` gives 0.

| option | arguments | effect |
|---|---|---|
| `--help` | | the usage and the help (§1.2), status 1 |
| `--version` | | (when not taken by the version options) the version on standard error, status 1 |
| `--debug` | | each option printed as `<n left> <option>` before it is read; the paint loop prints each point (§3.5) |
| `--hash` / `--nohash` | | the hash tables used (default) or not |
| `--revmap` / `--norevmap` | | the reverse mapping (§3.6) done (default) or not |
| `--usepathfiles` | | the label read from and written to a tksurfer path file (not specified yet) |
| `--srclabel`, `--trglabel` | file | the source and target labels |
| `--srcsubject`, `--trgsubject` | name | the subjects (`ico`: the icosahedron; `talairach` refused with the surface method) |
| `--s` | name | both subjects |
| `--sd` | folder | the subjects' folder (else `SUBJECTS_DIR`) |
| `--regmethod` | `surface`, `surf`, `volume` or `vol` | the method; another word: `ERROR: regmethod must be surface or volume` (standard error), status 1 |
| `--hemi`, `--srchemi`, `--trghemi` | `lh`/`rh` | the hemispheres |
| `--trgsurface`, `--trgsurf` | name | the target surface whose positions the label takes (default `white`) |
| `--surfreg`, `--srcsurfreg`, `--trgsurfreg` | name | the registration surfaces (default `sphere.reg`) |
| `--srcsurfreg-file`, `--trgsurfreg-file` | file | the registration surfaces' files |
| `--srcicoorder`, `--trgicoorder` | `%d` | the icosahedron's order (default -1) |
| `--hashres` | `%f` | the hash tables' resolution (default 16) |
| `--projabs` | `%f` | a projection of that distance along the target normals |
| `--projfrac` | `%f` | a projection of that fraction of the thickness |
| `--dilate`, `--erode`, `--open`, `--close`, `--ring` | `atoi` | the label's morphology before writing (§3.8) |
| `--src-invert`, `--trg-invert` | | the source label inverted before, the target label after the mapping |
| `--outmask`, `--outstat` | file | the target label as a mask volume (with its statistic) |
| `--sample` | surface file | the written label's vertices sampled onto that surface (§3.9) |
| `--paint` | `%lf` dmax, surface name | paint mode (§3.5): sets the method `surface`, no rescaling, no reverse mapping |
| `--dminmin` | file | with paint, a mask of the closest point's vertex |
| `--xfm` | file | the volume method's transform (§4) |
| `--reg` | file | a registration; sets the method `volume` |
| `--xfm-invert` | | the volume transform inverted |
| `--scanner` | | the target label's coordinate space word `scanner` |
| `--to-scanner` | volume | its header read now (unreadable: status 1); the label converted to scanner RAS (§2; FS-1454) |
| `--to-tkr` | volume | its header read now (unreadable: status 1); the label converted to tkregister RAS before the mapping |
| `--direct` | src annot, trg annot | the direct annotation mapping (§5) |
| `--srcmask` | file, `%f` threshold[, format] | (not specified yet) the format taken when the next argument is not a flag |
| `--srcmasksign` | `abs`, `pos` or `neg` | another word: `ERROR: srcmasksign = <w>, must be either abs, pos, or neg` (standard output), status 1 |
| `--srcmaskframe` | `%d` | |
| `--Gdiag_no` | `atoi` | the diagnostic vertex; prints `Gdiag_no set to <n>` |
| `--surf-label2mask` | label, surface, mask | stand-alone (§6.1); exactly three arguments must remain, else `--surf-label2mask label surf mask` (standard output), status 1 |
| `--label-cortex` | surface, aseg, keep, label[, entowm] | stand-alone (§6.2); fewer than four: two lines (§6.2), status 1 |
| `--baryfill` | surface, label, delta, label | stand-alone (not specified yet) |
| `--annot-fill-holes` | surface, annotation, output | stand-alone (§6.3) |

A stand-alone option runs where it stands: the options before it are set, those after it never
read; its own status ends the program.

### 1.1 The checks (after the options), in this order

Each on standard error with status 1 unless marked (out): no source subject `ERROR: no source
subject specified`; no source label `ERROR: A source label path must be supplied`; no target subject
`ERROR: no target subject specified`; no target label `ERROR: A target label path must be
supplied`; no method `ERROR: Must specify a registration method`. Surface method: no hemisphere at
all `ERROR: no hemisphere specified`; exactly one of `--srchemi`/`--trghemi` `ERROR: must specify
either --hemi or both --srchemi and --trghemi`; the missing ones take `--hemi`. Volume method: an
`ico` subject `ERROR: cannot use volume registration method with subject ico`; `--hemi` `ERROR:
cannot specify hemisphere with vol reg method`; (out) `--outmask`, `--src-invert`, `--trg-invert`:
`ERROR: cannot specify outmask with vol reg method` (`src-invert`, `trg-invert`). Then `ico` without
an order `ERROR: must specify src ico order with srcsubject=ico` (trg likewise); surface method with
a `talairach` subject `ERROR: cannot use talairach with surface mapping`; both projections `ERROR:
cannot use absolute and fractional projection`; a projection without the surface method `ERROR: must
use surface regmethod with absolute or fractional projection`; the registration names default to
`--surfreg`; (out) `--xfm` and `--reg` together `ERROR: cannot --xfm and --reg`.

### 1.2 Usage and help

The usage is `USAGE: <program> ` then the option list; the help adds the purpose, four examples,
six notes and a BUGS paragraph (the texts are the official program's; compare them byte for byte
with `--help`).

## 2. The setup

Printed: `srclabel = `, `srcsubject = `, `trgsubject = `, `trglabel = `, `regmethod = ` (each `<name>`),
an empty line; for the surface method `srchemi = `, `trghemi = `, `trgsurface = `, `srcsurfreg = `
(or `srcsurfregfile = ` when given) and `trgsurfreg = ` (or `trgsurfregfile = `); `srcicoorder = <n>`
/ `trgicoorder = <n>` for an `ico` subject; `usehash = <0|1>`; with a mask `srcmask <file>, <format or
(null)> `, `srcmaskthresh <%g> <sign>`, `srcmaskframe <n>`; `Use ProjAbs  = <0|1>, <%g>`, `Use ProjFrac
= <0|1>, <%g>`, `DoPaint <0|1>`, with paint `PaintMax <%lf>`; an empty line.

`SUBJECTS_DIR` (from `--sd`, else the environment; none: `ERROR: SUBJECTS_DIR not defined in
environment`, status 1) and `FREESURFER_HOME` (none: `ERROR: FREESURFER_HOME not defined in
environment`, status 1) printed as `SUBJECTS_DIR    <dir>` and `FREESURFER_HOME <dir>`.

`Loading source label.`, the label read (unreadable: `ERROR reading <file>` on standard error, status
1). `--to-tkr` with a label not in tkregister RAS: `Converting label to TkReg RAS`, converted through
the template's header. (`--to-scanner`: §8, FS-1454.) `Found <n> points in source label.`; both
streams flushed.

Note: a target label made with a subject name needs `SUBJECTS_DIR` in the environment even when
`--sd` gives the folder (the label library's rule).

## 3. The surface mapping

`Starting surface-based mapping`.

1. **Source registration surface.** For a subject: `<SD>/<srcsubject>/surf/<srchemi>.<srcsurfreg>`
   (or the file given), `Reading source registration \n <file>` (the second line starts with a
   blank), unreadable `ERROR: could not read <file>` (standard error, status 1). Its white positions
   from `white` in its folder. The label's points without a vertex (vertex below 0, or the vertex
   count or more) are given one (§7.2, with the white positions). Unless painting, `Rescaling ... `,
   the surface scaled about the origin by `100 / r` (`float`; `r` the average radius as `float`:
   the mean distance of the vertices from their bounding box's centre), ` original radius = <r %g>`.
   For `ico`: `Reading icosahedron, order = <n>, radius = <100 %g>` and the icosahedron file
   `<FREESURFER_HOME>/lib/bem/ic<n>.tri` scaled to radius 100 (`   Reading icosahedron <file>`;
   unreadable: `ERROR: ReadIcoByOrder: failed reading icosahedron file` then `ERROR reading
   icosahedron`, status 1).
2. **Target surfaces.** For a subject: `<SD>/<trgsubject>/surf/<trghemi>.<trgsurface>` (`Reading
   target surface \n <file>`), then the registration (`Reading target registration \n <file>`):
   the file given, else `<SD>/<trgsubject>/surf/<trghemi>.<trgsurfreg>` for the same hemisphere,
   else `<SD>/<srcsubject>/surf/<trghemi>.<srchemi>.<srcsurfreg>`; unreadable as above; different
   vertex counts `ERROR: vertex mismatch between target surface and registration` (out), status 1;
   rescaled as the source. For `ico` the icosahedron is both.
3. **Hash tables** (with hashing): `Building target registration hash (res=<%g>).` and `Building
   source registration hash (res=<%g>).`: vertex tables of the current positions at the resolution.
4. `--projfrac`: `Reading thickness <SD>/<srcsubject>/surf/<srchemi>.thickness` read into the target
   surface's curvature (the *source* subject's thickness), `Done`.
5. `--src-invert`: `Inverting source label`, the label replaced by the source surface's vertices it
   does not hold.
6. **Forward mapping.** A target label with the target subject's name, of as many places as source
   points, its count the source's. For each source point in order: its vertex (beyond the source
   surface: five lines `ERROR: there is a vertex in the label that cannot be ` / `matched to the
   surface. This usually occurs when` / `the label and surface are from different subjects or ` /
   `hemispheres or the surface has been changed since` / `the label was created.` and `Label point
   <n>: vno = <v>, max = <count>`, status 1); the closest target registration vertex to it (the
   hash's closest-vertex search of the source vertex's current position; none found: `ERROR:
   trgvtxno = -1 < 0`, `srcvtxno = <v>, dmin = <%g>`, `srcxyz = <%g>, <%g>, <%g>`, status 1;
   without hashing the brute-force closest vertex); the new point: that vertex, the target
   surface's position plus the projection (`float`: `d * n` per component, `d` the absolute distance
   or the fraction times the vertex's curvature), the statistic. `INFO: found  <m> nlabel points`
   (two blanks).
7. **Reverse mapping** (unless `--norevmap` or paint): `Performing mapping from target back to the
   source label <target vertex count>`; for each unripped target vertex in order not yet in the
   target label (any of its points): the closest source registration vertex to its registration
   position (none found: `ERROR: srcvtxno = -1 < 0`, `trgvtxno = <v>, dmin = <%g>`, `trgregxyz =
   <%g>, <%g>, <%g>`, four lines `  This means that a vertex in the target surface could` / `  not
   be mapped to a vertex in the source surface` / `  because the xyz of the target is outside of
   the ` / `  range of the hash table.`, then the brute-force distance `dmin = <%g>`, status 1); when
   that vertex is in the source label (its first point), a point appended: the target vertex, its
   projected position, that point's statistic. `Number of reverse mapping hits = <k>`.
8. No source point had a vertex other than 0: `---------------------------------------------`,
   `WARNING: all source vertex numbers were zero.`, `Make sure that the source label is
   surface-based.`, the dashes again.
9. `Checking for and removing duplicates`: later points repeating an earlier point's vertex (or,
   without vertices, its position) flagged deleted (not written).
10. `--trg-invert`: `Inverting target label`, the target registration surface's other vertices.
11. Morphology on the target surface, in this order: `--ring n` (the label dilated n times, then its
    original points removed), `--dilate n`, `--erode n`, `--close n` (dilate then erode), `--open n`
    (erode then dilate).
12. `--outmask`/`--outstat`: `Creating output <file>`; a float volume of one voxel per target
    registration vertex, 1 at the label's vertices; with `--outstat` `Saving output statistic` and
    each point's statistic at its vertex (deleted points included); written (its status ignored).

### 3.5 Paint mode

The painted surface `<SD>/<srcsubject>/surf/<srchemi>.<name>` (`Painting onto <file>`; unreadable
`ERROR: could not read <file>` (out), status 1), with its hash table. Each source point's position:
the closest painted vertex and its distance (`--debug`: `<n %3d> <v %6d> (<x %5.2f>,<y>,<z>) <d %g>`);
farther than dmax: skipped; the smallest distance kept with its vertex; that vertex number used as a
source registration vertex. After the loop `dminmin = <%lf> at source vertex <v>`; `--dminmin`: an
`int` volume of one voxel per source registration vertex, 1 at that vertex, written (a failure:
status 1). See FS-1456 and FS-1457.

### 3.9 Sampling

`--sample <surface>` (after the mapping, before writing): the surface read (unreadable: FS-1458);
`sampling label onto surface <file>...`; every point's vertex unset, then assigned (§7.2, current
positions).

## 4. The volume mapping

`Starting volumetric mapping <n> points`; the target label as in §3.6. The matrix: `--xfm`: `Reading
in xmf file <file>` (no new line) and the transform file's first matrix (FS-1460 when it does not
read); `--reg`: `Reading reg file <file>`, the registration read (failure: `ERROR: reading
registration <file>` (out), status 1), `Inverting reg to make it Src2Trg`, the matrix inverted;
neither: each subject's Talairach transform made to work in tkregister RAS (the subject's
`mri/transforms/talairach.xfm` with its `mri/orig.mgz` header; a failure: its messages, status 1), the
target's inverted times the source's. `Src2TrgVolReg: -----------------` and the matrix (each element
`% 2.5f`, two blanks between, `;` after each row). `--xfm-invert`: `Inverting `, inverted, `Inverted
Src2TrgVolReg: -----------------` and the matrix. Each point: the matrix times `(x, y, z, 1)` in
`float` (the product's sums as `specs/freesurfer-core.md`'s matrix product), vertex and statistic
kept; the first five printed `<n %3d>  <x %6.4f> <y> <z>    <x'> <y'> <z'>`.

## 5. The direct annotation mapping

`Starting direct surface-based mapping`; the source registration surface (§3.1's name) and its
annotation (unreadable: `error: <program>: could not read annotation from <file>`, status 255); the
target registration (§3.2's name; `Reading target registration \n <file>`); `Building source
registration hash (res=<%g>).`; the target takes the source's colour table; each target vertex the
annotation of the closest source vertex to its current position (none: `trg vertex <v> could not be
mapped!`); `writing mapped annotation to <file>`, written (status ignored); status 0.

## 6. The stand-alone options

1. `--surf-label2mask label surf mask`: the label and surface read (either unreadable: status 1);
   the mask (§3.12) written; its write status. A vertex beyond the surface: FS-1460.
2. `--label-cortex surf aseg keep label [entowm]`: surface and segmentation read (status 1 when
   either does not read); the surface's metric properties; `keep` `%d` (FS-1455); with `entowm`:
   `Reading in entowm seg <file>` and the segmentation's entorhinal white matter fixed (level 3,
   values 2 and 41); the cortex label (§7.1) eroded 4 times, dilated 4 times, its largest connected
   piece of area 1 or more kept; written; the write's status. Fewer than four arguments: `ERROR: when
   using --label-cortex, the usage is:` and `  --label-cortex surf aseg KeepHipAmyg01 outlabel
   <entowm.mgz>` (out), status 1.
3. `--annot-fill-holes surf annot out`: `Found <n> segids` (the annotation volume's distinct values
   in increasing order); per value a label of its vertices (current positions) with its holes on the
   surface filled; an `int` volume (the annotation's colour table) of each filled label's value at
   its vertices, later values over earlier; written; the write's status.

## 7. Library behaviour this program needs

### 7.1 The cortex label (`--label-cortex`)

`FS_NUCACC_IS_MEDIAL_WALL` (`%d`, default 0). Prints ` Generating cortex label... RemoveHipAmgy=<keep>`,
` NucAccIsMedialWall=<n>`, ` mris->useRealRAS=<0|1>`. On a copy of the segmentation the last four
slices (by the bounding box's z extent, `start + extent - 4` to `start + extent - 1`) of each lateral
ventricle's box lose that ventricle's voxels. Every unripped vertex marked. For each unripped vertex
not already cortex, in order: `d = 0, 0.5, ..., 2` (`double`) along its normal, the point `p + d n`
(`double`) as a voxel (tkregister RAS, or scanner RAS for a surface in scanner coordinates; the
voxel coordinates `float`), the nearest voxel's label (`nint`); the label at `d = 0` is the base;
unmarked when the label is: a lateral ventricle, the third ventricle, a caudate, a pallidum, the
corpus callosum, a thalamus, the brain stem, a ventral DC, a hippocampus or amygdala unless `keep`,
an accumbens with `FS_NUCACC_IS_MEDIAL_WALL`, or white matter of another kind than the base's white
matter; a lesion label unmarks and records the vertex as a lesion. Then the vertex's voxel (rounded)
and the counts of left and right thalamus within 2 voxels (a 5^3 window): the larger side's lateral
ventricle within 2 voxels unmarks it. Then 21 samples straight up (`z + d`, `d = 0 ... 10`): putamen
in more than half and within 1.5 mm unmarks it. Still marked: no cortex label (left or right) within
5 voxels of the voxel (truncated) unmarks it. Then the marks inverted (non-cortex), dilated once,
eroded once; the connected non-cortex segments found (`<n> non-cortical segments detected`); a
negative minimum size becomes the largest segment's size (`only using segment with <n> vertices`);
each smaller segment (`erasing segment <k> (vno[0] = <v>)`) becomes cortex except its lesion
vertices; the marks inverted back; the label of the marked vertices in vertex order (current
positions, `stat`). The windows read voxels through the index tables (edge-clamped); a voxel's label
is `nint` of its value. FS-1451, FS-1452.

### 7.2 Points without a vertex

The surface's vertex spacing statistics of the chosen positions (which compute its metric
properties) always; then when a point's vertex is below 0 or at least the vertex count: `<n>
unassigned vertices in label - building spatial LUT...` and `assigning vertex numbers to label...`
(standard error), a vertex hash table of those positions at twice the largest spacing; each such
point (FS-1453) given the closest vertex in its hash bucket (`float` distance, from 10000), else of
the whole surface; duplicates flagged; `Couldn't assign <n> vertices.` for those left at -1.

## 8. Defects and switches

The default corrects; `reproduce` gives the official program's behaviour:

- **FS-1451**: no vertex left as cortex: the official program crashes (status 139); by default
  `error: MRIScortexLabelDECC: no vertex of the surface is cortex`, status 1.
- **FS-1452**: no cortex segment of area 1 mm2 or more after the erosion and dilation: crash; by
  default `error: MRIScortexLabelDECC: no cortex segment of area 1 or more`, status 1.
- **FS-1453**: a point whose vertex is exactly the vertex count is reported unassigned but left; the
  mapping then stops at it (§3.6's five lines, status 1); by default it is assigned.
- **FS-1454**: `--to-scanner` never converts; by default `Converting label to scanner RAS` and the
  conversion for a label not already in scanner RAS.
- **FS-1455**: `--label-cortex`'s `keep` that is not a number: an unset value; by default `ERROR:
  --label-cortex: KeepHipAmyg01 '<w>' is not a number`, status 1 (`reproduce` 0).
- **FS-1456**: paint mode keeps the source's point count (skipped points leave empty places: one
  point at vertex -1, 0, 0, 0 is written) and gives the k-th painted point the k-th source point's
  statistic; by default only the painted points, each with its own statistic.
- **FS-1457**: paint mode with a painted vertex beyond the source registration surface (or -1):
  memory outside the surface; by default an error, status 1 (`reproduce` 139).
- **FS-1458**: `--sample`'s unreadable surface prints `error: <file>: could not load sampling surface
  (null) ` (observed), status 255; by default `error: mri_label2label: could not load sampling
  surface <file>`.
- **FS-1459**: an unwritten target label: `ERROR: writing label file`, `mri_label2label: Done`,
  status 0; by default status 1 after the error line.
- **FS-1460**: a missing transform, mask or label the next step needs: crash; by default an error,
  status 1.

## 9. The output

`Writing label file <file> <points>` (the count before duplicates are dropped), the label written
(points not flagged deleted; header `#!ascii label  , from subject <subject> vox2ras=<space>`;
space `TkReg`, or `scanner` with `--scanner`); `mri_label2label: Done` and an empty line; status 0.

## 10. Observed (the official program)

- recon-all's 888 calls on the 12 recorded heads (72 `fsaverage` labels and 2 cortex labels per
  head): every label the recorded one.
- FreeSurfer's step times on this machine (one thread): about 5 s per `fsaverage` label, 10 to 11 s
  per cortex label (observed).

## 11. Validation plan

- The 888 recorded calls (`oracles/freesurfer-8.2.0/runs/`): every label equal to the recorded one
  (the replay tool, both modes).
- Black-box cases against the official program (one thread, the oracle-output cache): two
  tessellated balls as subjects (`sd/src`, `sd/trg`, `SUBJECTS_DIR=sd`), labels with vertices, without
  vertices, with one at the vertex count, far away, in scanner RAS; every option of §1 the program
  runs (each projection, inversion, morphology, masks, `--scanner`, cross-hemisphere names, given
  registration files, paint with and without `--dminmin` and `--debug`, the three volume matrices,
  `--to-tkr`, `--to-scanner`, `--sample` with a good and a missing surface, `--label-cortex` with
  keep 1 and 0 on a segmentation with ventricle, putamen, thalamus and lesion, `--surf-label2mask`)
  and the errors of §1 and §1.1; compare exit status, both streams (`FREESURFER_HOME`'s line masked)
  and each output's bytes.
- Golden cases on every platform (the same cases; inputs with integer arithmetic).
- Speed at 1, 4 and 8 threads against the official program on recorded calls; memory against the
  official program's peak.
