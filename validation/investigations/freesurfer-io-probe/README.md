# FreeSurfer 8.2.0's file helpers, as a black box (fs.io part 1)

The probe behind the **(observed)** marks and the validation plan (§9) of
[`specs/freesurfer-io.md`](../../../specs/freesurfer-io.md) for its part 1 (§1 to §9: the binary
readers and writers of one number on C streams and znz files, the file-name helpers and file tests,
the tab-separated tables, the byte swaps of a buffer, the zeroed allocation that ends the program).
**Open to the clean-room implementer of that spec**: the files here hold only calls of FreeSurfer's
functions (and of the C library's and zlib's) by name, the reading and printing of their arguments
and results, and a comparison loop; no FreeSurfer code, nothing written from its source. The
implementer runs the prebuilt probe (below) and the comparison loop; building the probe reads the unit
oracle's build tree, which is closed to FreeSurfer's clean-room implementers, so they never build it.
Later parts of the spec add their commands to the same probe.

| File | What it is |
|---|---|
| `fs_io_probe.cpp` | the probe: a batch of calls from a file, each in a child process of its own; its commands below |
| `build.sh` | builds it with the unit oracle's compiler (Ubuntu's GCC 8.4.0) and FreeSurfer's flags against `<workspace>/oracles/freesurfer-8.2.0-unit` (queue item 3.1-02): `build.sh <workspace> <output>` (the spec writer's or the orchestrator's step, not the implementer's) |
| `compare.py` | the comparison loop of the spec's §9: 7 groups of seeded cases and 2 of fixed cases (`irules1`, `irules1b`; 2,601 calls) for part 1, run on the probe (four times: plainly, plainly again in another process with the stack below each call zeroed, and in two guard runs, through the oracle-output cache) and on a candidate program that takes the same commands; `list`, `refs`, `compare` |

The prebuilt probe: `<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_io_probe`; its guard runs use
the fs.maths probe's guard allocator, `guard_malloc.so` beside it
([`../freesurfer-maths-probe/`](../freesurfer-maths-probe/README.md)). Its build (the larmorx commit,
the `build.sh`, the SHA-256) is recorded in that folder's `BUILD_INFO.txt` for the orchestrator's
check; the implementer only runs it (every other access to the unit oracle's folder, reading or hashing
a file in it included, counts as opening FreeSurfer's build tree).

## Running it

```sh
fs_io_probe batch <file>      # or - for standard input
```

Each line of the file is one call: `[@<seconds>] [+gdiagno=<n>] [+gdiag=<hex>] [+env=<NAME>=<value>]
<command> <arguments>`. Before the first call the probe makes the **fixture** (below) in the folder `fx`
of its working folder (an old `fx` is removed first) and works inside it; after the last call it removes `fx`
again (the working folder is left as it was found: the oracle-output cache stores nothing of it). Each call runs in a child
process of its own with an alarm of 2 seconds (`@` sets another), at most 1 GiB of address space (a
call that reads for ever ends when its memory runs out) and files of at most 64 MiB (a call that prints for
ever ends with signal 25); its line is `<result> | <standard output> <standard error>` (both as strings; a
text of more than 1 MiB as `bigtext<bytes>`), the result being what the command prints, or `EXIT <status>`
where the call ended the program (status 0 too: every finished call prints a result), `CRASH
<signal>`, `TIMEOUT`. `errno` is 0 before each call. `+gdiagno=<n>` sets FreeSurfer's diagnostic index
`Gdiag_no` to n and points its diagnostic stream at standard output (as a program's diagnostic set-up
does); without it `Gdiag_no` is -1. `+gdiag=<hex>` sets `Gdiag`. `+env=NAME=value` sets an environment
variable for that call. Standard error is byte-oriented before the call (as in a program that has
written to it). The loop's runs start from an environment of `PATH`, `LC_ALL=C` and
`OMP_NUM_THREADS=1` only.

## The fixture

| Name | What it is |
|---|---|
| `f` | a file of the 16 bytes `0123456789abcdef` |
| `d`, `d/i` | a folder holding the file `i` (one byte `i`) |
| `nr` | a file of 2 bytes that cannot be read (mode 0) |
| `ro`, `ro/x` | a folder that cannot be written (mode 0500) holding the file `x` |
| `ln`, `dln`, `bad` | symbolic links to `f`, to `d` and to the missing `nowhere` |

The commands' own files: `d.bin` (the data a reader reads), `o.bin` (what a writer wrote), `t.tsv` and
`o.tsv` (tables), all in `fx`. The loop runs as an ordinary user (not the administrator, for whom `nr`
and `ro` would be readable and writable).

## Encodings

| Kind | Form |
|---|---|
| string | `x` followed by the hex digits of its bytes, two per byte (`x612f62` is `a/b`; `x` alone is the empty string); `null` is no string |
| float, double, short | the hex digits of its bits, most significant first (8, 16 and 4 digits: `3f800000` is 1.0) |
| integer | decimal |
| an operation | `<name>` or `<name>:<value>` (one token) |

## Commands

The spec's sections in brackets.

| Command | Calls | Prints |
|---|---|---|
| `cread S op...` | `S` = a string: written to `d.bin`; or `@<name>`: a name of the fixture as it is. The file opened with `fopen(name, "rb")` (failing: `nofile` and `errno`, no operation made), then each operation in order on the stream: `r1` `fread1`, `r2` `fread2`, `r3` `fread3` (each into an `int` set to `0x7e7e7e7e` first), `r4` `fread4` (into a float set to 7), `ri` `freadInt`, `rl` `freadLong`, `rd` `freadDouble`, `rf` `freadFloat`, `rs` `freadShort`, `gf` `getf`, `xi:<bits>` `freadIntEx`, `xf:<bits>` `freadFloatEx`, `xd:<bits>` `freadDoubleEx`, `xs:<bits>` `freadShortEx` (the caller's variable set to the bits first) [§2] | for each operation its name, then: `r1` `r2` `r3` the count and the integer; `r4` the count and the float's bits; `ri` `rl` `rs` the integer; `rd` the double's bits, `rf` `gf` the float's bits; the `x` operations the count and the variable's bits; then `\|`, `ftell`, the end-of-file flag, the error flag (1/0) and `errno` |
| `zread m S op...` | the data file for a znz reader: `m` 0 plain (`S` written to `d.bin`), 1 compressed (`S` compressed by zlib's `gzwrite` at level 6 into `d.bin`), `1c<k>` compressed then its last k bytes cut, `1x<k>` compressed then its k-th byte from the end inverted (XOR 255), 2 plain and opened compressed; `S` = `@<name>`: a fixture name opened plain (`m` 0) or compressed (other `m`); `znzopen(name, "rb", compressed)` (failing: `nofile` and `errno`); then each operation: `z1` `znzread1`, `z2` `znzread2`, `z3` `znzread3` (into an `int` set to `0x7e7e7e7e`), `z4` `znzread4` (into a float set to 7), `zs` `znzreadShort`, `zi` `znzreadInt`, `zl` `znzreadLong`, `zd` `znzreadDouble`, `zf` `znzreadFloat`, `zxi:<bits>` `znzreadIntEx`, `zxf:<bits>` `znzreadFloatEx`, `zxd:<bits>` `znzreadDoubleEx`, `zxs:<bits>` `znzreadShortEx` [§3] | as `cread`'s, then `\|`, `znzeof` (1/0) and `errno` |
| `cwrite m op...` | `o.bin` opened with `fopen(..., "wb")` (`m` 0), or an empty `o.bin` opened for reading (`m` 1: every write fails); then each operation: `w1:<i>` `fwrite1`, `w2:<i>` `fwrite2`, `w3:<i>` `fwrite3`, `w4:<i>` `fwrite4`, `wi:<i>` `fwriteInt`, `wl:<i>` `fwriteLong` (64-bit), `ws:<i>` `fwriteShort` (the value as a `short`), `wf:<bits>` `fwriteFloat`, `pf:<bits>` `putf`, `wd:<bits>` `fwriteDouble`; the stream closed [§4] | for each operation its name and its count, then `\|` and the file's bytes (a string) |
| `zwrite g op...` | `znzopen("o.bin", "wb", g)` (g 1 compressed); each operation: `zw1` ... `zw4` (`znzwrite1` ... `znzwrite4`), `zwi:<i>` `znzwriteInt`, `zwl:<i>` `znzwriteLong`, `zws:<i>` `znzwriteShort`, `zwu:<i>` `znzwriteUShort`, `zwf:<bits>` `znzwriteFloat`, `zwd:<bits>` `znzwriteDouble`; the file closed [§4] | for each operation its name and its count, then `\|` and the file's bytes as zlib's `gzread` gives them (a compressed file decompressed, a plain one as it is; `nofile` when it cannot be opened): the compressed bytes themselves are not compared |
| `dirname S`, `extension S` | `fio_dirname`, `fio_extension` (`null`: no name) [§5] | the string (`null` for none) |
| `basename S S` | `fio_basename(name, ext)` (either `null`) [§5] | the string |
| `exists S`, `isdir S` | `fio_FileExistsReadable`, `fio_IsDirectory` [§6] | the result and `errno` |
| `dirwritable S i` | `fio_DirIsWritable(name, fname)` [§6] | the result, `errno`, then 1 when the file the call makes (`<name>/.junk.54_-_sdfklj`, or `<name>.junk.54_-_sdfklj` with `fname`) is there afterwards, else 0 |
| `tsvread S C i` | `C` (a string, or `null`: nothing written) written to the file named `S` first; a new table with `debug` i, `TSV::read(S)` [§7] | its result, `errno`, then the table: the count of names, each name, the count of rows, and each row's count of numbers and the numbers (doubles) |
| `tsvprint n S... r D... F` | a table of the n names and r rows of n doubles (row by row), `TSV::print(stdout, F)` [§7] | its result (the table's text is the call's standard output) |
| `tsvwrite S n S... r D... F` | the same table, `TSV::write(S, F)` (a file `S` already there removed first) [§7] | its result, `errno`, then the file's bytes (`nofile` when there is no such file) |
| `bswap k n S` | `byteswapbufshort` (k 2), `byteswapbuffloat` (4) or `byteswapbufdouble` (8) of a buffer of exactly the string's bytes (one byte for an empty string), the count n [§8] | its result, then the buffer's bytes (the string's length) |
| `lcalloc a b` | `lcalloc(a, b)` (two unsigned 64-bit integers) [§8] | `ok` and 1 when the first 64 MiB at most of the result are zero (0 otherwise); a call that ends the program: `EXIT <status>` |

## The licence check

No command of this probe reaches FreeSurfer's licence check (which prints the licence file's lines at any
diagnostic level above 0 once it finds the file): the probe's binary does not contain it (the volume
probe's `licence_reach.py` on this probe, after each build, the spec writer's or the orchestrator's step,
prints no command). The loop still refuses a line or a batch that sets `FREESURFER_HOME`, `FS_LICENSE`
or `DIAG_NO`.

## The comparison loop

```sh
python -P compare.py list --scratch <scratch>/io
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 8 python -P \
  validation/investigations/freesurfer-io-probe/compare.py refs \
  --probe <workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_io_probe --scratch <scratch>/io
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 8 python -P \
  validation/investigations/freesurfer-io-probe/compare.py compare \
  --probe <workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_io_probe \
  --candidate <the candidate> --scratch <scratch>/io --mode reproduce   # then --mode fix
```

The candidate is a program that takes the probe's commands (`<candidate> batch <file>`, run in the same
working folder, making the same fixture) and prints the same lines; it runs with
`LARMORX_UPSTREAM_DEFECTS` set to the mode, and each defect it notes on a line is a line of its standard
error `upstream defect <ID> ...` (taken out before the comparison). A difference is allowed: on a line where
FreeSurfer did not finish (`TIMEOUT`, `CRASH`) and the candidate did; on a **memory** line (the probe's four
runs differ there); in `--mode fix` on a line where the candidate noted a defect; and in both modes on a line
where the candidate noted FS-49 or FS-167 in the groups `iread`, `izread`, `irules1` and `irules1b` (the bytes a number
cut by the end of the file takes from memory: in the probe what its own earlier calls left at the same
place, an artefact of the probe's code, so they are compared in neither mode) or FS-173 in `irules1`'s
batch of formats that do not print one number. Every call gets 10 seconds (`@10`), the endless table reads
of `irules1` 3 (`@3`). The groups:

- `iread` (400 calls, §2): random files of 0 to 20 bytes read by 1 to 6 readers in a row, the Ex readers with
  chosen starting bits; reads of the fixture's names (a folder, an unreadable file, a missing one, links).
- `izread` (400, §3): random files of 0 to 20 bytes, plain, compressed (whole, cut by 1 to 12 bytes at the end,
  or with a byte inverted), plain read as compressed, read by 1 to 6 znz readers in a row; `Gdiag_no` -1 and 0.
- `iwrite` (300, §4): 1 to 8 writers in a row on C streams (and on a stream opened for reading) and on plain and
  compressed znz files: integers around every writer's limits, 64-bit integers around 2^53 and 2^63 (FS-176),
  floats and doubles of special bits.
- `inames` (300, §5): names made of `a`, `b`, `/`, `.`, `x`, `é`, `mgz`, `.mgz`, `..`, `//` pieces (empty too)
  with and without an extension to remove.
- `ifiles` (150, §6): the three tests on every fixture name and others (a file used as a folder, a missing
  folder, links), on folder names of 1,950 to 4,100 bytes (`d` and `/.` pieces) around FS-169's 2,000 bytes
  and the system's 4,096, and on a name with a component past 255 bytes.
- `itsv` (340, §7): tables read (names with odd bytes, empty fields, CR and CRLF line ends; numbers in glibc's
  spellings, rows cut short, entries that are no number; with and without `debug`), printed and written with
  formats of every flag, width, precision and conversion.
- `iswap` (150, §8): the three swaps on buffers of 0 to 17 bytes with counts from -2 to the length + 9.
- `irules1` (496, fixed): every reader at the end of a file, after a cut and on a folder; every znz reader on
  plain, compressed, damaged and cut files with `Gdiag_no` -1 and 0; FS-176's values both ways; FS-168's
  one-character names; FS-170 and FS-171 (empty files and lines) and the debug lines; first lines of 4,997 to
  5,004 bytes; truncated rows; FS-172's words (two of them after a number, which FreeSurfer stores again);
  writers into names that cannot be made; FS-174's allocations; the swaps' counts around the buffer; FS-173's
  formats (their own batch).
- `irules1b` (65, fixed; added by the spec finisher's relay 25 with the answers to the clean room's items 166 to
  168): §1's gzip wrapper on hand-made files read compressed (`zread 2`: members with every optional header field, a
  second member, bytes after a member, reserved flags, another method, a wrong header CRC, CRC-32 or length, a stored
  block whose length and complement disagree, files cut inside a header), with `Gdiag_no` -1 and 0; §7's `ERANGE` for
  doubles near 2^-1022 (a table of one number ending the file, and with a newline after it); §7's print and write of
  tables without names.

## Results (the reference machine: glibc 2.35, Linux 6.8, x86-64)

- Relay 24 of the spec finisher (2026-11-29), the prebuilt probe from `3118ece0`: `refs` (seed 7) the hashes of the
  spec's §9.2, the same through the oracle-output cache cold, warm and twice without it; seed 13 without the cache
  (the hashes in §9.2); the probe as its own candidate: no unexplained difference in either mode (2,093 lines identical,
  443 different on memory lines only) (log `oracles/logs/fs-io-probe-r24-final-2026-11-29.log`).
