# fs.io's clean room: what black-box runs showed (unrestricted)

The clean room of FreeSurfer 8.2.0's file helpers, parts 1 and 2 (`crates/larmorx-fs-core/src/io/`, queue item
C3.1-25's first two pieces) was written from [`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §1 to §18,
the specs they cite, the C and POSIX standards and RFC 1950 to 1952, and checked only against black boxes: the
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

## Part 2: the comparison (§18)

- **What:** the spec's §18.2 groups (3,361 calls: `itags` 500, `ictab` 405, `ivgs` 300, `ifst` 450, `irules2`
  1,706) with seed 7 and with seed 13, in both modes; part 1's 9 groups again on the rebuilt probe (with the
  spec writer's `irules1b`, 65 calls), none unexplained in either mode with either seed.
  - `reproduce`, seed 7 (identical, FreeSurfer did not finish, memory, allowed): `itags` 447 / 5 / 12 / 36,
    `ictab` 357 / 30 / 18 / 0, `ivgs` 291 / 7 / 2 / 0, `ifst` 419 / 2 / 11 / 18, `irules2` 1,228 / 154 / 178 /
    143, and **3 unexplained** in `irules2` (FS-189, below); seed 13 the same picture (`itags` 445 / 2 / 11 /
    42, `ictab` 349 / 39 / 17 / 0, `ivgs` 283 / 16 / 1 / 0, `ifst` 430 / 7 / 4 / 9, `irules2` as seed 7).
    The allowed lines are those of §18.3: a number cut by the end of the file that FreeSurfer completes from
    memory contents (the clean room's notice then says so), and the defects corrected in both modes (FS-178,
    FS-180, FS-181, FS-183, FS-185, FS-187, FS-191).
  - `fix`: none unexplained with either seed (`irules2` 376 identical, 970 corrected by a noted defect).
  - Where §17.1 gives FreeSurfer's bytes, `reproduce` gives them and every such line is compared and identical:
    the tag starts' lengths after the tag number (tag 31 and `00 00 00 00 01 02`: `len` 0x000000000102001f), the
    colour tables' numbers cut at every byte, the frames' runs, the first geometry of tags 10 and 15, the
    morph's metadata and labels, the scan parameters, the RAS tags; FS-176's rounding applies to a long so
    completed (the extension's tag start `01 02 03 04` and `05 .. 09`: `0x0506070809020300`).
- **How we know:** *validated* (2026-12-01, relay 25 of the second FreeSurfer clean room; logs in the clean
  room's notes).

## Part 2: what the probe showed beyond the spec's text

- **What:**
  - In FreeSurfer's NIfTI extension, `read_tagid_len` keeps the 64-bit length whatever `tagwithzerolen` is (a
    tag equal to it still gives its length: `irules2`, every tag number).
  - `getlen_gcamorph_geom` with `addtaglength` counts tag 10's own bytes in an `.mgz` (4) even with shears, when
    the writer uses tag 15 and writes its length (1,204 for `.mgz`, shears, two geometries; `ifst`).
  - `read_mri_frames`' diagnostic line comes only with bytes to skip (none for an extension of exactly its
    frames, the line for 7 bytes more; `irules2`).
  - A second-version colour table's count of 0 is no error (a table of no places); only a negative count is
    `nentries was <n>`.
  - The probe's own header-only volume of 0 frames prints `MRI::Shape::Shape(): volume size must be greater
    than 0 in every dimension` (`MRIallocHeader`, fs.mri §4): the candidate makes the same volume.
  - The probe prints a colour table's entries with an FNV-1a hash whose starting value is its source's
    constant, 1469598103934665603 (not the README's 14695981039346656037): the candidate uses the source's.
- **How we know:** *validated* (the groups above).

## Part 2: FS-189 at the table's count (open for the spec writer)

- **What:** a second-version table whose structure number equals its count (`irules2`'s table of 3 places
  with structure 3, on a C stream and on plain and compressed znz files) gives `CTABreadFromBinaryV2: Duplicate
  structure 3` in all four of the probe's runs (FreeSurfer reads the place just past its list of entries,
  which none of the runs found empty), so the line is not a memory line and is compared in `reproduce`. The
  spec's FS-189 gives `read entry index 3` in both modes, which the clean room follows: these 3 lines are
  unexplained in `reproduce` (both seeds) until the spec writer decides (FS-189 in §18.3's both-modes list, or
  `reproduce`'s own result there).
- **How we know:** *validated* (`irules2`, both seeds).

## Part 2: speed

- **What:** one large call each, the probe and the candidate at one thread each in the same memory box, the
  best of three runs (whole calls; the result lines identical): a second-version binary colour table of 50,000
  entries read on a C stream 0.078 s against FreeSurfer's 0.144 s (1.9x), the same on a compressed file 0.218 s
  against 0.274 s (1.3x); 20,000 tags written (`write_dof`, `.mgz`, compressed) 0.025 s against 0.031 s
  (1.2x); 20,000 tags read back (`read_tagid_len`, `read_dof`) 0.016 s against 0.020 s (1.2x); the labels of a
  64 x 64 x 64 morph read 0.026 s against 0.041 s (1.6x). Part 1's batches again: 0.159 s against 0.211 s,
  0.180 s against 0.287 s, 0.025 s against 0.036 s, 0.032 s against 0.044 s.
- **How we know:** *measured* (2026-12-01, `validation/investigations/freesurfer-cleanroom-io/speed/`).

## Part 2: golden cases and the clean room's own tests

- **What:** `tests/golden_io.rs` grows by 8 SHA-256 over 4 groups (tags and matrix tags written and read back on
  both streams, the command line; colour tables written on every stream and read back, cut at their numbers,
  with odd counts and lengths; geometries written in both forms and read back, extension names of odd lengths;
  `FStagsIO`'s writers in both forms with and without the diagnostic bits and their readers on what they wrote,
  the lengths, tags cut at every third byte); part 1's 14 hashes unchanged. `tests/defects_io2.rs` (12 tests):
  §18.4's defects in both modes and §18.5's cases (§17.1 in the frames' matrix tags and the second geometry,
  FS-178's, FS-183's and FS-185's own ends, a negative length given to a writer, streams that fail other than
  at their end, every writer read back).
- **How we know:** *measured* (2026-12-01, relay 25).
