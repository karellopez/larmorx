# fs-label2label

**Closed to FreeSurfer clean-room implementers** (it runs the replica). FreeSurfer 8.2.0's
`mri_label2label` (queue item 3.4-29) against the port, track C relays 66 and 67 (2026-12-20).

- `prog.py --golden [--compare <larmorx-freesurfer>]`: the official program (run by name through the
  oracle-output cache, one thread, `SUBJECTS_DIR=sd`) on the inputs of the golden cases
  (`crates-freesurfer/larmorx-freesurfer-topology/tests/mri_label2label_golden.rs`, written by the
  example `fs_label2label_golden`: two tessellated balls as subjects, labels, transforms, a
  registration, an LTA, a segmentation), hashed as the test hashes the port's run (exit status,
  both streams without larmorx's notices and with `FREESURFER_HOME`'s line masked, each output's
  bytes); prints the value the test records with `reproduce`. `--compare` runs the port
  (`reproduce`) on each case too and writes `diff-<k>.txt` for a case that differs. The cases run
  with `FREESURFER_HOME=fshome` (an octahedron as `lib/bem/ic0.tri`; the licence from `FS_LICENSE`).
- `prog.py --extra <larmorx-freesurfer>`: seven paths on a recorded head (`ds000005-sub-01-classic`,
  its subjects folder read in place; outputs named `./<name>` so nothing is written there): masks,
  the icosahedron of order 7, `--direct`, `--baryfill` (FS-1502's abort on a large surface), a path
  file; the official program against the port's `reproduce` (`EXTRA-PASS`), then FS-1492's line
  number from two uncached official runs.
- `record.py`: the validation record `docs/validation/freesurfer-mri-label2label.{json,md}` from the
  replays' text (one file per mode), `prog.py --golden`'s output, the memory test's printed lines and
  `time_steps.py`'s JSON (its docstring has the command); run it from a clean commit.
- The example `fs_label2label_phases` (`map ...` / `cortex ...`) times the program's phases.

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-label2label/prog.py --golden \
    --compare crates-freesurfer/target/release/larmorx-freesurfer
# the recorded steps, one at a time (each rebuilt folder removed after its step):
python -m larmorx_validation freesurfer-replay run <run> <step> --command <wrapper> --work <folder>
scripts/orchestration/boxed.sh 24 python -P validation/probes/fs-speed/time_steps.py --bin <port> \
    --steps mri_label2label mri_label2label:3 --runs ds000005-sub-01-classic ds005454-sub-16-v8 \
    --threads 1 4 8 --rounds 3 --work <folder> --json <times.json>
```

Results (2026-12-20, relay 67): the 93 golden cases' official value `40ec7253...` equals the port's
with `reproduce` (0 cases differ); `--extra`: 7 of 7 the same, FS-1492's line numbers
-1455653558, 1535262026, -1933386422 (three runs). Relay 66: the 48 golden cases' official value
`ce74b4cc...` equal to the port's with `reproduce` (0 cases differ); recon-all's 888 recorded steps (12 heads x 74) reproduced in both
modes; memory below FreeSurfer's (462 against 514 MiB for an `fsaverage` label, 294-311 against
298-314 MiB for `--label-cortex`); speed at 1 / 4 / 8 threads: FreeSurfer 29.4 / 25.3 / 25.1 s, the
port 11.1 / 9.6 / 9.4 s on four steps (the port faster in every step). The official program is never
run with a diagnostic setting (no case passes `--Gdiag_no`; nothing sets `DIAG`).
