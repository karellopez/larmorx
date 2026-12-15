# FreeSurfer 8.2.0's `mri_ca_normalize`: findings of the replica (track D)

Closed to FreeSurfer clean-room implementers (written from FreeSurfer's source; `docs/freesurfer/README.md`).

`mri_ca_normalize` is recon-all's "CA Normalize": both streams run `mri_ca_normalize -c ctrl_pts.mgz -mask
brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz`. The replica is
`crates-freesurfer/larmorx-freesurfer-atlas/src/mri_ca_normalize/` (`main.rs` the program and options, `control.rs`
`find_control_points` and its helpers, `seg.rs` the segmentation-driven paths), with the atlas functions it adds in
`larmorx-freesurfer-gca/src/normchan.rs` (`GCAcomputeSampleCoords`, `GCAnormalizeSamplesOneChannel`,
`GCAnormalizeSamplesAllChannels`, `GCAregularizeConditionalDensities`) and track C's fs.gca functions (samples,
outliers, ranking, histogram scaling, FLASH mapping, renormalization); queue item 3.3-14, track D's relay 62.

## 1. What the program computes

1. The atlas read (`GCAread`) and edited: `-novar` (`GCAunifyVariance`), `-lh`/`-rh` (`GCAremoveHemi`; note `-lh`
   removes the right hemisphere), `-nocerebellum` (five labels removed, `GCA_NO_CEREBELLUM`), `-renorm`
   (`GCArenormalizeIntensities`); `-long` regularizes the class means towards each label's atlas-wide mean
   (`GCAregularizeConditionalDensities(gca, 0.5)`).
2. Each input read, made positive (`MRImakePositive`); with `-mask` the mask's edited-off voxels (1) cleared (unless
   `-noedit`), the mask closed (`MRIclose`), dilated `-dilate` times, and the input's voxels outside it cleared;
   `-t2mask`/`-amask` (`MRImask_with_T2_and_aparc_aseg`, 5 mm from the exterior). The inputs copied into one volume.
3. The atlas mapped to the inputs (a parameter atlas to FLASH; a FLASH atlas to other sequences) and the inputs'
   intensities scaled to its white matter (`GCAhistoScaleImageIntensities(gca, mri, 1)`); `-example`, `-flash`.
4. `-seg`/`-aseg`: the segmentation's white matter (eroded twice, opened) drives two passes of
   `normalizeChannelFromLabel` (a bias field `1000 * 110 / value` at the white matter voxels, outliers beyond 2
   standard deviations reset, a Voronoi diagram, a Gaussian of 16 on the field downsampled by 2, upsampled, a
   Gaussian of 2), with `MRInormGentlyFindControlPoints` between them. `-seg` stops there (no atlas).
5. Every atlas sample (`GCAfindAllSamples(gca, NULL, 1)`) mapped to the image (`GCAcomputeSampleCoords`: the
   transform inverted and printed). For each pass `n` of 1 to `-n` (3): for each normalization structure (left and
   right cerebral white matter, left and right cerebellar white matter, brain stem) `find_control_points` with `n`
   regions a side and `discard_unlikely_control_points`; the control-point volume's frames `n - 1` (labels) and
   `n - 1 + nregions` (means) filled (`-c`); `GCAnormalizeSamplesAllChannels` (each channel's bias field from the
   control points' `1000 * atlas mean / value`, outliers beyond 4 standard deviations reset, a Voronoi diagram, the
   same smoothing, or with `-f` file control points a soap bubble and a Gaussian of `-sigma`), the result the next
   pass's input. `-long` and `-r` take their control points from a volume instead.
6. The outputs (`MRIwriteFrame` of each input), the control-point volume.

`find_control_points(structure, nregions)`: the structure's samples; their bounding box divided into `nregions`^3
regions; in each region (repeated with `nsigma` 1, 1.1, 1.21, ... below 3 until at least 8 samples qualify) the
samples whose prior is at least `-prior` (0.6), whose 5 x 5 x 5 prior neighbourhood's smallest prior of the label is at
least 0.5, whose intensity is within 66..165 (one input) or 88..132, and whose 3 x 3 x 3 window is uniform within
`nsigma` class standard deviations (kept within 5 to 10 % of the centre) or has such a neighbour (the sample moves
there: FS-1461); then per input the region's histogram (bins by whole intensity, smoothed with sigma 2) and its highest
peak above bin 0 replace the samples' means; the samples' log probability (`GCAcomputeLogSampleProbability`, which
also maps each sample back to its prior point's voxel), ranked (`GCArankSamples`), outliers beyond 3 Mahalanobis
units removed (`GCAremoveOutlyingSamples`); the remaining samples in rank order (or the best one, "forcing use of
sample"); finally the atlas class means put back into them (`GCAfindPriorGC`).

**Shared means.** FreeSurfer's samples are copied by `memmove` of the struct, so a region's copies share their
`means` and `covars` arrays with the atlas samples they came from: the histogram peak written into a region's copy
is written into the atlas sample, and seen by every later copy of it. The replica's copies own their means; the two
agree because every path that reads a mean sets it first in the same call (the region's peak before the log
probability and the outliers; the class means, or for a sample whose label has no class at its prior point the same
call's peak, before `discard_unlikely_control_points`, the control-point volume and the normalization). The class
covariances put back equal the atlas sample's (`GCAfindAllSamples` took them from the same class).

`discard_unlikely_control_points`: per input the histogram of the structure's control points' values (`nint(value -
min)`, the volume's range), smoothed with sigma 2; the brightest peak (`HISTOfindLastPeak(7, 0.15)`, one input) or the
highest; its extent to 1 % of the peak; while the peak's mean ratio to the samples' means is outside 0.5..2 the
extent's bins cleared and the search repeated (at most 7 times); the extent limited to 88..132 (`-extra_norm` widens
it); the points outside it (with several inputs also those whose first input is outside 88..132) get label 0.

## 2. Defects (rules A to D; IDs FS-1461 to FS-1477, FS-1464 unused)

| ID | Class | What FreeSurfer does | larmorx |
|---|---|---|---|
| FS-1461 | c | `find_control_points` moves a non-uniform sample to its first uniform neighbour `(xk, yk, zk)` but adds `yk` to the slice (`zv += yk`, a typo for `zk`), so the sample lands on another voxel than the one found uniform; the region's histogram peak is taken there. Reached on every recorded head (and 53 of the probe's 88 cases). | Rule A: the neighbour found; `reproduce` FreeSurfer's voxel. On ds000005 the default's norm.mgz differs from FreeSurfer's at 60,803 of 1.48 M brain voxels by 1 (7 by 2), mean |d| 0.04 (with GLIBC-07). |
| FS-1462 | a | The region histogram has `(int)(max - min + 1)` bins but is indexed by the whole intensity; a volume whose minimum is above 0 (no mask: the synthetic heads' background is 2) writes past it. The official program then aborts (glibc's heap check, `CRASH 6`) in 9 of the probe's unmasked cases. | Default: the histogram grows to hold the value; `reproduce` drops the count (memory not owned). Skipped by the probe. |
| FS-1463 | a | A histogram without a peak: `hsmooth->bins[-1]` read in `discard_unlikely_control_points`; with several inputs a region whose histogram has no peak leaves the later inputs' means as an earlier region set them (never set at first). | 0 in both modes, noted; skipped by the probe. |
| FS-1465 | a/e | An option missing its value at the end of the arguments: `argv[argc]` (NULL): a name prints `(null)` before the usage message; `atof`/`atoi`/`MRIread` of NULL crash. | Default a clear error (status 1); `reproduce` FreeSurfer's. |
| FS-1466 | c | `GCAnormalizeSamplesOneChannel` of an odd extent: the smoothed field (down- and upsampled) is a voxel short and is extracted into a zero volume, so the last plane's bias is 0 before the last Gaussian. | Rule A: the last plane repeated; `reproduce` 0. |
| FS-1467 | a | `GCAregularizeConditionalDensities` indexes tables of `MAX_GCA_LABELS` (1000) by label. | Tables sized to the labels, both modes, noted. |
| FS-1468 | a | `-long` with `-seg`: the atlas is not read, `GCAregularizeConditionalDensities(NULL)` crashes. | Default skips the regularization; `reproduce` status 139. |
| FS-1469 | c | `-fsamples`' outlier mark is written at `gcas_region[i]` (the loop index) instead of `gcas_region[j]` (the ranked sample). | Rule A: the outlier's own voxel; `reproduce` FreeSurfer's. |
| FS-1470 | f | `-t2mask`/`-amask`'s "could not open T2 mask volume %s" prints `mask_fname`. | Rule A: the T2 volume's name. |
| FS-1471 | c | `-renorm`: a line after the first without two numbers keeps the previous ones (`sscanf` leaves them). | Rule B: a clear error; `reproduce` the previous numbers. |
| FS-1472 | a | Several inputs: "put the GCA means back" copies `ninputs (ninputs + 1) / 2` means into arrays of `ninputs` (and reads as many from the class); `-r`/`-long` points have one mean. | The means only, both modes, noted; skipped by the probe. |
| FS-1473 | a | An odd number of positional arguments: `ninputs = (argc - 2) / 2` reads one input more than there are outputs; the last output's name is `argv[argc]` (NULL): `MRIwriteFrame(mri, NULL)` crashes after the work. | Rule B: a clear error at the start; `reproduce` the run and status 139. |
| FS-1474 | a | An option missing two or more values reads `envp` past `argv`'s NULL. | Default a clear error; `reproduce` empty strings; skipped by the probe. |
| FS-1475 | a | `normalizeChannelFromLabel` (`-seg`/`-aseg`) of an odd extent reads its short field past its end (no extraction, unlike FS-1466's function). | Default the nearest voxel; `reproduce` the flat position (1000 past the field), as track C's FS-1388. |
| FS-1476 | a | `normalizeChannelFromLabel` of a type other than byte, short, unsigned short or float: `ErrorReturn(NULL)` then a crash. | Default a clear error; `reproduce` status 139. |
| FS-1477 | a | `-renorm`'s first line without two numbers: `f1`, `f2` never set (the probe's official run printed `rescaling Unknown from 1 --> 0`). | Rule B: a clear error; `reproduce` 0 and 0; skipped by the probe. |

Kept as FreeSurfer (rule C): `-debug_voxel` prints the node's coordinates as "prior"; `-p` (the control point
percentage) is printed and passed but unused; `-lh` removes the right hemisphere and `-rh` the left (FreeSurfer's
naming of "the hemisphere kept"); FreeSurfer re-reads and re-closes the mask for every input; the region statistics'
`vars` computed and unused. Not a defect (relay 62's probe): `-debug_voxel` without a control-point volume does not
crash (a linear transform's mapping never reads the volume it is given).

Found outside the program (not changed): `GCAread` of a text file (an LTA given as the atlas with an odd number of
arguments) prints FreeSurfer's two `MRI::Shape::Shape(): volume size must be greater than 0 in every dimension` lines
before crashing; the port's `gca_read` crashes without them (fs.gca's read.rs, tracks A/C: FS-749/FS-754 noted).

## 3. Threads (the user's rule of 2026-11-30)

FreeSurfer's OpenMP in this program's path: `MRIerode` and `MRIdilate` (the mask's closing and `-dilate`),
`GCAcomputeLogSampleProbability`'s ranges (a sum the program does not use), `MRIconvolve1d` of float sources (the
bias field is short: one thread). Its program-level loops (`find_control_points`, the bias fields, the Voronoi
diagram) are serial. The replica uses the library's threads where FreeSurfer has them (track C's relay 60 brings
`MRIerode`/`MRIdilate`'s), one answer for any count: the recorded step's outputs at 4 and 8 threads equal FreeSurfer's
(`time_ca_normalize.sh`'s comparisons, §5), the golden cases at 3 threads equal the official SHA-256.

## 4. Speed (relay 62, bit for bit)

The first port took 44 s on ds000005's recorded call (one thread); gdb samples (`validation/probes/fs-speed/sample.sh`):
the Voronoi diagram 40 %, `MRImean` (in `GCAhistoScaleImageIntensities`) 12 %, the value ranges 13 %,
`MRIcopyFrame`'s voxel-by-voxel copies of short volumes 5 %, the normalization's per-voxel calls 10 %. Changes, each
giving the same outputs (replays and the probe):

- `MRIbuildVoronoiDiagram` of a short field grows from its frontier (as the byte and float versions since relay 50:
  each pass's marks only go from NONE to TMP, its means read only MARKED voxels), interior voxels by fixed offsets,
  the control bytes read straight, `CONTROL_TMP` cleared in place.
- `MRImean` of a byte or short volume by running integer box sums: every window sum is a whole number below 2^24 in
  magnitude, which FreeSurfer's `float` sum holds exactly in any order, so the means are the same `float` quotients.
- The normalization's loops (`GCAnormalizeSamplesOneChannel`) on plain buffers; `MRIvalRange`/`MRIvalRangeFrame`
  computed once per pass (FreeSurfer computes them for each structure of an unchanged volume).
- `MRIcopyFrame`'s byte copy also for short volumes (track C's `arith.rs`, one line).

## 5. Results (relay 62)

- The 12 recorded steps (six classic, six v8 runs): `reproduce` 12/12 REPRODUCED (twice: the first port and after the
  speed changes); the default 12/12 differ (FS-1461 and GLIBC-07's `exp` in the histogram smoothing kernel), with
  their notices. Standard output identical to recon-all's log (ds000005 classic; the time line masked).
- The fs-canorm probe (`validation/probes/fs-canorm/check.py`, the official program through the oracle cache, one
  thread; from commit 3da1dba2): seed 1, 88 cases: 76 identical, 12 skipped (undefined in FreeSurfer: FS-1462,
  FS-1474, FS-1477, FS-615, FS-1463, FS-1472; 3 of them identical anyway), 0 different (a first run found the port's
  FS-1464 wrong: `-debug_voxel` without `-c` does not crash; dropped); seed 2, 108 cases: 85 identical, 23 skipped,
  0 different; the default differs only with a notice.
- Golden cases (5, the masked head): the official SHA-256 equals `reproduce`'s, on 1 and 3 threads.
- Speed on ds000005's recorded call, FreeSurfer and the port alternating in one box (other agents running): see the
  table below (medians of 3; outputs the same at every count).

| threads (both sides) | FreeSurfer (s) | port (s) | outputs |
|---|---|---|---|
| 1 | 33.1 (32.2, 34.7, 33.1) | 19.8 (19.7, 19.8, 21.9) | the same (norm.mgz, ctrl_pts.mgz without command lines) |
| 4 | 33.6 (40.4, 33.6, 33.5) | 20.7 (19.4, 20.7, 21.6) | the same |
| 8 | 33.3 (33.3, 32.6, 34.5) | 20.5 (20.5, 20.7, 19.5) | the same |

`validation/probes/fs-speed/time_ca_normalize.sh <larmorx-freesurfer> 3 1 4 8 -- ds000005-sub-01-classic <work>`
(log: `validation/probes/fs-speed/time-ca-normalize-r62.log`), 2026-12-13 02:22-02:31, beside track A's relay 66
and the clean room's relay 27 (load average 16-35 on 32 threads). The port's time is about 60 % of FreeSurfer's at
each count; FreeSurfer gains nothing from threads here (its parallel loops are a small share), nor does the port.
Memory (`tests/parity/test_memory_peak.py`, `MRI_CA_NORMALIZE_CASES`, one thread): 749.1 MiB (`reproduce`), 745.8
(default) against FreeSurfer's 688.2 (the allowance 765.0): the Voronoi diagram's working copies (the field and its
marks as full-size `float` and `int` arrays, where FreeSurfer holds one byte array) are the first place to save.

## 6. Relay 63: the spec, the open probe, memory, a crash of `-lh -rh`

- **The spec** `specs/mri_ca_normalize.md` (behaviour only, for the clean room; the atlas pieces this program adds,
  `normchan.rs`'s functions included, are stated there as behaviour: its §6.1, §6.4, §8, §10) and the **open probe**
  `validation/investigations/freesurfer-mri-ca-normalize-probe/` (its own atlas and heads written from the open specs,
  the official program through the oracle cache, a candidate in both modes; `--heads` on recorded heads).
- **`-lh -rh` crashed the replica** (the open probe's first run, case 46): with both hemispheres removed the white
  matter and cortex label histograms of the histogram scaling are empty, the highest peak is -1 and FreeSurfer reads
  `bins[-1]` (memory contents; the official program goes on and ends with status 0); the replica indexed past its
  array and panicked (status 101). fs.gca's `histoscale.rs` (track C's file) now reads such a bin as FS-22 (0 in both
  modes, noted); the case is counted, not compared.
- **The oracle cache keys a file argument by its content, not its spelling**: the probe's head cases with the transform
  spelled `talairach.lta` and `transforms/talairach.lta` (the same file) were served each other's entries, whose
  standard output prints the other name. The probe now puts each case's arguments into an `FS*` variable of the key
  (`FS_PROBE_ARGS`, which FreeSurfer does not read). The cache's follow-up of the same kind is open in the
  orchestrator's list.
- **Memory**: `MRIbuildVoronoiDiagram` (fs.filter's `norm.rs`, shared with `mri_normalize`, `mri_fill`,
  `mri_em_register -norm` and `GCAMinvert`) kept the source and the destination as full-size `float` arrays and the
  marks as `int`s (about 220 MB for a 256^3 field); it now keeps the destination's values in its own type, reads the
  source where needed and keeps the marks as bytes (FreeSurfer's one byte array), with the same bits:
  `fs_filter_official`'s 1,880 official hashes in debug and release, plain and under the AArch64 NaN emulation, on
  Windows x64, and the replays below. `mri_ca_normalize`'s peak on recon-all's call (`tests/parity/test_memory_peak.py`,
  one thread): 587.8 MiB with `reproduce`, 585.0 by default (749.1 and 745.8 before), against FreeSurfer's 688.2.
- **Speed after the change** (`validation/probes/fs-speed/time-ca-normalize-r63.log`, ds000005's recorded call, both
  programs alternating in one box, beside two other agents): medians 16.5 / 16.3 / 15.2 s against FreeSurfer's 32.8 /
  33.2 / 31.9 s at 1 / 4 / 8 threads, the same outputs at every count (relay 62: 19.8 / 20.7 / 20.5 s). The closed
  probe `validation/probes/fs-canorm/` again: seed 1 88 cases, 76 identical, 12 undefined, 0 different; seed 2 108,
  85, 23, 0. The record `docs/validation/freesurfer-mri-ca-normalize` redone from these runs.

## 7. Relay 64: a nonlinear morph (`.m3z`)

`mri_ca_normalize` takes a GCA morph in place of the linear transform (`TransformRead` of a `.m3z`, FreeSurfer's
"transform (lta/xfm/m3d)"); recon-all does not call it so, but every classic head has one
(`mri/transforms/talairach.m3z`). FreeSurfer's paths for a morph, all reached by the program:

- `GCApriorToSourceVoxelFloat` (gca.cpp 1236-1339), whose morph branch maps the prior point to the template voxel
  (`GCApriorToVoxelReal`: `mri_tal__`'s RAS-to-voxel times `prior_i_to_r__`, through `TransformWithMatrix`), passes it
  to `TransformSampleInverse` as `int`s (the C conversion of the `double`s: truncation; x86-64's `cvttsd2si` for NaN
  or values out of range) and **drops its status**: an invalid node's position is used, and the float function
  answers `NO_ERROR`; `GCApriorToSourceVoxel` then marks a point outside the volume (as `float`) and rounds it
  (`nint`). Used by `GCAcomputeSampleCoords`, `GCAcomputeLogSampleProbability` (per sample, where the linear case
  multiplies by one matrix), `GCAremoveOutlyingSamples`, `GCAtransformAndWriteSamples` (`-fsamples`, `-nsamples`,
  `-W`'s samples).
- `GCAsourceVoxelToPrior` (1052-1126): `TransformSample`, which reads the morph's inverse index volumes; they exist
  because `GCAcomputeSampleCoords`' `TransformInvert` made them (`GCAMinvert` on the input's grid) before any forward
  mapping. Used by `getGCAP` (`-fsamples`' prior frame), `GCAfindSourceGC` (the uniform regions of
  `find_control_points`), `copy_ctrl_points_from_volume` (`-r`, `-long`), the file control points' bias
  (`GCAnormalizeSamplesOneChannel`) and `-debug_voxel`.
- Every `TransformInvert` after the first finds the index volumes made and does nothing (`GCAMinvert` returns).

The replica: fs.gca's new `p2s.rs` (`PriorToSource`: the linear rows or the morph; `prior_to_source`, what every
mapping function does first; the morph's `GCAcomputeLogSampleProbability`), taken by `normchan.rs`' sample coordinates
and track C's `samplesio.rs` (its five mapping functions; the linear bits unchanged), and `control.rs`' source classes
through the morph. No new defect: the dropped status of an invalid node is FreeSurfer's design for a morph (rule C:
kept; the node's position is still the morph's best estimate there).

Results (2026-12-15, the replica from 1afe3fe2):

- ds000005 classic with its morph (recon-all's call otherwise): standard output, `norm.mgz` and `ctrl_pts.mgz`
  identical to the official program's (`reproduce`); FreeSurfer 54 s, the replica 33 s at one thread (the first run).
- The open probe's morph cases (`validation/investigations/freesurfer-mri-ca-normalize-probe/`, `--heads`, 1007 to
  1016: recon-all's call on the six classic heads, and on ds000005 `-n 2`, `-fsamples`, `-nsamples`,
  `-debug_voxel`): 10/10 identical with `reproduce`; the default 2 identical, 8 with notices (FS-1461, FS-1469,
  FS-225: the morph file's first bytes tried as a GE Signa header while its type is identified, GLIBC-07).
- The linear call unchanged: the 12 recorded steps REPRODUCED with `reproduce` (the default 12 differ by FS-1461 and
  GLIBC-07, as before); the closed probe `validation/probes/fs-canorm/` seed 1 (88 cases: 76 identical, 12
  undefined, 0 different) and seed 2 with 20 combinations (88: 72, 16, 0).
- The closed probe with five morph lines in its prelude (recon-all's call, `-fsamples`/`-nsamples`, the float input
  with `-n 2`, `-debug_voxel`, `-f`'s control points; `morph.m3z`: the probe atlas's 8^3 nodes moved as `init.lta`'s
  inverse and by eighths of a voxel): seed 1 93 cases (81 identical, 12 undefined, 0 different), seed 2 with 40
  combinations 113 (90, 23, 0). Golden: 7 cases (two through the morph), the official SHA-256 `d14150f0...` equal to
  `reproduce`'s at 1 and 3 threads; the default `34ff983d...`.
- Speed through ds000005's morph (`time_ca_normalize.sh` with `XFORM=talairach.m3z`, both programs alternating in
  one box, beside track A's relay 70 and track E's relay 32; `validation/probes/fs-speed/time-ca-normalize-morph-r64.log`):
  medians FreeSurfer 55.0 / 52.2 / 51.5 s, the replica 33.5 / 30.1 / 29.7 s at 1 / 4 / 8 threads, the outputs the
  same at every count. FreeSurfer's morph call takes about 20 s more than its linear one, the replica's about 14 s
  more (not profiled; the work the linear call does not have is mainly the morph's inverse index volumes, made once
  on the input's 256^3 grid by `GCAMinvert`: a Voronoi diagram and 50 soap-bubble passes per index volume).
- Memory through the morph (`tests/parity/test_memory_peak.py`'s `morph` case, one thread): 1347.5 MiB with
  `reproduce`, 1347.1 by default, against FreeSurfer's 1417.1 (the linear call 587.8 / 587.4 against 688.2).
- Track C's functions that now map through `p2s.rs` keep their bits: `mri_em_register`'s golden cases and its
  replays on ds000005 (classic and v8, three steps, `reproduce`, 8 threads) REPRODUCED.
