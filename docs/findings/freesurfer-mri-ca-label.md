# FreeSurfer 8.2.0's `mri_ca_label`: findings of the replica

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source). Track A, relays 79 and 80
(2026-12-22). The program's behaviour for the clean room goes to its spec; this file keeps what the source shows and how
the replica (`crates-freesurfer/larmorx-freesurfer-atlas/src/mri_ca_label/`, fs.gca's `gcalabel.rs`, `gibbs.rs`,
`flat.rs`, `label_topology.rs`, `mean_filter.rs`) follows it. The probe: `validation/probes/fs-calabel/`.

## The steps of recon-all's call

`-relabel_unlikely 9 .3 -prior 0.5 -align norm.mgz transforms/talairach.m3z RB_all_2020-01-02.gca
aseg.auto_noCCseg.mgz`: the class means smoothed twice over the node grid (`GCAmeanFilterConditionalDensities`), the
covariances regularized by half, singular ones fixed; `GCAlabel` (each voxel's most likely label without neighbours);
two renormalizations by structure alignment through the morph (as `mri_ca_register -align-after`'s, fs.gca's
`renorm_align.rs`), the means regularized by half, `GCAlabel` again; `GCArelabelUnlikely` with half window 4;
`GCAmarkImpossible` and `fix_putamen`; `preprocess` (`GCArelabel_cortical_gray_and_white`, `edit_hippocampus`,
`edit_amygdala`); `GCAreclassifyUsingGibbsPriors`; `GCArelabelUnlikely` with half windows 4, 3, 2, 1;
`GCAconstrainLabelTopology`.

- `GCAmarkImpossible`'s volume is used by `fix_putamen` only, which returns at once (its threshold is -0.1), and
  written only with `DIAG_WRITE`: the replica does not compute it.
- `gca.cpp` has its own `PRIOR_FACTOR` (0.1), used by `gcaReclassifyVoxel`; `mri_ca_label`'s `-prior` sets the
  program's (1.0 without it), used by the Gibbs passes. The windows of `GCArelabelUnlikely` use 1.
- `logf` of a prior, `log` of a covariance's determinant (GCC's C++ overloads: read from the object code).
- The OpenMP pragmas of these loops are commented out: the program runs on one thread but for the renormalization's
  helpers.
- `anneal` is set by no option: `GCAanneal` (whose probabilities overwrite the labels it is given and are then freed) is
  never run, and is not ported.
- `edit_hippocampus`'s last rule (cortex beside a run of 8 hippocampal voxels) works on the left only: on the right it
  looks for the run from the hippocampal voxel through the cortical one (`x + i`, the cortex at `x + 1`), which can
  never hold. Its second rule looks 2 voxels down for white matter on the left and 3 on the right. Kept as they are
  (rule C: no measurement yet of what the missing right side costs).

## Defects

- **FS-1424** (`GCAmeanFilterConditionalDensities`, rule A). Where the priors of a label around a node add up to less
  than `FLT_EPSILON` no mean is written, and the second loop then gives the class what the volume of means holds at the
  node: the last label smoothed there, or 0. The default keeps the class's own mean. Not met on the recorded heads'
  atlas (no notice on any of them).
- **FS-1425** (`-align` with an atlas without neighbour statistics, rule A). `GCAmarkImpossible` calls
  `GCAisPossible` with `use_mrf` 1, which reads `gc->nlabels[i]` of a class whose lists were never allocated: a crash
  (signal 11) after the second labelling, for a result nothing uses. The default goes on; `reproduce` ends with 139.

The options' (relay 80; none is on recon-all's call):

- **FS-1426** (`-wm`, `-fwm`; rule A). `insert_wm_segmentation` reads the segmentation and writes its marks through `MRIvox`, a
  byte pointer, whatever the type: of an integer or float volume it reads byte `x` of the row, a part of voxel `x / size`.
  The default reads the values; `reproduce` the bytes (the marks of `-fwm` then lie in voxels `x / size`).
- **FS-1427** (`-fcd`, rule A). `out_label = Left_WM_hypointensities ? Left_non.. : Right_non..` tests a constant (78): always the left
  label. The default gives each its own side; a label without a side (77, 80) becomes 80.
- **FS-1428** (`-fcd`, rule A). `gm_gc` and `wm_gc` are both looked up as `Left_Cerebral_Cortex`: where the node has it the two distances
  are equal and `1.3 gm < wm` never holds. The default looks up the voxel's own side's cortex and white matter.
  `thresh` is assigned (1.3) only beside a hypointensity; elsewhere it is never written, and GCC compiles the
  comparison with 1.3 for every voxel (read from the object code): kept (rule C).
- **FS-1429** (`-insert-from-seg`; memory). A segmentation smaller than the labels is read outside: an error in both modes.
- **FS-1430** (`-write_probs`, rule A). `gcaGibbsLogPosterior` reads the neighbour lists of an atlas without them (`GCA_NO_MRF`): a crash after the
  labels are written. The default takes each neighbour as never seen, as `GCAvoxelGibbsLogPosterior` does.
- **FS-1431**, **FS-1432** (`-e`, rule A). `GCAexpandCortex` reuses `label` for the neighbours it looks at, so an unknown voxel, or one whose
  node lacks a class, is compared with a neighbour's label's class; and `left` stays -1 where no neighbour is cortex or
  white matter, which counts as true: the left side's labels appear anywhere the atlas has them (91,316 changes counted
  over the passes on ds000005's labels, with both defects).
- **FS-1433** (`-tl` after `-renormalize_iter`). `GCArenormalizeFromAtlas` uses `node_width` for the three axes.
- **FS-1434** (`-sa-insert-wm-bet-putctx x`; memory). `int topo;` is read when `sscanf` finds no number: an error in both modes.
- **FS-1435** (`-wmsa`, rule A). `GCAcomputeLabelMeansAndCovariances(gca, caudate_label, &m_cov_wm, ..)` overwrites the white matter's
  covariance (and leaks it). **FS-1436**: `gcap->nlabels` of a voxel outside the prior grid.
- **FS-1437** (`-insert-wm-bet-putctx`, rule A). `MRIcopyHeader(seg, out)` with `out == seg` frees `ct` before `CTABdeepCopy(ct)`: `CTABdeepCopy: ct was
  NULL` on standard error, and the output has no colour table.
- **FS-1438**, **FS-1439** (`-sa-aqueduct`; memory). `v3crs[-1]` or `aqcrs[-1]` when a list is empty; `entries[540]` of a shorter table.
- **FS-1440** (`-tl`, rule A). `gcas` is a `calloc` of `GCA_SAMPLE`, whose `means` and `covars` are pointers nobody allocates: the first sample writes
  through a null pointer, so `-tl` never works in FreeSurfer 8.2.0. The default does the step. Checked against FreeSurfer's
  own function with that memory allocated (`validation/probes/fs-calabel/fscalabel_tl.cpp`: `calloc` of that size
  gives the arrays too): the same labels on two synthetic images and on ds000005's recorded head. **FS-1800** (memory): `added[x][z]` and `yimax + 1` outside the volume.
- **FS-1801**, **FS-1802**: `-debug_voxel`'s report and `USE_PARTIAL_VOLUME_STUFF` read what the atlas does not have; the second returns
  `VERY_UNLIKELY` (1e-10) where a log posterior is expected, so the pair without a class wins.
- **FS-1803** (`-r` with another size; memory): an error in both modes.
- **FS-1804** (`-bigventricles -align`, a linear transform; memory). `powell_minimize` puts the intensities' scale in `p[13]`, but without a scale to
  search for it gives `OpenPowell` 12 parameters, and `fs_cost_function::f` calls the cost with a stack array of 13 floats
  (indices 0 to 12): `compute_powell_sse` reads the place after it. In the official program it holds 0 (observed: with 0 the
  port's standard output, labels and four volumes are FreeSurfer's; with 1 they differ from Powell's first line on).
  The default uses 1.

Found by the spec writer, corrected in relay 87 (rule A, noted; `reproduce` as FreeSurfer in `validation/probes/fs-calabel/program.py`'s cases
`gsmooth`, `mri`, `wmsa-probs`, `pin-images`):

- **FS-2190**: `GCAsmooth` makes each prior point's labels and priors but does not copy the training count it has just computed
  (`GCAalloc`'s 0 stays), so `getPrior` gives a label the point does not list 1e-10 in place of `0.1 / count`. `mri_ca_register -gsmooth` too.
  On the probe's small atlas no label changes by it.
- **FS-2191**: `GCAsampleToVolWMSAprob` walks the node's classes and keeps the last hypointensity's prior. The default is the sum over 77, 78 and 79
  (in `double`, stored as `float`): 31,116 of 32,768 voxels of an atlas whose nodes have two of them, by up to 0.7.
- **FS-2192**: `GCAbuildMostLikelyVolume` is given the input itself and passes over a voxel without labels, or whose likeliest label has no class
  at its node: the input's value stays in the atlas's image. The default writes 0 (1,024 of 8,640 voxels of the small case).

Found by the spec writer, corrected in relay 88 (cases `bigventricles-two`, `fcd-two`, `fcd-three`: atlases of two and three inputs whose
covariances are below 0; `reproduce` as FreeSurfer's program):

- **FS-2198**: `GCAlabelVar` adds up `gc->covars[v]` for `r` and every `c` from `r` on into `vars[r]`: the variance and the row's covariances. Its callers
  take the root of `vars[0]`: `MRIexpandVentricles` (`-bigventricles`; with one input there is one entry and nothing is wrong) and, in
  `mri_ca_register -bigventricles`, the ventricles' and the caudates' deviations of the first estimate. With covariances of -15 and variances of 20 to 24
  FreeSurfer grows 27 voxels, the variance alone 1. With a sum below 0 the deviation is no number and no voxel is ever nearer.
- **FS-2199**: `gcaCheckForFCDs` gives `GCAlabelMean` tables of two numbers, which writes one for each input. The first input's means are right all the
  same; the third's goes into memory of the function's own: status 0 and the port's labels on the made head.

Kept as they are (rule C): `MRIaqueductSeg`'s mean of the brain stem is 0 (the line that adds it up is commented out: `t1bmn = 0`),
so its last step takes voxels below a tenth of the aqueduct's mean only, and its `nnotbs=` prints the ventricle's count; `-expand`'s,
`-bigventricles`' and `ventfix`'s messages (`adding <n> ventricular labels` is the last growth's count; `#@#` lines about
voxel (139, 153, 73), left in the source, are printed on every head that reaches it); `GCAexpandLabelIntoWM` makes one pass.

`DIAG_WRITE` (`-debug`) is ported from the source only: no official run sets a diagnostic flag (the licence file would be
printed). `-debug` sets `DIAG_WRITE | DIAG_VERBOSE_ON`, and `DIAG_VERBOSE_ON` is a test of the level already set (0).

## The default's labels on the six heads

Voxels whose label the default (`fix`) changes from FreeSurfer's on recon-all's recorded call: ds000005 0, ds000228 0, ds002422 0,
ds004173 0, ds005003 0, ds005454 0. The default differs in the last bits of a summed posterior (correctly rounded
logarithms against glibc's): no decision on these heads lies that close.

## Speed

FreeSurfer's steps on ds000005 at one thread (fscalabel, other agents beside it, load about 40 on 32 threads): the
renormalization 544 s, the five `GCArelabelUnlikely` calls 475, 439, 178, 89 and 48 s, the Gibbs passes 180 s, the
smoothed means 23 s, the hippocampus' rules 21 s, the labellings 13 and 15 s, the topology 13 s. What the replica does
in their place, with the same results:

- each voxel's prior point and node through the morph is taken once (FreeSurfer samples the morph's three index
  volumes at every `GCAsourceVoxelToPrior`, `GCAsourceVoxelToNode` and `getGCAP`);
- a voxel's Gibbs log posterior is kept until its label or a neighbour's changes; a window's mean is compared by what
  the changed voxels gain wherever that is further from 0 than the roundings of FreeSurfer's two sums can move it
  (bounded from the largest posterior possible), else the two sums are made as FreeSurfer makes them (36 of 209,552
  windows in one round);
- the Gibbs passes look at every voxel first in memory order on the run's threads, then take them in FreeSurfer's
  order, looking again at a voxel whose neighbour changed before its turn;
- the permutation's swaps are made in runs whose entries are read together first;
- the atlas's lookups are laid out in a few flat arrays (`flat.rs`), the neighbours' and priors' logs taken once.

The recorded call on ds000005 (`validation/probes/fs-speed/time_ca_label.sh`, 2026-12-22, `reproduce`, the build of
4b6df8b7), both programs one after the other with the same thread count, one round, every pair the same outputs. Other
agents ran beside them throughout (load 22 to 40 on 32 threads), and in the rows of 4 and 8 threads this relay's own
gates and replays too, so these are first figures, not a quiet machine's:

| Threads | FreeSurfer | the replica | peak memory (FreeSurfer / the replica) |
|---|---|---|---|
| 1 | 1,558 s | 105 s | 2,045 / 1,738 MiB |
| 4 | 1,758 s | 122 s | 2,078 / 1,757 MiB |
| 8 | 1,944 s | 113 s | 2,045 / 1,757 MiB |

Neither gains from threads here (FreeSurfer's loops run on one; the replica's threaded parts are a small share of what
is left, and the machine was busier in the later rows' runs): the counts are compared with each other, not down the column.

## The recorded step

recon-all's `mri_ca_label` step replayed on the six heads (`larmorx_validation freesurfer-replay`; 78849db8 at 4 threads, 26c62a33e at 1):
REPRODUCED in both modes (12 runs each time): `aseg.auto_noCCseg.mgz` and `aseg.auto_noCCseg.label_intensities.txt`.

Every option is ported (relay 80): `program.py` 188 command lines, `reproduce` 188 identical to the official program at 1 and at 4 threads (it succeeds in 126, ends with an error in 34 and crashes in 28; there what it wrote before its end is compared).

## The options one at a time on recorded heads

`validation/probes/fs-calabel/check.py --set options` (ds000005) and `--set options2` (ds000228): FreeSurfer's functions on the recorded labels
against the port's, every line identical in `reproduce`: the likelihood, ordered probabilities and hypointensity prior images,
`-fcd`, `-insert-wm-bet-putctx`, `-insert-from-seg`, `-wm`, `-e`, `-expand`, `-bigventricles`, `-vent-fix` (`-wmsa` ends at once: `RB_all` has no
class of 78 or 79). Seconds there (FreeSurfer at 1 thread, the port at 4, other agents beside, first figures):
`GCAexpandCortex` 95 against 22, `MRIexpandVentricles` 203 against 2, the ordered probabilities 31 against 6, the likelihood 13 against 2.

## Speed ideas left

`GCArelabelUnlikely` with half window 4 is the largest step left and runs on one thread (about 20 of 120 s): keep each voxel's posterior after
its label's flagged voxels all changed (valid inside the window's shell), so that a window's gain is a sum of kept differences.
