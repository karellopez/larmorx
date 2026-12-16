# fs-extract-main

**Closed to FreeSurfer clean-room implementers** (it runs the replica). FreeSurfer 8.2.0's
`mris_extract_main_component` (queue item 3.4-14) against the port, track C relay 64 (2026-12-16).

- `prog.py --golden`: the official program (run by name through the oracle-output cache, one
  thread) on the inputs of the golden cases (`crates-freesurfer/larmorx-freesurfer-topology/tests/
  mris_extract_main_component_golden.rs`, written by the example `fs_extract_main_golden`: the
  port's tessellations of a 32^3 volume of seven pieces and of one ball, and a triangle file),
  hashed as the test hashes the port's run (exit status, both streams without larmorx's notices,
  each output's bytes without a triangle file's `created by` line or a GIFTI file's `UserName` and
  `Date` values); prints the value the test records with `reproduce`.
- `prog.py --extra <larmorx-freesurfer>`: four cases the golden test cannot hold, the official
  program and the port (`reproduce`; for `many` also the default) side by side: 32,769
  tetrahedra then an octahedron (FS-1397: FreeSurfer's component numbers past 32,767; the official
  program takes about a minute), a coordinate that is a NaN (built from its bits: the reader's
  error), an output name of 1,100 bytes (the writer's abort), `FS_GII=.gii`.
- `record.py`: the validation record `docs/validation/freesurfer-mris-extract-main-component.{json,md}`
  from the replays' text (one file per mode), `prog.py --golden`'s and `--extra`'s output, the
  memory test's printed lines and `time_steps.py`'s JSON (its docstring has the command); run it
  from a clean commit.

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-extract-main/prog.py --golden
scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-extract-main/prog.py --extra \
    crates-freesurfer/target/release/larmorx-freesurfer
```

Results (2026-12-16): the 16 golden cases' official value `cb3f975b...` equals the port's with
`reproduce`; the four extra cases the same on both sides (`EXTRA-PASS`; `many` 32,789 lines,
FreeSurfer keeps the first tetrahedron, the default the octahedron). The recorded steps are
replayed with the replay tool (`python -m larmorx_validation freesurfer-replay run <run>
mris_extract_main_component mris_extract_main_component:2`): 24 of 24 in both modes; their speed
with `validation/probes/fs-speed/time_steps.py` (8 steps, medians of 5 rounds: 3.35 / 2.90 / 2.78 s
against FreeSurfer's 3.44 / 3.10 / 3.01 s at 1 / 4 / 8 threads), the memory with
`tests/parity/test_memory_peak.py` (154-157 MiB against 229-232); the program's phases with the
example `fs_extract_main_phases` (`docs/findings/freesurfer-mris-extract-main-component.md` §4). The official
program is never run with a diagnostic setting (it has no options; nothing here sets `DIAG` or
`DIAG_NO`).
