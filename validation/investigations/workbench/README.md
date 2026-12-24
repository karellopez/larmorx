# workbench: running `wb_command`'s comparison by hand

Two tools on the suites `workbench-*` (`larmorx_validation.parity.workbench`), both with the official program of
`scripts/build_workbench_oracle.sh --fetch-official` and `larmorx-gpl` built in release mode:

- `lines.py <suite> [groups ...]`: chosen lines, printing only what is wrong; `--random <n> <seed>` draws lines with
  files made for them (2026-12-23: 2,000 of `-metric-mask`, 1,500 of `-create-signed-distance-volume`, 1,000 of
  `-metric-resample`, 800 of `-surface-apply-affine`, 900 of `-surface-sphere-project-unproject` and 500 of each other
  command; none wrong);
- `timing.py [calls ...]`: wall and processor time of both programs in turn, on a recorded head's left hemisphere, at the
  same thread counts. It prints the machine's load: a figure from a busy machine is a first estimate.

```bash
scripts/orchestration/boxed.sh 12 python validation/investigations/workbench/lines.py workbench-metric-mask palettes
scripts/orchestration/boxed.sh 12 python validation/investigations/workbench/timing.py
```

`LARMORX_WORKBENCH_ORACLE=gcc14` compares with the build of GCC 14.3 instead, by the arrays' values.
