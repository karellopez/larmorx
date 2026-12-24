# workbench: running `wb_command`'s comparison by hand

Tools on the suites `workbench-*` (`larmorx_validation.parity.workbench`), all with the official program of
`scripts/build_workbench_oracle.sh --fetch-official` and, but for the last two, `larmorx-gpl` built in release mode:

- `lines.py <suite> [groups ...]`: chosen lines, printing only what is wrong; `--random <n> <seed>` draws lines with
  files made for them (2026-12-23: 2,000 of `-metric-mask`, 1,500 of `-create-signed-distance-volume`, 1,000 of
  `-metric-resample`, 800 of `-surface-apply-affine`, 900 of `-surface-sphere-project-unproject` and 500 of each other
  command of that day; 2026-12-24: 2,300 of `-volume-to-surface-mapping`, 1,100 of `-metric-dilate`, 600 of
  `-surface-apply-warpfield`; none wrong). `--by-value` judges larmorx's answers as a clean room's are judged
  (`parity/workbench_values.py`, `specs/wb-command.md` §10);
- `timing.py [calls ...]`: wall and processor time of both programs in turn, on a recorded head's left hemisphere, at the
  same thread counts. It prints the machine's load: a figure from a busy machine is a first estimate;
- `chain.py <head> [--volumes n] [--threads n] [--mode reproduce|fix]`: fMRIPrep's calls one after the other, 16 for each
  hemisphere, from a recorded head's surfaces and its functional series to values on fsLR; each program reads what it
  wrote itself, so a difference anywhere would reach the end. 2026-12-24: the adult's (20 volumes), the child's (60, with
  `fix`) and the multiband head's (20): 32 calls each, every file the same.

  `--by-value` judges it as a clean room's chain: the files that nothing reads after them, but for proven ties;
- `by_value.py <command> [--lines n] [--seed n]`: the proof of ties put to the test. It works a vertex's answer out from the
  specification alone, in double precision, and asks whether Workbench's own is among the answers it allows (@BYVALUE@);
- `shaken.py <share> <program> ...`: a stand-in for a clean room: another `wb_command` whose files' numbers are shaken by at most
  `share` of the largest one. As `LARMORX_WORKBENCH_BIN` (a one-line script that names it) it shows that the checker lets last bits
  pass and nothing more. 2026-12-24, the multiband head's chain: shaken by 1e-7, 0 of 32 calls wrong; by 1e-6, one (two voxels of the
  ribbon, moved by more than 1e-5 mm); by 1e-4, @SHAKEN4@;
- `versions.py <head>` and `versions_lines.py [suites]`: fMRIPrep's Workbench 2.0.1 against 2.2.1
  ([workbench-versions.md](../../../docs/findings/workbench-versions.md)).

```bash
scripts/orchestration/boxed.sh 12 python validation/investigations/workbench/lines.py workbench-metric-mask palettes
scripts/orchestration/boxed.sh 12 python validation/investigations/workbench/timing.py
scripts/orchestration/boxed.sh 12 python validation/investigations/workbench/chain.py adult --volumes 20
```

`LARMORX_WORKBENCH_ORACLE=gcc14` compares with the build of GCC 14.3 instead, by the arrays' values.
