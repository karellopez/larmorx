# FreeSurfer's completeness table: `freesurfer.py`

**Closed to FreeSurfer clean-room implementers**: the scripts read FreeSurfer's source for the names of options, values and
formats. The pages they write are open (names, lines, results): `docs/completeness/freesurfer.md` (a line a program: what is
missing of the replica and of the clean room) and `docs/completeness/freesurfer/<program>.md` (a row for every option, alias,
value and file format). Track G, relays 8 and 9.

| File | What it is |
|---|---|
| `freesurfer.py` | the driver: the rows, the calls asked for each, the judgement, the pages (`--write`), the open rows (`--list-open`) |
| `freesurfer_options.py` | the options read from each program's own parser (seven shapes: `strcasecmp(option, "--x")`, `stricmp(option, "x")` with a `switch` on the letter, `tcsh`'s `case`, `argparse`, `CommandLineInterface`, Python) |
| `freesurfer_helps.py` | the options each program's own help names (asked by `--help`, `-help`, `--usage`, `-u` and no word): one no row holds becomes a row: an option after all, or *help only* (the program does not know it) |
| `freesurfer_head.py` | the files of a recorded head that stand for a call's small ones (the column *on a whole head*) |
| `freesurfer_runs.py` | the evidence: a call of the oracle-output cache given to larmorx on the same inputs, compared with what FreeSurfer wrote (status, files, text) |
| `freesurfer_calls.py` | what is typed by hand: the programs' order, values where a kind of value does not say enough (`VALUES`), whole calls (`CALLS`), what cannot work in FreeSurfer (`DEAD`: said as a user sees it, with the defect's number, for the pages are open to the clean rooms), why a row is open (`OPEN`) |
| `freesurfer_inputs.py` | the inputs of those calls |
| `freesurfer_table.py` | the states and the pages |

## How a row is shown

A row counts only when FreeSurfer **accepted** a call with it (status 0) and larmorx gave the same status, files and text. The
calls asked, in this order, until one agrees:

1. the calls every probe, suite and random-testing run ever made of the official program (the oracle-output cache keeps their
   inputs and outputs: some 60,000), the plainest first; a call whose result FreeSurfer itself does not repeat is left aside;
2. the reports of the scripts' own probes (`--probed`: recon-all and its helpers, `seg2cc`, `mergeseg`, `fscalc`,
   `mri_nu_correct.mni`, `defect2seg`: their outputs hold the clock and process numbers and are never cached);
3. such a call with an alias in an option's place;
4. the calls written by hand;
5. the option put into a small call both programs agreed on, with a number or the value named in `VALUES`.

**On a whole head** (`--heads`): a row that is *same* is asked again on whole-size files, for a small volume shows the path and not the
sums: first the cache's own calls that read a volume of millions of voxels or a surface of a whole hemisphere, then up to three
of the row's small calls with a recorded head's files in the small ones' place (by their names, else by their kinds, types
and frames), both programs run (FreeSurfer's side through the cache, runner `completeness-head`). FreeSurfer gets 150 seconds a call
(`--head-seconds-now`); no new call for the programs of `LONG`, whose recorded steps are replayed anyway.

The clean room (`--larmorx-main`) is asked the same calls; up to nine until it takes one.

## How to run it

```bash
source scripts/orchestration/env.sh
(cd crates-freesurfer && cargo build --release -p larmorx-freesurfer-cli && cargo build --release --examples)
cargo build --release -p larmorx-cli                       # the clean rooms' column
export PYTHONPATH=$PWD/python:$PWD/validation/src:$PWD/validation/investigations/completeness
B=scripts/orchestration/boxed.sh; P=<a folder for the reports>
for s in flags calls; do $B 6 python -P validation/probes/fs-recon-all/variables.py $s --json $P/variables-$s.json; done
for s in helpers sbatch; do $B 6 python -P validation/probes/fs-recon-all/check.py $s --json $P/recon-$s.json; done
$B 6 python -P validation/probes/fs-scripts/check.py --json $P/scripts.json
$B 6 python -P validation/probes/fs-defect2seg/prog.py --compare crates-freesurfer/target/release/larmorx-freesurfer \
    --json $P/defect2seg.json
$B 12 python -P validation/investigations/completeness/freesurfer.py --probed $P --state <a folder> \
    --larmorx crates-freesurfer/target/release/larmorx-freesurfer --larmorx-main target/release/larmorx --heads --list-open --write
```

About half an hour with 3 jobs from nothing, and with `--heads` some hours the first time (FreeSurfer's side is cached then); `--state` keeps every answer by the two programs' SHA-256, so a second run takes a
minute or two. `--only a,b` looks at some programs (without `--write`: the pages hold every program).

## A program you add, a gap you close

- A program larmorx-freesurfer registers goes into `ORDER` (`freesurfer_calls.py`); `validation/tests/test_completeness_freesurfer.py`
  fails until it is there and has its line in the page. Its probe's calls are found by themselves once they went through the cache.
- `--only <program> --list-open` says what is open. A row *not shown* wants a value (`VALUES`) or a whole call (`CALLS`) that
  FreeSurfer accepts; if none can exist, `DEAD` with why.
- *differs* prints what differs. FreeSurfer's results that hold its memory or the clock: `MEMORY_LINES` (`freesurfer_runs.py`),
  with the defect's number.
- No diagnostic setting is ever given to an official program (its licence check would print the licence file): those options are
  rows of their own, *diagnostic*, never compared.

`completeness_table.py` and `completeness_probe.py` are ANTs' (track I's; `README.md`).
