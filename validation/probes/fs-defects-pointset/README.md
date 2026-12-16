# fs-defects-pointset: `mris_defects_pointset` against FreeSurfer 8.2.0's official program

**Closed to FreeSurfer clean-room implementers** (it runs and reads the replica).

The replica: `crates-freesurfer/larmorx-freesurfer-topology/src/mris_defects_pointset/` (queue item
3.4-30, track C's relay 65). recon-all runs the program only inside `defect2seg --s <subject>
--cortex`, once per hemisphere.

- `prog.py --golden`: the official program on the golden cases' inputs (written by the example
  `fs_defects_pointset_golden`), hashed as `tests/mris_defects_pointset_golden.rs` hashes the
  port's run (the `#VMPC#` peak and a missing overlay's folder masked); the value to record.
- `prog.py --real <larmorx-freesurfer>`: the call `defect2seg` makes, on each recorded run's own
  files (both hemispheres; on three runs also without `--label` and with `-c`), the official
  program against the port in both modes, and the official point set against the recorded one.
- `prog.py --extra <larmorx-freesurfer>`: a defect number of 16,777,220 (FS-1398's rounding case:
  FreeSurfer's list of that many defects, about 400 MB).
- `prog.py --time <larmorx-freesurfer>`: the recorded call on four runs, both sides alternating in
  the same rounds at 1, 4 and 8 threads (`--counts`, `--rounds`, `--json`).
- `record.py`: the validation record `docs/validation/freesurfer-mris-defects-pointset.{json,md}`
  from those outputs and the memory test's printed lines; run it from a clean commit.

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
B=crates-freesurfer/target/release/larmorx-freesurfer
scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-defects-pointset/prog.py --golden
scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-defects-pointset/prog.py --real $B
scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-defects-pointset/prog.py --extra $B
scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-defects-pointset/prog.py --time $B \
    --rounds 5 --json <work>/times.json
LARMORX_FREESURFER_BIN=$B scripts/orchestration/boxed.sh 16 python -m pytest -q -s \
    tests/parity/test_memory_peak.py -k mris_defects_pointset
```

Results (2026-12-16): the 20 golden cases' official value `33870d86...` equals the port's with
`reproduce` (at 1 and 4 threads); the recorded calls 36 of 36 the same in both modes, the official
point set equal to the recorded one in 24 of 24; the extra case the same (FreeSurfer 3 points, the
default 4). The label read's phase with the example `fs_defects_pointset_phases` (88 ms before the
plain-line reader and the buffered `fgets`, 14 ms after, on ds000005's 110,818-point label). The
official program is never run with a diagnostic setting (nothing here sets `DIAG` or `DIAG_NO`).
