# FreeSurfer's `defect2seg`: findings of the replica (track C, relay 68)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer 8.2.0's source,
`scripts/defect2seg`, and the replica's model of tcsh 6.21.00; `docs/freesurfer/README.md`).

The replica: `crates-freesurfer/larmorx-freesurfer-topology/src/defect2seg/` (queue item 3.4-31), on
the volumes crate's shell model (`crates-freesurfer/larmorx-freesurfer-volumes/src/script.rs`,
`docs/findings/freesurfer-seg2cc.md`). recon-all runs it once per stream, after
`mris_fix_topology`: `defect2seg --s <subject> --cortex` (in `<subject>/scripts`), which writes
`mri/surface.defects.mgz`, `surf/?h.defects.pointset`, `label/?h.nofix.cortex.label` and
`scripts/defect2seg.log`.

## 1. How it runs

- The script's steps per hemisphere, each `echo "$cmd" |& tee -a $LF`, `$cmd |& tee -a $LF`, `if
  ($status) goto error_exit` (`ERROR:`, exit 1, the temporary folder kept): with `--cortex`
  `mri_label2label --label-cortex <surf> $aseg 0 <label>`; `mri_label2vol --defects <surf>
  <defect_labels> <template or the left's output> <offset> <0 or 1> <out> $lhlabel` (the label only
  with `--cortex`); `mris_defects_pointset -s <surf> -d <defect_labels> -o <pointset> [--label
  <label>]`. The port runs the three programs in its own process (`Sh::run_merged_in`, the volumes
  crate's `script.rs`: this crate's `PROGRAMS` and the volumes crate's), their two streams in one
  pipe as the C library writes them.
- **The programs' two streams in the pipe.** FreeSurfer's programs write standard output through
  the C library's buffer (4,096 bytes into a pipe) and their C++ error messages (`fs::error`,
  `ErrorPrintf`, `ErrorExit`) through `std::cerr`, tied to `std::cout`, which flushes the C
  library's buffer first. `mri_label2label` and `mris_defects_pointset` held their whole standard
  output to the end (fs.volumes' `mri_mask::Cout`, kept for the bytes a crash loses), so their
  error lines came first in the pipe (found by the golden case `--s nolab --cortex`: the label
  folder missing). `src/cstdout.rs` passes the output on when the C library would write it (full
  buffers, flushes, before each C++ error message; a crash still loses the rest): FreeSurfer's
  order. The same holds for any program a script pipes: a program whose standard output is held to
  its end is listed in `script.rs`'s `HOLDS_STDOUT` (a notice when the order matters).
- **The unseeded colour table's line.** `mri_label2vol --defects` makes a colour table of random
  colours (`CTABalloc`, `randomNumber`; `FREESURFER_SEED` unset in recon-all: FS-04), which prints
  `<process name> supposed to be reproducible but seed not set` with the name from
  `/proc/self/comm`. The port's `mri_label2vol` left `Globals::comm` empty, so the line read `
  supposed to be ...` (found by the first replay); it now sets it (`comm_of("mri_label2vol")`, the
  volumes crate, track A's file, one line). Other programs whose reached paths draw unseeded random
  numbers should set it too (a follow-up for their owners).
- **tcsh's errors inside a line** (measured with tcsh 6.21.00, `validation/probes/fs-defect2seg/`):
  an error of a built-in command (`setenv` with three words, an undefined variable) ends the
  script after the rest of the same line has run, with that rest's status: `setenv SUBJECTS_DIR =
  $argv[1]; shift;` (the `--sd` branch) prints `setenv: Too many arguments.` and the script ends
  with `shift`'s status 0 (FS-1506). An error inside a command substitution (`` set outdir =
  `dirname $outputseg` `` without `--o` or `--s`) ends only the substitution: `outputseg:
  Undefined variable.`, the variable empty, then `mkdir -p` of no word (`mkdir: missing operand`,
  `Try 'mkdir --help' for more information.`), then `pushd` of no word (`pushd: No other
  directory.`, the end, status 1). Both modes print these lines (FreeSurfer's failure for a missing
  output; no defect: the script fails with status 1).
- The minutes line: `` `echo $tSecRun/50|bc -l` `` then `printf %5.2f` (FS-1504); the hours as the
  other scripts (`run_time_in(seconds, per)`, bc's 20 decimals truncated, printf's rounding of the
  long double). In the recordings' locale (`es_ES`) `printf` writes a decimal comma (`0,40`); the
  port writes the C locale's (as for seg2cc; the replay masks the numbers).
- `--s` sets the template, output, surfaces, defect numbers, point sets, offsets (1000, 2000), the
  segmentation and labels with `--cortex`, and the log, after the options are read: `--o`, `--t`,
  `--lh`, `--rh` (for the hemispheres it sets) are replaced, as its usage says (rule C: by design);
  `--log` and `--nolog` too (FS-1508, rule A). `--lh-only` and `--rh-only` only act with `--s`
  (the usage says so); with `--rh-only` a `--lh` given stays and is run.

## 2. The defects (rules A to D; `larmorx_core::defects`)

1. **FS-1503** (class c; rule B). `--cortex` without `--s`: no option names the segmentation, so
   the cortex step runs `mri_label2label --label-cortex <surf> 0 <label>` (the empty `$aseg`
   dropped), whose usage error (`ERROR: when using --label-cortex, the usage is: ...`) ends the
   script with `ERROR:` (status 1) after the output and temporary folders and the log's first
   lines are made (observed). Default: `ERROR: --cortex needs --s: no option names the
   segmentation the cortex label is made from`, status 1, before anything is made.
2. **FS-1504** (class f; rule A). `Defect2seg-Run-Time-Min` is the seconds divided by 50. Default:
   by 60.
3. **FS-1505** (class e; rule A). Without `--s`, `SUBJECTS_DIR` unset stops the script at its
   log's `setenv SUBJECTS_DIR` line (`SUBJECTS_DIR: Undefined variable.`, status 1) after the
   folders and the log's first lines are made; the explicit form never uses the subjects folder
   (mergeseg's FS-1341). Default: the line left empty, the run made.
4. **FS-1506** (class e; rule A). `--sd <dir>` always ends the script with `setenv: Too many
   arguments.` and status 0 (above), nothing done: a caller sees success and no outputs. Default:
   `SUBJECTS_DIR` set to `<dir>`.
5. **FS-1507** (class f; rule A). `--lh` and `--rh` with fewer than four words: `ERROR: flag <flag>
   requires three arguments`. Default: `four arguments`.
6. **FS-1508** (class e; rule A). `--s` replaces the log by `<subject>/scripts/defect2seg.log`
   after the options are read, so `--log` and `--nolog` are ignored. Default: honoured.
7. The shell's FS-1274 (`-help`, `-version` inside any argument), FS-1277 (names read again as
   shell words; not reproduced), FS-1278 (lines through tcsh's `echo`), as for seg2cc.
8. Through its programs: mris_defects_pointset's FS-1400 (an unwritten point set: FreeSurfer's
   status 0, so the script goes on and ends `defect2seg Done`; the default's status 1 ends it with
   `ERROR:`), and the programs' own defects.

## 3. Validation (relay 68)

- recon-all's 12 recorded steps (6 heads x 2 streams) replayed in both modes (`--n-threads 1`):
  24 of 24 reproduced; the labels and point sets identical (96 files), `surface.defects.mgz`'s
  voxels the same in all 24 (its colour table varies run to run, FS-04), the logs different only
  in `uname -a`'s kernel (updated since the recording).
- The golden cases (37: every option, message and failure; `FREESURFER_SEED=1234`) against the
  official script: 37 of 37 identical with `reproduce` (`cef96513...`), the default 28 identical
  and 9 different, each with its notice.
- Seeded real heads (`prog.py --real`): ds000005 classic, ds000228 v8, ds005454 classic at one
  thread, ds002422 v8 and ds004173 classic at four: every output byte for byte (the colour table
  included), both streams and the log the same, in both modes.
