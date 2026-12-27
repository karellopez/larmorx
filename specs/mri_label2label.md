# `mri_label2label` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.4-29: the command line, the surface and volume mappings, the
direct annotation mapping, the four stand-alone options, path files, source masks, what it prints
and writes, the exit statuses, the defects with their switches, the validation plan). Written by
the replica's author (track C, relays 66 and 67) as the spec writer: behaviour, maths, conventions and messages, for the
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
| `--usepathfiles` | | the source label read from a tksurfer path file and the target written as one (§2, §7.3, §9) |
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
| `--srcmask` | file, `%f` threshold[, format] | the source mask (§3.4a); the format taken when the next argument does not start with `--` |
| `--srcmasksign` | `abs`, `pos` or `neg` | another word: `ERROR: srcmasksign = <w>, must be either abs, pos, or neg` (standard output), status 1 |
| `--srcmaskframe` | `%d` | |
| `--Gdiag_no` | `atoi` | the diagnostic vertex; prints `Gdiag_no set to <n>` |
| `--surf-label2mask` | label, surface, mask | stand-alone (§6.1); exactly three arguments must remain, else `--surf-label2mask label surf mask` (standard output), status 1 |
| `--label-cortex` | surface, aseg, keep, label[, entowm] | stand-alone (§6.2); fewer than four: two lines (§6.2), status 1 |
| `--baryfill` | surface, label, delta, label | stand-alone (§6.4) |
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
environment`, status 1) printed as `SUBJECTS_DIR    <dir>` and `FREESURFER_HOME <dir>`. By default larmorx
needs `FREESURFER_HOME` only for an icosahedron (FS-2023, `specs/mergeseg.md` §2).

`Loading source label.`, the label read (unreadable: the label reader's lines, for a file that does not open `No such file or
directory`, `error: Invalid argument` and `error: <program>: could not open label file <file>`, then `ERROR reading <file>`, on
standard error, status 1). With `--usepathfiles` instead of that line: `INFO: Attempting to read a path file.`; the file must be a path
file (§7.3; else `ERROR: <file> is not a path file`, standard error, status 1) and read (else its
messages and `ERROR reading <file>`, standard error, status 1); `WARNING: Multiple paths read, only
using first one.` for more than one path (FS-1499); the label is the first path's points (positions
and vertex numbers, statistic 0, tkregister RAS, no subject); no conversion (`--to-tkr` and
`--to-scanner` are skipped). `--to-tkr` with a label not in tkregister RAS: `Converting label to TkReg RAS`, converted through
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
   the surface scaled by `100 / r` around the middle of its bounding box, which stays where it is (`specs/freesurfer-surfio.md` §16's
   anisotropic scale with one factor; `float`; `r` the average radius as `float`:
   the mean distance of the vertices from their bounding box's centre), ` original radius = <r %g>`.
   For `ico`: `Reading icosahedron, order = <n>, radius = <100 %g>` and the icosahedron file
   `<FREESURFER_HOME>/lib/bem/ic<n>.tri` scaled to radius 100 (`   Reading icosahedron <file>`;
   unreadable: the reader's line and `ERROR: ReadIcoByOrder: failed reading icosahedron file` on standard error, `ERROR reading
   icosahedron` on standard output, status 1).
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
4a. **Source mask** (`--srcmask <file> <thresh> [<format>]`): `INFO: masking label`; the mask
   values loaded with the source registration surface as the template (§7.4; a failure: status 1);
   the label masked (§7.5; a failure: status 1); `Found <n> points in source label after masking.`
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
   (two blanks; `<m>` the points made, in paint mode those painted).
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
   `WARNING: all source vertex numbers were zero.`, the line `Make sure that the source label is surface-based.`, the
   dashes again.
9. `Checking for and removing duplicates`: later points repeating an earlier point's vertex (or,
   without vertices, its position) flagged deleted (not written).
10. `--trg-invert`: `Inverting target label`, the target registration surface's other vertices.
11. Morphology on the target surface, in this order: `--ring n` (the label dilated n times, then its
    original points removed), `--dilate n`, `--erode n`, `--close n` (dilate then erode), `--open n`
    (erode then dilate). A count of 0 does nothing; one below 0 is called too and prints the operation's error (`LabelDilate:
    num_times < 1`, `LabelErode: num_times < 1`), the label as it was, and the program goes on.
12. `--outmask`/`--outstat`: `Creating output <file>`; a float volume of one voxel per target
    registration vertex, 1 at the label's vertices; with `--outstat` `Saving output statistic` and
    each point's statistic at its vertex (deleted points included); written (its status ignored).

### 3.5 Paint mode

The painted surface `<SD>/<srcsubject>/surf/<srchemi>.<name>` (`Painting onto <file>`; unreadable
`ERROR: could not read <file>` (out), status 1), with its hash table. Each source point's position:
the closest painted vertex and its distance (`--debug`: `<n %3d> <v %6d> (<x %5.2f>,<y>,<z>) <d %g>`);
farther than dmax: skipped; the smallest distance kept with its vertex (from 10^11 at vertex 0: `dminmin = 99999997952.000000 at source vertex 0` when nothing is
painted); that vertex number used as a source registration vertex. After the loop, and after §3.6's `INFO: found` line, `dminmin = <%lf> at
source vertex <v>`; `--dminmin`: an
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

§1.1's checks and §2 come first: `--srclabel` and `--trglabel` must be given too, and the source label is read, though neither is
used. `Starting direct surface-based mapping`; the source registration surface (§3.1's name; no line says that it is read) and its
annotation (a name with or without a folder, and `.annot` or not: `specs/freesurfer-surfio.md`'s annotation reader looks for `label/<hemi>.<name>.annot`
beside the surface's folder; unreadable: `error: <program>: could not read annotation from <file>`, status 255); the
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
   values 2 and 41); the cortex label (§7.1) eroded 4 times, dilated 4 times (`specs/freesurfer-surfio.md` §128.3), then of its connected
   pieces of area 1 mm2 or more all taken away but the one with the most vertices (the first of equals; a piece below 1 mm2 is not
   looked at and stays); written; the write's status. Fewer than four arguments: `ERROR: when
   using --label-cortex, the usage is:` and `  --label-cortex surf aseg KeepHipAmyg01 outlabel
   <entowm.mgz>` (out), status 1.
3. `--annot-fill-holes surf annot out`: the surface read, then the annotation as a volume by its name as given (FreeSurfer's volume
   reader on an annotation file, `specs/freesurfer-io.md` §119: its lines `colortable with <n> entries read ...` and `ReadAnnotAsMRISeg():
   nhits = <n>`; a name that is only in the subject's `label` folder is not found: `ERROR: could not read <file>` on standard
   output, status 1); `Found <n> segids` (the annotation volume's distinct values
   in increasing order); per value a label of its vertices (current positions) with its holes on the
   surface filled (`LabelRemoveHolesSurf`, `specs/freesurfer-surfio.md` §132.7, which prints the cluster table of the label's inversion:
   its dashes, rows, counts and `n = <k> <count>` for every value; the rows show the clusters' numbers after they are sorted); an `int` volume (the annotation's colour table) of each filled label's value at
   its vertices, later values over earlier; written; the write's status. (A GIFTI file or an MGH volume of labels works as well; without a colour table `error: CTABdeepCopy: ct was NULL`, status 0; an annotation of fewer vertices than the surface: a crash, of more: its first ones, FS-2432.)
4. `--baryfill surf label delta out`: the surface (unreadable: status 1) and the label (unreadable:
   status 1) read; `delta` read with `%lf` (FS-1501); `delta = <%lf>`; the filled label (§7.6;
   a point beyond the surface: FS-1460; a point at a negative vertex: FS-1502); `writing to <out>`;
   written (its status ignored); status 0.

## 7. Library behaviour this program needs

### 7.1 The cortex label (`--label-cortex`)

(Checked: `validation/investigations/freesurfer-label-cortex-spec-check/`.)
`FS_NUCACC_IS_MEDIAL_WALL` (`%d`, default 0). Prints ` Generating cortex label... RemoveHipAmgy=<keep>`,
` NucAccIsMedialWall=<n>`, ` mris->useRealRAS=<0|1>`. On a copy of the segmentation the last four
slices (by the bounding box's z extent, `start + extent - 4` to `start + extent - 1`) of each lateral
ventricle's box (4, then 43; the value without its fraction) lose that ventricle's voxels: a ventricle of four slices or fewer is gone. Every unripped vertex marked. For each unripped vertex
not already cortex, in order: `d = 0, 0.5, ..., 2` (`double`) along its normal, the point `p + d n`
(`double`) as a voxel by the **segmentation's** own tkregister matrix (its scanner matrix for a surface in scanner coordinates; the
voxel coordinates `float`), the nearest voxel's label (`nint`; 0 when the place rounded is outside the volume); the label at `d = 0` is the base;
unmarked when the label is: a lateral ventricle (4, 43) or its inferior horn (5, 44), the third ventricle (14), a caudate (11, 50), a pallidum (13,
52), the corpus callosum (251 to 255), a thalamus (10, 49), the brain stem (16), a ventral DC (28, 60), a hippocampus or amygdala (17, 53, 18, 54) unless
`keep`, an accumbens (26, 58) with `FS_NUCACC_IS_MEDIAL_WALL`, or white matter of another kind than the base's white
matter (both of 2, 41, 186, 187, 7, 46, 28, 60, 251 to 255 and not the same number); a lesion label (25, 57; hypointensities, 77, are none) unmarks and
records the vertex as a lesion.

**The vertex's own voxel** is another map: the vertex from tkregister RAS to scanner RAS by the **surface's** volume geometry when it is
valid (else by the segmentation's), then to the segmentation's voxels by its scanner matrix (as `specs/freesurfer-surfio.md` §126.2). The two agree when
the surface's geometry is the segmentation's, as in recon-all, and are apart by the difference of the two centres (and axes) otherwise: a
surface of centre (1, 2, 3) on a volume of centre (0, 0, 0) has its windows 3 mm above, 2 in front and 1 to the right of the vertex, whatever the normal.

Then that voxel (`nint`) and the counts `l` of 10 and `r` of 49 within 2 voxels of it on every axis (a 5^3 window): when `l` is above 0 and
not below `r`, a 4 in the same window unmarks the vertex; else when `r` is above 0 and not below `l`, a 43 does (an inferior horn does not
count here). Then 21 samples straight up (`z + d`, `d = 0, 0.5, ..., 10`, by the samples' map): putamen (12, 51)
in more than half of them and in one with `d` below 1.5 unmarks it. Still marked: no cortex label (3 or 42) within
5 voxels of the vertex's own voxel (its coordinates without their fractions, not rounded) unmarks it. Then the marks inverted (non-cortex), dilated once,
eroded once; the connected non-cortex segments found (each from its lowest vertex, in that order) (`<n> non-cortical segments detected`); a
negative minimum size becomes the largest segment's size (`only using segment with <n> vertices`);
each smaller segment (`erasing segment <k> (vno[0] = <v>)`) becomes cortex except its lesion
vertices; the marks inverted back; the label of the marked vertices in vertex order (current
positions, `stat`). The windows read voxels through the index tables: a place outside the volume counts as the nearest voxel of its edge (once for every
place, so an edge voxel may count many times), up to 500 voxels away; farther away is memory. A voxel's label
is `nint` of its value. FS-1451, FS-1452. (A volume of no voxels, an MGH header of zeros, is one without cortex: FS-1451, after `LabelErode: NULL label` and `LabelDilate: NULL label`; a file of one line of text: FS-167's memory **(observed)**.)

### 7.2 Points without a vertex

The surface's vertex spacing statistics of the chosen positions (which compute its metric
properties) always; then when a point's vertex is below 0 or at least the vertex count: `<n>
unassigned vertices in label - building spatial LUT...` and `assigning vertex numbers to label...`
(standard error), a vertex hash table of those positions at twice the largest spacing; each such
point (FS-1453) given the closest vertex in its hash bucket (`float` distance, from 10000), else of
the whole surface; duplicates flagged; `Couldn't assign <n> vertices.` for those left at -1.

### 7.3 Path files

A path file is text read line by line (C's `getline`: a line with its newline; at the end of the
file nothing is read and the line buffer keeps the previous line). Every read that meets the end prints `error: Couldn't read file`, so a
good file prints it once, when the read looks for more; the message ends with a newline of its own, which stands before FS-01's byte. **The check:** the file opens and
a line starting with `#` and containing `Path` comes before its end (each read that finds the end:
`error: Couldn't read file` on standard error). **The read**, line by line (the line number counts
every line read, the failed read at the end included): a line starting with `#` is skipped; a line
read at the end of the file (no newline) is skipped; `VERSION` first: `VERSION %d` (does not read:
`Error reading file <f>` / `     line number <n>` / `     couldn't read version number`; not 1 or 2:
`Error reading file <f>` / `     wrong version <v>`); `BEGINPATH` first: the next line must start
with `NUMVERTICES` or `NUMPOINTS` (else `... expected NUMVERTICES`) and give `NUMVERTICES %d` or
`NUMPOINTS %d` without reaching the end of the file (else `... couldn't read NUMPOINTS number`); a
negative count (FS-1492); then that many lines, `%f %f %f` (version 1, vertex -1) or `%f %f %f %d`
(version 2), none of them reaching the end of the file (FS-1491); then a line starting with
`ENDPATH` (else `... expected ENDPATH`); any other line, an empty one included: `... no expected
keyword found`. Each error is an `error:` message (`errno`'s text first when set) and the read
fails. A path before any `VERSION` line: FS-1493. **The write:** `# Path file`, `VERSION 2`, and per
path `BEGINPATH`, `NUMPOINTS <n>`, one line `%f %f %f %d` per point (position, vertex), `ENDPATH`; a
file that does not open: `error: Couldn't open <f>` (`errno`'s text first).

### 7.4 Surface values as a mask

`Loading surface source data <file> as <format>` (`(null)` without one: FS-1495). By the format:
`curv`: the curvature file `<SD>/<subject>/surf/<hemi>.<file>` (the template surface's subject name
and hemisphere, `lh` or `rh`; FreeSurfer has neither the folder nor the subject's name here: `(null)//surf/<hemi>.<file>`, FS-1496), `Reading curvature file <name>`, read into the
surface (else `ERROR: reading curvature`); `paint` or `w`: the surface's values file read (a volume
of one value per vertex, a curvature file or a w file; FS-1497); any other: a volume read in that
format (`string_to_type`'s names; unknown: `ERROR: typestring <t> unrecognized`; unreadable: its
messages and `ERROR: could not read <file> as type <n>`), reshaped to one row when it has more than
one row or slice (`Reshaping <rows x slices>`), whose columns must be the vertex count (else `ERROR:
dimension inconsistency in source data`, `       Number of surface vertices = <n>`, `       Number
of value vertices = <m>`). Then `Done Loading <file>`. The values: one `float` per vertex and
frame. Every message here on standard output.

### 7.5 The label masked

A frame at or beyond the mask's frames: `ERROR:  MaskSurfLabel: specified frame <f> is greater than
the number of frame <n>`; every point's vertex 0: `ERROR: MaskSurfLabel: all label vertices are 0,
proably` and `       not a label created from a surface`; then, in order, each point's vertex beyond
the mask's columns stops it (`ERROR: MaskSurfLabel: label vertex <k> has vno <v> which is larger than
the number of vertices <n> in mask`); its value at that vertex and frame (a negative vertex gives
0), made absolute for `abs`, negated for `neg`; kept when not below the threshold (FS-1498). No point
kept: `WARNING: MaskSurfLabel: no overlap between label and mask`. Each case a failure (standard
output). The masked label needs `SUBJECTS_DIR` in the environment (a label with a subject name).

### 7.6 The barycentric fill

The label's vertex mask (§3.12's construction; a vertex beyond the surface: the mask fails). The
weights: `l1` from 0 in steps of 0.1 (`double` sums) while `l1 <= 1`, inside it `l2` the same, the
pairs with `l1 + l2 <= 1` kept, in that order (FS-1500); `l3 = 1 - (l1 + l2)`. Every face, in order,
with a corner whose mask value is at least 0.5 gives one point per pair: `l1 v1 + l2 v2 + l3 v3`
(each product and sum in `double` of the corners' current `float` positions, in that order), stored
as `float`, vertex -1, statistic 0. The label (the source label's subject name: `SUBJECTS_DIR` must be
set) holds exactly those points.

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
  point at vertex -1, 0, 0, 0 is written; with `--outmask`, after the mask is written, and with `--trg-invert` they make FreeSurfer abort: status 134, `double free or corruption (out)`; not with `--outstat`) and gives the k-th painted point the k-th source point's
  statistic; by default only the painted points, each with its own statistic.
- **FS-1457**: paint mode with a painted vertex beyond the source registration surface (or -1):
  memory outside the surface; by default an error, status 1 (`reproduce` 139).
- **FS-1458**: `--sample`'s unreadable surface prints `error: <file>: could not load sampling surface
  (null) ` (observed), status 255; by default `error: mri_label2label: could not load sampling
  surface <file>`.
- **FS-1459**: an unwritten target label: `ERROR: writing label file`, `mri_label2label: Done`,
  status 0; by default status 1 after the error line.
- **FS-1460**: a missing transform, mask or label the next step needs: crash; by default an error,
  status 1 (also `--baryfill` with a label point beyond the surface).
- **FS-1491**: a path's point line that does not read (or reaches the end of the file): the official
  program aborts (standard error `free(): double free detected in tcache 2`, status 134, standard
  output's buffer lost) before its message; by default the message (`... couldn't read three floats`
  or `... couldn't read three floats and an int`) and `ERROR reading <f>`, status 1.
- **FS-1492**: a negative point count: `Error creating path of` / `     size <n>` / `     line number
  <garbage>` / `     couldn't read NUMPOINTS number` (the line number varies from run to run; observed
  -1455653558, 1535262026); larmorx prints the line number in both modes.
- **FS-1493**: a path before any `VERSION` line is read with a version never set (observed: no point
  line read; the points' positions vary from run to run, so the mapping fails or succeeds); by
  default `... no VERSION line before the path`, status 1; `reproduce` gives the points vertex -1 and
  positions that are not numbers.
- **FS-1494**: an empty path file: the check reads a line buffer never written (taken as empty: not a
  path file); a folder: read forever (`error: Is a directory` and `error: Couldn't read file` each
  time); larmorx stops a folder with `ERROR: <f> cannot be read (FreeSurfer reads it forever)`,
  status 1, in both modes.
- **FS-1495**: `--srcmask` without a format: crash (status 139); by default the format the file's
  name says.
- **FS-1496**: the `curv` format looks under `(null)//surf/`, the subject's name empty too, with a relative and with an absolute subjects'
  folder; by default under `SUBJECTS_DIR` and the source subject.
- **FS-1497**: a `paint`/`w` file that does not read: the vertices' values as they were (0); by
  default `ERROR: could not read <file>`, status 1.
- **FS-1498**: a kept point takes the position and statistic of the source point at the kept count
  (its own vertex); by default its own.
- **FS-1499**: the multiple-paths warning for one path too; no path: crash (status 139); by default
  the warning only for more than one, and `ERROR: <f> holds no path`, status 1.
- **FS-1500**: `--baryfill`'s step is always 0.1; by default `delta` (a step not above 0: `ERROR:
  LabelBaryFill: a step of <d> never ends`, status 1; FreeSurfer, whose step is 0.1 whatever is given, ends well, and so does `reproduce`).
- **FS-1501**: `--baryfill` with a delta that does not read prints a value never set; by default
  `ERROR: --baryfill: delta '<w>' is not a number`, status 1; `reproduce` prints `delta = 0.000000`.
- **FS-1502**: `--baryfill` with a label point at a negative vertex: the official program writes before
  its mask's memory and aborts when the mask is freed (standard error `double free or corruption
  (out)`, status 134, standard output lost; observed on a 1,898- and a 130,000-vertex surface); by
  default the point is left out of the mask.

## 9. The output

`Writing label file <file> <points>` (the count before duplicates are dropped), the label written
(points not flagged deleted; header `#!ascii label  , from subject <subject> vox2ras=<space>`;
space `TkReg`, or `scanner` with `--scanner`; a name without `/` goes to
`$SUBJECTS_DIR/<target subject>/label/`); `mri_label2label: Done` and an empty line; status 0.
With `--usepathfiles`: `Writing path file <file> ` (a blank before the newline), the target label's
points (deleted ones included) as one path (§7.3; not written: `ERROR writing <file>` on standard
error, status 1); no `--sample`; `mri_label2label: Done`, an empty line, status 0.

## 10. Observed (the official program)

- recon-all's 888 calls on the 12 recorded heads (72 `fsaverage` labels and 2 cortex labels per
  head): every label the recorded one.
- The 93 black-box cases of §11 and seven real-head cases (`ds000005-sub-01-classic`: a mask of
  `lh.w-g.pct.mgh`, of `lh.thickness` as `paint` with `pos`, the icosahedron of order 7, `--direct` of
  `lh.aparc.annot` onto `fsaverage`, `--baryfill` of `lh.BA1_exvivo.label` and of a label with a
  vertex -1 point, a path file of that label): the official program's exit status, streams and files.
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
  keep 1 and 0 on a segmentation with ventricle, putamen, thalamus and lesion, `--surf-label2mask`
  (also of a volume label), path files of both versions with one and two paths, onto both mappings,
  and each failure of §7.3, masks (an MGH volume of two frames with each sign and frame, one of two
  rows, a w file, a curvature, a missing w file, no format, a wrong frame, a wrong size, no overlap,
  an unknown format, an all-zero label, a vertex beyond the mask), `--baryfill` (delta 0.1, 0.25, a
  word, 0, a label beyond the surface, a volume label, missing inputs), `--direct` (same and other
  hemisphere, a missing annotation), `--annot-fill-holes`, the icosahedron as source and target
  (`FREESURFER_HOME` a folder holding an octahedron as `lib/bem/ic0.tri`; with and without the hash)
  and the errors of §1 and §1.1; compare exit status, both streams (`FREESURFER_HOME`'s line masked)
  and each output's bytes.
- Golden cases on every platform (the same cases; inputs with integer arithmetic).
- Speed at 1, 4 and 8 threads against the official program on recorded calls; memory against the
  official program's peak.
