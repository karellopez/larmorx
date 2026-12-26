# `mris_place_surface` (FreeSurfer 8.2.0): behaviour spec

Status: **complete** (queue items 3.5-07 to 3.5-11, track D as the spec writer, relays 78 to 81): the command line, the
three map modes, the statistics, the volume's preprocessing, the vertices that must not move, the target intensities, the
positioning and the output; §10: the targets on other volumes (`--mmvol`, `--mm-refine`), the point sets, `--fit`,
`--hinge` and `--spring_nzr`. Behaviour, maths, conventions and messages only, for the clean room, which works from this
file, the library modules' specs and black-box runs of the official program:

- `specs/freesurfer-io.md` (volumes, labels), `specs/freesurfer-surfio.md` (surfaces, vertex positions, annotations, the
  conversion of a surface's tkregister RAS to a volume's voxels, the metric properties, the neighbourhoods, the second
  fundamental form, the averages, the thickness, the curvature and area files);
- `specs/freesurfer-volume.md` (the white matter clipped at 110, the bright voxels outside it, masking, trilinear and
  nearest sampling, the smoothed derivative along a direction, morphology), `specs/freesurfer-filter.md` (the distance
  transform), `specs/mris_autodet_gwstats.md` (the statistics and their file);
- `specs/freesurfer-core.md` (the version options, `sscanf`, `atof`, the command-line helpers).

Conventions: as `specs/freesurfer-surfio.md` §1. "Prints" is standard output, "reports" standard error; `%g` six
significant digits. Vertices are taken in increasing order; "unripped" are those that may still move.

recon-all runs it eight times per hemisphere: the white surface twice (`white.preaparc` from `orig`, `white` from
`white.preaparc` with the parcellation), the pial surface (`pial.T1`), and the maps of both (curvature, area) and the
thickness.

## 1. The command line

The version options first (only them: status 0). No argument: the help (the program's own text), status 1. The options in
turn; a flag given fewer values than it needs reports `ERROR: <flag> flag needs <n> argument` (`arguments` when `<n>` is not 1; status 255), an unknown
one `ERROR: Option <arg> unknown` (and, with a single dash, `       Did you really mean -<arg> ?`), status 255. A number
that does not read keeps the variable's value (C's `sscanf`), **but not where it is read as `atof` does: there a word that is no number is 0** (the weights `--intensity`, `--hinge`, `--spring_nzr`, `--spring`,
`--tspring`, `--nspring`, `--curv`; the limits of the statistics below; `--debug-vertex`, `--mm-min-p-grey` and the count of `--mm-refine`). Compared without case: `--help`, `--version`, `--debug` (prints `<n>
<argument>` for each later argument), `--checkopts`, `--nocheckopts`, `--seg`, `--no-seg`, `--wm`, `--invol`, `--stopmask`,
`--mmvol`, `--cover-seg`, `--mm-*`, `--rip-surf`, `--rip-label`, `--rip-overlay`, `--max-cbv-dist`, `--adgws[-in]`,
`--adgws-out`, the weights, `--tps*`, `--location-mov-len`, `--n_averages`, `--subiters`, `--shrink`, `--segvolname`,
`--involname`, `--thickness`, `--curv-map`, `--area-map`, `--fit`, `--threads`, `--nthreads`, `--max-threads[-1]`,
`--alt-border-low`, `--local-max`, `--target`; every other one exactly as written.

**Not named elsewhere in this text:** `--sd <folder>` (prints `using <folder> as SUBJECTS_DIR...` and sets the variable); `--rip-freeze` (247, on by default), and `--no-` before the name of `rip-freeze`, `rip-midline`,
`rip-wmsa`, `rip-lesion`, `rip-bg`, `rip-bg-lof`, `pin-medial-wall`, `first-peak-d1`, `first-peak-d2`, `cbv-zero`, `seg` and `intensity-proc`, each undoing its option where it stands; `--use-aparc` (only with `--s`);
`--mm-weights`: the weights, averages and tolerance's rule of `--mmvol` (§10.4) and the line `Using multi modal weights `, without another volume: the location then pulls towards the places §5 found (a vertex without a target: its own place). On a white surface too: the repulsion is 0.025 there in place of 5, the force from the other surface stays 0. **The limits of the statistics, one by one**: `--white_border_hi`, `--white_border_low` (never used: FS-1555),
`--white_border_low_factor`, `--white_outside_low`, `--white_inside_hi`, `--white_outside_hi`, `--pial_border_hi`, `--pial_border_low`, `--pial_outside_low`, `--pial_inside_hi`, `--pial_outside_hi`; each sets its number where it stands, and an `--adgws-in` after it sets them all again. The help names
`--supiters`, `--max_reductions` and `--stop`: the program does not know them (`ERROR: Option <arg> unknown`).

**`--debug-vertex <n>`: never run the official program with it.** It turns on the diagnostics of a vertex, and FreeSurfer's licence check then prints the licence file. (It prints `Gdiag_no set to <n>` and lines about the vertex at every step, and writes `qcurv.dat` and `v<n>...log` files.)

The options that the sections below do not introduce by name, with their values:

| Option | Values | Effect |
|---|---|---|
| `--white`, `--pial` | | the surface placed (one is needed) |
| `--lh`, `--rh` | | the hemisphere |
| `--adgws` | file | `--adgws-in` |
| `--cover_seg` | volume | `--cover-seg` |
| `--spring`, `--tspring`, `--nspring`, `--curv` | w | the weights of the spring, of its two parts and of the curvature (§9.2) |
| `--white_border_hi`, `--white_border_low`, `--white_inside_hi`, `--white_outside_hi`, `--white_outside_low`, `--pial_border_hi`, `--pial_border_low`, `--pial_inside_hi`, `--pial_outside_hi`, `--pial_outside_low` | x | the limit of that name in place of the statistics' (§5) |
| `--rip-midline`, `--rip-freeze` | | on, as by default (§4) |
| `--no-rip-midline`, `--no-rip-freeze`, `--no-rip-bg`, `--no-rip-bg-lof`, `--no-rip-lesion`, `--no-rip-wmsa` | | off |
| `--no-pin-medial-wall`, `--no-cbv-zero`, `--no-first-peak-d1`, `--no-first-peak-d2` | | takes back the option of the name after `no` |
| `--first-peak-d2` | | §5, step 3 |
| `--no-intensity-proc` | | no preprocessing of the intensity volume (§3) |
| `--use-aparc` | | with `--s`: the parcellation read |
| `--sd` | folder | the folder of the subjects, instead of `SUBJECTS_DIR` |
| `--mm-weights`, `--mm-min-p-grey` | , x | of `--mm-refine` |
| `--debug-vertex` | n | the diagnostic vertex |
| `--max-threads` | | nothing |
| `--max-threads-1`, `--max-threads-minus-1` | | the threads: one less than the machine has |

Files read as their option is met (status 1 when one does not read): `--adgws-in` (prints `ERROR: reading <file>`),
`--pin-medial-wall`, `--stopmask`, `--mm-refine`. The weights print `l_<name> = <%2.3f>` when set.

Starting values: weights intensity 0.2, curvature 1, tangential spring 1, normal spring 0.5 (`--i` sets both springs to
0.3; an option after it can change them), every other 0; averages 4 down to 0 (white) or 16 down to 2 (pial); smoothing 2;
`--max-cbv-dist` 5 mm; 5 averages of the targets; neighbourhood 2; no smoothing of the input.

The checks, each printing `ERROR: <text>` (status 1), in this order: `must specify surface type --white or --pial`; `no
input surface set`; `no output surface set`; `cannot use both --i and --s`; `cannot use both --o and --s`; then with
`--s <subject> <hemi> <in> <out>` the names under `$SUBJECTS_DIR/<subject>` (surf, label with the parcellation asked for
or when the input is `white` or `white.preaparc`, mri; the smoothing off unless the input is `orig`; more below); `must supply a repulse
surface when placing pial surface`; `must spec --white-surf with --pin-medial-wall`; `--cover-seg`'s volume read;
`--fill-lat-vents requires a segmentation`. `--checkopts` ends here, status 0. (The two checks meant for `--mmvol` never
apply.) Without the variable `SUBJECTS_DIR`: `--pin-medial-wall`'s and `--rip-label`'s labels (read as those of a subject without a name) and the midline's search (after its `#FML0#` line) end the program with status 252, with
`error: No such file or directory` **(observed)**.

**`--s` in full (observed)**: `<hemi>` is a word like any other (`xh` looks for `xh.orig`), and `--lh` or `--rh` after it takes its place. The volumes are `<SUBJECTS_DIR>/<subject>/mri/` with the names of `--involname`, `--wm`'s default `wm.mgz` and `--segvolname`; what `--invol`, `--wm` and `--seg` name is dropped, and `--aparc`'s file too: that it was given only makes the subject's parcellation be read, as `--use-aparc` and an input named `white` or `white.preaparc` do
(FS-2258: by default the files given are used, noted). The surface of `--rip-surf` has the parcellation `--aparc` names, read as given, and none without `--aparc`: `--rip-bg` then ends the program (`ERROR: MRISripBasalGanglia(): surface must have annotation`, status 1) although the placed surface has one. The springs are those of a call without `--i`: 1 and 0.5.

## 2. The map modes

Each runs where its option stands and ends the program (status 0; 1 when a file does not read or cannot be written; the
arguments after its own are never looked at). Too few values print `ERROR: usage --<mode> ...` (`--thickness white pial
nbhd_size(20) maxthickness(5) out`, `--curv-map surf nbrs(2) curvature_avgs(10) out`, `--area surf out`), status 1.

- `--curv-map <surface> <nbrs> <averages> <out>`: prints `insurf  <surface>, nbrs <n>, curvature_avgs <n>`; the
  neighbourhood set when `nbrs` is above 1, the metric properties, the second fundamental form, the mean curvature,
  averaged, written as a curvature file.
- `--area-map <surface> <out>`: the metric properties and the vertices' areas written.
- `--thickness <white> <pial> <rings> <max> <out>`: the white positions as the original ones, the pial ones as the
  current; each vertex's thickness is half the sum of the distance from its white position to the nearest pial one and
  from its pial position to the nearest white one, among the vertices within `rings` rings of neighbours whose offset and
  normal point the vertex's own way, each at most `max`.

## 3. The surface and the volumes

Prints the version twice, an empty line, `cd <folder>`, `setenv SUBJECTS_DIR <value>`, the command and an empty line.
Without `--adgws-in` the statistics are detected from the subject (`brain.finalsurfs.mgz`, `wm.mgz`, `<hemi>.orig`).
`--adgws-out` writes them (a file that cannot be made: status 1 at once, without a word **(observed)**). **The file is read by position**: 40 lines `<name> <value>` in the order `specs/mris_autodet_gwstats.md` writes them, each a word
passed over, whatever it says, and a number (the 1st and the 12th whole ones); a line left out shifts every later value by one place, and the values a short file does not reach stay 0, or
their starting values (FS-1478: by default an error; `reproduce` reads as C's `scanf("%*s %lf")` does, a number that does not read leaving its value as it was).
The starting values, by the names of `specs/mris_autodet_gwstats.md` §7: `use_mode` 1, `variablesigma` 3, `std_scale` 1, `adWHITE_MATTER_MEAN` 110, `MAX_WHITE` 120, `MIN_BORDER_WHITE` and `min_border_white` 85, `MAX_BORDER_WHITE` and `max_border_white` 105, `MAX_GRAY` and `max_gray` 95,
`MIN_GRAY_AT_CSF_BORDER` and `min_gray_at_csf_border` 40, `MAX_GRAY_AT_CSF_BORDER` and `max_gray_at_csf_border` 75, `MIN_CSF` and `min_csf` 10, `adMAX_CSF` and `max_csf` 40, `min_gray_at_white_border` 70, `max_scale_down` 0.2, every other 0. **Double** are the ten limits (lines 2 to 11), `std_scale`, `max_gray_scale` and
`max_scale_down`; whole numbers `hemicode` and `use_mode`; **all the others are held in single precision**, the means of the gray and the white matter and `MID_GRAY` among them.

The lines FreeSurfer's library prints (`MRImask(): AllowDiffGeom = 1`, `[INFO] CTABreadFromBinaryV2(): ...` and the like) are there whatever the environment's diagnostics say **(observed)**.

The input surface; with `--blend-surf <w> <surface>` its positions become `w` of the other's and `1 - w` of its own; the
metric properties, the neighbourhood; `--nsmooth <n>` averages of the positions (before the freezing, or after it with
`--smooth-after-rip`: the vertices' normals then stay those from before the smoothing until the next measure, so the first scale's midline and targets see them **(observed)**); its intersections removed; its quality printed (the four lines `Area`, `Corner`, `Edge`,
`Hinge`; the program-level text's §8.9 says what they are after faces were drawn together). The white positions are those of `--white-surf`, or its own; the ones it repels from (`--repulse-surf`) the same
way. `--aparc` gives the annotation (a name without a folder as `specs/freesurfer-surfio.md` §81 makes it; one that does not read: `error: <name>: could not read annotation` after the reader's lines, status 255).

With `--wm` (or `--s`) the intensity volume is preprocessed: with `--restore-255` and the white surface the voxels of 255
are noted (`MRItrack255() nhits = <n>`); the white matter clipped at 110; the bright voxels outside it found; for the
white surface those voxels and their border set to 0, then the noted ones to 110; for the pial surface the border set to
the middle of gray, and two volumes made: the targets' one with the bright voxels at 255 and the positioning's with them
at 0. `--fill-lat-vents <mm> <neighbourhood> <count>` sets the lateral ventricles (4, 43) to 110 and, `round(mm / mean voxel
size)` steps around them, the white matter (2, 41) (exact: the program-level text's §15.1). For a pial surface only the volume `--outvol` writes is filled (and what `--mm-refine` takes for the T1 when none is given), not the two the surface is placed in. `--outvol <file>` writes the volume (for the pial surface the one whose border is the middle of gray, **its bright voxels as they were**); `--outvol-only <file>` writes it, prints `output volume only requested so exiting now` and ends (status 0; it takes the name itself: without one `ERROR: --outvol-only flag needs 1 argument`, status 255 **(observed)**). Both do so only with `--wm` (or `--s`): without it nothing is written and the program goes on. `Replacing 255s with 0s` (§5) is printed, and done, only for a volume of bytes.

## 4. The vertices that must not move

In this order, on the input surface except where said: the vertices at 0.5 or more in `--rip-overlay`; those outside
`--rip-label` (which turns the midline's freeze off); then, on the surface of `--rip-surf` when given (its flags copied
back), the midline (on by default), the basal ganglia (`--rip-bg`) and the segmentation numbers asked for (247 by default;
77, 78, 79 with `--rip-wmsa`; 25, 57 with `--rip-lesion`). `--no-rip` turns the midline, the basal ganglia and the numbers off where it stands: a label or an overlay still counts, and an option after it switches on again. Where one of the last three is asked for and there is no `--seg`: `Ripping frozen voxels`, then `ERROR: need seg for ripping`, status 1; with `--no-rip` neither that line nor the `INFO` line on the surface used. The white surface's midline freeze runs
again (with the numbers' lists) at every scale. A flag once set stays.

**The lines, in their order**: `Ripping frozen voxels`, `Ripping WMSA voxels`, `Ripping Lesion voxels` (the list of numbers is made); the overlay, `Ripping vertices > 0.5 in overlay <file>` (a count of values other than the vertices': `ERROR: dim mismatch bet ov and surf <values> <vertices>`, status 1), `Ripped <n> vertices from
overlay` (all its values of 0.5 or more, whether still already or not); the label, `Ripping vertices not in label <file>`; `ERROR: need seg for ripping`; the ripping surface, `INFO: ripsurf specified but not needed, so ignoring` (nothing asks for it: the step ends here), `Reading in ripping surface <file>` (`ERROR: ripsurf dim mismatch <n> <m>`, status 1),
`Reading in aparc <file> for ripsurf`, or without one `INFO: rip surface needed but not specified, so using input surface`; `Freezing midline and others`; `Ripping BG`; `Ripping segs (eg, WMSA, BG, frozen)`. All of it comes again, after one more `Freezing midline and others`, at every scale of a white surface with the midline and a segmentation.
**The surface of `--rip-surf` is read anew every time**: nothing of it is still, and the target value the midline's search leaves at a vertex (the program-level text's §8.2) is left on that surface, not on the placed one.

**Numbers and basal ganglia**: a vertex is frozen when the segmentation's nearest voxel at some distance along its
normal, from `dmin` to `dmax` by `dstep` (-2, 2, 0.5; `--rip-projection`), is one of them. For the basal ganglia (putamen,
caudate, claustrum, accumbens) only vertices of the medial orbitofrontal, rostral anterior cingulate and insular regions
(and with `--rip-bg-lof` the lateral orbitofrontal) count, unless `--rip-bg-no-annot`. The count printed (`... ripped <n>`) is of the vertices this step froze on the surface it looks at: with `--rip-surf` that surface comes fresh from its file, so those the label had frozen already are counted again; without it they are not.

**Midline**: unripped vertices outside the entorhinal region are marked when, in the segmentation's nearest voxels:

1. outward (0, 0.5, ... 2 mm along the normal, ending at this hemisphere's cortex when beyond 0) a label lies *beside the
   midline*: the other hemisphere's white matter, a lateral or the third ventricle, a vessel, the optic chiasm, choroid
   plexus, caudate, pallidum, thalamus, ventral diencephalon, brain stem, corpus callosum (251 to 255); for the white
   surface also the accumbens, a lesion and hypointensities (77 to 79, 81, 82);
2. (white surface) inward (0 to 2 mm) a lesion or white-matter hypointensity within 1 mm; or the first putamen, accumbens
   or claustrum whose local edge faces mostly the first voxel axis;
3. inward (0 to 2 mm, ending at this hemisphere's white matter or cortex within 1.1 mm) a label beside the midline (a
   lateral ventricle more than 1 mm away ends the search instead), and for the white surface the putamen within 1.1 mm;
4. (white surface) more than half of the 21 points from the vertex along the third surface axis (0 to 10 mm by 0.5) are
   putamen, one of them within 1.5 mm, and the putamen's edge at the vertex faces mostly the second voxel axis.

An edge's direction: over the label's voxels within 3 voxels of the point, each of the six face neighbours with another
label adds the absolute value of its direction; the largest axis of the mean. The marks are dilated and eroded 3 times;
their connected groups with an area of at least 1 mm² are looked at, each in two steps, the second whatever the first did: a group of less than 5 vertices is unmarked (`removing <n>
vertices from ripped group in thread:0`); then, with an annotation, one less than 60 % `unknown` (or without a colour; a vertex that met a lesion or hypointensity does not count as unknown, but among the `<n>`) is unmarked but for those lesion vertices
(`deleting segment <k> with <n> points - only <p>% unknown, v=<first>`; `<k>` counts from 0 the groups of 1 mm² or more only). The marked ones are frozen. **A pial surface** (it needs `--rip-midline`, or no `--rip-label`): 1 without the accumbens, 3 without the putamen, neither 2 nor 4.

## 5. The target intensities

For each scale: averages `n` = 4, 2, 1, 0 (white) or 16, 8, 4, 2 (pial), halved each time, in whole numbers, until 0 is done (white) or while at least 2 (pial) (`--n_averages` the first: 9 gives 9, 4, 2, 1, 0 for a white surface; 0 is as not given; below the last, so below 0 for a white and 1 or less for a pial surface, there is no scale at all), and
the smoothing 2 mm halved each time. The limits come from the statistics (`inside_hi`, `border_hi`, `border_low`,
`outside_low`, `outside_hi` of the surface's kind); the white surface's `border_low` is `f gray_mean + (1 - f) white_mean`,
`f` 1 unless `--white_border_low_factor`. `T` is twice `--max-cbv-dist`.

For each unripped vertex, with `D(d, s)` the volume's derivative along the normal, smoothed at the scale `s`, at `d` mm
outward (voxels of 255 read as 0 there) and `I(d)` the intensity:

1. **The bracket.** From the smoothing of the scale, doubled up to 10 times it until found: inward in steps of half a
   voxel while `D < 0`, `I <= border_hi`, outside `--stopmask` and not further than `T` from the surface it repels from;
   outward likewise while `I >= border_low`. The bracket runs from half a step before the inward end to half a step before
   the outward one; it is found when either direction made a step. Not found at any smoothing: the first is taken.
2. **The search**, every 0.1 mm in the bracket, at the scale's own smoothing: the points whose previous intensity (0.1 mm
   inside) is in `[border_low, inside_hi)`; it ends at a voxel of the other hemisphere's tissue. For the pial surface a
   next intensity below `border_low` makes the next derivative count as 0. A point is a *local maximum* when `|D|` exceeds
   its two neighbours' and `border_low <= I <= border_hi`; it is taken when `I` 1 mm further out is in `[outside_low,
   min(border_hi, outside_hi)]` and it is the first or larger than the last taken. Until one is taken, the largest `|D|`
   with `I` in the border's range and that intensity in range (below `outside_hi`) is kept.
3. `--first-peak-d1` and `-d2` (a pial surface too; exact: the program-level text's §13.6): where the brightest sample is over 1.15 times the target's, the first
   negative peak of the samples' first difference (then of the second) that exceeds 1.5 times the mean around it (7
   samples each way).
4. The pial surface without a local maximum and a target outside: when everything from it to 2 mm further is between
   `outside_hi` and `border_hi`, it is dropped.
5. The vertex's target: the intensity (at least `border_low`), its distance and position. Without one, the smallest
   intensity met; without any, none (an earlier target stays, distance 0).

The targets are averaged 5 times over the vertices that have one. The prints: the arguments, `#SI# ...`, the means, the
shares of local maxima, large gradients and smallest values. (`Finding expansion regions` and its two lines only for a white surface with a segmentation.)

`--alt-border-low <label> <f>` gives the label's vertices their own `border_low`; `--neg-sign` turns the derivative's
sign; `--cbv-zero` sets every target to 0 (every vertex free) at the distance, from -2 to 5 mm by half a voxel, where the
volume is closest to 0; `--cover-seg <seg>` replaces the targets' volume by the signed distance to the hemisphere's
tissue of a segmentation (up to 20 mm; times 100 or, pial, 5 over the voxel size); `--shrink <z>` shrinks, before the second
scale, every triangle larger than the mean area plus `z` deviations to the mean.

## 6. The defects (`larmorx_core::defects`)

FS-1140, FS-1235, FS-1464, FS-1478 to FS-1480, FS-1549 to FS-1560, FS-1860 to FS-1881, FS-2250 to FS-2259: their texts there. FS-2195 (`--mmvol` with `--intensity`: §10.4), FS-2196 (`--tps-vector`'s places: §10.3).

## 7. Threads

FreeSurfer runs the target intensities, the metric properties, the averages of the gradient, the curvature fits and most
of the step (§9.3) on threads (`--threads`), with one answer but for FS-1552 and FS-1861. A clean room gives one answer
for any count.

## 8. Validation plan (for the clean room)

Black-box runs of the official program: `--curv-map`, `--area-map` and `--thickness` on the recorded surfaces; `--outvol-only`
for §3; for §4 and §5 the whole placement (§9), with `--ripflag-out`, `--local-max` and `--target` for the flags, the local
maxima and the targets' positions.

## 9. The positioning

At each scale of §5, `--subiters` times (1), the surface is moved towards its targets. `n` below is the scale's count of
averages (4, 2, 1, 0 or 16, 8, 4, 2), `s` its smoothing. Lengths in mm, in the surface's own coordinates.
**What follows says what is computed; how, operation by operation, so that every bit is FreeSurfer's: `specs/freesurfer-mris-place-surface.md` §8.**

Weights in recon-all's calls: white surface: intensity 0.2, repulsion 5, curvature 1, normal and tangential springs 0.3;
pial surface: intensity 0.2, curvature 1, springs 0.3, repulsion from the other surface 5, repulsion 0. Without
`--repulse` and `--surf-repulse` these two are the surface's kind's; given ones are used (FreeSurfer: FS-1866).

### 9.1 One iteration

At most 100 iterations. The step `dt` starts at 0.5 at every call. An iteration computes a gradient (§9.2), moves the
vertices (§9.3), and measures (§9.4) the root mean square error `r` and the weighted sum of squares `e`, against the last
accepted ones, `r0` and `e0`:

- when `r > r0 - 0.05`, or `100 (e0 - e) / e0 < 0.0001`, `dt` is halved and a count of halvings raised, with the line
  `rms = <r>/<r0>, sse=<e>/<e0>, time step reduction <count> of 3 to <dt>  0 <by e> <by r>`;
- when moreover `r > r0`, `   RMS increased, rejecting step`: the vertices go back, and unless the count is 3 or more the
  same iteration is tried again; its starting direction is then the step just rejected, as it was cut and refused, not
  the gradient (so the new step is at most `dt` times the old one);
- otherwise the step stands.

The iteration ends with `<n>: dt: <dt used>, sse=<e>, rms=<r> (<fall of r>%)`. After the third halving: `  maximum number of
reductions reached, breaking from loop`, and the positioning ends. **The numbering of the steps goes on from one scale to the next** (the first line of each scale is `000` all the same) **(observed**: every recorded placement).

With a location weight (`--location`), `r` is the root mean square distance to the target positions, `e` plays no part
and a step is never rejected; the step is halved only with the multimodal weights' own rule, `(r0 - r) / r0 < 0.0001`.

Prints first: `Entering MRISpositionSurface()`, the largest step, the parameters; then line 000 with the errors at the
start; at the end the minutes.

### 9.2 The gradient

Per unripped vertex, positions and unit normals of the iteration's start (a vertex's normal: the mean direction of its
faces' normals, each of length 1), the terms added in this order:

1. **location**: towards the target position, the whole way or 0.25 mm of it, times the weight;
2. **intensity** (vertices whose target is not negative): along the normal, `weight * clamp(target - I, -5, 5) * sign`. `I`
   is the volume at the vertex; `sign` is +1 where the volume brightens outward, else -1 (0 counts as -1): the difference
   of two means of the volume along the normal, outward and inward, at the distances `k h` up to `2 q`, weighted by
   `exp(-d^2 / (2 q^2))`, `q` the smoothing the target was found with (§5), `h` the smaller of `q / 2` and half a voxel;
3. **repulsion from the other surface** (not for a vertex refused at its last step, §9.3): along the normal, the weight
   times the sum of `(1 - t)^4` over that surface's unripped vertices in the vertex's own cube of 1 mm (cubes aligned to
   whole mm), `t` the height of the vertex over each one's tangent plane; those with `t > 1` do not count, `t` is at least
   -40;
4. **averaged** `n` times: each vertex's gradient becomes the mean of its own and those of its unripped neighbours whose
   gradient does not point away from it (dot product not below 0);
5. **spring**: `weight * m`, `m` the mean offset to the unripped neighbours;
6. **repulsion**: from the unripped vertices in the vertex's cube of 1 mm that are not among its neighbours in use (two
   rings), the mean of `4 / (d + 0.25)^7` times the unit vector away from each, times the weight;
7. **normal spring**: the part of `m` along the normal, times the weight;
8. **curvature**: the least-squares fit of `h = a u^2 + b v^2 + c u + d v + e` to the heights `h` of the neighbours in use
   over the tangent plane (`u`, `v` along two unit vectors in it); `weight * e` along the normal;
9. **tangential spring**: the rest of `m`, times the weight.

### 9.3 The step

A vertex's step is `dt` times its gradient, cut to 0.3 mm. The vertices are then moved **one after the other**, each looking
at where the others are at that moment:

- a neighbour within `m` = 0.01 mm of the vertex (or 1 % of the mean voxel size, if larger: **the voxel sizes the surface file's own volume geometry names**, 1 mm when it has none, not the intensity volume's): the step's part towards it is removed;
- when, with the vertex moved, one of its faces would intersect a face that shares no corner with it, the vertex stays
  where it is and counts as *refused* until a later step moves it.

The order: the surface's bounding box, grown by the steps, is cut into 4 x 4 x 4 equal parts. First, part by part, the
vertices all of whose faces, whatever their corners do in this step, stay more than 2 % of a part's side and `m` more
away from the part's borders; then all the others. Within a group by vertex number. (A vertex of a part never sees another
part's, so the parts can be done in any order or side by side.) **The order is part of the answer**: the result is judged by
equality (`specs/freesurfer-mris-place-surface.md` §5; its §8.6 has the arithmetic).

FS-1861 is a mistake of this step, corrected by default (exactly what each mode does: the program-level text's §8.6, 4). FS-1862 is another, kept in both modes: after a step taken back (its error
rose), the next, shorter try looks for some faces where the step taken back had put them, so two faces can now and then pass
through each other; seeing them brings nothing to the finished surfaces. A clean room keeps it too (equality).

### 9.4 The errors

`r`: the root mean square of target less intensity over the unripped vertices whose target is not negative. `e`: the sum of

- the repulsion's weight times the sum over all pairs as in 6 of `1 / (d + 0.25)^6`, with cubes as wide as the mean distance
  between neighbours in use;
- the spring's weight (`--spring`) times the squared distances to the neighbours, and the tangential spring's times the squared lengths
  of the offsets' tangential parts, each scaled by the surface's area at the call's start over its area now;
- the intensity's weight times the sum of squares of `r`; the location's times that of the squared distances.

The repulsion from the other surface, the normal spring and the curvature do not enter `e`.

### 9.5 After the last scale

`--pin-medial-wall`: the vertices outside the label take the white surface's positions. `Removing intersections`
(`specs/mris_remove_intersection.md`; frozen vertices neither move nor count in the means **(observed**: `specs/freesurfer-mris-place-surface.md` §8.8)). `#ET# mris_place_surface <minutes> minutes`, two empty
lines, `Writing output to <file>`: the surface; `ERROR: writing to <file>` and status 1 when it cannot be written, and
after an STL file has been written. Then `--ripflag-out` (one value a vertex), `--local-max` (a volume of whole numbers, `MRI_INT`: 1 where the target is a local
maximum, §5.2) and `--target` (the surface of the last targets' positions; a vertex that stays where it is has its own place), each announced; `#VMPC# mris_place_surfaces
VmPeak  <kB>`, `mris_place_surface done`, status 0.

### 9.6 Validation plan (for the clean room)

The recorded placements of six heads (both hemispheres, white twice and pial): every coordinate and every line FreeSurfer's
(`specs/freesurfer-mris-place-surface.md` §5, with the open tool); the options recon-all does not give by black-box runs on one
hemisphere, the same way.

### 9.7 FreeSurfer's own variation (observed)

One head's left hemisphere (ds000005, 123,004 vertices), two draws of the changed voxels: the white surface moves by 0.02 mm on
average (95th percentile 0.07 mm, largest 1.7 mm), the pial one by 0.08 mm (0.27 mm, 3.4 mm); more than 93 % of the
vertices move.

## 10. The edges' forces, `--fit`, the point sets, the targets on a T2 or FLAIR volume

### 10.1 The edges' forces: `--hinge <w>`, `--spring_nzr <w>`

Two terms of §9.2, between the spring (5) and the repulsion (6); a weight not above 0 adds nothing. (Exact arithmetic, checked by a model: `specs/freesurfer-mris-place-surface.md` §10; §11 there for the point set, §12 for `--fit`.) They do not enter the
errors of §9.4. An edge has two ends and two faces, each face a third corner.

- **`--spring_nzr`**, first: a spring with a resting length. `L0`: the mean length of the edges none of whose four
  corners is frozen, measured once before the first scale (after the ripping), kept in single precision. Cost: the mean of `(L - L0)^2` over the edges
  with an unfrozen end, times the weight; the gradient of an end `a` at `p_a`: `-2 w / N * sum over its edges of (L - L0) / L
  * (p_a - p_b)`.
- **`--hinge`**: the angle between an edge's two faces. With `c` the dot product of their unit normals (kept within [-1,
  1]), the cost is the mean of `(1 - c)^2` over the `N` edges none of whose four corners is frozen, times the weight; each
  of the four corners moves against the derivative of that sum with respect to its place.

After the averages (term 4) of each gradient, one line each: `#@% <n> spring_nzr cost L0=<%g>, weight=<%g>, cost =
<%14.12f>` and `#@% <n> hinge cost weight=<%g>, cost = <%14.12f>`, `n` the iteration (`%2d`).

An edge of no length or a face of no area gives its corners no number: they stay where they are at that step (FS-1867).

### 10.2 `--fit <surf> <volume> <target surf> <location> <hinge> <spring_nzr> <repulse> <times> <out>`

Runs where the option stands and ends the program (fewer than nine values: `ERROR: usage --fit inputsurf mri targsurf loc
hin nzr rep iters outsurf`, status 1). The surface is moved `<times>` times by §9.1 with only these weights, no averages, at
most 10 iterations each (with a location weight no step is halved or taken back; without one §9.1's rules hold, on targets of 0), a vertex's neighbours in use its one ring; the location's targets are the vertices' own starting
places: the target surface is never read (FS-1869). The volume gives only its voxel size. Prints the four quality lines
(§3), with `<spring_nzr>` above 0 `edge len <%g>` (`L0`, every edge), for each time `#@# nthiter <k>
====================================` and the quality lines after it, and once more at the end. Status 0; a surface or
volume that does not read: FS-1868; a surface that cannot be written: FS-1558.

### 10.3 `--tps <w> <file> <hops> <fill> <by angle> <degrees> <by distance> <mm>`: points the surface should pass through

The file is a JSON point set (`specs/freesurfer-io.md`): `points`, each with `coordinates` `x`, `y`, `z`, and `vox2ras`, `tkreg` for
the surface's own coordinates, anything else for scanner coordinates (converted with the surface's volume geometry).
`loading point set <file>`, then the values as read (`TargetPointSet w=..., npoints=..., ...`). `ERROR: <file> does not exist or is
not readable`, or an empty set (`error: could not read point set`): status 1; not JSON or not a point set: FS-1870.

At every gradient and every error the points are mapped again:

1. each point goes to the unfrozen vertex nearest to it; several points of one vertex are averaged;
2. each such vertex passes its target on to the vertices fewer than `<hops>` links away that are not themselves nearest to
   a point; a vertex that receives several takes their mean (FreeSurfer keeps to the neighbours of the vertices nearest at
   the first mapping: FS-1871);
3. `<fill>` not 0: the vertices so far split the rest of the surface into connected groups; every group but the one of
   largest area is pulled too, each vertex to the target nearest to it;
4. `<by angle>` not 0: a vertex is left out when the line to its target is more than `<degrees>` off its normal's (either
   way);
5. `<by distance>` not 0: a vertex closer than `<mm>` to its target is left out.

Gradient (after term 3 of §9.2): the weight times the unit vector to the target. Error (added to `e`): the weight times the sum
of the squared distances. A weight of 0 does nothing; below 0: FS-1872.

After the last scale, from the last mapping: `--tps-targetpointset <file>` (the targets; `value` the vertex, `count` its points,
`index` from 1), `--tps-vertexpointset` (the vertices where they end; `value` the distance), `--tps-mask` (a volume, 1 at the
vertices pulled), `--tps-vector` (a TrackVis file: ten points from each vertex to its target, voxel size and extent from the
surface's geometry, `intensity` 0), `--tps-patch` (a patch of those vertices and the ones fewer than 3 links away). `--tps-debug`
prints every step of the mapping.

More of these **(observed)**: fewer than eight values print two lines of usage (`--tps weight pointset nhops fill01 angleprune01 AngleDegThresh distprune01 DistMmThresh`, `  also --tps-debug --tps-targetpoinset --tps-vertexpointset --tps-mask --tps-vector --tps-patch`), then the error of §1. A value that does not read keeps its start: 2 rings, filled, by angle, 60 degrees, by distance, 1 mm. `<hops>` of 0 or less: FS-2256.
The line `Positioning Surface: ...` and the settings' line end with `, l_targetpointset=<%2.3f>`. With a weight of 0 the two point sets are written, empty (the other files: FS-1872). In `--tps-vertexpointset` the distances are those of the last mapping, the places those of the surface as it is written. `--tps-mask` is a volume of as many columns as there are vertices, one row, one slice, bytes.

**`--tps-vector`, the places** (FS-2196). FreeSurfer's file, `reproduce`: `x_i = p + i (t - p) / 9` for `i` = 0 to 9 (double), then per axis `(float)(((double)(float)(x_i + c) + 0.5) × s)`, `c` the centre and `s` the voxel size of the surface's volume geometry: scanner millimetres written where a TrackVis file holds voxels. The header is 0 but for `TRACK`, the extent, the voxel sizes, one scalar named `intensity`, `LAS` and the count of tracks: no matrix, version 0, size 0.
freeview, for which it is made, takes a file without a matrix as voxels times `1 / s`, so with voxels of 1 mm (and no reference volume given to it) the lines stand at the surface; with voxels of another size they do not (0.8 × 0.7 × 1.2 mm: 3.6 mm off at 10 mm from the scanner's centre), nor in TrackVis, and other readers refuse the file (nibabel: `Invalid hdr_size: [0] instead of 1000`).
**By default a TrackVis file of version 2 that every reader places alike**: the header's `vox_to_ras` holds the surface's volume geometry's matrix from voxels to scanner millimetres, `voxel_order` the letters of its axes (`LIA` for a conformed head), `version` 2, `hdr_size` 1000, the rest as above; each place is `(voxel + 0.5) × s` (float), `voxel` the place in that volume's voxels (double). Checked with a file made so: nibabel and freeview's own sums give the places back within 5e-6 mm for both voxel sizes.

### 10.4 `--mmvol <volume> T2|FLAIR`: the pial surface's targets on a second contrast

recon-all's `-T2pial` and `-FLAIRpial` (fMRIPrep's too when it has a T2w image): the pial surface from `pial.T1`, the white
surface given. It sets `--pial` and, unless given: intensity 0, location 0.5, repulsion 0.025, normal spring 1, curvature 0.5,
averages from 4 down to 2, and the tolerance's rule of `--location`. The targets of §5 are not made (with `--intensity` above 0 the vertices' target values are the second volume's at their target places: the program-level text's §9.7); at each scale, for
each unfrozen vertex `p` with its white place `q`:

**The cortex's range.** From the voxels of the segmentation's cortex (either hemisphere) in the cube of 7 mm around `p`; for a
T2, cortex whose T1 is more than T2 / 1.1 is not counted. Their histogram (bins of about 1 between the cube's darkest and
brightest voxel) smoothed with a Gaussian of 4 bins; `P` its peak, `h(P)` its height, `m` and `s` the mean and width of a
Gaussian fitted to its middle.

| | T2 | FLAIR |
|---|---|---|
| darkest inside | first bin down from `P` under `0.1 h(P)`, at most `m - s`, at least 110 | first bin down under `0.01 h(P)`, at least 50 |
| brightest inside | first bin up under `0.01 h(P)`, at least `m + 2 s`, at most 300 | 200 |
| darkest outside | first bin down under `0.5 h(P)`, at most 130 | first bin down under `0.5 h(P)`, at least 10 |
| brightest outside | first bin up under `0.5 h(P)`, at most 300 | 50 |

(110, 300, 130, 300 and 50, 200, 10, 50: `--mm_min_inside`, `--mm_max_inside`, `--mm_min_outside`, `--mm_max_outside`, after
`--mmvol`.) A FLAIR's two lower bounds are 20 higher where the cerebellum's cortex is within 3 voxels. A limit never reached
going up stays the previous vertex's.

**The exact arithmetic, checked by a model on a recorded head: `specs/freesurfer-mris-place-surface.md` §9**; the outline here.

**Inside**: from `q` towards `p`, from 0.5 mm (or half the way), every 0.1 mm (at most half a voxel), at the places more than 1 mm
outside the white surface: the first whose intensity leaves [darkest, brightest inside] is the end of the cortex. Dark
values above three quarters of the darkest outside do not count before a value has reached the darkest inside; nor do intensities of 0 or less. It also ends
at a voxel of the other hemisphere; for a T2, more than 1 voxel from the white surface, where the intensity falls (from the place before) below `m - 2 s`,
or rises above `m + 2 s` and is under the darkest inside 1 mm further. A line that comes back into the white surface ends the search without an end. The target: that place, half a step back.

**Outside**, when nothing ended it inside: from `p` along its normal (of the surface smoothed twice), every 0.1 mm to 3 mm,
once outside the white surface. It ends at an intensity above the brightest inside, or under the darkest inside more than
1.2 mm from the white surface; at the other hemisphere's tissue; at an unlabelled voxel no farther from the other
hemisphere's cortex than from its own (0.1 mm); where the distance to the pial surface falls by more than a step (no target if
the intensity is still within the outside range). It is given up when the line comes back to the pial or the white surface
or meets the cerebellum's cortex. The target: the step before the end (0.1 mm inwards, when the first place ends it). Given up or no end within 3 mm: 0.5 mm outwards when
the volume there lies within the outside range and the voxel is not the cerebellum's or the other hemisphere's; else where the vertex is
(where the input pial surface was, if no scale has found a target for it).

Distances to surfaces: signed maps on a grid of half a voxel, linearly interpolated. A clean room may make them otherwise.

Without `--seg`, with volumes of other sizes or an unsupported type: FS-1875. The last line: `<n> surface locations found to
contain inconsistent values (<n> in, <n> out)`.

### 10.5 Validation (for the clean room)

10.1 and 10.3 against black-box runs on one head: the distance between the surfaces beside §9.7's; `--fit` likewise. 10.4 with a T2
volume: the targets (`--target`) and the surface, beside FreeSurfer's own with 1 % of the T2's voxels changed by 1.

### 10.6 `--mm-refine <n> <kind> <volume> ...`: the pial surface's targets on several volumes

`<n>` pairs, `<kind>` `T1`, `T2` or `FLAIR` (any case; another: `ERROR: mmvol must be either t2 or flair weighted`, status 1); of two
of one kind the last counts. No pipeline of FreeSurfer's or fMRIPrep's calls it. Sets `--pial` and the weights, averages and
tolerance's rule of `--mmvol` (§10.4), and is used instead of it when both are given. `--mm-min-p-grey <g>` (20): `P = 10^-g` and
`Q = 10^(-g / 3)` (the third in single precision). Needs `--seg` (labels of `aseg` or `aparc+aseg`) and volumes of the input volume's size (FS-1877).

At each scale, before the positioning (every operation, exact: the program-level text's §16; the outline here):

**The white matter and the vessels**, two volumes of 0 and 1. With a T2 (else a FLAIR) volume of intensity `b`, and `a` the T1 volume's
(the input volume's when no T1 is given): white matter where `1.3 a > b`, `a + b >= 180`, `a > 80` and `b > 80`; a vessel where (`k a > b` and
`a + b < 180`), or both are under `m`, or both above 110; `k` 1.4 and `m` 80 for a T2, 1 and 50 for a FLAIR. With a T1 alone: white matter
where the segmentation is 2 or 41, no vessels.

**Each vertex's cortex**, for each volume: the intensities at a half, a quarter and a sixth of the way from the vertex `p` to its
white place `q`, those between 30 and 300 where the white matter's volume is under 0.3, of the vertex and of all those up to nine links
away: their mean `M` and standard deviation `s`.

**Which vertices move.** A vertex is frozen (it keeps its place) unless both hold:

- it is more than 1 mm from `q`;
- of the four points 0.5, 1, 1.5 and 2 mm along its normal, at least one is nearest to one of its neighbours (one link), to vertex 0, or to
  nothing within about 10 mm: with none, another fold lies just ahead. The vertex itself is not looked at, nor the vertices frozen before the
  scale (§4, or the scale before), nor those frozen so far in this pass, vertices in increasing order (FS-1879).

**The line.** From `p`, in the first volume's voxels (T1, T2, FLAIR in that order), along the normal there (unit length in voxels):
places `i` = 0, 1, ... at `(i - 12) * 0.4` voxels, read to `i` = 24, and on (to 60) while the place before has a likeness above `P`; two
places in a row of likeness 0 after one above 0.5 end it. At each place: the slope `S`, the mean over the volumes of the absolute smoothed
derivative along the normal (scale 0.3); the likeness `L`, the sum over the volumes of `(1 - w) exp(-(v - M)^2 / (2 s))`, `v` the volume's
intensity and `w` the white matter's there (linear interpolation; `s`, not its square: FS-1881); `w`, the vessels' value `u` and the nearest
label.

**The target.** From `i` = 1 to 12, and on while the place before has a likeness above `P` (to 59), keep the best slope so far (0 at first,
the target `p` itself). At each place:

- *a structure is met*: the label is 8, 16, 17, 47 or 53; or it is not 2 or 41, `w < 0.1` here, and at the next place `u > 0.1` and `w < 0.01`;
- else *the other hemisphere is met*: the next label and the last label that was not 0 are both above 1000 and more than 900 apart, or are 3
  and 42;
- the place is looked at when its slope beats the best and its likeness is above `P`; or a structure is met; or the other hemisphere is, and
  1.5 times the slope beats the best, or the best is under 5 with fewer than three places of label 0 since the last label;
- looked at, it becomes the target when its label is not 2 or 41 and either the cortex ends well inside it (going back from it, the
  likeness never falls and no vessel, `u >= 0.1`, is met, until a place of likeness above `Q` or the line's start; a place above `Q` just before the first fall counts too), or a structure is met
  and the likeness just inside is above 0.0001;
- a structure or the other hemisphere ends the search.

What lies past the places read counts as 0 (FreeSurfer finds there what earlier vertices left: FS-1878).

Then `<out>.target` is written, the surface with its vertices at their targets (each scale writes over it; FS-1558), and the surface is
positioned towards them (§9, `--location`).

Prints, after `Computing pial target locations using multimodal (<c>)`: `UseMMRefine, num vols<n>`; `<c> 2 flair` (`c` 1 with a T2, 2 with a
FLAIR, -1 with neither); each kind's number (T1 0, T2 1, FLAIR 2); ` getTarget `, ` number of steps 12`, ` step 0.4`, ` gradient sigma 0.3`,
` Min P Grey  <g>`, ` min p <P> <Q>`, ` ps size 61 images size <n>`, ` holi `; for each volume ` hi ` and ` ah <x> 0` (FS-1880).

**The option itself (observed)**: each pair prints `<number> <T1|T2|FLAIR> <file>` where it stands. `<c>` is `--mmvol`'s contrast when that is given too, else -1. A volume that does not read, none at all (`--mm-refine 0`) and fewer pairs than `<n>` crash FreeSurfer (status 139): an error by default, naming the file or the count, status 1.

Validation: a head with a T1 and a T2 or FLAIR volume beside the official program: the surface and `<out>.target`, every coordinate (the model of §16 gives both).
