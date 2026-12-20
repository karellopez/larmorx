# fs-defect2seg: `defect2seg` against FreeSurfer 8.2.0's official script

**Closed to FreeSurfer clean-room implementers** (it runs and reads the replica; the behaviour is
`specs/defect2seg.md`, whose validation plan says how a clean room checks itself).

The replica: `crates-freesurfer/larmorx-freesurfer-topology/src/defect2seg/` (queue item 3.4-31,
track C's relay 68), on the volumes crate's shell model (`src/script.rs`). recon-all runs
`defect2seg --s <subject> --cortex` once per stream, after `mris_fix_topology`.

- `prog.py --golden`: the official script (by name, the reference installation's `bin` first on
  `PATH`, through the oracle-output cache, never stored) on the golden cases (written by the
  example `fs_defect2seg_golden`: `tests/defect2seg_golden/common.rs`, 37 cases, every option,
  message and failure, `FREESURFER_SEED=1234`), each in a fresh copy of the inputs, hashed as
  `tests/defect2seg_golden.rs` hashes the port's run (the canonical text: status, both streams,
  every file written, what varies masked); the value to record.
- `prog.py --compare <larmorx-freesurfer>`: the same cases, the official script against the port
  with `reproduce` (the same text expected) and the default (the same, or different with a notice);
  prints the golden value too.
- `prog.py --real <larmorx-freesurfer> [--runs a,b] [--threads N]`: recon-all's call on recorded
  heads' files (copied under `<inputs>/fs-defect2seg-real/`), seeded, the official script against
  the port in both modes: every output byte for byte, the colour table included.
- `prog.py --time <larmorx-freesurfer> --json <out>`: recon-all's call on four runs, FreeSurfer's
  script (uncached) and the port alternating in each round at 1, 4 and 8 threads
  (`OMP_NUM_THREADS`; `--n-threads`), medians per call, summed.
- `tcsh_lines.sh`: the tcsh 6.21.00 behaviours the replica models (`docs/findings/freesurfer-
  defect2seg.md` §1: a built-in's error and the rest of its line, an error in a substitution, an
  empty list's word; bc and printf's minutes). No FreeSurfer program runs.
- `record.py`: the validation record `docs/validation/freesurfer-defect2seg.{json,md}` from those
  outputs, the replays' reports and the memory test's lines; run it from a clean commit.

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
B=crates-freesurfer/target/release/larmorx-freesurfer
scripts/orchestration/boxed.sh 24 python -P validation/probes/fs-defect2seg/prog.py --compare $B --json compare.json
scripts/orchestration/boxed.sh 24 python -P validation/probes/fs-defect2seg/prog.py --real $B --json real.json
scripts/orchestration/boxed.sh 24 python -P validation/probes/fs-defect2seg/prog.py --time $B --json times.json
LARMORX_FREESURFER_BIN=$B scripts/orchestration/boxed.sh 24 python -m pytest -q -s \
    tests/parity/test_memory_peak.py -k defect2seg
# recon-all's recorded steps, each mode (a wrapper running `$B --n-threads 1 --upstream-defects <mode> freesurfer "$@"`):
python -m larmorx_validation freesurfer-replay run <run> <step> --command <wrapper> --work <dir> --json <out>
```

Results (2026-12-20): the golden cases' official value `cef96513...` equals the port's with
`reproduce` (at 1 and 4 threads), the default `ba90ff09...` (28 cases identical, 9 different, each
with its notice: FS-1274, FS-1400, FS-1503 to FS-1508); the recorded steps 24 of 24 reproduced
(12 runs x 2 modes: labels and point sets identical, the segmentation's voxels the same, its colour
table varying as FreeSurfer's own, the logs only in `uname -a`'s kernel); the seeded real heads the
same in both modes at 1 and 4 threads. The official script is never run with a diagnostic setting
(nothing here sets `DIAG` or `DIAG_NO`).
