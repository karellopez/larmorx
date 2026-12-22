# freesurfer-mris-ca-label-probe

**Open to FreeSurfer clean-room implementers.** FreeSurfer 8.2.0's `mris_ca_label` as a black box against a
candidate (the clean room of `specs/mris_ca_label.md`, or the replica): no FreeSurfer code, the official
program run, never read. Written by the spec writer of queue item 3.5-17 (track G relay 3, 2026-12-22).

- `compare.py --candidate '<command line>'`: every option, message and failure of the spec, most on a small
  subject and small atlases made by the script (a second a run), ten on a recorded head with the
  distribution's atlases; `--random <n>`: `n` more small atlases drawn at random (one to three inputs, labels
  without a class or a prior, singular covariances). The first run of the official program takes about
  five minutes (then the oracle-output cache answers).

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 8 python -P \
    validation/investigations/freesurfer-mris-ca-label-probe/compare.py --random 300 \
    --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mris_ca_label'
```

Three cases print what the official program's memory held (an atlas without its colour table looked up, one
cut inside it, `-ml-annot` with an order that is not a number): their messages are not compared with `reproduce`, only the status and the files.
