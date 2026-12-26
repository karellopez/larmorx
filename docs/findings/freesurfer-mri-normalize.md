# FreeSurfer 8.2.0's `mri_normalize`: findings of the replica

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source; the behaviour
is `specs/mri_normalize.md`). Track D of FreeSurfer's programs, wave 3.2, queue items 3.2-24 and
3.2-25; the crate `crates-freesurfer/larmorx-freesurfer-volumes` (`src/mri_normalize/`); the probe
`validation/probes/fs-normalize/`.

## 1. The program's own functions and options (relay 46, queue item 3.2-24)

- `mri_normalize.cpp`'s eleven functions besides `main`, `get_option` and `usage_exit` are each
  called by `main` with the control volume as both source and destination; the replica takes them
  so (one `&mut Mri`). `remove_surface_outliers` (1800) and `remove_outliers_near_surface` (1956)
  return at their first statement: the rest of their bodies never runs (the first clones the
  control volume first, a leak); both are no-ops here.
- `MRIremoveWMOutliersAndRetainMedialSurface` (1386) uses the control volume it is changing as the
  label volume of `MRImaxInLabelInRegion`: a removal changes the windows of the later voxels (x
  outermost); `MRIremoveWMOutliers` (1474) uses a binarised copy made before the loop. Both read
  `hsmooth->bins[HISTOfindHighestPeakInRegion(...)]`, bin -1 when the histogram has no count: the
  `float` before `bins`, which on glibc's heap is the upper half of the allocation's size field (0
  for any histogram); FS-1014, 0 in both modes, noted in 36 of the probe's cases of seeds 7 and 1, each identical where no other defect skipped it.
- `intensity_below` is a `float` static passed to these functions' `int` parameter (`-b 12.7` is
  12; `intensity_below/2` for `-l`): the conversion is the caller's (relay 47: through
  `float_to_int`, FS-17, for values outside the `int` range).
- `remove_surface_outliers_T2` (2016) writes seven volumes into the working folder on every call
  (`dg.mgz`, `g.mgz`, `m.mgz`, `nm1.mgz`, `nm2.mgz`, `c1.mgz`, `c2.mgz`), not only with
  diagnostics. Its walk's `done` is set on every path of the loop's first step, so it never carries
  from one control point to the next. With a column size of 0 the walked distance never grows; the
  probe's 4 such cases ended (the walk leaves the volume, where the gradient reads 0), but a walk
  that meets nothing does not: FS-1015 (an error after 10,000,000 steps, rule B; no case reached).
- `get_option` reads `argv[2..4]` without checking `argc`: `argv[argc]` is `NULL` (a crash in
  `atoi`, `atof`, `GCAread`, `TransformRead`, `LabelRead`; `(null)` from `printf`), and the slots
  after it are the process's environment strings (`envp`), which `-interior`, `-r`, `-l`, `-w`,
  `-mask_orig` and `-checknorm` given no argument print or convert: FS-1016.
- `get_option` reads the atlas, the surfaces' transforms and the labels while parsing, so their
  messages come between the options' own.
- `MRImatch` compares the extent and type only, so `-surface` with `-aseg` resamples a
  segmentation of another type (an `int` aseg against the `uchar` control volume) and keeps one of
  the same type in another geometry; `remove_nonwm_voxels` then maps each point through
  `MRIgetVoxelToVoxelXform` and may read outside the segmentation (FS-52, FS-53 of the voxel reads).
- The official probe compiles `mri_normalize.cpp` itself (its `main` renamed); `Progname` is the
  file's own uninitialised global, which the probe sets (`mri_normalize`), and `MRIwrite`'s licence
  check needs `SURFER_SIDEDOOR` (no key in the replica). An unseeded `randomNumber` (no `-seed`)
  draws from a clock seed (FS-04): the probe prints a draw only after `-seed`.

### Results (relay 46)

- `check.py` seed 7 (450 cases, 9 commands) and seed 1 (450, recorded): 0 different in
  `reproduce`; `fix` differs only with notices (seed 1: 21 cases), skipped 33 and 21 (FS-540,
  FS-53, FS-1016, PE).
- `real.py` (3 heads of the classic stream: the `-atlas` mask with `RB_all_2020-01-02.gca` and
  `talairach.lta`, brain distances 1 and 3; `-aseg`'s outlier removal on `norm.mgz` with
  `aseg.presurf.mgz`, 15 and 10 below): 12/12 identical in both modes; official 66 s, port 79 s.

## 2. Where the time goes (relay 47)

`real.py`'s twelve cases (official 66 s, port 79 s) timed stage by stage: `bench.cpp` in the probe
(FreeSurfer's code, built by `build.sh` beside `fsnormalize`) against the port's example
`fs_normalize_bench`, one thread, the same inputs, every result's digest identical (6 masks, 6
outlier removals). Seconds summed over the 12 cases:

| stage | FreeSurfer | port |
|---|---|---|
| `MRIread` (nu.mgz, norm.mgz, aseg.presurf.mgz) | 3.05 | 0.53 |
| `GCAread` (`RB_all_2020-01-02.gca`, 3 heads x 2) | 2.74 | 2.12 |
| `build_outside_of_brain_mask` (6 masks) | 3.68 | 8.04 (6.85 after the direct mask writes below) |
| `MRIchangeType` (to float) | 0.76 | 1.60 |
| `MRIclone` + `MRIcopyLabel` | 0.53 | 1.15 |
| `MRIremoveWMOutliersAndRetainMedialSurface` (6 calls) | 52.6 | 60.5 |
| its `MRIbinarize` / `MRIdistanceTransform` / `MRIscalarMul` / `MRInonMaxSuppress` alone | 0.93 / 44.6 / 0.64 / 2.27 | 2.01 / 44.9 / 1.51 / 3.31 |

- The distance transform (fast marching), 85 % of the outlier removal, runs at FreeSurfer's speed.
  The port reads volumes faster (2.5 s less). The 13 s gap is per-voxel work outside them: the
  mask's loop (`GCAsourceVoxelToPrior` per voxel, x outermost, as FreeSurfer: 77 ns a voxel against
  37), and the generic per-voxel paths of `MRIbinarize`, `MRIscalarMul`, `MRIchangeType`,
  `MRIcopyLabel`, `MRInonMaxSuppress`, the histogram and the removal loop, each about twice
  FreeSurfer's time: they all go through the port's `MRIgetVoxVal` and `MRIsetVoxVal`
  (`larmorx-freesurfer-mri`'s `voxel.rs`: a place computed in 128-bit integers with the wrapped and
  outside cases for every voxel) where FreeSurfer's compiler inlines a pointer step.
- Relay 47's fix here: the mask's voxels written directly (the byte 1 where `MRIsetVoxVal(mask, x,
  y, z, 0, 1)` stores it, for the clone of the source's extent): 8.04 s to 6.85 s, the same digests.
- What a speed relay should do (bit for bit; every probe and hash test again): (1) in fs.mri's
  `voxel.rs` (track A), an inlined fast path of `MRIgetVoxVal` and `MRIsetVoxVal` for a place within
  the extent of a volume whose rows and slices are its header's (then `In` without the 128-bit
  place); (2) in fs.volume (`arith.rs`, `resize.rs`, `mriset.rs`, `deriv.rs`), direct row paths for
  `MRIbinarize`, `MRIscalarMul`, `MRIchangeType`, `MRIcopyLabel`, `MRIcopyFrame` and
  `MRInonMaxSuppress` where every access is in the volume (as `MRIconvolve1d`'s, filter findings
  §18); (3) in `build_outside_of_brain_mask`, the transform's type and matrix taken once before the
  loop (fs.gca's `GCAsourceVoxelToPrior` called per voxel today), the voxel order kept for the
  notices.
- Memory: the port's peaks are below FreeSurfer's on every case (the mask 361-410 MB against
  466-483 MB; the outlier removal 435-437 MB against 1,143-1,147 MB).

## 3. The program (relay 47, queue item 3.2-25)

The port of `main` is `crates-freesurfer/larmorx-freesurfer-volumes/src/mri_normalize/main.rs`,
registered as `mri_normalize` in `larmorx-freesurfer` (the first program the replica's program
runs). The behaviour is `specs/mri_normalize.md` §3.

- **FS-1017** (rule B): `main` uses a volume after steps that may give none, with no check:
  `mri_src = MRIconform(mri_src)` (NULL when its type change or resampling fails), `mri_aseg =
  MRIresample(...)` and `mri_renorm = MRIresample(...)` (NULL on failure), `mri_orig =
  MRIread(mask_orig_fname)` (`-mask_orig`: no check at all), `add_interior_points(..., mri_dst, ...)`
  in the `-no1d` branch where `mri_dst` is NULL after a failed `MRInormalize`, and `-r`/`-l`
  without their names (`MRIread(NULL)`: FS-1016 covers the option parser's side). FreeSurfer
  dereferences NULL in each (a crash): `reproduce` ends with its status (139) and nothing said, the default with a clear error (status 1); the same since relay 10 of track G for FS-1016.
- `MRI3dUseLabelControlPoints` runs twice with `-surface` and a label (once before the
  renormalisation and surface branches, once in the surface branch): the second replaces the first's
  points with the same points. Kept.
- The surface branch never makes the input float: the copy it normalises is of the input's type,
  and the output is written in it (a uchar input gives a uchar output, its bias correction rounded
  per voxel). Kept (C: a design that recon-all does not reach; recon-all uses the surfaces through
  `mris_make_surfaces`, not here).
- `-grad`'s scan-type threshold (MGH 15, WashU 20, else 12) is overwritten by `-grad`'s own at once:
  the scan type never changes it. Kept.
- `GetVmPeak` (the surface branch's `#VMPC#` line) reads the process's own figure: the port prints
  its own (the replay and the probes mask it), as the timing line's seconds.
- `Progname` is `argv[0]`: recon-all runs the program by name, so its messages say `mri_normalize`;
  the port prints `mri_normalize`. The probe runs the official program by name too (a full path
  in `argv[0]` changes every error message).
- The licence check: the official program's `MRIwrite` (and `MRIread`) need `FS_LICENSE`; the
  replica has none (`docs/licensing.md`).
- **The official outputs' bytes vary from run to run**: the MGZ's command-line record holds the time
  (`getAllInfo`'s time stamp, to the second) and the gzip stream changes with it; the oracle-output
  cache compares FreeSurfer's runs with `formats="freesurfer"` (provenance aside) and masks the
  timing line (`volatile`), else a repeated run is a dispute (two were filed, 2026-11-19, before the
  policies were set: `<workspace>/oracles/cache/disputes/db3bc5d0...` and `b4fd658e...`, the time
  stamp and the timing line only; and one more by a duplicated case, `0c505f2c...`).
- **The PE case** (relay 45's finding, met again): `-label` with a file that does not exist prints
  `No such file or directory` (glibc's `perror`), then FreeSurfer's `error: Invalid argument`
  where the port prints `error: No such file or directory`: the C library's first `perror` on a
  standard error opened write-only (a pipe, a file) leaves `errno` at `EINVAL` (its attempt to open
  a second stream on the same descriptor for reading and writing fails), and FreeSurfer prints that
  `errno`. fs.io's `LabelRead` (track A) does not model it; the probes count the case (`PE`).
- **FS-597 on small volumes**: the 3-D normalisation of a 32^3 or 64^3 head without a usable
  white-matter histogram (the control points found empty: `white matter peak found at -nan`)
  prints a grey-matter valley read from below its histogram (`valley at 94 (-9)` in FreeSurfer, the
  port's 0): memory contents. The output volumes are the same (the valley is printed, not used
  there); the golden cases mask that number (`tests/mri_normalize_golden/common.rs`, `mask_line`) and
  the probe counts such cases.
- **Speed** (the replay at one thread, three replays side by side): `T1.mgz` 26-30 s, `brain.mgz`
  42-51 s, against FreeSurfer's 54-70 s and 70-99 s recorded at four threads; FreeSurfer's own
  one-thread figures are in its `-classic-1thread` recordings.
- **Memory** (`tests/parity/test_memory_peak.py`, ds000005): `T1.mgz` 566 MiB against
  FreeSurfer's 570; `brain.mgz` 566 MiB against 1,173 (FreeSurfer keeps the leaked copies).

## 4. Speed and threads (relay 60)

Measured on the main machine, FreeSurfer 8.2.0's official program and the port alternately, the
machine otherwise quiet, wall seconds of one run each (`validation/probes/fs-speed/`); the outputs
equal FreeSurfer's (provenance aside) in every run. The same thread count on both sides
(`OMP_NUM_THREADS` and larmorx's `--n-threads`).

| call (ds000005 classic) | threads | FreeSurfer | port before | port after |
|---|---|---|---|---|
| `-g 1 -seed 1234 -mprage nu.mgz T1.mgz` (step 10) | 1 | 54.0 | 24.6 | 24.6 |
| | 4 | 43.6 | (no threads) | 23.8 |
| | 8 | 41.8 | (no threads) | 23.9 |
| `-seed 1234 -mprage -aseg aseg.presurf.mgz -mask brainmask.mgz norm.mgz brain.mgz` (step 18) | 1 | 74.3 | 41.9 | 39.1 |
| | 4 | 61.3 | (no threads) | 38.0 |
| | 8 | 64.3 | (no threads) | 37.2 |
| `-seed 1234 -l brainmask.mgz norm.mgz nu.mgz` (a float `norm.mgz`) | 1 | 75 to 79 | | 56.6 |
| | 8 | 68 to 71 | | 56.0 |

- **Where FreeSurfer has threads**: of `mri_normalize`'s loops only `MRIconvolve1d`'s of a float
  volume (the smoothings of the 3-D normalisation: 944 of the brain call's 4,268 samples at one
  thread, about 16 s), `mriSoapBubbleFloat`'s passes (`-l` on a float volume) and the reader's
  `MRIremoveNaNs` (fs.io) run on OpenMP's threads in 8.2.0; `MRIbinarize`, the Voronoi diagram,
  the control points and the distance transform run on one (`freesurfer-filter.md` §19). The port
  runs the first two on its threads since relay 60 (the third is fs.io's: track A). FreeSurfer's
  outputs are the same at 1, 4 and 8 threads on these calls (the replays and the timed runs).
- **FS-1304** (the reader of every program, fs.io's): `MRIremoveNaNs` (`mriio.cpp` 12086,
  `shown_reproducible`) prints `NaN found at voxel (c, r, s, f)` for the first NaN a thread meets
  (a `static int first`, not synchronised): on one thread the first in column order, on several the
  one the thread of a later block of columns meets first. A 64^3 volume with NaNs at (31, 5, 7) and
  (32, 0, 0): `(31, 5, 7, 0)` on one thread, `(32, 0, 0, 0)` on 2, 4 and 8 in 9 of 9 runs
  (`validation/probes/fs-speed/nan_threads.sh`); the port prints `(31, 5, 7, 0)` on any count.
- **The stage bench** (`real.py`'s twelve cases, one thread, §2's tools): the stages' sums
  FreeSurfer 65.0 s, the port 73.6 s before and 55.5 s after; the six masks 3.68 / 6.57 / 5.78 s,
  the six outlier removals 54.3 / 61.6 / 44.3 s, of which the distance transform 46.4 / 46.7 /
  31.2 s (`freesurfer-filter.md` §19); every digest equal (36 of 36).
- **Relay 60's changes in this program's own code** (`helpers.rs`): the outlier loop reads the
  control and source voxels through their frame readers, and `MRImaxInLabelInRegion`'s cube
  (label 1, the control volume as the labels) is read the same way where both volumes hold the
  source's extent (fs.volume's `mri_max_in_label_in_region` otherwise); the mask takes the
  transform's type and first matrix once (fs.gca's `gca_template_point_to_prior`: the end of
  `GCAsourceVoxelToPrior`, split out) and keeps each prior node's "brain or not" for the next
  voxels in it. The voxel order and every notice are FreeSurfer's.
- **What is left** (the per-voxel generic paths of other tracks' functions): `MRIbinarize` (1.9 s
  against 0.9 for the six cases), `MRIscalarMul` (1.5 / 0.6), `MRIchangeType` (1.6 / 0.7),
  `MRIcopyLabel` with `MRIclone` (1.2 / 0.5), `MRInonMaxSuppress` (3.2 / 2.4), `MRIerode` in the
  mask, `MRIcopyFrame` in every Gaussian smoothing (134 of the brain call's 2,204 samples): fs.volume
  (track C); `MRIgetVoxVal`/`MRIsetVoxVal`'s place in 128-bit integers (fs.mri's `voxel.rs`,
  track A). The control points' search (`normalize.rs`) is at FreeSurfer's speed on the T1 call
  and about 3 s slower on the brain call.

- **Relay 82** (2026-12-24): the growth of the `float` Voronoi diagram (three calls a run, 16.7 million voxels each, a quarter of the T1 call's
  time): each voxel of a layer adds its value to its neighbours' sums, in the order of the places, instead of every voxel looking at its 27
  neighbours twice; each thread has some of the slices (`norm.rs`, `grow_float`; `tests/voronoi_growth.rs` compares it with the full scans).
  2.1 / 1.9 / 2.3 s at one thread, 0.7 / 0.7 / 1.3 at four (load about 50); the T1 call 27.1 and 19.7 s.

## 5. The control points and the brain mask (relay 61)

The same outputs (every hash test, debug and release, plain and under the AArch64 NaN emulation, and
on Windows x64); FreeSurfer and the port alternately on a quiet machine, the same thread count on both
sides (`validation/probes/fs-speed/time_steps.py --base`: the build before this relay in the same
rounds), the best of two rounds, every exit status the recorded one. Checked on the final code: the
replays of the 24 recorded steps in both modes and at 8 threads (24/24 each), `real.py`'s 12 cases
(12/12 in both modes), `check.py --seed 1` (none different).

| call (ds000005 classic) | threads | FreeSurfer | port before | port after |
|---|---|---|---|---|
| the brain call, step 18 (`-seed 1234 -mprage -aseg aseg.presurf.mgz -mask brainmask.mgz norm.mgz brain.mgz`) | 1 | 71.4 | 33.6 | 28.0 |
| | 8 | 56.5 | 32.8 | 26.8 |

(The port before is 33.6 s, not §4's 39.1: track C's row paths in fs.volume since then.)

- **The control points' search** (fs.filter's `normalize.rs`, `freesurfer-filter.md` §20): the
  window test's running counts in the memory's order (relay 60's profile: 83 of the search's 604
  samples in its strided passes), the control bytes read and written directly (no `cget`/`cset`
  per voxel), the fill's range test before the control byte. 5.6 s of the brain call at one
  thread, 6.0 s at eight.
- **The brain mask** (`build_outside_of_brain_mask`, `real.py`'s six masks through
  `validation/probes/fs-normalize/bench.cpp` and the port's `fs_normalize_bench`, the best of
  three rounds, one thread): FreeSurfer 3.70 s; the port built with the `release` profile 5.66 s,
  with the shipped `dist` profile (fat LTO) 4.34 s. In `dist` the cross-crate calls of each voxel
  (fs.volume's `transform_with_matrix`, fs.core's `affine_mv`, `nint` and `Matrix::data`) are
  inlined: the per-voxel transform's cost is the `release` profile's, not the shipped program's.
  What is left in `dist` is mostly the two erosions of the masks with a half-width of 3 (fs.volume's
  `MRIerode`, track C's: 0.42 s against FreeSurfer's 0.27 per mask; FreeSurfer runs it on its
  threads, here at one). Tried and not kept: the mask's voxels in memory order where no voxel can
  note anything (the writes in sequence): the three half-width-1 masks 1.545 s against 1.513 s in
  `dist` (faster on two heads, slower on ds002422), so the columns-first order stays. With every
  coordinate far inside the `int` range the per-voxel work is the transform, the prior grid's
  rounding and the node's answer, as in FreeSurfer; the `release` profile's cost of the calls is
  noted for whoever times that profile (track A's `affine_mv`/`nint`, track C's
  `transform_with_matrix`: `#[inline]` would give `release` what `dist` has).

## 6. A scan that shows only part of the head (relay 83, 2026-12-24)

FS-590 and FS-600 (the one-dimensional normalisation starts from peaks at fixed places of its table, even when fewer were found) were "not measured".
ds000005's `nu.mgz` cut to seven partial views (rows of the conformed volume, top to bottom, set to 0 outside) with recon-all's first call, both modes:

| rows kept | peaks found | notices | `fix` against `reproduce` |
|---|---|---|---|
| 90 to 255, 110 to 255, 130 to 255 | 14 or more | none | the same volume |
| 0 to 129 | 13 | FS-590, FS-600 | the same volume |
| 0 to 109 | 9 | FS-590, FS-600 | the same volume |
| 90 to 149 | 12 | FS-590, FS-600 | the same volume |
| 100 to 139 | 8 | FS-590, FS-600 | the same volume |

So a partial view takes the path, and on this head the entries that are no peaks change nothing.
