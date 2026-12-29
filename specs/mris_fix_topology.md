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
`log` of a `float` is the C library's `logf` (glibc 2.35's last bits in the official program and in the replica; a clean room keeps its
own arithmetic).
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
6. Prints `Reading original properties of <orig>`; the original surface's positions read, **kept as the original ones as they are, and only then measured** (where the measuring moves a vertex without a normal, §40, it moves the current positions alone; the seventh chain's 45) (§23, §25;
   failure: `mris_fix_topology: could not read original surface <orig>`, status 1). Prints `Reading vertex positions
   of <inflated>`; the inflated positions read as the current ones (failure: `... could not read inflated surface
   <inflated>`); saved as the temporary positions; the canonical positions current again; metric properties.
7. Reports `using quasi-homeomorphic spherical map to tessellate cortical surface...`; then the fixer (§3).

## 3. The fixer, part 1: the defects

Reports an empty line and `Correction of the Topology`. Positions named below: canonical (the sphere), original (the
original surface; smoothed in step 10), temporary, current. **The input surface counts as a sphere (kind 4) all the way**, also while its
original or inflated positions are the current ones: its metric properties then turn the area, the cached normal and the
angles of every face whose normal points to the origin (`specs/freesurfer-surfio.md` §42), about half of the folded surface's
faces; the vertex normals are not turned. It shows in §4's face term.

1. The surface-RAS-to-voxel matrix of the brain volume is kept for every sampling below (§113).
2. The sphere (its canonical positions **as they were saved**, not the current ones after the metric properties, which move a vertex without a normal: three small balls take two iterations more otherwise) centred on its fitted centre (`specs/freesurfer-surfio.md`'s sphere centring; it reports `Finding true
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
   discarded (for each kept defect vertex in order, every later kept defect vertex whose
   squared canonical distance (`float`) is below 0.01 is discarded; the border vertices, whose turn comes last, discard nothing), then the **proximal** ones (the same with the
   original positions, not smoothed yet, and a squared distance of 0.75), then every kept vertex in a face of negative area (on the canonical positions); with `-keep` all kept, then the
   degenerate ones discarded. Its **convex hull**: the border, then each border vertex's 1-hop neighbours that are
   neither in the defect nor in the hull (in order).
8. Reports `<n> vertices coincident` (pairs of kept defect or border vertices at equal current positions, each
   coordinate within `FLT_EPSILON` in `float`).
9. On the original positions, with every defect vertex ripped: the normals computed; for each vertex neither ripped
   nor marked (a ripped vertex keeps the normal it had: a defect vertex the **sphere's**, step 5's), the brain volume sampled (trilinear) at the original position plus and minus half the normal (in
   `double`): `val2` the inner (white) value, `val2bak` the outer (gray) one, `val` their mean; each of the three
   fields median filtered twice (`specs/freesurfer-surfio.md`'s median filters). Defects unripped.
10. The original positions become the temporary ones (the inflated ones are gone from here on), then they are averaged twice (each vertex with its
    unripped neighbours) and kept as the original positions; the unsmoothed ones current again. Neighbourhoods of size 2 (§88). The principal-curvature
    distributions (two 100-bin histograms and a 100 x 100 `float` image: `specs/freesurfer-surfio.md` §126.4) and the normal-dot
    distribution (100 bins: §126.3 there). The first are fitted on the unsmoothed positions **with the normals of step 9**, the defect vertices' being the sphere's,
    and count every vertex, defects included; the second computes its own normals on the smoothed positions.
    **A defect vertex whose faces lie on each other in pairs has a normal of nothing but rounding** (relay 58; the topology chain's question 43): its corner normals cancel, but their `float` sum in the order of its faces leaves a last digit or two, and `specs/freesurfer-surfio.md` §40 takes any length above 0 for a normal and makes it 1 long. On their small ball x281 it is vertex 76, six faces in three pairs: on the smoothed positions the sum runs
    (0.210389555, -0.971411824, 0.109978616), (0.0329648703, -1.94102144, 0.278435051), (-0.0880013183, -2.91520715, 0.0878325254), (0.0329648703, -1.94102144, 0.278435051), (0.210389555, -0.971411765, 0.109978616), (0, 5.96046448e-08, 0): the normal is **(0, 1, 0)**; on the sphere (the first distributions') it is (-0.44721359, 0, 0.89442718), so (-1, 0, 2) over its length. One count of each histogram hangs on it. §40's lines, every operation
    in `float` and in the order written, faces in the order of the vertex's list, give FreeSurfer's normal of all 198 vertices to the last bit there; another order of the same sums gives this vertex another direction.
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
   geometry, statuses copied, its type triangles. On the temporary positions, which are the original
   ones without smoothing (§3 step 10 put them there; metric properties computed): each
   unmarked vertex in order copied (current, original, temporary, canonical positions; the normal, **of these positions**, which a vertex keeps
   until a patch gives it a new one: §4c 3 begins with it when nothing was smoothed; the values `val`,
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
   its 1-hop neighbours of the `float` log of the normal-dot histogram's count at `nint((dot - bins[0]) / bin_size)`
   (the dot, the difference and the quotient in `double`; the dot of the offset and the normal, all three terms: not §126.3's), clamped; then the mean over vertices), the face term (each face's centroid of original positions (`float`)
   moved half a millimetre in and out along its cached normal, turned where it points to the origin (§3's beginning: inside and outside change places there); the volume sampled at both; the joint histogram sampled
   (trilinear) at (inner, outer); the sum of the `log`s (`double`) over the faces, rounded to `float`, then divided by the count in `float`), the vertex term (the
   same at each vertex's original position and normal, the mean in `double`). The vertex term, the normal-dot term and the curvature term are each
   the `double` sum over the count, then rounded to `float`; so are a patch's (§4c 6). Reports, `%2.4f`: `      -face
   loglikelihood: <f>  (<f/2>)`, `      -vertex     loglikelihood: <v>  (<v/2>)`, `      -normal dot loglikelihood:
   <c>  (<c>)`, `      -quad curv  loglikelihood: <q>  (<q/2>)`, `      Total Loglikelihood : <f+v+c+q in float>`.
5. Per defect (only `-correct_defect`'s when given), before its retessellation: with all defects marked, the **white,
   gray, border and gradient histograms** (256 bins): over the unmarked vertices reached from the convex hull's by twice a step
   to a neighbour in use (`vtotal`: up to two edges a step, so four in all; the way may lead over defect vertices), each once: the gradient `val2 - val2bak` (`float`, widened) sets the
   gradient histogram's range (one empty bin at each end: bin size `(max - min) / 254`, bins from `min - size`); each
   vertex's `nint(val2)`, `nint(val2bak)`, `nint(val)` counted in the white, gray and border histograms, its gradient
   at `(int)((grad - bins[0]) / size)`; bins clamped to `[0, 255]` (§5: FS-1528); empty bins 0.1; all divided by the
   vertex count; each histogram smoothed (sigma 2) from a copy of itself.
6. Reports `CORRECTING DEFECT <n> (vertices=<n>, convex hull=<n>, v0=<first vertex>)`. Outside the greedy search the
   **defect statistics**: the white and gray histograms' means over their bins holding at least 1 % of their largest
   count (each bin's value its index minus half the bin size, **which is 0 here**: nothing sets it, so the value is the index), `float` sums: the defect's white and gray means, and the
   `float` logs of the histograms' counts at their `nint`s (clamped); the curvature histograms' means.
7. **The edge table**: the defect's kept vertices then its border; for every pair in order (i < j): the mean of the two
   vertices' normals on the smoothed original positions (each the sum over the vertex's faces of the cross product of
   that corner's two edges, each edge made unit, the product **not**: so a face counts by the sine of its angle there; then
   normalized: `specs/freesurfer-surfio.md` §97, "Vertex normals of a set"; `float`), normalized (a
   `float` length, below `FLT_EPSILON`: 1); the cost: the volume sampled half a millimetre outside and inside along that
   normal at both end points and at 9 points along the edge (`d` = 0.1, 0.2, ... while `d <= 0.9`, each the previous plus 0.1, in `double`; the
   point `a + d (b - a)`, the difference in `float`, the rest in `double`), the
   absolute differences from the pair's mean outer value (`val2bak`) and inner value (`val2`) summed (`double`), divided by 22
   and kept in `float`. **A defect vertex's `val2` and `val2bak` are 0** (nothing sets them: §3 step 9 passes over the defects), so
   between two of them the cost is the mean intensity itself and between one of them and the border half the border's
   value counts (§5: FS-1755).
   An edge already in the corrected surface is "in the tessellation"; an edge not in the input surface costs 100 more;
   an input edge not in the corrected surface is "original". Then every edge crossing (§36) an earlier edge "in the
   tessellation" is removed; the table sorted by cost, ties by the first vertex's number **on the corrected surface** (glibc's `qsort` with a comparator that
   never answers equal: `larmorx_core::glibc_qsort`); the "original" edges listed with their places.

## 4b. The fixer, part 3: the genetic search's start and a patch's retessellation (`-ga`)

1. **Weights from the environment**, at the first defect searched only: `FS_QCURV`, `FS_CURV`, `FS_MRI`, `FS_UNMRI`
   (each when set, even empty: `atof` of its text) replace the quadratic-curvature, curvature, intensity and volume
   weights for the rest of the run; each prints `setting <qcurv|curv|mri|unmri> = <value %2.3f>` on standard error
   (§5: FS-1561, the value printed).
2. **Debugging switches**: with `FS_DEBUG_PATCH` (`atoi`) other than the number of defects searched before this one,
   this defect gets no patches (tessellated once in the table's order: §4f.4); when equal,
   `FS_DEBUG_PATCH_N` (`atoi`) is printed as `terminating after <n>th best tessellation` (standard error).
3. **Limits**: 10 patches and 10 unchanged generations (`-niters`/`-max_patches`/`-max_unchanged` change them), 1000
   edges. Above 200,000 table edges `An extra large defect has been detected...` then three lines of advice on
   standard output (`This often happens because cerebellum or dura has not been removed from wm.mgz.`, `This may cause
   recon-all to run very slowly or crash.`, `if so, see
   https://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/TopologicalDefect_freeview`) and at most 3 patches (at least
   1), 25 edges, 1 unchanged generation; above 100,000 `A large defect has been detected...` with the same advice, at
   most 10, 100 and 1; above 50,000 (silently) half the patches (at least 1), a fifth of the edges and of the unchanged
   generations (integer divisions). The number of edges is not used: 4.'s lists hold 1,000 for every size of defect **(observed)**.
4. **The edges' crossing lists** (only with `-edge_table`): for each table edge the later and earlier table edges it
   crosses (§4's crossing test), in table order, at most 1000 kept (the search stops at the 1001st and flags the list
   incomplete); above 50,000 edges `<i> of <n> edges processed` on standard error every 25,000.
5. **The defect volumes** (when the volume weight is not 0, i.e. always with `-ga`): the box of the original
   positions of every table edge's two ends, widened by 1 mm each side (`float`), at `s` voxels per mm (`s` 2, or
   `-volume_resolution`): extent `ceil(s * (max - min))` in `float`, voxel 0 at the box's corner, voxel `i`'s surface
   coordinate `min + (float)i / s`, a position's voxel `(int)(s * (x - min) + 0.5)` (product in `float`, sum in
   `double`, toward zero). Every voxel then holds the brain volume sampled (trilinear, surface RAS to voxel as §4) at
   its position, truncated to a byte (§5: FS-1530), and two `float` volumes: the white term `logf(white count at
   nint(min(val, white mean)))`, the gray term `logf(gray count at nint(max(val, gray mean)))` (`val` the sampled `double` itself, not the byte; the defect's means of
   §4.6; §5: FS-1529). (FreeSurfer first marks the voxels the edges cross in the byte volume, then overwrites them.)
6. **The saved state**: the corrected surface's face count and, for the defect's vertices then its **convex hull**
   (not its border), unless ripped: the neighbourhood sizes and counts, the neighbour list, the faces and their
   corner places, the original position and the normal. Putting it back removes the faces added since, restores each
   vertex (neighbour count first, then the current neighbourhood size, which must give back the saved count of
   neighbours in use: else FreeSurfer's failed assertion `vt->vtotal == vs->vtotal`, line 353) and, at the 2nd, 4th,
   8th, ... vertex recorded in the run (back to 1 past 1,048,576), checks a hash of the vertex (else the failed
   assertion `hash.hash == vs->hash.hash`, line 372).
7. **Clusters of the original edges** (with `initial_selection`, i.e. `-ga`): the original edges between two of the
   defect's own vertices (not its border) come first, then the others (each group in its order). Each edge's crossing original edges are listed. Each edge in turn joins a cluster: the clusters of
   the other edges at its two ends (first end first, each once) that hold no edge it crosses and do not list it as
   crossing; none: a new cluster (the first emptied one below the count of clusters, else the next); one: that one;
   more: the smaller of the first two (only those two are compared, so the first is kept unless the second is
   strictly smaller): the edge joins it first, then each other one, in the order found, is merged into it unless one holds an edge the other's
   edges cross, the new edge's now among them (a merge empties the other and lowers the count). The clusters are then sorted by size, largest first (adjacent swaps while
   a smaller precedes a larger); from the fourth on a cluster of fewer than 5 edges, and every cluster from the
   eleventh, is dissolved; each unclustered edge joins, pass after pass until none does, the smallest cluster among the
   edges at its two ends (the first found among equals). With `DIAG_VERBOSE`: `Edge Clustering: <n> segments were found
   (<n> were discarded )` and per cluster `                 cluster <n> has <n> edges` (standard error). An inside
   vertex without a place in the corrected surface prints `segmentIntersectingEdges: vertex < 0 : should not happen`
   (no new line).
8. **The first patches' orders** (each patch an order of the table's edges, first the table's order): patch 0 keeps
   it; patch `i > 0`: the edges of the `(i mod nclusters + 1)`-th cluster (by size), then the other clusters' edges in
   a random cluster order (11 rounds over the clusters, each swapping its place with the place
   `nint(randomNumber(0, nclusters - 1))`; standard output flushed before each draw), then the remaining edges in the
   table's order; then the patch is mutated unless the last place drawn equals `i + 1`. Without original edges every
   patch `i > 0` is mutated instead. **Mutation**: for each place `i` of the order a draw `p = randomNumber(0, 1)`; when
   `p < 0.1` the edge there is swapped with the place `(int)randomNumber(0, nedges - 0.1)` (with crossing lists: one
   of the edges it crosses, `(int)randomNumber(0, ncrossing - 0.0001)`, unless its list is incomplete). The random
   numbers are FreeSurfer's (`-seed 1234`).
9. **A patch's retessellation** (each kept vertex numbered in the corrected surface): the kept defect vertices'
   `undefval` 1 when they have neighbours, else 0; kept vertices marked inside, border vertices border. Passes while a
   pass changes something: each edge in the patch's order that was not refused or settled, is not in the surface
   already (an original edge may be re-added), and whose ends are neither discarded nor ripped, is tested for a
   crossing with the existing edges of the defect's vertices and of its convex hull's vertices (edges sharing a vertex
   with it excluded; with crossing lists, its list first and then only the convex hull's own vertices beyond the
   border's count, unless the list is incomplete). A free edge is added (each end gets the other at the end of its
   neighbour list; both ends become triangle vertices); its ends get the next `undefval` number when they had none. A
   crossing refuses the edge. After the pass, an added edge stays only when both its ends are triangle vertices; the
   patch's edges are the staying ones in the order; its vertices the kept defect vertices reached by them (`ninside`),
   then the border; its discarded count the kept vertices not reached.
   **The crossing test** has two ways. With `FREESURFER_intersectDefectEdges_old` alone: each defect vertex then each
   convex-hull vertex, each of its neighbours in order, the first edge that crosses (§4's test). Otherwise (the
   default), a grid filter decides which edges are tested at all, and its arithmetic decides the result: the edges are
   collected per vertex (the kept defect vertices, then the hull's) and neighbour place (a new pass of the same patch starts over; after an added edge only the
   new places are added), each pair once. At the first query of a pass the projection is fixed: axis `c` the
   normalized `float` sum of all edges' end positions (canonical; an edge's two ends added to each other first, then to the sum; `sqrtf`, a length of 0
   taken as 1; here and below an axis is normalized by multiplying it with `(float)(1 / length)`, the quotient in `double`), axis `a`
   `(cy, -cx, 0)` when `|cx| >= |cz|`, else `(cz, 0, -cx)` when `|cx| >= |cy|` and `|cz| >= |cy|`, else `(0, cz, -cy)`,
   normalized; `b = a x c` normalized; a point projects to `w = (b.p)/(c.p)`, `h = (a.p)/(c.p)` (`float`; when `c.p <=
   0.1` the program prints `Large defect found - not a problem, but a curiousity` once per run on standard output). The
   grid is 16 x 16 cells: the `h` cells span the range of the edges' ends' `w` values and the `w` cells the range of
   their `h` values (each range widened by a quarter on both sides; an empty range made 1 wide; scale `16 / (max -
   min)`), a value's cell `(int)((value - min) * scale)`. Each edge is put, when its edges are dispersed (at the next
   query after it was added), in every cell of the box between its ends' cells, or in a 257th cell when an end falls
   outside the grid, with its ends' `(w, h)` kept, from the end with the lower number on the corrected surface to the other; a query edge runs from
   its first to its second vertex as the table has them. A query edge: the cells of the box between its ends' cells (every
   cell when an end is outside), column by column, then the 257th cell; each listed edge once per query; edges
   sharing a vertex skipped. In the box's cells (not the 257th, nor when the query left the grid) a `float` test first:
   with `a = dw1`, `b = w2 - w3`, `c = dh1`, `d = h2 - h3`, `e = w2 - w0`, `f = h2 - h0`, `D = ad - bc`: when `|D| >
   1e-8` (compared in `double`) a possible crossing needs `|D/2| >= |de - bf - D/2|` and `|D/2| >= |af - ce - D/2|` (`D/2`
   rounded to `float`); otherwise the query's ends in the edge's frame (`(dw1, dh1)` and its perpendicular, `float`)
   decide (no crossing when both are on one side, both before its start or past its end, or beyond the lines from its
   ends; a NaN extent is FreeSurfer's failed assertion `p1w >= 0`, realm.cpp line 2266). Only possible crossings are
   tested with §4's crossing test; the first that crosses is the answer.
10. **The patch's faces**: for each vertex of the patch, each ordered pair of its neighbours (distinct) that are
    neighbours of each other, not a face yet, enclosing no other vertex on the sphere (the test of
    `specs/freesurfer-surfio.md` §97: only the three corners' own neighbours are looked at; no vertex is marked then, so all of
    them) and attachable (no edge with two faces already) gets a face (corners: the vertex, the first, the second), appended to the surface and to
    each corner's face list (a corner with 255 faces skips it); then for each corner `n` = 0, 1, 2 in turn, with the corners as the turns before left them, when the dot product (`float`, left to right) of the face's normal
    at that corner with the face's centre is below 0, the corners before and after `n` are swapped.
    **The normal is that of the current positions, the original surface's** (not the sphere's), by `specs/freesurfer-surfio.md` §97's first item (both sides made unit, `float`); **the centre is the sphere's**: `(c_0 + (c_1 + c_2) / 2) / 2` of the canonical positions, the first corner weighing half. So about half of the faces are turned here for no geometric reason, and the orientation below turns them right.
    What is left is which corner stands first: a face whose three corners lie on one line has normals of rounding alone, another one at each corner; it can be turned at the second or the third corner and not at the first, or twice, and then begins with another vertex, which moves its normal's last bits later (**observed** with a copy of FreeSurfer's program that prints them: 4 faces of the first 1,000 patches of two large defects begin with another vertex, every one as this rule gives it, and the clean room's two patches with another fitness, 266 and 938, are among them). The
    patch's faces are the first `nedges - ninside + 101` added (`error in the retessellation ` on standard error when
    that room fills). **Euler number**: `ninside - nedges + nfaces`. **Orientation**: each patch face whose canonical
    normal `(v2 - v1) x (v3 - v1)` (`float`) points against the sum of its corners swaps its second and third corners.
11. After each patch the saved state is put back (6.) and the edges' uses reset (added edges unused again, re-added
    original edges original again).

## 4c. The fixer, part 4: a patch's fitness (`-ga`)

Each patch of the search (the first ones of §4b, later the generations' children) is scored as follows, in this
order; the surface is the corrected surface, the vertices "inside" the patch's first `ninside` vertices (the kept
defect vertices its edges reach), "kept" a defect vertex not discarded. All arithmetic in `float` unless said.
`-ga` sets smoothing type 2 and matching on (`-smooth`/`-match` change them; 0 turns each off).

1. The patch is made (§4b 9-10: retessellation, faces, Euler number, orientation) and each kept defect vertex's
   original position is copied to a spare position `f`.
2. **Smoothing** (type `t`, 25 rounds, step `a = 0.1` in `double`; nothing when no vertex is inside or `t` is 0).
   The patch's face normals (each face of a patch vertex, not ripped, once: the cross product of its original edges
   from its first corner divided by its `sqrtf` length; **a length below `FLT_EPSILON` is tried again** from the second corner
   with both edges a hundred times as long, and only then taken as 1) and vertex normals (the `float` sum of the vertex's face
   normals over its `sqrtf` length; a length below `FLT_EPSILON` gives `normal vector of length zero at vertex <v>
   with <n> faces` on standard error when the vertex has faces, and length 1) are recomputed where said.
   - Type 1: each round, each inside vertex's new position `p + a (m - p)` (`m` the mean of its 1-hop neighbours'
     original positions, `float` sums divided by the count), all moved together after the round.
   - Type 2: `rmin = -1 / k1`, `rmax = -1 / k2` from the defect's mean curvatures (§4.6), `E = (1/rmin + 1/rmax) / 2`,
     `F = 6 / (1/rmin - 1/rmax)`. Each round: normals; then for each inside vertex the sums over its 1-hop neighbours
     taken **every other one** (the first, third, fifth, ...) of the offsets `d = q - p` and of their `sqrtf` lengths,
     each divided by the neighbour count **rounded up to even** (§5: FS-1563): `s` and `sd`; `nc = s . n` (the vertex
     normal), `sn = nc n`, `st = s - sn`, `r = sd² / (2 |nc|)`, `f = (1 + tanhf(F (1/r - E))) / 2`; the new position
     `p + a (st + f sn)` (the sum in `double`). All moved after the round.
   - Type 3: the inside vertices are chosen in passes: a vertex not yet chosen whose neighbours not yet chosen all
     have an `undefval` (§4b 9's reach order) at least its own is chosen; passes repeat while one chooses. When more
     than 50 % are chosen (`100 * chosen / inside`), type 2 runs instead (25 rounds, 0.1) and nothing more; else 20
     rounds of type 1's move with step 0.5 on the chosen vertices, then type 2 for 20 rounds at 0.1.
   - Other types: normals; each inside vertex's curvature `2 nc / sd²` (type 2's sums, every other neighbour) kept
     in its `curv`; their mean and variance divided by the **patch's** vertex count (inside and border); the inside
     vertices more than one standard deviation (`sqrtf`) from the mean get 25 rounds of type 1's move.
   - Every type but 0 ends with the normals recomputed.
3. **Matching** (40 rounds, step 0.5, `double`; the first round takes each vertex's normal as it is: the smoothing's last, or without smoothing the
   one of §4 step 1, the original surface's as read; with neither, the terms take that one too): each inside vertex `p` with normal `n` and neighbour mean `m`
   (`double` sums, times `1 / count`): the brain volume sampled (trilinear, surface RAS to voxel) at `p - n/2`
   (white), `p` (mid) and `p + n/2` (gray); `g = (white - gray) (mid - mean)`, `mean` the defect's white and gray means'
   average (`float`), clamped to ±0.2; the new position `p + 0.5 (0.5 (m - p) + g n)`. All moved after the round, then
   the face normals of every face of every patch vertex, border vertices included, and the normals of **all** patch vertices, inside and border, anew
   (seen in a copy of the program that takes them once more after the last round: 1,000 patches, none differs).
4. **Displacement**: each kept defect vertex's distance from `f` to its new original position (`sqrtf` of the
   `float` sum of squares), its `curvbak`.
5. The patch's face normals again (as in 2).
6. **The fitness** `F = Σ w_k T_k` (in `double`), each term only with its weight above `FLT_EPSILON`. The weights are
   the search's at the first patch scored in the run and stay so (the volume weight: the search's again after each
   patch), the volume weight 0 for a patch whose defect volume is 5 voxels or fewer in some direction. The terms'
   stored values are cleared first.
   - Intensity: the vertex term then the face term of §4's statistics (vertices sampled along their normals, faces
     at their centroids along their face normals), summed in `double`.
   - Volume (below, 7.).
   - Curvature: each patch vertex's tangent plane (`e1` = normal x (1, 0, 0), or x (0, 1, 0) when the first's
     squared length is below `FLT_EPSILON`; `e2` = normal x `e1` **before `e1` is given length one**; then both are, each by its own `sqrtf` length; a length below
     `FLT_EPSILON` prints `first tangent vector of length zero at vertex <v>` / `second ...` and uses 1); for every
     neighbour within its neighbourhood (`vtotal`) the original offset `y` gives `u = e1 . y`, `v = e2 . y` (`float`,
     widened), the row `(u², 2uv, v²)` (as `float`) and the height `n . y`; `height / (u² + v²)` (when that is not
     below `FLT_EPSILON`) gives the extremes. The least-squares fit `(UᵀU)⁻¹ Uᵀ z` in FreeSurfer's `float` matrices
     (condition number and SVD inverse as §4) gives the Hessian `[[2c1, 2c2], [2c2, 2c3]]`; a condition number of
     500000 or more gives `k1 = max`, `k2 = min`; else its eigenvalues (the eigen system, or the SVD's values when
     that fails). A singular `UᵀU` gives 0 and 0. Then §4's curvature term over the patch vertices.
   - Normal: §4's normal-dot term over the patch vertices (their vertex normals as they are now).
   - Less 10,000,000 when some patch vertex and one of its 1-hop neighbours do not share exactly two faces.
7. **The volume term.** The surface is the corrected one as it stands: the earlier defects' patches are in it, **the later defects are still holes**; an edge with one face
   takes that face's normal twice. A face away from the patch has the normal of its original positions (not turned as §3's). At the first call of the run `FREESURFER_SUPPRESS_using_computeDefectContext` is looked at
   (set: `Suppressing using computeDefectContext` on standard error; the result is the same). For every face of the
   surface whose original corners' box, in voxels of the defect volume (`(int)(s (x - min) + 0.5)` as §4b 5) and
   widened by `delta = (int)(2 s)` voxels each way, overlaps the volume: for every voxel of that clamped box, the
   voxel's position `p` (`min + i / s` per axis), the face's corners `x0, x1, x2`, `vi = p - xi`:
   - a quick skip: with the face's centre `c = 0.33 (x0 + x1 + x2)` and reach `R = 1.01 sqrtf(max |c - xi|²)`, the voxel
     is skipped for this face when `0.98 |p - c|² > (|d| + R)²` (`d` the voxel's current distance);
   - `n_f` the face normal, `ei = x(i+1) - xi`, `ni = n_f x ei`, `vali = vi . ni`; all three 0 or more: the
     distance is `n_f . ((v0 + v1 + v2) * 0.3333333)`; else for each edge `i` with `vali <= 0`: `t = vi . ei`; `t < 0`:
     the squared distance `|vi|²` signed by the corner's pseudo-normal (the sum of its faces' normals weighted by
     their angles there: `acosf` of the cosine cut to **0..1**, so an obtuse corner weighs as a right one (**FS-2207**: `reproduce`; by default the cosine is cut to -1..1 and the corner weighs what it is); the cosine the `float` dot product of the
     two sides, to the next corner and to the previous one, over the first's `sqrtf` length, then over the second's) dotted with `vi`; `t < |ei|²`: `max(0, |vi|² - t² / |ei|²)`
     signed by (n_f + the other face on that edge's normal) . `vi`; else the next corner's as the first case; the
     first such edge sets the candidate, a later one replaces it only when strictly nearer. The candidate updates the
     voxel when `1.01 d² >= squared` and `sqrtf(squared) <= |d|`; the distance's sign is that of the signing dot (0 or
     less: negative), and the update takes the smaller magnitude, the positive one on a tie (the inside case updates
     with the same rule). Voxels start at 1000 (reached by no face). The result is the same for any order of faces, but where a
     face has no direction (its corners on a line: the normal `(0, 0, 0)`): all three `vali` are 0, so every voxel looked at for it gets the
     distance 0, and which are looked at hangs on the quick skip and so on the faces met before (they come in the order of their numbers).
   - Then over the voxels at least 3 from each face of the volume (slices, rows, columns) whose byte is not 0 and
     whose distance is not 1000: the largest magnitude `D`; a distance above 0.5 adds the gray term (§4b 5) to a sum
     that starts at the defect's gray mean log-likelihood with count 1; below -0.5 the white term likewise; each sum
     divided by its count (`float`); the term is white + gray.
   - Each kept defect vertex whose voxel from `f` is inside the volume: `curvbak *= min(1, |d| / clamp(D, 1, 2))`
     (1 where the distance is 1000).
8. **Vertex statistics**: the ends of every edge the patch uses are marked, the border unmarked; each kept defect
   vertex marked has its running mean of `curvbak` updated (`(curvbak + n m) / (n + 1)`, `float`) and its count
   increased; the marks cleared.
9. The saved state is put back and the edges' uses reset (§4b 11).

## 4d. The fixer, part 5: the genetic search and the patch kept (`-ga`)

Per defect, after §4b's setup (`M` = the patch count after the large-defect limits, `U` the unchanged-generation
limit, `T` the generation limit `-niters`, -1 by default). Fitnesses are `double`; "draw" is §4b's random number in
`[lo, hi)` (the run's one generator, in this order); `FEQUAL(a, b)` is `|a - b| < FLT_EPSILON`; `nint(x)` adds 0.5
(or subtracts it below 0) and truncates; `exp` is the C library's (glibc's bits for the official program).

1. **First patches** (`i` = 0 .. `M`-1, two rooms of `M` patches, each order first the table's order): with
   `initial_selection` (`-ga`) §4b's clusters are made once and patch `i` gets §4b's order `i`; without, patch 0 keeps
   the table's order and each later one is mutated (2 below, rate 0.1). Each is scored (§4c). With `-verbose_low`
   (and initial selection) `for the patch #<i>, we have fitness = <%f> ` on standard error. Patch 0's order and the
   defect vertices' states are recorded as the best, the defect's initial terms are patch 0's (face, vertex,
   curvature, quadratic curvature, volume terms), with `-verbose_low` `initial defect` (or, without initial
   selection, `defect <n>: initial fitness = <%2.4e>, nvertices=<n>, nedges=<n>, max patches=<M>` with `n` the
   search's count of searched defects minus 1) and the patch's statistics (6); the best fitness is patch 0's. Above the default verbose mode, after the last first patch: `Initial population for
   defect <n>:` and `best fitness at <i>: <%2.4f> (<mean %2.4f> +- <sd %2.4f>)` (`i` the best's place, the first of equals; a negative variance 0 here).
   A later patch with a fitness above the best becomes the best (its order and the vertex states recorded; above the default
   verbose mode `new optimal fitness found at <i>: <%2.4f>`; with `-verbose_low` its statistics).
2. **Mutation** at rate `r`: for each place of the order a draw in `[0, 1)`; below `r` the edge there is swapped with
   the edge at a place drawn as `(int)draw(0, nedges - 0.1)` (with `-edge_table`, an edge whose crossing list is
   complete swaps with one of its crossing edges drawn as `(int)draw(0, count - 0.0001)`).
3. **Generations** while fewer than `U` generations passed unchanged (and the generation count differs from `T`).
   The counts: elite `max(1, nint(0.1 M))`, selected `max(2, nint(0.5 M))`, replacements `nint(0.1 M)` (at most `M`
   minus the elite), crossovers `M - elite - replacements`.
   - The patches are ranked: a patch's rank is the number of others with a larger fitness, a patch within
     `FLT_EPSILON` of it counting when it comes first (with 1 patch, or ranks that collide, a rank no patch received
     is read: FS-1565). The elite (best ranks first) are copied into the next generation (order, fitness, rank).
   - Replacements: the best ranks' copies, mutated (rate 0.1) and scored; one above the best becomes the best (as 1;
     above the default verbose mode `replacement <i> MUTATION: new optimal fitness found at <place>: <%2.4e>`), the
     unchanged count is reset, and the run's mutation count grows.
   - Selection: `w = best rank's fitness - selected-th rank's fitness` (1 when `FZERO`); the norm `N` is the sum over
     the selected ranks of `exp((f - f_best) / w)`. Each selected rank in order adds `max(1, min(crossovers - 1,
     nint(crossovers * exp((f - f_best) / w) / N)))` copies of itself to the parents' list while it has room; the rest
     of the list is filled by draws `p` in `[0, 1)`, each taking the first selected rank whose cumulative `exp(f / w)
     / N` (not relative to the best: FS-1564) exceeds `p`, else the last selected.
   - Crossovers: for each parent `p1` of the list, a second parent drawn from the list as `(int)draw(0, crossovers -
     0.001)` until it differs (FS-1566 when none can); the child's order: a draw below 0.5 picks `p1` to start (else the other); the
     places are filled in turns: one edge of the starting parent, then two of the other, two of the first, two of the other and so on, each the next
     edge of that parent's order not yet taken; a turn that finds none is over and the next begins (from `p1` always to the other while that has edges
     left, else back); the child is scored; above the best
     it becomes the best (`CROSSOVER (<rank 1> x <rank 2>): new optimal fitness found at <place>: <%2.4e>`; the run's
     crossover count grows), else it is mutated (rate 0.1) and scored again, and above the best it becomes the best
     (`CROSSOVER (<r1> x <r2>) & MUTATION: ...`; both run counts grow).
   - The next generation becomes current; the best is its patch of largest fitness (the later one on a tie);
     above the default verbose mode `generation <g> complete, optimal fitness = <%2.4e> (<mean %2.4e> +- <sd
     %2.4e>)` (mean over `M` as a `float` count; the spread the square root of the variance, a negative variance
     printing as `-nan`). An unchanged best (`FEQUAL`) counts a generation unchanged; a changed one resets the count.
   - **Vertex elimination** (`-ga`: on). When the unchanged count reached `U`: the first time the generation is
     noted with the best fitness; `NEXT` (5) generations later the search ends; a better best than the noted one
     notes the generation again; the unchanged count drops by 5; then (`-verbose_low`: `Deleting worst vertices : `)
     20 % of the defect's kept vertices are discarded (6) (`<n> vertices have been deleted`); none ends the search;
     the run's elimination count grows. Otherwise after the 13th, 16th, 19th, ... generation (counted from 0: 12, 15, 18), 10 % (`Worst vertex has
     been deleted` / `Worst <n> vertices have been deleted (corresponds to ~1%)`).
4. **The patch kept**: the best order and vertex states are taken back (each kept vertex unripped, each discarded one
   ripped); the patch is scored again (the defect's fitness; `Warning - incorrect dp selected!!!!(<%f> >= <%f> ) ` when
   it differs from the best); `-verbose_low` its statistics. The defect is retessellated with it for good (§4b 9: no
   state put back), its faces found and oriented, smoothed and matched (§4c 2-3); with `-intersect` the patch faces
   crossing a later patch face that shares no corner (on the original positions; faces whose shortest side is below
   `FLT_EPSILON` skipped) are counted. `-verbose_high`: `PATCH #:<%03d>:  FITNESS:   <%2.2f>`, the mutations,
   crossovers, eliminated vertices, best patch's number and (with `-intersect`) the crossing faces. Every kept defect
   vertex that no edge of the final tessellation reaches is discarded and ripped; marks cleared.
5. Per defect, after its retessellation (outside the greedy search): `After retessellation of defect <i> (v0=<first
   vertex>), euler #=<x> (<v>,<e>,<f>) : difference with theory (<t>) = <t - x> ` on standard error, counting the
   corrected surface's faces, its vertices neither ripped nor without neighbours, half their neighbour counts as
   edges; `t = 3 + defect number - defects`. With `-correct_defect <n>`, only defect `n`, then on standard error `error: TERMINATING PROGRAM
   AFTER CORRECTED DEFECT` and a line of one blank (FreeSurfer's error printer, `errno`'s message first when one is left over, as `error: No such file or
   directory`) and status 252 (the bad-parameter error code -4), though nothing failed.
6. The statistics line (`-verbose_low`): `X=<inside + faces - edges> (v=<inside>,e=<edges>,f=<faces>): <n> vertices
   were discarded` and `fll=<%2.4f> (<change>), vll=... ,cll=... ,qcll=... umll=...` (each term and its change from
   the initial patch's, in `float`). Discarding (`p` the fraction): each kept vertex no patch used is discarded first
   (ripped with the run's elimination count as a byte); with fewer than 10 kept vertices the step reports 0 (FS-1567);
   else a run-long threshold (a `float`, 4 at the start) halves (for both fractions; 0 after some 150 times), and up to `max(1, (int)(p * kept))` vertices
   of largest positive running fitness are discarded one by one, stopping early once more than half are done and the
   worst vertex's place in the defect's whole list of vertices (from 0, the discarded ones counted) is below the threshold (FS-1568).

## 4e. The end of the fixer and of the program (`-ga`)

On standard error unless said: the face lists checked (`mrisCheckSurface: ...` for a face missing from a corner's
list); `computing original vertex metric properties...`; the metric properties on the original positions; `storing
new metric properties...`; `computing tessellation statistics...` and the tessellation statistics (`vertex spacing
...`, then `face area -nan +- -nan (1000.00-->-1.00)`: FreeSurfer has no area of the original surface for the corrected one here, so every
run says so, both times: FS-2208); every vertex marked except the defects' vertices and borders; `performing soap bubble on
retessellated vertices for <nsmooth> iterations...` (`-ga`: 0) and the soap bubble; the result saved as the original
positions; the statistics again; `tessellation finished, orienting corrected surface...`; `<m> mutations (<%2.1f>%),
<c> crossovers (<%2.1f>%), <k> vertices were eliminated` (the percentages in `float`; without any mutation or crossover
only `<k> vertices were eliminated`; `k` the eliminated vertices of the patches kept); `building final
representation...`, the surface rebuilt without ripped vertices and faces (`<n> vertices and <n> faces have been
removed from triangulation`). Then the program: the intersections removed (by default; `-int` keeps them), **but from the current positions, which are not
those written** (§5: FS-1756: its lines end with `terminating search with 0 intersecting`, the file holds its crossing faces, and `-int`
gives the same file: observed): they are the temporary ones, outside the patches the original surface's as read and never smoothed, inside them the
places of the last matching round (**After the greedy search** the metric properties are computed on these current positions first: a vertex without a normal, and its neighbours in the order of the corrected surface's own lists, are moved by §40's rule, and the crossings are counted on the moved places: 644, 1,220 and 432 at the first step on three recorded heads **(observed)**; after `-ga` they are counted as they stand: two heads differ when they are measured first.), `after
topology correction, eno=<x> (nv=<n>, nf=<n>, ne=<n>, g=<(2 - x) / 2>)`, the white-matter volume's geometry, with
`-wi` the temporary positions, which are not the inflated ones (FS-2206), written to `<hemi>.<inflated name><suffix>` first (**before** the crossing faces are taken out of the positions; it is announced as `writing corrected surface to <...inflated...>` too), then `writing corrected surface to
<sdir>/<subject>/<surf dir>/<hemi>.<out name><suffix>...` and the file (original positions); the orientation changes of the surface written
(an empty line, `<%2.3f> % of the vertices (<n> vertices) exhibit an orientation change`): over every vertex and each of its neighbours, the edges with
exactly two faces (two other neighbours that make a face with both ends) that both faces run through in the **same** direction, which two faces turned
the same way never do; so an edge counts twice, once from each end, and `n` is that count, not one of vertices; its share is of the vertex count
(`double`). Each prints an empty line and `defective orientation at vertex <a>(<b>) with faces <f> and <g>` before; an edge of another number of faces `edge
(<a><--><b>) has one single face <f> !`, `... has no face !` or `... has too many faces (at least : <f> <g>) !`; a vertex without neighbours or faces `vertex <a>
without neighbors ! ` or `... without faces ! `. On a corrected surface the count is 0: §4b 10 turns the patches' faces; on standard output `topology fixing took
<%2.1f> minutes`, `FSRUNTIME@ mris_fix_topology <hemi> <%7.4f> hours <threads> threads`, `#VMPC# mris_fix_topology
VmPeak  <kB>`; status 0.

## 4f. The other searches and the division of long edges (relay 76)

1. **The greedy search** (the default; `-ga`, `-optimize`, `-genetic` and `-random` choose another): per defect, after
   `CORRECTING DEFECT ...` (no defect statistics), the table's edges in its order (by length, §3) each considered once:
   an edge already in the corrected surface (other than one of the original tessellation) is skipped; otherwise it is
   added (a new edge of the two vertices) unless it crosses an edge of the corrected surface that starts at a kept
   defect vertex or a convex-hull vertex (those vertices in the defect's order, then the hull's; at each, its
   neighbours in order; edges sharing a vertex with it skipped; the crossing test of §4b, on the canonical
   positions). No `After retessellation of defect` line.
2. **Its faces**, once after every defect is done (before the face lists' check of §4e): for each defect, its kept
   vertices then its border vertices (on the corrected surface; one with no place there skipped); at each such vertex
   `a`, for each neighbour `b` in order and each other neighbour `c` in order: a face `(a, b, c)` is added when `b`
   and `c` are neighbours, the three are not yet a face, and no other vertex lies inside their triangle on the sphere
   (the test of §4b's faces). A face is appended to the face list and to each corner's faces (§4b's face addition, which
   also turns it to point away from the canonical centroid).
3. **Its orientation**, after `tessellation finished, orienting corrected surface...`: on the canonical (spherical)
   positions with their metric properties, each face in turn whose normal (`float`: the cross product of (corner 2 -
   corner 1) and (corner 3 - corner 1), each component `a[1] b[2] - b[1] a[2]` style) has a negative dot product with
   the sum of its three corners (`float`, summed in order) gets its second and third corners swapped (each corner's place
   in its face list updated). Metric properties again; then on standard output `vertex <vno> seems to have inverted
   normal!` for each vertex whose normal points against its position, and for each of its faces `face <fno> seems to
   have negative area!` (a negative area) and, for each of the face's **three** corners, `face <fno> seems to have inverted normal!` when the
   face's normal at that corner (`specs/freesurfer-surfio.md` §40's corner normal, made unit, all in `float`, on the positions as the metric properties left them) has a dot product below 0 (`(nx x + ny y) + nz z` in `float`) with the place of **the vertex whose faces are gone through**, not of that corner. So a face is asked nine times, three at each of its vertices. The topology chain's face in a plane through the centre, (-1.2426015e-7, 70.71068, 70.71068), (17.648266, 61.658436, 76.72533),
   (-17.648266, 76.72533, 61.658436): the products are 0, 4.2e-5 and -4.2e-5 for the three corners at every one of its vertices: one line at each, three in all, as FreeSurfer has them (relay 58). Marks cleared; the current positions
   back; metric properties. (So the crossings that are taken out at the end, §4e, are looked for on a surface that has just been measured, its vertices without a normal moved: 643 faces at the first step on a small ball, 681 without it. After `-ga` the surface is **not** measured there: relay 58, the topology chain's runs.)
4. **The table's order alone** (`-patches 0`; `FS_DEBUG_PATCH` naming another defect; the random search with more than
   200,000 edges): with the verbose diagnostic `tessellating patch....` (standard error); the patch made once with the
   table's edges in order (§4b's retessellation, no crossing lists), its faces found and oriented, smoothed and
   matched (§4c); vertices of no final edge discarded (ripped), marks cleared; `done` with the verbose diagnostic.
5. **The random search** (`-random <n>`; or `USE_RANDOM_TOPOLOGY_CORRECTION` in the environment, which leaves the
   count at -1: §5 FS-1572): at the first defect the weights of §4b.1 from the environment, printed on standard
   output; the table without crossing lists; the defect volumes (§4b); then for `i` from 0 to `n`: `iteration <i>` on
   standard error every 100th; from the second on the order shuffled: 11 passes, each place `j` in turn swapped with
   place `nint(randomNumber(0, nedges - 1))` (the run's generator, §4b); the patch scored (§4c); the first and every
   strictly better one kept (`new optimal fitness found at <i>: <fitness %2.4f>` on standard output; with
   `-verbose_low` its statistics). Then `0 (out of <n>) vertices were eliminated from retessellated patch` and `best
   patch # is <i> - total number of generated patches <n>` (standard error), the kept order and vertex states taken
   back, scored again (`Warning - incorrect dp selected!!!!(<f> >= <f> ) ` when different), the patch made for good,
   faces found and oriented, smoothed and matched; vertices of no final edge discarded, marks cleared. Its saved
   files: §4g.
6. **Some of the defect's vertices** (`-variable 1` after any `-ga`, which resets it): a patch's edges are added by the
   kinds of their ends (inside, edge, triangle; a border vertex counts as a triangle vertex): inside with triangle: the
   inside vertex is discarded when it lies inside one of the other's faces on the sphere (the face's three edges each
   seen through the plane of the origin and its midpoint: the vertex on the same side as the opposite corner for all
   three; any corner outside the defect: not inside), else the edge is added and it becomes an edge vertex; inside with
   inside or edge: added, both edge vertices; edge with edge, or triangle with triangle: added, then every triangle it
   closes with a common neighbour not outside the defect and not yet a face is added (its corners become triangle
   vertices, and each non-triangle neighbour of its three corners that lies inside it is removed: its edges taken from
   its neighbours, which become inside vertices when left with none; it becomes discarded); edge with triangle: the edge
   vertex removed when inside one of the other's faces, else added with its triangles. The faces made this way are
   taken back at the end of the patch (the edges stay). FreeSurfer's official build crashes in this mode on real
   surfaces (§5: FS-1574, FS-1575).
7. **The division of long edges** (`-add`, the default without `-ga`, which sets `-noadd`), after `after topology
   correction, eno=...` on the original positions: for the lengths 12, 6, 3 and 1.5 mm in turn, passes until one adds
   nothing; a pass visits every vertex not ripped in order, the ones it adds included, and at each its neighbours in
   order: a neighbour farther than the length (the distance in `float`: the squared differences summed in x, y, z order
   and the square root rounded to `float`) gets the edge divided. Dividing `a`-`b`: a new vertex (the next number); with
   `DIAG_SHOW` and verbose `dividing edge <a> --> <b>`; each face of `a` that holds `b`, in `a`'s face order, split in
   two: the face keeps `a` with the new vertex in `b`'s place, and a new face (appended, in that order) holds `b` with
   the new vertex in `a`'s place; `b`'s face list names the new face instead; the third corner gets the new vertex
   appended to its neighbours (its longer rings dropped) and the new face to its faces. In `a`'s neighbours `b` becomes
   the new vertex, and in `b`'s `a`. The new vertex's faces: the old faces then the new ones; its neighbours: for each
   of its faces in that order, the corner before it and the corner after it, each once; each new or changed
   neighbourhood back to size 1 (marks of the vertex and its ring cleared). The new vertex is the midpoint (`float`,
   `(p + q) / 2`) in every position set (current, temporary, inflated, pial, canonical, `od`, original) and in `val`.
   The corrected surface has room for half as many vertices and faces again as it kept: past it the program ends with
   `ASSERTION FAILED: <build>/utils/mrisurf_topology.cpp:2277 !(v1->ripflag || v2->ripflag || mris->nvertices >=
   mris->max_vertices || mris->nfaces >= (mris->max_faces - 1))` on both streams and ` break <build>/utils/diag.cpp:85`
   on standard output (FreeSurfer: status 139; larmorx: 1, `reproduce` 139).

8. **The crossing tests' diagnostics** (environment, read at the first test of the run):
   `FREESURFER_intersectDefectEdges_old` makes §4b's tests one edge after another (the greedy search always does);
   with `_new` too both run and are checked against each other (§5: FS-1577 when they disagree).
   `FREESURFER_intersectDefectEdges_stats` (or both) counts the tests (`stats_count`) and shows the 1st, 2nd, 4th,
   8th, ... (the next shown doubles below 20,000, then grows by 20,000; a shown test grows it again for each line it
   prints): the one-by-one way prints `<file>:14317 avg_tried:<tried / count %g>, stats_count:<count>` (its edges tried
   over the run), the arc set's way `<file>:14594 made:<n> revised:<n> reused:<n> addedVertexs:<%g>, addedArcs:<%g>
   movedArcs:0 movedArcs/revision:<0 / revised %g>  unmovedArcs/revision:<0 / revised %g>  avg_possible:<%g>
   avg_tried:<%g>  stats_count:<count>` (sets made, revised and reused; vertices and arc places added to the context;
   the arcs in the set at its last making summed over the tests, per test; the arcs tried until the first crossing,
   per test; the divisions in `float`, 0 / 0 printing `-nan`), where `<file>` is FreeSurfer's build path of
   `utils/mrisurf_defect.cpp`; at the 48th counted test a one-by-one crossing prints `<file>:14303 stats_count:48 old
   found edge vno:<lo> .. vno:<hi>`. All on standard error.

## 4g. The saved files, the mappings and the snapshot (relay 77)

Files of a defect are written when `-save <folder> <n>` was given and `n` is negative or the defect's number (from 0).
Names are `<folder>/<file>`, relative to the working folder; the prefix `rh.` is fixed whatever the hemisphere. A file
that cannot be written gives its writer's message and the program goes on. `<d>` is the defect's number.

1. **A saved patch** `<name>` is three surfaces, each the whole corrected surface with the patch in place, on original
   positions: the patch retessellated (§4b), faces found and oriented (with `-verbose_low` then `(<inside vertices> ,
   <edges> , <faces> ) - <discarded> vertices were discarded ` on standard error) and written to `<name>`; smoothed
   with the run's `-smooth` mode but not matched, written to `<name>s`; then, on top of that, not smoothed but matched
   when `-match` is set, written to `<name>sm`. With `-smooth 3` also a curvature file `<name>sm_c`: 1 at each kept
   defect vertex the smoothing chose (§4c 2, type 3; a kept vertex this patch does not reach keeps its last patch's
   choice), 0 elsewhere, but a vertex taken out holds its defect's number plus 1. Then the saved state is put back (§4b 11). The patch's fitness terms, which `-verbose_low`
   prints later, stay those of its last scoring.
2. **The genetic search** saves, in the order of the work: after the defect volumes `white_<d>.mgh` and `gray_<d>.mgh`
   (`float` volumes, only with a volume term, `-unmri` not 0); with the qsphere selection (`-select 1`) the clusters
   of the original edges (§4b): each edge's two vertices get the colour of its cluster (its number modulo 10 in the
   table (0,225,225), (205,62,78), (120,62,78), (196,58,250), (0,148,0), (220,248,164), (230,148,34), (0,118,14),
   (12,48,255), (122,186,220); the last edge written wins), the defect's and its border's vertices take it on the
   uncorrected surface, all others 0; `writting annotation file for edge clustering segmentation of defect <d>`
   (standard error) and the annotation `rh.annotation<d>` of the uncorrected surface (`.annot` appended). Each first
   patch `i`: `rh.defect_<d>_select<i>`. The first and every better first patch: for a better one
   `rh.defect_<d>_best_0_<i>`; then for both `rh.defect_<d>_best_<k>`, `k` counting the defect's best patches from 0.
   In generation `g`: a better replacement of the patch of rank `r`: that patch as `rh.defect_<d>_surf_<g-1>_<r>`, the
   new one as `rh.defect_<d>_best_<g>_<r>m` and `rh.defect_<d>_best_<k>`; a better crossover of the patches of ranks
   `a` and `b`: both parents as `rh.defect_<d>_surf_<g-1>_<a>` and `..._<b>`, the new one as
   `rh.defect_<d>_best_<g>_<i>c<a>_<b>` and `rh.defect_<d>_best_<k>` (`i` its place in the generation); a better
   mutation of that crossover the same with `cm` for `c`. After each generation its best patch:
   `rh.defect_<d>_generation_<g>`.
3. With **`-movie`** (only with `-save`) each first patch and each better patch of the generations is saved once more
   as `rh.defect_<d>_movie_<m>`, `m` counting from 1 over the whole run.
4. **The random search** saves the volumes, the first and each better patch as `rh.defect_<d>_best_0_<i>` (its
   iteration) and `rh.defect_<d>_best_<k>`; no movie. The greedy search saves no defect's files.
5. **After either search**, before the patch is made for good, two curvature files of the uncorrected surface:
   `rh.eliminated_<d>` (at each defect vertex with a place on the corrected surface the elimination's number that
   ripped it, §4d; 0 elsewhere) and `rh.rp_fitness_<d>` (the running fitness of §4d at each defect vertex that is not
   discarded; 0 at the defect's others; every other vertex keeps the first file's 0).
6. **At the end** (any search and any `n`), when the corrected surface has orientation changes (the count the program
   reports last, §4e; its messages printed here too): curvature files `orientation_changes` (the uncorrected surface:
   each vertex's change code from its place on the corrected one), `orientation_changes2` (the corrected surface: the
   codes) and `borders` (the corrected surface: -1 at the defects' border vertices), and the surface `new_sphere` (the
   corrected surface on the canonical positions). Curvature names without a hemisphere get the surface's
   (`lh.borders`). The corrected surface stays on its original positions. (The greedy search has just turned every face
   outward, §4f 3, so it writes none of these on the inputs of §6.)
7. **`-mappings`** (n not 0) with the genetic or random search: at the first defect searched, FreeSurfer 8.2.0 prints
   an empty line and `INITIAL MAPPING with <n> vertices`, judges the defect's vertices again (each face around them
   given its area on the canonical positions, negative when its normal points away from the first defect vertex, in
   the defect's order, that has it; then §3's choice of kept vertices from the start; the areas put back), prints `<k>
   out of <n> vertices were eliminated` without a new line, runs that defect's search (the final self-intersection
   check on, as `-intersect 1`), prints `After retessellation of defect <i>, euler #=...` (§4d's line without
   `(v0=...)`) and always ends with a segmentation fault (status 139) **(observed)**. larmorx ends before that search
   with a clear error (status 1; FS-1579), `reproduce` as FreeSurfer. With the greedy search the option does nothing.
   A clean room needs the error only.
8. **The snapshot** (diagnostic bit 0x1000000, the genetic search with `-select 0`): after each defect's first patch
   is scored, the defect's edges added in that patch's order as the greedy search adds them (§4f 1; with `-edge_table
   1` the crossing lists used), `writing surface snapshow to <name>...` (sic, standard error) and the corrected
   surface, without the patch's faces, on original positions, written to `<the sphere's file>_defect<i>_000` (then
   `FS_GII`'s value), `i` counting the searched defects from 0; the state put back. FreeSurfer leaves the original
   edges added again marked as used, so the next patch does without them (FS-1580: larmorx puts them back; `reproduce`
   as FreeSurfer). Never run the official program with a diagnostic bit: its licence check prints the licence file.

## 4h. What the clean room saw from outside **(observed)** (relay 57; the seventh chain's items 21 to 36)

Each belongs to the place named; where the text above says less, this holds.

1. §4 step 4, §4c 6 (the normals' term): the way to a neighbour is taken in `double` (each coordinate widened, then subtracted), and so are the products, the sum, the difference from the first bin and the quotient. With differences in `float` one product in some ten thousand falls into another bin.
2. §4b 3, 8 (`-edge_table`): a list is in the table's order, the earlier edges first. An edge that none crosses is exchanged as without lists, and that exchange is **not** noted in the table of where each edge stands: a later exchange with a crossing edge goes to the place where that edge was before. Of a list that is not whole, the part that is there is asked first, then the surroundings.
3. §4c 2, type 3: the reach order's numbers: one number an **edge** (both its new ends get it), counted from 1 in each patch, and only when the edge reaches a new vertex. The border's vertices keep the number of the first patch of the **run** that reached them (never cleared, not between defects either); the kept ones begin anew. So a patch hangs on those before it, and the last scoring can differ: `Warning - incorrect dp selected!!!!(<new %f> >= <best %f> ) `.
4. §4c 2, other types: the variance is the mean of the squares less the square of the mean, both over the whole patch's number of vertices. With `-wi` and `-match 0` a vertex that such a smoothing does not choose stands where another patch moved it last.
5. §4c 6: `normal vector of length zero` only for a vertex with faces; the `first/second tangent vector ...` lines come with the scoring, before the patch's own line.
6. §4d: `BEST PATCH #` counts from 1. `FS_DEBUG_PATCH` counts every defect, those done in the table's order too. A search ended by `FS_DEBUG_PATCH_N` adds nothing to the run's mutations and crossovers.
7. §4 step 1, the greedy search: where **no** defect keeps a vertex, the surface keeps the given count of vertices: as many as the defects have lie at (0, 0, 0) at its end, without neighbours or faces (**FS-2400**, the clean room's; rule A: they are left out by default). With `USE_RANDOM_TOPOLOGY_CORRECTION` alone (no `-ga`, no `-random`) the initial statistics are not printed; the count of the random search is `-niters`' (one variable).
8. §4g 1 to 3, `-save`: a better replacement's files are named by its parent's **place** in the generation (`best_<g>_<place>m`, `surf_<g-1>_<place>`), a crossover's by its parents' ranks; `<g>` counts from 0, so the first generation's parents are `surf_-1_...`. `best_<k>` is written for the first patch too.
9. §4g 2, the annotation: a colour's last byte is the sign of its third number (`0xffe1e100` for 0, 225, 225; `0x004e3ecd` for 205, 62, 78); of a vertex's edges those between two of the defect's own vertices are written first; no number for a colour table follows the pairs.
10. §4g 5: in `eliminated_<d>` the vertices that were not kept from the start hold 1; an elimination of a tenth has the number of the next one of a fifth (1 at the start of the run, one more after each elimination of a fifth that took something); the states are those at the search's end, not the best patch's; so are `rp_fitness_<d>`'s zeros.
11. §4e, §4g 6: with `-save` (any search, any number) the line about the orientation change is printed once more, after `tessellation finished, orienting corrected surface...`; vertices taken out are not looked at there. The written surface has no command line in its tags; its geometry is `valid = 1`.
12. §3: a missing sphere is told as `MRISread(<file>): could not open file` (no other form of the file is looked for); a missing original surface as `MRISreadOriginalProperties: could not read surface file <name>` besides.

## 5. Failures, defects and their switches

`larmorx_core::defects`: FS-1523 (`-sphere_smooth` negative: FreeSurfer smooths for about 2^32 rounds; larmorx: a
clear error), FS-1524 (more than 25,000 defects: FreeSurfer writes past its list; larmorx keeps all), FS-1525 (an
option's value missing at the end, or no hemisphere: a name used as `(null)`, a number crashing; larmorx: a clear
error), FS-1526 (`-sdir`, `-suffix` or `SUBJECTS_DIR` of 1,024 bytes or more: FreeSurfer aborts; larmorx: a clear
error), FS-1527 (a volume's name of 1,020 bytes or more before `.mgz`: FreeSurfer aborts; larmorx: the whole name),
FS-1528 (a histogram value at bin 256: FreeSurfer counts it past the histogram; larmorx: the last bin), FS-1529 (a
defect volume intensity below -0.5 or a mean past bin 255: FreeSurfer reads outside the histogram; larmorx: the
nearest bin, both modes), FS-1530 (an intensity outside 0 to 255 stored as a byte: undefined in C, the low byte;
larmorx: clamped, `reproduce` the low byte), FS-1561 (the weights' messages print 1.000; larmorx: the value set),
FS-1562 (more original edges at a vertex than 25 plus its neighbours, or more than 40 clusters around an edge:
FreeSurfer writes past its lists; larmorx: the lists grow, both modes), FS-1563 (every other neighbour in the
smoothing: kept), FS-1564 (the remaining parents' weights not relative to the best: kept), FS-1565 (a rank never given:
larmorx reads the first patch, both modes), FS-1566 (no second parent: FreeSurfer loops forever; larmorx: an error),
FS-1567 (the elimination's count of unused vertices: kept), FS-1568 (the elimination's early end by place: kept),
FS-1756 (the crossing faces taken out of positions that are not written: by default out of the written ones; `reproduce`: FreeSurfer's file), FS-2207 (the volume term's corner weights take an obtuse corner for a right one, §4c 7: by default its own angle, `reproduce` as FreeSurfer. Measured on 2026-12-27 by the rule of `specs/freesurfer-mris-fix-topology.md` §6 (b) to (e), written down before: a copy of FreeSurfer's program with this one change, recon-all's call on the twelve recorded hemispheres, 410 defects: every hemisphere gets another surface, and every one of the ten measures lies within FreeSurfer's own spread: the patches' fitness 0.037 above its mean, 9.5 % of them less fit than each of its seven runs (its own runs: 11.7 %), the patches 0.130 mm from its own (its runs from each other: 0.133), the white surfaces near them 0.113 mm (0.115)), FS-2208 (the two
`face area` lines without numbers: the face areas' mean, spread, least and largest by default; `reproduce` FreeSurfer's line), FS-2209 (`-correct_defect`
ends with status 252 though it did what it was asked: the same words and status 0 by default; `reproduce` 252), FS-2206 (`-wi` writes the original surface's positions as read, the patches' matched ones inside them, under the inflated surface's name: by
default the kept vertices' inflated positions, noted; `reproduce` FreeSurfer's), FS-1755 (the edge table's cost knows no intensity for a defect vertex: kept, both modes), FS-1569 (more than 1,000 patches: FreeSurfer writes past its room; larmorx's grows), FS-1570 (a negative patch count:
an error), FS-1571 (a condition message of 256 to 1,023 bytes, as when a long folder's existing file is identified:
FreeSurfer aborts, `reproduce` too (status 134); by default larmorx keeps 256 bytes), FS-1572 (the random search without iterations: FreeSurfer crashes; larmorx:
an error), FS-1573 (`-variable 1`: a walk before the start of a neighbour list; larmorx skips those places), FS-1574
(`-variable 1`: the crossing test reads a removed vertex's missing neighbour list: FreeSurfer crashes; larmorx goes on,
`reproduce` status 139), FS-1575 (`-variable 1`: a face added that its vertices cannot take: the assertion, kept),
FS-1576 (`-edge_table 1`: the crossing test's arc set revised before it was made: FreeSurfer crashes; larmorx makes it,
`reproduce` status 139), FS-1577 (both crossing tests disagree: FreeSurfer's message and its deliberate crash with
`reproduce`; by default the one-by-one answer), FS-1578 (a `-save` file name of 500 bytes or more: FreeSurfer writes past
its buffer; larmorx the whole name, both modes), FS-1579 (`-mappings`: §4g 7), FS-1580 (the snapshot: §4g 8). The joint
histogram's range check: `gray/white vals out of [0 255] range (<nint(val2)>, <nint(val)>)` and status 1 when
`nint(val2)` is negative or above 255, `val2bak` is negative (any negative value) or `nint(val2bak)` is above 255.

## 6. Validation plan

- The recorded steps (`oracles/freesurfer-8.2.0/runs/`, 18 runs x 2 hemispheres) with `-diagonly`: the three defect
  files must equal the recorded ones byte for byte (the replica: 36 of 36 in both modes).
- Black-box runs of the official program on small synthetic spheres with folds (the defect files are written before
  any search): the defect files, the reported counts and the initial statistics' lines.
- The help (§1's `-help`) **(observed)** from the official program.
- §4b's state (the defect volumes, the saved vertex states, the clusters, the first orders and each first patch's
  retessellation) is checked by the replica against FreeSurfer's own functions on all 36 recorded steps; a clean room
  checks it through the program's final surfaces when the search is complete.
- The whole program on the 36 recorded steps (recon-all's `-ga` call): `?h.orig.premesh` and the three defect files
  equal to the recorded ones (the surface's provenance aside), the messages equal to recon-all.log's (as multisets of
  lines, paths and times aside) **(observed: the replica 36 of 36)**. A clean room is judged on the surface against
  FreeSurfer's own spread (the search's path changes with the last bit of a fitness).
- The program's default (the greedy search and the division) on the 36 recorded steps' inputs (the recorded command
  without `-ga`): the four outputs and both streams equal to the official program's **(observed: the replica 36 of
  36, see the findings)**; `-ga -variable 1` on four of them: the official build crashes on each (two assertions, two
  segmentation faults).
- Black-box runs with the environment (`FS_DEBUG_PATCH=1`, `FS_DEBUG_PATCH=0 FS_DEBUG_PATCH_N=2`,
  `FREESURFER_intersectDefectEdges_stats` with the genetic and the greedy search, `_old`, `_old` with `_new`) on the
  golden inputs: equal to the official program **(observed)**; `USE_RANDOM_TOPOLOGY_CORRECTION` alone: the official build crashes
  (status 139) after `best patch # is 0 - total number of generated patches -1` **(observed, 3 of 3)**.
- §4g's files: every file of `-save`, `-movie` and `-mappings` runs on the golden inputs (short and whole genetic
  searches, the random and greedy ones, one defect or all, `-smooth 3`, no volume term, no elimination, a folder that does
  not exist; and the same inputs with one face away from the defect turned inside out, for 6.) equal to the official
  program's, with its status and streams **(observed: the replica 27 of 27 cases)**. The snapshot has no official run.
- Black-box golden runs: a sphere of 98 vertices with a handle (a tube of six triangles between two nearby triangles,
  genus 1) as white (radius 9), inflated (13.5) and sphere (100) surfaces, with 32^3 brain and white-matter volumes:
  recon-all's call with `-niters 3 -patches 4` gives one defect of 10 vertices, `After retessellation of defect 0
  (v0=8), euler #=2 (92,270,180) : difference with theory (2) = 0`, `5 mutations (38.5%), 8 crossovers (61.5%), 0
  vertices were eliminated`, `6 vertices and 0 faces have been removed from triangulation` **(observed)**.
