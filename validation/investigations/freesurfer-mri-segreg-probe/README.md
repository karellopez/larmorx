# freesurfer-mri-segreg-probe

**Open to FreeSurfer clean-room implementers.** FreeSurfer 8.2.0's `mri_segreg` as a black box against a
candidate (the clean room of `specs/mri_segreg.md`, or the replica): no FreeSurfer code, the official program
run, never read. Written by the spec writer of queue item 3.5-25 (track G relay 5, 2026-12-23). The driver, its
verdicts and its options: `validation/src/larmorx_validation/freesurfer/blackbox.py`.

- `compare.py --candidate '<command line>'`: every option, message and failure of the spec on a made subject (two bumpy
  balls of 2,562 vertices, functional volumes made around them), and `bbregister`'s two calls on a recorded head with
  fMRIPrep's BOLD reference (`big-*`); `--random <n>`: `n` more calls drawn at random. The first run of the official program takes
  about ten minutes (then the oracle-output cache answers).
- `seeded.py --candidate '<command line>'`: the calls with random numbers, with the seed the official program took from the clock.

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 8 python -P \
    validation/investigations/freesurfer-mri-segreg-probe/compare.py --random 100 \
    --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mri_segreg'
```

One probe at a time: both scripts empty their own folder of `oracles/inputs/` when they start.
