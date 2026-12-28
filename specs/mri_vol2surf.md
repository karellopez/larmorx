# `mri_vol2surf` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-04). Written by the replica's author (track F, relay 4) as the spec writer, for the clean room, which works from this file, the library modules' specs
and black-box runs of the official program only: `specs/freesurfer-io.md` (volumes, labels, paint files), `specs/freesurfer-surfio.md` (surfaces, overlays), `specs/freesurfer-core.md` (the version
options, matrices printed), `specs/mri_vol2vol.md` (transforms, trilinear, sinc and cubic B-spline sampling, the voxel-shift map), `specs/mri_surf2surf.md` (another subject's vertices, smoothing on a surface).

"Prints" is standard output; "reports" is standard error. recon-all runs it inside `pctsurfcon` and (v8) `label-cortex`; fMRIPrep's `SampleToSurface` runs
`--mov <bold> --reg <lta> --hemi <h> --interp trilinear --projfrac-avg 0 1 0.2 --trgsubject <subject|fsaverageN> --srcsubject <subject> --out_type gii --o <out>`.

## 1. The command line

The version options first; no argument: the usage printed, status 1. Options in order; those marked (i) in any case.

| Option | Meaning |
|---|---|
| `--mov`, `--src`, `--srcvol <volume>`; `--src_type`, `--srcvol_type`, `--srcfmt <format>` | the volume; its format |
| `--reg`, `--srcreg <file>` | the registration: a `register.dat` or a transform in either direction |
| `--regheader <subject>`; `--ref <volume>` (i) | the registration from the headers of the volume and `<subject>/mri/<ref>` (`orig.mgz`) |
| `--mni152reg` | `$FREESURFER_HOME/average/mni152.register.dat` |
| `--rot <x> <y> <z>`; `--trans <x> <y> <z>` | degrees, millimetres: applied after the registration (`M R`) |
| `--srcsubject <s>` | the subject, instead of the registration file's |
| `--hemi <h>`; `--surf <name>`; `--inflated` (i) | `<h>.<name>` (`white`); `--surf inflated` is refused, `--inflated` is not |
| `--projfrac <f>`, `--projdist <mm>` | the point along the normal: a part of the thickness, a distance |
| `--projfrac-avg`, `--projfrac-int`, `--projfrac-max <min> <max> <step>`; `--projdist-avg`, `--projdist-int`, `--projdist-max` | several points: their mean, or the largest |
| `--thickness <name>` | the thickness' file (`thickness`) |
| `--projopt <stem>` | the grey matter by least squares (section 4) |
| `--interp <name>` | `nearest` (default), `trilinear` or `tli`, `sinc`, `cubic` (three letters are enough) |
| `--float2int <round\|floor\|tkreg>`; `--fixtkreg`, `--nofixtkreg` (i) | how a point becomes a voxel (section 3) |
| `--use-new`; `--vsm <map> [<axis>]`; `--vsm-pedir <axis>`; `--vsm-reg <lta>` | the second sampler; a voxel-shift map (sets `--use-new`) |
| `--fwhm <mm>`; `--surf-fwhm <mm>` | the volume smoothed first; the output smoothed on its surface |
| `--trgsubject <s\|ico>`; `--icoorder <n>`; `--surfreg <name>`; `--mapmethod <nnfr\|nnf>`; `--hash`, `--usehash`, `--nohash`, `--dontusehash` (i) | the values on another subject's or an icosahedron's vertices |
| `--cortex`; `--mask <label>` | 0 outside `<target>/label/<h>.cortex.label`, or a label |
| `--frame <n>`; `--scale <x>` | one frame; every value times `x` |
| `--o`, `--out <file>`; `--out_type`, `--ofmt <format>`; `--default_type <format>` | the output (`w` or `paint`: a paint file) |
| `--reshape`, `--noreshape`, `--no-reshape`, `--reshape3d` (i); `--rf <n>`; `--rft <n>` | the output's shape (step 12) |
| `--srchit`, `--srchitvol <volume>`; `--srchit_type`, `--srchitvol_type`, `--srchitfmt`; `--nvox <file>` | the vertices each voxel got; how many voxels |
| `--srchits <file>`; `--trghits <file>` | the mapping's counts as paint files |
| `--srcsynth <seed>`; `--srcsynth-index`; `--seedfile <file>` | noise, or the voxels' numbers, in the volume's shape |
| `--copy-ctab`; `--sd <folder>`; `--vg-thresh <x>` (i); `--v <vertex>` (i); `--debug` (i) | sets `FS_COPY_HEADER_CTAB`; `SUBJECTS_DIR`; how close two geometries are the same (1e-3); one vertex's lines; each option printed |
| `--srcoldreg`; `--srcwarp <file>` | printed, no effect |
| `--v2slabel`, `--profile`, `--vol2surf`, `--norm-pointset`, `--closest-vertex` | programs of their own (section 5), run where they are read |
| `--help`, `--version` (i) | status 1 (the usage and the help; the version) |

**Points along the normal.** All of `--projfrac` and `--projdist`'s family set one range: the least, the largest, the step (`float`; a single point: both ends it, the step 1). `-max` with a step above the largest prints an empty line, `INFO: Delta=%g > Max=%g, may be ok, maybe not` and an empty line. Once a
distance has been asked for the values stay distances, and once the largest value has, it stays the largest (FS-2355). **Others.** `--scale` is a `double`; 0 ends the program where it is read (`ERROR: scale = 0`, standard output, status 1). `--rf` and `--rft` both ask for `--reshape`; `--srcsynth-index` sets the interpolation to
`nearest` (a later `--interp` changes it again). `--icoorder` prints `IcoOrder = <n>, nIcoVtxs = <n>` where it is read (-1 vertices outside 0 to 7, with the library's error, and the program goes on), `--mask` `masking output with label <l>`; `--vsm-reg` is read where it stands. `--regheader` wins over `--reg`; `--srcsubject` has
no effect with it.

A missing value reports `ERROR: <option> flag needs <n> argument(s)`, status 255; an unknown option `ERROR: Option <option> unknown` (with one dash also `       Did you really mean -<option> ?`), status 255. A number that cannot be read changes nothing.
The checks, status 1, in order (the exact words are the program's): no volume; no registration; a format that cannot be told; no output; no hemisphere; `--icoorder` without `--trgsubject ico`, or the reverse. (A `--srchit` whose format cannot be told: the message names the source volume.)
A seed below 0 comes from the clock. `--seedfile` is written here, before the settings.

## 2. The run

1. Prints its settings, one a line (`srcvol = ...` to `GetProjMax = ...`), then `INFO: float2int code = <0|1|2>`. Among them `ProjFrac = <%g>` and `thickness = <name>`, or `ProjDist = <%g>`, when the last value given is not 0 (0.5 for a range of points). `float2int` is `round` without the option: a method named in the
   `register.dat` has no effect.
2. The volume read and made `float` (`INFO: changing type to float`, `Done loading volume`), or `Synthesizing, seed = <n>`: normal numbers from the C library's 48-bit generator, frames outermost;
   `Synthesizing with index`: the voxels' numbers, one frame; with both options both lines, and the numbers win. A volume that cannot be read: `ERROR: could not read <file> as type <n>` on standard output, status 1. Values that are no numbers stay in the volume here (`--profile`, `--vol2surf` and `--v2slabel`, section 5, take 0 for them).
3. The registration `R` (a surface's coordinates to the volume's tkregister coordinates). A file: its subject, or `--srcsubject`'s (`INFO: overriding regsubject <a> with <b>` when the two differ); a transform with both geometries prints `Input reg is LTA` and is inverted when the volume is its target (`Inverting LTA`), refused when it is neither
   (`ERROR: source volume is neither source nor target of the registration`); else `Input reg is register.dat`, with a warning when the voxel sizes (columns, slices) differ by more than 0.001, which with `--fixtkreg` ends it, whatever `--float2int` says
   (`ERROR: cannot fix tkreg matrix with resolution inconsistency`, standard output, status 1). Whether the file holds both geometries alone decides between the two: an `.xfm`, or an `.lta` without them, is taken for a `register.dat` with its matrix as it stands (FS-2362). From the headers: `Computing registration from header.`
4. `--rot`, `--trans`; `--frame` past the last frame ends it (`ERROR: frame = <n>, input volume limits to < <frames>`); `--fixtkreg` with `tkreg` makes the registration one for rounding. The matrix is printed between two lines `-------- original matrix -----------`.
5. The shift map (of another size: `ERROR: vsm dimension mismatch <axis>`, status 1, at once), the volume smoothed (Gaussian of `fwhm / sqrt(ln 256)`), the label, the surface, the thickness (when a point is a part of it) read, each named.
6. `Projecting <min> <max> <step>`: the points `min`, `min + step`, ... up to `max`, added in `float`; for each: `%2d <point> <min> <max>`, `using old` (or `using new`, with `--vsm-reg` also `using vsmreg`), the values of section 3. The first point's values, then the
   sum or the largest (a value that is not a number: `a < b ? b : a`); the mean is the sum times `1/n` (double, stored as `float`). A vertex outside the volume counts as 0 in the mean (0 is added: a sum of -0 becomes 0).
   The steps are `float` sums, so a range's last point is lost where they pass it by rounding: `0 1 0.1` has ten points, `0 1 0.2` its six (FS-2356).
7. `Number of source voxels hit = <n>`: the voxels with at least one vertex at the last point.
8. Another target (`--trgsubject` equal to the subject is none: no mapping, `--srchits` and `--trghits` left out without a word): the two registrations read; the values by nearest vertices (`nnfr`: every source vertex used; the nearest within 16 mm by the vertex table, else by comparing all in `float`, the first of equals:
   `specs/freesurfer-surfio.md` §148.2 with one shell, then §148.3; the sums begin at 0); prints the counts: `nSrc121` and `nTrg121` the vertices used once, `nSrcMulti` and `nTrgMulti` **all others**, those not used among them, `MnSrcMultiHits` and `MnTrgMultiHits` the means over those. `--nohash` prints every hundredth target vertex' number
   (`%5d `), ten a line.
9. Smoothing on the output's surface, `n` rounds of its neighbours' mean: `n = floor(1.14 (4 pi s^2) / (7 a) + 0.5)` (double), `s = fwhm / sqrt(ln 256)`, `a` the mean vertex area of `<target>/surf/<h>.<surf>` (its area over its vertex count in `float`; a group surface's own area in place of it; read without a line of its own; an
   icosahedron has none: `ERROR: could not read <folder>/ico/surf/...`, status 1); `--scale`; `--frame`; the mask. A mask's vertex that the output's surface does not have: `ERROR: LabelMarkSurface: label point <v> exceeds nvertices <n>` and FS-1993.
10. A paint file: the first frame (or `--frame`'s), the values that are not 0. With a mask the label is looked up once more, on the **subject's own** surface: the same line when that one has fewer vertices than the target (FS-2365: the values are right).
11. Else the output: a volume of one row with the source's header, voxel sizes 1; the source's colour table when it has one, with or without `--copy-ctab` (`Copying color table to the output`, after the lines `Writing to <file>` and `Dim: <w> <h> <d>`).
12. `--reshape`: `n / f` columns and `f` slices, `f`: `--rf`, or 6 for an icosahedron, or the prime factor of `n` nearest to `--rft` (20) (ANALYZE, NIfTI: the largest prime factor below 32768); `Reshaping <f> (nvertices = <n>)`; a count that `f` does not divide: the library's two lines and `ERROR: mri_reshape could not alloc`, status 1; `INFO: nvertices is prime, cannot reshape` when `f` is `n`. `--reshape3d`: 42 x 47 x 83, for 163842 vertices.
13. Prints `mri_vol2surf done`; status 0, also when `--nvox`'s, `--srchit`'s, `--srchits`' or `--trghits`' file could not be written (FS-2363). What else cannot be read or written: a line that names it, status 1 (a surface or a label: status 1 with `mri_vol2surf: could not read surface <file>`).

## 3. A point's value

- The point: `x + d n` in `float` (`d` the distance, or the part times the thickness; the vertex itself for 0), through `inverse(T) R` (`T` the volume's voxels to tkregister coordinates; 4 x 4 in `float`, the sums in `float`, row by row) to voxels.
- The voxel: rounded (half away from 0), or `floor` of each, or `tkreg` (floor, ceiling, floor). A point whose voxel is outside the volume: 0. The first sampler's `trilinear` with `floor` or `tkreg` is 0 too where the **rounded** voxel is outside, though the voxel by the option's rule is inside and counts among those hit.
  Of two values that are no numbers in a sum the first operand's (the sum so far) goes on.
- `nearest`: that voxel; `trilinear`: the eight voxels around the point (clamped to the volume), in double; `sinc`: half width 5; `cubic`: B-splines of order 3.
- With a shift map: the four voxels around the point in its slice (`floor` in column and row, the rounded slice) must exist and all be something other than 0 in the map, else 0; the map's trilinear value there, times the sign of the axis, added along the axis (1 column,
  2 row, 3 slice); a shift of 0 gives 0; `--vsm-reg`'s voxel-to-voxel matrix applied; the voxel taken again.

## 4. `--projopt`

One frame, the first (FS-2357), a volume with the default geometry; `Number of source voxels hit = 0`. Ten points per vertex, from 1 mm inside to 0.1 mm beyond the thickness (steps in `float`), each a voxel by rounding. For each vertex the voxels of its own points and its neighbours', first of one link, then two, then three, until there are at least 6 voxels, 3 of them with grey
matter, and two rings were read; else `GM estimation at vno <n> couldn't find enough samples` and -1. The rows of the system: in the first round the vertex' own points and its neighbours' in order, in the second those within two links once more, in the third within three, each point's voxel left out when a mark shows
  that this vertex has it already. The mark is the vertex number plus 1 in a byte: it works up to vertex 254; from 255 on every point of every round is a row (FS-1990). The unknowns: grey, white matter, fluid (only grey when no voxel has white matter; grey and white when none has fluid; the columns in that order); the SVD's pseudo-inverse (`specs/freesurfer-maths.md` §17.5, `MatrixSVDPseudoInverse`) of the parts
(`<stem>.gm.mgz`, `.wm.mgz`, `.csf.mgz`) times the values; the grey matter's intensity is the output.

## 5. The programs of their own

- `--v2slabel <seg> <surf> <in> <out> <step> <map|ignore> <output> <profile|ignore>`: the segmentation (nearest voxel) at every step from `-in` to `out` (times the map's value at the vertex); the label is the first above 0 from the step nearest to 0 outwards, else from it inwards (the first
  step of all is never looked at). The steps are added in `double` here and in the next two. Prints `n=<k> d=<%g> dmin=<%g> nd0=<k>` for each step (the step nearest to 0 so far) and `nfound tot <n>, nd0 = <k>`. The output is of integers with the segmentation's header, voxel sizes and colour table; the profile is written after it, its
  repetition time 0.
- `--profile <surf> <vol> <dist> <step> <sigma> <interp> <output>`: the values from `-dist` to `dist`, a frame each (a step of 0 or below: half a voxel); with sigma at or above 0 the derivative along the normal: `MRIsampleVolumeDerivativeScale` at the point along the unit vector, in voxels, from the point to the point plus the normal, divided by the **columns'** size (FS-2361), outside the volume too; the output's repetition time is the step. The point is moved in `double` and stored in
  `float`, then goes through the volume's RAS-to-voxel matrix times the surface's own tkregister-to-RAS one (`specs/freesurfer-surfio.md` §126.2). `sinc` is 2 and `cubic` 3 here (the library's cubic, not B-splines). A range that holds no point writes no frame, in `--v2slabel` 0 at every vertex, status 0 (FS-2359).
- `--vol2surf <vol> <surf> <0|1> <d> <map> <lta|regheader> <vsm|novsm> <interp> <output>`: section 3 with the second sampler; 0 a distance, 1 a part of the map (a curvature file by its name), another number: the surface itself (FS-2360); the interpolation's number (0, 1, 2, 5). `regheader` needs the surface's volume geometry (`ERROR: volume geometry of input surface is not valid, cannot use regheader`, status 1); a transform is
  made a `register.dat`'s matrix first and inverted then, when the volume is its target.
- `--norm-pointset <surf> <vertex> <dist> <step> <output>`: the vertex and the points of its normal as a point set.
- `--closest-vertex <x> <y> <z> <1|2> <lta|nofile> <surf> <output|nofile>`: the vertex nearest to a point in scanner (1) or tkregister (2) coordinates: its number, distance and position. Prints the transform as it is in the file, then the two matrices, tkregister to tkregister (none without a transform) and scanner to tkregister: `T L`, `L` the transform made scanner to scanner towards the surface and `T` the inverse of
  the surface's tkregister-to-scanner matrix (`specs/freesurfer-surfio.md` §126.2). A vertex farther than 10,000 mm: `-1  10000.0000  0 0 0`, status 0. A surface without a geometry ends with the library's error, `MatrixMultiply(): m2 is null`, status 252, for either kind of coordinates (FS-2364).

## 6. Threads

FreeSurfer samples on one thread (`--profile` and `--v2slabel` on several). The values do not depend on the number of threads.

## 7. The defects (`larmorx_core::defects`)

**What a crash loses** (and in what order the streams stand in a script's log): standard output is written out after each matrix, `Mapping Source Volume onto ...`, `Done mapping volume to surface`, `Done loading source registration surface` and the line of an annotation's name that gets its `.annot`; else at 4,096 bytes, at an error of the library, at the end.

- FS-1978: `sinc` gives every frame the first one's values. FS-1979: `cubic` without `--use-new` gives 0 everywhere. larmorx samples each frame; B-splines in both samplers.
- FS-1980: `--frame 0` writes every frame; larmorx the first.
- FS-1981: with `--use-new` or `--vsm`, `--projfrac`'s value is taken for millimetres and `--projdist`'s for a part of the thickness (not read: 0); larmorx takes each as it says.
- FS-1982: `--nvox` and `--srchit` hold the last point's voxels only when several are averaged; larmorx every point's (the count printed stays the last point's without them).
- FS-1983: `--trghits` crashes (status 139). FS-1984: `--reshape3d` without another target subject crashes. larmorx writes, reshapes.
- FS-1985: a step of 0 or below never ends; `min` above `max` crashes; larmorx: an error, status 1.
- FS-1986: `--v`, `--ref`, `--v2slabel` without all their values: a crash or a volume named `(null)`; larmorx: an error.
- FS-1987: a file's name of 2,000 bytes or more: an abort (status 134); larmorx keeps it.
- FS-1988: `--closest-vertex` with another volume's transform goes on without it, status 0; larmorx ends (status 1).
- FS-1989: `--norm-pointset` with a vertex that is not there: memory; an error in both modes.
- FS-1990, FS-1991, FS-1992: `--projopt` counts a voxel once per point from the 255th vertex on, cuts the volume's values to whole numbers, reads outside the volume (mostly a crash); larmorx: once, as they are, left out.
- FS-1993: a mask's label with a vertex the surface does not have: the rest of the label is taken for outside, status 0; larmorx: an error, status 1.
- FS-1994: `--v2slabel`, `--profile`, `--norm-pointset` with a step that does not lead on never end; an error in both modes.
- FS-2355 to FS-2365 (found by the clean room, 2026-12-25), each where the text above names it: the range keeps its first kind; the last point of a range lost by rounding; `--projopt`'s one frame; (FS-2358) a word that is no number in one of section 5's programs: memory, an error in both modes; a range without a point; `--vol2surf`'s
  other kinds; the derivative's scale; a transform without geometries; files beside the output not written; `--closest-vertex` without a geometry; the second look at the mask. Defaults: the last option's kind; the last point where the steps lead to it; every frame; an error for the empty range, the other kinds and the bare transform; the length
  each normal has in voxels; status 1; the vertex found for tkregister coordinates; no line. `reproduce`: FreeSurfer's.

## 8. Validation plan (for the clean room)

- recon-all's and fMRIPrep's calls on the recorded runs (169 calls: `pctsurfcon`'s two, `label-cortex`'s, fMRIPrep's reference volume on the subject's own and fsaverage5's vertices, a whole series): the official program's status, streams and files.
- Black-box cases on a surface of 482 vertices partly outside a volume of 8 by 7 by 5 voxels and three frames (one voxel not a number, one infinite): every option, the failures.
- Speed at 1, 4 and 8 threads against the official program, alternating; memory against its peak (FreeSurfer keeps a volume as large as the source for the voxels hit, and each step's values beside their sum).
