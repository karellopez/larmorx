# workbench: running `wb_command`'s comparison by hand

Tools on the suites `workbench-*` (`larmorx_validation.parity.workbench`), all with the official program of
`scripts/build_workbench_oracle.sh --fetch-official` and, but for the versions, `larmorx-gpl` built in release mode:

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
  `fix`) and the multiband head's (20): 32 calls each, every file the same. `--by-value` judges it as a clean room's
  chain: the files that nothing reads after them, but for proven ties;
- `by_value.py <command> [--lines n] [--seed n] [--head h]`: the proof of ties (`parity/workbench_ties.py`) put to the
  test. It works a vertex's answer out from the specification alone, in double precision, and asks whether Workbench's
  own is among the answers it allows. 2026-12-24, five commands: at 27,020 vertices and columns of 600 drawn lines and
  4,480 of real heads and series no other answer; 1,008 of them are ties (none on a real head), and where nothing is one
  Workbench's answer is at most 0.27 of the threshold away on drawn lines, 0.046 on real heads. It found WB-26.
  `--chosen [groups]` asks the suite's own lines: those with values, areas and places that are no numbers show that the
  specification says what Workbench gives there (2026-12-24, `-metric-dilate`);
- `bits.py nearest|ribbon`: two decisions that rest on single precision's last bits, written down from the specifications
  in `parity/workbench_single.py`: the nearest triangle with the shares of its corners (half-lines and half-planes of
  WB-11 and WB-25 included) and the points of a voxel inside a vertex's solid. 2026-12-24: 18,000 places in 60 drawn
  surfaces, 796 of them on triangles without an area, and 140,188 voxels in 150 drawn files: every share and every
  weight Workbench's;
- `double.py judge|units [--head h]`: the solids of `-ribbon-constrained` in double precision. `judge` puts their weights
  and values in the place of Workbench's, a stand-in for a clean room, and judges the files by value: 2026-12-24, 100
  drawn files with 346 vertices whose weights are others, 1,324 proven ties, no file refused. `units` measures how far
  from a triangle's plane or outline the points are that single precision sees on another side: at most 0.55 units of
  2^-24 of the numbers a coordinate is added up from, in 885 million pairs of a point and a triangle (13,461 of them),
  drawn and of two heads; the proof of ties allows 1 unit;
- `from_spec.py <command>`: two commands written down whole from their specifications: `-metric-resample
  ADAP_BARY_AREA` and `-create-signed-distance-volume`. 2026-12-24: 34 and 60 drawn lines, every number within 0.081 and
  0.043 of the threshold but for proven ties, the regions the same. It found what the specification of the distance had
  left out (which voxels offer their value, and to whom). With WB-40 corrected and, in 7 lines, also as Workbench leaves
  it: 92 more drawn lines, none wrong;
- `shaken.py <share> <program> ...`: a stand-in for a clean room: another `wb_command` whose files' numbers are shaken
  by at most `share` of the largest one. As `LARMORX_WORKBENCH_BIN` (a one-line script that names it) it shows that
  the checker lets last bits pass and nothing more. 2026-12-24, the multiband head's chain: shaken by 1e-7, 0 of 32
  calls wrong; by 1e-6, one (two voxels of the ribbon, moved by more than 1e-5 mm); by 1e-4, all six files that are
  judged. The clean rooms' suites (`workbench.suite_of(name, clean_room=True)`, smoke tier), shaken by 1e-7: every
  line whose numbers have a threshold passes; `-metric-mask` and `-enclosing`, which must be equal, fail wherever
  there is a value to shake (and two lines whose files the stand-in cannot shake rightly: a region stored with a
  scale, WB-04's bytes);
- `versions.py <head>` and `versions_lines.py [suites]`: fMRIPrep's Workbench 2.0.1 against 2.2.1
  ([workbench-versions.md](../../../docs/findings/workbench-versions.md)).

```bash
scripts/orchestration/boxed.sh 12 python validation/investigations/workbench/lines.py workbench-metric-mask palettes
scripts/orchestration/boxed.sh 12 python validation/investigations/workbench/timing.py
scripts/orchestration/boxed.sh 12 python validation/investigations/workbench/chain.py adult --volumes 20
```

`LARMORX_WORKBENCH_ORACLE=gcc14` compares with the build of GCC 14.3 instead, by the arrays' values.
