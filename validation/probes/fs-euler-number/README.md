# `mris_euler_number`: the official program against the port

**Closed to FreeSurfer clean-room implementers** (it runs the replica; its README names FreeSurfer's internals only
through `docs/findings/freesurfer-mris-euler-number.md`).

FreeSurfer 8.2.0's `mris_euler_number` (queue item 3.4-25) against the replica (`larmorx-freesurfer freesurfer
mris_euler_number`, `crates-freesurfer/larmorx-freesurfer-topology/src/mris_euler_number/`). Every official run goes
through the oracle-output cache (one thread unless said; `FS_DISABLE_LANG=1`; never `DIAG` or `DIAG_NO`: the program
has no diagnostic option, and `prog.py` refuses an environment that sets them).

- `prog.py --golden [--compare <larmorx-freesurfer>]`: the official program on the golden cases' inputs (written by the
  example `fs_euler_number_golden`: unit-voxel boundaries made with exact arithmetic), hashed as
  `tests/mris_euler_number_golden.rs` hashes the port's run: the value to record (`OFFICIAL_SHA256`); with `--compare`
  each case also run by the port (`reproduce`), case by case (`COMPARE-PASS`).
- `prog.py --real <larmorx-freesurfer> [--threads N]`: recon-all's recorded call (`?h.orig.premesh`) on every recorded
  run that holds the surface, both hemispheres, official against the port in both modes, and the official text against
  recon-all's log; on every third run also `-p -o holes.txt`, the counts and `-p` of `?h.orig.nofix` (`REAL-PASS`).
- `prog.py --extra <larmorx-freesurfer>`: the Linux-only cases (FS-1518: a folder with the patch's name; FS-1519: names
  of 1,018 and 1,019 bytes with long last parts), and the surface read's own limit measured on the official program
  alone (names of 999 and 1,000 bytes whose folders are 991 and 992 bytes) (`EXTRA-PASS`).
- `prog.py --time <larmorx-freesurfer> [--rounds N] --json <out>`: recon-all's call on four runs (both hemispheres),
  FreeSurfer's program (run directly, uncached) and the port alternating in each round at 1, 4 and 8 threads, each
  call's median, summed.
- `record.py`: the validation record `docs/validation/freesurfer-mris-euler-number.{json,md}` from those outputs and
  the memory test's printed lines; run it from a clean commit.

```
B=<larmorx-freesurfer>
scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-euler-number/prog.py --golden --compare $B > golden.log
scripts/orchestration/boxed.sh 20 python -P validation/probes/fs-euler-number/prog.py --real $B > real.log
scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-euler-number/prog.py --extra $B > extra.log
scripts/orchestration/boxed.sh 20 python -P validation/probes/fs-euler-number/prog.py --time $B --json times.json
LARMORX_FREESURFER_BIN=$B scripts/orchestration/boxed.sh 20 python -m pytest -s \
  tests/parity/test_memory_peak.py -k mris_euler_number > memory.log
python -P validation/probes/fs-euler-number/record.py --real real.log --golden-log golden.log --extra extra.log \
  --memory memory.log --times times.json --golden <reproduce sha> --golden-fix <fix sha> --beside "<what else ran>"
```

The inputs of the cached runs are kept under `<workspace>/oracles/inputs/fs-euler-number-prog/` and
`fs-euler-number-real-t<N>/` (folders of cases that differ are kept for a look).
