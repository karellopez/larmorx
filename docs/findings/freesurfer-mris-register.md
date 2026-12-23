# FreeSurfer 8.2.0's `mris_register`: findings (track C, relays 78 and 79)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's functions and code). The behaviour is in
`specs/mris_register.md`; this file holds the mechanisms behind it and the port's decisions.

## 1. What runs

recon-all's `rca-surfreg` runs it once per hemisphere: `mris_register -curv -threads N <surf>/?h.sphere
<average>/?h.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif <surf>/?h.sphere.reg`. The template is an image of nine
frames of `float`, 256 columns (the angle from the +z pole) by 512 rows (the angle around z): for the inflated
surface's mean curvature, the sulcal depth and the smoothed white surface's mean curvature, a mean, a variance and a
count each.

`main`: the sphere read, projected onto the sphere of 100 mm (`MRIS_PARAMETERIZED_SPHERE`), the original (`smoothwm`)
and canonical (`sphere`) positions read, `MRISregister`, `MRISremoveOverlapWithSmoothing` (1,000 steps), `MRISwrite`.
`MRISregister` on recon-all's call: `sulc` (surface 1), then the mean curvature of `smoothwm` computed on the surface's
largest neighbourhood (surface 2, `IP_USE_CURVATURE`; the correlation's weight over 20, a spring of 0.5); for each
the widths 4, 2, 1 and 0.5: `MRIStoParameterization`, three `MRISPblur`s, two normalizations through the surface;
`MRISrigidBodyAlignGlobal` once; `mrisIntegrationEpoch` from 1,024 averages down by quarters to 0 (16,384 the first
time), each `MRISintegrate` with the nonlinear area, parametric area, distance and correlation terms by line
minimization; a last epoch when faces are negative. About 650 steps on the recorded heads before the removal of the
negative faces.

The port: fs.surf's `mrisp_make.rs` (maps, blur, samples), fs.deform's `corr.rs` (the correlation's error and
gradient), `rigid.rs`, `register.rs`, and the cortex crate's `mris_register/main.rs`; the rest is what `mris_sphere`
already used (the integration, the area and distance terms, the removal of negative faces).

## 2. Arithmetic worth knowing

- `mrisp.cpp` calls C++'s overloads: `atan2(float, float)` is `atan2f`, `sqrt(float)` is `sqrtf` (the object code's
  symbols); `MRISPblur` works in `double` with the library's `sin` and `exp`.
- `MRISPfunctionVal_radiusR` takes the azimuth from `fastApproxAtan2f` (a table of 100,001 values), the colatitude from
  `atan2f`; the bilinear sum is `float`, widened. `MRISfromParameterization` uses `atan2f` for both: the two ways of
  sampling a map differ slightly.
- `MRISPfunctionValTraceable` moves a point onto the sphere along its ray by a quadratic in `double` whose root is
  cut to `float` when its distance (`float`) is off by `FLT_EPSILON` or more: nearly every point.
- The correlation's error is a plain sum in vertex order: its OpenMP loop is `if_ROMP(fast)` and FreeSurfer is built at
  the level `assume_reproducible`, so it runs on one thread (the `ROMP_SUMREDUCTION` form is compiled out).
- `MRISregister` keeps `avg_nbrs` of the neighbourhood of 3 while the surface has a neighbourhood of 1: the distance
  term is divided by about 36 instead of 6 (`incorrect_avg_nbrs`, FreeSurfer's own comment; `MRIS_REGISTER_NEW_BEHAVIOR`
  in the environment turns it off).
- `makeCenteredSphere`: the bounding box's centre is a little off after the rigid rotation, so the warning `Sphere is
  not centered` can appear (it does on small synthetic spheres) and the surface is moved for the map only.

## 3. The rigid search

`MRISrigidBodyAlignGlobal_findMinSSE` searches a grid of 128 points a side (64 degrees in steps of 0.5) around the
identity: 9 x 9 x 9 points at a stride of 15, 7, 3 and 1, each point evaluated once, each stride repeated until the best
does not move. The template is turned around z instead of the surface. Its first best has the error -1 ("not known"):
a point more than a third of the side away cannot replace it, a nearer one can.

## 4. Defects

| ID | What FreeSurfer does | Here |
|---|---|---|
| FS-1581 | after the first epoch `MRISsetRegistrationSigmas(NULL, 0)` puts the default widths back: `-sigma`'s are lost (the loop goes on at its index through the default list) | rule A: the widths given are kept; `reproduce`: FreeSurfer's |
| FS-1582 | `MRISPblur`'s static weights are keyed by the map's size and the kernel's length (`nint(6 sigma) + 1`, odd), not by sigma | rule A: weights per width; `reproduce`: kept |
| FS-1583 | `findMinSSE`'s stride `(n + nangles - 1) / nangles - 1` is 0 for a grid of at most `nangles` points: the loop never ends | a stride of 1, both modes |
| FS-1584 | an option without its value reads `NULL` | rule B: named, status 1; `reproduce`: 139 |
| FS-1585 | `parms.base_name`, `-c`'s name and `-infname`'s in 1,024-byte buffers (`__strcpy_chk`) | whole; `reproduce`: 134 |
| FS-1586 | `MRISnonmaxSuppress` ends each vertex with `v->curv = src`, after setting 1, -1 or 0: nothing is suppressed (and with `-1` it is applied to the surface, not to the template) | rule D, then C: kept, noted |
| FS-1587 | `-vnum` of 200 rings or more writes past `int nbrs[MAX_NBHD_SIZE]` | an error, both modes |
| FS-1588 | `MRISripMedialWall` without a colour table compares with `int`s never set | an error, both modes |
| FS-1589 | `-keep-label` with a vertex outside the surface: `MRISlabel2Mask` returns `NULL`, then `MRIgetVoxVal(NULL)` | its message and status 1; `reproduce`: 139 |
| FS-1590 | `mrisIntegrationEpoch` ends its rounds at exactly `min_averages`; the inflated surface's is 256, which `-a 512` never meets (128, 32, 8, 2, 0, 0, ...) | the last round is the last with at least 256; both modes |
| FS-1760 | `MRISsampleDistances` leaves `vtotal` beyond the neighbourhood's own count; once a move has freed the current distances (`MRISrotate`, every gradient step), `MRISmakeDist` makes the list again with `mrisVertexVSize` places (the neighbourhood's), and `mrisComputeVertexDistances` writes `vtotal` values into it: over the next vertices' lists and the heap's own fields. On 642 vertices `malloc(): smallbin double linked list corrupted` (134) or a segmentation fault (139); on ds000228's left hemisphere (`-a 16 -n 1`) `-vnum 5 6` and `-vnum 7 8` end with status 0, and the surface lies up to 1.4 mm from the port's (every vertex; the curvatures differ from the first round on). `mris_sphere`'s default 7 rings do not meet it: its recorded calls are reproduced | the computation with whole lists, both modes, noted (`reproduce` cannot give a result that depends on the heap) |

| FS-1761 | `MRISrigidBodyAlignGlobal_findMinSSE` writes `parms->geometry_error[vno]` with `vno` left at `nvertices` by an earlier loop (and from every thread): one `float` past the `calloc`. On 162 vertices it lands on the next block's size: `munmap_chunk(): invalid pointer`, 134, at the final frees, the surface already written; on others it falls into the block's own slack | nothing written, both modes, noted |
| FS-1762 | `mrisComputeDistanceTerm` sets `vsmooth = 1 - vsmoothness[vno]` and never uses it | rule C: kept (the error minimized is the weighted one), noted |
| FS-1763 | `MRISvectorRegister` begins with `MRISsaveVertexPositions(mris, ORIGINAL_VERTICES)`: the sphere becomes the original surface and `dist_orig` is gone (`!v->dist_orig ? 0`): `mrisComputeDistanceError`'s `Too many errors!` (249) with any `l_dist`; its sibling `MRISregister` says in a comment that the original vertices must be the surface to be preserved | rule A: the originals kept, their distances computed as in `MRISregister`; `reproduce`: FreeSurfer's |
| FS-1764 | `makeCenteredSphere` samples a `MRISclone`, whose vertices have no `vp`: `((VALS_VP *)v->vp)->vals` through `NULL` | rule A: the surface moved and put back; `reproduce`: the warning, 139 |
| FS-1765 | `MRISaverageCurvatures(mris, parms->fields[n].navgs)` after the fields' loop: `n` is `nfields`, whose `navgs` is 0, and the fields' values were already copied | rule A: each field averaged before its normalization; `reproduce`: none |
| FS-1766 | `MRISsetNeighborhoodSizeAndDist(mris, -1)` ("back to max") asserts `1 <= nsize` (the same call as FS-1618) | rule A: the neighbourhood of 3; `reproduce`: 139 |
| FS-1767 | `mrisComputePolarVectorCorrelationTerm` assigns `v->dx = r alpha`, `v->dy = r beta`, `v->dz = r gamma` (read as rotations only by `MRISapplyGradient` of a `MRIS_RIGID_BODY`), over the distance, area and correlation gradients | rule C: kept, noted |
| FS-1768 | `parms.fields[MNOFIV]`, 50 entries, `nfields++` unchecked | an error, both modes |
| FS-1769 | `MRISrigidBodyAlignGlobal`'s old search rotates by `center_a + alpha` with `alpha` already running around `center_a` | rule C: kept (an environment variable for comparing the two searches), noted |
| FS-2020 | `-L`'s "could not map name %s to index" prints `argv[3]`, the classifier's file, for `argv[4]`, the name | the default names both |
| FS-2021 | `CTABfindName(ct == NULL)` returns with an error and leaves `label_indices[]` (a static 0) as it was, which `-L`'s test takes for an index found; `CTABannotationAtIndex(NULL)` leaves the annotation 0 | rule B: an error; `reproduce`: annotation 0 |
| FS-2022 | `gcsaSSE` reads `mris->vertices[vno]` for any `vno >= 0` of the label, and `cp_nodes[-1]` when `MHTfindClosestVertexNoXYZ` finds none | rule B: an error that names the vertex; `reproduce`: 139 |

FS-120 (the faces' angles that the metric properties leave as they were; kept until its effect here was known): no effect.
`mris_register` gives the angles no weight; only the angle error in the status lines of `-w` shows them.

Not a defect, but worth knowing: `max_passes` (`-p`) is printed and never used; `-ocorr` prints `dt_decrease`;
`-noinflated` prints that the inflated surface is used; `-e` does nothing without `-L`, `-overlay-dir` and `-init` nothing
without several fields.

`-topology`'s step (`mrisApplyGradientPositiveAreaPreserving`) carries FreeSurfer's own comment "this constraint is too strong -
useless!"; the option's flag reaches `mrisLineMinimize` only, so with `-search`, `-adaptive` or `-m` it does nothing.

`-L` (relay 81): `gcsaSSE`, hung in the library as `gMRISexternalSSE`, is a count of the label's vertices on nodes that never held
the label, times 10,000; it has no gradient, so it decides only between rotations and between steps. Fifteen calls on the
162-vertex subject (`prog.py --held`: one and two labels, three weights, the line, search and momentum steps, several fields, a
classifier without a colour table, the failures): 15 the same as the official program.

## 5. The integration in compact arrays (relay 79)

recon-all's call spends its time in `MRISintegrate`: a gradient averaged up to 16,384 times, then about eight errors along it, for
each of which FreeSurfer moves the surface, projects it and computes every metric property (normals, areas, angles, distances) before
it sums. The port did the same (relay 78: as slow as FreeSurfer on one thread). Three new files of fs.deform now carry the steps; every
number is the same, bit for bit, because every value is made by the same operations in the same order:

- **`trial.rs`**: the faces, the neighbours with their original distances and the curvatures in arrays of their own, kept for
  an epoch. Along the line only what the error reads is computed (areas, distances, samples); after the step also the normals; the
  surface's own properties once, when the epoch ends. What FreeSurfer's full computation would *do* beside computing (a vertex
  whose normal vanishes is moved at random: `MRIScomputeNormals`) is looked for, and such a step goes through the surface: a
  triangle that points outwards adds a vector with a positive part along the vertex's own direction (its plane's distance from
  the origin, the same at its three corners), so only vertices with a turned or tiny triangle can lose their normal, and theirs are
  computed.
- **`averages.rs`**: the vertices numbered by their distance in edges from one of them: a pass over one level needs the pass before
  on the next level only, so one sweep carries 16 passes behind each other through the nearest memory; with threads each has its run
  of levels and eight of its neighbours' on both sides, and runs eight passes before the threads meet.
- **`mrisp_make.rs`' `PairSampler`**: the template's mean and variance side by side; the projection of a sampled point
  onto the sphere with one division for thirteen. FreeSurfer solves a quadratic whose discriminant is exactly `4 s / R^6` (`s` the squared
  length), so its root is `2 sqrt(s) / R^3`; the only roundings that show are two to `float`, and where the short way's error (some
  1e-15) could touch one of them the long way is taken (the module's test compares two million points).

- **`overlap.rs`**: `MRISremoveOverlapWithSmoothing`, which ends every registration: up to a thousand steps, each with every metric
  property of the surface computed twice, to move the corners of a handful of faces (236 steps and 140 of 325 s on ds000228's left
  hemisphere, in an instrumented build). The positions, the faces and which of them are negative are kept; a step moves the marked
  vertices, projects every vertex as FreeSurfer does (one whose rounding moves it counts as moved) and looks again only at the faces of
  the vertices that moved. A step that would do more than compute (a face without an area, a vanishing normal) goes through the surface.

Memory: the arrays would add some 40 MiB to a surface; while they hold, the copy that the surface's own computation keeps for its
next call is dropped, the corners' room is given back before the averaging, and the threads' averaging buffers are made by the calling thread (what
a thread allocates itself stays with the C library's pool of that thread, step after step: 20 MiB at 8 threads).

`tests/compact_steps.rs` holds each of them beside the surface's own steps (the way FreeSurfer computes them, still in the code for every
call the compact arrays do not serve).

`mris_sphere`, `mris_inflate` and `mris_fix_topology` use the same integration: they get the averaging, and `mris_sphere` the removal
too; their recorded steps are reproduced as before.

## 6. Numbers (relays 78 and 79, 2026-12-22 and 23)

The record: `docs/validation/freesurfer-mris-register.md`.

- **Pieces** (`validation/probes/fs-register/pieces.py`, FreeSurfer's library called function by function): the map, its blurs
  (a kept weight table included), the way back, the correlation's error and gradient, the best rotation: 72 synthetic spheres
  and four recorded hemispheres, every byte the same (relay 78); 20 more spheres and the four hemispheres again after the sampler of section 5.
- **recon-all's call**: the 24 recorded hemispheres of both streams reproduced bit for bit with the same messages (`replay.py`, one thread
  against recordings made at four). FreeSurfer's own recordings at one and four threads hold the same surfaces on all six heads.
- **Options**: 115 calls on a subject of 162 vertices against the official program (`prog.py --extra`): 111 the same (status, messages,
  files); the four others are FreeSurfer's crashes (long-range distances, FS-1760, three; `-vsmooth`'s end, FS-1761, after the same
  surface). `-w`: five calls, every file the same.
- **Speed** on ds000228's left hemisphere, FreeSurfer and the port one after the other in one box (one round each, other work on
  the machine, loads 30 to 41 of 32 threads: a first estimate, not final figures): one thread 455 and 102 s, 4 threads 280 and
  47 s, 8 threads 295 and 66 s (processor time 426 and 100, 687 and 125, 1,146 and 165 s). Relay 78's port took 498, 470 and 368 s.
- **Memory** (one step a round, one thread, ds000005's left hemisphere): FreeSurfer 232.7 MiB, the port 248.6. The whole call on
  ds000228: 229, 228 and 227 MiB at 1, 4 and 8 threads, the port 240, 246 and 247.

## 7. How far the exactly rounded functions take the result from FreeSurfer's

**By default the port gives FreeSurfer's file on recon-all's call** (the user's decision of 2026-12-23: the C library's functions, as
FreeSurfer's build calls them; no defect is corrected on it). `--rounding exact`, the default until then, takes the exactly rounded
`atan2f`, `sin`, `cos`, `sinf`, `cosf`, the blur's `exp` and the area error's exponential and logarithm (these two were glibc's in the
measurement below, as they are with every other choice).
`validation/probes/fs-register/default_distance.py` on the six classic heads, both hemispheres, against FreeSurfer's own
result when ONE vertex of `?h.sphere`, or 1 % of them, moves by one last bit (three draws each); the table is in the record.

| | Results | Mean distance, mm: median (largest) | `aparc` labels that change, %: median (largest) |
|---|---|---|---|
| the exactly rounded functions | 12 | 0.202 (0.786) | 0.96 (2.18) |
| FreeSurfer, one vertex moved by a last bit | 36 | 0.203 (1.66) | 0.98 (4.11) |
| FreeSurfer, 1 % of the vertices moved by a last bit | 36 | 0.223 (0.929) | 0.97 (2.57) |

- The exact rounding is one more draw of the same kind: in 11 of the 12 hemispheres its mean distance is below the largest of the
  hemisphere's own six draws; above it only on ds000228's right one (0.651 against 0.518 mm), relay 78's example.
- **One function makes the whole difference: `atan2f`** (a vertex's place on the map). With `atan2f` alone correctly rounded, the result
  is that of all of them, to the same mean, on the six hemispheres measured; `sin`, `cos`, `sinf`, `cosf` and `exp` alone change no bit of it.
- What makes it large is not the function but the program: a line minimization chooses between steps by comparing errors, and
  the 16,384 averages spread what one vertex does over the hemisphere; one last bit in one vertex of 120,000 moves the end by as much.
  About one vertex in a hundred then gets another `aparc` label, at the borders of the regions.
