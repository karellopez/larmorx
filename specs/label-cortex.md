# `label-cortex` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-28, a tcsh script). Written by the replica's author (track F, relay 4) as the spec writer, for the clean room, which works from this file, the specs of the programs it runs and black-box runs of the official script only. The shell's behaviours (names read again, `echo`, `-help` inside an argument, `tee`'s status) are `specs/seg2cc.md` section 2.

`label-cortex --s <subject> [--lh|--rh] [options]` makes `label/<h>.cortex.label`; recon-all runs it once per hemisphere, with `--fix-ga` in the v8 stream.

## 1. The command line

`FREESURFER_HOME` must be set (by default not: FS-2023, `specs/mergeseg.md` §2). No argument: the usage, status 1. The help test (the usage, `$Id$`, the help's text, status 1), the version test (`$Id$`, status 0).

Options: `--s <subject>`; `--lh`, `--rh` (both hemispheres without; both given: the last one alone counts); `--o <folder>`; `--fix-ga`, `--no-fix-ga`; `--hip-amyg`, `--no-hip-amyg`; `--thresh <x>` (0.01); `--sd <folder>`; `--gii` (`FS_GII` = `.gii`); `--force`, `--force-update`, `--no-force`; `--dontrun`, `-dontrun`,
`--no-run`, `-no-run`; `--log <file>`, `--nolog`, `--no-log`; `--tmp`, `--tmpdir <folder>` (no cleanup); `--cleanup`, `--nocleanup`; `--debug` (not reproduced). Printed, status 1: `ERROR: flag <flag> requires one argument`; `ERROR: Flag <flag> unrecognized.` and the arguments;
`ERROR: must spec subject`; `ERROR: cannot find <file>` for `mri/aseg.presurf.mgz`, `surf/<h>.white.preaparc<FS_GII>`, and with `--fix-ga` `mri/entowm.mgz`.

## 2. The run

1. With `--o`, when every label there is newer than its inputs and nothing forces: prints `Cortex label update not needed (use --force-update to rerun).`, ` To view results, run`, the viewer's command, an empty line; status 0. Without `--o` it always goes on (kept). `mri/entowm.mgz` is one of the inputs with `--fix-ga` alone. `--hip-amyg` does not count in this look (**FS-2514**: a label with the hippocampus and the amygdala that is missing is then not made, status 0; by default it is made, noted; `reproduce` as FreeSurfer). With `--o` the commands name the folder by its real, whole name, the viewer's command as it was given.
2. (In this order: the folders are made; then `FREESURFER` is asked for, with `FS_V8_XOPTS=0` too; then `FS_V8_XOPTS`, which counts as **0** when it is not set, unlike `rca-surfreg`'s 1; then the log.) Makes the log's folder (`<o>/log`, or `scripts/log`) and the temporary folder (`<o>/tmpdir`, or `label/tmpdir.label-cortex.<process>`). The log is `label-cortex.<lh|rh|lhrh>.Y<year>.M<month>.D<day>.H<hour>.M<minute>.log`. From here every line is printed and logged:
   `Log file for label-cortex` (logged only), the date, an empty line, `setenv SUBJECTS_DIR <folder>`, `cd <folder>`, the script and its arguments, `ls -l` of the script, an empty line, `build-stamp.txt`, `$Id$`, `uname -a`, `pid <process>` (logged only: `pbsjob <PBS_JOBID>`, `SLURM_JOB_ID <id>`).
3. For each hemisphere, each command printed, run with both streams logged, only when its output is missing or older than its inputs (in parentheses) or an update is forced; a failure prints `ERROR:` (not logged), status 1, and leaves the temporary folder:
   - `--hip-amyg`: `mri_label2label --label-cortex <white.preaparc> <aseg> 1 <h>.cortex+hipamyg.label` and the v8 options of `CortexLabelHA` (white.preaparc, aseg);
   - when `<h>.cortex.label` is missing or older than white.preaparc, aseg or entowm: `mri_label2label --label-cortex <white.preaparc> <aseg> 0 <label>`, the label the output, or with `--fix-ga` `<tmp>/<h>.cortex-no-ga.label`; without `--fix-ga` the hemisphere is done;
   - `mri_binarize --match <3201|4201> --i <entowm> --o <tmp>/gyrus-ambiens.<h>.mgz` (entowm);
   - `mri_vol2surf --regheader <subject> --hemi <h> --surf white.preaparc --mov <that> --projdist-max -1 0 .1 --o <tmp>/<h>.gyrus-ambiens.mgz` (entowm);
   - `mris_convert --to-scanner -n <white.preaparc> <tmp>/<h>.white.preaparc.nxyz.mgz` (white.preaparc);
   - `mri_binarize --frame 0 --i <normals> --mask <gyrus-ambiens> --o <tmp>/<h>.nx.mask.mgz --min +<thresh>` (right: `--max -<thresh>`), the same with `--frame 2`, `nz.mask.mgz` and `--max -<thresh>` (the normals);
   - `fscalc <nx> and <nz> -o <tmp>/<h>.gyrus-ambiens.lat.mask.mgz` (both masks);
   - `mri_cor2label --i <that> --l <tmp>/<h>.gyrus-ambiens.med.label --surf-path <white.preaparc> --id 1 --thresh 0.5` (that mask); when it fails also `If the error is: found no voxels matching id 1, try rerunning with -no-fix-ga`;
   - `mri_mergelabels -i <no-ga> -i <med> -o <h>.cortex.label` (both labels).
4. Printed and logged: an empty line and `To view results, run`, the viewer's command, two empty lines; the temporary folder removed; a line of one blank, `Started at <date> `, `Ended   at <date>`, `Label-Cortex-Run-Time-Sec <n>`, `-Min`, `-Hours` (two decimals), a line of one blank, `label-cortex Done`.
   When nothing was made (the sampling on the surface does not count) `INFO: label-cortex: no changes made` (in the log too, where the log has a name of the caller's), and a log with the default name is removed. Status 0.

## 3. The defects

- FS-1995: `FREESURFER` not set: `FREESURFER: Undefined variable.`, status 1, after the folders are made; larmorx takes `FREESURFER_HOME`.
- FS-1996: `FS_V8_XOPTS=1` and no `$FREESURFER/etc/global-expert-options.v8.txt`: `fsr-getxopts`' message becomes arguments of `mri_label2label`; larmorx prints it, status 1.
- FS-1274, FS-1277, FS-1278; those of the programs it runs.

## 4. Validation plan

The 36 recorded steps (the label equal to the byte); the golden cases (both streams' calls with every intermediate file kept, every option, what is made already, the failures).
