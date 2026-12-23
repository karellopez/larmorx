# Findings: FreeSurfer 8.2.0's `AntsN4BiasFieldCorrectionFs` (replica, queue item 3.2-18)

Closed to FreeSurfer clean-room implementers (written from FreeSurfer's source,
`AntsN4BiasFieldCorrectionFs/AntsN4BiasFieldCorrectionFs.cpp`, `utils/mri.cpp`, `utils/mri2.cpp`,
and ITK 4.13.2's). Track C, relay 53.

## 1. ITK 4.13.2 against larmorx's ITK 5.4.5 port

The official binary links ITK 4.13.2 (TP-11). FreeSurfer's program uses `ShrinkImageFilter`,
`N4BiasFieldCorrectionImageFilter` (and inside it the B-spline fit, its reconstruction and the
histogram sharpening with VNL's FFT), `BSplineControlPointImageFilter`, `ExpImageFilter`,
`DivideImageFilter` and `ExtractImageFilter`. Read against 5.4.5 (`docs/freesurfer/third-party.md`
§10; this relay read the N4, shrink, exp and divide files again):

- **The same arithmetic.** N4's `GenerateData`, `SharpenImage` (the `else if` of the histogram's
  range, ANTS-38; the padding's `logf / log(2.0)`, ANTS-39), `UpdateBiasFieldEstimate`,
  `ReconstructBiasField` and `CalculateConvergenceMeasurement` (its `float` running mean and
  variance with `double` literals) read the same; the shrink's grid (`floor(size / f)`, the centres'
  origin, the offset) and its subsampling; `ExpImageFilter` is `(TOutput) std::exp((double) A)`;
  `Div` returns `A / B` unless `B` is almost 0 (`FloatAlmostEqual`), then `NumericTraits::max`.
- **What differs and does not reach FreeSurfer's results.** 4.13.2's default `UseMaskLabel` is true
  (label 1) where 5.4.5 tests "not 0": FreeSurfer binarises its mask to 0/1 (and its maskless mask
  is all 1), so the voxels used are the same. 5.4.5 computes the filter's own output (`input /
  exp(field)`) in one lambda; FreeSurfer does not use that output (it reconstructs the field at full
  resolution itself). Threads: work units in 5.4.5, `ThreadedGenerateData` in 4.13.2 (§3). The
  divide filter's check of a constant zero divisor moved (no constant here).
- **Measured.** larmorx-image's 5.4.5 port with glibc's `logf`, `expf` and `exp` (§2) gives the
  official program's output byte for byte: 300 random cases of `validation/probes/fs-ants/prog.py`
  (seed 1, every option, shapes 5-20 voxels, every type, NaNs, zeros, constants), the 19 golden
  cases, and the six recorded heads' `orig.mgz` with `--dtype uchar` and with a `float` output
  (every corrected value's bits).

## 2. The C library

ITK's N4 calls `std::log(float)` (the log image, the padding's exponent), `std::exp(float)` (the
Gaussian kernel, the convergence measure) and `std::exp(double)` (the kernel's middle term, the
program's `ExpImageFilter`); the official binary takes them from the system's glibc (2.35 here).
larmorx's ANTs port uses the correctly rounded functions (`docs/findings/ants-n4.md`, "glibc's math
in N4": glibc's `logf` misrounds 0.019 % of floats, `expf` 0.004 %). For FreeSurfer's `reproduce`,
`N4Parameters::glibc_math` takes larmorx-core's translations of glibc's (`logf_glibc`,
`expf_glibc`, `exp_glibc`, Arm's Optimized Routines); the default stays correctly rounded
(GLIBC-07, quiet). The FFT's twiddles (`cos`, `sin`) stay correctly rounded in both modes: 200 bins
pad to 512 points, where glibc's twiddles are all correctly rounded. In the random probe (seeds 1
and 7), 14 of 500 default runs differ from FreeSurfer's in their files' last bits without a defect
named (the default's correctly rounded functions; the same runs with `reproduce` are identical);
on the heads, two of six (§7).

## 3. Threads (FS-1332)

`main` sets `omp_set_num_threads(threads)` and ITK's global default thread count to `threads` (1;
`-e`/`--threads-nondetermistic` sets it; ITK clamps it to at least 1) before any filter is made, so
every ITK filter runs on that count. ITK 4.13.2's B-spline fit (`BSplineScatteredDataPointSetToImageFilter::
ThreadedGenerateDataForFitting`) gives each thread a contiguous share of the points and its own
`omega` and `delta` lattices, which `AfterThreadedGenerateData` adds in thread order: the sums'
order, and so the lattice's last bits and every later iteration, change with the thread count.
Measured on the 32^3 golden input (`-e 2 -t 3 3`): the output differs from `-e 1`'s; on a head:
§7 (every voxel; the same bytes again at the same count). The port's fit (larmorx-image) computes the one-thread sums on any thread count; `-e` above 1
prints FreeSurfer's warning, runs the port's work on that many threads and gives the one-thread
output in both modes (nondeterminism is never reproduced), noted.

## 4. The program around ITK

- `toITKImage` copies frame 0 through `MRIgetVoxVal` into a fresh `Image<float, 3>` with the voxel
  sizes as spacing and ITK's default origin and direction (0, identity): the volume's orientation
  never enters. `loadITKImage` stores through `MRIsetVoxVal` (uchar: clipped to 0-255 and `nint`;
  int: clipped and `nint`).
- The mask is binarised in place (`value > 0` gives 1; NaN 0) through frame 0 of its own extent and
  made an image of its own voxel sizes; it is not resampled to the input. ITK then checks the two
  shrunk images (§5) and reads the shrunk mask at the image's indices: a larger mask works (its
  first voxels), a smaller one does not.
- The default mask is a full image of 1 at the input's size; the port passes no mask (the same
  voxels).
- The N4 parameters are ITK's defaults but the iterations (`-t`, default `50 50 50 50`: four levels,
  `SetNumberOfFittingLevels(4)`) and the convergence threshold 0: every level runs its iterations
  (the measure is never below 0; a NaN measure ends a level).
- The final field: FreeSurfer's own `BSplineControlPointImageFilter` on the input's full grid (size,
  spacing, origin 0, direction): the parametric coordinates span the lattice's domain over the full
  grid, as ANTs' `N4BiasFieldCorrection` reconstructs it (`larmorx_image::bspline::evaluate`).
- `--replace-zeros` (`mri_nu_correct.mni --ants-n4-replace-zeros`: `0 1 1`): `MRIchangeType(...,
  MRI_FLOAT, 0, 1, 1)` (no scaling), `MRIbinarize(mri, NULL, 1e-6, 0, 1)` over every frame, then
  `srand48(53)` and `drand48()` in x, y, z order (x outermost) over frame 0 (larmorx-core's
  `drand48`, POSIX's definition, gives glibc's sequence). Remasking uses `MRImask(dest, mask, dest,
  0, 0)`; the program prints the type code (`Changing type from 0 to MRI_FLOAT` for uchar).
- `--rescale` reads `%lf` of its first value (0 when it does not read), its segmentation (a failed
  read ends with status 1, no crash) and `atoi` of the ids; the rescale is `mri2.cpp`'s
  `MRIrescaleBySeg` (not `mri_segstats`' own function of the same name), with the binarised mask in
  the full run and the mask as read with `--rescale-only`.
- `MRIwrite`'s status ends the program when not 0.

## 5. ITK's exceptions (FS-1330, class a)

None is caught: libstdc++'s verbose terminate handler prints `terminate called after throwing an
instance of '<type>'` and `  what():  <what>` on standard error and aborts (status 134); standard
output's buffer is lost (only what an earlier C++ error message flushed is kept). The `what()` text
is `<file>:<line>:` and a new line, then `itk::ERROR: <class>(<this>): <description>` for
`itkExceptionMacro`; the files are the official build's paths (headers under
`/usr/pubsw/packages/itk/4.13.2_ubuntu20/include/ITK-4.13/`, sources under the build tree
`/home/rd521/4.13.2_ubuntu20/itk/4.13.2/src/`), the object's address changes from run to run.
Reached by FreeSurfer's command lines (each measured with the official program):

| Input | Where | Description |
|---|---|---|
| a mask whose shrunk origin or spacing differs (another size modulo the factor, other voxel sizes) | `ImageToImageFilter::VerifyInputInformation` (`.hxx:241`), N4 | `Inputs do not occupy the same physical space! ` and the `%.7e` lines (tolerance `1e-6 ·` the image's first shrunk spacing) |
| a mask whose shrunk grid is smaller (the same origin) | `DataObject::VerifyRequestedRegion` (`.cxx:393`), `itk::InvalidRequestedRegionError` | `Requested region is (at least partially) outside the largest possible region.` |
| `-t 0 ...` (a first level of 0 iterations: no lattice) | `ProcessObject::VerifyPreconditions` (`.cxx:1424`), N4's reconstruction | `Input Primary is required but not set.` |
| a shrunk axis of 1 voxel (a single slice; `-s` above an axis; `-s` negative: `unsigned` 4294967295) | `ImageBase::ComputeIndexToPhysicalPointMatrices` (`.hxx:200`) at the first fit's `SetPhiLatticeParametricDomainParameters` | `A spacing of 0 is not allowed: Spacing is [a, b, c]` (the lattice's spacings, `%g`) |
| a voxel size of 0 | the same, in `toITKImage`'s `SetSpacing` | the image's spacings |

The fit with a 1-voxel axis divides 0 by 0 before the exception (NaN parametric coordinates); the
official runs ended with the exception every time (the 32 x 32 x 1 slice, `-s 9` and `-s -1` on 20 x
18 x 16). The port: `reproduce` prints the same lines (the address as `0x0`) and ends with 134;
the default prints `error: ITK's <class>: <description>` and ends with 1.

## 6. The other defects

- **FS-1328** (class a): `MRIread` of the input or the mask returns `NULL` and the program goes on:
  the input's `nframes` (or `type`, or `MRIrescaleBySeg`'s loops) and the mask's `depth` are read
  through the null pointer (status 139 after the reader's message; measured). With
  `--rescale-only` a null mask means "no mask". Default: status 1 right after the reader's
  message.
- **FS-1329** (class c, rule A): `MRIrescaleBySeg`'s output loop sets the voxels outside the mask to
  0 and `continue`s the frame loop, not the voxel loop, so the same voxel then gets `value · scale`:
  the mask changes only the mean (measured in the golden case 4: the default's output differs from
  FreeSurfer's outside the mask only). Nothing in FreeSurfer's scripts calls `--rescale`.
- **FS-1331** (class a, hang): `-t -3` is `unsigned` 4294967293 iterations; with threshold 0 the
  level ends only if the measure is 0 or NaN (a constant image's field gives 0 at once). Default:
  an error; `reproduce` runs them.
- **FS-1332** (class b): §3.
- **FS-1335** (class c, rule C until measured): ITK's ANTS-40 kept in both modes (§8).

## 7. Measurements

- **Byte for byte** (`real.py direct`, one thread): the six heads' `orig.mgz` with `--dtype uchar`
  and with a `float` output, 12 of 12 calls identical with `reproduce` (both streams, every file);
  the default (ANTS-40 kept, §8; the correctly rounded C library functions) is identical on 8 of
  12: on ds000005 and ds000228 its `float` outputs differ from FreeSurfer's in every head voxel by
  at most 1.2e-4 (8e-7 relative) and its `uchar` outputs in 103 and 115 voxels by one level (the
  last bits of `logf`, `expf`, `exp`: GLIBC-07). The recorded steps (`real.py replay`):
  `mri_nu_correct.mni`'s 18 steps (6 heads, the v8 stream's one call and the classic stream's two:
  `--no-rescale` for `orig_nu.mgz`, then `nu.mgz`) run by FreeSurfer's own script with the port
  standing in for this program: 18 of 18 reproduced with `reproduce` (`nu.mgz`, `orig_nu.mgz`
  identical but their provenance; the script's log differs only in the machine's lines and times);
  the default: 12 of 18 reproduced, the 6 steps of ds000005 and ds000228 differ in those last bits.
  The random probe (seeds 1 and 7): 500 cases of both programs (365 of N4), 0 different with
  `reproduce`; the default differs only where a defect it names changes the result, or in the last
  bits (14 cases of both programs). The golden cases (19): the official value with `reproduce`.
  The record: `docs/validation/freesurfer-ants-n4-replica.md` (from 1ef72540).
- **Threads** (`threads.py` on ds000005's `orig.mgz`, a `float` output, fresh runs one at a time):
  FreeSurfer's output with `-e 4` differs from its one-thread output in every one of the 9,729,078
  voxels of the head (largest difference 0.0024), with `-e 8` likewise (0.0031); two runs at the
  same count give the same bytes (the sums depend on the count, not on timing). The port gives the
  one-thread output byte for byte at 1, 4 and 8 threads.
- **Speed, the same thread count on both sides** (ds000005, `float` output): 1 thread 14.2 s against
  FreeSurfer's 107.5 s (7.6 times faster); 4 threads (`-e 4`) 5.6 s against 35.3 s (6.3 times); 8
  threads (`-e 8`) 4.3 s against 23.3 s (5.4 times). recon-all's call runs FreeSurfer at 1 thread;
  the port then uses larmorx's thread count (`--n-threads`, else `OMP_NUM_THREADS`), with the same
  output.
- **Memory** (one thread): 152-158 MiB against FreeSurfer's 493-555 MiB on the six heads (a third);
  `tests/parity/test_memory_peak.py::test_ants_n4_replica_needs_no_more_memory_than_freesurfer`.

## 8. ANTS-40 in recon-all's call: kept (FS-1335)

FreeSurfer's N4 runs without a mask on the conformed `orig.mgz`, whose zero voxels (outside the
original field of view, defaced regions) N4 uses with their value 0 in its log image (ITK's
ANTS-40, which larmorx's ANTs port corrects by default since 2026-10-23, rule D then A, measured on
fMRIPrep's N4 calls). Measured with the correction (relay 53's first records, before the decision):
the six heads' `nu0.mgz` (`--dtype uchar`) differ from FreeSurfer's in 29-59 % of the head's voxels
(up to 32-53 intensity levels); before `mri_nu_correct.mni` rescales the output to the input's mean,
the corrected values' median ratio to FreeSurfer's is 0.81-1.06 and their correlation 0.9955-0.9997
(the `float` outputs). recon-all's later steps (the normalisation, the surfaces) were developed on
FreeSurfer's output and the correction's gain in that stream is not measured.

**Decided (the orchestrator, 2026-11-30, by rules A-D): rule C until measured.** FreeSurfer's N4
keeps ANTS-40 in both modes (FS-1335, named whenever such voxels are used); larmorx's own N4
(`lx.ants`, larmorx-ants' `N4BiasFieldCorrection`) keeps correcting it by default. The program's
Rust interface asks for the correction with `N4Settings::correct_zeros` (the default mode only;
the command line never does; `larmorx_image::n4::N4Parameters::keep_nonpositive` underneath). The
rule D measurement comes once the surfaces are ported, on recon-all's stream, beside FS-1286,
FS-1294 and FS-1297 (D11: a change this large stays opt-in until then).
