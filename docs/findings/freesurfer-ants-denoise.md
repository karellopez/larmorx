# Findings: FreeSurfer 8.2.0's `AntsDenoiseImageFs` (replica, queue item 3.2-30)

Closed to FreeSurfer clean-room implementers (written from FreeSurfer's source,
`AntsDenoiseImageFs/`, `utils/mri.cpp`, and ITK 4.13.2's). Track C, relay 53.

## 1. FreeSurfer's copy of the filter against larmorx's port

FreeSurfer compiles its own copies of `itkAdaptiveNonLocalMeansDenoisingImageFilter`,
`itkNonLocalPatchBasedImageFilter` and `itkVarianceImageFilter` (Apache-2.0, ITK's) against ITK
4.13.2. Against ITKAdaptiveDenoising 24825c8 (larmorx-image's `adaptive_denoising`): the filter's
own file differs only in `SetUseImageSpacingOn()` (24825c8: `SetUseImageSpacing(true)`, the same)
and formatting; the base class's `NormalizeImagePatch` and Pearson branch differ but the denoiser
calls neither (`docs/freesurfer/third-party.md` §10). Its internal filters (mean, variance,
statistics' extrema, the discrete Gaussian of the Rician bias) read with the same arithmetic.
**Measured:** larmorx-image's port with glibc's `expf` and `exp` (`AdaptiveNlmParameters::
glibc_math`: the weights, the Rician correction factor and its Bessel functions, the bias's
smoothing kernel through `DiscreteGaussianOptions::glibc_math`) gives the official program's output
byte for byte on the six recorded heads' `brain.mgz` and in every denoiser case of the random probe
(`validation/probes/fs-ants/prog.py`: Gaussian and Rician, every type, one and two frames, NaNs,
zeros, constants) and the golden cases. The default (correctly rounded) gave the same bytes on the
six heads; in the random probe a few default runs differ in last bits (GLIBC-07, quiet).

## 2. The program

- `main` sets ITK's global default thread count to 1 before any filter: the filter runs on one
  thread (on more, ITK's threads add to shared output voxels without locks and the result depends
  on the thread count: `docs/findings/ants-denoise.md`). No option changes it. The port runs larmorx's
  thread count with the one-thread result.
- Each frame: `toITKImage(frame)` (spacing the voxel sizes, origin 0, identity direction), the
  filter, `loadITKImage(denoised, frame)` back into the input volume (its type: a `uchar` input's
  denoised values are clipped and `nint`-rounded), then `MRIwrite`. Later frames are read from the
  volume before their own write, so each frame is denoised from its original values.
- No mask, Gaussian noise by default (`SetUseRicianNoiseModel(parser.exists("rician"))`; ITK's
  default would be Rician), patch radius 1, search radius 2, local radius 1 (DenoiseImage's own
  defaults, which FreeSurfer hard-codes), ε 1e-5, thresholds 0.95 and 0.5, smoothing variance 2.
- It prints nothing; `MRIwrite`'s status is ignored and the program returns 0.

## 3. Defects

- **FS-1333** (class a): an unreadable input: `mri->nframes` through `NULL`, status 139 after the
  reader's message (measured). Default: status 1.
- **FS-1334** (class c, rule A): a failed write ends with status 0 (`MRIwrite`'s return value is
  dropped): the caller cannot tell. Default: the writer's status, noted; `reproduce`: 0.
- **FS-1330**: a voxel size of 0 (ITK's exception in `toITKImage`), as `AntsN4BiasFieldCorrectionFs`.
- ANTS-43 (`--rician` at a high signal-to-noise ratio): larmorx-image's handling, corrected by
  default.

## 4. Memory (relay 54: within the rule)

On the six heads' `brain.mgz` (256^3, `uchar`) at one thread, FreeSurfer's peak is 342 MiB. The
official filter holds the input image, the local mean, the variance, the output and the contribution
count (five `float` images). The port first held 588 MiB (1.7 times; the rule allows 10 % above plus
8 MiB): besides the program's own `float` copy of the frame, four padded `float` images (the input,
the mean, the variance and the patch distances, each about 7 % above the image) and a padded
validity byte for the whole image, the unpadded mean and variance made before them, the `float`
estimates and a mark byte per voxel, then at the end the unpadded mean beside the padded images; the
patch distances were first made row by row into 65,536 small vectors that the allocator kept after
they were freed (about 64 MiB more of the peak).

Since relay 54 (2026-12-06) `larmorx_image::adaptive_denoising` holds its padded images for a slab of
planes along the last axis only: the planes the centres of the current block reach (their own plane
and the search and patch radii on both sides, about 8 planes of 270 x 262 voxels here), made as the
centres advance in raster order. A voxel's local mean and variance depend on that voxel alone and its
patch distance on the voxels around it, so every value is the one the whole image gave; the mean and
variance are computed in one pass over the same neighbours (the same sums). The local mean on the
image's grid, which only the Rician model needs, is made again after the slab is gone, and the output
takes the estimates' place. Peak now **208 MiB against FreeSurfer's 343** on ds000228's `brain.mgz`
(`tests/parity/test_memory_peak.py`'s `ANTS_DENOISE_CASES`, both modes, the output identical to
FreeSurfer's); about 211 MiB at 8 threads. ANTs' `DenoiseImage` shares the port: its memory entry
went from 44 to 33 MiB (ANTs 39) with the same outputs (`ants-denoise.md`, "Memory against ANTs").
The bits are checked by the unit tests' single-thread loops, hashes of 1- to 4-dimensional images
recorded before the change (`every_dimension_keeps_its_recorded_output`), the golden cases of both
programs and ANTs' parity suite.

## 5. Speed

At one thread on both sides (FreeSurfer's only setting: it sets ITK's threads to 1; `threads.py`,
fresh runs one at a time): 3.5 s against FreeSurfer's 17.9 s on ds000005's `brain.mgz` (5.1 times
faster; 4.2 s before relay 54's slabs, which also compute the local mean and variance in one pass);
on the six heads (`real.py direct`, three runs side by side) 3.5-4.2 s against 16.0-25.2 s. The port
also runs on more threads (the same output): 1.0 s at 8 threads on ds000228, where FreeSurfer has
no setting to compare with.

## 6. Validation

The six heads' `brain.mgz`: 6 of 6 identical with `reproduce` and with the default (`real.py
direct`); the recorded steps (`real.py replay`): 12 of 12 reproduced in both modes; the random probe
(seeds 1 and 7): 135 denoiser cases, every one identical with `reproduce` (the default: 10 differ in
last bits, GLIBC-07, 6 with a reader's notice); the golden cases (4 of the 19). The record:
`docs/validation/freesurfer-ants-denoise-replica.md` (from ac1f354b, relay 54: the slabs).
