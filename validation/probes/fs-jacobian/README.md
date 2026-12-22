# `mris_jacobian`: the official program against the port

**Closed to FreeSurfer clean-room implementers** (it runs the replica; its README names FreeSurfer's internals only
through `docs/findings/freesurfer-mris-jacobian.md`).

FreeSurfer 8.2.0's `mris_jacobian` (queue item 3.5-15) against the replica (`larmorx-freesurfer freesurfer
mris_jacobian`, `crates-freesurfer/larmorx-freesurfer-cortex/src/mris_jacobian/`). Every official run goes through
the oracle-output cache (one thread unless said; `FS_DISABLE_LANG=1`; never `DIAG` or `DIAG_NO`, and never `-v`, the
diagnostic vertex, which FreeSurfer's licence check takes as a diagnostic level: `prog.py` refuses both).

- `prog.py --golden [--compare <larmorx-freesurfer>]`: the official program on the golden cases' inputs (written by the
  example `fs_jacobian_golden`: closed surfaces made with exact arithmetic), hashed as `tests/mris_jacobian_golden.rs`
  hashes the port's run (`OFFICIAL_SHA256`); with `--compare` each case also run by the port (`reproduce`), case by
  case (`COMPARE-PASS`).
- `prog.py --real <larmorx-freesurfer> [--threads N]`: recon-all's call on every recorded run, both hemispheres, on
  the surfaces as the step read them, and `-log`, `-invert`, `-noscale` on every third: official against the port in
  both modes (status, streams, the file), and the file against the run's own (`REAL-PASS`).
- `prog.py --extra <larmorx-freesurfer>`: the Linux-only case (FS-1611: an output in a missing folder)
  (`EXTRA-PASS`).
- `prog.py --time <larmorx-freesurfer> [--rounds N] --json <out>`: recon-all's call on four runs (both hemispheres),
  FreeSurfer's program (run directly, uncached) and the port alternating in each round at 1, 4 and 8 threads.
- `record.py`: the validation record `docs/validation/freesurfer-mris-jacobian.{json,md}`; run it from a clean commit.

```
B=<larmorx-freesurfer>
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-jacobian/prog.py --golden --compare $B > golden.log
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-jacobian/prog.py --real $B > real.log
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-jacobian/prog.py --extra $B > extra.log
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-jacobian/prog.py --time $B --json times.json
LARMORX_FREESURFER_BIN=$B scripts/orchestration/boxed.sh 12 python -m pytest -s \
  tests/parity/test_memory_peak.py -k mris_jacobian > memory.log
python -P validation/probes/fs-jacobian/record.py --replays replays.txt --real real.log \
  --golden-log golden.log --extra extra.log --memory memory.log --times times.json \
  --golden <reproduce sha> --golden-fix <fix sha> --beside "<what else ran>"
```
