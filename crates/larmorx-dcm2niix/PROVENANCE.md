# Provenance: larmorx-dcm2niix

A port of **dcm2niix v1.0.20241211** (Chris Rorden and others; github.com/rordenlab/dcm2niix), from the project's own release: the tag's archive, SHA-256 `3c7643ac6a1cd9517209eb06f430ad5e2b39583e6a35364f015e5ec3380f9ee2`, kept read-only in the workspace (`tags/dcm2niix-v1.0.20241211`). The crate is `Apache-2.0 AND BSD-3-Clause AND MIT`; dcm2niix's, NanoJPEG's, cJSON's and CharLS's notices are in `NOTICE`.

FreeSurfer 8.2.0 builds its own copy of the same version. That copy was compared with the release, not ported from: every line FreeSurfer changed or added carries FreeSurfer's licence and belongs in `crates-freesurfer/` (the list below).

## Each file's terms (read before its first line was ported, 2026-12-23)

`license.txt` of the release covers the program ("Copyright (c) 2014-2021 Chris Rorden", three clauses) and names the files with terms of their own. A file marked "covers it" has no notice of its own.

| File (`console/`) | Lines | Author and terms | Here |
|---|---:|---|---|
| `nii_dicom.cpp`, `nii_dicom.h` | 8,851 | dcm2niix's BSD-3-Clause (`license.txt` covers them); parts by Robert I. Reid (the diffusion bookkeeping, 2017) under the same terms | the header reader, one file's voxels and Philips' PAR files |
| ... its CRC-32 (line 1,022) | 16 | Karl Malbrain's compact CRC-32, public domain (as in miniz) | `src/crc.rs` |
| ... its byte swaps (lines 1,119 to 1,204) | 80 | dcm2niix's; the link is to a Stack Overflow question | not taken: Rust's own `from_be_bytes` |
| `nii_dicom_batch.cpp`, `.h` | 10,693 | dcm2niix's BSD-3-Clause (`license.txt` covers them) | `src/series/`: whole |
| ... `memmem` (lines 494 to 545) | 52 | Pascal Gloor, 2005, BSD-3-Clause, only compiled on Windows and Solaris | not taken: `windows().position()` |
| ... `TFloatSort` (line 3,207), the program's own path (10,314), ISO 8859-1 to UTF-8 (1,185) | 30 | short pieces that link to Stack Overflow answers (CC BY-SA) | not taken: the order of slices is a comparison of three values; the others written anew from what they do |
| ... the MGH writer (line 4,466) | 103 | dcm2niix's own, from the format's public description ("FreeSurfer does not use a permissive license, so we must reverse engineer") | `src/series/files/mgh.rs`; what it corrects comes from the same public description |
| ... the gradient vectors (line 382), gantry tilt (6,016) | 280 | dcm2niix's own; they name where the method was seen: M. Robson's `Dicom2Nifti111.m` (Oxford), two MATLAB File Exchange entries | `src/series/gradients.rs`, `src/series/reshape.rs`: from dcm2niix's code only; the corrected geometry from DICOM's own definitions |
| `main_console.cpp` | 652 | dcm2niix's BSD-3-Clause (its header) | `src/cli/` |
| `main_console_batch.cpp` | 130 | dcm2niix's, "yaml batch support by Benjamin Irving, 2016 - maintains copyright": no further terms | not planned |
| `nii_ortho.cpp`, `nii_foreign.cpp`, `jpg_0XC3.cpp` and their headers, `print.h` | 1,541 | dcm2niix's BSD-3-Clause (`license.txt` covers them; `nii_foreign.cpp` says "BSD license") | `jpg_0XC3.cpp`: `src/voxels/lossless.rs`; `nii_ortho.cpp`: `src/series/ortho.rs`; `nii_foreign.cpp`: `src/ecat.rs`, `src/series/foreign.rs`; `print.h`'s streams are `src/message.rs` |
| `nifti1_io_core.cpp`, `.h`, `nifti1.h` | 2,549 | public domain (NIfTI's own notice, R. W. Cox; Rorden's additions "maintain the same license"); the eigenvectors: a port of JAMA (public domain) by Connelly Barnes | the header's fields: `src/nifti.rs`; the matrices: `src/matrix.rs`; the byte order: `src/series/files/mod.rs`; the eigenvectors: nothing that is reached asks for them |
| `ujpeg.cpp`, `.h` | 1,066 | Martin J. Fiedler's NanoJPEG 1.3.5, MIT (its header) | `src/voxels/lossy.rs`, with its notice |
| `miniz.c` | 4,925 | Rich Geldreich, public domain (the Unlicense) | the inflater and the deflater are in larmorx-core (`miniz.rs`, `miniz/deflate.rs`) |
| `cJSON.cpp`, `.h` | 2,954 | Dave Gamble and others, MIT (its header) | only the numbers' and texts' output it decides: `src/series/files/jnifti.rs`, with its notice |
| `base64.cpp`, `.h` | 185 | Jouni Malinen, "the terms of the BSD license. See README" (hostap's: three clauses) | not taken: base 64 (RFC 4648) is a table of 64 letters, written anew |
| `tinydir.h` | 403 | Cong Xu, BSD-2-Clause (its header) | not taken: Rust's own folders (the order in which `-r` takes the files, folders first, then by name, is told in its header's one comparison) |
| `dcm2niix_fswrapper.cpp`, `.h` | 510 | in the release under its BSD-3-Clause; FreeSurfer's copy has changed it | not ported here: `crates-freesurfer/`, part 4 |
| `charls/` | 4,702 | CharLS, Copyright (c) 2007-2010, Jan de Vaan, BSD-3-Clause (its `License.txt`) | the decoder: `crates/larmorx-io/src/jpeg_ls.rs`, with its notice |
| OpenJPEG (not in the release: its build fetches it) | | BSD-2-Clause | larmorx-io's JPEG 2000 decoder (`crates/larmorx-io/PROVENANCE.md`); how the program uses it (lines 66 to 274): `src/voxels/source.rs` |

No file's terms are unclear for what is ported or planned.

## What FreeSurfer 8.2.0 changed in its copy

Everything else is the same, byte for byte apart from blanks. These lines are FreeSurfer's (`crates-freesurfer/`, part 4):

- `nii_dicom_batch.cpp`: a list of scale factors read from the image comments ("Scale Factor:"), one per slice; no `.bval` is written when every volume has the same b-value, an empty gradient table is given instead; a single file's series is told by its series number when series UIDs are ignored; the list of a series' files is written once, as comma-separated values, and closed.
- `nii_dicom_batch.h`: two declarations.
- `dcm2niix_fswrapper.*`: a single file, information without images, the lists' clearing, the options of `-m 2`, comma-separated output.
- `dcm2fsmain.cpp` (new) and `CMakeLists.txt` (the library's build; no program is installed).

The conditional parts for FreeSurfer (`USING_DCM2NIIXFSWRAPPER`) that the release itself holds are the release's; the reader has them as `Prefs::freesurfer`.

## What is ported

| From (`nii_dicom.cpp`, lines) | To |
|---|---|
| `TDICOMdata`, `TCSAdata`, `TDTI4D` (`nii_dicom.h`), `clear_dicom_data` (725 to 974) | `src/header.rs` |
| the values of the codes (`nii_dicom.h`) | `src/code.rs` |
| `dcmStr`, `dcmStrDigits*` (976 to 1,117) | `src/text.rs` |
| `dcmFloat`, `dcmInt`, `dcmMulti*`, `dcmStr*` (1,164 to 1,607) | `src/read/value.rs` |
| `csa*`, `checkSliceTimes`, `readCSAImageHeader` (1,290 to 1,543) | `src/csa.rs` |
| `isSQ`, `isDICOMfile` (3,865 to 3,907) | `src/read/mod.rs` |
| `TVolumeDiffusion` (3,911 to 4,175) | `src/diffusion.rs` |
| `readDICOMx` (4,249 to 8,502): the elements' numbers | `src/tags.rs` |
| ... the walk (4,865 to 5,334, 7,626 to 7,765) | `src/read/mod.rs`, `src/read/window.rs`, `src/read/remap.rs` |
| ... each element (5,335 to 7,625) | `src/read/public.rs`, `siemens.rs`, `ge.rs`, `philips.rs`, `uih.rs` |
| ... the frames (4,930 to 5,102, 7,990 to 8,226) | `src/read/frames.rs` |
| ... the rest (7,766 to 8,501) | `src/read/finish.rs` |
| `remove_specialchars` (8,529) | `src/read/public.rs` |
| `headerDcm2Nii` (1,612), `headerDcm2Nii2`, `headerDcm2NiiSForm`, `set_nii_header_x`, `setQSForm`, `noNaN`, `verify_slice_dir` (304 to 716) | `src/orient.rs` |
| `nii_loadImgXL` (3,790), `nii_iVaries`, `nii_reorderSlicesX`, `nii_demosaic` (2,765 to 3,160) | `src/voxels/mod.rs` |
| `nii_loadImgCore`, `nii_loadImgJPEGC3`, `decode_JPEG_SOF_0XC3_stack`, `nii_loadImgJPEG50`, `nii_loadImgRLE`, `nii_loadImgPMSCT_RLE1` (2,961, 3,331 to 3,725) | `src/voxels/source.rs`, `src/voxels/run_lengths.rs` |
| `conv1bit16bit`, `conv12bit16bit`, `nii_byteswap`, `nii_rgb2planar`, `nii_planar2rgb`, `nii_flipY`, `nii_flipImgY`, `nii_flipZ` (2,823 to 3,175) | `src/voxels/arrange.rs` |
| `decode_JPEG_SOF_0XC3` (`jpg_0XC3.cpp`) | `src/voxels/lossless.rs` |
| NanoJPEG (`ujpeg.cpp`, from line 246 on) | `src/voxels/lossy.rs` |
| `nifti_dicom2mat`, `nifti_mat44_to_quatern`, `nifti_mat33_polar` and what they call (`nifti1_io_core.cpp`, 159 to 573) | `src/matrix.rs` |
| `nii_readParRec`, `cleanStr`, `changeExt` (1,735 to 2,763) | `src/par/` (`text.rs` the lines, `table.rs` the slices' order, `place.rs` where the image lies) |
| `imagetoimg`, `nii_loadImgCoreOpenJPEG`, `nii_loadImgJPEGLS` (66 to 274, 3,741) | `src/voxels/source.rs` |
| `JpegStreamReader`, `JlsCodec`, `DecoderStrategy`, `JlsContext`, `CContextRunMode`, the traits and HP's colour transforms (`charls/`) | `crates/larmorx-io/src/jpeg_ls.rs` |
| `nifti_quatern_to_mat44`, `nifti_vect33_norm`, `dotProduct` (`nifti1_io_core.cpp`, 193, 575) | `src/matrix.rs` |

| From (`nii_dicom_batch.cpp`, lines) | To |
|---|---|
| `nii_loadDir`, `nii_loadDirCore`, `nii_loadDirOneDirAtATime`, `singleDICOM`, `searchDirForDICOM`, `getFileNameX` (9,354 to 9,439, 9,739 to 10,240) | `src/series/folder.rs` |
| `convert_parRec` (9,482), `convert_foreign` (`nii_foreign.cpp`, 437) and their callers | `src/series/foreign.rs` |
| `readEcat7` (`nii_foreign.cpp`, 62) | `src/ecat.rs` |
| `isSameSet`, `TWarnings`, `compareTCRCsort` and the loops around them (9,112 to 9,341, 9,990 to 10,062) | `src/series/group.rs` |
| `fillTDCMsort`, `compareTDCMsort`, `removeDuplicates*`, `ensureSequentialSlicePositions`, `swapDim3Dim4`, `intensityScaleVaries` (3,232 to 3,415, 9,054 to 9,110, 9,441 to 9,480) | `src/series/order.rs` |
| `isSamePosition`, `intersliceDistance*`, `computeGantryTiltPrecise` (450 to 470, 3,059 to 3,205) | `src/series/place.rs` |
| `saveDcm2Nii`, `saveDcm2NiiCore`, `siemensCtKludge`, `loadOverlay`, `removeADC` (2,526, 5,978, 7,992 to 9,052) | `src/series/image.rs`, `arrange.rs`, `finish.rs` |
| `nii_saveNII`, `nii_saveNII3D` (5,630 to 5,806) | `src/series/finish.rs`, `src/series/output.rs`, `src/series/files/mod.rs` |
| `swapEndian`, `writeNiiGz` (2,476, 4,222), `nii_saveMGH`, `writeMghGz` (4,370 to 4,568), `nii_saveNRRD` (4,570 to 4,836), `nii_savebnii`, `nii_savejnii`, `zmat_run` (4,838 to 5,560), `nii_saveForeign` | `src/series/files/` |
| `removeSclSlopeInter`, `nii_uint16toFloat32` (5,574, 5,843) | `src/series/reshape.rs` |
| `searchDirRenameDICOM`, `copyFile` (9,508 to 9,543, 9,627 to 9,692) | `src/series/rename.rs` |
| `reportProgress` and the stages' times (9,727, 9,828 to 10,090) | `src/series/progress.rs` |
| `nii_createDummyFilename` (4,153) | `src/series/name.rs` |
| `readIniFile`, `saveIniFile` (10,528 to 10,562), `setDefaultOpts` (10,403) | `src/cli/settings.rs`, `src/cli/mod.rs` |
| `main`, `showHelp`, `showXML`, `invalidParam` (`main_console.cpp`) | `src/cli/` |
| `dicomTimeToSec`, `acquisitionTimeDifference`, `checkDateTimeOrder`, `checkSliceTiming`, `sliceTiming*`, `sliceTimeGE`, `readSoftwareVersionsGE` (6,535 to 6,935, 7,598 to 7,990) | `src/series/times.rs` |
| `readKey*`, `siemensCsaAscii` (what a series asks of it), `phoenixOffsetCSASeriesHeader`, `geProtocolBlock` (547 to 990, 995 to 1,121) | `src/series/protocol.rs` |
| `setBids*`, `reportProtocolBlockGE` (6,937 to 7,596) | `src/series/guess.rs` |
| `nii_saveDTI`, `geCorrectBvecs`, `siemensPhilipsCorrectBvecs` (272 to 448, 2,588 to 3,057) | `src/series/gradients.rs` |
| `reorderVolumes`, `nii_mask12bit`, `nii_scale16bit*`, `nii_check16bitUnsigned`, `nii_saveNII3Dtilt*`, `adjustOriginForNegativeTilt`, `nii_saveNII3Deq`, `PhilipsPrecise`, `nii_saveCrop` (2,559, 5,808 to 5,976, 5,998 to 6,533) | `src/series/reshape.rs` |
| `nii_setOrtho` and what it calls (`nii_ortho.cpp`) | `src/series/ortho.rs` |
| `nii_createFilename`, `niiExists`, `niiDelete`, `cleanISO8859` (3,440 to 3,557, 3,663 to 4,151) | `src/series/name.rs`, `letters.rs` |

Not ported: `pigz_File`, `findpathof` and `readFindPigz` (the pigz they find is forgotten before it is used), `checkUpToDate` (it asks the internet), the settings in Windows' registry (a file there too); `xform_mat`, `maxCol`, `sign` and `set_nii_header` (compiled out in the original), the JasPer and TurboJPEG readers; sorting volumes by b-value (`isSortDTIbyBVal`: no argument reaches it), the parts for R (`USING_R`).

Deviations, all deliberate: nothing is global; a file's messages are kept in order instead of printed; the limits are those of the Linux build on every platform (65,535 frames; the original has 131,070 on macOS and Windows); at most 1 MiB is read ahead instead of 1,000,000 bytes for every file; numbers are read as glibc reads them; the lossless JPEG decoder looks codes up twelve bits at a time and decodes a scan without the original's rewriting of its bytes; a file's frames go straight to their places instead of through copies of the image; FreeSurfer's build of the matrix functions (its nifticlib, compiled as C, sums the norms as doubles) is the option `Prefs::freesurfer` of the same functions. The colours' conversion where the original has none (DCM-28) is written from DICOM's definition (PS3.3 C.7.6.3.1.2), the choice of DCM-40 from the JFIF and Adobe marks' public descriptions. dcm2niix's defects are DCM-01 to DCM-99 (`larmorx_core::defects`), corrected by default and reproduced on request.
