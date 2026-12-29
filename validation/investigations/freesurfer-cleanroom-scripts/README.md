# The commands of the longitudinal scripts (clean rooms of `crates/larmorx-fs-scripts`)

`make_upright`, `longmc`, `rca-base-init` and `rca-long-tp-init` start programs that take minutes. `commands.py` runs FreeSurfer's scripts and larmorx's on some 150 lines with stand-ins in the programs' place
(the open probe's, `../freesurfer-small-scripts-probe/`) and compares everything they leave: the status, both streams, the commands given, every file. It asks what the probe's own calls
do not: logs that cannot be written, folders in a file's place, variables that are no numbers, relative names, empty names, runs in capitals.

```bash
cargo build --release -p larmorx-fs-scripts --example scripts_program
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
scripts/orchestration/boxed.sh 4 python -P validation/investigations/freesurfer-cleanroom-scripts/commands.py            # all four, a few minutes
scripts/orchestration/boxed.sh 4 python -P validation/investigations/freesurfer-cleanroom-scripts/commands.py longmc     # one
```

The probe's own calls are asked of the same program:

```bash
P=validation/investigations/freesurfer-small-scripts-probe
python -P $P/compare.py --program longmc --candidate 'env LARMORX_UPSTREAM_DEFECTS={mode} target/release/examples/scripts_program longmc' --modes reproduce,fix
```

(Since 2026-12-29 larmorx's programs start in the folder that a script is in, as FreeSurfer's do: `rca-base-init` gives its stand-ins the same names too.)

## Times

`times.py`: some of the scripts as recon-all calls them, FreeSurfer's beside them. `page_times.py`: every call that the evidence pages' speed charts show, both programs in turns at 1, 4 and 8 threads, written to
`page_times.json` (with `--quiet` where nothing else runs on the machine, which the page then says).

```bash
LARMORX_WORKSPACE=<workspace> scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-cleanroom-scripts/page_times.py target/release/larmorx <scratch folder> --rounds 3 --quiet
```

## The order of a log's lines (2026-12-28)

A script collects both streams of its programs from one pipe. There a program's standard output comes in blocks, or when the program writes it out, and its standard error at once: the lines of the log stand in
another order than on a terminal. `order.py` gives FreeSurfer's program and larmorx's (as a step of a script) one pipe each and compares the lines in their order: the calls that the scripts make on a small made
head, or the chosen lines of a program's own suite.

```bash
scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-cleanroom-scripts/order.py                                # 23 programs, a minute
scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-cleanroom-scripts/order.py --suite freesurfer_cor2label   # one program's lines
```

What it showed: after a program has written its output out, what follows is held again (`mri_cor2label`: "Loading surf" comes after "SUCCESSFULLY"), as the C library does it; larmorx had passed it on line by
line from then on. Three programs write at the end of every line (`LINE_BY_LINE` in `crates/larmorx-fs-scripts/src/steps.rs`). What still differs: a seed from the clock, and calls where FreeSurfer reads memory.

`mris_register` is the one program left with the earlier rule (`OFTEN` there): FreeSurfer's writes its output out before every line of its loop that removes negative triangles, which the clean room does not do
yet. In the log of recon-all's `rca-surfreg` (ds000005, 2,204 lines) three groups of lines a hemisphere stand a few lines away from their place; with the flush in that loop and the rule of the others every
line would be in FreeSurfer's place. The suite compares those lines without their order.

One line has no fixed place in FreeSurfer's own logs: `fscalc` passes its steps' standard output on through `tee` and their standard error past it, so in `label-cortex --fix-ga`'s log the line
"Saving result to" of `mris_calc` stood in three places in eight runs of one call. The suites put it in one place (`one_order` in `freesurfer_fscalc.py`).

## Times (2026-12-28)

`times.py` runs `vertexvol`, `pctsurfcon`, `defect2seg`, `seg2cc` and `fslregister` as recon-all and `bbregister` call them on a copy of a recorded head, and with `--freesurfer-too` FreeSurfer's own beside;
for `fslregister` it tells how far the two registrations are apart (0.14 mm on average, 0.26 at most). On a machine that does nothing else:

```bash
scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-cleanroom-scripts/times.py --repeats 3 --freesurfer-too
```

FreeSurfer's scripts are text files: they are run, never opened, and never with an option of debugging. Open to clean-room implementers.
