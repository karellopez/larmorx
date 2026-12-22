# `mris_autodet_gwstats`: the official program against the port

**Closed to FreeSurfer clean-room implementers** (it runs the replica; its README names FreeSurfer's internals only
through `docs/findings/freesurfer-mris-autodet-gwstats.md`).

FreeSurfer 8.2.0's `mris_autodet_gwstats` (queue item 3.5-06) against the replica (`larmorx-freesurfer freesurfer
mris_autodet_gwstats`, `crates-freesurfer/larmorx-freesurfer-cortex/src/mris_autodet_gwstats/` and `src/autodet.rs`).
Every official run goes through the oracle-output cache (one thread unless said; `FS_DISABLE_LANG=1`; never `DIAG` or
`DIAG_NO`: the program has no diagnostic option, and `prog.py` refuses an environment that sets them).

- `prog.py --golden [--compare <larmorx-freesurfer>]`: the official program on the golden cases' inputs (written by the
  example `fs_autodet_gwstats_golden`: 32^3 volumes and closed surfaces made with exact arithmetic), hashed as
  `tests/mris_autodet_gwstats_golden.rs` hashes the port's run: the value to record (`OFFICIAL_SHA256`); with
  `--compare` each case also run by the port (`reproduce`), case by case (`COMPARE-PASS`).
- `prog.py --real <larmorx-freesurfer> [--threads N]`: recon-all's recorded call on every recorded run, both
  hemispheres, in a copy of its three inputs: official against the port in both modes (status, masked streams, the
  file), and the file against the run's own; on every third run also `--surfs` and `--lh-surf` with overrides
  (`REAL-PASS`).
- `prog.py --extra <larmorx-freesurfer>`: the Linux-only cases (FS-1601: working folders of 1,999 and 2,000 bytes;
  FS-1602: `--s` paths of 1,999 and 2,000 bytes, the first crashing in the volume read, FS-249) and FS-1600's inputs on
  the official program alone (`EXTRA-PASS`).
- `prog.py --time <larmorx-freesurfer> [--rounds N] --json <out>`: recon-all's call on four runs (both hemispheres),
  FreeSurfer's program (run directly, uncached) and the port alternating in each round at 1, 4 and 8 threads, each
  call's median, summed.
- `record.py`: the validation record `docs/validation/freesurfer-mris-autodet-gwstats.{json,md}` from those outputs,
  the replays' summary lines and the memory test's printed lines; run it from a clean commit.

The replays of the recorded steps (`larmorx_validation freesurfer-replay run <run> <step> --command
"<larmorx-freesurfer> --n-threads 1 --upstream-defects <mode> freesurfer"`, one step per work folder) give the
summary lines `--replays` reads (`mris_autodet_gwstats <mode> t1 (x): <n> ): REPRODUCED; skipped: 0; ...`).

```
B=<larmorx-freesurfer>
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-autodet-gwstats/prog.py --golden --compare $B > golden.log
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-autodet-gwstats/prog.py --real $B > real.log
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-autodet-gwstats/prog.py --extra $B > extra.log
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-autodet-gwstats/prog.py --time $B --json times.json
LARMORX_FREESURFER_BIN=$B scripts/orchestration/boxed.sh 12 python -m pytest -s \
  tests/parity/test_memory_peak.py -k mris_autodet_gwstats > memory.log
python -P validation/probes/fs-autodet-gwstats/record.py --replays replays.txt --real real.log \
  --golden-log golden.log --extra extra.log --memory memory.log --times times.json \
  --golden <reproduce sha> --golden-fix <fix sha> --beside "<what else ran>"
```

The inputs of the cached runs are kept under `<workspace>/oracles/inputs/fs-autodet-gwstats-prog/` and
`fs-autodet-gwstats-real-t<N>/` (folders of cases that differ are kept for a look).
