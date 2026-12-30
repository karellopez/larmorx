# FreeSurfer's `recon-all` and its helpers: findings

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer 8.2.0's `scripts/recon-all` and
its helpers; `docs/porting-guide.md` §1). The behaviour is in `specs/recon-all.md`. Queue items 3.7-01 to 3.7-13
(track A, relays 81 to 83): the command line, the records, every step, the longitudinal stream's start (`-base`, `-long`) and `-restart`.

## How it was compared

- `recon-all -dontrun` prints every command without running it, in under a second on an empty subject (the
  versions of 70 programs included): the test of the steps to come. With `-dontrun` it still runs `mri_info`, `diff`,
  `which` and `UpdateNeeded`, writes its records and folders, and moves nothing.
- For the arguments, a copy of the script made at each run gets two lines after its checks that write all its
  variables (tcsh's `set`) and its environment into a file; the port gives its own at the same place
  (`validation/probes/fs-recon-all/variables.py`). About 280 variables a call, compared by name.
- Every official run has a `/tmp` of its own (`bwrap`): the script leaves files there.

- **Real runs in seconds** (relay 82): both sides run with the same stand-ins for the 80 programs of the steps
  (`tests/fs_recon/stand_in.rs`): each writes down its arguments, folder and thread counts, makes its program's files (a line that names
  the call) and ends with the status the case asks for. The official script finds them on its `PATH`, the port through a hook of its
  runner (`runner::with_stand_in`). So whole streams, a failure at every program, the Talairach check's retries, FreeSurfer 8's
  networks and random mixtures of flags, states and failures are compared as real runs, `fs_time`'s lines, the touch files and the
  file modes among them. A stand-in waits for a tick of the file system's clock (Linux: 4 ms): files made within one have the same time.
- **The recorded runs** (relay 82, `recorded.py`): the port runs recon-all from the T1-weighted image and every program is played from the
  recording: the call must be the recorded one and the whole folder what it was before it.

## The parser as a table

361 `case` blocks with 478 names; 330 of them only set variables, so they are a table made from the script by
`validation/probes/fs-recon-all/flags.py` (its `--check` compares the committed table with a new one), like the 265
settings before the arguments. 31 blocks have a function of their own.

## Defects (decided by rules A to D)

| ID | What FreeSurfer does | Why |
|---|---|---|
| FS-1805 | `fsr-checkxopts` refuses a file with two blank lines | it counts the first words of the lines, a blank line's empty word included, with and without repeats |
| FS-1806 | `fs-check-os` without `--check` ends with `setenv: Too many arguments.` | line 35: `setenv FS_CHECK_OS = 1` |
| FS-1807, FS-1808 | `mri_seg_diff` compares volumes of different sizes; status 0 when nothing was written | `MRIsegDiff` takes `old`'s voxel at `curr`'s place; `MRIwrite`'s status is not looked at |
| FS-1809 | `-grp <group>` always stops | line 7877: the name is read, not shifted |
| FS-1810 | `-washu_mprage` alone is refused | `IsMPRAGE` is 1 from the start (line 173) |
| FS-1811 | `-xopts-clean` is always refused | `XOptsUse` is 1 from the start and no flag sets it to 0; the script's texts for `XOptsUse == 0` can never be printed |
| FS-1812, FS-1813 | `-sd` comes too late for `global-expert-options.txt` | line 443 reads `$SUBJECTS_DIR` before the arguments |
| FS-1814 | stops without `FREESURFER` | line 439: `$FREESURFER/etc/...`, a variable only the set-up script sets |
| FS-1815 | `-onlyversions` stops, or works in `/tmp` | the version check gets no subject; `subjdir` is `/tmp` and every folder is made there |
| FS-1816 | `-csurfdir` | a `pushd` without its `popd`; `GCADIR`, `AvgCurvTifPath`, `GCSDIR` were set before |
| FS-1817 | `-watershed` last | line 6492 prints `$argv[1]` before it counts |
| FS-1818 | relative names | the steps change folder; only `-i`, `-T2`, `-FLAIR`, `-xmask`, `-expert`, `-emregmask`, `-notify`, `-waitfor` are made absolute |
| FS-1819 | `-superclean` of an empty `mri` | `set cmd = (rm -v .../mri/* ...)` matches nothing |
| FS-1820 | `-umask 99` ends with status 0 | tcsh's own error for the built-in `umask` ends the script with 0 |
| FS-1821 | `if: Expression Syntax.` on an unreadable input | lines 1262 and 1427: `mri_info`'s message, several words, stands where a number should |

| FS-1822 | `-samseg -force-update` always fails | line 1693: `set cmd = ($cmd force-update)`, without the dashes `samseg2recon` wants |
| FS-1824 | `fs-synthmorph-reg`'s expert options are read and dropped | lines 2033-2035: `$xopts` is not in the command |
| FS-1825 | `mri_vsinus_seg` gets another program's expert options | line 2241: `$xopts` stands in the command before its own are read |
| FS-1826 | `vols: Subscript out of range.` | line 2892: `$vols[1]` of a table that is not there; with `-dontrun` it never is on a new subject, so FreeSurfer 8's stream (the default) cannot be printed past this step |
| FS-1827 | a failed `mri_ca_label` is not noticed | line 3039 tests the status of the `touch` or `rm -f` after it |
| FS-1828 | `-long`: `mri_normalize` gets `mri_nu_correct.mni`'s expert options | lines 2127, 2184: `xopts` is set twice before it is used |
| FS-1829 | the error file names the wrong command | the skull registration is `cmd2`, the second image's commands `bbcmd`, `mapcmd`, `normcmd`, `maskcmd`; the error exit prints `cmd` |
| FS-1830 | `csvprint`: `IndexError` on a row one value short | `if(len(row)<i)` where `<=` was meant |
| FS-1831 | a failed `mri_log_likelihood` is not noticed | line 2509 tests the status of `rm -f ll_tmp` |
| FS-1832 | `StopMaskSCM update not needed` after the mask was made | line 3920: the `echo` stands after the `endif` it belongs before (and a stray `endif` follows) |
| FS-1833 | `-curvHK -parallel` may lose `lh.white.H` | lines 4110-4121: `rm -f` and `ln -s` of one name are two of the jobs that `reconbatchjobs` starts at once. Seen twice in our 167 comparisons: once `Cannot find lh.white.H` and the end, once the link gone without a word |
| FS-1834 | `if: Expression Syntax.` at `-surfreg` with an expert file | line 4220: `if($XOptsFile)` where `$#XOptsFile` was meant. So **`-all -expert <file>` can never finish in 8.2.0** (sMRIPrep gives `-expert` with `mris_inflate -n 50` for every T1w image with voxels under 1 mm: with 8.2.0 its `-autorecon-hemi` stops there; fMRIPrep 25.2.6 ships 7.3.2) |
| FS-1835 | an expert line that holds `-n` alone is lost | `fsr-getxopts` ends with `echo "$optslist"` |
| FS-1836 | `-wmparc`: `mri_segstats` gets `mri_surf2volseg-wmparc`'s expert options | line 5165: `$xopts` is still the volume's, and it is added after the command was printed |
| FS-1837 | `-sd` of `rca-long-tp-init`, `rca-base-init`, `longmc` ends them with status 0 | `setenv SUBJECTS_DIR = $argv[1]`: tcsh's `setenv` takes two words |
| FS-1838 | `-base-affine`, `-base-invol` (with `-base`) and `-conf2hires` (with `-long`) do nothing | these blocks moved from recon-all to scripts of their own in FreeSurfer 8; lines 1204-1210 and 1343-1350 do not pass the options on. `longmc -conf2hires` exists for the last one, so `conf2hires` works on a resampled `rawavg.mgz` |
| FS-1839 | `rca-long-tp-init` gets `rca-base-init`'s expert options | line 1207; and `-expert` is not given on, so `longmc`'s are never read |
| FS-2080 | `subjid: Undefined variable.` instead of the script's own message | `subjid` is never set before `$#subjid`, or before `-tp`'s comparison |
| FS-2081 | the order of a time point's runs in `longmc` | `find ... -iname "[0-9][0-9][0-9].mgz"` prints a folder's entries as the file system gives them (a commented `ls` above it was sorted) |
| FS-2082 | a failed `make_upright` ends with status 0 | nothing looks at `$status`, and the last command is an `echo` |
| FS-2083 | the base's missing `norm.mgz` | `mri_add_new_tp` tests `$newtpvol` twice |
| FS-2084 | `Division by 0.`; `001.MGZ` | `if($dname == ".")` with `/`, and `if($fname != $tmp)` for the name `/` itself; `-iname` finds what `fname2stem` does not know |
| FS-2085 | `mri/orig_nu.log` of `-long` holds only the times | line 2189: `if($RunIt) $fs_time $cmd >& orig_nu.log`: `time -o /dev/stdout` opens the file again and empties it, and its line lies over the program's; tcsh opens the file of a one-line `if` before it looks at the condition, so `-dontrun` empties it |
| FS-2200 | `longmc -conf2hires -no-force-update` leaves `rawavg.mgz` in the old place | `UpdateNeeded $rawvol $raw2confreg $srcvol`: `$tpNtobase_regfile` is not among the sources, as it is for `orig.mgz` a few lines above |
| FS-2201 | `mri_add_new_tp b/ three/`: names such as `three_to_b/.lta` | `$1` and `$2` as given; `longmc` and `rca-base-init` take `basename` ("remove trailing /") |
| FS-2202 | after a failed `mri_concatenate_lta` the next try is refused | `echo $newtpid >> base-tps` stands before the command |

FS-1274 (a subject whose name holds `-help` or `-version`: `sub-version2` makes recon-all print its build stamp and
end with status 0, nothing done), FS-1277 and FS-1278 are every script's; here they reach the subject's name.

## The steps so far

- Every step has the same parts, now functions of `engine.rs`: the title with its date (`title`), the folder (`folder`), whether it is
  needed (`needs_update`), the command with its expert options into the log and `recon-all.cmd` (`command`, `expert`), its run under
  `fs_time` with its output in the log as it comes and the error exit (`go`), the record in `touch/` (`touched`).
- With two or more `-i`, `recon-all -dontrun` can never pass its first step in FreeSurfer (FS-1821): a comparison of the longer calls with
  several inputs needs `mri/orig/00N.mgz` made before.
- A command stands behind `$fs_time` (nothing with `-notime`), behind nothing, or, once (line 1604, `rawavg2orig.lta`), behind a plain `fs_time`,
  which `-notime` does not turn off: `Timed` in `engine.rs`.
- `rawavg2orig.lta`, the links of `-no-emreg` and the `Restart:` block stand outside every step's condition: they run in every call.

- The steps on the volumes (`networks.rs`, `talairach.rs`, `intensity.rs`, `skull_strip.rs`, `aseg.rs`, `white_matter.rs`) are one function a
  block of the script, in its order (`steps.rs`). The script's `goto talairach` (a failed check starts the registration again) is a loop.
- **The Talairach check where decimals have a comma** (FS-1679, track G's): the system's `awk` turns the registration's quality into `0,00000`, `bc`
  cannot read that, the z-score is empty, and tcsh takes `( < -9)` for false: every registration passes the second half of the check. So it was in
  all twelve recorded classic runs (a Spanish session: `TalAviQA: 0,00000`, `z-score: `). The port reads the number with its point in both modes
  (`extract_talairach_avi_QA.awk`), so its check works in every language.
- The steps on the surfaces: `hemispheres.rs` (how a step runs for each hemisphere, and up to `-curvHK`), `placement.rs`, `registration.rs`,
  `surface_measures.rs` (no switch asks for these: every call brings the measures of the finished surfaces up to date), `statistics.rs`, `last_steps.rs`.
- FreeSurfer 8's options file has a line `T1PialSurf`; the script asks for `PlaceT1PialSurf`: that line never does anything. Its `--restore-255` comes by
  another way (`-fix-ento-wm`), its `--outvol mrisps.pial.mgz` not. Kept (rule C: only a volume for looking at is missing).
- With `-parallel` the first command files of `-balabels`' second half have the names of its first half's; harmless, they are read before.
- The end of `-qcache` prints `rm: No match.` when `mris_preproc` left nothing to remove. Kept.
- `UpdateNeeded` decides about the files' times in some 40 places; the other steps run whenever they are asked for.
- With `-dontrun` the script still writes every touch file, `nu.touch`'s date, `synthseg.tiv.dat`, `-multistrip`'s command files, the link of
  `-skip-nu-intensity-cor` and the copy of an edited `talairach.xfm`; the port does too.
- `reconbatchjobs` (bash: commands side by side, all at once, their output into the log at the end) is `Recon::batch`: threads of one process.
  `-multistrip` uses it, `-parallel`'s hemispheres will.
- **A program without a port** (the networks of FreeSurfer 8, `mri_gcut`, `mri_deface`, ...: `WANTED` in `steps.rs`) runs from the user's
  `PATH` when their own FreeSurfer is there, with a note; without it recon-all stops before it writes anything and names the programs.

## The log grows while a program runs (relay 83)

Every program now passes its standard output on when the C library would write it: a full buffer of 4,096 bytes, each `fflush`, before each message of the C++ error stream, and at its end (`cstdout.rs` in fs.core, track C's type of
relay 68; some thirty programs held theirs until they ended). So `recon-all.log` shows an hour's registration as it goes, and a failing program's lines stand in FreeSurfer's order (the eight cases of relay 82 that were "not reproduced" are
identical). A crash still loses what the buffer held (`reproduce`). On a terminal each line appears at once, as FreeSurfer's do. The scripts (`seg2cc`, `mri_nu_correct.mni`, `defect2seg`, `label-cortex`, `rca-surfreg`,
`bbregister`) log their programs' lines as they come too (`Sh::tee_merged`, `Sh::tee_program`).

## The longitudinal stream (relay 83)

- `rca-long-tp-init` and `rca-base-init` are recon-all's old blocks as scripts of their own (new in FreeSurfer 8), `longmc` the images' part; `crates-freesurfer/larmorx-freesurfer-recon/src/longitudinal/`. The log of both is `rca-base-init.log`, and
  `rca-long-tp-init`'s head names the other script (kept, rule C).
- Everything of the base is copied at every call of `recon-all -long`, whatever steps it asks for: the switches (`-noskullstrip`, ...) are not given on. Harmless: only what is older is copied. `-force-update` is not given on either; it
  would only map the control points again over a person's edits, so it stays so (rule C).
- `longmc` with several runs writes `<run>-to-base.lta` into the **time point's own** `mri/orig`, the same names for every base: two long runs of one time point from two bases at the same time can mix them up. Kept (rule C: FreeSurfer makes them
  anew at each run) and noted here; run them one after the other.
- The programs of this stream that had no port when it was written, `mri_concatenate_lta` (every base; a time point with several runs), `mri_diff` (bases of several time points, `-addtp`), `mri_map_cpdat` (control points) and
  `mri_fuse_segmentations` (`-long -calabel`), have one since relay 84 (`docs/findings/freesurfer-longitudinal.md`).
- `-restart`'s `printenv` and `set` print the environment and larmorx's own table of the script's variables; not compared.

## sMRIPrep's calls one after the other (relay 83)

`smriprep_calls.py` takes sMRIPrep's own interface (`smriprep.interfaces.freesurfer.ReconAll`, 0.20) and its workflow's nodes: before each call it looks at the subject's files and adds `-no<step>` for those that are there. On a subject FreeSurfer's script works on and on
larmorx's it asked for the same command every time: 31 scenarios (T1 alone, two of them, with a T2 or a FLAIR image, voxels under 1 mm, a wide field of view, both streams, everything again on the finished subject, and a failure at one of 20 programs
with a second run that goes on), 349 calls, every one the same in status, streams, files and modes.

- **sMRIPrep on images with voxels under 1 mm stops with FreeSurfer 8.2.0** at the first `-autorecon-hemi` (FS-1834): it gives `-hires -expert <file>` once, recon-all keeps the file, and every later call with `-surfreg` ends with `if: Expression
  Syntax.`. larmorx goes on by default.
- A trap for whoever writes such a loop: sMRIPrep takes a step's flag for given when its text stands anywhere in the command, in a folder's name too (`/data/x-fix/...` hides `-nofix`).

## The programs of other packages (relay 83, from track C's whole heads)

`talairach_avi` (a clean room, in the program `larmorx`) and `tkregister2_cmdl` (`larmorx-nc-tkregister2`, never linked with the others) run as processes of their own: the file their variable names (`LARMORX_BIN`, `LARMORX_NC_TKREGISTER2_BIN`),
else the one beside `larmorx-freesurfer`, else on the `PATH`, else FreeSurfer's own with a note. They get recon-all's mode (`--upstream-defects`); their notices go to standard error, not into the log. A run whose Talairach step
finds none stops before it writes anything.

## Kept as FreeSurfer does (rule C)

- A step without a command of its own keeps the last command in its touch file (`asegmerge.touch`: `tkregister2_cmdl`, the last of the
  version check's list, when only `-asegmerge` was asked for and nothing was to do).
- The Talairach check's retry with the atlas of young adults runs the same registration again when `-custom-tal-atlas` was given.

- `-brainstem-structures` prints its `ERROR` text and goes on.
- `-long` with one argument says `requires one argument`; `requires two argument` has no `s`.
- The printed list `fs-check-version` gives for `fs-allowed-versions.txt` names `REQUIRE_FS_MATCH`.
- Python's and mktemp's temporary files stay in `/tmp` when recon-all refuses a call; the port makes none.

## Where the port differs by design

- `scripts/recon-all.local-copy` holds one line (there is no script to copy); `fs-check-version`'s `ls -l` of itself is
  left out; `scripts/recon-all.env` lists the variables in the names' order, without those tcsh adds.
- A name with a blank works (FS-1277); FreeSurfer splits it and stops.
- A call that needs a program there is no way to run stops before it writes anything, and names it.

## Not reproduced, and not compared

- **File modes:** the script sets `umask 002` as it starts (or `-umask`'s), so its files are writable by the group. The port sets the same mask
  when recon-all is the whole process (the program `larmorx-freesurfer`; `recon_all::own_process`), and the comparisons look at every file's
  mode; inside another process (Python's, a test's) and on Windows the files get that process's mask.
- tcsh's trace (`-debug`, `-verbose`, `-echo`).
- Written from the script and never compared with it: `-mail` (no `mail` program here), `-waitfor`'s wait
  for a file that is not there yet, and the messages for a file `-superclean` cannot remove.

## A full disk (relay 80's open point)

FreeSurfer writes its volumes through a buffer of 4,096 bytes, the port without one, so on a full disk a
half-written file may end at another byte than FreeSurfer's (decided 2026-12-23: not reproduced).

## Relay 84: `-show-edits`, `SET_FS_CMD_TIMING`

- `-show-edits` runs `mri_compile_edits` (now ported) and adds its count: **FS-1823** (`docs/findings/freesurfer-longitudinal.md`): the
  script's `grep` finds nothing when one of the volumes is not there.
- `SET_FS_CMD_TIMING` (any value): `scripts/proc.status` and `scripts/cpuinfo`, copies of Linux's `/proc` files with the mode 664; `proc.status`
  describes the process that runs recon-all (tcsh in FreeSurfer, larmorx here). On a system without `/proc` FreeSurfer's `cp` and `chmod` print
  four errors and the script goes on; larmorx prints one line.
- The set `edits` of `validation/probes/fs-recon-all` (14 calls, `mri_compile_edits` itself on both sides): the same output, files and modes.

## Relay 89 (2026-12-30): names on Windows, the memory of a whole run, `-sbatch`

- **Names on Windows.** `dirname` and `basename` split a name at `/` alone, so `-i C:\folder\t1.mgz` was taken as a file of the folder recon-all
  starts in (`<folder>/C:\folder\t1.mgz`). `csh::dirname` and `csh::basename` follow Windows' rule there now (`\` separates folders, a drive's top
  folder keeps its separator, `\\server\share` is a folder), and so do the other places of the scripts and programs that looked for `/` alone. The test
  `names_as_windows_writes_them` gives every flag that takes a file, and every helper script's calls, the same names with `/`, with `\` and by the
  drive's share: 34 of 338 calls had another outcome before, none of 408 after (Windows 11, x64).
- **The memory of a whole run.** recon-all runs its programs in its own process. 19 places of the programs left their surfaces to the end of the process
  (`std::mem::forget`: FreeSurfer's `exit(0)` frees nothing, and a surface is a million small allocations), so every step of recon-all kept
  its own: 5.5 GiB after the last 29 programs of ds000005. `larmorx_freesurfer_core::leave` leaves them only where the process ends with its one program; every script's
  shell says that it goes on. The same 29 programs: 653 MiB at the highest (FreeSurfer's largest one of them 822), a little faster than before. A whole head (`-all`, 195 programs, 8 threads) reaches
  1,906 MiB, in `mri_ca_label`, where FreeSurfer's takes 2,079 (`validation/investigations/recon-all-memory/`).
- **`-sbatch`** compared with the script at last, with a small program in the queue's place that writes down what it is given (`check.py sbatch`, 20 calls:
  the account, the job's name, the partition given twice, `-openmp`, `-parallel`, no account, no queue, a queue that fails): `reproduce` identical. **FS-2300**: the job's
  log is named by `%Y.%m.%H.%M`, without the day; by default the day is in it. By default the job runs larmorx's own recon-all (`--wrap=<line>`:
  `sbatch` takes a script, which `larmorx-freesurfer` is not), where FreeSurfer's gives its script's name.
