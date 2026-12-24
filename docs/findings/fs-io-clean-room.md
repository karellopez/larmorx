# fs.io's clean room: what black-box runs showed (unrestricted)

The clean room of FreeSurfer 8.2.0's file helpers, parts 1 to 16, 19, 30, 31 and 33 but §83's GIFTI reader and three frames of §142
(`crates/larmorx-fs-core/src/io/`, and `src/labels/` for the colour tables and labels), was written from
[`specs/freesurfer-io.md`](../../specs/freesurfer-io.md) §1 to §82 and §84 to §99,
the specs they cite, the C and POSIX standards, RFC 1950 to 1952, NumPy's description of the `.npy` format and NIfTI-1's header layout, and
checked only against black boxes: the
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

## Part 2: FS-189 at the table's count (answered by the spec writer, 2026-12-09)

- **What:** a second-version table whose structure number equals its count (`irules2`'s table of 3 places
  with structure 3, on a C stream and on plain and compressed znz files) gives `CTABreadFromBinaryV2: Duplicate
  structure 3` in all four of the probe's runs (FreeSurfer reads the place just past its list of entries,
  which none of the runs found empty), so the line is not a memory line and is compared in `reproduce`. The
  spec's FS-189 gives `read entry index 3` in both modes, which the clean room follows: these 3 lines are
  unexplained in `reproduce` (both seeds) until the spec writer decides (FS-189 in §18.3's both-modes list, or
  `reproduce`'s own result there).
- **Answer:** the spec's §13 and §18.3 (commit `50b42316`) put FS-189 in the list of defects corrected in both
  modes: FreeSurfer's result there is what the memory after the table holds (a table, `Duplicate structure <s>`
  or a crash, as the count, the structure number and the allocator decide). The clean room's `read entry index`
  in both modes stands; `irules2` has none unexplained in `reproduce` on the rebuilt probe (relay 26).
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

## Part 3: the comparison (§24)

- **What:** the clean room of part 3 (`src/io/npy.rs`, `gii.rs`, `dti.rs`: NumPy `.npy` files read as volumes,
  two GIFTI helpers on the main package's GIFTI port `larmorx_io::gifti`, the b-value and gradient files,
  pulse-sequence names and gradient spaces), written from the spec's §19 to §23, against §24.2's 4 groups (2,001
  calls: `inpy` 400, `igii` 400, `idti` 500, `irules3` 701) with seeds 7 and 13, on the probe rebuilt from commit
  `7031ec4c` (the batch given relatively), in both modes: **none unexplained** in either mode with either seed.
  `reproduce`, seed 7: 1,684 identical, 156 where FreeSurfer did not finish (its crashes: `.npy` versions 3.x and
  0 or 4 to 255, headers cut or without their newline, shapes without digits, all 1 or missing, a missing
  matrix, names of 100 bytes and more), 157 memory lines (the header's missing bytes, FS-206's never-written
  places, FS-207's missing type or order, FS-218 and FS-220 past the matrix, FS-55's failed allocation, the
  addresses of FS-209 and FS-214) and 4 defects corrected in both modes; `fix`: 1,400 identical and 202
  corrected by a noted defect. Seed 13: 1,696 / 160 / 143 / 2 and 1,375 / 160 / 239 / 227. Parts 1 and 2's 14
  groups on the rebuilt probe: none unexplained in either mode with either seed (FS-189's lines allowed in both
  modes now, §18.3).
- **How we know:** *validated* (2026-12-09, relay 26 of the second FreeSurfer clean room).

## Part 3: what the probe showed beyond the spec's text

- **What:**
  - A C-order array of a type the reader cannot reorder (a volume of type -1 without voxels, `reproduce`'s
    FS-55) prints only `Unsupported datatype, no array contiguous reordering` and gives no volume: no `array
    contiguous reordering ...` line and no second volume (its shape messages) before it (`inpy`, seed 7, a
    `|b1` array of shape (4, 1, 0, 4)). The clean room checks the type first.
  - FS-220 in `reproduce` (gradients of fewer than 3 columns): a row's writes past the matrix's last number are
    read back by the following rows, as FreeSurfer reads back what it wrote outside the matrix (`idti`, seed 13:
    `bcs 3 1 ...` with gradients of 3 rows and 1 column, (-0, 0.125, 3.40e38) and these cosines gives (inf,
    -6.91e37, -inf) in all four of the probe's runs; with the place past the matrix read as 0, the last row gives
    7.98e36 instead). The spec's §23 says such writes are dropped and such reads give 0: the clean room keeps
    the writes in a buffer of its own past the matrix and reads them back (places never written still read 0).
    For the spec writer: §23's FS-220 text.
  - The probe's verbose lines match the spec's forms exactly: `NPY dict.shape: { 2,  3,  4, }` (each element as
    ` <e>, `), `NPY shape dimension: 3 () ( 2, 3, 4, )`, `<bytes> bytes read` after the type line and before the
    reordering, the reordering's `memcpy(<array's byte>, <volume's byte>, <size>)` in the volume's order (columns
    fastest).
- **How we know:** *validated* (the groups above).

## Part 3: speed

- **What:** one large call each, the probe and the candidate at one thread each (FreeSurfer runs none of part 3
  on threads) in the same memory box, the best of three runs (whole calls, the probe's hexadecimal arguments and
  results included; the result lines identical): a C-order `.npy` array of 64 x 64 x 64 floats read and
  reordered 0.049 s against FreeSurfer's 0.075 s (1.5x), a Fortran-order one of big-endian floats (the byte
  swaps) 0.047 s against 0.073 s (1.6x), 20,000 gradient rows written (`DTIwriteBVectors`) 0.047 s against
  0.063 s (1.3x), 20,000 gradient rows moved to the voxels' space 0.015 s against 0.021 s (1.4x). Parts 1 and
  2's batches again: within 0.01 s of relay 25's figures, every one faster than FreeSurfer's.
- **How we know:** *measured* (2026-12-09, `validation/investigations/freesurfer-cleanroom-io/speed/`, b10 to b13).

## Part 3: golden cases and the clean room's own tests

- **What:** `tests/golden_io.rs` grows by 6 SHA-256 over 3 groups (`npy`, `gii`, `dti`); parts 1 and 2's 22
  hashes unchanged. `tests/defects_io3.rs` (21 tests): §24.4's defects in both modes and §24.5's cases (FS-201's
  header of 7 MiB read whole, FS-211's and FS-216's counts in 64 bits, gifticlib's addition that fails, the
  clean room's own ends of FreeSurfer's crashes, FS-206's and FS-207's values where FreeSurfer's are memory
  contents, a signalling NaN float widened as x86-64 does).
- **How we know:** *measured* (2026-12-09, relay 26).

## Part 4: the comparison (§33)

- **What:** the clean room of part 4 (`src/io/format.rs`: the formats' numbers and words, the volume name,
  `mri_identify`, the format tests, the stem helpers, Bruker's study folders, GE Signa's header test;
  `src/io/dicomid.rs`: the DICOM format probe on the main package's CTN port `larmorx_io::dicom` with FreeSurfer's
  two changes), written from the spec's §25 to §32, against §33.2's 5 groups (2,676 calls: `ifmt` 443, `iident`
  1,372, `isig` 260, `idcm` 420, `irules4` 181) with seeds 7 and 13, on the probe as rebuilt with part 9's commands
  (the batch given relatively), in both modes: **none unexplained** in either mode with either seed. `reproduce`,
  seed 7: 2,669 identical and 7 where FreeSurfer did not finish (six names of 1,024 bytes and more past its
  buffers, FS-221, and one Manufacturer of a representation it does not handle, FS-228); `fix`: 2,617 identical and
  52 corrected by a noted defect (FS-223's MGH test, FS-225's Signa integers, FS-226's extensions without a dot,
  CTN's FS-96). Seed 13: 2,670 / 6 and 2,611 / 59 corrected. Parts 1 to 3's 18 groups on the same probe: none
  unexplained in either mode with either seed.
- **How we know:** *validated* (2026-12-22, relay 1 of the third FreeSurfer clean-room chain).

## Part 4: what the probe showed beyond the spec's text

- **What:**
  - `checkBrukerFiles` with its messages prints `ERROR: could not stat <full name>.` (standard error, a new line)
    for the first of the study's five files whose status query fails, not only for the folder itself (`iident`,
    seed 7: `idf bruk1 w/s.d/b` with `method` alone gives `ERROR: could not stat w/s.d/b/acqp.`).
  - `is_analyze` of a name without an extension compares the header file's **length** with the big-endian
    integer at its offset 0: a `.hdr` of 352 or 400 bytes whose first integer is 348 is no ANALYZE header (§28
    reads "its length (in bytes) equals the big-endian 32-bit integer at offset 0"; the clean room first took
    "gives 348 bytes" as the length; `iident`, seed 7, `mid w/a` with a `w/a.hdr` of 400 bytes: -1).
  - FreeSurfer's longer text of CTN's "Data Element ... longer" condition (§32 names it without its text):
    `DCM Data Element (%04x %04x) longer (%ld) than remaining length (%ld) of` followed by 36 blanks and `data in
    stream or file in %s` (`idcm`, seed 7, a cut part-10 file read with `FS_DICOM_DEBUG`, whose stack is dumped
    after the part-10 open fails). The clean room's dialect of the port gives that text.
  - With `FS_DICOM_DEBUG` the stack is dumped after a failed part-10 open (with the condition's name), and the
    names of the later failures are printed without a dump; `IsSiemensDICOM`'s second opening prints none of
    `IsDICOM`'s steps and leaves its failed attempts' conditions on the stack (dumped by the probe at the end).
- **How we know:** *validated* (the groups above).

## Part 4: speed

- **What:** FreeSurfer runs none of part 4 on threads; its functions are short tests of names and a few bytes. The
  one long path is the DICOM probe, which reads the whole file each time it opens it (three times for `IsDICOM`,
  `IsSiemensDICOM` and `mri_identify` in a row, as FreeSurfer does). A part-10 file of 30,000 elements, the probe
  and the candidate at one thread each in the same memory box, the best of three runs (whole calls, the case file's
  making included; the result lines identical): 0.20 to 0.27 s against FreeSurfer's 0.21 to 0.22 s in three
  passes, one reading alone 0.081 s against 0.089 s: the same within the noise of a machine loaded with 34
  runnable threads on 32; in CPU seconds (user and system, the best of five, `speed/cpu.sh`) 0.24 s against
  0.24 s, one reading 0.08 s against 0.08 s. The reading is the main package's port of CTN (`larmorx_io::dicom`), shared with
  larmorx's DICOM readers; the clean room's own code adds nothing measurable.
- **How we know:** *measured* (2026-12-22, `validation/investigations/freesurfer-cleanroom-io/speed/`, b14).

## Part 4: golden cases and the clean room's own tests

- **What:** `tests/golden_io.rs` grows by 6 SHA-256 over 3 groups (`fmt4`, `ident4`, `dcm4`; files and folders
  only, no modes or links); parts 1 to 3's 28 hashes unchanged. `tests/defects_io4.rs` (11 tests): §33.4's defects in
  both modes and §33.5's cases (FS-221's whole names in `string_to_type`, `mri_identify`, `IDnameFromStem` and
  Bruker's full names; FS-224's 3,000 short Signa files in one process, each closed; a case folder whose own name
  holds a dot; the DICOM probe's kept answer and its debugging lines; FS-227's numeric Manufacturer read as text,
  FS-228's 0, the UN message).
- **How we know:** *measured* (2026-12-22, relay 1 of the third chain).

## Part 5 (§35, §36): the comparison

- **What:** the clean room of part 5's first two sections (`src/io/mosaic.rs`: `VolSS2MosSS`, `MosSS2VolSS`,
  `CheckMosaic`; `src/io/matlab.rs`: `MatFileWrite`, `MatlabWrite`; `Matlab_Install_printf`), written from the
  spec's §34 to §36, against §39.2's `imos` (503 calls) and `imatw` (300) with seeds 7 and 13 in both modes: **none
  unexplained**. `imos`: 490 identical and 13 where FreeSurfer did not finish (FS-229's divisions by 0 and of
  -2147483648 by -1) in all four runs; `imatw`: `reproduce` 300 identical with either seed; `fix` 245 and 246
  identical, the others FS-247's complex matrices written as complex ones.
- **How we know:** *validated* (2026-12-22, relay 1 of the third FreeSurfer clean-room chain).

## Part 5: what the probe showed beyond the spec's text

- **What:** `MosSS2VolSS`'s out-of-bounds flag tests each output `v` as `v < 0 || v >= n`: with a slice count of
  -2147483648 every slice is outside (`imos`, seed 7: `mmv 21 41 21 42 7 7 -2147483648 1` gives the flag 1). The
  spec's "outside `0 .. n - 1`" read as `v > n - 1` with C's wrapping would give 0 there.
- **How we know:** *validated* (the groups above).

## Part 5: speed and tests

- **What:** FreeSurfer runs none of part 5 on threads. `MatFileWrite` of a 512 x 512 float array (2 MiB of
  doubles; the batch's 262,144 hexadecimal floats parsed on both sides): 0.17 CPU seconds against FreeSurfer's 0.24
  (the best of five at one thread each, `speed/cpu.sh`, b15; the files identical); the mosaics are a few integer
  operations. `tests/golden_io.rs` grows by 2 hashes (`mat5w`); `tests/defects_io5.rs` (5 tests: FS-229 and FS-247
  in both modes, the mosaics' messages and bounds, `CheckMosaic`'s lines, the writer's layout and failures).
- **How we know:** *measured* (2026-12-22).

## Part 5's readers (§37, §38): the comparison

- **What:** `src/io/matread.rs` (`MatlabRead`, `MatlabRead2`, `MatFileRead`, `ReadMatlabFileContents`,
  `ReadMatlabFileVariable`, `MLFCprint`, `MLFCfree`), written from the spec's §37 and §38, against `imat4` (500 calls),
  `imat5` (500), `imatz` (300) and `irules5` (457) with seeds 7 and 13 in both modes: **none unexplained**
  (`validation/investigations/freesurfer-cleanroom-io/README.md` has the counts). By default the reader takes every
  file SciPy's writer made as written (1,200 of 1,200: versions 4, 5 and compressed 5, eight number types).
- **How we know:** *validated* (2026-12-22, relay 1 of the third FreeSurfer clean-room chain).

## Part 5's readers: what the probe showed beyond the spec's text

- **What:** (1) `MatlabRead2` ends every failed header with a second error, `MatlabRead: readHeader returned NULL` and a
  new line (after `errno`'s line when it is set). (2) Version 4's element is the type's tens digit alone, its sign kept
  (type 1 is read as doubles; the message for a type of -16776206 names `-10`). (3) A version 5 short name takes 4
  bytes whatever its length: with a length of 13 FreeSurfer goes back. (4) A single of the other order, converted to
  an integer and swapped, is rounded to a single again before `MAT_BYTE` takes its low byte. (5) A compressed variable:
  the name's short form is always taken; the type and the name's tag are swapped whenever the type's four bytes are
  not 0, whatever the file's order; the rows and the complex flag (the name's tag word) are never swapped; the name's
  length is the low 16 bits of the tag swapped so (`abc` then prints whole in a little-endian file, `a` in a
  big-endian one).
- **How we know:** *validated* (the groups above; each rule fits every line whose result does not depend on memory).

## Part 6 (§41 to §46): the comparison

- **What:** `src/io/mgh.rs` (`mghRead`, `MRITAGread`), `src/io/mriread.rs` (`mri_read`, `MRIreadHeader`,
  `MRIreadInfo`, `nan_inf_check`), `src/io/xfmfile.rs` (FreeSurfer's `.xfm` reader as a dialect of the main package's
  `larmorx_io::xfm`) and `src/io/register.rs` (`regio_read_register`), written from the spec's §40 to §46, against
  `imgh` (500 calls), `itag6` (400), `ixfm` (300), `ireg` (300) and `irules6` (194) with seeds 7 and 13 in both modes:
  **none unexplained**.
- **How we know:** *validated* (2026-12-22, relay 1 of the third FreeSurfer clean-room chain).

## Part 6: what the probe showed beyond the spec's text

- **What:** names: a `#` with nothing after it reads frame 0 alone (`w/a.mgh#` of 3 frames gives 1); `imnr0` of a volume
  of some frames is the count of the frames taken. `mghRead`: a file that does not open gives its error without
  `errno`'s line and leaves `errno` 0; with `DIAG_SHOW` and `DIAG_VERBOSE` and a frame below 0, `read <n> frames` on
  standard error; with `DIAG_INFO`, `[DEBUG] mghRead() mri->intent = <i>, mri->version = <v>` once the volume is
  made; the first number the file cuts after the version is memory contents, not the version's bytes; a flip angle cut
  short is not taken; the field of view is `a > b ? a : b` twice (a NaN on the right wins); a type of no known size in
  a compressed file: the skip's negative last piece makes every later read fail; the cached voxel-to-RAS matrix is
  still the allocation's (`mri_read` computes it again). `FS_MGZIO_TIMING`: `Total time (mghRead) = <s>.<9 digits>
  seconds`. The tags: a talairach name's file (or the folder's own) that does not exist leaves `errno` as it was; one
  that does not read leaves the ownership flag 1; the `[DEBUG]` lines of each tag. The `.xfm` inverse's pivot search
  starts from the first row's entry (a NaN there stays the pivot). `regio_read_register`: the method words in any
  case, -1 for an unknown one; an `.lta`'s matrix is `(T_src inv(V)) inv(T_dst)` with `V` the array's voxel-to-voxel
  matrix (of a RAS-to-RAS one `(inv(S_dst) M) S_src`), and a type other than 0, 1 and 14 prints `ERROR:
  TransformLTA2RegDat(): type = <t>, must be 1 or 0 or 14` and gives none.
- **How we know:** *validated* (the groups above; the `.lta` rule on 50 files of our own through the probe's `rrr`, bit for
  bit, where five other orders of the products matched none of the 20 RAS-to-RAS arrays).

## Parts 5 and 6: speed and tests

- **What:** FreeSurfer runs none of these on threads. CPU seconds at one thread on both sides (the best of five,
  `speed/cpu.sh`, the batches' hexadecimal bytes parsed on both sides): `MatlabRead2` of 2,048 x 1,024 doubles 0.24
  against 0.58; `mghRead` of a compressed 256 x 256 x 256 volume of bytes 0.85 against 1.27 (its making included on both
  sides) and of a plain 160 x 160 x 160 volume of floats 0.26 against 0.68. The voxels are read into the volume's own
  buffer and swapped there: no second copy. `tests/golden_io.rs` grows by 6 hashes (`mat5r`, `mgh6`, `reg6`);
  `tests/defects_io5r.rs` and `tests/defects_io6.rs` (9 tests each).
- **How we know:** *measured* (2026-12-22).

## Part 7 (§48 to §54, Bruker studies): the comparison

- **What:** `src/io/bruker.rs` (`splitParameterValue`, the readers of `d3proc`, `reco` and `acqp`,
  `buildVoxToRASTransform`, `readBrukerVolume`, `brukerRead`), read by `mri_read` too, against `ibsp` (300 calls), `ibrk`
  (600), `ibvx` (300), `ibkr` (400) and `irules7` (84) with seeds 7 and 13 in both modes: **none unexplained**.
- **How we know:** *validated* (2026-12-22, relay 2 of the third FreeSurfer clean-room chain).

## Part 7: what the probe showed beyond the spec's text

- **What:** nothing new in part 7's own functions. Beside them: `MRIreadHeader`'s volume keeps the name with the working
  folder before it (a name without `/`; `MRIreadInfo` and `mri_read` keep the name as given); a folder without
  `COR-.info` gives `corRead(): can't open file <folder>/COR-.info` with `errno` 0, one `/` between them whether the
  name ends in one or not.
- **How we know:** *measured* (own lines through the probe's `mrh`, `mri` and `mrd`: 5 and 6).

## Part 8 (§56 to §63, 2-D images): the comparison

- **What:** `src/io/image.rs` against `iial` (221 calls), `iimg` (600), `iscl` (600), `ired` (400) and `irules8` (129)
  with seeds 7 and 13 in both modes: **none unexplained**.
- **How we know:** *validated* (2026-12-22).

## Part 8: what the probe showed beyond the spec's text

- **What:** `ImageCopyFrames` converts integer pixels to floats as **unsigned** 32-bit integers, rounded once to
  nearest (-1 gives 4,294,967,296, -16,777,217 gives 4,278,190,080). A float image of one frame scaled down by a power of
  two leaves an output of one frame, whatever frames the output had (no defect: FS-408 needs two frames in). `ImageCopy`'s
  line of the conversions that are gone comes once a frame.
- **How we know:** *measured* (own lines `icf`, `isd` and `icp`; the first found by `iimg` at seed 13).

## Part 9 (§65 to §73, text colour tables): the comparison

- **What:** `src/labels/` (`ctabtext.rs`, `ctabops.rs`, `schema.rs`) against `icra` (464 calls), `ictq` (300), `ictw` (300),
  `ictr` (300) and `irules9` (99) with seeds 7 and 13 in both modes: **one line unexplained**, `CTABalloc` of 2^20 places,
  which FreeSurfer ends for want of memory within the probe's 1 GiB of address space (at its entry 982,407 of 1,048,576) and
  the clean room makes, as §69 says of a machine that has the memory.
- **How we know:** *validated* (2026-12-22).

## Part 9: what the probe showed beyond the spec's text

- **What:** tissue-type lines with only negative structure numbers give an empty tissue-type table (0 places), not none;
  of two lines of one structure the later stays. A tissue-type number above 2^24 gives FreeSurfer a table when the
  memory allows it (20,000,001 places within 1 GiB) and a crash when not (2^31 - 1); the clean room refuses it as FS-420's
  sizes (`CTABreadASCIItt(): could not allocate <n> entries`). A merge whose places beyond the table are all empty
  writes nothing outside it: FS-418 is noted only for an entry there.
- **How we know:** *measured* (own lines `crt`, `cra` and `cme`).

## Parts 7 to 9: speed and tests

- **What:** FreeSurfer runs none of these on threads. CPU seconds at one thread on both sides (the best of five,
  `speed/cpu.sh`, the batches' hexadecimal bytes parsed on both sides): `brukerRead` of 256 x 256 x 128 short voxels 0.26
  against 0.65; `ImageReduce` of 2,048 x 2,048 floats 0.28 against 0.55; `ImageScaleUp` by 2 of 1,024 x 1,024 floats 0.08
  against 0.17; `CTABreadASCII` of 10,000 entries 0.02 against 0.31. No step
  holds a second copy of a volume or an image FreeSurfer holds once. `tests/golden_io.rs` grows by 6 hashes (`bruk7`,
  `img8`, `ctab9`); `tests/defects_io7.rs`, `defects_io8.rs` and `defects_labels.rs` (8, 10 and 10 tests).
- **How we know:** *measured* (2026-12-22).

## Parts 13, 11 and 12 (§90, §91, §84, §88: volumes written): the comparison

- **What:** `src/io/mghwrite.rs` and `src/io/mriwrite.rs` against `imgw` (500 calls), `itgw` (300), `irules13` (360), `imwr`
  (400), `imwrw` (200), `imwf` (200) and `imwfw` (150) with seeds 7 and 13 in both modes: **none unexplained**. §85 (point-set
  files) and §87 (a label's coordinates) are not built yet.
- **How we know:** *validated* (2026-12-22).

## Parts 13, 11 and 12: what the probe showed beyond the spec's text

- **What:** `mghWrite`'s debugging line prints the flip angle as the volume holds it, a double (1e300 is printed whole), though
  the file takes it rounded to a float (infinity there). The order at the start is: the name's extension, the opening, then the
  intent (a file that does not open leaves the volume's intent and version as they were).
- **How we know:** *measured* (`irules13`, `imgw`).
- **What:** a C stream that writes to a full disk keeps what fits in its 4,096 bytes and tries again at each later write; zlib's
  `gzFile` hands its output on only when 8,192 bytes of it are full. The crate's streams (`cstream.rs`, `gz.rs`) now do the
  same, so every writer's answer on a full disk is FreeSurfer's without counting bytes.
- **How we know:** *measured* (`irules13` and `irules14`, `/dev/full`, plain and compressed).

## Part 14 (§93, §95: NIfTI written): the comparison

- **What:** `src/io/niiwrite.rs` and `src/io/niiheader.rs` against `inii` (400 calls), `inif` (250) and `irules14` (287) with seeds
  7 and 13 in both modes: **none unexplained**.
- **How we know:** *validated* (2026-12-22).

## Part 14: what the probe showed beyond the spec's text

- **What:** the sums of the header's quaternion put the element below the diagonal first: `R21 + R12` and `R32 + R23` in every branch
  that has them, `R13 + R31` (the element above the diagonal) for the third pair. It shows only in the payload of a NaN when both
  are NaNs.
- **How we know:** *measured* (56 own lines, each element a NaN of its own payload, in the four branches).
- **What:** the warp map's `[INFO] niiWrite()` line comes before the bad orientation's warning.
- **How we know:** *measured* (`inii`, seeds 101 and 202).
- **What:** the ico7 surface's 64-bit voxels are copied into the written shape as 32-bit integers at each voxel's index **within its
  row** (FS-481 with `reproduce`): each of the six slices holds the source's next 27,307 32-bit numbers. fs.volume's
  `mri_reshape` had taken the copy as one run of bytes, which is right for one row only; it is corrected (160 of 160 own
  lines of 64-bit volumes on the fs.volume probe, 79 before).
- **How we know:** *measured* (`irules14`'s two lines, `reshape` lines of the fs.volume probe's generator, seeds 1 to 40).

## Part 15 (§97, §98: NIfTI read): the comparison

- **What:** `src/io/niiread.rs` against `inir` (500 calls), `inip` (300) and `irules15` (737) with seeds 7 and 13 in both modes: none
  unexplained but `irules15`'s two ANALYZE reads (§101, not built yet) and one line of `inip` at seed 13 that asks for 67 million
  columns (FS-643 with `reproduce`), which the probe's 1 GiB of address space ends.
- **How we know:** *validated* (2026-12-22).

## Part 15: what the probe showed beyond the spec's text

- **What:** the extension's intent is an unsigned 16-bit number (`ff ff` is 65,535, the version 16,776,961). FreeSurfer's tags are read
  once whatever the extension's size leaves (4 bytes left still give a first tag); the 12 bytes a tag needs are asked for from
  the second tag on. The displacement vectors' default (intent code 1006) applies only when the extender says no extension: one
  that is not FreeSurfer's, or not valid, leaves the volume's intent. A pair's sform prints its `[DEBUG] niftiSformToMri()
  sform:` too.
- **How we know:** *measured* (`irules15`, `inir`, `inip`).
- **What:** a voxel offset that is not a number becomes the lowest 64-bit integer: a plain file refuses it, a compressed one takes it as a
  place past its end (zlib counts from where it is, in 64 bits, and wraps), so its first row reads 0 numbers.
- **How we know:** *measured* (`inir` at seed 7).
- **What:** `nan_inf_check`'s message (§42) has no newline of its own, and `errno` is 0 when `mri_read` cannot tell a file's type: part 6's
  build had a newline too many and kept `errno`; both corrected.
- **How we know:** *measured* (`inir`, `irules15`).

## Parts 13 to 15: speed and tests

- **What:** FreeSurfer runs none of these on threads. CPU seconds at one thread on both sides (the best of five, `speed/cpu.sh`, the
  batches' hexadecimal bytes parsed on both sides): ten volumes of 88 x 88 x 88 floats written as `.mgh` 0.36 against 0.93, `.mgz`
  0.66 against 1.32, `.nii` 0.33 against 0.85, `.nii.gz` 0.68 against 1.24; a `.nii` of 256 x 256 x 128 shorts read 0.35 against
  0.76, scaled 0.42 against 0.79, compressed 1.36 against 1.67. The voxels are read into the volume's own memory; a writer or a scaled
  reader holds one slice beside it. `tests/golden_io.rs` grows by 6 hashes (`mgh13`, `nii14`, `nii15`), their 490 lines
  identical on the probe but 12 where FreeSurfer crashes; `tests/defects_io13.rs` and `defects_io15.rs` (16 and 16 tests).
- **How we know:** *measured* (2026-12-22).

## Part 10 (§75 to §81), §85 and §87 (labels, points, tables, point sets, registration files): the comparison

- **What:** `src/labels/` (`label.rs`, `points.rs`, `annot.rs`, `pointset.rs`) and `src/io/regfile.rs` against `ireg10` (300 calls), `ilab`
  (400), `ilabw` (300), `ictl` (300), `iatb` (300), `irules10` (55), `ilps` (300), `irules11` (81), `ilcv` (500) and `irules12`
  (188) with seeds 7, 13, 101 and 202 in both modes: **none unexplained**.
- **How we know:** *validated* (2026-12-22).

## Part 10: what the probe showed beyond the spec's text

- **What:** `MRIfillPoints` compares a voxel with the fill value itself, not with the `float` it is stored as: a fill value no `float`
  holds (16,777,217; 2,147,483,647) is never met, so its voxels are counted again at each point that falls on them.
- **How we know:** *measured* (24 own lines, four voxel types).
- **What:** `LabelAlloc`'s message for places that cannot be allocated shows an empty name when no name is given.
- **How we know:** *measured* (`ilabw` at seed 7).

## Reading an ordinary file gives no notice

- **What:** FreeSurfer reads the header of every compressed volume that has voxels, whatever their count of bytes (multiples of the
  1,024 bytes it passes over at a time included): FS-76's division by 0 needs a volume without voxels. A negative count of bytes, a multiple of
  1,024 too, is what zlib refuses, with every later read of the file.
- **How we know:** *measured* (35 own lines: 16 x 16 x 16 and 32 x 32 bytes, floats of two frames, extents and frames of 0, an
  unknown type's negative size).
- **What:** a tag's number that the end of the file cuts, or that is not there, is not used: the readers say there is no tag. So no
  correction shows, and neither FS-49 nor FS-167 is noted. The two notices had hidden, in `itags`, that `TAGread` of a negative length
  leaves the stream's error flag set and `errno` 14: the system refuses a read of more bytes than a program can address.
- **How we know:** *measured* (`itags`, seeds 7 and 13: 0 unexplained once both are as FreeSurfer's).

## gzip files read and written several times faster

- **What:** the time of an `.mgz`'s reading is its decoding (27 of 34 ms for a noisy volume of 256 cubed bytes, 101 of 152 ms for one of
  floats), of a plain volume's the operating system's pages (67 MB in 41 ms, the speed of a bare read of the file). zlib-rs decodes these files
  2 to 6 times faster than zlib 1.2.11, with the CRC-32 on the processor's carry-less product. A whole gzip file is decoded ahead of
  what is asked; one that is cut, damaged or unusual is read again from its start by zlib's own rules, the same requests in the same order, so
  every answer on it stays FreeSurfer's (60 files, whole, cut, damaged at one bit, joined, with other bytes after them, read by
  400 requests of random sizes with seeks among them: every answer the same both ways).
- **What:** the scan parameters and tags of an `.mgz` come after its voxels, so FreeSurfer decodes them all for a header. A deflate stream can
  be entered at a block near its end; the 32 KiB before that block are unknown, and the end is taken only when none of its bytes comes
  from them and the stream ends exactly at the file's trailer. Of recon-all's volumes that compress to more than a fifth of their size
  (the others decode in a few milliseconds) 69 of 93 give their end so, from the last 64 KiB to 1.5 MiB, in 0.6 to 10 ms; all 69 the
  right bytes. **What this gives up:** the header of a file whose voxels are damaged is read without noticing it (FreeSurfer's reader
  then loses the parameters and tags); `reproduce` decodes everything.
- **What:** zlib's level 6 takes 655 ms for that noisy volume and 1,745 ms for the float one. zlib-rs's level 2 finds nearly the same
  matches: files 1.5 % larger, 0.5 % larger, and 0.2 % smaller for `orig`, `brain` and the float volume, 3 to 6 times sooner. Of labels and
  masks its files are half as large again (`aseg` 530 KB against 339), so a piece fewer than one in eight of whose bytes differ from the one
  4 before them takes level 5: `aseg` 7 %, `aparc+aseg` 4 % larger, `wm`, `filled` and `ribbon` 1 to 5 % smaller than zlib's. The data go
  through it in pieces of 256 KiB, each with the 32 KiB before it as its history, on as many threads as the caller asks for; the
  file is the same for every count. FreeSurfer reads these files (the voxels' hashes the same). By default a compressed volume of a megabyte or
  more is written so: **its compressed bytes are not FreeSurfer's, its content is**; `reproduce` writes FreeSurfer's bytes.
- **How we know:** *measured* (2026-12-22, one thread on both sides, beside other work: first estimates; `speed/cpu.sh`,
  `fs-io-candidate time`).

## A volume's voxels read and written on several threads

- **What:** a deflate stream has no index, and each block may copy from the 32 KiB before it. FreeSurfer's own `.mgz` and `.nii.gz` files (one
  stream; `orig`'s 6.8 MB are 324 blocks, a float volume's 34 MB 2,204) can still be decoded on several threads: each one begins at the first
  block it finds in its part of the file, keeps a number for each unknown byte, and what it decoded counts only when the part before it ended
  exactly there. 260 volumes of recon-all's recordings and of fMRIPrep's runs, each read on
  2, 3 and 5 threads: 780 of 780 decoded so without falling back, every voxel, header, message and notice as on one thread. A
  file that is cut, damaged, joined or continued is left to one thread and zlib's rules, so its answers stay FreeSurfer's.
- **What:** of the unknown bytes, some live long: 3.5 MB of `orig`'s data after a beginning in its middle, 1.2 MB of a float volume's,
  18 MB of `aseg`'s. Decoding a noisy volume to numbers instead of bytes takes 12 % more time; they are filled in at 3 GB/s.
- **What:** new memory is the slow part of a large volume: the system gives 67 MB of it in 38 to 47 ms (1.4 to 1.8 GB/s, 4 KiB at a time), more than
  the decoding of a label volume (`aseg`: 5 ms of 42). Threads share that cost too. With pages of 2 MiB (tried with glibc's
  `glibc.malloc.hugetlb=1`, no change of the program) `aseg` is read in 21 ms instead of 52 at one thread and `brain` in 8 instead of 14.
- **What:** a zlib-rs compressor that is reset and used again is not a new one: its window keeps the old bytes, the first look-ups reach a few of
  them, and the compressed bytes differ from run to run with the threads' order (6 of 43 volumes' `.nii.gz`; the content is right). Its window is
  filled with zeros between two pieces, which makes it one (`src/io/quickgz.rs`, tested on 60 pieces). A new compressor for each piece would leave
  2.5 MiB of holes in each thread's memory.
- **How we know:** *measured* (2026-12-22; `fs-io-candidate time same`, `time volume`, `time mgz` with `THREADS`; the times are first estimates beside
  other work, a load of 28 to 39 on 32 threads).

## Parts 30 and 31: volumes read as the programs read them (§134, §136), and the labels' names

- **What:** a name with a `*` that matches does not always leave `errno` 0. A pattern whose folder part holds the `*` (`w/*/a.mgh`) leaves 2
  when any of the folders it goes through has no such name, or when one of the matches of that part is a link to nothing, even when another folder
  gives the file; a plain file among the folders changes nothing. The next message then begins with `No such file or directory`, although the
  volume was read. `mri_read`'s error for a frame out of range and `nan_inf_check`'s clear it first.
- **What:** the error codes (`Gerror`) of the readers, which no earlier group printed: `mghRead`'s errors before the voxels and `nan_inf_check`'s are
  -4 (`ERROR_BADPARM`), the transform that does not load -5; the clean room had -5, -5 and -1. 1,422 files of the earlier groups' (MGH, MGZ,
  NIfTI, their damaged ones) and 898 NIfTI pairs read through `MRIread` give the same messages and codes, but for ANALYZE (not built yet).
- **What:** `MRIremoveNaNs` into a new volume counts in the copy: under FS-161 (a complex volume's copy holds the first half of each row's bytes)
  FreeSurfer misses the voxels its copy leaves out, and says nothing of them.
- **How we know:** *measured* (`irea`, `irnn`, `irules30`, `icnf`, `irules31`, `icma` on the probe `9b476642...`, seeds 7, 13, 101 and 202, both modes: 0
  unexplained; 21 own patterns, 8 own lines for the errors after one).

## A tag whose length no memory holds

- **What:** a tag of an `.mgz` that is passed over with a damaged length: FreeSurfer allocates the length first and ends with status 254 when the
  machine refuses it. A length of 2^40 bytes or more (any flipped bit of the number's first three bytes) is refused by every machine, so both
  modes end so too; below that, and past what the file holds, the machine decides and the clean room reads on (FS-178). Found by the volume
  programs' clean room on 13 of 500 damaged files.

## Part 16 (§101, §102: ANALYZE): what the probe showed beyond the spec's text

- **The comparison:** `iana`, `ianw` and `irules16` with the seeds 7, 13 and 101 in both modes, 1,627 calls a seed: none unexplained; `irules15`'s two ANALYZE
  reads are identical now.
- **`SPM_START_FRAME`'s line** comes first of all, before the error of an `.img` name with a padding, once for a pair and twice for a series.
- **The message of a corrected extent** holds the words `rows/cols` whichever was corrected: `INFO: <img> really has <n> rows/cols`.
- **A missing `.mat` file** leaves `errno` as it was; a missing voxel file of a series leaves 2.
- **A series' files** are each read from the header's voxel offset, as a single pair.
- **A name of exactly `.img`** written as ANALYZE is a series' stem (`.img001.img`), not a pair.
- **How we know:** *validated* (the three groups); *tested* (`tests/defects_io16.rs`: the header's lines at a diagnostic level above 0, long names, threads).

## Part 19 (§104, §105: COR, bshort and bfloat volumes): what the probe showed beyond the spec's text

- **The comparison:** `icor`, `ibvl`, `iwcb` and `irules19` with the seeds 7, 13, 101 and 202 in both modes, 1,781 calls a seed: none unexplained.
- **`errno`:** a COR header's number beyond its type's range leaves 34; counting a bvolume's slices leaves `errno` as it was.
- **A bvolume's header read alone** has frame records without matrices.
- **A header without voxels written as a bvolume** ends the program only at the first voxel file: a name that cannot be opened gives its error first.
- **`register.dat`:** §105's direction matrices are singular but for rounding; with some orientations rounding hides it and both files are
  written (*tested*, `tests/defects_io19.rs`).

## Part 33 (§142: GCA morphs read as volumes): what the probe showed beyond the spec's text

- **The comparison:** `im3z`, `iwrp` and `irules33` with the seeds 7, 13, 101 and 202: every line but one, where FreeSurfer stops at its
  licence check (the node-coordinate frames 7, 8 and 9 since 2026-12-23, through fs.filter's Voronoi diagram and soap bubble; the seed 909 too).
- **The node-coordinate frames:** the volume carries the image geometry's direction cosines and centre; the nodes are added in the order slices, rows, columns (another
  order changes last bits of the index volumes, which the soap bubble's printed changes show); the field is the file's integer coordinates. A head's
  `talairach.m3z`: frames 7 and 9 bit for bit.
- **A head's morph:** `talairach.m3z` of a recorded head (128 nodes a side, 32 MB) gives FreeSurfer's displacements, labels, Jacobians, signs and validity
  bit for bit, messages included.
- **The volume's resolution** is set as `MRIsetResolution` sets it: the ends of the axes, the thickness (the largest size) and the pixel size (their mean) follow.
- **The scaled original volume** is printed from the double quotient, not from the float that is kept.
- **An image without an inverse** (warp formats 2 and 3) ends the program at the first node: `MatrixMultiplyD(): m1 is null`.
- **Memory and speed:** FreeSurfer keeps 264 bytes a node and computes every volume at least six times; larmorx keeps 40 and computes them once
  (first estimates beside other jobs, one thread each: 3.1 s and 556 MiB in FreeSurfer's library, 0.44 to 0.6 s and 150 MiB in larmorx; 0.35 s on 8 threads).

## Parts 34, 36, 38 and 39 (§144 to §158: transforms, GCA morphs): what the probe showed beyond the spec's text

- **The comparison:** `itrl`, `itrm`, `itrc`, `igcw` and `irules34` (2,200 calls) with the seeds 7, 13 and 101 in both modes: every line, but for the bytes after the end of
  a name in a linear array's geometry (2 to 11 lines a seed; no file holds them).
- **The cubic B-spline onto the atlas** (interpolation 5, `mri_convert -at <morph> -rt cubic`): FreeSurfer makes the source's cubic B-spline coefficients and samples them;
  §157's text says such a sample gives no value. Seen because a golden case differed: the comparison allows any difference on a line that notes FS-931. Bit for bit since.
- **A format of -1** given to the warp volume's writer ends the program (`[ERROR] unknown dataformat`, status 1); 4 to 7 write frames of 0.
- **The message of a morph without its inverse** is `TransformSample: gcam has not been inverted!` for all three samplers.
- **A composition's mismatch** prints the image's geometry as `LTAdumpVolGeom` does (`valid  1`, `width  5`, ...), not as an `.lta` file holds it.
- **`TransformInvertReplace` with a volume of another extent** than the inverse's reads the index volumes by their own rows.
- **A NIfTI file's conversion to displacements** is told before the header's orientation is looked at.
- **Copies:** a morph's copy has its geometries' names assigned onto `unknown` (`\0nknown` after an empty name), so its file differs in those bytes from the file it was read from.
- **A head:** `mri_convert -at` and `-ait` of a recorded head's `nu.mgz` with its `talairach.m3z`: every byte. First estimates beside other jobs (load about 31), one thread:
  FreeSurfer 4.4 s and 46 s of processor time a program; larmorx's calls: the morph read 0.24 s, onto the atlas 0.73 s (0.25 s on 4 threads, 0.14 s on 8), the inverse 12.8 s (4.8 and 3.3 s; nearly
  all of it the three soap bubbles; since the same evening 4.6 s, 2.2 and 1.7 s: `docs/findings/fs-filter-clean-room.md`), back onto the image 0.72 s (0.22 and 0.14 s).
- **Not known:** the header fields the resampled volume keeps beside its geometry (TR and the like are 0 in `mri_convert`'s output here, as in larmorx's; other fields were not looked at).

## A `.mat` file whose name length is -1 (FS-1720)

- **What:** a version 4 `.mat` file with the name length -1 (a damaged header) makes FreeSurfer allocate no byte for the name (`length + 1` is 0) and ask the system
  for a read of 2^64 - 1 bytes, which it refuses (`errno` 14, `Bad address`). What the stream's buffer already held of the file, up to 4,076 bytes, is written into the
  memory that was not allocated. With 24 bytes or fewer left in the file FreeSurfer then gives `matfile: only read <n> bytes of name (4294967295 specified)` and no matrix;
  with more it crashes or aborts. A length of -2 and below ends the program at the allocation, as the specification says.
- **What larmorx does:** both modes give the short file's error and no matrix, whatever the file's length; a notice where FreeSurfer's memory would have been damaged.
- **How we know:** *validated* (one line of `imat4` with the seed 101; the fixed group `ioseeds`; 13 hand lines). Version 5's name lengths of -1, -2, -8, -9,
  2^30 and 2^31 - 1 crash FreeSurfer, and larmorx reads on.

## A file that is no Signa file gives no notice

- **What:** `mri_identify` tests a file it does not know by its name for GE's Signa header. FS-224 (a file left open) and FS-225 (integers read by one byte) were
  noted for every such file, `.m3z` files among them, though no answer changed. FS-225 is noted now only where it decides whether the file is a Signa file; FS-224, which changes no answer, is not.
- **How we know:** *validated* (`iident`, `isig`, `irules4` and `ifmt`, seeds 7 and 13, both modes, again with none unexplained).

## Integer volumes made float, and the limits

- `MRIchangeType` of an integer volume to float and `MRIlimits` work on whole rows of the processor's vectors now: a scaled ANALYZE volume of 256 voxels a
  side is read in 0.16 s where FreeSurfer's library takes 1.0 (first estimates, one thread). Of -0 and +0 the first met stays, in FreeSurfer's order of the voxels.
- The voxels of a compressed volume read on 8 threads take 0.75 MiB less (30,208 KiB for a 256-voxel head: within 10 % and 8 MiB of FreeSurfer's).

## Transforms used by the atlas programs (§144 to §158): what the probe showed beyond the spec's text

- **`TransformAlloc(type)`** makes an array whose own type stays voxel to voxel, whatever the type asked for; only the transform says the type. `TransformCompose` into a
  new transform therefore gives an array of type 0 for a register.dat source.
- **The last error's code** of a transform file that cannot be opened: -5 for an `.lta`, -4 for a register.dat.
- **`TransformConcat`**'s errors are of code -4 (exit status 252).
- **A folder in an `.xfm`'s place** opens, and its first read fails: the message is the one of an empty file, after `Is a directory`.

## A median of two NaNs

`median` of an even count adds the second middle to the first: of two NaNs the second one's bits stay (300 lists on the fs.core probe, all identical since).
