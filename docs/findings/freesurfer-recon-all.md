# FreeSurfer's `recon-all` and its helpers: findings

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer 8.2.0's `scripts/recon-all` and
its helpers; `docs/porting-guide.md` §1). The behaviour is in `specs/recon-all.md`. Queue items 3.7-01 and 3.7-07
to 3.7-13, and the first steps of 3.7-02 (track A, relay 81); the other steps are not ported yet.

## How it was compared

- `recon-all -dontrun` prints every command without running it, in under a second on an empty subject (the
  versions of 70 programs included): the test of the steps to come. With `-dontrun` it still runs `mri_info`, `diff`,
  `which` and `UpdateNeeded`, writes its records and folders, and moves nothing.
- For the arguments, a copy of the script made at each run gets two lines after its checks that write all its
  variables (tcsh's `set`) and its environment into a file; the port gives its own at the same place
  (`validation/probes/fs-recon-all/variables.py`). About 280 variables a call, compared by name.
- Every official run has a `/tmp` of its own (`bwrap`): the script leaves files there.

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

## Kept as FreeSurfer does (rule C)

- `-brainstem-structures` prints its `ERROR` text and goes on.
- `-long` with one argument says `requires one argument`; `requires two argument` has no `s`.
- `-sbatch`'s log file name leaves the day out (`%Y.%m.%H.%M`).
- The printed list `fs-check-version` gives for `fs-allowed-versions.txt` names `REQUIRE_FS_MATCH`.
- Python's and mktemp's temporary files stay in `/tmp` when recon-all refuses a call; the port makes none.

## Where the port differs by design

- `scripts/recon-all.local-copy` holds one line (there is no script to copy); `fs-check-version`'s `ls -l` of itself is
  left out; `scripts/recon-all.env` lists the variables in the names' order, without those tcsh adds.
- A name with a blank works (FS-1277); FreeSurfer splits it and stops.
- A call that asks for a step that is not ported yet stops before it writes anything, and names the steps.

## Not reproduced, and not compared

- **File modes:** the script sets `umask 002` as it starts (or `-umask`'s), so its files are writable by the group; the port's get the mask
  of the process that starts it (Rust's standard library sets no mask). The comparisons do not look at modes.
- **`SET_FS_CMD_TIMING`** (the developers' profiling): the two files it copies at the end (`scripts/proc.status`, `scripts/cpuinfo`) are not made.
- **`-show-edits`** without `-dontrun`: `mri_compile_edits` is not ported, so edits of the volumes are not counted; a line says so.
- tcsh's trace (`-debug`, `-verbose`, `-echo`).
- Written from the script and never compared with it: `-sbatch` (no such queue here), `-mail` (no `mail` program here), `-waitfor`'s wait
  for a file that is not there yet, and the messages for a file `-superclean` cannot remove.

## A full disk (relay 80's open point)

FreeSurfer writes its volumes through a buffer of 4,096 bytes, the port without one, so on a full disk a
half-written file may end at another byte than FreeSurfer's (decided 2026-12-23: not reproduced).
