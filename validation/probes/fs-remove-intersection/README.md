# fs-remove-intersection

**Closed to FreeSurfer clean-room implementers** (it runs the replica). FreeSurfer 8.2.0's
`mris_remove_intersection` (queue item 3.4-33) against the port, track C relay 69 (2026-12-20).

- `prog.py --golden`: the official program (run by name through the oracle-output cache, one
  thread, `FREESURFER_SEED=1234`) on the inputs of the golden cases (`crates-freesurfer/
  larmorx-freesurfer-topology/tests/mris_remove_intersection_golden.rs`, written by the example
  `fs_remove_intersection_golden`: a 6 x 6 x 6 cube's surface, the cube with a dent through its
  bottom, two overlapping cubes, a label of every vertex and one beyond the surface), hashed as the
  test hashes the port's run (exit status, both streams without larmorx's notices and with the
  removal's hours masked, each output's bytes without a triangle file's `created by` line and its
  command-line record but the arguments); prints the value the test records with `reproduce`.
- `prog.py --compare <larmorx-freesurfer>`: the same, and each case also run by the port
  (`reproduce`, as a process) and compared case by case (`COMPARE-PASS`); a case that differs
  leaves `diff-<k>.official` and `diff-<k>.port` in the inputs' folder.
- `record.py`: the validation record `docs/validation/freesurfer-mris-remove-intersection.{json,md}`
  from the replays' text (one file per mode), `prog.py --compare`'s output, the memory test's
  printed lines and `validation/probes/fs-speed/time_steps.py`'s JSON (its docstring has the
  command); run it from a clean commit.

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 20 python -P validation/probes/fs-remove-intersection/prog.py \
    --compare crates-freesurfer/target/release/larmorx-freesurfer
scripts/orchestration/boxed.sh 24 python -P validation/probes/fs-speed/time_steps.py \
    --bin crates-freesurfer/target/release/larmorx-freesurfer \
    --steps mris_remove_intersection mris_remove_intersection:2 \
    --runs ds000005-sub-01-classic ds004173-sub-603309-classic ds000228-sub-pixar008-classic \
    ds005454-sub-16-v8 --threads 1 4 8 --rounds 3 --mode fix --work <work> --json <work>/times.json
```

The recorded steps are replayed with the replay tool (`python -m larmorx_validation freesurfer-replay
run <run> <step> --command <wrapper>`, the wrapper `larmorx-freesurfer --n-threads 1
--upstream-defects <mode> freesurfer "$@"`). The official program is never run with a diagnostic
vertex above 0: the cases give `-V` only 0, -1 and a name (whose `atoi` is 0), nothing sets `DIAG`
or `DIAG_NO`, and `prog.py` refuses any case whose `-v...` argument would set more (FreeSurfer's
licence check prints the licence file from 1 on).

Results (2026-12-20): the 38 golden cases' official value `b127ca64...` equals the port's with
`reproduce` (38 of 38 the same case by case); the recorded steps 72 of 72 reproduced (36 steps,
both modes); speed and memory in `docs/findings/freesurfer-mris-remove-intersection.md` §4 and
the record.
