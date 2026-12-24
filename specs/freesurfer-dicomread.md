# FreeSurfer 8.2.0's own DICOM loaders: behaviour spec

Status: complete (queue items 3.7-14 and 3.7-15): the Siemens series (sections 1 to 5), any maker's (6), the oldest loader (7). Written by the replica's author (track F, relay 5) as the spec writer, for the clean room, which works from this file, `specs/freesurfer-io.md`
(§32: the format probe; the volume formats), `larmorx_io::dicom` (an element's value) and black-box runs of the official programs only.

**When they run.** FreeSurfer's programs read DICOM files with dcm2niix by default. These loaders are what `mri_convert --no-dcm2niix` uses (a Siemens file: sections 1 to 5; another one, or any with `-it dicom`: section 6; with `-dicomread0`: section 7), and what any program uses for a DICOM file read as an old
Siemens file (`-it siemens`, after its own three lines, `specs/freesurfer-io.md`). "Prints" is standard output, "reports" standard error. An element is written (group,element).

## 1. The files of the series

Prints `Starting sdcmLoadVolume()`. With `mri_convert --sdcmlist <file>`: the names in the file, separated by white space, each one's last component in the folder of the file given; the file itself added when it is not among them (reports `INFO: adding dcmfile to list.`); reports `INFO: found <n> files in list file`; a list that does not
open or is empty: `ERROR: could not open <list> for reading`, `ERROR: no files found in <list>`. Else prints `Getting Series No `, `Scanning Directory `, reports `INFO: Found <n> files in <folder>` (`.` and `..` counted), `INFO: Scanning for Series Number <s>`: the files of the folder, by name, that are Siemens' and have the series number
(0020,0011); reports `INFO: found <n> files in series`. A file that is not Siemens' given: `ERROR (ScanSiemensSeries): <file> is not a Siemens DICOM file` (`ReadSiemensSeries` with a list). Without any: `ERROR: could not find any files (SeriesList==NULL)`, no volume.

## 2. What a file says

Prints `INFO: loading series header info.` Texts (`unknown` when the element is missing): (0002,0010), (0010,0010), (0008,0020), (0008,0030), (0008,0031), (0008,0032), (0008,1090), (0018,1020), (0018,0024), (0018,1030) (`PROTOCOL_UNKOWN` when empty), (0018,1312) without its blanks. Numbers: the series (0020,0011) and the image (0020,0013)
(missing: `WARNING: No Series Number (20,11) found in <file>`, `Image` and `13`; the file then sorts first); the echo's (0018,0086); the flip angle (0018,1314) in radians, 0 when missing; the echo time (0018,0081), field strength (0018,0087), repetition time (0018,0080) (FS-2132); the inversion time (0018,0082), -1 when missing; the largest value (0028,0107), 0;
the rescaling (0028,1052) 0 and (0028,1053) 1; a text (0020,4000) that starts with `Scale Factor`: its third word divides the image (unless `FS_NO_SLICE_SCALE_FACTOR` is set).

**The protocol** is the text between `### ASCCONV BEGIN` and `### ASCCONV END ###` anywhere in the file, lines `<name> = <value>`. Two readings: the *strings* (runs of at least four printable characters or tabs, cut at 1,023; every such block; the last line of a name counts) and the *lines* (from the first `BEGIN`; the first line of a name counts). `USE_SIEMENSASCIITAG` set: the second for both.
FS-2018. From the strings: `lRepetitions` (else, with `sDiffusion.lDiffDirections` d and `sWiPMemBlock.alFree[8]` b among the lines, d + b - 1: FS-2131; else 0), `sSliceArray.lSize`, `sSliceArray.asSlice[0].dPhaseFOV`, `.dReadoutFOV`, `.sNormal.dSag`, `.dCor`, `.dTra`.

**Geometry**, floats: the first voxel (0020,0032) and the directions of the columns and rows (0020,0037), each `x\y\z` with exactly that many numbers (else left 0), turned from LPS to RAS (the first two negated), the directions divided by their length; the slices' direction from the protocol's normal the same way, or, without one and not a mosaic, minus the cross product of the two. Voxel sizes: (0028,0030)
(the first number the columns'), then the first of (0018,0088), (0018,0050) that is there and not 0 (`--slice-res-thickness`-like options turn the order; `--auto-slice-res`: (0018,0050) first when (0018,0023) is `3D`, printing `Automatically determining SliceResElTag`, `SliceResElTag order is <hex> then <hex>`).

**A mosaic**: with (0019,100a), the number n of images: the tiles are `ceil(sqrt(n))` on a side; else the image is one when its rows or columns are not the field of view over the pixel size (the phase's field of view along the rows when (0018,1312) starts with `COL`), rounded to the nearest, halves to even. The size of a tile; the slices n or `sSliceArray.lSize`; `NROWS_OVERRIDE`, `NCOLS_OVERRIDE`, `NSLICES_OVERRIDE`
replace them (`Overriding number of rows with <n>`, `columns`, `slices`), `SDCM_ISMOSAIC_OVERRIDE` the answer (`Env Override: IsMosaic = <n>`, printed at each of the two questions).

**Diffusion** (unless `FS_LOAD_DWI` is `0`): the b-value (0019,100c); above 0 the direction, three doubles (0019,100e), its first two negated; a b-value without a direction: `ERROR: GetSDCMFileInfo(): dcmGetDWIParams() 7`, `DICOM File: <file>`, a line with FreeSurfer's own source file, and the series does not read (FS-2015). Without (0019,100c), and `FS_ALLOW_DWI_SIEMENS_ALT` set and not `0`: in (0029,1010)
the first number after the word `B_value` and the three after `DiffusionGradientDirection`, when the b-value is not 0 and the direction has length 1 within 0.001. A direction that is not of length 1 (0.001) is shown (`%f` five times: b, x, y, z, length) with `WARNING: These don't look like reasonable DWI params.` `FS_dcmGetDWIParamsSiemens_VoxelSpace` set: prints
`dcmGetDWIParamsSiemens() attempting to convert to VoxelSpace`, `RAW: %f %f %f : %f %f %f` (the directions as they are), `CON: ...` (in RAS), and the direction is taken into the image's axes (their third the cross product).

## 3. Order, frames, slices

Prints `INFO: sorting.` Order: the series number; between two files that are not both mosaics the first voxel's place along the slices' direction (one before the other when the cosine is above 0.5); the image number; the echo number; a merge sort that keeps equals in place (each comparison of two equals prints `WARNING: files are not found to be different and cannot be sorted`, `File1: <a>`, `File2: <b>`).
Reports `RunNo = <series - 1>`. A mosaic: one frame a file; when they are not `lRepetitions` + 1: reports `WARNING: Run 1 appears to be truncated`, `  Files Found: <n>, Files Expected (lRep+1): <m>` and the report of section 5. Else the files at one place (each coordinate within `FS_SAME_SLICE_THRESH`, 1e-6, announced once: `sdfiSameSlicePos() eps = %f`) are a slice's frames; every slice must have the first one's number,
else `WARNING: Run <r> appears to be truncated`, `  Slice = <s>, nthframe = <n>, nframes = <f>, 0`, and the slices before it count.

`mri_convert -nth <k>`: the k-th file of the order gives the header, and only frame k is read (FS-2016, FS-2017); past the frames: `ERROR: only has <n> frames (0 - <n-1>) but called for <k>`, no volume.

Without a protocol in the last file read: prints an empty line, `WARNING: file <first> does not contain a Siemens ASCII header`, `has this file been anonymized?`; a mosaic: `ERROR: cannot unpack mosiacs without ASCII header`, status 1; else `Proceeding as best as I can ... `, two empty lines, and the slices' direction is the unit vector from the first file's place to the last one's (FS-2133).

## 4. The volume

The first voxel of a mosaic: the first slice's centre in the protocol's lines (`sSliceArray.asSlice[0].sPosition.dSag`, `.dCor`, `.dTra`, 0 when missing; turned to RAS) minus half the tile along each axis; with `FS_MOSAIC_FIX_NOASCII` (prints `INFO: fixing mosaic center without using ASCII header`) the place in the file plus half the image less the tile. The centre: the first voxel plus half the volume's size along each axis.
Prints `INFO: (%3d %3d %3d), nframes = <n>, ismosaic=<m>`, `sdfi->UseSliceScaleFactor <0|1>`; `INFO: rescale not needed`, or (`FS_RESCALE_DICOM` `0`) four lines that say the factors are not applied and an empty one, or `INFO: applying rescale intercept and slope based on (0028,1052) (0028,1053).` and its second line; `datatype = <t>, short=4, float=3`: shorts, floats with a scale factor, a rescaling or a largest value from 32,768.
A value: the unsigned 16-bit number, over the scale factor, times the slope plus the intercept (in double).

The header: echo, inversion and repetition times, flip angle, field strength, the phase's direction in capitals. A mosaic: the scanner's version, the last word of (0018,1020) (six characters, `V` second, `A` or `B` third; else a message of two lines): `Numaris Version: <text> Maj = <a>, Min=<b>, MinMin = <c> ` (its first, fourth and fifth characters); below 4 with b 1 and c at most 6 the repetition time is multiplied by the slices
(`Computing TR with number of slices`); then `Repetition Time = %g, TR = %g ms`. Prints `PE Dir <text> <capitals>`. The protocol's `sAutoAlign.dAAMatrix[0]` to `[15]` (when `[15]` is there; missing ones 0): prints `AutoAlign matrix detected `, `AutoAlign Matrix --------------------- `, the matrix with 5 decimals, an empty line; kept in the volume.

With voxels only: the report of the first file (section 5); more files than slices times frames: reports three lines (`ERROR: nlist (<n>) > nslices (<s>) x frames (<f>)`, `ERROR: dump file list into fileinfo.txt.`, `ERROR: check for consistency`), writes every file's report into `fileinfo.txt`, `ERROR: set nlist = nslices*nframes.`, the files past them left out; `UseSliceScaleFactor <0|1> (slice 0: %g)`; `IsDWI = <0|1>` (a b-value above 0).
Compressed pixels: FS-2134. Pixels of another size: FS-2130; too few: FS-2019. A mosaic whose protocol's lines hold `sSliceArray.ucImageNumbSag`, `Cor` or `Tra` along the slices' main direction has its slices turned: prints `sagrev = <0|1>, correv =<0|1>, trarev = <0|1>`, `Vs = %g %g %g`, `INFO: detected a Siemens slice order reversal in mosaic, so` and its second line; else `INFO: no Siemens slice order
reversal detected (good!). `. Diffusion: the b-values and directions, in the scanner's axes (the voxels' with the variable above), taken to `FS_DESIRED_BVEC_SPACE` (2, the voxels', by default).

## 5. The report of a file

`FileName \t\t<name>`, `Identification`, then lines of a tab, a name in 18 columns and its value, in groups headed `Date and time`, `Acquisition parameters`, `Image information`: NumarisVer, ScannerModel, PatientName; StudyDate, StudyTime, SeriesTime, AcqTime; PulseSeq, Protocol, PhEncDir, EchoNo, FlipAngle (degrees), EchoTime, InversionTime, RepetitionTime, PhEncFOV, ReadoutFOV (`%g`); RunNo, SeriesNo, ImageNo,
NImageRows, NImageCols, NFrames, SliceArraylSize, IsMosaic, ImgPos, VolRes (three `%8.4f` and a blank), VolDim (`%3d      %3d      %3d `), Vc, Vr, Vs, VolCenter, TransferSyntaxUID. **(observed)**

## 6. Any maker's series

Prints `Starting DICOMRead2()`; a file that does not exist: `ERROR: file <file> does not exist.`, status 1; `dcmfile = <file>`, `dcmdir = <folder>`; a file that is no DICOM: the format probe's messages with `FS_DICOM_DEBUG` set, `ERROR: <file> is not a dicom file or some other problem`, status 1. The given file is read ("What a file says" below), then `Ref Series No = <s>`; bits (0028,0100) not 8 or 16:
`ERROR: bits = <b> not supported.` and `Send email to freesurfer@nmr.mgh.harvard.edu`, no volume. `Found <n> files, checking for dicoms`: the folder's names in byte order (`.` and `..` counted). Every DICOM file is read twice, its messages printed at each: once before `Found <n> dicom files in series.` (those of the given file's series number), once after.

**What a file says**, each with its message when it is missing: the transfer syntax (0002,0010) (`1.2.840.10008.1.2.5...`: `ERROR: RLL-encoded image data not supported!`, `       (Transfer Syntax UID: <uid>)`, status 1); maker (0008,0070), patient (0010,0010), study date (0008,0020) and time (0008,0030), series time (0008,0031), the acquisition time, taken from (0008,0031) too (texts, `UNKNOWN` when missing; `00000000` is
missing); the slice's thickness, (0018,0088) else (0018,0050), the first that is there and not 0; the image number (0020,0013) (missing or 0: `WARNING: tag ImageNumber not found in <file>`, and 1); the series number (0020,0011) (`WARNING: tag SeriesNumber not found in <file>`, 0); rows, columns, bits; the pixel's sizes (0028,0030), both 0 unless both are there and not 0;
repetition, echo and inversion times, field strength (0018,0080), (0018,0081), (0018,0082), (0018,0087); flip angle (0018,1314) in radians; the echo's number (0018,0086); the place (0020,0032); the columns' and rows' directions (0020,0037) (missing: `WARNING: tag image orientation not found in <file>`, FS-2144); the phase's direction (0018,1312) without blanks; the rescaling (0028,1052), (0028,1053), 0 and 1 when missing.
The field of view: the first pixel size times the rows.

**Diffusion**, unless `FS_LOAD_DWI` is `0`: by the maker. `SIEMENS` (any case, with or without a blank after it): section 2's. `GE MEDICAL SYSTEMS`: the b-value is the first number of (0043,1039); x, y, z are (0019,10bb), (0019,10bc), (0019,10bd), the first two negated; one missing: error 7. `Philips Medical Systems ` (with its blank): the double (0018,9087), no weighting when it is missing (error 7 with `FS_LOAD_DWI` set);
the three doubles (0018,9089), the first two negated; missing: error 9. Another maker: `ERROR: don't know how to get DWI parameters from --<maker>--`, error 1; no maker: error 10. The voxels' axes and the check of the length as in section 2. An error: FS-2139 (`reproduce`: `ERROR: GetDICOMInfo(): dcmGetDWIParams() <e>`, `DICOM File: <file>`, FreeSurfer's source line; the b-value and field of view stay what they were).

**Order**: prints `First Sorting`; the series number; the place along the slices' direction (single precision; one before the other when the cosine is above 0.5); the image number; the echo number; the acquisition time of section 6 (the series time) as a number, memory where a file has none (FS-2125: by default the time of (0008,0032)); equals print section 3's three lines. `Computing Slice Direction`: the direction from the first file's place to the first other one (a coordinate more than 0.0001 away), or, when all are at one place, an empty line and
three lines that say so (`WARNING: it appears that the image position for all slices is the same.` ...) and the cross product of the image's directions; prints `Vs: %g %g %g` before and after it is divided by its length (length 0 and `FS_FIX_DICOMS` set: x is made 1, `!!!!!DICOMread: warning, direction cosines all zero!!!!!!!!` reported). `Second Sorting`: again, with it.

Prints `IsDWI = <0|1>, IsPhilipsDWI = <0|1>` (a b-value above 0; and the first file Philips'), `Counting frames`: the frames are the first files at one place, the slices the files over the frames: `nframes = `, `nslices = `, `ndcmfiles = `. When they do not divide: `ERROR: the number of frames * number of slices does`, `not equal the number of dicom files.`, no volume; with `IGNORE_FRAME_COUNT_CHECK` set `WARNING: ... is less than`,
`the number of dicom files.`, and the first files are taken in turn. Philips' diffusion: each slice's last frame (the mean) is left out: `This is a philips DWI, so ignorning the last frame, nframes = <n>`. The rescaling's messages are section 4's; the volume is of shorts, of floats with a rescaling.

The header: the first file's; `FS_FIX_DICOMS` set: a voxel size of 0 becomes 1 (reported), a geometry without inverse becomes (-1,0,0), (0,-1,0), (0,0,-1) (`!!!!!DICOMread: vox2ras not invertible!!!!!!`). Prints `PE Dir = <capitals, or UNKNOWN> (dicom read)`; the first file's place is the first voxel's. With voxels: `Loading pixel data`; each value the unsigned number of the file's bits, times the slope plus the intercept when
rescaled; compressed pixels: FS-2134; no pixels: `ERROR: reading pixel data from <file>`, status 1; `IsDWI <0|1> ===`; the b-values and directions as in section 4 (Philips' always in the scanner's axes). FS-2140, FS-2141, FS-2142.

## 7. The oldest loader (`-dicomread0`)

A Siemens file goes through sections 1 to 4 first, its volume thrown away. Then the folder's DICOM files (none: `no DICOM files found. Exit`, status 1), whatever their series: `<n> DICOM 3.0 files in list`, `Found <n> DICOM Files`, `sorting`, each file read as in section 6. Order: the acquisition time's text, then the image number; a new text starts a *study*. More than one: `WARNING: DICOM conversion, <n> different acquisition times have been identified`;
`postsort: nframes = 0`; more than one: `Generating log file dicom.log` (each file, a tab, its image number), `Starting filenames for the studies`, each on a line after a blank, `Use <file> as the starting filename for this extraction.`, `If like to use the different one, please pick one of the files listed above.`: FreeSurfer takes the first study always (FS-2143), the default the given file's. `WARNING: NumberOfFrames 0 != Found Count of slices <n>.`
The last image number less the first above the count: `Currently non-Siemens mosaic image cannot be handled.  Exit`, status 1. `about to read in image`; 8 or 16 bits: `ReadDICOMImage2 <bits> bit`, `reading DICOM image...`, each file read again (a missing image number is then its place, from 0); a slice a file, bytes or shorts (the low 16 bits; FS-2141), no rescaling, no diffusion. Prints `postread: nframes = <n>` and the report of the first file.

The header: the slices' direction from the first place to the last (one file: the cross product); the centre: the first file's place (memory where the file does not tell it; 0 in larmorx, FS-2126) plus half of (columns - 1, rows - 1, slices - 1) steps. The report: a line of 49 dashes, `DICOM meta-header`, an empty line, then names and values between tabs, `not found` for what no file has **(observed)**.

## 8. The defects

FS-2015 to FS-2019, FS-2125, FS-2126, FS-2130 to FS-2134, FS-2139 to FS-2144 (`larmorx_core::defects`).

## 9. Validation plan (for the clean room)

- Made-up series (the golden cases' writer, from the DICOM standard): slices and frames in any order, mosaics counted and by the field of view, turned, diffusion weighted, scaled, rescaled, without a protocol, with elements missing, each byte order, a bare data set; GE's, Philips' and another maker's; every variable above **(observed: 123 command lines, the same streams, volumes and b-value files for the replica)**.
- nibabel's public samples: two diffusion mosaics of 48 slices, two Siemens images, two multi-frame files, a rescaled image, and a folder that mixes them **(observed: 14 calls, the same)**.
