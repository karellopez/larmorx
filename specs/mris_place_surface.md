# `mris_place_surface` (FreeSurfer 8.2.0): behaviour spec

Status: **in part** (queue items 3.5-07 to 3.5-11, track D as the spec writer): the command line, the three map modes, the
statistics, the volume's preprocessing, the vertices that must not move and the target intensities (relay 78); the
positioning itself, the multimodal targets and the point sets follow (§9). Behaviour, maths, conventions and messages
only, for the clean room, which works from this file, the library modules' specs and black-box runs of the official
program:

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
turn; a flag given fewer values than it needs reports `ERROR: <flag> flag needs <n> argument(s)` (status 255), an unknown
one `ERROR: Option <arg> unknown` (and, with a single dash, `       Did you really mean -<arg> ?`), status 255. A number
that does not read keeps the variable's value. Compared without case: `--help`, `--version`, `--debug` (prints `<n>
<argument>` for each later argument), `--checkopts`, `--nocheckopts`, `--seg`, `--no-seg`, `--wm`, `--invol`, `--stopmask`,
`--mmvol`, `--cover-seg`, `--mm-*`, `--rip-surf`, `--rip-label`, `--rip-overlay`, `--max-cbv-dist`, `--adgws[-in]`,
`--adgws-out`, the weights, `--tps*`, `--location-mov-len`, `--n_averages`, `--subiters`, `--shrink`, `--segvolname`,
`--involname`, `--thickness`, `--curv-map`, `--area-map`, `--fit`, `--threads`, `--nthreads`, `--max-threads[-1]`,
`--alt-border-low`, `--local-max`, `--target`; every other one exactly as written.

Files read as their option is met (status 1 when one does not read): `--adgws-in` (prints `ERROR: reading <file>`),
`--pin-medial-wall`, `--stopmask`, `--mm-refine`. The weights print `l_<name> = <%2.3f>` when set.

Starting values: weights intensity 0.2, curvature 1, tangential spring 1, normal spring 0.5 (`--i` sets both springs to
0.3; an option after it can change them), every other 0; averages 4 down to 0 (white) or 16 down to 2 (pial); smoothing 2;
`--max-cbv-dist` 5 mm; 5 averages of the targets; neighbourhood 2; no smoothing of the input.

The checks, each printing `ERROR: <text>` (status 1), in this order: `must specify surface type --white or --pial`; `no
input surface set`; `no output surface set`; `cannot use both --i and --s`; `cannot use both --o and --s`; then with
`--s <subject> <hemi> <in> <out>` the names under `$SUBJECTS_DIR/<subject>` (surf, label with the parcellation asked for
or when the input is `white` or `white.preaparc`, mri; the smoothing off unless the input is `orig`); `must supply a repulse
surface when placing pial surface`; `must spec --white-surf with --pin-medial-wall`; `--cover-seg`'s volume read;
`--fill-lat-vents requires a segmentation`. `--checkopts` ends here, status 0. (The two checks meant for `--mmvol` never
apply.)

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
`--adgws-out` writes them.

The input surface; with `--blend-surf <w> <surface>` its positions become `w` of the other's and `1 - w` of its own; the
metric properties, the neighbourhood; `--nsmooth <n>` averages of the positions (before the freezing, or after it with
`--smooth-after-rip`); its intersections removed; its quality printed (the four lines `Area`, `Corner`, `Edge`,
`Hinge`). The white positions are those of `--white-surf`, or its own; the ones it repels from (`--repulse-surf`) the same
way. `--aparc` gives the annotation.

With `--wm` (or `--s`) the intensity volume is preprocessed: with `--restore-255` and the white surface the voxels of 255
are noted (`MRItrack255() nhits = <n>`); the white matter clipped at 110; the bright voxels outside it found; for the
white surface those voxels and their border set to 0, then the noted ones to 110; for the pial surface the border set to
the middle of gray, and two volumes made: the targets' one with the bright voxels at 255 and the positioning's with them
at 0. `--fill-lat-vents <mm> <neighbourhood> <count>` sets the lateral ventricles (4, 43) to 110 and, `round(mm / mean voxel
size)` steps around them, the white matter (2, 41). `--outvol` writes the volume, `--outvol-only` then ends (status 0).

## 4. The vertices that must not move

In this order, on the input surface except where said: the vertices at 0.5 or more in `--rip-overlay`; those outside
`--rip-label` (which turns the midline's freeze off); then, on the surface of `--rip-surf` when given (its flags copied
back), the midline (on by default), the basal ganglia (`--rip-bg`) and the segmentation numbers asked for (247 by default;
77, 78, 79 with `--rip-wmsa`; 25, 57 with `--rip-lesion`). `--no-rip` turns all off. The white surface's midline freeze runs
again (with the numbers' lists) at every scale. A flag once set stays.

**Numbers and basal ganglia**: a vertex is frozen when the segmentation's nearest voxel at some distance along its
normal, from `dmin` to `dmax` by `dstep` (-2, 2, 0.5; `--rip-projection`), is one of them. For the basal ganglia (putamen,
caudate, claustrum, accumbens) only vertices of the medial orbitofrontal, rostral anterior cingulate and insular regions
(and with `--rip-bg-lof` the lateral orbitofrontal) count, unless `--rip-bg-no-annot`.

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
their connected groups with an area of at least 1 mm² are looked at: less than 5 vertices are unmarked (`removing <n>
vertices from ripped group in thread:0`), and with an annotation those less than 60 % `unknown` (or without a colour)
(`deleting segment <k> with <n> points - only <p>% unknown, v=<first>`), lesion vertices apart. The marked ones are frozen.

## 5. The target intensities

For each scale: averages `n` = 4, 2, 1, 0 (white) or 16, 8, 4, 2 (pial), halved each time (`--n_averages` the first), and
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
3. `--first-peak-d1` and `-d2` (the white surface): where the brightest sample is over 1.15 times the target's, the first
   negative peak of the samples' first difference (then of the second) that exceeds 1.5 times the mean around it (7
   samples each way).
4. The pial surface without a local maximum and a target outside: when everything from it to 2 mm further is between
   `outside_hi` and `border_hi`, it is dropped.
5. The vertex's target: the intensity (at least `border_low`), its distance and position. Without one, the smallest
   intensity met; without any, none (an earlier target stays, distance 0).

The targets are averaged 5 times over the vertices that have one. The prints: the arguments, `#SI# ...`, the means, the
shares of local maxima, large gradients and smallest values.

`--alt-border-low <label> <f>` gives the label's vertices their own `border_low`; `--neg-sign` turns the derivative's
sign; `--cbv-zero` sets every target to 0 (every vertex free) at the distance, from -2 to 5 mm by half a voxel, where the
volume is closest to 0; `--cover-seg <seg>` replaces the targets' volume by the signed distance to the hemisphere's
tissue of a segmentation (up to 20 mm; times 100 or, pial, 5 over the voxel size); `--shrink <z>` shrinks, before the second
scale, every triangle larger than the mean area plus `z` deviations to the mean.

## 6. The defects (`larmorx_core::defects`)

FS-1140, FS-1235, FS-1464, FS-1478 to FS-1480, FS-1549 to FS-1560, FS-1860: their texts there.

## 7. Threads

FreeSurfer runs the target intensities and the metric properties on threads (`--threads`), with one answer but for
FS-1552. A clean room gives one answer for any count.

## 8. Validation plan (for the clean room)

Black-box runs of the official program: `--curv-map`, `--area-map` and `--thickness` on the recorded surfaces; `--outvol-only`
for §3; for §4 and §5 the whole placement (§9), with `--ripflag-out`, `--local-max` and `--target` for the flags, the local
maxima and the targets' positions.

## 9. The positioning

To be written with the replica's (relays 79 and 80).
