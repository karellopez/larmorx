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
