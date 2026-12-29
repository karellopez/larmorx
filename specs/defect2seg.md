# `defect2seg` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.4-31). Written by the replica's author (track C, relay 68) as the
spec writer, for the clean room (`larmorx-fs-topology`, queue item C3.4-14). The shell's behaviours
(lines, logs, `tee`, pipelines' status, undefined variables, `pushd`, `date`, `uname -a`, `cat`,
`mkdir`, `rm`, the help test, names read again, the end lines) are `specs/seg2cc.md` §2; the
programs it runs are `specs/mri_label2label.md`, `specs/mri_label2vol.md` and
`specs/mris_defects_pointset.md`; **(observed)** marks measurements on the official script and
tcsh 6.21.00.

## 1. What it is for

`defect2seg --s <subject> --cortex` (recon-all's call, after the topology correction) turns the
defects of each hemisphere's uncorrected surface into a segmentation volume (`mri/surface.defects.mgz`:
each defect's voxels hold `offset + defect number`, 1000 + n on the left, 2000 + n on the right,
restricted to the cortex with `--cortex`) and a point set per hemisphere (`surf/?h.defects.pointset`:
each defect's centroid), so the defects can be examined. The explicit form names every file:
`defect2seg --o <seg> --t <template> [--lh <surf> <defect_labels> <pointset> <offset>] [--rh ...]`.

## 2. The command line

First `FREESURFER_HOME`: unset, `FREESURFER_HOME: Undefined variable.` (standard error, status 1);
`$FREESURFER_HOME/sources.csh` is read when it exists (on Linux it does nothing). By default larmorx asks
for neither (FS-2023, `specs/mergeseg.md` §2). `FS_GII` unset is
set to the empty word (for the programs too). No argument: the usage (§6), status 1. Then the help
test (`-help` anywhere: the usage, `defect2seg 8.2.0` and the help text, status 1; `-version`
anywhere: `defect2seg 8.2.0`, status 0; FS-1274).

Options, read in order (a value missing: `ERROR: flag <flag> requires one argument`, status 1):

| Option | Effect |
|---|---|
| `--o <seg>` | the output segmentation |
| `--t <template>` | the volume whose grid the segmentation takes |
| `--lh <surf> <defect_labels> <pointset> <offset>` | the left hemisphere (fewer than four words: `ERROR: flag --lh requires three arguments`, status 1; FS-1507) |
| `--rh <surf> <defect_labels> <pointset> <offset>` | the right hemisphere (the same) |
| `--s <subject>`, `--subject <subject>` | the subject (§2.1) |
| `--lh-only`, `--rh-only` | with `--s`, one hemisphere (the last given wins) |
| `--cortex`, `--no-cortex` | restrict the defects to the cortex (default no) |
| `--sd <dir>` | FS-1506 |
| `--log <file>` | the log, default `<the output's folder>/defect2seg.log`; `--nolog`, `--no-log`: `/dev/null` |
| `--tmp <dir>`, `--tmpdir <dir>` | the temporary folder, and no cleanup |
| `--nocleanup`, `--cleanup` | keep / remove the temporary folder (default remove) |
| `--debug` | the shell's trace of each command (not reproduced) |

Any other: `ERROR: Flag <flag> unrecognized.` and all the arguments (one line), status 1.

### 2.1 `--s`

After all options are read, with a subject: `SUBJECTS_DIR` unset: `SUBJECTS_DIR: Undefined
variable.` (status 1); `$SUBJECTS_DIR/<subject>` missing: `ERROR: cannot find <subject>`, status 1.
Then, with `<sd>` = `$SUBJECTS_DIR/<subject>`: the log `<sd>/scripts/defect2seg.log` (FS-1508), the
template `<sd>/mri/orig.mgz`, the output `<sd>/mri/surface.defects.mgz` (`lh.surface.defects.mgz`
with `--lh-only`, `rh.` with `--rh-only`); unless `--rh-only` the left hemisphere `<sd>/surf/lh.orig.nofix$FS_GII`,
`<sd>/surf/lh.defect_labels$FS_GII`, `<sd>/surf/lh.defects.pointset`, offset 1000; unless
`--lh-only` the right (`rh.`, 2000); with `--cortex` the segmentation `<sd>/mri/aseg.presurf.mgz`
and the labels `<sd>/label/lh.nofix.cortex.label`, `rh.`. These replace `--o`, `--t` and the
hemisphere they set (a `--rh` given with `--lh-only` stays and is run).

### 2.2 The checks

No hemisphere: `ERROR: must spec at least one surf`; no template: `ERROR: must spec template`; then
in this order the left surface and defect numbers, the right ones, the template and (with `--s
--cortex`) the segmentation: a missing one `ERROR: cannot find <name>` (all status 1). No output
(neither `--o` nor `--s`) (observed): `outputseg: Undefined variable.`, `mkdir: missing operand`,
`Try 'mkdir --help' for more information.`, `pushd: No other directory.` (standard error), status 1,
nothing made. `--cortex` without `--s`: FS-1503.

## 3. The run

1. The output's folder: GNU `dirname` of the output, `mkdir -p` it, its physical name (a part that
   is a file: mkdir's message, then `<dir>: Not a directory.` and the end, status 1).
2. The temporary folder: `--tmpdir`'s, else FreeSurfer's `fs_temp_dir --scratch --base <folder>`
   (a new folder `<folder>/tmp.XXXXXX`, six letters or digits); `mkdir -p` it. With `--cortex`
   without `--s` the labels are `<tmp>/lh.nofix.cortex.label` and `rh.` (FS-1503).
3. The log: unless `/dev/null`, `rm -f` it; `Log file for defect2seg` `>>` it (a log that cannot be
   opened: `<name>: <reason>.`, the end, status 1); through `tee -a`: the date, an empty line,
   `setenv SUBJECTS_DIR <SUBJECTS_DIR>` (unset: FS-1505), `cd <the physical current folder>`, `<the
   script's full name, $FREESURFER_HOME/bin/defect2seg> <the arguments>`, an empty line,
   `build-stamp.txt`'s text, `defect2seg 8.2.0`, `uname -a`, `pid <the script's process number>`;
   with `PBS_JOBID` set, `pbsjob <it>` appended to the log only.
4. Each hemisphere given, the left first, three steps; each: its command line (the words joined by
   blanks) through `tee`, then the program's standard output and standard error together (one
   pipe, §4) through `tee`; a step whose program or `tee` fails: `ERROR:` on standard output, status
   1 (the temporary folder kept):
   1. with `--cortex`: `mri_label2label --label-cortex <surf> <segmentation> 0 <label>` (without
      `--s` the segmentation word is missing: FS-1503);
   2. `mri_label2vol --defects <surf> <defect_labels> <src> <offset> <merge> <output> [<label>]`:
      the left hemisphere with the template and merge 0; the right with the template and 0 when
      there is no left one, else with the output and 1; the label only with `--cortex`;
   3. `mris_defects_pointset -s <surf> -d <defect_labels> -o <pointset>`, and `--label <label>`
      with `--cortex`.
5. `rm -rf` the temporary folder unless no cleanup; the end lines: `" "`, `Started at <date> `,
   `Ended   at <date>`, `Defect2seg-Run-Time-Sec <s>`, `Defect2seg-Run-Time-Min <m>` (FS-1504),
   `Defect2seg-Run-Time-Hours <h>`, `" "` (each through `tee`), then on standard output only
   `tkmeditfv <subject> brain.finalsurfs.mgz -defect` (two blanks without a subject), then
   `defect2seg Done` through `tee`; status 0. `<m>`: the seconds divided by 50, written with 20
   decimals truncated and rounded to two places (19 s: `0.38`; 61 s: `1.22`; 3,599 s: `71.98`);
   `<h>` as `specs/seg2cc.md` §2.

## 4. The programs' two streams in the pipe (observed)

A program's standard error goes into the pipe at once; its standard output goes through the C
library's buffer: passed on when 4,096 bytes have gathered, when the program flushes (`std::endl`,
`fflush`), at its end, and before each message the program writes through the C++ error stream
(lines starting `error: ` or `warning: `; FreeSurfer's library errors). So `mri_label2label`'s
`error: mri_label2label: could not open label file <label>` comes after the lines it printed before
(`Generating cortex label...`, the segments erased). A program that crashes loses what its buffer
held.

## 5. The defects (`reproduce`: FreeSurfer's)

- **FS-1503**: `--cortex` without `--s` (no option names the segmentation): the cortex step runs
  without it (its usage error, observed: `ERROR: when using --label-cortex, the usage is:` and
  `  --label-cortex surf aseg KeepHipAmyg01 outlabel <entowm.mgz>`), then `ERROR:`, status 1, after
  §3's steps 1 to 3. By default `ERROR: --cortex needs --s: no option names the segmentation the
  cortex label is made from`, status 1, before anything is made.
- **FS-1504**: the minutes are the seconds divided by 50. By default by 60 (19 s: `0.32`).
- **FS-1505**: without `--s`, `SUBJECTS_DIR` unset stops the script at the log's `setenv` line
  (`SUBJECTS_DIR: Undefined variable.`, status 1, after the folders and the log's first lines). By
  default the line `setenv SUBJECTS_DIR ` and the run.
- **FS-1506**: `--sd <dir>` (with its value): `setenv: Too many arguments.` on standard error and
  status 0, nothing done (observed). By
  default `SUBJECTS_DIR` is set to `<dir>` for the rest of the run.
- **FS-1507**: `--lh`, `--rh` with fewer than four words say `requires three arguments`. By default
  `requires four arguments`.
- **FS-1508**: `--s` ignores `--log` and `--nolog`. By default they are honoured.
- **FS-1274**, **FS-1277**, **FS-1278** (`specs/seg2cc.md`).
- The programs' own defects reach the script through their status: `mris_defects_pointset`'s
  FS-1400 (a point set it cannot write: FreeSurfer's status 0, so the script goes on; by default 1,
  so the script stops with `ERROR:`).

## 6. The usage

An empty line; `defect2seg`; `  --o outputseg`; `  --t template`; `  --lh lh_surf lh_defect_labels
lh_pointset lhoffset`; `  --rh rh_surf rh_defect_labels rh_pointset rhoffset`; `  --s subject`;
`     sets template to orig.mgz`; `     sets output to surface.defects.mgz`; `     sets lh.orig
lh.defect_labels lh.defects.pointset 1000`; `     sets rh.orig rh.defect_labels rh.defects.pointset
2000`; `  --lh-only, --rh-only`; `  --cortex : constrain to defects within cortex (also
--no-cortex)`; `    Note: does not renumber the defects`; `  These only apply to --s. Changes the
ouutput to ?h.surface.defects.mgz`; two empty lines. The help then prints `defect2seg 8.2.0` and:
an empty line; `Converts surface defect labels into a segmentation volume and`; `pointsets to make
it easier to examine and evaluate.`; an empty line; `The most simple way to run it is with --s. You
can then`; `view it in freeview with something like`; an empty line; `tkmeditfv $subject
brain.finalsurfs.mgz -defect`; an empty line; `This script is similar to defect-seg but does not
create annotations`; `or sample onto fsaverage.`; three empty lines.

## 7. Not reproduced

As `specs/seg2cc.md` §8 (`--debug`'s trace, names read again, other locales' `date` and `printf`:
the recordings' `es_ES` writes `0,40`).

## 8. Validation plan

- The open probe `validation/investigations/freesurfer-small-scripts-probe` (`calls/defect2seg.txt`: 24 calls with FreeSurfer's answers, the three programs by stand-ins: options, checks, the order of the steps, each failure, the log).
- The 12 recorded steps (`oracles/freesurfer-8.2.0/runs/*-{classic,v8}`, step `defect2seg`) through
  the replay tool: labels and point sets identical; `surface.defects.mgz`'s voxels identical (its
  colour table draws random colours, FreeSurfer's FS-04: two official runs differ); the log the
  same apart from dates, times, the process number and `uname -a`.
- Synthetic cases on two surfaces tessellated from 32^3 volumes with defect numbers by vertex, an
  integer segmentation for the cortex labels, a subject without a label folder: every option,
  check, message and failure above, `SUBJECTS_DIR`, `FREESURFER_HOME`, `FS_GII` and `PBS_JOBID`;
  with `FREESURFER_SEED=1234` the official script's outputs are deterministic and compared byte for
  byte (status, both streams and the log with the date, times, process number, temporary names,
  `uname -a` and the case's folder masked; every file written).
- Real heads seeded (`--s sub-01 --cortex` on the recordings' files) at 1 and 4 threads
  (`OMP_NUM_THREADS`): every output the same.
