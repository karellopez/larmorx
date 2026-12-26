# FreeSurfer 8.2.0's `label-cortex`, `pctsurfcon`, `vertexvol`, `mri_mergelabels`, `fsr-getxopts`, `rca-surfreg`: findings of the replicas (track F)

**Closed to FreeSurfer clean-room implementers** (it names the scripts' internals; the behaviour is in `specs/<script>.md`).

The scripts are tcsh (`scripts/`, 515, 394, 228, 171, 80 and 385 lines); the replicas are `crates-freesurfer/larmorx-freesurfer-cortex/src/scripts/`
on the shell model of `larmorx-freesurfer-volumes` (`script.rs`, `csh.rs`). Measured on Ubuntu 22.04 (tcsh 6.21, mawk 1.3.4, bc 1.07).

- **FS-1995**: tcsh reads every variable of a one-line `if` before it looks at the condition: `if($UseV8) set V8XoptsFile = $FREESURFER/...`
  ends the script when `FREESURFER` is not set, v8 or not. recon-all sets it.
- **FS-1835** (named by track A in recon-all): `echo "$optslist"` with the list `-n`: tcsh's `echo` takes a first word that is `-n` whole for its own option. `label-cortex` and `rca-surfreg` take their options from the script's output, so their replicas pass the words through the same `echo` (relay 6: before, they gave `-n` and backslash sequences as written with `reproduce` too; `rca_surfreg.py --extra`: `lone-option`, `backslash-option`).
- **FS-1996**: `` set xopts = `fsr-getxopts ...` `` keeps the error message, which is on standard output; the status is not read.
- **FS-1972**: `` set PWDCMD = `getpwdcmd` ``: the program is not in the 8.2.0 distribution; every v8 `label-cortex.log` holds the message.
- **FS-1973** to **FS-1975**: `tail -n +3 $inlabel >> $outlabel`, `echo "$nlabelsum + $nlabel" | bc -l`, `echo "$firstline" > $outlabel` before the
  `tail`s. `bc` takes a lower-case word for a variable, 0.
- `` `head -n 1 $inputlist[1]` ``: the command's text holds a `[`, so its answer is matched against the files (`a [ab].label` in a label's first
  line becomes the files' names; compared).
- **FS-1976**: `cd $subjdir/surf`, then `mris_convert --volume $subject` with the same `SUBJECTS_DIR`. **FS-1977**: `$outfile$FS_GII`, where
  `$outfile` already ends in `$FS_GII`.
- `label-cortex` without `--o`: `$outdir` is an empty list in `check_params`, the first check looks at `/lh.cortex.label` (rule C: kept: the steps
  look again at the right file, only the short message is missed).
- `fscalc` inside `label-cortex`: `mris_calc`'s standard error goes into the log directly, its standard output through `fscalc`'s own `tee`: their
  order changes from run to run in FreeSurfer on a volume of a few voxels (three orders seen). On a head it is always the order in which
  `mris_calc` writes them (its loops give `tee` the time): the port writes that one (since 2026-12-24; before, the standard error's line first).
- The order of the two streams of a compiled program in a log is the C library's: standard output waits in a 4,096-byte buffer until the program
  flushes it (`MatrixPrint` does, `fflush`, a message through `std::cerr`). The crate's programs now give their output so
  (`src/stdout.rs`, `Stdout::beside`): before, `mri_cor2label`'s `Scanning the volume` came before its matrix in the log.

- **FS-2136**: `if($?FS_V8_XOPTS == 0) setenv FS_V8_XOPTS 1` in `rca-surfreg` (`label-cortex` takes 0), then `$FREESURFER/etc/...` in a block that is read only
  when it runs: outside recon-all the script always ends there.
- **FS-2138**: `set cmd = ($cmd $sphere)` comes before `set cmd = ($cmd $xopts)`; `mris_register` stops reading options at its first name. FreeSurfer's own
  options file for v8 names no option for `mris_register`, so recon-all never meets it.
- `rca-surfreg`'s log: `mris_register`'s standard output and errors in one pipe; the port's program writes its output at its end, so the lines are the same in
  another order (told to its track); the spheres are the same.
- **FS-2023** (relay 84 of track C; every script of FreeSurfer's, these and `seg2cc`, `mergeseg`, `fscalc`, `mri_nu_correct.mni`, `defect2seg`, `bbregister`
  and recon-all's helpers): `source $FREESURFER_HOME/sources.csh` ends a script without the variable or the file, though on Linux the file holds one
  `if` for macOS. What the scripts then read there is `build-stamp.txt` (for their logs) and, a few, an atlas or the colour table. `Sh::home` is the one place:
  with `reproduce` the two ends, by default none; `Sh::installed` ends where a file is needed, `Sh::build_stamp` gives the version in the log.
  `mri_vol2vol`, `mri_surf2surf`, `mri_label2label` ask for the variable without reading it on most calls; `mris_convert --volume`, `mri_coreg --s`
  and `mri_label2vol --fill-ribbon` make FreeSurfer's whole environment record (which needs the colour table) for `SUBJECTS_DIR` alone. No notice: without an
  installation there is no result of FreeSurfer's to compare with. Tests: each script's own cases with and without the variable, the same status, lines and files.

Validation: `docs/validation/freesurfer-{label-cortex,pctsurfcon,vertexvol,mri-mergelabels,fsr-getxopts,rca-surfreg}.md`.
