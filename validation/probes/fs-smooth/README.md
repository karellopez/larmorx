# fs-smooth

**Closed to FreeSurfer clean-room implementers** (it runs the replica). FreeSurfer 8.2.0's
`mris_smooth` (queue item 3.4-15) against the port, track D relay 66 (2026-12-16).

- `check.py <larmorx-freesurfer>`: 36 cases on fsaverage5's `lh.white` (10,242 vertices, copied as
  `lh.in`, `rh.in` and `surf.in`), the official program (run by name through the oracle-output
  cache, one thread) and the port (`reproduce`) side by side, each in a copy of the inputs of its
  own: the exit status, both streams (the port's `larmorx:` notices set apart) and every file the
  run leaves, provenance aside. Cases: recon-all's two calls, the defaults (curvature and area
  written), every option with a value (`-a`, `-c`, `-b`, `-n`, `-p`, `-d`, `-m`, `-nbrs` 0 to 4,
  `-gt`, `-g` with 2 and 4 steps, `-seed`), the flags (`-normalize`, `-r`, `-nw`, `-area`), the three
  hemisphere names, the help and version options, an unknown option, `-` alone, missing values
  (FS-1138: a crash, with the standard output it loses), an input that does not exist, a
  curvature and an area name of 1,100 bytes
  (FS-1139: an abort) and of 1,021 bytes (the truncation message). `-g 20 3` (FS-1137: FreeSurfer never ends)
  runs on the port only. Never `-v` or `-w` on the official program (their diagnostic settings:
  its licence check prints the licence file from a diagnostic level of 1; refused by the script).

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-smooth/check.py \
    crates-freesurfer/target/release/larmorx-freesurfer
```

The recorded steps are replayed with the replay tool (`python -m larmorx_validation
freesurfer-replay run <run> <steps>`); their speed with `validation/probes/fs-speed/time_steps.py`.
