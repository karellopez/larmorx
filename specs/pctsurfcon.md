# `pctsurfcon` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-33, a tcsh script). Written by the replica's author (track F, relay 4) as the spec writer, for the clean room, which works from this file, the specs of the programs it runs and black-box runs of the official script only. The shell's behaviours (names read again, `echo`, `-help` inside an argument, `tee`'s status) are `specs/seg2cc.md` section 2.

`pctsurfcon --s <subject> [options]` gives the contrast between white and grey matter, 100 (W - G) / (0.5 (W + G)), at each vertex, and its statistics by `aparc`'s structures; recon-all runs it once per hemisphere.

1. No argument: the usage, status 1. The version test first (status 0), then the help test (the usage and the help's text, without the version; status 1). `sources.csh` (`specs/mergeseg.md` §2).
2. Options: `--s <subject>` (its last component); `--fsvol <name>` (`rawavg`) or `--mov <volume>`; `--reg <file>` (also sets the subject: the word after `subject` in a transform, which the name's ending `.lta` decides, else the file's first line; several words there: `if: Expression Syntax.`, status 1); `--mov`'s and `--reg`'s files are looked for at once; `--b <name>` (`w-g.pct`); `--no-mask`; `--lh-only`, `--no-rh`, `--rh-only`, `--no-lh`;
   `--gm-proj-frac <x>` (0.3), `--gm-proj-abs <mm>`, `--wm-proj-abs <mm>` (1); `--mgh`, `--mgz`, `--nii.gz`; `--nearest`, `--trilin`, `--trilinear`; `--neg`, `--pos`; `--pial`; `--tmp`, `--tmpdir <folder>` (no cleanup), `--nocleanup`; `--nolog`; `--debug` (not reproduced).
   Printed, status 1: `ERROR: flag <flag> requires one argument`; `ERROR: cannot find <file>`; `ERROR: Flag <flag> unrecognized.` and the arguments; `ERROR: must spec a subject id`; `ERROR: cannot find <subject> in <folder>`; `ERROR: cannot --gm-proj-abs and --gm-proj-frac`.
3. The temporary folder `surf/tmp.pctsurfcon.<process>`. The log `scripts/pctsurfcon.log` (an earlier one renamed `.old`). The temporary folder is made before the log (it stays behind where the subject has no `scripts` folder: `<log>: No such file or directory.` on standard error, status 1; a subject without `surf` gets one). With neither hemisphere only the head's lines and `Cleaning up`, status 0. The log's line of the script has no arguments. Prints `Log file is <log>`; logged: `Logfile for pctsurfcon`; printed and logged: the date, `setenv SUBJECTS_DIR <folder>`, `cd <folder>`, the script, `pctsurfcon 8.2.0`, `uname -a`, `FREESURFER_HOME <folder>`.
4. For each hemisphere, each command printed and run (not logged); a failure ends the script, status 1, the temporary folder left:
   - `mri_vol2surf --mov <volume> --hemi <h> --noreshape --interp <interp> --projdist -<mm> --o <tmp>/<h>.wm.<ext>`, then `--regheader <subject>` or `--reg <file>`, `--cortex` without `--no-mask`, `--surf pial` with `--pial`;
   - the same with `--o <tmp>/<h>.gm.<ext>` before `--projfrac <x>` or `--projdist <mm>`;
   - `mri_concat <wm> <gm> --paired-diff-norm --mul <100|-100> --o surf/<h>.<name>.<ext>`;
   - `mri_segstats --in <that> --annot <subject> <h> aparc --sum stats/<h>.<name>.stats --snr`.
5. `Cleaning up` (printed and logged), the temporary folder removed. Status 0.

The defects: FS-1274, FS-1277, FS-1278, and those of the programs it runs.

Validation plan: the open probe `validation/investigations/freesurfer-small-scripts-probe` (36 calls with FreeSurfer's answers, `calls/pctsurfcon.txt`: every option and failure with stand-ins of the four programs, two calls on a made subject with their maps' values); the 36 recorded steps (the map equal to the byte, the statistics but the run's description); the golden cases (every option, a volume with a registration of either kind, the failures).
