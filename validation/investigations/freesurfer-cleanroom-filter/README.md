# fs.filter's clean room against FreeSurfer 8.2.0, as a black box

larmorx's clean room of FreeSurfer's volume filters (`crates/larmorx-fs-core/src/filter/`, written from [`specs/freesurfer-filter.md`](../../../specs/freesurfer-filter.md)
alone: what `mri_segment`, `mri_normalize`, `mri_fill`, `mri_binarize` and `mri_watershed` use, its plans §41 to §44) compared with the prebuilt probe of the open folder
[`../freesurfer-filter-probe/`](../freesurfer-filter-probe/README.md) (FreeSurfer 8.2.0's library as the official build compiles it). The probe is only run, never built.
What the comparison showed beyond the spec's text: [`docs/findings/fs-filter-clean-room.md`](../../../docs/findings/fs-filter-clean-room.md).

| Path | What it is |
|---|---|
| `candidate/` | `fs-filter-candidate batch <file>`: the probe's commands and print forms over the clean room (its own Cargo workspace, a validation tool outside larmorx's build); `LARMORX_FILTER_THREADS` sets the filters' threads (the answers do not depend on them). `fs-filter-candidate time <function> <folder> <times> <threads>...` times one filter |
| `speed/speed.py` | the filters' time on a head's volumes, beside FreeSurfer's functions (its docstring holds the calls) |
| `../../../crates/larmorx-fs-core/tests/volume_cmd/filter.rs` | the commands themselves, which the golden cases (`tests/golden_filter.rs`) run too |

## Running it

```sh
(cd candidate && cargo build --release)
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 8 python -P \
  validation/investigations/freesurfer-filter-probe/compare.py compare \
  --probe <workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_filter_probe \
  --candidate <target>/release/fs-filter-candidate --scratch <scratch>/filter --mode reproduce --seed 7   # then fix
```

## Results (2026-12-23)

Calls, then identical / FreeSurfer did not finish / memory / defect corrected / **unexplained**, with the seed 7:

| Group | Sections | Calls | reproduce | fix |
|---|---|---|---|---|
| `fgau` | §9 | 500 | 454 / 35 / 11 / 0 / **0** | 280 / 35 / 16 / 169 / **0** |
| `fbdr` | §14 | 240 | 240 / 0 / 0 / 0 / **0** | 240 / 0 / 0 / 0 / **0** |
| `fnpr` | §20 | 150 | 149 / 0 / 1 / 0 / **0** | 149 / 0 / 1 / 0 / **0** |
| `fseg` | §22 | 260 | 259 / 1 / 0 / 0 / **0** | 229 / 1 / 0 / 30 / **0** |
| `fpol` | §39 | 260 | 260 / 0 / 0 / 0 / **0** | 260 / 0 / 0 / 0 / **0** |
| `fthk` | §39 | 70 | 70 / 0 / 0 / 0 / **0** | 59 / 0 / 0 / 11 / **0** |
| `frules1` | §9 to §39, fixed | 498 | 473 / 3 / 21 / 1 / **0** | 429 / 3 / 39 / 27 / **0** |
| `fmap` | §2 to §6 | 260 | 250 / 9 / 1 / 0 / **0** | 209 / 9 / 1 / 41 / **0** |
| `fsmo` | §10, §11, §13 | 260 | 257 / 3 / 0 / 0 / **0** | 247 / 3 / 0 / 10 / **0** |
| `fvor` | §24 | 240 | 240 / 0 / 0 / 0 / **0** | 200 / 0 / 0 / 40 / **0** |
| `fnm1` | §26 | 150 | 138 / 0 / 0 / 12 / **0** | 138 / 0 / 0 / 12 / **0** |
| `fnm2` | §28, §30 | 90 | 84 / 2 / 0 / 4 / **0** | 74 / 2 / 0 / 14 / **0** |
| `frules2` | §2 to §30, fixed | 349 | 329 / 5 / 6 / 9 / **0** | 310 / 5 / 6 / 28 / **0** |
| `fcmp` | §15 | 341 | 341 / 0 / 0 / 0 / **0** | 341 / 0 / 0 / 0 / **0** |
| `fmxs` | §22, the largest | 120 | 120 / 0 / 0 / 0 / **0** | 120 / 0 / 0 / 0 / **0** |
| `fclu` | §19 | 240 | 240 / 0 / 0 / 0 / **0** | 237 / 0 / 0 / 3 / **0** |
| `fisl` | §19 | 240 | 240 / 0 / 0 / 0 / **0** | 240 / 0 / 0 / 0 / **0** |
| `frules4` | §19, §22, fixed | 169 | 169 / 0 / 0 / 0 / **0** | 169 / 0 / 0 / 0 / **0** |

Every group with four seeds (the same columns):

| Seed | Calls | reproduce | fix |
|---|---|---|---|
| 7 | 4,437 | 4313 / 58 / 40 / 26 / 0 | 3931 / 58 / 63 / 385 / 0 |
| 13 | 4,437 | 4316 / 52 / 46 / 23 / 0 | 3909 / 52 / 72 / 404 / 0 |
| 101 | 4,437 | 4320 / 51 / 46 / 20 / 0 | 3924 / 51 / 68 / 394 / 0 |
| 909 | 4,437 | 4319 / 55 / 43 / 20 / 0 | 3944 / 55 / 63 / 375 / 0 |

In `reproduce` the lines counted as corrected are those the loop allows in both modes; but for the number in the rejected control points' message, which FreeSurfer was never given (FS-595), they
are the same too, except where FreeSurfer reads or writes outside its memory: a curve of 201 positions (FS-1216), a point of the file outside the volume in the pruning (FS-588), fewer than 7 windows above the origin (FS-591).

On 3 threads: the same lines (every group, seed 7, `reproduce`); the golden cases run on 1 and 3 threads and in every vector width of the machine.

## Speed (a first estimate: the machine ran other jobs, load 30 to 45)

One call on a head of 256 x 256 x 256 voxels (ds000005 sub-01's `brain.mgz`, `norm.mgz` as floats, `wm.seg.mgz`), milliseconds. FreeSurfer: the probe's processor time for the call less that of a call on the same volumes that does nothing, one
thread. larmorx: the function's wall time, the best of five.

| Function | FreeSurfer, 1 thread | larmorx, 1 | 4 | 8 threads | times faster at 1 |
|---|---|---|---|---|---|
| `MRIconvolveGaussian`, bytes, sigma 0.25 (`mri_segment`'s) | 686 | 87 | 49 | 29 | 8 |
| the same, floats, sigma 1 | 331 | 114 | 50 | 56 | 3 |
| `MRIgaussianSmooth`, 2 mm | 12,877 | 338 | 199 | 133 | 38 |
| `MRImean`, 5 x 5 x 5 | 5,794 | 592 | 163 | 102 | 10 |
| `MRIsobel`, the gradient | 11,792 | 233 | 103 | 90 | 51 |
| `MRImarkBorderVoxels` | 1,047 | 32 | 16 | 16 | 33 |
| `MRIreclassify`, 5 x 5 x 5 | 8,381 | 1,201 | 347 | 221 | 7 |
| `MRIcpolvMedianCurveSegment`, 5 x 5, 3 mm | 7,680 | 1,638 | 469 | 252 | 5 |
| `MRIthickenThinWMStrands`, 20 segments | 25,329 | 934 | 903 | 896 | 27 |
| `MRIsegment` | (within the noise) | 34 | 34 | 33 |  |
| `MRIdistanceTransform`, 10 voxels outside | 2,798 | 753 | 727 | 766 | 4 |
| `MRIbuildVoronoiDiagram`, white matter's points | 15,025 | 2,063 | 1,434 | 1,255 | 7 |
| `MRIsoapBubble`, 30 passes (before the passes were made together, 2026-12-23) | 5,208 | 1,630 | 659 | 704 | 3 |
| `MRInormGentlyFindControlPoints` | 614 | 106 | 113 | 106 | 6 |
| `MRInormFindControlPoints` | 7,980 | 418 | 457 | 432 | 19 |
| `MRI3dNormalize` with the pruning | 33,302 | 4,343 | 3,176 | 3,318 | 8 |
| `GetLargestCC6` | 624 | 19 | 9 | 10 | 33 |
| `MRIremoveVolumeIslands` | 4,115 | 98 | 86 | 101 | 42 |

FreeSurfer runs `MRIconvolve1d` into floats, the matrix smoothing and the float soap bubble's passes on several threads too (the spec's §41.1, §42.1); the probe runs one.

## Beside the open comparison (2026-12-23)

Three small programs that run the probe and the candidate on lines of their own (their first lines say how):

- `wide_rows.py`: the soap bubble and the Voronoi diagram on rows of up to 200 voxels, NaNs and infinities among them, on 1 and 3 threads: 300 of 300 lines the same.
- `told_voxel.py`: the control points' searches with a diagnostic voxel drawn for each line: seeds 7, 13, 101 and 40117, 610 lines: 593 the same, 17 where FreeSurfer crashes or reads outside a volume.
- `seven_tenths.py`: volumes whose voxel has a probability of exactly the single-precision 0.7: searched at more scales by both.
