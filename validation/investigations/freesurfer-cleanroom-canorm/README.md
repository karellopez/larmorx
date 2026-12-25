# freesurfer-cleanroom-canorm: `mri_ca_normalize`'s program-level clean room against FreeSurfer (open)

The clean room of `specs/mri_ca_normalize.md` is `crates/larmorx-fs-atlas/src/canorm/`. This folder holds what checks it; it
holds no FreeSurfer code. The official program runs as a black box through the oracle-output cache, and never with an option
of debugging or of a watched voxel (`larmorx_validation.parity.freesurfer_words` refuses them: FreeSurfer may then print
its licence file). larmorx has these options from the specification; no run compares them.

- **`candidate/`**: the clean room as a program of its own: larmorx's own options first (`--upstream-defects fix|reproduce`,
  `--n-threads N`), then FreeSurfer's command line. `cargo build --release` in the folder; `fs-canorm-candidate`. With
  `LARMORX_CANORM_TIMES=1` it writes the time of its parts on standard error.
- **`probe.py --candidate '<command> --upstream-defects {mode}' [--seed 1] [--n 30] [--heads] [--only 1,2]`**: the open probe
  (`../freesurfer-mri-ca-normalize-probe/compare.py`) in a work folder of its own; its cases with a refused option become the call without arguments.
- **`heads.py recorded --candidate ...`**: recon-all's call on the six recorded heads, against the files and the lines that
  recon-all recorded; FreeSurfer does not run. **`heads.py changed --candidate ...`**: FreeSurfer beside the candidate on the same
  heads, each changed by the case's own seed (a ramp of 6 %, noise of 1.5): recon-all's call, the options, a nonlinear
  morph, images of three other types, odd extents, and a transform whose way back has three decimals, so that some of
  the atlas's points fall on the edge between two voxels.
- **`small.py --candidate ...`**: 63 calls the probe does not have, on small heads: noisy ones, control points at the very
  edge of their class, atlases of other grids, every type of volume, masks on another grid, several inputs.

Every command inside a memory box (`scripts/orchestration/boxed.sh 7 ...`), with `LD_LIBRARY_PATH` as the cache's key holds it.

## Results (the reference machine, relay 44, 2026-12-24)

- **The six recorded heads**: `norm.mgz` and `ctrl_pts.mgz` recon-all's, every voxel, and all 112 or 113 lines.
- **The probe** (before its calls with a refused option were left out): seeds 1, 2 and 3: 100, 97 and 103 of 115 calls FreeSurfer's (exit status, both streams, every file); the
  others are calls where FreeSurfer's result is what its memory held, or where it crashes. By default a difference always
  names its defect.
- **`small.py`** and **`heads.py changed`**: no call that differs, but those of undefined memory
  (`docs/validation/freesurfer-mri-ca-normalize-clean-room.md` has each case).
- **Random testing** (`difftest`, three trials of 2026-12-24): some 6,700 calls showed four mistakes of the clean room, corrected
  since; of the 2,062 calls after that none differs. One call of each is kept (`validation/difftest/cases/freesurfer-mri-ca-normalize/`).
- Peak memory 520 MiB, FreeSurfer's 690.
- Speed, **first estimates on a busy machine** (load 55 on 32 threads; ds000005, recon-all's call): 5.2, 3.1 and 2.6 s at 1, 4
  and 8 threads. FreeSurfer's program takes the same time at any number of threads: 36 s in recon-all's log, 67 s beside
  the same load.

## What FreeSurfer's runs showed where the text was silent

The place of an atlas's point in the head is a product in single precision (a point lies in another voxel otherwise, four
points of a head's 246,437); `-fsamples`' two volumes begin anew at every pass; an opening in place keeps what lies
outside the box of the eroded voxels (FS-338); the control points of a file are asked their values in the empty control
volume, so each is reported `unlikely`; the convolutions go along x, y, z. A segmentation of 16-bit, 32-bit or real numbers has its
control points searched by the bytes of its rows (FS-587): the first search and the removal of outliers read and write
a voxel's byte, the second search asks the volume's own number whether the voxel is marked; found from the counts of 48 calls
on simple images.

## How it is fast

FreeSurfer makes every volume of the field whole, four or five times a pass. Here:

- **The field between the control points.** A voxel's value is the rounded mean of the neighbours before it on the way out
  from the points. The way out goes by rows of bits, a layer at a time (some 116 layers on a head); a layer's voxels take the
  sum and the count of their neighbours together, sixteen at once, since a voxel holds `32 value + 1` or nothing. Where the
  layers follow one another along a row, the sixteen are taken along a column, from the same slices turned over.
- **The two smoothings** are made for the box of the head's voxels alone. The second one's input repeats every voxel twice on
  each axis, so a row, and a slice, is made once for the two that are the same.
- **Whether the head is even around a voxel** is asked for the 27 voxels around every sample, up to twelve times. The smallest and
  largest value around each voxel are made once a pass, and no value can be further from the voxel's own than they are
  from each other: one comparison in place of 54.
- **The masks** are a bit a voxel: the brain mask closed, made wider and laid on the head, and the inner voxels of a segmentation's
  structures, sixty-four voxels at a time (`-seg` on ds000005: 22.4 s before, 5.6 s after, one thread, busy machine).

What is left: two thirds of the time is the field's layers, which wait for memory (`spread.rs`, `fill`): 16-bit numbers beside the rows of
bits would halve what is read.
