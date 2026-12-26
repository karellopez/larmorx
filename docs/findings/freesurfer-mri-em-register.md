# FreeSurfer 8.2.0's `mri_em_register`: findings of the replica (track C)

Closed to FreeSurfer clean-room implementers (written from FreeSurfer's source; `docs/freesurfer/README.md`).

`mri_em_register` is recon-all's "EM Registration": the classic stream runs it twice (`-skull nu.mgz
RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta`, then `-uns 3 -mask brainmask.mgz nu.mgz
RB_all_2020-01-02.gca transforms/talairach.lta`), the v8 stream once (the second call). The replica is
`crates-freesurfer/larmorx-freesurfer-atlas/src/mri_em_register/` with the atlas functions it needs in
`larmorx-freesurfer-gca` (`covar.rs`, `samples.rs`, `histoscale.rs`); queue items 3.3-11 to 3.3-13, track C's
relay 57.

## 1. What the program computes

1. The atlas read (`GCAread`), its covariances repaired (`GCAfixSingularCovarianceMatrices`: every class whose
   determinant is below the average variance's product over 10 per input gets the average variance added to its
   diagonal), renormalized (`GCAapplyRenormalization` with the label scales `-lscale` sets: without it every scale
   is 0 and nothing changes but `gcaCheck`).
2. Each input read; with `-mask` each of its voxels where the mask is 0, 1, 2, 3 or 4 set to 0 (five `MRImask`
   calls, each printing `MRImask(): AllowDiffGeom = 1`). The inputs copied into one volume of `ninputs` frames.
3. The neighbour (Gibbs) statistics freed; a voxel-to-voxel transform array allocated with the input (its centre
   from the input's bounding box at 70); its matrix the input's voxel sizes.
4. For each scale (`-scales`, default 1) at spacing 8 (halved each scale): the stable samples
   (`GCAfindStableSamples`: a grid of stride `spacing / prior_spacing` over the prior grid, each point's region
   statistics, the most likely label's best class; the random draw `randomNumber` (seed -1) thins labels already
   sampled often), then `register_mri`: `find_optimal_transform` (the image's histogram scaling to the atlas's white
   matter on the first pass, `-skull`'s neck removal, an eight-step translation search over +-200 voxels in 19 steps,
   then the nine-parameter search: 3 scales x 5 angles x 3 translations per axis, halved twice per call, the scale
   quartered when an iteration fails to improve by `tol`), then an EM alignment whose result is discarded (FS-1371).
5. Every sample (`GCAfindAllSamples`: each prior point whose most likely label is not excluded and is not unknown
   away from other labels), the final EM alignment (`MRIemAlign`: FreeSurfer's L-BFGS through `OpenDFPMin` on the
   matrix's first three rows, minus the samples' mean log probability, clamped at `-6`), the transform written.

The criterion is `GCAcomputeLogSampleProbability`: each sample's prior point mapped to the input's voxel (the
prior grid to the atlas's template by `mri_tal__`'s matrices, then the transform's inverse, `nint`), its log
density `-log(sqrt(var)) - 0.5 (v - mean)^2 / var + log(prior)` (the distance in `float`), clamped below at
`-clamp`, `-1000000` outside the volume; the mean in `float` of a `double` sum taken in at most 128 ranges added in
order (ROMP's reproducible reduction, `BEVIN_GCACOMPUTELOGSAMPLEPROBABILITY_REPRODUCIBLE`). The official build's
`FASTER_MRI_EM_REGISTER` keeps `log(prior)` with each sample; the replica also keeps `-log(sqrt(var))` (the same
value at every evaluation, computed once with the run's logarithm).

## 2. Defects

| ID | Class | What FreeSurfer does | larmorx |
|---|---|---|---|
| FS-1371 | c | `register_mri`'s EM alignment runs with `parms.clamp` still 0 (only the final one gets `Gclamp`), so each sample's log probability is clamped at `-0.0` and the criterion is nearly flat (its printed `-log(p)` is `-0.0`, its L-BFGS line search fails at once); and `register_mri` then copies the search's matrix back over the EM's result. Only standard output, the log's lines and `start_t` (the printed step numbers) show it | kept in both modes (rule C: the transform does not depend on it) |
| FS-1372 | a (memory) | `GCAfindStableSamples` reads `label_counts[best_label]` with `best_label` -1 at a grid point without a label (after the random draw) | the point skipped without the read, both modes (nothing follows for such a point whatever the read gives); no notice |
| FS-1373 | a (unspecified comparison) | `GCAfindStableSamples`' test `means[0] <= min_unknown \|\| means[0] >= max_unknown` compares the addresses of two stack arrays (the comment calls it "disabled check"); the official build always takes it (the recorded runs' unknown samples: 1,403 of 3,292 on ds000005's `-skull` call) | taken always, both modes (rule C); no notice |
| FS-1374 | a (fortified copy) | `strcpy` of the output's name (without folder and extension) into `MORPH_PARMS::base_name[100]`; the official build checks the copy (`_FORTIFY_SOURCE`): a name of 100 characters or more aborts at once (`*** buffer overflow detected ***: terminated`, signal 6, status 134; standard output keeps what the options' `fflush` wrote). Measured by `validation/probes/fs-emreg/` (names of 99, 100, 104, 105 and 110 characters: 99 runs, the others abort; relay 57's estimate of 105 from the structure's layout did not hold) | the whole name by default, noted; `reproduce` aborts as FreeSurfer does |
| FS-1375 | a | an option without its values reads past `argv`: a null pointer where the last argument ends, then the process's environment. A value read at once (`atof`, `atoi`, `sscanf`, `TransformRead`) crashes; a name only kept is printed as `(null)` and the program goes on to its help (status 1), `-diag`'s `fopen` of it fails (`could not open diag file (null) for writing`, status 255); `-amask` and `-example` alone print the environment's first string as their second name. `-lscale` with a label outside `MAX_CMA_LABELS` writes past `label_scales` | a clear error (status 1) by default; `reproduce` FreeSurfer's answer for every option (`check.py --missing`, 34 cases, relay 80; the environment's string an empty text), 139 for `-lscale`'s label, noted |
| FS-1488 | e | an output transform that cannot be written (a folder that does not exist; `.lta`, `.xfm`, `.dat`, `.fslmat`): the writer's message, then the program's last lines and status 0 (`LTAwriteEx`'s answer is not looked at) | the same messages and the other outputs, then status 1 by default (rule A, as FS-1396); `reproduce` 0 |
| FS-1376 | c | `-skull` sets only `unknown_nbr_spacing = 5`; the file static `skull` (brain labels excluded from the samples, the neck removed before the translation search, `GCAhistoScaleImageIntensities`' skull threshold) is never set | kept in both modes (rule C: recon-all's classic stream relies on it) |
| FS-1377 | a (memory) | `GCAlabelMode` / `GCAclassMode` (`-baby`, `-renorm`, `-example`) count each class mean into `counts[nint(mean)]` of a 256-bin histogram without a bounds check: a mean outside 0..255 (a renormalized or bright atlas) writes outside it | the mean left out, both modes, noted |
| FS-1378 | a (memory) | the same modes with no class counted (a label the atlas lacks) take `bins[-1]`: the 4 bytes before the `calloc`ed array, glibc's chunk header (0 for such a size), so `GCArenormalizeIntensities` falls back to the left lateral ventricle's mean | 0, both modes, noted (the fallback FreeSurfer's code means) |
| FS-1379 | a (crash) | `GCAremoveHemi` (`-lh`, `-rh`) writes the unknown label into `labels[0]` and `gcs[0].means` of the node of a prior point whose most likely label is of the removed hemisphere; a node read without classes (`calloc(0)`) has no class there: the write through its null `means` crashes | the node left without classes by default, noted; `reproduce` status 139 |
| FS-1380 | f | `-t2mask` / `-amask`: when the T2 volume cannot be read, `ErrorExit(..., "could not open T2 mask volume %s.\n", mask_fname)` names `-mask`'s file (`(null)` without `-mask`) | the T2 volume's name by default; `reproduce` FreeSurfer's |
| FS-1381 | a (format) | `-t` with a transform that is not voxel to voxel: `"%s: must be LINEAR_VOX_TO_VOX (=0), but %d", Progname, argv[2], type`: `%d` prints the low 32 bits of the name's address | the type, both modes, noted (an address cannot be reproduced; the probe skips the case) |
| FS-1382 | a (memory) | `-t` / `-l` with a morph (`.m3z` and the other names `TransformFileNameType` calls a morph): `parms.lta = (LTA *)transform->xform` reads the `GCA_MORPH` as an `LTA` | a clear error, both modes, noted |
| FS-1383 | a (crash) | `-contrast`: `GCAfindContrastSamples` refuses (`GCAfindContrastSamples: no longer supported`) and returns `NULL`; `mark_gcas_classes(NULL, 240)` crashes | a clear error by default; `reproduce` status 139 |
| FS-1384 | c | `-renorm`: a line after the first that `sscanf("%e  %e")` does not read twice keeps the values of the line before | a clear error by default; `reproduce` FreeSurfer's |
| FS-1385 | a (memory: never written) | `-rh` (`GCA_NO_LH`): `GCAhistoScaleImageIntensities` prints `resetting wm mean[0]: %2.0f` of `wm_means`, never set without the left hemisphere (probe: -1597358 on one run) | the right hemisphere's mean by default, `reproduce` 0, noted (the probe skips the case) |
| FS-1386 | a (memory: never written) | `-renorm`: a first line not read twice leaves `f1` / `f2` never set | a clear error by default; `reproduce` 0, noted (skipped) |
| FS-1387 | a (crash) | `-samples`: `GCAwriteSamples(gca, mri_in, parms.gcas, nsamples, ...)` before the scale loop, with `parms.gcas` still `NULL` and `nsamples` 240: a crash (the loop's own writes never happen) | the samples of each scale written by default (`samples written`), noted; `reproduce` status 139 |
| FS-1388 | a (memory) | `-norm` (`GCAnormalizeSamples`) on a volume of odd extent: the bias field downsampled and upsampled is a voxel short, and `MRISvox(mri_bias, x, y, z)` reads past each row's end (the next row's first voxel; past the field, memory) | the nearest voxel by default; `reproduce` the next row's voxel (the field's own value past its end), noted |
| FS-1389 | a (crash) | `-norm` of an `int` or `long` input: `GCAnormalizeSamples: unsupported input type` and `NULL`, which `MRIwrite` then crashes on | a clear error by default; `reproduce` status 139 |
| FS-1390 | c / a | `GCArenormalizeToExample` (`-example`) walks `depth = mri_seg->height` slices | the depth by default; `reproduce` the height where it is the smaller (more slices than exist: memory, the depth used), noted |
| FS-1391 | a (memory) | the same with a negative label: `intensities[label] +=` before the array | a bad label (`GCArenormalizeToExample: bad label <l>`), both modes, noted |
| FS-1392 | a (memory) | `GCAinsertLabels` (`-insert`) reads `mri->xi[x + xk]` without a bounds check: past the index tables (500 voxels beyond the sides) | clamped to the volume, both modes, noted |
| FS-1394 | a (hang) | the nine-parameter search's loop: a criterion that is `NaN` never compares below `old_max + |tol * old_max|`, so every iteration is a "good step", the scale never shrinks and `done` never becomes true; the official program prints `Result so far: ... max_log_p=nan` forever (the probe's seed 2, `-s 1 -var -scales 2 -norm`: 743,332 iterations and 307 MB of output in 10 minutes) | by default such an iteration did not improve (the search ends at the minimum scale); `reproduce` a clear error (status 1), noted; the probe does not run the official program on it |
| FS-1393 | a (memory) | the same appends the label with `gcan->labels[gcan->nlabels++] = label` without growing `labels` (read as `max_labels = nlabels`: every insertion into an existing node writes 2 bytes past it, inside glibc's chunk in the probe) | the list grows, both modes, noted |
| FS-1441 | c | `-exvivo`: `GCAupdateDistributions(gca, mri_in, transform)` maps each node to its source voxel with `GCAnodeToSourceVoxel`, which reads `lta->inv_xforms[0].m_L`; nothing has called `TransformInvert` on the program's transform, so the inverse is `LTAalloc`'s identity (or `-t`'s file's, never filled either; `-w`'s sample writers and the EM alignments fill it when they run), while `gcaMaxPriorLabel`'s `getGCAP` maps the voxel back through the forward matrix: the medians come from the wrong voxels | the transform's own inverse by default, noted when it differs; `reproduce` the stale one |
| FS-1442 | a (crash) | the same: `gcaMaxPriorLabel` dereferences `getGCAP`'s `NULL` when the source voxel's prior point lies outside the prior grid (with the stale identity this happens at once on the probe's head whenever the search moved the head: the official program crashes there, 5 of the probe's 6 `-exvivo` cases) | the node left out of every label by default, noted; `reproduce` status 139 (standard output kept only as far as the last flush, as FreeSurfer's) |
| FS-1443 | c | `-exvivo` writes `exvivo.gca` into the working folder, whatever the output's folder; its criterion (`compute_tissue_modes`: `(gm - wm)^2 + (gm - fluid)^2 + (fluid - wm)^2 + gm^2 - fluid^2` of the samples' tissue means) is used by every search and the EM alignment inside `register_mri` is skipped | kept in both modes (rule C) |
| FS-1444 | c | `-w`: `apply_transform` sets `Glta->xforms[0].m_L = m_L` (`register_mri`'s working copy, inside `find_optimal_transform`), so `parms.lta` then holds the very matrix `MRIemAlign` is given; the EM's result stays in it and `register_mri`'s `MatrixCopy(m_L, parms->lta->xforms[0].m_L)` copies it onto itself: each pass keeps the EM alignment that FS-1371 otherwise discards. That alignment runs with a clamp of 0 (FS-1371) and did not move on the probe's heads | without the sharing by default (the snapshots leave the transform as without `-w`), noted when the EM moved; `reproduce` keeps the EM's result |
| FS-1445 | a (crash) | `GCAcreateFlashGCAfromParameterGCA` / `...FromFlashGCA` copy `gc_src->nlabels[i]` (the neighbour statistics) of every class: an atlas read with `GCA_NO_MRF` has none (`NULL`) and the program crashes (the probe's parameter atlas without them: signal 11) | the new atlas without neighbour statistics by default, noted; `reproduce` status 139 |
| FS-1446 | a (crash) | `GCAcreateFlashGCAfromFlashGCA`: `MatrixPseudoInverse` of the source sequences' Jacobian (n x 2) can fail (`NULL`), and `MatrixSimilarityTransform` then crashes on it | that class's covariance the identity (as for a T1 below 50) by default, noted; `reproduce` status 139 |
| FS-1447 | a (memory) | `GCArenormalizeToFlash` (`-flash_parms`) fills `labels[MAX_GCA_LABELS]` and `intensities[...]` (1000) with no bound check | every line kept, both modes, noted |
| FS-1448 | a (memory: never written) | `-debug_label` with a FLASH mapping: `label_means[]` of `GCAcreateFlashGCAfrom...` is summed and printed without being set first | from 0, both modes, noted (no probe case: the printed means are memory) |
| FS-1449 | c | `compute_T1_PD` (mapping a FLASH atlas to other sequences): a norm of 0 in its table (a flip angle of 0) or a PD that is not finite prints `norms[<j>] is zero!` (or `mid norm=0 ...`, `upper norm=0 ...`, `lower norm=0 ...`, `best_PD is not finite ...`) and calls `exit(0)`: a failure reported as success | status 1 by default (the same message); `reproduce` 0 |
| FS-1450 | c | the samples' covariance (`load_sample_covariance_matrix`, used by `sample_covariance_determinant`, `GCAsampleMahDist` and so by `GCAcomputeLogSampleProbability`, `GCAcomputeNumberOfGoodFittingSamples` and the sample posteriors of `GCAtransformAndWriteSamplePvals`) is loaded from the upper triangle only: the lower triangle stays 0 (the atlas's own `load_covariance_matrix` fills both). With several inputs the determinant is the product of the variances and the Mahalanobis distance uses an upper-triangular matrix's inverse | the symmetric matrix by default, noted when an off-diagonal covariance is not 0; `reproduce` FreeSurfer's (found by the probe's two-sequence FLASH cases: `initial log_p` -31.301 against -30.005 before the fix) |

## 3. Threads (the user's rule of 2026-11-30)

FreeSurfer runs `GCAcomputeLogSampleProbability`'s ranges on OpenMP's threads and everything else on one; its
outputs do not depend on the count (the recorded 4-thread and 1-thread runs give the same transforms on all six
heads). The replica: the ranges of the final EM's large sums on the run's threads (added in order); the searches'
grid points (the translation search's 8,000 per step, the nine-parameter search's 91,125 per reduction) each
evaluated on one thread, the best picked in FreeSurfer's order and the samples' last voxels replayed in order; the
EM gradient's terms (one thread in FreeSurfer) on the run's threads, added in the samples' order. One answer for
any count.

## 4. Validation (relay 57)

- The 18 recorded steps (six classic runs x 2, six v8 runs x 1) replayed with `reproduce` and the default: see §6.
- Standard output compared line by line with recon-all's log (times, memory and thread lines masked).

## 5. Relay 59: the last options (nothing is left unported)

- **`-exvivo`**: `GCArenormalizeClass(GM_CLASS, 180/140)` (and with `DIAG_WRITE` + `DIAG_VERBOSE` `test.gca`), the
  neighbour statistics kept (no `GCAfreeGibbs`; `-insert` then gives a new class neighbour lists of the node's labels
  and the new one, each `1/(n+1)`), the searches' criterion `compute_tissue_modes` (a `double`; FreeSurfer's other
  criteria are `float`s widened: `Searcher::local` returns `f64`; `find_optimal_linear_xform` prints
  `current estimates G=<gm>, W=<wm>, F=<fluid>` (`(int)` of the `float` means) at each improvement, from the
  improving candidate's own evaluation), no EM in `register_mri`, then after the samples `GCAupdateDistributions`
  and `GCAwrite(gca, "exvivo.gca")`. `GCAupdateDistributions` looks every label from 0 to `MAX_CMA_LABEL` up in
  every node (about 5,300 x the nodes); the port finds each node's voxel, label and value once and groups them (the
  same values in the same order: the medians are the same). The probe's cases only reach FreeSurfer's update without
  a crash with `-t` of the identity and no scales (FS-1441, FS-1442); there `exvivo.gca` is byte-identical.
- **`GCAwrite`** (fs.gca `gca_write.rs`): version 5, the neighbour statistics unless `GCA_NO_MRF`, the tagged section
  (type always; a FLASH atlas's parameters; the colour table; the geometry); `.gcz` names compressed.
- **`-w`** (the snapshots): `DIAG_WRITE` is always set by `main`, so a non-zero `-w` writes: the atlas's most likely
  volume `<base>_target.mgz` and its views; at pass 0 (a positive `-w`) `<base>_before_intensity.mgz` and
  `<base>000.mgz` with views and the samples' labels, posteriors and means; after the translation search (no `-t`)
  `<base>NNN.mgz`, views, samples and `<base>NNN.inv.mgz`; after each nine-parameter iteration `<base>NNN.mgz`, views,
  labels and means; every `-w`-th step of each EM alignment (positive `-w`; `writeSnapshot`: the matrix through world
  coordinates and back, `LTAtransform`, views, `<base>NNN.mgz`, `writing transformed samples to ...`); after the
  samples and after the final EM. The views are `MRIwriteImageViews`' TIFFs (`cor_`, `sag_`, `hor_`, `IMAGE_SIZE`
  rows: 512 unless the environment's `IMAGE_SIZE` says otherwise), now in the atlas crate (`views.rs`). FS-1444 is the
  one effect on the result. `apply_transform` sets the input's frame count to 1 and back to the atlas's inputs.
- **FLASH and parameter atlases** (fs.gca `flash.rs`): the mappings, the model, the lookup tables (T1 from 10 to
  10000 ms in steps of 5; `compute_T1_PD`'s norms table made on its first call from that call's sequences, as
  FreeSurfer's static; its entry for 10000 ms is never filled, but the search's points stay below 9990 ms), the new
  atlas allocated as `GCAalloc` makes it (4 classes of room per node), `GCAregularizeCovarianceMatrices` (its averages
  are printed and then not used: every variance gets `lambda` = 1), `GCAfixSingularCovarianceMatrices`; a parameter
  atlas mapped keeps TRs, flip angles and TEs of 0 (only the FLASH-to-FLASH mapping sets them). A one-input mapped
  atlas is histogram-scaled; several inputs have their means normalized to length 100 and the input
  `MRInormalizeSequence`d. `-flash_parms`' intensities use TE 3 (`FLASHforwardModel` ignores TE).
- The probe's two-sequence FLASH cases are the first multi-input runs: they exercise the general
  `GCAsampleMahDist` path, the clamp of 2000 for multispectral data, and found FS-1450.
- `GCAapplyRenormalization` prints `ordering of labels <a> and <b> changed, modifying means by ...` at the diagnostic
  node (`-debug_voxel`); FreeSurfer prints the means at the ranks' positions and `delta_i` twice. Ported (it changed
  the function's signature: `out` and `ggca_label`).

## 5a. Relay 58's other findings

- **glibc's `exp` and `errno`** (measured as a black box, `validation/probes/fs-emreg/exp_errno.c`): glibc 2.35's
  `exp` sets `errno` to `ERANGE` only when a finite argument gives 0 (or infinity), never for a subnormal result.
  `HISTOrobustGaussianFit` (every `GCAhistoScaleImageIntensities`) evaluates Gaussians of tiny widths whose `exp`
  underflows to 0, so after it `errno` is `ERANGE`, and a later `ErrorExit` prints `Numerical result out of range`
  first (`-robust` on the probe's head: `TransformInvert: xform noninvertible`). fs.core's
  `histo_robust_gaussian_fit` now sets it.
- **An `ErrorExit` inside the EM's cost function** ends the program at once; FreeSurfer's L-BFGS prints nothing more.
  fs.core's minimizers now stop when the program's functions say so (`FsFunctions::ended`).
- **The probe's histograms**: a synthetic head without voxels brighter than its white matter makes
  `HISTOrobustGaussianFit` read past its histogram (FS-22: memory contents; the official program's printed width
  changed from run to run: 0.1 against 4.5); the probe's head has bright vessels in its white matter, as a real head
  has, so its fits stay inside.
- `-var` and `-robust` are criteria of the searches only (`local_GCAcomputeLogSampleProbability`); the EM alignments
  keep the log probability. `-robust` wins over `-var`. Their evaluations run on one thread (FreeSurfer's loops are
  serial).

## 6. Results (relay 58)

- **The probe** (`validation/probes/fs-emreg/check.py`, its cases from `larmorx-freesurfer-atlas`'
  `tests/fs_emreg/cases.rs`: a 32^3 head and an atlas of 16^3 priors and 8^3 nodes written as `GCAwrite` writes one;
  every ported option, the command line's failures, output names of 99 to 110 characters, then seeded
  combinations; the official program through the oracle-output cache at one thread): seed 1 with 40 seeded cases,
  95 cases: 88 identical with `reproduce`, 0 different, 7 skipped by rule (FS-1381's address, FS-1385 and FS-1386's
  memory, FS-615's crash the library ends with an error, FS-22); the default differs from `reproduce` on 26, each
  with its notice. Seed 2 (after FS-1394): 95 cases, 87 identical, 0 different, 8 skipped (FS-1394's case not run
  officially); the default differs on 24, each with its notice.
- **Golden** (`tests/mri_em_register_golden.rs`, 5 cases): the official SHA-256 `8b072431...` equals the port's
  `reproduce` (and on three threads); the default's `edb82e49...`.
- **Replays after relay 58's changes** (a subset, one thread each): ds000005 and ds004173 classic (both calls each)
  and ds005003 v8 with `reproduce`, ds002422 v8 with the default: 6 of 6 steps reproduced.
- **Memory** (`tests/parity/test_memory_peak.py`, `MRI_EM_REGISTER_CASES`, ds000005's classic recording, 8 threads,
  peak resident set): `-skull` larmorx 503.0 MiB (`reproduce`) / 503.8 (default) against FreeSurfer's 612.1; `-uns 3
  -mask` 498.8 / 498.1 against 600.4.
- **Speed at equal thread counts, a second head** (`validation/probes/fs-speed/time_em_register.sh`, ds000228-sub-
  pixar008-classic's `-uns 3 -mask brainmask.mgz` call, FreeSurfer and the port alternately, three rounds, medians;
  tracks A and E and this relay's one-job probe ran beside it): 1 thread FreeSurfer 428.6 s, the port 196.2 s
  (411.9-458.8 against 187.6-213.9); 4 threads 140.5 s against 54.2 s; 8 threads 99.1 s against 35.6 s; every port
  run's transform and log FreeSurfer's. With relay 57's ds000005 figures, the port is 2.2 to 2.8 times as fast at 1,
  4 and 8 threads.
- **Windows x64** (the cross-check, the temporary folder behind a junction): the golden test (three cases sets),
  `samples_threads`, fs.gca's and the atlas crate's lib tests pass. **NaN trap** (AArch64's NaN rules emulated,
  debug and release): fs.gca's and the atlas crate's tests, fs.core's lib, larmorx-core's defects: all pass.

## 6b. Results (relay 57)

- **Replays** (`validation/src/larmorx_validation/freesurfer` replay tool, one thread, `reproduce`): the 18 recorded
  steps reproduced (the `.lta` identical but its provenance line, the `.log` identical) with commit ed05f1e6's
  release build. Standard output (captured by a wrapper) against recon-all's logs: all 18 identical line by line
  once the times, `#VMPC#`, `FSRUNTIME@` and the thread line are masked (167 to 210 lines each, the L-BFGS
  messages and the EM steps included).
- **Threads**: `larmorx-freesurfer-gca`'s `tests/samples_threads.rs` (the log probability at 1, 2, 3 and 7 threads,
  and the untouched evaluation: the same bits and voxels); direct runs of ds000005's two calls at 8 threads gave the
  recorded transforms and logs.
- **Speed at equal thread counts** (`validation/probes/fs-speed/time_em_register.sh`, ds000005-sub-01-classic's
  `-uns 3 -mask brainmask.mgz` call, the call both streams run; FreeSurfer's official program with
  `OMP_NUM_THREADS=n` and the port with `--n-threads n` alternately, three rounds, medians; track A's and track E's
  relays ran beside it on the machine): 1 thread FreeSurfer 353.4 s, the port 160.9 s (305.2-363.3 against
  137.6-176.5); 4 threads 94.3 s against 43.5 s; 8 threads 60.8 s against 29.5 s. Every port run's transform and log
  were FreeSurfer's (one answer for any count). The `-skull` call: the replays (one thread, six at a time) took
  162-225 s against FreeSurfer's 372-529 s on one thread in the recorded `classic-1thread` runs.
- **Memory**: ds000005's `-skull` call, the port's peak resident set 515 MB at 4 and 8 threads (FreeSurfer's
  `#VMPC#` VmPeak 813,552 kB on the recorded run); the memory entry of `tests/parity/test_memory_peak.py` is relay
  58's.

## 7. The searches in lanes (relay 83, 2026-12-24)

Four fifths of the program's time went into one loop: the samples' log probability (some 3,000 samples) at each of the
91,125 transforms of a search. It went through the samples once for each transform. Now 64 transforms go through them
together, one a lane, in the processor's widest vectors (`src/mri_em_register/grid.rs` with `larmorx_core::wide`, the
audited helper of 2026-12-22):

- Each lane makes the same operations in the same order (the row's `float` sums, `nint`, the `double` density, the ranges'
  sums and their total), so every mean has the same bits, in every vector (`tests/em_grid.rs`: SSE2, AVX2, AVX-512, counts
  around the lanes' and the ranges', samples outside, a variance of 0, a mean that is no number, a coordinate past an
  `int`).
- The memory was as slow as the arithmetic: a transform's 3,000 voxels lie all over the head. A sample's voxels under 64
  similar transforms lie side by side, and are now read one after the other.
- What had to be avoided for the compiler to use the lanes: the conversion to `int` that checks its range (made one by one:
  the whole part is taken from the low bits of a sum with 1.5 x 2^52), comparisons joined with `&&`, masks narrowed in
  place (AVX2's masked stores are slow on AMD's processors).
- One sample at one transform (`examples/fs_em_grid_time.rs`, 3,000 samples in 256^3 bytes, the least of 15, load 48): 60 to
  170 ns one by one, 11 to 18 in SSE2's vectors, 7 to 10 in AVX2's, 2.7 to 3.8 in AVX-512's.
- The program, recon-all's `-skull` call on ds000005 at 4 threads (both builds in turn, two rounds, load 45): 122 and 115 s
  before, 40 and 35 s now; 311 s of processor time before, 57 now. The transform and the log are the same.
- recon-all's two calls on the six recorded heads (2 threads, `reproduce`, 33 to 58 s each under load): 12 of 12 transforms the recordings', to the last
  digit of the file.
- What is left: the EM alignment's gradient (two fifths), the samples' choice (a sixth, on one thread).

## 8. The gradient and the samples' choice (relay 85, 2026-12-24)

- **The gradient.** Each sample's term is a product of a column of three numbers (the image's gradient) and a row of three; it
  was made as FreeSurfer's matrix products, in 42 small allocations a sample and 88 bytes kept. Now the six numbers are kept
  and multiplied while they are added up, in the samples' order, a row of the sum in one vector. Plain arithmetic gives
  FreeSurfer's bits where every number is finite; where one is not, the sum is made again FreeSurfer's way.
- **The samples' choice.** A sample whose most likely label is unknown is kept when another label lies within 5 points
  (`-skull`): 1,331 points were looked at around each. Whether one lies that near is now spread over the whole atlas once, along
  one axis after the other (`near_other_labels`; the test compares it with the search on random atlases).
- recon-all's `-skull` call on ds000005 at 2 threads, the builds in turn (load 34 to 49): 48 and 42 s before, 35, 30 and 31 s
  with the gradient, 22 s with both; processor time 59, 38 and 30 s. The other call (`-uns 3 -mask`), which has few samples of
  either kind: about as before (17 to 23 s). The transforms are the recording's.
- What is left on one thread, of 30 s: the search in lanes (45 %), the alignment (25 %), the histogram scaling (9 %).
