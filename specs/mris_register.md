# `mris_register` (FreeSurfer 8.2.0): behaviour spec

Status: recon-all's call and every option (queue items 3.5-13 and 3.5-14; relays 78, 79 and 81 of track C). Written by the replica's author as the spec writer: behaviour, maths, conventions and messages, for the
clean room, which works from this file, the library modules' specs and black-box runs of the official program only. **For recon-all's call the clean room follows
`specs/freesurfer-mris-register.md`** (program level: the method as mathematics, what is free, the judging rule); this file is its "options spec":

- `specs/mrisp_paint.md` §3: the map on the sphere, its reading and its sampling at a surface's vertices ("sampling
  A" below);
- `specs/mris_sphere.md`: the integration step and its terms (§5), the negative faces' removal by smoothing (§10), the
  status and the snapshots (§11), the threads (§12);
- `specs/mris_inflate.md`: the distance term and the spring term (§4), the line minimization (§4b), the SSE (§5), the
  log of the integration parameters (§7);
- `specs/freesurfer-surfio.md`: the surface read and write, the curvature files, the original and canonical positions'
  reads, the neighbourhood sizes (§88) and their reset (§144.3), the metric properties (§38), the projections (§152.2,
  §154), the averaging of gradients (§104.1), the tangent planes, the second fundamental form, the normalized curvature,
  the rotation, the sampled long-range distances (§140.1), the eversion (§144), annotations and labels;
- `specs/freesurfer-core.md`: the version options, the help, C's `atoi`/`atof`/`sscanf`, `nint`, the table
  arctangent (`FREESURFER_fastApproxAtan2f_use_atanf2`), the error messages and exit codes.

Conventions: as `specs/mris_sphere.md` ("prints" is standard output, "reports" standard error; `float` arithmetic one
rounding per operation in the order written, ⊕ ⊖ ⊗ ⊘ in float, + - × / in double). FZERO(x) is `|x| < 2^-23`.
**(observed)** marks what runs of the official program showed.

recon-all runs it once per hemisphere in the subject's `scripts` folder: `mris_register -curv -threads N ../surf/lh.sphere
$FREESURFER_HOME/average/lh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif ../surf/lh.sphere.reg`: the subject's sphere
moved so that its folding lies on the average subject's.

## 1. The command line

`mris_register [options] <surface> <template> <output>`. The version options first (`--version` or `--all-info`; alone:
status 0). Then prints an empty line, `cwd <folder>`, `cmdline <the whole command>`, an empty line. Options are read while
the next argument starts with `-`, compared without case; a value missing: FS-1584. W: reported, P: printed.

| option | effect | message |
|---|---|---|
| `--help`, `--usage`, `-?`, and what begins with `-h` or `-u` | the help, status 1 | |
| `--version` | the version reported, status 1 | |
| `-trinarize t` | curvatures cut to -1, 0, 1 at ±t (§3) | P `binarizing curvatures with threshold = %f` |
| `-median`, `-nonorm` | the normalization by the median, or none | P `using median normalization`, `disabling normalization` |
| `-vnum n m`, `-distances n m` | long-range distances over n rings, m neighbours each (`atof`, truncated) (§3) | W `nbr size = %d, max neighbors = %d` |
| `-sigma s` | one more blurring width (at most 10: `mris_register: too many sigmas specified (10)`, an error); they replace the list 4, 2, 1, 0.5 (FS-1581) | |
| `-vector` | reports the fields' list, status 1 | (observed text) |
| `-annot f` | the annotation read, the medial wall left out (§2) | W `zeroing medial wall in %s` |
| `-keep-label f` | only the label's vertices kept (§2) | P `keep_label %s` |
| `-rotate a b g` | the surface turned first (degrees) | W `rotating brain by (%2.2f, %2.2f, %2.2f)` |
| `-reverse` | the surface mirrored in x | W `mirror image reversing brain before morphing...` |
| `-min_degrees d`, `-max_degrees d`, `-nangles n` | the rigid search (0.5, 64, 8) | W `setting min angle for search to %2.2f degrees`, `... max ...`, `setting # of angles/search per scale to %d` |
| `-jacobian f` | the areas' ratios written to f (§6) | P `writing out jacobian of mapping to %s` |
| `-dist w`, `-area w`, `-parea w`, `-nlarea w`, `-spring w`, `-corr w` | weights (`%f` scans); any of them keeps the program's defaults (distance 5, parametric area 0.1, nonlinear area 1, correlation 1) instead of (5, 0.2, 1, 1) | W `l_dist = %2.3f`, `using l_area = %2.3f`, ... |
| `-norot` | no rigid search | W `disabling initial rigid alignment...` |
| `-inflated`, `-noinflated` | start from the inflated surface, or not | W `using inflated surface for initial alignment` (both) |
| `-multi_scale n` | §5 | W `using %d scales for morphing` |
| `-nsurfaces n` | the surfaces used end before the n-th (0: three) | W `using %d surfaces/curvatures for alignment` |
| `-infname s` | the inflated surface's name (its curvature `s.H`), and start from it | P `using %s as inflated surface name, and using it for initial alignment` |
| `-nosulc` | no rigid search, only the last surface | W `disabling initial sulc alignment...` |
| `-sulc s`, `-curv0 s`, `-curv1 s`, `-curv2 s` | the curvature files' names | W `using %s to replace 'sulc' alignment`, `using %s as curvature function for surface %d.` |
| `-surf0 s`, `-surf1 s`, `-surf2 s` | the surfaces' names of `-1`'s template | W `using %s as input surface %d.` |
| `-threads n` | the thread count | |
| `-lm`, `-search`, `-adaptive`, `-m x` | the step: line minimization (the default), line search, adaptive, momentum x | W `integrating with line minimization`, `integrating with binary search line minimization`, `using adaptive time step integration`, `momentum = %2.2f` |
| `-dt x`, `-dt_inc x`, `-dt_dec x`, `-error_ratio x` | the step (0.9; the base step 0.2 x), its growth and cut (1, 1), the error's ratio (1.1) | W `momentum with dt = %2.2f`, `dt_increase=%2.3f`, `dt_decrease=%2.3f`, `error_ratio=%2.3f` |
| `-remove_negative n` | 0 skips the last smoothing | W `%sremoving negative triangles with iterative smoothing` |
| `-curv`, `-nocurv` | the smoothed white surface's curvature last (the default), or not | W `using smoothwm curvature for final alignment`, `NOT using ...` |
| `-sreg f` | the start's positions read from f | W `starting registration with coordinates in  %s` |
| `-nbrs n` | the neighbourhood before the registration | W `using neighborhood size=%d` |
| `-tol x` | the tolerance (0.5; `%e` scan, none: `mris_register: could not scan tol from <x>`, an error) | W `using tol = %2.2e` |
| `-canon s`, `-o s` | the canonical (`sphere`) and original (`smoothwm`) surfaces' names | W `using %s for canonical properties...`, `using %s for original properties...` |
| `-nonmax` | FS-1586 | W `applying nonmax supporession prior to registration` |
| `-c f` | the surface's curvature read from f first (used by nothing later but `-nonmax`'s message) | |
| `-a n`, `-n n` | the averages (1,024), the steps per round (25; 0: only the rigid search) (`%d` scans) | W `using n_averages = %d`, `using niterations = %d` |
| `-s x` | the distances scaled; the map's size with `-1` | W `scaling distances by %2.2f` |
| `-1` | the template is another subject's sphere (§2) | P `treating target as a single subject's surface...` |
| `-p n`, `-rusage f` | nothing; `-e x`: the weight of `-L`'s error (§3d; 10,000) | W `limiting unfolding to %d passes`; P `setting l_external = %2.1f` |
| `-ocorr x` | the weight of the overlays after it (1; §3b) | P `setting overlay correlation coefficient to %2.1f` and W `dt_decrease=%2.3f` |
| `-overlay-dir d` | the overlays' folder beside the surface's, `label` without it (§3b) | |
| `-init` | with several fields, the registration made twice (§3b) | W `use initial registration` |
| `-addframe f n w p` | several fields (§3b): field f, place n in the atlas, weight w and polar weight p (a weight below 0 is 0) | W `adding field %d (%s) with location %d in the atlas` (`(null)` for a field without a name) |
| `-overlay name n`, `-distance name n` | several fields (§3b): a file of values, averaged n times (`atof`, cut); a distance field is normalized by its largest value; the first starts the places at 0, each takes the next | P `reading overlay from %s and smoothing it %d times` |
| `-reg f` | the surface turned by the rotation of a transform (§2, 1b) | |
| `-vsmooth` | a smoothness that varies (§3c) | P `using space/time varying smoothness weighting` |
| `-topology` | steps that turn no triangle over (§3c) | W `preserving the topology of positive area triangles` |
| `-lap w` | the Laplacian's weight (§3c) | W `l_laplacian = %2.3f` |
| `-w n` | a log, files of the features and a snapshot every n steps (§6a) | W `using write iterations = %d` |
| `-v n` | the diagnostic vertex | |
| `-L label classes name` | a label held in place by a classifier (§3d); three values | the failures of §3d |

Anything else reports `unknown option <arg>`, status 1. Then prints the curvatures' names (`0 inflated.H`, `1 sulc`, `2
smoothwm (computed)`: a surface's name where there is no file). Fewer than three arguments left: the help, status 1. Prints
the version, then two blanks and the version.

**A last option without its value** does not always crash **(observed)**: `-sreg`, `-annot`, `-keep-label`, `-jacobian`, `-infname`, `-surf0` to `-surf2`, `-canon`, `-o`, `-rusage` and `-reg`
print `(null)` in their message, then the help, status 1. `-surf0` to `-surf2` name the surfaces of `-1`'s template (§2 item 4) and change nothing without it: the subject's own curvature is computed from `-o`'s surface (`-infname`'s for the first feature).

**The settings' line** holds the flags as one number: `-topology` 8192, `-multi_scale` 32768 **(observed)**.

**Single and double.** As `specs/mris_sphere.md` §1 says: `-dt`, `-dt_inc`, `-dt_dec`, `-error_ratio`, `-m`, `-tol` are doubles (the message of `-dt 0.595` shows `0.59`, that of `-m 0.595` `0.60`), a momentum step takes its momentum, step and tolerance as floats; the
weights, `-rotate`'s, `-min_degrees` and `-max_degrees`' angles and `-s` are floats.

## 2. The read and the preparation

1. The base name: the output's last name part after its first `.` (`sphere` without one) (FS-1585). Reports `reading surface
   from <surface>...`; the surface read (none: `mris_register: could not read surface file <name>`, an error).
1b. `-reg f`: prints `Reading in reg file <f>`; the transform read (`specs/freesurfer-volume.md`'s; none: status 1); one that is not
   tkregister's kind: prints `Changing LTA to TKR` and made so; prints `Extracting rotational components`; its first matrix
   becomes the rotation alone of its affine parts (inverted, no shift, no scale, no shear, inverted again); prints `Applying
   rotation matrix to surface`. Then the transform goes the way the volume geometries say, equal within 0.001: as it stands when
   the surface's geometry is its source; inverted when it is its destination (prints `MRISltaMultiply(): inverting LTA`); neither:
   `vg surf ------------------------`, the surface's geometry (`volume geometry:` and its seven lines), `LTA ------------------------`, the transform as a file holds it, `------------------------`, `ERROR: MRISltaMultiply(): LTA does not match surface vg`,
   `   src diff no <n>`, `   dst diff no <n>`, `   vg_isEqual_Threshold = 1.000000e-03`, status 1; a surface without a geometry: prints `WARNING: source surface vg
   is not valid, assuming direction of transform is right`. Source and destination equal with a matrix that is not the identity
   (within 0.001): before all of this, also for a surface without a geometry, an empty line, `INFO: MRISltaMultiply(): LTA src and dst vg's are the same and reg is not identity.`, `  Make sure you have the direction correct!` and an empty line. The inverse of tkregister's matrix applied to every vertex (float; printed between `MRISltaMultiply():
   applying matrix` and a line; the matrix with five decimals); a negative determinant: a note, and every face's order reversed (a rotation alone never has one: not reached from here). The surface has the other
   geometry then.
2. The neighbourhood of 1. `-annot`: the annotation read (none: `mris_register: could not read annot file <name>`, an error);
   prints `ripping medial wall...`; every vertex whose annotation is the colour table's `Unknown` or `Medial_wall` (without case)
   ripped, and every face with such a vertex (a file that cannot be read ends the program with status 252, after the reader's messages; the list printed before `Too many errors!` leaves the ripped vertices out); when the table lacks one of the two names, a vertex whose annotation the table
   does not hold counts too. `-keep-label`: every vertex outside the label ripped (not the faces), prints `Ripping %d vertices
   from label <name>`.
3. `-rotate`. `-c`: reports `reading source curvature from <f>`; the file read as any curvature file, with its messages; a missing one is no error, and nothing uses it.
4. The template. Reports `reading template parameterization from <template>...`; the map read (none: `mris_register: could not
   open template file <name>`, an error; a file that is neither a TIFF nor a volume: `hips is not supported` or the reader's message, then a crash: FS-2336, status 1 by default). A TIFF's pages hold the map's rows by their orientation tag (`specs/freesurfer-io.md` §148 item 4): as they stand for
   bottom-left (4: FreeSurfer's atlases), from the last to the first for top-left (1). For each surface k (0 the inflated, 1 the sulcal depth, 2 the smoothed white one)
   frame 3k is a mean, 3k + 1 its variance. How many there are is never asked (**FS-2342**): recon-all's call reads eight of the atlas's nine (0, 1, 3, 4, 6, 7); a map with fewer than its call reads (a volume of six slices, `atlas.tif#2`) is read past its end: aborts, `delta is not finite`, runs that do not end. Both modes: `mris_register: the template has <n> frames of the <m> this registration reads (three a feature): <file>`, status 251, before anything is computed; a call that needs fewer (`-nocurv`, `-nsurfaces 2`) takes the same file.
   **With `-1`** instead: reports `reading spherical surface <template>...`, reads it; the two letters before the first `.` of its
   last name part are its hemisphere (no `.`: `mris_register: could no scan hemi from <name>`, an error, status 255; a surface that does not read: an empty message, status 255); a map of `nint(256 s)`
   columns (`-s`), twice as many rows and nine frames of 0; for each k its curvature file `<folder>/<hemi>.<curvature k>`, or
   without a name the mean curvature of the surface `<folder>/<hemi>.<surface k>` on a neighbourhood of 3, normalized (a file that does not read: `mris_register: could not read curvature file '<file>'`, status 0, as FS-1752); reports
   `computing parameterization for surface <file>...`; the map of it (§4) in frame 3k; frame 3k + 1 all 1.
   With overlays (`-overlay`, `-distance`): the template must have three frames for each (`template frames (%d) doesn't match input
   (%d x %d) = %d`, an error); **with `-1`** its frames come from the template surface's own files `<folder>/../label/<hemi>.<name>`
   (none: `mris_register: could not read overlay from <file>`, an error) instead of its three curvatures: normalized, reports `computing
   parameterization for overlay <file>...`, the mean's frame the map, the variance's 1, the count's 0.
5. The weights' defaults (§1). `-nbrs` above 1 sets the neighbourhood. The surface **centred first** (the middle of its bounding box, that of the positions as they are now, moved to 0: a surface just
   read never has a sphere's kind, whatever its name, so `specs/freesurfer-surfio.md` §152.2 centres it; the recorded spheres' boxes lie within 0.004 mm of 0), then projected onto the sphere of 100 mm (a
   parameterized sphere from now on: no later projection centres it), its metric properties; more negative faces than `nint(0.8 faces)`: prints `!!!!!!!!!
   everted surface detected - correcting !!!!!!!!!!!!!!` (two blanks before `everted`) and everted back.
6. The original positions `<hemi>.smoothwm` beside the surface (their distances, areas and angles are what the
   registration keeps; a failure: prints `ERROR <n> from MRISreadOriginalProperties().`, status 1). **`orig_area` of every scale below is the sphere's own total area** at this
   moment (its faces' sum), not the original surface's: the area and distance scales are 1 but for the fourth decimal (**observed**: 125659.05 over 125663.70), so the
   original distances and areas are compared unscaled. Then the canonical positions
   `<hemi>.sphere` (`mris_register: could not read canon surface <name>`, an error). **They give the sphere's radius `R` from here on**: the mean distance of the canonical positions from the
   middle of their box, rounded to a whole number (`specs/freesurfer-surfio.md` §26): 100 for `<hemi>.sphere`. With `-canon` of a surface that is no sphere of 100 mm, `R` is that surface's: the samples of §4 (`R` there) use it at once, the
   positions still at 100 mm, so the first energies differ in their last digits only (the first rotation's search, §4c, keeps 100 in its `sqrt(R R - z z)` whatever this radius is); the first projection then puts the surface on the sphere of `R`, where it stays and is written **(observed**: `-canon smoothwm` on a small head of mean radius 44.48: the output
   lies at 44.00 mm; `-canon inflated`, 57.16: at 57.00**)**. Kept in both modes (rule C).
   `-reverse` mirrors both, the x of the unripped vertices alone (the neighbours keep their order, as after `-reg` with a mirror), **and `R` is taken from the mirrored canonical positions again**: with vertices ripped on one side (`-keep-label`, `-annot`) the box's middle moves and `R` falls (95 in place of 100 on a small head) **(observed)**. The surface is measured right after the unripped vertices are mirrored: those that then fall on others are moved by random draws there, and with no feature at all their folds count for FS-2339. `-sreg`'s positions (a file that does not read ends the program with the reader's
   messages, no output and status 0: FS-2335, status 1 by default).

## 3. The registration

Prints `MRISregister() -------`, `max_passes = %d `, `min_degrees = %f `, `max_degrees = %f `, `nangles = %d ` (each line with a
blank at its end), the parameters' log, `--------------------`.

1. **The distance term's divisor.** The neighbourhood is set to 3, its mean count of neighbours `m3` kept, the neighbourhood set
   back to 1. From the first surface on, the surface's mean count of neighbours is `m3` (about 36) though its neighbourhoods
   have about 6: the distance term is that much weaker. FreeSurfer keeps this on purpose (its atlases were made so); with
   `MRIS_REGISTER_NEW_BEHAVIOR` in the environment the true count is used.
2. The original distances. With `-vnum n m` and n above 3: prints `sampling long-range distances`, up to m neighbours of each
   ring from 2 to n sampled on the original surface (n of 200 or more: FS-1587). FS-1760 below.
3. The parameters' log reported. The first surface: 2 with `-nosulc` (reports `will not use the sulcal depth map`, `will not
   rigidly align the surface`), 0 with `-inflated`, else 1.
4. For each surface k up to 2 (or `-nsurfaces` - 1; without `-curv` only up to the first aligned one):
   a. Its curvature: with a file's name prints `<k> Reading <hemi>.<name>`, reads it (`MRISregister: could not read curvature file
      '<name>'`, an error that ends the program with status **0** and no output, FS-1752; status 1 by default); else prints `<k> Reading <surface>`, reads that surface's positions (`MRISregister: could not read
      surface file <name>`, an error), and takes the mean curvature on the surface's largest neighbourhood, the positions and the
      neighbourhood of 1 then put back (`-o`'s surface is this one too). `-nonmax` (FS-1586) replaces a feature's numbers once, right after its normalization, **before `-trinarize` cuts them** and before any map, at the places the surface then has:
      the white surface's for its curvature; with `-1` the template's map is made before it and stays. Normalized (minus its mean, over its standard deviation; each normalization prints
      `curvature mean = %2.3f, std = %2.3f`), then `-nonmax`, then `-trinarize`d (a file's feature only, never one computed from a surface; a ripped vertex's number stays as it is). With `-keep-label` or `-annot`, `-nonmax` crashes FreeSurfer exactly when no two of the vertices that stay are neighbours (the mean distance between neighbours is 0 over 0): FS-2340. This is the surface's curvature `C`. The exit status after a file that does not read is the error's own number.
   b. For k = 2 with `-curv`: the tolerance doubled, the correlation weight over 20, the spring weight 0.5, the log reported. For
      k = 0: at least 256 averages, the correlation weight over 3, the log reported (both undone after the surface).
   c. For each width s of the list (4, 2, 1, 0.5):
      - `S`: the map of `C` (§4: 256 columns, 512 rows), blurred with s; `T`: the template's frames 3k and 3k + 1 blurred with s;
      - `T`'s mean sampled at the surface (sampling A), normalized, made a map again (§4) in `T`'s place; the same for `S`; the
        vertices' curvatures are now those of `S`, normalized: what the correlation compares;
      - the first time (not with `-norot`): the rigid search (§4c), at the first width; after `-inflated` for the inflated surface **and again** for the next one's first width. `-n 0` leaves the widths here; with
        `-norot` it goes on, and every round below runs with no step (the first energies are still computed);
      - the momentum cleared; the very first time a round of 16,384 averages first;
      - a round from `-a`'s averages.
      A round at A averages is an integration (`specs/mris_sphere.md` §5, "One integration", with the correlation term of §4b after the
      area terms, the sphere's projection and at most `-n` steps) at A, A/4, A/16, ... down to and with 0 (integer divisions);
      for k = 0 down to 256 (FS-1590). The weights: nonlinear area 1, parametric area 0.2, distance 5, correlation 1.
5. Faces still negative: one more round from 64 averages with a tenth of the tolerance, 100 times the nonlinear area's weight and
   the parametric area, spring, correlation and distance weights over 100. No projection follows the last round. It runs with `-n 0` too (its energies and projections). With no feature at all (`-nosulc -nocurv`, `-nsurfaces 1`) item 1's mean count was never put in place: the surface keeps that of its neighbourhood of 1, and with negative faces FreeSurfer crashes here unless `-corr 0`: FS-2339 (the folds are taken out without a map by default).
6. The parameters put back but the step count. Prints `MRISregister() return, current seed <n>`.

## 3b. The registration by several fields (`-addframe`, `-overlay`, `-distance`)

In place of §3 (and of `-multi_scale`). With `-init` twice, the first time with the correlation weight of §3's one field still
there (the first field's normalized numbers against the template's first three frames **as the fields left them**: a field of place 0 has blurred and remade frame 0; without any field of place 0 frame 0 is not blurred at all), the second (or only) time without it; the
rigid search the first time only. No round of 16,384 averages.

A field: its number (0 the inflated surface's mean curvature, 1 `sulc`, 2 the smoothed white surface's mean curvature, 3 to 13 the
files `-vector` lists, 14 an overlay, 15 a distance transform), its place n in the atlas (frames 3n, 3n + 1, 3n + 2: mean,
variance, count of subjects), its weights `w` and `p`. Numbers 7 to 13 and 15 are distances. A number outside 0 to 15: an empty line, `ERROR: unknown field`, status 255. With `-addframe` 14 and 15 are files too, `<hemi>.overlay` and `<hemi>.distance_transform`. A place the average brain's file does not hold: FS-2337 (status 252 by default); two fields at one place (an overlay's places count from 0 whatever `-addframe` said): FS-2338. A number twice: reports `ERROR: field
already exists`, status 1. More than 50: FS-1768.

1. The original distances: FS-1763. The parameters' log is not reported. Without a field of `w + p` other than 0 (FZERO) the
   registration ends here. Reports `MRISvectorRegister will use %d fields`.
2. Each such field: reports `  -loading field %d with correlation coefficients ( %2.1f , %2.1f )...`; its values: an overlay's file
   `<folder>/../label/<hemi>.<name>` (or `<folder>/../<d>/...` with `-overlay-dir d`; prints `reading overlay file <file>...`; none:
   `mris_register: could not read overlay file <file>`, an error, status 252, that of `-1`'s template surface 255; `specs/freesurfer-surfio.md` §124.5's reader, which reads the new binary format without a line of its own; with a colour table on the surface the medial wall is left out
   again: `ripping medial wall...` is printed and done after an overlay's file is read **and after each width's maps are made, for every kind of field**), a curvature file `<hemi>.<name>` (none: reports `MRISvectorRegister: could not read curvature file '<file>'`, `setting up
   correlation coefficient to zero`, both weights 0 but the field still in the lists below: it counts nothing in the error though its numbers are 0/0 after the normalization), or the mean curvature of a surface
   (FS-1766). Its averages: FS-1765. Normalized: as §3, or a distance divided by its largest value above 0 (prints `normalizing max
   %2.1f to be in [0 1]`). Kept as the field's own values `V`.
3. For each width s of the list (`-sigma`'s stay):
   a. reports `blurring %d target fields (means and variances)...` (these words even where only the means are blurred); `T`: the template's frames of the fields blurred with s, the
      means only when the template's third frame's first pixel is at most 1 (an atlas of one subject), else means and variances;
      each blur makes its own weights;
   b. each mean of `T` sampled at the surface (sampling A), reports `normalized target field %d (frame = %d(%d) - field = %d)...` (the
      field's index, its place, its frame, its number), normalized, made a map again (§4) in `T`'s place;
   c. the maps of the fields' `V`, **of the atlas's size** (its columns and rows, not 256 by 512; a ripped vertex puts in the number it held: the sample of its field's `T`, not normalized), reports `blurring %d source field (means only)...`, blurred, sampled at the surface, reports
      `normalized source field ...`, normalized: the fields' values the correlation compares;
   d. the first time (not with `-norot`) the rigid search: from the largest angle down by halves to the smallest (double radians), for
      z's angle a (outside), y's b, x's g, each from -d to d in steps of `2 d / N` added up while not above d: the surface turned by them (float), the error of
      (e) below (**without `-L`'s error**); the lowest, when below the error of the surface as it stands and not three angles of 0, taken before the next
      halving (the step count up by 1);
   e. a round from `-a`'s averages down to 0, as §3's, with this correlation: the error, added last to the SSE, the sum over the
      fields of `(w + p)` times the sum over the unripped vertices of `((c - t) / s)^2` (double; `s` as §4b, at least 0.01 for a
      distance); the gradient: for each vertex and each field with `w`, in order, §4b's with `a = w (t - c) / s` in double; then,
      with a field of `p`, FS-1767. A gradient that is not finite: `mrisComputeVectorCorrelationTerm: delta is not finite at vno <n>` (§4b's name is another). The samples are sampling B with two differences: the azimuth is `atan2(y / R, x / R)` and `phi`
      `atan2(sqrt(R R - z z), z)`, both in double, stored as float (`R R` and `z z` each a float product, their difference and the root double, `y / R` and `x / R` double quotients).
4. The tolerance over 10, the nonlinear area's weight times 5 (both stay for a second registration), and one more round.

A sphere whose bounding box is centred more than 0.1 from the origin: FS-1764.

**The polar weight** (FS-1767). For each field with `p`, over the unripped vertices, the sums of `(t - c) / s` (`s` float) times the
slopes of the mean over a turn of a quarter of a degree each way (`D = 2 pi 0.25 / 360`): around z the offset `(y D, -x D, 0)`, around y
`(-z D, 0, x D)`, around x `(0, -z D, y D)` (each stored as float), the slope `(m(p + offset) - m(p - offset)) / (2 D)`. `A` (z), `B` (y), `C`
(x): 0 less `p` times each field's sum, one after the other (float), over the count of unripped vertices. Every unripped
vertex's gradient becomes `100 (A, B, C)`.

## 3c. `-vsmooth`, `-topology`, `-lap`

**`-vsmooth`.** Every vertex has a coefficient `k`, 0 at first. At each step, before the gradient: `e = w_dist ⊗ E_d ⊖ w_corr ⊗ E_c`
(float; `E_d` the vertex's own sum in the last distance error computed, 0 without a distance weight, `E_c` its square in the last correlation error), averaged 64
times over the neighbours; `k` 0.005 up where `e > 0`, else 0.005 down, kept within 0 and 1. The distance error counts each vertex's
squares times `1 - k`, the correlation's gradient is times `1 + k`. FS-1761, FS-1762.

**`-topology`.** The line minimization's last step is taken so (the steps it tries are the plain ones): reports `before : neg = %d - area
= %f ` (the faces whose area at their first corner is not above 0, and the sum of those areas). In vertex order, each vertex from
where the ones before now stand: from its position P **as it is, not projected first** with the step `d` (its gradient times
the step, float), it goes to the projection of `P + q d`, `q` the first of 1, 0.8, 0.6, 0.4, 0.2 and 0 that its triangles let: in its
faces' order, a face whose area at the vertex was not above 0 at P is passed over; for another, `q` goes down until its area is
above 0. A face passed is not looked at again. Reports `after : neg = ...`. An area here is signed by the side the origin lies on. **The arithmetic**: `d = (float)(step × gradient)`, `P ⊕ q ⊗ d` in float, and **the projection is `specs/freesurfer-surfio.md` §152.1's, which projects twice** (each time the length in float
under a double root); an area is the whole length of the cross product of the two edges at the vertex (float, no half), so the lines' areas are twice the triangles'. The energies after the step are computed after the usual projection as well.

**`-lap w`.** (The gradient leaves out the vertices of the border, which a ripped **face** makes: `-annot`, not `-keep-label`; the sum of errors counts them.) `m` a vertex's move since the rigid search (its position less the one kept after it; with `-norot` the one read from the
file; float). The gradient, after the correlation's and before the averaging: `w` times the mean over the unripped neighbours of
`m(neighbour) ⊖ m(vertex)` (float sums; the product and the quotient in double, stored as float). The SSE, after the spring's: `w` times
the sum over the unripped vertices of the area scale times the sum over all the neighbours of the squared length of that
difference (the move a float per axis; the difference of two moves and its square in **double**). The energies' line has it as `new sse_lap`, after the springs'.

## 3d. `-L label classes name`: a label held in place

At most 99 times (the 100th: `mris_register: too many labels specified (100 max)`, status 255). Read when the option is met, in
this order, each failure status 255 after the reader's own message:

- the label file, as it is named (`mris_register: could not read label file %s`); only its vertex numbers are used;
- the classifier, a `.gcs` file (`specs/mris_ca_label.md` §2, its two lines of regularization printed too: `average std = ...`, `... covariance matrices regularized`; its sphere from `$FREESURFER_HOME/lib/bem`; `mris_register: could not read
  GCSA file %s`);
- the name's first entry in the classifier's colour table, letters compared without case (`mris_register: could not map name %s to
  index`: FS-2020); its colour gives the annotation `red + 256 green + 65,536 blue`. No colour table: FS-2021.

With any `-L` the registration's total error (§3) starts from the labels' error instead of 0, wherever that error is computed: each
trial of a line minimization, each status line, each rotation of the rigid search (§4c; each label's vertex stands where the rotation puts it), in the registration by several fields too, **but not in its search by halves** (§3b item 3d) **(observed)**. `FREESURFER_logSSE` prints it as `new sse_init : %f ` right after the `mris->` lines, before `sse_area`, when it is not 0. It
is a sum in double precision over the options in order and each label's vertices in order: `-E`'s weight (10,000) for each vertex
whose nearest node of the classifier's sphere of priors (the nearest vertex of the sphere of 100 mm to the vertex's current position,
`specs/mris_ca_label.md`'s search) does not hold the annotation among its labels, whatever its prior. Vertices below 0 are passed over; one
the surface does not have: FS-2022. The error has no gradient: it only decides between steps and rotations.

## 4. The map of a surface, the blur, the samples

**The map of a surface** (frame f of a map of `cols` by `rows`). The surface about the origin as in sampling A (the warning too),
`r` its mean radius (float). Each vertex (ripped ones too): `theta` and `phi` as in sampling A (kept as the vertex's angles unless
the surface was moved), `u = nint(cols phi / pi)`, `v = nint(rows theta / 2 pi)` (the quotients in double, stored as float); a column
past the last folded back (`cols - (u - cols + 1)`), a row past the last wrapped. The frame is 0; then for each vertex in vertex
order its pixel gains `curv ⊘ n`, n the pixel's count of vertices. Then the pixels without a vertex, in passes: in each, every pixel
still open with a filled one among the nine around it (columns -1, 0, 1 outside, rows -1, 0, 1 inside; a column below 0 is `-u`, a
column past the last folded; rows wrapped) takes their mean (a float sum in that order over their count), from the values
before the pass.

**The blur** of a frame with width s: `L = nint(6 s) + 1`, one more when even. For column u, `q = sin(u pi / cols)^2`; its kernel's
length `sqrt(L^2 + L^2 / q)` cut to an integer, at most 4 L (4 L where FZERO(q)), at most `cols - 1` and `rows - 1`; `h` half of it
(integer). **A map of another size than 256 columns** (a made atlas) is blurred with the weights of the subject's map: `L`, `q` and the lengths are those of 256 columns by 512 rows **(observed)**. Each pixel (u, v) becomes `sum(w P) / sum(w)` in double over `i = -h..h` (outside) and `j = -h..h` (inside): the pixel at
column u + i, row v + j, a column below 0 (`-u`) or past the last (folded) with its row moved by half the rows, the rows wrapped; `w =
exp(-((i^2 + q j^2) × k))`, `k` the float `1 ⊘ (s ⊗ s)` (100,000 when FZERO(s)). `NO_SPHERE` in the environment: reports `disabling
spherical geometry`, `q = 1` and the length L everywhere. FS-1582.

**Sampling B** (a position p, frame f; the correlation and the rigid search use it). In float unless said. When `|p|` differs from
`R` by `2^-23` or more, p is first moved along its ray onto the sphere, in double: with `R` the sphere's radius (100; §2 item 6), `X = x ⊗ x` (and `Y`, `Z`), `F =
X/R^6 + Y/R^6 + Z/R^6`, `G = 2 (X/R^4 + Y/R^4 + Z/R^4)`, `H = X/R^2 + Y/R^2 + Z/R^2 - 1`, `d = (-G + (float)sqrt(G^2 - 4 F H)) / (2
F)`, `x = (float)(x + d x / R^2)`. Then `phi = atan2f(sqrtf(R⊗R ⊖ z⊗z), z)` (0 for a negative difference), the azimuth the **table
arctangent** of (y, x) (not `atan2f`), turned into 0 to 2 pi; columns and rows as sampling A, but a column past the last is
folded **with its row moved by half the rows**; the sum `du dv P(u1,v1) + (1-du) dv P(u0,v1) + (1-du)(1-dv) P(u0,v0) + du (1-dv)
P(u1,v0)` in float.

### 4b. The correlation

At a vertex: `t` the sample B of `T`'s mean, `s` the root of the sample of its variance, 4 when FZERO(s); `c` its curvature.

**The error** (in the SSE with the weight, after the curvature term): the sum over the unripped vertices, in vertex order, of
`((c - t) / s)^2` in double (`s` a double root).

**The gradient** (added after the area terms, before the averaging): with the vertex's tangent plane `e1`, `e2` and `D` a tenth of
the surface's mean vertex distance: `a = (float)((t - c) w / s)` (`s` a float root here), the samples of the mean at `p ± e1 D` and `p
± e2 D` (each offset stored as float), `du = (m(+e1) - m(-e1)) / (2 D)`, `dv` likewise; the gradient loses `a (du e1 + dv e2)` (double,
stored as float; the four samples and their differences in **double** too, only the offsets `e1 D`, `e2 D` stored as float first). A gradient that is not finite: `mrisComputeCorrelationTerm: delta is not finite at vno <n>`, an error.

### 4c. The rigid search

Prints `Starting MRISrigidBodyAlignGlobal()`, `Starting new MRISrigidBodyAlignGlobal_findMinSSE()`. The unripped vertices put on the
sphere of 100 mm (`100 / sqrtf(...)` in double, stored as float; products in float). The grid: `n` the smallest power of two with
`max / n <= min` (the angles in radians, float); the angle of index i `(i - n/2) ⊗ (max ⊘ n)`; the start `n/2` for all three; the
stride `(n + N - 1) / N - 1` (integers; N the count of angles; FS-1583). A round: for every x index g around the best (`best + stride (j -
N/2)`, j = 0..N, those inside the grid: indices 0 to `n - 1`, the last angle is `max/2` less one step), every y index b, every z index a, each point never evaluated before: its error, with the
points turned by `-g` in the (y, z) plane, then by `-b` in the (x, z) plane (`x' = x cos + z sin`, `z' = -x sin + z cos`, float), and the
azimuth of sampling B less the angle a. The error is the sum of `|c - t| / s` (double), over 16 equal ranges of the vertices, the
ranges' sums added in order. The best (its error -1 and "not known" at the start) is replaced by a point within `stride N / 3` of it
in every index when its error is not known or not lower, by a farther point when the best's error is greater (**not lower** is meant as a comparison that fails: where no error is a number, a feature without spread, 0/0, every near point replaces the best and the search walks to the grid's last corner: `min @ (31.50, 31.50, 31.50) sse = nan`). "Around the best" is
the best at the round's start. A round that replaced nothing halves the stride (integer), or ends the search at a stride of 1.
Prints `  new MRISrigidBodyAlignGlobal_findMinSSE min @ (%2.2f, %2.2f, %2.2f) sse = %2.1f, elapsed since starting=%6.4f min` (a, b, g in
degrees); the surface turned by them; prints `MRISrigidBodyAlignGlobal() done %6.2f min`. The step count goes up by 1.

**Variables of the environment.** `FREESUREFER_MRISPblur_old` (so spelled): the blur makes its weights anew every time (no FS-1582).
`FREESURFER_MRISrigidBodyAlignGlobal_useOld`: another rigid search (with `..._useNew` too: after the first, from the same surface).
Prints `Starting old MRISrigidBodyAlignGlobal_findMinSSE()`. From the largest angle down by halves to the smallest (both `float`s in radians; everything after them `double`): around
the best so far `(A, B, C)` (`double`, 0 at first), for x's angle g from `C - d` to `C + d` in steps of `2 d / N` added up while `<= C + d` (outside), y's b, z's a: the surface
turned by `(A + a, B + b, C + g)` (three `float`s; FS-1769; printed in degrees as `float`s; so `-max_degrees 20` gives nine angles a row, 64 with six steps six, as the sums end above 64: **observed**), §4b's error with magnitudes for squares; the lowest, the first of equals. After each
halving prints `  d=%4.2f min @ (%2.2f, %2.2f, %2.2f) sse = %2.1f, elapsed since starting=%6.4f min`, the step count up by 1; at the end
`  old MRISrigidBodyAlignGlobal_findMinSSE min @ ...` as the other's line.

## 5. `-multi_scale n`

`l` the distance weight: n registrations (§3) without the final curvature, the tolerance not scaled by the averages, with the
weights `l 5^(n-1)`, ..., `l` (after the first: no rigid search and not the inflated surface), each after printing `*************** round
%d, l_dist = %2.3f **************`; then, with long-range distances over 10 rings (10 neighbours each), after `**** starting 2nd epoch,
with long-range distances *****`, n - 1 more from `l 5^(n-2)` (`*********** round %d, l_dist = %2.3f *************`); prints `****** final
curvature registration ***************` and registers once more with only the smoothed white surface. FS-1760. More of it **(observed)**: the round of 16,384 averages comes once in the whole program, not once a registration; the settings are told in full by the first registration only (then their
first two lines); the energies' numbers (`FREESURFER_logSSE`) go on; the distances over 10 rings serve the n - 1 registrations of the second epoch only, the last one has none (with `n` 1 nothing is sampled). The sampling's random numbers have no seed (FS-04): two runs of FreeSurfer's differ.

**`-keep-label` and `-annot`'s ripped vertices** do not move (their gradient is worked out and not used) and keep their numbers from one width to the next, from one feature to the next where the feature is computed, from one registration of `-multi_scale` to the next, and into `-jacobian`'s file. The median of `-median` is taken over **all** vertices, the deviation over the others **(observed)**.

## 6. The end

Unless `-remove_negative 0`, the negative faces smoothed away (`specs/mris_sphere.md` §10; at most 1,000 steps, numbered on from the registration's; the lowest count's step starts at 0, so after more than 50 steps of
registration, recon-all's always, a first smoothing step that does not lower the count widens at once). Reports `writing registered surface to
<output>...`, writes it. `-jacobian`: each unripped vertex's area over its original area times (total area over original total
area), float, as a curvature file. Prints `registration took %2.2f hours`, `#VMPC# mris_register VmPeak  <kB>`, `FSRUNTIME@ mris_register
%7.4f hours <n> threads`, status 0.

## 6a. The log and the snapshots (`-w n`)

**From the source alone: no official program is run with this option (`specs/freesurfer-core.md` §19: it prints the licence file), so what follows is compared with FreeSurfer's program nowhere; a second reading of the source, larmorx's replica, gives these files and lines (one run of recon-all's call on fsaverage4's sphere).** The registered surface is the same with it. `<S>` is the surface's folder and
`/<lh|rh>.<base name>` (§2 item 1). Curvature files are written as `specs/freesurfer-surfio.md` §122 says; a name of 1,024 bytes or more is cut, told on standard error.

**The log** `<lh|rh>.<base name>.out` in the current folder: new when no step was taken yet, else added to (`-multi_scale`'s later registrations); it cannot be opened: `mris_register: could not open log file <name>`, an error. In order: the settings (two lines, as §3 item 3 reports
them; the 23 lines of `specs/mris_inflate.md` §7 come once a program, after its first settings on standard output, never here); for each feature `using precomputed curvature from <file>` or `calculating curvature of <surface> surface`, and the settings again where §3 item 4b reports them; for each width an empty line, `correlating surfaces with with sigma=%2.2f` (sic); at the first width of the
first features (the sulcal depth's and the inflated surface's; the white surface's with `-nosulc`) `writing target curvature, i=0, start_t=<steps so far>, sno=<k>, v0=(%2.1f, %2.1f, %2.1f)` (the canonical position of vertex 0); `finding optimal rigid alignment`, then `rotating brain by (%2.2f, %2.2f,
%2.2f), final sse: %2.2f`; for each round of §3 item 4c the settings and `<nlarea|area|parea|spring>/<corr|dist> = %2.3f` (the first of each list whose weight is not FZERO); the status lines; before the round of §3 item 5 `removing remaining folds...` (with several fields an empty line and `Removing ...`); `registration took %2.2f hours`; then
the last smoothing's lines (`specs/mris_sphere.md` §10), appended.

**The status line**, before the first step (`000`) and after each one (the rotation search counts as step 1 and has no line after it, so the first step's is `002`; with `-norot` `001`): `%3.3d: dt: %2.3f, sse: %2.1f (%2.3f, %2.1f, %2.3f, %2.3f), neg: %d (%%%2.2f:%%%2.2f), avgs: %d`: the step, its Δ, the whole energy, the root mean squares of the area error (over the unripped faces, the areas scaled by original over present total area), of the angle
error in degrees, of the distance error (as `specs/mris_sphere.md` §11) and of the correlation error (with magnitudes for squares, over the unripped vertices), the negative faces and the two percentages of that section, the averages. To the log and to standard error. Without a correlation weight: that section's line.
The rotation search's own `000` line (before it) goes to standard output and the log; with several fields each status line is followed on standard output by `  (<n>: %2.3f : %2.3f)` for each field with a weight (`<n>` its number among **all** the fields, from 0; its error, the root of it over the count of unripped vertices) and a line end.

**The files**:

| name | when | what |
|---|---|---|
| `<S>.target<k>` | with the log's `writing target curvature` | the atlas's mean of feature k **as the file has it** (not blurred) at the canonical positions, normalized |
| `<S>.sno<k>_target_blur%2.2f` | each width | the atlas's mean **as it stands in the file**, not the blurred one, at the canonical positions, not normalized |
| `<S>.sno<k>_blur%2.2f` | each width | the subject's feature as the correlation compares it |
| `<S>.sno<k>.rotated` | after the search, n not 0 | the surface; prints `writing rigid aligned surface to <name>` |
| `<S><step %4.4d>` | n above 0: before the rotation search, or without it before the first step (0), then at every step whose number n divides | the surface (`specs/mris_inflate.md` §7's names); the older search (§4c) one after each halving, numbered by the step count |

**Also on standard output**: `reading precomputed curvature from <file>` or `calculating curvature of <surface> surface`, **after** §3's `<k> Reading ...` and the normalization's line; an empty line, `blurring surfaces with sigma=%2.2f...` on a line of its own, `done.` on the next; `finding optimal rigid alignment`; `rotating brain by ..., final sse: ...`; `integrating with navgs=%d and tol=%2.3e` at each integration (the tolerance times
`sqrt((A + 1) / 1024)`); the ratio's line; `writing <name>done.` for a snapshot (nothing between); the curvature writer's `writing curvature file <name> type -1`; an empty line, `Removing remaining folds...`; `registration took %2.2f hours`. The settings go to standard error before each round too.

**With several fields** (§3b): `<S>.target` at the first width (every field's blurred mean goes into the surface's values, what is written is the curvature it holds), `<lh|rh>.target_<n>_<2 s, cut>` (`n` the count of all fields at the first width, of those with a weight at the later ones) and `<lh|rh>.source_<i>_<2 s, cut>` (`i` from 0 over those with a weight) in the current folder for each width (reported once a width: `writing target curvature for field <n>`, the same `n` as in the name,
and once a field `writing source curvature for field <i>`; **the target file does not hold the target**: at the first width the subject's own numbers of the last field read, normalized; at the later ones the subject's first field with a weight, blurred with the width before and normalized), the surface after the search as `rotated` in the current folder; the search prints `scanning %2.2f degree nbhd, min sse = %2.2f`, one line over itself (`\r(%+2.2f, %+2.2f, %+2.2f), min @ (%2.2f, %2.2f, %2.2f) = %2.1f   `) for each pair of the outer angles, and `min sse = %2.2f at (%2.2f, %2.2f, %2.2f)` where it turned the surface
(the log: `rotating brain by (%2.2f, %2.2f, %2.2f), sse: %2.2f`).

## 6b. Both streams in one log

What was printed to standard output is written out only at these places (33 forms of call, line for line **(observed)**): at the end of the settings, before `--------------------`; in the format's test of a file whose name's ending does not settle it (not `.mgh`, `.mgz`, `.gii`, `.nii`), before the tests by content; before `warning: Sphere is not centered`; after `MRISregister() return ...`; by the errors; at 4,096 bytes and at the end. Nowhere else: `reading MRISP from mgh file` and the curvatures' lines wait.

## 7. Threads

The result is the same at any thread count, FreeSurfer's too **(observed: six heads recorded at 4 threads and at 1 give the same
files)**.

## 8. The defects (`larmorx_core::defects`)

- FS-1581: `-sigma`'s widths are used for the first blur only: after the first round of 16,384 averages FreeSurfer goes on at the next
  place of its own list. Default: the widths given; `reproduce`: FreeSurfer's.
- FS-1582: the blur keeps its weights while the map's size and L stay the same: a width with the L of the one before (2.05 after
  2) is blurred with the other's weights. Default: each width's own.
- FS-1583: `max` at most N times `min`: the stride is 0 and FreeSurfer never ends. A stride of 1, both modes.
- FS-1584: an option without its value: FreeSurfer crashes (139; the standard output not yet written out lost). Default:
  `mris_register: option <opt> needs a value`, the help, status 1.
- FS-1585: names of 1,024 bytes or more (the output's last part, `-c`; 1,022 for `-infname`): FreeSurfer aborts (134). Default: taken whole.
- FS-1586: `-nonmax` suppresses nothing: each unripped vertex's curvature becomes its own map's sample B (with `-1`, the surface's
  each time a template's curvature is read: prints `suppressing nonmaxima in <file>`). Kept, both modes, noted.
- FS-1587: `-vnum` of 200 rings or more: memory FreeSurfer does not own. An error, both modes.
- FS-1588: `-annot` without a colour table: compared with memory never set. An error, both modes.
- FS-1589: `-keep-label` with a vertex the surface does not have: prints `ERROR: MRISlabel2Mask(): label vertex <n> is >= nvertices <m>`,
  then crashes (139). Default: status 1.
- FS-1752: a curvature file of the registration that cannot be read (`?h.sulc` missing): the error is reported, nothing is written and the status is 0 **(observed)**. Default (rule A): the
  same message, status 1; `reproduce`: 0.
- FS-1590: `-inflated` with averages other than 256 × 4^k: FreeSurfer's rounds never end. Here the last round is the last with at least 256
  averages (or the first), both modes.
- FS-1760: with long-range distances (`-vnum`, `-multi_scale`) FreeSurfer writes the current distances over other vertices': on small
  surfaces it crashes (134 or 139), on a whole hemisphere it ends with a result that depends on its memory **(observed: up to 1.4 mm
  from the defined one)**. Here every neighbour's distance has its place, both modes, noted.

- FS-1761: `-vsmooth`: the rigid search writes past the end of a list: on a small surface FreeSurfer aborts at its end (134), its
  output written. Nothing is written there, both modes, noted.
- FS-1762: `-vsmooth`: the distance term's gradient is not weighed, only its error. Kept, both modes, noted.
- FS-1763: several fields: FreeSurfer takes the sphere for the original surface: every original distance is 0, and with a distance
  weight it ends as `specs/mris_sphere.md` §5 says of distances of 0 (`mrisComputeDistanceError: Too many errors!`). Default: the
  original surface and its distances, as §3; `reproduce`: FreeSurfer's end.
- FS-1764: several fields on a sphere off its centre: the warning, then a crash (139). Default: sampled as §4 does.
- FS-1765: an overlay's averages are never made. Default: made on its values before they are normalized; `reproduce`: none.
- FS-1766: the computed fields (0 and 2): a failed assertion (139). Default: the mean curvature on a neighbourhood of 3.
- FS-1767: a polar weight's vector takes the place of every vertex's whole gradient. Kept, both modes, noted.
- FS-1768: more than 50 fields: memory FreeSurfer does not own. An error, both modes.
- FS-1769: the older rigid search adds its centre twice. Kept, both modes, noted.
- FS-2020: `-L` with a name the classifier does not have: the message names the classifier's file. Default: `mris_register: could not map
  name <name> to index in <file>`; both status 255.
- FS-2021: `-L` with a classifier without a colour table: `CTABfindName: ct was NULL` and `CTABannotationAtIndex: ct was NULL`, then the
  registration with annotation 0. Default: an error (`mris_register: the classifier <file> has no colour table`), status 255.
- FS-2022: `-L` with a label's vertex the surface does not have, or one with no node within the search's reach: memory FreeSurfer
  does not own. Default: an error that names the vertex, status 255; `reproduce`: 139.

## 9. Validation plan (for the clean room)

Black-box, against the official program (never with `-v`, `-w`, never with `DIAG` in the environment):

1. recon-all's call on the 24 recorded hemispheres: the replica gives FreeSurfer's file bit for bit; for a clean room, the
   distance between the two registered spheres vertex by vertex, beside FreeSurfer's own spread (§9.1) and the distance the replica
   takes from it with the exactly rounded functions alone (`--rounding exact`: 0.02 to 0.79 mm on average over the twelve classic
   hemispheres). A clean room keeps its own arithmetic. **One recorded hemisphere has two outcomes** (§9.1): there a clean room is compared with both.
2. The small subject of `tests/mris_register_golden/common.rs` (162 vertices): every option of §1, the variables of §4 and the
   failures (`validation/probes/fs-register/prog.py --extra`'s cases).

### 9.1 FreeSurfer's own spread when its sphere changes

Measured by the spec writer for `mris_sphere` (`specs/freesurfer-mris-sphere.md` §6.4, `validation/investigations/freesurfer-mris-sphere-compare/`; 2026-12-22 and
23), so what follows is the spread of the pair of programs: the twelve recorded hemispheres, recon-all's call of `mris_register` on
FreeSurfer's own spheres made with four other `-seed`s, which lie 0.4 to 3.5 mm (mean over the vertices, after the best rotation) from each other. **(observed)**:

- **On eleven of the twelve** the registered spheres lie 0.19 to 1.6 mm from each other on average (0.64 over all pairs; 95th percentile 0.5 to 3.7 mm), 98.2 % of
  the vertices keep their `aparc` label, 95.7 % their `aparc.a2009s` label. The registration takes most of a sphere's change back.
- **On ds005454-sub-16's right hemisphere there are two outcomes.** §4c's search ends at (-4.0, 1.0, 12.0) degrees with error 236,636 in the recorded run and at (6.0, -4.0, 20.0),
  (6.5, -2.0, 19.0), (7.0, -4.0, 20.0) and (5.5, -4.0, 20.5) with 231,862, 229,136, 235,749 and 233,396 for seeds 1 to 4; the registered spheres of these four lie 1.5 to 3.4 mm from each other and 18.3
  to 19.6 mm from the recorded one. The recorded outcome fits the atlas less well (rank correlation of the sulcal depth over the cortex 0.642 against 0.666 to 0.714). `docs/findings/fs-mris-register-another-minimum.md`.
- So the two local minima of the error over the rotations differ by 0.4 to 3 %, less than the change of the error between two spheres of one head: which one the
  search (its first grid is coarse, then only around the best) ends in hangs on the input's last digits. **For a clean room**: a finer or a repeated first search is a
  FREE improvement only where it ends in the outcome of lower error; it is judged by the correlation with the atlas as well as by the distance to FreeSurfer.
- Bit-equal at 1 and 4 threads on all twelve.
