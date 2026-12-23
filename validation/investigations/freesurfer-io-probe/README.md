# FreeSurfer 8.2.0's file helpers, as a black box (fs.io parts 1 to 16, 19, 30 to 34, 36 and 38 to 40)

The probe behind the **(observed)** marks and the validation plans (§9 and §18) of
[`specs/freesurfer-io.md`](../../../specs/freesurfer-io.md) for its part 1 (§1 to §9: the binary
readers and writers of one number on C streams and znz files, the file-name helpers and file tests,
the tab-separated tables, the byte swaps of a buffer, the zeroed allocation that ends the program)
and its part 2 (§10 to §18: the tags on C streams and znz files, the matrix tags, the binary colour
tables, a volume geometry's stored form, the tags of an `.mgz` and of FreeSurfer's NIfTI extension,
their lengths) and its part 3 (§19 to §24: NumPy `.npy` files read as volumes, two GIFTI helpers, the
b-value and gradient files, pulse-sequence names and gradient spaces of diffusion data) and its part 4 (§25
to §33: the volume formats' numbers and words, `mri_identify` and its format tests, the stem helpers,
Bruker's study folders, GE Signa's header test and the DICOM format probe) and its part 5 (§34 to §39: mosaics and
MATLAB `.mat` files written and read) and its part 6 (§40 to §47: volumes read by name, MGH and MGZ volumes, the
tags after an MGH volume's data, FreeSurfer's `.xfm` reader, tkregister's registration files) and its part 7 (§48 to
§55: Bruker ParaVision studies: a parameter line split, the reconstruction's sizes, the reconstruction, the
acquisition, the geometry, a study read whole or as a header and its voxels) and its part 8 (§56 to §64: FreeSurfer's
2-D images: made and freed, sized, copied, cleared, their frames copied, scaled, reduced) and its part 9 (§65 to §74:
text colour tables read, their tissue-type lines, the default table, tables of random colours, the counts, tests and
lookups, a table written and printed, the tissue-type schemas, merging) and its part 10 (§75 to §82: the registration
files' rest, labels read, written, made and copied, control points, the annotation tables, point sets) and its part 11
(§84 to §86: volumes written by name and by type, point-set files read; §83's GIFTI reader is fs.surfio's) and its
part 12 (§87 to §89: a label's coordinates converted, one frame of a volume written) and its part 13 (§90 to §92: MGH
and MGZ volumes written, the tags after their voxels) and its part 14 (§93 to §96: NIfTI files and NIfTI-1 pairs
written), and, on their commands with a few more, its part 15 (§97 to §99: NIfTI files and pairs read), part 16 (§101
to §103: ANALYZE volumes read and written), part 30 (§134: volumes read whole with their non-finite voxels removed),
part 31 (§136: the conformed-size checks and the command lines), part 33 (§142: GCA morphs read as volumes) and part 19
(§104, §105: COR folders, bshort and bfloat volumes read and written), parts 34, 36, 38 and 39 (§144, §145, §150,
§154, §157, §158: transforms read, sampled, applied, inverted, converted, composed and written, GCA morphs written)
and parts 32 and 40 (§138, §140, §160: a volume's dimensions reordered, a label's overlap with another removed); and
the names of the CMA labels ([`specs/freesurfer-volume.md`](../../../specs/freesurfer-volume.md) §23).
**Open to the clean-room implementer of that spec**: the files here hold only calls of FreeSurfer's
functions (and of the C library's and zlib's) by name, the reading and printing of their arguments
and results, and a comparison loop; no FreeSurfer code, nothing written from its source. The
implementer runs the prebuilt probe (below) and the comparison loop; building the probe reads the unit
oracle's build tree, which is closed to FreeSurfer's clean-room implementers, so they never build it.
Later parts of the spec add their commands to the same probe.

| File | What it is |
|---|---|
| `fs_io_probe.cpp` | the probe: a batch of calls from a file, each in a child process of its own; its commands below |
| `gifti_statics.cpp` | part 3's calls by name of two GIFTI helpers that FreeSurfer's library does not export (`gifti_alloc_and_add_darray`, `gifti_get_DA_value_2D`): `build.sh` compiles it with the library's GIFTI source file included and that file's own compile command; it holds no FreeSurfer code |
| `build.sh` | builds it with the unit oracle's compiler (Ubuntu's GCC 8.4.0) and FreeSurfer's flags against `<workspace>/oracles/freesurfer-8.2.0-unit` (queue item 3.1-02): `build.sh <workspace> <output>` (the spec writer's or the orchestrator's step, not the implementer's) |
| `compare.py` | the comparison loop of the spec's §9, §18, §24, §33, §39, §47, §55, §64, §74, §82, §86, §89, §92 and §94: 7 groups of seeded cases and 2 of fixed cases (`irules1`, `irules1b`; 2,601 calls) for part 1, 4 groups of seeded cases and 1 of fixed cases (`irules2`) for part 2, 3 groups of seeded cases and 1 of fixed cases (`irules3`) for part 3, 4 groups of seeded cases and 1 of fixed cases (`irules4`) for part 4, 5 groups of seeded cases and 1 of fixed cases (`irules5`) for part 5, 5 groups of seeded cases and 1 of fixed cases (`irules6`) for part 6, 4 groups of seeded cases and 1 of fixed cases (`irules7`) for part 7, 4 groups of seeded cases and 1 of fixed cases (`irules8`) for part 8, 4 groups of seeded cases and 1 of fixed cases (`irules9`) for part 9, 5 groups of seeded cases and 1 of fixed cases (`irules10`) for part 10, 3 groups of seeded cases and 1 of fixed cases (`irules11`) for part 11 (`imwrw` through part 13's MGH writer), 3 groups of seeded cases and 1 of fixed cases (`irules12`) for part 12 (`imwfw` through that writer too), 2 groups of seeded cases and 1 of fixed cases (`irules13`) for part 13, 2 groups of seeded cases and 1 of fixed cases (`irules14`) for part 14, the same for parts 15 (`irules15`), 16 (`irules16`), 19 (`irules19`), 30 (`irules30`) and 33 (`irules33`), 1 and 1 (`irules31`) for part 31, 1 of fixed cases (`icma`) for the labels' names, run on the probe (four times: plainly, plainly again in another process with the stack below each call zeroed, and in two guard runs, through the oracle-output cache) and on a candidate program that takes the same commands; `list`, `refs`, `compare` |
| `dump_diff.py` | two dumps of a group (`compare.py refs --dump`), for instance before and after a rebuild of the probe: the lines that differ, by kind (memory in both, in one, in neither); exit 1 when a line that is no memory line in either differs (relay 32) |

The prebuilt probe: `<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_io_probe`; its guard runs use
the fs.maths probe's guard allocator, `guard_malloc.so` beside it
([`../freesurfer-maths-probe/`](../freesurfer-maths-probe/README.md)). Its build (the larmorx commit,
the `build.sh`, the SHA-256) is recorded in that folder's `BUILD_INFO.txt` for the orchestrator's
check; the implementer only runs it (every other access to the unit oracle's folder, reading or hashing
a file in it included, counts as opening FreeSurfer's build tree).
Run it from that path when checking the hashes the spec records: they were recorded there, and a copy under a
path of another length places the program's stack elsewhere, so a line whose value FreeSurfer takes from memory it
never wrote can come out otherwise (relay 32's finding; `dump_diff.py` compares two runs' lines).

## Running it

```sh
fs_io_probe batch <file>      # or - for standard input
```

Each line of the file is one call: `[@<seconds>] [+gdiagno=<n>] [+gdiag=<hex>] [+env=<NAME>=<value>] [+zpi=<n>]
[+zpo=<n>] <command> <arguments>`. Before the first call the probe makes the **fixture** (below) in the folder `fx`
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
variable for that call (a value holds no blank). `+zpi=<n>` and `+zpo=<n>` set the two process-wide paddings of an
ANALYZE series' numbers, `N_Zero_Pad_Input` and `N_Zero_Pad_Output` (-1 without them; the spec's §101 and §102); with
`+zpo=` the line's result ends with `N_Zero_Pad_Output`'s value after the call. Standard error is byte-oriented before
the call (as in a program that has written to it). The loop's runs start from an environment of `PATH`, `LC_ALL=C` and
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

### Encodings of part 2

Each is one token (no blank inside); the parts of a matrix are separated by `/`, those of a geometry, a
colour table and a frame by `,` (a frame's matrix keeps its `/`).

| Kind | Form |
|---|---|
| matrix | `null` (none), or `m<rows>/<cols>/<bits>/...`: a matrix of that size (`m0/4` has no rows) and its elements' float bits row by row; printed as `<rows> <cols>` and the elements' bits row by row, or `null` |
| geometry | `g<valid>,<width>,<height>,<depth>,<18 float bits>,<name field>`: the 18 floats are `xsize ysize zsize x_r x_a x_s y_r y_a y_s z_r z_a z_s c_r c_a c_s s_r s_a s_s`; the name field is `x` and the hex of its first bytes (at most 1,024: the field's bytes after them are zeros), so a name with an earlier, longer name's rest after its NUL is written as those bytes. Printed the same way, as separate tokens: `<valid> <width> <height> <depth>`, the 18 bits, and the name field's bytes up to its last byte other than 0 |
| colour table | `null`, or `c<version>,<nentries>,<file name>[,<index>/<name>/<ri>/<gi>/<bi>/<ai>]...` (names as strings, 1,023 bytes at most, no NUL; the places not given are empty); printed as `<version> <nentries> <file name to its NUL>`, then each entry in place order, 64 at most, as `<index> <name to its NUL> <ri> <gi> <bi> <ai>` and the bits of `rf gf bf af`, then the count of entries and an FNV-1a-style 64-bit hash (starting value 1469598103934665603, which is one digit short of FNV-1a's usual offset 14695981039346656037 and kept as built, prime 1099511628211; 16 hex digits) of all the entries' printed forms, each as its tokens joined by single blanks and followed by a newline; `null` for no table |
| frame | `f` and 44 fields: `type`, `TE TR flip TI TD` (float bits), `TM` (double bits), `sequence_type`, `echo_spacing echo_train_len`, the read, phase and slice directions (9 float bits), `label`, the 1,024-byte name field (as a geometry's), `dof`, the matrix (`null` for none), `thresh` (float bits), `units`, `DX DY DZ DR DP DS bvalue` (double bits), then four times `<ramp> <flat>` (64-bit integers) and `<amp>` (double bits); printed as its 44 fields in the same order, separate tokens, the matrix as above |

### Commands of part 2

| Command | Calls | Prints |
|---|---|---|
| `tagwc op...` | `o.bin` created; each operation on the C stream: `s <tag> <len>` `TAGwriteStart` (its `here` preset to -7777), `e <there>` `TAGwriteEnd`, `w <tag> <len> <S>` `TAGwrite` with a buffer of `len` bytes or more (the string, then zeros; `len` not negative), `m <tag> <matrix>` `TAGwriteMatrix` [§11, §12] | per operation its name, its result (`s` also `here`), then `\|` and the file's bytes |
| `tagwz g op...` | `o.bin` created by `znzopen(..., g)` (g 1 compressed); `s`, `e` as above (`znzTAGwriteStart`, `znzTAGwriteEnd`), `m <tag> <matrix>` `znzWriteMatrix` [§11, §12] | as `tagwc`'s; the file's bytes as zlib's `gzread` gives them |
| `tagrc S op...` | `S` as `cread`'s; the stream opened (failing: `nofile` and `errno`); `t` `TAGreadStart` (`len` preset to -7777), `k <tag> <len>` `TAGskip`, `d <len>` `TAGread` into a buffer of 0xee bytes at least as long as the length and the file, `m` `TAGreadMatrix` [§11, §12] | per operation its name and: `t` the tag and `len`; `k` the count; `d` the result and the buffer's first `len` bytes (the file's size for a negative `len`); `m` the matrix and `errno` after it; then `\|`, `ftell`, the end-of-file and error flags and `errno` |
| `tagrz m S op...` | `m` and `S` as `zread`'s; `t <zl>` `znzTAGreadStart(fp, &len, zl)`, `k <tag> <len>` `znzTAGskip`, `m` `znzReadMatrix` [§11, §12] | as `tagrc`'s; at the end `\|`, `znzeof`, `znztell` and `errno` |
| `cmdl S...` | `TAGmakeCommandLineString` of the strings (a buffer of 1 MiB) [§11] | its result and the line |
| `ctw s ct` | the table written to `o.bin`: `s` 0 `CTABwriteIntoBinary` on a C stream, `0n` the same with no stream, 1 `znzCTABwriteIntoBinary` on a plain znz file, 2 on a compressed one, `1n` with no file [§13] | its result, `\|` and the file's bytes (decompressed; `nofile` when none was made) |
| `ctr 0 S`, `ctr 1 m S`, `ctr 0n`, `ctr 1n` | `CTABreadFromBinary` on a C stream of `S` (as `cread`'s), `znzCTABreadFromBinary` on a znz file (`m`, `S` as `zread`'s), or with no stream [§13] | the table, then `\|` and `ftell`, the end-of-file flag and `errno` (C stream) or `znzeof`, `znztell` and `errno` |
| `vgw g nifti shearless geom` | `VOL_GEOM::write(fp, nifti, shearless)` of the geometry on `o.bin` (`znzopen(..., g)`) [§15] | the file's bytes (decompressed) |
| `vgr m S nifti shearless geom` | the file as `zread`'s; `VOL_GEOM::read(fp, nifti, shearless)` into the given geometry [§15] | the geometry, then `\|`, `znzeof`, `znztell` and `errno` |
| `fsw g nifti writer...` | `o.bin` by `znzopen(..., g)` and `FStagsIO(fp, nifti)`; each writer in a row: `tag <tag> <len> <S>` `write_tag` (a buffer as `tagwc`'s), `mat <tag> <matrix>` `write_matrix`, `ctab <ct>` `write_old_colortable`, `frames <n> <frame>...` `write_mri_frames` of a header-only volume of n frames set to the given ones, `geom <shearless> <geom> <geom>` `write_gcamorph_geom`, `meta <format> <spacing> <k double bits>` `write_gcamorph_meta`, `labels <x> <y> <z> <label>...` `write_gcamorph_labels` (z fastest), `dof <d>` `write_dof`, `scan <te> <ti> <flip double> <field strength> <pedir S or null>` `write_scan_parameters` (floats as bits), `ras <geom>` `write_ras_xform`, `rasx <geom>` `write_ras_xform_extra`, `end` `write_endtag` [§16] | per writer its name and result, then `\|` and the file's bytes (decompressed) |
| `fsr m S nifti op...` | the file as `zread`'s and `FStagsIO(fp, nifti)`; each reader in a row: `t <zl>` `read_tagid_len` (`len` preset to -7777), `d <len>` `read_data` (a buffer as `tagrc`'s, `len` not negative), `m` `read_matrix`, `c` `read_old_colortable`, `f <n> <len>` `read_mri_frames` into a header-only volume of n frames (all fields 0, each matrix a 4 x 4 of zeros), `F <n> <len> <first> <last>` the same with only the fields `first` to `last` (0 to 43, the frame encoding's order) of each frame printed, `g <shearless> <geom> <geom>` `read_gcamorph_geom` into the two given geometries, `G` the same with only the first geometry printed, `e` `read_gcamorph_meta` (its three numbers preset to -7777), `l <x> <y> <z>` `read_gcamorph_labels` (preset to -7777), `o` `read_dof` (preset to -7777), `s <dlen>` `read_scan_parameters` into a header-only volume, `r <geom>` `read_ras_xform` and `x <geom>` `read_ras_xform_extra` into the given geometry, `k <tag> <len>` `skip_tag` [§17] | per reader its name and: `t` the tag and `len`; `d` the result and the bytes; `m` the matrix and `errno`; `c` the table; `f` the result and each frame; `F` the result and each frame's chosen fields; `g` the result and the geometries; `e` the result and the three numbers (the last as double bits); `l` the result and the labels; `o` the result and the number; `s` the result, the bits of TE, TI (float), flip angle (double), field strength (float) and the direction (`null`, or its bytes to its NUL within the `dlen - 19` bytes made for it); `r`, `x` the result and the geometry; `k` the count; then `\|`, `znzeof`, `znztell` and `errno` |
| `fsl what ...` | `FStagsIO`'s lengths: `tag <tag> <len> <nifti> <add>`, `mat <nifti> <add>`, `ctab <ct> <nifti> <add>`, `frames <n> <nifti> <add>`, `geom <S> <S> <nifti> <add> <shearless>`, `meta <add>`, `labels <x> <y> <z> <len> <nifti> <add>`, `dof <d> <add>`, `scan <pedir S or null> <add>`, `ras <add>`, `rasx <add>`, `end <add>` [§14] | the length |

### Commands of part 3

| Command | Calls | Prints |
|---|---|---|
| `npy S v` | `S` as `cread`'s (a string written to `d.bin`, or `@<name>` a fixture name); a new `fscnpy` object (as `MRIread` makes one) and its `npy2mri(name, v)` (`v` 1 verbose) [§20] | the volume: `null`, or its width, height, depth, frames, type, bytes per voxel, then its voxels as a string (element `c + r W + s W H + f W H D`, each as the machine stores it, little-endian; `novox` without voxels) |
| `gda v n k` | `gifti_set_verb(v)`; no image (`n` 0) or a new image without arrays (`n` 1); then `k` times `gifti_alloc_and_add_darray` [§22] | per addition 1 when it gave an array (0 for none) and, with an image, the image's count of arrays and 1 when the array given is its last; then the last array given: `null`, or its `intent`, `datatype`, `ind_ord`, `num_dim`, the six `dims`, `encoding`, `endian`, `ext_fname` (a string or `null`), `ext_offset`, its metadata's count, 1/0 for coordinate systems, 1/0 for data, `nvals`, `nbyper`, `numCS` and its extra attributes' count |
| `gdv a ord ndim d0 d1 type row col S` | no array (`a` 0), an array without data (1) or with the string's bytes as its data (2; exactly those bytes, one zero byte for an empty string); its `ind_ord`, `num_dim`, `dims[0]`, `dims[1]` and `datatype` (gifticlib's codes, the NIfTI type codes), the other fields 0; `gifti_get_DA_value_2D(array, row, col)` [§22] | the double's bits; a call that ends the program: `EXIT <status>` |
| `bvw w M S` | the file `o.txt` removed first; `DTIwriteBValues` (`w` `v`) or `DTIwriteBVectors` (`w` `g`) of the matrix `M` (part 3's matrix: `null`, or `m<rows>/<cols>/...` with any count of rows and columns, 0 included) into the file named by the string `S` [§23] | its result, then the file's bytes (`nofile` when it is not a file afterwards) |
| `psn S` | `DTIparsePulseSeqName(S, &b, &n)` of the string (a C string: it ends at its first NUL byte), `b` preset to the bits `7ff8deadbeef0001` and `n` to -7777 [§23] | its result, the bits of `b` and `n` |
| `bcs c d f×9 M` | a header-only volume (1 × 1 × 1, bytes, 1 frame) whose gradient space is `c`, direction cosines `x_r x_a x_s y_r y_a y_s z_r z_a z_s` the nine floats (bits) and gradients the matrix `M` (part 3's; `null` for none); `DTIbvecChangeSpace(volume, d)`; `Gdiag_no` from the line's `+gdiagno=<n>` (-1 without) [§23] | its result, the volume's gradient space after it and its gradients (the matrix, or `null`) |

### Commands of part 4

Part 4's commands that read files take a last argument `F`, **the case's files**: `-` for none, or entries
separated by commas, made in this order after the folder `w` (in `fx`) is removed and made again (empty):
`F<name>:<size>[+<offset>:<bytes>]...` a file of `<size>` zero bytes with `<bytes>` written from `<offset>` on
(bytes past `<size>` dropped), `U<name>:...` the same file then made unreadable (mode 0), `D<name>` a folder,
`L<name>:<target>` a symbolic link; names, targets and bytes as hex digits without the leading `x` of strings
(names relative to `fx`: `w/...` for the case's own files; a link's target relative to the link's folder). The
names a command is given are relative to `fx` too.

| Command | Calls | Prints |
|---|---|---|
| `sty S` | `string_to_type(S)` [§26] | the number |
| `tts n` | `type_to_string(n)` [§26] | the string |
| `mgvn k S` | the switch `MRIIO_Strip_Pound` set to `k`; `MRIgetVolumeName(S, buffer)` (a buffer of 64 KiB) [§26] | the string |
| `mid S F` | the case's files `F`; `mri_identify(S)` [§27-32]; then `COND_DumpConditions()` (the DICOM reader's condition stack, on standard error) | the number and `errno` |
| `isx T S F` | the case's files `F`; the format test `T` of the name `S`: `cor` `brik` `siemens` `genesis` `gelx` (`is_ge_lx`) `analyze` `mnc` `mgh` `bshort` `bfloat` `bhdr` `sdt` `gdf` `otl` `ximg` `nifti1` `nii` `nrrd` `curv` (`IDisCurv`) `signa` `bruker` (each `is_<T>` unless named) [§28, §30, §31] | its answer and `errno` |
| `idf H S F` | the case's files `F`; the helper `H` of the string `S`: `stem` `IDstemFromName`, `ext` `IDextensionFromName`, `name` `IDnameFromStem`, `type` `IDtypeFromStem`, `bstem` `bhdr_stem`, `bfirst` `bhdr_firstslicefname`, `bprecs` `bhdr_precisionstring`, `bprec` `bhdr_precision`, `bruk0`/`bruk1` `checkBrukerFiles(S, five name buffers zeroed first, 0 or 1)` [§29, §30] | its answer (a string, `null` or a number; `bruk`: the number and the five buffers' strings) and `errno` |
| `dcm Q S F` | the case's files `F`; the calls of `Q` in order, one letter each: `d` `IsDICOM(S)`, `s` `IsSiemensDICOM(S)`, `m` `mri_identify(S)` (in one process, so the kept answer of §32 is used); then `COND_DumpConditions()` [§32] | each call's answer and the `errno` after it |

`errno` is set to 0 after the probe's own file set-up (the removal of `o.bin`, which may fail; part 4's case
files) and before the first FreeSurfer call of a command; within a command it is what the calls leave.
`FS_DICOM_DEBUG` is set by the line's `+env=FS_DICOM_DEBUG=1`.

### Commands of part 5

A **matrix to write** is `m<rows>/<cols>/<bits>...` (real: each element's float bits, row by row) or
`c<rows>/<cols>/<real bits>/<imaginary bits>...` (complex: each element's two parts, row by row). A **matrix
printed** is `null`, or its type (1 real, 2 complex), rows and columns and its elements' bits row by row (a complex
element's real then imaginary part); one of more than 65,536 elements as `fnv<FNV-1a 64>` of those bits' bytes
(little-endian, in the same order). A data file `D` is `x<hex>` (written to `d.bin` first) or `@<fixture name>`.
A file name to write `S` is a string (relative to `fx`): `o.mat` (removed before the call and after its bytes are
printed), `d` (a folder), `missing/o.mat`, `ro/o.mat`, `nr` (the unreadable file: its bytes, `x`, are printed; the
fixture's own files are never removed). `Gdiag` and `Gdiag_no` by the line's `+gdiag=` and `+gdiagno=` (`DIAG_SHOW`
is `40`, `DIAG_VERBOSE` `10000000`).

| Command | Calls | Prints |
|---|---|---|
| `mvm cv rv sv ncv nrv ncm nrm k` | `VolSS2MosSS(cv, rv, sv, ncv, nrv, ncm, nrm, &cm, &rm, k ? &oob : NULL)` [§35] | the return, `cm`, `rm` (-7 where untouched) and `oob` (7 where untouched or not given) |
| `mmv cm rm ncm nrm ncv nrv nsv k` | `MosSS2VolSS(cm, rm, ncm, nrm, ncv, nrv, nsv, &cv, &rv, &sv, k ? &oob : NULL)` [§35] | the return, `cv`, `rv`, `sv`, `oob` (as `mvm`) |
| `mck` | `CheckMosaic()` [§35] (its lines on standard output) | the return |
| `mip` | `Matlab_Install_printf` of a function of the probe's [§38] | the return |
| `mlw N M S` | `MatlabWrite(M, S, N)`, `N` a string or `null` [§36] | the return, `errno`, the file's bytes (`nofile` when it is not a regular file) |
| `mfw N r c b... S` | `MatFileWrite(S, floats, r, c, N)` with the `max(0, r c)` float bits `b` [§36] | as `mlw` |
| `mlr k D` | `MatlabRead(D)` (`k` 1) or `MatlabRead2(D)` (`k` 2) [§37] | the matrix and `errno` |
| `mfr t D` | `MatFileRead(D, t)` [§38] | `null`, or the structure's type, rows, columns, imaginary flag, name length and version and its data (`t` 0: rows × columns bytes; `t` 4: rows × columns floats, as bytes; `x` when that count is 0 or below; more than 65,536 bytes as `fnv<FNV-1a 64>`; `data` for another `t`; `null` when there is none); then `errno` |
| `mrc V D` | `ReadMatlabFileContents(D)`: `null`, or the count of variables, `MLFCprint(stdout, …)`'s return (its lines on standard output) and `MLFCfree`'s; then, when `V` is not `null`, `ReadMatlabFileVariable(D, V)` [§38] | those, the matrix and `errno` |

### Commands of part 6

Part 6's commands take part 4's last argument `F`, the case's files, with one more kind of entry:
`G<name>:<cut>:<size>[+<offset>:<bytes>]...`, the same bytes written **compressed** (zlib's gzip stream at level 6),
then the compressed file's last `<cut>` bytes removed (0: whole). A **volume printed** is `null`, or: width, height,
depth, frames, type, the first and last image numbers; the bits of the voxel sizes, the three direction cosines and
the centre (15 floats); the RAS flag; the bits of the axes' starts and ends, the field of view, the slice thickness,
the pixel size, TR, TE, TI (12 floats); the flip angle's bits (double) and the field strength's (float); the degrees
of freedom, the version and the intent; the count of command lines and each (a string); the talairach transform's
name (a string), whether the transform is to be freed, the linear transform and its inverse (each `null` or 16 double
bits, row by row); the phase-encoding direction (a string or `null`); the auto-align and original RAS-to-voxel
matrices (`null` or rows, columns and float bits); the morph's warp format, spacing and `exp_k` (double bits), its
two geometries (part 2's form without their four integers, which a volume keeps unset unless its file holds a
morph geometry: memory never written), its affine (a matrix) and its labels (`null` or their 32-bit integers, x slowest, as
bytes); the frames (`null`, or each frame in part 2's form); the colour table (part 2's form); the volume's name (a
string); the voxel-to-RAS matrix (`null` or 16 float bits) and its inverse (a matrix); the voxels (`novox`, or their
bytes as stored in memory, little-endian; more than 65,536 bytes as `fnv<FNV-1a 64>`). In every string, and in the
call's standard output and error, the fixture's absolute folder is printed as `<fx>`, so that a line does not depend
on where the loop runs (the lengths of names that hold that folder still do: no case here builds a name near
FreeSurfer's 1,024-byte limits from it).

| Command | Calls | Prints |
|---|---|---|
| `mrh t k S F` | the frame-list switch `MRIIO_Strip_Pound` set to `k`; the case's files `F`; `MRIreadHeader(S, t)` [§41, §42] | the volume and `errno` |
| `mri k S F` | the switch to `k`; `MRIreadInfo(S)` [§42] | the volume and `errno` |
| `mrd t k S F` | the switch to `k`; `mri_read(S, t, 1, -1, -1, NULL)` (with the voxels; the frames from the name) [§41, §42] | the volume and `errno` |
| `mgr v f S F` | `mghRead(S, v, f)` (`v` 1: with the voxels) [§43, §44] | the volume and `errno` |
| `xfm S F` | `input_transform_file(S, &g)`, `g` zeroed first with its type set to 7 (untouched) [§45] | the status; `g`'s type, its inverse flag and, for a linear transform, its matrix and inverse (16 double bits each, or `null`); for a concatenated one, the count and each part the same way (at most 8, two levels); then `errno` |
| `rrr S F` | `regio_read_register(S, &subject, &inplane, &between, &intensity, &R, &method)`, the numbers set to -7 and the pointers to none first [§46] | the result, the subject (a string or `null`), the three numbers' bits, `R` (a matrix or `null`), the method and `errno` |

`MRIreadType` is not called: it runs FreeSurfer's licence check first (§42 says what it adds).

### Commands of part 7

Part 7's commands that read files take part 4's last argument `F`, the case's files; the names they are given are
relative to `fx` (`w/...`). A **reconstruction record printed** is its fields in order: the transposition, the field
of view (three double bits), the sizes (three integers), the Fourier sizes (three), the voxel sizes (three double
bits), the offsets (three), the read, phase and slice offsets (double bits), the gradient matrix (nine double bits),
the type and the dimension. Before a reader is called, each of the caller's variables holds a mark: integers -7,
doubles -7.0 (so a value the file does not give shows as the mark). Messages that name a file name it as given
(relative); the fixture's absolute folder is printed as `<fx>` as in part 6.

| Command | Calls | Prints |
|---|---|---|
| `bsp S` | `splitParameterValue(line, name, value)`: `line` a buffer of the string `S`'s bytes and a zero byte (`S` at most 4,000 bytes); `name` and `value` buffers of 4,096 bytes each holding the string `?` first (the readers' own buffers are smaller: FS-259) [§49] | the result, the name, the value and the line afterwards (each a string, to its first zero byte) |
| `bd3 S F` | the case's files `F`; `readBrukerD3proc(S, &width, &height, &depth, &type, &frames)`, the five integers at -7 [§50] | the result, the five integers and `errno` |
| `brc S F` | `readBrukerReco(S, &record)`, the record's fields at their marks [§51] | the result, the record printed and `errno` |
| `bacq S F` | `readBrukerAcqp(S, &TR, &TE, &TI, &flip, &record)`, the four doubles at -7.0 and the record's fields at their marks [§52] | the result, the four doubles' bits, the record printed and `errno` |
| `bvx w h d R` | a volume header of the extents `w h d` (`MRIallocHeader(w, h, d, MRI_UCHAR, 1)`), then `buildVoxToRASTransform(volume, &record)` with the record `R` given as one token, `<transposition>,<dimension>,<voxel sizes x3>,<offsets x3>,<read>,<phase>,<slice>,<gradient matrix x9>` (doubles as their 16 hex digits; the fields not given at their marks) [§53] | the result; the volume's centre (c_r, c_a, c_s), direction cosines (x_r, x_a, x_s, y_r, ..., z_s) and voxel sizes as float bits (15); the RAS flag |
| `bkr v S F` | `brukerRead(S, v)` (`v` 1: with the voxels) [§54] | the volume (part 6's form) and `errno` |
| `brv t w h d S F` or `brv null S F` | a volume `MRIalloc(w, h, d, t)` (zeros; or no volume), then `readBrukerVolume(volume, S)` [§54] | the result; when it is 1 the volume (part 6's form), else `-` (on 0 the call has freed the volume); `errno` |

A study is read through `mri_read` with part 6's `mrd` (`mrd 18 0 <study> F` by its type, `mrd -1 0 <study> F` found by
its name). Part 7's commands cannot reach the licence check (`licence_reach.py`, below).

### Commands of part 8

Part 8's commands call FreeSurfer's 2-D image functions (the spec's §56 to §63). Each command's first argument `G` is
the value `Gerror` takes before the call; the line ends with `Gerror`'s value after it. An **image given** is one
token: `N` (no image), or `<rows>,<cols>,<format>,<frames>,<bufsize>,<rows in use>,<cols in use>,<xsize>,<ysize>,x<bytes>`:
`ImageAlloc(rows, cols, format, frames, bufsize)`, then the extents in use (`rows`, `cols`) set to the given ones
unless they are -7, the two pixel sizes set to the given floats (their 8 hex digits), and the bytes copied into the
pixels from their start (at most as many as the pixels have: `bufsize` when it is given, else `sizeimage × frames`).
An **image printed** is `N`, or its fields in order: the frames, the stored rows and columns, the rows and columns in
use, the first row and column, the format, `numcolor`, `numpix`, `sizepix`, `sizeimage`, `imdealloc`, the first
pixel's offset from the pixels' start (`N`: none), the two pixel sizes' bits; then `B-` when it has no pixels, else
its pixels' bytes (`sizeimage × frames` of them, at most as many as the probe gave an image it made): a string when
they are at most 128, else `fnv` and the 16 hex digits of their FNV-1a 64 hash (offset basis `cbf29ce484222325`,
prime `100000001b3`). The probe forgets an image the call will free (`ImageCopy` into a smaller image, `ImageReduce`
into one too small, `ImageFree`), so a new image at its address is printed whole.

| Command | Calls | Prints |
|---|---|---|
| `ial G rows cols format frames bufsize` | `ImageAlloc(rows, cols, format, frames, bufsize)` [§57] | the image |
| `ifr G I` | `ImageFree(&image)` of the image given (`N`: of no image) [§57] | the result, then `null` or `set` (the pointer afterwards) |
| `icp G I J` | `ImageCopy(I, J)` [§59] | `I`, then the image returned |
| `ica G I r0 c0 rows cols v frame` | `ImageClearArea(I, r0, c0, rows, cols, v, frame)`, `v` a float's bits [§60] | the result and `I` |
| `ick G I J rows cols frames` | `ImageCheckSize(I, J, rows, cols, frames)` [§58] | the result |
| `iss G I rows cols` | `ImageSetSize(I, rows, cols)` [§58] | the result and `I` |
| `icf G I J start n dst` | `ImageCopyFrames(I, J, start, n, dst)` [§61] | the result and `J` |
| `irs G I J s` | `ImageRescale(I, J, s)`, `s` a float's bits [§62] | `I`, then the image returned |
| `isd G I J s`, `isu G I J s` | `ImageScaleDown(I, J, s)`, `ImageScaleUp(I, J, s)` [§62] | the result, `I` and `J` |
| `ird G I J` | `ImageReduce(I, J)` [§63] | the image returned |
| `ic1 G I J axis K`, `ir1 G I J axis K` | `ImageConvolve1d(I, J, kernel, length, axis)`, `ImageReduce1d(...)`, the kernel `K` its floats' bits separated by commas [§63] | `J` |

Part 8's commands cannot reach the licence check (`licence_reach.py`, below).

### Commands of part 9

Part 9's commands call FreeSurfer's text colour-table functions (the spec's §66 to §73). Each command's first argument
`G` is the value `Gerror` takes before the call; the line ends with `Gerror`'s value after it. A **table given** is
one token: `null` (no table), or `k<version>,<nentries>,<idbase>,<file name>,<schema>[,<index>/<name>/<ri>/<gi>/<bi>/
<ai>/<rf>/<gf>/<bf>/<af>/<tissue type>/<count>]...` (the names as strings, 1,023 bytes at most, no NUL; the float
colours as their bits; the places not given empty; no tissue-type table). A **table printed** is `null`, or its
version, place count, `idbase`, file name (to its NUL; the fixture's absolute folder as `<fx>`) and schema name; then
each entry in place order, 64 at most, as `<index> <name> <ri> <gi> <bi> <ai>`, the bits of `rf gf bf af` and `<tissue
type> <count>` (left out for the tables `CTABalloc` makes, whose last two fields FreeSurfer never writes); then the
count of entries and the FNV-1a 64 hash (offset basis `cbf29ce484222325`, prime `100000001b3`) of all their printed
forms, each as its tokens joined by single blanks and followed by a newline; then `tt` and its tissue-type table the
same way (its entries' last two fields left out for a schema's table, `CTABalloc`'s; its own tissue-type table as
`null` or `set`). A **table file** is `x<hex>` (those bytes written to `t.ctab` in the fixture folder) or `@<name>`
(a fixture name as it is). A **seed** is `n` (`setRandomSeed` not called: with `FREESURFER_SEED` set by `+env=` the
draws start from it, else from the clock, and the loop never gives one) or the number `setRandomSeed` is called with.
The **default table's environment** `C sd bvec`: `C` the text of `FreeSurferColorLUT.txt` written into the fixture's
folder `h`, `FREESURFER_HOME` set to that folder for the call (`-`: the folder without that file; `null`:
`FREESURFER_HOME` not set; the folder holds no licence file), `sd` 1 for `SUBJECTS_DIR` set to the fixture folder, 0
for it not set, `bvec` a string for `FS_DESIRED_BVEC_SPACE` or `null` for it not set.

| Command | Calls | Prints |
|---|---|---|
| `cra G F k` | `ctabDuplicates` set to -7, then `CTABreadASCII2(file, k)` (`k` 0 or 1), or `CTABreadASCII(file)` (`k` `a`) [§66, §67] | the table, `ctabDuplicates`, `errno` |
| `crt G F` | `CTABreadASCIIttHeader(file)` [§67] | the table, `errno` |
| `ctd G C sd bvec` | `CTABreadDefault()` in that environment [§68] | the table |
| `cts G seed T schema C sd bvec` | the seed, then `TissueTypeSchema(T, schema)` (the schema a string) in that environment [§72] | the table returned, then `same` when it is `T`, else `other` |
| `cal G seed n` | the seed, then `CTABalloc(n)` [§69] | the table (no tissue types or counts), `errno` |
| `cun G seed T nmax`, `crn G seed T` | the seed, then `CTABunique(T, nmax)`, `CTABrandom(T)` [§69] | the result and `T` |
| `ccr G T stop` | `CTABcountRepeats(T, stop)` [§69] | the result |
| `cq G T op...` | each operation in order on `T` [§70]: `nv` `CTABgetNumberOfValidEntries`, `nt` `CTABgetNumberOfTotalEntries`, `iv:<i>` `CTABisEntryValid`, `he:<i>` `CTABhasEntry`, `rgb:<i>` `CTABrgbAtIndexi`, `cn:<i>:<len>` `CTABcopyName` into a buffer of `len` bytes filled with `~` first (4,096 at most), `ra:<r>:<g>:<b>` `CTABrgb2Annotation`, `ni:<name>` `CTABentryNameToIndex`, `na:<name>` `CTABentryNameToAnnotation`, `ai:<i>` `CTABannotationAtIndex`, `fa:<a>` `CTABfindAnnotation`, `fi:<a>` `CTABfindIndexFromAnnotation`, `fr:<r>:<g>:<b>` `CTABfindRGBi`, `fn:<name>` `CTABfindName`, `fd` `CTABfindDuplicateNames` (the names as strings; every output set to -7 first) | for each operation its name, its result, its outputs (`rgb` three, `cn` the buffer's `len` bytes, `iv` `nv` `nt` `ai` `fa` `fi` `fr` `fn` one), then `Gerror` |
| `cpw G T W` | `CTABwriteFileASCII(T, name)`: `W` `-` for `o.ctab` (removed first), `@<name>` a fixture name, or a string [§71] | the result, `errno`, then for `-` the file's bytes (`nofile` when there is none) |
| `cps G T` | `CTABprintASCII(T, stdout)` [§71] | the result (the table's text is the call's standard output) |
| `cme G T M` | `CTABmerge(T, M)` [§73] | the result and `T` |

`DIAG_INFO` for `cpw` and `cps` is the line's `+gdiag=10000`. Part 9's commands cannot reach the licence check
(`licence_reach.py`, below).

### Commands of part 10

Part 10's commands call FreeSurfer's functions of the spec's §75 to §81 (the registration files' rest, labels,
control points, annotation tables, point sets); each line ends with `Gerror`'s value after the call (it is 0 before).
A **name** is a string or `null` (none); a **case** `F` is part 6's (`make_case`: `-` for an empty `w`); the files a
writer leaves are printed as **the folder `w` listed**: every entry under `w` in name order, a folder as `<path>/`
followed by its own listing, a file as `<path>` and its bytes (a string; more than 65,536 bytes as `fnv<FNV-1a 64>`),
a link as `<path>@` and its target, each listing ended by `.`. A **matrix** is part 2's (`m<rows>/<cols>/<bits>...`)
and is printed as part 2's (`null` or `<rows> <cols>` and the bits). **SUBJECTS_DIR** `sd` is `null` (not set),
`x<hex>` (set to that text, relative to the fixture) or `fx<hex>` (the fixture's absolute folder, a slash and that
text). A **label given** is one token: `null`, or `L<max_points>,<n_points>,<coords>,<name>,<subject>,<space>,<avg_stat
bits>,<vertex-index table>` followed by exactly `max_points` places `,<vno>/<x>/<y>/<z>/<xv>/<yv>/<zv>/<deleted>/<stat>`
(the strings as strings; `x`, `y`, `z`, `stat` as float bits, `avg_stat` as double bits; the table `-` for none or
`i<a>:<b>:...` with `max_points` integers; no transforms, no template, surface or hash). A **label printed** is `null`,
or `max_points`, `n_points`, `coords`, the name and the subject (to their NUL; the fixture's absolute folder as
`<fx>`), the space (to its NUL within its 100 bytes), `avg_stat`'s bits, then the `max_points` places as one token
(`<vno>/<x>/<y>/<z>/<xv>/<yv>/<zv>/<deleted>/<stat>` joined by `;`, the floats as 8 hex digits; `-` for none; more
than 2,000 characters as `fnv<FNV-1a 64 of that text>`), the vertex-index table (`-`, or its entries joined by `:`:
the given label's count, or the source's for `lcp`), and the forward and inverse Talairach transforms (`null` or 16
doubles' bits each). **Points** are `-` (none) or `p<x>/<y>/<z>` joined by `;` (double bits).

| Command | Calls | Prints |
|---|---|---|
| `rpr S ip bp in R m` | `regio_print_register(stdout, S, ip, bp, in, R, m)` (`ip`, `bp`, `in` float bits) [§75] | the result (the text is the call's standard output) |
| `rwr N S ip bp in R m F` | the case, then `regio_write_register(N, ...)` [§75] | the result, `errno`, the folder `w` listed |
| `rrx N k F` | the case, then `regio_read_mincxfm(N, &R, k ? &info : NULL)` (`R` and `info` none first) [§75] | the result, `errno`, `R` (or `null`), `info` (or `null`) |
| `rwx N R I F` | the case, `FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING` set to `D`, then `regio_write_mincxfm(N, R, I)` (`I` a name or `null`) [§75] | the result, `errno`, the folder `w` listed |
| `rrm N F` | the case, then `regio_read_registermat(N)` [§75] | the matrix (or `null`), `errno` |
| `lrd S N sd F` | `SUBJECTS_DIR`, the case, then `LabelRead(S, N)` [§77] | the label, `errno` |
| `lwr L N sd F` | `SUBJECTS_DIR`, the case, then `LabelWrite(L, N)` [§78] | the result, `errno`, the folder `w` listed |
| `lal n S N sd` | `SUBJECTS_DIR`, then `LabelAlloc(n, S, N)` [§78] | the label, `errno` |
| `lre L n` | `LabelRealloc(L, n)` [§78] | `none`, `same` (the label given) or `other`, then the label returned |
| `lcp L D sd` | `SUBJECTS_DIR`, then `LabelCopy(L, D)` (`D` a label or `null`) [§78] | `none`, `same` (`D`) or `other`, then the label returned |
| `ldu L` | `LabelRemoveDuplicates(L)` [§78] | the result, then `L` |
| `lhv L v...` | `LabelHasVertex(v, L)` for each `v` [§78] | each result |
| `crd N F` | the case, then `MRIreadControlPoints(N, &count, &useRealRAS)` (both -7 first) [§79] | `null`, or `pts` and the points' coordinates (double bits, `count` points); then `count`, `useRealRAS`, `errno` |
| `cwr P n u N F` | the case, `FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING` set to `D`, then `MRIwriteControlPoints(P, n, u, N)` (`n` at most the points given; no points: a null array) [§79] | the result, `errno`, then the file `N`'s bytes with `written by <the effective user's name> on ` shown as `written by U on ` (`nofile` when `N` is no file) |
| `cfp w h d t s xs ys zs xr xa xs yr ya ys zr za zs cr ca cs f n u P` | a volume of `w` x `h` x `d` voxels (4,096 at most) of type `t` and one frame, its bytes `(s + 101 i) mod 256`, the voxel sizes, direction cosines and centre given (float bits), `ras_good_flag` 1, its cache made again (`MRIreInitCache`); then `MRIfillPoints(volume, f, n, u, P)` [§79] | the result, then the volume's bytes |
| `atr H T op...` | the annotation tables' home `H`: `null` (`FREESURFER_HOME` not set), `-` (`FREESURFER_HOME` the fixture's folder `h`, without the table file), `hx<hex>` (`h` holding `Simple_surface_labels2009.txt` with those bytes), `cx<hex>` (`FREESURFER_HOME` not set, that file in the fixture folder itself, the working folder); `T` a name for `annotation_table_file` or `null`; then each operation [§80]: `rd` `read_annotation_table`, `rn:<name>` `read_named_annotation_table`, `ai:<a>` `annotation_to_index`, `ia:<i>` `index_to_annotation`, `in:<i>` `index_to_name`, `an:<a>` `annotation_to_name`, `pt` `print_annotation_table(stdout)`, `pc` `print_annotation_colortable(stdout)`, `sc:<table>` `set_atable_from_ctable` (a part-9 table given) | per operation its name, its result (`in` and `an` a string, `an` then the index) and `Gerror` |
| `pss op...` | one `fsPointSet`, each operation in order [§81]: `ad:<x>:<y>:<z>:<v>` `add(x, y, z, v)`, `ap:<x>:<y>:<z>:<v>:<index>:<count>:<name>` `add(point)`, `st:<i>:<x>:<y>:<z>:<v>` `set(i, x, y, z, v)`, `sp:<i>:<x>:<y>:<z>:<v>:<index>:<count>:<name>` `set(i, point)`, `gt:<i>` `get(i)`, `np` `npoints()`, `cl` `clear()`, `rm:<i>` `remove(i)`, `zc:<k>` and `zi:<k>` the flags `IncludeZeroCount` and `IncludeZeroIndex`, `vs:<text>` its space name, `pr` `print(stdout)`, `pc` `printCoords(stdout)`, `sv:<file>`, `sc:<file>`, `wc:<file>` `save`, `save_as_ctrlpoint`, `writeCoords`, `wt:<file>:<lta>` `writeCentroidTable(file, lta)` (the numbers double bits; `<file>` a name, or empty for `w/o.txt`, removed first) | per operation its name and: `ad`, `ap`, `st`, `sp`, `np`, `pr`, `pc` their result; `gt` the point's x, y, z, value (bits), index, count and name; the writers their result (1 for `true`) and the file's bytes (`nofile` when there is none) |

`DIAG_SHOW` for `ldu`, `crd` and `cwr` is the line's `+gdiag=40`. The coordinates and values are doubles (`x`, `y`, `z`,
`value`) or floats as each function takes them. `rrm` can reach the licence check (its reader reads LTA files);
part 10's other commands cannot (`licence_reach.py`, below); no part-10 line sets `+gdiagno=`.

### Commands of part 11

Part 11's commands call FreeSurfer's functions of the spec's §84 and §85 (volumes written by name and by type, point-set
files read); each line ends with `Gerror`'s value after the call (it is 0 before). A **case** `F` is part 6's; the
folder `w` is listed as part 10's, except that a file whose first two bytes are `1f 8b` (gzip) is printed as `gz` and
the bytes zlib's `gzread` gives (the compressed bytes themselves are not compared). A **volume given** is one token
`V<w>/<h>/<d>/<frames>/<type>/<seed>/<suffix>/<b-values>`: a volume of `w` x `h` x `d` voxels and that many frames
(4,096 voxels at most, frames included) of the type given (0 `uchar`, 1 `int`, 3 `float`, 4 `short`), made as
`specs/freesurfer-mri.md` §4's `MRIallocSequence` makes it (voxel sizes 1, the axes x (-1, 0, 0), y (0, 0, -1), z (0, 1,
0), the centre 0), its bytes `(seed + 101 i) mod 256` (the voxels' memory in order);
its **file-name suffix** `-` (none) or `x<hex>` (that text, as the multi-echo reader gives each echo's volume one); its
**b-values** `-` (none) or `<space>:<n>`: `n` b-values `((seed + i) mod 4) * 500` and `n` gradient rows whose
elements are `(((seed + 3 i + j) mod 9) - 4) / 8` (`i` the row, `j` the column, from 0), the gradient space `space`
(1 scanner, 2 voxel, others unknown).

| Command | Calls | Prints |
|---|---|---|
| `mwr k i N F V...` | the case, then `MRIwrite(V1, N, k ? <the volumes given, V1 first> : none, i)` [§84] | the result, `errno`, the folder `w` listed |
| `mwt t i N F V` | the case, then `MRIwriteType(V, N, t, i)` [§84] | the result, `errno`, the folder `w` listed |
| `lps N F` | the case, then `loadfsPointSet(N)` [§85] | the point set's space name (a string), its count, each point as `pss`'s `gt` prints it, the two flags `IncludeZeroCount` and `IncludeZeroIndex`, then `errno` |

`mwr` and `mwt` set FreeSurfer's own variable `SURFER_SIDEDOOR` for their call (as the volume probe's `devxfm` lines
do), which makes the licence check that `MRIwrite` runs first return at once, before any file is read; a candidate
makes no licence check (`specs/freesurfer-core.md` §19). A call that reaches `MRIwrite`'s or `MRIwriteType`'s end of
the program prints `EXIT <status>`; `loadfsPointSet`'s exceptions end FreeSurfer by an abort (`CRASH 6`, with the C++
run-time's two lines on standard error). No part-11 line writes a GIFTI file (its writer records the user's name and
the time: fs.surfio's part).

### Commands of part 12

Part 12's commands call FreeSurfer's functions of the spec's §87 and §88 (a label's coordinates converted, one frame of a
volume written); each line ends with `Gerror`'s value after the call (it is 0 before). A **label given** and **a label
printed** are part 10's, as is `SUBJECTS_DIR` `sd`; a **case** `F`, a **volume given** `V` and **the folder `w` listed**
are part 11's.

| Command | Calls | Prints |
|---|---|---|
| `lcv f L D sd w h d t xs ys zs xr xa xs yr ya ys zr za zs cr ca cs S` | `SUBJECTS_DIR`; a volume of `w` x `h` x `d` voxels (4,096 at most) of type `t` and one frame, its voxel sizes, direction cosines and centre given (float bits), `ras_good_flag` 1, its cache made again (`MRIreInitCache`); the label `L`, which holds a surface when `S` is a geometry `g...` (part 2's: a surface of no vertices with that volume geometry) and none when `S` is `null`; then by `f`: `s` `LabelToScannerRAS`, `t` `LabelToSurfaceRAS`, `v` `LabelToVoxel`, `x` `LabelVoxelToSurfaceRAS`, each `(L, volume, D)`, the destination `D` being `new` (none), `same` (`L` itself) or a label given [§87] | `none`, `same` (the label `L`), `given` (the label `D`) or `other` (a new one), then the label returned (its vertex-index table with the source's count when the source has one, else the given destination's) |
| `mwf k N F V` | the case, then `MRIwriteFrame(V, N, k)`, `SURFER_SIDEDOOR` set as for `mwr` [§88] | the result, `errno`, the folder `w` listed |

`lcv`'s diagnostics are the line's `+gdiagno=1 +gdiag=10000040` (`DIAG_SHOW` and `DIAG_VERBOSE`): it cannot reach the
licence check; `mwf` can, and no line gives it a diagnostic level.

### Commands of part 13

Part 13's commands call FreeSurfer's functions of the spec's §90 and §91 and, for part 14 (§93, §95) and later parts'
writers, `MRIwriteType`, on a volume whose every field the line gives; each line ends with `Gerror`'s value after the
call (it is 0 before). A **case** `F` and **the folder `w` listed** are part 11's. A **volume given with its fields** is
`V<w>/<h>/<d>/<frames>/<type>/<seed>/-/<b-values>` as part 11's (no suffix), or `H...` the same without voxels
(`MRIallocHeader`), with extents of 0 and every type allowed and 700,000 voxels at most, then any of these fields, each
one token, applied in order:

| Field | Sets |
|---|---|
| `geo:<15 float bits, comma-separated>` | `xsize ysize zsize x_r x_a x_s y_r y_a y_s z_r z_a z_s c_r c_a c_s`, then `MRIreInitCache` |
| `ras:<n>` | the RAS flag |
| `scn:<TR>,<flip angle>,<TE>,<TI>,<FOV>` | the scan parameters (float bits, the flip angle double bits) |
| `dof:<n>`, `fld:<float bits>` | the degrees of freedom, the field strength |
| `ver:<n>`, `itn:<n>` | the volume's version and intent |
| `xfm:S`, `ped:S`, `cmd:S` | the talairach transform's name, the phase-encoding direction, one more command line |
| `frm:<i>:<frame>` | frame `i` (part 2's form) |
| `aal:<matrix>`, `orv:<matrix>`, `ctb:<colour table>` | the auto-align and the original RAS-to-voxel matrix, the colour table (part 2's forms) |
| `wrp:<format>,<spacing>,<exp_k double bits>` | the morph's warp format, spacing and `exp_k` |
| `ivg:<geometry>`, `avg:<geometry>`, `aff:<matrix>` | the morph's image and atlas geometries (part 2's form) and affine |
| `lbl:<seed>` | the morph's labels, `(seed + 7 i) mod 1000 - 500`, `i` with z fastest |
| `vox:<offset>:S` | the voxels' bytes from that byte on |
| `typ:<n>` | the type, changed after the allocation (types the allocation refuses) |
| `nam:S` | the volume's name (relay 42) |

| Command | Calls | Prints |
|---|---|---|
| `mgw k i N F V field...` | the case, then `mghWrite(V, N, k, i)`; then every open stream is flushed, as a program's end does [§90] | the result, `errno`, the volume's intent and version, its voxels after the call (`novox`, or as part 6 prints them), the folder `w` listed |
| `mtw g n V field...` | `MRITAGwrite(V, o.bin, n)`, the file opened by `znzopen(..., "wb", g)` (`g` 1 compressed), `n` 1 the NIfTI extension's form [§91] | `errno`, the file's bytes (decompressed) |
| `mwx t i N F V field...` | the case, then `MRIwriteType(V, N, t, i)`, `SURFER_SIDEDOOR` set as for `mwr` (24 `niiWrite`, 20 `nifti1Write`) [§93, §95] | as `mgw` |

`mwx` can reach the licence check (it is in `LICENCE_COMMANDS`), `mgw` and `mtw` cannot. A link of the case to `/dev/full`
is a full disk. No line leaves a file outside the case's folder.

### Commands of parts 16, 30 and 31, and the labels' names

Part 16 (ANALYZE) runs on `mrd`, `mrh`, `mwx` and `mwr` with the prefixes `+zpi=` and `+zpo=`; part 19 (COR,
bshort and bfloat volumes) on `mrd`, `mrh` and `mwx`; part 33 (GCA morphs) on `mrd`, `mrh` and `mri`; where a morph is
a warp volume, FreeSurfer runs its licence check, and the line passes it with `+env=SURFER_SIDEDOOR=1` (a candidate
has no such check and ignores the variable). Each line of the commands below ends with `Gerror`'s value after the call.

| Command | Calls | Prints |
|---|---|---|
| `mrr k n S1 ... Sn F` | the frame-list switch set to `k`; the case; then `MRIread` of each of the 1 to 4 names in turn in this one process, `SURFER_SIDEDOOR` set as for `mwr` [§134] | per name: the volume (part 6's form) and `errno` (0 before each) |
| `mrx k f S F` | the same with `MRIreadEx(S, f)` [§134] | the volume and `errno` |
| `rnn d V field...` | `MRIremoveNaNs(V, d ? NULL : V)`, `V` part 13's volume [§134] | 1 when `V` itself came back, else 0; the volume returned (part 6's form); `V`'s own voxels after the call; `errno` |
| `cnf w h d r b1 ... b12 s` | on a geometry of this extent, RAS flag `r`, voxel sizes and direction cosines (`xsize ysize zsize x_r x_a x_s y_r y_a y_s z_r z_a z_s`, float bits): `mriConformed`, `MRIfindMinSize`, `MRIfindRightSize` with the size `s` (float bits) [§136] | the first's answer; the second's value (bits) and width; the third's; `errno` |
| `acl n S1 [S2]` | on a new 1 x 1 x 1 volume, `n` times `MRIaddCommandLine` of `S1`, the call's number from 0 and `S2` joined [§136] | the sum of the values returned; the volume's count; its first and last lines, for a count of 1 to 1,000; `errno` |
| `cma a b` | `cma_label_to_name` of each label from `a` to `b` (at most 4,096) [fs.volume's §23] | a string each |

`mrr` and `mrx` can reach the licence check (they are in `LICENCE_COMMANDS`), the others cannot.

### Commands of parts 34, 36, 38 and 39

Transforms (§144, §150, §154, §157, §158) and GCA morphs written (§145). `trn` and `gcw` set `SURFER_SIDEDOOR` for
their call (a morph can be a warp volume, read by `MRIread`), `trn` also `USER` to `u` and
`FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING` to `Tue Dec 22 12:00:00 2026` (the writers' first lines). A volume
written by type 29 is part 13's `mwx 29`, by name part 11's `mwr`. Each line ends with `Gerror`'s value after the call.

| Command | Calls | Prints |
|---|---|---|
| `trn n S1 ... Sn F op...` | the case; `TransformRead` of each of the 1 to 3 names in turn; then the operations below, in order, on the first transform (none when a read gave nothing); at the end `TransformFree` | per name: the type or `null`, `errno` (0 before each), `Gerror`; per operation: its name, then its own results; `TransformFree`'s value and `null` (the pointer set to null) |
| `tal t V` | `TransformAlloc(t, V)`, `V` a volume of an operation or `null` | the transform |
| `gcw k S1 S2 F` | the case; `GCAMread(S1)`; `GCAMwrite` of it as `S2` in the warp format `k` | `null` and `errno` when nothing was read; else the status, `errno` (0 before the write), the folder `w` (part 11's form) |

The operations (`<f>` a float's bits, `<i>` an integer; outputs of a sampler start at -7):

| Operation | Calls | Prints |
|---|---|---|
| `inv:H` | `TransformInvert(t, H)` | the status |
| `swp` | `TransformSwapInverse` | the status |
| `smp:<f>,<f>,<f>`, `smr:`, `sm2:`, `smf:` | `TransformSample`, `TransformSampleReal`, `TransformSampleReal2`, `TransformSampleInverseFloat` at the point | the status, the three floats |
| `smi:<i>,<i>,<i>` | `TransformSampleInverse` | the status, the three floats |
| `smv:<w>,<h>,<d>,<i>,<i>,<i>` | `TransformSampleInverseVoxel` with these extents | the status, the three integers |
| `dir:<6 f>` | `TransformSampleDirection` at the point, along the direction | the status, the three floats |
| `s2a:<i>,<i>,<i>` | `TransformSourceVoxelToAtlas` | the status, the three doubles |
| `geo` | `TransformGetSrcVolGeom`, `TransformGetDstVolGeom` | the statuses, the geometries |
| `mgs`, `mgd`, `mgc` | `TransformSetMRIVolGeomToSrc`, `...ToDst`, `TransformCopyVolGeomToMRI` on a new 2 x 2 x 2 header | the status, the header (as a volume) |
| `wrt:S` | `TransformWrite(t, S)`, every open stream flushed after it | the status, `errno`, the folder `w` |
| `cpy` | `TransformCopy(t, NULL)`; the copy replaces the transform, which is freed | the transform |
| `apl:V`, `den:V`, `apb:V` | `TransformApply`, `TransformCreateDensityMap`, `TransformApplyInverse` of `V`, no destination given | the volume |
| `apt:<i>:V[:V2]`, `api:<i>:V[:V2]` | `TransformApplyType`, `TransformApplyInverseType` with the interpolation, `V2` the given destination | 1 when the destination given came back, else 0; the volume |
| `v2r:H:H`, `r2v:H:H` | `TransformVox2Ras`, `TransformRas2Vox` with a source and a destination header | the status, the transform |
| `cmp:<i>:M:M` | `TransformCompose` with the left and right matrices (part 2's form or `null`), into a new transform (0) or itself (1) | the result, then the transform |
| `cct:<i>[,<i>...]` | `TransformConcat` of the transforms read, by place from 0 | the result, then each of them as it is after the call |
| `ivr:H` | `TransformInvertReplace(t, H)` | the transform |
| `gxy:<i>,<i>,<i>` | `Gx`, `Gy`, `Gz` set | nothing |
| `prt` | nothing | the transform |

`H` is a header volume without voxels: `-` (null), `s` or `d` (the transform's source or destination geometry copied by
`MRIcopyVolGeomToMRI` onto a new header of its extent, whose RAS flag stays 0), or `<w>/<h>/<d>` (that extent, the
allocation's other fields). `V` is part 11's volume or `R<w>/<h>/<d>/<frames>/<type>`: voxel (x, y, z) of frame f set by
`MRIsetVoxVal` to `(x + 3 y + 7 z + 11 f) / 2`; either may end with `/g...`, part 2's geometry with `;` for its commas,
copied by `MRIcopyVolGeomToMRI`. A **volume** is printed as its extent, type, frames, 15 geometry floats, RAS flag and
bytes (`novox` without voxels), or `null`. A **transform**: `null`, or its type and whether the transform itself holds
index volumes (0 or 1); then an array: its type, its count, per transform the matrix, the inverse's matrix, the mean
(3), sigma, the two geometries; its subject, `fscale`; a morph: the grid, the spacing, the type, `exp_k` and `det`
(doubles), its nodes with x outermost (per node `x y z origx origy origz` as doubles, `xn yn zn label` and the
validity; more than 200 nodes as the FNV-1a hash of that text, each value followed by a blank), the three inverse index volumes
(each `null` or a volume), the affine, the image's and the atlas's geometry.

`trn` and `gcw` can reach the licence check (they are in `LICENCE_COMMANDS`), `tal` cannot. FreeSurfer runs with one
thread. No line inverts a morph whose image is larger than 20 voxels a side.

### Commands of parts 32 and 40

A volume's dimensions reordered (§138, §160) and a label's overlap with another removed (§140); the volumes are those of
`trn`'s operations (above), a volume is printed as there, a label in part 10's form. Each line ends with `Gerror`'s
value after the call. None of these commands can reach the licence check.

| Command | Calls | Prints |
|---|---|---|
| `reo k x y z V D` | `Gdiag` set to `k` (hex digits), `MRIreorder(V, D, x, y, z)`, `D` a destination given or `null` | 1 when `D` itself came back, else 0; the volume returned; when another or none came back, `D` as it is after the call; `errno` |
| `ro4 a b c d V` | `MRIreorder4(V, {a, b, c, d})` | the volume; `errno` |
| `lro L1 L2` | `LabelRemoveOverlap(L1, L2)` | the value returned; `L1` after the call |

## The licence check

FreeSurfer's licence check prints the licence file's lines at any diagnostic level above 0 once it finds the file
(`FREESURFER_HOME` or `FS_LICENSE` naming it). Parts 1 to 5's commands cannot reach it; part 6's six commands, `mgr`,
`mrd`, `mrh`, `mri`, `rrr` and `xfm`, part 10's `rrm`, part 11's `mwr` and `mwt`, part 12's `mwf`, part 13's `mwx` and
part 30's `mrr` and `mrx`, part 34's `trn` and `gcw` can (the volume probe's `licence_reach.py <probe> fs_io_probe.cpp`, the spec writer's or the
orchestrator's step after each build: from the prebuilt probe's own code, through readers that call a volume reader
which checks the licence; part 7's `bsp`, `bd3`, `brc`, `bacq`, `bvx`, `bkr` and `brv` cannot, nor parts 8 and 9's
commands, nor part 10's others, nor part 11's `lps`, nor part 12's `lcv`, nor part 13's `mgw` and `mtw`; part 9's
`ctd` and `cts` set `FREESURFER_HOME` for their own call only, to the fixture's folder `h`, which holds no licence
file). The loop (`compare.py`) refuses a batch where a line sets a diagnostic level above 0 (`+gdiagno=`) on one of
them (`LICENCE_COMMANDS`), or where a line (`+env=`) or the batch sets `FREESURFER_HOME`, `FS_LICENSE` or `DIAG_NO`;
the probe's runs start from `PATH`, `LC_ALL` and `OMP_NUM_THREADS` only, so a call that reaches the check ends with
`FREESURFER_HOME is not defined` (`EXIT 255`) without reading any licence file (a candidate makes no licence check,
`specs/freesurfer-core.md` §19). No line of part 6, 11, 13 to 33, 34, 36, 38 or 39 sets `+gdiagno=` (of part 12's, a few of `lcv`'s
only); `mwr`, `mwt`, `mwf`, `mwx`, `mrr`, `mrx`, `trn` and `gcw` set FreeSurfer's own `SURFER_SIDEDOOR` for their call, so the check
returns before it looks for any file.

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

**One scratch folder per run.** The probe writes its fixture and its case files into `<scratch>/work` and the loop its
batches into `<scratch>/batch`: two loops running at once in the same scratch folder overwrite each other's files, the
probe then answers `probe: cannot write a data file` or reads the other's file, and the oracle-output cache keeps those
answers (relay 39 met 13 such entries for `imat4`, `imat5`, `imatz` and `irules5`, and disputed them).

Since relay 25 of the spec finisher the loop starts every probe run without address-space randomization (`setarch
-R`, util-linux's). With randomization, a few lines whose result depends on an address FreeSurfer left in memory it
never wrote (a crash or not, an error or a table, as that memory's sign decides) came out the same in all four runs in
some sessions and not in others, so the hashes changed from session to session. Without it each of the four runs sees
the same addresses every time, and the runs still differ from one another where it matters (their environments move
the stack, the guard allocator moves the heap): the hashes are the same in every session. Since relay 26 the batch file is
given to the probe and to the candidate by its name relative to the working folder (`../batch/<name>.txt`): with its
absolute name the length of the scratch folder's name moved the stack below the arguments, and the lines that take
memory FreeSurfer never wrote (numbers cut by the end of a file) changed with it; the hashes are now the same for any
scratch folder. Lines that are therefore no
longer memory lines are numbers cut by the end of the file (FS-49, FS-167, FS-192), which the rules below allow.

The candidate is a program that takes the probe's commands (`<candidate> batch <file>`, run in the same
working folder, making the same fixture) and prints the same lines; it runs with
`LARMORX_UPSTREAM_DEFECTS` set to the mode (and, as the probe, without address-space randomization), and each defect it notes on a line is a line of its standard
error `upstream defect <ID> ...` (taken out before the comparison). A difference is allowed: on a line where
FreeSurfer did not finish (`TIMEOUT`, `CRASH`) and the candidate did (or did not either: such a line is counted apart as
"neither finished", since relay 32; a candidate that crashes or does not end is its own defect); on a **memory** line (the probe's four
runs differ there); in `--mode fix` on a line where the candidate noted a defect; and in both modes on a line
where the candidate noted FS-49 or FS-167 in the groups `iread`, `izread`, `irules1` and `irules1b` (the bytes a number
cut by the end of the file takes from memory: in the probe what its own earlier calls left at the same
place, an artefact of the probe's code, so they are compared in neither mode) or FS-173 in `irules1`'s
batch of formats that do not print one number. In part 2's groups a difference is also allowed in both modes on a
line where the candidate noted FS-178, FS-180, FS-181, FS-183, FS-185, FS-187, FS-189 or FS-191 (FreeSurfer's result
there is memory contents, a crash or the machine's memory, the spec's §18.3; FS-189 added by the spec finisher's relay
26, after the clean room's item 176), in part 3's groups on a line where it noted FS-200, FS-201, FS-202, FS-203,
FS-204, FS-205, FS-207, FS-209, FS-211, FS-214, FS-216, FS-217 or FS-219 (the spec's §24.3: memory contents, an
address, a crash or a size beyond the probe's memory in FreeSurfer), in part 4's groups on a line where it noted
FS-221, FS-227 or FS-228 (the spec's §33: a name past FreeSurfer's buffers, a value written past its room, a crash),
in parts 5 to 9's groups on a line where it noted one of `compare.py`'s `BOTH5`, `BOTH6`, `BOTH7`, `BOTH8` or `BOTH9`
(the spec's §39.3, §47.3, §55.3, §64.3 and §74.3; part 8's: FS-405, an image's pixels read or written outside them,
and FS-409, the freed image `ImageRescale` returns; part 9's: FS-11, FS-413, FS-414, FS-416, FS-417, FS-418 and
FS-420, a table entry stored outside the table, a crash, a name buffer overflowed, an outcome that depends on the
machine's memory), and on a line where
it noted FS-49, FS-167 or FS-192 with a notice whose line does not hold the words `as in FreeSurfer` (a number cut
by the end of the file that the candidate filled with 0 for memory contents, the spec's §17.1); a line whose notices
of those three all say `as in FreeSurfer` is compared in `--mode reproduce`. Every call gets 10 seconds (`@10`), the
endless table reads of `irules1` 3 (`@3`). The groups:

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

Part 2's groups (relay 25 of the spec finisher):

- `itags` (500, §11, §12): tag writers in a row on C streams (`tagwc`: starts with lengths around 2^31, 2^53 and
  negative ones, ends, data tags, matrices of special values and rarely of other sizes) and on plain and compressed
  znz files (`tagwz`); streams of 1 to 3 tags of every number read on C streams (`tagrc`: starts, skips of the data's
  length, -1, 0 and more, data reads of every length, matrix texts) and on znz files (`tagrz`: plain, compressed, cut,
  plain read as compressed, with `tagwithzerolen` 0, the tag or 31, the 1,600-byte matrix tags, some without NUL),
  each stream sometimes cut or with a byte changed, with `Gdiag_no` -1 or 0 and the diagnostic bits; `TAGreadMatrix` on
  matrix texts alone; command lines of 0 to 6 arguments.
- `ictab` (405, §13): tables of versions 2, 1, 0, 3 and -2 with 0 to 8 places (some empty), names of 0 to 300 bytes,
  written on every stream (and none); tables read back in both versions on C streams and znz files (plain, compressed,
  cut, read as compressed), as written or with a count, a length or a structure number set to -2 to 2^24 + 1, or the
  version changed, then sometimes cut or with a byte changed; the diagnostic bits; reads of a folder, a missing file and
  no stream.
- `ivgs` (300, §15): geometries (validity, extents, voxel sizes and cosines of every float class, shears of 0, near
  1e-5 and others, name fields with an earlier name's rest after the NUL) written in both forms, shearless or not;
  read back over other geometries in both forms, with the extension's name length set to 0, -1, 3, 512, 513, 700, 2^20
  or 2^31 - 1, cut or changed.
- `ifst` (450, §14, §16, §17): 1 to 3 writers in a row in both forms with and without the diagnostic bits; 1 to 3 tags
  of every kind read in a row in both forms (matrices, colour tables, frames with lengths around theirs, geometries,
  metadata, labels, the degrees of freedom, scan parameters with lengths around theirs, RAS tags, skips, data), cut or
  changed; every length function in both forms with and without the tag's own bytes.
- `irules2` (fixed): every tag number through the three tag starts; §17.1's numbers cut by the end of the file (the
  tag starts at every byte, both streams; both versions of a colour table cut at every byte on both streams, with
  and without the diagnostic bits; tags 7, 8, 9, 12, 13, 15 and 45 at every number; the frames' runs printed alone by
  `F`; the first geometry of tags 10 and 15 by `G`); the skips of FS-177 and FS-178; the matrix texts of FS-179 and
  FS-180; FS-181's matrices in every writer; FS-182's long command line; FS-183's scan-parameter lengths; FS-184's
  label lengths; FS-185's and FS-186's names; the colour tables of FS-187 to FS-192 and FS-194; FS-193's lengths; a
  double stored as a float; every writer in both forms with `DIAG_INFO`, `DIAG_SHOW` and none.

Part 3's groups (relay 26 of the spec finisher):

- `inpy` (400, §20, §21): `.npy` files as NumPy writes them (its dictionary, padding to 64 or 16 bytes, a newline, the
  data) of 0 to 5 dimensions of 1 to 5 extents, the 25 type strings of `compare.py` (85 % read, the others refused),
  both orders, sometimes changed (versions 0.0, 2.0, 3.0, 3.1, 4.0; alignments 1, 7, 16; a key missing, swapped,
  repeated or unknown; odd orders; a changed header length; a file cut, a byte changed, bytes added), verbose on small
  arrays; the fixture's names.
- `igii` (400, §22): 100 additions of empty arrays (verbosity 0 to 7, no image or an image, 1 to 4 additions) and 300
  values read (no array, no data or data of exactly the extents' size; index orders 1 and 2 and others; 1 or 2
  dimensions and others; extents 0 to 5; every type code and unknown ones; rows and columns inside and around the
  extents).
- `idti` (500, §23): 150 b-value and gradient files (0 to 4 rows or none, 0 to 4 columns, floats of every class) into
  `o.txt` and names that cannot be written; 150 pulse-sequence names (`ep_b` and other prefixes, numbers in `%lf`'s and
  `%d`'s spellings, no `#`, parts of 98 to 100 bytes, random bytes); 200 gradient-space changes (`Gdiag_no` -1, 0 and
  1, every space, cosines in steps of 1/8, singular and special ones, gradients of 0 to 4 rows and 0 to 4 columns).
- `irules3` (fixed): every format version, the file cut at every place of the magic, version and length, header
  texts cut or longer or shorter than their length, no newline, headers of 65,535 and 70,000 bytes, six alignments,
  19 dictionaries with keys missing, reordered, repeated, unknown, with spaces, a NUL or a newline, item sizes of no
  digit, `4294967300` and 20 digits; eight `fortran_order` values; 28 shapes (`(3,)`, `()`, `(1, 1)`, extents of 1
  around others, `-1`, `4294967298`, `L`, two numbers in one element, 5 and 6 elements, brackets) in both orders; 26
  type strings in both orders; data shorter and longer; four-dimensional arrays in both orders with and without
  verbose; the GIFTI helpers' every verbosity, failure, type code and order (FS-214, FS-215); the diffusion writers'
  missing and narrow matrices and special floats (FS-217, FS-218); 41 pulse-sequence names (FS-219); the space
  changes' every pair of spaces with `Gdiag_no` 0 and 1, singular cosines, narrow and wide gradients (FS-220) and
  gradients or cosines with infinities and NaNs.
- `ifmt` (443, §26): `string_to_type` of every extension word of §26's table and a few others, each as written,
  upper-case and in a random mix of cases; 60 odd strings (non-ASCII letters, dots, spaces); 1,023, 1,024 and
  1,030 bytes (FS-221); `type_to_string` of -3 to 37 and four far numbers; `MRIgetVolumeName` of 120 names of
  `a . b @ # / x mgz 1` pieces with the switch on and off, an empty name and one of 1,034 bytes.
- `iident` (1,372, §27-30): `mri_identify` of names in the case folder (stems in `w`, in a folder with a dot, starting
  `COR-` or `I.`; every extension word in three cases, gzip endings, none) whose file is absent, a folder, a link (to
  a file, a folder, nowhere), unreadable, or holds a format's content right, broken by one check or cut (NIfTI single
  and pair, ANALYZE, Genesis, GE LX, MINC, NRRD, curvature, Siemens, Signa, DICOM, zeros, text), with `.hdr` and
  `.spr` companions; each format test on such cases (half of them made for it); the stem, extension and name helpers
  and the `.bhdr` helpers on stems with zero to three of their files (some unreadable or folders); Bruker's study
  folders complete or cut before each of their files, with and without messages, and `mri_identify` of them; the
  companion tests (ANALYZE's and the pair's `.hdr`, Varian's `.spr`, a folder's dot included); a name of 1,036 bytes
  and an ANALYZE stem of 1,020 (FS-221).
- `isig` (260, §31): GE Signa's header test and `mri_identify` on plausible headers, one or two fields out of range,
  integers whose second byte is 0x80 or more, raw float bits (infinite and NaN exponents, a zero fraction), files cut
  short and folders.
- `idcm` (420, §32): one to four calls of `IsDICOM`, `IsSiemensDICOM` and `mri_identify` in one process (so the kept
  answer is used), or `mri_identify` alone, with `FS_DICOM_DEBUG` on 30 % of the lines, on DICOM files (part 10 in
  the three transfer syntaxes or a bare data set in implicit little or big endian or explicit little endian; the
  Manufacturer of 11 values in 28 representations (LO and 27 others in the explicit syntaxes, one of them, `XX`, not
  DICOM's), of undefined length, a sequence, or missing; an element out of
  order), broken ones (cut, one bit changed), other files, unreadable files, folders and missing names.
- `irules4` (fixed): each extension that has a test with right and wrong content, by name and without extension;
  files that hold two formats (Genesis and GE LX, curvature, NRRD and GE LX beside a Signa header); gzip endings
  with the file absent (`mri_identify` and the MINC test); folders with a format's extension; the MGH test's names
  (FS-223); the extension and stem helpers' short and dotless names (FS-226); Genesis and COR names; every test on a
  missing name, a folder and an unreadable file; Bruker's messages; names of 1,032 and 2,002 bytes (FS-221).
- Part 5's lines carry an alarm of 1 second (`@1`; the 1,001 variables of `irules5` 10; `imat4` and `imatz` 3 since
  relay 34): FreeSurfer's `.mat` readers go on through the numbers of a matrix they could not allocate, which with
  2^24 rows or more does not end (`TIMEOUT`), or until the call's 1 GiB of address space is full (`CRASH`); every
  other call takes milliseconds. `alarm_times.py` measured each call of `imat4` and `imatz` with a longer alarm in
  the four runs (relay 34, seed 7, 6 seconds): their calls that finish with a result take at most 0.8 s (the guard
  allocator's runs included), the others crash after 0.3 to 6 s as the reading fills the address space, or never
  end. So those two groups take 3 seconds, and their `TIMEOUT` lines are hashed as no result, as their crashes are
  (`Batch.timeout_unstable`): whether such a reading crashes before the alarm or reaches it depends on the
  machine's load, and with the alarm of 1 second their hashes moved from pass to pass (relay 33).

    scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-io-probe/alarm_times.py \
        --probe <workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_io_probe --scratch <folder> \
        --groups imat4,imatz [--seed 7] [--alarm 6] [--envs 4]
- `imos` (503, §35): `VolSS2MosSS` and `MosSS2VolSS` on image sizes of 1 to 12 and 0, -1, -8, -2147483648,
  2147483647, 2^20; mosaics a whole number of tiles, a few pixels off, or of such sizes; coordinates inside, at the
  edges and extreme; the flag's place given on 80 % of the lines; `CheckMosaic` twice; `Matlab_Install_printf`.
- `imatw` (300, §36): `MatlabWrite` of named and unnamed real and complex matrices of 1 to 4 rows and columns of any
  float bits and `MatFileWrite` of -1 to 4 rows and columns, into `o.mat`, the folder `d`, a missing folder, the
  read-only folder and the unreadable file.
- `imat4` (500, §37 and §38): version 4 files of one to five variables (every element type in both byte orders,
  complex, names of 0 to 40 characters with and without their zero byte, odd name lengths, sizes of 0, negative and
  huge; a little-endian file of another type than double mostly with sizes and a name length whose byte-swapped
  values are small), as built, cut at a random byte, with one to three bytes changed or a first byte 0xff; read by
  `mlr` (40 %), `mfr` with the types 0, 4, 1, 3 (30 %) and `mrc` with no name, `a` or another (30 %), now and then
  of a fixture name; `Gdiag` 0, `DIAG_VERBOSE`, `DIAG_SHOW` or both, `Gdiag_no` unset, 0 or 1.
- `imat5` (500, §37): version 5 files of both byte orders (every numbers type, small and normal names and numbers,
  complex, one to three dimensions, sizes of 0, negative and huge), damaged as `imat4`'s; read mostly by `mlr`
  (85 %; `mfr` and `mrc`, which read version 4 only, 15 %).
- `imatz` (300, §37): the same compressed (one zlib stream per matrix, levels 1 to 9).
- `irules5` (fixed): FS-229's sizes in both functions with and without the flag; each version 4 element type in
  both orders with and without an imaginary part, read by `mlr`, `mfr` 4 and 0 and `mrc`, and once verbose; a
  version 4 file cut in each field, empty, with a first byte 0xff, twice in a row, with a name present or absent;
  sizes of 100,000 and 65,536 squared, -1, 0 and 300 squared; `MAT_BYTE`'s conversion of 0, 127, 128, 255, 256, -1,
  -129, ±3e9, NaN, 1e300 and 0.6; 1,000 and 1,001 variables; each version 5 numbers type in both orders, complex or
  not, with names of 1, 4, 5, 8 and 9 characters, plain, and compressed for the names of 1 and 8 (both verbose); a small numbers
  element, three dimensions, an element that is no matrix; a stream decoding to more than 100 times its size and
  one that does not decode; a complex matrix written; every reader's diagnostic lines (`Gdiag_no` 0 and 1,
  `DIAG_SHOW` with and without `DIAG_VERBOSE`); missing, folder and unreadable names.

## The fixed lines of other seeds (2026-12-23)

`ioseeds`: the 7 lines of `seed_lines.txt`, which the clean room answered otherwise than FreeSurfer when the groups first ran with the seeds 13 and
101, and hand lines about the same rules; the same at every seed (`../freesurfer-cleanroom-seeds/`). The older groups' lines and hashes do not change.

## Results (the reference machine: glibc 2.35, Linux 6.8, x86-64)

- Relay 24 of the spec finisher (2026-11-29), the prebuilt probe from `3118ece0`: `refs` (seed 7) the hashes of the
  spec's §9.2, the same through the oracle-output cache cold, warm and twice without it; seed 13 without the cache
  (the hashes in §9.2); the probe as its own candidate: no unexplained difference in either mode (2,093 lines identical,
  443 different on memory lines only) (log `oracles/logs/fs-io-probe-r24-final-2026-11-29.log`).
- Relay 25 of the spec finisher (2026-11-30), the prebuilt probe from `0b19bcfd` (parts 1 and 2) and the loop without
  address-space randomization: `refs` (seed 7) the hashes of the spec's §9.2 and §18.2 (5,962 calls: part 1's 2,601 with
  284 memory or crash lines, part 2's 3,361 with 519), the same through the oracle-output cache cold, warm and twice
  without it; seed 13 without the cache (the hashes in §9.2 and §18.2); the probe as its own candidate: no unexplained
  difference in either mode (5,878 lines identical, 84 different on memory lines only) (log
  `oracles/logs/fs-io-probe-r25-final-2026-11-30.log`; the first run of the day, with randomization, in
  `fs-io-probe-r25-final-randomized-2026-11-30.log`: its hashes of `ictab`, `irules2` and, at seed 13, `irules1`
  changed between sessions, which is why the loop now runs without it).
- Relay 26 of the spec finisher (2026-12-09), the prebuilt probe from `7031ec4c` (parts 1 to 3) and the batch given
  relatively: `refs` (seed 7) the hashes of the spec's §9.2, §18.2 and §24.2 (7,963 calls: part 1's 2,601 with 301
  memory or crash lines, part 2's 3,361 with 519, part 3's 2,001 with 399), the same through the oracle-output cache
  (once with every entry re-run, then from it twice) and twice without it; seed 13 without the cache (the hashes in
  §9.2, §18.2 and §24.2); the probe as its own candidate: no unexplained difference in either mode (7,868 lines
  identical and 95 different on memory lines only with `--mode reproduce`, 7,867 and 96 with `--mode fix`) (log
  `oracles/logs/fs-io-probe-r26-final-2026-12-09.log`; the runs with the absolute batch name, whose hashes of `iread`,
  `irules1`, `itags` and `irules2` depended on the scratch folder's name, in `fs-io-probe-r26-final-abspath-2026-12-09.log`
  and `fs-io-probe-r26-final-stale-cache-2026-12-09.log`).
- Relay 30 of the spec finisher (2026-12-14), the prebuilt probe from `5cd8372e` (parts 1 to 4): `refs` (seed 7) the
  hashes of the spec's §9.2, §18.2, §24.2 and §33.2 (10,639 calls: part 1's 2,601 with 316 memory or crash lines, part
  2's 3,361 with 529, part 3's 2,001 with 399, part 4's 2,676 with 7), the same through the oracle-output cache (once
  with every entry re-run, then from it twice) and twice without it; seed 13 without the cache (the hashes in the same
  sections); the probe as its own candidate: no unexplained difference in either mode (10,600 lines identical and 39
  different on memory lines only with `--mode reproduce`, 10,601 and 38 with `--mode fix`) (log
  `oracles/logs/fs-io-probe-r30-final-2026-12-14.log`). Parts 1 to 3's cases are unchanged (every line, seeds 7 and
  13); `iread`, `irules1`, `itags` and `irules2` changed only on memory lines and on two numbers cut by the end of a
  file. The hashes hold for the prebuilt probe at its own path: a copy run from a path of another length changes
  memory lines (the program's name lies on the stack below its arguments); the build from `7031ec4c`, run from a
  path of the official one's length, gave relay 26's hashes exactly.
- Relay 32 of the spec finisher (2026-12-15), the prebuilt probe from `58f76e4d` (parts 1 to 5): `refs` (seed 7) the
  hashes of the spec's §9.2, §18.2, §24.2, §33.2 and §39.2 (13,199 calls: part 5's 2,560 with 558 memory or crash
  lines, 125 exits and 94 timeouts), the same through the oracle-output cache (once with every entry re-run, then from
  it twice) and twice without it; seed 13 without the cache (the hashes in the same sections) (log
  `oracles/logs/fs-io-probe-r32-final-2026-12-15.log`). Parts 1 to 4's cases are unchanged; 20 of their 23 hashes too;
  `itags`, `ifst` and `irules2` changed only on memory lines (`dump_diff.py` on the dumps of relay 30's build, run from
  a path of the official one's length, which gives relay 30's hashes exactly, and of the new build). The probe as its
  own candidate first differed on 1 (`--mode reproduce`) and 3 (`--mode fix`) lines of `imatz` where FreeSurfer, going
  on from memory it never wrote, crashed in the reference runs and crashed or timed out otherwise in the candidate's
  run; since then a line where neither finished is counted apart ("neither finished"), and the probe as its own
  candidate has no unexplained difference in either mode (13,013 lines identical, 20 neither finished, 166 memory
  lines, in both modes; log `oracles/logs/fs-io-probe-r32-self-2026-12-15.log`).
- Relay 33 of the spec finisher (2026-12-15), the prebuilt probe from `4b0bd026` (parts 1 to 6): part 6's five groups
  (1,694 calls: `imgh` 500 with 79 memory or crash lines and 54 exits, `itag6` 400 with 14 and 46, `ixfm` 300, `ireg`
  300, `irules6` 194 with 8 and 10) the same through the oracle-output cache (once with every entry re-run, then from it
  twice) and twice without it; seed 13 without the cache (the spec's §47.2); the probe as its own candidate on them: no
  unexplained difference in either mode (log `oracles/logs/fs-io-probe-r33-part6-final-2026-12-15.log`). Parts 1 to 5
  on the rebuilt probe (log `oracles/logs/fs-io-probe-r33-final-2026-12-15.log`): 24 of their 29 hashes unchanged;
  `itags`, `ifst` and `irules2` changed on memory lines and on 2 `fsr` lines of a number cut by the end of the file,
  which FreeSurfer completes from its stack (`dump_diff.py` against relay 32's build run from a path of the official
  one's length, which gives relay 32's hashes exactly); `imat4` and `imatz` varied from pass to pass, beside two other
  agents' work: a few of their readings take about the alarm's second. The probe as its own candidate over all six
  parts: no unexplained line with `--mode fix`; with `--mode reproduce` 2 lines whose result depends on the
  environment's size (FS-189's `ctr`, FS-245's `mlr 2`), allowed for a candidate that notes those defects (the
  spec's §47.3).
- Relay 34 (2026-12-16): `imat4` and `imatz` with an alarm of 3 seconds and their timeouts hashed as no result
  (`alarm_times.py`'s measure, above): `imat4` `f218662f...` and `imatz` `2f09d56f...` the same in five passes at seed
  7 (the cache refreshed, twice from it, twice without it beside three other passes of the probe; `imatz`'s timeouts
  counted 23, 28 and 29), `447cbefd...` and `0cc2af0e...` twice at seed 13; the probe as its own candidate on them: none
  unexplained with `--mode fix`, one FS-245 line (the environment's size) with `--mode reproduce`, as before (the
  spec's §39.2 and §39.3; log `oracles/logs/fs-io-probe-r34-alarm-refs-2026-12-16.log`).
- Relay 35 (2026-12-16), the prebuilt probe from `fb67c254` (parts 1 to 7, `a7fb7edf...`): part 7's five groups (1,684
  calls: `ibsp` 300, `ibrk` 600, `ibvx` 300, `ibkr` 400 with 63 memory or crash lines (41 crashes of FS-403, 22
  memory lines of FS-401) and 1 exit, `irules7` 84) and parts 1 to 6 the same in five passes at seed 7 (the cache
  refreshed, twice from it, twice without it); seed 13 without the cache (the spec's §55.2); parts 1 to 6: 32 of their 34
  hashes unchanged, `irules2` and `imat4` changed on memory lines and `irules2` also on its 2 `fsr` lines of a number cut
  by the end of the file (`dump_diff.py` against relay 34's build run from a path of the official one's length, which
  gives the recorded hashes exactly; the spec's §18.2 and §39.2). The probe as its own candidate over all seven parts
  (16,577 calls): none unexplained with `--mode fix`; with `--mode reproduce` 1 line whose result depends on the
  environment's size (FS-189's `ctr` of `irules2`), as before (log `oracles/logs/fs-io-probe-r35-final-2026-12-16.log`;
  `irules7` re-recorded once its whole studies stopped depending on the seed, log
  `oracles/logs/fs-io-probe-r35-irules7-2026-12-16.log`).
- Relay 36 (2026-12-17), the prebuilt probe from `1ccf9741` (parts 1 to 8, `17b17e5d...`): part 8's five groups (1,950
  calls: `iial` 221 with 19 memory or crash lines and 58 exits, `iimg` 600 with 74 and 57, `iscl` 600 with 96 and 38,
  `ired` 400 with 93 and 30, `irules8` 129 with 1 and 34; FS-405's lines and the program's ends) and parts 1 to 7 the
  same in five passes at seed 7 (the cache refreshed, twice from it, twice without it); seed 13 without the cache (the
  spec's §64.2); parts 1 to 7: all 39 hashes unchanged. The probe as its own candidate over all eight parts (18,527
  calls): none unexplained in part 8 in either mode; with `--mode reproduce` the one `irules2` line of FS-189's `ctr`
  as before; with `--mode fix` one `imatz` line whose candidate run reached its 3-second alarm with the machine's load
  at about 22 (`imatz` alone again: none unexplained) (log `oracles/logs/fs-io-probe-r36-final-2026-12-17.log`).
- Relay 37 (2026-12-20), the prebuilt probe from `544bd5a8` (parts 1 to 9, `8fd63db4...`): part 9's five groups (1,463
  calls: `icra` 464 with 113 memory or crash lines, `ictq` 300 with 0, `ictw` 300 with 0, `ictr` 300 with 10,
  `irules9` 99 with 32; no exits: every part-9 error returns) and parts 1 to 8 the same in five passes at seed 7 (the
  cache refreshed, twice from it, twice without it); seed 13 without the cache (the spec's §74.2). Parts 1 to 8: 38
  of their 44 hashes unchanged; `iread`, `irules1`, `ifst`, `irules2`, `imat4` and `irules5` changed on memory lines
  only (`dump_diff.py` against the previous build run from a path of the official one's length: 0 lines memory in
  neither; the spec's §74.1 gives their new hashes). Part 9's lines carry a 3-second alarm: with 1 second, two `icra`
  calls of a few milliseconds reached it in one of the four runs while the machine's load was about 25 (the oracle
  cache's disputes of that run). The probe as its own candidate over all nine parts (19,990 calls): none unexplained
  with `--mode fix`; with `--mode reproduce` 4 lines whose FreeSurfer result depends on the environment's size
  (`irules2`'s `ctr` of FS-189 as before, and on this build one `imat4` and two `irules5` lines of version-4 MATLAB
  files), none in part 9 (log `oracles/logs/fs-io-probe-r37-final-2026-12-20.log`).
- Relay 38 (2026-12-22), the prebuilt probe from `1bc62bde` (parts 1 to 10, `440c8621...`): part 10's six groups (1,655
  calls: `ireg10` 300 with 0 memory or crash lines, `ilab` 400 with 7 and 69 exits, `ilabw` 300 with 4 and 34 exits,
  `ictl` 300 with 2 and 9 exits, `iatb` 300 with 0, `irules10` 55 with 8 and 7 exits; the exits are `SUBJECTS_DIR`
  missing, an uninvertible filled volume and failed allocations) and parts 1 to 9 in five passes at seed 7; seed 13
  without the cache (the spec's §82.2). Parts 1 to 9: 40 of their 49 hashes unchanged; `iread`, `irules1`, `itags`,
  `ifst`, `irules2`, `imat4`, `imat5`, `imatz` and `irules5` (and at seed 13 `ibkr`) changed on memory lines only
  (`dump_diff.py` against the previous build run from a path of the official one's length, which gives relay 37's
  hashes: 0 lines memory in neither; the spec's §82.1 gives their new hashes). `licence_reach.py`: part 10's `rrm` can
  reach the licence check (added to `LICENCE_COMMANDS`), its other commands cannot. The probe as its own candidate over
  all ten parts (21,645 calls): part 10 without any unexplained line in either mode; elsewhere only the known
  environment-size lines (`irules2`'s FS-189, one `imat4`) and four calls that reached the alarm while the machine's load
  was 30 to 160 (nine agents at once), none of them unexplained when run again (logs
  `oracles/logs/fs-io-probe-r38-{final,oldbuild,seed13diff,rerun}-2026-12-22.log`).
- Relay 39 (2026-12-22), the prebuilt probe from `94b2848f` (parts 1 to 12, `53fec4ce...`; one rebuild for parts 11 and
  12): part 11's four groups (981 calls: `imwr` 400 with 0 memory or crash lines and 25 exits, `imwrw` 200 with 0,
  `ilps` 300 with 119 crash lines, `loadfsPointSet`'s exceptions, `irules11` 81 with 28 and 2 exits) and part 12's four
  (1,038 calls: `ilcv` 500 with 5 memory lines and 93 exits, `imwf` 200 with 0 and 78 exits, `imwfw` 150 with 0 and 50
  exits, `irules12` 188 with 8 and 39 exits), and parts 1 to 10, in five passes at seed 7 that agree on every group;
  seed 13 without the cache (the spec's §86.2 and §89.2). Parts 1 to 10: 48 of their 55 hashes unchanged; `iread`,
  `irules1`, `ifst`, `irules2`, `imat4` and `irules5` changed on memory lines only, `irules9` on three memory lines and
  FS-420's two (the structure at which the probe's address space is full); the spec's §86.1 gives their new hashes.
  `licence_reach.py`: `mwf` joins `LICENCE_COMMANDS`, `lcv` cannot reach the check. The probe as its own candidate over
  all twelve parts (23,664 calls): no unexplained line in either mode (logs
  `oracles/logs/fs-io-probe-r39-{final2,seed13diff}-2026-12-22.log`).
- Relay 40 (2026-12-22), the prebuilt probe from `45b16c57` (parts 1 to 14, `9db96aec...`; one rebuild for parts 13 and 14, part 15
  on part 6's commands): part 13's three groups (1,160 calls: `imgw` 500 with 31 memory or crash lines, `itgw` 300 with 13,
  `irules13` 360 with 24, no exit), part 14's three (937 calls: `inii` 400 with 17, `inif` 250 with 9, `irules14` 287 with 22 and
  8 exits), part 15's three (1,537 calls: `inir` 500 with 8 and 13 exits, `inip` 300 with 2 and 4, `irules15` 737 with 6 and
  4) and part 6's new `ireglta` (202 `.lta` registration files, 4 memory lines and 14 exits), in five passes at seed 7 that agree on
  every group; seed 13 without the cache (the spec's §92.2, §94.2, §99.2 and §47.2). Parts 1 to 12: 59 of their 63 hashes unchanged;
  `iread`, `irules1`, `imat4` and `irules5` changed on memory lines only (`dump_diff.py`: none memory in neither); the spec's
  §92.1 gives their new hashes. `licence_reach.py`: `mwx` joins `LICENCE_COMMANDS`, `mgw` and `mtw` cannot reach the check. The probe
  as its own candidate over parts 1 to 14 (25,963 calls) and over part 15's groups: no unexplained line in either mode (logs
  `oracles/logs/fs-io-probe-r40-{final,part15,seed13diff}-2026-12-22.log`).
- Relay 42 (2026-12-22), the prebuilt probe from `87abbbac` (`9b476642...`: `MRIread`, `MRIreadEx`, `MRIremoveNaNs`, the
  conformed-size checks, the command lines, the labels' names, the paddings of an ANALYZE series' names): part 30's
  three groups (699 calls: `irea` 400 with 18 crash lines, `irnn` 200, `irules30` 99 with 2 and 3 exits), part 31's
  two (625 calls: `icnf` 500, `irules31` 125 with one memory line) and the labels' names (`icma`, 20 calls), in five
  passes at seed 7 that agree; seed 13 without the cache (the spec's §137.2); the probe as its own candidate: every
  line identical in either mode (log `oracles/logs/fs-io-probe-r42-small-2026-12-22.log`).
  Part 16's three groups (1,627 calls: `iana` 600 with 83 memory or crash lines and 16 exits, `ianw` 400 with 21,
  `irules16` 627 with 80 and 15) the same way (the spec's §103.2; log
  `oracles/logs/fs-io-probe-r42-part16-2026-12-22.log`).
  Part 33's three groups (1,083 calls: `im3z` 400 with 5 memory lines and 12 exits, `iwrp` 200 with 5 and 7,
  `irules33` 483 with 14 and 25) the same way (the spec's §143.2; log
  `oracles/logs/fs-io-probe-r42-part33-2026-12-22.log`).
  Part 19's four groups (1,781 calls: `icor` 360 with 6 memory or crash lines and 3 exits, `ibvl` 360 with 2, `iwcb`
  400 with 67, `irules19` 661 with 49 and 4) the same way, on the same build (the spec's §106.2; log
  `oracles/logs/fs-io-probe-r42-part19-2026-12-22.log`).
  Parts 1 to 15 on this build (27,499 calls, 73 groups, five passes that agree on every group): 66 hashes unchanged;
  `itags`, `ivgs`, `ifst`, `irules2`, `imat4`, `irules5` and `irules15` moved on memory lines and on numbers cut by
  the end of a file (the spec's §137.1 gives the new hashes and counts); seed 13 without the cache. The probe as its
  own candidate: no unexplained line with `--mode fix`, three with `--mode reproduce` (FS-245's memory contents,
  `imat4` and `irules5`) (log `oracles/logs/fs-io-probe-r42-final-2026-12-22.log`).
- Relay 46 of track E (2026-12-23), the same probe (`21ca7868...`): two groups on part 30's `mrr`: `ival` (200 calls, §119: curvature files and annotations read as volumes; 3 memory or crash lines, 1 exit) and `itif` (240,
  §148: TIFF images; 21 and 48), five passes that agree, seed 13, the probe as its own candidate: every line identical in either mode (log `oracles/logs/fs-io-probe-r46-2026-12-23.log`; the spec's §170). The TIFF files are made by the
  loop itself, from the TIFF 6.0 specification.
- Relay 43 (2026-12-22), the prebuilt probe from `bc15f71f` (`21ca7868...`: the calls of transforms, `GCAMread`,
  `GCAMwrite`, `MRIreorder`, `MRIreorder4`, `LabelRemoveOverlap`; `licence_reach.py`: `trn` and `gcw` join
  `LICENCE_COMMANDS`): parts 34, 36, 38 and 39's five groups (2,200 calls: `itrl` 400 with 25 memory or crash lines
  and 153 exits, `itrm` 400 with 32 and 21, `itrc` 200 with 33 exits, `igcw` 400, `irules34` 800 with 35 and 50) and
  parts 32 and 40's three (530 calls: `ireo` 240 with one memory line, `iro4` 120, `irules32` 170 with 6), five passes
  at seed 7 that agree; seed 13 without the cache (the spec's §159.2 and §141); the probe as its own candidate: no
  unexplained line in either mode (log `oracles/logs/fs-io-probe-r43-2026-12-22.log`). The 89 older groups on this build: 81 hashes unchanged,
  8 moved on memory lines and cut numbers (the spec's §159.1).
