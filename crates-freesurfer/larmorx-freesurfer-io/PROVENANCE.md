# Provenance: larmorx-freesurfer-io

**Replica: translated from FreeSurfer's source.** This crate holds `fs.io` (3.1-25 to 3.1-32) and `fs.labels` (3.1-33, 3.1-34) of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): the volume formats (`MRIread`/`MRIwrite`: MGH/MGZ, NIfTI, ANALYZE, the format probe, the other readers; FreeSurfer's tags, `.mat`, `.npy`, GIFTI volumes), FreeSurfer's changes to MINC's files, and colour tables, annotations, labels, `register.dat`, control points, point sets and CSV (`fs.labels`). It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

Queue item 3.1-25, piece 1 (FreeSurfer's foundations, track A, relay 10). Audited for third-party
code: none in these files (FreeSurfer's own: Bruce Fischl, Douglas Greve).

| file (FreeSurfer 8.2.0) | functions (lines) | module |
|---|---|---|
| `utils/fio.cpp` | `putf` (52), `getf` (60), `fread1` (73), `fread2` (83), `fread3` (96), `fread4` (109), `fwrite1` (122), `fwrite2` (129), `fwrite3` (144), `fwrite4` (154), `fwriteShort` (162), `freadDouble` (169), `freadInt` (182), `freadLong` (194), `freadShort` (207), `freadFloatEx` (229), `freadDoubleEx` (239), `freadIntEx` (249), `freadShortEx` (259), `fwriteInt` (270), `fwriteLong` (278), `freadFloat` (287), `fwriteFloat` (306), `fwriteDouble` (320), `znzread1` (334), `znzread2` (344), `znzread3` (357), `znzread4` (370), `znzwrite1` (383), `znzwrite2` (390), `znzwrite3` (405), `znzwrite4` (415), `znzwriteShort` (423), `znzwriteUShort` (431), `znzreadDouble` (439), `znzreadInt` (455), `znzreadLong` (469), `znzreadShort` (484), `znzreadFloatEx` (512), `znzreadDoubleEx` (522), `znzreadIntEx` (532), `znzreadShortEx` (542), `znzwriteInt` (553), `znzwriteLong` (561), `znzreadFloat` (570), `znzwriteFloat` (589), `znzwriteDouble` (603), `fio_dirname` (616), `fio_basename` (674), `fio_extension` (728), `fio_DirIsWritable` (762), `fio_FileExistsReadable` (783), `fio_IsDirectory` (797), `TSV::read` (1034), `TSV::print` (1103), `TSV::write` (1119) | `fio` |
| `packages/nifti/znzlib.c` (FreeSurfer's copy of znzlib, public domain) | `znzread`, `znzwrite` (the compressed branch: one `gzread`/`gzwrite`, the count over the member size) | `fio::fs_znzread`, `fs_znzwrite`, on `larmorx_io::znz`'s zlib layer |
| `utils/path.cpp` | `PathReadMany` (25), `PathWriteMany` (253), `PathAlloc` (296), `PathFree` (330, Rust's ownership), `PathIsPathFile` (342), `PathIsPathFileStream` (360), `PathConvertToLabel` (394), `PathCreateFromLabel` (424) (relay 67 of track C, for `mri_label2label --usepathfiles`); glibc's `getline` from its documented behaviour (a line with its newline; -1 and the buffer kept at the end); FS-1491 (the double free's abort), FS-1492, FS-1493, FS-1494 | `path` |
| `utils/bfileio.cpp` | `byteswapbufdouble` (51), `byteswapbuffloat` (81), `byteswapbufshort` (103) | `bfileio` |
| `utils/MRIio_old.cpp` | `MGHprint_error` (29), `lcalloc` (44) | `mriio_old` |
| (larmorx's own) | C's `FILE` as these functions use it: `fopen`'s modes and `errno`, `fread`/`fwrite` of members, `getc`, `fgets`, `feof`, `ferror`, `fclose`, `fseek`, `rewind`, `ftell`, `scanf`'s input; written from ISO C 7.21 and glibc 2.35's measured behaviour (`validation/investigations/glibc-stdio-probe/` for the seeks) | `cfile` |

Queue item 3.1-25, piece 2 (track A, relay 11), with tags.cpp (3.1-30) and colortab.cpp's binary
tables (3.1-33) taken early (the orchestrator's decision of 2026-11-13). Audited for third-party
code: none (FreeSurfer's own: tags.cpp and mri.h by Bruce Fischl, colortab.cpp by Kevin Teich and Bruce Fischl, fstagsio.cpp without an author line; the General Hospital Corporation's copyright).

| file (FreeSurfer 8.2.0) | functions (lines) | module |
|---|---|---|
| `utils/tags.cpp` | `TAGskip` (35), `TAGreadStart` (51), `TAGread` (75), `TAGwriteStart` (86), `TAGwrite` (99), `TAGwriteEnd` (109), `TAGmakeCommandLineString` (124), `TAGreadMatrix` (179), `TAGwriteMatrix` (195), `znzTAGreadStart` (250), `znzTAGwriteStart` (298), `znzTAGwriteEnd` (325), `znzWriteMatrix` (349), `znzReadMatrix` (405); `include/tags.h`'s tag numbers and `MATRIX_STRLEN` | `tags` |
| `utils/fstagsio.cpp` | `FStagsIO`'s 43 functions (22-1195: the `getlen_*`, `write_*`, `read_*`, `skip_tag`, the NIfTI extension's matrix and frame forms) | `fstagsio` |
| `include/mri.h` | `VOL_GEOM::write` (512), `VOL_GEOM::read` (562) | `fstagsio::vol_geom_write`, `vol_geom_read` |
| `utils/colortab.cpp` | `CTABreadFromBinary` (352), `CTABwriteIntoBinary` (390), `CTABreadFromBinaryV1` (573), `CTABwriteIntoBinaryV1` (668), `CTABreadFromBinaryV2` (707), `CTABwriteIntoBinaryV2` (825), `znzCTABreadFromBinary` (889), `znzCTABwriteIntoBinary` (927), `znzCTABreadFromBinaryV1` (951), `znzCTABwriteIntoBinaryV1` (1042), `znzCTABreadFromBinaryV2` (1081), `znzCTABwriteIntoBinaryV2` (1195) | `colortab_bin` |

Not translated from tags.cpp (unreached): `TAGwriteCommandLine`, `TAGwriteAutoAlign`, `znzTAGskip`
(`FStagsIO::skip_tag` is its reached copy), `znzTAGwrite`, `znzTAGwriteCommandLine`, `znzTAGreadFloat`,
`znzWriteAutoAlignMatrix`, `znzReadAutoAlignMatrix`.

The one-number readers and writers the inventory does not list as reached (`putf`, `getf`, `fread4`,
`fwrite1`, `fwrite4`, `fwriteShort`, `freadShort`, the other `Ex` readers, `fwriteDouble`, `znzread2/3/4`,
`znzwrite1/2/3/4`, `znzreadDoubleEx`, `znzreadShortEx`) are translated all the same (relay 12): the
surface files' readers and writers (`fs.surfio`, `mrisurf_io.cpp`) and `vlabels.cpp` call them.

Queue item 3.1-25, piece 3 (track A, relay 13). Audited for third-party code: none (fscnpy.cpp and
fscnpy.h without an author line; gifti.cpp by Kevin Teich and Nick Schmansky; dti.cpp by Douglas
Greve; the General Hospital Corporation's copyright). gifti.cpp's helpers work on gifticlib's
structures through `larmorx_io::gifti` (track C's port of gifticlib 1.12, public domain).

| file (FreeSurfer 8.2.0) | functions (lines) | module |
|---|---|---|
| `utils/fscnpy.cpp`, `include/fscnpy.h` | `fscnpy::fscnpy` (8), `~fscnpy` (29: Rust's drop), `npy2mri` (67), `__parse_header_dictionary` (215), `__getmritype` (371), `__getarchendian` (416: `<`, every supported platform), `__contiguousreorder` (470) | `fscnpy` |
| `utils/gifti.cpp` | `gifti_alloc_and_add_darray` (47), `gifti_get_DA_value_2D` (69-212) | `gifti` |
| `utils/dti.cpp` | `DTIwriteBValues` (848), `DTIwriteBVectors` (931), `DTIparsePulseSeqName` (980), `DTIbvecChangeSpace` (1083) | `dti` |
| (larmorx's own) | `fscnpy::ShapeVec`: libstdc++'s `std::vector<int>` as `npy2mri` uses it (`push_back`'s growth by doubling with new places unwritten, `pop_back`, `erase(begin())`), from the C++ standard's and libstdc++'s documented behaviour, for FS-206 | `fscnpy` |

Not translated: `fscnpy::read` (no caller), `fscnpy::write` (empty), `exec_progress_callback` (freeview's
progress bar: nothing without its callback); the rest of gifti.cpp (3.1-26) and of dti.cpp (the items
that reach it).

Not reached by any default-path program, so not translated: `MGHopen_file`, `fio_NLines`, `fio_pushd`, `fio_popd`, `fio_fullpath`, `fio_mkdirp`,
`fio_FileHasCarriageReturn`, `makelocallink`, `TSV::IsTSVExt` (`mri_glmfit` only); `lmalloc`,
`file_name`, `buffer_to_image`, `image_to_buffer`; `bfileio.cpp`'s bfile readers.

## Changes from the originals

- D13 (`docs/findings/freesurfer-io.md`, `larmorx_core::defects`): FS-49 and FS-167 (missing bytes
  0, both modes), FS-168 (`.`, both modes), FS-169 (the whole name, both modes), FS-170 (no names,
  both modes), FS-171 (the byte before the line never read), FS-172 (an error by default; FreeSurfer's
  stale numbers where it moves on, an error where it reads for ever), FS-173 (formats refused, both
  modes), FS-174 (status 1 by default), FS-175 (a group past the buffer left, both modes), FS-176
  (exact by default; `larmorx-freesurfer-core::machine::swap_long64`).
- Memory as x86-64 holds it: numbers are built from their big-endian bytes on every platform; the
  `Ex` readers overwrite the caller's value's little-endian bytes, as FreeSurfer does on x86-64.
- `TSV`'s column names are byte strings (`larmorx-freesurfer-core::fio::Tsv`), as C++'s
  `std::string`s hold them.
- `TSV::print`'s formats are printed by `larmorx-freesurfer-core::cstd::format_double` (`%f`, `%e`,
  `%g` and their flags, as glibc; `%a` refused).
- Piece 2: FS-177 to FS-194 (`docs/findings/freesurfer-io.md` Part 2). The skippers and the colour
  table readers never allocate a length or a count before reading: they read what the file holds
  (FS-178, FS-191), with the impossible lengths' exit kept and counts above 2^20 (version 1) or 2^24
  (version 2) refused. `TAGread`, `read_data` take the caller's buffer as a slice: bytes beyond it are
  read and dropped. `FStagsIO` holds the znz file it writes (`FsTagsIo { fp, niftiheaderext }`); the
  frames' matrix and the labels are Rust values (`Matrix`, `labels[(x * y0 + y) * z0 + z]`).
- `CFile::tell` (`ftell`) for `TAGwriteStart`'s position.
- `lcalloc` returns a vector of the caller's element type (`nmemb` elements; the C `size` is checked
  for the product's overflow).
- Piece 3: FS-199 to FS-220 (`docs/findings/freesurfer-io.md` Part 3; FS-206 in
  `larmorx-freesurfer-mri`). `npy2mri` reads the header into a heap buffer of the bytes the file gives
  (zeros after them), whatever its length; its parse runs on that buffer with FreeSurfer's NUL writes
  and stops at its end. Its messages go to the caller's standard output; its exits are
  `Fatal::Exit(1)`. The volume's voxels are copied into `Mri::chunk`. `gifti_get_DA_value_2D` reads
  the data's little-endian bytes (zeros past them: gifticlib's arrays always hold their values).
  `DTIbvecChangeSpace` copies `bvec` before the in-place product. The b-value writers write the
  file's text at once.

Queue item 3.1-27, piece 1 (track A, relay 14): the volume format probe, with the pieces it needs
taken early (mri_identify.cpp's lines 697-1195 from 3.1-28, `MRIgetVolumeName` from mriio.cpp
(3.1-28), signa.cpp's header test from 3.1-30, DICOMRead.cpp's format-probe functions, which stay in
fs.io by the orchestrator's decision of 2026-11-13). Audited for third-party code: mri_identify.cpp
(Christian Haselgrove), signa.cpp (GE's `mvtsunf` conversion inside `ghf`, as FreeSurfer carries it),
Bruker.cpp, DICOMRead.cpp (Sebastien Gicquel, Douglas Greve): FreeSurfer's own, the General Hospital
Corporation's copyright; the DICOM reader they call is CTN 3.0.6's (`larmorx_io::dicom`, Apache-2.0
AND LicenseRef-CTN, the main package's crate, used as a dependency).

| file (FreeSurfer 8.2.0) | functions (lines) | module |
|---|---|---|
| `utils/mri_identify.cpp`, `include/mri_identify.h` | `type_to_string` (47), `string_to_type` (146), `mri_identify` (201), `IDtypeFromStem` (394), `IDstemFromName` (423), `IDextensionFromName` (486), `IDnameFromStem` (537), `is_cor` (571), `is_brik` (594), `is_siemens` (608), `is_genesis` (664), `is_ge_lx` (697), `is_analyze` (723), `is_mnc` (764), `is_mgh` (802), `is_bshort` (817), `is_bfloat` (829), `is_bhdr` (840), `bhdr_stem` (854), `bhdr_firstslicefname` (878), `bhdr_precisionstring` (909), `bhdr_precision` (942), `is_sdt` (967), `is_gdf` (998), `is_otl` (1011), `is_ximg` (1024), `is_nifti1` (1026), `is_nii` (1071), `is_nrrd` (1112), `IDisCurv` (1195); the magic numbers; `include/mri.h`'s format numbers (1516-1553) | `identify` |
| `utils/mriio.cpp` | `MRIgetVolumeName` (472); `include/mri.h`'s `MRIIO_Strip_Pound` (2033) | `identify::mri_get_volume_name`; `larmorx_freesurfer_core::globals::Globals::mriio_strip_pound` |
| `utils/Bruker.cpp` | `checkBrukerFiles` (201), `is_bruker` (834); since relay 17 `brukerRead` (146), `splitParameterValue` (261), `readBrukerD3proc` (290), `buildVoxToRASTransform` (346), `readBrukerAcqp` (532), `readBrukerReco` (657), `readBrukerVolume` (771), `include/Bruker.h`'s `BrukerTransform` | `bruker` |
| `utils/signa.cpp`, `include/signa.h` | `ghc` (69), `ghi` (77), `ghf` (93), `get_signa_header_info` (144), `is_signa` (179); the header's offsets and `HINFO` | `signa` |
| `utils/DICOMRead.cpp` | `IsDICOM` (5410), `IsSiemensDICOM` (1479), `GetObjectFromFile` (1207), `GetElementFromFile` (1164), `AllocElementData` (1252) and `FreeElementData` (1408) for the Manufacturer element, `DCMPrintCond` (5523); `IsDICOM`'s static answer | `dicom_probe`; the state in `Globals::dicom` |
| `packages/dicom/dcm.c` (FreeSurfer's copy of CTN 3.0.6) | `DCM_GetElement` (2699) with `locateElement` (6601), `DCM_GetElementValue` (950) for one element of the object's top level read into memory; FreeSurfer's two changes to CTN's behaviour (the "Data Element ... longer" message, the 4-byte swap in pairs) as `dicom_probe::FsDialect` | `dicom_probe` |
| (larmorx's own) | `COND_DumpConditions`'s output byte for byte (`dicom_probe::dump_conditions`: larmorx-io's `CondStack::dump` goes through text streams); `CFile`'s reads of a folder failing with `EISDIR` on every platform and the failed read's `errno` | `dicom_probe`, `cfile` |

Queue item 3.1-27, piece 2 (track A, relay 15): mosaics and MATLAB files. Audited for third-party
code: mosaic.cpp (Douglas Greve) and matfile.cpp (Bruce Fischl): FreeSurfer's own, the General
Hospital Corporation's copyright. matfile.cpp calls the system zlib's `uncompress` (zlib 1.2.11 on
the official build's Ubuntu): larmorx decodes with `flate2` on `zlib-rs` (Zlib licence, a dependency
already in the lock file), its results mapped to `uncompress`'s (`Z_OK`, `Z_BUF_ERROR`,
`Z_DATA_ERROR`).

| file (FreeSurfer 8.2.0) | functions (lines) | module |
|---|---|---|
| `utils/mosaic.cpp`, `include/mosaic.h` | `VolSS2MosSS` (72), `MosSS2VolSS` (129), `CheckMosaic` (205) | `mosaic` |
| `utils/matfile.cpp`, `include/matfile.h` | `Matlab_Install_printf` (55), `MatlabWrite` (61), `MatlabRead` (68), `MatFileRead` (141), `MatFileWrite` (206), `matFree` (276), `matAlloc` (286), `readMatFile` (310), `MatReadHeader0` (458), `swapBytes` (503), `ReadMatlabFileVariable` (516), `ReadMatlabFileContents` (545), `MLFCprint` (628), `MLFCfree` (645), `znzreadMatFile` (671), `MatlabRead2` (765), `MatReadHeader` (863), `znzMatReadHeader` (1061); the `MAT_*`, `MATFILE_*` constants, `MATFILE`, `MLFC` | `matfile` |

Changes for piece 2: the official build's integer arithmetic for mosaics (GCC 8.4.0 at `-O3`: the
bounds as `x >= n`, the remainder from the division); C's `ungetc` modelled by a push-back stack over
`CFile` (`matfile::Pb`), a relative seek counting the bytes given back; `matAlloc`'s rows held flat;
`MATFILE`'s fields never written tracked by a mask (0 in their place, noted); the decoded buffer of a
compressed variable read with glibc's allocation sizes (zero within, memory contents beyond, noted);
`MatlabRead2`'s and `MatFileRead`'s files closed (FS-242). The corrected readers (`fix`) are larmorx's
own: MATLAB's version 4 and 5 formats read by their definition (MATLAB's MAT-file format document).

## FreeSurfer files and functions translated (part 6, relay 16: reading volumes and registration files)

| FreeSurfer file | What | Here |
|---|---|---|
| `utils/mriio.cpp` 204-257, 488-1105 | `setDirectionCosine`, `mri_read`, `nan_inf_check`, `MRIreadType`, `MRIreadInfo`, `MRIreadHeader` (taken early from 3.1-28) | `mriio.rs` |
| `utils/mriio.cpp` 10853-11245, 12195-12420 | `local_buffer_to_image`, `mghRead` (FS-1485 since relay 71: the frames after those read passed over by default), `MRITAGread` (taken early from 3.1-30) | `mriio.rs` |
| `utils/registerio.cpp` 43-162 | `regio_read_register` (taken early from 3.1-34; its `.lta` branch through `RegisterLta`) | `registerio.rs` |
| `utils/resample.cpp` 109-118 | `float2int_code` | `registerio.rs` |
| `packages/minc/minc_gaussian.c` 157-290, `minc_volume_io.c` (its changes to MINC 1.5.1's reader: messages, transform types, tokens, `~user`) | `invert_4x4_matrix`, FreeSurfer's volume_io dialect of `larmorx_io::xfm` (MNI's notice: `LicenseRef-MNI`) | `minc.rs` |

Third-party code: `packages/minc` is MNI's volume_io reworked by FreeSurfer (MNI's permissive notice); `minc.rs`
carries both licence names. No other third-party code in these lines.

Changes of relay 50 (track A, `mri_add_xform_to_header`): `minc.rs`'s `input_transform_file_ex`
gives what C's `transform` argument holds after a failed read (`minc_volume_io.c` 1443-1452: the
transforms read before the failure) and sets `errno` as the read's own file operations leave it;
`mghRead`'s tag reader and `corRead` keep that partial transform in the volume (their matrices
cleared, the name emptied, as `mriio.cpp` 12303-12307 and 1720-1725 do). A relative name read in
the program's folder no longer shows that folder in volume_io's messages (FreeSurfer opens the name
in its working directory and prints it as given); on Windows a name the port built from the working
folder (`mri_read`'s, `corRead`'s transform name) has that folder's backslashes written as `/` for
volume_io (whose escape would drop them) and printed as written.

Changes for part 7 (relay 17, Bruker's readers): `BrukerTransform`'s and the readers' outputs held as
`Option`s (`None`: never written, FS-401, 0 in both modes); the line buffer as the C string `fgets`
gives (its first NUL ends it); the `sscanf` calls through `larmorx_freesurfer_core::cscan::Scanf`;
`stuff_four_by_four`'s float rounding and `MatrixMultiply` through fs.core's `matrix_multiply` (the
in-place products as copies, as `MatrixMultiplyD` does); the voxel size and offset in the official
object code's operation order (`fov * 10 / size`; `-vox * (ft_size - 1) * 0.5`, the halving equal
to the source's `/ 2.`); the files closed where FreeSurfer leaves them open (FS-260);
`exec_progress_callback` a no-op (no FreeSurfer program sets a progress callback). The defaults of
FS-402 and FS-404 are larmorx's own: the voxels read by their type's size and in `$RECO_byte_order`'s
order (ParaVision's documented parameter).


## FreeSurfer files and functions translated (part 8, relay 18: FreeSurfer's 2-D images)

| FreeSurfer file | What | Here |
|---|---|---|
| `utils/image.cpp` 65-145, 384-468, 526-569, 977-1500, 3748-3822; `include/image.h`, `include/hips.h` (the `IMAGE` header, the formats, the pixel macros) | `ImageAlloc` (65, 3.1-26's line), `ImageAllocBuffer`, `ImageFree`, `ImageCopy`, `ImageClearArea`, `ImageCheckSize`, `ImageSetSize`, `ImageCopyFrames`, `ImageRescale`, `ImageScaleDown`, `ImageScaleUp`, `init_header`, `h_copy`, `free_header` (the reached 14 of the file's 73 functions) | `image.rs` |
| `utils/hips.cpp` 4-5, 42-47 | `hips_cplxtor`, `hips_rtocplx` (fs.core's globals), the conversion stubs `h_tob` ... `h_toi` | `image.rs` |
| `utils/filter.cpp` 713-1041 | `ImageConvolve1d`, `ImageReduce` with its kernel, `ImageReduce1d` (fs.filter's, here because `ImageScaleDown` calls them and fs.filter's crate sits above fs.io) | `image.rs` |
| `include/macros.h` 35, 118 | `exp2` as `pow(2.0, f)`, `ISPOW2` (decided exactly: `ispow2`, `nint_log2`) | `image.rs` |

Changes for part 8: the pixels one `Vec<u8>` of the length FreeSurfer allocates, the pointer walks
(`image += sizeimage` per frame, restored at the end) as byte offsets, every pixel access checked
(FS-405: both modes skip the write and read 0); floats as their little-endian bytes; the sums in the
official object's operand order through `larmorx_freesurfer_core::sse`; `ImageReduce`'s `static`
work image and `ImageConvolve1d`'s `static` index tables made each call (only memory differs);
`ISPOW2` and `nint(log2(1 / scale))` decided without `log2f`/`log2`/`pow` (exact for the values they
meet: a power of two's logarithm is exact in glibc, and the count is computed only next to one).
The defaults of FS-406 (clamped conversions), FS-407 (the destination frame), FS-408 (every frame
reduced), FS-409 (the copy returned) and FS-410 (`ERROR_NO_MEMORY`) are larmorx's own.


## FreeSurfer files and functions translated (part 9, relay 19: fs.labels' text colour tables and lookups)

| FreeSurfer file | What | Here |
|---|---|---|
| `utils/colortab.cpp` 55-262, 420-571, 1245-1765, 1779-2167, 2480-2496; `include/colortab.h` (`CTAB_VERSION_TO_WRITE`, `ctabDuplicates`, `AnnotToRGB`) | `CTABreadASCII`, `CTABreadASCII2` (with `ctabDuplicates`), `CTABreadASCIIttHeader`, `CTABalloc`, `CTABunique`, `CTABcountRepeats`, `CTABrandom`, `CTABreadDefault`, `CTABgetNumberOfValidEntries`, `CTABgetNumberOfTotalEntries`, `CTABisEntryValid`, `CTABhasEntry`, `CTABrgbAtIndexi`, `CTABcopyName`, `CTABrgb2Annotation`, `CTABentryNameToIndex`, `CTABentryNameToAnnotation`, `CTABannotationAtIndex`, `CTABfindAnnotation`, `CTABfindDuplicateNames`, `CTABfindIndexFromAnnotation`, `CTABfindRGBi`, `CTABfindName`, `CTABprintASCII`, `CTABwriteFileASCII`, `TissueTypeSchema`, `TissueTypeSchemaDefault`, `TissueTypeSchemaDefaultHead`, `CTABmerge` | `colortab.rs` |
| `include/cma.h` | the structure numbers the two schemas name (`Left_Cerebral_Cortex` 3 ... `Head_ExtraCerebral` 258) | `colortab.rs` (`tt_default`, `tt_default_head`) |
| `utils/registerio.cpp` 161-350, 523-534 | `regio_print_register`, `regio_write_register`, `regio_read_mincxfm`, `regio_write_mincxfm`, `regio_read_registermat` (3.1-34) | `registerio.rs` |
| `utils/mriio.cpp` 12278-12310 (part 6's `MRITAGread`, changed) | the transform name's buffer: its bytes never written tracked (FS-421) | `mriio.rs` |

Changes for part 9: the table's places a `Vec<Option<Box<ColorTableEntry>>>` (fs.mri's structure);
lines read through `CFile::fgets` with FreeSurfer's 1,024-byte buffer and `fgetl`'s rules, numbers
and names through fs.core's `cscan::Scanf` (glibc's `sscanf`, `errno` kept in `Globals`);
`CTABreadASCIIttHeader`'s two passes over the lines read once (the last line twice, as `fgets`
leaves its buffer at the end); `stricmp` on bytes (FS-11 noted for 1,024 bytes or more);
`CTABprintASCII`'s `%3d` and `%-30s` written byte by byte; `ctabDuplicates` returned by
`ctab_read_ascii2_counted` (no global); `CTABprintASCII(ct, stdout)` as `ctab_print_ascii_stdout`;
`FSENVgetenv`'s colour-table reader given the program's globals and output (fs.core's
`fsenv_getenv`). The defaults of FS-413 (a negative structure an error, a larger one kept), FS-414
(a bad `#ctTType` line an error), FS-417 (empty places skipped), FS-418 (the table grown) and the
caps of FS-420 (2^24 places, 2^20 random entries) are larmorx's own; FS-415 closes the file (no
notice), FS-416 returns no table.


## FreeSurfer files and functions translated (part 10, relay 20: fs.labels' labels, control points, annotation tables, point sets)

| FreeSurfer file | What | Here |
|---|---|---|
| `utils/label.cpp` 54-214, 534-620, 804-845, 1121-1132, 1246-1305, 2543-2575; `include/label.h` 35-63 (`LABEL_VERTEX`, `LABEL`, `LABEL_COORDS_*`); `include/mri.h` 86-89 | `LabelReadFrom`, `LabelRead`, `LabelFree`, `LabelWriteInto`, `LabelWrite`, `LabelAlloc`, `labelLoadTransform`, `LabelCopy`, `LabelRemoveDuplicates`, `LabelHasVertex`, `LabelRealloc` | `label.rs` |
| `utils/ctrpoints.cpp` 37-170, 495-558; `include/ctrpoints.h` (`MPoint`) | `MRIreadControlPoints`, `MRIwriteControlPoints`, `MRIfillPoints` | `ctrpoints.rs` |
| `utils/annotation.cpp` 44-89, 115-316, 524-555; `include/annotation.h` (`annotation_table_file`) | `ATABLE_ELT`, `read_named_annotation_table`, `read_annotation_table`, `annotation_to_index`, `index_to_name`, `index_to_annotation`, `annotation_to_name`, `set_atable_from_ctable`, `print_annotation_table`, `print_annotation_colortable` | `annotation.rs` |
| `include/pointset.h`; `utils/pointset.cpp` 17-71, 103-154 | `fsPointSet` (`Point`, `add`, `set`, `get`, `remove`, `clear`, `npoints`, `print`, `printCoords`, `writeCoords`), `save`, `save_as_ctrlpoint`, `writeCentroidTable` | `pointset.rs` |
| `utils/utils.cpp` 284-304 (`fgetl`) | with the caller's buffer size (199 for control points and annotation tables) | `label.rs` (`fgetl`) |

Changes for part 10: a label's places a `Vec<LabelVertex>` of `max_points` places, its names and
space `Vec<u8>` C strings (FS-423, FS-427: longer ones kept whole), its subject's transform a
`larmorx_io::xfm::GeneralTransform` with its forward and inverse matrices (`None`: the zeroed
`General_transform` of a label without one), its surface, hash and template pointers the caller's
handles (`Option<usize>`); `getenv` through the program's `Environment`; files through `CFile` (the
program's directory for relative names); `sscanf` through fs.core's `cscan::Scanf`; numbers through
`cstd::fmt_f` and `format_double` (`%g`, the streams' default); FreeSurfer's process-wide
annotation table (`atable`, `num_entries`, `annotation_table_file`) the caller's
`AnnotationTables`; `fsPointSet`'s `ofstream`s as whole-file writes (a file that does not open is
not written, as a failed stream); `MRIfillPoints`' sums and differences in the official object's
operand order through `larmorx_freesurfer_core::sse`. The defaults of FS-424 (no points stored),
FS-425 (only the points read), FS-428 (closed once), FS-429 (the copy's places made), FS-430 (whole
names), FS-431 (nothing removed) and the cap of FS-426 (2^26 places) are larmorx's own.
`loadfsPointSet` and the label coordinate conversions are not ported yet (see the findings' Part 10).

## FreeSurfer files and functions translated (track D's GIFTI volumes, moved here in its relay 23)

Written by track D (the surface track) in its relays 21 and 22 in `larmorx-freesurfer-surf` and
moved here in its relay 23, so that `MRIread` and `MRIwrite` (this crate) reach the GIFTI volume
functions without the surface crate (the orchestrator's decision: they need no surface type).
Behaviour: `specs/freesurfer-surfio.md` §107-111; mechanisms: `docs/findings/freesurfer-surfio.md`
§23-24.

| FreeSurfer file | What | Here |
|---|---|---|
| `utils/gifti.cpp` 1231-1411, 1506-1609; `include/mri.h` 677-683 (`MGZ_INTENT_*`) | `MRISreadGiftiAsMRI`, `mriWriteGifti` (FS-521, FS-522, FS-395) | `gifti_vol.rs` |
| `utils/gifti.cpp` 213-336, 1416-1424, 2857-3006 | `gifti_set_DA_value_2D` (FS-17), `insertCommonMetaData` (`errno` 0 as glibc's `getpwuid` leaves it, since relay 32 of track D; the user name from `/proc` and `/etc/passwd` as `getpwuid`, else `USER`/`USERNAME`; `Date` by `currentDateTime`), `readLabelTable` (FS-389, FS-80) with the colour entries it builds | `gifti_common.rs` |
| `utils/gifti.cpp` (the steps its readers and writers repeat) | `gifti_read_image` with a version "1" made "1.0" and gifticlib's check (FS-395), the writers' end (`gifti_valid_gifti_image`, `gifti_write_image`, `gifti_free_image`), `gifti_get_meta_value`, `gifti_DA_rows_cols` as the readers count vertices, the arrays' attributes and sizes | `gifti_common.rs` |
| `packages/gifti/gifti_io.c` 4232-4250, `gifti_xml.c` 1236-1252 | FreeSurfer's two changes to gifticlib 1.12 (`FsGifti`, over `larmorx_io::gifti`) | `gifti_common.rs` |
| (larmorx's own) | `streams::Io`: standard output, standard error and the environment passed together (moved from the surface crate's `coords`) | `streams.rs` |

Changes for this part: gifticlib's settings and persistent state (its globals `G` and `GXD`) are
fs.core's `Globals::gifti`, one per run as in FreeSurfer, which the volume and the surface functions
share (before relay 23 they were the surface crate's `SurfGlobals::gifti`).

## FreeSurfer files and functions translated (part 11, relay 21 of track A: GIFTI branches, MRIwrite, point-set files)

| FreeSurfer file | What | Here |
|---|---|---|
| `utils/mriio.cpp` 783-784 | `mri_read`'s GIFTI branch (`MRISreadGiftiAsMRI`) | `mriio.rs` |
| `utils/mriio.cpp` 1109-1295, 1309-1360; `include/mri.h` 1906-1908 | `MRIwriteType` (the directory check, the refusals, the GIFTI branch, the b-values tail), `MRIwrite` (the several volumes' names, FS-432) | `mriio.rs` |
| `utils/pointset.cpp` 74-92; `include/json.h` 14249 | `loadfsPointSet` (FS-433), FreeSurfer's `type_error.305` wording | `pointset.rs` |

Changes for part 11: the writers not ported yet (COR, MINC, image, `.bhdr`, bshort, bfloat, ANALYZE,
BRIK, the morphs, MGH, GDF, NIfTI, NRRD) answer with a message and -1; `chklc` passes (the port needs
no key); `stat` as `std::fs::metadata`; the several volumes as a slice; `loadfsPointSet`'s nlohmann
values through `larmorx_core::json` (track C's port), its uncaught exceptions as FS-433's clear error
(status 1) or, with `reproduce`, the abort's lines and status 134. `errno` set as FreeSurfer leaves it
after gifticlib's failed `fopen` (read and write) and after `getpwuid` (0) in `gifti_common.rs` and
`gifti_vol.rs`.

## FreeSurfer files and functions translated (part 13, relay 23 of track A: MGH and MGZ written)

| FreeSurfer file | What | Here |
|---|---|---|
| `utils/mriio.cpp` 11247-11518; `include/mri.h` 2027 | `mghWrite` (FS-439 to FS-446, FS-58) | `mriio_write.rs` |
| `utils/mriio.cpp` 12421-12534 | `MRITAGwrite` (FS-441) | `mriio_write.rs` |
| `utils/mriio.cpp` 1197-1198 | `MRIwriteType`'s MGH branch | `mriio.rs` |
| `utils/mriio.cpp` 9522-9760, 10229-10398, 12538-12731, 12865-12899; `utils/mri2.cpp` 653-735 | `niiWrite` (FS-447, FS-448, FS-449, FS-58), `mriToNiftiSform`, `mriToNiftiQform`, `__getMRITAGlength`, `__writeFSniiextensionHeader`, `mri_reshape` as `niiWrite` calls it (the ico7 surface) | `mriio_write.rs` |
| `utils/mriio.cpp` 1206-1210 | `MRIwriteType`'s NIfTI branch | `mriio.rs` |
| `utils/mriio.cpp` 8177-8363 | `nifti1Write` (FS-447, FS-449, FS-451, FS-452, FS-58; relay 24) | `mriio_write.rs` |
| `utils/mriio.cpp` 1124-1135, 1203-1205 | `MRIwriteType`'s `stat` (its `errno`) and NIfTI-1 branch (relay 24) | `mriio.rs` |
| `utils/mriio.cpp` 8365-8979, 10107-10227, 10400-10441, 12149-12198, 12717-12859; `include/mri.h` 310-326; `utils/mri2.cpp` 653-735 | `niiRead`, `niftiSformToMri`, `niftiQformToMri`, `swap_nifti_1_header`, `niiPrintHdr`, `__niiReadHeaderextension`, `__niiReadSetVox2ras`, `__readFSniiextensionHeader`, `MRI::update_ras_xform`, `mri_reshape` as the readers call it (FS-454 to FS-460, FS-641 to FS-643; relay 25) | `mriio_nifti.rs` |
| `utils/mriio.cpp` 7680-8175 | `nifti1Read` (FS-453, FS-454, FS-457, FS-458, FS-643, FS-644; relay 25) | `mriio_nifti.rs` |
| `utils/mriio.cpp` 772-777 | `mri_read`'s NIfTI branches (relay 25) | `mriio.rs` |
| `utils/utils.cpp` 1551-1556 | `exec_progress_callback` (no callback in the port's programs: nothing) | (not translated) |
| `utils/mriio.cpp` 4746-5970; `include/analyze.h`; `include/mri.h` 2031-2032 | `GetSPMStartFrame`, `CountAnalyzeFiles`, `DumpAnalyzeHeader`, `ReadAnalyzeHeader`, `analyzeRead`, `analyzeWrite`, `printDirCos`, `analyzeWriteFrame`, `analyzeWriteSeries`, `analyzeWrite4D`, `swap_analyze_header`, the `dsr` header, `N_Zero_Pad_Input` and `N_Zero_Pad_Output` (in larmorx-freesurfer-core's `Globals`); `utils/mri.cpp` 11761-11804 and `utils/mri2.cpp` 1866-1887: the path of `MRISeqchangeType` (`MRIchangeType`'s unscaled copy) and `MRImultiplyConst` the scale factor reaches (FS-457, FS-645 to FS-656, FS-58; relay 26) | `mriio_analyze.rs` |
| `packages/nifti/nifti1_io.c` 2674-2948, 3364-3410 (niftilib, public domain) | `is_nifti_file` as `analyzeRead` calls it, with `nifti_validfilename`, `nifti_find_file_extension`, `nifti_findhdrname`, `nifti_is_gzfile`, `nifti_fileexists` (relay 26) | `mriio_analyze.rs` |
| `utils/mriio.cpp` 640-642, 1170-1175 | `mri_read`'s and `MRIwriteType`'s ANALYZE branches (relay 26) | `mriio.rs` |
| `utils/mriio.cpp` 1362-1903 | the COR header's flags, `corRead`, `corWrite` (FS-657 to FS-660, FS-672, FS-166; relay 27) | `mriio_cor.rs` |
| `utils/mriio.cpp` 2766-4013; `utils/mri.cpp` 11806-11870 | `bvolumeWrite`, `get_b_info`, `bvolumeRead`, `decompose_b_fname`, `write_bhdr`, `read_bhdr`; the unscaled path of `MRIchangeType` (copied: fs.io cannot call fs.volume) (FS-661 to FS-671, FS-58, FS-249; relay 27) | `mriio_bvol.rs` |
| `utils/mriio.cpp` 5970-6520, 10566-10870 | `gdfRead` (with `gdf_crop_flag`, larmorx-freesurfer-core's `Globals`), `gdfWrite`, `sdtRead`, `MRIreadRaw` and its buffer copies (FS-673 to FS-679, FS-58; relay 27) | `mriio_gdf.rs` |
| `utils/mriio.cpp` 4014-4745 | `genesisRead`, `gelxRead` (FS-680: FreeSurfer's crash in `reproduce`, the series read by default; FS-681 to FS-685, FS-167, FS-249; the arithmetic in the operand order of the official object code; relay 28) | `mriio_ge.rs` |
| `utils/mriio.cpp` 7275-7620; `utils/signa.cpp` 200-322 | `ximgRead` (FS-684, FS-682, FS-167, FS-249), `signaRead` and `orderShortBuffer` (FS-686, FS-687, FS-684; relay 28) | `mriio_ge.rs`, `signa.rs` |
| `utils/mriio.cpp` 1904-2379; `utils/imautils.cpp` | `siemensRead` with the old-Siemens `.ima` header reader `imaLoadFileInfo` and its helpers (`imaLoadVal`, `imaLoadValFromKey`, the dictionary, `imaParseName`, the file counting), as far as `siemensRead` reaches them (FS-688 the stack-free crash, FS-689 memory, FS-690 the unused-cosine slip, FS-691 the field-of-view swap, FS-692 the transposed raw volume; FS-01; relay 29) | `mriio_siemens.rs` |
| `utils/afni.cpp`; `include/AFNI.h` | `AFinit`, `AFclean` (Rust's drop), `printAFNIHeader`, `get_afni_int`, `get_afni_float`, `get_afni_string`, `readAFNIHeader`, `findMinMaxByte`, `findMinMaxShort`, `findMinMaxFloat`, `afniRead`, `afniWrite` (its refusal; the rest unreachable) (FS-693 to FS-717, FS-249, FS-01; relay 30) | `afni.rs` |
| `utils/mriio.cpp` 7631-7673, 9984-9987 | `MRISreadCurvAsMRI` (FS-49, FS-167), `mriNrrdWrite` (relay 30) | `mriio.rs` |
| `utils/annotation.cpp` 1248-1310 | `ReadAnnotAsMRISeg` (FS-49, FS-53; relay 30) | `annotation.rs` |
| `utils/mriio.cpp` 643-647, 781-798, 830-925, 1176-1178, 1211-1213 | `mri_read`'s BRIK, curvature and annotation branches and its frees (FS-672, FS-717); `MRIwriteType`'s BRIK and NRRD branches (relay 30) | `mriio.rs` |
| `utils/mriio.cpp` 516-528, 1116-1160 | `mri_read`'s COR, bhdr, bshort and bfloat branches; `MRIwriteType`'s COR, bhdr (FS-666), bshort and bfloat branches (relay 27) | `mriio.rs` |
| `utils/imageio.cpp` 119-130, 147-196, 255-342, 459-518, 612-658, 1495-1505, 1687-1720, 1744-1781, 1799-1874 | `ImageWrite`, `ImageFWrite`, `ImageFRead` (over the HIPS stubs), `ImageReadFrames`'s open, `ImageRead`, `ImageUnpackFileName`, the netpbm stubs (`HAVE_NETPBM` undefined), `JPEGReadImage` and `JPEGWriteImage` (relay 39: whole, over track C's `larmorx_io::jpeg`: IJG 6b's decompressor and compressor), `RGBReadImage`, `RGBwrite` (FS-718, FS-719, FS-727, FS-730 to FS-732; relay 31) | `imageio.rs` |
| `utils/image.cpp` 808-826, 3015-3080 | `ImageFromMatrix` (FS-719), `ImageInvert` with `ImageSplit`'s and `ImageCombine`'s allocations (the pixels' values unused: `ImageToMRI` refuses complex images) (relay 31) | `imageio.rs` |
| `utils/rgb.cpp`; `include/rgb.h` | `iopen`/`imgopen` (read and write), `getrow`, `putrow` (uncompressed 1-byte pixels: what `RGBwrite` reaches), `iclose`, `iflush`, `img_seek`, `img_badrow`, `img_read`, `img_write`, `img_optseek`, `img_getrowsize`, `img_rle_expand`, `cvtimage`, `cvtshorts`, `cvtlongs` (as reading reaches them), `swapImage`, `tmpswapShort`, `tmpswapInt`, `isetname`, `ibufalloc`, `i_errhdlr` (no error function: message and `exit(1)`) (FS-720 to FS-729; relay 31) | `rgb.rs` |
| `utils/mriio.cpp` 785-794, 1143-1150, 1191-1196, 9981-10101 | `mri_read`'s image branch, `MRIwriteType`'s image and ITK branches, `itkMorphWrite` (FS-733, FS-449, FS-58; relay 31) | `mriio.rs`, `mriio_write.rs` |
| (larmorx's own) | the hook table for the conversions `mri_read` and `MRIwriteType` call in crates above this one (`ImageToMRI`, `MRItoImage`: fs.volume registers them; relay 31) | `upper.rs` |
| `utils/mriio.cpp` 613-615 | `mri_read`'s GCA branch (`readGCA` through the hook table: fs.gca registers it; the start frame -1 after it; relay 35) | `mriio.rs`, `upper.rs` |
| `utils/mriio.cpp` 656-692 | `mri_read`'s `MGH_MORPH` branch (fs.gca's `read_morph` through the hook table; the frames it gives back; relay 38) | `mriio.rs`, `upper.rs` |
| `utils/mriio.cpp` 778-780, 9787-9975; `include/mri.h` (`MRI*seq_vox`); `utils/mri.cpp`'s `MRIorientationStringToDircos` for `RAS`, `LAS`, `LPS` | `mri_read`'s NRRD branch, `mriNrrdRead` over `larmorx_io::nrrd::load_with_errno` (NrrdIO r3991, track C's port: the main package's) (FS-734 to FS-741; relay 32) | `mriio_nrrd.rs`, `mriio.rs` |
| `utils/mriio.cpp` 646-648, 2381-2592; `include/mri.h` (`MRI*seq_vox`); `packages/minc`'s `MI_LOG_PKG_ERROR2` / `MI_LOG_SYS_ERROR1` sites, `minc_convenience.c` 568, `minc_volume_io.c` 2035, 2073, 2289 (their messages and lines) | `mri_read`'s MINC branch, `mincRead` over `larmorx_io::minc` (MINC 1.5.1 and netCDF 3.6.0-p1, track C's port: the main package's) in FreeSurfer's dialect `FsMinc` (FS-742 to FS-745; relay 33) | `mriio_minc.rs`, `minc.rs`, `mriio.rs` |
| `utils/mriio.cpp` 1141-1143, 2596-2760; `utils/mri.cpp` 12658-12679 (`MRIlimits`, through fs.mri); `packages/minc`'s `set_volume_direction_cosine` (its exit) and its output's dimension-name conversion (FS-797) | `MRIwriteType`'s MINC branch, `mincWrite` over `larmorx_io::minc`'s writer (track C's port of MINC 1.5.1's output and netCDF 3.6.0-p1's writer) in `FsMinc` (FS-746 to FS-748, FS-58; relay 34) | `mriio_minc.rs`, `minc.rs`, `mriio.rs` |
| `utils/mriio.cpp` 1001-1047, 12086-12131; `utils/utils.cpp` 996-1008 (`FileNameFromWildcard`, through fs.core) | `MRIread`, `MRIreadEx`, `MRIremoveNaNs` (FS-841, FS-249; relay 36) | `mriio.rs` (`mri_read_volume`, `mri_read_ex`, `mri_remove_nans`), `examples/read_volume.rs` |
| `utils/mriio.cpp` 3450-3458, 3543-3544 | `get_b_info`'s frame tables checked with fs.mri's `frames_calloc_fails` (FS-760; relay 36) | `mriio_bvol.rs` |
| `utils/mriio.cpp` 12134-12143 | `MRIaddCommandLine` (FS-842; relay 36) | `mriio.rs` (`mri_add_command_line`) |
| `utils/mriio.cpp` 11570-11842; `include/mri.h` 937-939 (`XDIM`, `YDIM`, `ZDIM`); `include/macros.h` 94 (`ISIGN`) | `MRIreorderVox2RAS`, `MRIreorder` (FS-843, FS-844, FS-845, FS-58; relay 37) | `reorder.rs` |
| `utils/mriio.cpp` 437-462, 11520-11568 | `mriio_command_line` (no effect: its buffer is read nowhere; `mriio.rs`), `MRIreorder4` (FS-937, FS-938; relay 44, `mri_convert`'s item 3.2-07 taken early) | `mriio.rs`, `reorder.rs` |
| `utils/mriio.cpp` 10445-10560 | `MRIreadGeRoi` (FS-944 to FS-947, FS-249; relay 45, `mri_convert --roi`'s item taken early) | `mriio_ge.rs` |
| `utils/selxavgio.cpp`; `include/selxavgio.h` | `sv_sxadat_by_stem`, `ld_sxadat_from_stem`, `sxa_framepower`, `is_sxa_volume`, `ld_sxadat`, `sv_sxadat` (FS-846 to FS-849; relay 37) | `selxavgio.rs` |
| `utils/label.cpp` 722-736 | `LabelRemoveOverlap` (FS-850; relay 37) | `label.rs` (`label_remove_overlap`) |
| (larmorx's own) | a failed read's `errno` given to the C library's `scanf` (`cscan::Stream::read_error`; relay 37) | `cfile.rs` |
| (larmorx's own) | a label point line of the plain form `LabelWrite` writes read without the general scanner (Clinger's exact path: the same `float`s as glibc's `strtof`; any other line through `sscanf`'s port; relay 65 of track C, for speed) | `label_scan.rs`, `label.rs` (`scan_point`, `scan_point_scanf`) |
| (larmorx's own) | `fgets` taking the buffered bytes a run at a time (the same bytes and refills as `getc` one by one; relay 65 of track C, for speed) | `cfile.rs` (`CFile::fgets`) |

Changes for part 13: FreeSurfer's one `znzwrite*` per number is one write per slice (the header and
the scan parameters one write each): the same bytes, whose counts FreeSurfer does not check (a byte
volume's rows stay one write each, as their count is checked); a compressed file's bytes are
zlib-rs's (`larmorx_io::znz`), the stream they inflate to FreeSurfer's. `MRIwriteType` and `MRIwrite`
take the volume mutably (FreeSurfer's `mghWrite` changes its intent and version). FS-440's check of
the writes and the close is larmorx's own (FreeSurfer has none). The tag readers' start
(`znzTAGreadStart`, `FStagsIO::read_tagid_len`) no longer notes FS-167 for a number cut by the end of
the file, which they do not use; `mghRead`'s skip before the file's start sets `errno` EINVAL (glibc's
`fseek`); `utils::resolve` keeps an empty name empty (`FileExists("")` is false in FreeSurfer: the
folder opened instead); `minc::input_transform_file` gives volume_io the program's folder with `/`
on Windows (volume_io's escape, FS-79's `reproduce`, dropped its backslashes). `niiWrite`'s header is built as
the bytes of `struct nifti_1_header` in x86-64's memory; its data are written one slice per write (each
row's count was checked; a slice's count is); the warp map's format change (`Warpfield::changeFormat`)
is not ported yet (a message, -1).

Changes for relay 24: `nifti1Write`'s two files are C streams (`cfile::CFile`, an 8,192-byte buffer
where glibc's is the file system's block: only the row at which a full disk is found can differ);
FS-451's names are built from the whole name by default, and cut to 1,023 bytes or the program
ended with the C library's overflow message (status 134) under `reproduce`, as measured
(`validation/probes/fs-io/nifti1_long_names.py`); FS-452's check of the closes is larmorx's own.
The niiWrite helpers shared with it: the size checks (`nifti_size_checks`), a row's bytes and
FS-447's clamp (`nifti_row`, `long_rows_as_ints`). `matfile`'s size products saturate (a header's
sizes overflowed 64 bits: a debug build's panic; the refusal, FS-243, as before for the sizes that fit).

Changes for relay 25: the NIfTI header is kept as the 348 bytes of `struct nifti_1_header` in x86-64's
memory and byte-swapped in place field by field (as `swap_nifti_1_header`), its fields read from their
offsets. The arithmetic follows the official build's object code (the unit oracle's `mriio.cpp.o`,
`objdump`): `niftiQformToMri`'s quaternion with GCC's folding of `1.0 - s` and `1.0 / sqrt(s)` into
`float` operations (exact, the same values) and its operand order (which NaN payload a result keeps:
`b * (2a)` as `B * A2`, `2.0*a*c` as `C * A2`, `r13` as `2ac + 2bd`, the centre's sums `y + x + z`,
`z + (x + y)`, `x + y + z`), the scaled loops' `value * slope + intercept` (`slope * value` for
`float` data), the units' products with the field first (the factor first for `c_s` and TR), the
field of view and axis ends as `(extent x size) x 0.5` with the sign flipped first for the start;
`(long)vox_offset` as `cvttss2si`; `float`/`double` conversions as `cvtss2sd`/`cvtsd2ss` written
out (`widen`, `narrow`: NaN payloads kept, quieted). The voxel loops of both readers are one
function (`read_voxels`) with their differences as parameters (the count line, the swaps of
`double`s and complex values); `mri_reshape`'s copy is `mriio_write::reshape` (the writer's ico7
reshape generalised); `nifti1Read`'s cut names (FS-453) are larmorx's own under `reproduce`. The
fixes of FS-454 to FS-460, FS-643 and FS-644 are larmorx's own.

Changes for relay 25, FS-49 at fs.io's readers (findings Part 16): `fio::Slot49` models the eight
bytes of memory the official build's `freadInt` (`utils/fio.cpp` 182) and `freadDouble` (169) read
into for one calling function (from the unit oracle's `fio.cpp.o`, `tags.cpp.o` and `colortab.cpp.o`,
`objdump`, and glibc 2.35's `feof`); `fread_int_in` / `fread_double_in` read through a caller's slot.
`tags::tag_read_start` (`utils/tags.cpp` 51-75) keeps one slot for its two reads; the C-stream colour
table reader (`utils/colortab.cpp` 351-830, both versions inlined into `CTABreadFromBinary` by GCC)
keeps one for the whole read and forgets it at each other call FreeSurfer makes between two numbers.
The default's zeros, the notices' texts and FS-192's split notice are larmorx's own.

Changes for relay 42, FS-167 at mghRead's readers (findings Part 38): `fio::znz_read_float_in` (the slot's
four bytes reversed in place after the read, as `utils/fio.cpp`'s `znzreadFloat` calls `byteswapbuffloat`) and
`fio::znz_read_double_in` (a second slot: `znzreadDouble`'s eight bytes, kept between two doubles, overwritten
by every other reader); `mriio::mgh_read`'s header (`utils/mriio.cpp` 10874-10960), `fstagsio::vol_geom_read`
(`include/mri.h` 561-610), `read_gcamorph_meta`, `read_gcamorph_labels`, `read_mri_frames` (`utils/fstagsio.cpp`
876-960, the port's `FrameSlots`), `read_scan_parameters`, `read_ras_xform`, `read_ras_xform_extra` read through
them, from the unit oracle's `mriio.cpp.o`, `fstagsio.cpp.o`, `fio.cpp.o` and nifti's `znzlib.c.o` (`objdump`).

Changes for relay 26: the ANALYZE files are C streams (`cfile::CFile`); `lstat`'s length from the file
system's metadata of the name itself; the scale factor's type change and product are fs.volume's paths
copied (see the table), the general functions staying in larmorx-freesurfer-volume. niftilib's
`is_nifti_file` is ported only as `analyzeRead` reaches it (a `.hdr` name; its message at niftilib's
debug level 1). FS-646's names are whole by default; FS-648, FS-650, FS-651 end the program with
status 139 under `reproduce`; FS-655's check of the closes is larmorx's own.

Changes for relay 27: the COR and bvolume files are C streams (`cfile::CFile`), the folders made and
tested with the file system's own calls (`errno` from their errors); the arithmetic in SSE's NaN order
(`larmorx_freesurfer_core::sse`, read from the official object code: findings Part 19); corRead's line
buffer is kept between lines so that FS-658's short flip lines read an earlier line's bytes under
`reproduce`. The defaults of FS-657 to FS-672 (0 for memory contents, the refusals of FS-659, FS-660 and
FS-666, `<stem>.bhdr` for FS-664, the root folder for FS-670) and their notices are larmorx's own.

Changes for relay 30: `AF` is kept as its numbers' bytes in x86-64's layout and its strings, pointers
and arrays apart (`afni::Af`); the official build's `__strcpy_chk` of the two strings (findings Part 24)
is its message and status 134 under `reproduce`. `get_afni_*`'s buffers are modelled by glibc's usable
size of `malloc(count * 4)` (values written past the count and within it are read where FreeSurfer
reads past the count). `strtod` and `strtol` are larmorx-core's (`cscan`), `ERANGE` from the same
characters through larmorx-freesurfer-core's `cscan::scan_f64`. The stores of mixed scale factors
(FS-706) are written byte by byte at FreeSurfer's offsets under `reproduce`. The defaults of FS-693 to
FS-717 (the errors of FS-697, FS-699, FS-700, FS-707; the whole strings of FS-702; the float volume of
FS-706; 0 for memory contents) and their notices are larmorx's own.

Changes for relay 31: the SGI library's file descriptor I/O (`open`, `creat`, `read`, `write`, `lseek`,
`close`) is a C stream (`cfile::CFile`) of the same bytes and positions; its header is kept as its
fields, written in x86-64's layout, the descriptor and buffer address as 0 (FS-722). Only the paths
FreeSurfer's readers and writers reach are ported (`putrow`'s uncompressed 1-byte branch; run-length
and 2-byte writing are unreachable). The SGI run-length tables are read as SGI's 32-bit entries by
default (FS-721, FS-729), FreeSurfer's 8-byte reads under `reproduce` for files in the machine's order;
the expansion is bounded to the library's buffers in both modes (FS-726). `ImageToMRI` and `MRItoImage`
stay in larmorx-freesurfer-volume (`image::register_io` fills `upper`); `mri_read` and `MRIwriteType`
call them through `upper`. The defaults of FS-718 to FS-733 (the errors of FS-718, FS-730, FS-731,
FS-732, FS-733; 0 for memory contents; the name in FS-725's message) and their notices are larmorx's
own.

Changes for relay 32: NrrdIO is track C's port (`larmorx_io::nrrd`, Apache-2.0 AND Zlib), called with
the program's notices; its `errno` (`load_with_errno`, added to that module for this caller) is copied
into the port's. The samples are copied as bytes (no conversion of a float through a register); the
64-bit samples' 32-bit stores (FS-741) are written at FreeSurfer's offsets under `reproduce`. The
default's geometry (FS-736 to FS-738) follows ITK 5.4.5's NRRD reader (`itkNrrdImageIO.cxx`, Apache-2.0:
its LPS conversion and its defaults, its LAS slip corrected; findings Part 26), the sizes and cosines in
`double` then stored as `float`, the centre by `MRIp0ToCRAS` (fs.mri). The defaults of FS-734 to FS-741
(the wider types, the refusals of FS-735, FS-739 and a zero-length direction, the stated geometry, the
whole counts, the 64-bit stores) and their notices are larmorx's own.

Changes for relay 33: MINC 1 volumes are read by track C's port (`larmorx_io::minc`, Apache-2.0 AND
LicenseRef-MNI AND NetCDF) in FreeSurfer's dialect (`minc.rs`'s `FsMinc`: track C's probe's measured
`FreeSurferDialect`, its source lines read from `packages/minc`, its `.xfm` dialect `FsVolumeIo`), with the
program's notices. mincRead counts the file's dimensions first (volume_io's own count, which it then does
not repeat), so a file of five or more can be refused before its names are read (FS-745). The voxel stores
follow the official object code's conversions (`cvttsd2si` to 32 bits for bytes and shorts, to 64 bits
stored as 32 for `MRI_LONG`, `cvtsd2ss`); the messages name the file as the program does (the folder the
port opened it in is taken out). The defaults of FS-742 to FS-745 (the wider types, the 64-bit stores, the
refusal) and their notices are larmorx's own. `ctrpoints.rs`: `MRIwriteControlPoints` sets `errno` 0 at
its user lookup and writes `unknown user` when there is no name.

Changes for relay 34: MINC 1 volumes are written by track C's port of MINC 1.5.1's volume output in
FreeSurfer's dialect (`FsMinc` gains the copy's exit after a zero-length direction cosine and its refusal of a
fourth dimension, FS-797, from track C's probe's measured `FreeSurferDialect`). The voxel values are read from the
contiguous buffer as FreeSurfer reads them through its row pointers (`long32` at byte `4 x` for `MRI_LONG`), floats
widened as `cvtss2sd` widens them; the messages name the file as the program does. The defaults of FS-746 to
FS-748 (each long's value clamped, the exact range of 32-bit integers, the range of a float volume whose first voxel
is NaN), the FS-58 refusal and their notices are larmorx's own.

## FreeSurfer files and functions translated (relay 39 of track A: the warp format change, the morph writer's hook)

| FreeSurfer file (lines) | Functions | Here |
|---|---|---|
| `utils/warpfield.cpp` 55-74, 659-951; `utils/mriio.cpp` 9655-9661 | `Warpfield::Warpfield(MRI *)` (its matrices with shears), `Warpfield::changeFormat` and `__changeFormatFrom_abs_crs`, `__changeFormatFrom_disp_crs`, `__changeFormatFrom_abs_ras`, `__changeFormatFrom_disp_ras`, as `niiWrite` calls them (the volume changed in place); FS-929 (relay 42: `include/mri.h` 183-220's `VOL_GEOM` leaves `valid`, `width`, `height`, `depth` unset, so a warp volume read without tags 10 and 15 writes memory contents into them and converts through them; `mriio.cpp` 12424-12430, 8656-8665) | `warpfield.rs`, `mriio_write.rs` |
| `utils/mriio.cpp` 1179-1190 | `MRIwriteType`'s `MGH_MORPH` branch: through `upper.rs`'s `write_morph` (fs.gca's `gcam_write.rs`; the message of a program that does not link it) | `mriio.rs`, `upper.rs` |


## FreeSurfer files and functions translated (relay 40 of track A: TIFF images)

| FreeSurfer file (lines) | Functions | Here |
|---|---|---|
| `utils/imageio.cpp` 59-81, 147-169, 459-470, 762-1325, 1397-1494; `utils/mriio.cpp` 785-794 | `TiffDirectoryInfo`, `FS_TIFF_DEBUG`, `ImageFWrite`'s and `ImageRead`'s TIFF branches, `TiffReadImage`, `TiffReadImageDirectory`, `TiffReadStrippedImage`, `TiffReadDirectoryInfo`, `TiffReadTiledImage`, `TiffWriteImage` over track C's `larmorx_io::tiff` (libtiff 3.6.1), `mri_read`'s image branch with its frames (FS-863 to FS-874) | `imageio_tiff.rs`, `imageio.rs`, `mriio.rs` |
| `src/dicomread/` | `utils/DICOMRead.cpp` 89-610 (`sdcmLoadVolume`), 1110 (`sdcmAutoAlignMatrix`), 1164 (`GetElementFromFile`), 1524, 1712 (`SiemensAsciiTagEx`, `SiemensAsciiTag`), 1821-2320 (`dcmGetVolRes`, `dcmGetSeriesNo`, `dcmGetNRows`, `dcmGetNCols`, `dcmImageDirCos`, `dcmImagePosition`, `sdcmSliceDirCos`, `sdcmIsMosaic`), 2321-2712 (`GetSDCMFileInfo`, `DumpSDCMFileInfo`), 2890 (`sdcmExtractNumarisVer`), 3068-3540 (the series' files, their order, `sdfiAssignRunNo2`), 3915-4150 (`sdfiFixImagePosition`, `sdfiVolCenter`, `sdfiSameSlicePos`, `sdfiIsSliceOrderReversed`), 4359-4525 (`GetString`, `GetUSFromString`, `GetDoubleFromString`), 7007, 7286-7680 (`dcmGetDWIParams` and its Siemens parts); `include/DICOMRead.h`'s settings in fs.core's `DicomReader` | 3.7-14, first half (track F relay 5): FS-2015 to FS-2019, FS-2130 to FS-2134 |
| `src/dicomread/{generic,dwi}.rs` | `utils/DICOMRead.cpp` 4155 (`PrintDICOMInfo`), 4529-5100 (`GetMultiDoubleFromString`, `GetDICOMInfo`), 5215 (`ReadDICOMImage2`), 5335 (`SortFiles`), 5559 (`ScanDir`), 5655-6050 (`DICOMRead2`), 6184-6400 (`CompareDCMFileInfo`, `DCMCountFrames`, `DCMSliceDir`), 6458-6720 (`RASFromOrientation`), 6723 (`DICOMInfo2MRI`), 6790-6996 (`DICOMRead`), 7078 (`dcmGetDWIParamsPhilips`), 7168 (`dcmGetDWIParamsGE`) | 3.7-14 and 3.7-15 (track F relay 5): FS-2139 to FS-2144 |
| `src/dicomread/niix.rs` | `utils/DICOMRead.cpp` 2715-2836 (`DumpSiemensAscii`, `DumpSiemensAsciiAlt`), 6056-6172 (`DICOMRead3`); `packages/dcm2niix/dcm2niix_fswrapper.cpp` (`setOpts`, `__setDcm2niixOpts`, `isDICOM`, `dcm2NiiOneSeries`, `dcm2NiiSingleFile`, `mfrCode2Str`, `seriesInfoDump`); FreeSurfer's own lines of `packages/dcm2niix/nii_dicom_batch.cpp` (8523-8538: the scale factors) (3.7-17, track A relay 85; FS-2106 to FS-2115, FS-2117, FS-2122, FS-2123); dcm2niix itself is `larmorx-dcm2niix`, the main package's, from its own release |
| `src/mriio_series.rs` | `utils/mriio.cpp` 708-765 (`mri_read`'s DICOM branches), 8979-9515 (`niiReadFromMriFsStruct`) (3.7-17, track A relay 85; FS-2105, FS-2116, FS-2118 to FS-2121, FS-2124) |

## Relay 61 of track A (threads; R25.6)

- `utils/mriio.cpp` 12086-12130 `MRIremoveNaNs` (`mriio.rs`): its loop on `Globals::threads` threads (FreeSurfer's
  OpenMP loop over the columns): the voxels in memory order, the planes shared out in runs, the count, the first
  voxel in the order x, y, z, frame and the columns merged: FreeSurfer's one-thread answer for any count.
- `utils/fio.cpp` 194-205 `freadLong` as `fio::fread_long_in` (the caller's memory model, `Slot49`; `TAGreadStart`,
  `utils/tags.cpp` 51-75, passes the tag's), and `FStagsIO::read_mri_frames`' doubles after a long holding its bytes
  reversed (`fstagsio.rs`'s `FrameSlots`): the spec writer's R25.6 (`docs/findings/freesurfer-io.md` Part 43).
