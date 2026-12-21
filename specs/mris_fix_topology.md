# `mris_fix_topology` (FreeSurfer 8.2.0): behaviour spec

Status: IN PROGRESS (queue items 3.4-09 and 3.4-18 to 3.4-24; relay 72 of track C wrote §1 to §6, the parts the
replica has ported and checked; the searches, the retessellation and the end follow in later relays). Written by the
replica's author (track C) as the spec writer: behaviour, maths, conventions and messages, for the clean room, which
works from this file, the library modules' specs and black-box runs of the official program only:

- `specs/freesurfer-surfio.md`: reading a surface with room to grow (§86), saved coordinates and vertex positions (§23,
  §25), the neighbourhood sizes (§88), the metric properties (§38 to §45), the second fundamental form (§103), the
  surface-RAS-to-voxel conversion (§113), curvature files by name (§122), the surface hash table and overlapping faces
  (§136, §158), whether two edges cross on the sphere (§36), the projections onto a sphere (§152);
- `specs/freesurfer-volume.md`: reading a volume, a volume's value range and scaling, trilinear and nearest sampling,
  the sampled gradient;
- `specs/freesurfer-core.md`: histograms (allocation, clearing, copying, smoothing), the error lines (`ErrorExit`:
  the message, status as the code says), `nint`.

Conventions: as `specs/freesurfer-surfio.md` §1: `float` arithmetic is single precision with one rounding per
operation in the order written, `double` likewise, no fused operations; "(float)" or "(double)" marks the precision of
an expression where it matters; a `float` widened to `double` is exact. `log` of a `double` is the C library's `log`;
`log` of a `float` is the C library's `logf` (larmorx: correctly rounded by default; glibc 2.35's bits in `reproduce`).
"Prints" is standard output (buffered: a pipe or file gets it in 4,096-byte blocks and at the end), "reports" is
standard error (unbuffered). **(observed)** marks text taken from runs of the official program.

recon-all runs it twice per subject (both streams): `mris_fix_topology -threads 1 -mgz -sphere qsphere.nofix -inflated
inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 <subject> <hemi>` (with `-diagonly` when asked for
the defect files only).

## 1. The command line

`mris_fix_topology [options] <subject> <hemi>`. First the version options (`--version`, `--all-info` alone: their
text, status 0). Then options while the next argument starts with `-`; an option's name is the argument without its
first `-`, compared without case. Each reports what it sets (on standard error unless "prints" is said); values are
read with C's `atoi`, `atof`, `atol` (a value that is not a number reads as its numeric prefix, or 0):

| Option | Values | Effect and text |
|---|---|---|
| `-help`, `-usage` (given as `--help`, `--usage`) | | the help printed, status 1 |
| `-version` (`--version` among other options) | | the version reported, status 1 |
| `name`, `sphere` | name | the sphere's name; `reading spherical homeomorphism from '<name>'` |
| `inflated` | name | `reading inflated coordinates from '<name>'` |
| `wm` | name | `reading wm segmentation from '<name>'` |
| `orig` | name | `reading original coordinates from '<name>'` |
| `defect` | name | the defect files' base name; prints `defect basename set to '<name>'` |
| `out` | name | the output's name; prints `writing corrected surface to '<name>'` |
| `brain` | name | `using '<name>' as brain volume` |
| `surf` | name | the surfaces' folder; `using '<name>' instead of surf subdirectory` |
| `verbose`, `verbose_low`, `warnings`, `errors` | | verbose mode 1, 2, 3, 4: `verbose mode on (default mode)`, `verbose mode on (default+low mode)`, `verbose mode on (medium mode): printing warnings`, `verbose mode on (high mode): exiting when warnings appear` |
| `sphere_smooth` | n | rounds of smoothing on the sphere (5); `smoothing spherical representation for <n> iterations` |
| `rusage` | one value | skipped |
| `int` | | the final self-intersection removal off |
| `movie` | | `movie mode on` |
| `intersect` | n | `check if the final surface self-intersects` when not 0 |
| `mappings` | n | `generate several different mappings` when not 0 |
| `correct_defect` | n | `correct defect <n> only` |
| `mri`, `curv`, `qcurv`, `unmri` | x | the weights (1, 1, 1, 1): `setting l_mri = <x %2.2f>` (and `l_curv`, `l_qcurv`, `l_unmri`); `unmri` also sets the volume resolution to 2 when it is below 1 |
| `vol` | n | the volume resolution (n, or 2 when n < 1); `setting the volume resolution to <n>` |
| `patches` | n | patches per generation (10); `using <n> defect patches/generation...` |
| `generations` | n | generations without change (10); `terminating evolution after <n> generations without change...` |
| `niters` | n | `stopping genetic algorithm after <n> iterations` |
| `ga`, `optimize` | | the genetic search with its settings (keep 0, eliminate 1, ordering 0, selection 1, smooth 2, match 1, resolution 2, weights 1, 1, 1, 10), soap-bubble rounds 0, no vertices added after; `using genetic algorithm with optimized parameters` (`ga`) or `using optimized parameters` |
| `match` | n | `match patch onto surface using local intensities` (n not 0) or `do not match patch onto surface using local intensities` |
| `smooth` | n | `smooth patch with mode <n>` or `do not smooth patch` |
| `select` | n | `using qsphere to infer potential solutions` or `random initial selection` |
| `save` | folder, n | `save results in folder <folder> for the patch <n>` (n >= 0) or `... for all patches` |
| `genetic` | | the genetic search (resolution 2 if not above 0); `using genetic algorithm` |
| `random` | n | the random search with n iterations; `using random search with <n> iterations to retessellate` |
| `variable` | n | `ordering dependant final number of vertices` or `keeping all vertices in ordered retessellation` |
| `eliminate` | n | `eliminate the less used vertices during search` or `keep all vertices during search` |
| `keep` | n | `keep every vertex in the defect before search` or `select defective vertices in each defect before search` |
| `edge_table` | n | `use precomputed edge table` or `do not use precomputed edge table` |
| `diag` | | prints `saving diagnostic information....`; the diagnostic files on |
| `diagonly` | | prints `saving diagnostic information and exiting....`; the diagnostic files on and the program ends after the defect files (§3, status 0) |
| `sdir` | folder | the subjects folder; `using <folder> as subjects_dir` |
| `wi` | | the corrected inflated surface also written; `writing fixed inflated coordinates to <inflated name>` |
| `suffix` | text | `adding suffix '<text>' to output names` |
| `add`, `noadd` | | vertices added after the retessellation (on by default) or not: `adding vertices after retessellation`, `not adding vertices after retessellation` |
| `openmp`, `threads` | n | the threads; `Setting OMP_NUM_THREADS=<n>` |
| `seed` | n | the random generator's seed; `setting seed for random number genererator to <n>` (sic) |
| `mgz`, `nomgz` | | prints `INFO: assuming .mgz format` / `INFO: assuming no .mgz format` (volumes named with or without `.mgz`; with by default) |
| any other starting with `S`/`s` | n | soap-bubble rounds (5); prints `smoothing corrected surface for <n> iterations` |
| starting with `?`, `H`, `U` | | the help, status 1 |
| starting with `V` | n | the diagnostic vertex |
| anything else | | `unknown option <argument>` and the help, status 1 |

No argument left after the options: the help, status 1. Then the parameters are reported (§1.1), the version printed
twice (`8.2.0` and `  8.2.0`), and standard output flushed.

**1.1 The parameters** (standard error): an empty line, 61 `*`, `Topology Correction Parameters`; then for the greedy
search `retessellation mode :          greedy search`, the random one `retessellation mode :          random search`,
the genetic one `retessellation mode:           genetic search`, `number of patches/generation : <n>`, `number of
generations :        <n>`, (`stopping after <n> iterations` when the iteration count is above 0), `surface mri
loglikelihood coefficient :         <l_mri %1.1f>`, `volume mri loglikelihood coefficient :          <l_unmri %1.1f>`,
`normal dot loglikelihood coefficient :          <l_curv %2.1f>`, `quadratic curvature loglikelihood coefficient :
<l_qcurv %2.1f>`, `volume resolution :                             <n>`, `eliminate vertices during search :
<n>`, `initial patch selection :                       <n>` (the weights printed as `float`s); then for all: `select
all defect vertices :                    <keep>`, `ordering dependant retessellation:              <n>`, `use
precomputed edge table :                    <n>`, `smooth retessellated patch :                    <n>`, `match
retessellated patch :                     <n>`, `verbose mode :                                  <n>`, an empty line
and the 61 stars. (The exact spacing **(observed)** in any recon-all log.)

## 2. The inputs

The subjects folder is `-sdir`'s or `SUBJECTS_DIR` (missing: `mris_fix_topology: SUBJECTS_DIR not defined in
environment.`, status 1 through the error line). Names are built in 1,024-byte buffers: a name of 1,024 bytes or more
is cut to 1,023 with `main: Truncation on line <n>` reported (lines 192, 214, 237, 299, 309 for the sphere, the brain,
the white matter, the inflated output and the output).

1. Prints `reading input surface <sdir>/<subject>/<surf>/<hemi>.<sphere>...`; the surface read with room for 10 %
   more vertices and faces (`specs/freesurfer-surfio.md` §86; none: `mris_fix_topology: could not read input surface
   <file>`, status 1); the command line added; the subject's name kept.
2. Reports `before topology correction, eno=<e> (nv=<v>, nf=<f>, ne=<n>, g=<(2 - e) / 2, C's division>)` (the Euler
   counts).
3. The surface projected onto the sphere of radius 100 (§152); smoothed on the sphere (`-sphere_smooth` rounds): in
   each round, every vertex's temporary position is the mean of its 1-hop neighbours' positions (sums in `float`
   in the neighbours' order, divided by their count as a `float`; no neighbours: its own position), then every vertex
   moves to its temporary position projected on the sphere of radius 100 (§152's point projection, applied twice as
   there). These positions are saved as the canonical ones.
4. Prints `reading brain volume from <brain>...`; `<sdir>/<subject>/mri/<brain>` (`.mgz` added unless `-nomgz`) read
   (none: `mris_fix_topology: could not read brain volume from <file>`, status 1); when its largest value is above
   255: prints `scaling intensities down by <255 / max, in double, %2.3f>` and every voxel times `255 / max` (in
   `float`).
5. Prints `reading wm segmentation from <wm>...`; the white-matter volume read the same way (`... could not read wm
   volume from <file>`).
6. Prints `Reading original properties of <orig>`; the original surface's positions and properties read (§23, §25;
   failure: `mris_fix_topology: could not read original surface <orig>`, status 1). Prints `Reading vertex positions
   of <inflated>`; the inflated positions read as the current ones (failure: `... could not read inflated surface
   <inflated>`); saved as the temporary positions; the canonical positions current again; metric properties.
7. Reports `using quasi-homeomorphic spherical map to tessellate cortical surface...`; then the fixer (§3).

## 3. The fixer, part 1: the defects

Reports an empty line and `Correction of the Topology`. Positions named below: canonical (the sphere), original (the
original surface; smoothed in step 8), temporary, current.

1. The surface-RAS-to-voxel matrix of the brain volume is kept for every sampling below (§113).
2. The sphere centred on its fitted centre (`specs/freesurfer-surfio.md`'s sphere centring; it reports `Finding true
   center and radius of Spherical Surface...done` and `Surface centered at (<x>,<y>,<z>) with radius <r> in <n>
   iterations` **(observed)**), saved as the canonical positions.
3. **Ambiguous faces.** Marks and curvatures cleared; the vertices of every edge not in exactly two faces marked 1; a
   face table of the current positions at 1 mm (§136); reports `marking ambiguous vertices...`; for each unripped face
   in order, the faces whose edges cross it (§158's overlapping faces; the face itself added if missing: when the list
   then holds 1,000 faces the program ends with `Too many faces`); a face with others is ambiguous: its list kept and
   the vertices of every face in the list marked 1. Reports `<n> ambiguous faces found in tessellation`.
4. Reports `segmenting defects...`. **Segmentation**: each vertex marked 1, in vertex order, starts a defect: the
   region of vertices marked 1 connected to it (breadth first: passes over the growing list, each pass reading the
   list as it grows, until a pass adds none), each marked 3; its centroid the mean of the current positions (`float`
   sums); its area the sum of the vertices' original areas (`float`); each of its vertices' value set to the area and
   its status "kept"; its border the unmarked 1-hop neighbours in the order met; its normal the border vertices'
   normals summed (`float`) and divided by their length (a `float` square root; below `FLT_EPSILON`: 1). A region
   reaching 899,999 vertices ends the program (`mrisSegmentDefect: max number of defective vertices 900000 exceeded`).
5. Every vertex's value 0, then each defect's vertices' value its area. Reports `<n> defects found, arbitrating
   ambiguous regions...`. Metric properties; marks and curvatures cleared.
6. **Merging**: reports `analyzing neighboring defects...`; each defect's vertices marked with its number plus 1;
   for each defect `i` in order: the marks of other defects among its border vertices' 1-hop neighbours counted per
   defect; each defect counted at least twice (in defect order) is merged into `i` (reports `      -merging segment
   <j> into <i>`): its vertices appended to `i`'s, every status "kept", the other emptied; `i`'s normal, centroid and
   area become the means over its vertices of their normals, positions and original areas (`float`); after any merge
   `i`'s vertices are re-marked, its border rebuilt (the unmarked 1-hop neighbours in order) and `i` examined again.
   Empty defects dropped (order kept). Reports `<n> defects to be corrected ` (with a space before the line's end).
7. Marks cleared. For each defect: its marks cleared; outside `-keep` (the default), the **degenerate** vertices
   discarded (for each kept defect vertex in order, then each border vertex, every later kept defect vertex whose
   squared canonical distance (`float`) is below 0.01 is discarded), then the **proximal** ones (the same with the
   original positions and 0.75), then every kept vertex in a face of negative area; with `-keep` all kept, then the
   degenerate ones discarded. Its **convex hull**: the border, then each border vertex's 1-hop neighbours that are
   neither in the defect nor in the hull (in order).
8. Reports `<n> vertices coincident` (pairs of kept defect or border vertices at equal current positions, each
   coordinate within `FLT_EPSILON` in `float`).
9. On the original positions, with every defect vertex ripped: the normals computed; for each vertex neither ripped
   nor marked, the brain volume sampled (trilinear) at the original position plus and minus half the normal (in
   `double`): `val2` the inner (white) value, `val2bak` the outer (gray) one, `val` their mean; each of the three
   fields median filtered twice (`specs/freesurfer-surfio.md`'s median filters). Defects unripped.
10. The original positions averaged twice (each vertex with its unripped neighbours) and kept as the original
    positions; the unsmoothed ones current again. Neighbourhoods of size 2 (§88). The principal-curvature
    distributions (two 100-bin histograms and a 100 x 100 `float` image) and the normal-dot distribution (100 bins).
11. On the temporary positions: each defect vertex's curvature -1 (discarded) or 1 (kept) (written as the curvature
    file `defect_status` when diagnostics are on); metric properties; curvatures cleared.
12. **The three files** (curvature files written on the input surface's name, §122, with `FS_GII`'s value appended
    when set): every vertex's curvature 0; each defect's vertices `defect number + 1`: `<defect>_labels`; then each
    defect's border vertices also `defect number + 1`: `<defect>_borders`; then each defect's hull vertices 2, its
    border vertices -1 and its vertices `defect number + 1`: `<defect>_chull` (`<defect>` is `defect` or `-defect`'s).
13. With `-diagonly` the program ends here, status 0.

## 4. The fixer, part 2: the corrected surface and the statistics

1. **First form of the corrected surface.** Marks cleared; each defect's vertices marked. A new surface with room for
   the input's vertex count plus 10 and twice its faces, its count first the input's; its RAS flag, hemisphere, volume
   geometry, statuses copied, its type triangles. On the temporary positions (metric properties computed): each
   unmarked vertex in order copied (current, original, temporary, canonical positions; normal; the values `val`,
   `val2`, `valbak`, `val2bak`, `imag_val`, curvatures, `stat`, `mean`, `mean_imag`, `std_error`, `H`, `K`, `k1`,
   `k2`); then every defect vertex (in the greedy search only the kept ones) the same, without neighbours (a discarded
   one ripped outside the greedy search); the vertex count becomes the number copied; each face without a marked
   vertex copied (renumbered), the face count those; each copied unmarked vertex's faces without marked vertices and
   unmarked neighbours (renumbered, in order), neighbourhood size 1.
2. Marks cleared; the original positions current; metric properties; the normals smoothed 10 times.
3. **The joint gray/white histogram** (256 x 256, `float`), with the defects marked: metric properties; for each
   vertex neither marked nor ripped, the bin (`nint(val2)`, `nint(val2bak)`) counted (out of range: §5's message);
   every bin below `FLT_EPSILON` becomes 0.1; all divided by their sum (`float`, columns outer, rows inner).
4. **Initial statistics** (not in the greedy search): reports `Computing Initial Surface Statistics`; on the original
   positions (metric properties, second fundamental form) over the unmarked vertices and the faces without marked
   vertices: the quadratic-curvature term (the mean over the vertices of the `float` log of the curvature image at
   each vertex's `(k1, k2)` bin: `(int)((k - start) / size)` clamped), the normal-dot term (for each vertex the mean over
   its neighbours of the `float` log of the normal-dot histogram's count at `nint((dot - bins[0]) / bin_size)`
   (`double`), clamped; then the mean over vertices), the face term (each face's centroid of original positions (`float`)
   moved half a millimetre in and out along its normal; the volume sampled at both; the joint histogram sampled
   (trilinear) at (inner, outer); the mean `log` (`double`) over the faces, divided in `float`), the vertex term (the
   same at each vertex's original position and normal, the mean in `double`). Reports, `%2.4f`: `      -face
   loglikelihood: <f>  (<f/2>)`, `      -vertex     loglikelihood: <v>  (<v/2>)`, `      -normal dot loglikelihood:
   <c>  (<c>)`, `      -quad curv  loglikelihood: <q>  (<q/2>)`, `      Total Loglikelihood : <f+v+c+q in float>`.
5. Per defect (only `-correct_defect`'s when given), before its retessellation: with all defects marked, the **white,
   gray, border and gradient histograms** (256 bins): over the vertices two neighbourhood rings (each ring `vtotal`)
   from the convex hull's vertices, unmarked, each once: the gradient `val2 - val2bak` (`float`, widened) sets the
   gradient histogram's range (one empty bin at each end: bin size `(max - min) / 254`, bins from `min - size`); each
   vertex's `nint(val2)`, `nint(val2bak)`, `nint(val)` counted in the white, gray and border histograms, its gradient
   at `(int)((grad - bins[0]) / size)`; bins clamped to `[0, 255]` (§5: FS-1528); empty bins 0.1; all divided by the
   vertex count; each histogram smoothed (sigma 2) from a copy of itself.
6. Reports `CORRECTING DEFECT <n> (vertices=<n>, convex hull=<n>, v0=<first vertex>)`. Outside the greedy search the
   **defect statistics**: the white and gray histograms' means over their bins holding at least 1 % of their largest
   count (each bin's value its index minus half the bin size), `float` sums: the defect's white and gray means, and the
   `float` logs of the histograms' counts at their `nint`s (clamped); the curvature histograms' means.
7. **The edge table**: the defect's kept vertices then its border; for every pair in order (i < j): the mean of the two
   vertices' original-surface normals (each the normalized sum of the vertex's face normals; `float`), normalized (a
   `float` length, below `FLT_EPSILON`: 1); the cost: the volume sampled half a millimetre outside and inside along that
   normal at both end points and at 9 points along the edge (`d` = 0.1, 0.2, ... while `d <= 0.9`, in `double`), the
   absolute differences from the pair's mean outer value (`val2bak`) and inner value (`val2`) summed and divided by 22.
   An edge already in the corrected surface is "in the tessellation"; an edge not in the input surface costs 100 more;
   an input edge not in the corrected surface is "original". Then every edge crossing (§36) an earlier edge "in the
   tessellation" is removed; the table sorted by cost, ties by the first vertex (glibc's `qsort` with a comparator that
   never answers equal: `larmorx_core::glibc_qsort`); the "original" edges listed with their places.

## 5. Failures, defects and their switches (so far)

`larmorx_core::defects`: FS-1523 (`-sphere_smooth` negative: FreeSurfer smooths for about 2^32 rounds; larmorx: a
clear error), FS-1524 (more than 25,000 defects: FreeSurfer writes past its list; larmorx keeps all), FS-1525 (an
option's value missing at the end, or no hemisphere: a name used as `(null)`, a number crashing; larmorx: a clear
error), FS-1526 (`-sdir`, `-suffix` or `SUBJECTS_DIR` of 1,024 bytes or more: FreeSurfer aborts; larmorx: a clear
error), FS-1527 (a volume's name of 1,020 bytes or more before `.mgz`: FreeSurfer aborts; larmorx: the whole name),
FS-1528 (a histogram value at bin 256: FreeSurfer counts it past the histogram; larmorx: the last bin). The joint
histogram's range check: `gray/white vals out of [0 255] range (<nint(val2)>, <nint(val)>)` and status 1 when
`nint(val2)` is negative or above 255, `val2bak` is negative (any negative value) or `nint(val2bak)` is above 255.

## 6. Validation plan (so far)

- The recorded steps (`oracles/freesurfer-8.2.0/runs/`, 18 runs x 2 hemispheres) with `-diagonly`: the three defect
  files must equal the recorded ones byte for byte (the replica: 36 of 36 in both modes).
- Black-box runs of the official program on small synthetic spheres with folds (the defect files are written before
  any search): the defect files, the reported counts and the initial statistics' lines.
- The help (§1's `-help`) **(observed)** from the official program.
