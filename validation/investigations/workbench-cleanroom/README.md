# workbench-cleanroom: tools behind Workbench's clean room

What `crates/larmorx-workbench` was built with, beside the suites and tools of `validation/investigations/workbench/`:

- `composed.py`: writes the crate's tables of Unicode's composed characters and combining classes from Python's copy of
  the character data (`cli/composed.txt`, `cli/classes.txt`).

Judging by hand (`LARMORX_WORKBENCH_BIN` names the program):

```bash
export LARMORX_WORKBENCH_BIN="$PWD/target/release/larmorx --implementation clean-room workbench wb_command"
scripts/orchestration/boxed.sh 8 python validation/investigations/workbench/lines.py workbench-metric-mask --by-value
scripts/orchestration/boxed.sh 8 python validation/investigations/workbench/lines.py workbench-metric-mask --by-value --random 500 1
```
