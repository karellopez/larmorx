# Parity: ITK's image formats

**All cases agree.** 403 cases on the `standard` tier: 375 pass, 28 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** `larmorx ants ...` / `lx.ants` on every image format (crates larmorx-io's `itk_image` and larmorx-ants)
- **Reference:** ITK's image formats from ANTs v2.6.5 (fdce4d2f84) on ITK v5.4.5 (f51594ad88), x86_64-conda-linux-gnu-g++ (conda-forge gcc 14.3.0-20) 14.3.0, the binary built by `scripts/build_ants_oracle.sh`
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity ants-image-formats --tier standard`
- **Original programs:** 403 runs: 356 from the oracle cache, 47 run (4 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Bit-identical: 111 of 111 passing cases** produce exactly the values ANTs writes; 111 of 111 also write exactly its header bytes.
Values not compared, as ANTs' depend on memory it never wrote (larmorx reproduces the rest: exit code, header, type, shape, affine): `read/w_cut-gipl-3d`, `read/v_short-vtk-3d`.
- **D13 fix pass** (larmorx's default, `upstream_defects="fix"`; the comparison above runs `reproduce`): the corrections met
  - ANTS-32: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (content of o.mgz): `programs/ResampleImageBySpacing`
  - ANTS-54: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs not written): `programs/antsAffineInitializer`
  - ITK-02: 4 case(s) named it, 2 with changed values (largest difference 5.31), 2 with other changes (content of o.nrrd): `read/g_frames-mgz-3d`, `read/g_frames-mgz-3d-kept`, `read/g_vec-mgz-3d`, `read/g_vec-mgz-3d-kept`
  - ITK-124: 66 case(s) named it, 0 with changed values (largest difference 0), 66 with other changes (exit N -> N; outputs not written): `read/m_vec-mha-3d`, `read/m_vec-mha-3d-kept`, `read/n_vec-nrrd-3d`, `read/n_vec-nrrd-3d-kept`, `read/n_vecl-nrrd-3d`, `read/n_vecl-nrrd-3d-kept`, `read/n_sym-nrrd-3d`, `read/n_sym-nrrd-3d-kept` …
  - ITK-129: 4 case(s) named it, 0 with changed values (largest difference 0), 4 with other changes (exit N -> N; outputs not written): `write/spr-uchar-2d`, `write/spr-uchar-3d`, `types/spr-uchar`, `programs/Atropos`
  - ITK-132: 4 case(s) named it, 2 with changed values (largest difference 5.31), 2 with other changes (content of o.nrrd): `read/g_frames-mgz-3d`, `read/g_frames-mgz-3d-kept`, `read/g_vec-mgz-3d`, `read/g_vec-mgz-3d-kept`
  - ITK-134: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs written): `types/gipl-int`
  - ITK-135: 60 case(s) named it, 0 with changed values (largest difference 0), 3 with other changes (content of o.jpg; content of o.lsm; exit N -> N; outputs written): `write/vtk-2d`, `write/vtk-3d`, `write/vtk-kept`, `write/vtk-uchar-2d`, `write/vtk-uchar-3d`, `write/gipl-2d`, `write/gipl-3d`, `write/gipl-kept` …
  - ITK-136: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (exit N -> N; outputs not written): `read/w_cut-gipl-3d`, `read/v_short-vtk-3d`
  - ITK-138: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (content of o.jpg): `write/jpg-uchar-2d`
  - ITK-142: 2 case(s) named it, 1 with changed values (largest difference 482), 1 with other changes (content of o.nrrd): `read/t_la-tif-2d`, `read/t_la-tif-2d-kept`
  - ITK-143: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (content of o.lsm): `write/lsm-uchar-2d`
  - ITK-145: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (content of o.nrrd; header pixdim, srow_x, srow_y): `read/p_after-pic-3d`, `read/p_after-pic-3d-kept`
  - ITK-146: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (exit N -> N; outputs not written): `write/png-uchar-3d`, `write/lsm-uchar-4d`

| Category | Cases | Pass | Both error | Expected divergence | Bit-identical | Most values differing |
|---|---|---|---|---|---|---|
| components | 13 | 13 | 0 | 0 | 0 | – |
| fields | 8 | 5 | 3 | 0 | 3 | 0 |
| programs | 9 | 9 | 0 | 0 | 0 | – |
| read | 228 | 218 | 10 | 0 | 108 | 0 |
| types | 50 | 42 | 8 | 0 | 0 | – |
| write | 95 | 88 | 7 | 0 | 0 | – |

## Thresholds

| Quantity | Requirement |
|---|---|
| Exit status | both produce their outputs, or neither does |
| Header | every field of the 348-byte header identical |
| Data type and shape | identical |
| Affine (as nibabel reads it) | max \|diff\| ≤ 1e-06 mm |
| Values | bit-identical, unless the case declares a tolerance in ulps with its cause |
| stdout (where compared) | identical text |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| components | 13 | 13 | 0 | 0 | 0 |
| fields | 8 | 5 | 3 | 0 | 0 |
| programs | 9 | 9 | 0 | 0 | 0 |
| read | 228 | 218 | 10 | 0 | 0 |
| types | 50 | 42 | 8 | 0 | 0 |
| write | 95 | 88 | 7 | 0 | 0 |

## Rejected by both

| Case | What it tests | Errors |
|---|---|---|
| `write/png-3d` | 32-bit floats in 3D as .png | ANTs killed by signal 6: PNG supports unsigned char and unsigned short; larmorx exit 1: larmorx: cannot write '<tmp>/larmorx/o.png': ITK ERROR: PNGImageIO: PNG… |
| `write/jpg-3d` | 32-bit floats in 3D as .jpg | ANTs killed by signal 6: ITK ERROR: JPEGImageIO(0x5b3a318080e0): JPEG Writer can only write 2-dimensional images; larmorx exit 1: larmorx: cannot write '<tmp>/… |
| `write/jpg-uchar-3d` | 8-bit integers in 3D as .jpg | ANTs killed by signal 6: ITK ERROR: JPEGImageIO(0x61eb4eda8060): JPEG Writer can only write 2-dimensional images; larmorx exit 1: larmorx: cannot write '<tmp>/… |
| `write/bmp-3d` | 32-bit floats in 3D as .bmp | ANTs killed by signal 6: ITK ERROR: BMPImageIO(0x5e6d354689a0): BMPImageIO cannot write images with a dimension != 2; larmorx exit 1: larmorx: cannot write '<t… |
| `write/bmp-uchar-3d` | 8-bit integers in 3D as .bmp | ANTs killed by signal 6: ITK ERROR: BMPImageIO(0x62cfb3e723c0): BMPImageIO cannot write images with a dimension != 2; larmorx exit 1: larmorx: cannot write '<t… |
| `write/lsm-3d` | 32-bit floats in 3D as .lsm | ANTs killed by signal 6: ITK ERROR: LSMImageIO(0x642d1633b590): TIFF supports unsigned char and unsigned short; larmorx exit 1: larmorx: cannot write '<tmp>/la… |
| `write/pic-3d` | 32-bit floats in 3D as .pic | ANTs killed by signal 6: ITK ERROR: BioRadImageIO(0x6304066af4e0): Component type not supported.; larmorx exit 1: larmorx: cannot write '<tmp>/larmorx/o.pic': … |
| `types/gipl-int` | -u int as .gipl | ANTs exit 1: ; larmorx exit 1: larmorx: upstream defect ITK-134 (ITK) reproduced: the 32-bit integers of '<tmp>/larmorx/o.gipl' are not written, as in ITK [LAR… |
| `types/mgz-char` | -u char as .mgz | ANTs exit 1: ; larmorx exit 1: larmorx: antsApplyTransforms: ITK ERROR: MGHImageIO: MGHImageIO supports unsigned char, int, float and short |
| `types/mgz-double` | -u double as .mgz | ANTs exit 1: ; larmorx exit 1: larmorx: antsApplyTransforms: ITK ERROR: MGHImageIO: MGHImageIO supports unsigned char, int, float and short |
| `types/mrc-char` | -u char as .mrc | ANTs exit 1: ; larmorx exit 1: Supported pixel types include unsigned byte, unsigned short, short, float, rgb unsigned char, float complex |
| `types/mrc-int` | -u int as .mrc | ANTs exit 1: ; larmorx exit 1: Supported pixel types include unsigned byte, unsigned short, short, float, rgb unsigned char, float complex |
| `types/mrc-double` | -u double as .mrc | ANTs exit 1: ; larmorx exit 1: Supported pixel types include unsigned byte, unsigned short, short, float, rgb unsigned char, float complex |
| `types/tif-int` | -u int as .tif | ANTs exit 1: ; larmorx exit 1: larmorx: antsApplyTransforms: ITK ERROR: TIFFImageIO: TIFF supports unsigned/signed char, unsigned/signed short, and float |
| `types/tif-double` | -u double as .tif | ANTs exit 1: ; larmorx exit 1: larmorx: antsApplyTransforms: ITK ERROR: TIFFImageIO: TIFF supports unsigned/signed char, unsigned/signed short, and float |
| `read/m_bad-mha-3d` | m_bad.mha, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-yzs7ycqp/m_bad.mha; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-yzs7ycqp/m_bad.mha' (ANT… |
| `read/m_noorder-mha-3d` | m_noorder.mha, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-3c_j5d6u/m_noorder.mha; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-3c_j5d6u/m_noorder.m… |
| `read/m_short-mha-3d` | m_short.mha, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-wpxwsr09/m_short.mha; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-wpxwsr09/m_short.mha' … |
| `read/n_noend-nrrd-3d` | n_noend.nrrd, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-tns6r96h/n_noend.nrrd; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-tns6r96h/n_noend.nrrd… |
| `read/n_dup-nrrd-3d` | n_dup.nrrd, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-3c_j5d6u/n_dup.nrrd; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-3c_j5d6u/n_dup.nrrd' (A… |
| `read/n_bz-nrrd-3d` | n_bz.nrrd, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-yzs7ycqp/n_bz.nrrd; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-yzs7ycqp/n_bz.nrrd' (ANT… |
| `read/h_be-h5-3d` | h_be.h5, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-wpxwsr09/h_be.h5; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-wpxwsr09/h_be.h5' (ANTs cr… |
| `read/h_other-h5-3d` | h_other.h5, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-3c_j5d6u/h_other.h5 is not recognized as a supported image format .; larmorx exit 1: larmorx: cannot read im… |
| `read/z_trunc-png-2d` | z_trunc.png, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-yzs7ycqp/z_trunc.png; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-yzs7ycqp/z_trunc.png' … |
| `read/t_cut-tif-2d` | t_cut.tif, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-tns6r96h/t_cut.tif; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-tns6r96h/t_cut.tif' (ANT… |
| `fields/h_vec-hdf5` | h_vec.hdf5 as the displacement field of -t | ANTs exit 1: set the suffix to an unsupported type.; larmorx exit 1: set the suffix to an unsupported type. |
| `fields/xfm-read` | a MINC transform (.xfm): ANTs' build has no reader of it | ANTs exit 1: set the suffix to an unsupported type.; larmorx exit 1: Can't read initial transform <tmp>/a.xfm: <tmp>/a.xfm: unknown transform file type (expect… |
| `fields/xfm-written` | a displacement field as .xfm: ANTs' build has no writer of it | ANTs killed by signal 6: set the suffix to an unsupported type.; larmorx exit 1: larmorx: antsApplyTransforms: <tmp>/larmorx/o.xfm: ANTs has no writer for MINC… |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (293e76772508) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |
| nibabel | 5.4.2 |

## Notes

Both programs get the same arguments and files; ANTs runs as its own binary and larmorx in-process through its Python console entry point, both with `ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS=4`, larmorx with ANTs' defects reproduced (`LARMORX_UPSTREAM_DEFECTS=reproduce`; its default corrects them, and the D13 fix pass reports what that changes). Outputs are read with nibabel (values as stored, before `scl_slope`) and the headers from their raw bytes. Inputs named `gen:<name>` are built by `larmorx_validation.parity.ants_inputs`. Files of other formats than NIfTI are compared byte for byte with the files written beside them, their compressed parts opened first (`ants_format_files.difference`); `.h5` files as the list of what they hold.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `write/mha-2d` | pass | 3/3 | 32-bit floats in 2D as .mha |
| `write/mha-3d` | pass | 3/3 | 32-bit floats in 3D as .mha |
| `write/mha-4d` | pass | 3/3 | 32-bit floats in 4D as .mha |
| `write/mha-kept` | pass | 3/3 | an image normalized in place as .mha: ITK's dictionary goes with it |
| `write/mha-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .mha |
| `write/mha-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .mha |
| `write/mhd-2d` | pass | 3/3 | 32-bit floats in 2D as .mhd |
| `write/mhd-3d` | pass | 3/3 | 32-bit floats in 3D as .mhd |
| `write/mhd-4d` | pass | 3/3 | 32-bit floats in 4D as .mhd |
| `write/mhd-kept` | pass | 3/3 | an image normalized in place as .mhd: ITK's dictionary goes with it |
| `write/mhd-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .mhd |
| `write/mhd-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .mhd |
| `write/nrrd-2d` | pass | 3/3 | 32-bit floats in 2D as .nrrd |
| `write/nrrd-3d` | pass | 3/3 | 32-bit floats in 3D as .nrrd |
| `write/nrrd-4d` | pass | 3/3 | 32-bit floats in 4D as .nrrd |
| `write/nrrd-kept` | pass | 3/3 | an image normalized in place as .nrrd: ITK's dictionary goes with it |
| `write/nrrd-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .nrrd |
| `write/nrrd-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .nrrd |
| `write/nhdr-2d` | pass | 3/3 | 32-bit floats in 2D as .nhdr |
| `write/nhdr-3d` | pass | 3/3 | 32-bit floats in 3D as .nhdr |
| `write/nhdr-4d` | pass | 3/3 | 32-bit floats in 4D as .nhdr |
| `write/nhdr-kept` | pass | 3/3 | an image normalized in place as .nhdr: ITK's dictionary goes with it |
| `write/nhdr-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .nhdr |
| `write/nhdr-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .nhdr |
| `write/vtk-2d` | pass | 3/3 | 32-bit floats in 2D as .vtk |
| `write/vtk-3d` | pass | 3/3 | 32-bit floats in 3D as .vtk |
| `write/vtk-kept` | pass | 3/3 | an image normalized in place as .vtk: ITK's dictionary goes with it |
| `write/vtk-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .vtk |
| `write/vtk-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .vtk |
| `write/gipl-2d` | pass | 3/3 | 32-bit floats in 2D as .gipl |
| `write/gipl-3d` | pass | 3/3 | 32-bit floats in 3D as .gipl |
| `write/gipl-kept` | pass | 3/3 | an image normalized in place as .gipl: ITK's dictionary goes with it |
| `write/gipl-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .gipl |
| `write/gipl-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .gipl |
| `write/gipl-gz-3d` | pass | 3/3 | 32-bit floats in 3D as .gipl.gz |
| `write/gipl-gz-kept` | pass | 3/3 | an image normalized in place as .gipl.gz: ITK's dictionary goes with it |
| `write/gipl-gz-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .gipl.gz |
| `write/mgh-3d` | pass | 3/3 | 32-bit floats in 3D as .mgh |
| `write/mgh-kept` | pass | 3/3 | an image normalized in place as .mgh: ITK's dictionary goes with it |
| `write/mgh-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .mgh |
| `write/mgz-3d` | pass | 3/3 | 32-bit floats in 3D as .mgz |
| `write/mgz-kept` | pass | 3/3 | an image normalized in place as .mgz: ITK's dictionary goes with it |
| `write/mgz-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .mgz |
| `write/mrc-2d` | pass | 3/3 | 32-bit floats in 2D as .mrc |
| `write/mrc-3d` | pass | 3/3 | 32-bit floats in 3D as .mrc |
| `write/mrc-kept` | pass | 3/3 | an image normalized in place as .mrc: ITK's dictionary goes with it |
| `write/mrc-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .mrc |
| `write/mrc-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .mrc |
| `write/rec-3d` | pass | 3/3 | 32-bit floats in 3D as .rec |
| `write/rec-kept` | pass | 3/3 | an image normalized in place as .rec: ITK's dictionary goes with it |
| `write/rec-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .rec |
| `write/rec-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .rec |
| `write/spr-2d` | pass | 3/3 | 32-bit floats in 2D as .spr |
| `write/spr-3d` | pass | 3/3 | 32-bit floats in 3D as .spr |
| `write/spr-4d` | pass | 3/3 | 32-bit floats in 4D as .spr |
| `write/spr-kept` | pass | 3/3 | an image normalized in place as .spr: ITK's dictionary goes with it |
| `write/spr-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .spr |
| `write/spr-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .spr |
| `write/h5-2d` | pass | 3/3 | 32-bit floats in 2D as .h5 |
| `write/h5-3d` | pass | 3/3 | 32-bit floats in 3D as .h5 |
| `write/h5-4d` | pass | 3/3 | 32-bit floats in 4D as .h5 |
| `write/h5-kept` | pass | 3/3 | an image normalized in place as .h5: ITK's dictionary goes with it |
| `write/h5-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .h5 |
| `write/h5-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .h5 |
| `write/hdf5-3d` | pass | 3/3 | 32-bit floats in 3D as .hdf5 |
| `write/hdf5-kept` | pass | 3/3 | an image normalized in place as .hdf5: ITK's dictionary goes with it |
| `write/hdf5-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .hdf5 |
| `write/hdf5-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .hdf5 |
| `write/nia-2d` | pass | 3/3 | 32-bit floats in 2D as .nia |
| `write/nia-3d` | pass | 3/3 | 32-bit floats in 3D as .nia |
| `write/nia-4d` | pass | 3/3 | 32-bit floats in 4D as .nia |
| `write/nia-kept` | pass | 3/3 | an image normalized in place as .nia: ITK's dictionary goes with it |
| `write/nia-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .nia |
| `write/nia-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .nia |
| `write/tif-2d` | pass | 3/3 | 32-bit floats in 2D as .tif |
| `write/tif-3d` | pass | 3/3 | 32-bit floats in 3D as .tif |
| `write/tif-kept` | pass | 3/3 | an image normalized in place as .tif: ITK's dictionary goes with it |
| `write/tif-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .tif |
| `write/tif-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .tif |
| `write/png-3d` | both-error | 1/1 | 32-bit floats in 3D as .png |
| `write/png-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .png |
| `write/png-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .png |
| `write/jpg-3d` | both-error | 1/1 | 32-bit floats in 3D as .jpg |
| `write/jpg-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .jpg |
| `write/jpg-uchar-3d` | both-error | 1/1 | 8-bit integers in 3D as .jpg |
| `write/bmp-3d` | both-error | 1/1 | 32-bit floats in 3D as .bmp |
| `write/bmp-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .bmp |
| `write/bmp-uchar-3d` | both-error | 1/1 | 8-bit integers in 3D as .bmp |
| `write/lsm-3d` | both-error | 1/1 | 32-bit floats in 3D as .lsm |
| `write/lsm-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .lsm |
| `write/lsm-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .lsm |
| `write/pic-3d` | both-error | 1/1 | 32-bit floats in 3D as .pic |
| `write/pic-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .pic |
| `write/pic-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .pic |
| `write/lsm-uchar-4d` | pass | 3/3 | an 8-bit series as .lsm: its first slice alone (ITK-146) |
| `types/mha-char` | pass | 3/3 | -u char as .mha |
| `types/mha-uchar` | pass | 3/3 | -u uchar as .mha |
| `types/mha-short` | pass | 3/3 | -u short as .mha |
| `types/mha-int` | pass | 3/3 | -u int as .mha |
| `types/mha-double` | pass | 3/3 | -u double as .mha |
| `types/nrrd-char` | pass | 3/3 | -u char as .nrrd |
| `types/nrrd-uchar` | pass | 3/3 | -u uchar as .nrrd |
| `types/nrrd-short` | pass | 3/3 | -u short as .nrrd |
| `types/nrrd-int` | pass | 3/3 | -u int as .nrrd |
| `types/nrrd-double` | pass | 3/3 | -u double as .nrrd |
| `types/vtk-char` | pass | 3/3 | -u char as .vtk |
| `types/vtk-uchar` | pass | 3/3 | -u uchar as .vtk |
| `types/vtk-short` | pass | 3/3 | -u short as .vtk |
| `types/vtk-int` | pass | 3/3 | -u int as .vtk |
| `types/vtk-double` | pass | 3/3 | -u double as .vtk |
| `types/gipl-char` | pass | 3/3 | -u char as .gipl |
| `types/gipl-uchar` | pass | 3/3 | -u uchar as .gipl |
| `types/gipl-short` | pass | 3/3 | -u short as .gipl |
| `types/gipl-int` | both-error | 1/1 | -u int as .gipl |
| `types/gipl-double` | pass | 3/3 | -u double as .gipl |
| `types/mgz-char` | both-error | 1/1 | -u char as .mgz |
| `types/mgz-uchar` | pass | 3/3 | -u uchar as .mgz |
| `types/mgz-short` | pass | 3/3 | -u short as .mgz |
| `types/mgz-int` | pass | 3/3 | -u int as .mgz |
| `types/mgz-double` | both-error | 1/1 | -u double as .mgz |
| `types/mrc-char` | both-error | 1/1 | -u char as .mrc |
| `types/mrc-uchar` | pass | 3/3 | -u uchar as .mrc |
| `types/mrc-short` | pass | 3/3 | -u short as .mrc |
| `types/mrc-int` | both-error | 1/1 | -u int as .mrc |
| `types/mrc-double` | both-error | 1/1 | -u double as .mrc |
| `types/spr-char` | pass | 3/3 | -u char as .spr |
| `types/spr-uchar` | pass | 3/3 | -u uchar as .spr |
| `types/spr-short` | pass | 3/3 | -u short as .spr |
| `types/spr-int` | pass | 3/3 | -u int as .spr |
| `types/spr-double` | pass | 3/3 | -u double as .spr |
| `types/h5-char` | pass | 3/3 | -u char as .h5 |
| `types/h5-uchar` | pass | 3/3 | -u uchar as .h5 |
| `types/h5-short` | pass | 3/3 | -u short as .h5 |
| `types/h5-int` | pass | 3/3 | -u int as .h5 |
| `types/h5-double` | pass | 3/3 | -u double as .h5 |
| `types/nia-char` | pass | 3/3 | -u char as .nia |
| `types/nia-uchar` | pass | 3/3 | -u uchar as .nia |
| `types/nia-short` | pass | 3/3 | -u short as .nia |
| `types/nia-int` | pass | 3/3 | -u int as .nia |
| `types/nia-double` | pass | 3/3 | -u double as .nia |
| `types/tif-char` | pass | 3/3 | -u char as .tif |
| `types/tif-uchar` | pass | 3/3 | -u uchar as .tif |
| `types/tif-short` | pass | 3/3 | -u short as .tif |
| `types/tif-int` | both-error | 1/1 | -u int as .tif |
| `types/tif-double` | both-error | 1/1 | -u double as .tif |
| `components/mha-vectors` | pass | 3/3 | vectors as .mha |
| `components/nrrd-vectors` | pass | 3/3 | vectors as .nrrd |
| `components/vtk-vectors` | pass | 3/3 | vectors as .vtk |
| `components/h5-vectors` | pass | 3/3 | vectors as .h5 |
| `components/nia-vectors` | pass | 3/3 | vectors as .nia |
| `components/mha-tensors` | pass | 3/3 | tensors as .mha |
| `components/nrrd-tensors` | pass | 3/3 | tensors as .nrrd |
| `components/vtk-tensors` | pass | 3/3 | tensors as .vtk |
| `components/h5-tensors` | pass | 3/3 | tensors as .h5 |
| `components/nia-tensors` | pass | 3/3 | tensors as .nia |
| `components/mha-channels` | pass | 3/3 | channels as .mha |
| `components/nrrd-channels` | pass | 3/3 | channels as .nrrd |
| `components/h5-channels` | pass | 3/3 | channels as .h5 |
| `read/m_ascii-mha-3d` | pass | 9/9 | m_ascii.mha, doubled |
| `read/m_ascii-mha-3d-kept` | pass | 3/3 | m_ascii.mha, normalized in place into an NRRD file with ITK's dictionary |
| `read/m_asciif-mha-3d` | pass | 9/9 | m_asciif.mha, doubled |
| `read/m_asciif-mha-3d-kept` | pass | 3/3 | m_asciif.mha, normalized in place into an NRRD file with ITK's dictionary |
| `read/m_msb-mha-3d` | pass | 9/9 | m_msb.mha, doubled |
| `read/m_msb-mha-3d-kept` | pass | 3/3 | m_msb.mha, normalized in place into an NRRD file with ITK's dictionary |
| `read/m_msb2-mha-3d` | pass | 9/9 | m_msb2.mha, doubled |
| `read/m_msb2-mha-3d-kept` | pass | 3/3 | m_msb2.mha, normalized in place into an NRRD file with ITK's dictionary |
| `read/m_ext-mhd-3d` | pass | 9/9 | m_ext.mhd, doubled |
| `read/m_ext-mhd-3d-kept` | pass | 3/3 | m_ext.mhd, normalized in place into an NRRD file with ITK's dictionary |
| `read/m_end-mhd-3d` | pass | 9/9 | m_end.mhd, doubled |
| `read/m_end-mhd-3d-kept` | pass | 3/3 | m_end.mhd, normalized in place into an NRRD file with ITK's dictionary |
| `read/m_list-mhd-3d` | pass | 9/9 | m_list.mhd, doubled |
| `read/m_list-mhd-3d-kept` | pass | 3/3 | m_list.mhd, normalized in place into an NRRD file with ITK's dictionary |
| `read/m_pat-mhd-3d` | pass | 9/9 | m_pat.mhd, doubled |
| `read/m_pat-mhd-3d-kept` | pass | 3/3 | m_pat.mhd, normalized in place into an NRRD file with ITK's dictionary |
| `read/m_vec-mha-3d` | pass | 9/9 | m_vec.mha, doubled |
| `read/m_vec-mha-3d-kept` | pass | 3/3 | m_vec.mha, normalized in place into an NRRD file with ITK's dictionary |
| `read/m_long-mha-3d` | pass | 9/9 | m_long.mha, doubled |
| `read/m_long-mha-3d-kept` | pass | 3/3 | m_long.mha, normalized in place into an NRRD file with ITK's dictionary |
| `read/m_ll-mha-3d` | pass | 9/9 | m_ll.mha, doubled |
| `read/m_ll-mha-3d-kept` | pass | 3/3 | m_ll.mha, normalized in place into an NRRD file with ITK's dictionary |
| `read/m_size-mha-3d` | pass | 9/9 | m_size.mha, doubled |
| `read/m_size-mha-3d-kept` | pass | 3/3 | m_size.mha, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_ras-nrrd-3d` | pass | 9/9 | n_ras.nrrd, doubled |
| `read/n_ras-nrrd-3d-kept` | pass | 3/3 | n_ras.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_las-nrrd-3d` | pass | 9/9 | n_las.nrrd, doubled |
| `read/n_las-nrrd-3d-kept` | pass | 3/3 | n_las.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_asc-nrrd-3d` | pass | 9/9 | n_asc.nrrd, doubled |
| `read/n_asc-nrrd-3d-kept` | pass | 3/3 | n_asc.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_ascf-nrrd-3d` | pass | 9/9 | n_ascf.nrrd, doubled |
| `read/n_ascf-nrrd-3d-kept` | pass | 3/3 | n_ascf.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_hex-nrrd-3d` | pass | 9/9 | n_hex.nrrd, doubled |
| `read/n_hex-nrrd-3d-kept` | pass | 3/3 | n_hex.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_gz-nrrd-3d` | pass | 9/9 | n_gz.nrrd, doubled |
| `read/n_gz-nrrd-3d-kept` | pass | 3/3 | n_gz.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_det-nhdr-3d` | pass | 9/9 | n_det.nhdr, doubled |
| `read/n_det-nhdr-3d-kept` | pass | 3/3 | n_det.nhdr, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_list-nhdr-3d` | pass | 9/9 | n_list.nhdr, doubled |
| `read/n_list-nhdr-3d-kept` | pass | 3/3 | n_list.nhdr, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_pat-nhdr-3d` | pass | 9/9 | n_pat.nhdr, doubled |
| `read/n_pat-nhdr-3d-kept` | pass | 3/3 | n_pat.nhdr, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_plain-nrrd-3d` | pass | 9/9 | n_plain.nrrd, doubled |
| `read/n_plain-nrrd-3d-kept` | pass | 3/3 | n_plain.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_mins-nrrd-3d` | pass | 9/9 | n_mins.nrrd, doubled |
| `read/n_mins-nrrd-3d-kept` | pass | 3/3 | n_mins.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_vec-nrrd-3d` | pass | 9/9 | n_vec.nrrd, doubled |
| `read/n_vec-nrrd-3d-kept` | pass | 3/3 | n_vec.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_vecl-nrrd-3d` | pass | 9/9 | n_vecl.nrrd, doubled |
| `read/n_vecl-nrrd-3d-kept` | pass | 3/3 | n_vecl.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_sym-nrrd-3d` | pass | 9/9 | n_sym.nrrd, doubled |
| `read/n_sym-nrrd-3d-kept` | pass | 3/3 | n_sym.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_mask-nrrd-3d` | pass | 9/9 | n_mask.nrrd, doubled |
| `read/n_mask-nrrd-3d-kept` | pass | 3/3 | n_mask.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_rgb-nrrd-3d` | pass | 9/9 | n_rgb.nrrd, doubled |
| `read/n_rgb-nrrd-3d-kept` | pass | 3/3 | n_rgb.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/v_asc-vtk-3d` | pass | 9/9 | v_asc.vtk, doubled |
| `read/v_asc-vtk-3d-kept` | pass | 3/3 | v_asc.vtk, normalized in place into an NRRD file with ITK's dictionary |
| `read/v_ascf-vtk-3d` | pass | 9/9 | v_ascf.vtk, doubled |
| `read/v_ascf-vtk-3d-kept` | pass | 3/3 | v_ascf.vtk, normalized in place into an NRRD file with ITK's dictionary |
| `read/v_vec-vtk-3d` | pass | 9/9 | v_vec.vtk, doubled |
| `read/v_vec-vtk-3d-kept` | pass | 3/3 | v_vec.vtk, normalized in place into an NRRD file with ITK's dictionary |
| `read/v_col-vtk-3d` | pass | 9/9 | v_col.vtk, doubled |
| `read/v_col-vtk-3d-kept` | pass | 3/3 | v_col.vtk, normalized in place into an NRRD file with ITK's dictionary |
| `read/v_ten-vtk-3d` | pass | 9/9 | v_ten.vtk, doubled |
| `read/v_ten-vtk-3d-kept` | pass | 3/3 | v_ten.vtk, normalized in place into an NRRD file with ITK's dictionary |
| `read/v_asct-vtk-3d` | pass | 9/9 | v_asct.vtk, doubled |
| `read/v_asct-vtk-3d-kept` | pass | 3/3 | v_asct.vtk, normalized in place into an NRRD file with ITK's dictionary |
| `read/v_nolut-vtk-3d` | pass | 9/9 | v_nolut.vtk, doubled |
| `read/v_nolut-vtk-3d-kept` | pass | 3/3 | v_nolut.vtk, normalized in place into an NRRD file with ITK's dictionary |
| `read/g_int-mgh-3d` | pass | 9/9 | g_int.mgh, doubled |
| `read/g_int-mgh-3d-kept` | pass | 3/3 | g_int.mgh, normalized in place into an NRRD file with ITK's dictionary |
| `read/g_tags-mgz-3d` | pass | 9/9 | g_tags.mgz, doubled |
| `read/g_tags-mgz-3d-kept` | pass | 3/3 | g_tags.mgz, normalized in place into an NRRD file with ITK's dictionary |
| `read/g_noras-mgh-3d` | pass | 9/9 | g_noras.mgh, doubled |
| `read/g_noras-mgh-3d-kept` | pass | 3/3 | g_noras.mgh, normalized in place into an NRRD file with ITK's dictionary |
| `read/g_frames-mgz-3d` | pass | 9/9 | g_frames.mgz, doubled |
| `read/g_frames-mgz-3d-kept` | pass | 3/3 | g_frames.mgz, normalized in place into an NRRD file with ITK's dictionary |
| `read/g_vec-mgz-3d` | pass | 9/9 | g_vec.mgz, doubled |
| `read/g_vec-mgz-3d-kept` | pass | 3/3 | g_vec.mgz, normalized in place into an NRRD file with ITK's dictionary |
| `read/c_be-mrc-3d` | pass | 9/9 | c_be.mrc, doubled |
| `read/c_be-mrc-3d-kept` | pass | 3/3 | c_be.mrc, normalized in place into an NRRD file with ITK's dictionary |
| `read/c_i8-mrc-3d` | pass | 9/9 | c_i8.mrc, doubled |
| `read/c_i8-mrc-3d-kept` | pass | 3/3 | c_i8.mrc, normalized in place into an NRRD file with ITK's dictionary |
| `read/c_u8-mrc-3d` | pass | 9/9 | c_u8.mrc, doubled |
| `read/c_u8-mrc-3d-kept` | pass | 3/3 | c_u8.mrc, normalized in place into an NRRD file with ITK's dictionary |
| `read/c_ext-mrc-3d` | pass | 9/9 | c_ext.mrc, doubled |
| `read/c_ext-mrc-3d-kept` | pass | 3/3 | c_ext.mrc, normalized in place into an NRRD file with ITK's dictionary |
| `read/c_cx-mrc-3d` | pass | 9/9 | c_cx.mrc, doubled |
| `read/c_cx-mrc-3d-kept` | pass | 3/3 | c_cx.mrc, normalized in place into an NRRD file with ITK's dictionary |
| `read/c_noext-bin-3d` | pass | 9/9 | c_noext.bin, doubled |
| `read/c_noext-bin-3d-kept` | pass | 3/3 | c_noext.bin, normalized in place into an NRRD file with ITK's dictionary |
| `read/p_8-pic-3d` | pass | 9/9 | p_8.pic, doubled |
| `read/p_8-pic-3d-kept` | pass | 3/3 | p_8.pic, normalized in place into an NRRD file with ITK's dictionary |
| `read/p_16-pic-3d` | pass | 9/9 | p_16.pic, doubled |
| `read/p_16-pic-3d-kept` | pass | 3/3 | p_16.pic, normalized in place into an NRRD file with ITK's dictionary |
| `read/p_notes-pic-3d` | pass | 9/9 | p_notes.pic, doubled |
| `read/p_notes-pic-3d-kept` | pass | 3/3 | p_notes.pic, normalized in place into an NRRD file with ITK's dictionary |
| `read/p_deep-pic-3d` | pass | 9/9 | p_deep.pic, doubled |
| `read/p_deep-pic-3d-kept` | pass | 3/3 | p_deep.pic, normalized in place into an NRRD file with ITK's dictionary |
| `read/p_after-pic-3d` | pass | 9/9 | p_after.pic, doubled |
| `read/p_after-pic-3d-kept` | pass | 3/3 | p_after.pic, normalized in place into an NRRD file with ITK's dictionary |
| `read/h_float-h5-3d` | pass | 9/9 | h_float.h5, doubled |
| `read/h_float-h5-3d-kept` | pass | 3/3 | h_float.h5, normalized in place into an NRRD file with ITK's dictionary |
| `read/h_vec-hdf5-3d` | pass | 9/9 | h_vec.hdf5, doubled |
| `read/h_vec-hdf5-3d-kept` | pass | 3/3 | h_vec.hdf5, normalized in place into an NRRD file with ITK's dictionary |
| `read/w_short-gipl-3d` | pass | 9/9 | w_short.gipl, doubled |
| `read/w_short-gipl-3d-kept` | pass | 3/3 | w_short.gipl, normalized in place into an NRRD file with ITK's dictionary |
| `read/w_float-gipl-3d` | pass | 9/9 | w_float.gipl, doubled |
| `read/w_float-gipl-3d-kept` | pass | 3/3 | w_float.gipl, normalized in place into an NRRD file with ITK's dictionary |
| `read/w_pack-gipl-gz-3d` | pass | 9/9 | w_pack.gipl.gz, doubled |
| `read/w_pack-gipl-gz-3d-kept` | pass | 3/3 | w_pack.gipl.gz, normalized in place into an NRRD file with ITK's dictionary |
| `read/w_a-spr-3d` | pass | 9/9 | w_a.spr, doubled |
| `read/w_a-spr-3d-kept` | pass | 3/3 | w_a.spr, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_multi-tif-3d` | pass | 9/9 | t_multi.tif, doubled |
| `read/t_multi-tif-3d-kept` | pass | 3/3 | t_multi.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/v_2-vtk-2d` | pass | 9/9 | v_2.vtk, doubled |
| `read/v_2-vtk-2d-kept` | pass | 3/3 | v_2.vtk, normalized in place into an NRRD file with ITK's dictionary |
| `read/p_flat-PIC-2d` | pass | 9/9 | p_flat.PIC, doubled |
| `read/p_flat-PIC-2d-kept` | pass | 3/3 | p_flat.PIC, normalized in place into an NRRD file with ITK's dictionary |
| `read/h_flat-hdf-2d` | pass | 9/9 | h_flat.hdf, doubled |
| `read/h_flat-hdf-2d-kept` | pass | 3/3 | h_flat.hdf, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_ras-nrrd-2d` | pass | 9/9 | n_ras.nrrd, doubled |
| `read/n_ras-nrrd-2d-kept` | pass | 3/3 | n_ras.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/g_int-mgh-2d` | pass | 9/9 | g_int.mgh, doubled |
| `read/g_int-mgh-2d-kept` | pass | 3/3 | g_int.mgh, normalized in place into an NRRD file with ITK's dictionary |
| `read/z_g8-png-2d` | pass | 9/9 | z_g8.png, doubled |
| `read/z_g8-png-2d-kept` | pass | 3/3 | z_g8.png, normalized in place into an NRRD file with ITK's dictionary |
| `read/z_rgb-png-2d` | pass | 9/9 | z_rgb.png, doubled |
| `read/z_rgb-png-2d-kept` | pass | 3/3 | z_rgb.png, normalized in place into an NRRD file with ITK's dictionary |
| `read/z_rgba-png-2d` | pass | 9/9 | z_rgba.png, doubled |
| `read/z_rgba-png-2d-kept` | pass | 3/3 | z_rgba.png, normalized in place into an NRRD file with ITK's dictionary |
| `read/z_1-png-2d` | pass | 9/9 | z_1.png, doubled |
| `read/z_1-png-2d-kept` | pass | 3/3 | z_1.png, normalized in place into an NRRD file with ITK's dictionary |
| `read/z_la-png-2d` | pass | 9/9 | z_la.png, doubled |
| `read/z_la-png-2d-kept` | pass | 3/3 | z_la.png, normalized in place into an NRRD file with ITK's dictionary |
| `read/z_pal-png-2d` | pass | 9/9 | z_pal.png, doubled |
| `read/z_pal-png-2d-kept` | pass | 3/3 | z_pal.png, normalized in place into an NRRD file with ITK's dictionary |
| `read/z_palt-png-2d` | pass | 9/9 | z_palt.png, doubled |
| `read/z_palt-png-2d-kept` | pass | 3/3 | z_palt.png, normalized in place into an NRRD file with ITK's dictionary |
| `read/z_g16-png-2d` | pass | 9/9 | z_g16.png, doubled |
| `read/z_g16-png-2d-kept` | pass | 3/3 | z_g16.png, normalized in place into an NRRD file with ITK's dictionary |
| `read/z_gt-png-2d` | pass | 9/9 | z_gt.png, doubled |
| `read/z_gt-png-2d-kept` | pass | 3/3 | z_gt.png, normalized in place into an NRRD file with ITK's dictionary |
| `read/z_sbit-png-2d` | pass | 9/9 | z_sbit.png, doubled |
| `read/z_sbit-png-2d-kept` | pass | 3/3 | z_sbit.png, normalized in place into an NRRD file with ITK's dictionary |
| `read/z_4-png-2d` | pass | 9/9 | z_4.png, doubled |
| `read/z_4-png-2d-kept` | pass | 3/3 | z_4.png, normalized in place into an NRRD file with ITK's dictionary |
| `read/z_il-png-2d` | pass | 9/9 | z_il.png, doubled |
| `read/z_il-png-2d-kept` | pass | 3/3 | z_il.png, normalized in place into an NRRD file with ITK's dictionary |
| `read/b_8-bmp-2d` | pass | 9/9 | b_8.bmp, doubled |
| `read/b_8-bmp-2d-kept` | pass | 3/3 | b_8.bmp, normalized in place into an NRRD file with ITK's dictionary |
| `read/b_24-bmp-2d` | pass | 9/9 | b_24.bmp, doubled |
| `read/b_24-bmp-2d-kept` | pass | 3/3 | b_24.bmp, normalized in place into an NRRD file with ITK's dictionary |
| `read/b_32-bmp-2d` | pass | 9/9 | b_32.bmp, doubled |
| `read/b_32-bmp-2d-kept` | pass | 3/3 | b_32.bmp, normalized in place into an NRRD file with ITK's dictionary |
| `read/b_pal-bmp-2d` | pass | 9/9 | b_pal.bmp, doubled |
| `read/b_pal-bmp-2d-kept` | pass | 3/3 | b_pal.bmp, normalized in place into an NRRD file with ITK's dictionary |
| `read/b_top-bmp-2d` | pass | 9/9 | b_top.bmp, doubled |
| `read/b_top-bmp-2d-kept` | pass | 3/3 | b_top.bmp, normalized in place into an NRRD file with ITK's dictionary |
| `read/b_rle-bmp-2d` | pass | 9/9 | b_rle.bmp, doubled |
| `read/b_rle-bmp-2d-kept` | pass | 3/3 | b_rle.bmp, normalized in place into an NRRD file with ITK's dictionary |
| `read/j_base-jpg-2d` | pass | 9/9 | j_base.jpg, doubled |
| `read/j_base-jpg-2d-kept` | pass | 3/3 | j_base.jpg, normalized in place into an NRRD file with ITK's dictionary |
| `read/j_prog-jpg-2d` | pass | 9/9 | j_prog.jpg, doubled |
| `read/j_prog-jpg-2d-kept` | pass | 3/3 | j_prog.jpg, normalized in place into an NRRD file with ITK's dictionary |
| `read/j_big-jpg-2d` | pass | 9/9 | j_big.jpg, doubled |
| `read/j_big-jpg-2d-kept` | pass | 3/3 | j_big.jpg, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_s_raw-tif-2d` | pass | 9/9 | t_s_raw.tif, doubled |
| `read/t_s_raw-tif-2d-kept` | pass | 3/3 | t_s_raw.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_s_lzw-tif-2d` | pass | 9/9 | t_s_lzw.tif, doubled |
| `read/t_s_lzw-tif-2d-kept` | pass | 3/3 | t_s_lzw.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_s_def-tif-2d` | pass | 9/9 | t_s_def.tif, doubled |
| `read/t_s_def-tif-2d-kept` | pass | 3/3 | t_s_def.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_s_pb-tif-2d` | pass | 9/9 | t_s_pb.tif, doubled |
| `read/t_s_pb-tif-2d-kept` | pass | 3/3 | t_s_pb.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_rgb_raw-tif-2d` | pass | 9/9 | t_rgb_raw.tif, doubled |
| `read/t_rgb_raw-tif-2d-kept` | pass | 3/3 | t_rgb_raw.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_rgb_lzw-tif-2d` | pass | 9/9 | t_rgb_lzw.tif, doubled |
| `read/t_rgb_lzw-tif-2d-kept` | pass | 3/3 | t_rgb_lzw.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_rgb_def-tif-2d` | pass | 9/9 | t_rgb_def.tif, doubled |
| `read/t_rgb_def-tif-2d-kept` | pass | 3/3 | t_rgb_def.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_rgb_pb-tif-2d` | pass | 9/9 | t_rgb_pb.tif, doubled |
| `read/t_rgb_pb-tif-2d-kept` | pass | 3/3 | t_rgb_pb.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_pred-tif-2d` | pass | 9/9 | t_pred.tif, doubled |
| `read/t_pred-tif-2d-kept` | pass | 3/3 | t_pred.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_predc-tif-2d` | pass | 9/9 | t_predc.tif, doubled |
| `read/t_predc-tif-2d-kept` | pass | 3/3 | t_predc.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_rgba-tif-2d` | pass | 9/9 | t_rgba.tif, doubled |
| `read/t_rgba-tif-2d-kept` | pass | 3/3 | t_rgba.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_la-tif-2d` | pass | 9/9 | t_la.tif, doubled |
| `read/t_la-tif-2d-kept` | pass | 3/3 | t_la.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_pal-tif-2d` | pass | 9/9 | t_pal.tif, doubled |
| `read/t_pal-tif-2d-kept` | pass | 3/3 | t_pal.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_name-tif-2d` | pass | 9/9 | t_name.tif, doubled |
| `read/t_name-tif-2d-kept` | pass | 3/3 | t_name.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_u16-tif-2d` | pass | 9/9 | t_u16.tif, doubled |
| `read/t_u16-tif-2d-kept` | pass | 3/3 | t_u16.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_f32-tif-2d` | pass | 9/9 | t_f32.tif, doubled |
| `read/t_f32-tif-2d-kept` | pass | 3/3 | t_f32.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_be-tif-2d` | pass | 9/9 | t_be.tif, doubled |
| `read/t_be-tif-2d-kept` | pass | 3/3 | t_be.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_bes-tif-2d` | pass | 9/9 | t_bes.tif, doubled |
| `read/t_bes-tif-2d-kept` | pass | 3/3 | t_bes.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_bef-tif-2d` | pass | 9/9 | t_bef.tif, doubled |
| `read/t_bef-tif-2d-kept` | pass | 3/3 | t_bef.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_bot-tif-2d` | pass | 9/9 | t_bot.tif, doubled |
| `read/t_bot-tif-2d-kept` | pass | 3/3 | t_bot.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/t_white-tif-2d` | pass | 9/9 | t_white.tif, doubled |
| `read/t_white-tif-2d-kept` | pass | 3/3 | t_white.tif, normalized in place into an NRRD file with ITK's dictionary |
| `read/m_4-mha-4d` | pass | 9/9 | m_4.mha, doubled |
| `read/m_4-mha-4d-kept` | pass | 3/3 | m_4.mha, normalized in place into an NRRD file with ITK's dictionary |
| `read/n_4-nrrd-4d` | pass | 9/9 | n_4.nrrd, doubled |
| `read/n_4-nrrd-4d-kept` | pass | 3/3 | n_4.nrrd, normalized in place into an NRRD file with ITK's dictionary |
| `read/h_series-h5-4d` | pass | 9/9 | h_series.h5, doubled |
| `read/h_series-h5-4d-kept` | pass | 3/3 | h_series.h5, normalized in place into an NRRD file with ITK's dictionary |
| `read/m_bad-mha-3d` | both-error | 1/1 | m_bad.mha, doubled |
| `read/m_noorder-mha-3d` | both-error | 1/1 | m_noorder.mha, doubled |
| `read/m_short-mha-3d` | both-error | 1/1 | m_short.mha, doubled |
| `read/n_noend-nrrd-3d` | both-error | 1/1 | n_noend.nrrd, doubled |
| `read/n_dup-nrrd-3d` | both-error | 1/1 | n_dup.nrrd, doubled |
| `read/n_bz-nrrd-3d` | both-error | 1/1 | n_bz.nrrd, doubled |
| `read/h_be-h5-3d` | both-error | 1/1 | h_be.h5, doubled |
| `read/h_other-h5-3d` | both-error | 1/1 | h_other.h5, doubled |
| `read/z_trunc-png-2d` | both-error | 1/1 | z_trunc.png, doubled |
| `read/t_cut-tif-2d` | both-error | 1/1 | t_cut.tif, doubled |
| `read/w_cut-gipl-3d` | pass | 8/8 | w_cut.gipl, doubled |
| `read/v_short-vtk-3d` | pass | 8/8 | v_short.vtk, doubled |
| `programs/ThresholdImage` | pass | 3/3 | ThresholdImage on files of ITK's other formats |
| `programs/MultiplyImages` | pass | 3/3 | MultiplyImages on files of ITK's other formats |
| `programs/SmoothImage` | pass | 3/3 | SmoothImage on files of ITK's other formats |
| `programs/ResampleImage` | pass | 3/3 | ResampleImage on files of ITK's other formats |
| `programs/ResampleImageBySpacing` | pass | 3/3 | ResampleImageBySpacing on files of ITK's other formats |
| `programs/antsApplyTransforms` | pass | 3/3 | antsApplyTransforms on files of ITK's other formats |
| `programs/Atropos` | pass | 3/3 | Atropos on files of ITK's other formats |
| `programs/antsAffineInitializer` | pass | 3/3 | antsAffineInitializer on files of ITK's other formats |
| `programs/antsRegistration` | pass | 3/3 | antsRegistration on files of ITK's other formats |
| `fields/m_vec-mha` | pass | 9/9 | m_vec.mha as the displacement field of -t |
| `fields/n_vec-nrrd` | pass | 9/9 | n_vec.nrrd as the displacement field of -t |
| `fields/v_vec-vtk` | pass | 9/9 | v_vec.vtk as the displacement field of -t |
| `fields/h_vec-hdf5` | both-error | 1/1 | h_vec.hdf5 as the displacement field of -t |
| `fields/written-mha` | pass | 3/3 | the chain's displacement field as .mha |
| `fields/written-hdf` | pass | 3/3 | the chain's displacement field as .hdf |
| `fields/xfm-read` | both-error | 1/1 | a MINC transform (.xfm): ANTs' build has no reader of it |
| `fields/xfm-written` | both-error | 1/1 | a displacement field as .xfm: ANTs' build has no writer of it |
