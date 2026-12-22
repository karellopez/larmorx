# fs-blackbox-golden

**Closed to FreeSurfer clean-room implementers** (it runs the replica).

The golden values and the validation records of the programs whose golden cases are built on
`crates-freesurfer/larmorx-freesurfer-cortex/tests/shared/golden.rs` and whose open probe on
`larmorx_validation.freesurfer.blackbox` (track G from relay 4 on: `mris_volmask`, ...).

- `golden.py <example> <program>`: FreeSurfer 8.2.0's program on the port's golden inputs, the two values to record,
  `GOLDEN-PASS` when `reproduce` gives FreeSurfer's text.
- `record.py <program> --log <run.log> [--replay <mode>:<dir> ...] [--speed <timing.json>] --load <text> --commit
  <sha>`: `docs/validation/freesurfer-<program>.{json,md}` from one validation run's log (`golden.py`, the memory test
  `test_freesurfer_cortex_replica...`, the open probe's `compare.py`), the replay tool's reports and
  `validation/probes/fs-speed/time_steps.py`'s times; what is said of each program is in `records.toml`.
