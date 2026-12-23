# freesurfer-mri-surf2surf-probe

**Open to FreeSurfer clean-room implementers.** FreeSurfer 8.2.0's `mri_surf2surf` as a black box against a
candidate (the clean room of `specs/mri_surf2surf.md`, or the replica): no FreeSurfer code, the official program
run, never read. Written by the spec writer of queue item 3.5-23 (track G relay 4, 2026-12-22). The driver, its
verdicts and its options: `validation/src/larmorx_validation/freesurfer/blackbox.py`.

- `compare.py --candidate '<command line>'`: every option, message and failure of the spec on made subjects of
  2,562 and 642 vertices, and seven calls on a recorded head and the distribution's `fsaverage5` (`big-*`:
  `bbregister`'s call among them); `--random <n>`: `n` more calls drawn at random. The first run of the official
  program takes about three minutes (then the oracle-output cache answers).

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 8 python -P \
    validation/investigations/freesurfer-mri-surf2surf-probe/compare.py --random 60 \
    --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mri_surf2surf'
```
