# `mri_fwhm` (FreeSurfer 8.2.0): findings from the replica

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (written from FreeSurfer's source: `mri_fwhm/mri_fwhm.cpp`, `utils/fmriutils.cpp`,
`utils/mrifilter.cpp`, `utils/randomfields.cpp`). Track G, relay 8 (2026-12-23). The replica:
`crates-freesurfer/larmorx-freesurfer-volumes/src/mri_fwhm/`, `larmorx-freesurfer-filter/src/{spatial_ar,blur,gaussmat}.rs`.

No call of recon-all, fMRIPrep or sMRIPrep reaches it; `bbregister --fwhm` starts it (now larmorx's own: `bbregister`'s probe, case `fwhm`,
runs without FreeSurfer's program).

## Defects

- **FS-2074.** `SynthSeed` is read, filled from `PDFtodSeed` and printed, but no `srand48` follows: `MRIrandn` draws from `drand48`'s first state. Two seeds give the same file.
- **FS-2075.** `mb2drad->DeltaD`, `c0` and `r0` are set only in the `SmoothOnly` branch; elsewhere they are 0 (`calloc`): `ndlim = ceil(cutoff std / 0)` is infinite, its `int` `INT_MIN`, `nd =
  2 ndlim + 1` wraps to 1: one sample at the voxel itself. For `MB_TANGENTIAL` the angle's step is `0 / d0`: not a number where `d0` is 0 (column 0, row 0): that voxel stays 0.
- **FS-2076.** `MRImedian`'s list has `wsize^3` places and its loops run from `-wsize/2` to `wsize/2`. `--median 2` writes 27 values into 8: the official program ends with status 0 here; what it overwrote decides.
- **FS-2077.** `MRIwrite(InVals, NULL)`.
- **FS-2078.** `fp = fopen(fwhmdatfile, "w")` and `fwhmvolmnfile` unchecked; every `MRIwrite`'s status dropped.
- **FS-2079.** `SpatialINorm` stands inside `if ((infwhm > 0 || ...) && SmoothOnly)`.
- **FS-2230.** `MRIsoapBubble(NULL, ...)`.
- **FS-2231.** `MRISeqchangeType` makes the converted volume as one frame of `depth x nframes` slices and then sets the depth back; the index table `zi` stays the long one. `MRImedian` is the only step
  of the program that uses it: `zi[depth]` is `depth`, the next frame's first slice (`MRIgetVoxVal` does not check). After the last frame it reads past the buffer: on the
  probe's series 392 of the 448 voxels of the last two slices differ from the last slice repeated, no other.
- **FS-2232.** `fMRIcovariance` of one frame returns `NULL` (`DOFLag = 0`), `fMRIspatialAR2` reads it.

## Kept as they are (rule C)

- `EvalFWHM` keeps its correlation volume from call to call (`static`), and `fMRIspatialAR1` skips a voxel without power before it clears it: in `--to-fwhm`'s trials such a voxel counts with its last values.
- `fMRIspatialAR1` counts a voxel only when all 27 around it are in the mask, `fMRIspatialAR1Mean` any voxel in the mask with a first frame other than 0: the same set in practice.
- `--save-unmasked` changes the saved volume only; the axes' smoothing never uses the mask.
- Where the sum of a NaN is printed, its sign follows the operands of `addsd`: the new value first in the means (`val + sum`), the sum first in `RFglobalStats`' first sum and the
  product first in its second. `mri_binarize`'s own `rf_global_stats` (track D's) has the sum first in both: only a NaN's sign.

## Speed

FreeSurfer multiplies each line by the whole matrix of weights, `n^2` products a line. `gaussmat.rs` takes 64 lines together in the processor's widest vectors, leaves out the weights that are 0 and
divides by the kernel's sum in `double` unless the 80-bit quotient could round otherwise; its tests compare every bit with `conv.rs`'s loops. **Track F's `gauss.rs` (relay 5) does the same for one deviation on
the three axes; this one takes each axis's own and the mixtures: one of the two could go** (`gaussmat::smooth(.., [std; 3], &Smni::default())`).
