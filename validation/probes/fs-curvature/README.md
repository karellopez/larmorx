# `mris_curvature`: the official program against the port

**Closed to FreeSurfer clean-room implementers** (it runs the replica; its README names FreeSurfer's internals only
through `docs/findings/freesurfer-mris-curvature.md`).

FreeSurfer 8.2.0's `mris_curvature` (queue item 3.5-12) against the replica (`larmorx-freesurfer freesurfer
mris_curvature`, `crates-freesurfer/larmorx-freesurfer-cortex/src/mris_curvature/`). Every official run goes through
the oracle-output cache (one thread unless said; `FS_DISABLE_LANG=1`; never `DIAG` or `DIAG_NO`, and never `-v`, the
diagnostic vertex, which FreeSurfer's licence check takes as a diagnostic level: `prog.py` refuses both).

- `prog.py --golden [--compare <larmorx-freesurfer>]`: the official program on the golden cases' inputs (written by the
  example `fs_curvature_golden`: closed surfaces and a patch made with exact arithmetic), hashed as
  `tests/mris_curvature_golden.rs` hashes the port's run: the value to record (`OFFICIAL_SHA256`); with `--compare`
  each case also run by the port (`reproduce`), case by case (`COMPARE-PASS`).
- `prog.py --real <larmorx-freesurfer> [--threads N]`: recon-all's white call on every recorded run and its inflated
  call on every sixth, both hemispheres, on the surface as the step read it: official against the port in both modes
  (status, streams, the two files), and the files against the run's own (`REAL-PASS`).
- `prog.py --extra <larmorx-freesurfer>`: the Linux-only cases (FS-1607: outputs through a file; FS-1610: `-H` names of
  1,023 and 2,000 bytes) and FreeSurfer's text where it shows memory contents (FS-1605, FS-1606) (`EXTRA-PASS`).
- `prog.py --time <larmorx-freesurfer> [--rounds N] --json <out>`: recon-all's two calls on the runs timed (both
  hemispheres), FreeSurfer's program (run directly, uncached) and the port alternating in each round at 1, 4 and 8
  threads, each call's median, summed.
- `sampling.py`: the sampled distances (`-distances`, `mris_sphere`'s and `mris_register`'s too) on many random small surfaces,
  the surface library's functions of the official build against the port's (`SAMPLING-PASS`).
- `record.py`: the validation record `docs/validation/freesurfer-mris-curvature.{json,md}` from those outputs, the
  replays' summary lines and the memory test's printed lines; run it from a clean commit.
- `crates-freesurfer/larmorx-freesurfer-cortex/examples/fs_curvature_stages.rs`: the port's stage times on recon-all's
  second call (`docs/findings/freesurfer-mris-curvature.md` §4).

```
B=<larmorx-freesurfer>
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-curvature/prog.py --golden --compare $B > golden.log
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-curvature/prog.py --real $B > real.log
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-curvature/prog.py --extra $B > extra.log
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-curvature/prog.py --time $B --json times.json
LARMORX_FREESURFER_BIN=$B scripts/orchestration/boxed.sh 12 python -m pytest -s \
  tests/parity/test_memory_peak.py -k mris_curvature > memory.log
python -P validation/probes/fs-curvature/record.py --replays replays.txt --real real.log \
  --golden-log golden.log --extra extra.log --memory memory.log --times times.json \
  --golden <reproduce sha> --golden-fix <fix sha> --beside "<what else ran>"
```
