# freesurfer-bbregister-probe

**Open to FreeSurfer clean-room implementers.** FreeSurfer 8.2.0's `bbregister` as a black box against a candidate
(the clean room of `specs/bbregister.md`, or the replica): no FreeSurfer code, the official script run, never read. Written
by the spec writer of queue item 3.5-34 (track G relay 5, 2026-12-23). The driver, its verdicts and its options:
`validation/src/larmorx_validation/freesurfer/blackbox.py`; the made subject: `../freesurfer-mri-segreg-probe/compare.py`.

- `compare.py --candidate '<command line>'`: every option of the spec on the made subject, fMRIPrep's two calls on a recorded
  head (`big-*`). The candidate finds `tkregister2_cmdl` in `PATH` (FreeSurfer's own there).

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 8 python -P \
    validation/investigations/freesurfer-bbregister-probe/compare.py \
    --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer bbregister'
```
