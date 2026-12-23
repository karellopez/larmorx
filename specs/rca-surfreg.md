# `rca-surfreg` (FreeSurfer 8.2.0): behaviour spec

Status: complete but `--josa` (queue item 3.5-31, a tcsh script). Written by the replica's author (track F, relay 5) as the spec writer, for the clean room, which works from this file, `specs/mris_register.md`,
`specs/label-cortex.md` (the same frame) and black-box runs of the official script only. The shell's behaviours are `specs/seg2cc.md` §2.

`rca-surfreg --s <subject> [options]` registers each hemisphere's sphere to fsaverage's folding pattern; recon-all runs it once for both.

1. `FS_V8_XOPTS` not set counts as 1, `FS_GII` as empty; `OMP_NUM_THREADS` and `FS_OMP_NUM_THREADS` become 1 whatever they were. No argument: the usage, status 1. The help test (the usage, `$Id$`, status 1), then the version test (`$Id$`, status 0).
2. Options: `--s`, `-s <subject>`; `--sd`, `-sd`, `--sdir <folder>` (`SUBJECTS_DIR`); `--threads`, `-threads <n>` (1; also the two variables); `--tif-path <folder>` (`$FREESURFER_HOME/average`), `--tif-name <name>`
   (`folding.atlas.acfb40.noaparc.i12.2016-08-02.tif`), each with one or two dashes; `--lh`, `--rh`; `--long <base>`; `--usenoneg`; `--josa`; `-expert <file>` (checked at once: a missing file or a program named twice prints its message, then `ERROR:`, status 1;
   the last one counts); `--dontrun`; `--force`, `--no-force`; `--log <file>`, `--nolog`, `--no-log`; `--debug` (not reproduced). `--o`, `--i`, `--tmp`, `--tmpdir` take a value and `--cleanup`, `--nocleanup` none: used by nothing.
   Printed, status 1: `ERROR: flag <flag> requires one argument`; `ERROR: Flag <flag> unrecognized.` and the arguments; `ERROR: must spec subject`; `ERROR: cannot find <subject>` (also for a base that is not there).
3. The options' files, in this order: with `FS_V8_XOPTS` not 0 `$FREESURFER/etc/global-expert-options.v8.txt` (FS-2136); `$SUBJECTS_DIR/global-expert-options.txt` when it exists; `-expert`'s.
4. The log `<subject>/scripts/rca-surfreg.Y<yyyy>.M<mm>.D<dd>.H<hh>.M<mm>.log` (an earlier one removed): `Log file for rca-surfreg`; printed and logged: the date, an empty line, `setenv SUBJECTS_DIR <folder>`, `cd <folder>`, the script's name and arguments, its `ls -l`
   line, an empty line, `build-stamp.txt`, `$Id$`, `uname -a`, `pid <n>`; logged only: `pbsjob <id>`, `SLURM_JOB_ID <id>` when set.
5. For each hemisphere, printed and logged: `#--------------------------------------------`, `#@# Surf Reg <h> <date>`. Nothing more when `surf/<h>.sphere.reg` is there and not older than `<h>.curv`, `<h>.sulc`, `<h>.smoothwm` and `<h>.sphere` (with `--long` the base's `surf/<h>.sphere.reg`), unless
   `--force`. Else the command, between two lines (an empty one, ` <command> `, an empty one):
   `mris_register -curv -threads <n> [-remove_negative 1] [-nosulc -norot] <sphere, or the base's registration> <the options' files' words for mris_register> <atlas folder>/<h>.<atlas name> <surf>/<h>.sphere.reg` (FS-2138, FS-2137), run (unless `--dontrun`) through `fs_time`, its two streams printed and
   logged; a failure: `ERROR:`, status 1. Then the folder stack printed (`<surf> <folder>`), ` ln -sf <h>.sphere.reg<FS_GII> <h>.fsaverage.sphere.reg<FS_GII> ` shown and logged the same way and done in `surf`, the stack printed again.
6. `--josa`: `josareg --s <subject> --threads <n> --no-post --links [--<h>] [--force] <the files' words for rca-josareg>` instead, shown the same way. The program is a neural network, not specified here.
7. Printed and logged: ` `, `Started at <date> `, `Ended   at <date>`, `Rca-Surfreg-Run-Time-Sec <n>`, `-Min <%5.2f>`, `-Hours <%5.2f>`, ` `, `rca-surfreg Done`. Status 0.

The defects: FS-2136 (`FREESURFER` not set), FS-2137 (the v8 options' file missing), FS-2138 (expert options after the sphere's name); FS-1274, FS-1277, FS-1278.

Validation plan: the 18 recorded steps (the registered spheres and the links); the golden cases (every option with `--dontrun`, the failures, a quick registration of a small sphere); the log's lines as a set where `mris_register`'s two streams meet.
