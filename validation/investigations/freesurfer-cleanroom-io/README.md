# fs.io's clean room against FreeSurfer 8.2.0, as a black box (parts 1 to 15)

larmorx's clean room of FreeSurfer's file helpers (`crates/larmorx-fs-core/src/io/`, and `src/labels/` for the colour tables and labels, written from
[`specs/freesurfer-io.md`](../../../specs/freesurfer-io.md) §1 to §82 and §84 to §99 alone: C streams and znz files, the readers
and writers of one number, the file names and tests, the tab-separated tables, the byte swaps of a buffer and the
zeroed allocation (part 1); the tags on C streams and znz files, the matrix tags, the binary colour tables, the
tag lengths, a volume geometry's stored form and the tags of an `.mgz` and of FreeSurfer's NIfTI extension,
`FStagsIO` (part 2); NumPy `.npy` files read as volumes, two GIFTI helpers, the b-value and gradient files,
pulse-sequence names and gradient spaces (part 3); the volume format probe: the formats' numbers and words,
`mri_identify` and its format tests, the stem helpers, Bruker's study folders, GE Signa's header test and the
DICOM format probe on the main package's CTN port (part 4); mosaics and MATLAB's `.mat` files, written and read
(part 5); MGH and MGZ volumes with the tags after their data, volumes read by their names, FreeSurfer's `.xfm` reader
and registration files (part 6); Bruker ParaVision studies (part 7); 2-D images (part 8); text colour tables, their
lookups, random colours and tissue-type schemas (part 9); labels, control points, annotation tables, point sets and the
rest of the registration files (part 10); volumes written by their names and by type, one frame of them, point-set files
read and a label's coordinates converted (parts 11 and 12), MGH and MGZ volumes written with their tags (part 13), NIfTI files and pairs written
(part 14) and read (part 15)) compared with the prebuilt probe of the open folder
[`../freesurfer-io-probe/`](../freesurfer-io-probe/README.md) (FreeSurfer 8.2.0's library as the official build
compiles it, with the fs.maths probe's guard allocator). The probe is only run, never built.

| Path | What it is |
|---|---|
| `candidate/` | `fs-io-candidate batch <file>`: the probe's commands and print forms over the clean room (its own Cargo workspace, a validation tool outside larmorx's build); it makes the probe's fixture in `fx` of its working folder before the first line and removes it after the last (Unix only: the fixture's modes and links); each line on a process state of its own, `LARMORX_UPSTREAM_DEFECTS` the mode, the defect notices of a line on its standard error |
| `speed/` | the timing batches (`mk.py <folder>` writes them, `run.sh <probe> <candidate>` in that folder times them in a memory box and checks that the result lines agree; `cpu.sh <probe> <candidate> <batch>` gives each side's CPU seconds, steadier than wall times on a loaded machine); `fs-io-candidate time <what> <n> <file>...` times one call inside the process, on a file of one's own, with the notices it gives (`THREADS`: the threads of the voxels' reading and writing); `time same <n> <file>...` compares the volume, header, messages and notices read on 1 thread and on 2, 3 and `THREADS`, and with `n` above 1 the four formats' files written |
| `again.py` | `compare.py` with twelve more runs, the addresses drawn anew, and six under the guard allocator with other fillings (0 among them), of a line it would call unexplained: one whose answers vary is a memory line (the four runs of `compare.py` see the same addresses and two fillings). The same arguments, after `--module <m>` for fs.maths, fs.mri or fs.volume |
| `matlab_files.py` | part 5's readers on `.mat` files SciPy's writer makes (run, not read: an independent source of files), compared with what was written |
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

## Results (2026-12-01, relay 25: part 1 again on the rebuilt probe, and part 2's groups of the spec's §18.2, seeds 7 and 13)

Part 1's 9 groups (the spec writer's `irules1b` with them, 65 calls: §1's gzip wrapper, §7's `ERANGE` for doubles,
tables without names) on the probe rebuilt from commit `0b19bcfd` and run without address-space randomization:
none unexplained in either mode with either seed (`irules1b` 54 identical and 11 allowed in `reproduce`, 53 and
12 in `fix`; the other groups' memory counts changed with the rebuild as the spec's §9.2 says).

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| itags | 500 | 447 / 5 / 12 / 36 / **0** | 348 / 5 / 70 / 77 / **0** | 445 / 2 / 11 / 42 / **0** | 331 / 2 / 83 / 84 / **0** |
| ictab | 405 | 357 / 30 / 18 / 0 / **0** | 263 / 30 / 24 / 88 / **0** | 349 / 39 / 17 / 0 / **0** | 239 / 39 / 22 / 105 / **0** |
| ivgs | 300 | 291 / 7 / 2 / 0 / **0** | 225 / 7 / 2 / 66 / **0** | 283 / 16 / 1 / 0 / **0** | 216 / 16 / 1 / 67 / **0** |
| ifst | 450 | 419 / 2 / 11 / 18 / **0** | 374 / 2 / 16 / 58 / **0** | 430 / 7 / 4 / 9 / **0** | 377 / 7 / 8 / 58 / **0** |
| irules2 | 1,706 | 1,228 / 154 / 178 / 143 / **3** | 376 / 154 / 206 / 970 / **0** | 1,228 / 154 / 178 / 143 / **3** | 376 / 154 / 206 / 970 / **0** |
| all | 3,361 | 2,742 / 198 / 221 / 197 / **3** | 1,586 / 198 / 318 / 1,259 / **0** | 2,735 / 218 / 211 / 194 / **3** | 1,539 / 218 / 320 / 1,284 / **0** |

The allowed lines in `reproduce` are §18.3's: a number cut by the end of the file that FreeSurfer completes from
memory contents, and the defects corrected in both modes (FS-178, FS-180, FS-181, FS-183, FS-185, FS-187,
FS-191); where §17.1 gives FreeSurfer's bytes, the line is compared and identical. The 3 unexplained lines are
FS-189 at a structure number equal to the count (`irules2`'s fixed table, one per stream: FreeSurfer's
`Duplicate structure 3` in all four runs, the spec's `read entry index 3`), open for the spec writer. The
findings: [`docs/findings/fs-io-clean-room.md`](../../../docs/findings/fs-io-clean-room.md).

## Results (2026-12-09, relay 26: parts 1 and 2 on the rebuilt probe, and part 3's groups of the spec's §24.2, seeds 7 and 13)

Parts 1 and 2's 14 groups on the probe rebuilt from commit `7031ec4c`, the batch given relatively (§9.2, §18.2):
none unexplained in either mode with either seed. The spec writer's answers to items 176 to 181 stated what the
clean room had built (no code change); FS-189's 3 lines of `irules2` are now allowed in both modes (§18.3), so
`irules2` has none unexplained in `reproduce` either.

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| inpy | 400 | 260 / 84 / 54 / 2 / **0** | 143 / 84 / 83 / 90 / **0** | 266 / 86 / 48 / 0 / **0** | 119 / 86 / 85 / 110 / **0** |
| igii | 400 | 385 / 0 / 15 / 0 / **0** | 379 / 0 / 15 / 6 / **0** | 389 / 0 / 11 / 0 / **0** | 380 / 0 / 11 / 9 / **0** |
| idti | 500 | 495 / 1 / 4 / 0 / **0** | 437 / 1 / 32 / 30 / **0** | 496 / 3 / 1 / 0 / **0** | 435 / 3 / 30 / 32 / **0** |
| irules3 | 701 | 544 / 71 / 84 / 2 / **0** | 441 / 71 / 113 / 76 / **0** | 545 / 71 / 83 / 2 / **0** | 441 / 71 / 113 / 76 / **0** |
| all | 2,001 | 1,684 / 156 / 157 / 4 / **0** | 1,400 / 156 / 243 / 202 / **0** | 1,696 / 160 / 143 / 2 / **0** | 1,375 / 160 / 239 / 227 / **0** |

None unexplained in either mode with either seed. The lines where FreeSurfer did not finish are its crashes on
`.npy` files (FS-199 at version 3.x and, in the probe, 3.0; FS-200, FS-203, FS-204, FS-205, FS-207 without a
shape), on a missing matrix (FS-217) and on long name parts (FS-219); the memory lines are those §24.2 lists (the
header's missing bytes, FS-206's never-written places, FS-207's missing type or order, FS-218 and FS-220 past the
matrix, FS-55's failed allocation, the addresses of FS-209 and FS-214); the few allowed in `reproduce` are
defects corrected in both modes (§24.3). Two facts the runs found beyond the spec's text (an unsupported type in C
order; FS-220's writes past the matrix read back by later rows) are in the findings:
[`docs/findings/fs-io-clean-room.md`](../../../docs/findings/fs-io-clean-room.md).

## Results (2026-12-22, relay 1 of the third FreeSurfer clean-room chain: parts 1 to 3 on today's probe, and part 4's groups of the spec's §33.2, seeds 7 and 13)

The probe as the spec finisher rebuilt it with part 9's commands (`b1899a86`). Parts 1 to 3's 18 groups (7,963 calls)
with this relay's `compare.py`: **none unexplained** in either mode with either seed (identical: seed 7 `reproduce`
6,511, `fix` 4,859; seed 13 6,525 and 4,800; the rest FreeSurfer's unfinished calls, memory lines and defects
corrected, as before). Part 4 (`compare.py` per group: identical, FreeSurfer did not finish, neither finished,
memory, defect corrected, unexplained):

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| ifmt | 443 | 441 / 2 / 0 / 0 / 0 / **0** | 441 / 2 / 0 / 0 / 0 / **0** | 441 / 2 / 0 / 0 / 0 / **0** | 441 / 2 / 0 / 0 / 0 / **0** |
| iident | 1,372 | 1,370 / 2 / 0 / 0 / 0 / **0** | 1,362 / 2 / 0 / 0 / 8 / **0** | 1,370 / 2 / 0 / 0 / 0 / **0** | 1,360 / 2 / 0 / 0 / 10 / **0** |
| isig | 260 | 260 / 0 / 0 / 0 / 0 / **0** | 220 / 0 / 0 / 0 / 40 / **0** | 260 / 0 / 0 / 0 / 0 / **0** | 214 / 0 / 0 / 0 / 46 / **0** |
| idcm | 420 | 419 / 1 / 0 / 0 / 0 / **0** | 418 / 1 / 0 / 0 / 1 / **0** | 420 / 0 / 0 / 0 / 0 / **0** | 420 / 0 / 0 / 0 / 0 / **0** |
| irules4 | 181 | 179 / 2 / 0 / 0 / 0 / **0** | 176 / 2 / 0 / 0 / 3 / **0** | 179 / 2 / 0 / 0 / 0 / **0** | 176 / 2 / 0 / 0 / 3 / **0** |
| all | 2,676 | 2,669 / 7 / 0 / 0 / 0 / **0** | 2,617 / 7 / 0 / 0 / 52 / **0** | 2,670 / 6 / 0 / 0 / 0 / **0** | 2,611 / 6 / 0 / 0 / 59 / **0** |

The 7 (6) calls FreeSurfer did not finish are FS-221's names past its buffers and FS-228's crash; in `fix` the
corrected lines are FS-223's MGH test, FS-225's Signa integers, FS-226's extensions without a dot and one of CTN's
own (FS-96). Three corrections the first run found (none in the spec's text): Bruker's `ERROR: could not stat <name>.`
for every file whose status query fails, ANALYZE's header whose file length must equal its first integer, and
FreeSurfer's longer text of CTN's "Data Element ... longer" condition (36 blanks after `of`).

Part 5, its first two sections (§35's mosaics and §36's writers), the same day: `imos` (503 calls) and `imatw` (300), seeds 7 and 13, both modes: **none unexplained**. `imos`: 490
identical and 13 where FreeSurfer did not finish (FS-229's divisions, which crash it) in all four runs; `imatw`:
`reproduce` 300 identical with either seed, `fix` 245 (seed 7) and 246 (seed 13) identical, the others FS-247's
complex matrices written as complex ones. One correction the first run found: `MosSS2VolSS`'s bounds are `v < 0`
or `v >= n` (a slice count of -2147483648 holds no slice), not `v > n - 1`.

Part 5's readers (§37, §38), the same day (the columns as above), seed 7 on the probe rebuilt at 11:49 (`53fec4ce...`), seed
13 on the one rebuilt at 13:51 (`9db96aec...`). These are
fresh runs without the oracle cache, one loop at a time, each seed in a work folder of its own: two earlier loops had
shared one folder and stored wrong probe results (disputed in the cache; none of these counts come from them).

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| imat4 | 500 | 396 / 31 / 0 / 62 / 11 / **0** | 113 / 31 / 0 / 67 / 289 / **0** | 403 / 35 / 0 / 58 / 4 / **0** | 105 / 35 / 0 / 61 / 299 / **0** |
| imat5 | 500 | 307 / 2 / 0 / 136 / 55 / **0** | 59 / 2 / 0 / 178 / 261 / **0** | 319 / 7 / 0 / 100 / 74 / **0** | 53 / 7 / 0 / 129 / 311 / **0** |
| imatz | 300 | 109 / 110 / 0 / 41 / 40 / **0** | 8 / 110 / 0 / 91 / 91 / **0** | 97 / 97 / 0 / 56 / 50 / **0** | 4 / 97 / 0 / 103 / 96 / **0** |
| irules5 | 457 | 352 / 92 / 0 / 10 / 3 / **0** | 72 / 92 / 0 / 87 / 206 / **0** | 352 / 92 / 0 / 12 / 1 / **0** | 72 / 92 / 0 / 89 / 204 / **0** |
| all | 1,757 | 1,164 / 235 / 0 / 249 / 109 / **0** | 252 / 235 / 0 / 423 / 847 / **0** | 1,171 / 231 / 0 / 226 / 129 / **0** | 234 / 231 / 0 / 382 / 910 / **0** |

None unexplained in either mode with either seed. FreeSurfer did not finish on the matrices of 2^24 rows or more its
misreadings ask for (FS-243, `imatz` above all) and FS-229's divisions; the lines allowed in `reproduce` are refused
sizes and names (FS-13, FS-243), more than 1,000 variables (FS-248) and memory contents (FS-245: version 5 headers cut
by the file's end, imaginary parts of other types than double, every compressed variable, whose byte order FreeSurfer
takes from memory). `matlab_files.py` reads SciPy's `.mat` files with the candidate (versions 4, 5 and compressed 5,
eight number types, real and complex, by default): 1,200 of 1,200 read as written.

Part 6 (§41 to §46), the same day, both seeds on the probe `53fec4ce...`:

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| imgh | 500 | 455 / 20 / 0 / 7 / 18 / **0** | 239 / 20 / 0 / 56 / 185 / **0** | 440 / 26 / 0 / 7 / 27 / **0** | 253 / 26 / 0 / 55 / 166 / **0** |
| itag6 | 400 | 343 / 4 / 0 / 9 / 44 / **0** | 261 / 4 / 0 / 10 / 125 / **0** | 360 / 4 / 0 / 4 / 32 / **0** | 263 / 4 / 0 / 4 / 129 / **0** |
| ixfm | 300 | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** |
| ireg | 300 | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** |
| irules6 | 194 | 188 / 2 / 0 / 0 / 4 / **0** | 90 / 2 / 0 / 6 / 96 / **0** | 188 / 2 / 0 / 0 / 4 / **0** | 90 / 2 / 0 / 6 / 96 / **0** |
| all | 1,694 | 1,586 / 26 / 0 / 16 / 66 / **0** | 1,190 / 26 / 0 / 72 / 406 / **0** | 1,588 / 32 / 0 / 11 / 63 / **0** | 1,206 / 32 / 0 / 65 / 391 / **0** |

None unexplained in either mode with either seed. FreeSurfer did not finish on volumes with an extent of 0 (a division
by 0) and on FS-255's headers read with a frame list; the lines allowed in `reproduce` are numbers cut by the file's
end that FreeSurfer completes from memory contents (FS-167) and the defects corrected in both modes (FS-76, FS-178,
FS-254, FS-256, FS-257). `.lta` registration files, which no group reaches (§47.5): 40 random arrays of types 0 and
1 and 10 fixed ones through the probe's `rrr`, the matrices the same bit for bit.

## Results (2026-12-22, relay 2 of the third chain: parts 7, 8 and 9, the groups of the spec's §55.2, §64.2 and §74.2, seeds 7 and 13)

A copy of the probe rebuilt at 13:51 (`9db96aec...`), one loop at a time in each work folder. The columns as above.

Part 7 (§48 to §54, Bruker studies):

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| ibsp | 300 | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** |
| ibrk | 600 | 600 / 0 / 0 / 0 / 0 / **0** | 600 / 0 / 0 / 0 / 0 / **0** | 600 / 0 / 0 / 0 / 0 / **0** | 600 / 0 / 0 / 0 / 0 / **0** |
| ibvx | 300 | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** |
| ibkr | 400 | 359 / 41 / 0 / 0 / 0 / **0** | 248 / 41 / 0 / 7 / 104 / **0** | 348 / 52 / 0 / 0 / 0 / **0** | 237 / 52 / 0 / 8 / 103 / **0** |
| irules7 | 84 | 84 / 0 / 0 / 0 / 0 / **0** | 74 / 0 / 0 / 0 / 10 / **0** | 84 / 0 / 0 / 0 / 0 / **0** | 74 / 0 / 0 / 0 / 10 / **0** |
| all | 1,684 | 1,643 / 41 / 0 / 0 / 0 / **0** | 1,522 / 41 / 0 / 7 / 114 / **0** | 1,632 / 52 / 0 / 0 / 0 / **0** | 1,511 / 52 / 0 / 8 / 113 / **0** |

None unexplained in either mode with either seed (nor with seeds 101 and 202, nor on 16 own lines: files of zero bytes,
folders for files, numbers of every spelling). FreeSurfer did not finish on the studies whose `2dseq` is shorter than
their volume (FS-403). Seed 101 holds a `d3proc` that asks for 58 GiB: the volume's buffer now takes memory only where
it is used, as FreeSurfer's does.

Part 8 (§56 to §63, 2-D images):

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| iial | 221 | 214 / 7 / 0 / 0 / 0 / **0** | 156 / 7 / 0 / 3 / 55 / **0** | 199 / 22 / 0 / 0 / 0 / **0** | 142 / 22 / 0 / 0 / 57 / **0** |
| iimg | 600 | 594 / 6 / 0 / 0 / 0 / **0** | 452 / 6 / 0 / 41 / 101 / **0** | 592 / 7 / 0 / 1 / 0 / **0** | 448 / 7 / 0 / 45 / 100 / **0** |
| iscl | 600 | 581 / 10 / 0 / 9 / 0 / **0** | 245 / 10 / 0 / 53 / 292 / **0** | 591 / 2 / 0 / 7 / 0 / **0** | 247 / 2 / 0 / 66 / 285 / **0** |
| ired | 400 | 364 / 16 / 0 / 20 / 0 / **0** | 334 / 16 / 0 / 50 / 0 / **0** | 342 / 39 / 0 / 19 / 0 / **0** | 305 / 39 / 0 / 56 / 0 / **0** |
| irules8 | 129 | 128 / 0 / 0 / 1 / 0 / **0** | 48 / 0 / 0 / 1 / 80 / **0** | 128 / 0 / 0 / 1 / 0 / **0** | 48 / 0 / 0 / 1 / 80 / **0** |
| all | 1,950 | 1,881 / 39 / 0 / 30 / 0 / **0** | 1,235 / 39 / 0 / 148 / 528 / **0** | 1,852 / 70 / 0 / 28 / 0 / **0** | 1,190 / 70 / 0 / 168 / 522 / **0** |

None unexplained in either mode with either seed (nor with seeds 101, 202 and 303, nor on 723 own lines: every pair of
formats scaled up and down by six scales, every format in every function that names one, reductions and convolutions
along each axis). One correction seed 13 found, not in the spec's text: an integer pixel converted to a float is unsigned.
FreeSurfer did not finish on images given a buffer shorter than their frames (FS-405).

Part 9 (§65 to §73, text colour tables):

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| icra | 464 | 432 / 32 / 0 / 0 / 0 / **0** | 288 / 32 / 0 / 81 / 63 / **0** | 426 / 38 / 0 / 0 / 0 / **0** | 283 / 38 / 0 / 83 / 60 / **0** |
| ictq | 300 | 300 / 0 / 0 / 0 / 0 / **0** | 84 / 0 / 0 / 0 / 216 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 112 / 0 / 0 / 0 / 188 / **0** |
| ictw | 300 | 300 / 0 / 0 / 0 / 0 / **0** | 208 / 0 / 0 / 0 / 92 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 228 / 0 / 0 / 0 / 72 / **0** |
| ictr | 300 | 290 / 10 / 0 / 0 / 0 / **0** | 288 / 10 / 0 / 0 / 2 / **0** | 291 / 9 / 0 / 0 / 0 / **0** | 291 / 9 / 0 / 0 / 0 / **0** |
| irules9 | 99 | 69 / 25 / 0 / 2 / 2 / **1** | 45 / 25 / 0 / 7 / 21 / **1** | 69 / 25 / 0 / 2 / 2 / **1** | 45 / 25 / 0 / 7 / 21 / **1** |
| all | 1,463 | 1,391 / 67 / 0 / 2 / 2 / **1** | 913 / 67 / 0 / 88 / 394 / **1** | 1,386 / 72 / 0 / 2 / 2 / **1** | 959 / 72 / 0 / 90 / 341 / **1** |

One line unexplained, the same in all four runs: `irules9`'s `CTABalloc` of 2^20 places, which the probe's 1 GiB of address
space ends (`could not allocate entry for structure 982407`); the candidate has the memory and gives the table, as the
spec's §69 says. Every other line is identical or allowed (`icra`, `ictq`, `ictw` and `ictr` with seeds 101, 202, 303 and
404 too, and on 61 own lines but the tissue-type numbers above 2^24). FreeSurfer did not finish on FS-413's, FS-414's,
FS-416's and FS-417's crashes.

## Results (2026-12-22, relay 3 of the third chain: parts 13, 14 and 15, and §84 and §88, seeds 7 and 13)

The same probe (`9db96aec...`), one loop at a time in each work folder. The columns as above.

MGH and MGZ volumes written (§90, §91), and volumes written by name, by type and by frame (§84, §88; `imwrw` and `imwfw`
through the MGH writer):

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| imgw | 500 | 469 / 30 / 0 / 1 / 0 / **0** | 104 / 30 / 0 / 1 / 365 / **0** | 483 / 17 / 0 / 0 / 0 / **0** | 148 / 17 / 0 / 0 / 335 / **0** |
| itgw | 300 | 287 / 10 / 0 / 3 / 0 / **0** | 254 / 10 / 0 / 3 / 33 / **0** | 286 / 11 / 0 / 3 / 0 / **0** | 247 / 11 / 0 / 3 / 39 / **0** |
| irules13 | 360 | 339 / 19 / 0 / 2 / 0 / **0** | 233 / 19 / 0 / 2 / 106 / **0** | 339 / 19 / 0 / 2 / 0 / **0** | 233 / 19 / 0 / 2 / 106 / **0** |
| imwr | 400 | 400 / 0 / 0 / 0 / 0 / **0** | 0 / 0 / 0 / 0 / 400 / **0** | 400 / 0 / 0 / 0 / 0 / **0** | 0 / 0 / 0 / 0 / 400 / **0** |
| imwrw | 200 | 200 / 0 / 0 / 0 / 0 / **0** | 135 / 0 / 0 / 0 / 65 / **0** | 200 / 0 / 0 / 0 / 0 / **0** | 148 / 0 / 0 / 0 / 52 / **0** |
| imwf | 200 | 200 / 0 / 0 / 0 / 0 / **0** | 0 / 0 / 0 / 0 / 200 / **0** | 200 / 0 / 0 / 0 / 0 / **0** | 0 / 0 / 0 / 0 / 200 / **0** |
| imwfw | 150 | 150 / 0 / 0 / 0 / 0 / **0** | 62 / 0 / 0 / 0 / 88 / **0** | 150 / 0 / 0 / 0 / 0 / **0** | 57 / 0 / 0 / 0 / 93 / **0** |
| all | 2,110 | 2,045 / 59 / 0 / 6 / 0 / **0** | 788 / 59 / 0 / 6 / 1,257 / **0** | 2,058 / 47 / 0 / 5 / 0 / **0** | 833 / 47 / 0 / 5 / 1,225 / **0** |

None unexplained in either mode with either seed (nor with seeds 101 and 202). Of part 11's and part 12's fixed groups,
`irules11`'s 49 calls of `MRIwrite` and `MRIwriteType` (47 identical, FS-432's two ended by FreeSurfer) and `irules12`'s 14
of `MRIwriteFrame` show no difference either; their other calls (point sets, labels) belong to §85 and §87, not built yet. FreeSurfer did
not finish on volumes without voxels (FS-58), 3 x 3 matrix tags (FS-181), frames the volume does not have (FS-444) and the
voxel block of volumes without slices (FS-445). A full disk (`/dev/full`), plain and compressed, fails at the same row and
with the same count of bytes as FreeSurfer's.

NIfTI files and pairs written (§93, §95):

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| inii | 400 | 383 / 15 / 0 / 2 / 0 / **0** | 212 / 15 / 0 / 2 / 171 / **0** | 385 / 15 / 0 / 0 / 0 / **0** | 176 / 15 / 0 / 0 / 209 / **0** |
| inif | 250 | 241 / 9 / 0 / 0 / 0 / **0** | 134 / 9 / 0 / 0 / 107 / **0** | 243 / 7 / 0 / 0 / 0 / **0** | 141 / 7 / 0 / 0 / 102 / **0** |
| irules14 | 287 | 265 / 21 / 0 / 1 / 0 / **0** | 201 / 21 / 0 / 1 / 64 / **0** | 265 / 21 / 0 / 1 / 0 / **0** | 201 / 21 / 0 / 1 / 64 / **0** |
| all | 937 | 889 / 45 / 0 / 3 / 0 / **0** | 547 / 45 / 0 / 3 / 342 / **0** | 893 / 43 / 0 / 1 / 0 / **0** | 518 / 43 / 0 / 1 / 375 / **0** |

None unexplained in either mode with either seed (nor with seeds 101, 202 and 303, nor on 56 own lines of direction cosines
with NaNs of distinct payloads, which show the order of the quaternion's terms).

NIfTI files and pairs read (§97, §98):

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| inir | 500 | 497 / 2 / 0 / 0 / 1 / **0** | 237 / 2 / 0 / 0 / 261 / **0** | 496 / 1 / 0 / 1 / 2 / **0** | 229 / 1 / 0 / 1 / 269 / **0** |
| inip | 300 | 300 / 0 / 0 / 0 / 0 / **0** | 155 / 0 / 0 / 0 / 145 / **0** | 299 / 0 / 0 / 0 / 0 / **1** | 141 / 0 / 0 / 0 / 159 / **0** |
| irules15 | 737 | 730 / 2 / 0 / 2 / 1 / **2** | 459 / 2 / 0 / 2 / 274 / **0** | 730 / 2 / 0 / 2 / 1 / **2** | 459 / 2 / 0 / 2 / 274 / **0** |
| all | 1,537 | 1,527 / 4 / 0 / 2 / 2 / **2** | 851 / 4 / 0 / 2 / 680 / **0** | 1,525 / 3 / 0 / 3 / 3 / **3** | 829 / 3 / 0 / 3 / 702 / **0** |

`irules15`'s two unexplained lines under `reproduce` are its two ANALYZE reads (`w/a.img` and `w/a.IMG` without a type; §101,
not built yet: the clean room refuses them with its own message, noted FS-01, so `fix` counts them as corrected). `inip`'s
line at seed 13 under `reproduce` (and one of `inir` at seed 202, none at seeds 101 and 303) is a big-endian header whose columns
come unswapped from `glmin` (FS-643): 50 million columns and more, which the probe's 1 GiB of address space ends and the
clean room's memory holds. 384 own lines of quaternions, voxel sizes and offsets with NaNs of distinct payloads: identical.

Every group of parts 1 to 9 again after these parts changed the streams' writers, seeds 7 and 13: as before (one line
unexplained, `irules9`'s, above); and part 6's new group `ireglta` (202 `.lta` registration files): none unexplained with
either seed. Of the fs.volume groups, `vmri2`, `vltaread`, `vtal`, `vlta54`, `vrules25`, `vconf` and `vgcopy` (seed 7, both
modes): none unexplained.

## Results (2026-12-22, relay 4 of the third chain: part 10, §85 and §87, seeds 7 and 13)

The same probe (`9db96aec...`), one loop at a time in each work folder. The columns as above.

Part 10 (§75 to §81: registration files, labels, control points, annotation tables, point sets):

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| ireg10 | 300 | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** |
| ilab | 400 | 400 / 0 / 0 / 0 / 0 / **0** | 113 / 0 / 0 / 3 / 284 / **0** | 399 / 1 / 0 / 0 / 0 / **0** | 130 / 1 / 0 / 4 / 265 / **0** |
| ilabw | 300 | 296 / 4 / 0 / 0 / 0 / **0** | 241 / 4 / 0 / 0 / 55 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 247 / 0 / 0 / 0 / 53 / **0** |
| ictl | 300 | 300 / 0 / 0 / 0 / 0 / **0** | 192 / 0 / 0 / 1 / 107 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 178 / 0 / 0 / 0 / 122 / **0** |
| iatb | 300 | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** |
| irules10 | 55 | 47 / 7 / 0 / 0 / 1 / **0** | 31 / 7 / 0 / 0 / 17 / **0** | 47 / 7 / 0 / 0 / 1 / **0** | 31 / 7 / 0 / 0 / 17 / **0** |
| all | 1,655 | 1,643 / 11 / 0 / 0 / 1 / **0** | 1,177 / 11 / 0 / 4 / 463 / **0** | 1,646 / 8 / 0 / 0 / 1 / **0** | 1,186 / 8 / 0 / 4 / 457 / **0** |

Part 11's point sets (§85) and part 12's label coordinates (§87), with the fixed groups of parts 11 and 12 whole:

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| ilps | 300 | 300 / 0 / 0 / 0 / 0 / **0** | 181 / 119 / 0 / 0 / 0 / **0** | 300 / 0 / 0 / 0 / 0 / **0** | 185 / 115 / 0 / 0 / 0 / **0** |
| irules11 | 81 | 79 / 2 / 0 / 0 / 0 / **0** | 6 / 28 / 0 / 0 / 47 / **0** | 79 / 2 / 0 / 0 / 0 / **0** | 6 / 28 / 0 / 0 / 47 / **0** |
| ilcv | 500 | 490 / 0 / 0 / 5 / 5 / **0** | 344 / 0 / 0 / 5 / 151 / **0** | 485 / 0 / 0 / 9 / 6 / **0** | 327 / 0 / 0 / 9 / 164 / **0** |
| irules12 | 188 | 180 / 0 / 0 / 8 / 0 / **0** | 118 / 0 / 0 / 8 / 62 / **0** | 180 / 0 / 0 / 8 / 0 / **0** | 118 / 0 / 0 / 8 / 62 / **0** |
| all | 1,069 | 1,049 / 2 / 0 / 13 / 5 / **0** | 649 / 147 / 0 / 13 / 260 / **0** | 1,044 / 2 / 0 / 17 / 6 / **0** | 636 / 143 / 0 / 17 / 273 / **0** |

None unexplained in either mode with either seed (nor with seeds 101 and 202, nor on 204 own lines: labels whose lines
are cut by the reader's buffer or hold numbers of every spelling, fill values no `float` holds, points a few 2^-24 apart).
FreeSurfer did not finish on FS-423, FS-424, FS-427 to FS-432; where it ends by an exception (FS-433) the clean
room's `reproduce` prints its two lines and ends with an abort's status, which the candidate prints as the probe's `CRASH 6`.

Every group of parts 1 to 9 and 13 to 15 again, seeds 7 and 13, after the changes below: as before (`irules9`'s line, `irules15`'s
two and `inip`'s one, above). Which groups would have shown relay 3's three corrections of earlier parts: the 64-bit
`mri_reshape` only a volume of type 2 of more than one row (no fs.volume group has one; `irules14`'s two ico7 lines do);
`nan_inf_check`'s newline only a line that prints that message (`inir`: two at seed 7, one at seed 13; none in `imgh`, `irules6` and
`irules15`); the cleared `errno` only `irules15`'s name of no known format (the 26 such lines of `imgh` and `irules6` at seed 7 do not
show it).

**No notice for an ordinary file** (asked by the volume programs' clean room): FS-76 is noted only for the header of a
compressed volume without voxels (FreeSurfer reads every other one, data of whole 1,024-byte pieces included: observed),
FS-167 and FS-49 no longer where the file ends inside a tag's number, which is not used then. `TAGread` with a negative length
now sets the error flag and `errno` 14 as FreeSurfer's (the system refuses a read past the address space), which those notices
had hidden: `itags` compares it.

## Results (2026-12-22, relay 5 of the third chain: a volume's voxels on several threads)

No new part of the spec: the reading and writing of voxels (`src/io/pargz.rs`, `quickgz.rs`) on `Process::set_io_threads` threads, 1 by default.
All 73 groups of parts 1 to 15 again on the probe `9db96aec...`, seeds 7 and 13, both modes (55,000 calls a seed): every count of every group as
in relay 4 (unexplained: `irules9`'s line, `irules15`'s two and `inip`'s one, above). At the relay's end, with the amended `compare.py` of parts 30 and
31: 54,998 calls a seed, `irules15`'s two ANALYZE reads alone unexplained. The groups' volumes are too small for threads (under a
megabyte); so recon-all's own volumes: the probe's lines for `orig`, `brain`, `T1`, `nu`, `norm`, `wm`, `aseg` and a float volume (62 calls,
voxels, headers and tags) the same on 1, 4 and 7 threads. `time same`: 260 volumes of the recordings and of fMRIPrep's runs the same on 1, 2, 3
and 5 threads (all 780 threaded reads without falling back to one), recon-all's 43 written as `.mgz`, `.nii.gz`, `.mgh` and `.nii` the same files
on 1, 2, 3 and 8. FreeSurfer's library reads the files written on four threads.

**One more kind of memory line** (the orchestrator's check of relay 4, seed 505): `imgh`'s volume of type 99, a type without a size, cut after its
header and read with `FS_SKIP_TAGS=1` (`mgr 0 -3`): FreeSurfer's flip angle there is a number it never wrote (the 36th value of the line: a stack
address's bytes in one session, the line's own text in another, the same in every run of a session); the clean room gives 0. `again.py` cannot
see that one, as it does not vary with the addresses; it sees `inir`'s of the same seed.

## Results (2026-12-22, relay 5 of the third chain: parts 30 and 31, §134 and §136, and the labels' names)

The probe `9b476642...` (built with parts 16, 30, 31 and 33's commands), the columns as above:

| Group | Calls | reproduce, seed 7 | fix, seed 7 | reproduce, seed 13 | fix, seed 13 |
|---|---|---|---|---|---|
| irea | 400 | 377 / 18 / 0 / 0 / 5 / **0** | 104 / 18 / 0 / 0 / 278 / **0** | 382 / 16 / 0 / 0 / 2 / **0** | 104 / 16 / 0 / 0 / 280 / **0** |
| irnn | 200 | 200 / 0 / 0 / 0 / 0 / **0** | 120 / 0 / 0 / 0 / 80 / **0** | 200 / 0 / 0 / 0 / 0 / **0** | 116 / 0 / 0 / 0 / 84 / **0** |
| irules30 | 99 | 97 / 2 / 0 / 0 / 0 / **0** | 14 / 2 / 0 / 0 / 83 / **0** | 97 / 2 / 0 / 0 / 0 / **0** | 14 / 2 / 0 / 0 / 83 / **0** |
| icnf | 500 | 500 / 0 / 0 / 0 / 0 / **0** | 414 / 0 / 0 / 0 / 86 / **0** | 500 / 0 / 0 / 0 / 0 / **0** | 408 / 0 / 0 / 0 / 92 / **0** |
| irules31 | 125 | 124 / 0 / 0 / 1 / 0 / **0** | 113 / 0 / 0 / 1 / 11 / **0** | 124 / 0 / 0 / 1 / 0 / **0** | 113 / 0 / 0 / 1 / 11 / **0** |
| icma | 20 | 20 / 0 / 0 / 0 / 0 / **0** | 20 / 0 / 0 / 0 / 0 / **0** | 20 / 0 / 0 / 0 / 0 / **0** | 20 / 0 / 0 / 0 / 0 / **0** |
| all | 1,344 | 1,318 / 20 / 0 / 1 / 5 / **0** | 785 / 20 / 0 / 1 / 538 / **0** | 1,323 / 18 / 0 / 1 / 2 / **0** | 775 / 18 / 0 / 1 / 550 / **0** |

None unexplained with seeds 101 and 202 either. FreeSurfer did not finish on `mrx` with a frame of -2 (FS-1489) and on frame counts no memory holds
in the guard runs; the memory line is the 1,001st command line (FS-842). `mrr` prints `Gerror`, which `mrd` does not: the earlier groups' files
read again through it, 1,422 lines of `imgh`, `irules6`, `inir`, `inip` and `irules15` and their 898 NIfTI pairs by type, showed three wrong
codes in earlier parts (corrected: `docs/findings/fs-io-clean-room.md`).

## Results (2026-12-23, relay 6 of the third chain: ANALYZE, COR, bshort and bfloat volumes, GCA morphs)

Every group of the loop (89 groups, 33,334 calls a seed) again with the seeds 7, 13 and 101 (on two, two and three threads) in both modes.
Counts: identical / FreeSurfer did not finish / neither finished / memory / defect corrected / unexplained.

| Seed | reproduce | fix |
|---|---|---|
| 7 | 30,568 / 1,116 / 0 / 963 / 632 / **55** | 21,206 / 1,272 / 0 / 1,685 / 9,171 / **0** |
| 13 | 30,575 / 1,141 / 0 / 931 / 621 / **66** | 21,065 / 1,293 / 0 / 1,691 / 9,285 / **0** |
| 101 | 30,551 / 1,073 / 0 / 1,016 / 623 / **71** | 21,136 / 1,226 / 0 / 1,763 / 9,209 / **0** |

The unexplained lines are the morphs' frames below and one line of `imat4` with the seed 101: a version 4 `.mat` file whose name length is -1. It is
corrected (FS-1720, `../../../docs/findings/fs-io-clean-room.md`) and has a fixed group of its own, `ioseeds` (`seed_lines.txt` beside the open loop, 7 calls), which every seed runs; after the
correction `ioseeds`, `imat4`, `imat5`, `imatz` and `irules5` have none with the three seeds in both modes. `irules15`'s two ANALYZE reads, open
since relay 3, are identical.

**Part 16 (§101, §102, ANALYZE):**

| Group | Calls | Seed | reproduce | fix |
|---|---|---|---|---|
| iana | 600 | 7 | 559 / 37 / 0 / 4 / 0 / **0** | 403 / 37 / 0 / 39 / 121 / **0** |
|  | 600 | 13 | 565 / 24 / 0 / 11 / 0 / **0** | 390 / 24 / 0 / 57 / 129 / **0** |
|  | 600 | 101 | 575 / 17 / 0 / 8 / 0 / **0** | 405 / 17 / 0 / 54 / 124 / **0** |
| ianw | 400 | 7 | 384 / 16 / 0 / 0 / 0 / **0** | 244 / 16 / 0 / 0 / 140 / **0** |
|  | 400 | 13 | 390 / 10 / 0 / 0 / 0 / **0** | 222 / 10 / 0 / 0 / 168 / **0** |
|  | 400 | 101 | 390 / 10 / 0 / 0 / 0 / **0** | 241 / 10 / 0 / 0 / 149 / **0** |
| irules16 | 627 | 7 | 590 / 33 / 0 / 4 / 0 / **0** | 465 / 40 / 0 / 30 / 92 / **0** |
|  | 627 | 13 | 590 / 33 / 0 / 4 / 0 / **0** | 465 / 40 / 0 / 30 / 92 / **0** |
|  | 627 | 101 | 590 / 33 / 0 / 4 / 0 / **0** | 465 / 40 / 0 / 30 / 92 / **0** |
| all | 1,627 | 7 | 1,533 / 86 / 0 / 8 / 0 / **0** | 1,112 / 93 / 0 / 69 / 353 / **0** |
|  | 1,627 | 13 | 1,545 / 67 / 0 / 15 / 0 / **0** | 1,077 / 74 / 0 / 87 / 389 / **0** |
|  | 1,627 | 101 | 1,555 / 60 / 0 / 12 / 0 / **0** | 1,111 / 67 / 0 / 84 / 365 / **0** |

**Part 19 (§104, §105, COR, bshort and bfloat volumes):**

| Group | Calls | Seed | reproduce | fix |
|---|---|---|---|---|
| icor | 360 | 7 | 357 / 0 / 0 / 0 / 3 / **0** | 225 / 0 / 0 / 2 / 133 / **0** |
|  | 360 | 13 | 357 / 0 / 0 / 0 / 3 / **0** | 219 / 0 / 0 / 5 / 136 / **0** |
|  | 360 | 101 | 352 / 0 / 0 / 0 / 8 / **0** | 228 / 0 / 0 / 0 / 132 / **0** |
| ibvl | 360 | 7 | 359 / 0 / 0 / 1 / 0 / **0** | 296 / 0 / 0 / 2 / 62 / **0** |
|  | 360 | 13 | 358 / 0 / 0 / 2 / 0 / **0** | 272 / 0 / 0 / 5 / 83 / **0** |
|  | 360 | 101 | 358 / 0 / 0 / 2 / 0 / **0** | 291 / 0 / 0 / 2 / 67 / **0** |
| iwcb | 400 | 7 | 349 / 51 / 0 / 0 / 0 / **0** | 68 / 51 / 0 / 16 / 265 / **0** |
|  | 400 | 13 | 352 / 48 / 0 / 0 / 0 / **0** | 84 / 48 / 0 / 9 / 259 / **0** |
|  | 400 | 101 | 358 / 42 / 0 / 0 / 0 / **0** | 79 / 42 / 0 / 8 / 271 / **0** |
| irules19 | 661 | 7 | 650 / 3 / 0 / 8 / 0 / **0** | 421 / 3 / 0 / 14 / 223 / **0** |
|  | 661 | 13 | 650 / 3 / 0 / 8 / 0 / **0** | 421 / 3 / 0 / 14 / 223 / **0** |
|  | 661 | 101 | 650 / 3 / 0 / 8 / 0 / **0** | 421 / 3 / 0 / 14 / 223 / **0** |
| all | 1,781 | 7 | 1,715 / 54 / 0 / 9 / 3 / **0** | 1,010 / 54 / 0 / 34 / 683 / **0** |
|  | 1,781 | 13 | 1,717 / 51 / 0 / 10 / 3 / **0** | 996 / 51 / 0 / 33 / 701 / **0** |
|  | 1,781 | 101 | 1,718 / 45 / 0 / 10 / 8 / **0** | 1,019 / 45 / 0 / 24 / 693 / **0** |

**Part 33 (§142, GCA morphs read as volumes):**

| Group | Calls | Seed | reproduce | fix |
|---|---|---|---|---|
| im3z | 400 | 7 | 360 / 0 / 0 / 5 / 35 / **0** | 291 / 0 / 0 / 5 / 104 / **0** |
|  | 400 | 13 | 357 / 0 / 0 / 2 / 41 / **0** | 291 / 0 / 0 / 2 / 107 / **0** |
|  | 400 | 101 | 345 / 0 / 0 / 5 / 50 / **0** | 284 / 0 / 0 / 5 / 111 / **0** |
| iwrp | 200 | 7 | 199 / 0 / 0 / 1 / 0 / **0** | 170 / 0 / 0 / 1 / 29 / **0** |
|  | 200 | 13 | 199 / 0 / 0 / 0 / 1 / **0** | 167 / 0 / 0 / 1 / 32 / **0** |
|  | 200 | 101 | 199 / 0 / 0 / 1 / 0 / **0** | 167 / 0 / 0 / 1 / 32 / **0** |
| irules33 | 483 | 7 | 460 / 0 / 0 / 14 / 8 / **1** | 378 / 0 / 0 / 14 / 91 / **0** |
|  | 483 | 13 | 460 / 0 / 0 / 14 / 8 / **1** | 378 / 0 / 0 / 14 / 91 / **0** |
|  | 483 | 101 | 460 / 0 / 0 / 14 / 8 / **1** | 378 / 0 / 0 / 14 / 91 / **0** |

(Relay 7, 2026-12-23: the frames 7, 8 and 9, a node's coordinates carried onto the image through fs.filter's Voronoi diagram and soap bubble; the seed 909 gives none unexplained but
the same line either.) The one unexplained line of `irules33` is where FreeSurfer stops at its licence check, which larmorx does not make. The golden groups `ana16`, `cor19` and
`morph33` (460 lines) were compared with the probe as well: no other difference but FreeSurfer's crashes and one line of memory contents.

**Parts 32 and 40 (§138, §140, §160: a volume's axes and dimensions reordered, a label's overlap; relay 8, the probe of 2026-12-22):**

| Group | Calls | Seed | reproduce | fix |
|---|---|---|---|---|
| ireo | 240 | 7 | 238 / 0 / 0 / 1 / 1 / **0** | 169 / 0 / 0 / 1 / 70 / **0** |
|  | 240 | 13 | 240 / 0 / 0 / 0 / 0 / **0** | 146 / 0 / 0 / 0 / 94 / **0** |
|  | 240 | 101 | 239 / 0 / 0 / 1 / 0 / **0** | 154 / 0 / 0 / 1 / 85 / **0** |
| iro4 | 120 | 7 | 120 / 0 / 0 / 0 / 0 / **0** | 102 / 0 / 0 / 0 / 18 / **0** |
|  | 120 | 13 | 120 / 0 / 0 / 0 / 0 / **0** | 106 / 0 / 0 / 0 / 14 / **0** |
|  | 120 | 101 | 120 / 0 / 0 / 0 / 0 / **0** | 88 / 0 / 0 / 0 / 32 / **0** |
| irules32 | 170 | 7, 13 | 164 / 2 / 0 / 4 / 0 / **0** | 147 / 2 / 0 / 4 / 17 / **0** |

**Parts 34, 36, 38 and 39 (§144 to §158, transforms: linear arrays and GCA morphs)**, relays 8 and 9. Each cell: identical / a corrected defect noted (in
`reproduce`: a defect allowed in both modes) / memory lines and crashes / the bytes after a name's end / unexplained.

| Group | Calls | Seed | reproduce | fix |
|---|---|---|---|---|
| itrl | 400 | 7 | 370 / 1 / 24 / 5 / **0** | 181 / 190 / 25 / 4 / **0** |
|  | | 13 | 373 / 1 / 24 / 2 / **0** | 184 / 190 / 24 / 2 / **0** |
|  | | 101 | 366 / 0 / 23 / 11 / **0** | 187 / 181 / 23 / 9 / **0** |
| itrm | 400 | 7 | 373 / 0 / 27 / 0 / **0** | 202 / 166 / 32 / 0 / **0** |
|  | | 13 | 377 / 0 / 23 / 0 / **0** | 215 / 160 / 25 / 0 / **0** |
|  | | 101 | 372 / 0 / 28 / 0 / **0** | 216 / 152 / 32 / 0 / **0** |
| itrc | 200 | 7, 13, 101 | all identical | 133, 150, 153 / 67, 50, 47 / 0 / 0 / **0** |
| igcw | 400 | 7, 13, 101 | all identical | 307, 309, 306 / 93, 91, 94 / 0 / 0 / **0** |
| irules34 | 800 | any | 759 / 0 / 34 / 7 / **0** | 574 / 185 / 34 / 7 / **0** |

"The bytes after a name's end": the probe prints a geometry's 1,024-byte name field; where a shorter name was copied over a longer one FreeSurfer keeps the
rest of the older one after the name's NUL. A morph's geometries keep them, as its file holds 512 of them; a linear array's keep the name alone (every such line is an
array taken to voxels by volumes without a name): no file of an array holds those bytes. `compare.py` counts these lines as unexplained.

**A head's morph** (`talairach.m3z` of a recorded head, 128 nodes a side, over its `nu.mgz`): the volume taken onto the atlas and back onto the image is FreeSurfer's
`mri_convert -at` and `-ait`, every byte of the header, the voxels and what follows them. `fs-io-candidate time morph <n> <morph> <volume>` gives the times.

**What an allowance may hide:** a line where the candidate notes a defect that is allowed in both modes is not compared further. Of all modules' such lines at seed 7
(fs.io, fs.maths, fs.mri, fs.volume), those that are neither memory nor a crash were read one by one (relay 9): one group was a real difference, the cubic
B-spline onto the atlas (interpolation 5), built since.

**A surface's value files (§119)**, `lh.thickness` and its like read by `mri_read`: 68 calls of our own (whole, cut, of two values a vertex, the older format, a
missing file, a folder, frame lists) and the golden group `values24`: identical in `reproduce` but for four lines whose number FreeSurfer takes from memory (FS-49).

A recorded head's `talairach.m3z` (128 nodes a side): the displacements and the fields 3, 7, 9, 16, 19 and 24 are FreeSurfer's, bit for bit, on 1 and 4 threads (the first of them on 8 too).

## Golden cases, defect tests, speed

- **ANALYZE, COR, bvolumes, morphs** (relay 6 of the third chain): `golden_io` grows by 6 SHA-256 over 3 groups (`ana16`, `cor19`, `morph33`);
  `defects_io16` (8 tests), `defects_io19` (6) and `defects_io33` (5): each defect in both modes, the lines of a diagnostic level above 0, `register.dat`,
  a full disk, a grid no memory holds, damaged compressed data, every field of a morph on 1, 3 and 4 threads. First estimates (the best of three runs beside other
  work, a load of 18 to 43 on 32 threads; the whole call with the probe's hash of the voxels; FreeSurfer uses one thread):

  | Read | FreeSurfer's library, 1 thread | larmorx, 1 thread | 8 threads | peak memory, both |
  |---|---|---|---|---|
  | a head's `talairach.m3z` | 3.14 s | 0.57 s | 0.35 s | 556 and 150 MiB |
  | the same, one field (`#16`, the Jacobian) | 3.16 s | 0.48 s | 0.42 s | 539 and 150 MiB |
  | ANALYZE, 256 cubed, big-endian shorts | 0.10 s | 0.06 s | 0.07 s | 36 and 36 MiB |
  | the same with a scale factor | 1.06 s | 0.16 s | 0.18 s | 100 and 100 MiB |
  | a COR folder of 256 slices | 0.07 s | 0.03 s | 0.03 s | 19 and 20 MiB |

- **Parts 30 and 31, the labels' names** (relay 5 of the third chain): `golden_io` grows by 2 SHA-256 over 1 group (`read30`: 246 calls, on the probe
  245 identical and one of FS-1489's crashes); `cargo test -p larmorx-fs-core --test defects_io30` (7 tests: the four defects in both modes, the first
  voxel of the walk on 1, 3 and 8 threads, volumes of the four formats read whole by name and by pattern). The search for non-finite voxels
  passes over a volume in the processor's vectors, on `set_io_threads` threads.
- **The volume programs' requests** (relay 5): `mri_crop_to_fov` in memory order, 460 ms before and 9 to 21 ms now for a 256 cubed volume;
  `mri_extract_into` by rows and without its two copies of the volumes, 2 to 12 ms (first estimates, one thread); the groups of fs.volume that show
  them as before (`../freesurfer-cleanroom-seeds/README.md`). A tag whose length no memory holds (2^40 bytes or more) now ends the
  program as FreeSurfer's does: `itags`, `ifst`, `itag6`, `imgh`, `irules2` and `irules6` with seeds 7 and 13 none unexplained; two golden hashes changed
  (`mgh6`: seven lines, on the probe six the same and one of FS-256's crashes).
- **Voxels on several threads** (relay 5 of the third chain): `cargo test -p larmorx-fs-core --test io_threads` (4 tests: every voxel type in the four
  formats, NIfTI data of nine types in both byte orders, scaled or not, files cut, damaged, joined or continued, a full disk: volumes, files,
  messages, `errno` and notices as on one thread) and the unit tests of `pargz.rs`, `gz.rs` and `quickgz.rs` (streams of nine levels,
  blocks within the voxels that are no beginnings, runs longer than what is held, numbers cut by the chunks, 40 files with one bit
  changed). Milliseconds of one call, the best seen beside other work (a load of 24 to 39 on 32 threads: first estimates; FreeSurfer uses one thread):

  | | FreeSurfer, 1 thread: the probe's whole line, its hash of the voxels with it | 1 thread, the call | 4 threads | 8 threads |
  |---|---|---|---|---|
  | `.mgz` read: `orig` | 87 | 30 | 13 | 10 |
  | the same: `T1` | | 22 | 14 | 9 |
  | the same: `brain` | 67 | 8.7 | 5.2 | 4.9 |
  | the same: a float volume (N4's) | 424 | 131 | 46 | 31 |
  | the same: `aseg` | | 41 | 17 | 16 |
  | `.mgh`, `.nii` of 67 MB read | | 64, 44 | 23, 16 | 16, 10 |
  | `.mgz` written: `orig` | (zlib alone) 655 | 123 | 39 | 24 |
  | the same: the float volume | (zlib alone) 1,745 | 575 | 180 | 187 |
  | the same: `brain`, `aseg` | (zlib alone, `brain`) 112 | 24, 74 | 16, 30 | 11, 34 |

  Peak memory of a whole call, KiB, at 1, 4 and 8 threads: `orig` read 20,992, 29,184 and 30,976 (FreeSurfer 20,480; allowed 30,720), the float
  volume read 70,144, 79,104 and 83,456 (69,376; 84,505), written 71,168, 73,984 and 77,436.

- Part 10, §85 and §87 (relay 4 of the third chain): `golden_io` grows by 2 SHA-256 over 1 group (`lab10`: 279 calls of every
  command, on the probe 275 identical and FS-424's and FS-429's four); six earlier hashes changed (`tags`, `fst`, `mgh6`: notices
  only, proved line by line). `cargo test -p larmorx-fs-core --test defects_labels10` (10 tests: every defect of §82.4, §86.4 and
  §89.4 that these functions show, in both modes, 40,000 points written and read back, the duplicates against every pair of points, the
  creation time) and `--test quiet_files` (3 tests: ordinary volumes give no notice, large compressed ones the same file for
  every thread count, a header's tags from the file's end). CPU seconds at one thread on both sides (`cpu.sh`, the best of
  five, the batch's text parsed and the label printed on both sides): b32 a label of 150,000 points read 0.21 against 0.38
  (the call alone 12 ms), b33 100,000 points written 0.06 against 0.20, b34 and b35 the duplicates of 30,000 points with and
  without vertices 0.02 against 0.28 and 0.48 (one pass over the points where FreeSurfer compares every pair), b36 100,000 points
  converted to voxels 0.09 against 0.13.
  The earlier batches of compressed files again, by default, each case's own compression included on both sides: b17 1.03 against
  1.49, b26 0.51 against 1.30, b28 0.49 against 1.22, b31 1.38 against 1.75.
- **Reading and writing volumes** (relay 4; first estimates beside other work, a load of 35 on 32 threads; milliseconds at one
  thread on both sides; the files are recon-all's own, 256 cubed):

  | | FreeSurfer | before relay 4 | now |
  |---|---|---|---|
  | `.mgz` header with its scan parameters and tags: `orig` | 56 | 66 | 15 to 18 (another subject's: 1 to 13) |
  | the same: `nu`, `T1` | 54, 53 | | 1, under 1 |
  | the same: `norm`, `brainmask`, `wm`, `aseg` | 39, 39, 38, 147 | 34 (`brain`) | 6, 6, 3, 12 |
  | the same: a float volume (N4's) | 235 | 260 | 6 |
  | `.mgz` header alone (`mri_read_header_alone`) | none | | 0.05 to 0.13 |
  | `.mgz` read: `orig`, `brain`, the float volume | (zlib alone for `orig`: 54) | 58, 37, 310 | 34, 10, 152 |
  | `.mgz` written: `orig`, `brain`, the float volume | (zlib alone) 655, 112, 1,745 | 635, 100, 1,655 | 136, 20, 618 |

  How: `src/io/inflate.rs` (zlib-rs ahead of the reads, zlib's own rules where a file is odd), `src/io/tailgz.rs` (what follows the voxels
  from the file's compressed end), `src/io/quickgz.rs` (pieces of 1 MiB on `set_io_threads` threads).


- Parts 13 to 15 with §84 and §88 (relay 3 of the third chain): `golden_io` grows by 6 SHA-256 over 3 groups (`mgh13`: 180
  calls of the MGH writer, its tags alone, `MRIwrite`, `MRIwriteType` and `MRIwriteFrame`; `nii14`: 110 NIfTI files and pairs
  written; `nii15`: 200 read, of every data type in both byte orders, with extensions); the same 490 lines on the probe:
  478 identical, 12 FreeSurfer's crashes. `cargo test -p larmorx-fs-core --test defects_io13 --test defects_io15` (16 and
  16 tests: every defect of §86.4, §89.4, §92.4, §94.4 and §99.4 that these functions show, in both modes, files read back,
  volumes of more than 700,000 voxels, the ico7 surface's shape, more columns than 16 bits hold, a full disk, names past
  FreeSurfer's buffers, a debugging level's lines). CPU seconds at one thread on both sides (`cpu.sh`, the best of five, the
  batch's hexadecimal bytes parsed on both sides), ten times a volume of 88 x 88 x 88 floats, half of it random: b25 `.mgh`
  0.36 s against FreeSurfer's 0.93 s; b26 `.mgz` 0.66 against 1.32; b27 `.nii` 0.33 against 0.85; b28 `.nii.gz` 0.68 against
  1.24; and `niiRead` of 256 x 256 x 128 shorts: b29 0.35 against 0.76, b30 scaled 0.42 against 0.79, b31 compressed (the
  case's own compression included on both sides) 1.36 against 1.67. Peak memory of the whole call: b25 42 MiB against 51,
  b29 163 MiB against 256.


- Parts 7 to 9 (relay 2 of the third chain): `golden_io` grows by 6 SHA-256 over 3 groups (`bruk7`: parameter lines, the
  three files' readers, geometries with NaNs and infinities, studies of both word types and byte orders, the voxels'
  reader on six types; `img8`: 240 calls of the 13 image functions; `ctab9`: text tables, the default table, random
  colours, lookups, written tables, schemas and merges); `cargo test -p larmorx-fs-core --test defects_io7 --test
  defects_io8 --test defects_labels` (8, 10 and 10 tests: every defect of §55.4, §64.4 and §74.4 that shows, in both
  modes). CPU seconds at one thread on both sides (`cpu.sh`, the best of five, the batch's hexadecimal bytes parsed on
  both sides): b19 `brukerRead` of 256 x 256 x 128 short voxels 0.26 s against FreeSurfer's 0.65 s; b20 `ImageReduce` of
  2,048 x 2,048 floats 0.28 s against 0.55 s; b21 `ImageScaleUp` by 2 of 1,024 x 1,024 floats 0.08 s against 0.17 s; b23
  `CTABreadASCII` of 10,000 entries 0.02 s against 0.31 s (the duplicate names in one pass; FreeSurfer compares every
  pair); wall seconds (`run.sh`, the best of three) of b22, 1,500 entries, 0.007 s against 0.021 s, and b24, `CTABalloc`
  of 2,000 colours, 0.007 s against 0.016 s. Peak memory of the whole call (the batch's text included on both sides): b19
  163 MiB against 256 MiB, b20 163 against 192, b23 10 against 17.

- Part 5's readers and part 6 (relay 1 of the third chain): `golden_io` grows by 6 SHA-256 over 3 groups (`mat5r`: 220
  version 4, 5 and compressed `.mat` files through every reader; `mgh6`: 160 MGH and MGZ volumes of every type with
  frames, scan parameters and tags, whole, by frame and by header; `reg6`: 120 `.xfm` and `register.dat` files);
  `cargo test -p larmorx-fs-core --test defects_io5r --test defects_io6` (9 and 9 tests: FS-230 to FS-251 and FS-76,
  FS-167, FS-249, FS-253 to FS-258, FS-1485 in both modes, columns longer than a block, 3,000 files read in one
  program, names past FreeSurfer's buffers, `FS_MGZIO_TIMING`). CPU seconds at one thread on both sides (`cpu.sh`,
  the best of five, the batch's hexadecimal bytes parsed on both sides): b16 `MatlabRead2` of 2,048 x 1,024 doubles
  0.24 s against FreeSurfer's 0.58 s; b17 `mghRead` of a compressed 256 x 256 x 256 volume of bytes 0.85 s against
  1.27 s (the case's own compression included on both sides); b18 of a plain 160 x 160 x 160 volume of floats 0.26 s
  against 0.68 s.

- Part 5's first two sections (relay 1 of the third chain): `golden_io` grows by 2 SHA-256 over 1 group (`mat5w`:
  the mosaic conversions with whole and odd tilings and FS-229's sizes, `CheckMosaic`, `Matlab_Install_printf`, the
  writers of real and complex matrices and float arrays of -1 to 3 rows and columns into `o.mat` or a missing
  folder); `cargo test -p larmorx-fs-core --test defects_io5` (5 tests: FS-229 in both modes, the mosaics'
  messages and bounds, `CheckMosaic`'s first and last lines, `MatFileWrite`'s layout, sizes and failures, FS-247
  in both modes). `speed/`'s batch b15 (`MatFileWrite` of a 512 x 512 float array), CPU seconds at one thread on
  both sides (`cpu.sh`, the best of five): 0.17 s against FreeSurfer's 0.24 s.

- Part 4 (relay 1 of the third chain): `golden_io` grows by 6 SHA-256 over 3 groups (`fmt4`: the format words,
  numbers and volume names; `ident4`: `mri_identify`, the format tests, the stem helpers and Bruker's check on case
  files made for each format, right, changed or cut, and folders; `dcm4`: the DICOM probe on part-10 files and bare
  data sets with Manufacturers of several representations, cut or not, with and without `FS_DICOM_DEBUG`); parts 1
  to 3's 28 hashes unchanged. `cargo test -p larmorx-fs-core --test defects_io4`: §33.4's defects in both modes and
  §33.5's cases (11 tests: names past every buffer, 3,000 short Signa files in one process, a case folder whose name
  holds a dot, the DICOM probe's kept answer and debugging lines, FS-227's and FS-228's Manufacturers). `speed/`'s
  batch b14 at one thread on both sides (FreeSurfer runs none of part 4 on threads): the DICOM probe (`IsDICOM`,
  `IsSiemensDICOM`, `mri_identify`) of a part-10 file of 30,000 elements 0.20 to 0.27 s against FreeSurfer's 0.21 to
  0.22 s in three passes on a loaded machine (load 34 on 32 threads), and in CPU seconds (`cpu.sh`, the best of
  five) 0.24 s against 0.24 s: the same, the time being CTN's three readings of the file (the main package's
  port, `larmorx_io::dicom`); one reading alone 0.08 s against 0.08 s.


- Part 3 (relay 26): `golden_io` grows by 6 SHA-256 over 3 groups (`npy`: NumPy's files of 0 to 5 dimensions,
  every type string read and others, both orders, other versions and alignments, keys missing, swapped or
  unknown, odd order values, cut or longer files, verbose, a missing name, a folder and a text file; `gii`: empty
  arrays added at every verbosity, values of every type, order and dimension count inside and around the
  extents, NaN and infinite floats as their bits; `dti`: b-value and gradient files of 0 to 4 columns and rows,
  names that cannot be written, pulse-sequence names, gradient-space changes with `Gdiag_no` 1); parts 1 and 2's
  22 hashes unchanged. `cargo test -p larmorx-fs-core --test defects_io3`: §24.4's defects in both modes and
  §24.5's cases (21 tests). `speed/`'s batches b10 to b13 at one thread on both sides (FreeSurfer runs none of
  part 3 on threads): a C-order `.npy` array of 64 x 64 x 64 floats read 0.049 s against FreeSurfer's 0.075 s, a
  Fortran-order one of big-endian floats 0.047 s against 0.073 s, 20,000 gradient rows written 0.047 s against
  0.063 s, 20,000 rows moved to the voxels' space 0.015 s against 0.021 s (whole calls, the probe's hexadecimal
  arguments and results included; every result identical).

- Part 2 (relay 25): `golden_io` grows by 8 SHA-256 over 4 groups (`tags`, `ctab`, `vgs`, `fst`: the writers and
  their readers on what they wrote, cut streams, odd lengths and names, the diagnostic bits); `cargo test -p
  larmorx-fs-core --test defects_io2`: §18.4's defects in both modes and §18.5's cases (12 tests); `speed/`'s
  batches b5 to b9 at one thread on both sides: a binary colour table of 50,000 entries read 0.078 s against
  FreeSurfer's 0.144 s (C stream) and 0.218 s against 0.274 s (compressed), 20,000 tags written 0.025 s
  against 0.031 s and read back 0.016 s against 0.020 s, a morph's 262,144 labels read 0.026 s against
  0.041 s.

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

`hidden.py` (2026-12-23) prints what the allowances of an open comparison hide: the lines that differ and pass only because the candidate noted a defect allowed in both modes,
the first of each kind, for a reader. Read so far with the seed 7: files, mathematics, images and volumes (relay 9: it found that interpolation 5 onto the atlas is a real cubic
B-spline), filters (relay 10: nothing but memory, 21 lines in 6 kinds, and two refusals).
