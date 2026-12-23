# fs-ca-label: `mris_ca_label`'s replica against FreeSurfer 8.2.0 (closed)

**Closed to FreeSurfer clean-room implementers** (these tools run or read the replica). The comparison of every
option and failure is the open probe `validation/investigations/freesurfer-mris-ca-label-probe/`.

- `golden.py <fs_ca_label_golden>`: FreeSurfer's program on the golden test's inputs; prints the two values
  `crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_ca_label_golden.rs` records.
- `spread.py <larmorx-freesurfer>`: how many vertices FreeSurfer's own annotation changes with another seed, beside what the
  default's corrections change (FS-1685).
- `record.py`: the validation record from the logs of one run of everything.

Run each in a memory box with `PYTHONPATH=<worktree>/python:<worktree>/validation/src`.
