# freesurfer-mris-expand-probe

**Open to FreeSurfer clean-room implementers.** FreeSurfer 8.2.0's `mris_expand` as a black box against a
candidate (the clean room of `specs/mris_expand.md`, or the replica): no FreeSurfer code, the official program
run, never read. Written by the spec writer of queue item 3.5-24 (track G relay 6, 2026-12-23). The driver, its
verdicts and its options: `validation/src/larmorx_validation/freesurfer/blackbox.py`.

- `compare.py --candidate '<command line>'`: every option, message and failure of the spec on made surfaces (bumpy
  balls of 2,562 vertices with a cap without thickness, a ball with a narrow groove, two sheets less than a
  millimetre apart), and sMRIPrep's call on a recorded head (`big`, some 15 minutes of the official program);
  `--random <n>`: `n` more calls drawn at random. The first run of the official program takes about an hour (5 to 30
  seconds a case; then the oracle-output cache answers).
- `random_map.py --candidate '<command line>'`: `-tmap random`, whose seed is the clock's: the candidate given the shares the
  official program drew.

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 6 python -P \
    validation/investigations/freesurfer-mris-expand-probe/compare.py --random 100 \
    --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mris_expand'
```

One probe at a time: both scripts empty their own folder of `oracles/inputs/` when they start. Three calls the official
program does not end (more than 25 minutes: `-navgs 0 0` with a share of the thickness; `-t 0`; `-n 2 -a 2` with a distance)
are not among the cases.
