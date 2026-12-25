# FreeSurfer 8.2.0's DICOM input: findings of the replica (track F)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in
`specs/freesurfer-dicomread.md`).

## Which reader runs

`utils/mriio.cpp` (708-765) chooses by `UseDCM2NIIX`, which `include/DICOMRead.h` (67) sets to 1 ("changed to 1 on 4/06/2023"): **every program reads
DICOM through `DICOMRead3`, that is through dcm2niix** (`packages/dcm2niix`, 26,604 lines, Chris Rorden's BSD terms, with FreeSurfer's wrapper
`dcm2niix_fswrapper`). `DICOMRead.cpp`'s own loaders, queue items 3.7-14 and 3.7-15, are reached by `mri_convert --no-dcm2niix` alone (then
`sdcmLoadVolume` for a Siemens file, `DICOMRead2` for another, `DICOMRead` with `-dicomread0`) and by `siemensRead`, which calls `sdcmLoadVolume` for a DICOM
file it is asked to read as an old `.ima` (`-it siemens`). The default way: `freesurfer-dicom-series.md`.

## What is ported

`crates-freesurfer/larmorx-freesurfer-io/src/dicomread/`: the element layer (`object.rs`), the Siemens protocol (`ascii.rs`) and the Siemens series
(`siemens.rs`: `sdcmLoadVolume` with everything it calls), the diffusion weighting (`dwi.rs`), `DICOMRead2` and `DICOMRead` (`generic.rs`).
`DumpSiemensAscii` and `DumpSiemensAsciiAlt` are with dcm2niix's dump (`niix.rs`). `sdcmLoadVolumeAutoScale` is called by nothing in 8.2.0.

FreeSurfer opens and parses a file again for every element it asks (more than 30 times a file, each time through `IsDICOM`'s attempts); the port keeps
the last file's object. `SiemensAsciiTagEx` runs the system's `strings` through a shell; the port finds the same lines itself.

## Defects

- **FS-2015**: `LoadSiemensSeriesInfo` gives `NULL`, `sdcmLoadVolume` sorts it. **FS-2016**: `sdfi_list[nthonly]`.
- **FS-2017**: in the mosaic branch `frame = nthfile` and `MRIsetVoxVal(vol, ..., frame, val)` whatever `nthonly` says, with one frame allocated
  (FreeSurfer crashed on three frames).
- **FS-2018**: `popen("strings <file>")`: only round and square brackets are escaped.
- **FS-2131**: `sscanf(strtmp, "%d", &nB0)` for `strtmp2`.
- **FS-2132**: `GetDoubleFromString(&object, tag, &dtmp)` leaves `dtmp` as it was when the element is missing, and `EchoTime = (float) dtmp` takes it; the
  inversion time alone checks. `ustmp` likewise for the echo number (the image number then).
- **FS-2133**: `d = sqrt(...)` of the first and last places, then divided by it.
- **FS-2134**: `system("fsdcmdecompress ... >& <file>")`: Ubuntu's `sh` is dash, which ends with `Syntax error: Bad fd number`; and dcmtk's programs, which that
  script would run, are not in the distribution.
- **FS-2139**: `GetDICOMInfo` returns before its end when `dcmGetDWIParams` fails, and `ScanDir`'s loops use the one `DICOMInfo` on the stack for every file
  (`DICOMRead2`), so what the file did not give is the last file's; `DICOMRead` allocates one a file and frees its `PixelData`, never set, with
  `munmap_chunk(): invalid pointer` (status 134).
- **FS-2140**: `(unsigned char)` and `(unsigned short)` whatever `PixelRepresentation` says. **FS-2141**: `MRIsetVoxVal` cuts at 32,767 for shorts;
  `DICOM16_2_MRI` assigns the unsigned number to a short (negative from 32,768).
- **FS-2142**: `NumberOfFrames` is read nowhere (the element's constant is asked in no function), so an enhanced file is one slice.
- **FS-2143**: `DICOMRead` compares `<folder>//<name>` with the file's name. The acquisition time is asked with the series time's element
  (`GetString(&object, DCM_IDSERIESTIME, ...)` twice), so "studies" are series times: kept (rule C: the groups are the same in the usual files).
- **FS-2125**: the same element decides the order of two files of one place, image number and echo (`CompareDCMFileInfo`: `sscanf(AcquisitionTime, "%f", &actm1)`): one time for
  the whole series, or, where the file has none (`UNKNOWN`), two floats on the stack that nothing set, so the order and the volume change from call to call. Found by random
  testing (files without an image number, or one file twice). By default the acquisition time itself (0008,0032); equal ones keep the list's order (rule A).
- **FS-2144**: `Vc` and `Vr` are set only when (0020,0037) reads.
- **FS-2126**: `RASFromOrientation` (`-dicomread0`) gives `dcmImagePosition` an uninitialised `c_ras[3]` and does not look at what it returns: without (0020,0032), or with a number in it that does not read, the volume's centre is what the stack held (three runs, three centres).
- Kept: a series' files whose number of frames differs stop at the first odd slice (`truncated`), the volume then holds only the slices before it;
  `sdfiSameSlicePos` looks at the first voxel's place alone, so two echoes of one place count as frames.

## Test data

The golden cases write their own series (`tests/shared/dicom.rs`, from the DICOM standard; every name, date and number made up). Real files: nibabel's
test samples (`nibabel/nicom/tests/data`, MIT): `siemens_dwi_0` and `siemens_dwi_1000`, two mosaics of 48 slices of 128 x 128, give FreeSurfer's volume and
messages bit for bit, as do its two other Siemens images, `philips_mprage` and `4d_multiframe_test` (multi-frame: one slice, FS-2142) and
`decimal_rescale`, one by one and mixed in one folder. `slicethickness_empty_string` holds compressed pixels (FS-2134). No other data were taken.

Validation: `docs/validation/freesurfer-dicomread.md`.
