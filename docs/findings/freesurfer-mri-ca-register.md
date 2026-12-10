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
- One input only in the port for now: `GCAmahDist` of several inputs keeps its vectors and matrices
  in function statics that the log-likelihood energy's threads share (a race in FreeSurfer;
  recon-all runs one input).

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
