# freesurfer-mris-preproc-probe

**Open to FreeSurfer clean-room implementers.** FreeSurfer 8.2.0's `mris_preproc` as a black box against a candidate (the clean room
of `specs/mris_preproc.md`, or a replica): no FreeSurfer code, the official script run, never read. Written by the spec writer
(relay 56, 2026-12-27). The driver, its verdicts and its options: `validation/src/larmorx_validation/freesurfer/blackbox.py`.

- `compare.py --candidate '<command line>'`: every option, message and failure of the spec on made subjects (the neighbouring
  `freesurfer-mri-surf2surf-probe` makes them); `--random <n>`: `n` more calls drawn at random. The first run of the official script
  takes about three minutes.
- The driver compares the files a run leaves, not the ones it takes away: what `--tmpdir` and `--cache-out-only` remove (FS-2396) is
  to be looked at by itself (`keep/mine.txt`, `work/mine.txt` in the inputs).

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 6 python -P \
    validation/investigations/freesurfer-mris-preproc-probe/compare.py --random 20 \
    --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mris_preproc'
```
