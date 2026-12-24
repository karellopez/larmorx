# workbench-cleanroom: tools behind Workbench's clean room

What `crates/larmorx-workbench` was built with, beside the suites and tools of `validation/investigations/workbench/`:

- `composed.py`: writes the crate's tables of Unicode's composed characters and combining classes from Python's copy of
  the character data (`cli/composed.txt`, `cli/classes.txt`);
- `texts.py`: 94 questions about XML, metadata and colour settings, a small file each, to the official program and to the
  clean room side by side (2026-12-24: no answer differs);
- `triangle.py`: the arithmetic of a triangle's nearest place, worked out from the official program's answers, against it
  (2026-12-24, one round: 21,000 points around ordinary triangles, at their corners and on their edges, the same bits
  everywhere; 9,000 in triangles down to a thousandth of a millimetre high too; of 6,000 in lower ones 9 differ, because
  another triangle's half-plane is nearer there, WB-25; a sphere asked at its own 2,306 vertices: always the first of
  the nearest triangles). How it was found: `-surface-resample` of a surface whose vertices are the unit vectors gives
  the three shares themselves; each step's variants (which corner a direction starts from, what is divided first) were
  tried until every bit agreed; thin triangles tell variants apart that ordinary ones do not;
- `real.py <commands>`: the recorded heads' lines of some commands, judged by value;
- `timing.py <folder> [calls]`: the clean room beside Workbench at the same thread counts, with the `larmorx` program alone.
  It prints the load: a figure from a busy machine is a first estimate.

Judging by hand (`LARMORX_WORKBENCH_BIN` names the program):

```bash
export LARMORX_WORKBENCH_BIN="$PWD/target/release/larmorx --implementation clean-room workbench wb_command"
scripts/orchestration/boxed.sh 8 python validation/investigations/workbench/lines.py workbench-metric-mask --by-value
scripts/orchestration/boxed.sh 8 python validation/investigations/workbench/lines.py workbench-metric-mask --by-value --random 500 1
```
