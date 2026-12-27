# `mri_fill` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue items 3.2-34 to 3.2-37: the command line,
the cutting planes, the seeds, both fills, `-atlas`'s ventricles, `-topofix`, `-auto-man`, what it prints and writes, every
message, the exit statuses, the defects with their switches, and the validation plan, §8). Written
by the replica's author (track D, relays 58 and 59; §4.5 and §6: track E, relay 49, each checked by a model of the text: FreeSurfer's files and lines, bit for bit) as the spec writer: behaviour, maths,
conventions and messages, for the clean room (`larmorx-fs-volumes`), which works from this file,
the library modules' specs (`specs/freesurfer-volume.md`: `MRIbinarize`, `MRIreplaceValues`,
`MRIcopyLabel`, `MRImask`, `MRIdilate`, `MRIsetLabelValues`, `MRIlabelInVolume`,
`MRIextractPlane`, `MRIfillFG`, `MRIfillPlane`, `MRItotalVoxelsOn`, `MRIfindNearestNonzeroLocation`,
`MRIchangeType`, the Talairach resamplings and conversions `MRItoTalairachEx`,
`MRItoTalairachExInterp`, `MRIfromTalairachEx`, `MRIvoxelToTalairachEx`, `MRItalairachToVoxelEx`,
`ModifyTalairachCRAS`, the transforms' changes `LTAchangeType`,
`LTAvoxelTransformToCoronalRasTransform`, `MRIdiff2Vect`, `MRIapplyDiffVect`; `specs/freesurfer-
filter.md`: the distance transform, the Voronoi diagram, the largest 18-connected component and the
hole removal, `MRIsegment`; `specs/freesurfer-io.md`: reading and writing volumes, transforms, colour
tables, control points, the command lines recorded in a file; `specs/freesurfer-core.md`: the
version options, the help's rendering, error messages; `specs/freesurfer-mri.md`: voxels and
geometry, the world/voxel conversions, the bounding box), `specs/mri_pretess.md` (the edge and
corner removals `-topofix` reuses, §6) and black-box runs of the official program only.

Conventions: those of `specs/mri_pretess.md` (C's formats; an **error** is FreeSurfer's error
message on standard error; `ErrorExit(code)` that message and the end with `code`'s status:
`ERROR_NOFILE` 255, `ERROR_BADPARM` 252, `ERROR_BADFILE` 251; standard output is a file's or pipe's
buffer of 4,096 bytes, flushed by every error message **and by every matrix printed** (each
Talairach resampling prints its matrix on standard error and then flushes standard output), so a
crash loses what was printed since the last flush; standard error is not buffered). The volumes
the program works on are byte volumes: "the voxel" means its byte at frame 0 through the rows (a
column past a row's end is the next row's byte: §7, FS-1291); values written are stored as bytes
(the low byte of an integer). Coordinates `(x, y, z)` = (column, row, slice); in a conformed
volume x runs from the right to the left, y from the top down, z from the back to the front.
`WM_MIN_VAL` is 5; the edit values `WM_EDITED_ON_VAL` 255 and `WM_EDITED_OFF_VAL` 1; the fill
labels 200, 210, 220, 230, 240; the default fill values 255 (left) and 127 (right).

## 1. The command line

`mri_fill [options] <input> <output>`.

1. The `--all-info` report of the whole command line is made first (it is the command line recorded
   in the output). The version options (`specs/freesurfer-core.md` §13: `--version` prints
   `mri_fill freesurfer 8.2.0`, `--all-info` its report, each on standard output); when they were
   the only arguments, status 0.
2. The options, while the next argument starts with `-`, compared without case:
   - `--help`, `--usage`, `-?`, and any option starting with `h` or `u` (after the dash, without
     case) that no name below takes: the help (§1.1), **status 0**.
   - `--version` (never reached: the version options take it first): `fill version 8.2.0` on
     standard error, status 0.
   - `-rval <n>`, `-lval <n>`: the right's and the left's fill value (`atoi`); `using <n> as fill val
     for right hemisphere.` / `left` on standard error.
   - `-findrhv`, `-findlhv`: the seed of the right (left) hemisphere is the first voxel (x
     outermost, then y, then z) whose 26 neighbours (through the index tables) are all above
     `WM_MIN_VAL`: `seed point found at (<x>, <y>, <z>)` on standard output; none: the error `could
     not find rh seed point` (`ERROR_BADPARM`; `rh` for either). One search is made: the right's when both are given. **Only `-fillonly` uses the seed**; the search and its failure happen without it too. Messages, on standard error: `finding any rh seed point that has all
     27 nbrs on` (`lh`).
   - `-debug_voxel <x> <y> <z>`: `debugging voxel (<x>,  <y>,  <z>)` on standard output (nothing
     else).
   - `-fillven <n>`: `filling ventricles` or `not filling ventricles` (n = 0) on standard output;
     nothing else.
   - `-lh <x> <y> <z>`, `-rh <x> <y> <z>`: the hemisphere's seed in Talairach millimetres (`atof`):
     `using Talairach position (<%2.1f>, ...) as lh seed` (`rh`).
   - `-lhv <c> <r> <s>`, `-rhv <c> <r> <s>`: the seed as a voxel (`atoi`): `using Volume position
     (<c>, <r>, <s>) as lh seed`.
   - `-segmentation <file>`: `using segmentation <file>...` on standard error.
   - `-lhonly`, `-rhonly`: `assuming only lh is present` (`rh`) on standard error.
   - `-fillonly`: `only filling volume...` on standard output.
   - `-topofix <norm>`: `fixing the topology of the volume...` on standard output.
   - `-ccmask`: toggles the pons' mask by the callosum (on by default): `[not ]using corpus callosum
     to mask possible location of pons.` on standard error.
   - `-atlas <atlas> <subject>`: `using atlas <atlas> for auto filling...` on standard error.
   - `-xform <transform>`: the transform must exist (`ERROR: cound not stat xform:<name>.  Does it
     exist?` with an empty line after it, `ERROR_BADPARM`) and read (`LTAreadEx`: `ERROR: cound not
     load lta from <name>.`, `ERROR_BADPARM`; `No such file or directory` stands before it, though the file exists **(observed)**); then `INFO: Using <name> and its offset for
     Talairach volume ...` on standard error. A second `-xform` replaces the first.
   - `-PV <c> <r> <s>`, `-CV <c> <r> <s>`: the pons' and the callosum's seed as a voxel (`atof`):
     `using voxel position (<%2.0f>, ...) as pons seed point` (`corpus callosum seed point`).
   - `-ctab <file>`: the colour table embedded in the output (§5); one that does not read (its
     reader's messages) ends with status 1.
   - `-auto-man <auto> <manual> <edits>`: both volumes read (one that does not read: status 1), `Using
     auto-man <auto> <manual> <edits>` on standard output (with two names as the last arguments it goes on with `(null)` for the third **(observed)**; FS-1292), the voxels where they differ (above
     `FLT_MIN`) listed (`MRIdiff2Vect`), `ndiff <n>`; the edits are applied to the output (§5).
   - `-no-auto-man`: the edits are not applied (but listed and reported).
   - `-pointset <in> <out> <points...>`: alone: fewer than two names after it: `-pointset invol
     outvol ps1 <ps2 ...>` on standard output, status 1; else `Reading input <in>` (not read:
     status 1), for each points file `Reading control point file <f>` (not read: status 1) and the
     points' line segments filled with 0 (`MRIfillPoints`), `Writing output <out>`, and the program
     ends with the write's status.
   - Otherwise by the option's first letter (without case): `P <x> <y> <z>` and `C <x> <y> <z>`: the
     pons' and the callosum's seed in Talairach millimetres (`using Talairach position (<%2.0f>,
     ...) as pons seed point` / `corpus callosum seed point`); `T <n>`: the hole filling's neighbour
     threshold (default 1; not an integer: `fill: could not scan threshold from '<s>'` on standard
     error without a new line, status 1); `L <file>`, `A <file>`: the cutting planes' log files
     (opened for writing at once: not opened: the error `mri_fill: could not open cutting plane log
     file <file>`, `ERROR_BADPARM`; `logging cutting plane coordinates to <file>...` on standard
     error; `-A`'s file starts with the three lines `# This file contains the column, row, slice
     (CRS) and talirach XYZ (TAL)`, `# of the cutting planes for the corpus callosum (CC) and pons`,
     `# as generated by mri_fill. `); `F <n>`: the cutting planes' value (§3.6: the program then
     writes `planes.mgz` and ends); `D`: the planes' statistics appended to `cc.log` and `pons.log`
     in the working folder (§3.3); anything else: `unknown option <arg>` on standard error, status 1.
3. Fewer than two arguments left: the help, status 0. More are ignored.

### 1.1 The help

FreeSurfer's help text of `mri_fill` (its XML rendered as `specs/freesurfer-argparse.md` §7), on
standard output.

## 2. The inputs and the Talairach volume

1. `reading input volume... <input>` on standard output (no new line); the volume read (not read:
   the error `mri_fill: could not read <input>`, `ERROR_NOFILE`); the command line recorded in it;
   not bytes: changed to bytes (`MRIchangeType` without scaling, low 0, high 0.999).
2. `-findrhv`/`-findlhv` (§1). `-fillonly`: the right hemisphere's fill (§4.2) of the input from
   the `-rhv` seed (or `-findrhv`'s; else the left's from `-lhv` or `-findlhv`'s, or voxel (0, 0, 0))
   with its fill value, written to the output, status 0.
3. The fill labels of the input, **the five values 200, 210, 220, 230 and 240 exactly** (215 stays **(observed)**), are saved and erased (set to 0).
4. `done.` and `searching for cutting planes...` (no new line) on standard error.
5. The Talairach header: the input's header, whose centre is changed:
   - with `-xform`: a transform that is RAS to RAS is left as it is, another is made so (`LTAchangeType` when both its geometries are
     valid, else `LTAvoxelTransformToCoronalRasTransform`), then `ModifyTalairachCRAS`;
   - else a transform is made: the identity, or, when the input carries a linear transform (**any** volume whose file names one that can be read: a COR
     folder's, an MGH or MGZ file's talairach transform), that matrix (`talairach transform` and the matrix on standard error) with the
     destination's centre at average 305's (-0.095, -16.51, 9.75) (`INFO: Modifying talairach
     volume c_(r,a,s) based on average_305`; with `NO_AVERAGE305` set: `INFO: tal dst c_(r,a,s) not
     modified` and the input's centre); without one: `INFO: volume does not have linear_transform
     set nor lta is given by option.-xform.`, `INFO: use identity matrix as the talairach
     transform.`, `INFO: use src volume parameters for the talairach volume.` on standard output,
     the input's own centre.
6. The Talairach volume: the input resampled into the header (`MRItoTalairachEx`) and binarized at
   54 (0, else 110).
7. With `-segmentation`: `reading segmented volume <file>` on standard output; not read: the error
   `mri_fill: could not read segmentation from <file>` (`ERROR_NOFILE`). When it holds the label
   253 (`CC_Central`): `removing CC from segmentation` and each corpus callosum label (251 to 255)
   becomes left (2) or right (41) cerebral white matter, whichever is nearer by the two labels'
   signed distance maps (`specs/freesurfer-filter.md` §6, both sides, out to 100 **voxels**; every value then multiplied by the volume's x voxel size in `float`, and **compared after that**: two distances one last bit apart can
   become equal, for voxels of 2.5 mm one such pair in nine; a tie: right).

## 3. The cutting planes

### 3.1 The cutting plane search (`find_cutting_plane`)

Given a volume (the Talairach volume unless said otherwise), a seed in its world millimetres and an
orientation (sagittal for the callosum: the plane x = const, seen as z by y; horizontal for the
pons: y = const, x by z), with `v` the smallest voxel size (if x > y: the smaller of y and z, y on
a tie; else the smaller of x and z, x on a tie):

1. The seed's voxel (`nint` of the world-to-voxel point); when that voxel is below `WM_MIN_VAL`:
   `find_cutting_plane:seed point not in structure! Searching neighborhood...` on standard output
   and the seed moved to the nearest voxel above 0 in its 9-voxel window **around the rounded voxel** (`MRIfindNearestNonzero
   Location`; none: unchanged). This moved voxel's plane and in-plane point are the ones cut and filled below.
2. Bounds: the callosum's areas 350 to 1400 mm², aspect 0.1 to 0.75; the pons' 350 to 790,
   aspect 0.6 to 1.2; in voxels: `min_area = floor(MIN/v²)` (at least 1), `max_area =
   ceil(MAX/v²)`, `max_slices = ceil(15/v)`, `half = (max_slices - 1)/2`, `step = ceil(3/v)`,
   `max_offset = ceil(50/v)`. `Looking for area (min, max) = (<min>, <max>)` on standard error.
3. The plane through the seed, its blob filled from the seed's in-plane point (`MRIfillFG`,
   threshold `WM_MIN_VAL`, value 127: the area), its bounding box (threshold 1), the aspect
   `dy/dx` (as `double`s); it qualifies when the area and aspect are within the bounds and the box
   does not touch the plane's border (`x > 0`, `y > 0`, `x + dx < W - 1`, `y + dy < W - 1`, W the
   plane's width). `area[0] = <a> (min = <min>, max = <max>), aspect = <%.2f> (min = <%.2f>, max =
   <%.2f>)` and `no need to search` or `need search nearby` on standard error.
4. **With a seed given** (the callosum's from `-C`, `-CV` or the segmentation; the pons' from `-P`
   or `-PV`): the plane is cut there: `using seed (<x>, <y>, <z>), TAL = (<%2.1f>, ...)` on
   standard error (**the voxel of the seed as it was given**, also the place where the cut goes in step 7: only the section is the moved voxel's **(observed)**), and the cut is the filled blob with each of the box's columns
   set to 1 from its first voxel on down to the box's end (for the callosum the box extended to the
   plane's bottom). Then §3.1.7.
5. **Without a seed**: when the first plane qualified, the seed moves to the plane's centre
   (`find_slice_center`, **on the filled blob**: of its voxels, the first, rows outermost,
   with the smallest sum of squared distances to all of them, 32-bit sums; then in its 3 x 3
   neighbourhood, rows outermost, the first on voxel whose 8 neighbours are all not 0 takes its place; none: it stays) and to its world point. When it did not: searches at offsets of
   `step`, `2 step`, ... (stopping with no plane at `max_offset`): `using +/- offset search region
   where offset is <n>.....` on standard error, then the 27 seeds `(x0, y0, z0)` at
   `-offset, 0, +offset` around the seed (z outermost; index tables), each one's plane filled from
   its in-plane point; the first that qualifies prints its `area[0] = ...` line and gives the new
   seed (its plane's centre).
6. Then `max_slices` planes at world offsets of `-half` to `max_slices - 1 - half` millimetres **in world x for the callosum, in world z (S) for the pons** (each plane the one that holds the seed's world point so moved: `nint` of its voxel; the world point is the
   given one while the first plane's qualifying has not replaced it by a voxel's centre), each filled from the **original** in-plane point of step 1, each one's area
   and aspect kept and its cut made as in 4 (for the callosum the box extended to the plane's
   bottom, by the plane's width). The pons: of the planes 1 to `max_slices - 2`, `area[<k>]=<a>,
   min_area0 = <m>, max_area = <max>` for each on standard error, the plane of smallest area within
   the bounds (below `floor(10000/v²)` to start). The callosum: of those within the area and aspect
   bounds, again only the planes 1 to `max_slices - 2`, the one with the fewest voxels at or above `WM_MIN_VAL` in the whole plane
   (`MRItotalVoxelsOn`, below the plane's voxel count to start): `slice=<k>, slice_area=<%.1f>,
   min_area0 = <m>, max_area = <max>` for each. `min_slice = <k>, min_area = <m>` on standard error;
   none: no plane. `-D`: `area <a>, aspect <%2.2f>` appended to `cc.log` (`pons.log`; the file is made, empty, with a given seed too). The cut is
   that plane's; the plane's voxel is the chosen offset's.
7. The cutting volume: a volume like the searched one, 0 but the plane's voxels where the cut is
   not 0, which are 200.

### 3.2 The corpus callosum

In this order, the first that gives a plane:

1. `-C`: `Using the seed to calculate the cutting plane`, `Verify whether the seed point is inside
   the volume first` on standard output; the seed's voxel in the input (`MRItalairachToVoxelEx`)
   must lie in `[0, extent - 1]` (else `The seed point (<%.2f> x3) is mapped to a voxel (<%.2f>,
   <%.2f>. <%.2f>).` and `Make sure that the seed point is given in talaraich position or use -CV
   option` on standard error, **status 255**); the plane at the seed (with a seed).
2. `-CV`: each coordinate within `[0, extent)` (else the error `ERROR: cc_vol_<x|y|z> voxel
   coordinate out-of-bounds!` with an empty line, `ERROR_BADPARM`); its Talairach point
   (`MRIvoxelToTalairachEx`): `Calculated talairach cc position (<%.2f> x3)`, `Using the seed to
   calculate the cutting plane`; the plane (with a seed).
3. With a segmentation: the segmentation resampled into the Talairach header (nearest neighbour);
   the seed (`find_cc_seed_with_segmentation`): of its white-matter voxels (`IS_WM`, x outermost,
   then y, z; **whether the Talairach volume is on there is not asked**) whose left and right neighbours (index tables) are white matter of which one differs
   from it, the first with the most such midline voxels in its 11 x 11 sagittal window (these counted only where the
   Talairach volume is at or above `WM_MIN_VAL`); none: the error `mri_fill: could not find any
   points where lh and rh wm  are nbrs` (`ERROR_BADFILE`); `segmentation indicates cc at (<x>,
   <y>,  <z>) --> (<%2.1f> x3)` on standard output (two spaces after each comma but the last);
   the plane at it (with a seed), from which every voxel is erased whose left and right neighbours in the
   resampled segmentation are not both white matter, or are both of the voxel's own label (the voxel itself may be anything).
4. `find_corpus_callosum`: in the Talairach volume's coronal slice of Talairach (0, 0, 0)'s z, the
   columns within `ceil(17/v)` of the bounding box's centre x: each column's first voxel at or above
   `WM_MIN_VAL` from the top, starting lower than the best so far, beginning a run (of voxels not
   0) longer than `ceil(3/v)` and shorter than `ceil(20/v)`: the best (its row `start + length / 2`, whole numbers). None: no
   seed. The seed's world point, then refined by the sagittal slices at `x - half` to `x + max - 1 -
   half` mm (`half = floor(7/v)`, at least 1; the planes filled from the seed's voxel; areas of
   planes touching the border count 0): of all but the first and the last, the one of smallest area within `floor(350/v²)` to
   `ceil(1400/v²)` (below 10000 to start) moves the seed's x (none: the error `mri_fill: could not
   find valid seed for the cc`, the seed unchanged). The plane at it (without a seed).
5. Talairach (0, 0, 27) (without a seed, unless 3 set one); none: the error `mri_fill: could not
   find corpus callosum` (`ERROR_BADPARM`).

The plane is brought back to the input's space (`MRIfromTalairachEx` into a copy of the input,
binarized at 1: 0 or 1). The callosum's Talairach point becomes its plane voxel's world point in the
Talairach volume: `talairach cc position changed to (<%.2f> x3)` on standard output; `-L`'s file
gets `CC:   <x>, <y>, <z> (TAL: <%2.1f> x3)`, `-A`'s `CC-CRS <x> <y> <z>` and `CC-TAL <%5.1f>
<%5.1f> <%5.1f>`.

### 3.3 The pons (without a segmentation)

1. `-PV`: each coordinate within the volume (`ERROR: pons_vol_<x|y|z> voxel coordinate
   out-of-bounds!`), its Talairach point: `Using voxel pons seed point, calculated talairach pons
   position (<%.2f> x3)`; `-P`: `Verify whether the seed point is inside the volume first` and the
   check of §3.2.1 (`... or use -PV option`, status 255).
2. Otherwise: with the callosum's mask (on by default; `-ccmask` turns it off): `masking possible
   pons locations using cc cutting plane` on standard error; the callosum's plane dilated twice, 0
   made 255 and 1 made 0, every (y, z) row holding a 0 set to 0 from side to side; the input (a
   copy) and the saved labels' volume keep only the voxels where that mask is not 255. The
   (masked) input resampled into the Talairach header and binarized at 54 becomes the Talairach
   volume; the pons (`find_pons`, method 0): its five sizes on standard error (`brainstem (min,
   max) thickness = (<floor(15/v)>,<ceil(35/v)>)`, `brainstem min height = <floor(25/v)>`,
   `min_delta_thickness = <floor(6/v)>`, `min_cont_brainstem_thickness = <floor(8/v)>`,
   `min_cont_brainstem_height = <floor(3/v)>`); in the sagittal slice of the callosum's column (`u` the slice's across, `y` down):
   - **the start**: from the bottom row up, in each row from the front (the largest `u`) back, the first run of voxels not 0 whose length `n` is from the smallest to the largest brainstem's thickness; its front-most voxel `u0`, its row `y`;
   - **the blob** filled in the slice from `(u0 - (n - 1) / 2, y)` (`MRIfillFG`, threshold `WM_MIN_VAL`);
   - **the contour**: `f = m = u0`, `h = 0`; then, repeated: one row up, `h` one more; `f` the blob's front-most voxel there. A row without any: back to the row before and its front-most voxel, end. `f > m`: when `h` exceeds the minimum height and `f - m` is at least `min_delta_thickness`, **one row further up** (with `f` as it is), end; otherwise `m = f`. It ends too when `m - f`
     is at least `min_delta_thickness` (at that row), or at row 0;
   - **the point**: in the slice (not the blob), the run of voxels not 0 from `f` back, at most the maximum thickness long, `n'` of them: `u = f - (n' - 1) / 2` (`f` itself when the voxel is 0), at the contour's row; with the callosum's column, as world millimetres: the pons.
   (Checked by a model of these four items against the official program's `-L` file, 193 shapes, 62 of them with the "one row further up" end: every point the same; where the slice is off at `f` in that row, 50 of them, the point is `f` itself, not the voxel before it.)
   The contour reaching the top: the error `could
   not find bottom of brainstem` and **the pons stays what it was**: Talairach (-2, -15, -17) before the first search, the first search's point when the second fails. The search of the plane goes on from it.
3. The horizontal plane at the pons (with a seed when `-P` or `-PV` gave one). Without a seed and no
   plane: `initial attempt at finding brainstem failed - initiating backup plan A....` on standard
   error, the masked input again, the Talairach volume again, and the pons searched (method 1: **the start** is looked for in
   the slice closed by `MRIclose`: from the bottom up, the first `floor(3/v)` consecutive rows that each have a run of at least
   `floor(8/v)` and at most the maximum thickness; the **last, uppermost** of these rows and its run give `y`, `u0` and `n`; the blob, the contour and the point are then made as before in the slice that is **not** closed) **in the masked input's own space** (FS-1294: the slice is the input's
   column of the callosum's Talairach column number, and the point the input's world point), then the plane in the Talairach volume. Still none: the plane
   at Talairach (-2, -15, -17) searched **in the input** (FS-1294; the one of step 2.3, not masked); none: the error `mri_fill: could
   not find pons` (`ERROR_BADPARM`).
4. `-L`'s file gets `PONS: <x>, <y>, <z> (TAL: <%2.1f> x3)` and is closed; `-A`'s `PONS-CRS ...`
   and `PONS-TAL ...` and is closed (the voxel is the plane's, the Talairach point the one the search **started** from). The plane brought back to the input's space as the callosum's,
   then dilated.

With a segmentation: `Erasing brainstem...` (standard output), the input's brainstem voxels (label
16) set to 0, `done.`; no pons plane.

### 3.4 The cuts

Without a segmentation the input's voxels of the callosum's plane (and the pons') become the `-F`
value (0 by default). The saved labels' voxels of the planes become 0. With `-F` not 0: `writing out
image with cutting planes to 'planes.mgz'.`, the input written to `planes.mgz` in the working
folder, `done.` (both lines on standard error), status 0. The saved labels are restored into the input; `done.` on standard error.

## 4. The fills

### 4.1 The seeds

`seed_search_size = ceil(9/v)`; `seed_search_size = <n>, min_neighbors = 5` on standard output. For
each hemisphere, unless its seed was given (`-rh`/`-lh` in Talairach millimetres: their voxel by
`nint`; `-rhv`/`-lhv` as given): the Talairach point of the callosum ±18 mm in x (right `+`, left
`-`): `search rh wm seed point around talairach space:(<%.2f> x3) SRC: (<%.2f> x3)` (unless
`-lhonly`) / `search lh wm seed point around talairach space (<%.2f> x3), SRC: (<%.2f> x3)`
(always) on standard output; its voxel (`nint`) must lie in the volume (the error `rh white matter
seed point out of bounds (<x>, <y>, <z>)` with an empty line, `ERROR_BADPARM`); when it is at or
below `WM_MIN_VAL` or has fewer than 5 face neighbours at or above `WM_MIN_VAL`, the nearest voxel
(squared distance, first on ties, z outermost) within `seed_search_size` (index tables) at or above
`WM_MIN_VAL` with 5 or more such neighbours (none: the error `could not find rh seed point around
(<x>, <y>, <z>)`). With `-lhonly` nothing is printed or searched for the right's seed, it is (-1, -1, -1); **with `-rhonly` the left's `search lh wm seed point ...` line is printed all the same, but its place is neither checked against the volume nor searched**: (-1, -1, -1). Then
each seed must lie in the volume (the same error) unless its side was left out.

### 4.2 With a segmentation (recon-all's path)

`compute mri_fill using aseg` on standard output, and:

1. `Erasing Brain Stem and Cerebellum ...`: the input's voxels of the labels 16, 7, 8, 46, 47 set to
   0.
2. `Define left and right masks using aseg:`: each voxel of a left label (2, 3, 4, 5, 10, 11, 12,
   13, 17, 18, 19, 20, 25, 30, 26, 28, 31, 27, 32 to 39) gets the left's fill value and is a control
   voxel; of a right label (41, 42, 43, 44, 49, 50, 51, 52, 53, 54, 55, 56, 57, 62, 58, 60, 63, 59,
   64 to 71) the right's (the segmentation's value truncated to an integer).
3. Without `-lhonly`/`-rhonly`: `Building Voronoi diagram ...`, the fill values spread to every voxel
   from the control voxels (`MRIbuildVoronoiDiagram`), `Using the Voronoi diagram for ` (no new
   line); then `separating WM into two hemispheres ...`.
4. Each voxel of the input: 1 (edited off): no side; 255 (edited on): the side with more cerebral
   white matter and cortex (2 + 3 against 41 + 42) in the window of half width `ceil(5/x size)` (1
   with `-lhonly`/`-rhonly`), widened by 1 while both are 0, up to 21 (a tie: right; the side left
   out not set: the voxel then goes by its own fill value, as below); below `WM_MIN_VAL`: no side unless the segmentation is a lesion (25, 57) or a
   white-matter hypointensity (77, 78, 79, 87, 88, 89); else (and for those) its fill value's side
   (the right's fill value: right, anything else: left; the side left out not set).
5. `Find the largest connected component for each hemisphere ...`: each side's largest
   18-connected component, its holes filled (`GetLargestCC18`, `RemoveHoles`; not for the side left
   out).
6. The output: the left's fill value where the left is on, else the right's where the right is.

### 4.3 Without a segmentation

Each hemisphere's fill (`filling left hemisphere...`, `filling right hemisphere...` on standard
error; not the side left out) from its seed: the seed set to the fill value; three passes (`filling
volume: pass 1 of 3...`, then `\rfilling volume: pass 2 of 3...`, `\rfilling volume: pass 3 of 3...`,
each followed by `total of <n> voxels filled...`, and `done.` and a new line at the end). **A fill value below 5** leaves the seed alone in the output: the result of a pass is the next one's source, and nothing of it is above `WM_MIN_VAL` **(observed**: `-lval 4 -rval 3` gives two voxels**)**. The passes:

- the sweep fill (`fill_brain`): sweeps alternately forward (slices from 1 to depth - 2, rows from 1,
  columns from 1) and backward (from depth - 2, height - 2, width - 2 down to 0); a voxel of the fill
  still 0 whose source voxel is above the threshold (below its negation for a negative threshold)
  takes the largest of its three neighbours already swept (slice, row, column before it in the
  sweep's direction) when one is above 0; until a sweep fills no voxel or after 1000 sweeps;
- pass 1: the seed's component of the input above `WM_MIN_VAL`; that result becomes the source and
  the fill restarts from voxel (1, 1, 1) set to 255 with threshold `-WM_MIN_VAL` (the background);
  the holes filled (`fill_holes`: sweeps over the inner voxels within 10 of the bounding box of the
  voxels at or above `WM_MIN_VAL` (rows and columns only, taken before pass 1 and again after pass
  3): a voxel of 0 whose 3 x 3 x 3 window holds at most `-T`'s threshold zeros (itself counted)
  takes the window's largest value; until a sweep fills none); that result becomes the source and
  the fill restarts from the seed with threshold `-WM_MIN_VAL`; the holes filled again; the first
  and last slices cleared.

Then the degenerate locations of each side (`filling degenerate left hemisphere surface
locations...`; each pass `<n> voxels filled` until a pass fills none). A pass goes over the blocks of 2 x 2 x 2 voxels whose first corner is at 1 to extent - 2 on each axis (z outermost, then y, then x). A block with 2 to 6 voxels not 0 is **degenerate** when
the following finds a change of sign: its voxels below `WM_MIN_VAL` in turn (z outermost, then y, then x), for each the difference `d` across the block along x (the voxel at the larger x less that at the smaller, in the same row); the difference before, `d'` (0 at first); a change when `d d' < 0`, otherwise `d' = d` (**so a 0 in between breaks it**).
None along x: the same along y; along z the difference is always 0 in FreeSurfer (FS-1297; **by default the difference along z is looked at third, after x and y found nothing**, in the same way: the voxel at the larger z less that at the smaller, in the same column and row). The first axis that shows a change decides, and only its differences serve the mending. While a block stays degenerate, one of its voxels below `WM_MIN_VAL` with a difference not 0 (along the axis that showed it) is set to the fill value: each is tried, the changes of sign (all of them, along x and y, `d'` kept over a change) counted over the eight blocks that
hold it (those with 2 to 6 voxels not 0; by default the changes along z too), and set back to 0; the **last** in the order above with the fewest is taken. Each side refilled from its seed (`refilling left hemisphere...`; the source is the side's own fill as the last step left it, not the input), then `combining
hemispheres...`: the larger of the two fills at each voxel; when both are at or above `WM_MIN_VAL`
somewhere, the first such voxel's two values and their mean (`ambiguous`) decide: every voxel on in
either is ambiguous, `using variable coefficient diffusion to correct hemispheric overlap...`, the
7 x 7 x 7 windows of the seeds take their side's value, and passes give each ambiguous voxel the
value of most of its 26 neighbours (needing `min_on` of them, 26 at first, then the largest count
seen, at most the previous; equal counts at or above `min_on` alternate, **the left first**, from the start in every pass; every voxel of a pass looks at
the state before the pass) until a pass fills none and the count reaches 0. `<min_on>:  <n> ambiguous voxels remaining` follows a pass whose largest count was not `min_on`, that is one that filled none, and gives the count it had needed.

### 4.4 After the fill

1. `-atlas` (the ventricles filled from an atlas): `FREESURFER_HOME` and `SUBJECTS_DIR` must be set
   (the errors `mri_fill: could not read FREESURFER_HOME from environment` / `SUBJECTS_DIR`,
   `ERROR_BADPARM`); the morph `<SUBJECTS_DIR>/<subject>/mri/transforms/<atlas>.m3d` must open
   (`MRI3DreadSmall: could not open file <f>`) and start with the old 3D morph's magic number
   0xabcdef42, big-endian (`file <f> not an old 3d morph file.` / `Try a new 3d morph read
   routine.`), each followed by the error `mri_fill: could not open transform file <f>` and an
   empty line (`ERROR_NOFILE`). Then the filling: §4.5.
2. `-topofix <norm>`: the fill split into the left's and the right's values; the intensities read
   (not read: `could not read volume <norm>` on standard error and the fill unchanged); each side
   corrected (`specs/mri_pretess.md`'s removals with the other side's value forbidden; FS-1286 to
   FS-1290) and joined again (the right's voxels copied into the left's): §6.
3. `-auto-man`: `DoAutoMan <0|1>`; with edits and not `-no-auto-man`: `Applying edits to the
   output`, the listed values written at their voxels (`MRIapplyDiffVect`), `Applied <n> edits`;
   else `No edits to apply`. Unless `-no-auto-man` or the edits file is `nofile`: `Writing edits to
   <f>` and each edit as `%3d %3d %3d %g %g` (column, row, slice truncated; the two values); the file
   not opened: `ERROR: opening <f>` on standard output, status 1.

### 4.5 The ventricles from an atlas (`-atlas <atlas> <subject>`)

**FreeSurfer 8.2.0 ships no such atlas**, and no recorded or usual call has the option. It joins the two lateral ventricles to their side's fill, where an atlas seen through the subject's old-style
morph says they are and the image is dark. `<L>` and `<R>` are the left's and the right's fill value; `V` the fill of §4.2 or §4.3. All volumes are 256 x 256 x 256 bytes (the head's folder of COR files is); another
size or type makes FreeSurfer read memory: an error by default (FS-1298, FS-1300).

**The files.** The morph `<SUBJECTS_DIR>/<subject>/mri/transforms/<atlas>.m3d`, all numbers big-endian: the magic number (4 bytes), a version (`int`, not looked at), the nodes' counts `w h d` (`int`), their spacing `g` in mm (`float`), 256 unused bytes, then per node, `x` outermost, then `y`, then
`z`, three `float`s: where the node lies in the atlas, in mm. The atlas, per side `<FREESURFER_HOME>/average/<atlas>_left_ventricle.mgz` (`_right_ventricle.mgz`), five frames of bytes: the prior in percent; the mean and the spread of the image's values inside the ventricle; the mean and the
spread outside it. The image is `<SUBJECTS_DIR>/<subject>/mri/T1`, a folder of COR files (a file of that name without an ending is not recognised: `mri_read(): couldn't determine type of file ...`).

**The lines**, on standard error: `filling ventricles using atlas <atlas>...`, then for the left: `reading T1 volume from <file>...`, `reading atlas priors from <file>#0 offset 0...`, `reading atlas means from <file>#1...`, `reading atlas sigmas from <file>#2...`, and the last two again with `#3` and `#4`; the lines of the
filling below; then the same for the right without the first line. A file that is not read (after its reader's messages) ends the program, `ERROR_NOFILE`: `mri_fill: could not read T1 volume from <file>`, `mri_fill: could not read priors file <file>`, `mri_fill: could not read mean file <file>`, `mri_fill: could not read std
file <file>`.

**1. The atlas on the head's voxels.** For each voxel `(x, y, z)` and each frame, with `t` the frame's slice thickness (1): the point `(x t, y t, z t)` divided by `g`, each coordinate at or above its count of nodes put to `count - 1`, below 0 to 0; the eight nodes around it (`i` the whole part, `i' = min(i + 1, count - 1)`),
with the weights `u' = c - i` and `u = 1 - u'`; the node positions' sum with the weights `(wx wy) wz`, in the order of `z` fastest, then `y`, then `x` (`i` before `i'`); all in `float`, each product and sum rounded in that order; then divided by `t`. With the point `(X, Y, Z)`: where `X > -1`, `Y > -1`, **`Z > 0`**, and each below its extent, the
frame sampled there trilinearly (`MRIsampleVolume`'s rules, volume spec §15: a point outside by more than half a voxel gives 0, one just outside the border's value), in `double`, cut to a whole number; else 0.

**2. The probability**, in percent, per voxel with the image's value `v`: for the inside and the outside, with mean `m` and spread `s` (0 taken as 1): `n = 1 / (s sqrt(2π))` (`double`, kept as a `float`), `x = -((v ⊖ m) ⊗ (v ⊖ m)) ⊘ (2 ⊗ (s ⊗ s))`, `L = (float)(n exp(x)) ⊗ 100` (the product with `exp` in `double`). With `q = prior ⊘ 100`:
`a = (L_in ⊘ 100) ⊗ q`, `b = (L_out ⊘ 100) ⊗ (1 ⊖ q)`, `p = a ⊘ (a ⊕ b)`, and the byte `nint(p ⊗ 100)` (0 / 0, both densities being 0: 0).

**3. The ventricle's volume `U`**: the side's fill value where the byte is 90 or more, 0 elsewhere; `A` the count of these voxels. Its limits along x: the left's from `m` to the last column, `m` the column (`nint`) of the callosum's Talairach point moved by -10 mm in x; the right's from column 0 to the column of the point moved by +10
mm: the filling may not reach over the middle. Then steps, each:

   1. when the step before filled nothing (and in the first step): **the box** of `U`'s voxels of the fill value, first and last column, row and slice (none: the extents and 0); otherwise the box stays. The box's columns are cut to the limits.
   2. In the first step only, the region is **shrunk**: every voxel of the box within 10 of one of its six faces (10 included) that holds the fill value becomes 0 (voxels beyond the limits lie outside the box and stay); the box loses 10 on every side; `U` is written to `left_ventricle_p_fill.mgz` (`right_ventricle_p_fill.mgz`; the
      left's name when the value is the left's fill value) **in the working folder**.
   3. `ventricle bounding box [<x0>, <y0>, <z0>] --> [<x1>, <y1>, <z1>]`. Over the box, slices outermost, then rows, then columns: from each voxel that holds the fill value (one given it earlier in this step included), each of its 27 neighbours (the border's voxel past an end) that does not hold it and whose image value is **below 50** gets it. `<n> ventricular voxels filled`.
   4. The steps end when `A` and the voxels filled so far exceed **20,000**, or when the box was made new in this step and nothing was filled.

   Then `%5d ventricular voxels, %5d from atlas %5d from fill.` (`A` and the filled together, `A`, the filled).

**4.** The right's `U` is written to `right_ventricle.mgz` in the working folder (the left's is not). Each side's `U` is dilated twice (the largest value of the 3 x 3 x 3 neighbours, volume spec) and joined to `V` (the larger byte): the left first, then the right's part is made and joined.

**5. The holes.** Two volumes of 0, `on` and `off` (volume spec: `MRIgrowLabel`, `MRIturnOnFG`, `MRIturnOffBG`, with their lines): `on` gets the right's value at the right's seed and the left's at the left's (§4.1); the left's value grown in `V` from there, then the right's; `off` gets 1 at voxel (0, 0, 0), and the zeros of `V` are grown into it from
outside; then `V` is turned on where `on` is, off where `off` is, and the voxels in neither take the commonest value around them. So each side keeps what its seed reaches through 26 neighbours, and closed holes are filled. With `-lhonly` or `-rhonly` the other side's seed is (-1, -1, -1): FreeSurfer writes outside the volume and crashes (as FS-1301); by default that side is left out.

**A caution on speed**: FreeSurfer needs 77 s for this part on a head (each side reads five frames and the morph's sums are made ten times over the same points). The points are the same for all ten frames, only a voxel whose prior is not 0 needs the other four, and steps 1 to 3 of the filling touch the box alone.

## 5. The output and the exit statuses

`-ctab`: `Embedding colortable` (standard output) and the table embedded. `mri_fill done, writing
output to <output>...` on standard output and the fill written (bytes, the input's header and
command lines); `filling took <%2.1f> minutes` on standard error. Unless `-lhonly` or `-rhonly`: the
check of the split: the voxels of the right's value whose Talairach x (`MRIvoxelToTalairachEx`) is
below the callosum's (`badRH`) and of the left's above it (`badLH`), in the fill as it is written (where the left won over the right in §4.2 step 6 a voxel is the left's; the values compared as whole numbers: a fill value above 255 is never found); when either times the voxel's
volume (the three sizes' product in `float`) exceeds 10000: `badRH = <n>/<total>, badLH=<n>/<total>`
on standard error and the error `Please check filled volume.  Cerebellum may be included.` with an
empty line (no `errno` text). Status 0, also when the output was not written (FS-1299). The log
files get what was written to them when the program ends (also through an error).

## 6. `-topofix <norm>`

After §4.4 step 1, before `-auto-man`. Two byte volumes like the fill: the left's, which holds the left's fill value where the fill does, and the right's likewise, 0 elsewhere (values compared as whole numbers: a fill value above 255 is never found, and that side is then missing from the output **(observed)**). The intensities are
read (they must have the fill's size). **The right's volume goes through the correction below, then the left's**; then the right's voxels are copied into the left's volume, which becomes the fill.

**The correction of one volume** runs for both sides' values, though the volume holds one of them only (both when the two fill values are equal):

1. `correcting the topological correctness of the right hemisphere`. Up to 100 iterations of the three removals of `specs/mri_pretess.md` §3.1, §3.2 and §3.3 in that order, for the voxels that hold the right's fill value (its "label"), the intensities `<norm>`'s; an iteration that sets no voxel ends them.
   Their lines are those of `mri_pretess` with two blanks and the flag at the end: `\npass %3d (<tag>): %3d found - %3d modified     |    TOTAL: %3d  (PBM=%d)`; the numbers of `\nIteration Number : %d` go on from the right's value to the left's and from the right's volume to the left's, each removal with its own count.
2. The voxels of the value counted (`n`), `t` the voxels set in all iterations: `\nRight hemisphere: total Number of Modified Voxels = <t> (out of <n>: <%f of 100.0 t / n>)`, a line end; `pbm: edges = <e> - corner = <c> - background = <b>` after 18 blanks, a line end; an empty line. **In the volume that does not hold the value, `n` is 0**: the share is `-nan` for `t` = 0
   and `inf` otherwise (FS-1290, kept).
3. The same for the left's fill value: `correcting the topological correctness of the left hemisphere`, `\nLeft hemisphere: total Number of Modified Voxels = ...`, the last line after 17 blanks; then an empty line on standard **output**. FreeSurfer's `t` goes on from the right's (FS-1288; that is where the `inf` comes from); by default it starts at 0.
4. `removing connected components...`. The volume's voxels of 0 in pieces joined at faces (`MRIsegment` from 0 to 0, filter spec), numbered from 0 as that scan leaves them; the largest is the background. For every other one, in order: `   removing component <k>, located in (<%3.1f>,<%3.1f>,<%3.1f>) with <n> voxels` (its centroid). FreeSurfer **changes nothing**, and counts
   it (FS-1287); by default the piece is filled with the value of the voxels at its faces. (`keeping component`, for a piece that touches both values, cannot be: the volume holds one.) `<n> connected components were removed`.
5. `\nTopological correction completed with <l + r> problems (r = <r>  l = <l>)`, a line end and an empty line, with `r` and `l` the sums of the three numbers of steps 2 and 3.

**The flag.** FreeSurfer means to keep one side out of the other's voxels, but no volume holds both, so with two different fill values nothing is ever forbidden and every `PBM` and `pbm` is **0** (FS-1289, kept). With equal fill values the edge and background removals behave as always (0 again); in the corner removal a path that holds a voxel of the value already
is passed over, unless all six do: then none is, and the flag is 1 until the direction's next configuration (over its passes); `corner` counts the iterations in which a pass ended with it.

## 7. Defects and switches

| ID | What FreeSurfer does | `reproduce` | default |
|---|---|---|---|
| FS-60 | `-segmentation` with a volume whose file names a talairach transform, while the input's names none: the segmentation brought into the Talairach header (§3.2 item 3) uses freed memory: status 134 before `segmentation indicates cc at ...` | the transform dropped, noted; no crash | the same |
| FS-1291 | voxels past a row's end or start (seed neighbours at the border, the last columns' diagonal checks): the neighbouring row's voxel | as FreeSurfer | the row's border voxel; nothing written |
| FS-1300 | rows or slices a volume does not have (diagonal checks of the last rows and slices, the cut's columns on volumes taller or shorter than wide, index tables past their margin), a fill of a single slice, row or column (crash) | 0 read, nothing written; the crash | the same; an error for the fill |
| FS-1292 | an option without its values (§1: `atoi`/`atof`/`sscanf` options crash; `-segmentation`, `-topofix`, `-atlas` print `(null)` and the help, status 0; `-xform`, `-a`, `-L`, `-ctab` fail on `(null)` with `Bad address`) | as FreeSurfer | `mri_fill: option <o> needs <n> value(s)`, status 1 |
| FS-1293 | voxels below 0.5 mm: more slices than its tables (memory); 15 mm or more: a slice never made | an error | an error |
| FS-1294 | the pons' backup searches in the input's space (kept) | as FreeSurfer | as FreeSurfer |
| FS-1295 | `-D`'s statistics file that does not open: a crash | the crash (139) | an error |
| FS-1296 | fillings that never end, because voxels are counted and none changes: the hole filling when no voxel at or beside the box is on (a fill value whose byte is 0, in a volume of fewer than 20 columns and rows), the overlap's passes with equal values for the hemispheres, or values that differ by 1 (as bytes: the mean that marks an ambiguous voxel, a whole-number quotient, is then the smaller of the two), the degenerate locations when a block's voxels, or the volume over its passes, come back to what they were. **`-T` of 27 or more is not one of them**: every 0 within the box is counted then, and takes its window's largest value, so the values spread sweep by sweep and the filling ends when the box holds no 0 (observed: 11 small volumes and 2 heads, cases 146 to 156 and 1022 to 1025 of the open probe; a fill value of 0, or of 256, ends too in a volume of 20 columns or more). Seen by the state coming back, never by a setting | an error | an error |
| FS-1297 | the degenerate locations' z test is always 0 | as FreeSurfer | the difference across the block along z, as along x and y |
| FS-1298 | a step that gives no volume (no byte volume; `-auto-man` of different extents): a crash | the crash | an error |
| FS-1299 | an output not written: status 0 | status 0 | status 1 |
| FS-1301 | `-lhonly`/`-rhonly` without a segmentation refill the side left out from (-1, -1, -1): a crash | the crash | that side not refilled |
| FS-1302 | a fill's seed outside the volume (`-fillonly` with `-rhv`/`-lhv` outside it, fewer slices than the seed's) | the neighbouring row's byte, or the crash | an error |

| FS-2070 | `-atlas`: a morph file that ends early: `freadFloat: fread failed` per missing number and memory for it; a grid without nodes: a crash | the messages, each missing number the one before it with its bytes reversed; the crash (width below 0: `m3dalloc: could not allocate node width`, status 254) | `MRI3DreadSmall: <f>: ...` and the open failure's error, status 255 |
| FS-2071 | `-atlas`: a T1 or an atlas volume of another extent than the white matter, or not of bytes: its bytes taken as they lie, or a crash | as FreeSurfer | `mri_fill: -atlas: <f> is <w> x <h> x <d> of type <t>, the white matter ...`, status 1 |
| FS-2072 | `-atlas`: a file name, `FREESURFER_HOME` or `SUBJECTS_DIR` of 1,024 bytes or more: an abort (the morph's and the T1's second name: cut, `main: Truncation on line <n>`) | as FreeSurfer (134) | the whole name |
| FS-2073 | `-atlas` with `-lhonly` or `-rhonly`: the side left out has the seed (-1, -1, -1): a crash | the crash | that side has no seed: its label is not grown |

## 8. Validation plan

- The open probe `validation/investigations/freesurfer-mri-fill-probe/compare.py` (its README):
  148 synthetic command lines per seed (37 of them `-atlas`) and 22 on two recorded heads (4 of them `-atlas`), against the official program;
  `reproduce` must give FreeSurfer's on every comparable case, the default may differ only with a
  notice.
- The replays of recon-all's 12 recorded `mri_fill` steps (6 heads, both streams) with the replay
  tool (`larmorx_validation.freesurfer`), in both modes.
- The golden cases (32^3, a NaN case) of the replica's `tests/mri_fill_golden.rs`: the official
  value from `validation/probes/fs-fill/prog.py --golden` (closed to the clean room; the clean room
  compares its output with the probe's).
- `compare.py --more`: `-topofix` with pockets of one side inside the other, equal fill values and one above 255; `-atlas` on a recorded head with an atlas made of its own ventricles (FreeSurfer: two minutes a case), its files named through `../..`, so that the official program finds them below its own `average` folder.
- Memory: `tests/parity/test_memory_peak.py`'s `MRI_FILL_CASES` (recon-all's call and the fill
  without a segmentation on a recorded head).
