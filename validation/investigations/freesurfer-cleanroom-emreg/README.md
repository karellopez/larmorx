# freesurfer-cleanroom-emreg: `mri_em_register`'s program-level clean room against FreeSurfer (open)

The clean room of `specs/freesurfer-mri-em-register.md` is `crates/larmorx-fs-atlas/src/em/`. This folder holds what
checks it; it holds no FreeSurfer code. The official program runs as a black box through the oracle-output cache, with
`FS_DISABLE_LANG=1` and never a diagnostic setting.

- **`candidate/`**: the clean room as a program of its own, for the open tool
  (`../freesurfer-mri-em-register-compare/emreg.py`): larmorx's own options first (`--upstream-defects fix|reproduce`,
  `--n-threads N`), then FreeSurfer's command line. `cargo build --release` in the folder; `fs-emreg-candidate`.
- **`path.py --candidate '<command>' --out <scratch folder>`**: the candidate on the inputs of FreeSurfer's 84 runs (six
  heads, both of recon-all's calls, the recorded input and six changed by one unit of noise), step by step: the printed
  criteria of the translation search, the transform after each call of the nine-parameter search, the steps of the last
  alignment, the transform in the file, the line forms and fixed numbers. No run of FreeSurfer.
- **`small.py --candidate '<command>' [--only <names>] [--show 20]`**: an atlas of 64³ voxels and small heads made by
  seeded random numbers and plain arithmetic, FreeSurfer's program beside the candidate on 53 sets of options (the
  search's steps and ranges, the spacing and the scales, a starting transform, rigid, one variance for all, the clamp,
  the prior, the intensities, byte, short and real inputs, other extents and voxel sizes, the alignment alone): the transform, the log and the output
  must be the same line by line (times and memory masked). Seconds a run. One at a time (a lock).
- **`tools/single_precision.py`**: how the rounding was found (below).

Every command inside a memory box (`scripts/orchestration/boxed.sh 6 ...`), with `LD_LIBRARY_PATH` as the cache's key
holds it.

## Results (the reference machine, relay 40, 2026-12-23)

- `path.py`: **84 of 84 transforms are FreeSurfer's to the last digit of the file**, and so are every printed transform
  of the search, every line of the translation search and the number of steps of the last alignment; the line forms, the
  fixed numbers and the file's other fields too.
- `small.py`: with `--upstream-defects reproduce` in the candidate's command 53 of 53 the same; by default 52, and `-rh` prints
  one number that FreeSurfer never set (FS-1385).
- `emreg.py trial` (tag em40, `specs/freesurfer-mri-em-register.md` §6.3): items 1 to 4 pass, every displacement 0.0000 mm; the
  programs after it: `docs/validation/freesurfer-mri-em-register-clean-room.md` and the relay's notes.
- `emreg.py cli`: with `--upstream-defects reproduce` the same but for the crashes of a missing value (status 139) and the
  type FreeSurfer prints from a memory address; by default the documented corrections (FS-01, FS-1375, FS-1381).
- Peak memory: 180 to 185 MiB through the Python command, FreeSurfer's 600 to 612 (`tests/parity/test_memory_peak.py`).
- Speed, **first estimates on a busy machine** (load 40 to 50 on 32 threads; ds000005): 4.5 to 6.4 s at one thread for each of
  recon-all's calls, about 2 s at eight. FreeSurfer's program: 353 and 61 s on the brain (a quieter machine).

## How the search is fast

One scan has 91,125 candidates of about 3,000 samples. The 27 translations of a pair of scales and angles share the
samples' places (whole numbers of 2⁻²⁰ voxel), a sample's score is arithmetic on three numbers (no table), and a candidate
ends as soon as what it has, with the most the remaining samples could score, cannot reach the best: the samples stand in
the order of what they usually lose. The sums are whole numbers, so nothing depends on the order or the threads. The few
candidates within a margin of the best (one to a few hundred) are then scored again in FreeSurfer's own single
precision, which decides between nearly equal ones as FreeSurfer does.

## Single precision

The transforms FreeSurfer writes have fifteen digits, so a run whose last alignment took no step shows the bits of the
search's products. `tools/single_precision.py` multiplies the winners of ten such runs together again in eight ways: with
the products in single precision, the scales times the angles first and the translation step rounded to single precision,
ten of ten transforms come out to the bit; in every other way none does. The criterion's own rounding shows in the
translation search's six printed decimals: 35 of 384 lines differed by one unit until the sum and the count were divided
in single precision, then none. The gradient's rules at the volume's faces were read off FreeSurfer's first step on the
small head: leaving out the samples whose own place is outside gives its direction to 1e-6, every other rule tried 2e-4
to 2e-3.

## The atlas's centre on another grid

The search turns and scales about the centre of mass of the atlas's mean image. For a head of the atlas's own grid a
voxel of that image is the atlas's voxel; for another extent or voxel size the two volumes' middles lie together and the
place is computed in single precision, which decides the halves (`cropped`, `long-voxels`, `small-voxels` of `small.py`:
only that rule gives FreeSurfer's transforms).
