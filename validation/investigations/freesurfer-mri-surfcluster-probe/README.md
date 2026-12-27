# freesurfer-mri-surfcluster-probe

**Open to FreeSurfer clean-room implementers.** FreeSurfer 8.2.0's `mri_surfcluster` as a black box against a candidate (the clean
room of `specs/mri_surfcluster.md`, or a replica): no FreeSurfer code, the official program run, never read. Written by the spec
writer (relay 56, 2026-12-27). The driver, its verdicts and its options: `validation/src/larmorx_validation/freesurfer/blackbox.py`.

- `compare.py --candidate '<command line>'`: every option, message and failure of the spec on made subjects of 2,562 vertices (made
  by the neighbouring `freesurfer-mri-surf2surf-probe`), simulations' files made here, and two calls on a recorded head (`big-*`);
  `--random <n>`: `n` more calls drawn at random. The first run of the official program takes about a minute.

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 6 python -P \
    validation/investigations/freesurfer-mri-surfcluster-probe/compare.py --random 60 \
    --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mri_surfcluster'
```
