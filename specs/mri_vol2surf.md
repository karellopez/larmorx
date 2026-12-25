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

A missing value reports `ERROR: <option> flag needs <n> argument(s)`, status 255; an unknown option `ERROR: Option <option> unknown` (with one dash also `       Did you really mean -<option> ?`), status 255. A number that cannot be read changes nothing.
The checks, status 1, in order (the exact words are the program's): no volume; no registration; a format that cannot be told; no output; no hemisphere; `--icoorder` without `--trgsubject ico`, or the reverse.
A seed below 0 comes from the clock.

## 2. The run

1. Prints its settings, one a line (`srcvol = ...` to `GetProjMax = ...`), then `INFO: float2int code = <0|1|2>`.
2. The volume read and made `float` (`INFO: changing type to float`, `Done loading volume`), or `Synthesizing, seed = <n>`: normal numbers from the C library's 48-bit generator, frames outermost.
3. The registration `R` (a surface's coordinates to the volume's tkregister coordinates). A file: its subject; a transform with both geometries prints `Input reg is LTA` and is inverted when the volume is its target (`Inverting LTA`), refused when it is neither
   (`ERROR: source volume is neither source nor target of the registration`); else `Input reg is register.dat`, with a warning when the voxel sizes differ by more than 0.001. From the headers: `Computing registration from header.`
4. `--rot`, `--trans`; `--frame` past the last frame ends it (`ERROR: frame = <n>, input volume limits to < <frames>`); `--fixtkreg` with `tkreg` makes the registration one for rounding. The matrix is printed between two lines `-------- original matrix -----------`.
5. The shift map (of the volume's size), the volume smoothed (Gaussian of `fwhm / sqrt(ln 256)`), the label, the surface, the thickness (when a point is a part of it) read, each named.
6. `Projecting <min> <max> <step>`: the points `min`, `min + step`, ... up to `max`, added in `float`; for each: `%2d <point> <min> <max>`, `using old` (or `using new`, with `--vsm-reg` also `using vsmreg`), the values of section 3. The first point's values, then the
   sum or the largest (a value that is not a number: `a < b ? b : a`); the mean is the sum times `1/n` (double, stored as `float`). A vertex outside the volume counts as 0 in the mean.
7. `Number of source voxels hit = <n>`: the voxels with at least one vertex at the last point.
8. Another target: the two registrations read; the values by nearest vertices (`nnfr`: every source vertex used); prints the counts.
9. Smoothing on the output's surface; `--scale`; `--frame`; the mask.
10. A paint file: the first frame (or `--frame`'s), the values that are not 0.
11. Else the output: a volume of one row with the source's header, voxel sizes 1; the source's colour table when it has one.
12. `--reshape`: `n / f` columns and `f` slices, `f`: `--rf`, or 6 for an icosahedron, or the prime factor of `n` nearest to `--rft` (20) (ANALYZE, NIfTI: the largest below 32768); `INFO: nvertices is prime, cannot reshape` when `f` is `n`. `--reshape3d`: 42 x 47 x 83, for 163842 vertices.
13. Prints `mri_vol2surf done`; status 0. What cannot be read or written: a line that names it, status 1 (a surface or a label: status 1 with `mri_vol2surf: could not read surface <file>`).

## 3. A point's value

- The point: `x + d n` in `float` (`d` the distance, or the part times the thickness; the vertex itself for 0), through `inverse(T) R` (`T` the volume's voxels to tkregister coordinates; 4 x 4 in `float`, the sums in `float`, row by row) to voxels.
- The voxel: rounded (half away from 0), or `floor` of each, or `tkreg` (floor, ceiling, floor). A point whose voxel is outside the volume: 0.
- `nearest`: that voxel; `trilinear`: the eight voxels around the point (clamped to the volume), in double; `sinc`: half width 5; `cubic`: B-splines of order 3.
- With a shift map: the four voxels around the point in its slice (`floor` in column and row, the rounded slice) must exist and all be something other than 0 in the map, else 0; the map's trilinear value there, times the sign of the axis, added along the axis (1 column,
  2 row, 3 slice); a shift of 0 gives 0; `--vsm-reg`'s voxel-to-voxel matrix applied; the voxel taken again.

## 4. `--projopt`

Ten points per vertex, from 1 mm inside to 0.1 mm beyond the thickness (steps in `float`), each a voxel by rounding. For each vertex the voxels of its own points and its neighbours', first of one link, then two, then three, until there are at least 6 voxels, 3 of them with grey
matter, and two rings were read; else `GM estimation at vno <n> couldn't find enough samples` and -1. The unknowns: grey, white matter, fluid (only grey when no voxel has white matter; grey and white when none has fluid); the pseudo-inverse of the parts
(`<stem>.gm.mgz`, `.wm.mgz`, `.csf.mgz`) times the values; the grey matter's intensity is the output.

## 5. The programs of their own

- `--v2slabel <seg> <surf> <in> <out> <step> <map|ignore> <output> <profile|ignore>`: the segmentation (nearest voxel) at every step from `-in` to `out` (times the map's value at the vertex); the label is the first above 0 from the step nearest to 0 outwards, else from it inwards (the first
  step of all is never looked at).
- `--profile <surf> <vol> <dist> <step> <sigma> <interp> <output>`: the values from `-dist` to `dist`, a frame each (a step of 0 or below: half a voxel); with sigma at or above 0 the derivative along the normal; the output's repetition time is the step.
- `--vol2surf <vol> <surf> <0|1> <d> <map> <lta|regheader> <vsm|novsm> <interp> <output>`: section 3 with the second sampler; 0 a distance, 1 a part of the map; the interpolation's number (0, 1, 2, 5).
- `--norm-pointset <surf> <vertex> <dist> <step> <output>`: the vertex and the points of its normal as a point set.
- `--closest-vertex <x> <y> <z> <1|2> <lta|nofile> <surf> <output|nofile>`: the vertex nearest to a point in scanner (1) or tkregister (2) coordinates: its number, distance and position.

## 6. Threads

FreeSurfer samples on one thread (`--profile` and `--v2slabel` on several). The values do not depend on the number of threads.

## 7. The defects (`larmorx_core::defects`)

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

## 8. Validation plan (for the clean room)

- recon-all's and fMRIPrep's calls on the recorded runs (169 calls: `pctsurfcon`'s two, `label-cortex`'s, fMRIPrep's reference volume on the subject's own and fsaverage5's vertices, a whole series): the official program's status, streams and files.
- Black-box cases on a surface of 482 vertices partly outside a volume of 8 by 7 by 5 voxels and three frames (one voxel not a number, one infinite): every option, the failures.
- Speed at 1, 4 and 8 threads against the official program, alternating; memory against its peak (FreeSurfer keeps a volume as large as the source for the voxels hit, and each step's values beside their sum).
