# freesurfer-mris-volmask-probe

**Open to FreeSurfer clean-room implementers.** FreeSurfer 8.2.0's `mris_volmask` as a black box against a
candidate (the clean room of `specs/mris_volmask.md`, or the replica): no FreeSurfer code, the official program
run, never read. Written by the spec writer of queue item 3.5-19 (track G relay 4, 2026-12-22). The driver, its
verdicts and its options: `validation/src/larmorx_validation/freesurfer/blackbox.py`.

- `compare.py --candidate '<command line>'`: every option, message and failure of the spec on a made subject
  (surfaces of 642 vertices in a volume of 44 x 40 x 36 voxels, about a second a run), recon-all's call on a
  recorded head (`big-recon`); `--random <n>`: `n` more subjects drawn at random (surfaces of any size and
  place, crossing each other and the volume's faces). The first run of the official program takes about five
  minutes (then the oracle-output cache answers).

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 12 python -P \
    validation/investigations/freesurfer-mris-volmask-probe/compare.py --random 40 \
    --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mris_volmask'
```

Not compared: `--verbose` (a diagnostic setting the official program is never given), a run without
`FREESURFER_HOME` (the official program then ends in its licence check, which larmorx does not have).
