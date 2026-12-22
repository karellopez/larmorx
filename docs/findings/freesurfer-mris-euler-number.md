# FreeSurfer's `mris_euler_number`: findings of the replica (track C, relay 70)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived: names FreeSurfer's functions, files and buffers). The
behaviour is in `specs/mris_euler_number.md`.

The program (`mris_euler_number/mris_euler_number.cpp`, 222 lines) is ported in
`crates-freesurfer/larmorx-freesurfer-topology/src/mris_euler_number/`: `main.rs` (the program) and
`remove_defects.rs` (`MRISremoveTopologicalDefects`, `utils/mrisurf_deform.cpp` 44-92, which only this program calls,
so it lives beside it rather than in fs.deform). The counts, the link removal, the tangent planes, the read and the
patch writer are fs.surf's (`toprest::compute_euler_number`, `topological_defect_index`, `remove_link`;
`props::compute_tangent_planes`; `readwrite::read`; `valfile::write_patch`), ported and validated before.

## 1. How it runs

- `handleVersionOption`, `ErrorInit` (`FSinit`), `DiagInit`; no `getAllInfo` and no `Gdiag = DIAG_SHOW` (so the patch
  writer's `writing surface patch with npts=...` line, `DIAG_SHOW && DIAG_VERBOSE_ON`, never prints).
- `get_option`: `stricmp` with `-help`, `-usage`, `-version` (after the first dash), then `toupper(*option)`: `P`, `?`,
  `H`, `U`, `T` (`atof(argv[2])`), `O` (`argv[2]`). The loop `for (; argc > 1 && ISOPTION(*argv[1]); argc--, argv++)`
  never reads past `argv[argc]` (`NULL`): `-o` last sets `outfile = NULL` and leaves `argc` 0 (the usage); `-t` last
  calls `atof(NULL)`, a crash (FS-1516).
- `MRISread(in_fname)`; `MRIScomputeEulerNumber`; three `fprintf(stdout, ...)` lines with `1-eno/2` holes (C's
  truncating division); `MRIStopologicalDefectIndex`; `-o` without `-p`: `fopen(outfile, "w")`, `fprintf(fp,
  "%5d\n", 1-eno/2)` (the program checks nothing: a `NULL` file crashes in `__fprintf_chk`/`vfprintf`, FS-1517).
- `-p`: `MRISremoveTopologicalDefects(mris, curv_thresh)` (`mrisComputeTangentPlanes`, then per unripped vertex the
  `VECTOR` (`float`) projections and `fabs(z / rsq) > curv_thresh` with `!FZERO(rsq)` (`FLT_EPSILON`), and
  `mrisRemoveLink(mris, vno, vertext->v[i--])`: the place looked at again, `vnum` re-read by the loop); the counts
  again with `2-eno` holes (rule C: the boundary loops of a sphere cut open, where the first lines count handles);
  `sprintf(fname, "%s.edit", in_fname)` into `char fname[STRLEN]` (the official build's `__sprintf_chk`, FS-1519);
  `MRISwritePatch(mris, fname)` (its answer ignored, FS-1518); the `-o` file with `2-eno`.
- The arithmetic of the removal touches no output bit but the decisions (the comparison), so the port uses plain `f32`
  operations in the C expressions' order (`(x x' + y y') + z z'`); no NaN reaches an output.

## 2. Defects (register rows in track C's HANDOFF, relay 70)

| ID | Class | What | larmorx |
|---|---|---|---|
| FS-1516 | a (crash: `atof(NULL)`) | `-t` as the last argument | rule B: `mris_euler_number: option -t needs a threshold`, status 1 (reproduce: 139, standard output lost) |
| FS-1517 | a (crash: a `NULL` `FILE`) | `-o` with a file that cannot be opened (with or without `-p`; with `-p` after the patch is written) | rule B: `mris_euler_number: could not open <file> for writing: <reason>`, status 1, the counts kept (reproduce: 139, standard output lost) |
| FS-1518 | c (status) | `-p`'s patch not written: the writer's messages, status 0 | rule A: status 1 after the same messages and the rest of the run (reproduce: 0) |
| FS-1519 | a (fortified overflow) | `-p` with a surface name of 1,019 bytes or more: `sprintf` of `<name>.edit` into 1,024 bytes aborts (`*** buffer overflow detected ***: terminated`, status 134), standard output lost | the name taken whole (reproduce: the abort) |

Measured on the official binary (`--extra`): a folder named like the patch gives `error: Is a directory`, `error:
MRISwritePatch: can't create file lh.cube.edit`, a NUL line and status 0; surface names of 1,018 bytes (status 0, the
patch written) and 1,019 bytes (status 134, nothing written) whose folder is 821 bytes.

**The surface read aborts first for long folders (track D's FS-356, told in its NOTES).** `MRISread` ->
`mrisReadTransform` copies the folder into a 300-byte `fpref` (unchecked: names of 300 to 999 bytes change nothing seen
in this binary) and then `sprintf`s `"%s/../mri/transforms/talairach.xfm"` into `char[STRLEN]` with the fortified
check: a folder of 992 bytes or more aborts (`./`-padded `lh.cube`: 999 bytes, folder 991, status 0; 1,000 bytes,
folder 992, status 134, with and without `-p`). fs.surf's `read_transform` takes the name whole in both modes
(FS-356), so `reproduce` differs from the official there: the cases of `--extra` keep the folder at 821 bytes. Probe
scripts of the measurement: `prog.py --extra` (`read-limit` lines).

Kept (rule C, the spec §7): `-p`'s `2 - x` holes; `atof` for `-t` (a word gives 0); `--help` status 1; `-version`
unknown (its first letter `V`).

## 3. Validation

- **Recorded calls** (`prog.py --real`, 1 thread; builds of 392bb978 and b40459d6, the merged tree, both): 18 runs
  (12 heads x stream plus the six classic runs at one thread), both hemispheres: the recorded call (`?h.orig.premesh`),
  and on every third run `-p -o holes.txt` (patch and holes file bytes), the counts of `?h.orig.nofix` with `-o` and `-p`
  on it (Euler numbers -20 to -216): 72 of 72 official == reproduce == fix (exit status, both streams, files); the
  official text == recon-all's log for 36 of 36 recorded calls.
- **Golden** (`tests/mris_euler_number_golden.rs`, 28 cases): official `8a2d9c18` == reproduce (debug and release);
  fix `b8aac889`. `prog.py --compare`: 28 of 28 SAME.
- **Extra** (`prog.py --extra`, Linux): FS-1518 and FS-1519 (1,018 and 1,019 bytes) official == reproduce.

## 4. Speed and memory

`prog.py --time` (recon-all's call on four runs, both hemispheres, 5 rounds, FreeSurfer and the port alternating;
beside: track D's relay 72 and the spec writer's relay 37, load 11 to 20):

| build | threads | FreeSurfer | port |
|---|---|---|---|
| efd5819b (before the merge of batch 159) | 1 / 4 / 8 | 2.53 / 2.05 / 1.97 s | 2.73 / 2.31 / 2.26 s |
| b72da8fd (batch 159's read) | 1 / 4 / 8 | 2.53 / 2.06 / 2.05 s | 2.65 / 2.20 / 2.14 s |
| b40459d6 (the surface left to the process's end) | 1 / 4 / 8 | 2.82 / 2.27 / 2.16 s | 2.81 / 2.36 / 2.30 s |

The program is the surface read (about 0.30 s of a 0.32 s call at one thread: `fs_read_timing`, `MRISread` 0.27 to
0.30 s) and a count. FreeSurfer ends with `exit(0)` without `MRISfree`; the port dropped the surface (about a million
small allocations, about 12 ms, measured by an A/B of two builds alternating: 0.3577 against 0.3456 s), so it now
leaves the surface to the process's end (`main.rs`'s `leave`). That brings one thread to parity; at 4 and 8 threads
the port is still 4 % and 6 % slower: FreeSurfer's read gains about 70 ms a call from 4 threads, the port's about
56 ms (the triangle file's read and the 3-hop neighbourhoods are serial in both; the metric properties and the
distances are threaded in both). The read is fs.surf's (track D's): the speed rule's next item for the library
(track C's relay 71 first, with track D).

Re-timed 2026-12-22 (track C's relay 76) on batch 165's read (track D's relay 74: the normals and distances on the
kept pool of threads), build 8ca4f5d6, recon-all's 8 recorded calls, alternating, under load 15 to 20 (four other
agents' relays, the clean room's `mri_ca_register` speed run among them): FreeSurfer **4.08 / 3.44 / 3.31 s**, the
port **3.53 / 3.20 / 3.13 s** at 1 / 4 / 8 threads: the port is now faster at every count (in total; at one thread in
every call). The record was re-made from clean fb3c117b (the same program).

Memory (`tests/parity/test_memory_peak.py`, one thread): ds000005 lh 138.0 MiB against FreeSurfer's 134.4, ds004173
lh 136.3 to 136.6 against 133.2, ds004173 lh with `-p` 136.2 to 136.4 against 132.6 (both modes; the rule's allowance
is 10 % plus 8 MiB).
