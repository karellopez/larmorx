# fs-remesh

**Closed to FreeSurfer clean-room implementers** (it runs the replica). FreeSurfer 8.2.0's
`mris_remesh` (queue item 3.4-32) against the port, track C relay 71 (2026-12-20).

- `prog.py --golden`: the official program (run by name through the oracle-output cache, one
  thread) on the inputs of the golden cases (`crates-freesurfer/larmorx-freesurfer-topology/tests/
  mris_remesh_golden.rs`, written by the example `fs_remesh_golden`: a 6 x 6 x 6 cube's surface,
  the cube with a dent through its bottom, two overlapping cubes, the cube with one unit square
  open, the cube with a vertex in no triangle), hashed as the test hashes the port's run (exit
  status, both streams without larmorx's notices, each output's bytes without a triangle file's
  `created by` line or an ASCII file's first line); prints the value the test records with
  `reproduce`.
- `prog.py --compare <larmorx-freesurfer>`: the same, and each case also run by the port
  (`reproduce`, as a process) and compared case by case (`COMPARE-PASS`); a case that differs
  leaves `diff-<k>.official` and `diff-<k>.port` in the inputs' folder.
- `record.py`: the validation record `docs/validation/freesurfer-mris-remesh.{json,md}` from the
  replays' text (one file per mode), `prog.py --compare`'s output, the memory test's printed lines
  and `validation/probes/fs-speed/time_steps.py`'s JSON (its docstring has the command); run it from
  a clean commit.

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 20 python -P validation/probes/fs-remesh/prog.py \
    --compare crates-freesurfer/target/release/larmorx-freesurfer
scripts/orchestration/boxed.sh 24 python -P validation/probes/fs-speed/time_steps.py \
    --bin crates-freesurfer/target/release/larmorx-freesurfer --steps mris_remesh mris_remesh:2 \
    --runs ds000005-sub-01-classic ds004173-sub-603309-classic ds005454-sub-16-v8 \
    --threads 1 4 8 --rounds 3 --mode fix --work <work> --json <work>/times.json
```

The recorded steps are replayed with the replay tool (`python -m larmorx_validation freesurfer-replay
run <run> <step> --command <wrapper>`, the wrapper `larmorx-freesurfer --n-threads 1
--upstream-defects <mode> freesurfer "$@"`). The program has no diagnostic option, and nothing
sets `DIAG` or `DIAG_NO` (`prog.py` refuses an environment that does: FreeSurfer's licence check
prints the licence file from diagnostic level 1 on).

Results (2026-12-20): the 31 golden cases' official value `58a649df...` equals the port's with
`reproduce` (31 of 31 the same case by case); the recorded steps 72 of 72 reproduced (36 steps of
18 runs, both modes); speed and memory in `docs/findings/freesurfer-mris-remesh.md` §4 and the
record.
