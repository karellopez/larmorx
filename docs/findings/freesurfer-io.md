# FreeSurfer 8.2.0's file helpers and volume formats (`fs.io`): findings

**Closed to FreeSurfer clean-room implementers** (source-derived: it names FreeSurfer's files and
lines; the behaviour is in `specs/freesurfer-io.md`). Written by the replica author of queue item
3.1-25 (FreeSurfer's foundations, track A, relay 10). Defect IDs FS-167 to FS-176, decided by rules
A to D (CLAUDE.md, D13); the register's entries are in the orchestrator's handoff.

## Part 1: fio.cpp, bfileio.cpp, MRIio_old.cpp (3.1-25, piece 1)

### FreeSurfer links its own, older znzlib

`packages/nifti/znzlib.c` (FreeSurfer's copy, the one `libnifti.a` and every program link) reads a
compressed file with `gzread(file->zfptr, buf, ((int)size) * ((int)nmemb)) / size` and writes with
`gzwrite(..., size * nmemb) / size`: one zlib call, the count of complete members, no
`ZNZ_MAX_BLOCK_SIZE` loop, no `** znzread: read short by N bytes` warning and no
`nmemb - remain/size` count (nifticlib 2.0.0's, which `larmorx_io::znz::ZnzFile::read`/`write`
translate, with FS-76 and FS-77). Measured: a 5-byte `.gz` read as two `znzreadInt`s gives the count
0 and no warning for the second (the probe's `zr zi ... 0000000100`). So `fio::fs_znzread` and
`fs_znzwrite` (FreeSurfer's form) call `GzFile::gzread`/`gzwrite` and `StdioFile::fread`/`fwrite`
through `ZnzFile::gz()`/`stdio()`. The `(int)` product overflows past 2^31 bytes (a negative length,
zlib's `gzread` refuses it with -1); larmorx returns -1 there too. A member size of 0 divides by zero
(SIGFPE) in FreeSurfer: FS-76's case, 0 here. **For track C / the orchestrator:** `larmorx_io::znz`
needs a FreeSurfer dialect (or these two functions moved there) for the volume readers of 3.1-27 and
later (MGZ through `znzread` of whole slices).

### FS-167 and FS-49: the one-number readers at the end of a file (memory contents)

`fread1` (`fio.cpp` 73: `unsigned char c;`), `fread2` (83: `short s;`), `freadLong` (194),
`freadFloat` (287: `char buf[4];`), `znzread1` (334), `znzreadDouble` (439), `znzreadInt` (455),
`znzreadLong` (469), `znzreadShort` (484), `znzreadFloat` (570) read into an uninitialised local;
`fread` and `gzread` copy the bytes they get, so a short read leaves the rest as the stack held it.
`freadInt` (182) and `freadDouble` (169) are FS-49 (registered with `MatrixReadFrom`); `freadInt`'s
test `(err = fread(...)) < 0` can never be true (`fread` returns a `size_t`, 0 or 1), so it never
prints. `fread3` (96) clears its `unsigned int i = 0` first: defined. The `Ex` forms read into the
caller's variable and swap it whatever the count (rule C, kept). Both modes fill the missing bytes
with 0 and note it; the probe compares those bytes as wildcards (`?`). Seen in the official build: the
stack held 0 for `fread1`'s byte, 0x00 for `fread2`'s, and earlier strings' bytes for the doubles
(`a0122532435f0000`): memory contents indeed.

`mghRead`'s header (relay 59, from relay 58's finding): the six sizes after the version are read
with `znzreadInt` and never checked, so a file that ends inside them (a short text named `.mgz`:
zlib reads a file that is not gzip as plain data) gives sizes and a type from the text's bytes and
the earlier number's or memory contents. With the old default (missing bytes 0) the 13 bytes `not a
volume\n` gave width 1,629,517,423, height 1,819,635,045, depth and frames 0: no voxel to read,
but `MRI::initIndices` filled index tables of about 13.8 GB (`(extent + 1000) * 4` bytes each); a
2 GiB memory box killed `mri_binarize --i t.mgz`. With `reproduce` (FreeSurfer's bytes) the frame
count is the depth's bytes and FS-760 refuses it (status 254, as the official program). Rule B now:
by default a file that ends before the type's last byte is `mghRead(<name>, <frame>): read error`
(the version's own message), no volume, FS-167's notice; `reproduce` unchanged. A header cut after
the type (dof, the RAS flag, the geometry) is read as before in both modes. Index tables past the
machine's memory (frame records and tables filled before any voxel is read beyond 16 GiB) are
refused in both modes as FS-760's frames are: FS-1342 (fs.mri's `Mri::new_beyond`; the tests in
`larmorx-freesurfer-io/tests/mgh_cut_header.rs`).

### FS-176: swapLong64 returns through a double

`machine.cpp` 37-53: `double w; ... w = *((long64 *)(pVar)); return w;`: the reversed 64-bit integer
is converted to `double` (cvtsi2sd, round to nearest even) and back (cvttsd2si: 2^63 gives
0x8000000000000000). `fio.cpp` calls it in `freadLong` (on the number read: the result rounded),
`fwriteLong` (on the number to write: the stored bytes are the rounded byte-reversed number),
`znzreadLong` and `znzwriteLong`. Measured: `fwriteLong(-8417788160845815563)` writes
`80 2e 02 44 5e 4b e0 f5` where the number is `8b 2e 02 44 5e 4b e0 f5`; `freadLong` of
`21a0c5007f737ffe` returns `21a0c5007f738000`. Callers: `fstagsio.cpp` and `tags.cpp` (tag data
lengths, `znzwriteLong(dlen)`, `znzreadLong`): small non-negative lengths, whose reversed form has
only its top bytes set, are exact, so the `.mgz` tags of recon-all are not affected; any negative or
large number is. Rule A: by default exact; `reproduce` rounds (`machine::swap_long64`). Relay 1 had
noted it (`machine.rs`) for when a program reaches it.

### FS-168: fio_dirname reads the name after freeing it

`fio.cpp` 633-640: for a name of one character (after the trailing slashes), `free(pname)` comes
before `if (l == 0 || pname[0] == '/')`. The official build (`objdump` of `fio_dirname`) loads
`pname[0]` after the `free` and the `calloc(2)`: glibc's tcache has written its next pointer
(safe-linked: the chunk's address shifted right by 12, xored with the bin's head) over the first
bytes, so the byte compared is an address bit pattern. Measured: in one run `fio_dirname("a")` gave
`/` (twice, in different case files) and `.` in another; `"b"` gave `.`. The intended result is `.`
(the one character cannot be `/`: a lone `/` is stripped to the empty name). Both modes `.`, noted;
the probe compares these lines apart (`VARY`).

### FS-169: fio_DirIsWritable's 2,000-byte buffer

`fio.cpp` 765: `char tmpstr[2000]; sprintf(tmpstr, "%s/.junk.54_-_sdfklj", dirname)`. The official
build is compiled with `_FORTIFY_SOURCE` (`__sprintf_chk`): a result of 2,000 bytes or more aborts
with `*** buffer overflow detected ***: terminated` (signal 6) before any file is made. Measured on
names of 1,982 and 4,100 bytes. Both modes use the whole name (rule B would make it an error; a long
directory name is a sensible input, so the port proceeds: the system decides, `ENAMETOOLONG` past
4,095 bytes).

### FS-170, FS-171, FS-172: TSV::read

- FS-170: `fgets(line, 5000, fp)` (1045) at the end of an empty file returns NULL and leaves
  `char line[5000]` uninitialised; `strtok_r` then reads it. In the probe the stack held a NUL first
  (the result `no data found`), which is the port's answer.
- FS-171: `size_t ln = strlen(token) - 1; if (token[ln] == '\n') ...; ln = strlen(token) - 1; if
  (token[ln] == '\r') token[ln] = '\0';` (1055-1058, and 1064-1067 for the later fields): a field
  that is exactly `\n` becomes empty, `ln` wraps to `SIZE_MAX`, and `token[ln]` is the byte before the
  field. For later fields that byte is the tab before them (inside the line); for the first field
  starting at `line[0]` it is the stack byte before the buffer, written with 0 when it is `\r`.
  No visible effect; noted (both modes the empty name).
- FS-172: the loop `while(!feof(fp))` (1074) with `fscanf(fp, "%lf", &val)` (1079) treats a matching
  failure (0) as a value: `row.push_back(val)` keeps the previous number (`double val;` uninitialised
  before the first). glibc's `%lf` leaves the failing character unread, so when nothing at all was
  read the next call fails at the same place and the loop never ends; rows of stale numbers grow
  until `std::bad_alloc` (the probe's 1 GiB limit) or the probe's 5 s alarm. Where the failed
  conversion read characters (`-.-.5`: `-.` read, failing at the second `-`) the loop moves on;
  `reproduce` follows it there. Rule B by default (an entry that is not a number in a table of
  numbers makes no sense): an error.

### FS-173: TSV::print's format

`fio.cpp` 1111-1115: `char fmt2[1000]; sprintf(fmt2, "%s%s", fmt.c_str(), "\t"); fprintf(fp, fmt2,
data[r][c]);`: the caller's format with one `double` argument. `%d` printed `1` for every number in
the probe (the register `fprintf` reads for an `int`), `%s` crashed; a format of 999 bytes or more
overflows `fmt2` (`__sprintf_chk`: abort). No caller of `TSV::print` or `TSV::write` exists in
FreeSurfer 8.2.0 (only `mri_glmfit` reads tables); the inventory reaches them statically. Both modes
refuse such formats.

### FS-174: lcalloc ends the program with status 0

`MRIio_old.cpp` 29-52: `MGHprint_error` prints its message and calls `exit(0)`. Measured:
`lcalloc(2^64 - 1, 2)` prints `Cannot calloc()` and the child exits 0. Callers: `mri_tess.cpp`
(`mri_mc`'s and `mri_pretess`' tessellation arrays), `mrisurf_timeStep.cpp`, `mri_tessellate.cpp`,
`tkregister2.cpp`: an allocation that fails (an enormous volume) ends those programs "successfully",
so a script (recon-all's `mri_tessellate` step) goes on to read an output that was never written.
Rule A: status 1 by default.

### FS-175: the byte swaps past the buffer

`bfileio.cpp` 51-118: `for (n = 0; n < nmax; n += 8)` swaps whole groups of `nbufbytes` rounded up.
`fio.cpp` 297 and 312 pass `nbufbytes` 1 for a 4-byte buffer (intended: one float); every other
caller passes a multiple of the size (`mriio.cpp` 2954, 3662, 5319-5321, 6474-6475, 7943,
`fscnpy.cpp` 123-154, `bfileio.cpp` 328-454). The port's slices know the buffer's end: a group past
it is left as it is (both modes), noted.

### Kept (rule C), no defect ID

- `fwrite2` clamps to [-32767, 32767] (`fio.cpp` 133), not -32768.
- `fwrite3` writes `v << 8`'s top three bytes: the low 24 bits; FreeSurfer's quad and triangle files
  use it for counts and for the magic numbers (-1 & 0xffffff is `QUAD_FILE_MAGIC_NUMBER`).
- `fio_dirname("")` and `fio_basename("")` give `/` (`fio.cpp` 631-641, 691-701); `fio_dirname`
  keeps a slash before the last one (`a//b` gives `a/`); `fio_extension` returns everything after the
  last dot, slashes included. No caller passes such names on the default paths.
- `fio_DirIsWritable` truncates and removes a file already named `.junk.54_-_sdfklj`.
- `TSV::write`'s failure message says `TSV.read()` (1123).

### The probe (validation/probes/fs-io)

`fsio.cpp` runs each case in a forked child limited to 1 GiB of address space and 5 seconds, inside a
fixture directory, and prints FreeSurfer's results; `check.py` compares them with the port's
(`examples/fs_io_probe.rs`, `tests/fs_io/cases.rs`) through the oracle-output cache. Seed 1, 1,100
cases: `reproduce` identical on 1,000 of 1,000 comparable lines (98 with memory digits), 12 `VARY`
lines identical, 88 `SKIP` (53 FS-175, 32 tables, 3 FS-169); `fix` differs only with notices (FS-01
31, FS-167 31, FS-49 4, FS-172 2, FS-174 71, FS-176 47). Seed 7, 22,000 cases (log
`<workspace>/oracles/logs/fs-io-probe-seed7.log`): `reproduce` identical on 20,279 of 20,279
comparable lines (2,150 with memory digits), 268 `VARY` lines identical (164 `fio_dirname`, 104
empty tables), 1,453 `SKIP` (864 FS-175, 519 tables, 70 FS-169); `fix` differs only with notices
(FS-01 831, FS-49 207, FS-167 729, FS-171 1, FS-172 44, FS-174 1,162, FS-176 810). Portable seed 1, 1,000 cases: 911 identical,
89 hashed as `SKIP`, hash `ce3ddcd0...` (`tests/fs_io_official.rs`), passing with AArch64's NaN
emulated (`nan_trap.c`, `NAN_TRAP_ARM=1`, `NAN_TRAP_DIR` set: 0 NaNs to flip) in debug and release.

## Part 2: tags.cpp, fstagsio.cpp, mri.h's VOL_GEOM::write/read, colortab.cpp's binary tables (3.1-25, piece 2)

**Restricted** (closed to FreeSurfer clean-room implementers: it cites FreeSurfer's source). Track A,
relay 11. Taken early by the orchestrator's decision of 2026-11-13: tags.cpp's reached functions (queue
item 3.1-30) and colortab.cpp's binary readers and writers (3.1-33), which FStagsIO calls.

### The name buffers (the orchestrator's decision (2), 2026-11-13)

- `VOL_GEOM::fname[STRLEN]` has the member initialiser `= {'\0'}` (mri.h 202): every `VOL_GEOM`, an
  `MRI` (a subclass) included, starts with 1,024 zero bytes. The copy constructor (mri.h 250) runs the
  initialiser and then `strcpy`: a copy's bytes after the name are zeros; the assignment operator (293)
  `strcpy`s into the existing buffer: the bytes after the name stay. `VOL_GEOM::write` (512-559) writes
  `memcpy(buf, fname, 512)` (`.mgz`): those bytes reach the file. Every reached allocation of a
  structure holding a `VOL_GEOM` is zeroed (transform.cpp 646-651 `calloc` for LTAs, 2132 and 2614 for
  TRANSFORMs; gcamorph.cpp's GCAMalloc `calloc`; MRI's constructor), so no reached name byte is memory
  never written: the decision's second clause ("default zeros with a notice") has no case today; a later
  item that meets a `malloc`ed one adds the notice. `MRI_FRAME::name` (mri.h 114) is the same (frames
  `calloc`ed, mri.cpp 211) and `write_mri_frames` writes all 1,024 bytes (fstagsio.cpp 441).
- Port: `larmorx-freesurfer-core::cname::CName` (1,024 bytes, `strcpy` keeps the tail); `VolGeom::fname`
  and `MriFrame::name` use it (fs.mri: every `fname = x.fname.clone()` was a `strcpy`: vol_geom.rs'
  copy_fields, mri.rs's MRIallocFromVolGeom/copyVolGeom/MRIcopyVolGeomFromMRI/MRIcopyHeader, copy.rs's
  MRIcopy). The fs-mri probe's hash is unchanged by it.
- In `write_gcamorph_geom` (fstagsio.cpp 534-535) the geometries are written from copies, so their tails
  are zeros there: the only writer of `VOL_GEOM::write` today never writes a stale tail. A frame name's
  tail does reach the `.mgz`.

### Mechanisms of FS-177 to FS-194

- **FS-177** tags.cpp 42 and 241, fstagsio.cpp 1065: `ErrorExit(..., "failed to calloc %u bytes!\n",
  tag, len)` with `len` a `long long`: `%u` takes the low 32 bits (measured: -1 prints 4294967295).
- **FS-178** the skippers `calloc(len, 1)` the whole length before `fread`/`znzread` (tags.cpp 41, 240;
  fstagsio.cpp 1064); read_mri_frames' rest (fstagsio.cpp 950-952, 1189-1191) `calloc`s and reads into a
  NULL buffer when the allocation fails (no check: a crash where the file has bytes). In the probe (1 GiB
  address space) lengths beyond about 1 GiB fail; the probe skips cases above 256 MiB.
- **FS-179** `fscanf(fp, "%s", buf)` into `char buf[MATRIX_STRLEN]` (tags.cpp 182, 186), `sscanf(buf, "%s ...",
  ch, ...)` into `char ch[100]` (tags.cpp 409 in znzReadMatrix; fstagsio.cpp 836 in read_matrix).
- **FS-180** the 1,600-byte `buf` is not NUL-terminated (tags.cpp 407, fstagsio.cpp 831: `znzread` of
  exactly MATRIX_STRLEN into an uninitialised stack array); glibc's `sscanf` takes the string's length
  first (`_IO_str_init_static_internal` with size 0: `strlen`), so it reads past the array whenever the
  bytes hold no NUL; the numbers change only where the scan reaches the end.
- **FS-181** `M->rptr[1..4][1..4]` (tags.cpp 154-169, 202-217, 357-372; fstagsio.cpp 362-377,
  1088-1103) with `rptr` of a smaller matrix: an out-of-bounds pointer read.
- **FS-182** `strcat(cmd_line, argv[i])` (tags.cpp 129-131) into `mri_segment`'s `char
  cmdline[CMD_LINE_LEN]` (4,096, const.h 53; mri_segment.cpp 125).
- **FS-183** fstagsio.cpp 1019-1020: `calloc(dlen + 1)` with `dlen` = the tag length - 20: -1 gives
  `calloc(0)` then `znzread(p, 1, SIZE_MAX)` (a plain file reads the rest of the file into it; zlib's
  `gzread` refuses the negative `int` and returns -1); below -1 the allocation fails and `pedir` is NULL
  (a crash later wherever a caller `strlen`s it).
- **FS-184** fstagsio.cpp 222: `dlen += (x * y * z * len)` in `int`s.
- **FS-185** mri.h 611: `char buf[remaining]`, a VLA of the name's length - 512.
- **FS-186** mri.h 604: `znzread(fname, 1, to_read, fp)` without clearing or terminating; a `to_read` of
  0 or less reads nothing (the old name stays); the `.mgz` form (593-594) clears only 512 bytes.
- **FS-187** colortab.cpp 612-616, 747-751, 990-992 (`malloc(len + 1)`, `fread`/`znzread` of `len`,
  `strncpy` from it: no NUL unless the file's bytes hold one), 647, 804, 1021 (`strncpy(..., STRLEN-1)`
  into a `malloc`ed entry whose last byte is never written), 1174 (znz version 2 reads straight into the
  `malloc`ed entry name). Version 1 entries end at `name[len] = 0` (648, 1022), so their names are
  defined when the file gives all `len` bytes.
- **FS-188** colortab.cpp 648, 1022: `name[len] = 0` with `len` ≥ STRLEN; `sizeof(CTE)` is 1,064 (the
  probe's `fsl sizeof`): 1,024 ≤ `len` < 1,064 lands on `ri`..`count`, rewritten or unused.
- **FS-189** colortab.cpp 774 and 1147: `ct->entries[structure]` with `structure` ≥ `nentries`.
- **FS-190** colortab.cpp 1124-1125, 1173-1174: `toread = min(len, STRLEN-1)` and no skip.
- **FS-191** colortab.cpp 588-595 (version 1: `CTABfree(&ct)` then `ct->nentries` in the message: a NULL
  dereference), 612, 643, 747, 800, 990, 1019 (`malloc(len + 1)`: `len + 1` overflows for INT_MAX; a failed allocation
  passes NULL to `fread` and `strncpy`: crashes, measured in the probe).
- **FS-192** the readers' `freadInt`/`znzreadInt` at the end of the file return memory contents (FS-49,
  FS-167); the probe's official runs show such tables crashing (a garbage name length) or reading
  garbage entries.
- **FS-193** fstagsio.cpp 182-185 (strlen whole) against mri.h 551-552 (at most 512 written).
- **FS-194** colortab.cpp 679-701, 1053-1071: version 1 writes `nentries` but only the non-NULL entries;
  CTAB_VERSION_TO_WRITE (colortab.h 33; set at colortab.cpp 115, 452) is 2; version 1 is set only by the version-1 readers
  (599, 977).

### Other facts

- `sizeof(MRI_FRAME)` is 1,288 on x86-64 (measured: `fsl sizeof`): the `.mgz` frame tag's length is
  12,880 per frame. The frame's float `TM` written by `write_mri_frames` is the double `MRI_FRAME::TM`
  converted (fstagsio.cpp 445), read back as a float into the double (890) and, for a diffusion frame,
  again as a double (922; written as a double at 479).
- `255 - t` (colortab.cpp 654, 811, 1028, 1181) overflows for `t` = INT_MIN (undefined; the official build wraps):
  the port wraps (`wrapping_sub`). No file stores such an alpha; not registered.
- `VOL_GEOM`'s default constructor leaves `valid`, `width`, `height`, `depth` unset (mri.h's `VOL_GEOM()
  {}` with no initialisers for them): the probe sets them before printing (a probe's own fix, found when
  its first run printed stack values).
- The C-stream colour table readers print `CTABreadFromBinaryV1: could not read parameter(s)` for
  version 2's names too (colortab.cpp 749, 802: the version-1 text); `ErrorPrintf` prints `strerror(errno)`
  first when `errno` is set (the probe saw `Cannot allocate memory` from a failed `malloc` of a garbage
  length before the crash).

### Measured (2026-11-13, the probe `validation/probes/fs-io/`, unit oracle's build)

- Seed 7, 46,000 cases (23 commands x 2,000; boxed 10 GiB, the official run about 40 minutes): `reproduce`
  identical on 40,710 of 40,710 comparable lines (2,070 with memory digits); 3,003 lines whose official
  result is memory contents compared apart (1,769 equal, 1,234 not: FS-49, FS-167, FS-180, FS-187, FS-192);
  2,287 not comparable (FreeSurfer crashes, reads for ever or depends on the machine). Of piece 2's 24,000
  cases: 20,453 comparable lines identical, 2,731 compared apart, 816 not comparable. `fix` differs only
  with a notice (FS-176, FS-174, FS-01, FS-49, FS-167, FS-186, FS-193, FS-177, FS-184, FS-172, FS-190,
  FS-178, FS-192). The port's 46,000 lines are identical with and without AArch64's NaN rules emulated
  (`nan_trap.c`, NAN_TRAP_ARM=1 with NAN_TRAP_DIR set; 1,356 NaNs flipped), in both modes.
- Seed 1, 2,200 portable cases (`tests/fs_io_official.rs`): 1,927 identical (110 with memory digits), 273
  hashed as SKIP, SHA-256 4bf83403...; passing in debug and release and under the trap.
- Three things the first runs taught (fixed): (1) glibc's `calloc` failure leaves `errno` ENOMEM, which
  `ErrorExit` prints first (`error: Cannot allocate memory`); (2) glibc's `fscanf` reads nothing after a
  complete `nan` or `inf`, so a stream that ends there keeps its end-of-file flag clear (the port's
  scanner now asks the stream whether a read found the end, `cscan::Stream::hit_end`); (3) a colour
  table of millions of empty places printed one mark per place made 33 MB lines that ran check.py out
  of its 8 GiB box: the probe prints the non-empty entries with their indices, and messages beyond 1
  MiB by their length (`BIGTEXT`).

## Part 3: fscnpy.cpp, gifti.cpp 47-212, dti.cpp's b-value files (3.1-25, piece 3)

**Restricted** (closed to FreeSurfer clean-room implementers: it cites FreeSurfer's source). Track A,
relay 13. The behaviour is in `specs/freesurfer-io.md` §19-24; the defect texts (behaviour only) in
`larmorx_core::defects` (FS-199 to FS-220).

### fscnpy (FS-199 to FS-213)

- The object's layout (fscnpy.h, x86-64): `__magic_string` (a pointer, 0-7), `__header_len_bytes[2] =
  {2, 4}` (8-15), `__major_version` (16), `__minor_version` (17), two bytes of padding, `__header_len`
  (`size_t`, 24-31), ... `mriio.cpp` 799 makes it with `new` (heap memory never written but for what
  the constructor sets).
- **FS-199/FS-200.** fscnpy.cpp 234 `fread(&__header_len, 1, __header_len_bytes[__major_version-1], fp)`:
  major 3 reads `__header_len_bytes[2]`, the four bytes at offset 16: major (3), minor, the two padding
  bytes: 3 + 256 x minor (+ the padding's) bytes into the 8-byte `__header_len`. Version 3.0 (padding
  0) reads 3 of the 4 length bytes; the header text then starts at the length's fourth byte (0) and
  the `dict` buffer lacks the header's last byte, its `'\n'`, so the parse of line 249 runs past it
  (measured: NumPy's own version 3.0 file crashes the probe, `CRASH 11`). Majors 0 (the high half of
  `__magic_string`, a PIE address: about 21,000 bytes into an 8-byte field), 4 and up (padding,
  `__header_len` itself, `__endian`...) are memory or nonsense; measured: version 0 crashes.
- **FS-201/FS-202.** 237 `char dict[__header_len]` is a variable-length array on the stack (up to 4 GiB
  for version 2); 238's short read leaves its rest unwritten. 241-245: `restheader`, another VLA.
- **FS-203.** 249 `for (; *currpos != '\n'; currpos++)`: the scan ends only at a newline seen where an
  item starts; 255's key scan stops at a newline but 320's increment then steps over it; 282 `while
  (*currpos != ',')` and 292 `while (!isdigit(*currpos))` and the shape loop 296-317 have no end test
  at all; 267-270 read two bytes and step two without looking.
- **FS-204.** 298-307: `value` is reset to NULL after each element; a `,` or `)` before the next digit
  calls `atoi(NULL)` (SIGSEGV). NumPy writes a one-dimensional shape as `(3,)`: every 1-D `.npy`
  crashes FreeSurfer (measured).
- **FS-205.** 338 `while (__shape[__ndims-1] == 1)` has no `__ndims > 0` test: an all-ones shape pops
  to empty and reads `__shape[-1]` (the malloc chunk's size field, not 1), then 346 `while
  (__shape[0] == 1)` reads the stale 1 and calls `erase(begin())` on an empty vector: libstdc++'s
  move of `end - (begin + 1) = -1` elements, `memmove` of `(size_t) -4` bytes (measured: `CRASH 11`).
- **FS-206** (fs.mri, mri.cpp 108-129). `MRI::Shape::Shape(const std::vector<int>&)` prints its
  message for a count other than 3 or 4 and still reads `shape[0]`, `shape[1]`, `shape[2]`: past the
  vector's elements for fewer than 3. In npy2mri the vector is `__shape` after the squeeze: its
  storage (libstdc++: growth 1, 2, 4, 8 by `_M_realloc_insert`, new places unwritten; `pop_back`
  leaves the place; `erase(begin())` moves the rest down and leaves the last place) still holds the
  dropped extents, so `(1, 3, 4, 1)` gives depth 4 (measured: `3 x 4 x 4 x 1`, the verbose line) and
  `(2, 4, 1)` depth 1; a place beyond the storage or left by a growth is heap memory (measured 0 for
  `(2, 3)`: a volume without voxels). `larmorx_freesurfer_mri::mri::Mri::new_beyond` takes those
  places (`fscnpy::ShapeVec` models the vector); `Mri::new` (lists made for the call: their storage
  ends at their elements) gives memory, 0 with `reproduce`.
- **FS-207.** `__endian`, `__dtype_char`, `__dtype_len`, `__fortran_order` are not set by the
  constructor (8-26): a header without `'descr'` or `'fortran_order'` leaves them as heap memory; an
  empty `__shape` reads `__shape[-1]` from a NULL data pointer (crash).
- **FS-208.** 126-127: `__dtype_len == 8` calls `byteswapbuffloat` (4-byte groups), not
  `byteswapbufdouble`.
- **FS-209.** 521 prints `%p` of `data_src` and `data_dst` (heap addresses: ASLR).
- **FS-210.** 288 `__fortran_order = !strcmp(value, "False") ? false : true`.
- **FS-211.** 111 `size_t bytes_per_slice = __dtype_len * mri->width * mri->height` multiplies ints.
- **FS-212.** 118's short `fread`s are only counted (printed with `verbose`).
- **FS-213.** 241-246 skip `16 - total % 16` bytes when the total is not a multiple of 16; NumPy's
  `read_array_header` reads the data right after `header_len` bytes (its writer pads inside the
  header: `_wrap_header`, to `ARRAY_ALIGN` = 64 bytes in NumPy 2.3.5's `_format_impl.py`; the format's
  version 1.0 text asks for 16).
- Kept (not defects): `'|'` (and any order byte but `'<'`) counts as "different endian" (only 1-byte
  types carry `'|'`, and they are not swapped); keys are compared with their quotes, so a header
  written with double quotes has none of them (FS-207); unknown keys are skipped with the first byte
  of their value; a repeated `'shape'` appends; `array contiguous reordering ...` is printed for every
  C-order array, verbose or not; `__getarchendian` is `'<'` on every platform larmorx supports;
  `exec_progress_callback` (131) does nothing without freeview's callback; `fscnpy::read` (39-64: no
  caller; its short-read test compares items with bytes) and `fscnpy::write` (empty) are not ported.

### gifti.cpp 47-212 (FS-214 to FS-216)

- Both functions are `static` (no symbol in `libutils.a`): the probe compiles gifti.cpp itself into
  `fsio` (`gifti_statics.cpp`, with gifti.cpp's own compile command from the unit oracle's
  `compile_commands.json`) and calls them through two wrappers.
- **FS-214.** 75: `fprintf(stderr, "... data=%p\n", da)` passes the array, not its data.
- **FS-215.** 175-180: the COMPLEX64 case reads `*((double *)(da->data) + ...)`.
- **FS-216.** 143-201: `(dim0_index * dims_1)` and `(dim1_index * dims_0)` are int products added to
  the pointer.
- `NIFTI_TYPE_INT8` reads through `char` (signed on x86-64 Linux; unsigned on AArch64 Linux, not an
  official FreeSurfer platform): the port reads `i8`. `gifti_add_empty_darray`'s failures are out of
  memory only.

### dti.cpp (FS-217 to FS-220)

- **FS-217.** 853-858 and 936-940 open the file, then 859/942 read `bvals->rows` of a NULL matrix
  (measured: `CRASH 11`, the file left empty). `MRIwriteType` (mriio.cpp 1268-1290) calls
  `DTIwriteBVectors(mri->bvecs, ...)` whenever `mri->bvals` is set: a volume with b-values and no
  gradients crashes there.
- **FS-218.** 859 `bvals->rptr[n][1]`, 942 `rptr[n][1..3]`: `rptr[n] + c` runs into row `n + 1`; past
  `data + rows x cols` it reads MatrixAlloc_new's block (matrix.cpp 418-421: rounded up to 64 bytes,
  only `nelts` floats zeroed, 476-477) or beyond: memory.
- **FS-219.** 985 `char tmpstr[100]`, filled by 991-996 and 1003-1008 without a bound (Ubuntu's GCC
  builds with the stack protector: an overflow that reaches the canary aborts).
- **FS-220.** 1127-1131 `bvec->rptr[i][1] = vol->bvecs->rptr[f][i]` and back for `i = 1..3`.
- `DTIparsePulseSeqName` has no caller in FreeSurfer 8.2.0 (the inventory lists it in 3.1-25 as part
  of dti.cpp's reached object); `DTIbvecChangeSpace` is called by the DICOM readers (DICOMRead.cpp 578,
  6048, queue item 3.7-14) with `FSENVgetenv`'s desired space; `MatrixMultiplyD(M, bvec, bvec)` is in
  place (the port copies the input, as FreeSurfer's MatrixMultiplyD does).
- `%d` of a number beyond `int` (`sscanf`, glibc): the low 32 bits of the `long` (measured:
  `999999999999` gives -727379969), as `larmorx_core::cscan::sscanf_i32` gives.

### The probe's piece-3 commands

`npy`, `gda`, `gdv`, `bvw`, `psn`, `bcs` (validation/probes/fs-io/fsio.cpp; the port's side
`tests/fs_io/piece3.rs`). Results: below, "Measured (piece 3)".

### Measured (piece 3, 2026-11-13, the probe `validation/probes/fs-io/`, unit oracle's build)

- Seed 7, 58,000 cases (29 commands x 2,000; boxed 12 GiB, about 35 minutes): `reproduce` identical on
  51,221 of 51,221 comparable lines (1,761 with memory digits); 3,745 lines of memory contents or
  addresses compared apart (2,009 equal); 3,034 not comparable. Piece 3's 12,000 cases: 10,387
  comparable lines identical (`npy` 1,055 with 636 not comparable and 309 compared apart; `gda` 2,000;
  `gdv` 1,802 and 198 apart: FS-214's addresses; `bvw` 1,720, 69 crashes of FS-217, 211 apart; `psn`
  1,953, 47 of FS-219; `bcs` 1,857, 143 apart: FS-220 past the matrix). `fix` differs only with a notice
  (piece 3's: FS-206 202, FS-213 207, FS-218 194, FS-55 217, FS-212 70, FS-220 49, FS-210 30, FS-208 21,
  FS-215 11). The port's 58,000 lines are identical with and without AArch64's NaN rules emulated
  (NAN_TRAP_ARM=1 with NAN_TRAP_DIR set; 1,877 and 1,996 NaNs flipped in `fix` and `reproduce`).
- Seed 1, 2,800 portable cases (`tests/fs_io_official.rs`): 2,468 identical (73 with memory digits),
  332 hashed as SKIP, SHA-256 5832c485...; passing in debug and release and under the trap (150 and
  148 flips).
- What the first runs taught (fixed): (1) the shape's places past a list of fewer than 3 extents are
  set even where they all hold 1 (the first run left them 0: `(2, 4, 1)` gave depth 0, FreeSurfer 1);
  (2) a message that prints the data file's name differs between the two sides' file names: the
  `.npy` cases now read `x.npy` in the fixture on both; (3) in the first full run two piece-2 cases
  (`ctr`, `ztr`) ended by the probe's 5-second alarm (`CRASH 14`) while six agents loaded the machine;
  run alone, both gave the port's lines at once.

## Part 4: the volume format probe (3.1-27, piece 1)

**Restricted** (closed to FreeSurfer clean-room implementers: it cites FreeSurfer's source). Track A,
relay 14. The behaviour is in `specs/freesurfer-io.md` §25-33; the defect texts (behaviour only) in
`larmorx_core::defects` (FS-221 to FS-228). Ported: `utils/mri_identify.cpp` whole (lines 47-1208;
697-1195 taken early from 3.1-28 because `mri_identify` calls every test), `MRIgetVolumeName`
(mriio.cpp 472-486, from 3.1-28), `checkBrukerFiles` and `is_bruker` (Bruker.cpp 201-260, 834-849),
`ghc`, `ghi`, `ghf`, `get_signa_header_info`, `is_signa` (signa.cpp 69-198, from 3.1-30), `IsDICOM`,
`IsSiemensDICOM`, `GetObjectFromFile`, `GetElementFromFile`, `AllocElementData`, `FreeElementData`
and `DCMPrintCond` as the Manufacturer element reaches them (DICOMRead.cpp 1164-1460, 1479-1522,
5410-5549), `DCM_GetElement` and `DCM_GetElementValue` (CTN's dcm.c 949-1100, 2699-2717, as
FreeSurfer's copy has them) for that element only.

### Mechanisms of FS-221 to FS-228

- **FS-221.** Fixed buffers filled by `strcpy`/`strcat`/`sprintf` without a bound: `mri_identify`'s
  `char fname[STRLEN]` (MRIgetVolumeName's `strcpy(name_only, string)`, mri_identify.cpp 203-209,
  mriio.cpp 476), `string_to_type`'s `char ls[STRLEN]` (154), `is_analyze`'s `hfname[STRLEN]` (`strcpy`
  731 and `strcat(".hdr")` 739), `is_sdt`'s `header_fname[STR_LEN]` (980, 983-985), `is_nifti1`'s
  `fname_stem[STRLEN]` (1036), `IsDICOM`'s `static char file[1024]` (DICOMRead.cpp 5417, filled 5430: a static, so it
  overwrites the next statics), `is_bruker`'s five `char ...File[512]` (Bruker.cpp 837-841, filled by
  `checkBrukerFiles`' `strcpy`+`strcat` 214-252), `IDtypeFromStem`'s and `IDnameFromStem`'s `char
  tmpstr[2000]` (`sprintf("%s.nii")` ... `"%s_000.bfloat"`), `bhdr_precisionstring`'s and
  `bhdr_precision`'s `tmpstr[2000]`. The official build aborts on the stack protector's canary for
  `string_to_type` of 1,030 bytes (probe: `CRASH 6`). Every name the C functions then use is still the
  whole string (the copy keeps its terminator past the buffer), so both modes use it whole; the probe
  counts these lines, never compares them.
- **FS-222.** `is_mnc` (mri_identify.cpp 776-781): `for (dot--; *dot != '.' && dot > fname; dot--)`
  starts one byte before a dot at the name's start and reads it before testing `dot > fname`, then
  compares from there; the compared text's second byte is the name's dot against `m`, so the answer is
  always "no". The port starts at the name.
- **FS-223.** `is_mgh` (802-815) compares `fname`, not `ext`, with `.mgh`/`.mgz`/`.mgh.gz` (its comment
  describes the extension); `ext` is computed and unused. No caller in FreeSurfer 8.2.0.
- **FS-224.** `is_signa` (signa.cpp 189): `if ((ret = fread(h, ...)) != HLENGTH) return (0);` before
  `fclose(fp)`.
- **FS-225.** `ghi` (signa.cpp 77-91): `num = (num << 8) | *(header + 2*offset + i)` with `char` signed
  on x86-64 (the official build's `movsbl`): the second byte's sign extension ORs ones into the high
  bits. The first byte's sign extension is a 16-bit signed reading, so the correction keeps it.
- **FS-226.** `IDextensionFromName` (486-535) `strncpy`s the last 3/4/6/11 bytes into `ext` and
  compares them with `nii` ... without looking at the byte before (`IDstemFromName` compares `.nii`
  with the dot). Callers: `MRISfileNameType` (mrisurf_io.cpp 2561: a name it takes for a volume is
  read and written as a volume), mri_convert's frame splitting, mri_surf2surf, mrisutils.
- **FS-227.** `AllocElementData` (DICOMRead.cpp 1252-1305) gives US/SS 2 bytes, UL/SL/AT/FL 4, FD
  `multiplicity` x 8 (`calloc`), then `DCM_GetElementValue` `memcpy`s the element's whole length into it
  (dcm.c 1059): a longer value writes past the allocation (within glibc's minimum chunk of 24
  usable bytes the answer is the text up to the first zero; beyond, memory). The comparison is
  `strcmp(e->d.string, "SIEMENS")` on the union's pointer.
- **FS-228.** Representations `AllocElementData` has no case for (OT, UT, DD, RET, CTX, DLM) leave
  `d.ot` NULL after its message; `DCM_GetElementValue` then `memcpy`s into NULL (a value of 1 byte or
  more) or returns normally and `strcmp(NULL, ...)` faults (length 0): SIGSEGV either way (probe:
  `CRASH 11`). A string representation with an undefined length (CTN keeps the value unread, FS-91)
  allocates `length + 17` = 16 bytes (32-bit wrap) and writes `d.string[0xffffffff]`.

### Other facts

- `FreeElementData` (1408-1460) has no case for UN (which `AllocElementData` handles as text): it
  prints `FreeElementData: 21 unrecognized` without a newline and leaks the value. A Manufacturer
  stored as UN (explicit VR files) prints it on every `IsSiemensDICOM`: kept in both modes (rule C, no
  result depends on it), noted here only.
- `checkBrukerFiles` prints `INFO:    d3proc %s` for the reco file too (a copied line, 256): kept.
- `IDtypeFromStem` does not look for `.img` while `IDnameFromStem` does; `IDtypeFromStem` has no caller.
- `is_sdt` replaces the extension found anywhere in the name (`a.d/s` looks for `a.spr`): FreeSurfer's
  convention for extensions throughout the file; kept.
- `ghf`: the union's `long ii` is 8 bytes; only its low 4 are written before `thing.ii >> 24`, `&
  sign_bit` and `& dmantissa`, which use bits 0-31 only: the uninitialised high half never reaches the
  result. A zero fraction keeps the exponent (GE's `mvtsunf`): `0x40000000` is 0.0005, not 0.
- `is_signa`'s sums: `fabs(float)` is libstdc++'s `float` overload (the official build's `andps` and
  `addss`), compared with the `double` literal after `cvtss2sd`.
- `IsDICOM`'s fourth attempt (`DCM_FORMATCONVERSION | DCM_ACCEPTVRMISMATCH`) is always refused by CTN
  before the file is opened (no byte order). After a failed attempt the reader may already have closed
  the object, so the next `DCM_CloseObject` pushes "NULL object passed to routine DCM_CloseObject"
  (track C's finding, docs/findings/freesurfer-permissive.md); the stack is emptied at the end.
- `GetObjectFromFile` (DICOMRead.cpp 1207-1243) repeats the four opens with `options | DCM_ACCEPTVRMISMATCH`
  and does not empty the stack between them; `GetElementFromFile` empties it only on success, so a
  missing Manufacturer leaves the failed attempts' conditions and "Requested element (8 70) not found
  in DCM_GetElementVM" on the stack (the probe dumps it after each case).
- `errno`: most tests set it to 0 after a failed `fopen` or short `fread`; `is_cor`, `is_bruker` and
  `checkBrukerFiles` keep `stat`'s error; `IDisCurv`, `is_signa` and `IsDICOM` keep `fopen`'s, and
  `IDisCurv` and `is_signa` keep the failed read's (21 for a folder). The port's `CFile` now fails a
  folder's reads with `EISDIR` on every platform (on Windows it used to give an empty file) and keeps
  the read's error (`read_errno`).
- Two points for larmorx-io (track C's `larmorx_io::dicom`, told through the orchestrator): (1)
  `CondStack::dump` writes the stack's texts through `cfmt::Streams` (`&str`), so a message holding a
  byte that is not UTF-8 (a broken VR code, `DCM Unrecognized VR code (P\xbd)`) prints U+FFFD; the
  port prints the stack with its own byte-exact dump (`dicom_probe::dump_conditions`); (2) `open_file`
  uses one path both to open the file and in CTN's messages: the port passes the name joined to the
  program's folder, so CTN's messages show that path where FreeSurfer shows the name as given (only
  with `FS_DICOM_DEBUG` or in a dumped stack; the probe shows them relative to its fixture). A variant
  taking the name for the messages would close both.

### The probe's piece-4 commands

`sty`, `tts`, `mgvn`, `mid`, `isx`, `idf`, `dcm` (validation/probes/fs-io/fsio.cpp's `run_piece4` and
`setup`; the port's side `tests/fs_io/piece4.rs`). Each file case makes its files in the fixture's
`w` folder (removed first). Results: below, "Measured (piece 4)".

### Measured (piece 4, 2026-11-13, the probe `validation/probes/fs-io/`, unit oracle's build)

- Seed 7, 72,000 cases (36 commands x 2,000; boxed 12 GiB, about 45 minutes): `reproduce` identical on
  65,077 of 65,077 comparable lines (1,743 with memory digits); 3,770 lines of memory contents or
  addresses compared apart (2,074 equal); 3,153 not comparable. Piece 4's 14,000 cases: 13,914
  identical, 86 not compared (`dcm` 77: FS-227 and FS-228, FreeSurfer's `CRASH 11`; `sty` 8: FS-221's
  1,030-byte extension, `CRASH 6`; `mid` 1). `fix` differs only with a notice (piece 4's: FS-225 19,
  FS-226 7, FS-223 2).
- Coverage of the first 7,000 piece-4 cases (`<scratch>/A/r14/p4stats.py`): `mri_identify` returned
  every format it can give (-1, 0-12, 14-18, 20-30, 32-34; 13, 19, 31 and 35 never come out of it);
  each `isx` test said yes on cases made for it (curvature 5, Signa 7, Bruker 12, NIfTI-1 pair 6,
  ANALYZE 4, ...); `dcm`: `IsDICOM` yes and no, its kept answer, `IsSiemensDICOM` 1 and 0 with 135
  warnings, 16 sequences and 45 unhandled representations, with and without `FS_DICOM_DEBUG`.
- Seed 1, 3,600 portable cases (`tests/fs_io_official.rs`): 3,243 identical (98 with memory digits),
  357 hashed as SKIP, SHA-256 1caecb5a...; passing in debug and release and under AArch64's NaN
  emulation (NAN_TRAP_ARM=1 with NAN_TRAP_DIR; 64 flips each).
- What the first runs taught (fixed): (1) CTN's condition stack printed through larmorx-io's text
  streams turned a broken VR code's byte into U+FFFD: the port dumps it byte for byte; (2) `IDisCurv`
  and `is_signa` of a folder leave `errno` 21 from the failed read: `CFile` now keeps a failed read's
  error (and fails a folder's reads on every platform).

## Part 5: mosaics and MATLAB files (3.1-27, piece 2)

**Restricted** (closed to FreeSurfer clean-room implementers: it cites FreeSurfer's source). Track A,
relay 15. The behaviour is in `specs/freesurfer-io.md` §34-39; the defect texts (behaviour only) in
`larmorx_core::defects` (FS-229 to FS-248, FS-250, FS-251; FS-249 was not used). FS-245 marks every
result that depends on memory contents (the cause noted with its own defect as well): larmorx keeps
one notice per defect, so a "memory" detail of a defect already noted for another reason was lost
and such lines were compared (one in the seed-7 run: a compressed stream cut by the file's end, which
FreeSurfer decodes on into its uninitialised buffer). Ported: `utils/mosaic.cpp` whole, `utils/matfile.cpp` whole.

### Code generation

- `VolSS2MosSS`/`MosSS2VolSS` (official object code): the `floor()` calls on integer quotients are
  folded away; the tile column is the `idiv` remainder; the bounds `x > n - 1` are compiled as
  `n <= x` (they differ from the source only for `n` = -2^31); the order of the divisions is
  `ncmos % ncvol`, `nrmos % nrvol`, then `svol / (ncmos / ncvol)` (`MosSS2VolSS`: `cmos / ncvol`,
  `rmos / nrvol`); each `idiv` faults on 0 or on -2^31 / -1 (FS-229, `SIGFPE`: probe `CRASH 8`).
- matfile.cpp passes its `long32` fields to `%ld` zero-extended (`mov 0x4(%rbx),%edx`): -1 prints
  4294967295. `(char)real_matrix[row][col]` is `cvttsd2si` to 32 bits and the low byte (FS-244).
  `(long32)fval` is `cvttss2si` (FS-234).

### Mechanisms

- **FS-229.** `ncmos % ncvol` and the other divisions of mosaic.cpp 79, 89, 100 and 104 (`VolSS2MosSS`), 145,
  155, 166, 170 and 171 (`MosSS2VolSS`) have no zero check.
- **FS-230.** `DIFFERENT_ENDIAN(mf)` (matfile.cpp 47) is `mf->type != MATFILE_PC` for every version
  but 5, `MATFILE_PC` being 0: only type 0 (little-endian, double, full) is taken as this machine's
  order. `MatReadHeader0` (458-501) and `MatReadHeader`'s version 4 part (1023-1052) then call
  `swapBytes` (503-509: type, rows, columns, name length; not `imagf`), and `readMatFile` swaps the
  numbers. MATLAB's own rule is the thousands digit of the type (0 little-endian, 1 big-endian).
- **FS-231.** `readMatFile` 386-388: `nitems = fread(&sval, 1, sizeof(short), fp); if (nitems !=
  sizeof(char))`: a 2-byte read fails the test. With 1 byte left the read passes and `sval`'s other
  byte is the uninitialised local's.
- **FS-232.** `readMatFile` 397 and `znzreadMatFile` 723-724 read `sizeof(long)` (8) bytes per
  32-bit element; the swap is `swapLong32(lval)`, of its low 32 bits.
- **FS-233.** `char bval` and `short sval` (signed on x86-64) for every 8- and 16-bit type, `long` of
  4 file bytes never for unsigned 32-bit; the version 5 comments of 320-335 have signed and unsigned
  the wrong way round, both mapped alike.
- **FS-234.** `fval = (float)swapLong32((long32)fval)` (414, 731).
- **FS-235.** The imaginary loop (433-452) reads only `MAT_DOUBLE` and for the other types assigns
  `dval`, an uninitialised local in `readMatFile` (315; 1.0 in `znzreadMatFile`, 676, swapped again at
  every element of the other byte order).
- **FS-236.** `mf->imagf = (long)(m & ctmp[3])` (939) with `m = 1 << 4` and `ctmp` the flags word's
  bytes: the complex flag is bit 11 of the word (byte 1 in little-endian order), and `ctmp[3]` is its
  high byte; `znzMatReadHeader` (1123-1124) tests `unbuff[18]` likewise and then overwrites `imagf` (1127).
  The imaginary numbers follow the real ones directly in `readMatFile`, without the real part's
  padding and the imaginary part's tag.
- **FS-237.** After the name, `fread(&(mf->type), 1, 4)` (1005) and `fseek(fp, 4, SEEK_CUR)` (1011)
  take a small numbers element's word as the type and skip its data.
- **FS-238.** `padding = 8 - ((int)mf->namlen - (int)mf->namlen / 8 * 8)` (985).
- **FS-239.** The small form's `memmove(&namlen_temp, &mf->namlen, sizeof(short))` (993) keeps the
  word's low half, the element type (1); names are `calloc(namlen)` with no room for a zero (980,
  995, 1140, 1152) and printed with `%s` (1014, 1160).
- **FS-240.** `znzMatReadHeader` (1061-1169): `memmove(&(mf->mrows), &unbuff[32], sizeof(long))` and
  the same for `ncols`, `namlen` and `type` copy 8 bytes into 4-byte fields (`imagf`, `version`,
  `mrows` overwritten); `test_data[0] == 0 && test_data[1] == 0` (1137) is false for every name tag
  MATLAB writes (its type 1 is in byte 0), so the small branch runs, whose `DIFFERENT_ENDIAN` (1149)
  reads `mf->type`, never set by `MatlabRead2`'s uninitialised `MATFILE mf` (768) when the clobbered
  version is not 5; `padding = 48 + ((((int)mf->namlen - 1) / 8) + 1)` (1142) counts blocks, not
  bytes; `size_unbuff = 100 * size` (1109) bounds the decoding; `znzreadMatFile` reads at the fixed
  offset 56 (712-750). The line of 1158-1165 is an `ErrorPrintf(DIAG_VERBOSE, ...)`: printed always.
- **FS-241.** `MatlabRead2`'s `MATFILE mf` (768) and `MatReadHeader`'s `dt` and `tmp` (869, 871) are
  uninitialised; `fread(...) != 1 && ferror(fp)` (its version 5 reads, 911-1008) reports errors only,
  so at the end of the file they stay as they were.
- **FS-242.** `MatlabRead2` never closes `fp` (uncompressed) or `znzfp` (792; `fp` 781); `MatFileRead` never
  closes `fp` (153).
- **FS-243.** `matAlloc` (286-307), the names' `calloc` (480, 980, 995, 1040, 1140, 1152), `malloc(size)`
  (1102) and `calloc(size_unbuff)` (1110) of sizes from the file; `matFree(NULL, rows)` after a failed
  `matAlloc` (MatFileRead 200) dereferences a null pointer; under the probe's 1 GiB address space the
  official build also throws `std::bad_alloc` from `ErrorPrintf`'s formatting (probe `CRASH 6`).
- **FS-244.** `bval = (char)real_matrix[row][col]` (190).
- **FS-246.** `MatReadHeader` reads two dimensions at 160 and 164 and then the name tag at 168, which
  is the third dimension's place for a 3-D array.
- **FS-248.** `MLFC`'s `varname[1000]` and `varmtx[1000]` (matfile.h) are filled by
  `mlfc->nvars++` (570-613) without a bound.
- **FS-250.** `MatFileRead` ignores `MatReadHeader0`'s `NULL` (158).
- **FS-251.** `if ((a == (char)EOF) || ...)` (888) and `if (c == (char)EOF)` (572) compare `char`s
  with -1.

### Decisions

Rules (CLAUDE.md, D13): FS-229 B (both modes return 1 with a clear message; the crash is never
reproduced); FS-230 to FS-238 and FS-240 A (the default reads MATLAB's formats by their
definition); FS-239 A (messages: the whole name); FS-241 B (a clear error, `NULL`); FS-242
resource leak (both modes close; no answer changes, no notice); FS-243 crash or machine-dependent
(not reproduced; larmorx refuses above 256 MiB of numbers as a failed allocation, both modes);
FS-244 A (saturation, the rule of FS-02); FS-245 memory contents (both modes 0, never
compared); FS-246 B; FS-247 A; FS-248 A (all kept); FS-250 C (no
caller; kept in both modes); FS-251 C (no valid file holds 0xff there; kept in both modes).

### Who calls these

`MatlabRead` is `MatrixRead` (matrix.cpp 1064), `mri_glmfit`'s design matrices (`--X`), the
ANALYZE reader's orientation file beside an `.img` (mriio.cpp 5066); `MatlabWrite` is `MatrixWrite`
and the ANALYZE writer's `.mat` (mriio.cpp 5563, 5861); `ReadMatlabFileVariable` is `fsgdf.cpp` 340.
recon-all's volumes are `.mgz` and NIfTI, and fMRIPrep reads none of these files: no fMRIPrep impact
known. The mosaic functions serve the Siemens DICOM reader (fs.dicomread, 3.7).

### Measured

- The probe (`validation/probes/fs-io/`, piece 5): seed 9, 3,500 cases of `mvm`, `mmv`, `mck`, `mlw`,
  `mlr`, `mfr`, `mrc`: `reproduce` identical on 2,990 of 2,990 comparable lines; 308 not compared
  (FreeSurfer's crashes: `SIGFPE`, `SIGSEGV` after `matAlloc` fails, `std::bad_alloc` thrown while
  formatting an error under the probe's 1 GiB, prints passing the 5 seconds), 202 compared apart
  (memory contents); `fix` differs only with notices. Seed 1, 4,300 portable cases of the 43
  commands: 3,836 identical, 464 hashed as `SKIP` (`e8e6a116...`, `tests/fs_io_official.rs`, passing
  in debug and release and under `NAN_TRAP_ARM=1` with `NAN_TRAP_DIR`).
- Seed 7, 86,000 cases of the 43 commands: `reproduce` identical on 76,947 of 76,949 comparable lines
  (1,699 with memory digits); 4,496 not compared, 4,555 compared apart. The two others are a
  `VOL_GEOM::read` and an `FStagsIO` case of piece 2 where the official build was stopped by the
  probe's 5-second alarm (`CRASH 14`) while this relay built and tested beside the run; run again
  alone they are identical (the oracle-output cache keeps the timed-out lines). Piece 5's 14,000
  cases: 11,902 compared, all identical, 1,276 not compared, 822 compared apart; `fix` differs only
  with notices.
- SciPy's files (`matfile_scipy.py`, 400 matrices: version 4, version 5, compressed; doubles, singles,
  signed and unsigned 8- to 32-bit integers, complex): FreeSurfer reads 51 of 136 version 4 matrices
  right (the little-endian doubles, and the big-endian ones), 33 of 136 version 5 and 0 of 128
  compressed; the default reads all 400 as SciPy wrote them.
- The probe's harness: a matrix of more than 65,536 numbers is printed as an FNV-1a hash of its floats
  (`FSIO_HASH_MIN` sets the limit for the official side, to print one whole); the first build of that
  hash in `fsio.cpp` had the 64-bit offset basis with a digit dropped, found by computing the hash of
  the official numbers in Python (the port's was right).


## Part 6: reading volumes and registration files (relay 16 of track A, for track D's surfaces)

**Source-derived (FreeSurfer 8.2.0's `utils/mriio.cpp` 109, 488-1105, 10853-11245, 12195-12420;
`utils/registerio.cpp` 43-162; `utils/resample.cpp` 109-118; `packages/minc/minc_gaussian.c`,
`minc_volume_io.c`): closed to FreeSurfer's clean-room implementers.**

- `mri_read` finds the last `@` and the last `#` on the whole name with `strrchr` before it writes
  a NUL at either: so in `x.mgz@mgz#0` the format's text ends at the `#` (`mgz`) and in
  `x.mgz#0@mgz` the frames' text ends at the `@`.
- `nan_inf_check` on a volume read without voxels: `MRIFseq_vox` through `slices`, which
  `MRIallocHeader` never allocates: a crash for a float volume with a frame list (FS-255; reached
  by `MRIreadHeader`/`MRIreadInfo` of `name#n`).
- `mghRead`'s header skip in a compressed file ends with `znzread(buf, total_bytes - count, 1,
  fp)`: for a volume without voxels the member size is 0, and FreeSurfer's `znzread` divides the
  bytes read by it (SIGFPE, measured: the probe's `CRASH 8`; FS-76's mechanism, nifticlib's).
- `MRI::initSlices` advances the row pointer only for uchar, short, unsigned short, RGB, int, long,
  float and (by the byte count) float complex: a tensor (and bitmap, double complex) volume's rows
  all point at the chunk's start, so `mghRead`'s `MRIFseq_vox` writes overwrite one row.
- `mghRead`'s `buf = calloc(bytes, ...)` with a negative `int` byte count fails (`errno` ENOMEM,
  measured), and `znzread` into the null buffer of a compressed file returns -1 (zlib's
  `(int)len < 0` check, which also sets the stream's error so every later read fails: the TR, the
  tags); the replica gives `larmorx_io::znz::GzFile::gzread_too_long` for that state.
- `FS_MGZIO_USEVOXELBUFREAD`: `bufsrc = &MRIseq_vox(mri, 0, 0, 0, start_frame)` dereferences
  `slices[start_frame * depth]`: past the one-frame volume for a frame after the first, and a
  crash for a volume without slices (`slices` of 0 entries; measured `CRASH 11`) (FS-256).
- `MRITAGread` is called by `mghRead` with its defaults (`ras_xform` NULL): the
  `TAG_RAS_XFORM_EXTRA` case has no `niftiheaderext` check and calls `read_ras_xform_extra(NULL)`
  (FS-253).
- `TAG_MGH_XFORM`: `fstagsio.read_data(mri->transform_fname, len)` reads `len` bytes into the
  1,024-byte field (FS-254 past it; `transform_fname` is followed by the `General_transform`);
  `sprintf(tmpstr, "%s/transforms/talairach.xfm", fio_dirname(fname))` into 1,000 bytes (FS-254).
  The file is read with `input_transform_file`, FreeSurfer's copy (`packages/minc`), whose
  `create_linear_transform` uses `minc_volume_io.c`'s static `compute_transform_inverse` (no
  identity check; `minc_inverse.c`'s global one checks the first product against the identity and
  exits) on `minc_gaussian.c`'s `invert_4x4_matrix` (`invert_4x4_matrix_wkr_fast`; `doPrint` is
  false in the build).
- `TAG_CMDLINE` and `TAG_PEDIR`: `calloc(len + 1)` then `read_data(.., len)` and `[len] = 0`: a
  length of -1 gives an empty string after writing one byte before the allocation; below -1 or
  beyond memory a null buffer and a crash (FS-257). `TAG_FIELDSTRENGTH` reads `sizeof(float)`
  bytes whatever the tag's length (no defect ID: FreeSurfer always writes 4; a file with another
  length is then read as further tags, both modes).
- `regio_read_register`'s `char tmp[1000]` takes `fscanf("%s")` without a width (FS-258); the `.lta`
  branch reads `lta->xforms[0]` without checking `num_xforms` (FS-258) and calls `LTAread` and
  `TransformLTA2RegDat` (transform.cpp, fs.volume: the replica takes them through
  `registerio::RegisterLta`). `perror` (glibc 2.35) duplicates standard error's descriptor and
  `fdopen`s it `"w+"` while standard error is not yet oriented: on a descriptor open for writing
  only that fails with EINVAL and `errno` stays EINVAL (measured in the probe's child, whose
  standard error is a file opened `O_WRONLY`); the probe orients standard error first.
- `chklc()` in `MRIreadType`/`MRIread` exits 255 without `FREESURFER_HOME` (the licence check, a
  runtime matter larmorx's replica does not have: `larmorx-freesurfer-core::chklc` returns 1); the
  probe calls `mri_read` directly for its `mrd` command.
- Measured (2026-11-13, the probe's piece 6): seed 3, 310 cases; seed 5, 1,250; seed 11, 2,500:
  `reproduce` identical on 1,777 of 1,778 comparable lines (572 not compared: formats not ported,
  `.lta`, crashes, skips beyond 256 MiB; 150 compared apart), the one other FS-256's crash, since
  noted.

## Part 7: Bruker's readers (3.1-27, relay 17 of track A)

Restricted (FreeSurfer's source lines). `utils/Bruker.cpp` 146-849.

- **FS-259** (class a; both modes the whole strings, noted). `splitParameterValue` (261) `strcpy`s the
  name into the caller's `Parameter[256]` and the whole remainder after `=` (its newline included,
  before the loop that cuts it) into `Value[128]`; the three readers' buffers are stack arrays
  (`char line[512]; char Parameter[256]; char Value[128];`), so a name of 256 bytes or more or a
  remainder of 128 or more writes over the neighbouring locals. Measured: none (undefined); the
  probe's own buffers are 8,192 bytes, so such lines are counted, not compared.
- **FS-260** (class a, resource leak; both modes close, no notice, as FS-242). `readBrukerReco` never
  calls `fclose` on success (its last lines compute the sizes and return); `readBrukerD3proc` (338)
  and `readBrukerReco` (753) return without it on an unsupported type; `readBrukerVolume` (807) on an
  unknown one.
- **FS-401** (class a, memory never written; both modes 0, noted; the probe marks such lines
  `VARY`). `brukerRead`'s `width`, `height`, `depth`, `TR`, `TE`, `TI`, `flip_angle` and every
  `BrukerTransform bTran` field (stack, no initialiser) that `d3proc`, `reco` or `acqp` does not set:
  `MRIalloc` then gets sizes and a type from the stack, the geometry and times likewise.
- **FS-402** (class c, rule A: default the type's size; `reproduce` FreeSurfer's). `readBrukerVolume`
  (813): `fread(mri->slices[k][j], sizeof(short), mri->width, fp)` for every type. A `_32BIT_SGN_INT`
  study (`MRI_INT`) gets `2 * width` bytes at each row's start and zeros after (MRIalloc's); a byte
  volume (only through FS-401's type) overlaps the next row and its last row writes `width` bytes
  past the chunk.
- **FS-403** (class a, crash; both modes NULL, noted; counted, not compared). A short read in
  `readBrukerVolume` (814-818) closes the file and `MRIfree(&mri)` on its own copy of the pointer;
  `brukerRead` (194) then `MRIfree(&mri)` on the caller's copy: a double free (glibc aborts; the probe
  sees signal 6).
- **FS-404** (class c, rule A: default byte-swapped for `bigEndian`; `reproduce` as read).
  `readBrukerReco` does not read `$RECO_byte_order` and `readBrukerVolume`'s `swap_bytes_flag` is
  always 0 ("this was not needed"): ParaVision's big-endian studies (older SGI-era data) are read in
  little-endian order. The default reads ParaVision's parameter.

Behaviours kept (rule C, both modes):
- `readBrukerD3proc` (318-327): two `else if (!strcmp(Parameter, "$IM_SIT"))` branches; the first,
  `sscanf(Value, "%d", pz)`, makes the second (frames, `ERROR: nframes %d but one is supported.`)
  unreachable, so the depth is the later of `$IM_SIZ` and `$IM_SIT`. It looks deliberate (the first
  branch placed before the older one: a 2-D multi-slice study's slices are counted in `IM_SIT`), and
  no study at hand shows whether correcting it helps (rule D would measure it on real ParaVision
  data: none in the data panel). Kept in both modes; the spec says so.
- `$RECO_wordtype` compares 13 characters (`strncmp(..., 13)`: `_16BIT_SGN_IN`), so `_16BIT_SGN_INX`
  is taken for short; harmless.
- Messages kept as printed: `ERROR: value must follow RECO_size` for a missing `$RECO_ft_size` line,
  `ERROR: float value must follow ACQ_slice_offset` for the gradient matrix, the reco file's check
  line `INFO:    d3proc <reco>` (§30), the open failures without a newline, `OWNER` at the end of the
  file printing the stale buffer.
- `$ACQ_flip_angle`'s conversion runs even when `sscanf` read nothing (the old value converted).
- `buildVoxToRASTransform` passes the transform's doubles to `stuff_four_by_four`'s `float`
  parameters: the geometry is single precision (`MatrixMultiply` of floats).
- Object code (the unit oracle's `Bruker.cpp.o`, GCC 8.4.0 `-O3`): `readBrukerReco`'s voxel size is
  `fov * 10.0` (the third axis `10.0 * fov[2]`: the same for every input, one NaN operand at most),
  then `/ size`; the offset `(ft_size - 1) * (-vox)` then `* 0.5` (the source's `/ 2.`; equal for
  every input). larmorx computes `mul64(fov, 10)`, `div64(., size)`, `mul64(-vox, ft - 1)`,
  `div64(., 2)`: the same bits, NaNs included.

Measured (the probe's piece 7, `tests/fs_io/piece7.rs`): seed 11, 763 cases: `reproduce` identical on
648, 0 different, 85 counted (FS-259, FS-403), 30 apart (FS-401); seed 13, 3,815 cases: 3,221
identical, 0 different, 426 counted, 168 apart; `fix` differs only with FS-402 (39) or FS-404 (16)
noted.

## Part 8: FreeSurfer's 2-D images (3.1-26's line 65 and 3.1-27's image.cpp 104-3815, relay 18 of track A)

Restricted (FreeSurfer's source lines). `utils/image.cpp` (the 14 functions the programs reach, of
the file's 73: `ImageAlloc` 65, `ImageAllocBuffer` 104, `ImageFree` 136, `ImageCopy` 384,
`ImageClearArea` 526, `ImageCheckSize` 977, `ImageSetSize` 1005, `ImageCopyFrames` 1021,
`ImageRescale` 1217, `ImageScaleDown` 1241, `ImageScaleUp` 1368, `init_header` 3748, `h_copy` 3808,
`free_header` 3815), `utils/hips.cpp` 4-5 and 42-47 (the globals and the conversion stubs) and
`utils/filter.cpp` 713-1041 (`ImageConvolve1d`, `ImageReduce`, `ImageReduce1d`, which
`ImageScaleDown` calls; ported into `larmorx-freesurfer-io::image` because fs.filter's crate sits
above fs.io). Callers in the reach (the callgraph of `<scratch>/A/r8/edges.json`): `MRItoImageView`,
`MRItoImage` (mri.cpp, track C's fs.volume), `mrisp.cpp` (`MRISPalloc`, `MRISPread`, `MRISPclone`,
`MRIStoParameterization(s)`, `MRISgradientToParameterization`), `filter.cpp`'s `ImageReduce`,
`mrimorph.cpp`'s `mriWriteImageView` (the only `ImageRescale` caller: `mri_em_register`'s
diagnostic image views, `scale = target_size / rows`); `mriio.cpp`'s `mri_read` and `MRIwriteType`
free images. None of them passes `imagebufsize` (always 0), converts formats in `ImageCopy` or
`ImageCopyFrames` (`mrisp.cpp`'s `ImageCopyFrames(Ip, Itmp, 0, Ip->num_frame, 0)`: floats), or
scales a multi-frame image.

### Code generation (the official object, `oracles/freesurfer-8.2.0-unit/build/fs/utils/CMakeFiles/utils.dir/`)
- `ImageReduce1d`: `movss pixel, %xmm0; mulss k[i], %xmm0; addss %xmm0, %xmm1` (the total the
  destination: `total + pixel * k`). `ImageConvolve1d`: the same `addss` order (`mulss`'s order
  does not matter: the kernel is never NaN). No vectorised float reductions in either.
- `ImageClearArea`'s `(char)val`, `ImageScaleDown`'s and `ImageScaleUp`'s `(unsigned char)float`:
  `cvttss2si` into 32 bits, the low byte stored. `ImageScaleUp`'s `(int)((float)outCol / scale)`:
  `cvttss2si` (and `cvttps2dq` in the vectorised byte loop: the same results).
- `ImageCopyFrames`' `(float)unsigned int`: `cvtsi2ss` of the zero-extended 64-bit value (scalar)
  and `cvtdq2ps` halves (vectorised): both the correctly rounded conversion.
- `ISPOW2` (`macros.h` 118, with `exp2(f)` defined as `pow(2.0, f)` there): `log2f`, `nint`,
  `pow`; `nint(log2(1.0 / scale))` with double `log2`. The relocations of `ImageScaleDown`: `log2f`,
  `log2`, `pow`, `nint` (14 calls).

### Mechanisms
- **FS-405** (class a; both modes skip the write and read 0, noted; counted, not compared). No
  function checks a frame, an area or a pixel place against the buffer: `ImageClearArea` with a
  `frame` at or beyond `num_frame`, or extents in use beyond the stored ones;
  `ImageAllocBuffer`'s `hmemset(I->image, 0, I->sizeimage * I->num_frame)` after `calloc(npix)` of a
  given smaller `imagebufsize`; `ImageCopy`'s `h_copy` of `Isrc->numpix * Isrc->sizepix` bytes into a
  new image allocated from `Isrc->rows`/`cols` (not `orows`/`ocols`), or with a frame count of 0;
  `ImageCopyFrames`' frame places; the scales' coordinates; `ImageConvolve1d`/`ImageReduce1d` on
  images whose extents in use pass the stored ones; `h_copy`'s `int bytes` (a frame of 2 GiB or more:
  a short or negative `memmove`); `while (size--)` with a negative `size`; `ImageScaleDown`'s
  power-of-two path with 0 reductions copies `ImageCopy(inImage, outImage)` of every frame from the
  advanced pointer (frames past the end), and its `ImageCopy` frees a caller's output smaller than
  the reduction (use after free). Seed 11: of the 119 counted lines, 51 crash in FreeSurfer, 20 end
  with other bytes, 48 happen to agree.
- **FS-406** (class a, undefined conversions; `reproduce` x86-64's `cvttss2si` results, the default
  clamps, CLAUDE.md's rule for undefined float-to-integer conversions).
- **FS-407** (class c, rule A). `ImageCopyFrames` (1088-1110): the byte-to-float and byte-to-int
  branches write `IMAGEFseq_pix(outImage, 0, 0, frameno)` / `IMAGEIseq_pix(outImage, 0, 0,
  frameno)`, and the int branches `IMAGEFpix(outImage, 0, 0) + pix_per_frame * frameno` etc.,
  where the same-format branches use `dst_frame + frameno - start`. Unreached by the programs (no
  caller converts).
- **FS-408** (class c, rule A: the default reduces every frame and keeps the output's frame count;
  `reproduce` stops after the first). `ImageScaleDown` (1316-1327) reassigns `inImage` to the
  reduction (`inImage = ImageReduce(Itmp, NULL)`, one frame), and the frame loop's condition `frame <
  inImage->num_frame` then ends the loop after frame 0; `ImageCopy(inImage, outImage)` sets
  `outImage->num_frame` to the reduction's 1. The end of the function restores `inImage->image` on
  the leaked reduction (the caller's input is never advanced on that path, its `firstpix` untouched).
- **FS-409** (class a, use after free; both modes return the copy, noted; counted). `ImageRescale`
  (1226) ignores `ImageCopy`'s result; `ImageCopy` frees an `outImage` with fewer pixels or frames
  and copies into a new one; `ImageRescale` then sets the freed image's sizes and returns it.
  Unreached (its only caller passes no output).
- **FS-412** (class a, rule B: the default refuses the scale with an error; `reproduce` goes on).
  `ImageScaleUp`/`ImageScaleDown`/`ImageRescale` compute `nint((float)rows * scale)`: beyond the int
  range or NaN, `nint`'s `(int)` gives -2147483648 (FS-12), `ImageCheckSize`'s 64-bit products wrap
  (`INT_MIN * INT_MIN * frames` is 0 or -2^62 or 2^62 ...), so the check can pass and the loops run over
  -2147483648 extents (nothing done) or `ImageRescale`'s `ImageAlloc` fails. Found by the port: with
  FS-12's default clamp the same products let a scale of 1e30 loop 2^31 times per pixel (a case of seed
  13 never ended), so the default refuses such scales before any of that.
- **FS-410** (class c, rule A: the default exits with `ERROR_NO_MEMORY`). `ImageAlloc` (75):
  `ErrorExit(Gerror, ...)` after `ImageAllocBuffer` returns `ERROR_NO_MEMORY` without setting
  `Gerror`: the code is the previous error's, usually `NO_ERROR` (0), so `exit(0)`. Measured: the
  probe's `ial` of 2^53 bytes with `Gerror` 0 ends with status 0 after `error: Cannot allocate
  memory` and the message.

### Behaviours kept (rule C, both modes; no ID)
- `init_header` (3748) has no case for `PFCOMPLEX` (4) and `PFDBLCOM` (7): they take `sizepix` 1
  (`default:` with `PFBYTE`), so a complex image gets a byte per pixel. Nothing in the reach makes a
  complex image (MRISP, MRItoImage: floats and bytes), so a correction would change no result
  (rule C: measured to bring no gain); the spec says so.
- `init_header` with `alloc` (`ImageAllocHeader`, unreached) sets `firstpix` before allocating
  (NULL).
- The HIPS conversions are stubs (`error: hips is not supported`, 0): `ImageCopy` between formats
  copies nothing after the message. FreeSurfer removed HIPS deliberately; kept.
- `ImageReduce`'s `static IMAGE *Itmp` and `ImageConvolve1d`'s `static` index tables: only memory
  differs (the port makes them each call); the tables are pure functions of the extents and the
  length.
- `ImageScaleDown`'s byte-to-byte bounds check prints `in: %d, %d --> out: %d, %d!` and `exit(2)`;
  negative places are not checked (FS-405).

## Part 9: fs.labels' text colour tables and lookups (3.1-33's first piece, relay 19 of track A)

Restricted (FreeSurfer's source lines). `utils/colortab.cpp`: `CTABreadASCII` 55, `CTABreadASCII2` 70,
`CTABreadASCIIttHeader` 191, `CTABalloc` 420, `CTABunique` 495, `CTABcountRepeats` 527, `CTABrandom`
552, `CTABreadDefault` 1245, the counts and lookups 1267-1677 (`CTABhasEntry` 1314 too), `CTABprintASCII`
1690, `CTABwriteFileASCII` 1720, `TissueTypeSchema` 1779, `TissueTypeSchemaDefault` 1800,
`TissueTypeSchemaDefaultHead` 1957, `CTABmerge` 2480 (the binary tables: Part 2; `CTABfree` and
`CTABdeepCopy`: fs.mri's `ctab`). Callers in the reach: `FSENVgetenv` (every program that reads the
environment), `mri_segstats`, `mri_aparc2aseg`, `mri_ca_label`, `mris_volmask` (`CTABreadDefault`),
`mri_gtmseg`, `mri_compute_volume_fractions`, `mri_label2vol`, `cma.cpp` (`TissueTypeSchema`),
`mrisurf_defect.cpp` (`CTABalloc` + `CTABunique` + `CTABmerge` with a table sized to hold the merged
one: `MAX(nentries, vol->ct->nentries)`), `mri_gtmseg`'s `--ctab-merge` (`CTABmerge` of a user's
table: FS-418 reachable), `mris_make_face_parcellation` (`CTABcountRepeats`), track D's GIFTI reader
(`CTABgetNumberOfValidEntries`, `CTABfindDuplicateNames`, `CTABrgb2Annotation`).

### Mechanisms
- FS-413: `CTABreadASCII2`'s first pass reads lines through `fgetl` (which cuts each line at its
  first `#`), its second through `fgets` (whole lines). A name holding `#` hides its line from the
  first pass (`sscanf` assigns 2 values), so the size `max_structure + 1` does not count it; the
  second pass assigns 6 or 7 and indexes `ct->entries[structure]` without a bound check. A negative
  structure (the first pass ignores it: `structure > max_structure` is false) indexes before the
  array. Both read `ct->entries[structure]` (a heap word: a non-NULL value prints the duplicate
  message through a wild pointer, NULL stores a fresh `malloc` there). Measured: crashes (signal 11)
  or wrong alpha values (`-1215751936`) in the probe.
- FS-414: `CTABreadASCIIttHeader` (a) calls `GetNthItemFromString(line, 0)` whenever
  `CountItemsInString(line)` > 0: the latter counts items separated by `isblank` (space, tab), the
  former by the C++ stream's white space (`isspace`): a line of `\v`, `\f` or `\r` among blanks has 1
  item for the first and none for the second (`fs::error() << "asking for item 0, but 0 items in
  string"`, NULL, then `strcmp(NULL, "#ctTType")`: signal 11); (b) `GetNthItemFromString(line, 1)` on
  `#ctTType` alone (NULL into `sscanf`: signal 11); (c) `int segid` and the second pass's `structure`,
  `name[STRLEN]`, `r`, `g`, `b`, `t` are locals that `sscanf` leaves untouched when it stops (the
  return values are not checked): an earlier line's values, or the stack's contents before any; a
  structure outside `[0, segidmax]` indexes `ct->entries` out of bounds. The loops are `cp = (char
  *)1; while (cp != NULL) { cp = fgets(...); ...}`: at the end of the file `fgets` returns NULL with
  the buffer unchanged, so the last line is processed once more (no visible effect); an empty file
  (unreachable through `CTABreadASCII2`, which needs a structure line) would read `line[5000]`
  uninitialised.
- FS-415: `CTABreadASCIIttHeader` returns NULL for `nct == 0` before `fclose(fp)`.
- FS-416: `CTABreadDefault` dereferences `fsenv->FREESURFER_HOME` after `FSENVgetenv()` without a
  NULL check; `TissueTypeSchemaDefault(Head)` the same, and then `sprintf(ct->TissueTypeSchema, ...)`
  on the NULL `CTABreadASCII` gives when the table does not read.
- FS-417: `CTABrandom`, `CTABcountRepeats` read and write `ct->entries[i]->...` for every `i <
  nentries` without a NULL check; `CTABunique` writes `ct->entries[0]` (for `CTABalloc(0)`: the
  `calloc(0, 8)` block's first word, NULL in practice: signal 11).
- FS-418: `CTABmerge` loops over `merge->nentries` and indexes `ct->entries[n]` without comparing
  with `ct->nentries`.
- FS-419: `TissueTypeSchemaDefault(Head)` overwrite `ri`, `gi`, `bi` of `CTABalloc(5|6)`'s entries but
  not `rf`, `gf`, `bf`, which keep `CTABalloc`'s random draws (entry 0's are zeroed by `CTABunique`).
- FS-420: `calloc(max_structure + 1, 8)` (and `calloc(segidmax + 1, 8)`, `CTABalloc`'s `malloc` per
  entry): beyond the machine's memory `calloc` fails and the error returns (or, in `CTABalloc`, the
  error's argument `ct->nentries` dereferences the NULL `CTABfree` left: a crash); within it, a
  table. The probe's child has 1 GiB of address space.
- FS-421 (fs.io, `MRITAGread`): `MRI::MRI` sets only `transform_fname[0] = '\0'`; `TAG_MGH_XFORM`
  reads the tag's `len` bytes into the buffer with `fstagsio.read_data` without adding a NUL, so a
  text without one continues into the buffer's never-written bytes (a fresh `new MRI`: heap
  contents). Found by seed 1's light run once piece 10 changed the probe's heap history: the
  official line printed `w/none.xfm` followed by an earlier case's output text.

### Behaviours kept (rule C, both modes; no ID)
- `CTABreadDefault` reads the default table twice (once inside `FSENVgetenv`, once itself): its
  duplicate and error messages appear twice.
- `CTABunique` reports failure (`INFO: ... could not find a unique set in <nmax> tries`, -1) when the
  last try succeeded, and for `nmax` ≤ 0.
- A table of only structure 0 is `badly formed` (`max_structure <= 0`).
- `CTABalloc`'s entries' `TissueType` and `count` are never written (memory contents): no reached code
  reads them (the probe does not print them); 0 here.
- `CTABcopyName` (`strncpy`) leaves the caller's buffer without a NUL when the name has `name_len`
  bytes or more; the reached callers pass `STRLEN`-sized buffers, longer than any name.
- `CTABfindDuplicateNames` counts ordered pairs (each pair twice, three equal names six times) and
  prints a line for each, then halves the count.
- Signed overflow of `structure + idbase`, `255 - t`, `(b << 16) + ...`: GCC's code wraps (32-bit
  `add`/`sub`/`shl`); the port wraps.

### Code generation
- The float colours `(float)i / 255.0`: `cvtsi2ss`, `cvtss2sd`, `divsd` by 255.0, `cvtsd2ss` (the
  division in double, then rounded to float); `CTABcountRepeats` compares the floats with `ucomiss`
  (no NaN possible).

### Measured (piece 10, 2026-11-13, the probe `validation/probes/fs-io/`, unit oracle's build)
- Seed 11, 330 piece-10 cases: `reproduce` identical on 279, 0 different (44 SKIP, 6 VARY).
- Seed 13, 1,664 piece-10 cases: `reproduce` identical on 1,415, 0 different (230 SKIP: FS-416 76,
  FS-417 52, FS-414 crashes 32, FS-413 20, FS-420 12, FS-418 8, FS-11 3; 19 VARY: FS-414's memory
  never written). `fix` differs only where a defect is noted (FS-414's default error, FS-01).
- Seed 1's light set with piece 10 (the recorded test): 4,796 cases, 4,164 identical (55 with
  memory digits), 0 different, 632 SKIP or VARY; `d9fa9bda...`; the NaN trap (AArch64's NaN rules)
  passes in debug (3,835 flips) and release (3,546).

### Registration files, the rest (3.1-34, relay 19)
Restricted. `utils/registerio.cpp`: `regio_print_register` 161, `regio_write_register` 207,
`regio_read_mincxfm` 243, `regio_write_mincxfm` 322, `regio_read_registermat` 523 (callers in the
reach: `mri_vol2vol`, `mri_surf2surf`, `bbregister`'s helpers, `mri_coreg`, `tkregister2_cmdl` (the
`larmorx-nc` program), `talairach_avi`'s `.xfm` writers through `regio_write_mincxfm`).
- FS-422: `regio_read_mincxfm` returns 1 after the `MNI Transform File` check without `fclose(fp)`.
- Kept (rule C, no ID): `fgetl`'s return value is ignored, so the first line is compared and the
  file information copied from the buffer itself (leading white space included); at the end of the
  file the second `fgetl` leaves the first line's text, which becomes the file information;
  `regio_write_register` returns 0 whatever `regio_print_register` returned; the messages'
  `unrecoginized` and `Could open ... for writing`; `*R` set before the numbers are read, so a failed
  read hands the caller a partial matrix with status 1; the file reopened without a check (a file
  removed between the two opens crashes: not reachable).
- Measured: seed 13, 710 piece-10 registration cases (142 of each): `reproduce` and `fix` identical
  on all; seed 1's light set with them: 4,797 cases, 4,217 identical, 0 different, 580 SKIP or VARY
  (`5e19ca25...`), the NaN trap passes in debug (4,084 flips) and release (3,954).

## Part 10: fs.labels' labels, control points, annotation tables and point sets (3.1-33's second piece, relay 20 of track A)

Restricted (FreeSurfer's source lines). `utils/label.cpp`: `LabelReadFrom` 54, `LabelRead` 120,
`LabelFree` 215, `LabelWriteInto` 534, `LabelWrite` 580, `LabelAlloc` 804, `labelLoadTransform` 1121,
`LabelCopy` 1246, `LabelRemoveDuplicates` 1276, `LabelHasVertex` 2543, `LabelRealloc` 2557;
`include/label.h` 35-63 (`LABEL_VERTEX`, `LABEL`), `include/mri.h` 86-89 (`FS_COORDS_*`);
`utils/ctrpoints.cpp`: `MRIreadControlPoints` 37, `MRIwriteControlPoints` 128, `MRIfillPoints` 495;
`utils/annotation.cpp`: the statics `atable`/`num_entries` 51-52, `read_named_annotation_table` 115,
`read_annotation_table` 171, the lookups 224-316, `set_atable_from_ctable` 524, the printers 62-89;
`include/annotation.h` (`annotation_table_file`); `include/pointset.h` (the class, its inline
members), `utils/pointset.cpp` (`save` 17, `save_as_ctrlpoint` 57, `loadfsPointSet` 74,
`writeCentroidTable` 103). Not ported here: `LabelToScannerRAS` 3111, `LabelToSurfaceRAS` 3150,
`LabelToVoxel` 3198 and `LabelVoxelToSurfaceRAS` 3285 (they need `RASFromSurfaceRAS_`,
`voxelFromSurfaceRAS_`, `MRIvoxelToSurfaceRAS`: fs.volume, a crate above fs.io), the functions on
surfaces (fs.surf), `loadfsPointSet` (nlohmann/json: `larmorx_core::json`, not yet on this branch).
Callers in the reach: `mri_label2vol`, `mri_label2label`, `mri_cor2label`, `mris_ca_label`,
`mris_label2annot`, `mri_segstats` (labels); `mri_normalize`, `mri_segment` and the control-point
options (`MRIreadControlPoints`; `MRIfillPoints` from `mri_edit_wm_with_aseg`'s path option);
`mris_anatomical_stats`, `mri_aparc2aseg` (annotation tables); `mri_segcentroids` (point sets).

### Mechanisms
- FS-423: `sprintf(area->space, "%s", str + strlen("vox2ras="))` into `char space[100]`; the bytes
  past it overwrite `avg_stat`, `vertex_label_ind`, `mri_template`, `mht`, `mris` (a text of about
  120 bytes or more makes `vertex_label_ind` a wild pointer that `LabelFree` passes to `free`).
- FS-424: `calloc(0, sizeof(LV))` returns glibc's minimum chunk; the loop's `nlines == n_points`
  never holds, so every line is stored at `lv[nlines]` past the chunk (measured: `malloc(): unsorted
  double linked list corrupted`, signal 6, when the next allocation meets the damaged heap).
- FS-425: the places are `calloc`'d for the count; the loop ends at the end of the file with
  `n_points` unchanged.
- FS-426: `calloc(n_points, sizeof(LV))` (and `LabelAlloc`'s, `LabelRealloc`'s `realloc`) of a count
  the machine cannot hold: `NULL` (an exit with the messages of §77/§78) or, under Linux's
  overcommit, a label that touches every page (`LabelAlloc`'s loop of `vno = -1`).
- FS-427: `char label_name0[STRLEN]` (`sprintf`), `lname[STRLEN]`, `subjects_dir[STRLEN]`
  (`strcpy`; `LabelReadFrom`'s `strncpy(subjects_dir, cp, STRLEN - 1)` leaves no NUL for 1,023 bytes
  or more), `LabelAlloc`'s `strcpy(area->subject_name, subject_name)`.
- FS-428: `LabelWriteInto` calls `fclose(fp)` before each `return (1)`; `LabelWrite` then calls
  `fclose(fp)` on the same stream (glibc: a double free of the `FILE`).
- FS-429: `LabelCopy`'s `memmove(adst->lv, asrc->lv, asrc->n_points * sizeof(LABEL_VERTEX))` into a
  given `adst` of fewer places.
- FS-430: `sscanf(cp, "%d %s %d %d %d %*d", ..., atable[i].name, ...)` into `char name[100]` (the
  bytes past it go into the next entry's `index`, `r`, `g`, `b`, `annotation`, which its own line
  then overwrites, or past the array for the last entry); `CTABcopyName(pct, i, atable[i].name,
  100)` is a `strncpy` that leaves no NUL for 100 bytes or more (the name then runs into the next
  entry's integers); `sprintf(fname, "%s/%s", ...)` into `char fname[STRLEN]`.
- FS-431: `points.erase(points.begin() + index)` with an index outside the vector.
- `LabelVoxelToSurfaceRAS` (not ported yet) converts with `MRISsurfaceRASToVoxel` when the label
  has a surface, the opposite direction of its name: to be decided with fs.volume's part.

### Behaviours kept (rule C, both modes; no ID)
- `LabelAlloc` with a subject name exits when `SUBJECTS_DIR` is not set although it does not use
  it; `LabelCopy` into a new label passes the source's subject (always a string, perhaps empty), so
  it exits likewise.
- `LabelReadFrom` returns `NULL` without freeing the label on its error paths (memory only);
  `LabelRead` prints `errno`'s text twice when the file does not open (`perror(NULL)`, then
  `ErrorPrintf`'s own).
- `LabelRemoveDuplicates` counts a point marked by two earlier points twice in its message.
- `read_annotation_table` and `read_named_annotation_table` leave the file open; a table of no
  entries is read again (with its message) by every lookup.
- `MRIreadControlPoints`' `ErrorReturn(NULL, (ERROR_BADPARM, "cannot open control point file",
  fname))` prints no name (the format has no `%s`).
- `fsPointSet::print` prints its row number `i`, which is never incremented: 0 on every row.
- `MRIwriteControlPoints`' format `... but %d\n` gives a blank line after the message.

### Measured (piece 11, 2026-11-13, the probe `validation/probes/fs-io/`, unit oracle's build)
- Seed 13, 2,678 piece-11 cases: `reproduce` identical on 2,594, 0 different (84 SKIP: FS-429 43,
  FS-430 19, FS-431 15, FS-423 3, FS-424 3, FS-426 2). Seed 7, 8,034: identical on 7,783, 0 different
  (251 SKIP). `fix` differs only where a defect is noted (FS-01's NUL byte, FS-12's clamped `nint`
  in `MRIfillPoints`, FS-425's short labels).
- Seed 1's light set with piece 11 (the recorded test, `HEAVY_SEED1` re-measured: [2248, 3687, 4361]):
  4,797 cases, 4,291 identical (51 with memory digits), 0 different, 506 SKIP or VARY
  (`48b6b766...`; with the portable `lrd` names below: `5f2d9dfd...`), debug 1.1 s; the NaN trap (AArch64's NaN rules) passes in debug (2,857 flips)
  and release (2,683). The new case stream met a debug-build overflow in piece 8's generator (a
  wrapped buffer length plus 8): now `wrapping_add`, the value a release build always gave.
- Windows (CI, 2026-11-14): the recorded hash differed on both Windows runners, and between them,
  because `mri_read` names a file without `/` by the working directory and a `/` (on Windows
  `C:\...\fix/f`), which the test's strip (the platform's separator, pieces 4 and 6 only) left in a
  Bruker check's message: the random temporary folder reached the hash. The strip now removes the
  fixture's path in every form (`cases::strip_fix`), for every piece. The portable `lrd` cases no
  longer ask for `w/a.LABEL` beside `w/a.label` (Windows' and macOS' file systems ignore case): the
  upper-case name is `w/b.LABEL` there; seed 1's light set re-recorded (`5f2d9dfd...`, the same
  4,291 identical and 506 SKIP or VARY). The test names its first differing case from per-case
  digests (`tests/fs_io/official_digests.txt`).

## Part 11: MRIread's and MRIwrite's GIFTI branches, MRIwrite, loadfsPointSet (relay 21 of track A)

Restricted (FreeSurfer's internals). Behaviour: `specs/freesurfer-io.md` §83-86.

### Mechanisms
- `mri_read` (mriio.cpp 783-784) calls `MRISreadGiftiAsMRI(fname_copy, volume_flag)` with the copy
  that has the working directory before a name without `/`; `MRIwrite` (1309) runs `chklc()`, then
  `mri_identify(fname)` (negative: `ErrorReturn(ERROR_BADPARM, ...)`), then `MRIwriteType` (1109); the
  directory check is `stat` + `S_ISDIR` (no readability test, unlike `fio_IsDirectory`), skipped for
  `MRI_CORONAL_SLICE_DIRECTORY`; `mriWriteGifti` at 1214-1215.
- FS-432: the vector branch builds each name with `sprintf(tmp, ...)` into `char tmp[1024]`; `ext` is
  `strrchr`'s result after `.gz` was cut with a NUL and put back, so the extension keeps `.gz`; a NULL
  `ext` prints `(null)` (glibc's `%s`).
- `errno`: `stat` of a name that does not exist sets 2 before the writer; `insertCommonMetaData`'s
  `getpwuid(geteuid())` ends with `errno` 0 (glibc's `getXXbyYY_r` wrapper sets `errno` to its status,
  0 for found and not found; measured with gdb on the probe: 2 at `mriWriteGifti`'s entry, 0 at
  `gifti_valid_gifti_image`). gifticlib's `fopen` of a file that does not open leaves its error (2).
  Both are set in `gifti_vol.rs` and `gifti_common.rs` (track D's code in this crate: the surface writers'
  `insertCommonMetaData` calls in larmorx-freesurfer-surf do not set it yet: track D's note).
- loadfsPointSet (pointset.cpp 74-92): `std::ifstream is(filename); is >> j;` (nlohmann 3.2.0's stream
  adapter: a stream that did not open reads EOF; a folder opens and its first `underflow` throws
  libstdc++'s `std::__ios_failure` with `errno`'s text), `ps.vox2ras = j["vox2ras"]` (non-const
  `operator[]`, `get<std::string>`), the range-for over `j["points"]` copying each point, `point["coordinates"]`
  copied, `ps.add(coord["x"], coord["y"], coord["z"], point["legacy_stat"])`: GCC 8.4.0 evaluates the
  four arguments right to left (measured: a point with a string `x` and an array `legacy_stat` throws the
  array's message), so `legacy_stat`, `z`, `y`, `x`. FreeSurfer's copy of json.h words `type_error.305`
  "with a string argument with" (json.h 14249). The probe's `CRASH 6` is the port's status 134.

### Measured (piece 12, 2026-11-14, the probe `validation/probes/fs-io/`, unit oracle's build)
- `mgi`, `mwr`, `lps` seed 13 (900 cases) and seed 7 (1,800): `reproduce` identical on 1,589 of seed
  7's, 0 different (210 counted: the writers not ported yet, FS-521's files mixing intents, FS-255);
  `fix` differs only with notices (FS-433, FS-01, FS-522). Track D's `larmorx-freesurfer-surf` tests
  (`fs_surfio_official`, `gifti_writers`) unchanged with the errno changes.

## Part 12: the label coordinate conversions and MRIwriteFrame (relay 22 of track A)

Restricted (FreeSurfer's internals). Behaviour: `specs/freesurfer-io.md` §87-89. The port:
larmorx-freesurfer-volume's `label_coords.rs` and `io_frames.rs` (track A's modules there: they need
fs.volume's matrices and `MRIcopyFrame`; the orchestrator's layering of 2026-11-14).

### Mechanisms
- `LabelToScannerRAS` (label.cpp 3111-3145) initialises `M_surface_to_RAS = RASFromSurfaceRAS_(mri,
  NULL)` at its declaration, before `LabelCopy`, and assigns it again at 3124 after the voxel step (the
  first matrix leaks); the loop runs over `lsrc->n_points` reading and writing `ldst->lv[i]`.
  `LabelToSurfaceRAS` (3150-3193) also makes the matrix at its declaration, before the switch, so a
  label already in tkregister RAS or in voxels still pays for it (and ends the program on a singular
  tkregister vox2ras); its `default:` is `ErrorExit(ERROR_UNSUPPORTED, ...)`, so `LABEL_COORDS_NONE`
  (0) ends the program. `LabelFromScannerRAS` is a macro for `LabelToSurfaceRAS` (label.h 78).
  `LabelToVoxel` (3198-3236) calls `voxelFromSurfaceRAS_(mri)` after the scanner step and `nint` of
  each `V3_X(v2)` (float promoted to double). `LabelVoxelToSurfaceRAS` (3285-3305) reads `lsrc->lv[i]`
  and calls `MRIvoxelToSurfaceRAS` per point (each call makes `surfaceRASFromVoxel_` anew).
- FS-437: `LabelVoxelToSurfaceRAS` calls `MRISsurfaceRASToVoxel((MRIS *)lsrc->mris, mri, ...)`
  (mrisurf_mri.cpp 7199-7247) for a label with a surface: that function maps surface RAS to voxels,
  the opposite of what the caller (voxels to surface RAS) needs; `MRISsurfaceRASFromVoxel`
  (7473-7530, the same matrices and their inverse) is the intended one. Rule A: the default calls
  the latter. Both use only `mris->vg` (`MRIallocHeader(vg.width, vg.height, vg.depth, MRI_UCHAR, 1)`
  + `MRIcopyVolGeomToMRI` when `vg.valid`, else `mri`), so the port takes the surface's `VolGeom`
  (`Label::mris` is an opaque handle in larmorx-freesurfer-io); their static per-thread vectors
  change nothing visible.
- FS-438: `MRIwriteFrame` (mriio.cpp 1297-1308) ignores `MRIwrite`'s return value and returns
  `NO_ERROR`; callers that test it (mri_cal_normalize.cpp 414) cannot see a failed write. Rule A.
  A negative frame is not checked: `MRIcopyFrame` reads it through `MRIgetVoxVal` (fs.mri's notices).

### Measured (piece 13, 2026-11-14, the probe `validation/probes/fs-io/`, unit oracle's build)
- `lcv`, `mwf` seed 7 (1,000 cases): `reproduce` identical on 947, 0 different (53 counted: 30 writers
  not ported yet, 23 FS-429); seed 13 (3,000): 2,823 identical, 0 different (177 counted); `fix` differs
  only with notices (FS-437, FS-438, FS-01, FS-12, FS-522). In the fsio harness the surface is
  `MRISalloc(0, 0)` with its `vg` read from the case.

## Part 13: MGH and MGZ written (relay 23 of track A)

Restricted (FreeSurfer's internals). Behaviour: `specs/freesurfer-io.md` §90-92. The port:
larmorx-freesurfer-io's `mriio_write.rs` (`mgh_write`, `mri_tag_write`), wired into `mriio.rs`'s
`mri_write_type`.

### Mechanisms
- `mghWrite` (mriio.cpp 11247-11518) writes each number with `znzwriteInt`/`znzwriteShort`/
  `znzwriteFloat` and ignores their counts; only the `MRI_UCHAR` row (`znzwrite(&MRIseq_vox(mri, 0, y,
  z, frame), 1, width, fp) != width`) is checked. Its `default:` (`MRI_LONG`, `MRI_RGB`, `MRI_TENSOR`,
  `MRI_BITMAP`, `MRI_DOUBLE_COMPLEX`) and that row's error `ErrorReturn` without `znzclose(fp)`
  (FS-439): the `gzFile`'s input buffer (8 KiB in zlib 1.2.11's `gz_init`) still holds the 284-byte
  header, never compressed (the file `gzopen` created stays empty); a plain `FILE` keeps it in its
  buffer until `exit` flushes the streams (the probe calls `fflush(NULL)` after the write, which shows
  the same state). `znzclose(fp)`'s result is ignored (FS-440).
- `FS_MGZIO_USEVOXELBUFWRITE` (11357-11427): `voxelbuf = &MRIseq_vox(mri, 0, 0, 0, start_frame)` =
  `slices[start_frame * depth][0]`; `byteswapbufshort`/`byteswapbuffloat` (bfileio.cpp 81-117) swap
  `bytes_per_slice` bytes of the volume's own chunk in place before each `znzwrite` (FS-443: never
  swapped back). `bytes_per_voxel == 8` (`MRI_LONG`, `MRI_FLOAT_COMPLEX`) is swapped in 4-byte
  groups. `MRI::initSlices` (mri.cpp 260-305) advances the row pointer for uchar, short, ushort, RGB,
  int, long, float and (by `bytes_per_vox * vox_per_row`) float complex only: a tensor's rows all point
  at the chunk's start, so the write starts there whatever the frame. With `depth * nframes == 0`,
  `slices` is `calloc(0)` and `slices[0]` is read past it (FS-445: SIGSEGV in the probe).
- `MRI::ischunked` is an `int` without an initialiser (mri.h 826) and the constructor returns before
  setting it when `alloc` is false (mri.cpp 231): a header-only volume's flag is heap contents
  (FS-446; in the probe it was non-zero, and the voxel-buffer branch then crashed on `slices`, NULL).
- `MRITAGwrite` (12421-12534) tests `mri->frames[0].label` and `FZERO(mri->frames[0].thresh)`
  (`fabs(f) < FLT_EPSILON`, macros.h 80) without checking `nframes`: `frames` is `calloc(nframes,
  sizeof(MRI_FRAME))` (mri.cpp 211), past its end for 0 frames (FS-441). The `#if 0` block of
  `tag_data` is not compiled.
- With a chosen frame (`frame >= 0`) the header's `nframes` is still `mri->nframes` (FS-442); no
  FreeSurfer caller passes a frame (MRIwriteType, MRISurfOverlay.cpp 195: -1). A frame at or beyond
  `nframes` reads beyond the chunk through `MRISseq_vox` (FS-444).
- `exec_progress_callback` (utils.cpp 1551) does nothing without `progress_callback` (only freeview
  sets one).

### Found while comparing (the probe's other pieces)
- The tag readers' `znzreadInt` at the end of the file was noted as FS-167 (memory contents) although
  `znzTAGreadStart` (tags.cpp) and `FStagsIO::read_tagid_len` return 0 at `znzeof` and never use the
  number: 139 of 588 `mgw` cases were marked VARY for it. Without the spurious notice four reader
  differences showed (fixed): `mghRead`'s header-alone skip of a negative byte count (an unknown type's
  size -1) is `znzseek(fp, total_bytes, SEEK_CUR)`, glibc's `fseek` failing with EINVAL, which
  `mri_read` then leaves in `errno`; `FileExists("")` (utils.cpp 445: `fopen("", "r")`, ENOENT) for an
  empty `TAG_MGH_XFORM` name, where the port's `resolve(dir, "")` opened the folder.
- gifti.cpp 2950 (`readLabelTable`) `malloc`s each colour entry without setting `TissueType` and
  `count` (heap contents: in one seed-13 case the bytes of the XML text, `959723828`); the probe's
  `mgi` now leaves them out on both sides, as for `CTABalloc`'s entries (track D's reader: a notice to
  add there).
- Windows: `minc::input_transform_file` joined the program's folder to a relative name and volume_io's
  `expand_filename` (in `reproduce`, FS-79) took the folder's backslashes for escapes, twice (the
  existence check and the open both expand): a label's `talairach.xfm` was not found (seed 1's case
  1194). The folder is now given with `/`.

### Measured (piece 14 and the re-runs, 2026-11-14, the probe, the unit oracle's build)
- `mgw` seed 7 (588 cases): `reproduce` identical on 495, 0 different (69 SKIP, 24 VARY); seed 13,
  10,294 cases of `mgw`, `mwr`, `mgr`, `mrd`, `mrh`, `mri`, `mgi`: identical on 8,056, 0 different
  (1,838 SKIP, 400 VARY); seed 7, 12,000 cases of every command: 10,807 identical, 0 different; piece
  13 seed 13, 3,000: 2,930 identical, 0 different (70 SKIP: FS-429); `fix` differs only with notices.
- The recorded tests re-recorded: `fs_io_official` 9e99627e... (4,799 cases, 4,327 identical, 472
  counted), `fs_io13_official` 3dbe8afd... (1,200, 1,174 identical, 26 counted); both pass under the
  ARM NaN emulation (debug and release) and on Windows x64 (the cross-check tool on the Windows
  laptop; seed 1's set compared case by case: only the probe's relative-folder `bvw` artefact).

### NIfTI (`niiWrite`, mriio.cpp 9522-9760; same relay)
- `niiWrite` reshapes an ico7 overlay with `mri_reshape(mri0, 27307, 1, 6, nframes)` (mri2.cpp 653-735:
  `MRIallocSequence`, `MRIcopyHeader`, `MRIcopyPulseParameters`, a voxel copy whose `switch` has only
  uchar, short, ushort, float, int and long) and writes, and changes the intent of, the copy; the
  port's `reshape_ico7` (mri2.cpp is fs.volume's: written here for this one call).
- `mriToNiftiQform` (10245-10398) works in `float r11..r33, a, b, c, d, xd, yd, zd, r_det` with
  `double` literals (`1.0`, `0.5`, `0.25`) and `sqrt` (double): each statement rounds to float at the
  assignment; `qfac` starts at -100000 and stays there when `r_det == 0.0` (only a printed warning).
  `extract_i_to_r` gives the offsets; `mriToNiftiSform` (10229) copies `MRIxfmCRS2XYZ(mri, 0)`.
- `hdr.dim[2..4]` are `short`s: the checks `mri->height > shortmax` (and depth, frames) with
  `shortmax = (int)pow(2, 15)` let 32,768 through, stored as -32,768 (FS-449). `hdr.dim[1]` for 32,768
  columns and more is -1 with the count in `glmin` (FreeSurfer's own convention, its reader's).
- `MRI_LONG` maps to `DT_SIGNED_INT`, `bitpix` 32, and the data loop writes `znzwrite(buf, bitpix / 8,
  width)` from `&MRIseq_vox(mri, 0, j, k, t)`: the first `4 width` bytes of a row of `8 width` (FS-447).
- `sprintf(hdr.descrip, "FreeSurfer %s", __DATE__)`: `Mar 14 2026` in the official 8.2.0 binaries
  (`strings` of `bin/mri_convert`) and in the unit oracle's `libutils.a` alike.
- `__getMRITAGlength` (12538-12731) mirrors `MRITAGwrite`'s order with `FStagsIO::getlen_*` and the
  same `frames[0]` test (FS-441); `__writeFSniiextensionHeader` (12865-12899) assigns the `unsigned
  short` intent to `mri->intent` (an intent of 65,539 becomes 3 there, where `mghWrite` keeps 65,539).
- `znzclose(fp)`'s result is ignored (FS-448); the header, the extension flag and each row's
  `znzwrite` are checked (`ErrorReturn` after `znzclose`). The ErrorReturns for the types do not set
  `errno = 0` first.
- Measured: seed 13, 3,920 `mgw`/`mwr` cases (788 NIfTI names, 41 ico7, 43 of 32,768 rows): reproduce
  identical on 3,603, 0 different. Three differences before the FS-58 checks: header-only volumes
  written as NIfTI (and one reshaped) crash FreeSurfer at the first row (`MRIseq_vox` on `slices`,
  NULL).


## Part 14: NIfTI-1 pairs written (relay 24 of track A)

`nifti1Write` (mriio.cpp 8177-8363), reached from `MRIwriteType(..., NIFTI1_FILE)` (1203-1205; a new
`.img` name identifies as ANALYZE in `mri_identify`, 285-292 and 365: only a name whose `.hdr` already
holds the `ni1` magic, or a type given by the caller, reaches it). The header is niiWrite's (the same
`mriToNiftiQform`, `mriToNiftiSform`, the same size checks and messages: FS-449 applies unchanged),
without the extension, `vox_offset` 0, magic `ni1`; no `MRI_FLOAT_COMPLEX` case (an unknown type
here); `fopen`/`fwrite`/`fclose` on two plain streams; one `fwrite` per row.

### Mechanisms
- **FS-451** (8318-8331): `char fname_stem[STRLEN]` (1,024, `STR_LEN`) filled by `strcpy`, then
  `snprintf(hdr_fname, STRLEN, "%s.hdr", fname_stem)` and the same for `.img`, each with
  `std::cerr << __FUNCTION__ << ": Truncation of hdr_fname"` when `needed >= STRLEN`. The truncated
  names are used: a stem of 1,020 bytes gives `<stem>.hd` / `<stem>.im`, 1,022 and 1,023 give one name
  for both files (the header opened, written and closed, then the image's `fopen(..., "w")` truncates
  it). A name of 1,024 bytes or more overflows `fname_stem` in the `strcpy`: the official build (and the
  unit oracle's, the same flags) is compiled with `_FORTIFY_SOURCE` (Ubuntu's GCC 8 at -O3), so the
  call is `__strcpy_chk` and glibc ends the program: `*** buffer overflow detected ***: terminated`,
  SIGABRT. Measured with the fs-io probe (`nifti1_long_names.py`): exactly so for names of 1,024 and
  1,027 bytes (`.img`) and 1,024 (`.hdr`), the cut names and both messages for stems of 1,020 to 1,023.
  Class a (an abort) and c (wrong names); rule A: the whole names by default; `reproduce` exact.
- **FS-452** (8335, 8360): `fclose(fp)` unchecked for both files. A full disk (or any late write
  error) is found by stdio only when its buffer is flushed: the 348-byte header always waits for the
  close, so a header that never reached the disk is reported as written; the image's last buffer
  likewise. Class c; rule A as FS-448 (niiWrite's close): by default the write's message and
  `ERROR_BADFILE`.
- **`MRIwriteType`'s `stat`** (1124-1135): `stat(fname)` of a name that does not exist sets `errno` to
  ENOENT; nothing resets it, so every writer's `ErrorReturn` that keeps `errno` (the type refusals)
  prints `error: No such file or directory` first, and `errno` is 2 after a successful write of a new
  file. The port's `MRIwriteType` did not set it (found by piece 14's `how` 2: `MRIwrite`'s
  `mri_identify` had set the same value before). Not a defect.
- **The `.mat` reader's size products** (larmorx's own): `8 * rows * cols` and the
  allocation-size estimate in 64-bit integers overflowed for a header's sizes near 2^31 each (a case
  of the regenerated seed-1 set): a debug build's panic, a release build's wrapped (small) size. They
  saturate now: the refusal FreeSurfer's failed `calloc` gives (FS-243), as for every other size
  beyond the limit.

### Measured (piece 14, 2026-11-14, the probe, the unit oracle's build)
Seed 7, 294 `mgw` cases: `reproduce` identical on 261, 0 different; seed 13, 1,470 (195 NIfTI-1
pairs): 1,322 identical, 0 different (133 SKIP, 15 VARY); `fix` differs only with notices. The long
names: 9 of 9 identical with `reproduce`, `fix` differing only with FS-451. The recorded set
(`check.py --seed 1 --n 4800 --portable --light`): 4,798 cases, 4,309 identical (47 with memory
digits), 0 different, 370 SKIP and 119 VARY; `fs_io_official` re-recorded (4a4aba35...), passes in
debug and release, under the ARM NaN emulation (2,415 / 2,316 NaNs flipped) and on Windows x64 (the
cross-check tool; the unit tests of the writers too, the long names included).

## Part 15: NIfTI volumes and NIfTI-1 pairs read (relay 25 of track A)

`niiRead` (`utils/mriio.cpp` 8365-8979) and `nifti1Read` (7680-8175) with their helpers, reached by
`mri_read` (`NII_FILE`, `NIFTI1_FILE`) and `MRIreadHeader`. The official build's object code (the
unit oracle's `mriio.cpp.o`, the same flags) was read where bits depend on it: `niftiQformToMri` is a
function of its own (not inlined) whose `1.0 - (b*b + c*c + d*d)` and `1.0 / sqrt(...)` GCC computes
in `float` (`subss`, `sqrtss`, `divss`: exact for these operations, the values the `double`
expressions give), whose products `2.0*a*d` and `2*a*c` it computes as `d * (2a)` and `c * (2a)` and
whose sums it reorders (`r13` as `2ac + 2bd`; `c_r` as `y + x + z`; `c_a` as `z + (x + y)`): only a NaN's
payload depends on that order. `__niiReadSetVox2ras` and `__niiReadHeaderextension` are inlined into
`niiRead`. The scaled loops are scalar: `value * slope + intercept` (the value's register first), but
`slope * value` for `float` data (both readers). `KEEP_NII_OPEN` is 1: the file stays open after the
header, and the extender is read at byte 348 whatever `sizeof_hdr` says.

- **FS-453** (7697-7709): `nifti1Read` builds `<stem>.hdr` and `<stem>.img` with `snprintf` into
  `STRLEN` (1,024-byte) buffers and prints `nifti1Read: Truncation on line 7704` (and 7708) on
  standard error when they do not fit: the cut names are opened. Class c (wrong names); rule A: the
  whole names by default.
- **FS-454** (8806 and 8940; 7999 and 8133 in `nifti1Read`): the scaled branch's
  `if` chain is not an `else if` chain, and `DT_UINT32` appears in the `DT_SIGNED_INT || DT_UINT32`
  block and in a block of its own: unsigned 32-bit data are read twice, first as `int`s (values
  above 2^31 - 1 negative), then as `unsigned int`s from where the first pass ended. The second pass
  fails at the file's end (`error reading`, the volume freed) unless the file holds the data twice.
  Class c; rule A: by default one pass as unsigned numbers.
- **FS-455** (8744): unscaled `DT_DOUBLE` reads into a `double` row, and a swapped header's
  `bytes_per_voxel == 8` branch calls `byteswapbuffloat(dbuf, 8 * width)`, which reverses 4-byte
  groups: each double's halves are swapped separately. Class c; rule A: 8-byte swaps by default.
- **FS-456** (same lines): unscaled `DT_COMPLEX` reads into the volume's row (8 bytes a voxel), but
  the 8-byte branch swaps `dbuf` (the doubles' buffer, unused for complex data): the values stay
  big-endian. Class c; rule A: each 4-byte part swapped by default.
- **FS-457** (8499-8500, 7807-7808): unscaled `DT_UINT32` is read as an `MRI_INT` volume: values above
  2,147,483,647 become negative. Rule C: FreeSurfer's volume type (MRI has no unsigned 32-bit type;
  label and count volumes stay far below 2^31); kept in both modes, noted when such a value occurs.
- **FS-458** (8539-8545, 7845-7851): the extents are `dim[2]` and `dim[3]` whatever `dim[0]` is; NIfTI-1
  says the fields past `dim[0]` are to be ignored. Writers leave them 1 (nibabel, FSL, FreeSurfer),
  but a 0 gives FreeSurfer an empty volume and a larger value a read past the data. Class c; rule A:
  1 by default for an extent past `dim[0]` that is not 1.
- **FS-459** (12726-12756): the extension's size and code are read in the file's order, the code is
  checked against 0..14 and evenness, and only then swapped: a big-endian file's codes are never valid
  (14 reads as 234,881,024), so FreeSurfer's own extension in a big-endian file is not read, and the
  warning `no valid extension read` is printed. Class c; rule A: the code checked after the swap.
- **FS-460** (12760-12761): an extension of another code is `continue`d past without skipping its
  `esize - 8` bytes of data: the next size and code come from that data (AFNI's XML text gives an
  invalid code and the warning; zeros give code 0, valid, and the loop walks on 8 bytes at a time).
  FreeSurfer's extension after another one is not found. Class c; rule A: by default the data are
  skipped, and the walk stops where no further extension fits before the voxel offset.
- **FS-641** (8605-8606): `nifti1_extender extdr;` is not initialised, and `znzread(extdr.extension,
  1, 4, fp)`'s count is not checked: a file that ends within 4 bytes of the header leaves the bytes it
  does not give as stack contents; when the first is 1, the extension reading starts. Class a (memory
  never written); both modes take 0 (no extension), noted; the probe marks such cases VARY.
- **FS-642** (12149-12198): `niiPrintHdr` prints `data_type`, `db_name`, `descrip` and `aux_file` with
  `%s`: a field without a NUL runs on into the next fields (deterministic within the header), and past
  the header's 348 bytes into `niiRead`'s stack when no NUL follows. Class a (memory) past the header,
  f within it; both modes print through the header's end, noted; VARY in the probe.
- **FS-643** (10400-10441): `swap_nifti_1_header` does not swap `glmax` and `glmin` (nor `extents` and
  `session_error`, unused), and `glmin` is the column count when `dim[1]` is not positive: a
  big-endian header's count is read byte-reversed. Class c; rule A: swapped by default.
- **FS-644** (8161-8165 with `mri2.cpp` 653-667): a pair of the ico7 shape whose `dim[4]` is 0 gives a
  volume of 0 frames (`nifti1Read` does not change a 0, `niiRead` does); `mri_reshape` sets the
  volume's `nframes` to 1, finds `nv1 = 163842` and `nv2 = 163842 x 0`, prints its error and returns
  NULL; `MRIfree` then frees one frame of a volume that has none: SIGSEGV (observed: `CRASH 11`,
  seed 13). Class a (a crash); rule A: by default no volume after the message; `reproduce` ends the
  program with status 139.
- **The port's command lines and transform name are text** (larmorx's own limitation, not a
  FreeSurfer defect; found by piece 15's random tags): `Mri::cmdlines` and `transform_fname` are
  `String`s, filled with `from_utf8_lossy`, so a tag of bytes that are not UTF-8 reads as U+FFFD where
  FreeSurfer keeps the bytes (3 of seed 7's 8,075 cases, through FreeSurfer's NIfTI extension; MGH
  files likewise). A rewrite of such a volume would change those bytes. Relay 26 (the orchestrator's
  decision of 2026-11-14) made both fields bytes (`Vec<u8>`, `Vec<Vec<u8>>`: what the file gave, before
  the NUL), with the transform tag's `[DEBUG]`, `INFO` and error lines printed as bytes; piece 15's
  extension tags are random bytes again (seed 7, 3,361 cases of pieces 6, 12, 14 and 15's readers and
  writers: `reproduce` identical on 2,907, 0 different).
- **The probe's memory limit** (seed 7, one case): a big-endian header with `dim[1]` -1 and `glmin`
  3 reads (FS-643's `reproduce`) 50,331,648 columns; the official build's allocation fails in the
  probe's 1 GiB (`could not allocate memory for slice 7 out of 8`), the port's succeeds and its read
  fails later. Piece 15 now gives such headers `glmin` 0 (the same in both byte orders); FS-643's fix
  is checked by the unit test.
- **`mri_read`'s type for `.img`** (not a defect here): `string_to_type("img")` is `MRI_ANALYZE4D_FILE`,
  which `mri_read` gives to `analyzeRead` (not ported yet: such names are SKIP); `analyzeRead` itself
  hands NIfTI-1 pairs to `nifti1Read` (the official output shows its `INFO` line). Pairs are read
  here by `.hdr` names, stems and the explicit `NIFTI1_FILE` type.
- **Not defects:** `MRIsetVox2RASFromMatrix` keeps the voxel sizes `pixdim` gives (with its warning when
  the sform's columns differ); the extension's rollback seek's position is never used afterwards (the
  voxels are found from the start); `exec_progress_callback` has no callback.

### Measured (piece 15, 2026-11-14, the probe, the unit oracle's build)
See `specs/freesurfer-io.md` §99 and the probe's README (piece 15). The recorded set (`check.py --seed
1 --n 4800 --portable --light`): 4,799 cases, 4,341 identical (37 with memory digits), 0 different,
458 SKIP or VARY; `fs_io_official` re-recorded (83439bc7...), passes in debug and release, under the
ARM NaN emulation (2,939 / 2,845 NaNs flipped) and on Windows x64 (the cross-check tool; the readers'
unit tests too).


## Part 16: FS-49 at fs.io's readers (relay 25 of track A, continued)

FS-49's `reproduce` at the readers of fs.io that call `freadInt` (`TAGreadStart` on a C stream, the
binary colour tables on a C stream), from the official object code (`objdump -d -r` of the unit
oracle's `fio.cpp.o`, `tags.cpp.o`, `colortab.cpp.o`; GCC 8.4.0, the official flags) and glibc 2.35's
`feof`:

### Mechanisms
- **One memory for every `freadInt` and `freadDouble` of a function.** `freadInt` (fio.cpp 182)
  takes a 24-byte frame and reads into `0x4(%rsp)`: 28 bytes below its caller's stack pointer.
  `freadDouble` (169) pushes `rbx`, takes 16 bytes and reads into `(%rsp)`: 32 bytes below the
  caller's, so `freadInt`'s `int` is the `double`'s bytes 4 to 7 (relay 16's `MatrixReadFrom` slot,
  the same layout). `fread` writes the bytes it gets and nothing else, so a number the file cuts keeps
  the rest of that memory: after a `freadInt`, the file's bytes in file order (the swapped value is
  only returned); after a `freadDouble`, its value least significant byte first (`movsd %xmm0,(%rsp)`
  stores the swapped number back). Calls made by `freadInt` itself (`fread`, `swapInt`,
  `ErrorPrintf`) lie below its frame. Any other function the caller calls between two reads can write
  there (its return address and pushes cover those bytes from the third push on): larmorx treats that
  memory as unknown after any other call.
- **`TAGreadStart`** (tags.cpp 51): `freadInt` (the tag), `feof`, then for tag 30
  (`TAG_OLD_MGH_XFORM`) `freadInt` (the length): both from one frame. glibc 2.35's `feof` (single
  threaded: the `_IO_FLAGS2_NEED_LOCK` test jumps to a three-instruction tail) uses no stack; locked,
  it pushes `rbp` and `rbx` (16 and 24 bytes below the caller) and writes 36 bytes below only when
  the lock is contended: never the four bytes 28 below. A length cut after `k` bytes is therefore the
  file's `k` bytes, then the tag's last `4 - k` bytes (`00 00 00 1e`): 30 at the very end (so `len`
  29). A cut tag number sets the end-of-file flag, so `TAGreadStart` returns 0 before any length.
- **The binary colour tables** (colortab.cpp 351-830): GCC inlines `CTABreadFromBinaryV1` and
  `CTABreadFromBinaryV2` into `CTABreadFromBinary`: every `freadInt` of a read shares one memory.
  The calls between them (the object code's order): version 2: `freadInt` (version), `freadInt`
  (count), `calloc` x 2, `freadInt` (name length), `malloc`, `fread`, [`ErrorPrintf`], `strncpy`,
  `free`, `freadInt` (count to read), [`__printf_chk` with `DIAG_SHOW`], then per entry `freadInt`
  (structure), `malloc`, `freadInt` (name length), `malloc`, `fread`, [`ErrorPrintf`], `strncpy`,
  `freadInt` x 4 (red, green, blue, transparency), the next entry's `freadInt` (structure) with no
  call between. Version 1: `freadInt` (version, its count), `calloc` x 2, `freadInt` (name length),
  `malloc`, `fread`, `strncpy`, `free`, then per entry `malloc`, `freadInt` (name length), `malloc`,
  `fread`, [`ErrorPrintf`], `strncpy`, `freadInt` x 4. So the runs with nothing between are: (version,
  version 2's count), (count to read, first structure) without `DIAG_SHOW`, (red, green, blue,
  transparency, next structure) in version 2, (red, green, blue, transparency) in version 1.
- **After a call, memory contents.** Observed: after an allocation or a name, the official build's
  missing numbers were `-1721761792` in one run and `-933494784` in another (`0x99600000`,
  `0xc8600000`: part of an address, which address-space randomisation moves): memory contents, as the
  port notes them.
- **znz readers (FS-167, not changed):** `znzreadInt` pushes `rbx`, takes 16 bytes and reads into
  `0x4(%rsp)`: the same 28 bytes below its caller. The official build's znz colour table reader keeps
  the earlier number's bytes the same way (fs49_slot_cases.py's last case); larmorx still reads 0 there
  (FS-167: memory contents in both modes). A later relay can give FS-167's znz readers the same slot.

### What larmorx does
`larmorx_freesurfer_io::fio::Slot49` holds FreeSurfer's eight bytes with which of them are known;
`fread_int_in` / `fread_double_in` read through a caller's slot (`fread_int` / `fread_double` use a
fresh, unknown one: memory contents, as before). `tags::tag_read_start` keeps one slot for its two
reads; `colortab_bin`'s C-stream reader keeps one for the whole read and forgets it at each call
FreeSurfer makes between two numbers (the table's allocation, a name, an entry's allocation,
`DIAG_SHOW`'s print). By default the missing bytes stay 0 (noted, FreeSurfer's being the earlier
number's or memory contents); with `reproduce` the known bytes are FreeSurfer's and the notice says
so ("... the others are the earlier number's, as in FreeSurfer"); unknown bytes stay 0 with the
memory notice. FS-192's `reproduce` notice says "memory contents" only when a number of the read took
an unknown byte. The probe compares the lines whose notices say "as in FreeSurfer".

### Measured (2026-11-14, the probe, the unit oracle's build)
- `validation/probes/fs-io/fs49_slot_cases.py`: 16 hand cases (5 tags, 11 colour tables): `reproduce`
  identical on 13 (the 5 tags; version 1 and 2 tables cut inside a colour, a duplicate structure number
  that comes from the last colour number, the count read from the version's bytes, `DIAG_SHOW`), the
  other 3 marked memory contents (`VARY`) by the port; their official numbers are an address's bytes.
  Its observed values are in `fio::tests::fs49_slot_keeps_the_earlier_numbers_bytes`.
- Seed 7, 3,846 `ctr` and `tr` cases: `reproduce` identical on 2,697 (2,690 before), 0 different, 663
  `VARY` (693 before), 486 `SKIP` (463: tables whose next structure number now comes from the last
  colour number, beyond the table: FS-189, where FreeSurfer reads and writes outside it). Seed 13,
  5,770 cases: identical on 4,045, 0 different. `fix` differs only with notices.
- `fs_io_official` unchanged (its seed-1 set holds no such case), passes in debug and release, under
  the ARM NaN emulation and on Windows x64.

## Part 17: ANALYZE 7.5 read and written (relay 26 of track A)
`utils/mriio.cpp` 4746-5970: `GetSPMStartFrame`, `CountAnalyzeFiles`, `DumpAnalyzeHeader`,
`ReadAnalyzeHeader`, `analyzeRead`, `analyzeWrite`, `printDirCos`, `analyzeWriteFrame`,
`analyzeWriteSeries`, `analyzeWrite4D`, `swap_analyze_header`; `include/analyze.h` (`dsr`);
`packages/nifti/nifti1_io.c`'s `is_nifti_file` with `nifti_validfilename`, `nifti_findhdrname`,
`nifti_find_file_extension`, `nifti_is_gzfile`, `nifti_fileexists` (public domain; niftilib's
`g_opts.debug` is 1, so `nifti_findhdrname`'s failure prints `** no header file found for '<name>'`).
The object code read: `<scratch>/A/rl26/analyzeRead_r.dis` and `awf_r.dis` (objdump -dr of the unit
oracle's `mriio.cpp.o`, relay 25's `mriio_r.dis`).

### Mechanisms
- **Object code.** `CountAnalyzeFiles` is inlined into `analyzeRead`; its and `analyzeRead`'s name
  `sprintf`s are `__sprintf_chk` with the 1,000-byte buffers (FS-646), the writers' `strcpy` and
  `sprintf` `__strcpy_chk`/`__sprintf_chk` with `STRLEN` (1,024). `fabs` of the voxel sizes is `andps`
  (a signalling NaN stays signalling); the TR `mulss` of 1000.0f by `pixdim[4]`; the direction
  cosines `divss` (numerator in the destination); the orientation matrix's fourth column
  `cvtsi2sd(n) * 0.5` (`mulsd`) times `cvtss2sd(size)` (`mulsd`, the size the source), `cvtsd2ss`;
  the negations `xorps`. `(int)vox_offset` is `cvttss2si` 32-bit. The scale test computes `roi_scale -
  1.0f` with `subss`, `andps`, `comiss` against `FLT_EPSILON`. The writers' `pixdim[4] = tr / 1000.0`
  is `divss` by 1000.0f (GCC's exact narrowing of a `double` division of a `float` by a constant);
  `(short)rint(*MATRIX_RELT(invT, i, 4))` is `rintf` of the `float` inlined (`|x| < 2^23`: `(|x| +
  2^23) - 2^23` with the sign of `x` OR'ed back) then `cvttss2si` 32-bit, the low 16 bits stored;
  `(int)min` / `(int)max` `cvttss2si`.
- **FS-645.** `GetSPMStartFrame`'s `int startframe` is only written by `sscanf`; a value without a
  leading number leaves it unwritten (its stack slot: whatever the earlier calls left).
- **FS-646.** Names of 996 bytes or more (stem + `.img`, `.hdr`, `.mat`) overflow `fname[1000]`,
  `hdrfile[1000]`, `matfile[1000]`, `imgfile[1000]`, `fmt[1000]`: `__sprintf_chk` aborts. A series'
  format `<stem>%0<pad>d.img` is `stem + 7 + digits(pad)` bytes; the frame names are checked in
  `CountAnalyzeFiles` before `analyzeRead` builds the same or shorter ones. Writers: `strcpy(hdr_fname,
  fname)` into 1,024 bytes; `analyzeWriteSeries`' `framename`.
- **FS-647.** `ReadAnalyzeHeader`'s refusal does `free(hdr)` and then `ErrorReturn(...,
  hdr->dime.datatype)`: a read of freed memory. glibc 2.35's tcache keeps the chunk's bytes past its
  first 16 (the `next` pointer and `key`): `datatype` (byte 70) is intact, the number printed right.
- **FS-648.** The orientation `if` chain covers 0 to 5, then `if (orient == (char)-1) ... else
  INFO(... direction ...)`: for any other code `direction[64]` is never written and `T` stays NULL; the
  INFO block prints the uninitialised text, then `T->rptr[1][1]` crashes (signal 11).
- **FS-649.** The double branch stores `MRIFvox(mri, width, row, slice)` (frame 0) instead of `k`'s
  slice of frame `frame`.
- **FS-650.** `T = MatrixMultiply(T1, Q, T)`: `T1` not 4 columns wide makes `MatrixMultiply` print its
  error and return NULL (then `T->rptr` crashes); fewer than 3 rows reads `T->rptr[3]` past the row
  pointers (`calloc(rows + 1, sizeof(float*))`): heap memory used as a pointer.
- **FS-651.** `mritmp = MRIreadHeader(imgfile, NIFTI1_FILE); T = MRIxfmCRS2XYZ(mritmp, 0)` with no
  check: a failed read passes NULL.
- **FS-652.** `hdr->hk.extents = swapShort(hdr->hk.extents)` (an `int` through a `short`), and `for (i
  = 0; i < 5; i++)` over `dim[8]`.
- **FS-653.** `shortmax = (int)pow(2.0, 15.0)` (32,768) and `if (mri->width > shortmax)`: 32,768 itself
  is stored in a `short` as -32,768.
- **FS-654.** `/* --- assuming long and int are identical --- */`: `MRI_LONG` gets `DT_SIGNED_INT` and 4
  bytes a voxel, and `fwrite(mri->slices[k][j], 4, width)` writes the first `4 x width` of the row's
  `8 x width` bytes.
- **FS-655.** Every `fclose` of both writers is unchecked.
- **FS-656.** The `cvttss2si` conversions above: NaN or out of range gives `0x80000000` (`fseek`
  then fails with `EINVAL`: the voxels are read from byte 0); for the origin its low 16 bits (0).
- **FS-58 in the writers.** `MRIlimits` returns early for a volume without slices, leaving `min` and
  `max` unwritten (memory), and the first row's `fwrite(mri->slices[k][j], ...)` dereferences NULL.
- **`analyzeWrite4D`'s orientation code** is computed and then overwritten with -1 (dead code), and
  `INFO: set hdr.hist.orient to -1` is printed before `MatlabWrite`; in `analyzeWriteFrame` the INFO
  line comes after the `.mat` file.
- **`MRISeqchangeType` and `MRImultiplyConst`** (fs.volume's) are reached only by the scale factor:
  the integer types `analyzeRead` makes (uchar, short, ushort, int) all take `MRIchangeType`'s
  unscaled path; `MRISeqchangeType` replaces the frames' records with zeroed ones. larmorx copies that
  path in fs.io (`mriio_analyze::seq_to_float`, `multiply_const`); `MRIlimits`, `MRIdump` and
  `MRIvolumeDeterminant` moved down to larmorx-freesurfer-mri's `info` module (fs.volume re-exports
  them).

### What larmorx does
`larmorx_freesurfer_io::mriio_analyze`: `analyze_read`, `analyze_write`, `analyze_write_frame`,
`analyze_write_series`, `analyze_write4d`, wired into `mri_read` (types 2 and 16) and
`MRIwriteType`; `Globals::n_zero_pad_input` / `n_zero_pad_output`. Defaults per the register (FS-645
to FS-656; FS-457's text extended to ANALYZE); `reproduce` gives FreeSurfer's results, the crashes as
status 139 and the aborts as 134.

### Measured (piece 16, 2026-11-14, the probe, the unit oracle's build)
- Seed 7, 840 `ard`/`arh`/`awr` cases: `reproduce` identical on 758, 0 different; 69 `SKIP` (all
  official crashes: FS-648 24, FS-650 13, FS-651 6, FS-58 5, piece 5's `.mat` classes 4; and 11 FS-53
  writes of empty volumes whose limits are memory), 13 `VARY` (FS-645 9; `DIAG_SHOW` addresses).
- Seed 13, 7,569 cases of `ard`, `arh`, `awr`, `nrd`, `nrh`, `mrd`, `mrh`, `mgw`, `mri`: identical on
  6,692, 0 different (682 `SKIP`, 195 `VARY`). `fix` differs only with notices.
- Found on the way: niftilib prints `** no header file found for '<stem>.hdr'` (its debug level 1)
  whenever the `.hdr` is missing (first seed-7 run: 26 lines differed until it was ported).

## Part 18: FS-167 at fs.io's znz readers (relay 26 of track A)
- **Measured (objdump of the unit oracle's fio.cpp.o, `<scratch>/A/r26/fio.dis`):** relative to the
  calling function's stack pointer `C` at the call: `freadDouble`, `znzreadLong` read 8 bytes at
  `C-32`; `freadInt`, `znzreadInt`, `znzreadFloat` 4 bytes at `C-28`; `znzreadDouble` 8 bytes at
  `C-48`, `znzreadShort` 2 bytes at `C-42`. `znzreadInt` and `znzreadLong` pass the value to
  `swapInt`/`swapLong64` in a register (the memory keeps the file's order); `znzreadFloat` swaps in
  place (`byteswapbuffloat`); `znzreadDouble` and `znzreadShort` store the swapped value back.
  `znzread` (znzlib.c.o) pushes `rbx` and calls `gzread`/`fread` below the reader's frame: every
  reader's call overwrites `C-48..C-40` (so `znzreadDouble`'s and `znzreadShort`'s bytes are never an
  earlier number's but another call's), never `C-32..C-24`. `znzeof` tail-jumps to `gzeof` (a leaf)
  or `feof`. So within one function a `znzreadInt`/`znzreadLong` cut by the end of the file keeps
  the bytes the previous `znzreadInt`/`znzreadLong` left, as FS-49's C-stream readers do.
- **Callers given the slot:** `znzTAGreadStart` (tags.cpp.o: `znzeof`, `znzreadInt`, `znzeof`,
  `znzreadInt` or `znzreadLong`), `FStagsIO::read_tagid_len` (fstagsio.cpp.o: the same sequence; MGH's
  and the NIfTI extension's tags), `znzCTABreadFromBinary` (colortab.cpp.o: V1 and V2 inlined, the
  same calls between numbers as the C-stream reader). The others (mghRead's header, `VOL_GEOM`'s and
  the frames' readers, the matrices) keep FS-167's memory contents (not measured).
- **The port's notices:** one notice per defect per run; a memory-contents notice now replaces an
  earlier "as in FreeSurfer" notice of the same defect (`fio::memory`), so a line whose later number
  took memory is still counted apart (three `fsr` lines of seed 7 were compared before that).
- **Measured (the probe):** `fs49_slot_cases.py` 20 cases: 17 identical (the four new `ztr` cases:
  tag 30 cut at 0 and 2 bytes, plain and compressed, a 64-bit length cut at 6 bytes: identical; cut at
  2: memory contents, official `0x0000050000000003`: the tag's bytes in the last four, as the model
  says); seed 7, 5,048 cases of `ztr`, `ctr`, `tr`, `fsr`, `mgr`, `mrd`, `mrh`, `mri`, `nrd`:
  `reproduce` identical on 4,060, 0 different (73 lines with FS-167 compared: 56 `ztr`, 7 `fsr`, 3
  `ctr`, 7 volume reads); `fix` differs only with notices.

## Part 19: COR, bshort, bfloat and bhdr volumes read and written (relay 27 of track A)
`utils/mriio.cpp` 1362-1903 (`corRead`, `corWrite` and the COR header's flags), 2766-4013
(`bvolumeWrite`, `get_b_info`, `bvolumeRead`, `decompose_b_fname`, `write_bhdr`, `read_bhdr`),
`utils/mri_identify.cpp`'s `bhdr_stem`, `bhdr_firstslicefname`, `bhdr_precision`, `utils/mri.cpp`'s
`MRIchangeType` (11806, the unscaled path) and the `MRI` destructor (370), `packages/minc/
minc_volume_io.c`'s `delete_general_transform` (723). The object code read: `<scratch>/A/rl27/
bvolumeRead.dis` and `corRead.dis` (from relay 25's `mriio.dis` of the unit oracle's `mriio.cpp.o`).

### Mechanisms
- **Object code.** `read_bhdr` and `get_b_info` are inlined into `bvolumeRead`: the corners' axes are
  `subss` (the later corner in the destination), `divss` by `cvtsi2ss(width)`, the squares summed r, a,
  s with `addss` (the running sum the destination), `sqrtss`, then `ucomiss` against 0 with `jp` (a
  NaN size takes the division branch). `xend = width * xsize / 2.0` is `cvtsi2ss(width)`, `mulss xsize`
  and `mulss 0.5f` (GCC's exact narrowing), `xstart` its `xorps`, and `fov` `maxss` of `xend + xend`
  and `yend + yend` (the second when either is NaN, as C's `?:`). corRead's scaling is `mulsd` of
  the double by 1000.0 then `cvtsd2ss`, `mulss` of the floats by 1000.0f, and the flip angle
  `cvtss2sd`, `mulsd 2π`, `divsd 360`, `cvtsd2ss`. The port writes these with `larmorx_freesurfer_core::sse`
  (SSE's NaN on every platform).
- **FS-657.** `imnr0`, `imnr1`, `ptype`, `x`, `y` (`int`), `thick`, `psiz` (`double`) and `strtx` ...
  `endz` (`float`) are locals with no initial value; their line sets the field's flag whatever
  `sscanf` assigns.
- **FS-658.** `sscanf(line + 11, "%f", &flip_angle)` for any line starting `flip `; `line` is `char
  line[STRLEN]` reused by `fgets`, so past a short line's NUL lie an earlier line's bytes (or the stack's
  for bytes no line wrote). glibc's `sscanf` of an empty text sets `errno` to 0 (measured:
  `validation/probes/fs-io/sscanf_empty.c`;
  `larmorx_freesurfer_core::cscan`'s end rule), which the probe sees in `errno` after a short `flip
  angle` line.
- **FS-659, FS-660.** `corWrite` writes `fwrite(mri->slices[i - imnr0][j], 1, width, fp)`: a row of
  another type gives its first `width` bytes; `slices` has `depth * nframes` entries, so a longer
  `imnr0..imnr1` range writes the next frames' slices, then reads past the array (heap memory as a row
  pointer: a crash). For `MRI_TENSOR` (and the other types `MRI::initSlices` does not step) every row
  pointer is the first voxel's (FS-166).
- **FS-661.** `read_bhdr` loops `if (!fgets(...) && ferror(fp)) ErrorPrintf(...); if (feof(fp)) break;`:
  a read error never sets the end-of-file flag.
- **FS-662.** `fscanf(fp, "%d %d %d %*d", &ny, &nx, &nt)` and `fscanf(fp, "%*d %*d %*d %d",
  &swap_bytes_flag)` into uninitialised locals; only the message follows a short read.
- **FS-663.** `if (FileExists(analyse_fname)) fprintf(stderr, "warning: overwriting file %s\n",
  register_fname);` after `analyse.dat` was written.
- **FS-664.** `fname = std::string(stem) + ".hdr";` (the reader opens `"%s/%s.bhdr"`).
- **FS-665.** With `subject_name` set and `SUBJECTS_DIR` unset: `if (dealloc) MRIfree(&mri);` and the
  write goes on to `write_bhdr(mri = NULL, fp)` (`MRIxfmCRS2XYZ(NULL)`: signal 11). `MRI::subject_name`
  is set by no reader (only copied by `MRIcopyHeader`; the file's static `subject_name` is never
  assigned), so this path needs a program that sets it.
- **FS-666.** `bhdr_stem(fname)` returns NULL for a name that is not `.bhdr`; `sprintf(tmpstr,
  "%s_000.bshort", NULL)` prints glibc's `(null)`.
- **FS-667.** `stuff_four_by_four(as, x_r, y_r, z_r, c_r, y_r, y_r, y_r, c_r, z_r, z_r, z_r, c_r, 0, 0,
  0, 1)` and likewise `af`: the 3 x 3 part has two proportional rows, so `MatrixDeterminant` is 0 (or
  rounding noise for oblique volumes); `cs` also mixes the subject's extents with the written volume's
  sizes in its fourth column. Kept (rule C): the corrected path has never run in FreeSurfer, and the
  geometry file it falls back to is what every bvolume write has produced.
- **FS-668, FS-669.** `read_bhdr` breaks on `feof` before using the line `fgets` returned with the end
  of the file; `line[strlen(line) - 1]` reads `line[-1]` for an empty C string (and writes 0 there when
  that byte is `\n`).
- **FS-670.** `decompose_b_fname` cuts the folder at the last `/`: `/stem...` gives the folder `""`,
  which `get_b_info` replaces with `.`.
- **FS-671.** `bvolumeWrite` sets `vol->depth = nslices * nframes; vol->nframes = 1` for
  `MRIchangeType`, whose copy is allocated with one frame (`frames` of one `MRI_FRAME`), then sets the
  copy's `nframes` back; `MRIfree` runs `~MRI()`, whose loop `for (i < nframes) if
  (frames[i].m_ras2vox) MatrixFree(...)` reads past the one-entry array (heap contents: a crash when they
  are not 0; the probe saw both).
- **FS-672.** `MRI::transform` (a `General_transform`) has no initialiser; a failed
  `input_transform_file` sets `free_transform = 1` without it; `~MRI()` calls `delete_general_transform`
  on its uninitialised `type`: an unknown type prints `delete_general_transform` and `exit(1)` (the
  probe: corRead's later error frees the volume, EXIT 1). The same holds for `MRITAGread`'s talairach
  tag (fs.io's mghRead path) wherever FreeSurfer later frees that volume (mri_read's frame copies and
  NaN check); not noted there yet.

## Part 20: GDF and Varian SDT volumes (relay 27 of track A)
`utils/mriio.cpp` 5970-6520 (`gdfRead`, `gdfWrite`), 10566-10870 (`data_size`, `sdtRead`, `MRIreadRaw`, the
`*_local_buffer_to_image` helpers).

### Mechanisms
- **FS-673, FS-674.** `sdtRead`'s loop is `read_bhdr`'s (Part 19, FS-661, FS-668): `if (!fgets(...) &&
  ferror(fp)) ErrorPrintf(...); if (feof(fp)) break;`, its message spelled `stdRead`.
- **FS-675.** `if ((dot = strrchr(header_fname, '.'))) sprintf(dot + 1, "spr");` over the whole name.
- **FS-676.** `file_path`, `ipr[2]`, `st`, `units_string`, `size[2]`, the axes, `orientation_string`,
  `min_crop`, `max_crop` are locals without initial values, their flags set by the line whatever
  `sscanf` assigns; with the three axes and no `ORIENTATION` line `StrLower(orientation_string)` reads
  the uninitialised buffer (its orientation is then unused: no visible effect).
- **FS-677.** `strcpy(data_type_string, &line[10])`: `fgets`' NUL at the line's end (index 10 for
  `DATA_TYPE\n`, the newline replaced by a NUL at 9) usually ends it; a line of nine characters at the end
  of the file without a newline has its NUL at 9, so index 10 is an earlier line's byte or never written.
- **FS-678.** `cm` gives `units_factor = 1.0`, `m` 100.0, and the sizes are divided by it.
- **FS-679.** `(int)min_crop[k]` and `(int)max_crop[k]` of floats from the file (`cvttss2si`).
- `MRIreadRaw`'s error path leaks the volume and buffer and leaves the file open (no visible effect).

## Part 21: GE Genesis and GE Signa LX series (relay 28 of track A)
`utils/mriio.cpp` 4014-4444 (`genesisRead`), 4446-4745 (`gelxRead`). The object code read: the unit oracle's
`mriio.cpp.o` (`objdump -d -r`) and the probe's `ge_fixed.o` (the two functions compiled alone with
`mriio.cpp`'s command and FS-680's line corrected), whose instructions equal the official ones but for the
corrected load (and `endbr64`, which the unit oracle's archive lacks and the probe's toolchain adds: no other
difference; scripts and listings in the relay's scratch `rl28/`: `gen.dis`, `lx.dis`).

### Mechanisms
- **FS-680.** Both functions declare `MRI *header = nullptr;` and allocate it with
  `header = MRIallocHeader(1, 1, 1, MRI_SHORT, header->nframes);`: the object code clears the slot at
  entry (`movq $0x0,0xb8(%rsp)`) and loads `0x478(%rax)` (`nframes`) from it before the call, a read at
  address 0x478 (signal 11). Everything before it runs: `GE_ODD`/`GE_EVEN`'s lines, the name parsing,
  the `fname_format` prints (genesisRead), the file searches. The intent is one frame (the
  `header`'s `nframes` is set from the file later). Both lines are unchanged in FreeSurfer's development
  branch (the workspace's clone, commit 766ac058 of 2026-10-07: `utils/mriio.cpp` 4188 and 4540). An
  upstream report draft: `docs/upstream-reports/freesurfer-ge-genesis-null-header.md`.
- **FS-681.** `fname_format2[STRLEN]` is written only on the `.MR` branch; the `I.` branch tests
  `strlen(fname_format2) != 0` on the uninitialised stack array (at `0x4c0(%rsp)`) and, when it is not
  empty, prepends the folder and prints it. Every probe run found a zero byte there.
- **FS-682.** The folder (`fname_dir`) and stem (`fname_base`) are copied into `fname_format` and used as
  `sprintf`'s format (`__sprintf_chk` with the buffer's size: `%n` in writable memory aborts, an overlong
  result aborts, `%s` reads an argument register).
- **FS-683.** `header->depth = im_high - im_low + 1` (the file count) is set before `nframes` is read;
  the voxel loop's `frame = (i - im_low) % mri->nframes` and `if (frame != nframes - 1) slice--` place
  file `k` at slice `k / nframes` only.
- **FS-684.** gelxRead's `ErrorReturn` texts are genesisRead's, copied.
- **FS-685.** `header->nframes = freadShort(fp)` on a header allocated with `nframes` frames (1 once
  FS-680 is corrected): `MRIfree(&header)` runs `~MRI()`, whose `for (i < nframes) if
  (frames[i].m_ras2vox) MatrixFree(...)` reads past the one-entry `frames` array (heap contents: the
  probe's patched readers crashed with signal 11 or `free(): invalid pointer`, signal 6, or went on).
  The same mechanism as FS-671 (Part 19).
- The `.MR` stem's digit loop `for (c--; isdigit(*c) && c >= fname_base; c--)` reads one byte before
  `fname_base` (the last byte of `fname_dir` in the frame) when every byte before `.MR` is a digit; the
  loop ends either way at the same place: no visible effect.
- The arithmetic (both functions): `sqrtss` with a `sqrtf` call only for a negative argument (never:
  sums of squares); `n_a *= -1` compiled as a sign flip (`xorps`); the centre `(tl + br) / 2.0 + n *
  zsize * (depth - 1.0) / 2.0` as `addsd` with the second term in the destination (its NaN wins); `/ 2.0`
  as `* 0.5`; `xend - xstart` as `xend + xend`; the field of view's `?:` chain as `comiss` then `maxss`.
  gelxRead's `ylength` sums `y_s^2 + (y_r^2 + y_a^2)` (genesisRead's left to right).
- `orderFloatBytes` is `swapFloat` (a call: the value's bits are moved, a signalling NaN survives);
  the header fields `thick`, `xsize`, `ysize` are read in place (`fread(&(header->thick), ...)`), so a
  cut read keeps the field's earlier bytes (MRIallocHeader's 1.0).
- gelxRead's header `fopen` failure returns without freeing `header` (a leak, no visible effect).
- **For the upstream report** (`docs/upstream-reports/freesurfer-ge-genesis-null-header.md`, behaviour
  only until filed): the cause is FS-680's line in both functions; the fix `header = MRIallocHeader(1, 1, 1,
  MRI_SHORT, 1);` (the frame count is read from the file later). With it, multi-echo Genesis series meet
  FS-685 (allocate the header after the echo count is known, or the volume from the count without raising
  the header's) and FS-683 (depth the file count, only `files / echoes` slices filled).

## Part 22: GE Signa and GE XIMG series (relay 28 of track A)
`utils/signa.cpp` 200-322 (`signaRead`, `orderShortBuffer`), `utils/mriio.cpp` 7275-7620 (`ximgRead`). Object code:
the unit oracle's `signa.cpp.o` and `mriio.cpp.o` (`rl28/sr.dis`, `rl28/ximg.dis`).

### Mechanisms
- **FS-686.** `signaRead` allocates `(imnr1 - imnr0) / 2 + 1` slices for any echo count (and `MRIalloc`, one
  frame, under `GE_ODD`/`GE_EVEN` whatever the echoes), then `frame = (i - imnr0) % num_echoes`,
  `fread(&MRISseq_vox(mri, 0, 0, slice, frame), ...)` (`slices[slice + frame * depth]`), `if (frame == 0)
  slice--`: for two echoes every pair goes to one slice; for three, file 2 (frame 2) already goes to slice
  1, and the entries pass `depth * nframes` (a pointer read past the `calloc`'d table, a write through
  it). With `GE_ODD` the step of 2 makes every frame 0 for two echoes (all files into slice 0) and frames
  2 of a one-frame table for three.
- **FS-687.** `fread`'s count is not checked; `orderShortBuffer` swaps all `x * y` shorts afterwards.
- **FS-684.** signaRead's `ErrorReturn` texts say `is_signa` and `read_signa` (older names).
- signaRead's `sprintf(fname, "%s/I.%03d", path, i)` writes the slice names into the caller's buffer
  (`mri_read`'s `fname_copy`, unused afterwards: no visible effect; a path of about 1,016 bytes or more
  overflows it: FS-249). The volume is allocated with voxels also when only the header is asked for, and
  leaked on the slice errors (no visible effect). `if (!mri)` never holds (`MRIalloc` ends the program).
- The products `1000 * header.strtx` are `float` (`mulss`, the field in the destination except for the
  thickness: one NaN operand either way).
- ximgRead: `MRIallocHeader(1, 1, 1, MRI_SHORT, 1)` (no FS-680); the file's two offsets are read, printed,
  replaced; TI and TE at +198 and +202 next to TR at +200 overlap TR's bytes (unknown whether XIMG files
  hold them there; no XIMG file was at hand: kept, no defect declared). Its arithmetic is genesisRead's
  (same operand order).

## Part 23: Old Siemens `.ima` series (relay 29 of track A)
`utils/mriio.cpp` 1904-2379 (`siemensRead`), `utils/imautils.cpp` (the IMA header reader `imaLoadFileInfo`
and its helpers `imaLoadVal`, `imaLoadValFromKey`, the dictionary, `imaParseName`,
`imaCountFilesInSeries`). Object code read: the unit oracle's `imautils.cpp.o` (`rl29/ilfi.dis`).

### Mechanisms
- **FS-688.** `imaLoadValFromKey(fp, key, pval)` calls `imaLoadVal`, which `fseek`s to the dictionary
  offset and `fread`s the field; on a short read it returns `NULL`, and `imaLoadValFromKey` then does
  `free(pval)` and returns `NULL`. Most of `imaLoadFileInfo`'s calls pass the address of a stack variable
  (`&Year`, `&dtmp`, `&stmp`, ...), so the failing load frees a stack address and glibc aborts
  (`free(): invalid pointer` / `munmap_chunk(): invalid pointer`, signal 6). The first stack-targeted
  load is the birthdate year at offset 808 (eight bytes), and the last is `G28_Pre_Columns` at 4,996 (two
  bytes), so any header shorter than 4,998 bytes aborts at the first field it cannot hold (the message
  names that field's offset). `PatientName` (768) and `PulseSequence` (3,009) pass `NULL`, so their failed
  loads only free the heap buffer and print `ERROR: imaLoadVal: could not read ... from offset ...`.
  larmorx does not crash: `imaLoadFileInfo` here reads `BaseRawMatrixSize` (2,864) and `Columns` (4,996)
  for the mosaic decision, notes FS-688 when either runs past the end, and reads 0. The crash is not
  reproduced (class a).
- **FS-689.** `siemensRead` reads the pixel sizes with `fread(&d, 8, 1, fp)` at 5,000 and 5,008 (`d` an
  uninitialised stack `double`); a header of 4,998 to 5,016 bytes makes `imaLoadFileInfo` finish but these
  reads fail, and `ErrorPrintf("siemensRead(): could not read file")` leaves `d` as the stack held it.
  larmorx reads 0 and notes FS-689.
- **FS-690** (not reached). `imaLoadFileInfo` sets `ifi->Vc[0] = -Sag; ifi->Vc[1] = Cor; ifi->Vc[1] =
  -Tra;` (and the same for `Vr`, `Vs`): the Coronal value is overwritten by the Transverse and the third
  element is never written (a copy-and-paste slip from `ImgCenter`). `siemensRead` reads the cosines from
  the file itself (3,792, 3,832, 3,856), so no program reads `ifi->Vc/Vr/Vs`. Kept, documented.
- **FS-691.** `siemensRead` reads the field-of-view height at 3,744 into `d`, order-swaps it, then
  `fseek(3752); fread(&d2); d2 = orderDoubleBytes(d)` — it byte-swaps `d` again (not the newly-read `d2`),
  so the width is ignored and `d2` is the double-byte-swap of the height, which only exceeds `d` for
  bytes that form a larger double. `mri->fov = (d > d2 ? d : d2)`.
- **FS-692.** `mri_raw = MRIalloc(rows, cols, n_files, MRI_SHORT)` gives the raw volume `width = rows`,
  `height = cols`; the read loop `for (i = 0; i < rows; i++) fread(&MRISvox(mri_raw, 0, i, z), 2, cols,
  fp)` writes `cols` shorts at `voxel(0, i, z)` for `i` up to `rows - 1`. When `rows > cols` the offset
  `i * width = i * rows` passes the slice (`width * height = rows * cols`), so the last rows of the last
  file are written past the `calloc`'d voxels (memory corruption; a segfault for the full files the probe
  generates). When `rows < cols` the reads spill into the next row but stay inside the volume, so larmorx
  reproduces that scrambled layout; when `rows > cols` larmorx guards the write and notes FS-692 (the
  probe skips it). The de-mosaic reads `MRISvox(mri_raw, width*bc + i, height*br + j, file)` with
  `width = base`, so a non-square mosaic also reads from the mangled raw layout.
- The counting loops (`while (FileExists(fname_use))` and `siemensRead`'s own `sprintf` loops) leave
  `errno` at ENOENT (2) after the last `fopen` that fails; `fopen` success and `fread` do not clear it, so
  the final `errno` the probe prints is 2 (the per-row `could not read file` on a short voxel read prints
  `error: No such file or directory` before the message).
- The error messages carry FreeSurfer's spurious NUL byte before the newline (FS-01, the whole module):
  `reproduce` keeps it, the default removes it.

### Measurements
- The fs-io probe's piece 21 (`imd`, `imh`, piece 6's `mrd`/`mrh`, type -1 or 6): seeds 7, 13, 21, 99,
  150 cases each, `reproduce` identical on every comparable case, 0 different; across 666 cases (seed 5)
  FS-688 fired 49 times, FS-692 4, FS-689 2, and (over 50 seed-13 cases) FS-691 25 times (the D13
  field-of-view correction, which only `fix` applies, so `reproduce` still matches the oracle). The
  unit tests in `mriio_siemens.rs` check the geometry and voxels of a structural
  series, the name-parse and bad-extension refusals, and the short-header note.

## Part 24: AFNI datasets, curvature and annotation volumes, the NRRD writer, mri_read's frees (relay 30 of track A)
`utils/afni.cpp` (`AFinit`, `AFclean`, `printAFNIHeader`, `get_afni_int`, `get_afni_float`,
`get_afni_string`, `readAFNIHeader`, `findMinMaxByte/Short/Float`, `afniRead`, `afniWrite`),
`utils/mriio.cpp` 7631-7673 (`MRISreadCurvAsMRI`), 9790-9978 (`mriNrrdRead`, not ported: NrrdIO's
`nrrdLoad` is permissive third-party code, track C's), 9984 (`mriNrrdWrite`), 820-925 (`mri_read`'s
frame selection), `utils/annotation.cpp` 1248-1310 (`ReadAnnotAsMRISeg`).

### Mechanisms
- **The structure.** `AF` (`include/AFNI.h`) on `afniRead`'s stack: `dataset_rank[2]` at 0,
  `dataset_dimensions[3]` 8, `typestring[16]` 20, `scene_data[3]` 36, `orient_specific[3]` 48,
  `origin[3]` 60, `delta[3]` 72, `idcode_string` 88, `numchars` 96, `byteorder_string[10]` 100,
  `brick_stats` 112, `numstats` 120, `brick_types` 128, `numtypes` 136, `brick_float_facs` 144,
  `numfacs` 152 (160 bytes). `AFinit` sets each field (`typestring` only its first byte, `byteorder_string`
  never); `numchars` is never set, so `AFclean` never frees `idcode_string`.
- **FS-702.** `strcpy(pAF->typestring, s)` and `strcpy(pAF->byteorder_string, s)`: the official build
  (Ubuntu's gcc-8 at `-O3`, `_FORTIFY_SOURCE=2` by default) makes them `__strcpy_chk` with the member's
  size (16 and 10), so a longer string aborts with `*** buffer overflow detected ***: terminated`
  (signal 6). Observed in the probe's first run (every `TYPESTRING` of 16 or more characters).
- **FS-693, FS-694.** `readAFNIHeader`'s loop is `if (!fgets(line, STRLEN, fp) && ferror(fp))
  ErrorPrintf(...); if (feof(fp)) break;` (as `read_bhdr`, Part 19): a read error (a folder) never sets
  the end of the file and the stale `line` is processed again for ever; a last line without a newline
  sets it and is dropped. `get_afni_int`/`get_afni_float` test `feof` right after `fgets`, before the
  line's numbers, so a numbers line that ends the file is an error.
- **FS-695.** `char type[STRLEN], name[STRLEN]` have no initial value; a `count` line before any `type=`
  or `name=` line compares (`strncmp`) and prints stack contents.
- **FS-696.** `if (strncmp(line2, "count=", 5) == 0) count = atoi(&line2[6]);`: only five characters are
  compared, and the number is read from the seventh; `line2` keeps an earlier line's bytes past the
  current NUL, so a line `count` (five characters, its NUL at 5) reads `line2[6]` onwards: an earlier,
  longer line's characters, or memory never written.
- **FS-697, FS-698, FS-710.** The parse loop `for (c = line; *c != '\0';) { skip spaces; if (*c) {
  buf[i] = strtol(c, &e, 10); c = e; i++; } }` has no test of `i < count` inside the line and no test of
  a failed conversion: a token `strtol`/`strtod` cannot read leaves `c` where it was, so `i` grows and
  `buf[i]` is written further and further past `malloc(count * 4)` until the write faults (FS-697;
  `1.5` among integers stops at `.`, `.5` is then unreadable). Extra numbers on the counted lines are
  written past the count: inside `malloc`'s usable size (a chunk of `max(32, (n + 8 + 15) & ~15)` bytes,
  8 of them the size field) they stay readable, and `DATASET_RANK`/`SCENE_DATA`, which read `ip[1]`,
  `ip[2]` without checking `count`, read them (FS-698, deterministic); beyond it they overwrite the
  next chunk (FS-710).
- **FS-699, FS-714, FS-715.** `malloc(count * sizeof(int))` with a negative `count` (converted to
  `size_t`) fails: `get_afni_*` return `NULL` without a message and `errno` stays ENOMEM (12), and
  `readAFNIHeader` returns 0 (`afniRead` returns `NULL` silently). `get_afni_string`'s `malloc(count +
  1)`: count -1 gives `malloc(0)`, a chunk of 24 bytes never written whose contents become the string
  (FS-714; `buf[-1] = '\0'` writes the top byte of the chunk's size field, already 0); count -2 and below
  (and 2,147,483,647, whose `count + 1` wraps) fail, and after the opening `'` the first byte is written
  through `NULL` (signal 11). `IDCODE_STRING` then does `malloc(count)` and `strcpy` into it: count -1
  crashes there. Counts beyond about 2^28 bytes are allocated or not as the machine decides (FS-715).
- **FS-700.** `DATASET_RANK` (`ip[0]`, `ip[1]`), `SCENE_DATA` (`ip[0..2]`), `TYPESTRING`
  (`strcpy(..., s)`), `IDCODE_STRING` (`strcpy(idcode_string, s)`), `BRICK_STATS` and
  `BRICK_FLOAT_FACS` (`f[i]` for `i < count`), `BRICK_TYPES` (`ip[i]`) do not check the attribute's
  type: the other two pointers are `NULL`, so another type crashes (for the three arrays only with a
  count above 0).
- **FS-701.** The same reads past `count`: `DATASET_RANK`'s `ip[1]` with count 1, `SCENE_DATA`'s
  `ip[1..2]`, `printAFNIHeader`'s `brick_stats[i + 1]` for an odd count, `afniRead`'s
  `brick_stats[2 * frame]`, `brick_stats[2 * frame + 1]` and `brick_float_facs[frame]` for frames past
  them, `brick_types[0]` of an empty list: memory contents (malloc's chunk never written, or an earlier
  chunk's data).
- **FS-703, FS-716.** `idcode_string = malloc(count); strcpy(idcode_string, s)` where `s` holds `count`
  bytes and a NUL: without the closing `~` the string has `count` characters and its NUL lands at
  `[count]`: inside the chunk unless `count` is the usable size (24, 40, 56, ...: FS-716, the next chunk's
  size field). `__strcpy_chk` cannot know a heap object's size, so there is no abort here.
- **FS-704, FS-711.** `printAFNIHeader`'s `char types[][8] = {"byte", "short", "float", "complex"}` and
  `types[pAF->brick_types[i]]`: AFNI's codes are 0 byte, 1 short, 2 int, 3 float, 4 double, 5 complex,
  6 rgb, 7 rgba (the reader's own message says so); codes 4 and above (and negative ones) index past the
  32-byte local array (FS-711).
- **FS-705.** `afniRead` reads `af.brick_float_facs[frame]` for every row and `af.brick_stats[0 + 2 *
  frame]` after each frame without testing the pointers, which `AFinit` set to 0.
- **FS-706, FS-712.** The type is decided once: `if (af.numfacs != 0 && af.brick_float_facs[0] != 0.)
  header->type = MRI_FLOAT` else by the voxel size; the loop then stores by the voxel size and each
  frame's `scaling` (`MRIseq_vox`/`MRISseq_vox` when `scaling == 1.`, `MRIFseq_vox` otherwise) on the
  row pointer whatever the volume's type. A byte or short volume whose later frame is scaled gets 4-byte
  floats at 4 i from each row's start (its row is 1 or 2 bytes a voxel): later rows overwrite earlier
  spill, and the last rows of the last frame pass the chunk (FS-712); a float volume whose later frame
  has factor 0 or 1 gets 1- or 2-byte stores at i or 2 i, the rest of each float left 0.
- **FS-707.** `nvoxels = width * height * depth * nframes` (32-bit `int`, then `long`) and `if
  (brik_file_length % nvoxels)`: 0 voxels is an integer division by zero (SIGFPE).
- **FS-708, FS-713.** `ErrorReturn(..., "afniRead(): error opening file %s", header_fname)` for the
  BRIK; the length and voxel messages pass `long` values for `%d` (the low 32 bits on x86-64), and
  `"... %d != %d/%d", bytes_per_voxel, brik_file_length / nvoxels` passes two arguments for three
  conversions: the third is the next argument register's leftover (FS-713).
- **FS-709.** `fseek(fp, 0, SEEK_END); ftell(fp)` on a folder opened for reading gives the file
  system's answer (tmpfs refuses the seek, ext4's directory seek gives its hash end).
- **FS-717.** `afniRead`'s header-only path returns `MRIcopy(header, NULL)`, and `MRIcopy` of a volume
  without voxels does `MRIallocHeader(..., 1)` then `nframes = src->nframes`: a frame table of one entry.
  `mri_read`'s frame selection (`name#n`) frees it (`MRIfree` after `MRIcopy`, or on its errors), and
  `~MRI()`'s `for (i < nframes) if (frames[i].m_ras2vox) MatrixFree(...)` reads past the table (heap
  contents: the probe saw signal 6 and signal 11 for the same case).
- **FS-672 at mghRead.** The same frees reach a volume whose `TAG_MGH_XFORM` transform failed to load
  (`free_transform = 1`, the transform never written): noted at every free of `mri_read` now.
- `afniWrite` begins with `errno = 0; ErrorReturn(ERROR_UNSUPPORTED, (ERROR_UNSUPPORTED, "AFNI BRIK write
  unsupported"));` (the rest of the function is unreachable). `mriNrrdWrite` is the same without
  clearing `errno`.
- `MRISreadCurvAsMRI` opens the file after `IDisCurv` without testing `fopen`; its three `freadInt` calls
  share their memory (FS-49), the values are read with `freadFloat` (FS-167). `ReadAnnotAsMRISeg`'s
  `freadInt` calls share theirs except across `MRIalloc` and `MRIsetVoxVal` (unknown there); `vno < 0` is
  passed to `MRIsetVoxVal` (FS-53).

### Measurements
- The fs-io probe's piece 22 (`afd`, `afh`, `cud`, `cuh`, `and`, `anh`, `kwr`): seed 7, 1,099 cases;
  seeds 13, 21, 99, 2,200 each: `reproduce` identical on every comparable case, 0 different (seed 13:
  1,932 identical, 101 skipped, 167 compared apart; seed 99: 1,932, 112, 156); `fix` differs only with
  notices. Seed 1's 4,798 portable cases (the recorded test): 4,340 identical, 458 skipped or compared
  apart, 0 different.

## Part 25: image files and ITK warps (relay 31 of track A)

Sources: `utils/imageio.cpp` (`ImageRead`, `ImageFRead`, `ImageUnpackFileName`, `ImageWrite`,
`ImageFWrite`, `RGBReadImage`, `RGBwrite`, `JPEGReadImage`, `JPEGWriteImage`, the netpbm stubs under
`#ifndef HAVE_NETPBM`), `utils/image.cpp` (`ImageFromMatrix`, `ImageInvert`, `ImageSplit`,
`ImageCombine`, `ImageValid`), `utils/hips.cpp` (`HIPS_DEP_ERROR`: `std::cerr << "error: hips is not
supported"` and `return 0`, `HIPS_OK`), `utils/rgb.cpp` and `include/rgb.h` (the SGI library),
`utils/mriio.cpp` (`mri_read`'s `IMAGE_FILE` branch: `I = ImageRead(...); mri = ImageToMRI(I);
ImageFree(&I); start_frame = end_frame = -1;`; `MRIwriteType`'s `IMAGE_FILE` and `ITK_MORPH` branches;
`itkMorphWrite`). The official build defines neither `HAVE_NETPBM` nor `Darwin`: PGM/PPM/PBM are the
stubs and `RGBwrite` uses `UNCOMPRESSED(1)` (`#ifndef Linux` picks `RLE(1)` elsewhere). TIFF and JPEG go
through the bundled libtiff and IJG 6b (`packages/tiff`, `packages/jpeg`; third-party.md P-05: the main
package, track C): not ported here.

### Mechanisms
- **FS-718.** `ImageToMRI(I)` reads `I->ocols` first: every `ImageRead` path that returns NULL crashes
  in `mri_read` (MatlabRead's NULL after `ErrorReturn(NULL, "ImageRead(%s) failed")`; HIPS's `fopen`
  failure; `ImageFRead`'s "frame out of bounds"; the netpbm stubs' `ErrorReturn(NULL, ...)`;
  `RGBReadImage`'s `zsize > 3` return; `iopen`'s silent `return(NULL)` when `open` fails, which crashes
  earlier, at `rgb->ysize`).
- **HIPS.** `fread_header` returns 0 (`HIPS_OK`) without touching the `calloc`'d header, so
  `num_frame` is 0: with `start < 0` `nframes = I->num_frame = 0`, `end_frame = -1`, nothing read,
  `ImageAllocBuffer` returns at `sizeimage == 0`, `ImageValid` returns 1 for `PFBYTE` (0). With a frame,
  `end_frame = start >= num_frame`: the "frame out of bounds" `ErrorReturn` (the header leaked).
  `ImageFWrite`'s HIPS case calls `findparam`, `setparam`, `fwrite_header` and `fwrite_image` per frame:
  four messages for MRItoImage's one-frame image, nothing written.
- **MATLAB.** `ImageFromMatrix` allocates `PFCOMPLEX` images with `init_header`'s default 1-byte
  `sizepix` and `hmemcpy`s `rows * cols * 8` bytes (FS-719); `ImageInvert` of a complex image allocates
  two float images (`ImageAlloc`, `ImageSplit`'s), calls `h_invert` twice (two messages) and
  `ImageCombine` back; of a real image one `h_invert` (one message). `ImageToMRI` then `ErrorExit`s on
  `PFCOMPLEX`.
- **The SGI header (FS-720, FS-722).** `read(f, image, sizeof(RGB_IMAGE))` is 176 bytes on x86-64
  (pointers and padding included). The swapped magic sets `dorev` and calls `cvtimage((long *)image)`:
  `cvtshorts(buffer, 12)` swaps the six shorts correctly, `cvtlongs(buffer + 3, 12)` (written for
  4-byte `long`s) converts bytes 24 to 47 (the name, unused), `cvtlongs(buffer + 26, 4)` converts bytes
  208 to 215, past the 176-byte `calloc` (FS-720): the probe saw glibc abort in the next allocation
  (`malloc(): mismatching next->prev_size (unsorted)`, signal 6) in about 4 % of such reads, as the heap
  lay. The writer's `iclose` writes the structure back whole: `file` (the descriptor of `creat`) at 108,
  `tmpbuf` (a `malloc` address) at 144, `flags` (`_IOWRT`), `x`, `y`, `z` (the last `img_seek`), `offset`
  (0: `img_optseek(image, 0)` sets it just before), the rest of the pointers NULL (FS-722). `swapImage`
  converts `wastebytes` with `tmpswapShort` (0 either way).
- **Run-length tables (FS-721, FS-729, FS-726).** `tablesize = ysize * zsize * sizeof(long)` (8 bytes
  an entry), `rowstart` (`unsigned int *`) and `rowsize` (`int *`) each `malloc(tablesize)`, both read
  with `read(f, ..., tablesize)` from byte 512: the row starts are the first `ysize * zsize` 32-bit
  numbers (SGI's table) and the lengths the 32-bit numbers from byte 512 + 8 x entries (FS-721). With
  `dorev`, `cvtlongs((long *)rowstart, tablesize)` loops `short i < tablesize >> 2` over 8-byte `long`s:
  twice the allocation (memory corruption; past 32,767 entries `i` wraps and the loop never ends:
  FS-729). `getrow` assigns the length to a `short cnt` (`cnt == -1` returns -1 with the buffer
  untouched), `img_read`s `cnt` bytes into `tmpbuf` (`IBUFSIZE(xsize)` bytes; a negative `cnt` is a
  huge `size_t`) and `img_rle_expand` runs until a zero count with no bound on either buffer (FS-726).
- **2-byte rows (FS-723, FS-724, FS-728).** `getrow`'s `short cnt = xsize << 1`: from 16,384 pixels it
  is negative (`read` of `(size_t)(int)cnt`: the rest of the file into the 2 x `xsize`-byte buffer, then
  `retval != cnt`, "getrow: error on read of row", exit 1), from 32,768 it is `2 xsize - 65536`
  (a partial row; `cvtshorts` of that count only).
- **The writer (FS-725, FS-730, FS-731, FS-732).** `i_errhdlr("iopen: can't open output file %s\n", 0, 0,
  0, 0)` passes an `int` 0 for `%s` (glibc prints `(null)`). `RGBwrite` passes `I->cols`, `I->rows` as
  `unsigned int` into the 16-bit fields (FS-730); its `putrow` calls for planes 1 and 2 go to plane 0
  (`dim < 3`), each row written three times; `r[x] = *IMAGEpix(I, x, y)` is the byte at `y * ocols + x`
  of the buffer whatever the format. `ImageWrite` opens `fname` itself (`fopen(fname, "wb")`, closed
  unused) and `ImageFWrite` writes the `#`-less name: two files for `x.rgb#2`. `ImageFWrite`'s and
  `ImageWrite`'s results are ignored by `MRIwriteType` (`error` stays 0, FS-731). After
  `MRItoImage`'s `ErrorReturn(NULL, ...)` (`ImageFree(&I)` first) `MRIwriteType` calls
  `ImageWrite(NULL, fname)` (FS-732): `RGBwrite` reads `I->cols` (crash), `JPEGWriteImage` reads
  `I->pixel_format` (crash), the HIPS case prints three messages and reads `I->image` (crash), the
  netpbm stubs return, then `ImageFree(&image)` with NULL: `ErrorExit(ERROR_BADPARM, "ImageFree: null
  pointer")`.
- **`itkMorphWrite` (FS-733).** `shortmax = (int)pow(2.0, 15.0)`; `if (0 && mri->width > shortmax)` (the
  width check disabled, its message saying `nrows`); `hdr.dim[1] = mri->width` stores a `short`.
  `pixdim[t] = 0` for all `t` (niiWrite uses 1); `qform_code` set to `NIFTI_XFORM_ALIGNED_ANAT` after
  `mriToNiftiQform`; `nfill = (int)hdr.vox_offset - sizeof(hdr)` = 4 bytes of `calloc`; rows written
  with `znzwrite(buf, 4, width)`; `exec_progress_callback` does nothing (no callback set); `znzclose`
  unchecked.

### Measurements
- The fs-io probe's piece 23 (`ixd`, `ixh`, `ixw`; FreeSurfer's probe binary rebuilt with the aliases
  and the SGI header's descriptor and address zeroed before the files are hashed), on the final code: seeds
  7, 13 and 21, 690 piece-23 cases each (2,070): `reproduce` identical on every comparable case (1,379),
  0 different; 377 skipped; 314 compared apart, 259 of them identical (the others: FreeSurfer's allocator
  aborting after FS-720's write past the SGI header, `malloc(): mismatching next->prev_size (unsorted)`,
  in 41 reads; piece 5's MATLAB memory, FS-245; FS-727/FS-728's memory pixels); `fix` differs only with
  notices. Successful writes compared byte for byte: 68 SGI images and 62 ITK warps (plain and gzip).
  Seed 1's 4,800 portable cases (the recorded test): 4,292 identical (47 with memory digits), 508
  skipped or compared apart, 0 different.

## Part 26: NRRD volumes (relay 32 of track A)

Sources: `utils/mriio.cpp` 9787-9975 (`mriNrrdRead`; `mri_read`'s `NRRD_FILE` branch, mriio.cpp 778);
`include/mri.h` (`MRIseq_vox`, `MRISseq_vox`, `MRIIseq_vox`, `MRILseq_vox`, `MRIFseq_vox`), `include/machine.h`
(`typedef int long32`), `utils/mri.cpp` (`MRIsizeof`: `sizeof(long)` for `MRI_LONG`; `MRIallocSequence`'s
`calloc` chunk), `utils/mri.cpp`'s `MRIorientationStringToDircos`. NrrdIO itself (`packages/nrrdio`, the
same as NrrdIO r3991 on every probed case): track C's `larmorx_io::nrrd` (`docs/findings/nrrdio.md`).

### Mechanisms
- **The read.** `nrrdSanity()` (true), `nrrdNew()`, `nrrdIoStateNew()`, `nrrdLoad(nin, fname, nio)`; on
  failure `biffGetDone(NRRD)` printed after `"mriNrrdRead: trouble reading \"%s\":\n%s"` (the Nrrd and
  the I/O state leak). `read_volume` is never looked at: the data are always loaded and copied.
- **The refusal (FS-740).** `(nin->dim != 3 && nin->dim != 4) || nin->spaceDim != 3`: three `printf`s,
  the counts through `(int)nrrdElementNumber(nin)` and `(int)nrrdElementSize(nin)` (`size_t` cut to
  `int`: FS-740), then `ErrorReturn(NULL, (ERROR_UNSUPPORTED, "Nrrd input of diffusion data not
  supported!"))` (no `errno` reset: `ErrorPrintf` prints `strerror(errno)` first when it is set).
- **The types (FS-734, FS-735).** `switch (nin->type)`: `nrrdTypeChar`/`UChar` -> `MRI_UCHAR`,
  `Short`/`UShort` -> `MRI_SHORT`, `Int`/`UInt` -> `MRI_INT`, `LLong`/`ULLong` -> `MRI_LONG`, `Float` ->
  `MRI_FLOAT`; the copies read `nin->data` through `unsigned char *`, `short *`, `int *`, `long *` and
  `float *`, so unsigned samples are taken as signed of the same width and signed bytes as unsigned.
- **64-bit voxels (FS-741).** `MRILseq_vox` is `((long32 *)mri->slices[z + f * depth][y])[x]`: a 4-byte
  `int` lvalue at byte `4 x` of a row whose voxels are `MRIsizeof(MRI_LONG) = sizeof(long) = 8` bytes;
  `= (long)_l[index]` converts the sample to `int` (its low 32 bits, two's complement). Each row's first
  half thus holds its samples' low halves, the second half the `calloc`'s zeros. (The same macro is
  behind fs.volume's FS-298.)
- **The index (FS-739).** `int index = x + (y * width) + (z * width * height) + (f * width * height *
  depth)`, all `int`: from 2^31 samples it overflows (undefined; with GCC's code a negative index, a read
  before the data). `width = nin->axis[0].size` and the like cut `size_t` to `int`.
- **The geometry (FS-736, FS-737, FS-738).** `mri->c_r = (float)nin->spaceOrigin[0]` (and `c_a`, `c_s`),
  `ras_good_flag = 1`, `mri->xsize = (float)nin->axis[0].spaceDirection[0]`, `ysize` from
  `axis[1].spaceDirection[1]`, `zsize` from `axis[2].spaceDirection[2]`, then `switch (nin->space)`:
  `MRIorientationStringToDircos(mri, "RAS" | "LAS" | "LPS")` for the three spaces, nothing for the others
  (the allocation's coronal cosines stay). NrrdIO's "no origin" and `none` are `AIR_NAN` (the float quiet
  NaN 0x7fffffff widened: 0x7fffffffe0000000), which `(float)` turns back into 0x7fffffff. The NRRD
  origin is the first sample's position, not the centre FreeSurfer's `c_ras` is; LPS and LAS coordinates
  are not converted. Every NRRD volume therefore lies half its extent off (FreeSurfer's reading agreed
  with the file's geometry on 42 of the 400 files of `nrrd_itk_geometry.py`: one-voxel and symmetric
  extents).
- **`errno`.** On a failed load `errno` is what glibc's stdio left: `fopen`'s on the header (2:
  `ENOENT`) or on a data file (NrrdIO's `nrrdIoStateDataFileIterNext`), `EISDIR` (21) after `fread` or
  `getc` on a folder's stream (`fopen` of a folder succeeds on Linux), `ENOMEM` after `calloc` fails. The
  probe prints `errno` after `mri_read`: the port's `larmorx_io::nrrd::load_with_errno` returns it
  (added this relay to track C's module: a thread-local set where its emulated stdio fails; `ERANGE`
  from `strtod` and `strtol` in NrrdIO's number parsers is not kept: a successful load of a header with
  a number out of `double`'s range leaves `ERANGE` in FreeSurfer, 0 in the port; no generated case has
  one).

### Decisions (rules A to D)
- FS-734 (rule A): the type that holds every sample, only where FreeSurfer's does not (`MRI_SHORT`,
  `MRI_INT`, `MRI_LONG`): outputs identical whenever FreeSurfer's values are right.
- FS-735 (rule B): no voxel type holds an unsigned 64-bit sample past 2^63 - 1: refused with a message.
- FS-736 to FS-738 (rule A): the geometry the file states, as ITK's NRRD reader takes it (ITK, Slicer and
  ANTs read the same files this way): measured by `validation/probes/fs-io/nrrd_itk_geometry.py` (400
  files: the default equals ITK's voxel-to-RAS matrix on all 400). A direction of length 0 is refused
  (rule B: no voxel size).
- FS-739 (rule B for an axis past 2^31 - 1: no volume can hold it; rule A for the index).
- FS-740 (rule A): the counts printed whole. FS-741 (rule A): the samples one to a voxel.
- Not a defect: doubles and blocks refused with a message; `read_volume` ignored (the same result,
  read in full).

### ITK 5.4.5's own reading of LAS files
`itkNrrdImageIO.cxx` (ITK v5.4.5, `ReadImageInformation`) turns non-LPS coordinates into LPS with
`case nrrdSpaceLeftAnteriorSuperior: spaceDir[0] *= -1; // R -> L` (and the same for the origin): a LAS
file's first coordinate is already L, its second (A) is the one to negate. So ITK, and the ANTs, Slicer
and SimpleITK reads built on it, mirror LAS volumes left-right and front-back. The check takes ITK's
LPS matrix of a LAS file as the file's RAS one (what undoing ITK's step gives), but for the axes
without a direction, whose default columns ITK sets in LPS. (An ITK defect; not larmorx's.)

## Part 27: MINC volumes (relay 33 of track A)

Sources: `utils/mriio.cpp` 2381-2592 (`mincRead`; `mri_read`'s `MRI_MINC_FILE` branch, mriio.cpp 646-648);
`include/mri.h` (`MRIseq_vox`, `MRISseq_vox`, `MRILseq_vox`, `MRIFseq_vox`), `include/machine.h` (`typedef int
long32`), `include/diag.h` (`DIAG_SHOW` 0x40, `DIAG_VERBOSE` 0x10000000, `DIAG_VERBOSE_ON`); FreeSurfer's copy of
MINC (`packages/minc`: its `MI_LOG_PKG_ERROR2` and `MI_LOG_SYS_ERROR1` print `__FILE__:__LINE__ <message>` and
`exit(1)`; the lines the dialect `FsMinc` names are those of the macro's last line, as GCC's `__LINE__` gives a
call spread over lines). The library itself: track C's `larmorx_io::minc` (`docs/findings/minc-volumes.md`,
`docs/findings/freesurfer-permissive.md`, "MINC 1 volumes and netCDF").

### Mechanisms
- **The read.** `FileExists(fname)` (else `errno = 0` and `ErrorReturn(NULL, (ERROR_BADFILE, "mincRead(): can't
  find file %s"))`), then `start_volume_input(tmp, 0, dim_names, NC_UNSPECIFIED, 0, 0, 0, TRUE, &vol, NULL,
  &input_info)` with `const char *dim_names[4] = {MIxspace, MIyspace, MIzspace, MItime}`: volume_io counts the
  file's dimensions itself (n 0) and makes a volume of that many dimensions named from the array. A status other
  than `OK`: `errno = 0`, `ErrorReturn(NULL, (ERROR_BADPARM, "mincRead(): error reading volume from file %s"))`.
  Not 3 or 4 dimensions: `"mincRead(): %d dimensions in file; expecting 3 or 4"`. The input is not deleted on
  these returns (the netCDF file stays open: a later read in the same program gets the next descriptor in its
  messages; the port's session is per call).
- **The first diagnostic block never prints.** `if (Gdiag & DIAG_VERBOSE_ON & DIAG_SHOW)` is `Gdiag & (Gdiag &
  0x10000000) & 0x40`: always 0. The `DimSizes`/`DataType` lines and the `MINC Linear Transform` block print under
  `(Gdiag & DIAG_SHOW) && DIAG_VERBOSE_ON` (the object code's `cmp $0x10000040`). The block prints
  `pVox2WorldLin->m[j][i]` for row `i`, column `j`: `Transform_elem(t, i, j)`, the matrix's row `i`.
- **The types.** `vol->nc_data_type`: `NC_BYTE`/`NC_CHAR` -> `MRI_UCHAR`, `NC_SHORT` -> `MRI_SHORT`, `NC_LONG`
  (= `NC_INT`) -> `MRI_LONG`, `NC_FLOAT`/`NC_DOUBLE` -> `MRI_FLOAT`, else `"mincRead(): bad data type (%d) in input
  file %s"` (unreachable: volume_io's copy ends the program for a character image, and netCDF knows no other
  type). The two `dtype = get_volume_nc_data_type(...)` / `orderIntBytes(...)` lines before are overwritten.
- **The voxel stores (object code, GCC 8.4.0 -O3).** `val = get_volume_voxel_value(vol, i, j, k, t, 0)` (the
  volume's voxel value, in the file's valid range: not the real value), then `(unsigned char)val`: `cvttsd2si
  %xmm0,%edx` (32 bits) and the low byte stored (FS-742: a signed byte's -1 is 255); `(short)val`: `cvttsd2si`
  to 32 bits and the low 16 stored (FS-743: an unsigned 16-bit 40,000 is -25,536); `(long)val`: `cvttsd2si
  %xmm0,%rdx` (64 bits) and `mov %edx` (32 bits) through `MRILseq_vox`'s `long32 *` at byte `4 x` of the row of
  8-byte voxels (FS-744: as NRRD's FS-741; unsigned 32-bit values past 2^31 - 1 negative); `(float)val`:
  `cvtsd2ss`. The loops run `i` (width) outermost, then `j`, `k`, `t`; stores are independent, so the order does
  not matter.
- **Five or more dimensions (FS-745).** With n 0 volume_io names each of the file's dimensions from
  `dim_names[i]`: a file of five reads `dim_names[4]`, one pointer past the array (the next stack slot); six or
  more fail in `create_volume`. The probe's five-dimensional files (seeds 7, 13 and 21): FreeSurfer crashed
  (signal 11) on 47 of 48 and on one printed `Error: MINC file has only 4 dims, ...` (what the stack slot named).
- **The geometry.** `get_volume_separations`: `xsize = fabs(separations[0])` (and y, z) stored as `float`; `ps`,
  `thick`; `x_r .. z_s` from `vol->direction_cosines[0..2]` (the volume's dimensions 0 to 2 are x, y, z by the
  names given), negated when the separation is negative; `convert_voxel_to_world(vol, {w/2.0, h/2.0, d/2.0, 0})`
  -> `c_r, c_a, c_s`; `ras_good_flag = 1`; `xend = xsize * width / 2.0` (a `float` product, then the division in
  `double`), `xstart = -xend` (y, z likewise), `fov` the largest of the three `end - start` (`float`).
- **`errno`.** Reset to 0 before each of mincRead's own errors; a successful read leaves it as it was (volume_io
  and netCDF set none on the probe's successful cases).

### Decisions (rules A to D)
- FS-742, FS-743 (rule A, as FS-734): the type that holds every value read (`MRI_SHORT` for signed bytes with a
  value below 0, `MRI_INT` for unsigned 16-bit values above 32,767), only then (otherwise FreeSurfer's type and
  bytes). A header read (`read_volume` 0) reads no values and keeps FreeSurfer's type.
- FS-744 (rule A, as FS-741): one value to a 64-bit voxel.
- FS-745 (rule B): a file of five or more dimensions is refused with mincRead's own message (`"mincRead(): <n>
  dimensions in file; expecting 3 or 4"`) after volume_io's count and before the names are read; `reproduce`
  reads with the names past the array empty (track C's FS-779 notice) and is not compared (memory contents).
- Kept (rule C): doubles stored as floats (FreeSurfer has no double voxels); the real range not applied
  (FreeSurfer stores voxel values: its MINC volumes keep the file's integer values); the time step not read (TR
  0).

### What the probe measured (piece 25)
Seeds 7 (298 piece-25 cases), 13 and 21 (894 each): `reproduce` identical on every compared case (255, 771,
789), 0 different; 43, 123 and 105 skipped: files without an image variable or cut before it (FS-779: volume_io
uses a count it never set; FreeSurfer answers `ncvarid: ncid 3: Variable not found` and no volume, or crashes),
five-dimensional files (FS-745, crashes). `fix` differs only with notices (FS-01, FS-742 to FS-745, and the
library's FS-775, FS-779, FS-780, FS-781, FS-787, FS-788, FS-793). The netCDF descriptor in messages is 3 in the
probe's child, as in a program whose only open files are its standard streams (the session's `first_fd`).

### getpwuid and errno (from track D's relay 32)
glibc 2.35's `getpwuid(geteuid())` leaves `errno` 0 whether it finds the user or not (gdb's watch on the official
build, track D). Besides the GIFTI writer (D's fix), FreeSurfer calls it in `MRIwriteControlPoints`
(`ctrpoints.cpp` 164: `unknown user` when it gives no name), `VERuser` (`version.cpp` 109; `FSENVgetenv` calls it
when `SUBJECTS_DIR` is set) and `getAllInfo` (`version.cpp` 273; `--all-info`): the port sets `g.errno = 0` at
the three (relay 33), so an error message after them prints no stale `errno` line.

## Part 28: MINC volumes written (relay 34 of track A)

Sources: `utils/mriio.cpp` 1109-1143 (`MRIwriteType`'s `MRI_MINC_FILE` branch, first after the folder check),
2596-2760 (`mincWrite`); `utils/mri.cpp` 12658-12679 (`MRIlimits`); `include/mri.h` (`MRI*seq_vox`),
`include/machine.h` (`long32`); FreeSurfer's copy of MINC's writing path (`packages/minc`: `minc_volumes.c`'s
`set_volume_direction_cosine`, `minc_output_volume.c`'s dimension names, `minc_output_mnc.c` 975-996). The library:
track C's `larmorx_io::minc` writer (batch 20; `docs/findings/minc-volumes.md`, "Writing a volume";
`freesurfer-permissive.md`, FreeSurfer's write path).

### Mechanisms
- **The sequence.** `if (mri->ras_good_flag == 0) setDirectionCosine(mri, MRI_CORONAL)` (the caller's volume
  changed), the type map (`NC_BYTE` unsigned; `NC_SHORT`, `NC_LONG` (= `NC_INT`) for `MRI_INT` and `MRI_LONG`,
  `NC_FLOAT` signed; else `errno = 0; ErrorReturn(ERROR_BADPARM, ...)`), `MRIlimits(mri, &fmin, &fmax)`, `min =
  (double)fmin` (`cvtss2sd`), `create_volume(nframes == 1 ? 3 : 4, {xspace, yspace, zspace, time}, type, signed,
  min, max)`, `set_volume_sizes({w, h, d, nframes})`, `alloc_volume_data`, `set_volume_separations({xsize, ysize,
  zsize, 1})`, `set_volume_direction_cosine` for dimensions 0, 1, 2 with the x, y, z columns, `set_volume_translation(
  {w / 2.0, h / 2.0, d / 2.0, 0}, {c_r, c_a, c_s, 0})`, the voxel loops (frames, then x, y, z) with
  `set_volume_voxel_value(vol, x, y, z, t, 0, (double)MRI*seq_vox(...))` and `exec_progress_callback` (no callback
  set: nothing), `output_volume(fname, type, signed, min, max, vol, "", NULL)`, `delete_volume`; `status != OK`:
  `printf("ERROR: mincWrite: output_volume exited with %d\n", status)`, return 1.
- **`MRIlimits`.** Returns without touching `min`/`max` when `mri->slices == NULL` (a header-only volume: mincWrite's
  `fmin`/`fmax` are then uninitialised stack floats); else starts from `MRIgetVoxVal(mri, 0, 0, 0, 0)` and keeps a
  value only when `val < *min` or `val > *max`: a NaN first voxel stays (FS-748), later NaNs are ignored.
  `MRIgetVoxVal` reads an `MRI_LONG` voxel as the 64-bit `long` of the contiguous buffer, converted to `float`.
- **`MRI_LONG` (FS-746).** `MRILseq_vox` is `((long32 *)mri->slices[z + n * depth][y])[x]` with `typedef int
  long32`: the 4-byte number at byte `4 x` of the row of 8-byte voxels (as mincRead's FS-744 and NRRD's FS-741 write
  them): the first half of each row read two numbers to a voxel (low half, then high half), the second half never.
  The range, though, is the 64-bit values' (`MRIlimits`): a long volume whose values pass 32 bits gives a range the
  library converts with FS-787, and the halves are then scaled into it (the unit test's `[7, -2, 3e9, 5]` reads
  back `[-8, -3, -2, -3]`).
- **The float range of 32-bit integers (FS-747).** `MRIlimits` gives `float`s: past 2^24 the extremes round
  (16,777,217 gives 16,777,216: the value lies outside the file's `valid_range`; FreeSurfer's own reader still reads
  it, MINC readers that apply the range clamp it); a greatest value from 2,147,483,520 up rounds to 2^31, past the
  type: the library converts the valid range to the type with x86's conversion (FS-787: `INT_MIN`), and every voxel
  is written as `0x80000000` (the unit test: `[2147483647, -2147483648, 1, 123456789]` all -2147483648 in the file).
- **NaN first voxel (FS-748).** The voxel range NaN: `set_volume_voxel_range`'s `min >= max` test fails, the NaN
  range stays; `minc_output_mnc.c` 990-996's `voxel_min < voxel_max` fails and prints `Volume has invalid min and max
  voxel value`, the conversion's valid range is not set (the type's own); `valid_range` holds NaN. The values are
  written and read back as they were.
- **Infinities.** Written as infinities (`7f800000`); read back by volume_io as the largest floats (`7f7fffff`):
  MINC's reading conversion of a float image (track C's library, both modes), not mincWrite's.
- **Four dimensions (FS-797) and zero cosines.** FreeSurfer's copy's dimension-name conversion knows only the
  spatial axes: `time` ends the program (`convert_spatial_axis_to_dim_name, bad axis`, exit 1) at the start of
  `output_volume`, after the voxels are set (a header-only volume of 4 dimensions crashes in the loops first). Its
  `set_volume_direction_cosine` exits 1 after the zero-length warning (track C's measurement), before the loops.
- **A header-only volume.** `MRIseq_vox` through `slices == NULL`: a crash at the first voxel (FS-58) when there is
  one; with an extent 0 the loops do nothing and the range is memory never written (and a size 0 is the library's
  FS-798).
- **`errno`.** `MRIwriteType`'s `stat` of a new name sets `ENOENT`; a successful write leaves it (the probe's `0 2`
  lines); the library's failures set their own (`1 2`: a missing folder; `1 20`: a file in a folder's place).
- **Package-error sites of the writing path** (batch 21's merge fix: `BadStdVar`, `WrongNDims`, `BadSuffix`,
  `MaxMinDims`): mincWrite gives only standard names, dimension variables of one dimension and `image-max`/`-min`
  over the slower dimensions; no output of piece 26 (seeds 7, 13, 21, both modes) holds a `minc_convenience.c`
  line: not reachable, not probed.

### Decisions (rules A to D)
- FS-746 (rule A, as FS-744 and FS-447): each voxel's 64-bit value, clamped to the 32-bit range (noted).
- FS-747 (rule A): the valid range of 32-bit integer volumes taken exactly from their values (only where the float
  range differs: otherwise FreeSurfer's file byte for byte).
- FS-748 (rule A): a NaN first voxel does not decide the range: the range of the other values (a volume of NaNs
  only keeps NaN).
- FS-58 (rule B, as the other writers): a header-only volume with voxels to write is refused, the program ends; with
  none, the range 0 to 0 (FreeSurfer's is memory never written: not compared).
- Kept (rule C): `setDirectionCosine` in the caller's volume (FreeSurfer's callers may rely on it); the program's
  end at a zero direction cosine (the copy's, track C's decision); infinities read back as the largest floats
  (MINC's reading).

### What the probe measured (piece 26)
Seeds 7, 13 and 21 (888 piece-26 cases each): `reproduce` identical on every compared case (794, 790, 769), 0
different; 94, 98 and 119 skipped (an extent or frame count of 0: the library's FS-798 with FS-53's read of voxel
`(0, 0, 0)`; header-only volumes: FS-58). Seed 7's compared outcomes under `reproduce`: 345 files written, 146
program ends (four dimensions, FS-797; zero cosines), 132 types refused, 79 folders refused, 92 outputs that failed
(a missing folder, a file in a folder's place). `fix` differs only with notices (FS-746, FS-747, FS-748, FS-797, and the read
back's FS-744 and FS-01). The light run (`check.py --seed 1 --n 4800 --portable --light`, relay 34): 4,800 cases,
4,310 identical (42 with memory digits), 490 hashed as `SKIP`, 0 different (`5dd80d2c...`, `tests/fs_io_official.rs`).

## Part 29: GCA atlases read as volumes (relay 35 of track A)

Sources: `utils/mriio.cpp` 613-615 (`mri_read`'s `MRI_GCA_FILE` branch: `readGCA`, then `start_frame = -1`),
12025-12084 (`readGCA`); `utils/gca.cpp` 99-103 (`VERY_UNLIKELY`, `GCA_UCHAR_VERSION`, `GCA_INT_VERSION`), 245-268
(`GCAcopyDCToMRI`), 299-342 (`GCAcleanup`), 344-494 (`GCAsetup`), 524-550 (`getPrior`), 623-651 (`boundsCheck`),
653-704 (`gcaNodeToPrior`, `GCApriorToNode`), 810-917 (`GCAvoxelToNode`, `GCAvoxelToPriorReal`, `GCAvoxelToPrior`
with `USE_ROUND` 1), 1474-1640 (`gcaAllocMax`, `GCAfree`, `GCANfree`), 2218-2650 (`GCAread`), 6951-7030
(`GCAbuildMostLikelyVolume`), 12601-12663 (`alloc_gcs`, `free_gcs`), 19208-19330 (`GCAbuildMostLikelyLabelVolume`,
`GCAbuildMostLikelyLabelProbabilityVolume`); `include/gca.h` 26-252 (the structures, `MAX_GCA_INPUTS` 100,
`GIBBS_NEIGHBORS` 6, the tags); `include/macros.h` (`DEGREES`, `FZERO`, `FEQUAL`, `DZERO`). The port: crate
`larmorx-freesurfer-gca` (`gca.rs`, `read.rs`, `likely.rs`), registered with fs.io through `upper.rs`
(`read_gca`), as fs.volume's image conversions are.

### Mechanisms
- **The grids are recomputed.** `GCAread` calls `gcaAllocMax(ninputs, prior_spacing, node_spacing, node_spacing *
  node_width, ...)`: the `int` parameters `width`, `height`, `depth` receive `float` products (`cvttss2si`), and the
  grids are sized again from them (`(int)(((float)width / spacing) + .99)`); the file's prior sizes are read into
  nothing (`// prior_width = znzreadInt(file)`). GCAwrite writes the sizes `gcaAllocMax` gave at training, so a
  training volume whose width is not a multiple of the node spacing (253 with nodes every 4, priors every 2: 64
  nodes, 127 priors written, 64 x 4 = 256 read back, 128 priors expected) or a fractional spacing reads every later
  number from the wrong place (FS-749). The official atlases (256 voxels, spacings 4 and 2) agree.
- **Counts and labels in `short` and `unsigned short`.** `GCA_PRIOR::nlabels` and `GC1D::nlabels[i]` are `short`,
  labels `unsigned short`, all assigned from `znzreadInt` (GCC's modular conversion): FS-751. A negative count reaches
  `calloc` as a huge `size_t` (NULL, `ENOMEM`): `ErrorExit(ERROR_NOMEMORY, ...)`, exit status 254 after `Cannot
  allocate memory`; for a neighbour list the message's `%d` gets `gc->nlabels`, the array's address (FS-755); the next
  test `if (!gc->labels)` tests the wrong pointer (never NULL: `alloc_gcs` made it).
- **`alloc_gcs`** allocates before the reading: `calloc(nlabels, sizeof(GC1D))` (56 bytes), then per class
  `calloc(ninputs, 4)` and `calloc((ninputs * (ninputs + 1)) / 2, 4)` (an `int` product: past 46,340 inputs it wraps:
  FS-753; a negative product fails with `could not allocate mean (%d) and covariance (%d) matrices`, the count
  printed wrapped too), then, without `GCA_NO_MRF`, three `calloc(6, ...)`. Its own failure messages make
  `GCAread`'s `if (!gcan->gcs)` unreachable. Whether a huge positive count's allocation succeeds depends on the
  machine (overcommit, memory): FS-756; a success reads on past the file's end.
- **A cut file (FS-750).** Every number past the end is `znzreadInt`/`znzreadFloat`/`znzread1`'s memory slot
  (FS-167): a label count among them keeps the reading going for as long as memory says. `znzreadFloat` prints
  `freadFloat: fread failed` at each failed read; `znzreadInt` only when the read failed before the end and
  `Gdiag_no` is set.
- **TAG_PARAMETERS** loops `n < gca->ninputs` (not over the stored count) into `double TRs[100], FAs[100], TEs[100]`
  followed in the struct by the 12 direction-cosine `float`s, `width`, `height`, `depth`, three voxel sizes, then the
  `MRI *mri_node__` pointer (offsets measured from the layout: `TEs[100]` at `x_r`/`x_a`, `TEs[106]` at
  `width`/`height`, `TEs[109]` at `mri_node__`). From 101 inputs the stores alias (`TRs[100 + k]` is `FAs[k]`,
  `FAs[100 + k]` is `TEs[k]`, `TEs[100 + k]` the fields after): FS-752 (the reproduce model writes the same bytes
  in the same order, then reads the fields back); from 110 a pointer is overwritten and `GCAsetup`'s `MRIfree` of it
  crashes: FS-759. The printed lines use the values just read (the compiler forwards them). With 101 to 109 inputs and
  no geometry tag after the parameters the overwritten direction cosines are usually dependent: FS-754's crash.
- **The prior grid's inverse (FS-754).** `GCAsetup` does `tmp = extract_r_to_i(gca->mri_prior__);
  SetAffineMatrix(gca->prior_r_to_i__, tmp)`: `extract_r_to_i` is `MatrixInverse`, NULL for a singular matrix, and
  `SetAffineMatrix` reads `tmp->rows` through NULL: a crash (SIGSEGV) for a prior spacing or voxel size of 0,
  direction cosines of length 0 or dependent, NaN among them. The node and Talairach inverses may be NULL (unused
  here).
- **`gcaNodeToPrior` has no bounds check**: the class-weight loop's `&gca->priors[xp][yp][zp]` dereferences the
  pointer arrays for every node (empty ones too) and reads outside when the node grid reaches past the prior grid
  (a prior spacing below the node spacing with FS-749's sizes, fractional spacings): FS-757. Its `if (gcap == NULL)`
  never holds.
- **The tagged section and zlib's error (FS-758).** `while (znzreadIntEx(&tag, file))`: FreeSurfer's `znzread`
  returns -1 for zlib's error, which is true: damaged data after the grids loops for ever (the probe's 5-second alarm
  ends it); at the start `if (!znzreadFloatEx(&version, file))` passes -1 too and the version is the uninitialised
  stack `float` (a `.gcz` folder: `gzread` of a folder fails with `EISDIR`, and the reading goes on: `Is a directory`,
  `freadFloat: fread failed`, the helper grids' shape messages, a crash: the probe's seed 7).
- **The volumes.** `GCAvoxelToNode` calls `GCAvoxelToPrior` and maps that prior point to a node, ignoring the
  prior's bounds code; `GCAbuildMostLikely*` then call `GCAvoxelToPrior` again (the port computes it once: the same
  function of the same inputs). `GCAvoxelToPriorReal` multiplies `prior_r_to_i__` and the volume's `i_to_r__` with
  `AffineMM` at every voxel (the port once per volume). `readGCA`'s frame 0 and default cases give the means a volume
  of one frame and `GCAbuildMostLikelyVolume` exits when that is not the input count (the official multi-input atlas
  `wmsa_new_eesmith.gca`'s frames 0 and -1). Frame 2's volume has one frame per input, only frame 0 written.
- **Frame 2's NaN (the object code).** `GCAbuildMostLikelyLabelProbabilityVolume`'s inner loop, as GCC 8.4.0
  compiled it: `max_prior` is `cvtss2sd(priors[0])`; for one label the original `float` register is passed to
  `MRIsetVoxVal` (the conversions folded away: a signalling NaN survives); for two or more the loop runs in `double`
  (`cmpnlesd`, `andpd`/`andnpd`/`orpd`: take the new prior when `max <= p`) and ends with `cvtsd2ss`: quiet. The
  port keeps the `float` and sets the quiet bit for two or more (found by piece 27: `0x7fa00003` official for a
  single label, `0x7fe00003` for three).
- **`MRIresample`** of the probability volume onto the atlas's grid (frame -1's third frame) rounds by its own rule:
  a voxel's prior can come from the point next to the one its label came from (the port's unit test allows it).
- **Speed and memory (the port).** The port's plain `ZnzFile` is unbuffered and the first reader asked for its
  position around every number: 34 s for `RB_all_2020-01-02.gca` where FreeSurfer takes 0.7 s. `GCAread` now reads the
  grids through a 64 KiB buffer (the same numbers, messages and notices; the file is positioned back for the tagged
  section, which the colour table's reader reads itself) and keeps classes compactly (two arrays for the six
  neighbour lists): 0.57 s and 327 MB against FreeSurfer's 0.68 s and 433 MB (frame 0). Frame -1 (three 256^3 float
  frames): 7.3 s against 5.0 s, 674 MB against 660 MB (`face.gca`).

### Decisions (rules A to D)
- FS-749 (rule A): the file's own grid sizes (a notice when they differ from the spacings'); reproduce the spacings'.
- FS-750 (rule B): a file that ends inside the atlas (header, nodes, priors, a tag's parameters) is refused; reproduce
  keeps what was read, the rest empty (memory contents in FreeSurfer: not compared).
- FS-751 (rule B): a count or label past its 16-bit field refused; reproduce keeps the low 16 bits.
- FS-752, FS-759 (rule A): every input's parameters kept, the other fields untouched; reproduce models the aliasing
  (101 to 109 inputs) and ends with status 139 beyond (FreeSurfer's crash).
- FS-753 (rule A): the exact covariance count; reproduce the 32-bit one (an allocation error with the wrapped count,
  or the reading of a file that ends).
- FS-754 (rule B): a clear error (`GCAsetup: the atlas's prior grid has a voxel-to-RAS matrix with no inverse`, the
  program ends with 252); reproduce ends with status 139.
- FS-755 (rule A for the message): the count printed (both modes; FreeSurfer's address is not reproducible).
- FS-756: no allocation limit by default (a count past the file's data ends in FS-750); reproduce models the
  failure (`alloc_gcs(...): could not allocated <n> gcs`) past 16 GiB, noted as the machine's.
- FS-757 (rule A): a node whose prior point is outside the prior grid gets no class weights (FreeSurfer's evident
  intent, its NULL test); both modes, noted.
- FS-758 (rule B): damaged compressed data refused (`GCAread(<name>): the compressed data is damaged`, or `could not
  read file` at the start); both modes (a hang or memory contents in FreeSurfer).
- Kept (rule C): frames 0 and -1 ending the program for atlases of several inputs (FreeSurfer's message); frame 2's
  quiet NaN; the labels as bytes for version 4.0 exactly.

### What the probe measured (piece 27)
Seeds 7, 13 and 21 (1,750 piece-27 cases each): `reproduce` identical on every compared case (1,532, 1,543, 1,544), 0
different; 218, 207 and 206 skipped (FS-750's cut files above all, FS-755's negative neighbour counts, FS-167);
`fix` differs only with notices (FS-01, FS-749, FS-751, FS-753, FS-754, FS-17). FreeSurfer 8.2.0's own atlases
(`average/RB_all_2020-01-02.gca`, `RB_all_withskull_2020_01_02.gca`, `face.gca`, `wmsa_new_eesmith.gca`) at frames
-1, 0, 1, 2 against the official `mri_convert` (`FS_LEAVE_NANS=1`): every voxel identical, both modes (50,331,648
voxels for each frame -1). The light run (`check.py --seed 1 --n 4800 --portable --light`, relay 35): 4,800 cases,
4,303 identical (45 with memory digits), 497 hashed as `SKIP`, 0 different (`46502675...`,
`tests/fs_io_official.rs`).

## Part 30: MRIread, MRIreadEx, MRIremoveNaNs; the frame records (relay 36 of track A)

Sources: `utils/mriio.cpp` 1001-1027 (`MRIread`), 1030-1047 (`MRIreadEx`), 811-832 (`mri_read`'s end: the name,
the cached matrices, `if (start_frame == -1) return (mri)` before any frame selection and before `nan_inf_check`),
12086-12131 (`MRIremoveNaNs`); `utils/utils.cpp` 996-1008 (`FileNameFromWildcard`), 930-971 (`devIsinf`,
`devIsnan`, `devFinite`); `utils/mri.cpp` 182-213 (`MRI::MRI`: `calloc(nframes, sizeof(MRI_FRAME))`, then
`frames[i].m_ras2vox = MatrixAlloc(4, 4, MATRIX_REAL)` for every frame); `utils/mriio.cpp` 3450-3458 and 3543-3544
(`get_b_info`'s two frame tables); `include/romp_support.h` 96-104, 160-223 and `utils/romp_support.cpp` 53-55
(`if_ROMP`, `romp_level = ROMP_level_assume_reproducible`); `utils/chklc.cpp` 115-160 (the licence check). The
port: fs.io `mriio.rs` (`mri_read_volume`, `mri_read_ex`, `mri_remove_nans`), fs.mri `mri.rs`
(`frames_calloc_fails`), fs.core `alloc.rs`.

- **`MRIread`** = `chklc()`, `FileNameFromWildcard(fname, buf)` into `char buf[STRLEN]` (a `strcpy`, then the
  first `glob` path: a name or match of 1,024 bytes or more overruns the stack buffer: FS-249, now naming
  `MRIread`), the progress range split (only `exec_progress_callback` reads it: no callback is set on any default
  path), `mri_read(buf, MRI_VOLUME_TYPE_UNKNOWN, TRUE, -1, -1, mrivector)`, then `MRIremoveNaNs(mri, mri)`.
  `MRIreadEx` the same with `nthframe` as both frames and no progress range. The `mrivector` argument reaches only
  the DICOM loaders (queue item 3.7-14); every caller in the default paths passes `NULL`.
- **`mri_read` with frames -1 returns before `nan_inf_check`**, so `MRIread`'s volume can hold non-finite voxels
  and `MRIremoveNaNs` sees them; `MRIreadEx(name, n >= 0)` goes through the frame selection, whose check refuses a
  float volume with any non-finite voxel (of the whole volume, before the copy), so its `MRIremoveNaNs` never finds
  one.
- **`MRIremoveNaNs`**: `MRIcopy` when the volumes differ (no caller passes two); the loop
  `#pragma omp parallel for if_ROMP(shown_reproducible) reduction(+ : nans)` over x. With
  `ROMP_SUPPORT_ENABLED` off, `if_ROMP(LEVEL)` is `if (ROMP_if_parallel1(LEVEL))`, true for
  `shown_reproducible` at the default `romp_level` (`assume_reproducible`): the loop is parallel on the OpenMP
  threads (libgomp's static schedule: contiguous blocks of x per thread). `static int first` is read and written
  without synchronisation; each thread that meets a non-finite voxel before seeing `first = 0` prints its own line
  (the race FS-841 names; libgomp's static schedule keeps one column within one thread, so the line is the serial
  one whenever the non-finite voxels lie in one column). The count is the reduction (exact, an `int`). Per voxel:
  `MRIgetVoxVal` (a float voxel's bits returned unconverted), `std::isfinite`, `getenv("FS_LEAVE_NANS")` (looked up
  again for each non-finite voxel; the port looks it up once: the environment does not change), `MRIsetVoxVal(...,
  0)`. Only `MRI_FLOAT` voxels can be non-finite through `MRIgetVoxVal` (the integer types' largest values convert
  to finite floats): the port walks float volumes only. The message: `ErrorPrintf(ERROR_BADPARM, "WARNING: %d NaNs
  found in volume %s...\n", nans, mri_src->fname)` (`fname` as `mri_read` copied it).
- Other callers of `MRIremoveNaNs`: `mrisutils.cpp:2089` (`mri_vno`, in place), `mri_normalize.cpp:508`,
  `mri_ms_fitparms.cpp:3074` (in place). Track D's surface library carried a private copy (its curvature reader's
  volume): it can now use fs.io's (the once-per-process flag is `Globals::remove_nans_shown`, shared).
- **The probe** (piece 28): `MRIread` calls `chklc()`, which ends the process without `FREESURFER_HOME`; `fsio`
  sets `FREESURFER_HOME` to a folder that does not exist (with `FS_LICENSE` set it is only copied) and
  `FS_LICENSE` to the machine's licence file unless the environment names one. `chklc` printed nothing and changed
  no compared value (2,010 cases identical).
- **FS-760, the frame records.** `MRI::MRI` allocates `calloc(nframes, 1288)` and then a 4 x 4 matrix per frame
  (`MatrixAlloc_new`: `posix_memalign` of 256 bytes, zeroed, and the frame's pointer written into the record):
  about 1.6 kB of memory written per frame before a voxel is read. The `calloc` fails at once only when the
  product passes what the system gives (Linux's heuristic overcommit refuses an allocation larger than its memory
  and swap): measured with FreeSurfer 8.2.0's `mri_info` on MGH files of one voxel per frame (`validation/probes/
  fs-io/frames_probe.py`, in a 12 GiB memory box): 2,000,000 frames 3,192 MB, exit 0, 1.6 s; 12,000,000 and
  20,000,000 frames killed by the box after 5.6 s (12,261 MB); 449,657,401 frames (579 GB of records) refused at
  once, exit 254, 10 MB. (FreeSurfer 6's `mri_info`, the older install on this machine, used 11 MB for
  20,000,000 frames: the 8.2.0 tree under `oracles/freesurfer-8.2.0/root` is the one measured.) The port's frames cost about 1.36 kB each (a boxed 1,024-byte
  name and an 18-float matrix store): `read_volume` (fs.io's example) 2,000,000 frames 2,719 MB; 12,000,000 killed
  by the box; 20,000,000 and 449,657,401 refused at once (FS-760), 11 MB. The limit (16 GiB of records, as FS-756's
  machine size) is applied before any frame is made, in `Mri::new` and in `get_b_info`'s two tables; a negative
  count stays `calloc`'s own failure (the `size_t` product overflows), without the notice. The incident that found
  it (track D's probe, 2026-11-15): a random MGH header of 449,657,401 frames grew the port past 100 GB, frame by
  frame, where FreeSurfer refuses at once.
- **calloc's zeros** (fs.core `alloc`): FreeSurfer's buffers sized from headers (the voxel chunk, the image
  buffers, matrices) are `calloc`ed: fresh pages, untouched until written. The port's model filled them
  (`try_reserve_exact` then `resize`), so a header asking for a large chunk cost its full size at once; it now asks
  for the memory first and makes the zeros with the allocator's zeroed allocation (`calloc` for large sizes), as
  FreeSurfer. Results unchanged (every hash suite passes). The other header-sized allocations of fs.core, fs.mri,
  fs.io and fs.gca were checked: labels (FS-426), colour tables (FS-191 and the ASCII readers' limit) and the GCA
  reader (FS-756) were already limited; the rest are zero vectors or bounded by a volume already made.

## Part 31: the conformed-size checks and the command lines (relay 36 of track A)

Sources: `utils/mriio.cpp` 305-318 (`mriConformed`), 320-366 (`MRIfindMinSize`), 368-427 (`MRIfindRightSize`),
12134-12143 (`MRIaddCommandLine`); `include/mri.h` 185-200 (`VOL_GEOM`'s defaults), 801-802 (`char
*cmdlines[MAX_CMDS]; int ncmds`). The port: fs.volume `conformed.rs` (beside `getSliceDirection`, which track C
ported into fs.volume's `coords.rs`: fs.io sits below fs.volume), fs.io `mriio.rs` (`mri_add_command_line`).

- `mriConformed`'s `mri->xsize * 10000` is a `float` product (`mulss`) passed to `nint(double)`; the `||` chain
  stops at the first failing size, so only the sizes tested can give FS-12's notice.
- `MRIfindMinSize`: the sizes are widened to `double` for the comparisons and `minsize` is a `double`; the
  official build keeps `(float)minsize`'s conversion (measured: a signalling NaN size `7fa00001` comes back
  `7fe00001`): the port quiets it explicitly rather than through a round trip a compiler may fold (the brief's
  "a float stored through a double"). `nint(fmax / minsize * 10000) / 10000` is an `int` division, then `ceil` of
  an `int` (a no-op).
- `MRIfindRightSize`: `(int)ceil(fmax / conform_size)` (`cvttsd2si`: INT_MIN for NaN and beyond `int`: FS-17,
  INT_MIN then below 256 gives 256 in `reproduce`; the default saturates, NaN to 0 (256) and beyond to `INT_MAX`: a
  conform size of 0 then prints the warning with 2147483647 slices); `(conform_width - 256.) / 256. < 0.1` keeps
  widths up to 281 at 256.
- `MRIaddCommandLine`: `fs::error()` prints and returns; `int i = mri->ncmds++` then `mri->cmdlines[i] = calloc(...)`
  with `i = 1000` writes the 8-byte pointer over `ncmds` and the 4 bytes after it (FS-842); from then on the count is
  the pointer's low 32 bits (a heap address), so the next call writes at that index and `mghWrite` walks that many
  lines. 39 programs call it on the volume they write (recon-all's every step): a volume would need 1,000 steps
  first.
- The probe's `acl` builds each line as `line + std::to_string(i)` (a `std::string`, which may hold a NUL: `strcpy`
  stops there).

## Part 32: MRIreorder, the selective-average headers, LabelRemoveOverlap (relay 37 of track A)

Sources: `utils/mriio.cpp` 11570-11616 (`MRIreorderVox2RAS`), 11618-11842 (`MRIreorder`); `utils/selxavgio.cpp`
(the six functions; `dump_sxadat` and `free_sxadat` are declared in `include/selxavgio.h` and defined nowhere);
`utils/label.cpp` 722-736 (`LabelRemoveOverlap`). The port: fs.io `reorder.rs`, `selxavgio.rs`, `label.rs`.

- **Callers.** `MRIreorder`: `mri_convert.cpp` 3464 (`-r`/`--reorder`, `get_ints` with `atoi`-like parsing, no check
  of its own), `mri.cpp` 15633 (`MRIconformSliceOrder`, numbers always ±1..3 from the largest cosine per column),
  `mri2.cpp` 6331-6337 (`QuadEulerCharChangeCheckReorder`, a self-test), `mri_robust_register/Registration.cpp`
  3471, 3506, 3634 (from `MRIconformSliceOrder`-like logic). Every caller passes `mri_dst = NULL`: the given
  destination's paths (FS-844, FS-845, the extent checks) are library-only. `selxavgio`: `mrisurf_mri.cpp` 4858
  (`if (0 && is_sxa_volume(srcvalfile))`, folded away by the compiler) and `attic/mri_vol2roi` (not built): no
  program of 8.2.0 reaches them.
- **FS-843.** `abs(xdim) * abs(ydim) * abs(zdim) != 6 || abs(xdim) + abs(ydim) + abs(zdim) != 6` is `int` arithmetic
  (`imul`, wrapping in practice; `abs(INT_MIN)` is `INT_MIN`). For an odd `a`, `|b| + |c| = 6 - a` and `|b||c| =
  6 a^-1` (mod 2^32) is a quadratic whose discriminant is 1 mod 8, so a square: solutions with `|b|, |c| < 2^31`
  exist for most odd `a` (`validation/probes/fs-io/reorder_triples.py`: (99577, 2147399842, 2147467883), (106555,
  2147423458, 2147437289), signs free). `dstdims[abs(xdim) - 1]` then writes 4 bytes about 8 GB past a stack array: official
  `mri_convert -r 99577 2147399842 2147467883 v.mgh out` and `-r 106555 -2147423458 2147437289` end with SIGSEGV
  (139; their buffered standard output lost); `-r -2147483648 1 3` prints the message (the product wraps to 2^31).
  Rule B (no sense in such numbers): refused with FreeSurfer's message by default; `reproduce` ends with 139. No
  caller can reach it but `mri_convert -r` (and `MRIreorderVox2RAS`, `Q->rptr[k][abs(dim)]`, called only from
  `MRIreorder`, after the check: the port refuses such numbers there too).
- **The geometry.** `MRIreorderVox2RAS` is called before the destination's extent checks, so a given destination
  that fails them keeps the new geometry (`MRIsetVox2RASFromMatrix` compares the matrix's column lengths with the
  destination's own sizes: a destination of other sizes prints the shear warning). `Q->rptr[k][4] = extent - 1` is
  an `int` stored as `float`. `MatrixPrint(stdout, MatrixInverse(Q, NULL))` leaks the inverse (no effect).
- **The voxels.** The loop's `switch (mri_src->type)` uses the source's macros on the destination
  (`MRISseq_vox(mri_dst, ...)` = `((short *)mri_dst->slices[zd + f * dst->depth][yd]) + xd`): with a destination of
  another type the row starts are the destination's and the column step the source's (FS-845); with fewer frames
  `slices[zd + f * depth]` reads past the slice table (FS-844: `depth * nframes` pointers). The unsupported-type error
  comes at the first voxel, inside the loops (a volume without voxels returns before it); `errno = 0` before each
  `ErrorReturn`. `exec_progress_callback` has no callback on any path. A float voxel is copied by `movss` (its bits
  kept): the port copies bytes.
- **FS-846.** `char tmpstr[1000]` with `sprintf(tmpstr, "%s.dat", stem)` in `sv_sxadat_by_stem`,
  `ld_sxadat_from_stem` and `is_sxa_volume`.
- **FS-847.** `SXADAT` on x86-64: `version` 0, `TR` 4, `TER` 8, `TimeWindow` 12, `TPreStim` 16, `Nc` 20, `Nnnc` 24,
  `Nh` 28, `DOF` 32, padding 36, `npercond` 40, `nruns` 48 ... `GammaFit` 84, `gfDelta[10]` 88, `gfTau[10]` 128,
  `NullCondId` 168, padding 172, `SumXtX` 176, `hCovMtx` 184, `nNoiseAC` 192, padding 196, `CondIdMap` 200, size 208
  (`calloc(1, sizeof(SXADAT))`). The deltas' loop writes `88 + 4k`, the taus' `128 + 4k`: places 0-29 after
  `gfDelta` are the header's; `NullCondId` is read after both loops, the pointers `SumXtX` (always), `hCovMtx` and
  `CondIdMap` (version not 1) are set after; `nNoiseAC` (read before) keeps a tau's bits. Past `GammaFit` 20 the taus
  are written past the 208 bytes (glibc's chunk has 8 more usable bytes, then the next chunk's size field). Rule A
  (a header with more gamma functions makes sense): every value kept by default.
- **FS-848.** `Nch = Nh * Nnnc` and `calloc(Nch * Nch, sizeof(float))` are `int`: for `Nch` above 46,340 the
  size wraps (negative: `calloc` fails, `NULL`; positive: a smaller list), while the loops `for r < Nch, c < Nch` run
  `Nch^2` times (10^10 for `Nch` 100,000: minutes of `fscanf` calls that fail at the end of the file); a number read
  is stored at `SumXtX[n]` (`n` an `int` too). In the probe's child (1 GiB of address space) the official run crashes
  (SIGSEGV) or hits the 5-second limit. `sxa_framepower`'s `2 * Nc * Nh` likewise: for positive `Nc`, `Nh` past
  2^30 its writes begin at `NULL` or run past the list. Rule B: refused by default.
- **FS-849.** `sv_sxadat` loops over `Nc`, `GammaFit` and `Nch x Nch` without looking at the lists: a header made by
  hand (as `mri_vol2roi` changes `nrows`, `ncols` before saving one) whose lists are shorter is read past.
- **The file left open.** `ld_sxadat` returns without `fclose` when the version is missing or 1, `sv_sxadat` when
  the version is 1 (its buffered bytes reach the file at `exit`: the probe calls `fflush(NULL)` before reading the
  file back). No result changes: not a defect.
- **The scanf errno on a folder.** `fopen(<folder>, "r")` succeeds on Linux and every read fails with `EISDIR`;
  glibc's `vfscanf` eats white space with `errno` set to 0 and saves `errno` after the failed `getc` as the value
  every later `inchar` restores (`inchar_errno`), so a call on a folder ends with `errno` 21 (the probe's `sxl` of a
  folder `w/d.dat`: official `errno` 21; the port gave 0 until `cscan::Stream::read_error`). Only readers that scan a
  folder see it.
- **FS-850.** `vno == area2->lv[n2].vno` with -1 on both sides. `mri_cor2label` gives every point a vertex when it
  has a surface (`lb->lv[nlabel].vno = nth`; -1 only without one), and `--ring` needs the surface; `mri_label2label`'s
  target labels are surface labels: no program reaches the case. Rule C (kept).
- **Measured.** Piece 30 seeds 7, 13 and 21 (1,100 cases each): `reproduce` identical on 970, 949 and 961 compared,
  130, 151 and 139 skipped, 0 different; `fix` differs only with notices (FS-01, FS-847). The light run (seed 1, 4,800 portable cases):
  4,357 identical (46 with memory digits), 324 SKIP, 119 VARY, 0 different.

## Part 33: GCA morphs read as volumes (relay 38 of track A)

Sources: `utils/mriio.cpp` 656-692 (`mri_read`'s `MGH_MORPH` branch); `utils/gcamorph.cpp` 74 (`GCAM_VERSION`), 235
(`GCAMN_SUB`), 1110-1150 (`GCAMread`), 1152-1156 (`__warpfieldRead`), 1158-1317 (`__m3zRead`), 1319-1381
(`GCAMalloc`), 1684-1718 (`GCAMfree`, `GCAMfreeContents`), 3460-3702 (`gcamComputeMetricProperties`), 7501-7645
(`GCAMinvert`), 7797-7922 (`GCAMwriteMRI`), 9330-9363 (`GCAMstoreMetricProperties`, `GCAMcomputeOriginalProperties`),
9365-9500 (`GCAMcopyNodePositions`), 10524-10594 (`GCAMmorphFieldFromAtlas`), 11184-11261 (`GCAMrasToVox`),
15494-15549 (`GCAMwriteWarpToMRI`); `utils/warpfield.cpp` 412-566 (`Warpfield::read`); `include/gcamorph.h` (the
node, the structure, the field numbers 0-24, the validity and position constants); `include/mri.h` 562-608
(`VOL_GEOM::read(znzFile, niftiheaderext = false, shearless = true)`), 793-813 (the morph members of `MRI`);
`utils/mri.cpp` 9573-9670 (`MRIinterpolateIntoVolume[Frame]`); `utils/gca.cpp` 9156-10015 (`cma_label_to_name`);
`utils/mrinorm.cpp` 1761, 1922, 2074, 2154, 2224, 2453, 2497, 2577 (the Voronoi diagram's and the soap bubble's
`Gdiag` lines). The port: fs.gca `gcam.rs` (registered with fs.io through `upper.rs`'s `read_morph`, as `readGCA`
is), `cma_names.rs` (generated: `validation/probes/fs-gcam/cma_names.py`); fs.volume `interpolate_into.rs`; the
`Gdiag` lines in fs.filter's `norm.rs`; `larmorx_core::math::log10f_glibc`.

- **`mri_convert` does not read a morph through `mri_read`.** `mri_convert.cpp` 1927-1941: an input of type
  `MGH_MORPH` is read with `GCAMread` and written with `GCAMwrite` (an `.mgz` output: `Warpfield::convert`,
  `[INFO] Warpfield::convert(): ...` lines), then `exit(0)`. `mri_read`'s branch is reached by programs that read a
  morph as a volume (`MRIread`, `MRIreadHeader`: `mri_info <m3z>`), and by the probe's `mrd`. The recorded heads'
  morphs were compared through the probe (absolute names).
- **The extra metric pass.** `GCAMcomputeOriginalProperties` calls `gcamComputeMetricProperties` and then
  `GCAMstoreMetricProperties`, which computes them again: four passes in `GCAMread` (two on the original positions,
  two on the current ones), three more for a RAS morph. The results do not change between passes; `SHOW_NEG`'s lines
  do (the port's first version made three passes: piece 31's `SHOW_NEG` cases printed each original-position line
  once where FreeSurfer prints it twice).
- **`SHOW_NEG` (FS-852).** `#pragma omp parallel for ... schedule(static, 1)` over x with per-thread counters
  (`gcam_neg_counter[tid]`) summed after the loop: `gcam->neg` is 0 throughout, so the `gcam->neg == 0 &&
  getenv("SHOW_NEG")` test passes for every negative node (meant, by its look, for the first only; kept, rule C), and
  the lines come in the threads' order (x = t, t + n, ... per thread). The probe runs one thread: x-major.
- **`width < 4`.** A `static bool reported` per call site (gcamorph.cpp 2627, 3512, 6436): the line once per process
  for each; `__FILE__` the official build's root (`larmorx_freesurfer_core::diag::BUILD_ROOT`, which the unit
  oracle's build keeps through its prefix map), `__LINE__` the line of the `__LINE__` token (3513, measured).
- **`GCAMwriteMRI`'s logarithms.** `d` is a `float`; in C++ `log10(fabs(d))` and `log(d)` resolve to the `float`
  overloads: the object code (`gcamorph.cpp.o`) has two relocations to `log10f` and one to `logf` in `GCAMwriteMRI`,
  `fabs` inlined (`andps`). The port's first version took the `double` functions: piece 31's frame-21 cases differed in
  the last bit. glibc 2.35's `log10f` is fdlibm's `e_log10f.c` over `__ieee754_logf` (the FMA build of Arm's `logf`
  on this machine, `sysdeps/x86_64/fpu/multiarch/e_logf.c`'s alias) behind the SVID wrapper (`log10f@@GLIBC_2.2.5`):
  `larmorx_core::math::log10f_glibc`, all 2^32 inputs identical to the system's (`validation/investigations/
  glibc-maths/result-float-2026-11-16.json`). `logf` there is `logf@@GLIBC_2.27` (a program linked against 2.35).
- **`GCAMalloc` (FS-851).** `calloc(width, 8)`, per x `calloc(height, 8)`, per row `calloc(depth, 264)`
  (`sizeof(GCA_MORPH_NODE)` on x86-64: `char invalid` + `int label`, 15 `double`s, 4 `int`s, `float prior`, `GC1D
  *gc`, 13 `float`s, `int status`, 4 `float`s, 2 `double`s, `float target_dist`, padded to 8), every node written
  (`origx = x`, ...) right after its row's `calloc`: the memory is touched as it is allocated, so past the machine's
  memory the outcome is the machine's (overcommit: the process is killed or a `calloc` fails, `ErrorExit`). A negative
  size is a `calloc` of a wrapped `size_t`: `NULL` at once, FreeSurfer's message (`ErrorExit` prints `errno`'s
  `Cannot allocate memory` first), status 254. In the probe's child (1 GiB of address space) a grid of 2,000 x 2,000 x
  1,000 fails inside the loops at an address-space-dependent row. 128 x 128 x 128 nodes: 553 MB (`mri_info` of a head's
  morph: 534 MiB peak; the port: 524 MiB, its node 248 bytes).
- **The tags.** `znzTAGreadStart(file, &len, TAG_MGH_XFORM)`: tag 31 is returned with length 0, then
  `znzReadMatrix` reads a tag of its own (the writer's `znzWriteMatrix(file, m, 0)`: tag 0, a 64-bit length 1,600) and
  the text; `TAG_GCAMORPH_GEOM`, `_TYPE`, `_LABELS` have no length in `znzTAGreadStart`; any other tag's length is
  read and its data not skipped (the switch has no default): the data's bytes become tags. `__m3zWrite` writes only
  those four tags, so FreeSurfer's own files never meet this (kept, rule C). The node loop reads `width * height *
  depth` nodes whatever the file holds; a cut file gives `freadFloat: fread failed` at every float read (six per
  node) and memory contents (FS-167).
- **Damaged compressed data (FS-854).** zlib's `gz_decomp` returns -1 on `Z_DATA_ERROR` before it updates the
  output it made (`state->x.have`): the 16 KiB piece in which inflate meets the damage is lost whole. A small `.m3z`
  is inflated in the first piece, so its version read fails (memory contents: `invalid version #
  -84738284731288386897617700092871966720.000` in the probe, 0 in the port, compared apart). A morph whose damage lies
  beyond its nodes' pieces reaches the tag loop with every read failing and `znzeof` false: the tag is
  `znzreadInt`'s slot (the number read before it), so the loop never ends or ends as that number decides; a 20 x 20 x
  20 morph with 8,000 labels and a damaged CRC gave a volume in the probe (the slot ended it), as the port's
  `reproduce` does.
- **`Warpfield::read` (FS-855).** `MRI`'s `VOL_GEOM gcamorph_image_vg, gcamorph_atlas_vg` are default-initialised
  (`VOL_GEOM() {}`: `valid`, `width`, `height`, `depth` indeterminate; the rest have initialisers): an `.mgz` warp
  without tag 10/15 gives the morph geometries of memory contents, which the RAS formats (`get_RAS2Vox(0, true)`,
  `get_Vox2RAS`) and the node-coordinate frames (`MRIalloc(gcam->image.width, ...)`) use. The probe's case of an
  image of width 0 (from such a warp) crashed (SIGSEGV) after the `MRI::Shape` lines. `__warpmap` is never freed.
- **The node-coordinate frames.** `GCAMmorphFieldFromAtlas` calls `GCAMwriteMRI` (its volume never freed), frees
  any inverse and rebuilds it: `GCAMinvert` on an image-sized template, `MRIinterpolateIntoVolume` into `float`
  volumes, then `MRIbuildVoronoiDiagram(xind, ctrl, xind)` (source and destination the same volume: the source is
  read only at the control voxels before they are written, so a copy as source gives the same values) and
  `MRIsoapBubble(xind, ctrl, xind, 50, 1)`. Without a geometry tag the image is `initVolGeom`'s 256 x 256 x 256:
  FreeSurfer's soap bubble then takes minutes (the probe's 5-second limit ends it; piece 31 gives those frames a
  small valid image). The `Gdiag` lines of the Voronoi diagram (`Voronoi: <n> voxels assigned, <r> remaining, <v>
  visited.`, six spaces more for shorts, a newline after the loop) and of the soap bubble (`soap bubble iteration <i>
  of <n>` on standard error, `iter <i>: max change <c>` on standard output for floats) were missing from fs.filter:
  added (track D's file). `DIAG_WRITE` writes `xi.mgz`, `c.mgz`, `xis.mgz`, `yi.mgz`, `zi.mgz` and `ctrl.mgh` into the
  working folder (the port writes the first five; `ctrl.mgh` needs fs.io, which fs.filter does not link).
- **What the probe measured (piece 31).** Seeds 7, 13 and 21 (816 piece-31 cases each): `reproduce` identical on every
  compared case (592, 584, 596), 37 skipped (FS-851, FS-855, FS-854 by default), 639 compared apart (FS-167, most of
  them identical: unknown tags whose data is read as a labels tag past the file's end, cut files, damaged streams); 0
  different; `fix` differs only with notices. The six recorded heads' `talairach.m3z` (classic recipe), frames none,
  0, 3-6, 13-24 through `mrd`: 108 of 108 identical in both modes.

## Part 34: TRANSFORM, the GCA morph writer, the warp format change, JPEG images (relay 39 of track A)

Sources: `include/transform.h` 62-70 (`TRANSFORM`), 141-150 (the types); `utils/transform.cpp` 411-424
(`TransformCopyVolGeomToMRI`), 2126-2175 (`TransformRead`), 2177-2201 (`TransformFree`), 2209-2291
(`TransformSample`), 2292-2362 (`TransformSampleReal`), 2365-2443 (`TransformSampleReal2`), 2449-2516
(`TransformSampleInverse`), 2518-2564 (`TransformSampleInverseFloat`), 2566-2606 (`TransformSampleInverseVoxel`),
2608-2658 (`TransformAlloc`, `TransformSwapInverse`, `TransformInvert`), 4553-4578 (`TransformSampleDirection`),
4793-4842 (the geometry getters and setters), 4877-4901 (`TransformSourceVoxelToAtlas`); `utils/gcamorph.cpp` 352-363
(`GCAMwrite`), 365-372 (`__warpfieldWrite`), 374-454 (`__m3zWrite`), 1383-1393 (`GCAMinitVolGeom`), 1417-1679
(`GCAMinit`), 5236-5330 (`boundsCheckf`, `GCAMsampleMorph`), 15111-15178 (`GCAMreadWarpFromMRI`);
`utils/warpfield.cpp` 41-74 (the constructors), 132-236 (`Warpfield::convert`), 567-585 (`Warpfield::write`), 590-655
(`setWarp`), 659-951 (`changeFormat` and its four `__changeFormatFrom_*`); `include/warpfield.h` (the formats, the
defaults `ABS_CRS` and `doGCAMsampleMorph = 0`); `utils/mriio.cpp` 1179-1190 (`MRIwriteType`'s `MGH_MORPH` branch),
9647-9661 (`niiWrite`'s warp branch); `utils/imageio.cpp` 119-131 (`ImageWrite`), 147-169 (`ImageFWrite`'s dispatch),
1687-1721 (`JPEGReadImage`), 1744-1781 (`JPEGWriteImage`); `mri_convert/mri_convert.cpp` 1927-1941. The port: fs.gca
`transform.rs`, `gcam_write.rs` (registered with fs.io through `upper.rs`'s new `write_morph`); fs.io `warpfield.rs`,
`imageio.rs`'s JPEG functions over `larmorx_io::jpeg` (track C's).

- **`MRIwriteType`'s branch ignores `GCAMwrite` (FS-856).** `GCAMwrite(gcam, fname);` is a statement: `error` stays
  `NO_ERROR`. `__warpfieldWrite` returns 0 whatever `Warpfield::write` returned, and `GCAMwrite` returns
  `ERROR_BADPARM` without a message for a name of another format (`mri_identify` gives the name's type: `.img` is
  ANALYZE). So a failed open (`GCAMwrite(<f>): could not open file`), a failed warp write (`ERROR:
  Warpfield::write(<f>)`) and a name `GCAMwrite` does not write all return 0 to `MRIwrite`'s caller (`mri_convert`
  then exits 0). Rule A: by default the writer's status, with a message for the silent case; `reproduce` 0. The
  morph writer's name check is `strstr(fname, ".m3z")` (case-sensitive, anywhere: `a.m3z.m3d` is compressed, `O.M3Z`
  is not), while `mri_identify` lower-cases the extension: an `O.M3Z` file is a plain morph under an `.m3z` name
  (FreeSurfer's reader, which compresses by the same test, reads it back; kept).
- **`GCAMinit` without an atlas.** `TransformAlloc(LINEAR_VOX_TO_VOX, mri_image)` is `LTAalloc(1, mri)`: its centre
  comes from `MRIboundingBox(mri, 70, ...)` over the three-frame volume (unused here). The `|| 1  // ALWAYS!!` test
  makes every node valid with `ox = m_L (x, y, z, 1)` (`float` product: the identity, so `ox = x`); `label`, `n` and
  `prior` stay as `GCAMalloc` left them (0). `gcam->spacing = 1` is set after the node loop; the inverse index volumes
  (`MRIalloc`, not `MRIcopyHeader`: the default geometry) hold `TransformSample(x, y, z) / spacing`. None of this
  reaches the file but `origx`..`z` and the affine (the identity: `det` 1); the metric passes do print (the `width:<w>
  too small for parallelism` line, `SHOW_NEG`). `GCAMreadWarpFromMRI(gcam, mri, 1)` always meets the same dims here
  (the morph is made with the volume's), so its trilinear branch is reached only by other callers (`mri_convert`'s
  `-at` of a morph output, 2022-2031): ported for them.
- **`Warpfield::convert` precomputes and leaks.** `gcam->image.get_RAS2Vox()` (`MatrixInverse` of `get_Vox2RAS(0,
  false)`, its argument leaked) and the three others are computed for every conversion, used only by the RAS formats;
  the four 4 x 1 matrices allocated at the top are never used (`setWarp` allocates its own four per voxel: 4 x 128^3
  allocations for a head). `doGCAMsampleMorph` is 0 on this path (the default): each atlas voxel takes the node of the
  same index ("this will work only if gcam and gcam->atlas have the same size"); the morph's grid, not the atlas's
  size, sets the volume's extent.
- **`niiWrite` changes the caller's volume.** `Warpfield *warp = new Warpfield(mri); warp->changeFormat(DISP_RAS)`:
  the constructor keeps `__warpmap = mri` with `__freewarpmap = false`, and `changeFormat` rewrites the volume's three
  frames and its `warpFieldFormat` in place; the object is leaked (never deleted, so the volume is never freed by
  it). After `MRIwrite(<warp>, x.nii)` the volume in memory holds RAS displacements (kept, rule C: no caller reads it
  after the write; the probe prints the volume's voxels after the write and they agree). The constructor's matrices
  use the shears (`get_RAS2Vox(0, true)`), `convert`'s do not (`get_Vox2RAS()`): the same file written as `.mgz` in
  format 3 and as `.nii` from format 0 can differ in the last bits for sheared geometries (kept, rule C: FreeSurfer's
  output).
- **`TransformSampleReal`'s rounding (FS-862).** `xv` is clamped to `[0, extent - 1]` as a `float`, then `xi =
  nint(xv)` is used unclamped: a point with `extent - 0.5 <= xv < extent` is not clamped (only `xv >= extent` is)
  and rounds to `extent`. `MRIgetVoxVal` checks only negative indices (FS-52): a column past the row reads
  the next row's first voxel, a slice past the last reads past the buffer (FS-53). `TransformSample` clamps its `xi`
  (its `nint` values are overwritten by the trilinear samples anyway). Measured: piece 32 seed 7, one case (z = 1.5 on
  a depth of 2: the official probe printed `0000b85e 34b23430 0000b85e`, memory). Rule A: the last voxel by default.
- **`TransformSampleInverse`'s division (FS-857, FS-861).** `nint(xv / gcam->spacing)` is `int / int` (truncating
  towards 0), converted to `double` for `nint`: no rounding happens; `spacing` 0 is `SIGFPE`. An `.m3z` keeps its
  spacing 0 (`GCAMread` turns only a warp volume's 0 into 1). A grid of 0 nodes: `xn = width - 1 = -1`, then `xn < 0`
  makes it 0: `nodes[0][0][0]` of an empty table.
- **`TransformRead` of a linear file of type 11 (FS-858).** `ltaReadFileEx` takes any `type = <n>`; `TransformRead`
  sets `trans->type = lta->type`, so 11 makes every `transform->type == MORPH_3D_TYPE` test take the `LTA` as a
  `GCA_MORPH` (`TransformFree` calls `GCAMfree` on it). A file with `nxforms = 0` (FS-859) is read (`LTAalloc(0)`:
  `calloc(0, ...)`) and every use reads `xforms[0]` past it.
- **`TransformSample`'s statics.** `v_input`, `v_canon` (and an unused `m_L_inv`) are allocated once per function and
  process; the input vector's fourth element stays 1 and the output's is overwritten by each product: no state between
  calls. `LTAchangeType` converts the array in place: the `Converting to LTA type ...` lines once per array.
- **JPEG.** `JPEGReadImage` creates the decompressor before `fopen` (nothing printed by that), reads through
  `jpeg_stdio_src`, sets `out_color_space` twice (grey, then RGB), and allocates the image after
  `jpeg_start_decompress` (the port reads the header silently first to size the image; the messages are the
  decompression's). IJG's `error_exit` is the standard one (`exit(EXIT_FAILURE)`). `ImageWrite` opens `fname` with
  `"wb"` before `ImageFWrite`, and `JPEGWriteImage` opens the unpacked name again: two handles on the same file when
  the name has no frame suffix (the outer one writes nothing). `ImageFWrite`'s `default:` sits before `case
  JPEG_IMAGE:`: MATLAB, PBM and HIPS-less names of any other type write JPEG files. `JPEGReadHeader` is reached only
  through `ImageReadHeader`/`ImageFReadHeader`, which no FreeSurfer 8.2.0 program calls (not ported).
- **What the probe measured (piece 32).** Seeds 7 and 13 (1,200 piece-32 cases each, `m3w`, `gcw`, `trs`):
  `reproduce` identical on every compared case (958 and 945), 58 and 79 skipped (FS-851, FS-855, FS-857 to FS-861,
  FS-58), 184 and 176 compared apart (FS-167, FS-49, FS-53), 0 different; `fix` differs only with notices. Two
  `trs` cases with `FS_SKIP_TAGS` and an inverse took the official probe past its 5 seconds (the image then is
  `initVolGeom`'s 256 x 256 x 256 and the soap bubble runs on it): the generator leaves `FS_SKIP_TAGS` out of the cases
  that invert. The six recorded heads (`gcw`): 30 of 30 identical in both modes; their `.m3d` outputs (75 MiB) passed
  the official probe's 64 MiB file limit (`SIGXFSZ`), their stream being the `.m3z`'s. JPEG (piece 23, real files):
  seed 13's 54 JPEG reads identical (21 decoded, 33 IJG errors).

## Part 35: TIFF images (relay 40 of track A)

Sources: `utils/imageio.cpp` 59-81 (`TiffDirectoryInfo`, `FS_TIFF_DEBUG`), 147-169 (`ImageFWrite`), 459-470
(`ImageRead`'s TIFF branch), 762-971 (`TiffReadImage`), 974-1024 (`TiffReadImageDirectory`), 1027-1145
(`TiffReadStrippedImage`), 1154-1229 (`TiffReadDirectoryInfo`), 1239-1325 (`TiffReadTiledImage`), 1397-1494
(`TiffWriteImage`); `utils/image.cpp` 65-77, 104-129 (`ImageAlloc`, `ImageAllocBuffer`); `utils/mriio.cpp` 785-794.
The port: fs.io `imageio_tiff.rs` over track C's `larmorx_io::tiff` (used as it is).

- **The page table (FS-863).** `TiffDirectoryInfo tiffdirectoryinfo[nframe]` is a VLA sized by
  `TIFFNumberOfDirectories`, which stops before a directory whose next-link cannot be read, while
  `TiffReadDirectoryInfo`'s `do { ... } while (TIFFReadDirectory(tif))` reads that directory too (3.6.1's
  `TIFFReadDirectory` takes an unreadable link as 0): one entry is written past the VLA. A directory that
  `TIFFReadDirectory` fails on ends the loop: its entry and the later ones are never written, yet
  `TiffReadImageDirectory` reads `tiffdirectoryinfo[i]` for every `i < nframe` (the frame index) and
  `tiffdirectoryinfo[nframe].is_tiled`. The port keeps every page it reads; by default frames outside the pages read
  are refused (FS-864); `reproduce` stops at the first entry FreeSurfer would take from its stack (the rest of the
  image zeros), noted; the probe does not compare those cases.
- **The frame range (FS-864).** `end_frame` is `nframe` when below 0, else `end_frame + 1`, never compared with the
  pages; `nframe_toread = end_frame - frame0` can be 0 (an image of no frames: `ImageAlloc` with `nframes` 0 gives an
  image with a buffer of `imagebufsize` 0 bytes... falling back to `sizeimage * 0`: `hcalloc(0)`), negative
  (`sizeimage * num_frame` wraps: `hcalloc` fails, `ImageAlloc: could not allocate` with `Gerror`), or larger than the
  pages (entries never written). `TIFFSetDirectory(tif, frame0)` (a `uint16`: frame 65,536 is page 0) is not checked:
  past the last page it leaves the last page read by the counting pass current (3.6.1 returns before freeing the
  directory when `tif_nextdiroff` is 0), so the fields are that page's.
- **`int` variables of `uint16` fields (FS-867).** `int planar_config` (in `TiffReadDirectoryInfo`'s loop and in
  `TiffReadImageDirectory`) and `int fillorder` (`TiffReadStrippedImage`) receive `TIFFGetFieldDefaulted`'s 2-byte
  writes: the upper bytes are the stack slot's. Measured with hand-made files (`validation/probes/fs-io/tiff_hand_cases.py`): one single-page
  file of separate planes is read as contiguous planes (the comparison with `PLANARCONFIG_SEPARATE` fails) through
  `mrd` without a frame, and refused (`PLANARCONFIG_SEPARATE unsupported`) through `mrd` of `name#0` and with `Gdiag`
  0x10000000: the same function, other stack contents. A second page of separate planes after a contiguous one was
  refused on every path tried. The port compares the 16-bit value (both modes; `reproduce` takes the upper bytes as
  0, noted where they decide); the probe compares these cases apart.
- **The error code as a size (FS-868).** `TiffReadDirectoryInfo` returns `unsigned long` and
  `ErrorReturn(ERROR_UNSUPPORTED, ...)` returns -3: `imagebufsize` is 2^64 - 3. `ImageAllocBuffer`'s `hcalloc` fails
  (`errno` ENOMEM: `error: Cannot allocate memory` before the message) and `ImageAlloc` exits with `Gerror`, -3
  (status 253), unless the image's `sizeimage` is 0 (no buffer is allocated: the program goes on). The entry of the
  failing page holds only `is_tiled`.
- **Page offsets (FS-869).** `sizeimage = width * height * nsamples * (bits_per_sample / 8)` in `unsigned long`: 0 for
  1-bit pages (and 2- and 4-bit), so every 1-bit page lands at offset 0 (the first frame) and the later frames stay
  zero; 4-sample pages count 4 bytes a pixel while the image holds 3. `imagebufsize` is the sum of those sizes, used
  as the buffer's size when not 0; `ImageAllocBuffer` then clears `sizeimage * num_frame` bytes whatever it allocated
  (FS-405: past a smaller buffer, the heap; one generated case crashed later in `malloc`). The size check
  (`pages have different image size`) runs over the selected pages before the current one only: two pages never
  compare; the third is compared with the second. Pages of equal byte size but another shape pass and are read with
  their own width into the first page's rows (one hand case: `free(): invalid next size`, status 134).
- **1-bit rows (FS-866).** libtiff 3.6.1's `TIFFFillStrip` reverses the raw bytes when the file's fill order is not
  the handle's (`FILLORDER_MSB2LSB`), so decoded rows are high bit first; FreeSurfer's unpacking then reads them low
  bit first for `fillorder == FILLORDER_LSB2MSB` (when FS-867's upper bytes are 0): measured, a file with fill order 2
  gives FreeSurfer the same pixels as the same bytes with fill order 1. The unpacking writes `8 * scanlinesize`
  pixels from column 0 of row `index` (`IMAGEpix(I_tmp, col + bit, index)`): the pixels past the width land in row
  `index + 1` (top-left: the row read just before, overwritten; bottom-left: the next row, overwritten by its own
  read) and, for the image's last row, past the buffer (the probe skips those, FS-865). `bitmap` is a copy of the
  decoded row (`memmove(bitmap, buf, scanlinesize)`).
- **4-sample rows.** `ipix = calloc(scanlinesize)` gets the decoded row; the copy reads `4 * width` bytes of it (past
  it for fewer than 8 bits a sample: FS-865) and frees `buf` (the same pointer).
- **Tiles (FS-870, FS-871).** `num_tile_x = width / tile_width + 1` is the tiles per row only when the width is not a
  multiple of the tile width; the placement `ntiles_read % num_tile_x` then misplaces the tiles after the first row:
  measured, a 32 x 32 RGB image in tiles of 16 reads differently from its true pixels, a 40 x 20 image correctly
  (FreeSurfer's outputs equal the port's `reproduce`). `IMAGERGBpix` (3 bytes a pixel) for every layout: grey tiles
  land three times too far (past the image: FS-865); `tile_bytes_per_row = tile_width * nsamples * (bits / 8)` is 0
  for 1-bit tiles (zeros, the loop ends at the image's height) and copies 4-byte pixels of RGBA tiles into 3-byte
  rows. `TIFFReadTile`'s -1 becomes `bytes_left_tilebuf = 2^64 - 1`: the copies read past `tilebuf`. A tile width of 0
  divides by zero; a length of 0 never ends the `y` loop; a tile size that `calloc` refuses gives `TIFFReadTile` a
  null buffer. Orientation is ignored (always `height - im_idx_height - 1`). The default: the tiles per row
  `ceil(width / tile_width)`, the image's pixel size, the orientation as for strips, a failed tile ends the page with
  a message as a failed scanline does; `reproduce` FreeSurfer's placement with bounds-checked copies.
- **Unset fields (FS-873).** `photometric` and `compression` have no default in 3.6.1's `TIFFVGetFieldDefaulted`
  (`COMPRESSION` is set by `TIFFDefaultDirectory` for every directory read, so only a failed directory lacks it):
  printed only with `DIAG_VERBOSE`. `width` and `height` lack a value only for a directory that failed to read
  (`frame0` at or past the failing page). The `switch` on `photometricInt`/`compressionInt` (the `short` promoted):
  `PHOTOMETRIC_LOGL` (32844), `PHOTOMETRIC_LOGLUV` and `COMPRESSION_PACKBITS` (32773) never match.
- **An image of no pixels.** A width of 0 gives `sizeimage` 0: `ImageAllocBuffer` allocates nothing (`I->image`
  NULL) and the rows are read into `NULL + offset`; zlib's `inflate` refuses a null `next_out` (`Z_STREAM_ERROR`, its
  `msg` NULL: `ZIPDecode: <name>: zlib error: (null).`, then FreeSurfer's `TIFFReadScanline returned error`).
  Measured: a 0 x 2 volume written as TIFF (`ZIPEncode: <name>: Encoder error: buffer error.` on both sides) and read
  back. The port cannot give libtiff a null buffer (track C's API takes slices): it reads empty rows, noted (FS-865,
  not compared).
- **`TiffWriteImage` (FS-874).** `sample_format` is set first, then `TIFFSetField(out, TIFFTAG_SAMPLEFORMAT,
  SAMPLEFORMAT_INT)` again: every file says signed integers (bytes and floats alike). `MRItoImage` gives bytes, ints
  and floats only (the `PFSHORT`, `PFDOUBLE` and default branches are unreachable from `MRIwriteType`); it takes the
  volume's first frame (one page). The failed paths return without `TIFFClose` (the handle leaks; nothing is
  flushed); `ImageFWrite` ignores the result (FS-731). The resolution: `(double)nint(2.54 * 10.0 / I->xsize)` when
  `!FZERO(I->xsize)`.
- **Other facts.** `FS_TIFF_DEBUG` is a file-level `static bool`, set by `TiffReadImage` when the variable is in the
  environment and never cleared (fs.core's `Globals::fs_tiff_debug`). The multi-threaded page loop is `#if 0`;
  `FS_IMAGEREAD_NTHREADS` is read by `mri_read` (`atoi`) and changes nothing. `I->sizepix` is overwritten with `100 /
  res` or `2.54 / res` (pixels, not bytes: nothing reads it afterwards). libtiff cuts file names to 100 bytes in some
  messages: the port names the file by its path joined to the program's directory (the probe's example now runs in a
  short temporary folder); an open taking FreeSurfer's name beside the path would remove the difference (asked of
  track C).
- **What the probe measured (piece 23).** Seeds 7 and 13 (1,200 piece-23 cases each): `reproduce` identical on every
  compared case (877 and 867), 118 and 131 skipped, 205 and 202 compared apart, 0 different; `fix` differs only with
  notices. 16 hand-made files (`validation/probes/fs-io/tiff_hand_cases.py`): `reproduce` identical but the FS-867 file (memory contents) and the different-shape pages
  (FS-865: FreeSurfer's heap check aborts).

- **TRANSFORM, written, copied and applied (relay 40).** Sources: `utils/transform.cpp` 2660-2697
  (`TransformApplyType`, `TransformApply`), 4122-4176 (`TransformCreateDensityMap`, `TransformWrite`,
  `TransformCopy`); `utils/gcamorph.cpp` 17347-17393 (`GCAMcopy`). `GCAMcopy` copies the index volumes with
  `MRIcopy(src, dst->mri_xind)` and the affine with `MatrixCopy(src, dst->m_affine)`, discarding the results: a
  destination without them (every `GCAMalloc`'d morph: `TransformCopy(t, NULL)` passes `tdst->xform` of a fresh
  `calloc`, NULL) keeps NULL, and the copies leak (FS-875; `TransformConcat` is the one caller in FreeSurfer 8.2.0).
  The nodes are copied with `memcpy` per node (the `gc` pointers shared). `TransformCopy` casts `tdst->xform` to the
  source's kind whatever the destination holds (FS-876). `TransformApply` ignores `mri_dst` (`LTAtransform(mri_src,
  NULL, lta)`; `GCAMmorphToAtlas(..., NULL, ...)`), `TransformApplyType` passes it; `TransformCreateDensityMap`'s
  linear branch multiplies the new volume by `MatrixDeterminant(xforms[0].m_L)` (a `float`, printed `%2.3f`).
  `TransformWrite` returns `GCAMwrite`'s (the default `datainterp`, `WARPFIELD_DTFMT_ABS_CRS`) or `LTAwriteEx`'s
  status. The morph branches of the resamplings and `TransformApplyInverse*`, `TransformCompose`,
  `TransformConcat`, `TransformInvertReplace`, `TransformRas2Vox`, `TransformVox2Ras` wait for their callees
  (`GCAMmorphToAtlas`, `GCAMmorphFromAtlas`, `LTAinverseTransformInterp`, `LTAcompose`, `GCAMconcat2/3`,
  `GCAMfillInverse`, `LTArasToVoxelXform`, `LTAvoxelToRasXform`, `GCAMvoxToRas`). Measured: piece 32 seed 7 with the
  `W`, `C`, `A`, `D` queries: `reproduce` identical on every compared case (915), 0 different.

## Part 36: stacked autoencoders read as volumes (relay 41 of track A)

Sources: `utils/autoencoder.cpp` 72-103 (`SAEalloc`), 105-202 (`AEalloc`), 204-250 (`AEfree`, `SAEfree`), 303-351
(`SAEactivateNetwork`, `AEactivateLayer`), 1538-1561 (`SAEinputWeightsToMRI`), 1598-1650 (`AEread`, `SAEread`),
1652-1700 (`AEdump`), 2008-2075 (`SAElayerWeightsToMRI`); `utils/mriio.cpp` 695-704; `utils/matrix.cpp` 395-500
(`MatrixAlloc_new`), 2255-2287 (`MatrixReadFrom`); `utils/transform.cpp` 381-411 (`useVolGeomToMRI`). The port: fs.gca
`autoencoder.rs`, the hook `read_autoencoder` in fs.io's `upper.rs`.

- **The header's numbers (FS-877).** `int whalf, nencoders, type, nlevels; double scale` are locals passed to
  `fscanf`; a line that ends early leaves the rest uninitialised (one case printed `inputs/hidden 884682/0` where the
  port's zeros give `0/0`; another `4095625/0`). The probe compares these apart.
- **Two allocations of the first layer.** `SAEalloc` makes a layer from the header (its weights drawn at random and,
  for a window of one voxel, run and dumped), then `SAEread` replaces `sae->first` with the layer `AEread` makes from
  the file's matrices (another `AEalloc`, more draws): the header's layer is leaked. Its only visible traces: the
  `allocating SAE ...` line, the random draws (the generator's state after the reading) and the dumps.
- **The geometry is calloc's.** `sae = calloc(1, sizeof(SAE))`: the `VOL_GEOM` member's constructor never runs, so the
  fields `readVolGeom` does not set are 0 (direction cosines included), not the constructor's coronal defaults
  (measured: a block of six lines gave a zero third direction).
- **Null layers (FS-878).** `AEread` returns `NULL` when `feof(fp)` (glibc sets it only after a read that found no
  byte: a file that ends exactly after the last kernel size is not at its end, and the next layer's
  `MatrixReadFrom` reads memory contents: FS-49); `SAEread`'s loop then writes `ae->next->prev` through `NULL`; a
  missing first layer is dereferenced by `SAEinputWeightsToMRI` (`sae->first->v_hidden`); `MatrixReadFrom`'s `NULL`
  (an unknown type, a size it cannot allocate) is dereferenced by `AEalloc(prev, m->cols, ...)`; `AEalloc`'s `NULL`
  (the `calloc` of a negative hidden-unit count) by `MatrixCopy(..., ae->v_output_bias)` or the check's
  `v_input->rptr[1][1]`. All crashes; refused in both modes.
- **The one-voxel check (FS-922, FS-923).** `if (whalf == 0)` writes `sae->first->v_input->rptr[1][1]`: with
  `nlevels` 0 or below the input vector has no row 1 (its row pointer is read past the pointer array); `AEdump` reads
  `rptr[1][1]` of every matrix: with no hidden units `m_input_to_hidden` (0 rows) has no row 1 pointer (measured: a
  crash, `SIGSEGV`).
- **Weights past the columns (FS-880, FS-925).** Neither weights-to-volume function compares the window or kernel with
  the matrix's columns: `MATRIX_RELT(m, h + 1, i)` is `rptr[h + 1] + i`, and `MatrixAlloc_new` lays the rows out one
  after another (`rptr[r] = data + (r - 1) cols - 1`), so a column past the row reads the next row's weights; past the
  last row the 64-byte rounded block (not cleared past its numbers) or the heap.
- **The later layer's extent (FS-921, FS-927).** `useVolGeomToMRI(&sae->vg, mri)` sets the volume's `width`, `height`,
  `depth` from the stored geometry (the training volume's; 0 when the file has none) without reallocating: the chunk
  keeps the kernel's strides, the slice and row pointer arrays the kernel's sizes. `mri_read`'s `nan_inf_check` then
  walks the header's extent through `MRIFseq_vox` (`slices[k + t depth][j]`), past the slice array for a depth above
  1; the next layer takes `whalf_prev = (width - 1) / 2` from the header. The port models FreeSurfer's pointers by the
  allocation's shape (fs.mri `voxel.rs`' `row_place`, `copy.rs`' `row_offset`: the same as the header's for every
  other volume), so a smaller stored extent is reproduced exactly; a larger one is refused under `reproduce`.
- **The sum's operand order.** `MRIsetVoxVal(mri, xk, yk, 0, h, val + val_prev)` compiles (`autoencoder.cpp.o` of the
  unit oracle's build) to `mulss` of the weight into `val_prev`, then `addss` of `val` (spilled at `0x18(%rsp)`) into
  that: the product's NaN wins when both are NaN; the division is `divss` of the count into `val`.
- **`MatrixReadFrom` far past the end (FS-924).** After a matrix whose size does not match the destination
  (`specified matrix does not match file`), the stream is three numbers in: the next "matrix header" is made of
  doubles' bytes (rows near 1,072,693,248 for 1.0's high word). FreeSurfer allocates that (`MatrixAlloc_new`: 8 bytes
  of row pointers per row and the numbers) and calls `freadDouble` for every element past the file's end, each
  printing `freadDouble: fread failed`. Under the port's `reproduce` this ran out of a 12 GiB memory box on seed 7's
  piece-33 case 500 (2026-11-16, its messages kept in memory: about 30 bytes each for about a billion numbers); it was
  not run again outside the box. The port now stops at the first number past the end when 2^20 or more follow
  (`MatrixReadFrom: the file ends <n> numbers before the matrix does (FreeSurfer prints an error for each)`), FS-924.
- **Row-pointer blocks (FS-926).** The same headers ask for matrices of many rows and no columns (1,071,906,816 x 0 in
  one case): `MatrixAlloc_new`'s single block is `64 + (rows + 1) * 8 + (rows * cols + 2) * 4` bytes rounded to 64:
  8.6 GB of pointers before any number. Under `fsio`'s 1 GiB address space `posix_memalign` fails, the mmap fallback
  prints `MatrixAlloc(r, c): Using mmap'd tmpfile` and dereferences an unset file pointer (`SIGSEGV`); on a machine
  with the memory it clears and fills the pointers. The port keeps no pointers: it notes blocks above 256 MiB (the
  probe skips them) and refuses blocks above `MACHINE_BYTES` (16 GiB) as FS-13 does.
- **Where autoencoders come from.** Only `utils/autoencoder.cpp` reads and writes them; the training and applying
  programs (`mri_train_autoencoder`, `mri_apply_autoencoder`) are in FreeSurfer's `attic/`, not built in 8.2.0, so
  `mri_read` (through `mri_convert` and the other readers) is the only way an 8.2.0 program meets one.

## Part 37: TRANSFORM on track C's LTA functions, GCAMvoxToRas, GCAMsampleMorph's NaNs (relay 41 of track A)

Sources: `utils/transform.cpp` 2699-2733 (`TransformApplyInverse`, `TransformApplyInverseType`), 4122-4139
(`TransformCreateDensityMap`), 4535-4552 (`TransformRas2Vox`, `TransformVox2Ras`), 4858-4875 (`TransformCompose`);
`utils/gcamorph.cpp` 5274-5320 (`GCAMsampleMorph`), 11184-11263 (`GCAMrasToVox`), 11265-11316 (`GCAMvoxToRas`);
`include/mri.h` 1951 (`#define MRIgetRasToVoxelXform extract_r_to_i`). The port: fs.gca `transform.rs`, `gcam.rs` on
track C's fs.volume `ltaapply.rs` and `ltaconv.rs` (used as they are).

- **`GCAMrasToVox(gcam, mri)` with a volume** takes `MRIgetRasToVoxelXform(mri)`, a macro for `extract_r_to_i`: the
  inverse of the voxel-to-RAS matrix computed from the geometry each time, not `mri->r_to_i__`. The port's earlier
  translation took the cached matrix (the same for any volume whose cache is current; not for a header given a
  geometry by `MRIcopyVolGeomToMRI`, which does not refresh the cache); `extract_r_to_i` of a singular geometry is
  `NULL`, and the first node's `MatrixMultiply(NULL, ...)` ends the program. Found by the new `X` query.
- **`TransformCreateDensityMap` of a singular array (FS-928).** `TransformApply` gives `NULL` after
  `MRIlinearTransform: xform is singular`; the density map prints `scaling volume by 0.000...` and calls
  `MRIscalarMul(NULL, NULL, det)`, which reads `mri_src->width` (`SIGSEGV`; one seed-21 case).
- **`GCAMsampleMorph`'s operand orders** (`gcamorph.cpp.o`): the eight weights are `mulss` chains in which the corners
  at `xp` start from `ypd` (`ypd * xmd`) and `[xp][yp][zm]`'s is `zpd * (ymd * xmd)`; x and y load each position and
  `mulsd` the weight into it, then `addsd` each term into the running sum; z `mulsd`s the position into the weight
  (but `[xm][yp][zm]`'s), adds terms 1-3, then `addsd`s that sum into term 4 (`movapd` of term 4, `addsd` of the sum),
  terms 5-7 into that, and the result into term 8. Only the NaN a sum of two NaNs keeps depends on it (one seed-7 `f`
  query: `7fe00001` from a signalling NaN in a node's y against a quiet one).
- **A memory dependence left for the next relay: `gcw` of a warp volume written as NIfTI.** The case
  `validation/probes/fs-io/gcw_nifti_difference.txt` (a 3 x 2 x 2 warp volume of three frames with two quiet NaNs
  and three 1e30 values, its warp tag of format 7 and no geometry tag, written to `o.nii` in format 0; `GCAMwrite`
  prints `gcam image [0 x 0 x 0]`) gives `fsio` two outputs: run alone (or after 0 cases), the written file has the
  port's bytes (every voxel 0; FNV-1a `405afea9a37dc9dc`); run after the 4,376 cases before it in a recorded set (the
  same process: each case a forked child), its voxels are per-frame constants (`-65536`, `-8320`, `7.4e8`) and 64 bytes
  of the header extension at offsets 376-391, 456-471, 548-563, 640-655 differ (FNV-1a `fe6976ea86a90170`; measured
  2026-11-16 with `strace -f -e trace=openat,write` of `fsio` on both case files). So FreeSurfer's conversion of a
  morph without geometries reads memory it never wrote (a matrix or geometry of the image of no voxels); the port
  gives zeros. Not caused by this relay's code (the functions it changed are not on that path). The next relay finds
  the read, gives it a defect ID and marks the case `VARY`. The recorded set does not hold that case. **Found by
  relay 42: Part 38** (`VOL_GEOM`'s four fields no constructor sets; FS-929, FS-855).

## Part 38: fs.mri's voxels of the types without values; warp volumes whose morph geometries were never given (relay 42 of track A)

Sources: `utils/mri.cpp` 1626-1693 (`MRIgetVoxVal`), 1737-1825 (`MRIsetVoxVal`); `include/mri.h` 183-220 (`VOL_GEOM`:
"VOL_GEOM doesn't initialize valid, width, height, depth", the empty constructor `VOL_GEOM() {}`), 793-794 (the
`MRI` members `gcamorph_image_vg`, `gcamorph_atlas_vg`), 808 (`warpFieldFormat = WARPFIELD_DTFMT_UNKNOWN`);
`utils/mri.cpp` 181 (`MRI::MRI(Shape, ...)`: sets neither geometry's four fields); `utils/mriio.cpp` 8656-8665
(`niiRead` of a NIfTI `NIFTI_INTENT_DISPVECT` without the header extension: intent warp map, format DISP_RAS, no
geometries), 9647-9661 (`niiWrite`'s `new Warpfield(mri)` and `changeFormat(DISP_RAS)`), 12353-12371 (`MRITAGread` of
`TAG_GCAMORPH_GEOM`, `TAG_GCAMORPH_GEOM_PLUSSHEAR`: the only readers that set them), 12424-12430 (`MRITAGwrite`: both
tags whenever `warpFieldFormat != UNKNOWN`); `utils/warpfield.cpp` 56-74 (`Warpfield(MRI *)`: `get_RAS2Vox(0, true)`
and `get_Vox2RAS(0, true)` of both geometries), 132-230 (`convert`: prints `gcam image [...]`, `gcam atlas [...]`,
assigns them to the new volume), 413-447 (`read`: `gcam->image = __warpmap->gcamorph_image_vg`), 678-735
(`__changeFormatFrom_abs_crs`); `utils/gcamorph.cpp` 352-372 (`GCAMwrite`, `__warpfieldWrite`).

- **`MRIgetVoxVal` / `MRIsetVoxVal` of the types they do not handle** (`MRI_BITMAP`, `MRI_TENSOR`,
  `MRI_DOUBLE_COMPLEX`, any other code): after the negative-index checks (get only), neither switch has a case, so
  `-10000000000.9` (as a float) is returned and `MRIsetVoxVal` returns 1 without a write: no voxel is touched, so a
  volume without voxels does not crash (track E's R7.5, measured on the mri probe's `novox` group and on
  `validation/probes/fs-mri/novox_hand_cases.txt`: tensor, bitmap, double complex, 11 and -1 headers identical with
  `reproduce`). The port raised FS-58's error for every type without voxels; now only for the eight types FreeSurfer
  reads and writes (`fs.mri` `voxel.rs`'s `has_values`). Bitmap, double complex and unknown codes cannot be
  allocated with voxels (`MRIallocSequence`: `could not allocate memory for slice 1 out of 2`; the port's default
  refuses them as FS-55), so the probe's `vox` cases draw them as headers only.
- **The gcw NIfTI case (Part 37) is `VOL_GEOM`'s four uninitialised fields.** `MRI`'s constructor never sets
  `gcamorph_image_vg` / `gcamorph_atlas_vg`'s `valid`, `width`, `height`, `depth` (the struct's own initialisers
  cover the rest), and `new MRI` takes heap memory: 0 in a fresh process, earlier contents later (measured: `gcam image
  [540024864 x 2019307808 x 538992944]`, `gcam atlas [540155936 x 538980384 x 538976313]` after 4,376 other cases in the
  same `fsio` process: bytes of earlier output text, `0x20302020` = `"  0 "`). The case's path: `GCAMread` of an
  MGH warp volume whose tags hold the format (7: no node moved) but no geometry tag -> `Warpfield::read` copies both
  geometries into the morph -> `GCAMwrite(o.nii)` -> `Warpfield::convert` prints their sizes and assigns them to the
  new warp volume -> `MRIwrite` -> `niiWrite` converts ABS_CRS to DISP_RAS through `MRIxfmCRS2XYZ` of both (the
  translation `c - M (width/2, height/2, depth/2)` takes the sizes: the per-frame constants `-65536`, `-8320`, `7.4e8`)
  and `MRITAGwrite` writes both tags with the four fields (16 bytes per geometry per tag: the four 16-byte runs at
  offsets 376, 456, 548 and 640 of the extension). Every warp volume read without the tags (an MGH warp volume, a
  NIfTI displacement field from another program) and written again meets the tag write; `mri_info` prints them.
- **What the port does.** Its `VolGeom::default()` is the made geometry with the four fields 0; a geometry equal to it
  is taken as never given (`fs.io` `warpfield.rs`'s `geometries_unset`: a tag holding exactly those values is noted
  too, with FreeSurfer's output then the same). FS-929 (new, class a: memory never written; both modes 0, noted):
  `mri_tag_write` of a volume with a known warp format, and `change_format` through RAS of a volume with voxels.
  FS-855 (relay 38's) now also where a morph read from such a volume is converted (`gcam_write.rs`'s
  `warpfield_convert`); `GCAMinitVolGeom` clears the morph's flag. Piece 32's rule skips FS-855's cases (as before);
  the common rule of the fs-io probe (`tests/fs_io/cases.rs`) marks FS-929's `VARY`.
- **FS-167 at mghRead's other readers (item 2 of relay 42).** Object code (`<scratch>/A/rl42/mgh/`: `mghRead.dis`,
  `geom.dis`, `frames.dis`; `fio.cpp.o`, `znzlib.c.o`), relative to the calling function's stack pointer `C`:
  `znzreadInt` (`push rbx; sub $0x10`) and `znzreadFloat` (the same) read 4 bytes at `C-28`, the canary at
  `C-24`; `znzreadFloat` then calls `byteswapbuffloat(C-28, 1)` (in place), `znzreadInt` passes the value to
  `swapInt` in a register; `znzreadLong` 8 bytes at `C-32`; `znzreadDouble` (`push rbp; push rbx; sub $0x18`) 8
  bytes at `C-48`, `swapDouble`'s result stored back there, its canary at `C-40`, its pushes at `C-16`/`C-24`
  (so `C-32..C-25` untouched); `znzreadShort` (the same frame) 2 bytes at `C-42`; `znzreadIntEx` pushes at
  `C-16`/`C-24` and reads into the caller's variable. `znzread`'s gz branch pushes `rbx` below the reader's frame
  (`C-48` for a reader at `C-32`) and its plain branch tail-jumps to `__fread_chk`; `swapInt`/`swapLong64` push
  `rbp` at `C-48`. So: ints, floats and longs share `C-32..C-25` (Slot49's eight bytes), which only a call from the
  caller's own frame (a name's `znzread`, `read_tagid_len`, `read_matrix`, an allocation) overwrites; doubles share
  `C-48..C-41`, which every int, float, long or short read overwrites. The calls between the reads: `mghRead`
  (`znzreadIntEx`, 6 `znzreadInt`, `znzreadShort`, 15 `znzreadFloat`, then `znzread` of the unused space),
  `read_gcamorph_geom` (`VOL_GEOM::read` inlined twice: 4 ints, 15 floats (+3 shears), [the extension's name
  length], the name's `znzread`), `read_gcamorph_meta` (2 ints, a float), `read_gcamorph_labels` (one call site in
  the loops), `read_mri_frames` (per frame: int, 6 floats, int, 2 floats, 3 x 3 floats in loops, int, `znzread` of
  the name, int, `read_tagid_len`, `read_matrix`, [debug print], float, int, [8 doubles, then 4 x (2 longs, a
  double)]), `read_scan_parameters` (2 floats, a double, a float, then the direction's allocation),
  `read_ras_xform` (12 floats), `read_ras_xform_extra` (3 floats, 3 ints, 3 floats). The port gives each its
  slots (`fio::znz_read_float_in`, `znz_read_double_in`; `fstagsio.rs`'s `FrameSlots`). Measured:
  `validation/probes/fs-io/mgh_slot_cases.py` (21 cases through the new `mgf`, which prints the frames): every
  case of the model identical with `reproduce` (fix differs), the doubles' chain DY..TM identical; the longs
  after the doubles take `C-32..C-29` from memory (observed `00 6c a8 38`, part of an address) and the amplitudes
  after them `C-48..C-41` (observed the long's eight bytes reversed): memory contents, marked `VARY`. A header cut
  in the sizes reaches the short (memory: observed 0, bytes 6 and 7 of the `rbp` `swapInt` pushes) and stays
  `VARY`.
- **The same memory in an `.m3z` written from such a morph** (found by the mixed subsets of seeds 7 and 13: five
  `gcw` cases whose official file changed with the cases run before them, identical to the port's when run alone):
  `GCAMwrite(o.m3z)` of a morph read from a warp volume read with `FS_SKIP_TAGS` (`MRITAGread` returns at once) or
  without tag 10: `__m3zWrite` writes `((VOL_GEOM*)&gcam->image)->write(file)`, whose `valid`, `width`, `height`,
  `depth` are the never-written fields (traced with `strace -f -e trace=openat,write -xx` of `fsio` on the case alone
  and after the 1,124 cases before it: offsets 460-475 and 1,048-1,063 of the decompressed file, `0` alone and the
  bytes of `"n dlr to"`... later; the rest of the geometry the defaults, the name `\0nknown`: `initVolGeom`'s
  `unknown` with `strcpy` of an empty name over it). The port notes FS-855 in `m3z_write` too (`SKIP` in piece 32).

## Part 39: a GCA morph's resamplings, compositions and inverse; the cross and triple products' NaNs; GCAMcopy's geometry names (relay 43 of track A)

Sources: `utils/gcamorph.cpp` 3900-3990 (`GCAMmorphFromAtlas`; its `else` branch after `if (1 || !sample_type)` is
dead code), 4313-4430 (`GCAMmorphToAtlas`), 4432-4484 (`GCAMmorphToAtlasWithDensityCorrection`), 5274-5334
(`GCAMsampleMorph`), 5336-5367 (`GCAMsampleInverseMorph`), 7647 (`GCAMfreeInverse`), 9900-9934
(`gcamCreateJacobianImage`), 16269-16341 (`GCAMconcat2`), 16343-16460 (`GCAMconcat3`), 16462-16522
(`GCAMfillInverse`), 17347-17392 (`GCAMcopy`); `utils/transform.cpp` 2660-2734 (`TransformApply*`), 4122
(`TransformCreateDensityMap`), 5026-5070 (`TransformConcat`), 5073-5090 (`TransformInvertReplace`); `utils/matrix.cpp`
2582-2602 (`VectorTripleProduct`), `VectorCrossProduct`; `include/mri.h` 266-300 (`VOL_GEOM::operator=`). Object code:
the unit oracle's `gcamorph.cpp.o`, `matrix.cpp.o`, `dmatrix.cpp.o` (objdump; `<scratch>/A/rl43/`).

1. **`GCAMmorphToAtlas`' `val`.** The OpenMP region's outlined function (`._omp_fn.7`) keeps `double val` at one stack
   slot (`0x90(%rsp)`) for the whole loop: the `else` branch stores 0 there (`movq $0x0,0x90(%rsp)`), a successful
   `MRIsampleVolumeFrameType` writes it through its pointer, and `MRIsetVoxVal` reads it (`cvtsd2ss 0x90(%rsp)`). A
   failed sample (`SAMPLE_SINC`, or `SAMPLE_CUBIC_BSPLINE` in `GCAMmorphFromAtlas`, which calls the sampler with
   type 5; the trilinear sampler's unsupported volume types) returns without writing it: the voxel takes the previous
   value (FS-930), the first in a call memory contents (FS-931; `GCAMmorphFromAtlas`'s `val` is a function-scope
   local, the same). The port models the slot (`morph.rs` `Chain`, a signalling-NaN sentinel tells an unwritten
   sample). The offsets: `cvtss2sd` of the point, `addsd` of the offset (the point's NaN kept), `cvtsd2ss`.
   `nint(xd)` is computed for a `DiagBreak` test only (no effect; the port skips it).
2. **FS-932.** The source test `((mri_src->depth == 1 && zd == 0) || (mri_src->depth > 1 && zd > 0))` against `xd >
   -1` and `yd > -1`: for 3-D sources the lower bound of z is 0 (exclusive), so slice 0 is never sampled. The 2-D
   case and `GCAMmorphToAtlasType` (not reached by `TRANSFORM`, not ported) keep the same test. Rule A: the port's
   default tests `zd > -1` for sources of more than one slice.
3. **The density form.** `val *= jacobian` is `mulsd 0x58(%rsp),%xmm0` (the voxel's value the destination); the
   Jacobian `orig_area / area` is `divss` with `FZERO` on `area` first (`andps`/`comiss`), the two constants chosen
   by `cmpltss`/`andps` (1 or 0.001). `frame` (the parameter) is reused as the loop variable after the frame range
   is computed.
4. **NaN orders of `VectorTripleProduct` and `VectorCrossProduct`** (found by the `D` query: a node whose volume is a
   NaN from two NaN positions). `matrix.cpp.o`: the cross product's second element is `z1*x2 - z2*x1` (the second
   product `mulss %xmm1,%xmm4` with `z2` the destination, the C text `x1 * z2`); the triple product multiplies each
   cross term by its element of `v3` with the term the destination (`mulss 0x4(%rdx),%xmm0`), adds the second term
   to the first with the second the destination, then the third to that sum. The port's fs.core (`vector_cross_product`,
   `vector_triple_product`, `triple_product`) and gcam.rs's node volumes follow them; `gcamComputeMetricProperties`'
   `GCAMN_SUB` (`subsd` with the first node the destination) and `gcamn->area += area1` (`cvtss2sd` of `area`,
   `addsd` of `area1`) through `sse::sub64`/`add64`. fs.maths' recorded cases did not tell the orders apart (no case
   with NaNs of two payloads meeting in those products).
5. **`DMatrixAddMul`** (track C's question, relay 37): its outlined loop is unswitched by `v1`/`v2`; for `v1 = v2 = 1`
   the element is `(m + 0.0) + m'` with the running value the destination of the second `addsd`, as the port's
   `add64(add64(0, m1), m2)`; fs.maths' `dmat` cases (NaNs of several payloads and both signs in a third of the
   cases, in both matrices) compare it with the official code: identical. Nothing to change.
6. **`GCAMcopy`'s geometries.** `gcamdst->image = gcamsrc->image` is `VOL_GEOM::operator=` (`include/mri.h` 266: the
   name by `strcpy`), so a new morph's `initVolGeom` name `unknown` stays past a shorter name (`\0nknown` after an
   empty one) and reaches an `.m3z`'s geometry tag (512 name bytes). The port cloned the geometry (relay 40); it now
   assigns (`VolGeom::assign`). Found by a `trs` case `C` then `W` that relay 41's `A` query had kept out of the
   comparison (the whole case `SKIP`ped while a morph's resampling was not ported).
7. **`GCAMconcat3`'s failures.** `LTAreduce` returns NULL for arrays that do not chain and `lta2->xforms[0]` is read
   (FS-934); `width = lta2->xforms[0].dst.width / gcam->spacing` (`idiv`: SIGFPE for 0, FS-935); `lta2->xforms[0].src
   = lta2->xforms[0].dst = gcam->atlas` assigns the destination, then the source from it. `TransformInvertReplace`
   frees the old morph and stores `GCAMfillInverse`'s NULL (FS-936; `GCAMfree` of it at `TransformFree` dereferences
   NULL). `TransformConcat` and `TransformInvertReplace` have no caller in FreeSurfer 8.2.0's programs;
   `mri_warp_convert` calls `GCAMconcat3`.
8. **GCAMsampleMorph's NaN point** (FS-933): `boundsCheckf` passes a NaN; `(int)NaN` is `INT_MIN`, `MAX(.., 0)` 0,
   `xp = MIN(width - 1, 1)`: with an extent of 0 or less the node index is -1 or the grid has no nodes (observed:
   `CRASH 11`, a morph of 3 x 0 x -5 nodes and spacing 0 through `TransformApplyType`).

## Part 40: MRIreorder4, mriio_command_line; Windows names; the 3.1 inventory (relay 44 of track A)

Sources: `utils/mriio.cpp` 437-462 (`mriio_command_line`), 11520-11568 (`MRIreorder4`); `mri_convert/mri_convert.cpp`
280-284 (the call of `mriio_command_line`), 380-383 (`--reorder4`, `get_ints` without a check), 3475-3491 (the call
and its messages); `include/mri.h` 891, 893 (`MRIgetVoxVal`/`MRIsetVoxVal`, mode `MRI_COMPLEX_REAL` by default).
Object code: the unit oracle's `mriio.cpp.o` (objdump of `MRIreorder4`).

1. **MRIreorder4's floats**: the voxel is `float MRIgetVoxVal(...)` stored in a `double v` and passed to
   `MRIsetVoxVal(..., float voxval, ...)`; the official build has no `cvtss2sd`/`cvtsd2ss` in the function (the
   round trip folded), so the float passes through unchanged, a signalling NaN included. The port passes the `f32`.
2. **FS-937**: `newdims[n] = olddims[order[n] - 1]` and `dnew[n] = dold[order[n] - 1]` index arrays of four `int` on
   the stack without a check; `mri_convert --reorder4` takes any integers (`get_ints`). Class a; refused in both modes.
3. **FS-938**: a repeated value gives a result whose extent along both dimensions is the same source extent, and
   every source voxel goes to `dnew` (in bounds: `dold[k] < olddims[k]`), so the result is defined: places reached
   several times keep the last source voxel in the loop's order (columns outermost, frames innermost), the others
   stay as `MRIallocSequence` cleared them. Rule B (an input that makes no sense, silently an arbitrary volume): an
   error by default, FreeSurfer's volume with `reproduce`.
4. **mriio_command_line**: `command_line` (`static char *`, line 190) is written there and read nowhere in
   FreeSurfer 8.2.0 (grep of `utils/` and the programs); the `malloc` is never freed. Nothing to reproduce.
5. **Windows names** (fs.core `pathsep`, the port's own): FreeSurfer's name functions split at `/` only; on Windows the
   port also splits at `\` (Linux and macOS unchanged byte for byte). Kept split at `/` everywhere because they are
   data, not names of the running machine: a GIFTI array's `Name` metadata (`posix_basename` in fs.surf's gifti.rs);
   glob patterns (glibc's `glob` takes `\` as an escape: a Windows pattern is written with `/`); the `TZ` file path.
   The port's environment table also takes a variable's name in any ASCII case as the same variable on Windows (the
   SSH sessions of the Windows helper name the search path `Path`).
6. **The 3.1 inventory** (track A's items 3.1-21..30, 3.1-33/34, 3.1-55): every owned function ported or folded;
   `validation/investigations/freesurfer-inventory/ready.py` lists what each program's own item still has in track A's
   files (the table: the track's NOTES, relay 44).

## Part 41: MRIStransform (relay 45 of track A)

Sources: `utils/mrisurf_metricProperties.cpp` 2150-2549 (`MRIStransform`); `utils/gcamorph.cpp` 5236-5330
(`boundsCheckf`, `GCAMsampleMorph`), 5567-5610 (`GCAMmorphSurf`, for the rule); `utils/mri.cpp` 3515-3719 (the
tkregister matrices, `MRIvoxelToSurfaceRAS`); `utils/talairachex.cpp` 207 (`TransformWithMatrix`, an external call);
`mri_normalize/mri_normalize.cpp` 311-362, 1109-1122 (`-surface`); `mris_sphere/mris_sphere.cpp` 254-279, 755-758 (`-T
<lta> <volume>`); `scripts/recon-all` 4660 (`-surface <hemi>.white identity.nofile`). Object code: the unit oracle's
`mrisurf_metricProperties.cpp.o` (objdump of `MRIStransform`).

1. **Placement.** `MRIStransform` is in fs.surfio's file but needs `TRANSFORM` (fs.gca) and fs.gca builds on fs.surf:
   it lives in `larmorx-freesurfer-gca` (`surftransform.rs`; the orchestrator's decision of 2026-11-17 on track D's
   inventory).
2. **Reach.** recon-all never reaches it: its `mri_normalize -surface` passes `identity.nofile`, which the program
   tests by name before the call (line 349), and its `mris_sphere` calls give no `-T`. Reached by `mri_normalize
   -surface <s> <transform>` with a real transform (`TransformRead`, then `TransformInvert(transform, NULL)`: an
   array's inverse filled, a morph untouched; `MRIStransform(mris, NULL, transform, NULL)`), `mris_sphere -T <lta>
   <volume>` (`LTAread`, `transform.type = lta->type`, `MRIStransform(mris, mri, &transform, mri)`: one volume as
   both), and `mris_transform`, `mris_thickness_diff`, `mris_deform` (not on the default paths).
3. **FS-939, FS-940.** The morph branch's `float xv2, yv2, zv2` are declared once before the loop and their addresses
   passed to `GCAMsampleMorph`, which returns `ERROR_BADPARM` without writing them when the point is outside
   `[0, extent)` (after the division by the spacing) or a corner node is `GCAM_POSITION_INVALID`; the return value is
   ignored. So such a vertex takes the last sample (FS-939, deterministic) or, before any sample, the stack slots'
   earlier contents (FS-940: objdump: `0x3c`, `0x40`, `0x44(%rsp)` of `MRIStransform`'s frame, never written before
   the loop). Rule B for both by default (an input that makes no sense: a vertex outside the morph's domain; FreeSurfer
   silently gives an arbitrary position; its own `GCAMmorphSurf` refuses such a vertex with an error); `reproduce`
   the last sample, `(0, 0, 0)` for FS-940 (noted). The six recorded heads' white surfaces through their own
   `talairach.m3z` (12 cases): no vertex outside, so the default changes nothing there.
4. **FS-941, FS-943.** The two RAS-to-RAS checks are `FZERO(lt->src.c_r - lt->src.c_r) && ...` and
   `FZERO(mris->vg.c_r - mris->vg.c_r) && ...` (each value minus itself): a warning only for a non-finite centre. The
   messages say what was meant (the input volume against the transform's source, against the surface's volume).
   Measured on the recorded heads (`mris_sphere`'s call with `rawavg2orig.lta` and `orig.mgz`, 24 cases): the meant
   source check would warn on every one, and those results are right (a RAS-to-RAS matrix maps scanner RAS; the
   source's centre does not enter the surface's mapping, which uses the given volume's): rule C, kept (FS-943). The
   surface check (FS-941) matters: the surface's tkregister coordinates are taken to scanner RAS with the given
   volume's centre (`RASFromSurfaceRAS_(mri)`), so a surface made on a volume of another centre is shifted by the
   difference: rule A (warn); on the heads the surface's volume is `orig.mgz`, no warning either way.
5. **FS-942.** `surfaceRASFromSurfaceRAS` stays `NULL` for a type other than `LINEAR_RAS_TO_RAS` and
   `LINEAR_VOX_TO_VOX` (`lta->type`, not `transform->type`), and `TransformWithMatrix(NULL, ...)` reads through it: a
   crash at the first vertex not ripped. Every LTA type a file can name reaches it through `mris_sphere -T` (and
   through `mri_normalize`'s `TransformRead`, which keeps the array's type). Both modes end the program there.
6. **FS-858 here.** `mris_sphere` sets the transform's type from the array: an `.lta` of type 11 makes
   `MRIStransform` take the `LTA *` as a `GCA_MORPH *` (memory contents or a crash): both modes end the program
   (the read itself, `LTAread`, accepts the file).
7. **Leaks, no effect.** The source made from the surface's geometry (`srcPresent` stays 1) and the destination of
   the warning branch (`dstPresent` stays 1) are never freed; the morph branch frees its own volumes. A given
   destination's cache is recomputed (`MRIreInitCache`) from its unchanged geometry: no effect on later calls.
8. **Messages.** The voxel-to-voxel warning prints `(%d, %dm, %d)` (an `m` after the source's height): kept as text
   (FreeSurfer's output). `INFO: Get dst info from transform.` needs `Gdiag & DIAG_SHOW` and `DIAG_VERBOSE`.
   `MatrixMultiply` here is `MatrixMultiply_wkr` with the call site, whose null messages name `matrix.cpp:725` and
   `:729` (fs.core's, unchanged).
9. **Arithmetic.** The morph branch's source matrix is computed once; `MRIvoxelToSurfaceRAS` recomputes the
   destination's tkregister vox2ras for every vertex (its diagnostic too); the sample is widened with `cvtss2sd`
   (a signalling NaN quieted, as Rust's `f64::from` does in both builds) and the result narrowed with `cvtsd2ss`.

## Part 42: MRIreadGeRoi (relay 45 of track A)

Sources: `utils/mriio.cpp` 10445-10560 (`MRIreadGeRoi`); `mri_convert/mri_convert.cpp` 1377-1380 (`--roi`), 2057-2090
(the call, its slice count `mri_in_like->depth` or `in_n_k`); `utils/mri.cpp` 264-310 (`MRI::initSlices`: a slice's
own buffer `calloc(width * height * bytes_per_vox, 1)`, the extents' product in `int`).

1. **Reach.** Only `mri_convert --roi` (with `--in_like` or `--in_k_count`; a GE Genesis input type) calls it; no
   recorded step does.
2. **FS-944.** `int width, height` are locals; `fread(&width, 4, 1, fp)` of a file that ends inside them copies the
   bytes it has (glibc's partial `fread`) and leaves the rest as the stack held them; the result is then swapped
   (`orderIntBytes`) and used as the volume's extent. Memory contents: 0 here in both modes, the probe's `SKIP`.
3. **FS-945, FS-946.** `int pixel_data_offset` is declared once before the slice loop. Each slice's read goes into it
   and the swapped value is stored back, so a slice file that ends inside its offset keeps, in the bytes it did not
   give, the earlier slice's offset as the machine holds it (little-endian), and the swap then reverses them: an
   offset unrelated to the file (FS-946, deterministic: `reproduce` reproduces it; by default the missing bytes are
   0, as the port's other cut headers). Before any slice the bytes are the stack's (FS-945: 0 in both modes, `SKIP`).
4. **FS-947.** `MRIalloc` then `MRIclear` writes every byte of the volume before any slice is read: a header asking
   for more than the machine's memory exhausts it (or the allocation fails, depending on the machine's overcommit).
   Both modes refuse volumes past 16 GiB (the port's `MACHINE_BYTES`, as FS-760) with FreeSurfer's own message for a
   failed allocation, `MRIreadGeRoi(): couldn't allocate MRI structure`. The port does not write the zeros again
   (`MRIclear` of a fresh allocation): no visible effect, less memory touched.
5. **errno.** A slice that cannot be opened leaves its `fopen` error in `errno`, and a negative offset's `fseek` sets
   `EINVAL`; the next `could not read file` prints that text first. `ErrorReturn`'s exits clear `errno` first.
6. **The probe's limits.** `fsio` runs each case with 1 GiB of address space: a volume over 256 MiB within 16 GiB, or
   (a negative extent: no chunk, one buffer per slice of the 32-bit product times 2) a slice buffer over 256 MiB, is not
   run on the port's side (`SKIP`): FreeSurfer's allocation there depends on that limit (seed 7's first run: a width
   of -2,080,923,885 and a height of 1,035,852,531 make 0.8 GiB slices, refused under `fsio`'s limit, given on a real
   machine; the port then fails at the index tables, as FreeSurfer would).
7. **A generator's memory.** The port's case generator first filled the slices of a 65,536 x 65,536 header (8 GiB per
   slice): its 20 GiB memory box ended it. Slices over 64 KiB are now the header alone (the reader fails at their first
   row, or refuses them first: FS-947).
8. **The recorded test's shifted cases.** Piece 34's kind moves every later case of `fs_io_official`'s list: two of
   the port's own size checks then overflowed 64 bits in a debug build (an autoencoder window's cube, fs.gca's
   `SAEalloc`; the GE ROI volume's size): both now in 128 bits (release builds wrapped, the outcomes the same: the
   sizes were refused either way). The debug-heavy cases moved too (`HEAVY_SEED1`: 1824, 2793, 3076).

## Part 43: threads of the reader and of track A's programs; R25.6's two memories (relay 61 of track A)

Sources: `utils/mriio.cpp` 12086-12130 (`MRIremoveNaNs`), `include/romp_support.h` 94-104 and 163-223, `utils/romp_support.cpp`
53-55 and 117-120 (`romp_level`, `ROMP_if_parallel1`), `utils/fio.cpp` 169-205, `utils/tags.cpp` 60-75; every
`#pragma omp parallel` of `utils/` (a list of 201 made with the relay's notes, `rl61/omp_loops.txt`).

1. **Which loops run on several threads.** The official build compiles `ROMP_SUPPORT_ENABLED` out, so `if_ROMP(level)`
   is `if (level >= romp_level)` with `romp_level` fixed at `ROMP_level_assume_reproducible`: a loop marked
   `assume_reproducible` or `shown_reproducible`, or one without the clause, runs on OpenMP's threads
   (`OMP_NUM_THREADS`, else every logical CPU, at most 128); one marked `experimental` or `fast` runs on one thread
   whatever the count. So `MRIseg2SegPVF`'s loop (`resample.cpp` 2249, `experimental`) is serial in FreeSurfer, which
   the timings show (its own `done t =` line 1.08-1.12 s at 1 and at 8 threads); `mri.cpp`'s linear resamplings and
   `mriBSpline.cpp`'s loops (`experimental`) too.
2. **Track A's completed programs** (the user's thread rule of 2026-11-30): the loops FreeSurfer runs on several
   threads on their paths, and the port's state.

   | Program and path | FreeSurfer's loop (level) | The port |
   |---|---|---|
   | every program reading a volume (`MRIread`, `MRIreadEx`): `mri_convert`, `mri_info`'s voxel options, `mri_add_xform_to_header`, `mri_vol2vol`, `mri_concat`, `mri_label2vol` | `MRIremoveNaNs` (`shown_reproducible`) | on the run's threads since this relay (fs.io) |
   | `mri_convert --antialias`, `--fwhm` | `MRIgaussianSmoothNI`'s three line loops (no clause) | on the run's threads (fs.filter, track D's relay 60), reached since this relay (the program sets `Globals::threads`; `--nthreads` as `omp_set_num_threads`) |
   | `mri_convert -at <morph>`, `mri_vol2vol --morph`, `--m3z`, `--gcam` | `GCAMmorphToAtlas` (no clause) | on the run's threads since relay 62 (fs.gca; Part 44) |
   | `mri_convert` of a TIFF of several frames | `TiffReadImage`'s frames (no clause; `FS_IMAGEREAD_NTHREADS` threads) | one thread (fs.io, track A): later; no recorded call |
   | `mri_convert --left-right-swap-label` | `MRIlrswapSeg` (no clause) | one thread (fs.volume, track C) |
   | `mri_vol2vol`'s resampling (the default; not `--new`) | `MRIvol2Vol` (`assume_reproducible`) | one thread (fs.volume, track C): FreeSurfer gives each thread its own values vector (zeros at first), which a voxel whose sampler writes no value keeps from the previous voxel of that thread, so a port on threads must start each thread from the serial order's vector |
   | `mri_concat` with a frame list | `fMRIextractFrames` (no clause) | one thread (fs.filter, track D) |
   | `mri_label2vol --defects`, `--fill-ribbon`, surface labels | `MRISread`'s normals: `MRIScomputeNormals`' loops (`mrisurf_metricProperties_slow.h` 187, 259) through `MRIScomputeMetricProperties` (relay 62's correction: the loops at `mrisurf_metricProperties.cpp` 7829 and 7848 are the topology fix's deferred normals, not `MRISread`'s) | one thread (fs.surf, track D: its relay 62) |
   | `mri_label2vol --new-aseg2vol` | `MRIseg2SegPVF` (`experimental`: one thread) | on the run's threads since relay 60 (faster than FreeSurfer's serial loop, the same output) |
   | `lta_convert`, `fs_temp_file`, `getfullpath`; `seg2cc`, `mergeseg`, `fscalc` | none of their own (the scripts' programs set their own threads) | |

3. **`MRIremoveNaNs` on threads.** FreeSurfer runs the loop over the columns of x on its threads; its count is a
   reduction, each voxel's zero its own, and the `NaN found at voxel` line belongs to whichever thread meets a NaN
   first (FS-841, FS-1304: `(31, 5, 7, 0)` on one thread, `(32, 0, 0, 0)` on 2, 4 and 8 in 9 of 9 runs,
   `validation/probes/fs-speed/nan_threads.sh`). The port visits the voxels in memory order, the volume's planes (a
   slice of a frame) shared out among `Globals::threads` threads in consecutive runs; each run counts and zeroes its
   non-finite voxels and keeps its least voxel in the order x, y, z, frame and a bit per column of x met; the count is
   their sum, the first voxel the least, the columns the union. The volume, the line (one thread's: `(31, 5, 7, 0)` at
   1 and 8 threads) and FS-841's notice are FreeSurfer's one-thread ones for any count. A volume whose rows, slices and
   frames do not follow each other without gaps (none that `MRIalloc` makes) keeps FreeSurfer's serial order. Checked:
   `mriio.rs`'s test `remove_nans_threads_match_the_serial_order` (five shapes, quiet and signalling NaNs of both signs
   and infinities from their bits, with and without `FS_LEAVE_NANS`, 1 to 9 threads against the serial order).
4. **R25.6: `freadLong` and the doubles after a long** (from the spec writer's relay 25, observed on the open probe
   `irules2`). `freadLong` (C stream) reads its 8 bytes where `freadDouble` reads its own, `freadInt`'s 4 the last four
   of them (Part 18's measurement), and leaves them in file order: `TAGreadStart`'s 64-bit length cut after 4 or more
   bytes ends with the tag number's bytes (`tagrc x0000001f000000000102`: 16,908,319 = 0x0102001f; `x0000001f00000000`:
   31), and cut before its fifth byte takes memory never written (`x0000001f0000`: 119,112,328,019,999 in that run).
   `fio::fread_long_in` takes the caller's `Slot49` (`tag_read_start` passes the tag's), the notice "as in FreeSurfer"
   where the bytes are known. In an `.mgz`'s frames (`read_mri_frames`), the long's byte swap (`swapLong64`, a call
   below the reader's frame) leaves the doubles' 8 bytes (`C-48`) holding the long's bytes reversed (observed; the
   object code's detail not traced), so a double right after a long, cut by the end of the file, takes them (an amplitude after its flat of 11 cut at 0 bytes: `0b00000000000000`; after 2
   bytes `3f f8`: `3ff8000000000000`): relay 42's "memory contents, marked VARY" for those amplitudes is now FreeSurfer's
   deterministic value (`FrameSlots::long` sets the doubles' slot, `Slot49::set_reversed_of`). Both are `reproduce`-only
   (by default the missing bytes are 0, FS-167). Checked: `fio.rs`'s test `fread_long_after_the_tag_keeps_its_bytes`
   (the three `irules2` lines, both modes, the notices' words) and `validation/probes/fs-io/mgh_slot_cases.py` (24
   cases against the official code: PASS; the three new cases, D1's amplitude cut at 0 and 2 bytes and D3's at 5,
   and the case cut in D4's ramp are now compared and the same with `reproduce`).

## Part 44: `GCAMmorphToAtlas` on threads (relay 62 of track A)

1. **The loop.** FreeSurfer runs `GCAMmorphToAtlas`' columns on OpenMP's threads (`#pragma omp parallel for`, no
   clause: a static share of the columns per thread). Each voxel is its own but for `val` (Part 39, item 1: the
   outlined function's one slot per thread), which a failed sample keeps (FS-930): on several threads the first failed
   sample of each thread's share takes that thread's slot (memory contents, FS-931), so FreeSurfer's output under
   FS-930 depends on its thread count. The port gives one thread's answer for any count (`morph.rs`
   `morph_to_atlas_loop`): rounds of 4 consecutive columns per thread, each thread with a copy of the globals and its
   own streams, the values written in column order through `MRIsetVoxVal`; a round where a thread meets what the fast
   path does not hold (a failed sample, a message, a new notice, a point the morph cannot sample) is computed again on
   one thread from its first column with the value the loop carries (`Chain::carried`), and the next round goes back
   to the threads. FS-932's points stay on the threads once its notice is named. Test: `morph_resample.rs`
   `the_morph_resampling_has_one_answer_for_any_thread_count` (1, 2, 3, 5, 8 threads; trilinear, nearest, cubic
   B-spline, sinc with one failed sample in column 9; one frame or both; both modes): voxel bits, both streams and the
   notices identical.
2. **`GCAMsampleMorph` in plain arithmetic first.** The corner weights and the three sums in `float` and `double`
   with the official operand orders, without the SSE emulation, whose bits they give when no NaN comes out (a NaN
   takes the emulated path); the z sum's terms in an array (it allocated a vector per call).
3. **Speed at equal thread counts** (`validation/probes/fs-speed/time_pair.py`, `mri_vol2vol --mov norm.mgz --s
   sub-01 --morph` on ds000005's classic recording, 3 rounds alternately, medians; beside it tracks C and E): before
   this relay the port took 5.06 / 5.06 / 5.11 s at 1 / 4 / 8 threads, now 3.05 / 1.83 / 1.71 s against FreeSurfer's
   2.11 / 1.25 / 1.15 s; the output byte for byte FreeSurfer's at 1 and 8 threads, both modes. What is left at one
   thread (a sampling profile): the trilinear sampler's row reads (fs.volume's `rows::decode`, track C: 34 %), the
   morph's reading (`gcam_read`, 19 %) and its metric and original properties (26 %, on one thread; FreeSurfer's
   `gcamComputeMetricProperties` runs on its threads), `GCAMsampleMorph` (20 %): track A's next speed item, which
   `mri_ca_register` needs too.

## Part 45: `mri_vol2vol --morph` faster than FreeSurfer at 1, 4 and 8 threads (relay 63 of track A)

1. **Where the time went.** A sampling profile of FreeSurfer's own `mri_vol2vol --morph` (built with its function
   names by `validation/probes/fs-speed/build_symbols.sh`, one thread, ds000005's classic recording: 2.37 s) puts 50 %
   in `GCAMread` (27 % its metric properties, 10 % the reading through `znzread`/`gzread`), 45 % in `GCAMmorphToAtlas`
   (20 % `MRIsampleVolumeFrame`, 9 % `GCAMsampleMorph`, 5 % `MRIsetVoxVal`) and 5 % in writing (`deflate`). The
   port at relay 62's end, one thread: 44 % in fs.volume's general trilinear sampler (`sample_volume_frame` ->
   `trilinear` -> `rows::decode`, 1.3 s against FreeSurfer's 0.3 s for the same samples), 20 % `GCAMsampleMorph`,
   20 % the morph's reading with four computations of the metric properties on one thread, 5 % `mri_set_vox_val`;
   on 8 threads the first round of columns ran on one thread (FS-932's notice, met in that round, sent it there).
2. **What changed (each the same bits; fs.gca and fs.mri, track A's).**
   - A byte source sampled trilinearly goes through fs.volume's `ByteSampler` (track C's, relay 56: `MRIsampleVolumeFrame`'s
     operations in order, the corners read straight from the buffer; `None` sends a point to the general sampler).
   - The values are written straight into the new volume's buffer where its rows, slices and frames follow each other
     as `MRIalloc` lays them (`voxel::PlainVoxels`, `set_plain`: `MRIsetVoxVal`'s clipping and `nint`, the same bytes; a
     NaN for an integer type or a voxel outside the extent goes through `mri_set_vox_val` and its notices).
   - FS-932's points stay on the threads: each value carries a flag and the notice is added in the order of one thread
     when the value is written (a round goes to one thread only for a failed sample or another message or notice).
   - `gcamComputeMetricProperties` on the run's threads (FreeSurfer's runs on its OpenMP threads): a node's values
     depend only on its own and its neighbours' positions and validity, which the loop never changes (it only marks
     nodes `GCAM_AREA_INVALID`, never position-invalid), so rounds of 4 columns per thread are computed from the
     nodes and then stored; the negative count is a sum; `SHOW_NEG`'s lines on one thread in the order x, y, z.
     `GCAMcomputeOriginalProperties` computes the metric properties twice in a row with nothing changed between, and
     `GCAMread` once more right after its last one: the port makes those two repeats only where `SHOW_NEG` prints its
     lines again (the values are the same). `GCAMcopyNodePositions` and the node loops after it on the threads (each
     node its own).
   - `GCA_MORPH_NODE` in FreeSurfer's field order (`repr(C)`: `invalid`, `label` and the current position in one
     cache line, as FreeSurfer's header keeps them for its hottest loops); `GCAMsampleMorph` looks its eight nodes up
     once.
3. **Measured** (`validation/probes/fs-speed/time_pair.py`, the call above, 3 rounds alternately per thread count,
   medians; beside it tracks C (relay 58) and E (relay 27), load average 8 to 10 on 32 threads):

   | threads | FreeSurfer | port, relay 62 | port, relay 63 |
   |---|---|---|---|
   | 1 | 2.76 s | 3.05 s | 2.04 s |
   | 4 | 1.42 s | 1.83 s | 1.28 s |
   | 8 | 1.39 s | 1.71 s | 1.20 s |

   (relay 62's column measured FreeSurfer at 2.11 / 1.25 / 1.15 s on a quieter machine.) The output is FreeSurfer's
   byte for byte at 1 and 8 threads in both modes (`cmp_outputs.py`). What is left at one thread: the morph's
   reading (`znzread` per value, as FreeSurfer's: 0.1 s), `GCAMsampleMorph` (0.2 s) and the general trilinear sampler
   for volumes other than bytes (fs.volume's `trilinear`, track C: told in its NOTES).
4. **Checks.** `tests/gcam_metric_threads.rs` (a 13 x 11 x 9 morph with folds, invalid positions and areas of 0 or
   below: the metric and original properties' every field, bits, and the negative count at 2, 3, 5 and 8 threads
   against one, with and without `SHOW_NEG`); `tests/morph_resample.rs`'s `byte_volumes_and_first_slice_points_on_threads`
   (a two-frame byte volume with FS-932 points in columns 6 and 10: one answer for 1 to 8 threads in both modes, and
   the bytes those the float copy's samples give through `MRIsetVoxVal`'s rounding). NaN emulation (`NAN_TRAP_ARM`)
   debug and release and the Windows cross-check (TMP behind a junction) on these and the volume programs' tests.

## Part 46: FS-1485, `mghRead` of one frame or the first frames (relay 71 of track A)

- Track E's relay 33 (the spec writer) found and decided it by rule A: `mghRead(fname, TRUE, frame)` with `frame >= 0`
  (that frame alone) or `frame < -1` (the first `-frame` frames) reads the voxels of the frames asked for and stops
  there; it never passes over the frames after them, so TR, the flip angle, TE, TI and the field of view (the five
  optional floats after the voxels) and then the tags are read from the bytes of the frames not read. FreeSurfer's
  own programs never call `mghRead` with a frame (`mri_read` and a frame list in a name read every frame first), so no
  recorded step reaches it; the fs-io probe's `mgr` and `mgf` do.
- The replica (relay 71): by default the frames after those read are passed over first (a plain file by a seek, a
  compressed one by reading them), so the parameters and tags are the file's own; `reproduce` reads on from the
  voxels' end as FreeSurfer does. FS-1485's notice in both modes whenever frames are left (none for the last frame,
  for every frame, or for a count of every frame). Both voxel paths (row by row, and `FS_MGZIO_USEVOXELBUFREAD`'s).
- Checks: `tests/mgh_frames_not_read.rs` (fs.io; frames 0, 1, 2, -2, -3, -1 of a three-frame float volume with a
  command-line tag, plain and compressed: the file's TR 2000, flip angle 0.5, TE 30, TI 900 and the tag by default;
  in `reproduce` TR and the flip angle are the next frame's two voxels and the tag is lost) and
  `validation/probes/fs-io/mgh_frame_tail_cases.py` (30 cases against FreeSurfer's `mghRead` through `fsio`'s `mgr`:
  the same frames with and without the voxel buffer, plain and compressed, and a volume whose frames are followed by
  nothing: `reproduce` gives FreeSurfer's line on all 16 comparable cases and the port marks the other 14 `SKIP` or
  `VARY` (FreeSurfer ends at an allocation sized by voxel bytes, `FStagsIO::skip_tag(): ... failed to calloc`, status
  254, or crashes with the voxel buffer and a frame after the first, FS-256); `fix` gives FS-1485's notice exactly on
  the 16 cases with frames left and FreeSurfer's line on the others; PASS).

## Part 47: FS-1199, a colour picture as floats, ints or longs (relay 87 of track A)

- A JPEG is always, and a TIFF, SVS or SGI file often, a colour picture for FreeSurfer: a volume of type `MRI_RGB`, each voxel one int, red + 256 green + 65536 blue
  (`ImageToMRI`). `MRIchangeType` (`utils/mri.cpp` 11806) keeps the values from int to long or float, but has no line for `MRI_RGB`, so a colour picture goes
  through the histogram's scaling; for floats the range it is scaled to is 0 to 0 (`dest_min` and `dest_max` are set for the whole-number types only): **every voxel
  is 0**, status 0, no message but the histogram's line. The MGH writer refuses the type itself (FS-439), so `-odt float` is the natural next try.
- By default (rule A) the numbers are kept for ints, longs and floats, as from an int volume (24 bits: a float holds them exactly), noted; `reproduce` scales. To bytes and
  shorts both modes scale as FreeSurfer does: there is no one right small number for a colour.
- Checks: `resize::change_type_tests::a_colour_image_keeps_its_numbers` (fs.volume) and `validation/probes/fs-io/pictures.py`: 13 files of four kinds in 156 calls, `reproduce`
  FreeSurfer's in every one; the default's 30 colour volumes are Pillow's reading of the same files, number by number.
- The completeness table called `-it mat`, `svs`, `jpg` and `jpeg` "not ported" for FreeSurfer's own words: a MATLAB matrix of doubles prints `error: hips is not supported` in FreeSurfer (its stub for a
  library that is gone) and goes on; larmorx prints the same.
