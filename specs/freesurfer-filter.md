# FreeSurfer 8.2.0's volume filters: behaviour spec (`fs.filter`)

Written by the replica author of queue items 3.1-42 to 3.1-44 as their spec writer
(`docs/porting-guide.md` §1): behaviour, maths, conventions, messages and the validation plan, from
FreeSurfer 8.2.0's source and the official build's outputs, never code or routines. A clean-room
implementer writes the clean room from this file's ready sections, black-box runs of the official programs and of
the open probe (`validation/investigations/freesurfer-filter-probe/`, §41),
`specs/freesurfer-mri.md` (the structure these functions work on), `specs/freesurfer-volume.md` (the
voxel functions they call) and the cited standards.

**Made ready for the clean room section by section** by the spec finisher (FreeSurfer's foundations, track E), in the
order the volume programs need them, **by its relay 42 (2026-12-22)**: **§9, §14, §20, §22 and §39** (what
`mri_segment` uses, plan §41), **§2 to §6, §10, §11, §13's Sobel derivatives, §24, §26, §28 and §30** (what
`mri_normalize` uses beside them, plan §42) and **§15** (`mri_fill`'s, plan §43), on one open probe (§41.1), the
sections read through and checked as models against the probe's lines; **by its relay 43 (2026-12-23)**: **§19** (the
clusters, islands and holes: `mri_binarize`'s `--remove-islands` and `--fill-holes`) and §22's largest segment
(`mri_watershed`), plan §44, the same way. §1 holds for all of them, and §8 lists every
defect. Only the sections named here are ready: the others are the replica author's text, and their plans (§7, §16,
§18, §21, §25, §27, §29, §31, §34, §36, §38) name the replica's closed probe (`validation/probes/fs-filter/`), which a
clean room never opens. **Whoever implements it must not open** what `specs/freesurfer-io.md`'s header lists.

Status: **parts 1 to 8**, and §32. Part 1 (§1-8): the fast-marching distance maps `MRIextractDistanceMap`
and `MRIdistanceTransform`. Part 2 (§9-17): the Gaussian kernel, the one-dimensional and separable
convolutions, the matrix Gaussian smoothing, the window means and standard deviations, the pyramid
reductions, the Sobel derivatives, the divergence and Laplacian, the white-matter border
classification, the connected components and the global Sobel tables `sx`, `sy`. Part 3 (§17-18):
the frame functions (`fMRI*`, `MRIframe*`, `MRIvol*`, `MRIconjunct`, `ASLinterpMatrix`). Part 4
(§19-21): the volume clusters (`clust*`, `MRIremoveVolumeIslands`, `MRIremoveVolumeHoles`) and the
non-parametric white matter and cortex classification (`MRIreclassifyWMCtxNonPar`,
`MRIclassifyAmbiguousNonPar`). Part 5 (§22-25): segments, flooding, the Voronoi diagram and the
soap bubble. Part 6 (§26-27): the intensity normalisation without histograms (the spline
normalisation, the windows, the peak check, the control-point searches and files, the bias image,
the gentle normalisation, the bias correction). Part 7 (§28-29): the normalisation's histogram
steps (`MRInormFillHistograms`, `MRInormalize`, `MRInormFindControlPoints`, `MRI3dNormalize`).
Part 8 (§30-31): the high-signal normalisation (`MRInormFindHighSignalLowStdControlPoints`,
`MRInormalizeHighSignalLowStd`). §32: `MRIcountCSFInNbhd`. Part 12 (§39-40): the planes of least
variance and the thin strands `mri_segment` uses (`utils/mripolv.cpp`) and
`MRIcomputeClassStatisticsSeg`. Not yet: the surface flood functions. The 2-D image reductions (`ImageConvolve1d`,
`ImageReduce`, `ImageReduce1d`) are specified with the images in `specs/freesurfer-io.md`.

## 1. Conventions

- Those of `specs/freesurfer-mri.md` §1 (x86-64 single-precision arithmetic, its NaNs: a NaN made
  from numbers is the default NaN `0xffc00000`, a NaN operand is passed on quieted, of two NaN
  operands the one named first below; messages).
- A voxel `(x, y, z)` of a volume of `w x h x d` is the `((z h + y) w + x)`-th voxel of frame 0;
  "the next voxel in memory" of `(x, y, z)` is the one after it in that order (the first voxel of
  the next row when `x = w - 1`).
- A value *truncates* or *rounds to an integer* as C's `(int)` and `(int)round(v)` do on x86-64:
  `round` halves away from zero; a NaN or a value at or beyond 2^31 in magnitude (after rounding)
  gives -2147483648 (FS-542 below: the default clamps to the range's end, NaN to 0, and notes it).
- `MRIgetVoxVal` as `specs/freesurfer-volume.md` gives it (indices outside the volume: its
  defects FS-52, FS-53).

## 2. `MRIextractDistanceMap(src, dst, label, max_distance, mode, mask)`

The distance of every voxel to the boundary of the *label voxels* (those of `src`, frame 0, whose
value rounds to `label`), measured on the voxel grid with unit spacing (the voxel sizes are not
used), by fast marching (Sethian 1996; the first-order upwind update of §4).

1. `max_distance` at or below 0 (not NaN) becomes `2 * max(w, h, d)` (the source's extent, as an
   integer converted to float).
2. Without `dst`: a new float volume of the source's extent, one frame, with the source's header
   (`MRIcopyHeader`). With `dst`: when its width, height or depth differs from the source's or it
   is not a float volume, standard error receives, for each differing extent, the two lines
   `ERROR : incompatible structure with mri_src:` and `mri_dst-><f>=<a> != mri_src-><f>=<b>` (`<f>`
   width, height or depth, `%d` numbers) and, for the type, `ERROR : incompatible structure with
   mri_dst:` and `mri_dst->type=<t> != MRI_FLOAT`; `dst` is returned unchanged.
3. Frame 0 of the result is set to 0. Then, by `mode`: 1 (outside) one outward pass; 2 (inside) one
   inward pass; 3 (both) the outward then the inward pass; 4 (both, unsigned) both passes and then
   every voxel of frame 0 replaced by its absolute value (the sign bit cleared, NaNs included).
   Another mode: nothing more (a map of zeros, without a message: FS-544; the default ends the
   program with `MRIextractDistanceMap: unknown mode <m> (1 outside, 2 inside, 3 both, 4 both
   unsigned)`, an error of FreeSurfer's library: `ERROR_BADPARM`).
4. The result is returned (the new volume, or `dst`). Frames after 0 are not touched.

The outward pass gives the voxels outside the label positive distances (the voxels on the
boundary 0.5, the label voxels keep their value), limit `L = max_distance`; the inward pass
negative distances inside (-0.5 on the boundary), limit `L = -max_distance`; each is §3 with `s =
+1` or `-1`. Every voxel the march does not reach holds `L`.

## 3. One pass (`s` = +1 outward, -1 inward; limit `L`)

Each voxel has a *state*: alive, trial, far or forbidden. All start far.

1. **Mask.** With `mask`: each voxel whose mask value (`MRIgetVoxVal(mask, x, y, z, 0)`, the
   mask's own extent: reads outside it as `MRIgetVoxVal` gives them) truncates to 0 is forbidden,
   and its value is set to `L` (FS-541: the official code sets it from a limit not yet set; the
   value is replaced in step 6 before anyone can read it, except through FS-539).
2. **Labels.** In the order `z`, then `y`, then `x` (x fastest): with `s = +1`, a voxel whose label
   (§1, rounding) is not `label` gets the value `L`, a label voxel becomes forbidden; with `s = -1`,
   a label voxel gets `L`, the others become forbidden.
3. **Boundary.** In the same order, for each voxel `p` and its three forward neighbours `q` (x + 1,
   then y + 1, then z + 1; a neighbour past the last index is `p` itself): when the labels of `p`
   and `q` differ and one of them is `label`, `q` is *made alive*; after the three, when any of them
   was, `p` is made alive. *Making alive* a voxel that is not forbidden sets its value to `s * 0.5`
   and, when it is far, makes it alive and appends it to the *alive list*.
4. **First trial points.** For each voxel of the alive list in order, its neighbours x - 1, x + 1,
   y - 1, y + 1, z - 1, z + 1 (those inside the volume), in that order: a far neighbour becomes
   trial, gets the value of §4 and is pushed on the queue (§5).
5. **March.** While the queue is not empty: let `t` be its top. When `s * value(t) >= s * L`, every
   voxel still in the queue becomes far with the value `L`, the queue is emptied and the pass ends.
   Otherwise `t` is popped and becomes alive; then each of its neighbours x - 1, x + 1, y - 1, y +
   1, z - 1, z + 1 (inside the volume), in that order: a far one becomes trial, gets the value of §4
   and is pushed; a trial one gets the value of §4 again **without being moved in the queue**; the
   others are left.
6. **End.** With `mask`: each voxel whose mask value truncates to 0 gets the value `L`.

## 4. The value of a trial point `(x, y, z)`

`g(n)` of a neighbour is `L` when it is far, else its value. On each axis, `a` is `s * g` of the one
neighbour when the point is at the axis's first index (the next one, x + 1) or its last (the
previous one), else the smaller of `s * g(next)` and `s * g(previous)` (`a < b ? a : b` with `a` the
next: a NaN comparison takes the previous). `A`, `B`, `C` are the three axes' (x, y, z) values put
in order by three compare-and-swaps: (A, B), then (B, C), then (A, B), each swapping when the first
is greater (`>`, false for a NaN). With `s * v` computed as a sign flip for `s = -1`, in single
precision, each operation's NaN as §1 with the operand written first taken first:

- `r = s * (A + 1)` (A first);
- `P = A*A + B*B` (for `s = -1`; `B*B + A*A` for `s = +1`), `S = (A + B) + C`;
- `D = S*S - ((C*C + P) - 1) * 3`; when `D >= 0`: `t = (sqrt(D) + S) / 3` (`sqrtss`); when
  `1e-6 + t >= C`, the value is `s * t`. The official code takes this root before it tests `D`:
  a `D` below 0 (not a NaN) sets `errno` to `EDOM` (33, glibc's `sqrtf`), which a later message
  naming `errno` shows;
- otherwise `E = (A + B)*(A + B) - (c + c)` with `c = P - 1`; when `E >= 0`: `t = ((A + B) +
  sqrt(E)) * 0.5`; when `1e-6 + t >= B`, the value is `s * t`;
- otherwise `r`.

(The constants are floats: 1, 3, 0.5 and `1e-6f`.) A point on an axis of one voxel has no neighbour
on that axis: the official code reads one past the edge (FS-539: along x, the next voxel in memory,
its state and value as `g` gives them; FS-540: along y or z, and along x from the volume's last
voxel, memory outside the volume, so memory contents or a crash). The default takes `g = L` there
(no neighbour, as a far one); `reproduce` follows FS-539's next voxel and fills FS-540's with `L`.

## 5. The queue

A binary heap in an array, as libstdc++'s (GCC 8.4.0) `std::priority_queue` over a vector keeps it,
ordered by the comparison `less(a, b) = s * value(a) > s * value(b)` read from the volume's
**current** values each time it is made (so for `s = +1` the smallest value is on top). Because a
trial point's value can be lowered while it is queued (§3 step 5), the array is not always a heap:
the points leave in the order these exact steps give, which decides the distances.

- **Push `v`:** append `v` at index `n` (the old size); then, with `hole = n`, while `hole > 0` and
  `less(heap[(hole - 1) / 2], v)`: move the parent into the hole and let the hole be the parent.
  Put `v` in the hole.
- **Pop** (size `n`): when `n > 1`: let `v` be the last element (index `n - 1`) and put the top
  there; with `len = n - 1`, `hole = 0`, `child = 0`: while `child < (len - 1) / 2`: `child = 2
  (child + 1)`; when `less(heap[child], heap[child - 1])`, `child = child - 1`; move `heap[child]`
  into the hole and let the hole be `child`. Then, when `len` is even and `child == (len - 2) / 2`:
  `child = 2 (child + 1)`, move `heap[child - 1]` into the hole, the hole is `child - 1`. Then sift
  `v` up from the hole as in a push, but stopping at index 0 (`hole > 0`). Finally drop the last
  element (the old top). Integer divisions truncate.
- **Top:** element 0.

## 6. `MRIdistanceTransform(src, dst, label, max_dist, mode, mask)`

1. Without `dst`: a new float volume of the source's extent with its header; with `dst`: every
   voxel of every frame of `dst` set to 0 (`MRIclear`).
2. `mode`: `DTRANS_MODE_SIGNED` (1) becomes §2's 3 (negative inside, positive outside),
   `DTRANS_MODE_UNSIGNED` (2) becomes 4, `DTRANS_MODE_OUTSIDE` (3) becomes 1; `DTRANS_MODE_INSIDE`
   (4) stays 4: the unsigned map on both sides (FS-543; by default 2, the distances inside, 0
   outside); any other value is passed on as it is (FS-544: §2's modes 1 to 4 then apply to it, and
   any other gives zeros; by default the program ends with `MRIdistanceTransform: unknown mode <m>
   (DTRANS_MODE_SIGNED 1, UNSIGNED 2, OUTSIDE 3, INSIDE 4)`).
3. A source that is not a float volume is changed to one first (`MRIchangeType(src, MRI_FLOAT, 0,
   1, 1)`: the values copied); §2 runs on it (or on `src`) into the volume of step 1.
4. The volume's `outside_val` becomes `max_dist` (as given, before §2's replacement of a value at or
   below 0), and every voxel of every frame is multiplied by the source's column size `xsize`
   (`MRIscalarMul`: in single precision, `MRIsetVoxVal`).
5. The volume is returned.

## 7. Validation plan

- **Probe (black box).** `validation/probes/fs-filter/` runs FreeSurfer's two functions case by
  case: `fsfilter <cases>` prints, for each case line, `same <w> <h> <d> <type> <frames>
  <outside_val> <xsize> <voxels>` (`same` 1 when the result is the given destination; voxels as
  their stored values, floats as their bits, `v*k` for k equal ones) and the text FreeSurfer
  printed. The cases (`check.py`, seeded): volumes of 1 to 32 voxels a side (a side of 1 often),
  label volumes of every integer type and floats (values rounding to the label or past it, NaN,
  infinities, beyond the `int` range), destinations of the right and wrong extents and types,
  masks of the right and other extents (bytes, floats with NaN and fractions), limits at or below
  0, small, large, NaN and infinite, every mode and unknown ones. `real.py` runs the pipeline's
  calls on three recorded heads (`aseg.mgz` labels 2, 3, 4, 17; `filled.mgz` 255; `wm.mgz` 110).
- **Expected.** Every line identical to FreeSurfer's under `reproduce` but those that read memory
  outside a volume (FS-540, FS-541, FS-53) or a volume without voxels (FS-58), which are counted;
  the default differs only where a defect it corrects is noted. Observed at seeds 7 (300 cases),
  13 and 17 (600 each): 0 different (observed); the recorded heads: §8.

## 8. Defects

| ID | Class | What | Default |
|---|---|---|---|
| FS-539 | a | an axis of one voxel along x: the next voxel in memory read as the neighbour | no neighbour (`L`) |
| FS-540 | a | an axis of one voxel along y or z, or past the last voxel: memory outside the volume | no neighbour (`L`) in both modes |
| FS-541 | a | with a mask, masked voxels set from a limit not yet set (read only through FS-539) | the pass's limit |
| FS-542 | c | label or mask values NaN or beyond the `int` range become -2147483648 | clamped, NaN 0 |
| FS-543 | c | `DTRANS_MODE_INSIDE` gives the unsigned map | the inside map |
| FS-544 | e | an unknown mode gives a map of zeros without a message | an error |
| FS-545 | c | a convolution of a volume other than uchar or float into a float one: the outside value before a row and the next row's voxels past it | the edge voxel |
| FS-546 | a | a convolution's destination smaller than the source, or a frame either volume lacks: other voxels or memory outside | an error, `NULL` |
| FS-547 | c | a convolution into uchar from float reads the float bytes; into short or int reads any source as shorts or ints | the source's values |
| FS-548 | a | the separable convolution's kernel volume not float: its memory read as floats | an error (both modes) |
| FS-549 | a | a kernel over 1,001 taps (or a classification window over 1,001 voxels) reads past the index tables | the edge voxel |
| FS-550 | a | the separable convolution of a volume without frames crashes | an error (both modes) |
| FS-551 | a | the matrix smoothing along an axis of 0 voxels writes outside a matrix | an error (both modes) |
| FS-552 | a | the masked smoothing with a target of another size crashes after the smoother's message | an error (both modes) |
| FS-553 | c | the reduction of one slice without a destination returns a volume of depth 0 | the reduced slice (depth 1) |
| FS-554 | c | the Laplacian of several frames takes every centre voxel from frame 0 | the frame's own |
| FS-555 | a | a Sobel destination smaller, without the frame, or (for a source not uchar) not float: other voxels or memory outside | an error, `NULL` |
| FS-556 | e | the divergence ignores the destination it is given | the destination filled and returned |
| FS-557 | c | the classification's values NaN or beyond the `int` range become -2147483648; 32-bit squares wrap | clamped (NaN 0); 64-bit squares |
| FS-558 | c | the classifier's gray likelihood uses the white variance; both likelihoods 0 give a NaN white probability (white) | kept in both modes (rule D: measured at `mri_segment`'s port) |
| FS-559 | a | the border labels of a uchar volume written into a destination not uchar or smaller | an error, `NULL` |
| FS-560 | a | the class statistics count negative or NaN intensities in a bin before the histogram | left out of the histogram (both modes) |
| FS-561 | a | the region growing with a label its volume stores as 0 never ends when two object voxels touch | an error (both modes) |
| FS-562 | a | the covariance or AR(1) map written directly as floats into a given output that is not float or is smaller | other voxels' bytes as FreeSurfer writes them; nothing outside (both modes) |
| FS-563 | c | the AR(1) of a voxel of variance 0 is its covariance divided by 0 | 0 |
| FS-564 | a | the AR(1) or the normalisation of a series whose covariance cannot be computed crashes after the covariance's message (unless every voxel is masked out) | an error (both modes) |
| FS-565 | a | a degrees-of-freedom count, or a subsampled frame count, NaN or outside the `int` range becomes -2147483648 | saturated, NaN 0; the frame count an error |
| FS-566 | a | `ASLinterpMatrix(1)` writes one element past the matrix | dropped (the matrix the same) |
| FS-567 | a | `fMRItoMatrix` into a given matrix with fewer rows or columns than needed writes into other elements and past it | an error, `NULL` |
| FS-568 | a | `fMRIfromMatrix` with a mask of no voxel divides by 0 (a crash) | an error (both modes) |
| FS-569 | a | `fMRIsubSample` whose frames never reach the stop (a negative step, or the frame number past the `int` range) reads without end (a crash) | an error (both modes) |
| FS-570 | a | cluster members' coordinates never computed (no transform) are memory contents; pruning by distance reads them | 0, noted (both modes) |
| FS-571 | a | cluster coordinates with a transform that is not 4 x 4 crash after the product's message | an error (both modes) |
| FS-572 | c | the class histograms end at the smaller maximum; the upper ambiguity threshold is searched from the first bin | kept in both modes (rule D: measured at `mri_segment`'s port) |
| FS-573 | a | an ambiguity threshold search that finds no bin reads one bin outside the histogram | the edge bin (both modes) |
| FS-574 | c | the masks' `NdilWM`/`NdilCtx` dilations each restart from the undilated mask (one voxel) | kept in both modes (rule D) |
| FS-575 | a | a dilation count of 0 or less crashes | an error (both modes) |
| FS-577 | c | segment numbers above 32,767 wrap in the scan's 16-bit label map (one region split) | a 32-bit map (`reproduce`: 16 bits) |
| FS-578 | c | `MRImaxsegment`'s removal during the scan leaves the moved segments' old numbers on the voxels already scanned | the map rebuilt (`reproduce`: as FreeSurfer) |
| FS-579 | a | `MRIsetSegmentValue` with a segment outside the table reads outside it | an error (both modes) |
| FS-581 | a | a volume of more than 32,768 columns, rows or slices: 16-bit coordinates wrap | an error (both modes) |
| FS-582 | a | a dilated segment voxel more than 500 outside the volume reads outside the index tables | an error (both modes) |
| FS-583 | a | the 16-bit Voronoi diagram without a destination crashes | a clone of the source (`reproduce`: an error) |
| FS-584 | b | the float soap bubble's passes update the largest change on several threads without synchronisation | one thread's order, always |
| FS-585 | c | wider control or destination volumes read byte by byte (16-bit Voronoi with an `int` control, the 16-bit soap bubble's control, the soap bubble of other types) | by value (`reproduce`: bytes) |
| FS-586 | a | a destination or control volume smaller than the source, with fewer frames, or (float, 16-bit soap bubble) of another type: memory outside | an error (both modes) |
| FS-587 | c | a control volume (bias picture, 16-bit spline destination) of another type read and written byte by byte (16 bits at a time) | by value (`reproduce`: its memory as FreeSurfer) |
| FS-588 | a | a control volume (bias picture, 16-bit spline destination) smaller than the source: memory outside | reads 0, writes nowhere (both modes) |
| FS-589 | a | a window wider than the index tables (voxel size tiny, zero or NaN) | an error (both modes) |
| FS-590 | c | the peak check's starting peaks past the peaks found read other entries | taken among the peaks (`reproduce`: the entries) |
| FS-591 | a | more than 80 windows, or fewer than 7 above the origin in the peak check: outside the arrays | an error (both modes) |
| FS-592 | c | the gentle search's thresholds outside 0..255 wrap modulo 256 | the numbers (`reproduce`: wrapped) |
| FS-593 | a | `FS_THRESH_CTRL` not a number: a threshold never written | an error (`reproduce`: 0, noted) |
| FS-594 | c | the threshold's removal keeps the point after each removed one | all removed (`reproduce`: as FreeSurfer) |
| FS-595 | f | the rejected points' message prints a number it is not given | the count (`reproduce`: the number where it is known) |
| FS-596 | a | values never written: the rejected points' number, a bias the sampler refused | 0 or the count, noted (both modes) |
| FS-597 | a | the tissue levels read from a smoothed histogram bin outside the histogram (a peak or valley not found); a search started below the `int` range crashes | 0, noted; no peak (both modes) |
| FS-598 | a | the second control-point search never ends when fewer than 10 voxels can still become control points | an error (both modes) |
| FS-599 | c | the first control-point search gives up after an eleventh pass that found enough | the pass kept (`reproduce`: `NULL`) |
| FS-600 | a | the one-dimensional normalisation's peak check reads peak entries never written | 0, noted (both modes) |

## 9. The Gaussian kernel and the one-dimensional convolutions

**`MRIgaussian1d(sigma, max_len)`** returns a float volume of `len` x 1 x 1:

- `len = nint(8 sigma) + 1` (the product in single precision; `nint` as `specs/freesurfer-core.md`
  gives it, FS-12), made odd by adding 1 when even; then `max_len` when it is above 0 and below
  `len` (which may make it even); then at least 1. `half = len / 2` (integer division) is taken
  before that last step.
- `len` 1: the single weight 1.
- Otherwise, for `x = 0 .. len - 1`, `f = x - half` (as a float) and `a = |f|`: when `a <= 2 sigma`,
  the weight is the double exponential `exp(q)` of `q = (-f · f) / (sigma · 2 sigma)` (all single
  precision, `q` widened), rounded to float; when `2 sigma < a <= 4 sigma`, it is
  `c · (float)pow(4 - a / sigma, 4)` with `a / sigma` and the difference in double, `pow` of double,
  and `c = 1 / (16 (float)(e²))` in single precision (`e²` the double product of `M_E` by itself);
  else 0. The weights are summed in single precision in order and each divided by the sum. `exp`
  and `pow` are glibc's (GLIBC-07 with the default's correctly rounded ones).

**`MRIconvolve1d(src, dst, k, len, axis, src_frame, dst_frame)`**: the convolution of frame
`src_frame` of `src` with the `len` weights `k` along `axis` (`MRI_HEIGHT` 0, `MRI_WIDTH` 1,
`MRI_DEPTH` 2), into frame `dst_frame` of `dst`, over the source's extent:

1. When the source has one voxel along `axis`, the result is `MRIcopy(src, dst)` (every frame;
   `specs/freesurfer-mri.md`'s copy and its FS-163).
2. Without `dst`, a float volume of the source's extent and one frame (no header copied).
3. A destination of type uchar, short or int goes to `MRIconvolve1dByte`, `...Short`, `...Int`
   (below); another type but float: the error `MRIconvolve1d: unsupported dst pixel format <type>`
   and `NULL`.
4. An `axis` other than the three: the destination is returned as it is.
5. Each output voxel at `(x, y, z)` is `total`, starting at +0 and for `i = 0 .. len - 1` becoming
   `total + v_i · k[i]` (single precision; the product's first operand is the voxel, the sum's the
   running total: NaN bits), `v_i` the source's voxel at offset `i - len / 2` along the axis.
   A uchar or float source takes the nearest voxel of the axis past its ends; another type takes
   `MRIgetVoxVal` at the offset itself (the outside value before the start, the next row's or
   slice's voxels past the end: FS-545).
6. Returned: `dst` (or the new volume).

**`MRIconvolve1dByte`, `MRIconvolve1dShort`, `MRIconvolve1dInt`** (also called directly; without a
destination they make one of their type and the source's extent): a destination of another type
gives `MRIconvolve1dByte: unsupported dst pixel format <type>` (or `Short`, `Int`) and `NULL`. Byte
takes a uchar or float source (another: `MRIconvolve1d: unsupported pixel format <type>`, `NULL`)
and reads it as bytes (a float source's bytes, FS-547); Short and Int read any source as 2-byte and
4-byte integers from its memory (FS-547). The sums as above with the nearest voxel past the ends;
each stored as `nint(total)` in the type's low bits.

A destination smaller than the source, or a frame either volume lacks, makes the accesses land on
other voxels or outside the volumes (FS-546). A kernel of more than 1,001 taps reaches past the
volume's boundary index tables (FS-549).

**`MRIconvolveGaussian(src, dst, kernel)`**: the weights are the first `width` floats of `kernel`
(a float volume; FS-548). Without `dst`, `MRIclone(src)`; a `dst` of another type than the
source's ends the program (`MRIconvolveGaussian: Source and destination types differ!` on
standard error, exit 1); `src` as its own `dst` is smoothed into a clone that is copied back
(`MRIcopy`) at the end. A source without frames crashes (FS-550). For each frame `f`: frame `f`
is copied (`MRIcopyFrame`) into a one-frame volume `t` of the source's type (made at the first
frame), then `MRIconvolve1d(src, t, width, f, 0)`, `MRIconvolve1d(t, dst, height, 0, f)`,
`MRIconvolve1d(dst, t, depth, f, 0)`, and `t`'s frame 0 copied into frame `f` of `dst`. Then the
source's header is copied onto `dst` (`MRIcopyHeader`).

## 10. The matrix Gaussian smoothing

**`MRIgaussianSmoothNI(src, cstd, rstd, sstd, targ)`** (also in place, `targ = src`):

1. Without `targ`, a float volume of the source's extent and frames into which the source is
   copied (`MRIcopy`); a `targ` of another width, height, depth or frame count prints `ERROR:
   MRIgaussianSmoothNI: <width|height|depth|frames> dimension mismatch` on standard output and
   returns `NULL`; otherwise the source is copied into it unless it is the source.
2. With `Gdiag_no` above 0: `MRIgaussianSmoothNI(): <n> avail. processors, running in <t> threads`
   (here 1 thread) and, when a mixture weight is not 1, `MRIgaussianSmoothNI(): G2: <cw1> <cstd2>
   <rw1> <rstd2> <sw1> <sstd2>` (`%g`).
3. For each axis whose deviation is above 0 (in order columns, rows, slices): the matrix
   `G = GaussianMatrix(n, std / voxel size, 1)` (`specs/freesurfer-maths.md`; with a mixture weight
   `w1` not 1, `GaussianMatrix2(n, std / size, std2 / size, w1, 1)`; `std / size` in double rounded
   to float, `std2 / size` in float), `n` the axis' voxels; every line of voxels along the axis (for
   each other-axis place and frame) is read by `MRIgetVoxVal`, multiplied by `G` (`MatrixMultiply`)
   and written back by `MRIsetVoxVal`. The lines are taken for each row and slice (columns), each
   column and slice (rows), each column and row (slices). An axis of 0 voxels: FS-551. With
   `Gdiag_no` above 0, the lines' outer indices are printed (`<i> `, a newline every 10, one at the
   end; for the columns only with `DIAG_VERBOSE` too, which also prints `Smoothing rows`).
4. The axis' scale vector is the middle row of `G` (its 1-based row `n / 2`; the single value 1 for
   an axis of one voxel). The kernel's sum is `scale = Σ a_c b_r c_s` over the smoothed axes' entries
   (1 for an axis not smoothed), each product in double (`(a b) c`), added in x87 extended precision
   in the order column, row, slice; with `Gdiag_no` above 0 `MRIguassianSmoothNI(): scale = <Lg>`
   and `MRIguassianSmoothNI(): VMF = <Lg>, VRF = <Lg>` (the squares' sum and its inverse).
5. Every voxel becomes `MRIsetVoxVal(v / scale)`, the quotient of the voxel (as a double) by the
   extended-precision sum, rounded from extended precision to float.

**`MRIgaussianSmooth(src, std, norm, targ)`**: `norm` 0 prints `ERROR: MRIgaussianSmooth: norm must
be non-zero` and returns `NULL`; else `MRIgaussianSmoothNI(src, std, std, std, targ)`.

**`MRImaskedGaussianSmooth(src, mask, std, targ)`** (also in place): without a mask,
`MRIgaussianSmooth(src, std, 1, targ)`. Otherwise a copy of the source with every frame's voxels
zeroed where the mask (frame 0) is below 0.5 is smoothed into `targ`; the mask alone is smoothed
into a new volume; then each voxel of `targ` is 0 where the mask is below 0.5 and otherwise its value
divided (in double) by the smoothed mask's. A target the smoother refuses: FS-552.

## 11. The window statistics

**`MRImean(src, dst, wsize)`**: half-width `(wsize - 1) / 2` (C's division); for each frame and
voxel, the single-precision sum of the source's voxels in the window that lie in the volume (the window's slices
outermost, its columns innermost), each added as `voxel + sum` (NaN bits), divided by their count (a float); a voxel
whose window holds none is not written. Without `dst`, a float volume of the source's extent and frames with its header.

**`MRIstd(src, dst, mean, wsize)`** (half-width `wsize / 2`, frame 0): each voxel the square root of
`Σ (v - m)² / n` over the window's voxels in the volume (the same order), `m` the mean volume's voxel at the window's
centre (a mean volume must be given), the squares added in single precision as `square + sum`, the root of the float
quotient; 0 when `n` is 0; without `dst` one frame. **`MRIstdNonzero`**: the same over the window's voxels that are not zero
(`|v| < FLT_EPSILON`, `<float.h>`'s), and voxels whose mean is zero left as they are. Both: without `dst`, a float
volume with the source's header; a `dst` that is not float: `MRIstd: dst must be MRI_FLOAT` and `dst` returned
unchanged.

## 12. The pyramid reductions

The reduction kernel is `{e, 0.25, 0.4, 0.25, e}`, `e = 0.25 - 0.4 / 2` in single precision.

**`MRIreduce1d(src, dst, k, len, axis)`**: each voxel `(x, y, z)` of `dst` (frame 0) is the sum
`total + v_i · k[i]` (as in §9) of the source's voxels (`MRIgetVoxVal`, frame 0) at `(2x, 2y, 2z)`
with the `axis` coordinate `2 c + i - (len - 1) / 2` cut to the axis' ends; `MRIsetVoxVal`. Without
`dst`, a volume of half the source's extent (C's division) and its type, `imnr1 = imnr0 + depth -
1`, the voxel sizes doubled (`MRIsetResolution`). **`MRIreduceSlice`**: the same within each slice
(the slice index kept; only the width and height axes act); without `dst`, a uchar volume of half
the width and height and the source's depth (sizes doubled in x and y).

**`MRIreduce(src, dst)`**: a width or height of 1 or less ends the program (`MRIreduce:
insufficient dimension (<w>, <h>, <d>)`). The source convolved along the width with the kernel
(§9, a new float volume); for a depth above 1, along the height too, then `MRIreduce1d` along the
depth; for one slice, `MRIreduce1d` along the height of the width's convolution (FS-553 without a
destination). Then the source's header, `MRIsetResolution(2 xsize, 2 ysize, zsize or 2 zsize)`, the
start and end coordinates the source's, and the voxel-to-RAS matrix the source's times
`diag(2, 2, 1 or 2, 1)` (`MRIsetVoxelToRasXform`, `specs/freesurfer-volume.md`).

**`MRIreduce2D(src, dst)`**: a width or height of 1 or less ends the program (`MRIreduce2D:
insufficient dimension (<w>, <h>)`). The width's convolution reduced along the height by
`MRIreduceSlice`, then the sampled header: the source's header, `thick`, `ps` and the voxel sizes
doubled (single precision), `scale` doubled (integer), the centre `MRIcalcCRASforSampledVolume`'s
(which fills the source's cached matrices when it has none), the cached matrices recomputed.

## 13. The Sobel derivatives, divergence and Laplacian

The x and y filters act in each slice on the rows 1 to `h - 2` and columns 1 to `w - 2`; the z
filter on the slices 1 to `d - 2`, every row, columns 1 to `w - 2`; other voxels of the destination
are not written, nor is anything for an extent below 3 along a filtered axis. Output into frame
`frame` of the destination (without one: a float volume of one frame with the source's header).

- **x**: at column `x`, `(right - left) / 8` with `left`, `right` the `[1 2 1]` sums `t + 2m + b`
  over the rows `y - 1, y, y + 1` at columns `x - 1`, `x + 1`.
- **y**: `(right + 2 middle + left) / 8` of the differences `b - t` (rows `y + 1` minus `y - 1`) at
  columns `x - 1, x, x + 1`. **z**: the same with slices `z + 1` minus `z - 1`.
- A uchar source (frame 0, read directly) is summed in integers; its destination must be float
  (else `MRIxSobel: unsupported src or dst type (<src> or <dst>)`, or y, z, and `NULL`). Another
  source is read by `MRIgetVoxVal` (frame 0) in single precision, `2m` as `m + m`, `/ 8` as
  `· 0.125`; NaN bits, x's sum of each column made once as the filter goes along a row: column 0's `(2m + t) + b`, column 1's `(t + 2m) + b`, columns 2
  and on `b + (2m + t)`; y's and z's `(2 middle + right) + left`. A destination smaller, without the
  frame, or not float for such a source: FS-555.
- **`MRIsobel(src, grad, mag)`**: x, y, z into frames 0, 1, 2 of `grad` (without one: a float volume
  of 3 frames with the source's header; a failing filter prints its message and the others run);
  with `mag`, its frame 0 the magnitude `sqrt(z² + (x² + y²))` in single precision, through direct
  reads and writes when both are float, else `MRIgetVoxVal`/`MRIsetVoxVal`. Returns `grad`.
- **`MRIsobelFrame(src, grad, mag, frame)`**: `MRIsobel` of frame `frame` copied (`MRIcopyFrame`)
  into a new one-frame volume.
- **`MRIdivergence(src, div)`**: a new float volume with the source's header (FS-556), each voxel the
  double sum `(x + y) + z` of `MRIsobel`'s three derivatives.
- **`MRIlaplacian(src, lap)`**: without a destination, a float clone of the source's extent and
  frames (`MRIcloneDifferentType`); each voxel of each frame `-6 c` plus its six neighbours (the
  nearest voxel past an edge) in the order x - 1, x + 1, y - 1, y + 1, z - 1, z + 1, single precision,
  `c` from frame 0 (FS-554); NaN bits: `c · -6`, then alternately `sum + v` and `v + sum`.

## 14. The white-matter border classification

Labels: `MRI_AMBIGUOUS` 128, `MRI_WHITE` 255, `MRI_NOT_WHITE` 1.

**`MRImarkBorderVoxels(src, dst)`**: each voxel `MRI_WHITE` where the source is white and a voxel
of its 3 x 3 x 3 neighbourhood (the nearest voxel past an edge) is `MRI_NOT_WHITE`, `MRI_NOT_WHITE`
where the source is `MRI_NOT_WHITE` and one is white, else `MRI_AMBIGUOUS` (every voxel of another label, 128 included,
whatever its neighbours). A uchar source is read and the
destination written directly (FS-559); another type by `MRIgetVoxVal`, the voxel rounded by `nint`
and its neighbours truncated (FS-557), written by `MRIsetVoxVal`. Without `dst`, `MRIclone(src)`.
With `Gdiag & DIAG_SHOW`: `border white:  <n %8d> voxels (<p %2.2f>%)` and `border gray    <n>
voxels (<p>%)` on standard error, `p = 100 n / (w h d)` in single precision.

**`MRIborderClassifyVoxel(src, labeled, wsize, x, y, z, &pw, &pg)`**: over the window of half-width
`(wsize - 1) / 2` (the nearest voxel past an edge; the centre left out), the source's values
truncated to integers (FS-557) where the labels are `MRI_NOT_WHITE` (count `ng`, sum `gm`) or
`MRI_WHITE` (count `nw`, sum `wm`, sum of 32-bit squares `ws`), single-precision sums. `wm /= nw`,
`wvar = ws / nw - wm²` (else both 1); `gm /= ng` (else 1). With `v` the centre's truncated value,
`pw = expf(-(v - wm)² / (2 wvar))`, `pg = expf(-(v - gm)² / (2 wvar))` (FS-558: the white variance
for both), `t = pg + pw`; `pg /= t` unless `|t| < FLT_EPSILON` (a NaN `t` divides), `pw /= t`
always. Returns `MRI_NOT_WHITE` when `pg > pw`, else `MRI_WHITE`. `expf` is glibc's (GLIBC-07).

**`MRIreclassify(src, labeled, dst, wm_low, gray_hi, wsize)`**: prints `MRIreclassify(): wm_low=<g>,
gray_hi=<g>, wsize=<d>`; the border labels of `labeled` (`MRImarkBorderVoxels`); without `dst`, a
copy of the labels (written, then lost: no output but the lines). For each slice
`DiagShowPctDone(z / (d - 1), 5)`; each voxel whose truncated intensity is strictly between `wm_low`
and `gray_hi` gets the classifier's label over the border labels with `wsize`, and when the larger of
`pw`, `pg` (the second when they are equal or one is NaN) is below 0.7 (the double: a single-precision 0.7, 0.69999999, is below it), the sums of the
probabilities over the windows 5, 9, 13, 17 decide (`MRI_NOT_WHITE` when the gray sum is larger);
every voxel's label is written into `dst` (`labeled` itself allowed). Then `  <n %8d> voxels tested
(<p>%)`, `  <n> voxels changed (<p>%)`, `  <n> multi-scale searches  (<p>%)`. Returns 0.

**`MRIcomputeClassStatistics(T1, labeled, gray_low, gray_hi, ...)`**: the border labels of `labeled`
(`MRImarkBorderVoxels`, its lines with `DIAG_SHOW`); histograms of `ceil(max) + 1`
bins of 1 from 0 (`max` the volume's largest value, `MRIvalRange`; the bins then set by `HISTOinit`
with 0, 0; a `max` that is NaN or beyond `int` asks for -2147483648 bins and ends the program as `HISTOalloc` does:
`error: Cannot allocate memory`, `error: HISTOalloc(-2147483648): could not allocate histogram`, status 254
(**(observed)**)). Over the voxels whose label (truncated) is not `MRI_AMBIGUOUS`: border-white voxels at or
above `(gray_low + gray_hi) / 2` (single precision) and border-not-white voxels within `[gray_low,
gray_hi]` (with a negative `gray_low` every border voxel of either class) are counted, summed and squared in double, their extremes kept (from 100000 and -100000), and counted in bin `nint(v)` (FS-560). The means, `sqrt(Σv²/n - mean²)`, the histograms' medians (`HISTOfindMedian`) printed as the modes: `CCS WM (<%2.1f>): <mean> +- <std> [<min> --> <max>]` and `CCS GM (<mode>) : ...` (`%2.1f`). Returned: the means and deviations (as floats).

## 15. The connected components

**`GrassFire6(vol, labels, label, pt, ...)`** labels `pt` with `label`, then grows the region of voxels
above 0 (`MRIgetVoxVal`, frame 0) connected by faces whose label is 0, labelling each with `label`;
returns the region's size and the bounds of its voxels. **`GrassFire18`**: faces and edges.
**`RemoveHoles(vol)`**: the background (voxels at or below 0; NaN is object) connected by faces to
the background voxels of the first row of the first slice is kept; every other voxel becomes 1.
**`GetLargestCC6(vol)`**, **`GetLargestCC18`**: scanning rows (outermost), then columns, then slices (innermost), each
unlabelled voxel above 0 seeds a new region (labels from 1); the first largest is kept and every
other voxel set to 0 (all of them when there is none).

**The global Sobel tables** (read by FreeSurfer's 2-D image code): `sy` = `{-0.25, -0.5, -0.25, 0,
0, 0, 0.25, 0.5, 0.25}` and `sx` = `{-0.25, 0, 0.25, -0.5, 0, 0.5, -0.25, 0, 0.25}` (floats, row by
row: `sx` is `sy` transposed).

## 16. Validation plan (part 2)

- **Probe (black box).** `fsfilter`'s commands `g1d`, `cv1`, `cvb`, `cvs`, `cvi`, `cvg`, `gsn`, `gs`,
  `mgs`, `mean`, `std`, `stdnz`, `red`, `red2`, `r1d`, `rsl`, `xsob`, `ysob`, `zsob`, `sob`, `sobf`,
  `div`, `lap`, `mbv`, `bcv`, `rcl`, `ccs`, `rmh`, `lcc6`, `lcc18`, `gf6`, `gf18` (the README lists
  their tokens) print the result volume with its header fields (sizes, direction cosines, centre,
  start and end, thickness, pixel size, scale, `imnr0`, `imnr1`) and any given destination. The
  cases: volumes of 1 to 10 voxels a side of every type, NaN-rich float volumes (several payloads),
  kernels with NaN weights, destinations of other types, extents and frames, invalid frames and
  axes, deviations 0, negative and NaN, label volumes with odd values.
- **Expected.** Every line identical under `reproduce` but those that touch memory outside a volume
  (FS-546, FS-548, FS-549, FS-550, FS-551, FS-552, FS-555, FS-559, FS-560, FS-561, FS-163, and FS-53, FS-58);
  the default differs only where a defect it corrects is noted. Observed at seeds 7 (1,200 cases),
  13 (1,400) and 17 (2,000): 0 different (observed).

## 17. The frame functions

A *series* is a volume of several frames; "at each voxel" means for every voxel of the input's
extent, in the order stated (`c` columns, `r` rows, `s` slices; "columns outermost" visits `c`, then
`r`, then `s`). Values are read and written with `MRIgetVoxVal`/`MRIsetVoxVal` (frames outside the
volume: FS-52, FS-53; integer outputs clamped and rounded as `MRIsetVoxVal` does) unless said
*direct* (a 4-byte float written at the voxel's place whatever the output's type and extent:
FS-562). "A new output" has the input's extent and header (`MRIcopyHeader`); messages go to standard
output; "fails" means the function prints the message and returns `NULL` (a given output unchanged).
Sums are `double` and add in the stated operand order (a NaN's bits: the first operand's).

- **`fMRImatrixMultiply(in, M, out)`**: fails with `ERROR: fMRImatrixMultiply: input dimension
  mismatch` when the input's frames are not `M`'s columns, `... input is not MRI_FLOAT` for a
  non-float input; a given output of another extent or of frames other than `M`'s rows fails with
  `... output dimension mismatch`, one not float with `... output is not MRI_FLOAT`. A new output is
  float with `M`'s rows as frames. The output is cleared, then for each output frame `o` and input
  frame `i` in turn each voxel becomes `(v_i * M[o+1][i+1]) + out` in single precision (the product
  first).
- **`fMRIcovariance(f, Lag, DOFAdjust, mask, covar)`**: a negative `DOFAdjust` means "remove the
  mean" with `DOFAdjust` = 1. `Lag` outside `[0, nframes)` fails with `ERROR: fMRIcovariance: Lag out
  of bound <Lag> ` (a blank before the newline). `DOF` = `nframes - DOFAdjust` in single precision,
  truncated to `int` (FS-565); `DOFLag = DOF - Lag`; `DOFLag <= 0` fails with `ERROR: fMRIcovariance:
  DOFLag = <DOFLag> <= 0 (DOF=<DOF>, Lag=<Lag>)`. A new output is float of one frame; a given one is
  written direct. Columns outermost: a voxel whose mask value is below 0.5 (NaN is not) gets 0;
  otherwise, with `m` the voxel's `MRIframeMean` (when removing the mean) or 0, `sum = sum + (v[f+Lag]
  - m)(v[f] - m)` over `f < nframes - Lag` (the later frame's difference first), and the voxel gets
  `sum / DOFLag` as a float.
- **`fMRItemporalAR1(f, DOFAdjust, mask, ar1)`**: the covariances at lags 0 and 1 (as above, their
  messages first), then a new float output of one frame (a given one written direct); columns
  outermost, masked voxels 0, others `cov1 / cov0` in double (FS-563: a variance of 0 gives 0;
  FS-564: a covariance that failed ends the program at the first voxel not masked out).
- **`fMRInskip(in, n, out)`**, **`fMRIndrop(in, n, out)`**, **`fMRIframe(in, frame, out)`**: fail
  with `ERROR: fMRInskip: nskip >= nframes` (`fMRIndrop: ndrop >= nframes`, `fMRIframe: frame >=
  nframes`) when `nframes <= n`. The output has `nframes - n` frames (one for `fMRIframe`) of the
  input's type (`fMRIframe`'s new output also takes the pulse parameters); a given one of another
  extent or frame count fails with `ERROR: <name>: output dimension mismatch`, of another type with
  `... structure type mismatch`. It is cleared, then output frame `k` takes input frame `k + n`
  (`fMRIndrop`: `k`; `fMRIframe`: `frame`), slices outermost. A negative `n` or `frame` reads frames
  before the volume (FS-53).
- **`MRIvolMax(in, out)`**, **`MRIvolMin`**: a new output of the input's type and one frame; a given
  one of another extent fails with `ERROR: MRIvolMax: dimension mismatch` (`MRIvolMin`). Columns
  outermost, the voxel's frame 0, replaced by a later frame only when strictly larger (smaller): a NaN
  never replaces, a NaN in frame 0 stays.
- **`MRIconjunct(in, out)`**: a new float output (a given one of another extent: `ERROR: MRIconjunct:
  dimension mismatch`). Columns outermost: from frame 0 and then every frame from 0 again, the value
  of the smallest magnitude (replaced only when strictly smaller); the voxel gets `|v| * sign` with
  `sign` = 1 for `v > 0` and -1 otherwise (so 0 gives -0; a NaN of frame 0 stays, its sign cleared).
- **`MRIvolMaxIndex(in, base, mask, out)`**: a new int output (a given one of another extent fails
  with `ERROR: MRIvolMax: dimension mismatch`). Columns outermost, each voxel first set to 0; where the
  mask is below 0.5 it stays 0; otherwise the first frame of the largest value (replaced only when
  strictly larger) plus `base`.
- **`MRIframeMean(vol, out, weights)`**: weights of a count other than 0 or the frames fail with
  `ERROR: MRIframeMean(): dim mismatch: weight=<n>, vol=<nframes>`. A new float output of one frame.
  Columns outermost, `sum = sum + v_f` (times `w_f` first, `v_f * w_f`, when weights are given), the
  voxel `sum / nframes`.
- **`MRIframeMedian(vol, out)`**: the median of the voxel's frames as `specs/freesurfer-core.md`'s
  `median` gives it. **`MRIframeSum(vol, out)`**: `sum = sum + v_f`.
- **`fMRIsubSample(f, Start, Delta, Stop, sub)`**: a negative `Stop` is the frame count; `Start >
  Stop` fails with `ERROR: fMRIsubSample(): Start > Stop`, `Delta == 0` with `... Delta == 0`. The
  count `n = ceil((Stop - Start) / Delta)` in double, truncated to `int` (FS-565); a new output is a
  float clone of the input's extent (`MRIcloneBySpace`) of `n` frames (a negative `n`: the input's
  count); `n` other than the output's frames fails with `ERROR: fMRIsubSample(): frame mismatch
  (<n>, <frames>)`. Frames `Start, Start + Delta, ...` below `Stop` go to output frames 0, 1, ...
  (columns outermost); FS-569 where they never reach `Stop`.
- **`fMRIextractFrames(mri, list)`**: an empty list fails with `ERROR: fMRIextractFrames():
  framelist is empty`, a frame `f >= nframes` with `ERROR: fMRIextractFrames(): f=<f> >= <nframes>`;
  otherwise a clone of the input's type with the listed frames in order and the pulse parameters.
- **`ASLinterpMatrix(ntp)`**: a real matrix of `ceil(ntp / 2)` rows and `ntp` columns of zeros, then
  row 1: +1 at column 1, -1 at column 2; when `ntp` is odd the last row `r` (if not row 1): +1 at
  column `2r - 1`, -1 at `2r - 2`; every other row `r`: -0.5 at `2r - 2`, +1 at `2r - 1`, -0.5 at
  `2r` (FS-566 for `ntp` = 1).
- **`fMRItoMatrix(f, M)`**: a new real matrix of `nframes` rows and `nvox` columns (the voxel count)
  or the given one; voxel `n`, counted slices outermost and columns fastest, puts frame `k` at
  element `(k + 1, n + 1)` (FS-567 for a given matrix too small; a larger one keeps its other
  elements).
- **`fMRIfromMatrix(M, f, mask)`**: with a mask of another extent (`MRIdimMismatch` without frames):
  `fMRIfromMatrix(): mask dimension mismatch`, return 1. `nvox` = the mask's voxels at 0.5 or more
  (NaN counts), or every voxel. Columns not `nvox`: not a multiple of it gives `ERROR:
  fMRIfromMatrix: dim mismatch nvox=<nvox>, mat <rows> <cols>`, return 1 (FS-568 for `nvox` = 0);
  otherwise `M` is reshaped to `cols / nvox` rows of `nvox` (its elements row by row). Rows other than
  the frames, or columns other than `nvox`: `ERROR: fMRIfromMatrix: dim mismatch`, return 1. Then the
  inverse of `fMRItoMatrix` over the selected voxels (slices outermost); return 0.
- **`fMRIspatialCorMatrix(f)`**: prints `fMRIspatialCorMatrix: creating matrix`, builds
  `fMRItoMatrix`, prints `... demeaing` and subtracts from each column its mean (the double sum of
  its elements from the first row divided by the rows; each element `(double) e - mean` stored as a
  float), prints `... normalizing` and divides each column by its length (`MatrixNormalizeCol`),
  prints `... creating matrix transpose`, `... multiplying` and forms `M' M` in double
  (`MatrixMultiplyD`), prints `... allocating SCM`, makes a float volume of the input's extent with
  one frame per voxel (no header copied), prints `... filling SCM` and fills it with
  `fMRIfromMatrix`.
- **`fMRIcumSum(in, mask, out)`**: a new float output with the input's frames; a given one of another
  extent or frame count fails with `ERROR: fMRIcumSum(): output dimension mismatch`. Slices
  outermost, voxels whose mask value is below 0.5 untouched; otherwise `sum = v_f + sum` (the value
  first) written to frame `f` after each frame.
- **`MRIframeNorm(src, mask, out)`**: a new float output with the input's frames; the frame mean,
  then `fMRIcovariance(src, 0, -1, mask)`. Columns outermost, masked voxels untouched; otherwise
  `den = DBL_MIN + (double) sqrtf(var * (float)(nframes - 1))` (the product and root in single
  precision) and frame `f` gets `((double) v_f - mean) / den`. At the end the mean and covariance are
  freed: a covariance that failed (with every voxel masked out) gives the error `MRIfree: null
  pointer` (FS-564 otherwise).

## 18. Validation plan (part 3)

- **Probe (black box).** `fsfilter`'s commands `fmm`, `fcov`, `far1`, `fskip`, `fdrop`, `ffrm`,
  `vmax`, `vmin`, `conj`, `vmaxi`, `fmean`, `fmed`, `fsum`, `fsub`, `fext`, `asl`, `f2m`, `m2f`, `scm`,
  `fcum`, `fnorm` (the README lists their tokens) print the result (volume with header fields, or
  matrix: rows, columns, elements' bits) and any given destination. The cases: series of 1 to 6
  frames of every type, NaN-rich float series, masks of uchar and float (values about 0.5, NaN,
  empty), destinations of other types, extents and frames, lags and adjustments out of range (NaN,
  1e10, negative), weights of the wrong count, negative and zero steps, frames outside the series,
  matrices too small and too large.
- **Expected.** Every line identical under `reproduce` but those that touch memory outside a volume
  or crash (FS-562, FS-564, FS-567, FS-568, FS-569, and FS-53, FS-58); the default differs only where
  a defect it corrects is noted. Observed at seeds 7 (420 frame cases), 13 (2,100) and 17 (4,200): 0
  different in either mode (observed).

## 19. The volume clusters

A *cluster* holds its members' column, row and slice in the order they were added, their
coordinates (x, y, z; computed only when a transform is given: FS-570), the index of its member
of the largest value (`maxmember`), that value (`maxval`), the voxel size (`voxsize`) and three
clusterwise p-values (0 unless a caller sets them).

- **In range** (`clustValueInRange(v, thmin, thmax, thsign)`): `v` taken as `|v|` for `thsign` 0, as
  `-v` for -1, as itself otherwise; in range when `v >= thmin` and, if `thmax > 0`, `v <= thmax`
  (single precision; NaN never in range).
- **The hit map** (`clustInitHitMap`): an int volume of the input's extent (no header copied);
  columns outermost, a voxel whose mask value (frame `maskframe`) truncates to 0 (`-1 < m < 1`; NaN
  does not) gets 1; otherwise a voxel of `frame` in range gets 0 and is a *hit* (in that order),
  every other voxel 1. With no hit the map stays all 0. With `Gdiag_no > 0` it first prints
  `clustInitHitMap: `, `   thmin  = <%f>`, `   thmax  = <%f>`, `   thsign = <d>`, `   maskframe = <d>`
  (one line each) and, with no hit, `no hits in hit map`; with `Gdiag_no > 1` `INFO:
  clustInitHitMap: found <n> hits`.
- **Growing** (`clustGrow(c, r, s, map, AllowDiag, npassesmax)`): the seed is the first member and
  marked 1 in the map; the voxel size is the map's `xsize * ysize * zsize` (single precision, in
  that order). Pass after pass, each member added since the previous pass (in order) adds its
  neighbours inside the map (column offset outermost, then row, then slice, each -1, 0, +1; only
  the 6 face neighbours unless `AllowDiag`) whose map value is 0, marking each 1, until a pass adds
  none or, when `npassesmax > 0`, after `npassesmax + 1` passes.
- **The largest member** (`clustMaxMember(vc, vol, frame, thsign)`): `maxval` starts at 0; each
  member's value `v` is compared as `v` (`thsign` 1), `|v|` (0) or `-v` (-1) (another `thsign` keeps
  the previous comparison value, from 0); when `|maxval|` is below it, `maxval = v` (the signed
  value) and `maxmember` the member; `maxmember` is otherwise left as it was (0 for a new cluster).
- **Finding the clusters** (`clustGetClusters(vol, frame, thmin, thmax, thsign, minsize, mask, XFM,
  AllowDiag)`): the hit map with mask frame 0; each hit whose map value is still 0 seeds a cluster
  (no pass limit), whose voxel size becomes the volume's `xsize * ysize * zsize`, whose largest
  member is found with `thsign`, and whose coordinates are computed when `XFM` is given (each
  member's `XFM * [c, r, s, 1]'` by `MatrixMultiply`, the first three elements; FS-571 for a
  transform that is not 4 x 4). Clusters whose `nmembers * voxsize` (single precision) is at least
  `minsize` are kept, the others dropped (a voxel size that is NaN keeps none, **(observed)**). The rest are sorted by C's `qsort` (glibc's merge sort: ties keep their
  order) on: the smaller clusterwise p-value first, then more members, then the larger `|maxval|`.
  With `Gdiag_no > 0`: `INFO: Found <n> voxels in threhold range`, `INFO: Found <n> clusters that
  meet threshold criteria`, `INFO: Found <n> clusters that meet size criteria`, `INFO: Found <n>
  final clusters`.
- **Pruning by distance** (`clustPruneByDistance(list, d)`): a cluster is dropped when another
  cluster's largest member lies closer than `d` (single precision: `sqrtf(dx² + dy² + dz²)`, added in
  that order) to its own and that other cluster's `maxval` is larger; the kept ones in order, or
  `NULL` when none is kept. **By size** (`clustPruneBySize`): those whose `nmembers * voxsize >= threshold`, an empty list (not `NULL`)
  when none is.
- **To a volume** (`clustClusterList2Vol(list, tvol, frame, ValOption)`): a volume of `tvol`'s
  extent, type and header, with `tvol`'s frames when `ValOption` is not 0, else one frame; zero
  except at the members: with `ValOption` 1 their values of every frame, otherwise the cluster's
  number (from 1) in frame 0 (stored as the type stores it: clamped).
- **`MRIremoveVolumeIslands(mask, thresh, nKeep, out)`**: `nKeep` 0 fails with `ERROR:
  MRIremoveVolumeIslands(): nKeep==0`; a new output is of the mask's type and one frame (header and
  pulse parameters); a given one of another extent fails with `ERROR: MRIremoveVolumeIslands():
  dimension mismatch`. The clusters of frame 0 whose magnitude is at least `thresh` (as a float),
  faces only, no size limit; their numbers in a volume of the mask's type; prints
  `MRIremoveVolumeIslands() thresh=<%g>, nKeep=<d>, nclusters = <n>`; each voxel whose number is at
  most `nKeep` (0 outside clusters) keeps the mask's value, every other voxel 0. The mask may be its
  own output.
- **`MRIremoveVolumeHoles(mask, thresh, nKeep, FillVal, out)`**: prints `MRIremoveVolumeHoles()
  thresh=<%g>, nKeep=<d>` first; the same errors (`MRIremoveVolumeHoles()`); the voxels at or below
  `thresh` (NaN too) as 1 in an int volume, the others 0; its islands removed as above (at 0.5, with
  its own line); where that leaves 0 the voxel keeps the mask's value when above `thresh`, else
  `FillVal` (as a float); elsewhere 0.

## 20. The non-parametric white matter and cortex classification

White matter labels: 2, 41, 251-255; cortex: 3, 42. A class mask is `MRImatchSegs` with the value 1.
Class statistics are `MRIsegStats` of `norm` (frame 0) over a mask; printed `wmstats  n=<%6d>,
mean=<%g>, std=<%g>, min=<%g>, max=<%g>` and `ctxstats n=...`; a class with no voxel fails with
`ERROR: could not find any WM voxels` (`CTX voxels`). The histogram limits are the smaller of the
two minima and the smaller of the two maxima (single-precision comparisons; FS-572), printed
`hbminmin = <%g>, hbinmax = <%g>`; each class's histogram is `HISTOseg` (`specs/freesurfer-volume.md` §48) with a width
of 1 over them, divided by its sum (`HISTOsumNorm`). A bin's **value** is `HISTOinit`'s (`specs/freesurfer-maths.md`
§5: the limits' range over the count less one, times the bin, plus the lower limit), so the values are a little less
or more than 1 apart when the limits' range is no whole number, and NaN (`-nan` as printed) for a single bin, while
the counting uses the width of 1 (**(observed)**). The *crossing* is the first bin of the smallest `|(1 -
ctxCDF) - wmCDF|` (CDFs: running double sums of the PDFs stored as floats), the threshold that
bin's value.

- **`MRIreclassifyWMCtxNonPar(norm, seg, nitersmax, newseg)`**: prints `MRIreclassifyWMCtxNonPar():
  nitersmax = <d> ` (a blank before the newline); `newseg` being `seg` fails with `ERROR: cannot be
  done in-place`. Statistics and threshold from `seg` (`thresh = <%g>`). Then up to `nitersmax`
  passes: `newseg` becomes a copy of the current segmentation (`seg` in the first pass, `newseg`
  itself later; a voxel recoded in a pass is seen with its old label by the others of that pass); the class masks of
  the current segmentation; columns outermost, every class voxel with a face neighbour of the other class (neighbours
  read with `MRIgetVoxVal`; FS-52, FS-53 at the edges) is a border voxel; a border voxel whose `norm` value is above
  the threshold and whose label is 3 (42) becomes 2 (41), one at or below it labelled 2 (41) becomes 3 (42). Each pass
  prints `iter <%2d>/<%2d> nborder = <n>, nrecode = <n>` (the pass counted from 0, `nitersmax`); a pass that recodes
  nothing ends them. Returns `newseg` (`NULL` when no pass ran and none was given).
- **`MRIclassifyAmbiguousNonPar(norm, seg, statseg, Qwm, Qctx, NdilWM, NdilCtx)`**: prints
  `MRIclassifyAmbiguousNonPar(): Qwm=<%g>, Qctx=<%g>, NdilWM=<d>, NdilCtx=<d> `; statistics and
  histograms from `statseg`; writes the two PDFs as text (`HISTOwriteTxt`) to `wm.pdf.dat` and
  `ctx.pdf.dat` in the current directory. `thresh` the crossing; `thresh_low`: from the crossing
  down, the first bin where `ctx / (wm + 1e-6) >= Qctx` (double); `thresh_hi`: from the first bin
  up, the first where `wm / (ctx + 1e-6) >= Qwm` (FS-572); FS-573 where none; printed `thresh =
  (<%g>,<%g>,<%g>)`: `thresh`, `thresh_low`, `thresh_hi`. The class masks of `seg`, each dilated (`MRIdilate`; FS-574, FS-575). A new uchar volume of `seg`'s extent and header: 255 where `seg` is white matter, else 1; then 128 where a dilated mask holds the voxel and `thresh_low < norm < thresh_hi`. Prints `nhits = <n>, nrecode = <n>` (voxels in a dilated mask, voxels set to 128).

## 21. Validation plan (part 4)

- **Probe (black box).** `fsfilter`'s commands `clus` (`clustGetClusters` with every parameter,
  `Gdiag_no` 0 to 2, then `clustClusterList2Vol`), `cprd` (pruning by distance), `cgrow` (growing
  with a pass limit, then the hit map), `isl`, `hol` (new, given and in-place outputs), `cvr`
  (`clustValueInRange` of 8 values), `rwc`, `amb` (with the FNV-1a of the two text files). The
  cases: blob volumes of every type with NaNs, masks with values about the truncation's edges, 4 x 4
  transforms, segmentations with a background margin or labels on the faces, intensities by class
  (integer and fractional), one class missing, dilation counts 0 to 3.
- **Expected.** Every line identical under `reproduce` but those that touch memory outside a volume
  or a histogram, or crash (FS-53, FS-570, FS-571, FS-573, FS-575); the default identical but where a
  noted defect it corrects changed the result. Observed: clusters at seeds 7 (360 cases) and 13
  (2,400); classification at seeds 7 (120), 13 and 17 (1,200 each): 0 different in either mode
  (observed).

## 22. The connected segments

A *segmentation* is a table of `max_segments` slots and a count `nsegments`; a slot holds an area
(single precision), its voxels (column, row, slice as 16-bit integers, in the order added), a
label, a scan flag, a centroid (`cx`, `cy`, `cz`, single precision), bounds (`x0`, `x1`, `y0`, `y1`,
`z0`, `z1`, 16-bit) and an `ignore` flag. A new table (`MRIsegmentAlloc(n, m)`) has `n` empty slots
(all fields 0); a negative `n` ends the program with `MRIsegmentAlloc: could not alloc
mrisegments`, a negative `m` (with slots) with `MRIsegmentAlloc: could not alloc 0th voxel list`
(both after `Cannot allocate memory`, status `ERROR_NOMEMORY`).

- **The scan** (`MRIsegment(mri, low, hi)`): a table of 8,000 slots; the voxels of frame 0 in
  slice, row, column order whose value is within `[low, hi]` (single precision; NaN never) are
  visited. A visited voxel looks at its 6 face neighbours already labelled, in the order slice
  before, row before, column before, column after, row after, slice after (outside the volume
  skipped). With none, it starts a segment: when the count equals the table's length the table
  grows to `(int)(length * 1.1)` slots (4,000 when that adds none and the length is below 4,000,
  else the length plus 1,024), the count goes up by one, and the segment is the first empty slot
  (no voxels) among the first `count`. With one distinct neighbour label it joins that segment. With
  several, the first label in the order above keeps its number and every other distinct one is
  merged into it (its voxels appended in their order and relabelled, its area added; that slot
  emptied with area 0; the count goes down by one). The voxel is then appended, the segment's area
  grows by `xsize * ysize * zsize` (single precision, in that order) and the voxel is labelled. The
  labels are kept in a 16-bit map (FS-577). At the end the table is **compacted**: each empty slot,
  in order, receives the area and voxels of the next slot with voxels (whose area and voxels are
  then cleared); a receiving slot keeps its own label, flags, centroid and bounds. The table is cut
  at its first empty slot and the count is its length (a table with a count of 0 is left as it is).
  Then the **statistics** of the first `count` segments: bounds from 10000 and -10000, centroid the
  coordinates summed in single precision divided by `(float) nvoxels` (an empty segment keeps a
  centroid of 0).
- **The largest segment** (`MRImaxsegment(mri, low, hi)`, `mri_watershed`): as the scan with each
  value truncated toward zero to an `int` first (FS-17 beyond `int`), after a first pass counting
  the voxels in range. Whenever a new segment is needed and the table is full, the process's heap
  usage (`getMemoryUsed()`, Linux's `VmData` in kB) is read; when the table is longer than 8,800
  slots it prints `\n             heap usage = <n> Kbytes.` (when `n > 0`), the largest segment
  (`MRImaxSegmentArea`) as `\n             current max segment has <n> voxels`, and when the voxels
  still to visit are fewer than `0.99` times it, `\n             removing small segments (less than
  1 percent of maxarea).` and **removes small segments** with `(int)(maxarea * 0.01)`; the label
  map's labels at or above the new count become unlabelled (FS-578). At the end: the heap usage
  message, the same removal message, the removal with `(int)(0.01 * maxarea)`, then the
  statistics (no compaction besides the removal's). So, but for FS-578 and the messages, the result is the scan's of the
  truncated values without the segments of less than one hundredth of the largest's voxels (**(observed)**).
- **Removing small segments** (`MRIremoveSmallSegments(seg, n)`): every slot with fewer than `n`
  voxels is emptied (its area kept), then the table is compacted. **Erasing**
  (`MRIeraseSmallSegments(seg, mri, n)`): every frame of the voxels of each slot with fewer than `n`
  voxels set to 0 in `mri` (`MRIeraseSmallSegments: erasing (<x>, <y> <z>)` at the diagnostic
  voxel); returns the number of voxels.
- **Dilating** (`MRIsegmentDilate(seg, mri)`): an image of the segments (a clone of `mri` with
  `mri`'s frame-0 values at every segment voxel); then each of the first `count` segments in order,
  for each of its voxels present before it started (in order), looks at its 6 face neighbours
  (column offset outermost, then row, then slice, -1 before +1; positions clamped to the volume)
  and appends each whose `mri` value is not 0 and whose image value is 0, setting the image there to
  the `mri` value and adding the voxel size (of `mri`). With a threshold
  (`MRIsegmentDilateThreshold(seg, bin, thr, lo, hi)`): on `bin`, and a neighbour is taken only
  when `thr`'s value there truncated to `int` is within `[lo, hi]`. A voxel more than 500 outside
  the volume: FS-582.
- **The rest.** `MRIsegmentToImage(src, dst, seg, s)`: `src`'s frame-0 values copied at segment
  `s`'s voxels (all segments for `s < 0`) into `dst` (a clone of `src` when none); for `s >= count`
  the destination after `MRIsegmentToImage: invalid segment #<s>` (no new line at its end, nor in `MRIsegmentFill`'s). `MRIsetSegmentValue(mri, seg, s,
  v)` (FS-579 outside the table). `MRIsegmentFill(seg, s, mri, v)` (a clone of the segmented volume
  when none; `NULL` after `MRIsegmentFill: invalid segment #<s>` outside `[0, count)`).
  `MRIsegmentMax`: the first not-ignored segment with the most voxels (above 0) or -1;
  `MRIfindMaxSegmentNumber`: the last segment with the most voxels (0 for none);
  `MRImaxSegmentArea`: the most voxels of any slot of the table (-1 for an empty table);
  `MRIsegmentClearIgnoreFlags`; `MRIcompactSegments`.
- `csf_labels` (`rfa.cpp`): CSF (24), Unknown (0), the left and right lateral ventricles (4, 43),
  inferior lateral ventricles (5, 44), third (14) and fourth (15) ventricles.

## 23. Flooding the outside

- `MRISfloodoutside(src, dst)`: `dst` = a copy of `src` (in place allowed); the eight corners set
  to 1; then sweeps until one sets nothing: each sweep is eight passes, one from each corner in the
  order (0,0,0), (w,0,0), (0,h,0), (0,0,d), (w,h,0), (w,0,d), (0,h,d), (w,h,d), columns outermost,
  then rows, then slices, each running away from its corner; a voxel whose value truncated to `int`
  (FS-17 beyond `int`) is 0 becomes 1 when its neighbour towards the pass's corner along any one
  axis (the voxel itself on the volume's edge) is 1. Values other than 0 and 1 are walls.
- `MRISaccentuate(src, dst, lo, hi)`: frame 0 set to 255 where the source's value truncated to
  `int` is within `[lo, hi]`, else 0; a new destination is a volume of the source's extent and type
  with its header.
- `distance(x, y, z)`: `sqrtf((x*x + y*y) + z*z)` in single precision.

## 24. The Voronoi diagram and the soap bubble

Control values: `CONTROL_NONE` 0, `CONTROL_MARKED` 1, `CONTROL_TMP` 2, `CONTROL_NBR` 3.

- **The Voronoi diagram** (`MRIbuildVoronoiDiagram(src, ctrl, dst)`): float, 16-bit and byte
  sources (another type: `NULL` after `MRIbuildVoronoiDiagram: src type <t> unsupported`); the
  destination is of the source's type (else `mriBuildVoronoiDiagram<Float|Short|Uchar>: incorrect
  input type(s)`, the program ends; a missing destination is a clone of the source, FS-583 for a
  16-bit source). Frame 0 of the destination takes the source's value where the control value
  (converted to a byte as x86-64 does: truncated to 32 bits, low byte; for a byte source truncated
  to `int`, with `ctrl=<n>` printed when above 255) is not 0, else 0. The work volume is a copy of
  the control volume (byte or `int`, else `mriMarkUnmarkedNeighbors: all inputs must be MRI_UCHAR
  or MRI_INT`, the program ends) with `CONTROL_MARKED` replaced by `CONTROL_NBR`. Then layers: every
  voxel within the 26-neighbourhood (positions clamped) of a `CONTROL_NBR` voxel that is
  `CONTROL_NONE` becomes `CONTROL_TMP`; `CONTROL_NBR` becomes `CONTROL_MARKED`; `CONTROL_TMP`
  becomes `CONTROL_NBR`; each `CONTROL_NBR` voxel (in the float version, its value converted to a
  byte; in the 16-bit version, the work volume's byte at that column: FS-585 for an `int` control)
  takes the mean of its `CONTROL_MARKED` neighbours' destination values (summed in single precision
  in slice, row, column order; divided by `(float) n`; `nint` for 16-bit, truncated for byte). A layer counts the
  voxels that got a value (a mean of at least one marked neighbour), and the counts are taken from the number of voxels whose control value (as the
  byte above) is 0: the layers stop after one that gives no value, also when a voxel marked `CONTROL_TMP` from the start was in it, or when nothing is
  left. At the end the control volume's `CONTROL_TMP` voxels become `CONTROL_NONE`.
- **The soap bubble** (`MRIsoapBubble(src, ctrl, dst, niter, min_change)`, the destination may be
  the source): a count of 0 copies the source (a count below 0 does not: the first phase below is made, and no pass). A missing destination is a copy of the source; a given one is worked on
  as it is (the source's values are then not read: only its extent); a
  work copy of the destination is made before anything else.
  - *Float* (the control volume must be byte: `mriSoapBubbleFloat: ctrl must be UCHAR`): the box of
    the control values above 0 (`MRIboundingBox`). Per frame: every voxel within 2 of the box
    (inside the volume) that is not a control point (byte 1) takes, in place, the mean of the
    control points of its 5 x 5 x 5 neighbourhood (single precision; when there is one), and the
    largest change `|mean - old|` (single precision) is kept. Then up to `niter` passes over the box (the control
    points' own, not the one wider by 2; since the work copy is older than the first phase, what that phase wrote
    outside the pass's box is undone by the pass's copy back):
    each voxel that is not a control point gets in the work copy the 3 x 3 x 3 mean of the
    destination (`float` sum / 27.0f); the change is `|sum / 27.0 - work value|`, the work value the one before this pass (in the first pass
    the copy made before the first means), in double
    precision, kept as the largest (stored as single precision); the work copy is copied into the
    destination (every voxel and frame), the box grows by one voxel, and the passes stop after one
    whose largest change (the first phase's included in the first pass) is below `min_change`,
    else the largest change restarts at 0. The box and the largest change carry over between
    frames. FreeSurfer runs the passes on several threads (FS-584).
  - *16-bit*: per frame, each voxel that is not a control point (the control volume's byte:
    FS-585 for wider types) first takes `nint` of the mean of the control points of its 3 x 3 x 3
    neighbourhood (`int` sum, single-precision quotient), in place; then `niter` passes as above
    without the change test (`nint(sum / 27.0f)`).
  - *Other types*: `niter` passes per frame, the control value converted to a byte, each other
    voxel's work value `nint(sum / 27.0f)` of the destination's 27 bytes (the volumes' bytes: FS-585
    for wider types), the work copy copied into the destination after each pass.
  - *Diagnostics* (`DIAG_SHOW` with `DIAG_VERBOSE`; the morphs' frames 7 to 9 print them, `specs/freesurfer-io.md` §142): before each pass
    `soap bubble iteration <i from 1> of <niter>` on standard error; float, after each pass `iter <i from 0>: max change <%f>` on
    standard output.

## 25. Validation plan (part 5)

- **Probe (black box).** `fsfilter`'s commands `seg`, `mseg` (the segmentation printed in full,
  or as its FNV-1a above 4,000 characters, after a list of operations: dilations, removal,
  compaction, images, fills, values, maxima, ignore flags, erasure), `salloc`; pattern volumes of
  up to 64 x 64 x 48 (thousands of segments; above 32,767 for FS-577; a pillar beside a
  checkerboard for FS-578); `flood`, `acc`, `dist`; `vor`, `soap` (float, 16-bit, byte, `int`
  and `long` sources; byte, `int`, float and 16-bit control volumes; given, new and in-place
  destinations). `mseg`'s heap usage is compared as `1000`. `real.py --norm`: the Voronoi diagram
  and soap bubble of `nu.mgz` on recorded heads (white matter 110 as byte; `ctrl_pts.mgz` as float,
  50 passes, `min_change` 1).
- **Expected.** Every line identical under `reproduce` but those that touch memory outside a volume
  or crash (FS-579, FS-581, FS-582, FS-583, FS-586); the default identical but where a noted defect
  it corrects changed the result. Observed: segments at seeds 7 (123 cases), 13 and 17 (333 each),
  flooding at 7, 13 and 17 (480 each), Voronoi and soap bubble at 7, 13 and 17 (778 each): 0
  different in either mode; `real.py --norm` on three recorded heads (six bias fields of 256³
  voxels): 6 identical in either mode (observed).

## 26. The intensity normalisation

State of a program run: the control points from a file or a label (voxel triples), the names under
which the control volume and the bias field are written (none by default), and whether the volume
size of rejected control points was reported. `WM` = 110 (`DEFAULT_DESIRED_WHITE_MATTER_VALUE`); a
`wm_target` of exactly 0 means `WM`. A control volume is read and written as bytes at `(x, y, z)` of
frame 0 (FS-587 for another type, FS-588 when smaller than the source). Windows read positions
clamped into the volume; a half-width beyond 500 (or one that is not a number) is FS-589. "Truncated"
is x86-64's conversion to `int` (FS-17 beyond its range).

- **The spline normalisation** (`MRIsplineNormalize(src, dst, &field, inputs, outputs, n)`; a
  16-bit source has its own form): `RAN` (read with `atof`; 0 when unset); with `&field`, a byte
  picture of 25 x height made when none is given; `n` cut to 80; `Starting OpenSpline(): npoints =
  <n>` on standard output (not for 16-bit sources); the natural cubic spline through `(inputs,
  outputs)` (`specs/burkardt-spline.md`'s `OpenSpline`/`OpenSplint`); for each row `y` the spline's
  value `frac` at `y` (the picture's row: the low byte of `nint(110 / frac)`); each voxel
  `nint(val * frac + randomNumber(0, RAN))` (the product in single precision, the sum in double;
  one draw per voxel, in z, x order within the row) clamped to `[0, 255]`. Without a destination, a
  clone of the source. The 16-bit form writes 16-bit numbers into the destination (FS-587).
- **The windows** (`MRInormInit(mri, mni, above, below, wsize, wm, sigma)`): zero arguments take
  14 windows above the Talairach origin, 9 below, `wsize = nint(10 / ysize)`, `WM`, sigma 2 (when
  `|sigma| < FLT_EPSILON`). With a Talairach transform: `talairach transform` and the 4 x 4 matrix
  (rows from the transform's first three rows, `MatrixPrint`) on standard error, then `INFO:
  Modifying talairach volume c_(r,a,s) based on average_305` (the destination's centre (-0.095,
  -16.51, 9.75) as floats) or, with `NO_AVERAGE305` set, `INFO: tal dst c_(r,a,s) not modified`;
  the origin is `MRItalairachToVoxelEx` of (0, 0, 0) rounded (failure: the error `MRInormComputeWindows:
  could not find Talairach origin`, returning the error code). Without one: `no Talairach xform
  detected - using skull bounding box to determine origin` on standard output, the box of
  `MRIfindApproximateSkullBoundingBox(mri, 50)`: x and z its centre (truncated), y its top plus
  `75 / ysize` (single precision, truncated). Window `i` (of `above + below`, at most 80: FS-591):
  y from `origin_y - step * above`, each `step = nint(wsize / 2)` lower; height `wsize`; 120 wide
  centred on the origin (`x = x0 - 60`); depth 120 + 24 (`nint(120 * 0.2)`), `z = z0 - (60 + 24)`.
- **The peaks** (`MRInormFindPeaks(mni, inputs, outputs)`): each window's histogram smoothed with
  sigma (`HISTOsmooth`, one smoothed histogram reused), its last peak between bins 3 and `nbins - 3`
  (`HISTOfindLastPeakInRegion`, window 7, 15 %); a window without one is left out; the others give
  `input = y + dy / 2` (in single precision, not a whole division: `y + 3.5` for a window of 7 rows) and `output = ` the unsmoothed histogram's bin value at the peak. Then the
  check below, and each kept output becomes `wm / output` (single precision).
- **The peak check** (`MRInormCheckPeaks(mni, inputs, outputs, n)`): 0 peaks when `n < (above +
  below) / 3`. The maximum gradient is `mni`'s (1 when `|g| < FLT_EPSILON`). The candidates are the
  entries `above - 7`, `above - 4`, `above - 1` (fewer than 7 above: FS-591; past `n`: FS-590, by
  default each taken as at most `n - 1`); the start is the middle one when its output lies between
  the others' (`I >= min(U, D) && I <= max(U, D)`, `min` the first when smaller, `max` the first
  when not smaller), else the upper when it lies between the other two, else the lower. From the
  start forwards, each peak `s` is dropped when `|(out[s] - out[last]) / (in[s] - in[s - 1])|` (single
  precision) exceeds the maximum gradient or `s - last > 2`, else it becomes `last`; backwards the
  same with `out[last] - out[s]` and `in[s + 1] - in[s]`. The kept peaks move to the front in order;
  their number is returned.
- **Control points in a window** (`MRInormFindControlPointsInWindow(src, wm, above, below, ctrl,
  whalf_mm, debug, &n, scan_type, not_control)`): half-width `nint(whalf_mm / xsize)`; thresholds
  `floor(wm - below)`, `floor(wm + above)` (single precision); into the given control volume (or a
  new byte one with the source's header): voxels already above 0 and those the `not_control` volume
  marks (above 0) are skipped; a voxel whose truncated value and every truncated value of its window
  lie within the thresholds (compared as floats) becomes 128, any other 0. `n` is the count of new
  ones; with `Gdiag` and the debug string, `<debug> <n> <k>x<k>x<k> control points found` on
  standard error.
- **Gentle control points** (`MRInormGentlyFindControlPoints(src, wm, above, below, ctrl,
  not_control)`): into the given control volume (or a new byte one with the header): first, voxels
  equal to 1 count and stay; others (unless `not_control` marks them) with truncated values within
  `[wm - 1.5 below, wm + 1.5 above]` (double precision, truncated, then kept as a byte: FS-592) and a
  window of half-width `ceil(3 / xsize)` within them become 128, else 0; then, among voxels whose
  value truncates to 0 (but those `not_control` marks), those within `[wm - below, wm + above]` (single precision, then bytes) with a
  window of `ceil(2 / xsize)` become 128. Then the outlier removal (2 neighbours), the file's points
  (255), the count, and the volume binarised (`>= 1` to 1, else 0). **A control volume of another type than bytes** (`reproduce`, FS-587; its rows as they
  lie in memory, column `x` meaning byte `x` of the row): the first search asks byte `x` (1 counts and stays) and writes byte `x`
  (128 or 0); the second looks at a voxel when the volume's own **number** at column `x` truncates to 0, and writes byte `x`, 128 or **0**; the
  outlier removal reads and writes bytes; the last step binarises the volume's own numbers (**observed**: 48 calls with 8, 16, 32 bit and real volumes). With the diagnostic voxel inside the volume, before the field is built: `(<x>, <y>, <z>) is a control point (T1=%2.0f)`, or
  `... is NOT a control point (T1=%2.0f)`, on standard output (the three-dimensional search and the pruning print this line too, and the search `val <v> - setting (<x>, <y>, <z>) as a control point` when that voxel becomes one; there `<v>` is the last voxel of the window looked at, the one at `+half` on each axis, clamped to the volume, truncated: not the voxel's own value).
- **Outlier removal** (`min_nbrs`): in scan order, each voxel above 0 whose 3 x 3 x 3 neighbourhood
  (clamped: an edge voxel counts itself again) holds fewer than `min_nbrs + 1` voxels above 0 is
  set to 0 (later voxels see it).
- **Control points from a file** (`MRI3dUseFileControlPoints(mri, fname)`): nothing for `nofile`
  (any case); the points of `MRIreadControlPoints` (none when it fails); `FS_THRESH_CTRL` (`%f`; 0
  when unset; FS-593 when not a number), `thresholding control points at %2.1f` (`... at 60.0`, no brackets) when above 0; for
  tkregister coordinates each point whose voxel (the position rounded) is at most the threshold is
  reported `unlikely control point <i> - (<x>, <y>, <z>) = <v>` (`%2.1f` of the position, `%2.0f`
  of the voxel at the truncated position) and, with `FS_THRESH_CTRL` set, `FS_THRESH_CTRL detected
  in env - deleting <k> control points`, removed (FS-594), and the rest written to
  `control.edited.dat` (`MRIwriteControlPoints`, tkregister). The state's points: each position
  (`MRIsurfaceRASToVoxel`, or `MRIworldToVoxel` for scanner coordinates; another flag: the error
  `MRI3dUseFileControlPoints has bad useRealRAS flag <n>` ends the program) rounded.
- **From a label** (`MRI3dUseLabelControlPoints(mri, label)`): the label's points (made voxel
  coordinates by `LabelToVoxel` unless they are) rounded; `read in <n> label control points`; returns 0.
- **Adding them** (`MRInormAddFileControlPoints(ctrl, value, mri)`): each point inside the control
  volume: when `mri` is given and its voxel is not above 0, `control point <i> @ (<x>, <y>, <z>),
  MRI=<truncated>, skipping!!!!!` (rejected); else the control voxel becomes `value`'s low byte
  (counted when it was 0). A point outside: `control point <i> @ (<x>, <y>, <z>) not in volume,
  skipping!!!!!` (rejected). With rejections the error `!!!!! <n> control points rejected for being
  out of bounds !!!!!!` (FS-595/596) and, once per run, the error `volume size (<w>, <h>, <d>)` (each with a new line of its own). Returns the
  count.
- **The bias image** (`MRIbuildBiasImage(src, ctrl, bias, sigma)`; a new volume whatever `bias`
  is): `building Voronoi diagram...`; a clone of the source with the control points' Voronoi diagram
  (§24); `performing soap bubble smoothing, sigma = <%g>...`; smoothed in place by the Gaussian
  `MRIgaussian1d(sigma, -1)` (§9-10); then, in x, y, z order, each control voxel above 0 set back to
  the source's value.
- **The gentle normalisation** (`MRI3dGentleNormalize(src, bias, wm, norm, above, below,
  only_file, sigma, not_control)`; `norm` may be the source): without a bias field, the control
  points (the gentle search, or with `only_file` the file's points alone at 255: none or a mean of
  their voxels `|mean| < FLT_EPSILON` copies the source into `norm` and gives the error
  `MRI3dGentleNormalize: mean = <%2.1f>, nctrl = <n>, norm failed`; else `only using <n> control
  points from file, mean <%2.1f>, scaling by <%2.2f>...` on standard error and the source multiplied
  in place by `(float)(wm / mean)`; `WRITE_CONTROL_POINTS` writes `c.mgz`), written under the
  control volume's name when set, binarised, then the bias image (written under the bias name when
  set). Each voxel: `s`, `b` the truncated source and bias values; `s * wm / b` in single precision
  (`s` itself where `b` is 0), at most 255 in a byte destination.
- **CSF in a window** (`csf_in_window(mri, x0, y0, z0, max_dist, csf)`): 1 when a voxel of the
  window of half-width `nint(max_dist / xsize)`, at a distance `sqrt(dx² + dy² + dz²)` (from the
  clamped positions; single precision, summed in that order) not beyond `max_dist`, is at most
  `csf` (scanning x, then y, then z), else 0.
- **The bias correction** (`MRIapplyBiasCorrectionSameGeometry(in, bias, out, target)`; `out` may
  be `in`): in x, y, z order each voxel `(target / b) * v` in double precision (`b` the bias sampled
  at the voxel's own position, `MRIsampleVolume`; the quotient's NaN wins over the value's), stored
  as float. Without `out`, a clone of the input.

## 27. Validation plan (part 6)

- **Probe (black box).** `fsfilter`'s commands `spl` (float, byte, 16-bit and `int` sources; new,
  given (sometimes float for a 16-bit source) and in-place destinations; the bias picture; `RAN`
  unset, a number, a negative number or text; 0 to 82 spline points, some outputs 0 or NaN), `ninit`
  (an ellipsoidal head of up to 36 x 40 x 36 bytes; no transform, a transform and its inverse, the
  inverse alone; `NO_AVERAGE305`; window counts up to 90), `npk` (both functions; 7 to 29 windows of
  histograms of 7 to 48 bins with a moving peak and empty windows; the peak arrays given in full),
  `gfc`, `fcw` (tissue-like volumes, voxel sizes including 0, NaN and 0.001, thresholds that wrap,
  given control volumes of other types and extents, masks), `afc` (two calls: the size reported
  once), `bbi`, `g3d` (given bias fields, `only_file`, in-place and byte destinations), `abc`
  (NaN-rich values and bias, a NaN target), `ufc` (control-point files with comments, `useRealRAS
  1`, trailers; `FS_THRESH_CTRL` numbers and text; `control.edited.dat` compared up to its `written
  by` line). The number of FS-596's message is masked on both sides. `real.py --gentle`: the gentle
  normalisation of three recorded heads' `nu.mgz` (25, 5, sigma 8: `mri_normalize`'s first pass) and
  `T1.mgz` (12.5, 5).
- **Expected.** Every line identical under `reproduce` but those touching memory outside a volume,
  crashing or using memory never written (FS-588, FS-589, FS-591, FS-593, FS-487); the default
  identical but where a noted defect it corrects changed the result. Observed: seeds 7 (100 cases),
  13 and 17 (500 each): 0 different in either mode.

## 28. The normalisation's histogram steps

Behaviour of the one- and three-dimensional normalisations that use histograms (part 7). Messages
go to standard output unless marked *(err)*; `%2.0f` and the like are C formats.

**`MRInormFillHistograms(mri, mni)`**: for each of the `windows_above_t0 + windows_below_t0`
windows (more than 80: FS-591, an error), the window region's histogram as `MRIhistogramRegion`
makes it with 0 bins asked (one bin per intensity of the region's range, the MNI's histogram
reused), then the counts of the bins whose values lie in `[0, 30]` and in `[225, 255]` set to 0.
Returns `NO_ERROR`.

**`MRInormalize(src, dst, mni)`**: without an MNI, a zeroed one set up by `MRInormInit` with every
argument 0. The histograms (above), the peaks (`MRInormFindPeaks`, §26; the peak arrays' entries
never written are read as 0, FS-600). No peak: `ERROR: MRInormalize(): could not find any valid
peaks.`, `Make sure the Talairach alignment is correct. See ` (with its trailing blank) and
`http://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/Talairach_freeview`, then an error message
with an empty text (`ERROR_BADPARM`), result `NULL`. Otherwise `MRIsplineNormalize(): npeaks = <n>`;
with one peak `ERROR: number of peaks must be > 1 for spline` and `NULL`; else
`MRIsplineNormalize(src, dst, NULL, inputs, outputs, n)` (§26). With `DIAG_SHOW`: *(err)*
`normalization found <n> peaks:` and `<i>: <%2.1f input> --> <%2.3f output>` per peak.

**The tissue levels** (a step of the two searches below; inputs: the source and a control volume):
1. The control volume binarised at 1 (a new volume, 0 and 1). The histogram of the source's voxels
   labelled 1 (`MRIhistogramLabel`, 0 bins asked; with no such voxel its limits never move and the program ends:
   `error: Cannot allocate memory`, `error: HISTOalloc(-19999): could not allocate histogram`, status 254:
   **(observed)**, the pruning of an `only_file` normalisation without points). Its highest count's bin (the first of
   equal ones, counts above 0 only): its value `wm` (a bin outside the histogram: 0, FS-597).
   `white matter peak found at <%2.0f wm>`.
2. The whole volume's histogram (`MRIhistogram`, 0 bins: every frame), its zero bin cleared
   (`HISTOclearZeroBin`), the bins valued 0 to 5 cleared, smoothed with sigma 2 (`HISTOsmooth`):
   `hs`, bin size `bs`. With `DIAG_WRITE` and `DIAG_VERBOSE`: the plots `h0.plt` (before the
   clearing), `h.plt`, `hs.plt`.
3. The highest peak of `hs` between the bins `(int)(wm - 20)` and `(int)(wm + 20)` (sums in
   `float`, conversions truncating): its bin `wp`, its value the new `wm` (printed again as in 1).
4. `HISTOfindPreviousValley(hs, nint(wp - 5 bs))` is called (its result unused; its reads may be
   outside the histogram, which only notes). The grey matter peak `gp` =
   `HISTOfindPreviousPeak(hs, (int)(wp - 10 bs), 10)`; none (below 0): `HISTOfindBin(hs, 0.75 wm)`
   (`float` product). The valley `gv = HISTOfindPreviousValley(hs, (int)(gp - 10 bs))`; the CSF
   peak `cp = HISTOfindPreviousPeak(hs, (int)(gv - 10 bs), 10)`, none: `HISTOfindBin(hs, (float)(gp
   * 0.5))`. Products `k * bs` are `float`; differences `(float)bin - k bs` in `float`. A peak
   search started from -2^31 finds none (FS-597).
5. In `double`: `gp > 0.8 wp` → `gp = (int)(0.8 wp)`; `cp > 0.75 gp` → `cp = (int)(0.75 gp)`;
   the value of bin `gp` below 40 → `gp = (int)(0.7 wp)`; `cp <= 0` or `gv <= 0` →
   `cp = (int)(0.5 gp)` (truncation toward zero).
6. `gm peak at <%2.0f value of gp> (<gp>), valley at <%2.0f value of gv> (<gv>)`; the threshold
   bin `(2 gp + cp) / 3` (32-bit integer arithmetic, truncating division); `csf peak at <%2.0f
   value of cp>, setting threshold to <%2.0f value of the threshold bin>`. Results: the threshold's
   value, `wm`, the values of `gp` and `cp`. Every bin read outside `hs` (negative, or past its
   allocated bins) is 0 with FS-597.

**`MRInormFindControlPoints(src, wm_target, above, below, ctrl, which, scan_type, not_control)`**
(`wm_target` 0 means 110; `scan_type` has no effect): into `ctrl`, or a new byte volume of the
source's size with its header.
1. The file's control points (`MRInormAddFileControlPoints(ctrl, 255, src)`, §26).
2. The first search: `MRInormFindControlPointsInWindow(src, wm_target, (float)(1.5 above - 5p),
   (float)(1.5 below + 5p), ctrl, 3, "", ...)` for p = 0, 1, ... (the products and sums in
   `double`) until a pass reports 10 or more new control points; after the pass with p = 10
   FreeSurfer stops with the error `MRInormFindControlPoints: could not find enough control points`
   (`ERROR_UNSUPPORTED`) and `NULL` whatever that pass found (FS-599: by default a last pass that
   found 10 or more is kept).
3. One more window search with `above`, `below` at half-width 2 mm.
4. The tissue levels of `src` under `ctrl` (above): `wm`, `gm`. Then `ctrl` cleared to 0.
5. The second search: the window search with `(float)ceil(1.5 above + 5p)` and
   `(float)ceil(1.5 below + 5p)`, half-width 3 mm, for p = 0, 1, ... until a pass reports 10 or
   more (no limit: FS-598, where no later pass can reach 10 the port stops with an error).
6. `low = wm_target - floor((wm - gm) / 3.0)` (`double` division, `float` result); `low =
   max((double)wm_target - 1.5 below, low)` (`a >= b ? a : b`, then `float`); the window search
   with `ceilf(above)`, `ceilf(wm_target - low)` at 2 mm.
7. `q = (wm - gm) / 4` (`float`), `low = wm_target - q`, `hi = above + wm_target`, the
   half-width `h = (int)ceilf(1 / xsize)` (FS-589 when too wide). A working copy of `ctrl`.
8. With `which >= 1`, repeated until a pass adds none: in z, y, x order, each voxel not marked in
   `not_control` (above 0), not a control point, whose value `v0` lies in `[low, hi]`: its window
   of half-width `h` is scanned (z, y, x offsets, from `-h`); a voxel at or above `hi` or at or
   below `low` ends the scan (the voxel is not added); each of the 7 positions within 1 step
   (|dx| + |dy| + |dz| <= 1) that is a control point counts, its value added to a `float` sum
   (the candidate becomes 128). After the scan, mean = sum / count (`float`; 0/0 is NaN). If
   `v0 >= wm_target` or `mean - v0 < q / 2`, the working copy gets the candidate's value (0 or
   128). After the pass the working copy is copied into `ctrl`. With `DIAG_SHOW`: *(err)* `<n>
   contiguous <2h+1>x<2h+1>x<2h+1> control points added above <%2.0f low>`.
9. `low = max(low, wm_target - below)` (`float`). The working copy refreshed from `ctrl`. With
   `which >= 2`, repeated until a pass adds none: candidates as in 8; the scan counts the control
   points among the 27 positions within one step on each axis (values summed) and ends when one of
   the 7 positions of 8 has a value above `hi` or below `low`; a candidate with 4 or more such
   control points and no such value, and `v0 >= wm_target` or `mean - v0 < q / 2`, becomes 128 in
   the working copy. *(err, `DIAG_SHOW`)* `<n> contiguous 6-connected control points added above
   threshold <%2.0f>`.
10. `mriRemoveOutliers(ctrl, 2)` (§26), the file's control points again (255). *(err,
    `DIAG_SHOW`)* `<n> control points found.` (the count: the last pass of step 5, plus step 6,
    plus the growth of steps 8 and 9, plus the file's points of step 10).
With a diagnostic voxel `(Gx, Gy, Gz)` (`Gx >= 0`): `after 7x7x7 - (x, y, z) is [NOT ]a control
point` after step 5, `after 5x5x5 - ...` after 6, `after 3x3x3 - ...` after 8, `after 6-connected
- ...` after 9, and at the end `(x, y, z) is[ NOT] a control point (T1=<%2.0f>)`.

**`MRI3dNormalize(orig, src, wm_target, norm, above, below, only_file, prune, bias_sigma,
scan_type, not_control)`** (`wm_target` 0 means 110):
1. A `float` copy of `src` (`MRIchangeType(src, MRI_FLOAT, 0, 255, 1)`: values unscaled). Without
   `norm`, the result is a copy of that copy (so a `float` volume).
2. One pass: the control points of `MRInormFindControlPoints(copy, wm_target, above, below, NULL,
   2, scan_type, not_control)` (`NULL`: the error `MRInormFindControlPoints failed`,
   `ERROR_UNSUPPORTED`, and the program's end); with `only_file`, a new byte volume with the copy's
   header holding the file's control points (255), *(err)* `only using <n> unique control points
   from file...`, and with `WRITE_CONTROL_POINTS` set `writing control point volume to cp.mgz` and
   that file.
3. With a control volume name set (`MRI3dWriteControlPoints`): *(err)* `writing control point volume
   to <name>...`, the copy's header given to it, written. Then binarised at 1 (0 and 1).
4. With `prune > 0`, the grey matter pruning (below) of the control points against `orig`.
5. The bias field (`MRIbuildBiasImage(copy, ctrl, bias_sigma)`, §26); with a bias name set:
   *(err)* `writing bias field volume to <name>...` and the file. With `DIAG_WRITE` and
   `DIAG_VERBOSE`: *(err)* `writing out control and bias volumes...` and `src<k>.mgh`,
   `ctrl<k>.mgh`, `bias<k>.mgh` (k counting the calls of the run).
6. Each voxel in z, y, x order: `s` the copy's value, `b` the bias's; `n = s` when `|b| <
   FLT_EPSILON`, else `(wm_target * s) / b` (`float`, `wm_target` the first operand); at most 255
   when `norm` holds bytes; written with `MRIsetVoxVal`. At the diagnostic voxel: `bias at (x, y,
   z) = <%2.1f b>, T1 <%2.0f s> --> <nint(n)>`.
7. Unless `only_file`, `norm` is copied into the float copy (`MRIcopy`; its messages are FreeSurfer's),
   then discarded.

**The grey matter pruning** (`remove_gray_matter_control_points(ctrl, src, wm_target, above, below,
...)`, `src` = `orig`):
1. The tissue levels of `src` under `ctrl`: the threshold `csf`, `wm`, `gm`. `using csf threshold
   <%2.0f csf> for control point removal`.
2. `inside` = a copy of `ctrl`; twice: `after <n> erosions, <k> voxels remaining` (k = voxels of
   `inside` equal to 1), the erosion of `inside` (`MRIerode`); when it leaves 100 or fewer voxels of
   1, stop (not kept), else it becomes `inside`. `outside = ctrl - inside` (`MRIsubtract`).
3. A new `inside`: the window search of `src` with `wm_target`, `above`, `below`, half-width 3 mm
   (no control volume given, no message); binarised at 1; eroded in place; fewer than 100 voxels of
   1: `MRInormGentlyFindControlPoints(src, wm_target, above, below, inside, NULL)` (§26) into it.
4. The half-width `h = (int)ceilf(4 / xsize)`. With `DIAG_WRITE` and `DIAG_VERBOSE`: `writing
   control point and src files for call <k>...` and `co<k>.mgz` (outside), `ci<k>.mgz` (inside),
   `cb<k>.mgz` (ctrl), `orig<k>.mgz` (src). Diagnostic voxel: `(x, y, z) is [NOT ]a control point`
   when it is not one, else `(x, y, z) is a control point, is [NOT ]inside, is [NOT ]outside`.
5. The count `n` of pairs (an `inside` voxel, an `inside` voxel of its window, x outermost, then y,
   then z) whose second value lies above the first and below `wm_target`.
6. `d = (wm - gm) / 10` (`float`, used as `double`), `low = (wm + gm) / 2 + 10` (`float`): `wm
   standard deviation = <%2.1f d> (<n> DOFs), low wm thresh=<%2.3f low>`.
7. Each `outside` voxel (x, then y, then z), value `v0`, `hi = (float)(v0 + 2 d)`: within 4.5 mm
   of a voxel at or below `csf` (`csf_in_window`, §26) it is removed from `ctrl` (set to 0) and
   counted as close to CSF; otherwise, when `v0 <= low`, its window (x, y, z offsets from `-h`) is
   scanned for a control point of `ctrl` (as it is being changed) with a value above `hi`: at the
   first such one the voxel is removed when CSF lies within 7 mm (counted as removed), else kept
   (counted as retained). Diagnostic voxel messages: `(x, y, z)=<%2.0f v0>, is ctrl - checking for
   nbhd vals > <%2.0f hi>`, `removing voxel (x, y, z) due to csf proximity (< %2.0f mm)` of 4.5
   (` 4`), `found nbhd val <%2.0f> at (xi, yi, zi) -> removing` or `... -> retaining due to
   lack of CSF proximity`, `<n> voxels examined, (x, y, z) [NOT ]removed` (n counts the scanned
   control points since the last voxel not close to CSF).
8. The file's control points that are 0 in `ctrl` are set back to 1 (each lowering the removed
   count by one). A point outside the volume, rejected earlier with its message, is taken here without a test:
   FreeSurfer reads and writes outside the control volume (FS-588: a crash at times, **(observed)**); it reads as 0
   (the count goes down) and nothing is written, in both modes. With `DIAG_WRITE` and `DIAG_VERBOSE`: `ca<k>.mgz`.
   `<close + removed> potential gm control points removed (<retained> >7 mm from csf retained, <close> < 4.5 mm removed)`.

## 29. Validation plan (part 7)

Probe commands (`validation/probes/fs-filter`, black-box runs of FreeSurfer's library functions
by name): `nrm` (MRInormalize after MRInormInit, or without an MNI; the windows' histograms),
`nfcp` (MRInormFindControlPoints), `n3d` (MRI3dNormalize, with a separate `orig` or a copy, every
destination kind, `prune` 0 and 1, `only_file`), and on the recorded heads `nrmf` (MRInormInit and
MRInormalize of `nu.mgz`) and `n3df` (MRI3dNormalize of `T1.mgz` in place, without and with
pruning): `real.py --norm3` (observed: the 3 `nu.mgz` normalisations and the 6 `T1.mgz` volumes
identical; two heads' `gm peak` line prints a bin outside the histogram, FS-597). Generated cases: head-like ellipsoids tall in y (`nrm`), brain-like
blocks of 15 to 21 voxels a side (`nfcp`, `n3d`). Results (observed): seeds 7 and 13 (100 cases of
each command), seed 17 (200 of each): 0 different with `reproduce`, and with the default only
differences that carry a notice. FS-597, FS-598 and FS-600 cases are counted, not compared
(memory contents, a hang).

## 30. The high-signal normalisation

`mri_normalize -snr`, when the one-dimensional normalisation is not used (it failed, or `-no1d`),
normalises by the voxels of high signal and low local spread.

**`MRInormFindHighSignalLowStdControlPoints(src, ctrl)`**:
1. Without `ctrl`, a new byte volume of the source's extent with its header.
2. The window size `w = 2 (int)((7.0 / thick) / 2) + 1` (`double` arithmetic, `thick` the
   slice thickness; about 7 mm, odd): `thick` 1 gives 7, 2 gives 3, 0.5 gives 15. A quotient
   outside the `int` range or NaN (`thick` 0, NaN, or below about 1.6e-9 mm) is FS-17: FreeSurfer
   takes `INT_MIN`, whose doubling wraps to a window of 1 (`reproduce`); the default saturates it.
   A finite half-width of 2^30 or more overflows the doubling (FS-603: FreeSurfer's window wraps,
   to no voxels or a negative size; the default takes a window covering the volume). A negative
   thickness gives a negative window: no local means (left 0) and spreads of 0.
3. The local mean (`MRImean(src, w)`, §11) and standard deviation (`MRIstd(src, mean, w)`, §11)
   of frame 0; their ratio (`MRIdivide(mean, std)`: 0 where the deviation is below
   `FLT_EPSILON`); the ratio set to 0 wherever the deviation truncates to the integer 0 (below 1:
   `MRImask(ratio, std, ratio, 0, 0)`). With `DIAG_WRITE` and `DIAG_VERBOSE`: `m.mgz` (mean) and
   `s.mgz` (deviation).
4. The ratio's histogram (`MRIhistogram(ratio, 0)`: `nint(max - min + 1)` bins between its minimum
   and maximum). From the top bin down to bin 1, the counts are summed in `float`; the bin `b` where
   the sum first passes 20,000 (bin 0 when it never does). *(out)* `using SNR threshold <%2.3f
   bins[b]> at bin <b>`. With `DIAG_WRITE` and `DIAG_VERBOSE`: `h.plt` (the histogram's plot) and
   `rb.mgz` (the ratio).
5. The 6-connected segments of the ratio within `[bins[b], 2 bins[last]]` (`MRIsegment`, §22). The
   largest (`MRIsegmentMax`: the first with the most voxels) is `s1`; with `s1`'s voxels set aside,
   the largest again is `s2` (-1 when there is none). The ratio's values at the voxels of `s1`, then
   of `s2`, are written into `ctrl` (`MRIsegmentToImage`; `s` -1 writes the voxels of every
   segment, of which only `s1`'s are set aside: none).
6. *(out)* `using segments <s1> and <s2> with <n1> and <n2> voxels, centroids (<%2.0f cx1>,
   <%2.0f cy1>, <%2.0f cz1>) and (<%2.0f cx2>, <%2.0f cy2>, <%2.0f cz2>)`, the counts and the
   segments' centroids. FreeSurfer keeps `s1`'s count in a `float` while it looks for `s2`, so a
   count above 16,777,216 can print rounded (FS-602; the default prints the exact count). For a
   segment -1 FreeSurfer prints whatever memory lies before its segment table (FS-601; with no
   segment at all it also writes into that memory, and it can crash): the port prints 0 for that
   segment's count and centroid in both modes.
7. `ctrl` binarised at 1 (values of at least 1 become 1, the others 0). With `DIAG_WRITE` and
   `DIAG_VERBOSE`: `csnr.mgz`. At the diagnostic voxel: `(x, y, z) is [NOT ]an control point` (its
   byte in `ctrl`).

**`MRInormalizeHighSignalLowStd(src, norm, bias_sigma, wm_target)`**:
1. Without `norm`, a clone of the source (its type and header; voxels 0 until written).
2. The control points above, the file's control points added (`MRInormAddFileControlPoints(ctrl,
   255, src)`, §26), binarised at 1; the bias field (`MRIbuildBiasImage(src, ctrl, bias_sigma)`,
   §26).
3. Each voxel in z, y, x order: `s` the source's value, `b` the bias's; `n = s` when `b` is
   exactly 0 (a NaN bias divides), else `(s * wm_target) / b` (`float`, the source value the first
   operand of the product, the product the first of the quotient: the NaNs' bits); at most 255 when
   `norm` holds bytes; written with `MRIsetVoxVal`. `norm` may be the source itself (each voxel is
   read before it is written).
4. With `DIAG_WRITE` and `DIAG_VERBOSE`: `bsnr.mgz` (the bias) and `nsnr.mgz` (the result).

## 31. Validation plan (part 8)

Probe commands: `hsc` (MRInormFindHighSignalLowStdControlPoints with a slice thickness, with or
without a control volume), `hsl` (MRInormalizeHighSignalLowStd, every destination kind, control
points from a file), and on the recorded heads `hslf` (MRInormalizeHighSignalLowStd of `nu.mgz` and
`T1.mgz` into a new volume, wm 110, bias sigma 8): `real.py --snr` (observed: the 6 volumes
identical with `reproduce` and with the default). Generated cases: volumes of 32 x 32 x 28 to 32
voxels (more than the 20,000 voxels of the threshold) with regions of high mean and low spread
(two slabs, three slabs, cells of 6 voxels, one block) among regions of low mean and high spread,
now and then a one-voxel margin of 0; small cubes with odd thicknesses (0, NaN, infinity, -1,
-0, 100, 0.25). Results (observed): seeds 7 (20 cases of each), 13 and 17 (100 of each): 0
different with `reproduce`, none without a notice with the default. Cases with fewer than two
segments (every small volume, single blocks: about 40 %) are counted, not compared (FS-601:
memory contents, or a crash, which FreeSurfer shows in about one case in ten).

## 32. The CSF count of the random-forest features

**`MRIcountCSFInNbhd(seg, wsize, x, y, z)`** (`mri_rf_label`, `mri_rf_train`): the voxels of the
`wsize` window around `(x, y, z)` whose label is CSF (24), unknown (0), the left or right lateral
ventricle (4, 43), the left or right inferior lateral ventricle (5, 44), the third or fourth
ventricle (14, 15), counted label by label in that order by `MRIcountValInNbhd(seg, wsize, x, y,
z, label)` (`specs/freesurfer-volume.md`: half-width `(wsize - 1) / 2`, positions clamped by the
index tables, its error past them), the total an unsigned 32-bit sum returned as a signed one.
Probe command `ccsf <seg> <wsize> <x> <y> <z>` (label volumes of 1 to 12 voxels a side, every
voxel type the generator writes, windows -1 to 9, positions inside, at and past the faces).
Results (observed): seeds 7 and 13 (200 cases each): 0 different in both modes.

## 33. A surface drawn into volumes: the shell, the ribbon, the bounding volume, the interior

These take a surface (the surface library, `specs/freesurfer-surfio.md`) and convert its points to
voxels with §118 of that spec. A sample's voxel is `nint` of each coordinate (`(int)(f - 0.5)`
below 0, `(int)(f + 0.5)` otherwise); a coordinate that is NaN or rounds beyond `int` lands outside
every volume (no notice: the official build's `INT_MIN`). A count `(int) ceil(x)` that is NaN or
beyond `int` is negative, and the face is skipped.

- **The shell** (`MRISshell(src, mris, dst, clearflag)`, `mris_volmask`'s ribbon): without a
  destination, a volume of the source's extent and type with its header; `clearflag` not 0 clears
  it. For each face, its corners `v0 v1 v2` (single precision) give `d0 = |v1 - v0| / xsize`, `d1 =
  |v2 - v1| / ysize`, `d2 = |v0 - v2| / zsize` (the destination's voxel sizes; each length `sqrtf`
  of `(dx² + dy²) + dz²`; all single precision), `dmax = d0` when `d0 >= d1` and `d0 >= d2`, else
  `d1` when `d1 >= d0` and `d1 >= d2`, else `d2`; `numu = (int) ceilf(2 d0)`, `numv = (int)
  ceilf(2 dmax)`. For `v` from 0 to `numv`: `p0 = v0 + ((v2 - v0) v) / numv`, `p1 = v1 + ((v2 - v1)
  v) / numv`, and for `u` from 0 to `numu` the sample `p0 + ((p1 - p0) u) / numu` (per coordinate,
  `v` and `numv` as `float`, single precision, operations in that order), converted to the source's
  voxels by the cached conversion (§118 of the surfio spec, FS-604); a voxel inside the destination
  is set to 255.
- **FS-606** (kept, rule C). A face whose first two corners are at one point (`numu` 0; all three:
  `numv` 0 too) gives only NaN samples (`0 / 0`), so it draws nothing; on a closed surface its edges
  are drawn by the neighbouring faces. Kept in both modes, noted.
- **The ribbon** (`MRISribbon(inner, outer, src, dst)`): with `Gdiag`'s show and verbose bits,
  `MRISribbon: Creating new (_inter)MRI of <w>, <h>,<d>...` on standard output; a work volume of the
  source's extent and type with its header; without a destination (`MRISribbon: Creating new
  (_dst)MRI...` with those bits) one more; `Creating volume inside outer shell...`. The outer
  surface's shell in the work volume (cleared first), flooded from outside (§23), the values 1 to
  254 accentuated (§23: 255 there, else 0), complemented (1 where 0, else 0: the inside of the outer
  surface). `Creating volume outside inner shell...`: the inner surface's shell in the destination
  (cleared first), flooded from outside. `Finding intersection of volumes...`: the destination
  becomes the smaller of the work volume and itself (both truncated to `int`; volumes of other
  extents end the program, `MRIcheckVolDims`), then the values 1 to 255 accentuated: 255 from the
  outer surface's shell to the inner surface's shell, both included, else 0.
  `Done with intersection...`.
- **The bounding volume** (`MRISmakeBoundingVolume(mris, resolution)`, `mris_place_surface`'s T2
  and FLAIR steps): a header of the surface's volume geometry; the corners of the surface's
  bounding box (`xlo ylo zlo`, `xhi yhi zhi`, as `double`s) converted to its voxels by the direct
  conversion; per axis `lo = (int) floor(min)`, `hi = (int) ceil(max)` (`min` the second corner's
  value when it is below the first, else the first's; `max` the second's when the first is below
  it, else the first's: a NaN takes the first corner's; FS-17 beyond `int`), `n = hi - lo + 1`; the
  extent `(int) ceil(((float) n * size) / resolution)` (the product in single precision, the
  quotient and `ceil` in double; FS-17 beyond `int`). A new `float` volume of that extent, with the
  geometry's direction cosines, the voxel size `resolution` (as `float`) on every axis and as its
  centre the geometry's scanner RAS of the voxel `lo + n * 0.5` per axis (each stored as `float`;
  the geometry's vox2ras in `float` times that vector). Its cached matrices are not made again.
  **FS-607**: an extent `hi - lo + 1` beyond `int` (a box spanning more than 2^31 voxels) wraps in
  FreeSurfer; by default the program ends with `MRISmakeBoundingVolume: the surface spans <n>
  voxels of its volume geometry, more than an int holds` (as an error, `ERROR_BADPARM`; rule B),
  noted; `reproduce` wraps.
- **The interior** (`MRISfillInterior(mris, resolution, dst)`; `mri_surf2volseg`, `mris_place_surface`,
  the laminar volume fractions): first the surface's metric properties (`MRIScomputeMetricProperties`).
  Without a destination: a `float` volume of `(int) ceil((hi - lo) / resolution)` voxels per axis
  (the box's extent in single precision, divided in double; FS-17 beyond `int`), voxel size
  `resolution` (`MRIsetResolution`), and as vox2ras the identity with `resolution` on the diagonal and
  the box's low corner plus the geometry's centre (single precision) as translation
  (`MRIsetVoxelToRasXform`, with its messages). The destination is cleared. Work volumes of its extent
  and header: the cosines (`float`, 0), the distances (`float`, 10) and the shell (`int`). A map of the
  destination and the surface (§118, loaded twice). For each face, as the shell but in double
  precision with the destination's voxel sizes per axis (`d0 = sqrt(((x1 - x0) / xsize)² + ((y1 - y0)
  / ysize)² + ((z1 - z0) / zsize)²)`, the squares added in that order; `numv = (int) ceil(2 dmax)`,
  `numu = (int) ceil(2 d0)`; the samples `p0 + ((p1 - p0) u) / numu` in double) and the face's normal
  (the face-normal cache, made where it was deferred); each sample through the map (whose matrix's
  inverse, in `float`, is made at the first sample, again at later ones while it cannot be inverted).
  A sample whose voxel is inside: the shell voxel set to 255; the voxel's centre in surface RAS (the
  inverse times the `float` vector `(col, row, slc, 1)`) and the distance `vlen` from the sample to it
  (double); when `vlen` is not above the distance kept for the voxel, the cosine `(ux nx + uy ny) + uz
  nz` of the unit vector `(p - centre) / vlen` with the face's normal, and `vlen`, are kept (as
  `float`s; a `vlen` of 0 keeps a NaN cosine). Then the shell's bounding box with 2 voxels' padding
  (`REGIONgetBoundingBox`; with `Gdiag_no > 0` printed after `  Bounding box around shell: ` as
  `x y z  dx dy dz`); the shell cut to it as `uchar`; flooded from outside (§23); each voxel of the
  box that is on the shell or not flooded and whose cosine is at least 0 (a NaN is not) is set to 1
  in the destination. With `Gdiag_no > 0`, `  MRISfillInterior t = <seconds>` (`%g`). Returns the
  destination. FS-606 as for the shell. **FS-608**: a surface whose shell has no voxel inside the
  destination gives a box of negative size; FreeSurfer's allocation of it ends the program (`MRI::Shape::Shape():
  volume size must be greater than 0 in every dimension` three times, then `could not allocate
  memory for -999996 slices`, status 1); by default the program ends with `MRISfillInterior: the
  surface does not cross the volume (no voxel of its shell is inside it)` (status 1; rule B), noted.

## 34. Validation plan (part 9)

- **Probe (black box).** The surface probe's `fli` command (`specs/freesurfer-surfio.md` §119):
  shells, ribbons, bounding volumes and interiors of icosahedra, grids and small meshes, every
  operation on new and given volumes. `real.py` (the surface probe's folder): for three recorded
  heads and both hemispheres, the interiors of the white and pial surfaces in a copy of `aseg.mgz`
  (`MRISfillInterior(surface, 0, volume)`), the ribbon between them in `orig.mgz`'s geometry, the
  white surface's interior in its bounding volume at 0.5 mm; each result's extent, type, geometry,
  count of voxels that are not 0 and FNV-1a of its voxels.
- **Expected.** Every line identical under `reproduce`; the default identical but where a noted
  defect it corrects changed the result (FS-604, FS-605, FS-607, FS-608). Observed: the README of
  `validation/probes/fs-surfio`.

## 35. The outside distance map of a surface: the march within a label

Used by the surface library's outside distance map (`specs/freesurfer-surfio.md` §120). The
volume `V` (floats, a signed distance map's extent, all 0) and the distance map `M` (the same
extent: its start `(x0, y0, z0)` in mm and its voxels per mm `(sx, sy, sz)`) and a label volume
`Q` with a label `l`; the limit `L`; `s = +1` (§3's states and queue).

- Every point far. For each voxel `(x, y, z)` (z outermost, x innermost): its point in tkregister
  RAS `(x0 + x / sx, y0 + y / sy, z0 + z / sz)` (single precision) taken to `Q`'s voxels
  (`Q`'s tkregister vox2ras inverted; a matrix that cannot be inverted ends the program with
  `MatrixMultiply(): m1 is null` on standard output and `MatrixMultiply: m1 is null`, status
  `ERROR_BADPARM`), each coordinate truncated towards 0 to an `int`, and `Q`'s byte there compared
  with `l`. Not equal: `V = L` there (the point stays far); equal: the voxel is inside the label and
  forbidden.
- Then every voxel whose `M` is at or below 0 (or -0): `V = L` and forbidden.
- Then for each voxel (the same order), with its next neighbour along x, along y and along z (the
  voxel itself at an axis's last index), in that order: where the neighbour's inside-the-label state
  differs from the voxel's, the neighbour, and after the three the voxel itself, become alive unless
  forbidden: `V = 0.5`, and a far point joins the alive list.
- Then the trial points from the alive list (§3) and the march to `L` (§3, §4, §5).
- FS-609: `Q` is read as bytes: a label volume of another type is compared by one byte of each
  voxel's value (the byte `x` of the row); a point outside `Q` whose byte is still in `Q`'s memory
  reads that byte (another voxel's). `reproduce` does both; by default a point outside `Q` is not
  the label and a volume of another type is compared by its voxels' values (truncated). FS-614: a
  point beyond `Q`'s memory (a slice or row `Q` does not have, or a byte past its voxels) makes the
  official code read memory it does not own (a crash, or other data): in both modes such a point is
  not the label (noted).

## 36. Validation plan (part 10)

- **Probe (black box).** The surface probe's `bvl` command (`specs/freesurfer-surfio.md` §121):
  outside distance maps of icosahedra, grids and small meshes in label balls of byte, float and int
  volumes, at offsets 0 to 3 mm, resolutions 1 and 2 voxels per mm and distances 1 to 3 mm (and
  the values below their minimums), the label's absence, points outside the label volume.
- **Expected.** Every line identical under `reproduce` except the cases noted FS-614 (counted, not
  compared: the official code reads memory it does not own); the default identical but where a
  noted defect it corrects changed the result (FS-609, FS-610). The `errno` of §4: the fs-filter
  probe's distance-map commands and the surface probe's messages. Observed: the README of
  `validation/probes/fs-surfio`.

## 37. The T2 mask of the atlas registration and normalisation

**`MRImask_with_T2_and_aparc_aseg(src, dst, T2, aparc, thresh, n)`** (`mri_em_register`,
`mri_ca_register`, `mri_ca_normalize`: `-T2MASK <T2> <thresh>` without an aparc+aseg, `-AMASK
<aparc+aseg> <T2> <thresh>` with one; each passes its input volume as both `src` and `dst` and
`n = 5`): the voxels of `dst` that the T2 marks as non-brain set to 0. The aparc+aseg, when given,
is changed in place (its caller frees it).

1. The dark mask `D`: a new volume of the T2's type and extent, 255 where the T2's voxel is below
   `thresh` (compared in double precision), 0 elsewhere and at NaN (`MRIbinarize`,
   `specs/freesurfer-volume.md`). A copy of `D` is made and freed unused (only its allocation's
   messages can show).
2. With an aparc+aseg `A`: `A` binarized in place at 1 (0 below 1, 255 from 1 and at NaN), dilated
   in place (`MRIdilate`), inverted in place (`MRInot`: 1 where the value rounds to 0, else 0),
   reduced in place to its largest face-connected region (`GetLargestCC6`, §15): `A` is now 1 on
   the exterior, 0 on the dilated brain and on any exterior region cut off from the largest. Then
   `D = MRIand(D, A, D, 1)` (1 where both are at least 1; the extents must agree: `MRIcheckVolDims`'
   error otherwise) and `D` opened three times in place (`MRIopenN(D, D, 3)`: three erosions into a
   new volume, three dilations back, the first of which writes `D` only within the box of what the erosions left, grown by one:
   what `D` held outside it stays, and the two that follow grow it. FS-338: by default a real opening). Without one: `D` reduced in place to its largest
   face-connected region (`GetLargestCC6`, §15).
3. `D` inverted in place (`MRInot`): 0 now marks what is erased, 1 what is kept.
4. `n` passes (none when `n <= 0`). Each: `D` copied into the work volume `W` (a new one at the
   first pass, of `D`'s type and extent); then for every voxel `(x, y, z)` of `D`'s extent, x
   outermost, then y, then z: skipped when `D`'s value there is 0 (`MRIgetVoxVal`, a `float`
   compared with 0), skipped when `A`'s value there is 0 (too close to the brain), and otherwise,
   when the T2's value there is at least `thresh` (both `float`) and at least one of its six face
   neighbours in `D` is erased (`MRIneighborsOff(D, x, y, z, 1)`: the neighbours' bytes below 1,
   read as bytes whatever `D`'s type, `specs/freesurfer-volume.md`), `W`'s voxel set to 0 and the
   count `c` raised by 1 (`c` counts over all passes). After the voxels: `<c> T2-bright exterior
   voxels removed` and a newline on standard output, then `W` copied into `D`.
5. `MRImask(dst, D, dst, 0, 0)` (`specs/freesurfer-volume.md`: `dst`'s voxels set to 0 where `D` is
   0, the environment's `FS_MRIMASK_ALLOW_DIFF_GEOM`, its messages); the result is `dst`.

Defects (each with its `reproduce` switch):

- **FS-615** (a: a crash). Without an aparc+aseg, step 4 reads it: the official program crashes at
  the first voxel step 4 does not skip for `D` (the program ends with a segmentation fault).
  Default (rule A): the aparc+aseg's test is skipped (no voxel is too close to the brain), noted
  once. `reproduce`: at that voxel the error `MRImask_with_T2_and_aparc_aseg(): no aparc+aseg for
  the bright exterior voxels (FreeSurfer crashes here)`, status `ERROR_BADPARM`.
- **FS-616** (c). With a `dst` other than `src`, the official code masks `dst`'s own voxels and
  never reads `src`. Default (rule A): `src`'s voxels masked into `dst` (`MRImask(src, D, dst, 0,
  0)`). `reproduce`: `dst`'s own. Noted.
- **FS-617** (f). With `n <= 0`, `MRIfree: null pointer` is printed as an error (standard error,
  with the error log's form, after step 5's messages); nothing else changes. Default (rule A): no
  message, noted. `reproduce`: the message.
- **FS-618** (a: a crash). Without `dst`, the official code crashes in step 5 (after step 4's
  messages). Default (rule A): a new volume, `src` masked into it (`MRImask(src, D, NULL, 0, 0)`).
  `reproduce`: the error `MRImask_with_T2_and_aparc_aseg(): no destination (FreeSurfer crashes
  here)`, status `ERROR_BADPARM`.
- Step 4's face neighbours of a voxel on the volume's faces lie outside the volume
  (`specs/freesurfer-volume.md`, FS-289 and FS-290: another voxel's byte, or memory the program
  does not own). Observed: a recorded head's `T1.mgz` standing for a T2 at threshold 120 made the
  official code crash this way (§38).

## 38. Validation plan (part 11)

- **Probe (black box).** The fs-filter probe's `t2m <src> <dst mode> [<dst>] <T2> <aparc?>
  <thresh> <n>` (the result as the other commands print it, then the aparc+aseg after the call):
  head-like volumes of 7 to 16 voxels a side (a dark border 1 to 5 voxels thick, a bright rim
  inside it, a mixed interior; NaNs in float T2 volumes; now and then a bright voxel on the faces),
  aparc+aseg volumes with labels in a central box (holes, other extents now and then, none in one
  case of eight), every destination kind, thresholds 100, 50.5, 150, 0, 255, -1 and NaN, 5, 3, 2,
  1, 0 and -1 passes. And `t2mf <volume> <T2> <aparc+aseg> <thresh> <n>` on recorded volumes
  (`real.py --t2mask`: a head's `nu.mgz` masked in place with its `T1.mgz` standing for the T2
  and its `aparc+aseg.mgz`, thresholds 120 and 160, 5 passes, three heads).
- **Expected.** Every line identical under `reproduce` except the cases noted FS-615, FS-618 or
  FS-290 (counted, not compared: the official code crashes or reads memory it does not own); the
  default identical but where a noted defect it corrects changed the result. Observed (relay 34):
  seeds 7, 13 and 17, 255 cases each: 0 different in both modes; `real.py --t2mask`: 5 of 6
  identical, 1 counted (FS-290: the official program crashes; ds000005's `T1.mgz` at 120).

## 39. The planes of least variance (part 12, `mri_segment`'s)

Written for queue item 3.2-31 (track D, relay 56), the only program that reaches them. Labels as
§14. A *byte read* of a volume reads frame 0's byte at a voxel (a volume of bytes: its value; any
other type: the byte at the voxel's index in the row, FS-1225).

**The directions.** 22 directions `v_k` (k = 0 to 21), each `(x, y, z)`:

| k | x | y | z | k | x | y | z |
|---|---|---|---|---|---|---|---|
| 0 | 0 | 0 | 1 | 11 | 0.5257 | 0 | 0.8507 |
| 1 | 0.8944 | 0 | 0.4472 | 12 | 0.6882 | -0.5 | 0.5257 |
| 2 | 0.2764 | 0.8507 | 0.4472 | 13 | 0.1625 | 0.5 | 0.8507 |
| 3 | -0.7236 | 0.5257 | 0.4472 | 14 | 0.6882 | 0.5 | 0.5257 |
| 4 | -0.7236 | -0.5257 | 0.4472 | 15 | -0.2629 | 0.809 | 0.5257 |
| 5 | 0.2764 | -0.8507 | 0.4472 | 16 | -0.5878 | 0.809 | 0 |
| 6 | -0.4253 | -0.309 | 0.8507 | 17 | 0 | 1 | 0 |
| 7 | -0.8507 | 0 | 0.5257 | 18 | -0.9511 | 0.309 | 0 |
| 8 | -0.4253 | 0.309 | 0.8507 | 19 | -0.9511 | -0.309 | 0 |
| 9 | 0.1625 | -0.5 | 0.8507 | 20 | -0.5878 | -0.809 | 0 |
| 10 | -0.2629 | -0.809 | 0.5257 | 21 | 1 | 0 | 0 |

(the decimal values as single-precision constants). Scaling `s(a)` of a vector `a`: `a` times `1 /
m` (`float`), `m` the magnitude of `x` when it is larger than both others', else of `y` when
larger than `z`'s, else of `z`. With `e3` the table's vector: `v_k = s(e3)`; `e1 = s((e3.z e3.z -
e3.x e3.y, e3.x e3.x - e3.y e3.z, e3.y e3.y - e3.z e3.x))` (each product and difference in
`float`, in that order: first `e3.z e3.z`, then `e3.x e3.y`); `e2 = s((e1.y e3.z - e1.z e3.y, e1.x
e3.z - e1.z e3.x, e1.y e3.x - e1.x e3.y))` with the scaled `e1` and the unscaled `e3` (the second
element's sign as written). Every function below uses these scaled `v_k`, `e1_k`, `e2_k`.

**A plane's points.** For a centre `(x, y, z)` (`float`), a direction `k` and a window `w`, `h =
(w - 1) / 2` (C's integer division), the points for `yk` from `-h` to `h` (outer) and `xk` from
`-h` to `h` (inner): `b = (x + yk e2.x, y + yk e2.y, z + yk e2.z)` (`(float) yk` times the
component, added, in `float`), the point `b + xk e1` (each component `b_i + (float) xk e1_i` in
`float`).

**`MRIcentralPlaneOfLeastVarianceNormalVoxel(src, w, x, y, z)`**: for each direction in order, the
plane's points through the voxel, each rounded (`nint`) and passed through the index tables (the
nearest voxel past an edge), its byte read; `total` and `total_sq` (`+ v`, `+ v v`) and the count
in `float`; the variance `total_sq / n - (total / n)²` (0 for no point). The first direction whose
variance is below the smallest so far (starting at 100000) is kept; the loop stops at the first
direction whose variance's magnitude is below `FLT_EPSILON`. Returns the direction kept (-1 for
none; a byte volume always has one).

**`MRIcpolvMedianAtVoxel(src, k, x, y, z, w)`**: the plane's points through `(x, y, z)`, each
sampled trilinearly (`MRIsampleVolume`, `specs/freesurfer-volume.md`; the point as `double`) and
stored as `float` in order; then the first `w w` values of that table sorted ascending (glibc's
`qsort`: the order of equal values as glibc's merge sort leaves them; NaNs compare equal to
everything) and the value at `w w / 2` returned. For an even or negative `w` the table holds
`(2h + 1)^2` samples, fewer than it sorts (FS-1217: the rest is memory never written; `reproduce`
reads it as 0); more than 256 values (`|w| >= 17`) overrun it (FS-1218).

**`MRIcpolvMedianCurveVoxel(src, labeled, x0, y0, z0, w, len, gray_hi, wm_low)`**: the direction
`k` of the least variance plane through the voxel; its normal `n = v_k / |v_k|` (`|v_k|` the square
root of `vx vx + vy vy + vz vz` in `float`). Then for `dist` from `-len` while `dist <= len`, adding
`0.25` each time (`float`): the centre `(x0 + n.x dist, ...)` (`float`), the plane's median there
(`MRIcpolvMedianAtVoxel`), kept with `dist` in tables of 200 (FS-1216: a 201st position overruns
them). With `white_dist = gray_dist = 1000`, `what = MRI_AMBIGUOUS`, `gray_val = white_val = val =
-1`: a median at or above `gray_hi` with `|dist| < white_dist` sets `white_val`, `white_dist =
|dist|`; else a median at or below `wm_low` with `|dist| < gray_dist` sets `gray_val`, `gray_dist`.
At `|dist| < FLT_EPSILON` (the centre): `val` is the median; it makes `what` white (at or above
`gray_hi`) or not white (at or below `wm_low`), and when it did, the function returns `what` at once (unless
`DIAG_WRITE` and `DIAG_VERBOSE` are both set); a centre between the two goes on to the end of the curve. After the
loop (with both diagnostics: `med.plt` in the working folder, one line `%2.2f  %2.3f` of `dist`, median per position):
when `white_dist > len`, the medians above both `white_val` and `wm_low` raise `white_val` (in order,
`white_dist = |dist|`), and a `white_dist` below `FLT_EPSILON` makes it white; when `gray_dist >
len`, `gray_val = 10000` and the medians below both `gray_val` and `gray_hi` lower it (`gray_dist =
|dist|`), and a `gray_dist` below `FLT_EPSILON` makes it not white. Still ambiguous: white when
`white_dist < gray_dist - 0.75`, not white when `gray_dist < white_dist - 0.75` (in `double`);
still ambiguous: not white when `white_dist > 2`, else not white when `|white_val - val| > |gray_val
- val|` (`float`), else white.

**`MRIcpolvMedianCurveSegment(src, labeled, NULL, w, len, gray_hi, wm_low)`**: prints
`MRIcpolvMedianCurveSegment(): wsize=<d>, len=<g>, gmhi=<g>, wmlow=<g>`; a copy of the labels; for
each slice `DiagShowPctDone(z / (d - 1), 5)`, each voxel of the source's extent whose label (byte
read) is `MRI_AMBIGUOUS` gets `MRIcpolvMedianCurveVoxel`'s label in the copy (a byte written),
counted white or not white. Then `  <n %8d> voxels processed (<p %2.2f>%)`, `  <n> voxels white
(<p>%)`, `  <n> voxels non-white (<p>%)`, `p = 100 n / (w h d)` in `float`.

**`MRIintensitySegmentation(src, NULL, labeled, wm_low, wm_hi, gray_hi)`**: prints
`MRIintensitySegmentation() wm_low=<g>, wm_hi=<g>, gray_hi=<g>`; into `labeled` (a clone of the
source when none is given), each voxel of the source's extent: `MRI_NOT_WHITE` below `wm_low` or
above `wm_hi`, else `MRI_AMBIGUOUS` at or below `gray_hi`, else `MRI_WHITE` (`float` comparisons: a
NaN is white); `white = <n>, nonwhite = <n>, ambig = <n>, nmask = 0`. (With a minimal mask, its
second argument, only the mask's voxels above 0.5 would be set white and the others left; no
program passes one.)

**`MRImaskLabels(src, mask, dst)`**: each voxel of the source's extent: `MRI_AMBIGUOUS` where the
mask is 128, the source's value where it is 255, else 0 (`float` comparisons), into `dst` (a clone
of the source; the source itself allowed: each voxel read before it is written).

**`MRIremoveIslands(src, NULL, w, t)`**: a clone of the source (zeros); `h = w / 2`; for the slices
from `h`, their rows from `h`, every column: the voxels of the `(2h + 1)^3` window (the index
tables; itself included) that are 0 and those that are not counted; the voxel's value is set to 0
when it is not 0 and at least `t` are 0, to 200 (`THICKEN_FILL`) when it is 0 and at least `t` are
not, else kept, and written into the clone. The first `h` slices and rows stay 0.

**`MRIcpolvMaxWhiteAtVoxel(mri, x, y, z, w)`**: for each direction in order, the plane's points
rounded (`nint`) through the index tables, the voxels above 0.5 counted; the last direction with
the largest count (`>=` from 0 on: 21, the last of all, where every count is 0: **(observed)**).

**`MRIcpolvAllQuadrantsFilled(mri, x, y, z, k, w)`**: along `+e1`, `-e1`, `+e2`, `-e2` of direction
`k`, `dist` from 0.75 adding 0.75 while `dist <= (w - 1) / 2`, the point `(x + dist e_x, ...)` (or
minus) in `float`, sampled trilinearly; the first sample above 0.5 ends that side; true when every
side found one (`mri_segment` passes 5: two steps a side).

**`MRIfillPlanarHoles(mri, segment, mri, mseg)`** (the volume its own destination): `B` the
segment's image at or above 5 as 1, else 0 (`MRIbinarize`); its border `R`: `B` dilated twice
(`MRIdilate`), then 1 where exactly one of `B` and the dilation is within 1..255 (`MRIxor`), else
0. Then passes over the volume (slices outer) until one fills none: a voxel whose byte in the
volume is at most 5 and whose border byte is not 0, whose direction of most strand voxels in a
5 x 5 plane (`MRIcpolvMaxWhiteAtVoxel(B, ..., 5)`) has strand on its four sides
(`MRIcpolvAllQuadrantsFilled(B, ..., 5)`) and whose count of face neighbours at least 1 in `B`
equals its count of face neighbours at least 5 in the volume (`MRIneighborsOn`) becomes 200 in the
volume, 1 in `B` and 0 in `R`. With `DIAG_WRITE` and `DIAG_VERBOSE`: `writing binary strand and
border images...` (standard error), `binary_strand.mgh`, `strand_border.mgh`; with `DIAG_SHOW` and
`DIAG_VERBOSE`: `<n> planar holes filled` (standard error).

**`MRIthickenThinWMStrands(T1, mri, mri, thickness, nsegments, wm_hi)`** (the volume its own source
and destination: every read of "the source" below sees the volume as it is then). Prints
`MRIthickenThinWMStrands(): thickness=<d>, nsegments=<d>`.
1. `C`: the volume's islands removed (`MRIremoveIslands(mri, NULL, 3, 24)`) and closed
   (`MRIclose`, `specs/freesurfer-volume.md` §50: each voxel the largest, then the smallest value of its 3 x 3 x 3).
2. A clone `thin` (zeros): every voxel of the volume above 0 is searched along the rows (the only
   direction: `(0, 1, 0)`): downwards, `nd` (`float`) from 0 while `nd <= thickness + 1`, the
   sample of `C` at `(x, y - nd, z)` (trilinear: the voxel's value inside, the volume's outside
   value past it); the first below 5 gives `down = nd - 0.5` (`double`), none `thickness + 1`;
   upwards the same at `y + nd`. `down + up <= thickness` marks it 1 in `thin`.
3. `thin`'s connected segments (`MRIsegment(thin, 1, 255)`), each dilated five times into the
   volume (`MRIsegmentDilate`). With both diagnostics: the largest `nsegments` segments' images of
   the volume written as `seg<i>.mgh` (before) and `dilated_seg<i>.mgh` (after the dilations).
4. Total 0; for up to `nsegments` times: the largest segment not yet done (`MRIsegmentMax`; none:
   stop); `thin` cleared and the segment's image of `C` written into it (`MRIsegmentToImage`).
   Each of the segment's voxels (in its order) whose volume value is at least 5: the two searches
   of step 2 in the volume itself with the limit `TOO_THIN + 1 = 3` (`nd <= 3`); while `up + down
   <= 2`: when `up <= down` the voxel `(x, nint(y + up + 1.5), z)` must lie in the volume (else the
   error `ERROR: MRIthickenThinWMStrands: invalid x,y,z!`, a new line in its text, and this voxel is done: the next follows); when it is
   inside the T1's extent and 0 in the volume, `up` is to grow and the voxel `(x, nint(y + up +
   0.5), z)` becomes 200 in the volume and in `thin` when the T1 there is below `wm_hi` (counted);
   when `up >= down` the same downwards (`y - down - 1.5`, `y - down - 0.5`; no extent test beyond
   the volume's); the grown sides add 1; `up + down <= 2` again; neither grew: the loop ends. With
   `DIAG_SHOW` and `DIAG_VERBOSE`: `<nseg>: segment <i>, <n> voxels, filled = <f>, total = <t>`
   (standard error). The segment is marked done. Then passes over the volume's interior (slices,
   rows, columns from 1 to the extent - 2) until one fills none: a voxel 0 in the volume with a T1
   below `wm_hi`, with `thin` not 0 on both sides along a row, a column or a slice, and no voxel
   of its 3 x 3 x 3 (itself included) that is not 0 in the volume but 0 in `thin`, becomes 210
   (`NBHD_FILL`) in both (counted). Then the planar holes (`MRIfillPlanarHoles(mri, thin, mri,
   ...)`).
5. `  <n %2d> segments, <total> filled` (the planar holes are not in the total); the segments' done marks cleared. With both diagnostics:
   `thin.mgh`.

**`MRIcomputeClassStatisticsSeg(norm, seg, ...)`**: the white matter (labels 2, 41, 251 to 255) and
the cortex (3, 42) masks of `seg` (`MRImatchSegs`), `norm`'s statistics over each (§20's
`MRIsegStats`): `wmstats  n=<%6d>, mean=<g>, std=<g>, min=<g>, max=<g>`, then `ctxstats n=...`. An
empty class prints `ERROR: could not find any WM voxels` (`CTX`), returns 1 and ends there (else 0; its mean and
deviation 0; for an empty white matter the cortex's are never set: FS-1231).

**Other voxel types**: `mri_segment`, the only caller of `MRIthickenThinWMStrands`, always gives volumes of bytes. FreeSurfer's rules for others are not wanted: an
error in both modes.

Defects (behaviour; `larmorx_core::defects`): FS-1216, FS-1217, FS-1218, FS-1225, FS-1231 as
above; their switches in `specs/mri_segment.md` §6.

## 40. Validation plan (part 12)

(The open plan of §39 is §41, since the spec finisher's relay 42.)

Through the program: `specs/mri_segment.md` §7 (the open probe
`validation/investigations/freesurfer-mri-segment-probe/`, the recorded heads, the golden cases).
Every function of §39 is reached by `mri_segment`'s default path on a recorded head and on the
probe's small volumes (the thin plate one voxel thick and the two voxels thick one reach the
thickening, the planar holes and the neighbourhood filter).

## 41. Validation plan: what `mri_segment` uses (black box)

Made ready for the clean room by the spec finisher's relay 42 (2026-12-22): §9 (the Gaussian kernel and the
convolutions), §14 (the border classification), §20 (the non-parametric classification), §22 (the connected segments)
and §39 (the planes of least variance, the thin strands, the class statistics by labels), read through as a clean-room
reader. `mri_segment` itself: `specs/mri_segment.md`, its own open probe. `mri_mask` uses nothing of this module.

### 41.1 The probe

`validation/investigations/freesurfer-filter-probe/` (its README: every command and encoding), the prebuilt
`<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_filter_probe`: the fs.volume probe with this module's commands
added (the same volumes, destinations, results and batches). For this part: `g1d`, `cv1`, `cvb`, `cvs`, `cvi`, `cvg`
(§9), `mbv`, `bcv`, `rcl`, `ccs` (§14), `rwc`, `amb` (§20), `sgm` with its operations (§22), `plv`, `pmd`, `pcv`,
`pcs`, `isg`, `msk`, `ris`, `pmw`, `paq`, `thk`, `css` (§39). `MRImaxsegment` (`mxs`) is there for `mri_watershed`'s
part, not compared yet: it prints the process's memory use. **Threads:** of this part's functions FreeSurfer runs only
`MRIconvolve1d`'s loops into a float destination on several threads (over the lines of the volume; no result depends
on their number); the probe runs one.

### 41.2 The groups and their reference hashes

`compare.py refs` on the probe `7354c7ca...` (built from larmorx `0e6c8d87`), five passes (2026-12-22, log
`oracles/logs/fs-filter-probe-r42-2026-12-22.log`; `frules1` in `...-r42-frules1-2026-12-22.log`); they agree:

| group | sections | calls | memory or crash | exit | timeout | SHA-256 |
|---|---|---|---|---|---|---|
| `fgau` | 9 | 500 | 59 | 0 | 0 | `740e1ccfd6e1392fcaf523d758132c163e09fe734753086b81899f9800140585` |
| `fbdr` | 14 | 240 | 0 | 0 | 0 | `b859a8376a92daa46b6634314376a85a64a17b2b027bff76b341e410bce9dbec` |
| `fnpr` | 20 | 150 | 1 | 0 | 0 | `26998af1606be0dee2ece9ff60c45520135d69fcba045fea3e36ddccad125157` |
| `fseg` | 22 | 260 | 4 | 0 | 0 | `604e506d4598cc1e4b43ffd84eebe54d07013bd7d997c241a707319cb5b99efa` |
| `fpol` | 39 | 260 | 0 | 0 | 0 | `35e82b26052ede6a4a79f26dc1606ffea450729a4436650741d497d5bcf72993` |
| `fthk` | 39 | 70 | 0 | 0 | 0 | `f49d3ea83964a538cc0acb7ff9e54591e8e0d7cde718313c6d43360495f693f1` |
| `frules1` | 9, 14, 20, 22, 39 | 498 | 42 | 2 | 0 | `498d11b8e332dafd6f425eb396381395970de0514d19fa5794509627ea66419d` |
| all | | 1,978 | 106 | 2 | 0 | |

(`frules1` holds fixed cases only: the same hash at every seed.) With `--seed 13`, without the cache: `fgau`
`c61bb675...` (58); `fbdr` `c5b6c386...` (0); `fnpr` `a5022d09...` (4); `fseg` `65bd5ded...` (5); `fpol` `6f58bcc7...`
(0); `fthk` `ae5ff8b4...` (0) (**(observed)**).

The memory and crash lines: convolutions of a volume that is neither bytes nor floats past the volume's end (FS-545),
smoothing a volume of several frames with one voxel along an axis (FS-163), volumes without their cached matrices
(FS-252), quotients that no bin reaches (FS-573), a segment's value set outside the table (FS-579), medians over
windows of more than 256 points (FS-1218) and curves of more than 200 positions (FS-1216). No case asks for a median
over a window of even width (FS-1217): its memory contents agree in the four runs now and then, and the line then
looks like a result. The exits: `ccs` of a volume whose largest
value is NaN or infinite.

The groups: `fgau` (500: 120 kernels of sigmas 0 to 12 and of any bits with ten maximum lengths; 220 convolutions
along each axis of volumes of every type of 1 to 7 voxels a side and 1 to 3 frames, by 1 to 11 weights, NaNs among
them, into new and given volumes of other types; 160 smoothings by a Gaussian or another kernel, in place too). `fbdr`
(240: labels and intensities of folded balls of 1 to 14 voxels a side, bytes and other types; border labels, one
voxel's classes with windows of 1 to 13, the reclassification between five pairs of limits, the class statistics).
`fnpr` (150: segmentations of folded balls with a margin, both sides' labels, whole and fractional intensities, a
class missing at times; up to 100 passes; four quotients, one to three dilations). `fseg` (260: random blobs of 1 to 9
voxels a side, five thresholds, up to five of the fourteen operations in turn). `fpol` (260: each function of §39 on
folded balls and sheets, eight voxels a line, windows 3 to 9). `fthk` (70: sheets of white matter 1 to 4 voxels thick,
tilted, with holes and a stalk, in a dark or a bright surrounding). `frules1` (fixed: sigmas around the kernel
length's steps; ramps by even and long kernels; lone voxels of each label; equal, tied, NaN and huge intensities; flat
classes, single voxels, empty classes; shapes whose labels meet late, from both ends, and a checkerboard past the
table's 8,000 slots; windows of even, zero, negative and too large width; curves up to 30 voxels long; strands of
eight thicknesses in four surroundings).

### 41.3 The comparison

`compare.py compare`: a line must be the same as the probe's (the result, both streams), except where FreeSurfer did
not finish and the candidate did, on a memory line, with `--mode fix` on a line where the candidate noted a defect,
and in both modes on a line where it noted one of the volume module's FS-52, FS-53, FS-58, FS-163, FS-252 or, by
group, FS-546, FS-548, FS-549, FS-550 (`fgau`), FS-549, FS-559, FS-560 (`fbdr`), FS-573, FS-575, FS-1231 (`fnpr`),
FS-579, FS-582 (`fseg`), FS-1216, FS-1217, FS-1218 (`fpol`), any of these (`frules1`). The probe as its own candidate:
no unexplained difference in either mode (**(observed)**, the same log).

The spec finisher read the sections as a clean-room reader and compared that reading with the probe's lines (a model
outside the repository, under `reproduce`): 1,476 lines, every byte of the result and
both streams equal (`fgau` 170, `fbdr` 210, `fnpr` 112, `fseg` 227, `fpol` 260, `fthk` 70, `frules1` 427). Not modelled:
convolutions into given volumes of other types, volumes with regions, empty classes, a histogram of a single bin
(`specs/freesurfer-maths.md` §5).

### 41.4 For speed (what may be free)

The results are fixed; how they are found is not. The segments of §22 are the connected regions by faces whatever the
scan; only their **order** (by the slot each region keeps, §22's rule of labels) and the order of the voxels inside
each (which the dilations and §39's thickening follow) must come out the same. The planes' variance needs whole-number
sums for a volume of bytes, so any order of the points gives it; each direction's rounded offsets do not depend on the
voxel but by the last bits of its coordinates (the text's `float` additions decide the rounding). The border labels,
islands and class counts are separable window counts.

### 41.5 Beyond the probe

For the clean room's own tests: more than 32,767 segments (FS-577), volumes of more than 32,768 voxels a side
(FS-581), a median over a window of even width (FS-1217: with `reproduce` the missing values are 0), the diagnostic
files of §39 (`med.plt`, `binary_strand.mgh`, ...), a recorded head's `brainmask.mgz` and
`aseg` in `mri_segment`'s own plan, golden cases for the other platforms.

## 42. Validation plan: what `mri_normalize` uses (black box)

Made ready for the clean room by the spec finisher's relay 42 (2026-12-22), after §41's sections (§9's kernels and
§22's segments are used here too): §2 to §6 (the distance maps), §10 (the matrix Gaussian smoothing), §11 (the
window means and deviations), §13 (the Sobel derivatives), §24 (the Voronoi diagram and the soap bubble), §26 (the
intensity normalisation), §28 (the histogram steps, the three-dimensional normalisation and its pruning) and §30 (the
high-signal normalisation), read through as a clean-room reader. The program itself: `specs/mri_normalize.md`, its own
open probe.

### 42.1 The probe

§41.1's, with `dtr`, `edm` (§2, §6), `gsm`, `gsn` (§10), `mea`, `std` (§11), `sob` (§13), `vor`, `sbb` (§24), `nin`,
`gcp`, `afc`, `bbi`, `n3g`, `abc` (§26), `nrm`, `fcp`, `n3d` (§28), `hsc`, `hsl` (§30). Control points are given to a
call as a label or a file (the README's CP). **Threads:** FreeSurfer runs on several threads `MRIconvolve1d` into
floats (§9), the matrix smoothing (§10) and the float soap bubble's passes (§24, FS-584: only its largest change is at
stake); none of the results depends on their number but by FS-584; the probe runs one.

### 42.2 The groups and their reference hashes

As §41.2, the same build and log:

| group | sections | calls | memory or crash | exit | timeout | SHA-256 |
|---|---|---|---|---|---|---|
| `fmap` | 2 to 6 | 260 | 10 | 0 | 0 | `90e24f47fce5c37a836e6b7ce4af23765a631bdb5935283f5aa6607b05d08f47` |
| `fsmo` | 10, 11, 13 | 260 | 3 | 0 | 0 | `ea0a3da80fb465179b59db543a71a5462d03ce3e8d422207849bed08cd227f62` |
| `fvor` | 24 | 240 | 0 | 0 | 0 | `4c3848d1d2dad1ed17848295718b540fe3edfed95671a636b926ad9d4e951668` |
| `fnm1` | 26 | 150 | 0 | 0 | 0 | `21134566a828dd63bedc44dd3f22db734aed71d7e1f4481133e9b3775dcbf20a` |
| `fnm2` | 28, 30 | 90 | 2 | 1 | 0 | `3e8def043d051bd610edc4ea3146271910e5db0bbb480748ad63944fd4a21406` |
| `frules2` | all | 349 | 12 | 1 | 0 | `6f1f2c3ebb15fa8743cbb69754b1b57c9067f3788522eab784e8bc1259611472` |
| all | | 1,349 | 27 | 2 | 0 | |

(`frules2` holds fixed cases only.) With `--seed 13`, without the cache: `fmap` `5dcd643a...` (11); `fsmo`
`0a7b06a3...` (3); `fvor` `942221ba...` (0); `fnm1` `8b9b1c39...` (0); `fnm2` `974198a3...` (2) (**(observed)**).

The memory and crash lines: distances in a volume of one voxel along an axis (FS-540), a smoothing or a derivative of
a volume without its cached matrices (FS-252), control points outside the volume in the pruning (FS-588), a
high-signal search that finds fewer than two segments (FS-601). The exits: a control-point search that finds too few
(`MRInormFindControlPoints failed`, 253), the tissue levels without a control point (254).

The groups: `fmap` (260: blobs and folded balls of 1 to 12 voxels a side of every type, labels 0, 1, 2, 7 and 110,
seven limits, every mode, masks and given destinations at times). `fsmo` (260: every type, 1 to 3 frames, any bits or
ordinary intensities; deviations 0 to 20, windows 1 to 7, given gradients and magnitudes). `fvor` (240: no control
point, a few, a third of the voxels, all; `CONTROL_TMP` and `CONTROL_NBR` marks at times; new, given and in-place
destinations; 0 to 25 passes, four smallest changes). `fnm1` (150: heads of 22 to 30 voxels a side and volumes of 6 to
12: the windows, the gentle search, the file's points inside and outside, the bias image, the gentle normalisation
with and without a bias field, the bias correction). `fnm2` (90: heads of 22 to 34 voxels a side, one or two
millimetres thick: the search with each `which`, the three-dimensional normalisation with and without the pruning,
control points and excluded voxels, the one-dimensional one; two even blocks of 32 voxels a side for the high-signal
search). `frules2` (fixed: distances from a voxel, a corner, two voxels, a plane, a half, a cube, all and none in
every mode, behind a wall, in flat volumes; smoothing of one bright voxel, a ramp and a constant; windows wider than
the volume; diagrams and bubbles of two, one, a plane's, no and all points; bias values of 0 and NaN; one head through
each normalisation with no, inner and outer points; ten thicknesses).

### 42.3 The comparison

As §41.3, the defects allowed in both modes: the volume module's; FS-539, FS-540, FS-541, FS-551 (`fmap`); FS-549,
FS-551, FS-555 (`fsmo`); FS-583, FS-586 (`fvor`); FS-587, FS-588, FS-589, FS-591, FS-593, FS-595, FS-596 (`fnm1`);
FS-588, FS-589, FS-591, FS-595 to FS-598, FS-600 to FS-603 (`fnm2`); any of these (`frules2`). The number in FS-595's
message (`!!!!! <n> control points rejected`) is one FreeSurfer never gave it: a candidate that notes FS-595 or FS-596
may print another. The probe as its own candidate: no unexplained difference in either mode (**(observed)**).

The spec finisher read the sections as a clean-room reader and compared that reading with the probe's lines (models
outside the repository, under `reproduce`; the tissue levels of §28 taken from the probe's own lines): 922 lines,
every byte of the result and both streams equal (`fmap` 215, `fsmo` 105, `fvor` 105, `fnm1` 124, `fnm2` 53, `frules2`
320). Not modelled: volumes of one voxel along an axis or with regions, given gradients of other types, a diagram
whose control volume holds the marks, `MRInormInit` and the one-dimensional normalisation.

### 42.4 For speed (what may be free)

The distances depend on the queue's exact order (§5) only where a trial point's value falls while it is queued; a
clean room must keep the values, not the heap. The Voronoi diagram's layers and the soap bubble's passes are
neighbourhood sums (a 27-voxel mean is separable, but its single-precision sum depends on the order of the additions:
the result must be the text's). The window searches of §26 and §28 are tests of a window's smallest and largest value:
separable. The matrix smoothing of §10 is a product with a full matrix of the line's length: most of its weights are 0
for a small deviation.

### 42.5 Beyond the probe

For the clean room's own tests: the control and bias volumes' files, `WRITE_CONTROL_POINTS`, the diagnostic files and
the diagnostic voxel's lines, control-point files (`FS_THRESH_CTRL`, FS-593, FS-594), a Talairach transform in
`MRInormInit`, several threads, golden cases, the recorded heads' calls in `mri_normalize`'s own plan.

## 43. Validation plan: what `mri_fill` uses (black box)

Made ready for the clean room by the spec finisher's relay 42 (2026-12-22): §15 (the connected components); beside it
`mri_fill` uses §6's distances, §24's Voronoi diagram and §22's segments. The program itself: `specs/mri_fill.md`, its
own open probe. The probe is §41.1's, with `rmh`, `lc6`, `l18`; no thread. As §41.2, the same build and log:

| group | sections | calls | memory or crash | exit | timeout | SHA-256 |
|---|---|---|---|---|---|---|
| `fcmp` | 15 | 341 | 0 | 0 | 0 | `01500c14bc91a7eb9ad1b322dbad5f779b8ba18dca75e61c99f26351f6052c26` |

With `--seed 13`: `fcmp` `8c4c3d6a...` (0) (**(observed)**). `fcmp`: 260 seeded blobs and folded balls with holes of
every type, and 81 fixed cases (empty and full volumes, two components of one size apart along each axis, voxels that
share a face, an edge or a corner, NaNs, a hollow box closed or open by a face, an edge or a corner). The comparison
as §41.3, FS-561 allowed in both modes. Read as a clean-room reader, §15 gives every line (a model outside the
repository). `GrassFire6` and `GrassFire18` alone have no command (their outputs are the two above's).

## 44. Validation plan: the clusters, the islands and holes, the largest segment (black box)

Made ready for the clean room by the spec finisher's relay 43 (2026-12-23): §19 (`mri_binarize`'s `--remove-islands` and
`--fill-holes` use `MRIremoveVolumeIslands` and `MRIremoveVolumeHoles`) and §22's `MRImaxsegment` (`mri_watershed`). The
probe is §41.1's, rebuilt (`0ad48760...`, from larmorx `203d43ef`) with `clu`, `isl`, `hol` and `cvr`; `mxs` was there. No
thread. `compare.py refs`, five passes that agree (2026-12-23, log `oracles/logs/fs-filter-probe-r43-2026-12-23.log`):

| group | sections | calls | memory or crash | exit | timeout | SHA-256 |
|---|---|---|---|---|---|---|
| `fmxs` | 22 | 120 | 0 | 0 | 0 | `6a7484ecfd78cf0b077d3cee02a64685d8fd6f8d19b1f6a1bc84121987611f1e` |
| `fclu` | 19 | 240 | 0 | 0 | 0 | `9e7f73ee375073ac399b147754c283391ed9347ffca95e58752ea1ebd04c0f2e` |
| `fisl` | 19 | 240 | 0 | 0 | 0 | `9090281d6cfc35d129169a7f0fe4ee45bf515f2b31a97658d063b4e8967ad00a` |
| `frules4` | 19, 22 | 169 | 0 | 0 | 0 | `5b61a263d958019587e7a88088e89feef10c4760302e0d4b124e7d6723eee725` |

With `--seed 13`: `fmxs` `935b40c4...` (0), `fclu` `b3629f2b...` (1), `fisl` `6c141acb...` (0) (**(observed)**). `MRImaxsegment`
prints the process's memory use: the loop masks that number on both sides and never takes `mxs`'s lines from the cache.
The groups: `fmxs` (random blobs of four types, fractions and non-finite values among them, up to two operations on the
segments), `fclu` (blobs with values of both signs and ties, masks about the truncation's edges, every sign, limits above
and below, a size limit, faces or all neighbours, a transform in half; pruned by distance and by size, written as numbers
and as values), `fisl` (masks of four fillings and signed blobs, 1 to 100 clusters kept, a new output, the mask itself, a
given one of another type or extent), `frules4` (fixed: the range test of 12 values under 35 limits and signs; one volume of
seven voxels under every sign, neighbourhood and four size limits; masks; islands and holes of a hollow ball in four types;
`mxs` on tables of 9,842 and more segments, where small ones are removed on the way).

The comparison as §41.3; a difference is allowed in both modes on a line where the candidate noted FS-17, FS-52, FS-53,
FS-58, FS-163, FS-252, FS-570, FS-571, FS-579 or FS-582. The probe as its own candidate: all 769 lines identical in either
mode. Read as a clean-room reader, §19 gives every line it covers (628, by a model outside the repository; it found
the rule of a voxel size that is NaN), and §22's largest segment is the scan of the truncated values less the segments
below one hundredth of the largest (126 lines, FreeSurfer's two functions against each other). **Beyond the probe**: whole
heads (256 voxels a side) in time and memory: FreeSurfer keeps three integers and three floats per member and grows a
cluster by going over the whole member list; a clean room labels the components in one or two passes over the rows, in
the same order of numbers (more members first, then the larger magnitude, then the first found).
