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
| FS-1374 | a (memory) | `strcpy` of the output's name (without folder and extension) into `MORPH_PARMS::base_name[100]`: a name of 100 characters or more writes into the fields after it (the log file's pointer first) | the whole name by default, noted; `reproduce` ends with status 139 from 105 characters: `base_name` lies at offset 88 of `MORPH_PARMS` (seven doubles, the `LTA` pointer, `dt`, `momentum`, two ints), the `FILE *log_fp` at 192, so up to 104 characters the copy ends in the padding (its zero on the `NULL` pointer's first byte) and from 105 the pointer is no longer `NULL`: the log is not opened and its first write crashes (from the layout; a probe against the official program confirms it in relay 58) |
| FS-1375 | a | an option without its values reads past `argv` (a null pointer: a crash); `-lscale` with a label outside `MAX_CMA_LABELS` writes past `label_scales` | a clear error (status 1) by default; `reproduce` status 139, noted |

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

## 5. Not ported yet (relay 58)

The options that need functions not ported yet stop before the atlas is read with `mri_em_register: <option> is
not ported yet` (status 1): `-var`, `-robust`, `-flash`, `-flash_parms`, a FLASH or parameter atlas, `-lh`, `-rh`,
`-exvivo`, `-baby`, `-insert`, `-t2mask`, `-amask`, `-nocerebellum`, `-example`, `-samples`, `-fsamples`,
`-contrast`, `-renorm`, `-write_mean`, `-norm`, `-l`, `-t`, `-d` and `-r` (non-zero), `-b` (non-zero), `-w`
(non-zero).

## 6. Results (relay 57)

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
