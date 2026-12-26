# FreeSurfer 8.2.0's `mris_place_surface`: findings (track D, from relay 78)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's functions and code). The behaviour is in
`specs/mris_place_surface.md`; this file holds the mechanisms behind it and the port's decisions.

## 1. What runs, and what is ported (relay 78)

`mris_make_surfaces/mris_place_surface.cpp`: five modes in one program. recon-all runs it eight times per hemisphere:
three placements (`white.preaparc`, `white`, `pial.T1`) and five short calls (`--curv-map` and `--area-map` of the white
and pial surfaces, `--thickness`), each of the latter run by the option parser itself (`exit(0)` inside
`parse_commandline`).

Ported in relay 78 (queue items 3.5-07 and 3.5-09, and the parts of 3.5-08 and 3.5-10 that move no vertex): the
parser and the checks, the three map modes, `AutoDetGWStats::Read`, the intensity preprocessing, `RIP_MNGR` with
`MRISripMidline`, `MRISripBasalGanglia` and `MRISripSegs`, `MRIScomputeBorderValues_new`, `MRISfindExpansionRegions`,
`mrisRmsValError`, `MRISshrinkFaces`, `MRIScoverSeg`, `CBVplaceConst`. Relay 79: `MRISpositionSurface` with its terms, time
step and errors, and the program's end (§7 to §10). Relay 80: `--hinge`, `--spring_nzr`, `--fit`, `--tps` with its files, `--mmvol`
(§11 to §14). Relay 81: `--mm-refine` (`MRIS_MultimodalRefinement`, `resurf/Code/mris_multimodal_refinement.h`; §15): every option is ported.

`MRIScomputeBorderValues` calls `..._new` behind `if (1)`: `..._old` (800 lines) is never reached and not ported.

## 2. The target intensities (`MRIScomputeBorderValues_new`)

- **Types.** `dist` is a `float` everywhere; `x = v->x + v->nx * dist` is computed in `float` and stored in a `double`;
  `v->x + v->nx * (dist - STEP_SIZE)` is computed in `double` (`STEP_SIZE` is the `double` 0.1); `dist += STEP_SIZE` goes
  through `double`. The point then passes `MRIS_useRAS2VoxelMap`, which stores it in a `float` vector. The normal in voxels
  is the difference of two such products, in `float`.
- `next_val` lives through a vertex's whole loop: the test `next_val > val` of the first-peak options compares with a
  value an earlier distance left (0 at the first).
- The means (`mean_dist`, ...) are OpenMP reductions in a thread-dependent order, printed only; `mean_dist` is divided
  by `total_vertices - nmissing` although `total_vertices` never counted the missing ones (printed only: kept, rule C).
- **FS-1552**: with `--first-peak-d2` the test `sample_mri[i1]` can read one sample past the last. The array is one
  thread's stack, so the value is what an earlier vertex of the same thread left there, else what the previous call left,
  else memory never written. The port's `reproduce` rebuilds the array as one thread leaves it, over the calls too, and
  takes 0 where nothing was written. Measured on three synthetic cases that reach it (866 vertices):
  - two have one answer in 20 identical runs on one thread, and the port gives it;
  - the third (`--i lh.cube --first-peak-d2 --stopmask`) has **two answers in 20 identical runs on one thread** (15 and
    5): vertex 123 at the first scale, where no vertex has written that place yet. The port gives the more frequent one,
    which proves nothing: the case is not compared with FreeSurfer (it was at first, and passed by chance). At its later
    scales the 20 runs agree with the port, which is what supports the array kept between the calls;
  - with 4 threads the first two change as well, the same way in 5 runs of 5 (not with 2): one vertex's own target, and 83
    of the 866 vertices' targets after the five averages.
- **FS-1551**: `sample_dists` and `sample_mri` hold `MAX_SAMPLES` (1,000) values, one per 0.1 mm.
- The derivatives are read from `mri_tmp`, a copy of the volume, and `MRIcopy` does not copy `outside_val`. Only
  `--cover-seg`'s distance map has one (20): points beyond the volume count as 20 in `mri_brain` and as 0 in the
  derivatives. The port does the same (found by the whole placements of §10: a right hemisphere whose tissue is small
  enough for the search to reach the volume's edge).
- The derivative's weights depend on the scale alone; the port makes them once per scale
  (`larmorx_freesurfer_volume::linederiv`) and keeps the last four points' values from step to step: most of a step's
  three points are the next step's bit for bit.

## 3. The ripping

- `MRISripMidline`'s colour table lookups: `CTABfindName` gives -1 for a name the table lacks and `CTABfindAnnotation`
  -1 for a colour it lacks, so with a table without `entorhinal` every vertex with such a colour is skipped as entorhinal
  (**FS-1549**; the same in `MRISripBasalGanglia` with its four regions). `CTABannotationAtIndex(-1)` leaves its result
  unset (**FS-1550**).
- The first call of `MRIcomputeLabelNormal` (the vertex's own label is the putamen) computes a normal nobody reads: left
  out (it has no side effect but the diagnostic vertex's line).
- `RIP_MNGR::RipVertices` adds its segmentation numbers to `RipSegNo[100]` at every call, and the white surface's loop
  calls it at every scale (**FS-1480**; the repeated numbers show in the log's `segnos:`).
- The midline's `else` branch (a lesion inside the white surface) marks `marked2`, which no later step of this program
  reads.

## 4. The white surface's lowest border intensity (**FS-1555**)

`border_low` starts at 0 and is set only from `white_border_low_factor` when that is above -9. The factor's initial value
is 1 and the statistics file does not hold it, so with `--adgws-in` (recon-all's call) it is `gray_mean`; the file's
`white_border_low` and the value `--white_border_low` sets are never used. Without `--adgws-in` the program sets the
factor to -10 after detecting the statistics (a given `--white_border_low_factor` included), and `border_low` stays 0.
recon-all's calls are not affected.

## 5. The preprocessing

- `FillLatVents` never passes its `topo` to `DEMorphBinVol` (**FS-1464**), and writes `bin0.mgz` and `bin.mgz` into the
  current folder (**FS-1557**). It runs on `invol` after the pial surface's two volumes were copied from it: for `--pial`
  it changes `--outvol` only (kept: rule C, the option is meant for the white surface).
- `check_options`' tests of `--mmvol` look at `mmvol`, a volume read later: they never run (kept).

## 6. Checks (relay 78)

`validation/probes/fs-place-surface/` (its README has the commands):

- the three map modes on the recorded calls: 120 of 120 reproduced (six heads, both streams, both hemispheres);
- the state before each positioning on the recorded placements (24 vertex fields at every scale, both streams):
  FreeSurfer's program built from the tag with `MRISpositionSurface` replaced, against the port's twin;
- 76 synthetic runs of the official program (statuses, streams, files); 36 synthetic cases of the state before each
  positioning, FreeSurfer's side run 20 times each with one answer; 18 calls that crash FreeSurfer or make it use unset
  memory.

**First timing estimates** (the machine busy, load 40 to 50): `--thickness` 36 s in FreeSurfer (it has no threads there)
and 7 to 10, 4.4 and 3.4 s in the port at 1, 4 and 8 threads; everything before the positioning about half FreeSurfer's
time at one thread (45 against 20 s on ds000005's left hemisphere).

## 7. The positioning (`MRISpositionSurface`, relay 79)

- **The normal spring, curvature and other-surface terms have no error term**, and `mrisComputeQuadraticCurvatureSSE`
  computes every fit and returns 0 (FS-1306): each iteration makes the same fits twice, once for an error it drops and
  once for the next gradient at the same positions. The port keeps the first ones.
- `mrisRmsValError` and `IntensityError` sum the same squares in the same order: one pass gives both.
- `MRIScomputeSSE` computes the metric properties again (`MRIScomputeTotalVertexSpacingStats`) for the repulsion's
  resolution, and makes a table of faces nobody reads (`mht_f_current`).
- A rejected step's retry does not start from the gradient: `mrisAsynchronousTimeStep` has written the steps taken into
  `dx`, `dy`, `dz`, so the retry multiplies those by the halved `dt` again.
- `LOCATION_MOVE_LEN` is a global the option sets, but `mrisComputeTargetLocationTerm` defines a macro of the same name
  just before it uses it: the option changes nothing (**FS-1863**).
- `TargetLocationError` keeps each vertex's last error in `static double last_error[500000]` and reads it for nothing
  (**FS-1864**).
- `main` sets `l_repulse` to 5 and `l_surf_repulse` to 0 for the white surface after the options were read, without the
  test the pial branch makes, although each option prints the value it was given (**FS-1866**).
- `--cover-seg` frees `involCBV`; except for a pial surface with `--wm` that is the same volume as `involPS`, which the
  positioning samples next (**FS-1865**). Seen: `max_mm = 0` or `-2.65029e-24`, then status 254 (`MRIalloc: could not allocate
  -1059586048 frame`) or 139.

## 8. The time step (`mrisAsynchronousTimeStep`)

FreeSurfer 8.2.0 runs the "parallel algorithm" at any thread count (the serial one is behind `if (0)`): the 4 x 4 x 4 boxes
in parallel, then the shared group on one thread. `direction`, which the serial one alternates, has no effect: each
group's list is sorted.

What one vertex does depends only on where the vertices near it are at its turn. `asynch.rs` evaluates all of them at
once as if each earlier one had taken its whole step (or had been refused again, when it was at its last turn), and
then only those a wrong guess can reach, until nothing changes: a fixed point that is the sequential result, for any
number of threads. `nearfaces.rs` answers `MHTisVectorFilled` without the hash table: boxes of voxels first, then
`tri_tri_intersect`'s first two questions for 64 faces at a time in `float` with a margin, the routine itself for the few
left, and FreeSurfer's lists of voxels only for a pair that meets. A pair of triangles whose boxes are more than 0.001 mm
apart is asked only when one of the six distances from the planes is under the routine's `EPSILON`: otherwise its two
intervals are computed on the triangles' own edges and cannot overlap (the test compares 200,000 random pairs, nearly
coplanar, thin and touching ones among them, with the routine).

- **FS-1861**: `vno` has already moved to the next vertex when the retry is linked (`subvol->firstVnoPlus1 = vno + 1`), so the
  last group's list becomes the rest of the box's own list. Not reached by the 72 recorded placements.
- **FS-1862**: the table of faces is made once per iteration, before the `do` loop; `MRISrestoreVertexPositions` puts the
  vertices back, not the table. A retry removes each face from the voxels of its restored place (where it is not
  listed) and leaves it in those of the rejected one. 10 of the 72 recorded placements have 1 or 2 pairs of meeting faces
  that the table does not show. **Kept in both modes (rule C, the orchestrator, 2026-12-23): looking where the faces are was
  measured on the 72 placements and brings nothing.** In 62 it changes no answer; in six of the ten the vertex's step is
  refused all the same (another pair meets too) and the surface stays the same to the last bit; in four it moves:

  | Placement | Vertices that move | Largest | Mean over the surface |
  |---|---|---|---|
  | ds000005 classic, rh white | 220 of 121,436 | 0.336 mm | 3.3e-5 mm |
  | ds002422 classic, rh white | 626 of 143,286 | 0.152 mm | 1.5e-5 mm |
  | ds004173 classic, lh pial | 594 of 118,254 | 0.044 mm | 7.9e-6 mm |
  | ds004173 v8, lh white | 601 of 131,023 | 0.767 mm | 1.8e-4 mm |

  far below FreeSurfer's own variation (§10), and the faces still meeting at the end are as many with the correction as
  without (6, 0, 156, 0): the program's last step removes most of them either way. The corrected table stays in the code for
  tests alone (`Stepper::where_they_are`, no option sets it); a run that reaches the defect notes it.

## 9. The order of the vertices in memory

After `mris_remesh` a vertex's neighbours are tens of thousands of numbers away (the median distance between two corners of
a face is 780 numbers, a quarter are beyond 24,000; two faces next in number lie 30,000 vertices apart), and FreeSurfer's vertex
record has 464 bytes: every neighbour read is a miss. `layout.rs` puts vertices and faces along a space-filling curve and
keeps positions, normals, steps and gradients in columns; sums over the vertices are still taken in the order of their
numbers. With it the step's evaluations took 40 % less time and the rest of the loop reads no vertex record at all until the
positioning ends (`shape.rs`: the normals and the area alone are computed after a step).

## 10. Checks (relay 79)

- **The recorded placements whole** (white.preaparc, white, pial; six heads, both streams, both hemispheres): 72 of 72
  reproduced, files and standard output, with `reproduce` at 1 thread and at 4, and by default at 4 (relay 80).
- **Rounding**: with the exactly rounded `exp` and `pow` of the default and everything else as FreeSurfer, 72 of 72 are still
  FreeSurfer's to the last bit: the C library's last bit decides nothing here.
- **The time step alone** (`prog.py --step`): FreeSurfer's function with random gradients on synthetic and real surfaces, a part
  of their vertices put within 0.008 mm of a neighbour, four tries each on one table: 50 cases (31 synthetic, 19 real),
  the same positions, steps and refusals as both of the port's ways; 12 of them reach FS-1861 and 5 FS-1862. Relay 80 adds three
  on a surface pressed flat (its two sides within 0.6 mm), which reach FS-1862 8 to 12 times each: 20 synthetic cases in the test.
- **54 synthetic placements** of the official program (every weight, output and format), each run 20 times with one answer.
- **Real heads** (ds000005, left): `--shrink 0.7`, `--cbv-zero` and, pial, `--cover-seg aseg.presurf.mgz`: identical surfaces and streams.
- **FreeSurfer's own variation**: its surfaces from the volume with 1 % of the voxels changed by 1, against those from the
  volume as it is:

  | ds000005 classic, left | Vertices that move | Mean | 95th percentile | Largest |
  |---|---|---|---|---|
  | white.preaparc, two draws | 95.2 % | 0.020, 0.019 mm | 0.073, 0.070 mm | 1.7, 1.6 mm |
  | pial, two draws | 93.5 % | 0.074, 0.077 mm | 0.27, 0.27 mm | 2.4, 3.4 mm |

  The port's `reproduce` gives each of these four surfaces bit for bit too. The default's distance from FreeSurfer's
  recorded surfaces is 0 on all 72 placements.

**First timing estimates** (`time_place.sh`, one round, both programs in turn with the same thread count, other tracks' runs
beside them, load 50 to 94; seconds; ds000005 classic, left; the same surfaces on both sides):

| Placement | Threads | FreeSurfer | larmorx | Times faster |
|---|---|---|---|---|
| white.preaparc | 1 | 506 | 60 | 8.5 |
| | 4 | 346 | 32 | 10.8 |
| | 8 | 290 | 13 | 21.8 |
| pial | 1 | 344 | 59 | 5.9 |
| | 4 | 244 | 34 | 7.3 |
| | 8 | 191 | 22 | 8.8 |

What is left at 8 threads is mostly serial: the volume's preprocessing (about 3 s), the reading and the quality lines (4 s).

**Memory** (`tests/parity/test_memory_peak.py`, the pial placement, one thread): 664 MiB against FreeSurfer's 821.

## 11. The edges' forces (`surfgrad.cpp`, relay 80)

- The costs and gradients are x87 `long double` stored in `double`s: `DMatrixMultiply` adds `double` products in a `long double`,
  `DVectorDot` multiplies in one. `edgeterms.rs` computes each stored number in pairs of `double`s and keeps it when the
  x87's roundings (a few times 2^-64) cannot move it to another `double`; the rest goes through `F80`. 300,000 random and
  chosen cases (near ties, cancellations) give the same bits.
- `DMatrixAddMul` opens an OpenMP region for matrices of three rows, inside a loop that is already parallel; the loops over the
  edges are serial. With `--hinge` the gradient costs FreeSurfer more than the rest of the step.
- `SurfGradUnitVector`'s own gradient is computed for `--spring_nzr` and read by nobody.
- **FS-1867**: a NaN gradient reaches `mrisAsynchronousTimeStep`, whose test of the step (`MHTisVectorFilled`) answers "filled" for it:
  the vertex stays.
- `--fit`: `targsurf` is commented out (`ignore for now`), **FS-1869**. `MRIScornerStats` reads the edges' unit vectors of the last
  gradient (FS-537), so the quality lines depend on where the surface was one step before: `position.rs` puts them back.

## 12. The point sets (`targetpointset.cpp`, relay 80)

- **FS-1871**: `m_shl` grows by one hop list for each vertex ever nearest to a point and is read by the point's place in the
  current list (`m_shl[k]`). On the synthetic surfaces nearly every run reaches it.
- **FS-1872**: `TargetPointSet.surf` is set behind `if(parms.l_targetpointset > 0)`, and `mri` only for points that are not `tkreg`.
- **FS-1873**: `MRISfindClosestVertex` answers -1 beyond 10,000 mm; `surf->vertices[-1]` is then read and written, and the heap's check
  ends the program at the end (`double free or corruption`, 4 of 4 runs).
- `GetVmPeak` reads `/proc/self/status` with `fscanf` to its end, which leaves `errno` at 0: a later error message has no `No such file
  or directory` line although the surface's reader has left ENOENT (found with a hardware watch on `errno`).

## 13. The targets on a T2 or FLAIR volume (`MRIScomputePialTargetLocationsMultiModal`, relay 80)

- Three limits (`max_gray_inside`, `max_gray_outside`, for a FLAIR both) are declared outside the vertex loop: a search that finds no
  bin keeps the previous vertex's. The parallel copy of the function (`...Par`) is called by nobody here.
- **FS-1874**: `hs->bins[-1]` and `[-2]` are the two halves of the allocator's size field: 0, and a `float` of about 1e-42.
- **FS-1876**: `HISTOrobustGaussianFit` of the white matter's histogram is read only by code behind `#if 0`; for a FLAIR neither is the
  cortex's. Where the histogram ends early it takes its window from memory past the lists, so the end depends on what the memory
  holds, the length of the working folder's name included (`flair_hang.py`, one synthetic FLAIR): in a scratch folder with a long name
  13 of 20, 7 of 9 and 4 of 9 identical runs had not ended after 60 s (an ordinary one takes 4 s) and one crashed; in a folder with a
  short name 9 of 9 ended. Every run that ended gave the same surface, larmorx's.
- **Speed** (`mmrange.rs`, `multimodal.rs`; the same bits): 69,000 different cubes for 120,000 vertices, each once; the fit tries about
  800 widths with an exponential good to 12 digits, in eight lanes, and only the widths within a billionth of the best with
  the library's own steps; the distance maps stop 10 mm (30 mm for the labels) away instead of 50 and 100, a search that would
  need more is made again on the whole ones; the maps of the labels and of the white surface are kept from scale to scale.

## 14. Checks (relay 80)

- **The 72 recorded placements by default** (4 threads, FS-1862 as FreeSurfer's): 72 of 72 reproduced, files and standard output.
- **20 more synthetic placements** of the official program (`prog.py --placed`: `--hinge`, `--spring_nzr`, `--fit`, `--tps` with its five files,
  `--mmvol` T2 and FLAIR), each run 20 times with one answer: 74 cases in all.
- **One real head** (ds000005, left, 4 threads on both sides; the machine under load, first estimates; surfaces and standard output
  identical):

  | Call | FreeSurfer | larmorx | Times faster |
  |---|---|---|---|
  | white.preaparc `--hinge 5` | 439 s | 30 s | 14 |
  | white.preaparc `--spring_nzr 1` | 330 s | 32 s | 10 |
  | pial `--hinge 2 --spring_nzr .5` | 435 s | 45 s | 10 |
  | pial `--mmvol` T2 (a T2 made from the T1; a real one: §17) | 2,224 s | 47 s | 47 |
  | pial `--mmvol` FLAIR (made the same way) | 2,113 s | 64 s | 33 |
  | white.preaparc `--tps` with seven points | 288 s | 40 s | 7 |

  The two `--mmvol` calls' virtual memory at its peak: 1.79 and 2.03 GiB against FreeSurfer's 2.17 and 2.21.

## 15. The targets on several volumes (`MRIS_MultimodalRefinement`, relay 81)

- No script of FreeSurfer 8.2.0 calls `--mm-refine`. The class also holds `getTargetO`, `GeneratePlanes`, `DistanceToMidline` and `refine`
  (declared, never defined): nobody calls them, not ported.
- **FS-1878**: `getTarget` clears `ps`, `intensities` and `magnitudes` for each vertex but not `masks`, `masksW` and `segs`, and reads all of them
  at `i + 1`, one or two places past what the vertex's own loop wrote. On the real head below 12,232 of 123,004 vertices read there at the first
  scale. Clearing them (rule A: what is read belongs to another vertex; the first vertex finds zeros) moves the final surface by 0.022 mm on
  average (95th percentile 0.10, largest 2.1).
- **FS-1879**: `MHTfindClosestVertexNoXYZ` skips ripped vertices, and `getTarget` rips each vertex before its own search and leaves it ripped when
  it will not move: 37,904 vertices (31 %) are frozen by this search at the first scale. Looking at every vertex freezes 48,338 and moves the
  surface by 0.17 mm on average (95th percentile 0.78, largest 3.8) from the default's. Nothing measured here says which surface is better
  (rule C: kept in both modes; `Trace::refine_sees_all` and the example's `sees-all` measure it). Vertex 0 is never counted (`vno2 > 0`).
- **FS-1880**: `stats_vertex_images[i][vertexDebug]` with `vertexDebug` -1: the 8 bytes before the list, the allocator's size field: 8 times the
  next power of two of the vertices plus 16, its lowest bit set when the memory before is in use. That bit differed between two scales of one
  synthetic run: printed set, masked in the comparisons.
- **FS-1881**: `GetMeanAndVariance` returns the square root (`varGrey = sqrt(varGrey)`), used as `2 * variance` in the exponent.
- **FS-2254** (`--mmvol`; 2026-12-27): `MRIgetVoxVal(mri_aseg, xv, yv, zv, 0)` is asked for places outside the volume (`-1` gives 0; past the last column the
  chunk's next voxel). `General::label` answers there with no label by default. `validation/probes/fs-place-surface/ends.py --ends`, 24 made heads that touch the
  volume's end: `reproduce` gives FreeSurfer's surfaces and lines on all 24; the default differs on the 18 whose search passes the end (at most 0.2 mm).
- **FS-2196** (`--tps-vector`; 2026-12-27): `SurfacePointSet::ConvertToTrack` adds the volume's centre to the surface's coordinates, and `DTKwriteTrackSet` writes
  `(c + 0.5) * voxel size` of them, as if they were voxels; `DTK_HDR`'s matrix, version and size stay 0. By default a file of version 2: `vox_to_ras` from the
  surface's volume geometry, `voxel_order` its axes' letters, `hdr_size` 1000, the places in that volume's voxels. `ends.py --tracks` (voxels of 1 mm, of 0.8 x 0.7 x 1.2 mm, a
  volume turned by 20 degrees): `reproduce` writes FreeSurfer's file byte for byte; nibabel reads the default's within 5e-6 mm of the vertices and 5e-5 mm of the targets
  (which are printed with four decimals), and refuses FreeSurfer's (`Invalid hdr_size: [0] instead of 1000`).
- **FS-2250 to FS-2259** (found by the clean room; in the replica since 2026-12-27, `validation/probes/fs-place-surface/defaults.py` runs each beside FreeSurfer's program and the clean room):
  `MRISwriteArea` answers `NO_ERROR` whatever its writer said (2250); `MRISedgeStats` without an edge answers `NULL`, dereferenced (2252: until then `reproduce` went on where FreeSurfer crashes); `MRISripNotLabel` takes every
  vertex whose `marked` is set for the label's, those `MRISremoveIntersections` left included (2253); `AutoDetectStats` writes over the limits the options set (2255); `SetSurfHopList` with 0 rings writes into empty lists (2256); `MRISshrinkFaces` shrinks the largest face to the mean of
  before until all lie below the limit, and with a limit at the mean never gets there: the port stops after 1,000 times as many as there are faces (2257); `check_options` replaces the paths with the subject's (2258); `DListStats` of an empty list answers `NULL` (2259: until then `reproduce` went on).
- **FS-2251 is no defect of FreeSurfer's**: `RIP_MNGR` compares the overlay's columns with the vertices and ends with `ERROR: dim mismatch bet ov and surf 433 866`, status 1 (seen), and an overlay with as many columns holds a value for each vertex. The replica does
  the same; the register's row and the clean room's own message are to be put right.
- **Speed of `--shrink`** (larmorx's arrangement, the same faces in the same order): the largest face comes from a tree of maxima kept up to date (`shrink::Largest`), where FreeSurfer looks at every face each time.
- `ps[w - 1]` with `w` 0 reads the upper half of the same size field: 0.
- **Threads**: FreeSurfer runs all of it on one. The port runs the intensities, the neighbourhoods (one list per vertex for all volumes), the
  lines and the searches on the run's threads; the two things that depend on the vertices' order are settled between them: the nearest
  vertices are first searched as if every vertex far from its white place moved, and only those whose answer turned out frozen are asked
  again, in order.

## 16. Checks (relay 81)

- **Five more synthetic placements** of the official program (`prog.py --placed`: one, two and three volumes, labels of `aseg` and of
  `aparc+aseg`, `--mm-min-p-grey`, a surface pressed flat and turned inside out so that each side lies ahead of the other): each run 20 times
  with one answer; 79 cases in all. Seven more calls that crash it (`--defects`: no volume, no segmentation, a volume that is not there).
- **One real head** (ds000005, left, the pial placement, 4 threads on both sides beside other work, first estimates; surfaces and standard output
  identical): `--mm-refine 2 t2 <T2> t1 <T1>` with `aparc+aseg`: FreeSurfer 236 s, larmorx 26 s; `--mm-refine 1 flair <FLAIR> --mm-min-p-grey 6`
  with `aseg.presurf`: 216 s and 22 s. The second call's virtual memory at its peak: 1.76 GiB
  against 1.95.
- **Every recorded call again** and the numbers of all checks: the validation record (`docs/validation/freesurfer-mris-place-surface.md`).
- **Speed, before and after this relay** (recon-all's first white and pial calls of that head, 8 threads, the machine's load about 30; the same
  bits): 16.4 to 12.8 s and 20.0 to 15.1 s. The preprocessing's two volume functions on bytes read straight (2.4 s to 0.2, `brightwm.rs`), the
  faces' normals and the edges' unit vectors in pairs of `double`s and on threads, the edge and corner tables without a copy of each vertex's lists (1 s
  less), and in the time step's second pass the faces near a vertex looked up and set in columns once instead of once for each of its faces
  (`Ctx::now_meet`; the batch tests in the processor's widest vectors, `larmorx_core::wide`).

## 17. A head with its own T2w image (relay 82, 2026-12-24)

recon-all was run and recorded on ds000256's sub-CTS203 (a child) with `-T2 <T2w> -T2pial`, FreeSurfer's own programs, 4 threads
(`oracles/freesurfer-8.2.0/runs/ds000256-sub-CTS203-classic-t2pial`, 200 steps). What the T2w adds: `mri_convert` (`T2raw.mgz`), `bbregister --T2`,
`mri_convert` onto the T1w's grid (`T2.prenorm.mgz`), `mri_normalize`, `mri_mask`, and for each hemisphere `mris_place_surface ... --i ?h.pial.T1 --o
?h.pial.T2 --mmvol T2.mgz T2 --nsmooth 0`; `?h.pial` is then a link to `?h.pial.T2`.

- **Every one of these steps gives FreeSurfer's files** in `reproduce` (4 threads), and so do the other steps of the run replayed, 194 of 200:
  `cp` is no port, `talairach_avi` is the main package's clean room; `mri_ca_register`, `mri_ca_label` and the two `mris_fix_topology`, the longest four, were replayed after it (relay 83): all four reproduced, so the 198 steps of FreeSurfer's programs that larmorx-freesurfer has all give the recording's files.
- **The two placements on the T2 took FreeSurfer 3,539 and 4,463 s** (beside other work; its pial placements on the T1, a few minutes: 419 and 378 s), the
  port 50 and 53 s at 4 threads. On the T2 made from ds000005's T1 (§14) FreeSurfer took 2,224 s: a real T2w takes longer still (where the time goes: §13).
- **What the T2 changes here**: the pial surface moves by 0.37 mm on average in both hemispheres (95th percentile 0.84 and 0.86 mm, largest 2.0 and 5.3), 92 % of the vertices by more than 0.01 mm; the mean
  distance between the white surface and the pial one stays (2.949 to 2.954 mm, 3.227 to 3.230).
- `bbregister`'s summary (`.dat.sum`) holds a seed taken from the clock and the seconds it took: `freesurfer-replay` takes the two lines as provenance now
  (with another seed the matrix, its costs and its parameters are the same bytes).
