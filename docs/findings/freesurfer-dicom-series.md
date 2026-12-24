# FreeSurfer 8.2.0 reading DICOM with dcm2niix: findings of the replica (track A, relay 85)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in
`specs/freesurfer-dicom-series.md`). dcm2niix's own defects (`DCM-01` and on) are in `dcm2niix-*.md`; FreeSurfer's older loaders in
`freesurfer-dicomread.md`.

## What runs

`mri_read` (`utils/mriio.cpp` 708-765) gives a DICOM file, Siemens' or another's, to `DICOMRead3` (`utils/DICOMRead.cpp` 6059): `setOpts` of
`packages/dcm2niix/dcm2niix_fswrapper.cpp`, the options text cut by `strtok_r`, `readDICOM` once for the series' number, `nii_loadDirCore` on the file's
folder, five folders deep. dcm2niix's own lines are those of its release but 57 (`nii_dicom_batch.cpp`): the scale factors of MGH's scanners, zeros for the
gradients of a diffusion image that tells none, the lists for `dcmunpack`. The images stay in `mrifsStruct_vector`, a global nobody clears;
`niiReadFromMriFsStruct` (`mriio.cpp` 8984) makes an `MRI` of each. `volume_flag` is not looked at: `mri_info` converts the whole series.

In the port: `crates/larmorx-dcm2niix` (from dcm2niix's own release, main package), `larmorx-freesurfer-io`'s `dicomread/niix.rs` (`DICOMRead3`, the
wrapper, the factors, `seriesInfoDump`, `DumpSiemensAscii`, `DumpSiemensAsciiAlt`) and `mriio_series.rs`, `mri_convert`'s `several.rs`.

**No program needs a line of its own**: every one that reads a volume does it through `mri_read`. The option paths of the queue's 3.7-16 end here.

## Defects

- **FS-2103**: `MRIwrite(mri, out_name, &mri_vector)` writes `mri_vector`'s images, while `main` has worked on `mri`, the last one's pointer: the others never
  change, and where `main` made a new volume and freed the old one (`MRIconform`, `MRIresample`, `MRIchangeType`), the vector's last pointer is freed memory
  (measured: a file named `oL)PAt.mgz`, `o_1.mgz` of 0 bytes, status 1 or 139). `-ot`, `--split`, `--ascii`: the last image only.
- **FS-2104**: `strstr(fname, ".gz")` in the whole path; `len_fnamePostFixes` is always 256, so the `_%d` meant for images without an ending is never used
  and two images with one ending go into one file.
- **FS-2105** (kept, rule C): `mri = niiReadFromMriFsStruct(...)` in a loop: the last image wins. Philips' enhanced T1 of `dcm_qa_enh`
  gives its phase to `mri_info`, `mri_coreg` and all others.
- **FS-2106**: the second `DICOMRead3` of a process returns the vector with the first series' structures before its own; `imgM` was freed after the first
  (`free(): invalid pointer`, status 134). So no program can read two DICOM series, nor one twice: `mri_mask`, `mri_diff`, `mri_segstats`,
  `mri_pretess` with two of them, and `mri_concat` even with one (it reads the header first): measured, every call crashes.
- **FS-2107, FS-2123**: `ascalefactors.push_back` only for a file whose comment tells a factor, in the loop that only runs for more than one file; read
  as `[k + t * depth]`. Mosaics, multi-frame files and series with a file without comment read past the vector.
- **FS-2108**: `v = strchr(nextOpt, '='); v++` of `NULL`.
- **FS-2109**: `if (DCM2NIIX_OnlySingleFile)` returns before `DCM2NIIX_OPTS` is made.
- **FS-2110**: `mrifsStruct_vector == NULL`, or empty (the compiler takes the unset `mri` for `NULL`): status 1, no word; in `MRIreadInfo`'s own copy of `mri_read` it does not: a crash (`mri_convert --dcm2niix-opts b=i --in_info -ro`).
- **FS-2111**: `seriesInfoDump(fp, &(*mrifsStruct_vector)[0])` without looking.
- **FS-2112**: `DICOMReadFirstDicomFile` is written by the older loaders alone.
- **FS-2113**: `SDCMListFile` is asked by the older loaders alone. `--sdcmlist` names the files of a series, whoever reads them: followed by default (rule A);
  the others say how an older loader reads (kept, rule C).
- **FS-2114**: `isExt(indir, ".txt")` decides whether the list is one; by default any file that is no DICOM file is (rule A). **FS-2115**: `strcpy` into `indir[512]`, `outdir[512]`, `filename[512]`.
- **FS-2116**: `DT_RGB` has no volume type (the branch is `#if 0`): `NULL` in the vector.
- **FS-2117**: `(is3DAcq) ? "3D" : ((is3DAcq) ? "2D" : "unknown")`.
- **FS-2118**: `if (mri != NULL && mri->ti < 0) mri->ti = 0` stands in the branch of `DICOM_FILE` only (noted in 376 of the 1,432 public runs).
- **FS-2119**: `if (IsPhilipsDWI) mri->bvec_space = BVEC_SPACE_SCANNER`, true for the older loaders' raw directions; dcm2niix has turned them
  (`siemensPhilipsCorrectBvecs`). Measured by `gradients.py` against (0018,9089) of the files: 24.09 degrees off for `dcm_qa_philips`' series 601
  as FreeSurfer names them, 0.00 as voxel directions; every other maker's 0.00.
- **FS-2120**: `NII_RESCALE_OFF` and `FS_RESCALE_DICOM` are two variables; `--no-rescale-dicom` sets the second. **FS-2121**: `FSENVgetenv`'s
  `desired_bvec_space` is asked by the older loaders alone.
- **FS-2122**: `indirParent` is set by `nii_loadDir`, which the wrapper passes over.
- **FS-2124** (NIfTI files too): `MRIsetVox2RASFromMatrix` divides the matrix's columns by their lengths and leaves `xsize`, `ysize`, `zsize`, which
  came from `pixdim`. NIfTI-1 (method 3) gives the matrix alone the say. A sheared one (a tilted gantry's) or a scaled one (a transform to a
  template in the sform) puts every voxel elsewhere.
- `errno` is 2 after any conversion (dcm2niix looks for files of the image's name), so the next error message of the program begins with
  `No such file or directory`: `reproduce` alone.

Not ported: `isDumpNotConvert` with `MGH_DCMUNPACK_IMAGELIST`, which only `mri_probedicom` reaches (a program of its own, not ported).

## What it is worth: every slice where its file puts it

`places.py` looks for each slice of a series at the voxels its own position falls on, with its values. The numbers are in
`docs/validation/freesurfer-dicom-series.md`: on series whose files agree with one another larmorx by default has every slice in its place but those of
computed diffusion volumes, which dcm2niix leaves out; FreeSurfer has about two of three, mostly for dcm2niix's own defects (the order of
slices, tilted gantries) and FS-2124. In the public sets the rest is named there too: GE's reversed volumes, uneven slices, localizers in three planes
(FreeSurfer's settings stack all slices of a series, so dcm2niix gives up: `Unable to equalize slice distances`; an error, FS-2110).

The order of a scale factor and a file's own scale is a convention where both are told: FreeSurfer divides the stored value where the whole
image has one scale and the scaled value where every file has another (dcm2niix has applied it by then). Kept: no scanner is known that tells both.

## Test data

The public validation sets of dcm2niix's authors (`validation/investigations/dcm2niix/dcm_qa.tsv`), their made-up series and larmorx-dcm2niix's own
seeded ones; the heads of `dcm_qa_mprage` for `recon-all`.
