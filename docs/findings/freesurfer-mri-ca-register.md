# mri_ca_register (FreeSurfer 8.2.0): the replica's findings

**Closed to FreeSurfer clean-room implementers** (source-derived; the open, program-level spec is
`specs/freesurfer-mri-ca-register.md`). Track A, wave 3.3 (queue 3.3-15..17 with fs.gca's morph
parts 3.3-05..09), from relay 64 (2026-12-10).

`mri_ca_register` runs for an hour per head (3,660 s at 4 threads on ds000005's recorded call;
6,823 / 5,655 / 6,654 s at one thread on ds000005, ds000228, ds004173), so the replica is built and
checked piece by piece on the recorded heads' own inputs: `validation/probes/fs-careg/` calls one
FreeSurfer function at a time (linked with the unit oracle's libraries) and the port's
`careg_probe` example the same, comparing per-field hashes of the morph's two million nodes, the
energies' bits and the files written.

## Part 1: the morph made from the atlas (relay 64)

- **The default path's set-up** (`main()`): the input read and, with `-mask`, cleared where the mask
  is below `MIN_WM_VAL` (5 calls of `MRImask`), copied into a one-frame volume; `GCAread`;
  `GCAfreeGibbs`; `-T`'s transform read (a RAS-to-RAS transform refused) and inverted for the input;
  `GCAunifyVariance` (the default: `novar` starts at 1, so every class's covariance becomes
  `MIN_VAR` = 25 times the identity before the registration: the atlas's variances are never used);
  `GCAMalloc` on the atlas's prior grid; `GCAMinit(gcam, inputs, gca, transform, relabel)` with
  `relabel` = `relabel_avgs >= navgs` = `-1 >= 256` = 0.
- **`GCAMinit` with an atlas** (gcamorph.cpp 1417): the transform is inverted a second time; the
  atlas geometry is `GCAsetVolGeom`'s (extent, sizes, direction cosines and centre only: the
  geometry's `ras_good_flag`, shear fields and name keep `GCAMalloc`'s `initVolGeom`); each node takes
  the prior point's label of largest prior (`>=`: the last of equal priors; the comparison in
  `float` from 0, while `GCAMcomputeMaxPriorLabels` compares in `double` from -1), its class through
  `GCAfindPriorGC` or else `GCAfindClosestValidGC(..., check_var = 0)`, and its position
  `GCApriorToSourceVoxelFloat` (whose "outside the volume" code is ignored: `|| 1`, every node is
  placed); the boundary nodes are marked valid only by `calloc` (the code sets `GCAM_VALID` only for
  interior nodes, and `GCAM_VALID` is 0). `GCAMcomputeMaxPriorLabels` then repeats the label and
  class choice (`label assignment complete, 0 changed (0.00%)` on standard error on the recorded
  heads) and gives a prior point without labels label 0, index 0, prior 1 and the nearest valid
  class of label 0. Then the affine copy and its determinant, the metric properties, the original
  areas (a node with neither area above 0 becomes `GCAM_AREA_INVALID`), the three inverse index
  volumes on the input's grid (`TransformSample` of all 16.8 million voxels), the saved original
  positions and both property passes.
- **A node's class** (`GC1D *` in FreeSurfer) is a `GcRef` (the atlas node's index and the class's
  index in it) in the port; the atlas is passed beside the morph. The searches that return a class
  by address (`GCAfindClosestValidGC`, track C's) are turned into references through a table of the
  atlas's class arrays (`GcLocator`).

## The energies (relay 64)

- `gcamLogLikelihoodEnergy` and `gcamJacobianEnergy` are reproducible ROMP sums
  (`BEVIN_*_REPRODUCIBLE` defined; `ROMP_level_assume_reproducible`): at most 128 ranges of `x`,
  each summed from 0, the ranges' sums added in order (128 ranges of one `x` each on the 128-wide
  prior grid): their values do not depend on the thread count.
- **FS-1402** (class b): `gcamSmoothnessEnergy` compiles its faster variant
  (`include/faster_variants.h` defines `FASTER_gcamSmoothnessEnergy`; gcamorph.cpp includes it at
  line 45): `gcamSmoothnessEnergy_new` (6386) stores each node's displacement as `float`, takes the
  neighbours' differences in `float` (widened, squared and summed in `double`), counts the node
  itself with a count starting at -1, and sums the nodes as a reproducible ROMP loop over strides
  of `x` of width `(width + nt - 1) / nt`, `nt` = `omp_get_max_threads()`: one stride at one
  thread, four of 32 at four threads, so the energy's last bits depend on the thread count. The
  port gives the one-thread value for any count (in both modes). The "old" loop (doubles
  throughout) gives other last bits: on ds000005's recorded final positions 0x411575e023c0e56d
  against the official 0x411575e023c0e60f at one thread. A grid narrower than 4 prints
  `.../utils/gcamorph.cpp:6437 width:<w> too small for parallelism` once per process.
  `gcamLabelEnergy` is serial and sums in `float`.
- The Jacobian energy's two branches differ at an exponent above `MAX_EXP` (200): the first area adds
  0, the second adds `MAX_EXP` (FS-272, track E's register entry).
- Several inputs (relay 71): the energy samples each input at the node (`load_vals`, `float`s) and
  adds `GCAmahDist` (the covariance's `MatrixInverse`, then replaced by its `MatrixSVDInverse`: the
  port's `GCAmahDist` lacked that second inverse until relay 71) and the log of the covariance
  determinant (without a class, each input's square over `MIN_VAR`); the term builds a 3 x inputs
  matrix of each input's normalised gradient of the smoothed volume, the means less the values (at
  most 1000 either way) times the inverse covariance (`MatrixMultiply` into its own input: copied
  first), and their product. FS-1346 (b): `GCAmahDist` of several inputs keeps its vectors and
  matrices in function statics that the energy's threads share, so FreeSurfer's morph changes from
  run to run on several threads (the two-input case below: six runs, one at 1 thread, three at 4,
  two at 8, six different morphs; `validation/probes/fs-careg/race_inputs.sh`); the port computes each node's distance with its own
  matrices and gives the one-thread result for any thread count, with FS-1346's notice on several
  threads. Both on the calling thread (no recorded call has two inputs).
- The two-input case (`careg_probe renorm2`: the renormalization case's atlas with a second input of
  the reversed contrast and a covariance with an off-diagonal term; `program.py`'s `renorm2-*`):
  `default`, `short`, `align`, `align-short` and `one` (one input for the two-input atlas)
  identical to the official program in `reproduce` with the port at 1 and 4 threads; the default
  differs only where FS-279 corrects (`align`: the second input's atlas histogram from its own
  means, `gca peak = 0.52695 (123)` against FreeSurfer's `0.63718 (19)`, other label intensities).
  `tests/mri_ca_register_official.rs` pins the official `short` and `align-short` outputs.

## The gradient's terms (relay 64)

- **FS-1401** (class c, rule D: kept until measured): `gcamJacobianTerm` means to limit a node's
  Jacobian gradient to `jac_scale` (10) times the largest gradient norm so far when its norm passes
  1, but the largest norm is always read as 0 in the OpenMP build: the per-thread maxima array `mn`
  is `firstprivate` in the loop that fills it, so the array the maximum is then read from keeps its
  zeros, `max_norm > 0` is false and the limit never applies. FreeSurfer's results (and the
  recorded `talairach.m3z`) are those of the unlimited term; whether the intended limit would help
  is to be measured once the registration runs (rule D).

## Constants that differ between files (relay 64)

- gcamorph.cpp defines its own `MIN_VAR` as `MIN_STD * MIN_STD` with `MIN_STD` 2.0 (a `double`, 4),
  while gca.cpp's is `(5 * 5)` (an `int`, 25): `GCAunifyVariance` gives the classes 25, but the
  log-likelihood energy and term of a node without a class divide by 4 (in `double`). The probe's
  small case found it (`llscan`: 39 nodes whose class search found none).
- `DZERO(d)` is `|d| < 1e-15` (`include/macros.h`), not `DBL_EPSILON`; `FZERO(f)` is `|f| <
  FLT_EPSILON`.

## The log-likelihood term and the integration step (relay 64)

- `gcamLogLikelihoodTerm` reads the smoothed input made by `MRIconvolveGaussian(mri, NULL, kernel)`,
  which clones the input: a byte input gives a byte smoothed volume (the smoothed values rounded),
  whose gradient (central differences of trilinear samples at +-1 voxel, over twice the voxel size)
  is normalised unless its norm is 0 (`FZERO`). The class's inverse variance comes from
  `MatrixInverse` of the 1 x 1 covariance; both products (`MatrixMultiply`) sum in `float` from 0.
  Its debugging line prints the gradient where its format says `vox` and the position where it says
  `dI` (and its third `vox` field with `%F`).
- `gcamApplyGradient` computes each move in `float` (`dx * dt + odx * momentum`, no fused
  multiply-add in the official build) and adds it to the `double` position; `gcamUndoGradient`
  subtracts the last move and clears the momentum.
- The port computes each term's per-node values on the call's threads from the unchanged nodes and
  adds them in order, and each energy's per-range or per-node values likewise: one answer for any
  thread count (tests/careg_official.rs runs 1, 2, 3 and 8 threads).

## The label term (relay 65)

`gcamLabelTerm` (gcamorph.cpp 9038) is the first term `gcamComputeGradient` adds after clearing the
gradient (`l_label` 1 in registrations 1 to 3, 0 in the last). Its parts, serial in FreeSurfer as
in the port (each node's step reads what the steps before it wrote):

- The main loop (8762) visits only white matter nodes (the hippocampus branches are unreachable:
  `!IS_WM(label)` skips every other node first) whose node above (`y - 1`) is hippocampus, not on
  the grid's first or last `y` row, whose position is not on the image's first or last row, and
  whose hemisphere's white matter class exists at the prior point. It pools the atlas's classes over
  the 3 x 3 x 3 atlas nodes around (`GCAbuildRegionalGCAN`: each label's means and covariances
  weighted by the label's prior at each atlas node's prior point, summed in `float` in the order
  met, then scaled by `(float)(1.0 / summed prior)`), counts ventral DC and brain stem classes
  brighter than 90 as white matter, and walks `y` from `-label_dist` to `label_dist` in `float`
  steps of 0.1 (`yk += 0.1` in `double`, narrowed) classifying each sample
  (`GCAmaxLikelihoodLabel`: the class of largest `(1 / (pow(2 pi, n/2) sqrt(det))) exp(-dist/2)`,
  the last of equal densities). The distance found, or the most likely white matter point near it
  (`GCAcomputeConditionalLogDensity`), goes into the distance volume and the node's `label_dist`;
  limited to 1, `l_label` times it is added to the `dy` of the white matter node below and the
  hippocampus node above, which become label nodes. The node's own `dy` is not set there.
- `remove_label_outliers` (8354; block half-width 2, threshold 3): passes of `MRIstdNonzero` of the
  distance volume with the volume itself as the means, `VLSTcreate` of the spreads in
  [0.001, 1e10], `VLSTsort`, and the first 5 % (`ceil`) examined; then up to 100 "soap bubble"
  passes over the label nodes no longer marked. The soap bubble's candidate set (label nodes not
  marked) never changes during the passes, so the port collects it once instead of scanning the
  two million nodes each pass (the same values).
- **FS-1403** (class a): a removed node's neighbours above and below are read at `y - 1` and
  `y + 1` without a bound check; for a node on the grid's first or last row that is a read past the
  node arrays (memory contents). Label nodes only lie next to white matter under hippocampus, so no
  recorded run reaches it; the port takes the missing neighbour as absent, with a notice.
- `gcamLabelTermCopyDeltas`, `gcamLabelTermPostAntConsistency` (from the last `x` to the first:
  a node whose medial and lateral, or else anterior and posterior, label-node neighbours agree in
  sign with each other and not with it loses its label status and distance; a pair that is not
  both label nodes ends the node's checks) and `gcamLabelTermFinalUpdate`, which sets every label
  node's `dy` (overwriting what `CopyDeltas` and the main loop added) to `l_label` times its
  distance.
- **FS-1404** (class c, no effect without `-twm`): `PostAntConsistency` skips a node when
  `gcam->status & GCAM_MANUAL_LABEL` (the morph's own status, which only ever holds
  `GCAM_LABELED` or `GCAM_UNLABELED`) where `gcamn->status` is meant: nodes placed by hand are
  not spared. Hand-placed nodes come only from `-twm`, not ported yet; both modes keep FreeSurfer's
  test.
- `-twm` (`parms.mri_twm`) writes `twm.morphed.mgz` at every call of the main loop and reads the
  volume per sample: not ported yet (the program ends with a message).

Checked on the probe (`check.py --set label`: `clear tlabel hash energy` at GCAMinit's positions and
at the recorded final ones): the 12 recorded classic runs identical in both modes at one and at four
threads; the label energy changes from 0 to about 626 (ds000005, at GCAMinit's positions) and 397
(at the final ones), as FreeSurfer's.

## The gradient (relay 65)

`gcamComputeGradient` (5750) as `mri_ca_register` weights it: the gradient cleared, the metric
properties, the label, log-likelihood, smoothness and Jacobian terms (every other weight is 0 by
default; the port ends with "not ported yet" if one is set), `gcamLimitGradientMagnitude` (not a
no-op: a node whose gradient plus its `j` vector is longer than `max_grad` (0.3) is scaled to it;
the file's comment calling it a null operation is out of date), `gcamSmoothGradient` (each
gradient field written as a volume, `MRIconvolveGaussian` with `MRIgaussian1d(sqrt(navgs * 2 /
pi), 0)`, 103 taps for `navgs` 256, read back into the valid nodes) and `fix_borders` (the faces
copied from one node inside, `z`, then `y`, then `x`). `GCAMcomputeRMS` is `sqrt(sse / (float)
nodes)`.

Checked on the probe (`check.py --set grad`: `smooth 2 grad hash rms` at GCAMinit's positions and at
the recorded final ones; the small case adds two gradients, the second with `navgs` 2 and
`max_grad` 0.001 so that every node is scaled): identical in both modes (results below).

## Speed (relay 65)

Relay 64's pieces were slower than FreeSurfer's. Profiles of both sides at one thread on ds000005
(`validation/probes/fs-speed/sample.sh`, gdb sampling) located it: the smoothness energy took four
times FreeSurfer's time (each of 27 neighbours' indices clamped, an `Option` per node), the terms
collected every node's value into one array and copied it again, and `GCAMinit`'s inverse index
volumes went through `TransformSample` per voxel (two matrices allocated per call) and
`MRIsetVoxVal`. Changes, all with the same bits:

- `gcam_slabs.rs`: FreeSurfer's padded buffer of the smoothness energy (one value per node of the
  columns `lo - 1 ..= hi`, padded with the clamped neighbours' values, the 27 block nodes at fixed
  offsets) used by the energy (`float` displacements) and the smoothness term (`double` ones); the
  loops run in chunks of at most 16 columns, a round of chunks (one per thread) computed from the
  unchanged morph, then applied in `x` order: the memory a term adds is a few chunks, not the whole
  grid, and every value is the serial loop's.
- The Jacobian and log-likelihood terms on the same chunked driver (each node's new gradient
  computed in its chunk, then stored).
- `GCAMinit`'s inverse index volumes: the first voxel through `TransformSample` (so a conversion of
  the transform and its messages happen as before), then `m_L` times `(x, y, z, 1)` in `float`
  (fs.core's `mul_rows4`, the same sums as `MatrixMultiply`) straight into the `float` volumes,
  slices on threads (FreeSurfer's loop is serial).

Checked after the changes on the 12 recorded classic runs (sets `init`, `terms` at 1 and 4
threads, `small` at 1 and 3): all identical in both modes. The new test
`tests/gcam_terms_threads.rs` compares the chunked energy and terms with FreeSurfer's loops written
out plainly and across 1, 2, 3, 5 and 8 threads on a morph of three chunks and a part.

Timings after the changes (`validation/probes/fs-careg/time_pieces.sh <ws> <careg_probe> 3 "A B G L"`
on ds000005's recorded inputs, both sides alternating in one boxed loop, 3 rounds, medians, seconds;
tracks C and E and the orchestrator's checks ran beside, load 11 to 32 of 32; log
`<scratch>/A/rl65/times.log`):

| threads | set-up (A): FreeSurfer / port | relay 64's pieces (B - A) | 3 gradients (G - A) | 3 label terms (L - A) |
|---|---|---|---|---|
| 1 | 8.66 / 4.67 | 13.25 / 14.07 | 17.05 / 9.12 | 4.41 / 2.97 |
| 4 | 8.21 / 3.96 | 5.12 / 5.14 | 6.67 / 5.44 | 1.91 / 2.53 |
| 8 | 7.23 / 3.84 | 4.31 / 3.84 | 6.20 / 4.63 | 2.49 / 2.50 |

(G and L include reading the recorded `talairach.m3z` and the metric properties; B the energies and
terms of relay 64.) The set-up and the gradient are faster at every count; relay 64's pieces are
level at 4 and faster at 8 threads but 6 % slower at one thread, where the log-likelihood energy is
the port's largest cost left (gdb samples 135 against FreeSurfer's 80 before the changes: a sampler
called through `dyn`, the 27 neighbours' labels of each unknown node read from the 264-byte nodes);
the label term is level at 8 threads and slower at 4 (FreeSurfer's `MRIstdNonzero` and
`VLSTcreate` are faster than fs.filter's and fs.volume's generic voxel reads: told to tracks D and
C). Each registration iteration computes one gradient and about 15 RMS values (energies), so the
energies are the next speed item.

## The time-step search (relay 66)

`gcamFindOptimalTimeStep` (8020; its `#if` blocks `GCAM_FOTS_OUTPUT` and `GCAM_FOTS_TIMERS` are 0):
the momentum cleared; `Gx`, `Gy`, `Gz` saved and set to -1 and `Gdiag` to 0 for the search (so no
node's debugging lines and no `DIAG_SHOW` line print inside it), restored at its end. The first
minimum is the RMS at step 0. A time step of 0 (`DZERO`) is taken as 1e-6 with `ErrorPrintf`'s
`orig dt = 0 in gcamFindOptimalTimeStep`, and `parms->dt` keeps that 1e-6 afterwards (track E's
fact: it reaches only `GCAMremoveNegativeNodes`'s later searches). The coarse scan from `(sqrt(navgs)
+ 1) * dt / 2560` to `(sqrt(navgs) + 1) * dt * 25600` (steps times 4): its suppression of negative
gradients is switched off (`&& 0`), so each candidate is applied, its RMS taken and undone; a fold
at the scan's first candidate divides the start by 10 and retries the same candidate (`dt /= 4`, then
the loop's `*= 4`: exact, powers of two); with `noneg` 1 a fold ends the scan. The parabola through
the minimum and the steps times 0.8, 0.6, 1.2 and 1.4 is fitted in `float` matrices (`MatrixAlloc`,
`MatrixTranspose`, `MatrixMultiply`, `MatrixInverse`): the coefficients are read with
`RVECTOR_ELT` of the 3 x 1 result (`rptr[1][i]`), which is its `i`-th element because the rows are
contiguous; `finitep` takes a `float` (the coefficient narrowed: exact, it came from a `float`). The
second of the four refinements tests its RMS before its undo (the others after; no difference). The
`#FOTS#` line needs `Gdiag`, which is 0 at that point, so it never prints (FS-1405). With
`gcam_write_grad` above 1 the first ten folded nodes of each folded candidate are listed (`mri_ca_register`
sets it only to 1, so only the probe reaches it); `SHOW_NEG` prints each folded candidate's count.

Checked on the probe (`check.py --set fots`: the gradient and the search at GCAMinit's positions and
at the recorded final ones, then a time step of 0 with `gcam_write_grad` 2; `fotsneg`: the search
with `SHOW_NEG`; results below). At several threads FreeSurfer's RMS values follow its thread count
(FS-1402), and so may the step it picks; the port's search gives its one-thread answer at any count
(`--self`: the port at four threads against itself at one).

## A mistake of the port found by the registration (relay 66)

The Jacobian energy (`gcamJacobianEnergy`, relay 64) divided each area by its original area in
`double`; FreeSurfer divides the two `float`s in `float` (`divss` in the official build's
`gcamJacobianEnergy` loop, then `cvtss2sd`) and widens the quotient. The probe's sets before
relay 66 gave the same bits with the `double` quotient (the small case's original areas are not
powers of two, 8.2251..., so why its jittered states summed to the same energy is not yet
understood); the small case's `register` (relay 66) showed a difference in the energy's last bits
after the registration, and the port now divides in `float` (the small case then identical; the
recorded heads' sets re-run: below).

## A level of the registration and the registration (relay 66)

`GCAMregisterLevel` (4650) and `GCAMregister` (784, with `GCAMregister_pctLoop` 744 and
`GCAMregisterPipelineAndComputeRMS` 684, which run once: the loop's condition is never reached),
`GCAMremoveIgnoreZero` (12690), `gcamCheck` (12517, only with `GCAM_CHECK` in the environment:
it recomputes the original properties, a side effect on the morph), `gcamShowCompressed` and
`GCAMcountCompressedNodes` (with `DIAG_SHOW`; the count also runs, for its metric properties only,
before the switched-off regridding branch when `regrid` is above 1: never in `mri_ca_register`, which
has no option for it), `log_integration_parms`. Notes:

- Each step of a level prints an empty line (`printf("\n")`), and with any `Gdiag` first a `#GCMRL#`
  line with its timings; the step that ends the level (`n++; break`) prints none. The log lines
  (`%04d: dt=...`) go to `parms->log_fp`, open only with `DIAG_WRITE` (`-w`, `-write_grad`):
  `GCAMregister` uses the caller's log or opens `<base_name>.log` and closes it at its end.
  `Ginvalid` (the log's and `#GCMRL#`'s `invalid=`) is the count of nodes whose `invalid` is not 0
  after the last metric properties; the port counts it when it prints.
- On the "both" integration's momentum turn `min_dt` is not set before the step (a stale value),
  but it is overwritten (`min_dt = parms->dt`) before any use.
- `GCAMregister`'s "debugging" block (the label-0 node nearest RAS (29.5, 38.75, -48.44), each node's
  position through `MatrixMultiply`) has no output and no effect: the port skips it.
- Between passes (`-scale_smoothness 0`, two passes) the distance coefficient is divided by 4 twice
  and not restored with the others at the registration's end (FS-1484, the spec writer's ID; the
  replica registered it as FS-1406 until 2026-12-16, retired as the same case; the distance term is
  not ported yet).
- `GCAMregister` prints two timings (`#GCAMreg# ... tsec <s>` and `GCAMregister done in <m> min`):
  each side prints its own; `check.py` masks them.
- Not ported yet (each ends with FreeSurfer's context and "not ported yet"): relabelling
  (`GCAMcomputeLabels`, `-relabel`), `gcamRemoveCompressedNodes` (`-uncompress`), the removal of
  folds left after the time step is halved (`GCAMremoveSingularitiesAndReadWarpFromMRI` and the
  Jacobian-only descent: needed from the third registration of `mri_ca_register`'s default path,
  whose logs show `iter 0, gcam->neg = ...`), the snapshots and histograms of `-w`, `gcamConstrainJacobian`,
  `GCAMregrid`, the distance transforms and binary images, and the gradient's writes (`-write_grad`
  writes the first ten gradients; `GCAM_YGRAD`, `GCAM_YGRAD_AFTER`).

## Speed (relay 66)

Relay 65 left the energies (each step of a level computes one gradient and about 15 RMS values)
slower than FreeSurfer's at one thread. gdb profiles of the energies (`time_pieces.sh`'s set B on
ds000005) put 135 of the port's 832 samples in the 27 neighbours' label test of the log-likelihood
energy and term (`different_neighbor_labels`, each label read from a 264-byte node) and the
smoothness energy at three times FreeSurfer's (a NaN test on every operation). Changes, all with the
same bits:

- `NodeLabels` (gcam_energy.rs): the call's labels in one `i32` array; the test only needs whether a
  block node differs, so it stops at the first.
- The smoothness energy's plain operations: a window with no position-invalid node computes each
  node's sum with plain arithmetic (FreeSurfer's order); every operation gives the SSE helpers'
  value unless it is a NaN, and a NaN anywhere reaches the node's sum, so a NaN sum (only) is
  computed again with SSE's NaNs (`smoothness_chunk`, its unit test with quiet and signalling NaNs
  and infinities built from their bits).
- The log-likelihood energy's sampler a generic closure (inlined); the log-likelihood term's memo of
  inverse variances hashed with one multiplication (the standard hasher cost about 15 % of the term).

After them a profile of one gradient and a time-step search at one thread (set F) gave FreeSurfer
761 samples in `gcamFindOptimalTimeStep` and the port 390; the port's largest cost there is now the
metric properties (245 samples against FreeSurfer's 318).

Timings (`time_pieces.sh <ws> <careg_probe> 3 "A B F R"` on ds000005's recorded inputs, both sides
alternating in one boxed loop, 3 rounds, medians, seconds; track C's relay 60, the clean room's trial
and the orchestrator ran beside, load 6 to 8 of 32; log `<scratch>/A/rl66/times.log`). A is the set-up;
B the energies and terms of relay 64; F the recorded positions, one gradient and the time-step
search; R three steps of one registration level from GCAMinit's positions:

| threads | set-up (A): FreeSurfer / port | B - A | F - A | R - A |
|---|---|---|---|---|
| 1 | 7.57 / 4.56 | 10.11 / 9.30 | 15.04 / 12.94 | 40.97 / 35.98 |
| 4 | 7.97 / 3.81 | 5.65 / 4.11 | 8.98 / 7.04 | 16.15 / 16.21 |
| 8 | 7.10 / 3.65 | 3.70 / 3.15 | 6.14 / 4.70 | 14.78 / 12.86 |

The port is faster at every count except the registration level at four threads, which is level
(16.15 against 16.21 s; whole runs 24.12 against 20.02 s): the next speed item (profile R at four
threads on both sides; candidates: the serial loops a step runs, `GCAMremoveStatus` twice, the
position copies, the label energy, and the metric properties).


## The removal of folds (relay 67)

`GCAMregisterLevel` calls `GCAMremoveNegativeNodes` after every step that leaves folded nodes
(`noneg` 0 or more, as in recon-all's default path: every recorded classic
log has `iter 0, gcam->neg = <n>` lines, 41 to 85 per run, each removal ending with `neg = 0` after
0 to 31 rounds). Ported whole in `gcam_unfold.rs`:

- The positions are written to a three-frame float volume of the grid (`GCAMwritePositionsToMRI`)
  and read back (`GCAMreadPositionsFromMRI`): every position passes through `float` once, so the
  morph's positions after a removal are `float` values even where no node moved.
- `GCAMremoveSingularitiesAndReadWarpFromMRI` repeats rounds while folds remain: the folded nodes
  marked in a byte volume of the grid (`GCAMwriteMRI(GCAM_NEG)`: a node whose original area of one
  side is above 0 and whose current one is 0 or less), dilated `nbhd` times (`nbhd` starts at the
  spacing minus 2, 0 for recon-all's atlas); the invalid nodes near them replaced by their valid
  neighbours' mean warp (`GCAMreplaceWarpAtInvalidNodes`, which dilates the marks once more); then
  every marked node, and every node with an area below 0, given the mean of its 3 x 3 x 3 block of
  that warp (`MRIvoxelMean`, cut to the grid). Five rounds without a new lowest count grow `nbhd` by
  one (back to 1 past 15). The loop ends after 1000 rounds unless the last one removed folds.
- FreeSurfer also fills two image-sized byte volumes with the folded nodes' current and original
  positions every round (16 MB each for a 256^3 image, cleared every round); they are only written
  with `DIAG_WRITE` and `DIAG_VERBOSE_ON`. The port builds neither (that diagnostic is not ported
  yet), so its memory during a removal is lower.
- With folds still left, a descent on the Jacobian term alone (every other weight 0, no averaging,
  time step 0.1, tolerance 0.01, at most 100 steps; the gradient with the input as its own smoothed
  input). After each step the time step is set back to `parms->orig_dt`, which `mri_ca_register`
  leaves at 0 in the registrations before negative nodes are allowed (registrations 1 and 2 of
  recon-all's call, the second being `noneg pre`; `1e-6` from `noneg post` on, and the label-0
  registration keeps it): every later step's search then starts from 0, taken as `1e-6` with its
  message (FS-1407). With recon-all's arguments those two registrations run with `noneg` set, whose
  retries leave no folded node after a step (or restore a state with none), so
  `GCAMremoveNegativeNodes` returns at once there: no recon-all call reaches FS-1407 (track E's
  R31.3, checked in mri_ca_register.cpp 1415-1531 and gcamorph.cpp 9638-9655, relay 70).
- The descent's diagnostic `neg @ (x, y, z)` names FreeSurfer's `Gxneg`, `Gyneg`, `Gzneg`: the last
  node the metric properties counted as negative. On several threads FreeSurfer's threads race for
  them, but the line prints only when exactly one node is folded, so the value it shows is
  determined; the port keeps the last node in the order x, y, z (one thread's answer).

Checked against the official functions (the probe's `unfold` and `levelfold` sets): one nudged node
(removed in the first round), two nudged nodes (the neighbourhood grown once, 7 rounds), a folded
corner node on an exact lattice (6 rounds), jitter's 16,224 folds on ds000005's recorded positions
(21 rounds), and two registration levels from nudged folds with `noneg` 1 (the step retried at
halved time steps first) and 0. The Jacobian-only descent and the `neg @` line are reached by no
recorded call; the descent is reached by the probe's `descent` set (relay 71, the small case): a
registration of no levels (it sets the morph's `exp_k`), then the whole lattice reflected along x
(594 folded nodes). Smoothing cannot undo a reflection of every node (each node's 3 x 3 x 3 mean of
a linear field is the field; only the borders move), so 583 folds survive the 1,000 rounds (the
neighbourhood grown to 15 and reset to 1 on the way), and the descent starts (`starting rms=0.977,
neg=583`) and ends after one step: the rounds have collapsed the lattice (every area near 0, each
Jacobian term at log 2), so no time step lowers the RMS (`iter 1, dt=0.000000`); the same with a
reflection of 0.003 times the spacing. Both modes give FreeSurfer's lines and morph at one and four
threads. The `neg @` line needs a single fold that survives the rounds and then ten more descent
steps that each lower the RMS by more than 0.01 %: no state found (a reflected block, slab or half
of the lattice is smoothed away in 4 to 38 rounds; a reflection of every node collapses); it stays
ported from the source, line by line, unchecked.

## Speed (relay 67)

Relay 66 left one registration level level with FreeSurfer's at four threads. gdb profiles of three
steps of a level at four threads (`time_pieces.sh`'s set R on ds000005; `validation/probes/fs-speed/
children.py` lists a function's direct callees in such a profile) gave both sides the same shares
for the step search (about two thirds) and the gradient (about a quarter), but put the port's metric
properties at about 3.7 s of the level against FreeSurfer's 2.2 s: relay 63's rounds computed a few
columns per thread into a buffer, waited for every thread, then stored them. Changes, all with the
same bits:

- The metric properties in one pass per chunk of columns, one chunk per thread: each node is
  computed and stored at once, as FreeSurfer's loop does (no node's values depend on another's
  stored ones); the two columns just outside a chunk, which another thread is changing, are copied
  first as positions and position-invalid marks, the only things the loop reads of a neighbour and
  never changes.
- The same column loop at one thread, with plain arithmetic: the parallelepipeds' volumes are
  computed with plain operations and a NaN volume (only) again with SSE's NaNs (a NaN anywhere
  reaches the volume; the unit test builds NaN and infinite positions from their bits and compares
  every path's areas bit for bit with the node-by-node loop `SHOW_NEG` keeps).
- The removal of folds reads and writes its plain volumes straight from their buffers (the
  positions, the byte marks, the warp) and tests a node's negative area instead of storing a mark it
  reads only at once.

Timings (`time_pieces.sh`, both sides alternating in one boxed loop, 3 rounds, medians, seconds,
FreeSurfer / port; track C's relay 61, the clean room's trial and the orchestrator ran beside; logs
`<scratch>/A/rl67/times-t6.log`, load 10 to 13 of 32, and `times-t9.log`, load 9 to 4). M - P is 39
metric properties on ds000005's recorded positions; R - A three steps of one registration level from
GCAMinit's positions; U - J the removal of jitter's 16,224 folds on the recorded positions (21
rounds); A the set-up:

| threads | A | M - P | R - A | U - J |
|---|---|---|---|---|
| 1 | 7.42 / 4.02 | 3.72 / 2.74 | 36.47 / 27.82 | 6.38 / 4.55 |
| 4 | 6.94 / 3.64 | 1.14 / 0.86 | 16.81 / 13.75 | 5.01 / 3.55 |
| 8 | 7.02 / 3.53 | 1.09 / 0.74 | 14.17 / 10.97 | 4.90 / 3.38 |

The port is now faster at every count in every measured piece. (Under the machine's heavier load
earlier in the relay, load 30 to 70, the same sets varied by up to a factor two between rounds:
those runs are not used.)

## The program (relay 68)

`crates-freesurfer/larmorx-freesurfer-atlas/src/mri_ca_register/main.rs` translates `main` (177-1645),
`get_option` (1647-2344, every option), `print_help` and `write_vector_field`, registered as
`larmorx-freesurfer freesurfer mri_ca_register`. The default path as `main` runs it: each input read
(`-mask`: `MRImask` for the values 0 to 4 of the mask, the mask read again for each input; `-t2mask`,
`-amask`), copied into a volume of `ninputs` frames (the first input's header); `GCAread`; `-lh`, `-rh`
(`-rh` also sets `Gvx = nint(0.4 width)`, which turns on the `-debug_voxel` mapping line later),
`-nocerebellum`; the FLASH and parameter atlases' mappings (`GCAcreateFlashGCAfrom...`,
`GCAhistoScaleImageIntensities`); `GCAfreeGibbs`; `-example`; `-flash_parms`; `-T`'s transform
inverted (`TransformInvert`) or the identity; `GCAunifyVariance` (`-novar`, the default); `-B`;
`-regularize`; `GCAMalloc` on the atlas's prior grid; `-debug_voxel`; `-insert`; `-TL`; `GCAMinit`
(relabelling when `relabel_avgs >= navgs`); `-wm`; `-regularize_mean`; `-reset`; `-align-after`'s
coefficients (`tol` times 5, `l_smoothness` times 20); `gcamComputeMetricProperties`; `GCAMregister`;
`-align-after`'s part (below); with `l_label > 0` the most likely labels again
(`GCAMcomputeMaxPriorLabels`), `-reset`, `l_label = 0` and a last `GCAMregister`; `-vf`; `GCAMwrite`;
the ten call counts and times, the time taken, `#VMPC#`, `FSRUNTIME@`.

`-align-after` (recon-all's call) is the `-align` family's option: it sets `regularize = 0.5`,
`regularize_mean = 0.5`, `ratio_thresh = 1e-6` and `reinit` (unused without `-align`), so recon-all's
call runs `GCAregularizeCovariance(gca, 0.5)` before the morph is made and
`GCAregularizeConditionalDensities(gca, 0.5)` after `GCAMinit` (the nodes keep pointers to the
atlas's classes: the regularized means reach the registration). After the first registration it
inverts the morph (`TransformInvert` of a `MORPH_3D_TYPE` transform: `GCAMinvert`), renormalizes the
atlas by structure alignment (`GCAmapRenormalizeWithAlignment`, gca.cpp 14552 ->
`GCAcomputeRenormalizationWithAlignment` 15145-16273: with a morph it does not align, it builds each
structure's most likely volume through the morph, erodes it and fits the histograms; it writes
`<base>.label_intensities.txt`), then with `noneg < 2` two more registrations: `tol / 5`,
`l_smoothness / 20` ("noneg pre"), then folds allowed (`noneg = 0`, `tol = 0.25`, `orig_dt = 1e-6`,
`navgs = 256`, "noneg post"). The renormalization is ported in relay 69 (below, "The
renormalization by structure (relay 69)").

Also not ported yet, each ending with FreeSurfer's context and "is not ported yet" (`ERROR_BADPARM`):
`-align` and `-secondpassrenorm` (the same renormalization before the registration),
`-renorm_map`/`-cross-sequence` (`GCAmapRenormalize`), `-cross-sequence-new`
(`GCAmapRenormalizeByClass`), `-histo-norm` (`GCAmapRenormalizeWithHistograms`), `-renorm` (read
twice: before and after `GCAMinit`, `GCArenormalizeIntensities` both times), `-read_intensities`
(`GCAreadLabelIntensities`), `-twm`, `-gsmooth` (`GCAsmooth`), `-nobright` (`remove_bright_stuff`),
`-bigventricles` (`GCAMregisterVentricles`), `-Z 0` (`GCAMignoreZero`), `-X` and `-L` (a previous
morph), `-W` (the target volumes and snapshots), an atlas with gradient inputs (`GCA_XGRAD` ...). The
options that only set a value nothing reads (`-samples`, `-fsamples`, `-nsamples`, `-contrast`,
`-transonly`, `-write_mean`, `-prior`, `-center`, `-noscale`, `-reduce`, `-norm`, `-avgs`, `-F`, `-P`,
`-rusage`, `-no-re-init`) print their lines and are complete.

gcamorph.h's call counters (`gcamLogLikelihoodEnergy_nCalls` and nine others, with their times): each
counted function adds a call when its work is done (`gcamLogLikelihoodTerm`, `gcamJacobianTerm`,
`gcamSmoothnessTerm` and `gcamLabelTerm` not on their early returns for a zero coefficient;
`gcamSmoothnessTerm` counts before its work); the port counts the metric computations it skips for
speed (relay 63: `GCAMcomputeOriginalProperties`' and `GCAMread`'s second one) as FreeSurfer makes
them: the small case's count is 1,140 on both sides (1,139 before that correction).

Defects (rows in track A's HANDOFF): **FS-271** (registered as FS-1408 until 2026-12-14, when the
orchestrator retired FS-1408 as the same case as track E's FS-271; e, option parsing; corrected: a clear
error, status 1, `mri_ca_register: option <argument> needs more arguments` since relay 70, the clean
room's wording): an option last on the command line without its values: `get_option` reads `argv[2]` (the null
pointer after the arguments) and beyond it the environment's strings; `atof`, `atoi`, `sscanf` of the
null pointer and `TransformRead` of it crash (SIGSEGV), a name only kept is printed as `(null)` by
glibc's `printf`, and the arguments having run out, `main` shows the help and exits 1 (`reproduce`
does both; the values past the null pointer, the environment's strings, are taken as `(null)`).
`-diag` with no value is taken as a crash (FreeSurfer's `fopen(NULL)` fails with `EFAULT` and
`ErrorExit` prints `(null)`; no probe case runs `-diag`). **FS-1409** (f; corrected): a T2 volume that
cannot be read is named by the `-mask` file's name in the message (`mask_fname`, `(null)` without
`-mask`). **FS-1410** (a; corrected: a clear error, status 1): `-vf` into a file `fopen` cannot open
writes through a null `FILE *` (a crash). **FS-1411** (c, rule A; corrected): each input's TR, flip
angle and TE are kept for the FLASH model before `-TR`, `-TE` and `-alpha` override them, so the
options change only the inputs' header (`mri_ca_normalize` fills them after its override); reached
by no recorded call (recon-all's atlas is not a FLASH or parameter atlas).

`-read_intensities` beyond 100 files stores the 101st name one past its table before `ErrorExit`
ends the program (nothing reads it: no visible effect; the port prints the same message).

**Checked** (`validation/probes/fs-careg/program.py`, the official `mri_ca_register` through the
oracle cache at one thread, the port in both modes): the small case's 35 command lines (the help,
an unknown option, missing files, the default path, the identity transform, `-mask`, `-reset`,
`-wm`, `-vf`, `-label 0`, `-B`, `-regularize`/`-regularize_mean`, `-rh`, `-lh`, `-nocerebellum`,
`-usevar`, every coefficient option, `-fixed`, `-optimal`, `-noneg`, `-neg`, the printing options,
FS-271's two forms, `-threads`, `-invert-and-save` of a morph and of a missing file): 34 identical in
`reproduce` at one thread and at four (stdout with the times masked, stderr,
status, every file), `-align-after` not ported yet; `fix` identical but where a correction is noted
(FS-435's help text, FS-01's NUL byte, FS-271, then registered as FS-1408). The recorded heads with recon-all's call but
`-align-after` and a short schedule: ds000005 `-levels 1 -n 1` (port at 1 thread) identical;
ds000228, ds004173 and ds005454 `-levels 2 -n 4` with the port at 4 threads: the morph identical to
the official program's at one thread in both modes, standard output identical but for `FSRUNTIME@`'s
thread count (masked since). The test `tests/mri_ca_register_official.rs`
pins the official program's outputs on the small case (both modes, 1, 2 and 5 threads).

## The renormalization by structure (relay 69)

`crates-freesurfer/larmorx-freesurfer-gca/src/renorm_align.rs` translates
`GCAmapRenormalizeWithAlignment` (gca.cpp 14552) and `GCAcomputeRenormalizationWithAlignment`
(15145-16273) for a morph transform (`mri_ca_register -align-after`, recon-all's; `mri_ca_label` calls
the same function with its morph), with its tables (`align_labels`, `gm_labels`, `wm_labels`,
`csf_labels`, `lh_labels`, `rh_labels`, `mtl_labels`, `set_equilavent_classes`),
`MRImarkPossibleBorders` (14684) and the morph's half of `GCAbuildMostLikelyVolumeForStructure`
(18783; with a morph the border is always 0, so its second pass never runs). The linear branch
(`MRIfaridAlignImages`, `initialize_ventricle_alignment`, the transforms by label: `-align`,
`-secondpassrenorm`) is not ported yet; with `DIAG_WRITE` FreeSurfer writes each structure's volumes
and histogram plots: not ported yet (status 1).

What it computes, for each frame of the image: for each of the 27 structures of `align_labels`, the
atlas's most likely volume of the structure through the morph (each image voxel sent to the prior
grid by `TransformSample` of the morph, the prior's most likely label, the last of the highest
priors; where that is the structure and the prior's node has a class of it, the class's means, else
0), the white matter's eroded once in place, the result eroded once more and thresholded at 1 (0 or
128); the image's voxels under it that are not 0 and not on a possible border (a voxel whose value
differs by 15 or more from one of its six neighbours) counted in a 256-bin histogram of
`(fmax - fmin) / 255` wide bins (at least 1 for bytes and shorts); the structure's thresholds
(`lower_thresh`, `upper_thresh` by label) clear the histogram outside them, the highest peak taken,
the holes filled, the histogram made a density; the atlas's histogram of the label (each class's
prior added at its rounded mean, frame 0) and its peak; rejected when the image's peak is a CSF peak
above 55, below 0.01 (the morph's threshold) or from 50 voxels or fewer; else the linear fit of the
two histograms (`HISTOfindLinearFit`, scales 0.025 to 4, offset 0), rejected outside the thresholds,
the lateral ventricles' scale clamped to [0.4, 1.5], other scales outside [0.67, 1.5] dropped. Then
the labels without a fit reset to scale 1 and their atlas peak printed; one side's fit given to the
other side's missing one; the mean fits of the grey matter, white matter and CSF; the cortex, the
cerebellar cortex, the accumbens (the caudate's), the inferior lateral ventricles (the
hippocampus's), CSF and the fifth ventricle, then every other label by its tissue class; the
pallidum and putamen kept below 0.97 and 0.9 of the white matter's peak; the file
`<base>.label_intensities.txt` (in the working folder; `EXIT_AFTER_INT` ends the program there,
status 0); `GCAapplyRenormalization` of the frame.

The same values, computed faster (speed only, every check below bit for bit):

- FreeSurfer computes each structure's volume over the whole image, 27 times the same transform
  sample and prior search per voxel (most of its 2.5 minutes on a head); the port computes each
  voxel's prior once (on the run's threads, a part that meets a notice or a message computed again
  on one thread) and keeps, for each structure, the voxels whose most likely label it is, with the
  class whose means they take.
- FreeSurfer's structure volume (`mri_seg`, cloned once and reused) holds the structure's values and
  0 elsewhere: a voxel it does not write (a prior without labels, or a node without the structure's
  class) is 0 in every pass, since every other structure's pass writes 0 there (the most likely label
  is another) and the first volume is a fresh one; the erosions keep 0 at 0. So the erosions, the
  threshold and the histogram run on the structure's bounding box with one voxel of zeros around it
  (clipped to the image), which gives the same voxels.
- `MRIsegment` of each structure volume (its result is freed unused) is skipped; it can only end the
  program for a volume of more than 32,768 voxels along an axis, which is kept.
- The atlas's histogram of every label (`gcaGetLabelHistogram` for each label without a fit, 14,176
  labels in FreeSurfer) is gathered in one pass over the nodes, each label's counts added in
  FreeSurfer's order (a pass that meets a notice falls back to one pass per label).

**A mistake of the port found here (fixed, relay 69).** `GCAapplyRenormalization` ranks each node's
classes by their means before and after the scaling and, when the order changed, moves the two
classes toward each other until it is restored. The ranks are `LABEL_PROB`s, whose `prob` is a
`float` (include/gca.h): the `double` means are ranked as `float`s. The port (track C's relay 57)
ranked them as `double`s; on ds000005's head two nodes' classes (Brain_Stem and
Right_Cerebellum_White_Matter at node (30, 42, 21), Left_Cerebellum_White_Matter at (34, 42, 21))
were repaired differently, which moved 1.1 million of the final morph's 2.1 million nodes by up to
4e-4 voxels. Ranked as `float`s, the renormalized atlas (`-write_gca`) and the morph are FreeSurfer's
bit for bit.

**FS-1482 (the renormalization maps through the affine).** `TransformSample` of the morph reads the
morph's inverse index volumes; `GCAMinit` filled them from the linear transform, and the
`TransformInvert` before the renormalization (`GCAMinvert`) returns at once when they exist, so the
structures' volumes are built through the affine's placement, not through the first registration's
morph. The port does the same by construction (`transform_sample_gcam` reads `gcam.mri_xind` ...,
which `gcam_init` filled; `gcam_invert` returns when they exist), and its results are FreeSurfer's
(the checks below). Rule D (whether the morph's own inverse would do better): measured in relay 72, kept
in both modes (rule C; "FS-1482's rule D (relay 72)" below).

**Defects.** FS-1412 (a: an image type FreeSurfer's range does not read, `MRIvalRangeFrame` leaving
`fmin`, `fmax` unset: corrected, the frame's range through `MRIgetVoxVal`; `reproduce` 0 and 0, no
memory contents to reproduce), FS-1413 (a: `FS_USE_HISTO_COMBOS`, a histogram without a peak read at
bin -1: 0 in both modes, with the notice; the official program's result on the renormalization case
is the same), FS-1414 (a: `DIAG_VERBOSE`'s `norm_offset.plt` naming a label outside the table:
written outside FreeSurfer's arrays; a clear error, status 1), FS-1415 (c: `DIAG_VERBOSE` reads
`norm_offset.plt`, which the same step writes, until `fscanf` fails and then ends the program,
status 1, unless its last line is the last label; corrected: the reading stops at the end of the
file), FS-1416 (a: `norm_offset.plt` not writable: written through a null stream; corrected: a clear
stop, status 1; `reproduce` the crash), FS-279 (registered by the replica as FS-1417 until
2026-12-15, when the orchestrator retired FS-1417 as the same case as track E's FS-279; c: with an
atlas of several inputs every input's image histograms are fitted against the atlas's histograms of
the first input's means (`gcaGetLabelHistogram(gca, l, 0, ..)` for every frame); corrected by default
since relay 70 (rule A: each input against its own channel's means), `reproduce` FreeSurfer's, the
notice for every input after the first; for bytes the inputs after the first never reach a fit in
either mode, `MRIerode` of bytes keeping only frame 0). The `DIAG_VERBOSE` paths cannot be
compared with the official program (no diagnostic setting on an official program: the licence rule).

**Checks.** `validation/probes/fs-careg/program.py`: the small case's `align` (identical in both
modes; its structures are too thin to keep a voxel after the erosions); the renormalization case
(`careg_probe renorm`: a 32^3 synthetic atlas and image with blocks of cortex, white matter, deep
grey, ventricles and hippocampi, `probe::renorm_inputs`) with recon-all's options and
`-align-after` (`renorm-align`), its short schedule (`renorm-align-short`), `FS_USE_HISTO_COMBOS`
(`renorm-align-combos`), `EXIT_AFTER_INT` (`renorm-align-exit`) and without `-align-after`
(`renorm-default`): 5/5 identical in both modes (14 structures fitted, the side copies, the class
means, the pallidum's rescaling); `tests/mri_ca_register_official.rs` pins the official program's
`renorm-align-short` (standard output, standard error, morph, label intensities) in both modes at 1,
2 and 5 threads. ds000005's head with `-nobigventricles -align-after -levels 1 -n 1 -write_gca`: the
label intensities, the renormalized atlas and the morph identical (after the fix above).
**recon-all's whole call** (the replay tool, step 15 of ds000005-sub-01-classic-1thread: the full
schedule, three registrations after the first, the renormalization between): `talairach.m3z` and
`talairach.label_intensities.txt` identical to the recording in `reproduce` and in `fix`, the port at
8 threads in 1,223 s (`fix`: 1,972 s, with more of other agents' work beside it) (the recording: FreeSurfer at one thread, 6,823 s; at 8 threads FreeSurfer gives the same
morph in 1,648 s, the spec's §6.4: not a timing pair, other agents' work beside both), its largest
resident memory 1,272,100 kB (`fix` 1,283,068 kB; the recording's FreeSurfer at one thread: 1,327,528 kB).

## Speed (relay 69)

`validation/probes/fs-speed/time_ca_register.sh` (FreeSurfer and the port alternately, in one memory box, the
morph and the label intensities compared after each pair: the same in all nine) on ds000005's recorded call with a
short schedule (`-levels 1 -n 1` before recon-all's options: the renormalization whole, the registrations cut
short), three rounds, 2026-12-14 13:52-14:25, other agents' work beside it (load average 8 to 14 on 32 threads);
seconds, medians in bold:

| threads | FreeSurfer | the port |
|---|---|---|
| 1 | 194.0, 156.7, 222.2: **194.0** | 57.9, 49.5, 63.7: **57.9** |
| 4 | 152.5, 179.0, 187.0: **179.0** | 30.5, 33.8, 35.4: **33.8** |
| 8 | 147.8, 180.9, 175.2: **175.2** | 26.0, 34.7, 31.2: **31.2** |

FreeSurfer's renormalization runs on one thread (2.18 minutes in the last 8-thread run, most of its time on this
schedule); the port's took 1.3 seconds there (the priors through the morph once, on the threads; the structures on
their bounding boxes; no `MRIsegment`). The whole recorded call (the full schedule) is timed in the next relay: the
replay above gives the port 1,223 s at 8 threads, FreeSurfer's 8-thread run 1,648 s (§6.4 of the spec), not a pair.


## Speed (relay 70)

Where the whole recorded call spent its time. A sampling profile of the port on recon-all's call on ds000005 at 8
threads (gdb runs the program and stops it once a second; each stop records the live threads and the main thread's
stack; the scripts are kept in `validation/probes/fs-speed/`: `gsample.sh`, `gscat.py`): 1,224 s, 3.73 threads busy
on average, 57 % of the samples with one thread alive. The serial parts, as shares of the samples: the label term
23 % (in each of its up to 100 outlier passes `MRIstdNonzero` with a 5-voxel window and `VLSTcreate` over the whole
128^3 distance volume, which holds a few hundred label nodes; and five scans of the 2.1 million nodes), the gradient
smoothing's `GCAMwriteMRI` and `gcamReadMRI` 12 % (the convolution itself already on threads), the node-label array
of the likelihood energy and the label energy's scan 9 %, the unfolding's position volumes 7 %, the likelihood
term's table of class variances 2 %, the gradient limit 2 %. FreeSurfer runs all of these on one thread too (none
of them is an OpenMP loop at its default ROMP level); its threads are in the energies, the terms, the metric
properties and the convolution, as the port's were.

The same values, computed faster (speed only, each bit for bit; `parts`/`parts_mut` in fs.gca's `gcam_slabs.rs` cut
the nodes into whole columns of `x`, one part per thread, the results taken in order):

- The label term's outlier passes compute the standard deviation and the voxel list at the distance volume's
  nonzero voxels only (`label_std_list`): `MRIstdNonzero` leaves every other voxel of its new volume at 0, which
  `VLSTcreate`'s range [0.001, 1e10] leaves out, so the list holds the same voxels in the same order with the same
  values, and `VLSTsort` (the C library's `qsort`) gets the same input.
- The label term's main loop finds its nodes on the threads (clearing `GCAM_MANUAL_LABEL` at every node; the tests
  read labels and positions, which the loop does not change) and then works on them in node order on one thread
  (each node's work reads the status its neighbours' work set); `post_ant_consistency` likewise (a node's status
  changes only when the loop reaches it), its loop order kept (`x` from the last); `copy_deltas`, `final_update`
  (the counts added), the status reset and the control marks of the outlier passes on the threads.
- The gradient smoothing writes each gradient field into the float volume and reads the smoothed one back on the
  threads (each voxel and each node written once).
- The likelihood energy's and term's node labels, the label energy (each part keeps its terms in order; the `float`
  sum is then taken in node order on one thread), the likelihood term's class variances (each part's in its order
  of first appearance, the parts in order: the table filled in the serial order), the gradient limit (each part's
  first largest norm, the parts' compared in order with the same strict test: the serial loop's first largest
  norm) and the unfolding's position read-back.

On the same call (0f4aae99's build, the port alone in its box, other agents' work beside it): 898.8 s at 8 threads
(5.6 threads busy), `talairach.m3z` and the label intensities identical to the recording; the release tests and
`program.py`'s 40 small cases at 4 threads as before (40 identical in `reproduce`).

The whole recorded call timed (`validation/probes/fs-speed/time_ca_register.sh` without the short schedule:
recon-all's `-nobigventricles -T transforms/talairach.lta -align-after -mask brainmask.mgz norm.mgz
RB_all_2020-01-02.gca transforms/talairach.m3z` on ds000005's recorded inputs; FreeSurfer 8.2.0's official program
with `OMP_NUM_THREADS` and the port, e5e69d8b's build, with `--n-threads` at the same count, alternately in one
memory box; three rounds; 2026-12-15, 8 threads 09:48-12:20, 4 threads 12:21-15:07, with tracks D and E and the
orchestrator's checks beside them, load average 6 to 20 on 32 threads); seconds, medians in bold:

| threads | FreeSurfer | the port |
|---|---|---|
| 8 | 1,674.9, 1,790.2, 2,349.5: **1,790.2** | 932.2, 1,351.7, 1,006.6: **1,006.6** |
| 4 | 2,122.8, 1,978.9, 1,923.7: **1,978.9** | 1,313.7, 1,242.9, 1,366.3: **1,313.7** |

All six pairs gave the same morph and label intensities, and the port's last 8-thread output is the recording byte
for byte. The port is 1.8 times as fast at 8 threads and 1.5 times at 4. One thread is timed in a later relay
(FreeSurfer's recorded run took 6,823 s; the short schedule's one-thread pair was 194.0 s against 57.9 s).

## Several inputs, an unsigned 16-bit input, `errno` after an underflow (relay 71)

- **Several inputs**: the likelihood energy and term of several inputs, FS-1346 and the two-input
  case are described under "The energies" above; FS-279 shows in that case's `align`.
- **FS-1486** (track E's relay 34, rule A): FreeSurfer's `MRIconvolveGaussian` of an unsigned 16-bit
  input calls `MRIconvolve1d` with a destination of that type, which it refuses (`MRIconvolve1d:
  unsupported dst pixel format 10`, three times per blur, `ErrorReturn` ignored by the caller); the
  last `MRIcopyFrame` copies the untouched frame back, so every blur of such an input (each level's
  smoothed input in `GCAMregister`, `-B`) leaves it as it was. The replica (fs.gca
  `src/blur_ushort.rs`, `blur_input` at both places): by default the three passes as
  `MRIconvolve1dShort` computes them (each voxel the `float` sum from 0 of the weights times the
  voxels along the axis, indices past an edge at the edge), `nint` within 0 to 65535, stored as
  unsigned 16-bit; `reproduce` the library's blur (its messages, the input unchanged); FS-1486's
  notice in both modes. The library's blur itself is unchanged (other programs: not measured).
  Checked: `program.py`'s `small16-default`, `small16-short`, `small16-blur` (the small case's
  image as unsigned 16-bit voxels) identical to the official program in `reproduce` at 1 and 4
  threads, another morph by default; `tests/mri_ca_register_official.rs` pins `small16-blur`.
- **`errno` after an underflow**: `small16-default` showed FreeSurfer's later blur messages
  preceded by `error: Numerical result out of range`: the Jacobian energy's `exp(-exp_k * ratio)`
  underflows to 0 for a ratio above about 37.3 (933 times in that run) and glibc's `exp` then sets
  `errno` to `ERANGE`, which `ErrorPrintf` prints before every later message. The port now sets its
  `errno` the same way after the Jacobian energy and the Jacobian term (`exp_errno`: a finite
  argument giving 0 or infinity). On several threads FreeSurfer's `errno` is the main thread's
  (set only when an underflow fell in its columns); the port gives the one-thread answer for any
  thread count. With 48 small cases (44 before, the four `renorm2` ones among them) identical in
  `reproduce` at 4 threads, `fix` 31 identical and 17 noted.

- **`-renorm <file>` and `-Z 0`** (relay 71, no longer "not ported yet"): `-renorm` reads the label
  intensities' file as `mri_ca_normalize` does (its lines by `fgetl` of 199 bytes, `%e  %e` each;
  FS-1471 and FS-1477, shared with `mri_ca_normalize`) and applies `GCArenormalizeIntensities`
  twice, as FreeSurfer's `main` does (after the atlas is read, and again before the
  registration); `-Z 0` marks the morph's nodes with no label or a zero input, whose class is
  missing or has a zero mean or whose input is zero, as never using the likelihood
  (`GCAMignoreZero`). `program.py`'s `renorm`, `renormbad`, `nozero`, `zero1`: identical in
  `reproduce`; `renormbad` ends with FS-1471's clear error by default.
- **`-nobright`** (`remove_bright_stuff`, relay 71): ported whole (the non-brain mask from the
  prior points without labels and the zero voxels, dilated `nint(5 pow(voxel volume, 1/3))`
  times; the histogram's last peak; the bright voxels and their brighter neighbours; their
  segments erased where they touch the mask). FS-1347 (a): `getGCAP` gives `NULL` for a voxel the
  transform takes outside the atlas's prior grid and `remove_bright_stuff` reads `nlabels` through
  it: a crash (signal 11) at once, on the small case and on ds000005's recorded inputs
  (recon-all's call with `-nobright`: `removing bright non-brain structures...`, then status 139
  with the rest of standard output lost in stdio's buffer). By default such a voxel is non-brain
  (as a voxel without labels; rule A), with a notice; `reproduce` the crash at the first such
  voxel (standard output cut as stdio's buffer cuts it). FS-1348 (a): an image whose histogram has
  no peak makes FreeSurfer read a bin before the first; 0 here, with a notice. Checked:
  `program.py`'s `small-nobright` (the official crash and its cut output reproduced; the default
  runs to the end) and `renorm-nobright` (the renormalization case with a transform shrunk by 0.9
  so every voxel stays inside the atlas: identical in both modes).
- **`-ri <file>`** (`-read_intensities`, `GCAreadLabelIntensities` and the mean over the files,
  then `GCAapplyRenormalization` of the first frame; relay 71): ported. FS-1483 (the spec writer's
  ID): `sscanf("%d %*s %f %f %*f\n")`'s result is not checked, so a field a line does not give
  keeps the line before's value (on the first line a value never set), and a label outside 0 to
  5,307 is written outside the tables. The replica as the spec states it: by default `could not
  read a label, scale and offset from line <n> of <file>` / `label <label> out of range in
  <file>`, status 1; `reproduce` the previous line's values where every missing field had one.
  `program.py`'s `ri` (two files, a comment line) and `ribad` (a later line without its offset):
  identical in `reproduce`.
- **`-X <morph>` and `-L <morph> <registration>`** (a previous morph; recon-all's longitudinal
  stream passes `-l <base's talairach.m3z> identity.nofile`; relay 71): the morph read, its
  validity and status written (`<base>.invalid.mgz`, `<base>.status.mgz`), its nodes' labels and
  classes from the atlas's priors in place of `GCAMinit` (the last of equal priors), the original
  properties, the labels of largest prior again; `-debug_voxel` through the morph's inverse.
  FS-1349 (a): a morph whose grid passes the atlas's prior grid makes FreeSurfer read past the
  priors; a clear error in both modes. `-L` with a linear registration file: its inverse applied to
  every node's position (`GCAMapplyInverseTransform`: `TransformSampleInverseFloat` at the position
  as `float`s). Still not ported: `-L` with a morph as the registration and `-X` with relabelling.
  Checked: `program.py`'s `prev`, `long`, `prevmissing`, `longreg` (`small.lta` as the
  registration), `longregmissing` identical in `reproduce` (the written volumes too).

## Speed at one thread and two more heads (relay 71)

`validation/probes/fs-speed/time_ca_register.sh` with one thread (FreeSurfer's `OMP_NUM_THREADS=1`, the port's
`--n-threads 1`), recon-all's whole call on ds000005-sub-01-classic, both programs alternating in one 12 GiB box,
the replica built from 8f6dc9f5 (tracks C, D, E and the clean room running beside it, load average 17 to 21):

| round | FreeSurfer | larmorx | ratio |
|---|---|---|---|
| 1 | 5,309.0 s | 3,256.2 s | 1.63 |
| 2 | 4,194.6 s | 2,813.8 s | 1.49 |

The two ratios lie within 10 % of each other, so two rounds stand (the orchestrator's rule); the port's slower run
(3,256.2 s) against FreeSurfer's faster one (4,194.6 s): 1.29 times as fast. Every pair wrote the same morph and
label intensities. With relay 70's tables the speed rule holds at 1, 4 and 8 threads.

Replays of the recorded step (the replay tool, the port at 8 threads, 130968e8's build): ds000228-sub-pixar008
and ds005003-sub-RS001 (classic, recorded at one thread) REPRODUCED in `reproduce` (791.7 s and 895.0 s against
5,654.8 s and 6,583.8 s recorded at one thread) and in `fix` (1,188.6 s and 1,414.2 s; with ds000005's of relay
70: three heads). The default mode ran 1.5 and 1.6 times as long as `reproduce` on the same heads, one after the
other with less load beside it: to be measured and profiled (relay 72; the timings so far are `reproduce`'s). R29.4's
FS-1481 count (`LARMORX_MEASURE_FS1481` in the `reproduce` runs): the first step of a search's range never
folded the morph on these two heads (0 lines each).

## The default mode's speed (relay 72)

The default mode (`fix`) ran 1.5 to 1.6 times as long as `reproduce` (relay 71). Both modes on recon-all's whole
call (ds000005-sub-01-classic, 8 threads, one after the other, load average 15 to 21; the program's own call
counters and minutes, `Calls to ... tmin`):

| build | mode | seconds | `gcamJacobianEnergy` minutes | the morph |
|---|---|---|---|---|
| 717668d8 | `fix` | 1,754.9 | 9.56 | `befd2730c82c8296` |
| 717668d8 | `reproduce` | 1,309.1 | 1.47 | the same |
| 731061ff | `fix` | 1,237.5 | 1.56 | the same |

(the morph: `talairach.m3z` decompressed, SHA-256's first 16 digits). The Jacobian energy takes
`log(1 + exp(-exp_k * area / orig_area))` at every node's two areas; with `exp_k` 20 and the ratio near 1 the
argument of `log` lies within about 2^-28 of 1. The default mode's `log` is the correctly rounded one (CORE-MATH's,
`larmorx_core::math::log`), whose fast path bounds its error absolutely: next to 1, where the logarithm is small,
its rounding test fails for nearly every argument and the 128-bit accurate path runs, about 195 ns a call against
glibc's 3 to 4 ns (`reproduce`'s `log_glibc`). The cure is in the library (731061ff): an argument within 1/16 of 1
is answered by the correctly rounded `log1p(x - 1)` (the subtraction is exact there), the same value by definition,
3 to 4 ns. Checked against CORE-MATH's C `cr_log` on 1,610,629,122 arguments and all of `log.wc`
(`validation/probes/coremath-log-near1`). Every output bit is kept: `program.py --cases small` at 4 threads (61
cases: official 61, `reproduce` identical 61, `fix` identical 39 and 22 noted, each note's text as relay 71's),
`check.py` sets `terms`, `label`, `grad`, `fots`, `level` on ds000005's two classic recordings and `small`,
`descent` on the small case: identical in both modes; the morph above identical in the three runs.

The default mode timed against FreeSurfer (`time_ca_register.sh` with `LX_UPSTREAM_DEFECTS=fix`, recon-all's whole
call on ds000005-sub-01-classic, both programs alternating in one 24 GiB box under the timing lock, 731061ff's build;
tracks C, D and E, track E's FreeSurfer runs, the FS-1482 trial during the one-thread rounds and this relay's own
builds and checks beside it, load average 10 to 21):

| threads | FreeSurfer (s) | larmorx, default (s) | medians' ratio |
|---|---|---|---|
| 8 | 2,335.6, 2,239.9, 2,018.5 | 1,309.4, 1,430.3, 1,085.2 | 1.71 |
| 4 | 2,672.2, 2,724.8, 2,472.0 | 1,539.6, 1,567.6, 1,523.6 | 1.74 |
| 1 | 5,530.3, 4,422.9, 4,594.3 | 3,490.8, 3,313.3, 3,231.5 | 1.39 |

At every count the port's slowest run is faster than FreeSurfer's fastest; every pair wrote the same morph and label
intensities. (One thread: the first two rounds' ratios, 1.58 and 1.33, differed by more than 10 %, so a third round
was run.)

## `-gsmooth` (relay 72)

`GCAsmooth` (fs.gca's `gca_smooth.rs`): a fresh atlas (`GCAcopy`: `GCAalloc` with the source's spacings and flags,
its width the node grid's extent, the source's type, sizes, training, direction cosines and parameters, no colour
table); each node's classes from its neighbourhood's trained classes (`gcaBuildNbhdGCAN`: Gaussian weights in node
steps, `sigma / node_spacing` in `float`, the window `1 + 2 ceil(3 s)`; means and covariances weighted by the
weights times the training counts; the neighbour labels the union, their priors weighted and normalised; then each
class's first covariance set to 25; a node without a trained class in its window gets one class of label 0); each
prior point's labels those of its window that the new atlas's node at the point has a class for
(`gcaBuildNbhdGCAP`, `sigma / prior_spacing`), the priors weighted and normalised (the point's training count is
computed and not kept). FreeSurfer's neighbour-label table is a function static; each node sets and clears its own
entries, so per-node sets give the same lists. FS-1350 (new): an atlas flagged `GCA_NO_GCS` (0x10) gets prior points
without room, and a point left without labels is written through a null pointer (FreeSurfer: signal 11, seen on the
small atlas flagged 0x11 with `-gsmooth 0.1`); by default label 0 with prior 1, as every such point, with a notice;
`reproduce` the crash.

`program.py`: `small-gsmooth` (2 mm: the whole small atlas), `small-gsmooth-tiny` (0.1 mm: each point alone),
`small-gsmooth-wide` (8 mm), `nogcs-tiny`, `nogcs-wide`, `renorm2-gsmooth` (two inputs: the covariances' upper
triangle, only the first set to 25): official = `reproduce` in all six, `fix` identical in five (`nogcs-tiny`:
FS-1350). The small atlases have no neighbour lists (`GCA_NO_MRF`); ds000005's recorded inputs with the full atlas
(`--cases heads --args "-gsmooth 2 -nobigventricles -levels 1 -n 1"`, one thread) exercise them: identical in both
modes. The atlas crate's `smoothed_atlas_gives_the_official_outputs` pins the official outputs of `small-gsmooth`
in both modes at 1 and 3 threads.

## `-L` with a morph as the registration; FS-1351 (relay 72)

`GCAMapplyInverseTransform`'s morph case (`main.rs`'s `apply_inverse_morph`): each node's position through the
registration morph's inverse (`GCAMsampleMorph` at the position as `float`s); a node outside the inverse becomes
position-invalid with its current and original positions 0; then the original properties, the metric properties,
the nodes of a non-positive area or original area marked area-invalid (`GCAMmarkNegativeNodesInvalid`), the metric
properties again and the folds removed (`GCAMremoveNegativeNodes` with every parameter 0 and an empty byte volume of
the morph's image size). `program.py`'s `longmorph` (`-l init.m3z init.m3z -levels 1 -n 1`) first differed in one
printed number only, `GCAMRegisterLevel(): init RMS 4.92398` (FreeSurfer) against `4.92408`, with every written file
identical: the first case with position-invalid nodes (the morph's border nodes fall outside its own inverse).

FS-1351 (new): FreeSurfer's smoothness energy as built (`gcamSmoothnessEnergy_new`, `FASTER_gcamSmoothnessEnergy`)
fills its buffer row by row, `(x, y)` with `z` from -1 to `depth` (clamped), the first entry from the node at
`z = 0` in a block of its own; the block's `continue` for a position-invalid node continues the loop over `y`, so the
rest of the row is never filled: every node of a column whose `z = 0` node is position-invalid is left out, as a
centre and as a neighbour (rule A: the intent is to leave out the invalid node alone, as the old version did; the
default does, with a notice; `reproduce` leaves out the column: fs.gca's `Window::rows_with_invalid_first`). The
smoothness term has no such block. Reach: any position-invalid node at `z = 0` — `GCAMinit` marks a node whose
position falls outside the image (a head whose atlas grid passes the image's first plane), a morph read with
all-zero nodes, `-L` with a morph; not on the six recorded heads (recon-all's call with `-levels 1 -n 1` in
`reproduce` on each: no notice; the three replayed so far matched before the change). With it, `longmorph` and `longmorph2` (`-levels 2`, steps taken) give the official outputs in
`reproduce` at 1 and 4 threads (FS-1351's notice); the default differs from the first RMS on.

## Relabelling (relay 72)

`GCAMcomputeLabels` (fs.gca's `gcam_compute_labels`): each node whose position is valid takes its prior point's
most probable label for the input's values at the node's position (the largest `log(prior)` plus the class's
conditional log density, kept in single precision; a label without a class at the point's node skipped, the first
one's `-100000`), with its index, prior, log probability and class (else the closest valid class); a point without
labels gives label 0, index 0, prior 1 (not counted); `label assignment complete, <n> changed (<pct>%)` on standard
error. It runs at `GCAMinit` when `-relabel_avgs` reaches the averages (256 by default), in `GCAMregister`'s first
labelling then, at every level but the last with `-relabel`, and after a previous morph (`-X`) with `-relabel_avgs`.
`program.py`'s `relabelinit` (`-relabel_avgs 256 -levels 2 -n 1`: eight assignments, 242 and 245 labels changed of
640), `relabel` (`-relabel 1 -levels 3 -n 1`) and `prevrelabel` (`-X init.m3z -relabel_avgs 256`): official =
`reproduce` = `fix` at 4 threads.

## The other three heads' replays (relay 72)

The replay tool on the recorded step (recon-all's call, classic, recorded at one thread), the port at 8 threads,
95ae61d8's code (beside FS-1482's trial): ds002422-sub-02, ds004173-sub-603309 and ds005454-sub-16 REPRODUCED in
`reproduce` (875.4, 958.7, 854.1 s against 6,392.4, 6,653.8, 5,603.4 s recorded) and in the default mode (1,058.8,
852.7, 931.2 s). With relays 70 and 71: all six recorded heads reproduced in both modes.

## FS-1482's rule D (relay 72)

The correction FS-1482 would make (the renormalization by structure mapped through the first registration's own
morph, as the code means: the affine's index volumes dropped before `TransformInvert`) measured with track E's
`compare.py trial` as it stood on main 5308b795 (the limits of 2026-12-16: FreeSurfer's average plus `t(0.95, 5) x
sd / sqrt 6`; the smallest Dice per structure of FreeSurfer's band): the replica in `reproduce` with the measuring
setting `LARMORX_MEASURE_FS1482=morph-inverse` (`validation/probes/fs-careg/fs1482_trial.sh`; the setting exists up
to c210eeaa), 8 threads, seven runs per head (the recorded inputs and FreeSurfer's six perturbed ones), each against
FreeSurfer's run on the same inputs; 2026-12-17 16:17 to 2026-12-18 04:04 (`<workspace>/oracles/logs/
relay72-fs1482.log`):

| head | mean displacement (limit) | 95th percentile (limit) | structures below their smallest Dice | verdict |
|---|---|---|---|---|
| ds000005-sub-01 | 0.4357 mm (0.6157) | 1.1365 mm (1.6171) | 0 of 35 | PASS |
| ds000228-sub-pixar008 | 0.4531 mm (0.5502) | 1.5161 mm (1.9976) | 4 of 36 | FAIL |
| ds005003-sub-RS001 | 0.8061 mm (0.7931) | 3.1898 mm (2.4199) | 11 of 36 | FAIL |

The corrected mapping moves the morph and the labels beyond FreeSurfer's own run-to-run spread on two of the three
heads (the replica without it gives FreeSurfer's results exactly), and nothing measured shows it better: rule C,
FreeSurfer's mapping kept in both modes and the measuring setting removed (relay 72).

## `-renorm_map` and `-cross-sequence` (relay 73)

`GCAmapRenormalize` (`utils/gca.cpp` 17323-17667) ported in fs.gca `map_renorm.rs`, with the one
entry of `GCAlabelCovariance` it reads (the diagonal entry of the frame: float products and sums
over the nodes in z, y, x order, times `(float)(1 / wt)`).

- **FS-1352 (a): the label loop has no end.** The loop is `for (l = 0; l <= MAX_CMA_LABELS; l++)`
  and its first statement writes `label_scales[l] = 1` into a `float[MAX_CMA_LABELS]` (5,308
  entries): the last iteration writes one past the array. GCC 8.4 at `-O3` takes the out-of-bounds
  write as impossible and drops the loop's end test: in the unit oracle's `gca.cpp.o` (the code of
  the official program) the loop increments `l` at offset 0x7f2 and jumps back with no comparison;
  its only exit is the `break` after a label above 100 reaches its "AFTER PRIOR" line. On the stack
  `label_scales` is at `rsp + 0xbe20` and `label_modes` right after it (`rsp + 0x11110`), so the
  first stray write lands on `label_modes[0]`; then the loop writes 1.0 every four bytes up the
  stack until it leaves the mapped stack: signal 11. Every recon-all atlas ends at label 85, so
  `-renorm_map` and `-cross-sequence` crash on every recon-all input: observed on the renorm case
  (0.49 s) and on ds000005's recorded inputs with `RB_all_2020-01-02.gca` (`-renorm_map
  -nobigventricles -levels 1 -n 1`: 1,049 s at one thread, the lines of every label printed first,
  then status 139 with standard output cut at stdio's buffer). By default (rule A) the loop ends
  after label `MAX_CMA_LABELS - 1` and the renormalization runs (a notice); `reproduce` crashes after
  the same lines (the port's run: 3.3 s, the same cut output but for the thread-count line).
- **FS-1353 (a): values never computed.** A label above the label that ended the loop keeps a scale
  never written (its first frame) and is applied to the atlas's classes; an inferior lateral
  ventricle without a covariance prints a mode never computed. Here scale 1 and the label's mode
  over the atlas, with a notice (both modes: memory contents).
- **Kept (rule C):** when no peak lies near a label's mode (`HISTOfindCurrentPeak` gives -1), the
  label's scale stays the one from the histogram's highest peak, with no check for an excessive
  scale (the excessive-scale rejection and the second-peak test reset the scale to 1 before their
  `continue`; this path does not). On `mapren2` the left thalamus is scaled by 2.11 and the right
  putamen by 0.46 this way. A sequence of another contrast (`-cross-sequence`'s purpose) may rely
  on it: kept, no switch.
- **Cases:** `careg_probe mapren` writes `mapren.*` (the renorm case's layout with label 251 where
  the left white matter's back part was, so FreeSurfer's loop ends, and the inferior lateral
  ventricles beside the lateral ventricles) and `mapren2.*` (two scales kept from the highest peak,
  a second peak found, an excessive scale rejected, ten order repairs at a node). `program.py`:
  renorm-map and renorm2-map (FreeSurfer's crash; reproduce identical, the default runs on),
  mapren-map, -cross, -map-default, -map-prev (`-X`: the alignment renormalization of the morph),
  -map-align, -map2 and -map2-node (`-debug_node 1 1 1`: the order repair's lines): official =
  reproduce = fix at one thread. The pin test `renorm_map_gives_the_official_outputs` (atlas
  crate) holds mapren2's official outputs in both modes at 1 and 3 threads and the crash.

## `-histo-norm` (relay 73)

`GCAmapRenormalizeWithHistograms` (`utils/gca.cpp` 14929-15144) with the library reader (`lhRead`,
`lhAlloc`, `lhFindMostSimilarAcquisitionType`) ported in fs.gca `histo_norm.rs`.

- **FS-1354 (a): scales never computed.** The function sets scale 1 and offset 0 for the label
  *values* 0 to `nlabels - 1` (35 in FreeSurfer's `average/label_scales.dat`) and the scales of the
  library's labels; every other label's scale and offset are stack memory, written into
  `<base>.label_intensities.txt` and passed to `GCAapplyRenormalization`. The shipped library lists
  `59` where the right thalamus (49) belongs (`... 46 47 59 50 51 ...`), so recon-all's atlas has
  six labels without a scale: 49, 62, 72, 77, 80, 85. FreeSurfer's runs (the renorm case and
  ds000005's recorded inputs, short schedule) show 0.00 and 0.0 for those six and other bytes
  (`-nan`, `-38970280894334500864.0`, ...) for about a hundred labels no atlas has. Default (rule A):
  scale 1, offset 0; `reproduce`: 0 and 0, which gives FreeSurfer's morph on both inputs (byte for
  byte) and every line of the file but those memory lines (`program.py` compares the file without
  them: `histo_defined`).
  *Measured (relay 74):* the memory lines differ from run to run. Three runs of the official program
  on ds000005's recorded inputs (`-nobigventricles -histo-norm -levels 1 -n 1`, one thread, one run at
  a time in its own folder, no oracle cache; `validation/probes/fs-careg/README.md`, "-histo-norm's
  runs") wrote three different `talairach.label_intensities.txt` files: 106 of 5,308 lines differ
  (labels 4406 to 5058, offsets such as `-0.0`, `99464252800106496.0`,
  `3349933446152137443110813696000.0`), while the lines `histo_defined` keeps and the morph are
  identical in all three. So the official run's file is never cached (`program.py`'s policy: FS-1354);
  the oracle cache's entry of 2026-12-20 01:2x that disagreed with a fresh run (101 lines, up to
  9.4e37) was this variation, not only the overlap of two runs in one folder.
- **FS-1355 (c, rule C, kept, no switch):** `lhFindMostSimilarAcquisitionType` prints the first
  subject's similarity but leaves it out of its acquisition type's average (its loop starts at the
  second subject). The averages decide which subjects' fits are used; whether counting the first
  subject would help is unknown and no measurement is planned: FreeSurfer's choice is kept.
- **FS-1356 (a):** a library that ends early or whose lines do not parse (a missing header line,
  fewer labels than `nlabels`, a subject's name of 100 bytes or more, a type outside `[0, ntypes)`,
  a histogram line without a first count, more labels than subjects: `lhAlloc` sizes the label list
  by the subject count) makes FreeSurfer read through null pointers or keep values it never read;
  here a clear error in both modes (rule B).
- **Checked:** the official program on the renorm case and on ds000005's inputs against the port in
  both modes (4 threads): standard output identical but the times, standard error identical, the
  morph identical in `reproduce` on both and in the default on the renorm case (no atlas label
  without a scale); the default on ds000005 differs (init RMS 0.852842 against 0.853798: the six
  labels kept at their means).

## `-cross-sequence-new` (relay 73)

`GCAmapRenormalizeByClass` (`utils/gca.cpp` 17669-17977) ported in fs.gca `map_renorm.rs`: three
class scales (CSF, grey, white) from histograms of the image's voxels whose most probable label
(prior times conditional density, over the voxel's node) belongs to the class, every voxel of the
image mapped through the transform (FreeSurfer recomputes the voxels' labels for each class; so does
the port, the conditional density's messages included); each label up to the largest prior label
mapped to a class scale or a mix; the means' order repaired by moving a swapped pair to their
average plus and minus a quarter of their original difference. FS-1357 (a): a node label above the
largest prior label reads a scale never written (here 1, with a notice; no recon-all atlas has
one). Checked: `program.py` renorm-crossnew, renorm2-crossnew (two inputs), mapren-crossnew:
official = reproduce = fix; the pin test `histo_norm_and_class_renormalization_give_the_official_outputs`.

**With a previous morph (`-X`/`-L`; relays 73 and 74).** `main` (`mri_ca_register.cpp` 1034-1048)
wraps the morph in a `TRANSFORM` of `TransformFileNameType(xform_name)` and passes it to
`GCAmapRenormalizeByClass` without `TransformInvert` (its `-renorm_map` branch just above,
1013-1031, inverts it). For a voxel the function calls `GCAsourceVoxelToNode` (which calls
`GCAsourceVoxelToPrior` and always returns `NO_ERROR`) and then `getGCAP` (`GCAsourceVoxelToPrior`
again): two `TransformSample` calls, each of which fails with `ErrorReturn(ERROR_UNSUPPORTED,
"TransformSample: gcam has not been inverted!")` and leaves the point at 0. `ErrorPrintf` prints
`strerror(errno)` first while `errno` is set (`utils/log.cpp` 127-133): `errno` is ENOENT from the
`stat` of `MRIwriteType` (`mriio.cpp` 1124) on the new `<base>.invalid.mgz` written just before, so
FreeSurfer's standard error holds `error: No such file or directory` / `error: TransformSample: gcam
has not been inverted! ` for every voxel twice per tissue class and frame (393,216 lines on the
mapren case's 32^3 image, one frame). Relay 73's port did one lookup per voxel (half the lines);
relay 74 looks up twice when the transform is a morph (a linear transform's second lookup has no
side effect and is skipped). The port's `mri_write_type` already sets ENOENT on the new file, as
FreeSurfer's `stat`.
- **FS-1358 (c, rule A):** every lookup fails, so every voxel falls on the prior grid's corner, no
  class collects a histogram and nothing is renormalized, while the option asks for it and the same
  program's `-renorm_map` path inverts the morph. Default: the morph inverted on the input's grid
  first (`GCAMinvert`, as that path), with a notice; `reproduce`: FreeSurfer's lines and no
  renormalization. Checked: `program.py` mapren-crossnew-prev (official = reproduce, both standard
  errors whole; the fix noted).

## `-twm` (relay 74)

`main` 546-619 ported in the program (`twm_control_points`), the label term's twm path
(`gcamLabelTermMainLoop`'s `mri_twm`, `utils/gcamorph.cpp` 8799-8803, 8896-8900, 8966-8969) in
fs.gca `gcam_label.rs`; the volume travels in `GcamParms::twm` (`parms.mri_twm`) with the run's
folder for `twm.morphed.mgz`.

- `MRIreadControlPoints` (a control point file or a label), each point's voxel by
  `MRIsurfaceRASToVoxel` (tkregister RAS) or `MRIworldToVoxel` (scanner RAS) of `parms.mri_twm`
  (a byte volume with the input's header), `nint`ed; inside the volume (`MRIindexNotInVolume == 0`
  of integers: fully inside) the voxel counts once (`count` grows only when it was 0), is set to 1,
  and the input's first frame there gets `gc->means[0]` of the white matter class of the point's
  hemisphere (`GCAisLeftHemisphere`: the left and right priors of `getGCAP`'s prior summed as
  `float`s; `GCAfindSourceGC` through `GCAsourceVoxelToNode`), 100 without a class. Both lookups
  go through the `-T` transform **as read** (the block runs before `TransformInvert`, line 639): a
  morph `-T` prints `TransformSample: gcam has not been inverted!` at each.
- The label term: at every call `GCAMmorphToAtlas(mri_twm, gcam, NULL, -1, SAMPLE_NEAREST)` written
  as `twm.morphed.mgz` (relative: the working folder). In the main loop a control point at
  `(nint(x), nint(yi), nint(z))` of the **unmorphed** volume ends the first scan (`min_dist = yk`,
  found), and in the refining scan makes that sample the most likely (`log_p = 0`); a distance found
  at a control point is not limited to `MAX_MLE_DIST`; the label nodes get `GCAM_MANUAL_LABEL`.
  FreeSurfer clears each node's manual bit when its loop reaches the node (line 8810, before the
  skips), so the bit set on the node below (`y + 1`, reached later) is gone at the end and the one
  on the node above stays; the port clears every node first (its candidates found on threads), so
  it sets the bit on the node above only (found by the head probe: with the bit on both, the second
  registration's init RMS differed in its sixth digit).
- **FS-1359 (f):** `ErrorPrintf(ERROR_BADFILE, "!!!!! %d control points rejected for being out of
  bounds !!!!!!\n")` passes no number: `%d` prints a register (observed `1590568592`, `-557332848`,
  `1946527376`, `569550480` in four runs of one call: a pointer's low 32 bits, `0xA390` in its last
  16 bits each time). larmorx prints the number rejected in both modes, with a notice; `program.py`
  masks the number (its `TIMES`, also the cache's volatile patterns).
- **FS-1360 (a):** without `-T`, `transform` is still NULL at line 546 (the identity is allocated at
  634): the first point inside the volume crashes in `GCAsourceVoxelToPrior` (signal 11). Default
  (rule A): the identity; `reproduce`: the crash (139, standard output cut).
- **FS-1361 (a):** a point inside the volume whose prior point falls outside the prior grid:
  `getGCAP` returns NULL and `GCAisLeftHemisphere` reads `gcap->nlabels` (signal 11; the small
  case's corners). Default (rule A): the clamped prior point (as `GCAfindSourceGC`'s node);
  `reproduce`: the crash.
- **FS-1362 (a):** a file that does not read (missing, or a label that does not load): `nctrl` and
  `useRealRAS` are never written (`MRIreadControlPoints` returns before `*count`); FreeSurfer's runs
  print `0 temporal lobe ...` and go on. larmorx reads no point in both modes, with a notice.
- Checked: `program.py` small cases `twm`, `twmout`, `twmreal`, `twmlabel`, `twmbad`, `twmmissing`,
  `twmnot`, `twmcorners` (2 threads): reproduce identical in all 8 (two FreeSurfer crashes); fix
  identical in 3, noted in 5 (FS-01's NUL bytes, FS-1360, FS-1361). ds000005's recorded inputs with
  6,400 control points on a 4 mm grid (`-nobigventricles -levels 1 -n 1`; FreeSurfer at 1 thread,
  the port at 4): standard output, standard error, the morph and `twm.morphed.mgz` identical in
  both modes. The pin test `temporal_white_matter_points_give_the_official_outputs`.

## `-bigventricles` (relay 75)

`main` 1375-1408 ported in the program; `GCAMregisterVentricles` (`utils/gcamorph.cpp` 16814-17279)
with `most_likely_label`, `GCAMcomputeVentricleExpansionGradient`, `grow_ventricles` and
`gcamLabelToMRI` in fs.gca `gcam_ventricles.rs`; `GCAlabelVar` in `histoscale.rs`.

- The morph is inverted once (`TransformInvert`: GCAMinit's index volumes kept, as for
  `-align-after`, FS-1482) and the registration's parameters changed (`l_log_likelihood` 0.05, `tol`
  0.01, no label term, `l_smoothness` 1, `ratio_thresh` 0.25, 16,384 averages, optimal steps, folds
  removed); three calls of `GCAMregisterVentricles`, then the parameters back but `start_t`, and the
  current positions made the original ones ("resetting metric properties"). The image voxels are
  mapped through that one inverse during all three calls (FreeSurfer never recomputes it); the
  atlas's prior points through the morph's current positions (`GCApriorToSourceVoxelFloat`).
- The time step is not set back at the end of a call (`parms->dt` keeps the last step): the next
  call's `orig_dt` is it. `navgs` is set back to its value at the loop's start.
- `GCAlabelVar` sums, for each input `r`, the covariance entries of row `r` from the diagonal on
  (with one input: the variance; with more, off-diagonal covariances too).
- `GCAcomputeLabelPosterior` loads the input's values at the point and never uses them;
  `GCAlabelProbability` passes its `float` point to `GCAsourceVoxelToNode`, which takes `int`s (C's
  truncation). `GCAsourceVoxelToNode` always returns `NO_ERROR`, so `GCAcomputeVoxelLikelihoods`
  computes every voxel's densities at its clamped node. Their `exp` underflows set `errno` to
  `ERANGE` (FreeSurfer's later error messages print it: the small case's `MRIsegmentFill: invalid
  segment #0`).
- `grow_ventricles` writes `v.mgz` into the working folder at its end (twice per call: six times,
  the last one stays). `GCAMcomputeVentricleExpansionGradient` prints its node loop's time on
  standard output (`TIMER_INTERVAL_END`: `<build path>/utils/gcamorph.cpp:16792 interval took <ms>
  msec`; `program.py` masks the number).
- **FS-20 decides the threshold.** The ventricle and caudate histograms (`HISTOinit(h, nbins, 0,
  nbins - 1)`: bin size 1) get each voxel by `HISTOaddSample`, which gives a sample exactly at a bin's
  value no weight (FS-20): on an integer image (every conformed `norm.mgz`) both histograms stay
  empty, `HISTOrobustGaussianFit` gives a mean of 0 and a deviation of 0.1, so FreeSurfer always
  takes "caudate distribution could not be robustly estimated" and a threshold of 0.3, converted to
  0 for `grow_ventricles`: no voxel is ever added (`MRImaxInNbhd(...) < 0`). The ventricle estimate
  is the atlas-based one, eroded once. larmorx's default (FS-20 corrected, rule A) counts the
  samples, fits both distributions and grows the ventricles as the code intends (the mapren case:
  `new thresh at 46.0 (V: 18.0 +- 1.4, C: 66.0 +- 1.0)`); `reproduce` gives FreeSurfer's.
- An atlas with no ventricle voxel found ends with `MRIhistogramLabel`'s negative bin count
  (`HISTOalloc(-19999): could not allocate histogram`, status 254) in both modes, as FreeSurfer
  (the small case).
- Checked: `program.py` small cases `bigvent`, `renorm-bigvent`, `mapren-bigvent`,
  `mapren-bigvent-prev`, `mapren-bigvent-W`, `mapren-bigvent-write-grad` (1 thread): reproduce
  identical in all 6; fix noted (FS-20). The pin test `big_ventricles_give_the_official_outputs`
  (`v.mgz` included).

## `-W`, `-write_grad`, `GCAM_YGRAD` (relay 75)

**The licence file.** `utils/chklc.cpp`'s `chklc()` prints the licence file's contents (and the
"Trying license file" lines) only under `Gdiag_no > 0`; it never tests `Gdiag`'s flags. `-W` and
`-write_grad` set only `Gdiag |= DIAG_WRITE` (and `parms.write_iterations`, `gcam_write_grad`);
`Gdiag_no` comes only from `-V` and `DIAG_NO`, which the probes refuse. The official runs with
`DIAG_WRITE` went through `program.py`'s `licence_guard` anyway (never cached; standard output,
standard error and every written file, compressed ones decompressed, scanned for the licence file's
lines by SHA-256 and as substrings): 25 runs, 0 matches.

- `write_snapshot` (`utils/gcamorph.cpp` 5070-5232) in fs.gca `gcam_snapshot.rs`: the input morphed
  to the atlas (`GCAMmorphToAtlas`, or with `-FROM_ATLAS` the means' field `GCAMmorphFieldFromAtlas`)
  as `<base>_<iter %04d>.mgz` (`.mgh` with `DONT_COMPRESS`; `_intensity` with `GCAM_WRITE_MEAN`) and
  its three TIFF views; at a level's start (`start_t` 0), every `-W` steps, after a `noneg -1`
  registration, and in `-bigventricles`' descent. The label samples of `GCAM_WRITE_SAMPLES` and
  `GCAM_WRITE_LABELS` are not ported yet.
- The targets: `GCAMbuildMostLikelyVolume` (`7308-7400`) into a float volume of the atlas's extent
  with the input's header (`<base>_target` views and `<base>_target.mgz`), after `-TL`'s registration
  start (a clone of the input), at each relabelling level (`GCAMregister_pctLoop_saveBefore`:
  `<base>_target<level>`), and after `-align-after`'s renormalization (`<base>_target1.mgz`).
- `GCAMmorphFieldFromAtlas(GCAM_MEANS)` reads `gcamn->gc->means[0]`: the port's `GCAMwriteMRI` gave
  0 for every node (it had only morphs read from files); with the atlas it now gives the class's
  mean (`gcam_write_mri_gca`).
- The `#GCMRL#` line (printed whenever `Gdiag` is not 0) shows `min_dt`, which the switch to fixed
  steps sets when it was 0: the port now prints that step (it printed 0).
- `-align-after` with `-W`: the log `<base>.log` opened for appending before the renormalization
  (its fits' lines) and used by the next registration, which closes it; each structure's eroded
  volume `<base>_label<l>_eroded.mgz` and its histograms `<base>_label<l>_mri.plt`, `_gca.plt`,
  `_gca_scaled.plt`. The linear branch's `_label<l>.mgz` and `_label<l>_after.mgz` stay with
  `-align` (not ported yet).
- `-write_grad`: `gcamComputeGradient`'s gradients before (`<base>_d[xyz]b_<i>.mgz`) and after
  (`<base>_d[xyz]_<i>.mgz`) the smoothing at its first ten calls, `s.mgz` (the smoothed input) at the
  first; `GCAMcomputeVentricleExpansionGradient`'s (`d[xyz]_<i>.mgz`, no base name) at its first 19.
  `GCAM_YGRAD` / `GCAM_YGRAD_AFTER` with `-W`: `<base>_ygrad_before_<i>.mgz` / `_after_`.
- **FS-1363 (a):** with several inputs, main's target is a float volume of one frame and
  `GCAMbuildMostLikelyVolume` writes each input's mean into its own frame: the second writes past the
  volume (the official run: signal 11, before any file). Default (rule A): the first frame only,
  with a notice; `reproduce`: the crash (139).
- Checked: `program.py` small cases `W`, `W-from-atlas`, `write-grad`, `renorm-W`, `renorm-W-mean`,
  `renorm-W-nocomp`, `renorm-W-ygrad`, `renorm-W-align`, `renorm-W-align-from-atlas`,
  `renorm2-W` (FS-1363), `mapren-bigvent-W`, `mapren-bigvent-write-grad`: reproduce identical in all
  (every written file); fix noted (FS-874 and FS-932 change the snapshots, FS-1363, FS-20). The pin
  test `diagnostic_writes_give_the_official_files` (the 26 files of `-W 1`, one hash).

## `-uncompress` (relay 75)

`gcamRemoveCompressedNodes` (`utils/gcamorph.cpp` 9502-9633) in fs.gca `gcam_uncompress.rs`, at
`GCAMregisterLevel`'s three places (the level's start, after each step, the switch back to optimal
steps). Jacobian-only steps (every other weight 0, no averaging, `exp_k` 5) until no node is
compressed below the ratio, the compressed count stops falling or 150 steps; the parameters set back
at the end. Checked: `program.py` `uncompress`, `uncompress-r` (`-rthresh 0.95`),
`renorm-uncompress`, `renorm-uncompress-W` (`-rthresh 0.9`): reproduce identical (the loop's 260 to
1,769 step lines); fix identical but where `-W`'s snapshots carry FS-874/FS-932.

Still not ported in `mri_ca_register` (each ends with "is not ported yet"): `-align` and
`-secondpassrenorm` (the linear renormalization: each structure aligned, `<base>_array.lta`,
`GCAseqRenormalizeWithAlignment`), an atlas with gradient inputs, the label samples of
`GCAM_WRITE_SAMPLES`/`GCAM_WRITE_LABELS`, and the `DIAG_VERBOSE` files (`test.m3z`,
`gcamWriteDiagnostics`, `bin_smooth.mgz`: they need the `DIAG` variable, which the licence rule keeps
out of every official run). `l_dtrans`, `l_binary`, `l_area_smoothness`, `constrain_jacobian` and
`GCAMregrid` have no option in `mri_ca_register`.

## Speed of `-bigventricles` (relay 75, a first look)

`validation/probes/fs-careg/time_bigvent.sh` (the mapren case, `-bigventricles -levels 1 -n 1`, FreeSurfer and the
port alternating, 3 rounds each, boxed; other agents' runs on the machine, load 7 to 15): 1 thread FreeSurfer 0.87 to
0.88 s, the port 0.73 to 0.74 s; 4 threads FreeSurfer 0.48 to 0.51 s, the port 1.13 to 1.16 s; 8 threads FreeSurfer
0.53 to 0.54 s, the port 1.48 to 1.49 s. On this 16^3 grid the port's threads cost more than they save (each
parallel step starts its threads; the ventricles' descent makes thousands of such steps): not yet at FreeSurfer's speed
above one thread. ds000005's recorded inputs (`-bigventricles -levels 1 -n 1`): FreeSurfer at one thread spends about
50 minutes per ventricle registration (three per run).

## Speed of `-bigventricles` (relay 76)

Where the time went (the mapren case, 32^3 voxels on a 16^3 grid, `-bigventricles -levels 1 -n 1`):

- **Thread starts.** Every parallel step of the port started its own threads (`std::thread::scope`): `strace -f -c`
  counted 25,048 thread starts in one run at 4 threads (the ventricles' descent makes about 820 time-step trials, each
  with its metric properties, energies and gradient smoothing; the smoothing alone 9 parallel steps). FreeSurfer's
  OpenMP keeps one team of threads. Now (fs.core `team`, larmorx-core's kept pool of each thread count): 28 thread
  starts per run, for fs.gca's parallel steps, fs.io's NaN scan and fs.filter's Gaussian rows.
- **Narrow grids.** The energy and term loops cut the grid's `x` columns into chunks of 16: a 16-column grid was one
  chunk, one thread. The chunks are now `width / threads` columns wide below 16 (the values never depend on the
  chunks: each node is computed from the unchanged morph and the results are applied in `x` order).
- **Tiny parallel steps.** The node loops of a few operations per node (the gradient's apply and undo) and the metric
  properties now take at least 8,192 nodes per thread: on 4,096 nodes the pool's hand-over cost more than the loop.
- **The growth's neighbourhood maximum.** `grow_ventricles` asks `MRImaxInNbhd` (windows of 7^3 and 9^3) at every
  border voxel of every pass; through the library's per-voxel reader it took 0.115 s of a 0.79 s run at one thread
  (FreeSurfer's whole growth: about 14 ms per call). The port now reads the input's buffer straight, through the
  volume's own index tables (the library call answers where the window leaves the tables or the maximum leaves
  `int`'s range). Still slow there and left as they are (track C's fs.volume, used by many programs):
  `MRIsubtract` (about 1 ms per 32^3 pass, 30 ns per voxel) and `VLSTcreate` (0.5 ms per pass): 0.07 s of the run.

The same bits at every count: program.py's 117 small cases at 3, 4 and 8 threads, reproduce identical in all 117 (fix
identical 67, noted 50, as before); the morphs of 1 and 4 threads identical.

`time_bigvent.sh`, 5 rounds per count, both sides alternating in one boxed loop (other agents' runs on the machine,
load 11 to 15: track C's and D's probes and the orchestrator's verification), medians: 1 thread FreeSurfer 0.911 s,
the port 0.667 s; 4 threads 0.633 s and 0.506 s; 8 threads 0.572 s and 0.513 s. The port is now faster at every count
(before: 0.73, 1.13 and 1.48 s).

The head (`validation/probes/fs-speed/time_ca_register.sh` with `VENTRICLES=-bigventricles`: ds000005's recorded
call, recon-all's `-nobigventricles` replaced by `-bigventricles`, with `-levels 1 -n 1` and `-align-after`, the
port at relay 76's efc10ae1, `reproduce`; one round per count, FreeSurfer then the port, under the timing lock;
the three ventricle registrations are most of the run, and their length does not depend on `-levels`/`-n`):
8 threads FreeSurfer 1,813 s, the port 1,210 s; 4 threads 1,790 s and 1,141 s; 1 thread 3,544 s and 2,420 s. The
morph and the label intensities identical at every count. Other runs on the machine meanwhile: tracks C's and D's
probes and replays, this relay's ds000005 `mlvs` probe (one thread, during the 8-thread pair), load 5 to 25. FreeSurfer
gains nothing from 8 threads over 4 on this call (its ventricle steps are mostly serial); neither does the port.

## `-align`: the linear branch, `-secondpassrenorm`, `-read_lta`, the reinitialisation (relay 77)

`-align` (and `-align-cross-sequence`) renormalizes the atlas by structure alignment before the registration, through
the linear transform (`GCAcomputeRenormalizationWithAlignment`'s branch for a transform that is not a morph,
`utils/gca.cpp` 15228-15418), then reinitialises the morph with the structures' transforms (`GCAMreinitWithLTA`,
`utils/gcamorph.cpp` 11995). Ported in relay 77 (fs.gca `renorm_align.rs`, `renorm_linear.rs`, `gcam_reinit.rs`; the
atlas crate's `renormalize_by_alignment`):

- **The structure volumes are reused.** FreeSurfer clones the image into the same two volumes (`mri_seg`,
  `mri_labels`) for every structure (`MRIclone` into an existing volume copies only the header), and
  `GCAbuildMostLikelyVolumeForStructure` leaves a voxel whose prior point has no labels, or whose node has no class of
  its label, as it was: such voxels keep an earlier structure's value. The port keeps both volumes from structure to
  structure (`LinearState`).
- **The determinant carries over.** A structure whose transform comes from the caller's array (`-read_lta`) does not
  compute a determinant; the fit's flag (2: its transform goes into the array and initialises the morph) uses the
  determinant of the last structure aligned before it (-1 before any). An array written by `LTAwrite` holds no labels
  (`LTAreadEx` reads none), so no structure is found in it: every structure is aligned again; only the
  reinitialisation reads the array (its transforms apply to the nodes of label 0).
- **The cerebral cortex takes the white matter's transform only with an array.** Its transform is the white matter's of
  its side when that one was fitted and stored; transforms are stored only when the caller gives an array, so the first
  call of `-secondpassrenorm` (without one) moves the cortex by the voxel transform (the identity here).
- **`GCAMreinitWithLTA`'s numbers are `float`s.** Its RMS values, their change in percent, the step (`min_dt`) and
  `orig_dt` are `float` variables: the step is rounded to `float` before it is taken (7,798.784180 against the
  double's 7,798.784000 on the small case), and `parms->dt` is set back to the `float` of its value at the end, so the
  following registration starts from that (55.488001 against 55.488000 at its first step). The port keeps the same
  `float`s. The average of the array's transforms it computes is never used (its product is overwritten).
- **A structure on the volume's last column, row or slice: memory contents (FS-53).** Farid's step takes the source's
  central differences at every sample with `MRIgetVoxVal`, which checks only negative indices: at the last slice it
  reads past the volume's buffer. On the small renormalization case through `renorm.lta` (the atlas fills the 32^3
  volume) three official runs of the same command gave three different first determinants for the left pallidum
  (0.850, 0.849, 0.837). The port notes FS-53 there (`reproduce`: 0 for memory it cannot know; by default the volume's
  outside value). The probe's cases therefore use `renorm_out.lta` (the transform grown by 1.3: the structures keep 3
  voxels from every face); `renorm-lin-edge` and `renorm-lin-in` stay as `MEMORY_CASES` (counted, never compared). A
  head's structures never reach its faces.
- **FS-1418** (new): a structure's transform from `-read_lta`'s array that cannot be inverted gives no moved volume,
  which FreeSurfer then uses (a crash). Corrected: a clear stop (status 1); `reproduce`: status 139.

Not ported (status 1, "is not ported yet"): `DIAG_VERBOSE`'s checks after the renormalization (`gcam.lta`,
`s.mgz`, `a.mgz`, `sa.mgz`; FreeSurfer crashes when `gcam.lta` is missing), `-align` with `-W` or `-write_grad` and
`-bigventricles` (the renormalization's log kept open through the ventricles' registration), and in the
reinitialisation the binary term, an array of no transforms and an array whose labels no node has.

program.py (4 threads, both modes): 18 `-align` cases on the renormalization case, the 16 comparable ones identical in
`reproduce`
(`lin`, `-secondpassrenorm`, `-align-after -align` (the sequential renormalization with the scales), `-write_gca`,
`EXIT_AFTER_INT`, `FS_USE_HISTO_COMBOS`, `-W`, `-write_grad`, `-read_lta` with and without the file, the
reinitialisation alone, with `-W`, `-secondpassrenorm`, `-uncompress`, `-read_lta` and a longer schedule); `fix`
identical where no defect is noted (FS-874 with `-W`, FS-01 for the missing array's message); the 2 memory cases
counted apart. The whole small suite (135 cases at 4 threads): `reproduce` 133 identical and 2 memory, `fix` 80
identical and 53 different with a notice.
`tests/mri_ca_register_official.rs`'s `align_gives_the_official_outputs` pins the official outputs (the morph, the
array, the label intensities, both streams).

## Speed of `-align` (relay 77)

The first port of the structure step checked FreeSurfer's `MRIareNonzeroInNbhd` voxel by voxel in each border pass, as
FreeSurfer does: a window of up to 11^3 voxels for each of the 16.7 million voxels of a head, per structure. The port
took about 28 minutes at 4 threads on ds000005's call against FreeSurfer's 11 minutes at one thread. The port now
answers the window test for every voxel at once (three passes of a sliding count along the axes, over the window
clipped to the volume as FreeSurfer's index tables clamp it: the same answers), and skips the structure volume's
`MRIsegment`, whose result FreeSurfer never reads (kept where it could end the program: an axis above 32,768 voxels).
The structure volumes and their labels stay identical (the probe's `mlvs` set, both modes).

Phases of the port at one thread (a scratch build with timers, ds000005): the 27 structures about 143 s (about 5 s
each: the structure volume 2.8 s, Farid's alignment and the erosions 1.2 s, the moved volume 0.8 s, the histogram 0.25
s), the reinitialisation 27 s, the short registration about 30 s. The structure volume, built 29 times, is the next
place to gain (each voxel's most likely class computed once per call; FreeSurfer computes it in every build).

`validation/probes/fs-speed/time_ca_register.sh` with `ALIGN=-align` (ds000005's recorded call with `-align` in place
of `-align-after`, `-levels 1 -n 1`; the port at e6c6faac, `reproduce`; one round per count, FreeSurfer then the port,
under the timing lock; other agents' builds and probes on the machine, load 13 to 32): 8 threads FreeSurfer 484.7 s,
the port 169.0 s; 4 threads 445.4 s and 166.1 s; 1 thread 483.4 s and 191.7 s. The morph and the label intensities
identical at every count. Neither side gains much from threads on this call: FreeSurfer's renormalization by
alignment and the reinitialisation's linear steps run on one thread (so do the port's).

`validation/probes/fs-careg/time_align.sh` (the renormalization case through `renorm_out.lta`, 5 rounds per count,
alternating; load 19 to 70): medians FreeSurfer / the port 1 thread 1.20 / 0.62 s, 4 threads 1.15 / 0.66 s, 8 threads
1.26 / 0.79 s. The port is faster at every count on both.

## Atlases with gradient inputs, `-align -W -bigventricles`, the snapshots' label samples (relay 78)

- **An atlas with gradient inputs never gets them (FS-1419).** An atlas whose header flags ask for image gradients
  (`GCA_XGRAD` 0x2, `GCA_YGRAD` 0x4, `GCA_ZGRAD` 0x8; `mri_ca_train -xgrad` and friends make them) expects, beside each
  input, its x, y and z Sobel derivatives of the input smoothed by a Gaussian of sigma 1. `mri_ca_register`'s main
  (650-700) computes them (`MRIgaussian1d(1, 30)`, `MRIconvolveGaussian`, `MRISeqchangeType` to float, `MRIxSobel`,
  ...) and copies each into frame `ninputs * k + i` of the input with `MRIcopyFrame`, but the input volume holds only
  its own frames (`mri_ca_train` allocates them, `mri_ca_register` does not): every copy fails with `error:
  MRIcopyFrame: dst frame #<n> out of range (nframes=<n>)` and the rest of the program reads the atlas's
  `ninputs` frames from a volume of fewer, past its buffer (`MRIgetVoxVal` with `f * vox_per_vol`). Observed on the
  two-input renormalization atlas flagged 0x3 with one input (`rl78/p-grad`): status 0, four runs the same morph, and
  not the morph of an explicit zero second input (init RMS 1.868 against 5.455): memory contents (the bytes after the
  float copy's buffer). The port: `reproduce` prints the messages and reads zeros there (the input given zero frames
  after the copies; `program.py` counts the four `grad-*` cases as memory); by default the input gets the frames
  first, as `mri_ca_train` builds them, and the gradients are stored. Checked against the official program on
  equivalent inputs (`program.py`'s `grad_reference`: the unflagged atlas given the input as float voxels and the
  port's derivative, `careg_probe gradin`, as a second input): the x, y and z morphs identical byte for byte. An atlas
  asking for more inputs than given: `must specify 2 inputs, not 1` (`grad-xy`, identical).
- **Several inputs (FS-1421).** `MRIxSobel(mri_smooth, NULL, i)` filters the source's frame 0 and writes frame `i` of
  a fresh one-frame volume (FS-555 for `i > 0`), and the copy takes frame 0 (zeros): every input's gradient is the
  first input's or nothing. By default each input's own frame is filtered (no official comparison: FreeSurfer's
  writes past the volume are memory corruption).
- **`-align` with `-W` or `-write_grad` and `-bigventricles` (FS-1420).** `-align` opens `<base>.log` with `DIAG_WRITE`
  and keeps it in `parms.log_fp`; main saves the parameters (`memmove(&old_parms, &parms)`) before the ventricles'
  three registrations; the first writes into that log and closes it (`fclose`, `log_fp = NULL`), the next two open
  their own (append); main then copies the saved parameters back, so `parms.log_fp` is the closed `FILE`, and
  `GCAMregister` writes through it and closes it again at its end. The outcome depends on the heap: on
  `mapren_mid.lta` (the transform 1.1 about the middle) two runs finished with status 0 and the registration's lines
  in the log (113 lines), one finished with status 0 and them lost, others aborted (`free(): double free detected in
  tcache 2`, status 134; a gdb backtrace at the abort: `fclose` called from main's `GCAMregister` call; under gdb
  without address randomisation the same run exits 0), one crashed (status 139); with the transform 1.15 or 1.2 they
  abort or crash; with `TZ=UTC` instead of the probe's `TZ=UTC0` the four calls aborted. The port: the first
  ventricles' registration writes into `-align`'s log and closes it (`gcam_register_ventricles`'s new `log_fp`,
  `GCAMregister`'s now a boxed writer); `reproduce` drops the following registration's lines (a sink) and goes on,
  by default they are appended to `<base>.log`; `program.py` counts the calls where FreeSurfer aborted or crashed as
  memory (`MEMORY_IF_CRASH`). Without `-W`, `-align -bigventricles` on `mapren_mid.lta` is identical in `reproduce`.
- **`-align` on `mapren.lta`: the left pallidum reads past the volume (FS-53).** Its structure volume reaches the last
  slice: Farid's central differences read `(0, 14, 32)` of a 32-slice volume (the port notes FS-53); three official
  runs gave its determinant as 0.921, 0.924 and 0.920 (the port 0.915; `fs-farid --pair` on the official structure
  volume: three runs, three results). The probe's `-align -bigventricles` cases use `mapren_mid.lta`.
- **glibc's zone lookup leaves `errno` at ENOENT.** With `TZ=UTC0` (the probe's environment) the first local time
  (`LTAwrite`'s `# created by ... on <date>`) opens `/usr/share/zoneinfo/UTC0`, fails, and parses the string instead:
  `errno` stays ENOENT, and the ventricles' first error message after `-align` prints `error: No such file or
  directory` before its own. The port does not model glibc's zone lookup (its date has no `Globals`); the probe gives
  that case `TZ=UTC` (a zone file that exists). A real gap for a user whose `TZ` names no zone file: next relays.
- **The snapshots' label samples (FS-1422).** With `GCAM_WRITE_SAMPLES` or `GCAM_WRITE_LABELS` each snapshot writes
  `<base>_fsamples_<iter>.mgz` (a clone of the input holding each valid node's label at its rounded position) and
  `<base>_labels_<iter>.mgz` (the nodes that ignore the likelihood, a 3 x 3 x 3 cube each, `mriFillRegion`). The
  labels are stored with `MRIvox`, a byte at byte `x` of row `(y, z)`: with an input whose voxels are not bytes the
  label lands inside another voxel's value. Ported (`gcam_snapshot.rs`'s `write_label_samples`): the uchar and float
  cases identical in `reproduce` (`W-samples`, `W-samples-float`); by default the label is the voxel's value.
- **A previous morph whose name is not a morph's (FS-1423).** `GCAMread` reads a morph by its contents (`.m3z`, or a
  warp field in an MGH or NIfTI volume), but `-renorm_map`, `-cross-sequence-new` and `-align` with `-X`/`-L` give the
  transform the type of the file's name (`TransformFileNameType`: `.m3z`, `.m3d`, `.mgz`, `.nii`, `.nii.gz` a morph,
  `.mgh` and any other extension `REGISTER_DAT`). A warp field named `prev.mgh` (the case's own short registration
  written as `prev.mgz` and decompressed; the port's file is the official program's byte for byte): `-renorm_map`
  and `-align` invert it as a linear transform (`LTAfillInverse` reading the morph's memory as an LTA) and crash
  (status 139, two runs of two each); `-cross-sequence-new` stops at the first voxel (`GCAsourceVoxelToPrior: needs
  vox-to-vox transform`, status 252). The port: `reproduce` the same (identical: `mapren-map-warp`,
  `mapren-crossnew-warp`, `mapren-align-warp`); by default the morph is used as such, and the outputs are the
  official program's with the same warp named `prev.mgz` (`program.py`'s `warp_reference`: every file written, 3 of 3
  identical).
- **`MatrixPrint(stdout, ...)` ends with `fflush(stdout)`.** The port's helpers that print a matrix into a buffer and
  then onto standard output flushed before writing it: a crash after the warp reader's matrices kept 694 bytes of
  standard output against FreeSurfer's 854. Fixed in fs.gca (the warp reader, the morph writer, the LTA and
  autoencoder prints) and fs.io (`reorder`); `mri_coreg`'s helper (track C) has the same order.
- **Counts (relay 78, the final code of 586088a8):** `program.py --cases small` at 4 threads, 150 cases (135 + 15
  new): `reproduce` 142 identical and 8 counted as memory (FS-53 twice, FS-1419 four times, the FS-1420 calls where
  FreeSurfer aborted), `fix` 80 identical and 62 different with a notice; the gradient reference 3 of 3 and the warp
  reference 3 of 3 identical. The 15 new cases at one thread: 9 identical, 6 memory, both references identical. The
  new cases identical in `reproduce`: `grad-xy`, `renorm-lin-bigvent-W` (status 254, `HISTOalloc(-19999)` in the
  ventricles' first call), `W-samples`, `W-samples-float`, `mapren-align-bigvent`, `mapren-map-warp`,
  `mapren-crossnew-warp`, `mapren-align-warp`, and an FS-1420 call when FreeSurfer's run ended with status 0.

## The terms an option weighs (relay 84)

`-dist <w>`, `-area <w>`, `-map <w>` and `-likelihood <w>` were parsed and then ended with "the ... term is not ported yet"; now
translated (fs.gca's `gcam_option_terms.rs`): every option of `mri_ca_register` is ported. What is left out are
files that only the diagnostic flags write (`DIAG_VERBOSE`), and the terms no option weighs.

- `gcamMapTerm`'s loop is parallel only where `ROMP_level` is `experimental`: one thread in the official build's default. Its
  matrices belong to the thread that calls it (`tid` is read before the loop and `firstprivate`), so in the experimental mode all
  threads would share them.
- `gcamMapTerm` and `gcamMapEnergy` sum the input's density under every class of the node's atlas position; the class's prior is printed
  for the debugged node and used nowhere, though a maximum a posteriori term would weigh with it. Kept (rule C: the option's weight is 0
  unless a user gives one; read from the source, its effect not measured).
- `gcamLikelihoodTerm` keeps one cube of voxels for all nodes: `MRIextractInto` leaves the part of a cube before the
  volume's first voxel as it was, so a node at the volume's edge sees the cube before it there (already blurred). Kept in both modes
  (rule C: only nodes within four `sigma` of the edge, outside the head).
- With several inputs `-likelihood` ends with `vector-based likelihood not written yet` (status 253), FreeSurfer's own.
- `-likelihood`'s energy is `gcamLogLikelihoodEnergy` times the larger of `l_likelihood` and `l_log_likelihood`: the step search
  measures another function than the gradient descends. Kept (rule C).

`program.py`: `dist`, `area`, `map`, `likelihood`, `likelihood-only`, `terms`, `terms-node`, `terms-W`, `terms-blur`,
`renorm2-term-map`, `renorm2-term-likelihood`: 11 cases at 1 and 4 threads, `reproduce` identical; `fix` identical but where a defect
of another option is noted. `tests/mri_ca_register_official.rs` pins the official outputs of `terms-node`.
