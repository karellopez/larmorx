# FreeSurfer 8.2.0 `mri_volsynth`: findings of the replica (track F)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in
`specs/mri_volsynth.md`).

The program is `mri_volsynth/mri_volsynth.cpp` (1,208 lines); no queue item holds it, but `fscalc` runs it when its first input is a
number (`specs/fscalc.md`). The replica is `crates-freesurfer/larmorx-freesurfer-volumes/src/mri_volsynth/` on two new library files,
`larmorx-freesurfer-volume`'s `synth.rs` and `larmorx-freesurfer-filter`'s `fft.rs`.

## Whose code

- **The random numbers.** `--pdf gaussian`, `uniform`, `--hsc` and `--hsynth` draw from the C library's `drand48`; `z`, `t`, `tr`, `F`, `Fr` and
  `chi2` from `utils/numerics.cpp`'s `sc_rng_*` and `sc_ran_*`, a transcription of GSL 1.8 (GPL: `docs/freesurfer/third-party.md`, TP-03). Those
  lines were not opened: the draws are `larmorx_core::ranlux`'s, larmorx's clean room, seeded as `RFspecInit` seeds them. Its results are
  FreeSurfer's bit for bit on every case here.
- **The Fourier transform.** `utils/fftutils.cpp` carries MGH's notice only, but its `FFT`, `RFFT`, `ReorderArray`, `_ReverseBits`,
  `SyncLookupTableLength` and `InitializeComplexRotations` are Exocortex.DSP's `Fourier` class (Ben Houston, 2001 and 2002, BSD licence)
  rewritten in C: the same names, tables and checks (`cMaxLength` 4096, `_uRLookupF`, "successive doubling"). The notice comes with the
  port (`fft.rs`, `crates-freesurfer/NOTICE`).

## Defects

- **FS-1997**: `if(TR > 0) res[3] = TR;` stands before `parse_commandline`; the later `if(TR > 0) mritemp->tr = TR;` after `MRIcopyHeader(mritemp, mri)`.
- **FS-1998**: `--vox-size` checks for three arguments and sets `nargsused = 4`.
- **FS-1999**: `getfmtid(volid)`, `MRIchecker(mritemp)`, `MRIread(tempid)`, `ControlPoints2Vox(..., mritemp)`, `MRIwrite(mri2, pargv[3])` and
  `fMRIhsynth(mri, ...)` on `NULL`.
- **FS-2000**: `if(nframes > 0) mri->nframes = nframes;` for a volume allocated with its own number of frames. FreeSurfer crashes while it writes
  the file, which stays empty; the port in `reproduce` writes none.
- **FS-2001**, **FS-2002**: `if(SpikeTP > 0)`; the check against the frames only `if(mritemp)`.
- **FS-2003**: `MRIFseq_vox` without a check: inside the volume's buffer the value lands on another voxel (reproduced), outside it nowhere the
  program owns (noted, FS-290).
- **FS-2004**: `for (c = 0; c < mri->width; c += dc)`.
- **FS-2005**: `RFexpectedMeanStddev` calls `RFexpectedMeanStddevt` for `F` too; for `tr` and `Fr` the `RFS` still holds the denominator's
  `chi2`. FreeSurfer's own (never called) `RFexpectedMeanStddevF` leaves the root of the variance out: the correction takes it.
- **FS-2006**: `MRI_Gaussian` takes `norm` and the voxel sizes and uses neither: its values sum to `2 pi s^2 exp(1/s^2)` instead of 1. Measured on a volume of ones (32^3, 1 mm, `--fwhm 3`,
  a deviation of 1.274 voxels): FreeSurfer's output is 18.88379 everywhere (also with 2 mm columns), the port's default 1. On noise the default agrees with the smoothing in space within 1.5e-7
  of values up to 0.36, 8 voxels from the borders (`validation/probes/fs-cortex/fft_gain.py`) (the transform wraps around, the smoothing in space does not).
- **FS-2007**: `MRI_fft` makes a cube only when a size is not a power of two; three different powers of two go on with the depth for every axis. The
  official program crashed on 16 x 32 x 32 and gave a volume with status 0 on 32 x 32 x 16 (frames read past their end: not comparable).
- **FS-2008** to **FS-2012**: returns that are not read (`MRIread` of the mask, `MRIwrite`, `MRIgaussianSmooth`, `fMRIaddOffset`, `MRIScopyMRI`,
  `MRIreadControlPoints`), sizes that are never checked, `tmpstr[1000]`.
- `fscalc`, found with the number as its first input: **FS-2013** (`fname2ext -2.5`: `basename -2.5` fails with "invalid option", its empty
  answer differs from `.mgh`, so the name "has" the extension mgh), **FS-2014** (`sscanf` of a word leaves `ValueA` at 1).

Kept (rule C): the box of `--bb` one voxel larger than its extent (`c <= x2`, with matching error messages); a mask value between 0 and 0.5 in
`--hsynth` with a norm (`fMRIcovariance` leaves it out below 0.5, the sums keep it unless it is 0: a division by 0, NaN); the reversal table of
`ReorderArray` holds 512 entries, enough for a cube of 1,024 (a larger one needs 8 GiB for a frame).

## Speed: the smoothing in space

`MRIgaussianSmoothNI` multiplies every line of 256 voxels by a 256 x 256 matrix, zeros included: three quarters of a call with `--fwhm 4`. The port
line by line (`conv.rs`) took 23 s on a 256^3 volume where FreeSurfer took 10 (first estimates, busy machine). `gauss.rs` leaves out the weights that
are exactly 0 (a sum that began at +0 is not changed by adding a zero to it; volumes with NaNs, infinities or values beyond 1e25 take the old way),
runs many sums side by side, each in FreeSurfer's order, and takes the final division in `double` where that decides the `float`: 1.6 s in all, the
same bytes (`tests/gauss_in_place.rs`: every width of vectors, one and three threads; the 317 golden cases). `mri_vol2surf --fwhm` uses it too. The
other callers of `mri_gaussian_smooth` (`mri_coreg`, `mri_normalize`, `mri_convert`, `mri_robust_template`'s own axes) could.

Validation: `docs/validation/freesurfer-mri-volsynth.md`.
