# fs-classic-small: the classic stream's small programs against FreeSurfer 8.2.0 (closed)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replicas).

- `check.py <larmorx-freesurfer>`: `talairach_afd`, `mri_matrix_multiply`, `fs_temp_dir`, `avi2talxfm` and
  `extract_talairach_avi_QA.awk` (the system's `awk`, C locale) on the recorded heads' Talairach files
  and small files made here: 83 cases, both modes; exit status, streams and files. Two cases print
  `MEMORY`: FreeSurfer's answer depends on memory before its arguments (FS-1676).
- `check.py --golden <fs_classic_small_golden>`: the golden cases (`tests/classic_small_golden.rs`)
  with FreeSurfer's programs, the values to record.

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 6 python -P validation/probes/fs-classic-small/check.py <larmorx-freesurfer>
```

Results (relay 2 of track G, 2026-12-22): `reproduce` the same in 81 cases, 2 `MEMORY`; the six recorded
`talairach_afd` steps reproduced in both modes; `avi2talxfm` on the six heads' recorded inputs gives the
recorded `talairach.auto.xfm` byte for byte.
