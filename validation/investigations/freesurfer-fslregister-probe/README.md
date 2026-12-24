# freesurfer-fslregister-probe

**Open to FreeSurfer clean-room implementers.** FreeSurfer 8.2.0's `fslregister` and `mni152reg` as black boxes against a candidate
(the clean room of `specs/fslregister.md`, or the replica): no FreeSurfer code, the official scripts run, never read. Written by the
spec writer (track G relay 10, 2026-12-24). The driver, its verdicts and its options:
`validation/src/larmorx_validation/freesurfer/blackbox.py`; the made subject: `../freesurfer-bbregister-probe/compare.py`.

- `compare.py --candidate '<command line>'`: every option of `fslregister` on the made subject (its volumes also stored the other way
  round), calls drawn at random (`--random`), a recorded head with fMRIPrep's BOLD reference (`big-*`), and with the user's own FSL in
  `~/fsl` the calls that need it (`fsl-*`: FreeSurfer's `bet.fsl` and `fslswapdim.fsl` start its programs).
- `compare.py --mni152reg --candidate '<command line>'`: `mni152reg` on made volumes in the place of FSL's MNI152 brains.

By default a candidate of larmorx's goes on where `FREESURFER_HOME` is not set (`no-home`, listed as DIFFERS without a notice: FS-2023, decided so).

Both sides start FreeSurfer's own copy of FLIRT and `tkregister2_cmdl` (in `PATH`).

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 8 python -P \
    validation/investigations/freesurfer-fslregister-probe/compare.py --random 40 --seed 100 \
    --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer fslregister'
```
