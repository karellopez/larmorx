# `mri_nu_correct.mni` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.2-23). Written by the replica's author (track A, relay 62) as the
spec writer, for the clean room (`larmorx-fs-volumes`, item C3.2-17). The shell's behaviours
(lines, logs, `tee`, a pipeline's status, undefined variables, `date`, `uname -a`, `cat`, `mkdir
-p`, `rm`, names read again, tcsh's `echo`) are `specs/seg2cc.md` §2; **(observed)** marks
measurements on the official script (`/bin/tcsh` 6.21.00, GNU coreutils 8.32, GNU bc 1.07.1,
Ubuntu 22.04, the C locale).

## 1. What it is for

`mri_nu_correct.mni --i <in> --o <out> [options]` corrects a volume's intensity non-uniformity
(bias field). recon-all calls it twice in the classic stream and once in the v8 stream (both with
`--ants-n4`):

- `--no-rescale --i orig.mgz --o orig_nu.mgz --ants-n4 --n 1 --proto-iters 1000 --distance 50`
  (classic);
- `--i orig.mgz --o nu.mgz --uchar transforms/talairach.xfm --n 2 --ants-n4` (both).

It runs `AntsN4BiasFieldCorrectionFs` (`specs/AntsN4BiasFieldCorrectionFs.md`), `mri_binarize`,
`mri_segstats`, `mris_calc`, `mri_convert`, `mri_make_uchar` (their specs), the system's `bc`,
and without `--ants-n4` MNI's N3 program `nu_correct` (a Perl program shipped beside FreeSurfer,
outside its own code; §5).

## 2. The command line

1. `FS_ANTS_N4_REPLACE_ZEROS` unset: it is set to `0` (for the programs run too). Its words are
   the replace-zeros flag (§4.3).
2. No argument: the help (§7), status 1.
3. The version test (FS-1344): FreeSurfer prints `mri_nu_correct.mni 8.2.0` and stops with status
   **1** when the shell's `echo` of all the arguments contains the text `--version` anywhere
   (a file name `sub--version.mgz` too); corrected: only an argument equal to `--version`.
4. `$FREESURFER_HOME/sources.csh` is sourced: `FREESURFER_HOME` unset: `FREESURFER_HOME: Undefined
   variable.`; the file missing: `<FREESURFER_HOME>/sources.csh: No such file or directory.` (both
   standard error, status 1). (On Linux the file does nothing.) By default larmorx asks for neither
   (FS-2023, `specs/mergeseg.md` §2).
5. The options, in order. A value missing: `ERROR: flag <flag> requires one argument` (standard
   output, status 1). Any other word: `ERROR: flag <flag> not recognized` (status 1). `-h`, `-u`,
   `-usage`, `--usage`, `-help`, `--help`: the help (§7), status 1, when reached (an earlier
   unknown flag stops first).

| Option | Effect (default) |
|---|---|
| `--i <vol>` | the input |
| `--o <vol>` | the output |
| `--mask <vol>` | a mask (§4.1) |
| `--mask-dilate <n>` | dilate the mask `<n>` times (`mri_binarize --dilate <n>`) |
| `--ants-n4`, `--no-ants-n4` | ANTs' N4 through `AntsN4BiasFieldCorrectionFs` (off) |
| `--ants-n3`, `--no-ants-n3` | ANTs' `N3BiasFieldCorrection` (off) |
| `--ants-no-char` | N4's output not converted to unsigned char (converted) |
| `--ants-n4-replace-zeros`, `--no-ants-n4-replace-zeros` | the replace-zeros flag 1 / 0 |
| `--ants4-threads-nondetermistic <n>` | N4 on `<n>` threads (§4.3) |
| `--n <n>` | N3's repetitions (1); printed, used only by MNI's N3 |
| `--proto-iters`, `--stop`, `--distance`, `--fwhm`, `--shrink`, `--lambda` `<v>` | MNI N3's `-iterations`, `-stop`, `-distance`, `-fwhm`, `-shrink`, `-lambda`; ignored with `--ants-n4` (kept, rule C) |
| `--uchar <xfm>` | the final unsigned-char step (§4.5); `<xfm>` checked at once: `ERROR: cannot find <xfm>`, status 1 |
| `--no-uchar`, `--nouchar` | no unsigned-char step |
| `--cm` | conform to the smallest voxel (`-cm` to MNI N3's conversions; no `--conform` at the end) |
| `--float` | float internally, and the rescale (on) |
| `--no-float` | not float: no `-odt float`, no `--conform`, no unsigned-char step |
| `--rescale`, `--no-rescale` | the mean rescale (on) |
| `--tmp <dir>`, `--tmpdir <dir>` | the temporary folder, and no cleanup |
| `--cleanup`, `--no-cleanup` | remove / keep the temporary folder (remove); the last of these and `--tmpdir` decides: `--tmpdir <dir> --cleanup` removes the folder given |
| `--log <file>` | the log (`<outdir>/mri_nu_correct.mni.log`) |
| `--debug` | the shell's trace of each command (not reproduced) |

6. Checks, in order (standard output, status 1): no `--i`: `ERROR: must specify an input volume`;
   it does not exist: `ERROR: input volume <in> does not exist`; no `--o`: `ERROR: must specify an
   output volume`; both N3 and N4: `ERROR: cannot do both ANTS N3 and N4`; `--ants-n3` and no
   `N3BiasFieldCorrection` on the `PATH` (FreeSurfer does not ship it): `ERROR: cannot find
   N3BiasFieldCorrection in path`; `--ants-n4` and no `AntsN4BiasFieldCorrectionFs` on the `PATH`:
   `ERROR: cannot find AntsN4BiasFieldCorrectionFs in path` (an implementation that holds the
   program finds it). Then `which bc` prints the first `<folder>/bc` of the `PATH` that is an
   executable file, or `bc: Command not found.` (standard output); without one FreeSurfer stops:
   `ERROR: OS is missing bc (binary calculator) utility`, status 1 (FS-1343: corrected, the script
   goes on, since the ratio of §4.4 needs no `bc`).

## 3. Set-up

1. `<outdir>`: GNU `dirname <out>`; `mkdir -p <outdir>` (its messages; the script goes on).
2. The log `<log>`: `--log`'s, else `<outdir>/mri_nu_correct.mni.log`. If it exists (`/dev/null`
   does; a folder of that name too), `mv <log> <log>.bak` (GNU mv: into `<log>.bak` when that is a folder; `/dev/null`: `mv:
   cannot move '/dev/null' to '/dev/null.bak': Permission denied` on standard error, observed).
3. Through `tee -a <log>` (standard output and the log): the physical current folder (`pwd`); the
   script's full name as `which` finds it (`$FREESURFER_HOME/bin/mri_nu_correct.mni`); the
   arguments (the shell's `echo`); `nIters <n>`; `mri_nu_correct.mni 8.2.0`; `uname -a`; `date`.
4. The temporary folder `<tmp>`: `--tmpdir`'s, else `<outdir>/tmp.mri_nu_correct.mni.<the shell's
   process number>`; `mkdir -p`; `tmpdir is <tmp>` through `tee`.

A step "through the pipe" below is `echo <command> |& tee -a <log>; <command> |& tee -a <log>`:
the command line, then the program's standard output and standard error together, in the order
the C library writes them into one pipe: standard error at once; standard output through a
buffer of 4,096 bytes, written when full, when the program flushes it, at its end, and before
each line the C++ programs write through `std::cerr` (lines starting `error: ` or `warning: `).
A step "on standard output" is `echo <command> | tee -a <log>; <command> | tee -a <log>`: only
its standard output in the log; its standard error on the script's. A step fails when the
pipeline's status is not 0 (the last command that failed: the program, or `tee`). A program that
a signal ends: the shell's line `Segmentation fault ` (`Abort `, `Floating exception `, `Bus
error `, `Killed `; a blank at the end) on standard error (observed).

## 4. With `--ants-n4` (recon-all's path)

1. **Mask** (`--mask <m>`): the physical current folder through `tee`; through the pipe
   `mri_binarize --i <m> --min 1 --o <tmp>/mask.mgz [--dilate <n>]`; failed: `ERROR: binarizing
   mask vol` through `tee`, status 1. N4 then gets `<tmp>/mask.mgz`: with `-x`, an option it does not know, so that the
   script ends there with status 1 (`error: unexpected argument '-x'`; FS-2233: by default `-m`, N4's own option).
2. `cd <the physical current folder>` through `tee`.
3. Through `tee`, then run through the pipe: `AntsN4BiasFieldCorrectionFs -i <in> -o <tmp>/nu0.mgz
   [-x <tmp>/mask.mgz] [--dtype uchar] [--replace-zeros 0 1 1] [--threads-nondetermistic <n>]`:
   `--dtype uchar` unless `--ants-no-char`; `--replace-zeros 0 1 1` when the replace-zeros flag's
   words read as a number other than 0 (no word: 0; one word: tcsh's number rules,
   `specs/mergeseg.md` §2: `if: Expression Syntax.` or `if: Badly formed number.` on standard
   error ends the script, status 1, before the line of step 2; **several words** meet a `set` before anything else is done, the help and the version included: the first is the value and each other one must begin as a variable's name does, else `set: Variable name must begin with
   a letter.` on standard error, status 1, nothing else; `1 b` counts as 1); `--threads-nondetermistic` only with `--ants4-threads-nondetermistic` (FreeSurfer's
   N4 is otherwise one thread; its result changes with the thread count, the N4 spec's FS-1332).
   Failed: status 1 (no message).
4. **Rescale** (unless `--no-rescale`), each step on standard output, failed: status 1:
   `mri_binarize --i <tmp>/nu0.mgz --min -1 --o <tmp>/ones.mgz`; `mri_segstats --id 1 --seg
   <tmp>/ones.mgz --i <in> --sum <tmp>/sum.junk --avgwf <tmp>/input.mean.dat`; the same with `--i
   <tmp>/nu0.mgz` and `<tmp>/output.mean.dat`. The two files' words (`mri_segstats` writes each
   frame's mean as `%11.5f ` and a new line; a file that cannot be read: `cat`'s message, no word)
   form the ratio `<in words>/<out words>` as GNU bc 1.07.1 with `-l` prints it (observed):
   - one word on each side, each a number `[-]digits[.digits]` or a name of lower-case letters
     (`nan`, `inf`: a variable, value 0), with an optional leading `-`: the quotient with 20
     decimals, cut toward zero; printed without the integer part when it is 0 (`.95193612258350999206`,
     `-.5...`), `0` when the result is 0, `1.50205015575164325309` otherwise; lines longer than
     `BC_LINE_LENGTH - 1` characters (default 70; 0: never; a value below 3: 70; C's `atoi`) are
     broken after `BC_LINE_LENGTH - 2` characters with `\` and a new line;
   - a divisor of value 0 (`0.00000`, `nan`, ...): nothing on standard output; `Runtime error
     (func=(main), adr=<n>): Divide by zero` on standard error, `<n>` one more than the size of the
     two operands in bc's program: a number without its integer part's leading zeros takes its
     length plus 2 (1 when it is then `0` or `1`), a name 2, a leading `-` one more
     (`0.00000/0.00000`: 17; `3/nan`: 6);
   - other word counts (several frames): nothing on standard output; `(standard_in) <l>: syntax
     error` on standard error: once when the dividend has no word (line 1), once when the divisor
     has none (line 2 after a dividend of one word, else line 1), else once per side holding
     several words (line 1).
   bc's output words (at blanks and new lines) are the ratio. Then on standard output `mris_calc
   -o <tmp>/nu0.mgz <tmp>/nu0.mgz mul <ratio words>` (no word: `mris_calc`'s own failure; FreeSurfer
   8.2.0's crashes with a segmentation fault, `specs/mris_calc.md`'s FS-1122).
5. `<tmp>/nu0.mgz` missing: `ERROR: file <tmp>/nu0.mgz does not exist!` through `tee`, status 1.
6. Through the pipe `mri_convert <tmp>/nu0.mgz <out> --like <in>`, with `--conform` when float, no
   `--cm` and no `--uchar` (the classic call: a 256^3 conformation); failed: status 1.
7. With float and `--uchar <xfm>`: through the pipe `mri_make_uchar <out> <xfm> <out>`; failed:
   status 1.
8. Cleanup (unless `--no-cleanup` or `--tmpdir` was the last word on it): `rm -r <tmp>`. (In the pipe a message of a program's standard error comes after what it had written on standard output: `mri_convert: can't determine type of output volume` as well as the lines with `error: `. `mri_convert`'s report of a grid without directions prints `valid   : <number>`, memory in one run of some forty.)
9. Through `tee`: ` ` twice, `date`, `mri_nu_correct.mni done`; status 0.

`--ants-n3` passes the checks only where ANTs' `N3BiasFieldCorrection` is on the `PATH`; it then
runs `N3BiasFieldCorrection 3 <in> <tmp>/nu0.mgz` (no mask) in step 3, and §4.4-9 follow.

## 5. Without `--ants-n4` (MNI's N3)

1. `nu_correct -version | tee -a <log>`.
2. With a mask (§4.1 first) and not N3/N4: through the pipe `mri_convert [-cm] <tmp>/mask.mgz
   <tmp>/mask.mnc [-odt float]`; failed: `ERROR: converting mask vol to minc` through `tee`, status 1.
3. The physical current folder through `tee`; through the pipe `mri_convert [-cm] <in>
   <tmp>/nu0.mnc [-odt float]` (`-odt float` when float); failed: `ERROR: converting to minc`
   through `tee`, status 1.
4. For `i` from 1 while `i <= <n>` (tcsh's numbers; `<n>` not a number: `while: Expression
   Syntax.` or `while: Badly formed number.` on standard error, status 1): through `tee` ` `, a line
   of 56 `-`, `Iteration <i> <date>`; through the pipe `nu_correct -clobber <tmp>/nu<i-1>.mnc
   <tmp>/nu<i>.mnc -tmpdir <tmp>/<i-1>/ [-iterations ..] [-stop ..] [-distance ..] [-fwhm ..]
   [-shrink ..] [-mask <tmp>/mask.mnc] [-lambda ..]`; failed: `ERROR: nu_correct` through `tee`,
   status 1; else `rm -f` the previous `.mnc` and `.imp`, ` ` through `tee`.
5. With a mask and cleanup: `rm -f <tmp>/mask.mnc <tmp>/mask.imp <tmp>/mask.mgz`; ` ` twice
   through `tee`. The corrected volume is `<tmp>/nu<n>.mnc` (`<n>` as written: `--n 00` names
   `nu00.mnc`, which does not exist), then §4.4-9.

Where `nu_correct` is not installed (larmorx holds no N3 yet), step 1 prints `nu_correct: Command
not found.` on standard error and step 4's first command prints it through the pipe: `ERROR:
nu_correct`, status 1; with `--n 0` (or below) the MINC conversion goes on through §4.4-9
(observed).

## 6. Threads

The script runs its programs with the run's thread count where FreeSurfer's run threads
(`mri_binarize`, `mri_segstats`, `mri_convert`'s steps); FreeSurfer's N4 runs on one thread
unless `--ants4-threads-nondetermistic`. One answer for any thread count is required (the N4
spec's FS-1332: FreeSurfer's own N4 result changes with its thread count; one-thread's is the
answer).

## 7. The help

FreeSurfer's `fsPrintHelp mri_nu_correct.mni`: a file named `mri_nu_correct.mni` in the current
folder, else `$FREESURFER_HOME/docs/xml/mri_nu_correct.mni.help.xml`, rendered as every
FreeSurfer XML help (`specs/freesurfer-core.md`); no `FREESURFER_HOME`: nothing; a file that does
not parse: `Document not parsed successfully. ` on standard error. Status 1. (The help says the
default `--n` is 4; it is 1: kept, the help is FreeSurfer's text.)

## 8. Validation plan

The official script on synthetic 32^3 cases (`validation/probes/fs-scripts/check.py`, its
`mri_nu_correct.mni` group: the command line, recon-all's calls and every option, the MNI path
with `nu_correct` not on the `PATH`, NaN, zero and 4D inputs, `BC_LINE_LENGTH`): status, both
streams, the log and every file, what varies from run to run masked; recon-all's 18 recorded
calls (6 heads, both streams) through the replay tool, the output volumes byte for byte; the
`bc` ratios of §4.4 against `bc -l` on random pairs of `%11.5f` means.
