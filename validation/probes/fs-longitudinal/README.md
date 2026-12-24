# fs-longitudinal: the longitudinal stream's last programs against FreeSurfer 8.2.0's own

**Closed to FreeSurfer clean-room implementers**: the scripts run the replicas and name their defect
handling (the behaviour is `specs/freesurfer-longitudinal.md`).

What it shows: `mri_concatenate_lta`, `mri_map_cpdat`, `mri_fuse_segmentations`, `mri_compile_edits` and `mri_diff` of
`crates-freesurfer/larmorx-freesurfer-volumes` give the official programs' results bit for bit with
`--upstream-defects reproduce` (exit status, both streams, every file), and by default differ only where a defect they
correct is noted. Track A, relay 84.

- `check.py --seed <s> --n <n>`: the port's example `fs_longitudinal_probe` makes the cases (the first 480 or so are
  fixed: every option, message and way to end of each program; then random command lines), the official programs run
  each through the oracle-output cache at one thread, always in the same folder (`<inputs>/fs-longitudinal/case`; keyed as
  an input, `layout.txt`), the port in both modes. Masked: the user, the machine, the moment, the time taken, the
  memory. `SKIP`: `CRASH` (the port's status is one FreeSurfer's build reaches by a signal; checked to be one there too),
  FS-859, FS-504, FS-1168, FS-2094, FS-53 (memory contents). `--golden`: the golden cases; `--extra`: names past the
  programs' room; `--explain`: what the default changes; `--dump <dir>`: every line of the three sides.
- `real.py <larmorx-freesurfer>`: eight calls on ds000005's own volumes (256 cubed; copies, never the recording), the
  second time point the head moved by FreeSurfer's `mri_vol2vol`; the same files, the times and the memory of both.
- `record.py`: `docs/validation/freesurfer-longitudinal.{json,md}` from the two scripts' JSON files.

```
scripts/orchestration/boxed.sh 10 python -P validation/probes/fs-longitudinal/check.py --seed 1 --n 700 --json seed1.json
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-longitudinal/real.py <larmorx-freesurfer> --json real.json
python -P validation/probes/fs-longitudinal/record.py --check seed1.json seed2.json --golden golden.log --real real.json --commit <sha>
```

No case sets `DIAG_NO` or `DIAG`, nor gives `mri_diff` its `--diag-debug` (the licence file's rule).
