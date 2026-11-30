# fs.io's clean room against FreeSurfer 8.2.0, as a black box (part 1)

larmorx's clean room of FreeSurfer's file helpers (`crates/larmorx-fs-core/src/io/`, written from
[`specs/freesurfer-io.md`](../../../specs/freesurfer-io.md) §1 to §9 alone: C streams and znz files, the readers
and writers of one number, the file names and tests, the tab-separated tables, the byte swaps of a buffer and the
zeroed allocation) compared with the prebuilt probe of the open folder
[`../freesurfer-io-probe/`](../freesurfer-io-probe/README.md) (FreeSurfer 8.2.0's library as the official build
compiles it, with the fs.maths probe's guard allocator). The probe is only run, never built.

| Path | What it is |
|---|---|
| `candidate/` | `fs-io-candidate batch <file>`: the probe's commands and print forms over the clean room (its own Cargo workspace, a validation tool outside larmorx's build); it makes the probe's fixture in `fx` of its working folder before the first line and removes it after the last (Unix only: the fixture's modes and links); each line on a process state of its own, `LARMORX_UPSTREAM_DEFECTS` the mode, the defect notices of a line on its standard error |
| `speed/` | the timing batches (`mk.py <folder>` writes them, `run.sh <probe> <candidate>` in that folder times them in a memory box and checks that the result lines agree) |
| `../../../crates/larmorx-fs-core/tests/io_cmd/` | the commands themselves (the probe's grammar and print forms), shared with the crate's golden cases (`tests/golden_io.rs`); the candidate includes the folder by path |

## Running it

```sh
(cd candidate && cargo build --release)
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 12 python -P \
  validation/investigations/freesurfer-io-probe/compare.py compare \
  --probe <workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_io_probe \
  --candidate <target>/release/fs-io-candidate --scratch <scratch>/io --mode reproduce   # then fix; --seed 13
```

Run it as an ordinary user (the fixture's unreadable file and read-only folder). The golden cases:
`cargo test -p larmorx-fs-core --test golden_io` (record with `FS_CORE_GOLDEN_RECORD=1 ... -- --nocapture`);
under the AArch64 NaN emulation, the orchestrator's prebuilt library (`LD_PRELOAD=<scratch>/libnan_trap.so
NAN_TRAP_ARM=1 NAN_TRAP_DIR=<scratch>/nt`). The defects' own tests: `cargo test -p larmorx-fs-core --test
defects_io`.

## Results (2026-11-30, relay 24, every group of the spec's §9.2 with seeds 7 and 13; the probe's reference hashes are the spec's, the probe of commit `3118ece0`)

`compare.py` per group: calls, identical, FreeSurfer did not finish, memory, defect corrected, unexplained.

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| iread | 400 | 237 / 0 / 163 / 0 / **0** | 205 / 0 / 163 / 32 / **0** | 237 / 0 / 163 / 0 / **0** | 193 / 0 / 163 / 44 / **0** |
| izread | 400 | 218 / 0 / 182 / 0 / **0** | 200 / 0 / 182 / 18 / **0** | 221 / 0 / 179 / 0 / **0** | 205 / 0 / 179 / 16 / **0** |
| iwrite | 300 | 300 / 0 / 0 / 0 / **0** | 238 / 0 / 0 / 62 / **0** | 300 / 0 / 0 / 0 / **0** | 250 / 0 / 0 / 50 / **0** |
| inames | 300 | 300 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / **0** |
| ifiles | 150 | 131 / 19 / 0 / 0 / **0** | 131 / 19 / 0 / 0 / **0** | 131 / 19 / 0 / 0 / **0** | 131 / 19 / 0 / 0 / **0** |
| itsv | 340 | 311 / 29 / 0 / 0 / **0** | 307 / 29 / 1 / 3 / **0** | 317 / 23 / 0 / 0 / **0** | 314 / 23 / 0 / 3 / **0** |
| iswap | 150 | 104 / 0 / 46 / 0 / **0** | 104 / 0 / 46 / 0 / **0** | 105 / 0 / 45 / 0 / **0** | 105 / 0 / 45 / 0 / **0** |
| irules1 | 496 | 392 / 9 / 86 / 9 / **0** | 335 / 9 / 89 / 63 / **0** | 392 / 9 / 86 / 9 / **0** | 335 / 9 / 89 / 63 / **0** |
| all | 2,536 | 1,993 / 57 / 477 / 9 / **0** | 1,820 / 57 / 481 / 178 / **0** | 2,003 / 51 / 473 / 9 / **0** | 1,833 / 51 / 476 / 176 / **0** |

None unexplained in either mode with either seed. The memory lines are the probe's own (§9.2): the bytes of a
number cut by the end of a file (FS-49, FS-167), which the clean room reads as 0, and the swaps past the buffer
(FS-175), which it leaves; the lines where FreeSurfer did not finish are FS-169's aborts, FS-172's endless reads
and FS-173's formats; the 9 allowed in `reproduce` are FS-173's batch (refused in both modes). Two corrections
the runs found: a table without names prints nothing (seed 7, `itsv`), and `%#.1g` of zero keeps its point
(seed 13, `itsv`; the shared printer, `clib::printf`, also fs.maths'). The findings:
[`docs/findings/fs-io-clean-room.md`](../../../docs/findings/fs-io-clean-room.md).

## Golden cases, defect tests, speed

- `cargo test -p larmorx-fs-core --test golden_io`: the probe's commands on seeded arguments in a temporary
  folder holding `f` and `d` (the C-stream readers on data, on a file, a folder and a missing name; the znz
  readers on plain, compressed, cut, damaged and plain-as-compressed files and a folder, with `Gdiag_no` -1 and
  0; the C and znz writers, FS-176's numbers among them; the names; the file tests on portable names and
  `lcalloc`'s overflows; tables read, printed and written with good and refused formats; the swaps), both
  modes, 14 SHA-256 over 7 groups.
- `cargo test -p larmorx-fs-core --test defects_io`: each defect of §9.4 in both modes, and §9.5's cases beyond
  the probe (FS-169's whole name, FS-172's and FS-175's own ends, an allocation past the probe's 1 GiB, zlib's
  own bytes of a compressed file, a long read of a damaged compressed file, streams that fail other than at
  their end, `errno` as Linux numbers it).
- Speed (`speed/`, the best of three, the result lines identical): a table of 100,000 rows 0.155 s against
  FreeSurfer's 0.212 s, the swaps of a 4 MiB buffer 0.178 s against 0.285 s, 100,000 `freadInt` 0.024 s against
  0.036 s, 100,000 compressed `znzreadInt` 0.033 s against 0.044 s (whole calls).
