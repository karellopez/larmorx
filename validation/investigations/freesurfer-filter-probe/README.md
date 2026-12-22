# FreeSurfer 8.2.0's volume filters, as a black box (what mri_segment, mri_normalize and mri_fill use)

The probe behind the **(observed)** marks and the open validation plans (§41 onwards) of
[`specs/freesurfer-filter.md`](../../../specs/freesurfer-filter.md): the Gaussian kernel and the convolutions, the white-matter
border classification, the non-parametric classification, the connected segments, the planes of least variance and the thin
strands (`mri_segment`'s); the distance maps, the Gaussian smoothing, the Sobel derivatives, the Voronoi diagram, the soap
bubble and the intensity normalisation (`mri_normalize`'s); the connected components (`mri_fill`'s). **Open to the clean-room
implementer of that spec**: the files here hold only calls of FreeSurfer's functions by name, the reading and printing of
their arguments, results and the structures' fields, and a comparison loop; no FreeSurfer code, nothing written from its
source. The implementer runs the prebuilt probe and the loop; building the probe reads the unit oracle's build tree, which
is closed to FreeSurfer's clean-room implementers, so they never build it.

| File | What it is |
|---|---|
| `fs_filter_probe.cpp` | the commands below; the rest of the probe (the batch, the child processes, every encoding) is the fs.volume probe's source, included whole ([`../freesurfer-volume-probe/`](../freesurfer-volume-probe/README.md)): its own commands work here too |
| `build.sh` | builds it with the fs.volume probe's build: `build.sh <workspace> <output>` (the spec writer's or the orchestrator's step) |
| `compare.py` | the comparison loop: the cases of this module; the loop itself is the fs.volume probe's `compare.py`, imported from its folder; `list`, `refs`, `compare` |

The prebuilt probe: `<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_filter_probe` (its build in that folder's
`BUILD_INFO.txt`, for the orchestrator's check); its guard runs use `guard_malloc.so` beside it. Run it from that path when
checking the hashes the spec records.

## Running it

`fs_filter_probe batch <file>`: the fs.volume probe's batch, prefixes (`@<seconds>`, `+gdiag=<hex>`, `+gdiagno=<n>`,
`+env=<NAME>=<value>`, `+gxyz=<x>,<y>,<z>`) and lines (`<result> | <standard output> <standard error>`, `EXIT`, `CRASH`,
`TIMEOUT`; its README, "Running it"). A candidate is a program that takes the same commands.

```sh
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 8 python -P \
  validation/investigations/freesurfer-filter-probe/compare.py refs \
  --probe <workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_filter_probe --scratch <scratch>/filter
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 8 python -P \
  validation/investigations/freesurfer-filter-probe/compare.py compare \
  --probe <workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_filter_probe \
  --candidate <the candidate> --scratch <scratch>/filter --mode reproduce   # then --mode fix
```

One scratch folder per run (the probe writes files into its working folder). Every run of the loop starts without
address-space randomization and names the batch relative to the working folder, so the hashes depend on neither.

## Encodings

Those of the fs.volume probe (its README, "Encodings": **W** a working volume, **D** a destination, a volume printed, a result
printed). Added here:

| Kind | Form |
|---|---|
| B, a volume | a W, or `b S W`: the W whose buffer's bytes are then the string S from the start (little-endian numbers of the volume's type, columns fastest, then rows, slices, frames). Every volume of a command here is a B, those of a D too |
| K, weights | n, then n floats |
| KV, a kernel volume | `g sigma max_len` (`MRIgaussian1d`'s), or a B |
| a list of clusters (printed) | `null`, or the count, then per cluster: its members, the largest member's place, its value, the voxel size, the members' columns, rows, slices (32-bit integers, one string each) and, with a transform, their x, y, z (floats, likewise) |
| a segmentation (printed) | `null`, or the count, the table's length, then per segment: its area (float), voxels, label, scan flag, centroid (3 floats), bounds `x0 x1 y0 y1 z0 z1`, ignore flag, and its voxels in order as one string of 16-bit little-endian `x y z` |
| CP, control points | `none`; `f S`: the text S in a file, `MRI3dUseFileControlPoints` (prints its value, then `control.edited.dat` up to its `written by`, or `nofile`); `l n (x y z)×n`: a label of n points in voxel coordinates (floats), `MRI3dUseLabelControlPoints` (prints its value) |

## Commands

The spec's sections in brackets.

| Command | Calls | Prints |
|---|---|---|
| `g1d f i` | `MRIgaussian1d(sigma, max_len)` [§9] | the volume |
| `cv1`, `cvb`, `cvs`, `cvi` `B D K i i i` | `MRIconvolve1d`, `...Byte`, `...Short`, `...Int` (the axis, the source's and the destination's frame) [§9] | the result |
| `cvg B D KV` | `MRIconvolveGaussian` [§9] | the result |
| `mbv B D` | `MRImarkBorderVoxels` [§14] | the result |
| `bcv B B i i i i` | `MRIborderClassifyVoxel` (intensities, labels; the window, the voxel) [§14] | its value, `pw`, `pg` |
| `rcl B B D f f i` | `MRIreclassify` (intensities, labels, destination: `other` the labels; `wm_low`, `gray_hi`, the window) [§14] | its value, the destination, the labels when they are not it |
| `ccs B B f f` | `MRIcomputeClassStatistics` (`gray_low`, `gray_hi`) [§14] | its value, the white mean and deviation, the gray ones (unset 7.0) |
| `rwc B B i D` | `MRIreclassifyWMCtxNonPar(norm, seg, nitersmax, D)` (`self` the segmentation, `other` the intensities) [§20] | the result |
| `amb B B same\|B d d i i` | `MRIclassifyAmbiguousNonPar(norm, seg, statseg, Qwm, Qctx, NdilWM, NdilCtx)` [§20] | the volume, the texts of `wm.pdf.dat` and `ctx.pdf.dat` |
| `sgm B f f op...` | `MRIsegment(B, lo, hi)`, then the operations in turn [§22] | each operation's value, then the segmentation |
| `mxs B f f op...` | the same with `MRImaxsegment` | the same (the loop masks the process's memory use in its messages, and never caches its runs) |
| `clu B B\|null i f f i f i X op...` | `clustGetClusters` (the volume, the mask, the frame, `thmin`, `thmax`, `thsign`, `minsize`, `AllowDiag`, the transform `X`: `null`, or `m` and 16 floats row by row), then in turn `pds f` (`clustPruneByDistance`), `psz f f` (`clustPruneBySize`: the voxel size, the threshold), each replacing the list when it gives one, `vol B\|self i i` (`clustClusterList2Vol`: the template, the frame, `ValOption`) [§19] | the list; per operation the count and the list, or the volume |
| `isl B d i D`, `hol B d i d D` | `MRIremoveVolumeIslands(B, thresh, nKeep, D)`, `MRIremoveVolumeHoles(B, thresh, nKeep, FillVal, D)` [§19] | the result |
| `cvr f f i f...` | `clustValueInRange` of each value (`thmin`, `thmax`, `thsign`) [§19] | an answer each |
| `plv B i n (i i i)×n` | `MRIcentralPlaneOfLeastVarianceNormalVoxel` (the window) at n voxels [§39] | n directions |
| `pmd B i n (i f f f)×n` | `MRIcpolvMedianAtVoxel` (the window) of n directions and points | n medians |
| `pcv B B i f f f n (i i i)×n` | `MRIcpolvMedianCurveVoxel` (intensities, labels; the window, the length, `gray_hi`, `wm_low`) at n voxels | n labels |
| `pcs B B i f f f` | `MRIcpolvMedianCurveSegment` into a new volume (the same) | the result |
| `isg B null\|B f f f` | `MRIintensitySegmentation` without a mask (the labels; `wm_low`, `wm_hi`, `gray_hi`) | the result |
| `msk B B D` | `MRImaskLabels` (the mask) | the result |
| `ris B i i` | `MRIremoveIslands` into a new volume (the window, the threshold) | the result |
| `pmw B i n (i i i)×n` | `MRIcpolvMaxWhiteAtVoxel` (the window) at n voxels | n directions |
| `paq B i n (i i i i)×n` | `MRIcpolvAllQuadrantsFilled` (the window) at n voxels, each with its direction | n answers |
| `thk B B i i f` | `MRIthickenThinWMStrands(T1, B, B, thickness, nsegments, wm_hi)` | the result (`self`) |
| `css B B` | `MRIcomputeClassStatisticsSeg(norm, seg)` [§39] | its value, the white mean and deviation, the cortex's (unset 7.0) |
| `dtr`, `edm` `B D i f i null\|B` | `MRIdistanceTransform`, `MRIextractDistanceMap` (the label, the largest distance, the mode, the mask) [§2, §6] | the result |
| `gsm B D d i` | `MRIgaussianSmooth` (the deviation, the norm flag) [§10] | the result |
| `gsn B D d d d` | `MRIgaussianSmoothNI` (the three deviations) | the result |
| `sob B null\|B null\|B` | `MRIsobel` (the gradient's and the magnitude's volumes) [§13] | the result (`self` the gradient's, `other` the magnitude's), then each given volume |
| `mea B D i`, `std B D null\|B i` | `MRImean`, `MRIstd` (the means; the window) [§11] | the result |
| `vor B B D` | `MRIbuildVoronoiDiagram` (the control volume) [§24] | the result, the control volume |
| `sbb B B D i f` | `MRIsoapBubble` (the passes, the smallest change) [§24] | the result, the control volume |
| `nin B i i i i f` | `MRInormInit` (windows above and below, their size, the white matter, sigma) [§26] | its value, the window counts, the white matter, sigma, the gradient, each window's six numbers |
| `nrm B D i i i i f` | `nin`, then `MRInormalize(B, D, it)` [§28] | `nin`'s, then the result |
| `fcp B CP f f f null\|B i i null\|B` | `MRInormFindControlPoints` (white matter, above, below; the control volume; which, the scan type; the excluded voxels) [§28] | CP's, then the result |
| `gcp B CP f f f null\|B null\|B` | `MRInormGentlyFindControlPoints` [§26] | the same |
| `afc B null\|B CP i i` | `MRInormAddFileControlPoints(control, value, volume)`, as often as the last number says [§26] | CP's, each count, the control volume |
| `bbi B B f` | `MRIbuildBiasImage` (the control volume, sigma) [§26] | the result, the control volume |
| `n3d B orig\|B CP f D f f i i f i null\|B` | `MRI3dNormalize(orig, src, wm, D, above, below, only_file, prune, sigma, scan_type, excluded)` [§28] | CP's, then the result |
| `n3g B null\|B CP f D f f i f null\|B` | `MRI3dGentleNormalize(src, bias, wm, D, above, below, only_file, sigma, excluded)` [§26] | CP's, the result, the source when it is not the destination |
| `abc B B D f` | `MRIapplyBiasCorrectionSameGeometry` (the bias; the target) [§26] | the result |
| `hsl B D f f` | `MRInormalizeHighSignalLowStd` (sigma, the white matter) [§30] | the result |
| `hsc B null\|B` | `MRInormFindHighSignalLowStdControlPoints` [§30] | the result |
| `rmh`, `lc6`, `l18` `B` | `RemoveHoles`, `GetLargestCC6`, `GetLargestCC18` [§15] | the volume |

The operations of `sgm`: `dil self\|B` (`MRIsegmentDilate`), `dth self\|B self\|B i i` (`MRIsegmentDilateThreshold`: the
binary volume, the thresholded one, the limits), `rms i` (`MRIremoveSmallSegments`), `ers self\|B i` (`MRIeraseSmallSegments`; its
value, the volume), `img i D` (`MRIsegmentToImage`; the result), `fil i D f` (`MRIsegmentFill`; the result), `val i f`
(`MRIsetSegmentValue` in the segmented volume; its value, the volume), `max` (`MRIsegmentMax`), `mxn`
(`MRIfindMaxSegmentNumber`), `ign i` (sets a slot's ignore flag; `noslot` past the table), `clr`
(`MRIsegmentClearIgnoreFlags`), `cmp` (`MRIcompactSegments`), `put` (prints the segmentation).

## The licence check

FreeSurfer's licence check prints the licence file's lines at a diagnostic level above 0 once it finds the file. Of the commands
here `bbi`, `ccs`, `hsc`, `hsl`, `n3d`, `n3g`, `sbb`, `thk` and `vor` can reach it (they can write volumes; `licence_reach.py` of the
fs.volume probe, after each build): the loop refuses a level above 0 on them, as on the fs.volume probe's own, and any line that sets
`FREESURFER_HOME`, `FS_LICENSE` or `DIAG_NO`.

## Results (the reference machine: glibc 2.35, Linux 6.8, x86-64)

- Relay 42 (2026-12-22), the prebuilt probe from `0e6c8d87` (`7354c7ca...`): `mri_segment`'s seven groups (1,978
  calls, 106 memory or crash lines, 2 exits), `mri_normalize`'s six (1,349 calls, 27 and 2) and `mri_fill`'s one (341
  calls, 0) in five passes at seed 7 that agree on every group (the cache refreshed, twice from it, twice without it);
  seed 13 without the cache (the spec's §41.2, §42.2 and §43); the probe as its own candidate: all 3,668 lines
  identical in either mode (logs `oracles/logs/fs-filter-probe-r42-2026-12-22.log` and
  `...-r42-frules1-2026-12-22.log`). The first five passes disagreed on `frules1`: a median over a window of even
  width reads memory FreeSurfer never wrote (FS-1217), and four runs agreed on it by chance; the cases of even width
  were taken out of `pmd`'s fixed ones and the group's passes made again.
- Relay 43 (2026-12-23), the prebuilt probe from `203d43ef` (`0ad48760...`: the volume clusters, islands, holes): four new groups (769 calls, no
  memory line, no exit: the spec's §44) in five passes at seed 7 that agree; seed 13 without the cache; the probe as its own candidate: every
  line identical in either mode (log `oracles/logs/fs-filter-probe-r43-2026-12-23.log`).
- `licence_reach.py` on this build: the list above.
