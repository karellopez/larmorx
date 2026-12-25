# FreeSurfer 8.2.0's `mri_nu_correct.mni`: findings of the replica (queue item 3.2-23)

**Restricted** (source-derived): closed to FreeSurfer clean-room implementers, who work from
`specs/mri_nu_correct.mni.md`. Track A, relay 62 (2026-12-10). The replica:
`crates-freesurfer/larmorx-freesurfer-volumes/src/mri_nu_correct/` (`main.rs`, `bc.rs`) on the
shell model `src/script.rs`; the probe: `validation/probes/fs-scripts/` (its
`mri_nu_correct.mni` group, `replay.sh`, `record_nu.py`).

## The script

`scripts/mri_nu_correct.mni` (546 lines of tcsh, `@FS_VERSION@` replaced by `8.2.0`) wraps a bias
correction: ANTs' N4 through FreeSurfer's `AntsN4BiasFieldCorrectionFs` with `--ants-n4` (both of
recon-all's calls), ANTs' `N3BiasFieldCorrection` with `--ants-n3` (not in FreeSurfer's
installation), else MNI's N3 `nu_correct` (a Perl program in `$FREESURFER_HOME/mni/bin`, not
FreeSurfer's code, queue's card `nu_correct`: wave "later"). Then the mean rescale
(`mri_binarize --min -1`, `mri_segstats --avgwf` of the input and of the corrected volume, `bc -l`
for their ratio, `mris_calc mul`), `mri_convert --like <in>` (`--conform` for a float run without
`--uchar` or `--cm`), `mri_make_uchar` with `--uchar`. recon-all's two calls:

- classic: `--no-rescale --i orig.mgz --o orig_nu.mgz --ants-n4 --n 1 --proto-iters 1000
  --distance 50` (the N3 options are ignored with `--ants-n4`; the output conformed: 256^3);
- both streams: `--i orig.mgz --o nu.mgz --uchar transforms/talairach.xfm --n 2 --ants-n4`.

The port runs the ported programs in its process (`Sh::run`, `Sh::run_merged`), computes `bc`'s
ratio itself (`bc.rs`) and reproduces what the shell prints. MNI's `nu_correct` is not ported: the
port behaves as FreeSurfer's script where `nu_correct` is not installed (`nu_correct: Command not
found.`, the MINC conversion, `ERROR: nu_correct`, status 1; `--n 0` goes on with the MINC
volume), with a larmorx line saying so; the probe runs the official script with `mni/bin` off the
`PATH`, so both match.

## What the shell model needed (measured: `/bin/tcsh` 6.21.00, GNU coreutils 8.32, bc 1.07.1)

- **Two streams in one pipe** (`$cmd |& tee -a $LF`): the log holds the program's standard error
  at once and its standard output as the C library buffers it in a pipe: 4,096 bytes, written when
  full, at `fflush(stdout)` and at the end, and before every line FreeSurfer's C++ error stream
  writes (`fs::error`, `fs::warning`: `std::cerr` is tied to `std::cout`, so `ErrorPrintf` and
  `ErrorExit` flush standard output first; observed: `mri_binarize`'s options before `error:
  mghRead(...): could not open file` for a missing mask). `Sh::run_merged` keeps larmorx's notice
  lines out of the pipe (they go to the script's standard error). Until relay 83 the
  ports of `AntsN4BiasFieldCorrectionFs` and `mri_mask` wrote their standard output at their end, so an error message
  of theirs came first (N4 on an input holding NaNs: 2 cases not reproduced). They pass it on as the C library does now
  (fs.core's `cstdout`): identical.
- **A program a signal ends**: tcsh prints `Segmentation fault ` (`Abort `, `Floating exception `,
  `Bus error `, `Killed `), a blank at the end where `(core dumped)` would go, after the pipeline;
  status 128 + the signal. A ported program's status 139 (134, ...) stands for FreeSurfer's crash.
- **`which`** (tcsh's builtin): the first `<folder>/<name>` of `PATH` that is an executable file,
  else `<name>: Command not found.` on standard output, status 1.
- **`mkdir -p <name>`** whose last part is an existing file: `File exists` (EEXIST); an earlier
  part: `Not a directory` (the shell model had both as the second).
- **`mv <log> <log>.bak`**: into the folder when `<log>.bak` is one; `--log /dev/null` exists, so
  the script runs `mv /dev/null /dev/null.bak`: `mv: cannot move '/dev/null' to '/dev/null.bak':
  Permission denied` (kept: a message only; the port prints it on every system).
- **`if($x)` and `while($i <= $n)`** read a word as tcsh's number (as mergeseg's `if($n > 0)`): `08`
  is 8, an empty word 0, past 64 bits it wraps; `1.5`, `0x1`, `1e3`: `Badly formed number.`;
  `abc`, `+1`: `Expression Syntax.` (prefixed `if:` or `while:`; the script ends, status 1).

## `bc -l`'s ratio

`set scale = \`echo $inmean/$outmean | bc -l\``: the means are `mri_segstats`' `%11.5f ` words
(one per frame). Measured on GNU bc 1.07.1 and modelled in `bc.rs` without bc's source:

- Numbers are exact decimals; the quotient has 20 decimals, cut toward zero, printed without the
  integer part's 0 (`.95193612258350999206`), `0` when zero. `nan` and `inf` (glibc's `%f` of
  non-finite means) are bc variables, value 0: a NaN input mean gives the ratio `0` (the output
  then all zeros), a NaN or zero output mean a division by zero. Only `FS_LEAVE_NANS=1` lets a NaN
  reach the means (`MRIread` sets NaN voxels to 0 otherwise); the probe's case with it: N4's output
  holds NaNs, the ratio fails, `mris_calc` crashes (FS-1122), status 1 (identical in both).
- `Runtime error (func=(main), adr=<n>): Divide by zero`: `<n>` is one more than the bytes bc's
  program holds for the two operands (a number without its integer part's leading zeros: its
  length + 2, or 1 when it is then `0` or `1`; a name 2; a leading `-` 1 more), measured on 16
  forms; then the ratio is empty and `mris_calc ... mul` with no number crashes in FreeSurfer
  (signal 11; FS-1122: the port ends with a message by default). An all-zero input reaches it.
- Several frames: `(standard_in) 1: syntax error` once per side holding several words (line 2 for
  a dividend of one word and no divisor); a later word starting with `-` is a subtraction in bc's
  grammar and is not modelled (a "not reproduced" line).
- Lines are broken at `BC_LINE_LENGTH - 2` characters with `\` (default 70; 0: never; below 3: 70):
  a quotient of 69 characters or more becomes two words, and `mris_calc` gets both.

The unit test `the_system_bc_agrees` compares the model with the system's bc 1.07.1 on 400 seeded
pairs (numbers of 20 orders of magnitude, signs, `nan`, `inf`, zeros, several words).

## Defects (rules A to D)

- **FS-1343** (class e): no `bc` on the `PATH` stops the script (`ERROR: OS is missing bc (binary
  calculator) utility`, status 1); larmorx does not need bc (it computes bc's ratio), so by default
  it goes on (rule A: the input makes sense); `reproduce` stops. `which bc`'s line is printed in
  both (`bc: Command not found.` where missing). On Windows (no bc) the default runs.
- **FS-2233** (class c, rule A; relay 9 of track G, found by the completeness table): with `--ants-n4` the script gives a mask as
  `-x <mask>`, and `AntsN4BiasFieldCorrectionFs` knows only `-m`/`--mask`: `error: unexpected argument '-x'`, status 1, for every
  `--mask`. By default `-m`; `reproduce` FreeSurfer's end. Both probe cases with a mask show it.
- **FS-1344** (class e): an argument holding `--version` anywhere (`echo $argv | egrep -e
  --version`) prints the version and stops with status 1: a file `sub-01--version.mgz` stops the
  correction (rule A: only the argument `--version`).
- Kept (rule C), register-only **FS-1345** (class f): the help says `--n`'s default is 4 (it is 1),
  the N3 options (`--proto-iters`, `--distance`, `--stop`, `--fwhm`, `--shrink`, `--lambda`, `--n`)
  are accepted and ignored with `--ants-n4` (recon-all's classic call passes two), `--version`
  ends with status 1, and `--log /dev/null` prints `mv`'s message.
- FS-1277 and FS-1278 (the shell's reading of names and its `echo`) apply as in seg2cc.

## Validation (relay 62)

- Probe (`check.py`, 85 cases: 83 recorded and 2 heavy): `reproduce` 83 identical, 2 not
  reproduced (N4 on two threads, FS-1332; `--debug`), 0 different; the default 74 identical, 9 explained by a
  notice, 2 not reproduced, 0 unexplained (run again in relay 83; relay 62: 81 and 4, the two NaN inputs' stream order).
- recon-all's 18 recorded steps (one thread): `reproduce` 18 of 18 (`orig_nu.mgz`, `nu.mgz` byte
  for byte but FreeSurfer's provenance; the log: only `uname -a`'s kernel, which changed since the
  recordings); the default 12 of 18 (ds000005 and ds000228: N4's correctly rounded functions'
  last bits, as `docs/findings/freesurfer-ants-n4.md` §7 found).
- Threads: the script gives every program the run's thread count (FreeSurfer's script runs its N4
  on one thread whatever `OMP_NUM_THREADS`; the port's N4 runs on the run's threads with the
  one-thread answer).
- Speed at equal thread counts (`validation/probes/fs-speed/time_steps.py`, ds000005's three
  recorded calls: classic two, v8 one; FreeSurfer's script and the port alternately, 3 rounds,
  medians, `reproduce`; beside them tracks C and E and this relay's NaN-trap and cross-check
  builds): FreeSurfer 367.4 / 366.2 / 360.0 s, the port 71.0 / 43.8 / 38.8 s at 1 / 4 / 8 threads
  (5.2, 8.4 and 9.3 times as fast). Per call at one thread: FreeSurfer 112-127 s (its N4 about
  105 s), the port 15.5 s (`--no-rescale`, the 256^3 conformation) and 26.6-26.8 s (`--uchar`:
  N4, the rescale, `mri_convert --like`, `mri_make_uchar`).
