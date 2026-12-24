# fs.filter's clean room: what black-box runs showed (unrestricted)

The clean room of FreeSurfer 8.2.0's volume filters (`crates/larmorx-fs-core/src/filter/`, queue items C3.1-42 to 44) was written from
[`specs/freesurfer-filter.md`](../../specs/freesurfer-filter.md) alone and checked only against black boxes: the prebuilt probe `fs_filter_probe`
(FreeSurfer's compiled library) through the open folder
[`validation/investigations/freesurfer-filter-probe/`](../../validation/investigations/freesurfer-filter-probe/README.md). Nothing here comes from
FreeSurfer's source; this file is open to everyone. The comparison's table, the timings and how to run both:
[`validation/investigations/freesurfer-cleanroom-filter/`](../../validation/investigations/freesurfer-cleanroom-filter/README.md).

## Beyond the spec's text

- **The Voronoi diagram stops** (§24) by the voxels that *got a value* in a layer: the count of "every voxel outside the control points" starts from
  the voxels whose control value is 0, and a voxel marked `CONTROL_TMP` in the control volume from the start that has no marked neighbour in its layer
  (it keeps its value) is not counted; a layer in which no voxel got a value is the last one, also when a waiting voxel was in it.
- **The soap bubble's change** (§24): the *work value* is the one before the pass (in the first pass the copy made before the first
  means). `|sum / 27.0 - value|` in double, then `float`: 72 of 72 stopping decisions with the limit at that number and at the next `float`.
- **Diagnostics of both** (`DIAG_SHOW` and `DIAG_VERBOSE` together): the diagram prints `Voronoi: <n> voxels assigned, <n> remaining, <n> visited.` a layer
  on standard error (six blanks at the end for a 16-bit volume) and an empty line after the last; the bubble `soap bubble iteration <i> of <n>`
  a pass on standard error, the float one also `iter <i>: max change <%f>` on standard output.
- **`clustPruneBySize`** gives an empty list, not `NULL`, when no cluster stays; `clustPruneByDistance` gives `NULL`.
- **`MRIcomputeClassStatisticsSeg`** returns 1 when a class has no voxel, 0 otherwise.
- **The gentle search** (`MRInormGentlyFindControlPoints`, §26): the excluded voxels are skipped in its second search too.
- **`MRI3dUseLabelControlPoints`** returns 0, not the number of points; the line `volume size (...)` is an error's line (standard error), as the
  rejected points' message before it.
- **`MRIthickenThinWMStrands`**'s last line, `<n> segments, <total> filled`: the total leaves the planar holes out. Its error `invalid x,y,z!` ends with a
  newline, and the walk goes on with the segment's next voxel.
- **`MRIsegmentToImage`** and **`MRIsegmentFill`**: their `invalid segment #<s>` has no newline.
- **`MRIstd`** without a destination makes a volume of one frame, whatever the source has.
- **`MRIsobel`**'s x derivative: "the first sum" and "the second" are the sums of the volume's columns 0 and 1, "the others" those from column 2 on
  (each column's sum is made once and used by the two voxels beside it).

## What makes the filters fast

One call each on a head of 256 x 256 x 256 voxels, against FreeSurfer's function on the same volume: the table of the investigation's README. What bounds
each one now:

- **arithmetic**: the window means and deviations, the convolutions with long kernels, the planes of least variance, the border classification, the diagram's
  means (a sum in single precision keeps its order, so its additions wait for one another);
- **memory**: the Sobel derivatives, the short convolutions, the smoothing's division, the soap bubble's passes (each new page of a result, 64 MiB of
  floats, costs its first touch);
- **one thread**: the distance maps (the queue's order decides the distances), the segments' scan, the strands (one after another in the same volume), the
  histograms of the normalisation.

## Memory in pages of 2 MiB (2026-12-23)

A result's memory is given by the system when it is first written, 4 KiB at a time; the short filters and the readers spent more time there than computing.
`larmorx_core::pages` asks Linux for pieces of 2 MiB for every whole-volume list (one audited system call; the user's decision of 2026-12-23); elsewhere, and
where the system refuses, nothing changes. The same program before and after, one head of 256 x 256 x 256 voxels, 1 / 4 threads, ms (first estimates, a load
of about 25 beside them); the peak memory of a read is the same (71.9 against 71.7 MB, 21.5 against 21.2 MB):

| | before | after |
|---|---|---|
| `aseg.mgz` read (64 MiB of integers) | 45 / 18 | 18 / 13 |
| Sobel derivatives | 211 / 79 | 80 / 34 |
| Gaussian smoothing of floats | 95 / 36 | 56 / 19 |
| smoothing of `MRIgaussianSmooth` | 284 / 142 | 233 / 87 |
| window means (5) | 448 / 134 | 398 / 101 |
| soap bubble, 30 passes | 1103 / 472 | 817 / 374 |
| distance map | 710 / 616 | 529 / 439 |
| thin strands | 718 / 584 | 522 / 525 |
| Voronoi diagram | 1723 / 622 | 1570 / 490 |
