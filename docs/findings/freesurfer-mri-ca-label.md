# FreeSurfer 8.2.0's `mri_ca_label`: findings of the replica

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source). Track A, from relay 79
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

recon-all's `mri_ca_label` step replayed on the six heads (`larmorx_validation freesurfer-replay`, 78849db8, 4 threads):
REPRODUCED in both modes (12 runs): `aseg.auto_noCCseg.mgz` and `aseg.auto_noCCseg.label_intensities.txt`.

## Not ported yet

`-e`, `-expand`, `-bigventricles`, `-wm`, `-fwm`, `-tl`, `-wmsa`, `-wmsa_probs`, `-fcd`, `-write_probs`,
`-write_likelihood`, `-normpd`, `-f`, `-insert-from-seg`, `-cblum-from-seg`, `-insert-wm-bet-putctx`, `-vent-fix` and
their stand-alone forms (`-sa-...`), `-sa-aqueduct`, `-debug_voxel`, `-debug`, an atlas with gradient inputs,
`BUILD_GCA_HISTO`, `USE_PARTIAL_VOLUME_STUFF`, `-r` with a segmentation of another size than the input. Each ends with
"is not ported yet".
