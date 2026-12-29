# `recon-all`'s small scripts and `mri_seg_diff` (FreeSurfer 8.2.0): behaviour spec

Status: complete (track E, relay 54, 2026-12-25). Written by the spec writer: behaviour, conventions and messages, for the
clean room, which works from this file, the specs of the programs the scripts run and black-box runs of the official ones.
Every call named here, and some 480 in all, stands with FreeSurfer's answer in
`validation/investigations/freesurfer-small-scripts-probe/calls/` (open; its `compare.py` asks a candidate the same).

## 0. Where each program stands

| Program | Its text |
|---|---|
| `rca-base-init`, `rca-long-tp-init`, `longmc`, `mri_add_new_tp`, `make_upright`, `fname2stem` | here, sections 2 to 7 (what `recon-all` does with them: `specs/recon-all.md` §9a) |
| `UpdateNeeded`, `fsr-checkxopts`, `rca-config`, `rca-config2csh`, `fs-check-version`, `fs-check-os`, `csvprint` | here, sections 8 to 14 (`fsr-getxopts`: `specs/fsr-getxopts.md`; `getfullpath`, `fs_temp_file`: theirs) |
| `mri_seg_diff` | here, section 15 |
| `mri_concatenate_lta`, `mri_map_cpdat`, `mri_fuse_segmentations`, `mri_compile_edits`, `mri_diff` | `specs/freesurfer-longitudinal.md`, sections 1 to 5 |
| `talairach_afd`, `mri_matrix_multiply`, `fs_temp_dir`, `avi2talxfm`, `extract_talairach_avi_QA.awk` | `specs/freesurfer-classic-small.md`, sections 1 to 5 |
| `fslregister`, `mni152reg` | `specs/fslregister.md` (track G) |

## 1. What the scripts share

- The shell's behaviours (`echo`, `tee`, `date`, `uname -a`, `cd`, `mkdir -p`, `fs_time`, a variable that is not set, names read
  again) are `specs/seg2cc.md` §2. `UpdateNeeded` is section 8. `<date>` is `date`'s line. A line shown here with a blank at its
  end is said to have one.
- **A line goes through a row of `tee`s** (status, log, list of commands, own log, in this order; each only where the step names it), a message each for a text that cannot be written: `tee: <name>: ...` stands before what that `tee` passes on, so a later one's words come before an earlier one's; the last one's own go to standard error. One message for each line the script prints at once: a command with its
  empty lines is one; section 2's warning of other grids is six (the first line with the empty one before it, the last with the one after). The folder's line is `pwd`'s own: a backslash in it stays.
- **Help and version.** Of `rca-base-init`, `rca-long-tp-init`, `longmc`, `fs-check-version` and `fs-check-os`: no argument: the usage,
  status 1; `-help` (inside any argument, FS-1274; larmorx: only `-help`, `--help`): the usage, the version line, the help's text, status 1;
  then `-version` the same way: the version line, status 0. The version line is `<script> 8.2.0` for the first three, `$Id$` for the
  other two. The usage texts and the help are in the probe's tables (the calls `none` and `help`).
- **Options** are read in order; a later one wins. A value missing: `ERROR: flag <flag> requires one argument` (this text for `-long`'s two
  as well), status 1. A word that is no option: `ERROR: Flag <word> unrecognized.`, then all the arguments on a line, status 1. Both on
  standard output. A subject's name loses its folder and its last `/` where this text says `basename`: the program's own messages too, the name then empty: an empty value `basename: missing operand`; one that begins with a dash `basename: option requires an argument -- 's'` (`-s`), `basename: invalid option -- 'x'`; each with `Try 'basename --help' for more information.`
- Empty arguments are not shown in the head's line of the call.
- `-debug`, `--debug` turn on the shell's own trace of its lines (not reproduced; never run on FreeSurfer's).
- **`<script> -sd <folder>`** of the three longitudinal scripts ends with `setenv: Too many arguments.` on standard error and status 0, nothing done
  (FS-1837); larmorx takes the folder.
- `FREESURFER_HOME` not set: FS-2023. A name from the subjects folder or `-log` that is relative: FS-1279, FS-1280 (the scripts change folder).
- **The head** of a script's own log, printed too but for the first line: `Log file for <name>` (in the log alone), `<date>`, an empty line, `setenv
  SUBJECTS_DIR <folder>`, `cd <folder>`, the script's full name and its arguments, an empty line, `build-stamp.txt`'s line, the version line,
  `uname -a`, `pid <n>`; in the log alone `pbsjob <PBS_JOBID>` when that variable is set. `fs-check-version` adds after the call the `ls -l` line of
  the script itself (a candidate has none), and in the log alone `SLURM_JOB_ID <id>`.
- **A failed step** of `rca-base-init`, `rca-long-tp-init` and `longmc`: `ERROR:` on standard output alone, status 1; what was made stays.

## 2. `rca-base-init`

`rca-base-init -base <base> -tp <time point> [-tp ...] [options]`: a base, the average head of one person's time points.

Options: `-base`, `-s <base>` (`-base`: basename), `-base-affine <base>` (the same, with the affine step below), `-tp`, `-base-tp <time point>` (basename; as often as
there are time points), `-base-invol <file>` (`orig.mgz`: the volume averaged), `-nobase-init` (`-base-init`), `-noskullstrip` (`-skullstrip`), `-log <file>`, `-cf <file>`,
`-sf <file>`, `-nolog`, `-no-log`. A time point with the base's name: four lines, status 1 (the probe's `same-name`). No base, and `-tp` before `-base`: the shell's
`subjid: Undefined variable.`, status 1 (FS-2080; larmorx: any order; `ERROR: must spec subject`). No time point: `ERROR: must specify subjects for base subject using
-base-tp`, status 1. `-base ''`: `ERROR: must spec subject`; `-tp ''` counts for nothing.

Its files, all of the base `<b>` = `<SUBJECTS_DIR>/<base>`: the folders `touch`, `scripts`, `mri/transforms`, `surf`, `tmp` are made. Four texts:
**O**, its own log `scripts/rca-base-init.log` (an older one removed); **L**, `-log`'s file (added to; without it none); **C**, the list of commands, `-cf`'s or
`scripts/recon-all.cmd` (added to); **S**, the status, `-sf`'s or `scripts/recon-all-status.log` (added to). The head goes to O. Everything below is
also printed; "a command" is an empty line, a blank, the command, a blank, an empty line, into L, C and O, then its run under `fs_time`, both its streams into L and O.

1. Unless `-nobase-init`: a line of `#` and 44 dashes (L, C); `#@# Longitudinal Base Subject Creation <date>` (S, L, C, O); the base's folder (L, O), the folder from here on.
2. `base-tps` is written anew, a time point a line (a folder of that name: `rm: cannot remove 'base-tps': Is a directory`, `base-tps: Is a directory.`, status 1). For each but the first, and but one of the first one's name, the command `mri_diff --notallow-pix --notallow-geo <its mri/rawavg.mgz> <the first's>`. If one
   ended with another status than 0 (a file missing too), seven lines (an empty one, 79 asterisks, four of text, 79 asterisks) and an empty one (L, O: the probe's `diff-fails`), and a pause of 10 seconds; the
   script goes on.
3. **One time point** `<t>`: the commands `make_upright <t>/mri/norm.mgz <b>/mri/norm_template.mgz <b>/mri/transforms/<t>_to_<base>.lta` and `mri_convert -rt cubic -at <that lta>
   <t>/mri/<invol> <b>/mri/orig.mgz` (`-base-affine` changes nothing).
4. **Several**: `mri_robust_template --mov <each norm.mgz> --lta <each <t>_to_<base>.lta> --template <b>/mri/norm_template.mgz --average 1 --sat 4.685`, then `mri_robust_template --mov <each
   mri/<invol>> --average 1 --ixforms <each <t>_to_<base>.lta> --noit --template <b>/mri/orig.mgz`. With `-base-affine` the first one becomes three: the same with `--lta <each
   <t>_to_<base>_norm.lta> --template <b>/mri/norm1_template.mgz`; `--mov <each T1.mgz> --lta <each <t>_to_<base>_affine.lta> --average 1 --template <b>/mri/head_template.mgz --sat 4.685
   --ixforms <each ..._norm.lta> --affine`; `--mov <each norm.mgz> --lta <each <t>_to_<base>.lta> --average 1 --template <b>/mri/norm_template.mgz --sat 4.685 --ixforms <each ..._affine.lta>`.
5. The folder `mri/transforms` (printed, L); in it, for each time point, `mri_concatenate_lta -invert1 <t>_to_<base>.lta identity.nofile <base>_to_<t>.lta` (names without folders). Then
   `touch/base.touch` is touched.
6. Unless `-noskullstrip` (with `-nobase-init` too): `Preparing for skull stripping` (O); one time point: `mri_convert -at <its lta> -rt nearest <its mri/brainmask.mgz> <b>/mri/brainmask_template.mgz`; several:
   `mri_robust_template --mov <each brainmask.mgz> --average 0 --ixforms <the ltas> --noit --finalnearest --template <b>/mri/brainmask_template.mgz`.
7. A blank, `Started at <date> ` (a blank at its end), `Ended   at <date>`, `rca-base-init Done` (L, not O). Status 0.

A failed command (but `mri_diff`) ends the script; so does the first command after which `tee` could not open L (its message stands beside every line; the command itself has run).

## 3. `rca-long-tp-init`

`rca-long-tp-init -long <time point> <base> [options]`: a time point's new subject, begun from its base.

Options: `-long`, `-longitudinal <t> <base>` (both basename; the subject is `<t>.long.<base>`); `-long-samseg <base> <subject>` (the base basename, the subject as given); `-s`, `-subject`,
`-subjid`, `-sid <subject>` (basename) and `-sb <subject>` (as given), after `-long`; `-hemi <lh|rh>` (another: `ERROR: hemi = <x>, must be either lh or rh`, `ERROR:`, status 1); `-uselongbasectrlvol`;
`-conf2hires`; `-expert <file>` (`fsr-checkxopts` at once: its message, `ERROR:`, status 1; the last one counts); `--force-update`; `-dontrun`; `-cp-force`, `-no-cp-force` and `-cp-fp`,
`-no-cp-fp` (they set `FS_RCA_LONG_TP_INIT_CP_FORCE` and `FS_RCA_LONG_TP_INIT_CP_FP`, 0 when not set; a number that is not 0 is on, empty is off, a word ends the script: `if: Expression Syntax.`, status 1, for `..._CP_FP` before anything is written, for `..._CP_FORCE` at the first copy); `-log`, `-cf`, `-sf`, `-nolog`, `-no-log` as in section 2. No subject: FS-2080 (larmorx:
`ERROR: must spec -long`). `-s` without `-long` goes on with empty names and ends at `longmc`'s failure (kept).

The folders and the head as in section 2, for the subject `<s>`; the own log is named **`scripts/rca-base-init.log`** too, and its first line says `Log file for rca-base-init` (kept; the version line is its own). After
the head nothing more goes to it: everything below is printed and goes to **L**, and where said to **C**. S is never written. "Copy `<a>` to `<b>`" is done when `UpdateNeeded <b> <a>` says so
or `CP_FORCE` is not 0: the lines of a command (an empty one, ` cp <a> <b> `, an empty one; L, C), `cp` under `fs_time` (L); `cp -f -p` with `CP_FP`.

1. Not with `-long-samseg`: the base's `base-tps` copied to `scripts/long.base-tps` (without a line; one that is not there: `cp`'s message on standard error, and it goes on), the base's name into `scripts/long.base`, the time point's into
   `scripts/long.cross`. When the time point has a `tmp/control.dat`, unless `-uselongbasectrlvol`: if `UpdateNeeded tmp/control.dat <t>/tmp/control.dat <base>/mri/transforms/<t>_to_<base>.lta` or `--force-update`: a blank, `mri_map_cpdat
   -in <t's> -lta <the lta> -out <s>/tmp/control.dat`, a blank, and an empty line (L, C), then its run, without `fs_time`; else `Long control.dat update not needed`.
2. `longmc -long <t> <base> -s <subject>`, then `-conf2hires` when given, then the words for `longmc` of `-expert`'s file; the line (no empty lines round it, no blanks; L only), its run under `fs_time`; the command into `touch/longmc.touch`.
3. `<s>/mri` (the folder's line; the folder from here): copy the base's `mri/brainmask.mgz` to `./brainmask_<base>.mgz`. The folder's line again: copy its `mri/transforms/talairach.lta` to `transforms/talairach.lta`; when it was needed, the command into
   `touch/em_register.touch`. Copy its `mri/aseg.mgz` to `aseg_<base>.mgz`. (The end of what `-long-samseg` leaves out.)
4. For each hemisphere, the left one first: `<s>/scripts` (the folder's line; the folder from here); copy the base's `surf/<h>.white` to `surf/<h>.orig` and to `surf/<h>.orig_white`, its `surf/<h>.pial` to `surf/<h>.orig_pial` (full names).
5. For each hemisphere: the folder's line; copy the base's `surf/<h>.sphere` to `surf/<h>.sphere`, without the command's lines; when it was needed, the command into `touch/<h>.sphmorph.touch`.
6. Not with `-conf2hires`, for each hemisphere: the folder's line; when `surf/<h>.orig_pial` is still not there (only with `-dontrun`), the copy of `<h>.pial` once more.
7. The end as in section 2 (`rca-long-tp-init Done`). Status 0.

`-dontrun`: nothing is run and nothing copied, but the folders, the three files of `scripts/` and the touch files `em_register` and `<h>.sphmorph` are made, not `longmc.touch`. A base's file that is not there: `UpdateNeeded` says 1, `cp`
fails, the script ends. A log that cannot be written ends it at the first command (`ERROR:`; the shell opens the log all the same); a list of commands that cannot be written never does.
Step 1's line of `mri_map_cpdat` and the empty one after it are printed at once. `-expert <a folder>`: `grep`'s words twice, then `cat: <whole name>: Is a directory`.

## 4. `longmc`

`longmc -long <time point> <base> [options]`: a time point's `orig.mgz` and `rawavg.mgz` in its base's space.

Options: `-long`, `-longitudinal <t> <base>` (basename; the subject `<t>.long.<base>`); `-s`, `--s <subject>` (after `-long`, as given); `-conf2hires`, `--conf2hires` and the two with `no-`; `-force-update`, `--force-update` and the two with `no-` (first
`RCA_LONGMC_FORCE_UPDATE`, 1 when not set, read as section 3's two, at the first question); `--log <file>` (`<s>/scripts/longmc.log`), `--nolog`, `--no-log`; `--tmp`, `--tmpdir <folder>`, `--cleanup`, `--nocleanup` (used by nothing).

The checks, in this order, printed, status 1: no subject: `ERROR: must spec subject with -long`; `ERROR: cannot find <t>`, `... <base>` (the subjects' folders); no run: four lines (`ERROR: no CROSS run data found in <folder>. Make sure to` and three more: the
probe's `no-runs`), also added to `--log`'s file; with several runs, run by run, `ERROR: cannot find <run>.lta`, then `... <run>-iscale.txt`; `ERROR: cannot find <base>/mri/transforms/<t>_to_<base>.lta`. **The runs** are the files of `<t>/mri/orig` (and of folders inside it)
named by three digits and `.mgz`, capitals or not, in the order the file system lists them (FS-2081; larmorx: by name; `001.MGZ` beside other runs: `set: Variable name must contain alphanumeric characters.`, status 1: FS-2084). No runs and a `--log` that cannot be written: `tee`'s message four times. A folder where a file is copied to: `cp: cannot overwrite directory '<it>' with non-directory`, `ERROR:`.

The folders `mri/orig`, `mri/transforms`, `scripts` are made, the log anew with its head. "A command" is printed and logged between empty lines with a blank before and after, and run without `fs_time`. "Needed" is `UpdateNeeded`'s answer or an update forced;
when not, `Update not needed for <file>`, printed and logged.

1. **One run** `<r>`, with M the transform `<t>_to_<base>.lta`: `mri/orig.mgz` (needed: M, r): `mri_convert -at <M> -odt uchar -rt cubic <r> <s>/mri/orig.mgz`. `mri/rawavg.mgz` (M, r): the same without `-odt uchar`.
2. **One run, `-conf2hires`**: `orig.mgz` as before; `rawavg.mgz` keeps the time point's own voxels, only its header is moved. Needed: `<s>/mri/transforms/rawavgcross2conf.lta` and r (FS-2200: not M; larmorx: M too). `tkregister2_cmdl --noedit --mov <t>/mri/rawavg.mgz --targ
   <t>/mri/orig.mgz --regheader --reg <a new temporary .dat file, removed> --ltaout <s>/mri/transforms/rawavgcross2conf.lta`; `mri_concatenate_lta <that> <M> <s>/mri/transforms/rawavgcross2base.lta`; `mri_vol2vol --mov <t>/mri/rawavg.mgz --targ <base>/mri/orig.mgz --reg <that>
   --no-resample --o <s>/mri/rawavg.mgz`.
3. **Several**: for each run `cp <run>.lta <run>-iscale.txt <s>/mri` (a command, always), then `<run>-to-base.lta`, beside the run in the time point's own folder (needed: `<run>.lta`, M): `mri_concatenate_lta <run>.lta <M> <run>-to-base.lta`. Then both volumes (needed for `orig.mgz`: the runs, the
   transforms to the base; when not, the line is printed, not logged): `mri_robust_template --mov <runs> --ixforms <their -to-base.lta> --average 1 --noit --template <s>/mri/rawavg.mgz --iscalein <each <t>/mri/orig/<run>-iscale.txt>`, `mri_convert -odt uchar <s>/mri/rawavg.mgz <s>/mri/orig.mgz`.
   `-conf2hires` changes nothing here.
4. Printed and logged: a blank, `Started at <date> `, `Ended   at <date>`, `Longmc-Run-Time-Sec <n>`, `Longmc-Run-Time-Min <%5.2f>` (the seconds by 50: FS-1504), `Longmc-Run-Time-Hours <%5.2f>`, a blank, `longmc Done`. Status 0.

## 5. `mri_add_new_tp <base> <time point>`

A time point added to a base that is finished; recon-all runs it for `-long ... -addtp`. More arguments are not looked at; fewer than two: the usage (the probe's `none`), status 1.

1. Status 1, each between two empty lines unless said: `ERROR: environment variable FREESURFER_HOME not set` and a line of advice; the same for `SUBJECTS_DIR`; `ERROR: SUBJECTS_DIR <folder> does not exist.`. Then `INFO: SUBJECTS_DIR is <folder>`. `ERROR: cannot find <b>`; `ERROR: cannot find <t>` and two lines of advice. The base's
   `base-tps` that is not there: `cat`'s message and `BaseSubjsList: Subscript out of range.` on standard error, status 1. `INFO: Affine Base ` (a blank at its end) when the base has `mri/transforms/<its first time point>_to_<base>_affine.lta`. `ERROR: cannot find <t>/mri/norm.mgz` (the base's: FS-2083). `ERROR: <time point>
   already contained in base <base>`. A name that ends in `/`: FS-2201.
2. Each command is printed between an empty line before and one after, and run with its own two streams (one that crashes: `Segmentation fault`, without a blank at its end, as no pipe takes its output). `mri_robust_register --mov <t>/mri/norm.mgz --dst <b>/mri/norm.mgz --sat 4.685 --lta <b>/mri/transforms/<t>_to_<base>.lta`. An affine base: this one with `--lta ..._to_<base>_norm.lta`, then `... --mov <t>/mri/T1.mgz --dst
   <b>/mri/T1.mgz --sat 4.685 --lta ..._affine.lta --ixform ..._norm.lta --affine`, then the first volumes again with `--lta <t>_to_<base>.lta --ixform ..._affine.lta`. A failure: `ERROR: error running mri_robust_register`, `... --affine`, `... fine tune`, status 1.
3. Each old time point's `mri/norm.mgz` must be there (`ERROR: cannot find <it>`). `mri_robust_template --mov <the old ones' norm.mgz> <the new one's> --template <b>/mri/norm.with_<t>.mgz --ixforms <the old ones' ltas> <the new one> --noit`: `ERROR: error running mri_robust_template`.
4. `mri_diff --pix-only --ssd <b>/mri/norm.mgz <b>/mri/norm.with_<t>.mgz`: only the first word of its line with `sum of squared differences` is kept, in `<b>/mri/norm.with_<t>.ssd.txt`, and printed: `Sum of squared differences to previous norm.mgz: <x> ` (a blank at its end). Its status is not looked at (it is not 0 when the volumes differ);
   without that line `<x>` is empty.
5. The time point's name is added to `base-tps`. Then `mri_concatenate_lta -invert1 <t>_to_<base>.lta identity.nofile <base>_to_<t>.lta` (full names; not printed): `ERROR: error running mri_concatenate_lta`, status 1, the name staying in the list (FS-2202). `Base patched to include new TP <t>`, `You only need to rerun new TP long:`,
   `recon-all -long <t> <base> -all`, an empty line; status 0.

## 6. `make_upright <input> <output> <transform>`

A head turned upright: registered to its own left-right mirror, half of the way applied. Fewer than three arguments: the usage (the probe's `none`), status 1; more are not looked at.

The folder `<output's folder>/tmp.make_upright.<process>` is made (with its parents). `mri_convert --left-right-reverse-pix <input> <it>/tmp_reverse.mgz` runs without a line of its own. Then the line `mri_robust_register  --mov <input>  --dst <it>/tmp_reverse.mgz --satit  --lta <it>/tmp_reverse.lta  --halfmov <output>
 --halfmovlta <transform>` (two blanks before each option but `--satit`) and its run. The folder is removed; `make_upright done`, an empty line; status 0. A program that fails is not noticed (FS-2082; larmorx: its status, and the last line is not printed). The programs' streams are the script's.

## 7. `fname2stem <name>`

The name without its extension. One argument, else four lines of usage, status 1. The file need not exist. The first of `mgh mgz nii nii.gz img bhdr annot m3z gii` that the name's last part ends with, after a point, is taken off (once; a name that is nothing but the extension has none: `.mgz`); printed: the folder, `/`,
the rest; without a folder, or with `.` as the folder, the rest alone (`./f.mgz`: `f`; `./a/f.mgz`: `./a/f`; `a//f.mgz` and `a/f.mgz/`: `a/f`). Status 0. None: `ERROR: cannot determine stem`, status 1. FS-2084: a file in the root folder (`/f.mgz`), and the names `/` and `//` themselves: the shell's `Division by 0.`, status 1; `/f` without an extension gives the usual message (by default `/f.mgz` gives `/f`, `/` the usual message). An ending in capitals (`f.MGZ`) is none: the usual message, in both modes (what larmorx takes by default is `longmc`'s run `001.MGZ`: section 4). Names that the shell reads again (FS-1277): `fname2stem ''` and `-n.mgz` give `/.mgh` with the messages of `dirname` and `basename`, status 0; a name with a blank
`set: Variable name must contain alphanumeric characters.` Its line, and `make_upright`'s, are printed as they are (no `\t` read).

## 8. `UpdateNeeded <target> <source> [<source> ...]`

Prints `1` when the target must be made, else `0`. Fewer than two arguments: `UpdateNeeded TargetFile SourceFile <SourceFile2 ...> ` (a blank at its end), status 1. No target: `1`, status 0, whatever the sources are. Else the sources in their order: one that is not there: `1`, **status 1**, and the end; one newer than the target (the time of the
last change, as fine as the file system keeps it; the same time is not newer): `1`, status 0, and the end. None: `0`, status 0. Links are followed; a folder counts by its own time.

## 9. `fsr-checkxopts <file>`

Whether an expert-options file names a program twice. No argument: nothing, status 0; later ones are not looked at. Not there: `ERROR: cannot find <file>`, status 1. A line that holds `#` anywhere counts for nothing. The first words (between blanks and tabs) of the others are compared as text, capitals counting: one that comes twice:
`ERROR: multiple occurrences of a command in expert options file <file>`, status 1; else nothing, status 0. Two lines without a word are taken for one that comes twice (FS-1805). A folder: `grep: <file>: Is a directory` twice on standard error, status 0.

## 10. `rca-config <source> <updated> <unknown> [<argument> ...]`

recon-all's parameters: read from `<source>` (`$FREESURFER_HOME/etc/recon-config.yaml`), changed by the arguments that name them, written to `<updated>`; every other argument, a line each, to `<unknown>`. A Python 3.8 script (PyYAML 6.0.2, `argparse`). Fewer than two arguments: `USAGE: recon-config source-config updated-config
unknown-args-file args...`, status 1; two: Python's `IndexError: list index out of range`. **Python's own errors**: status 1, a traceback on standard error; larmorx prints its last line, the only one the probe compares.

**The source** is a list of parameters: `<name>:` and under it `value`, `flags` (one, or `[a, b]`), `descr`, and `action` (`enable`, `disable`) or `nargs`. Values are YAML 1.1's: numbers (`007` is 7, `0x1F`, `0b101`, `1_000`, `1:30` is 90, `.5`, `1.0e+3`; `1e3` is text, having neither point nor sign), `yes no on off true false` in three ways of writing, nothing, `~` and `null`
(none), dates, lists, text with or without quotes, a comment after ` #`. Checked parameter by parameter, printed, status 1: `error: config parameter "<name>": must specify valid flags`; `... unknown action "<x>"`; `... if nargs is 0, use action specifier instead`; `... missing default value`. A flag given twice: `argparse.ArgumentError: argument <flag>: conflicting option
string: <flag>`. An `action` goes before `nargs`.
`nargs` is a number (0 refused as above, below 0 none: `[]`), nothing (one word), `+`, `*`, `?` (one word or none: `None`) or `...` (every argument after it but `--`); another: `ValueError: invalid nargs value`. The order of the checks: flags, action, a count of 0, the value; then each flag by itself: one that is no text `TypeError: 'int' object is not subscriptable`; one without a dash `ValueError: dest supplied twice for positional argument`; the count; the flag
given twice. A parameter that is no map: `AttributeError: 'int' object has no attribute 'get'`; a file that is none: `... 'NoneType' object has no attribute 'items'`; a name that is no text: `TypeError: hasattr(): attribute name must be string`. Without FreeSurfer's folder: `error: freesurfer has not been properly sourced` on standard output, status 1 (FS-2023).

**The arguments.** An argument is a *flag* when it is one of the parameters' flags, whole and in its own letters (no abbreviation), or `<flag>=<value>`, cut at the first `=` (for a flag of one dash with an `action`: `-fast=ab`, `-a` being a flag too, is `-fast -a=b`, and `-fast=` is `IndexError: string index out of range`; where a flag is itself a negative number, negative numbers are flags). It is a *word* when it is empty, does not begin with `-`, is `-` alone, is a negative number (`-1`, `-1.5`, `-.5`; not `-1e3`), or holds a blank. `--` and everything after it are words. Anything else that begins
with `-` is unknown, and never a value. A flag without `=` takes the words right after it: none with an `action`; one; with `nargs` n exactly the first n; with `+` as many as there are, one at least; `--` is never taken. Words nobody takes are unknown arguments, `--` too, in their order. A flag that comes again wins.
On standard error, status 2: the usage, then `rca-config: error: argument <flag>: ` and `expected one argument`, `expected <n> arguments` (`argument` for 1), `expected at least one argument`; `<flag>=<value>` where n is not 1 gives the same (`+` takes it as its only value), and with an `action` `ignored explicit argument '<value>'` (Python's
quotes: `"it's"`). Then no file is written. The usage: `usage: rca-config`, each flag in the source's order as `[<flag>]`, `[<flag> <NAME>]`, n times the name, or `[<flag> <NAME> [<NAME> ...]]`, the name in capitals; in lines of at most W - 2 characters, the later ones 18 blanks in; W is `COLUMNS`, without it the width of the terminal standard output is, else 80; where W leaves no room, each flag stands on a line of its own, seven blanks in.

**The new values:** true for `enable`, false for `disable`, the word as text, a list for `nargs` (for 1 too). **`<updated>`:** `# auto-generated config file`; `# recon-all version: <x>` when `FS_RECON_VERSION` is set; then for each parameter an empty line, `<name>:` and, four blanks in, `value: <v>`, `flags: <f>`, `action: <a>` or else `nargs: <n>` when it has one, `descr: <d>`. Values as Python
prints them: `True`, `False`, `None`, `1000.0`, `1e-07`, a list as `[a, 1, 2.0, True]`, text as it is, **without quotes**, so that the next reader reads it by YAML's rules again (a value given as `yes` comes back true, `None` as text; kept). A parameter without `descr`: `KeyError: 'descr'`, the file ending there.

## 11. `rca-config2csh <file>`

The parameters as lines of the shell, for recon-all's `eval`: `set <name> = <value>`, one a parameter, in the file's order: text between `"` (between `'` when it holds a `"`), numbers as Python prints them, true `1`, false `0`, none `()`, a list `( a 1 True )` (its items as Python prints them, `(  )` when empty), a map as Python prints it (an item that is a list too: Python's `repr`). `value` missing: `error: config
parameter "<name>" is missing value`, status 1, after the lines before it. No argument: `IndexError: list index out of range`; a file that is not there: `FileNotFoundError: [Errno 2] No such file or directory: '<file>'` (Python's errors, section 10). A parameter that is a text or a list: without the word `value` in it the message of a missing value; with it `TypeError: string indices must be integers`, `list indices must be integers or slices, not str`; a number or nothing: `TypeError: argument of type 'int' is not iterable`.

## 12. `fs-check-version --o <answer> [--s <subject>]`

Whether this FreeSurfer may work on a subject: `1` or `0` into the answer file, status 0 for both.

Options: `--o`; `--s`; `--sd <folder>`; `--require-match`, `--no-require-match` (`REQUIRE_FS_MATCH` 1, 0); `--log <file>` (none; an old one is removed); `--test`, `--test-debug` (below). Status 1: `ERROR: must spec out file`; `ERROR: cannot find <subject>`. The answer file is removed first. The head (section 1), printed, and logged with `--log`; then `Current FS Version <this>`. The versions are
the text of `$FREESURFER_HOME/build-stamp.txt` (*this*) and of `<subject>/scripts/build-stamp.txt` (*the subject's*), which is made, and its folder, as a copy of the first when it is missing, whatever the answer. Printed, not logged: `Subject does not have a bstampfile, copying <this's file>` or `bstampfile exists <file>`, then `Subject FS Version: <the subject's>` (none of the three is logged).

The rule, with R = `REQUIRE_FS_MATCH` and F = `$SUBJECTS_DIR/fs-allowed-versions.txt` (versions between blanks); *allowed by a list* means that this version is in it, and the subject's too when a subject is given:

| R | F | The answer | What is said |
|---|---|---|---|
| not set | not there | 1 | `No constraints on version because REQ=UnSet and FsVerFile=NotThere` |
| `0` | any | 1 | `No constraints on version because REQ=0` |
| `1`; `2` | any; not there | 1 without a subject; else whether the two versions are the same | `No constraints on version because REQ=1 but Subject=UnSpec` (`REQ=2 and fsav=NotThere and Subject=UnSpec`); `Current FreeSurfer build stamp matches that in subject`; `ERROR: subject and FreeSurfer build stamps do not match and a match is required` |
| `2`, not set | there | whether F allows | first `FSAV <F's versions>` |
| anything else: a list between `:` | any | whether R allows | |

With a list, for each of its versions in order: `found a match with current FS version in REQUIRE_FS_MATCH`, `found a match with subject version in REQUIRE_FS_MATCH` (these words for F too); then, allowed, `found a match with both current and subject` (without a subject too); else `ERROR: could not find a match for current version in <REQUIRE_FS_MATCH|fsav>` and, for the subject's, with F
`ERROR: could not find a match for subject version in fsav`, with R two lines, `ss 1 <subject> 1 <its version>` (not logged) and `ERROR: ---could not find a match for <subject> subject version <its version> in REQUIRE_FS_MATCH`; then `  Options are:` and `   <version> <this>` for each. At the end `#@#% fs-check-version match = <answer>`, `fs-check-version Done`.
An empty R is a list without versions, an empty F too: nothing is allowed. The word `NotSet` as R is taken for a variable that is not set; without F `<date>`, `ERROR: fs-check-version should never get here` and seven lines (the probe's `rule-word-notset`), status 1, no answer file (kept).
(The rule beside FreeSurfer's answers: the 112 combinations of R, F and the subject, none differs.)

`--test` makes a subjects folder of its own in the temporary folder, calls the script for 4 subjects (none, new, the same version, another) x 9 settings of R and F, prints each call's text after three empty lines and `s = <subject> REQ = <n> ===================================`, stops with status 1 at a wrong answer (`TEST ERROR: ...`), removes its folder and prints `Found 0 errors`, status 0.

## 13. `fs-check-os`

`fs-check-os --check [--v] [--sd <folder>]`: status 0 when this system may be used, 1 when not; nothing is printed without `--v`. `--get`: prints this system's name at once (options after it are not read), status 0: `/etc/os-release`'s `PRETTY_NAME` without its quotes and round brackets, its blanks as `-` (`Rocky-Linux-9.6-Blue-Onyx`); a system without the file: `grep`'s message on standard error and an
empty name.

`--check` and `--no-check` set `FS_CHECK_OS` to 1 and 0, over the environment's. Neither, and the variable not set: `setenv: Too many arguments.` on standard error, status 1 (FS-1806; larmorx checks). `SUBJECTS_DIR` not set: `ERROR: SUBJETS_DIR not defined` (so spelt), status 1. In this order, with `--v`'s lines: the variable 0: `Exiting with 0 because FS_CHECK_OS is 0`; no `$SUBJECTS_DIR/fs-allowed-os.txt`:
`Exiting with 0 because <it> does not exist`; else `Current OS is <name>`, `Allowable OSs are:`, the file's text; one of its words (between blanks and new lines) is the name: `Exiting with 0 because found a match to <name>`; none (an empty file too): `Exiting with 1 because could not find a match to <name>`.

## 14. `csvprint --csv <file> --f <field> [<field> ...] [options]`

Columns of a table whose first row names them. A Python script run by the system's `python3` (its errors: section 10). No argument: the usage, status 0.

- `--csv <file>`; `--f`, `--field <fields>`; the rows wanted: `--rid`, `--RID <values>` (column `RID`), `--s <subjects>` (`RID` too, each read as a whole number: `0041` is `41`, `+7` is `7`; else `ValueError: invalid literal for int() with base 10: '<x>'`), `--v`, `--viscode` (`VISCODE`), `--l`, `--label` (`Label`); `--tsv`; `--debug` (prints `flag = <flag>` for the options after it: from the source only). A list ends
  at the next word of three characters or more that begins with `--`, may be empty before one, and adds to an earlier one. On standard output, status 1: `ERROR: flag <flag> requires 1 arguments` (nothing after it at all), `ERROR: flag <word> not recognized`, `ERROR: csv file needed`, `ERROR: field needed`.
- The columns are parted by commas; by tabs when the name ends in `.tsv` or, with another ending than `.csv`, with `--tsv`. Read as Python's `csv` module does: a value may stand between `"` (a doubled one inside is one; commas and new lines inside belong to it), blanks are kept, `\r\n` ends a line too. An empty file: nothing, status 0. A byte 0: `_csv.Error: line contains NUL`; a `"` that is never closed takes the rest. `--s`'s numbers are read at once, before a missing `--csv` is said.
- A column is the first with that name. One that is missing, the wanted rows' first (`RID`, `VISCODE`, `Label`): `ERROR: cannot find field <name> in <the names>`, a field between two empty lines; status 1; the names as Python's list, `['a', 'b']`.
- A row counts when its value is one of those wanted, in each of the columns asked for, compared as text. It is left out when a field asked for is empty or not there (a row one value too short, an empty line for the first column, a short row where a wanted column stands: `IndexError: list index out of range`, the rows before it printed: FS-1830; larmorx leaves it out). The wanted columns are looked at in the order `RID`, `VISCODE`, `Label`, each only where those before it agree; then the fields in the order asked for: an empty or missing one ends the row before the next is looked at. Else its fields in the order asked for, each followed by a blank, and a
  new line. Status 0.

## 15. `mri_seg_diff`

`mri_seg_diff --seg1 <a> --seg2 <b> --diff <d>`: what was changed from one segmentation to another; `--seg <a> --diff-in <d> --merged <m>`: such a difference put into a segmentation.

1. Version options first, wherever they stand (`specs/freesurfer-core.md` §13: `mri_seg_diff freesurfer 8.2.0`; alone: status 0, else the program goes on without them). No argument: the usage, status 1. Options in any case: `--seg1`, `--seg` (the same), `--seg2`, `--diff`, `--diff-in`, `--merged`, each with a name; `--diff-force`; `--checkopts`, `--nocheckopts`; `--debug` (`<words left> <word>` for each word after it: from the source only); `--help` (the usage and the help) and
   the program's own `--version` (`8.2.0`; only in other capitals, `--Version`, as §13's takes the small ones): at once, status 1. `ERROR: <flag> flag needs 1 argument`; `ERROR: Option <word> unknown`, and for one dash `       Did you really mean -<word> ?`: standard error, status 255.
2. Printed, status 1, the first that holds: `ERROR: need an input segmentation`; `ERROR: no diff file specified`; `ERROR: cannot specify --diff and --diff-in`; with `--diff`: `ERROR: --seg2 with --diff`, `ERROR: cannot spec --merged with --diff`; with `--diff-in`: `ERROR: must spec --merged with --diff-in`, `ERROR: cannot spec --seg2 with --diff-in`. `--checkopts`: status 0 here, nothing printed.
3. An empty line, `8.2.0`, then `cwd <folder>`, `cmdline <the call> ` (a blank at its end), `sysname  `, `hostname `, `machine  `, `user     `, `Seg1     `, `Seg2     `, `Diff     `, `InDiff   `, `Merged   ` each with its value (`(null)` when not given), `ForceDiff <0|1>`. `SUBJECTS_DIR` not set: `ERROR: SUBJECTS_DIR not defined in environment`, status 1 (nothing of it is used).
4. Values are taken from the first frame, as whole numbers (the fraction cut off, towards 0). A volume that does not read: the reader's message, status 1.
   - **Difference**: `<a>` read, `Computing difference between segmentations`, `<b>` read. The output is a volume of 32-bit whole numbers, one frame, with `<b>`'s size and header: 256 where the two are equal, else `<b>`'s value (a changed voxel whose new label is 256 cannot be told from an unchanged one: kept). Equal everywhere: `No difference found.`, status 0 and no file; with `--diff-force` ` ... but saving diff file
     anyway.` and the file. Else `A difference found, saving.`. The places in space are not compared (kept); other sizes: FS-1807 (larmorx: `ERROR: the two volumes have different sizes: <w> x <h> x <d> and ...`, status 1).
   - **Merge**: `Merging difference segmentation`, `<d>` read; `<a>`'s size and header, 32-bit whole numbers: `<a>`'s value where `<d>` is 256, else `<d>`'s.
   - A file that cannot be written: the writer's message, status 0 (FS-1808; larmorx 1).

## 16. The defects

Those named above, each with its notice and its `reproduce` switch (`larmorx.upstream_defects()`): FS-1274, FS-1277 to FS-1280 (every script's), FS-1504, FS-1805 to FS-1808, FS-1830, FS-1837, FS-2023, FS-2080 to FS-2084. New here, decided by rule A:

- **FS-2200**: `longmc -conf2hires` with `-no-force-update` (or `RCA_LONGMC_FORCE_UPDATE=0`) looks only at the time point's image and at a transform made before to decide whether `rawavg.mgz` is up to date: when the base's transform is newer, `orig.mgz` is made again and `rawavg.mgz` stays in the old place. larmorx: the base's transform counts for both.
- **FS-2201**: `mri_add_new_tp` keeps the last `/` of a name (a folder's name completed by the shell): `three_to_b/.lta`, `two/_to_b.lta`. The first registration's transform cannot be written, and a time point that is in the base already is not found there. larmorx: without the last `/`.
- **FS-2202**: `mri_add_new_tp` adds the time point's name to `base-tps` before its last step: when `mri_concatenate_lta` fails, the next try is refused (`already contained in base`). larmorx: the name last.

## 17. How to check a clean room

`validation/investigations/freesurfer-small-scripts-probe/compare.py --program <name> --candidate '<program> ... {mode} ... <name>'` (its README): every call of the tables, the status, both streams and every file. The scripts of sections 2 to 6 start large programs. Their calls run with stand-ins in front of FreeSurfer's programs on the
`PATH`, which write down their calls, make their output files and fail when told to: a candidate that starts its programs by name is compared in the same way; for one that does not, the tables' command lines, texts and files are the check, and the calls `real*`, FreeSurfer's own programs on small made heads (seconds), compare the volumes and the transforms.

How this text was checked: a model written from it alone (`freesurfer-small-scripts-spec-check`, closed) gives the official answers to every call of the tables that is not a usage, a help or a `real*` one, and to 300 drawn calls each of `csvprint`, `rca-config` and `fsr-checkxopts`; none differs. From the source only: the lines of `--debug`, `FREESURFER_HOME` missing.
