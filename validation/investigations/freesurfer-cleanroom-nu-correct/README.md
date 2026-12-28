# `mri_nu_correct.mni`'s clean room as a program, and its times

`candidate/` is a small program (a Cargo workspace of its own) over `larmorx_fs_volumes::run`: FreeSurfer's command line after
`--upstream-defects fix|reproduce`, the thread count from `OMP_NUM_THREADS`. It serves runs outside Python: the timing below and quick
comparisons while the clean room is written. The comparison itself is the parity suite `freesurfer-mri-nu-correct-clean-room`
(`validation/src/larmorx_validation/parity/freesurfer_nu_correct.py`).

    cargo build --release --manifest-path validation/investigations/freesurfer-cleanroom-nu-correct/candidate/Cargo.toml
    python -P validation/investigations/freesurfer-cleanroom-nu-correct/time_calls.py --candidate <program> [--rounds 3] [--write]

`time_calls.py` runs recon-all's two calls on a recorded head (a copy: the recordings are read only) at 1, 4 and 8 threads, larmorx's
program and FreeSurfer's script in turns, and writes the medians for the record (`../freesurfer-cleanroom-volumes/results/nu-correct-time.json`).
FreeSurfer's N4 runs on one thread whatever the count. An official program is never given an option of debugging.

## FreeSurfer's own spread (`spread.py`, 2026-12-27)

`python -P spread.py --work <folder> <run> ...` runs recon-all's call for `nu.mgz` on recorded heads again by FreeSurfer's
script, changed as little as it can be, and compares each volume with the recorded one (16,777,216 voxels):

| | ds000114 base | long | tp1 | tp2 |
|---|---|---|---|---|
| FreeSurfer, 1 and 4 threads | 0 | 0 | 0 | 0 |
| FreeSurfer with correctly rounded logarithms and exponentials | 35, by up to 3 | 21, by up to 3 | 61, by up to 3 | 48, by up to 3 |
| FreeSurfer, the middle voxel a grey level brighter | 0 | 1, by 2 | 0 | 0 |
| FreeSurfer, a voxel 20 rows on a grey level brighter | 0 | 1, by 3 | 1, by 3 | 1, by 2 |
| larmorx by default | 35, by up to 3 | 21, by up to 3 | 61, by up to 3 | 48, by up to 3 |
| ... against FreeSurfer with correctly rounded maths | **0** | **0** | **0** | **0** |
| larmorx with `reproduce` | 0 | 0 | 0 | 0 |

So the default's 3 grey levels are the last bits of the C library's logarithms and exponentials and nothing else.
