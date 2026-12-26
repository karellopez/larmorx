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
- **`small.py --candidate '<command>' [--only <names>] [--show 20] [--jobs 3]`**: an atlas of 64³ voxels and small heads
  made by seeded random numbers and plain arithmetic, FreeSurfer's program beside the candidate on 185 command lines that
  take every option: the search, the criteria, the atlas changed, masks, several inputs, atlases of T1 and PD and of FLASH
  images, the ex vivo mode, every extra file and the snapshots. The transform, the log, both streams and every other file
  must be the same, byte by byte (times and memory masked; after a crash, what FreeSurfer had written must begin the
  candidate's). Seconds a run. One script at a time (a lock).
- **`tools/single_precision.py`**: how the rounding was found (below).

Every command inside a memory box (`scripts/orchestration/boxed.sh 6 ...`), with `LD_LIBRARY_PATH` as the cache's key
holds it.

## Results (the reference machine, relay 40, 2026-12-23)

- `path.py`: **84 of 84 transforms are FreeSurfer's to the last digit of the file**, and so are every printed transform
  of the search, every line of the translation search and the number of steps of the last alignment; the line forms, the
  fixed numbers and the file's other fields too.
- `small.py` (relay 42, 2026-12-24): with `--upstream-defects reproduce` in the candidate's command **185 of 185 the same**. By
  default 44 differ, each by a defect that larmorx corrects (`CORRECTIONS` in the parity suite names them).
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

## What the options showed that the specifications had not said (relay 42)

The criteria of `-robust` and `-exvivo` leave out a sample whose own place lies beyond the outermost voxels' centres; the
usual one and `-var` score it at the nearest voxel. `-exvivo`'s criterion is kept in double precision, the others in
single. With several inputs the products with a covariance's inverse are summed in double precision and kept in single.
With `-rigid` the whole alignment, not each of its rounds, is repeated from the transform made orthonormal, as long as
that made its value *larger*. The number of `-scales` is also the number of divisions that ends the search when nothing
was found between the last two. A snapshot's views show the slices at 0.4 and 0.6 of the volume whatever `-debug_voxel`,
`-lh` and `-rh` say. `-example` sums the intensities of a label of ten voxels or fewer instead of leaving it out (FS-333).
