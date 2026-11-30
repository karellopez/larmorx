# fs.io's clean room: what black-box runs showed (unrestricted)

The clean room of FreeSurfer 8.2.0's file helpers, part 1 (`crates/larmorx-fs-core/src/io/`, queue item
C3.1-25's first piece) was written from [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §1 to §9, the
specs it cites, the C and POSIX standards and RFC 1950 to 1952, and checked only against black boxes: the
prebuilt probe `fs_io_probe` (FreeSurfer's compiled library, the C library, glibc 2.35, and zlib 1.2.11) run
through the open folder
[`validation/investigations/freesurfer-io-probe/`](../../validation/investigations/freesurfer-io-probe/README.md).
Nothing here comes from FreeSurfer's source; this file is open to everyone. The comparisons and the tools are
in [`validation/investigations/freesurfer-cleanroom-io/`](../../validation/investigations/freesurfer-cleanroom-io/README.md).

## The comparison

- **What:** the spec's §9.2 groups (2,536 calls: `iread` 400, `izread` 400, `iwrite` 300, `inames` 300,
  `ifiles` 150, `itsv` 340, `iswap` 150, `irules1` 496) with seed 7 and with seed 13, on the probe (plainly,
  again with the stack zeroed, and in two guard runs, through the oracle-output cache) and on the clean
  room's candidate, in both modes.
  - `reproduce`, seed 7: `iread` 237 identical and 163 memory lines (a number cut by the end of the file:
    FS-49, FS-167), `izread` 218 and 182, `iwrite` 300, `inames` 300, `ifiles` 131 and 19 where FreeSurfer
    did not finish (FS-169's aborts), `itsv` 311 and 29 not finished (FS-172's endless reads, FS-173's
    formats), `iswap` 104 and 46 memory (FS-175), `irules1` 392, 9 not finished, 86 memory and 9 allowed
    (FS-173 in its own batch); **none unexplained**.
  - `fix`, seed 7: none unexplained (corrected by a noted defect: `iread` 32, `izread` 18, `iwrite` 62
    (FS-176), `itsv` 3, `irules1` 63).
  - Seed 13: the same in both modes, none unexplained (after the printf correction below).
- **How we know:** *validated* (2026-11-30, relay 24 of the second FreeSurfer clean room).

## zlib's `gzFile`

- **What:** larmorx-core's zlib (zlib 1.2.11's own `inflate` and `deflate`) reads the raw deflate format and
  refuses the gzip wrapper, so the clean room reads the gzip header and trailer itself (RFC 1952: the method 8,
  no reserved flag, the optional fields, the header's CRC-16 when it has one, the data's CRC-32 and length) and
  hands the deflate data to the raw `inflate`, which ends at the last block's byte boundary, where the trailer
  starts. `gzread`'s buffering is §1's: 8,192 bytes of input, 16,384 of decoded output, a read of 16,384 bytes
  or more decoding straight into the caller's memory once the buffer is empty; a file that is not gzip is copied
  as it is, what follows a gzip stream that is not another is ignored. `gzwrite` at level 6 gives zlib's own
  bytes (the probe's `zread 1c<k>` and `1x<k>` cut and damage the compressed file at a place counted from its
  end, and every such line is identical). The probe's damaged files (one byte inverted, 1 to 30 bytes from the
  end: in the trailer, the deflate data or the header of files of 0 to 20 bytes) and cut ones (1 to 12 bytes)
  give FreeSurfer's counts, bytes and end-of-file flags in every line; a folder opened compressed reads -1 with
  `errno` 21, a count of 1,431,655,765 for the 3-byte reader.
- **How we know:** *validated* (`izread` and `irules1` in both modes); *tested* (a 40,000-byte file damaged in
  its CRC: the long read's -1 and the 16,384-byte pieces, `tests/defects_io.rs`; zlib's 23-byte stream of `abc`).

## The tables' numbers and formats

- **What:** `TSV::read` reads its numbers with the clean room's own `%lf` on a C stream, fs.maths §18.1's rules
  rounded to a double: the run of characters, the one character a C stream gives back (`0x` decided after the
  `0` is read), `errno` at the end of the input (0 when a conversion's skip of white space meets it first, the
  value from before the number when a number meets it). `ERANGE`'s underflow is decided exactly (a
  big-integer comparison of the text's value with the result and with 2^-1022 - 2^-1076, the point the
  unbounded rounding to 53 bits turns on): `4.9e-324` and `2.2250738585072011e-308` set it, `0x1p-1074` and
  `2.2250738585072014e-308` do not. A table without names prints nothing at all (each name is followed by a
  tab, the last by a newline), not an empty line (`itsv`, three lines of the first run).
- **The printf correction (fs.maths' printer too):** `%#.1g` and `%#0.1G` of zero print `0.`; the shared
  printer gave `0` (`itsv` seed 13: `-0.` for -0.0). Corrected in `clib::printf`; fs.maths' and fs.volume's
  groups re-run after it.
- **How we know:** *validated* (`itsv`, `irules1`); *tested* (`io::tsv::tests`, `tests/defects_io.rs`).

## The defects (§9.4) in the clean room

- **What:** FS-49 and FS-167 (a number cut by the end of the file: 0 in both modes, noted; FreeSurfer's bytes
  there are what the probe's earlier calls left, so those lines are compared in neither mode); FS-168
  (`fio_dirname` of one character: `.`); FS-169 (`fio_DirIsWritable` of a name of 2,000 bytes or more: the
  whole name, which the system then takes, up to 4,095 bytes, or refuses with `errno` 36); FS-170 (an empty
  table: no name); FS-171 (a bare newline as the first line: one empty name); FS-172 (an entry that is no
  number: the error by default; with `reproduce` FreeSurfer's previous number where its reading moves on, 0
  before any number, and the error where it reads for ever); FS-173 (a format that does not print one number,
  or of more than 998 bytes: refused before anything is printed; `tsvwrite` leaves the file empty); FS-174
  (`lcalloc` that fails: status 1, 0 with `reproduce`); FS-175 (a swap group past the buffer: left as it is,
  its own bytes too); FS-176 (the 64-bit numbers: exact by default; with `reproduce` read rounded to 53 bits
  and written as the rounded byte-reversed number, `0x0102030405060708` as `00 02 03 04 05 06 07 08`).
- **How we know:** *validated* (the groups above); *tested* (`tests/defects_io.rs`: every defect in both
  modes, the cases §9.5 lists beyond the probe).

## Speed

- **What:** one large call each, the probe and the candidate in the same memory box, the best of three runs
  (whole calls: the process, the fixture and the probe's encodings included; the result lines identical):
  a table of 100,000 rows of 3 numbers read 0.155 s against FreeSurfer's 0.212 s (1.4x); the 4-byte swaps of a
  4 MiB buffer 0.178 s against 0.285 s (1.6x); 100,000 `freadInt` calls 0.024 s against 0.036 s (1.5x);
  100,000 `znzreadInt` calls on a compressed file 0.033 s against 0.044 s (1.3x).
- **How we know:** *measured* (2026-11-30, `validation/investigations/freesurfer-cleanroom-io/speed/`).

## Golden cases and platforms

- **What:** `tests/golden_io.rs`, the probe's commands on seeded arguments in both modes (14 SHA-256 over 7
  groups: the C-stream and znz readers, the writers, the names, the file tests, the tables, the swaps), in a
  temporary folder of the test's own; only cases whose results are the same on every platform (a file used as a
  folder gives `ENOENT` on Windows, not `ENOTDIR`; file modes, links and long names are the comparison's, on
  Linux). `errno` values are Linux's numbers on every platform (`io::errno_of`).
- **How we know:** *measured* (2026-11-30, relay 24).
