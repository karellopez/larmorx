# `fslregister` and `mni152reg` (FreeSurfer 8.2.0): behaviour spec

Status: complete (track G relay 10, 2026-12-24; `bbregister --init-fsl` and `--feat` start them). Written by the replica's author as
the spec writer: behaviour, conventions and messages, for the clean room (`larmorx-fs-cortex`), which works from this file, the specs
of the programs they run (`mri_convert.md`, `mri_info.md`, `mri_vol2vol.md`, `mri_mask.md`, `mri_segreg.md`, `lta_convert.md`,
`tkregister2_cmdl.md`, `freesurfer-classic-small.md`) and black-box runs of the official
scripts only.

Two scripts (tcsh). `fslregister` registers a volume of a subject to the subject's anatomy with FSL's FLIRT and gives the result in
FreeSurfer's coordinates; `mni152reg` runs it on FSL's MNI152 brain. FLIRT, BET, `fslswapdim` and `fslorient` are FSL's programs: a
clean room by default runs **larmorx's own FLIRT and BET, whatever is installed** (one answer on every machine; decided by the ninth chain, 2026-12-28, agreed by this text's author); with `reproduce` the programs the script starts, as found on the `PATH`. A volume of a positive determinant is turned over by larmorx itself (FreeSurfer's ends without the user's FSL: a program that is missing, no defect). `--betfunc` by default is FSL's `bet ... -F`,
which took the place of the old program of that name.

Conventions, as in `specs/bbregister.md`: a line "to the log" goes to standard output and to the log; a step is printed (its command
line, to the log) and run, its two streams to the log; a step that fails ends the script with status 1 (another where said) and leaves
the temporary folder.

## 1. `fslregister`: the command line

`fslregister --s <subject> --mov <volume> --reg <registration> [options]`. Without arguments the usage (run it), status 1. `--version`
anywhere in the arguments: `fslregister 8.2.0`, status 0; `--help` anywhere: the usage and the help, status 1 (FS-1274).

| option | effect (default) |
|---|---|
| `--s <s>`, `--mov <v>`, `--reg <r>` | the subject, the volume, the result: needed |
| `--fsvol <name>` | the reference in the subject's `mri` (`brainmask`); an extension FreeSurfer knows is taken off (`mgh mgz nii nii.gz img bhdr annot m3z gii`) |
| `--frame <n>`, `--mid-frame` | the frame (0) |
| `--dof <n>` (6), `--bins <n>` (256), `--cost <c>` (`corratio`), `--maxangle <a>` (90), `--verbose <n>` (0), `--niters <n>` (1) | FLIRT's |
| `--trans`, `--notrans`, `--no-trans` | a first run over translations alone (on) |
| `--no-new-schedule` | the full search without FreeSurfer's schedule file |
| `--initxfm`, `--noinitxfm`, `--initfslmat <m>` (turns the first off) | FLIRT's start: the scanner's coordinates (on), or a matrix of FSL's; a matrix that is not there: `ERROR: cannot find <m>`, status 1, at once |
| `--allow-swap`, `--noallow-swap`, `--no-allow-swap` | a volume of a positive determinant is turned over first (on) |
| `--betmov`, `--nobetmov`, `--betfvalue <f>` (0.1), `--betfunc`, `--betref` | BET on the volume (off; with `betfunc` instead), on the reference |
| `--out <v>`, `--template-out <v>`, `--lta <l>`, `--fslmat <m>` (`<r>.fsl.mat`) | the volume on the reference's grid; the frame taken; the result as an LTA; FLIRT's matrix |
| `--bbr <r>`, `--segreg <r>`, `--bbr-mask`, `--bbr-no-mask` | `mri_segreg` afterwards (§3) |
| `--tmp <dir>` (kept), `--nocleanup`, `--cleanup`, `--nolog`, `--no-log`, `--debug` | the run |

A value missing: `ERROR: flag <flag> requires one argument`, status 1. Unknown: `ERROR: Flag <flag> unrecognized.` and the arguments,
status 1. Then, in this order, status 1: `ERROR: must spec a subject id`; `ERROR: cannot find <SUBJECTS_DIR>/<s>`; `ERROR: must spec an
movput vol`; `ERROR: cannot find <v>`; `ERROR: must spec an output reg file`; `ERROR: cannot specify both --initxfm and --initfslmat`;
`ERROR: cannot find <schedule>` for the two schedule files (`$FREESURFER_HOME/bin/fsl.5.0.2.xyztrans.sch` with `--trans`,
`$FREESURFER_HOME/bin/flirt.newdefault.20080811.sch`; both FSL's; larmorx's default takes the user's FSL's `etc/flirtsch/xyztrans.sch` for the
first (without it the first run is left out, said on standard error) and FLIRT's own search for the second when FreeSurfer's are not there).

## 2. `fslregister`: the steps

Below, `<moving>` is `<tmp>/movvol.fslregister.nii`, `<ref>` is `<tmp>/refvol.fslregister.nii` (the copies FSL's programs work on) and `<reference>` the file in the subject's `mri`; `<m>0` is the name `<m>` with a `0` after it. The printed
command lines name FreeSurfer's own copies, `flirt.fsl` and `bet.fsl` (the reference's: `bet`; with `--betfunc`: `betfunc <moving> <moving>`), whatever program is started.

The temporary folder is `<folder of the volume>/tmp.fslregister.<process>`. The log is `<r>.fslregister.log` (an older one becomes
`.old`): an empty line, `Log file is <log>`, an empty line on standard output; `Logfile for fslregister` in the log alone; to the log the
date, the arguments, the version, the machine's name, `uname -a`, `nIters <n>`. `FSLOUTPUTTYPE=NIFTI` is in the environment of every step (`tkregister2_cmdl` tells it).

1. `--fsvol rawavg.cor` that is not there is made: `mri_vol2vol --mov rawavg.mgz --targ orig.mgz --o rawavg.cor.mgz --no-save-reg --regheader`,
   `mri_mask` with `brainmask.mgz`.
2. The reference: the first of `<name>.mgh mgz nii nii.gz bhdr img w` in `mri` (more than one: a warning on standard error); none: `ERROR: cannot find
   <SUBJECTS_DIR>/<s>/mri/<name>` (standard output alone). `mri_convert <reference> <tmp>/refvol.fslregister.nii`; `mri_convert <v> <tmp>/movvol.fslregister.nii --frame <n>`
   (or `--mid-frame`; this one's failure: status 2). Before each a line of 38 dashes and the folder.
3. `Mov determinant is <mri_info --det>` (asked of the volume as given, not of the copy, written to `<tmp>/det.dat`; its standard error passes, not logged). Above 0 and not `--no-allow-swap`: `Swapping dims for pos det`; `fslswapdim <moving> -x y z <moving>`,
   `fslorient -swaporient <moving>`, `tkregister2_cmdl --mov <v> --targ <moving> --regheader --reg <tmp>/swapreg.dat` (their command lines are not printed).
4. BET, each step after the date and the folder: `bet <moving> <moving> -f <f>` (`ERROR: bet mov`), `bet <ref> <ref> -f .1` (`ERROR: bet ref`). FS-2236.
5. A `<r>` that is there is renamed `<r>.<yymmddHHMM>`.
6. FLIRT's start: `tkregister2_cmdl --mov <moving> --reg <tmp>/reg0.<process>.dat --targ <name> --fstarg --regheader --fslregout <m>0 --s <s> --noedit` (the folder before it, no date; a failure: `ERROR: tkregister2_cmdl` on standard output alone). `<start>` below is `<m>0`, or `--initfslmat`'s
   matrix (this step then left out), or nothing (`--noinitxfm`).
7. `flirt.fsl -ref <ref> -in <moving> -bins <n> -cost <c> -dof <n> -searchrx -<a> <a> -searchry -<a> <a> -searchrz -<a> <a> -verbose <n>`, twice: with
   `-omat <tmp>/fslmat0.trans.mat -schedule <translations> -init <start>`, then with `-omat <m> -init <the first's> -schedule <search>` (and `-o
   <tmp>/outvol.fslregister.nii` for `--out`). `--niters`: `Iteration <k>` and the second again with a second `-init <m>`. Each after the date and the
   folder; `ERROR: flirt`. With `--no-trans` only the second run, from `<start>`; without a start a run has no `-init`; with `--no-new-schedule` the second has no `-schedule`.
8. `--out <v>`: `mri_convert <tmp>/outvol.fslregister.nii <v>`, after the date and the folder (`ERROR: mri_convert of output volume`). `tkregister2_cmdl --s <s> --mov <v, or the turned-over one> --targ <name> --fstarg --reg <r> --fslreg <m> --noedit`; turned over:
   `mri_matrix_multiply -im <tmp>/swapreg.dat -im <r> -om <r>`.
9. A left-right reversal: an empty line, `WARNING: possible left-right reversal` (to the log), an empty line (both empty ones on standard output alone). FS-2234 (`reproduce`): `bc` compares the subject's **name** with 0, `<name> < 0`, whatever the determinant: small letters are variables of value 0, a capital letter alone is the digit 10 to 35, among other digits a 9; `_` outside a variable's name: `(standard_in) 1: illegal character: _` before the syntax error; larmorx's default warns when the
   matrix's first number is below 0 for a volume of a negative determinant, or above 0 for one of a positive determinant.
10. `--bbr <b>`: `mri_segreg --reg <r> --mov <v> --out-reg <b> --cost <b>.segreg.cost`. FS-2235.
11. `--template-out`: `mri_convert <moving> <t>` (not printed; its lines on standard output, not in the log, its standard error passes). `--lta`: `lta_convert --inreg <r> --outlta <l> --src <v> --trg <reference>`.
12. `Cleaning up` and the folder removed, unless kept. To the log a blank, `Started at <date> `, `Ended   at <date>`, a blank, `fslregister Done`; on standard output
    a blank, `To check results, run:`, `tkregisterfv --mov <v> --reg <r> --surf orig` (`tkregisterfv --mov <v> --reg <r> `, a blank at its end, where the subject has no `surf/lh.orig`), a blank. `lta_convert`'s two streams (11) are both in the log.

## 3. `mni152reg`

`mni152reg --s <s> [--1 | --2] [--sym] [--o <r>] [--save-vol] [--debug]`. Without arguments the usage, status 1; an argument that holds `-help`: the usage, the version, the
help, status 1; one that holds `-version`: `mni152reg 8.2.0`, status 0 (FS-1274; one dash or two; the help before the version). The order of the checks: the subject, `SUBJECTS_DIR`, the subject's folder, `FSLDIR`, the brain. A value missing: `ERROR: flag <flag> requires one argument`; unknown: `ERROR: Flag <flag> unrecognized.` and the arguments; both status 1, as is a program that fails. Status 1: `ERROR: must spec subject`; `ERROR: cannot find <s>`; `ERROR: cannot find
$FSLDIR/data/standard/MNI152_T1_<1|2>mm_brain[_symmetric].nii.gz` (2 mm unless `--1`); tcsh's `FSLDIR: Undefined variable.`.

The result `<r>` is `mri/transforms/reg.mni152.<1|2>mm[.sym].dat` of the subject, with `.lta` in the place of `.dat` its LTA and `scripts/mni152reg.log` the log; with `--o <r>`
they are `<r>`, `<r>.lta`, `<r>.log`. The log starts anew: `Log file for mni152reg` (in the log alone), the date, an empty line, `setenv SUBJECTS_DIR ...`, `cd ...`, the call, an
empty line, `uname -a`. Then `fslregister --mov <brain> --s <s> --reg <r> --dof 12 --tmp <tmp> --cleanup --lta <lta>`, `<tmp>` `/scratch/mni152reg.<process>` where `/scratch` can be written
into, else `<s>/tmp/mni152reg.<process>`; `--save-vol`: `mri_vol2vol --mov <brain> --targ mri/orig.mgz --reg <lta> --inv --o mri/mni152[.sym].orig.mgz --no-save-reg`. Standard error does not
go to the log. The end: `Started at <date>`, `Ended at <date>`, `mni152reg done`.

## 4. The defects

FS-2234 (the reversal is looked for in the subject's name: `sub-01` always warns, `Bert` prints an error of `bc`'s), FS-2235 (`--bbr-no-mask` without effect; a failed `mri_segreg` goes
unnoticed: larmorx's default gives `--no-mask` on and ends with `ERROR: mri_segreg failed`, status 1), FS-2236 (without the user's FSL, `--betmov` goes on with the whole head and `--betref`
fails: the default takes the BET there is, larmorx's own included, else ends with the step's error); FS-1274, FS-1277, FS-1278 as in the other scripts. Each with its notice.

## 5. Validation plan

`validation/investigations/freesurfer-fslregister-probe/compare.py` (open): every option on a made subject with FreeSurfer's own copy of FLIRT on both sides, with and without the user's
FSL, a recorded head with fMRIPrep's BOLD reference, stored both ways round; `--mni152reg` for the other script. The candidate's registrations within FLIRT's own answer for the same inputs
are bit-identical where its conversions are.
