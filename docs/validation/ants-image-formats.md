# Parity: ITK's image formats

**2 case(s) fail.** 1631 cases on the `standard` tier: 1497 pass, 131 rejected by both, 1 expected divergences, 2 failures.

- **Validated:** `larmorx ants ...` / `lx.ants` on every image format (crates larmorx-io's `itk_image` and larmorx-ants)
- **Reference:** ITK's image formats from ANTs v2.6.5 (fdce4d2f84) on ITK v5.4.5 (f51594ad88), x86_64-conda-linux-gnu-g++ (conda-forge gcc 14.3.0-20) 14.3.0, the binary built by `scripts/build_ants_oracle.sh`
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-25 on Linux x86_64, with `python -m larmorx_validation parity ants-image-formats --tier standard`
- **Original programs:** 1647 runs: 989 from the oracle cache, 658 run (144 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Bit-identical: 864 of 864 passing cases** produce exactly the values ANTs writes; 864 of 864 also write exactly its header bytes.
Values not compared, as ANTs' depend on memory it never wrote (larmorx reproduces the rest: exit code, header, type, shape, affine): `read/w_cut-gipl-3d`, `read/v_short-vtk-3d`, `dicom/bits_rest`, `dicom/dark_u32`, `dicom/too_few`, `jpeg2000/shifted`, `jpeg2000/shifted_tiles`, `jpeg2000/stretched-j2k`, `jpeg2000/rgb16-j2k`, `tiff/ycc42-20x34-strips`, `tiff/ycc42-20x34-strips-channels`, `tiff/ycc21-21x35-tiles`, `tiff/ycc21-21x35-tiles-channels`.
- **D13 fix pass** (larmorx's default, `upstream_defects="fix"`; the comparison above runs `reproduce`): the corrections met
  - ANTS-06: 8 case(s) named it, 0 with changed values (largest difference 0), 7 with other changes (content of o.dcm): `dicom-written/slice-wide-type-0`, `dicom-written/volume-type-0`, `dicom-written/slice-wide-type-1`, `dicom-written/slice-wide-type-2`, `dicom-written/slice-wide-type-3`, `dicom-written/slice-huge-type-4`, `dicom-written/slice-wide-type-5`, `dicom-written/slice-huge-type-5`
  - ANTS-13: 3 case(s) named it, 0 with changed values (largest difference 0), 3 with other changes (content of o.mnc; content of o.nrrd): `dicom/slope_negative-kept`, `minc/u4_scaled-kept-nrrd`, `minc/u4_scaled-kept-mnc`
  - ANTS-32: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (content of o.mgz): `programs/ResampleImageBySpacing`
  - ANTS-54: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs not written): `programs/antsAffineInitializer`
  - ITK-02: 24 case(s) named it, 6 with changed values (largest difference 1.39e+09), 18 with other changes (content of o.mnc; content of o.nrrd; exit N -> N; header quatern_b, quatern_c, quatern_d, srow_x, srow_y; outputs written): `read/g_frames-mgz-3d`, `read/g_frames-mgz-3d-kept`, `read/g_vec-mgz-3d`, `read/g_vec-mgz-3d-kept`, `minc/time`, `minc/time-kept-nrrd`, `minc/time-kept-mnc`, `minc/time_back` …
  - ITK-124: 303 case(s) named it, 0 with changed values (largest difference 0), 295 with other changes (exit N -> N; outputs not written): `read/m_vec-mha-3d`, `read/m_vec-mha-3d-kept`, `read/n_vec-nrrd-3d`, `read/n_vec-nrrd-3d-kept`, `read/n_vecl-nrrd-3d`, `read/n_vecl-nrrd-3d-kept`, `read/n_sym-nrrd-3d`, `read/n_sym-nrrd-3d-kept` …
  - ITK-129: 4 case(s) named it, 0 with changed values (largest difference 0), 4 with other changes (exit N -> N; outputs not written): `write/spr-uchar-2d`, `write/spr-uchar-3d`, `types/spr-uchar`, `programs/Atropos`
  - ITK-132: 4 case(s) named it, 2 with changed values (largest difference 5.31), 2 with other changes (content of o.nrrd): `read/g_frames-mgz-3d`, `read/g_frames-mgz-3d-kept`, `read/g_vec-mgz-3d`, `read/g_vec-mgz-3d-kept`
  - ITK-134: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs written): `types/gipl-int`
  - ITK-135: 63 case(s) named it, 0 with changed values (largest difference 0), 3 with other changes (content of o.jpg; content of o.lsm; exit N -> N; outputs written): `write/vtk-2d`, `write/vtk-3d`, `write/vtk-kept`, `write/vtk-uchar-2d`, `write/vtk-uchar-3d`, `write/gipl-2d`, `write/gipl-3d`, `write/gipl-kept` …
  - ITK-136: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (exit N -> N; outputs not written): `read/w_cut-gipl-3d`, `read/v_short-vtk-3d`
  - ITK-138: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (content of o.jpg): `write/jpg-uchar-2d`
  - ITK-140: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs written): `tiff/u32-tiles`
  - ITK-142: 14 case(s) named it, 13 with changed values (largest difference inf), 7 with other changes (content of o.nrrd; header dim, intent_code): `read/t_la-tif-2d`, `read/t_la-tif-2d-kept`, `tiff/la0-tiles`, `tiff/la0-tiles-channels`, `tiff/la0-planes`, `tiff/la0-planes-channels`, `tiff/la1-tiles`, `tiff/la1-tiles-channels` …
  - ITK-143: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (content of o.lsm): `write/lsm-uchar-2d`
  - ITK-145: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (content of o.nrrd; header pixdim, srow_x, srow_y): `read/p_after-pic-3d`, `read/p_after-pic-3d-kept`
  - ITK-146: 8 case(s) named it, 0 with changed values (largest difference 0), 8 with other changes (exit N -> N; outputs not written): `write/png-uchar-3d`, `write/lsm-uchar-4d`, `jpeg2000/write-jp2-3d`, `jpeg2000/write-jp2-4d`, `jpeg2000/write-jp2-colours`, `jpeg2000/write-j2k-3d`, `jpeg2000/write-j2k-4d`, `jpeg2000/write-j2k-colours`
  - ITK-147: 11 case(s) named it, 3 with changed values (largest difference inf), 6 with other changes (exit N -> N; header dim; outputs written): `jpeg2000/shifted`, `jpeg2000/shifted_tiles`, `jpeg2000/stretched-j2k`, `jpeg2000/rgb_lrcp`, `jpeg2000/rgb_rlcp`, `jpeg2000/rgb_rpcl`, `jpeg2000/rgb_pcrl`, `jpeg2000/rgb_cprl` …
  - ITK-148: 3 case(s) named it, 0 with changed values (largest difference 0), 3 with other changes (exit N -> N; outputs not written): `dicom/cut`, `dicom/cut-kept`, `dicom/too_few`
  - ITK-149: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs written): `dicom/ct_positive`
  - ITK-150: 1 case(s) named it, 1 with changed values (largest difference 8.59e+09): `dicom/dark_u32`
  - ITK-151: 3 case(s) named it, 1 with changed values (largest difference 8.19e+03), 2 with other changes (content of o.nrrd; exit N -> N; outputs written): `dicom/i12`, `dicom/i12-kept`, `dicom/i12_padded`
  - ITK-152: 1 case(s) named it, 1 with changed values (largest difference 510): `dicom/bits_rest`
  - ITK-153: 4 case(s) named it, 0 with changed values (largest difference 0), 4 with other changes (exit N -> N; outputs written): `dicom/i12_padded`, `dicom/i24in32`, `dicom/u12_padded`, `dicom/u24in32`
  - ITK-154: 3 case(s) named it, 1 with changed values (largest difference 5.88e+04), 2 with other changes (exit N -> N; outputs not written): `dicom/rle_rgb16`, `dicom/rle_rgb16-kept`, `dicom/rle_rgb16-channels`
  - ITK-155: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (exit N -> N; outputs written): `dicom/jpeg_frames_split`, `dicom/jpeg_split`
  - ITK-156: 13 case(s) named it, 4 with changed values (largest difference 1.39e+09), 9 with other changes (content of o.mnc; content of o.nrrd; exit N -> N; outputs written): `minc/time`, `minc/time-kept-nrrd`, `minc/time-kept-mnc`, `minc/time_back`, `minc/time_back-kept-nrrd`, `minc/time_back-kept-mnc`, `minc/time_last`, `minc/time_last-kept-nrrd` …
  - ITK-157: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs written): `minc/notes_new`
  - ITK-158: 18 case(s) named it, 3 with changed values (largest difference 1.73e+04), 16 with other changes (exit N -> N; header pixdim, quatern_b, quatern_c, quatern_d, qoffset_x, qoffset_y, qoffset_z, srow_x, srow_y, srow_z; outputs written): `scanners/br-slices-kept`, `scanners/br-volumes-kept`, `scanners/br-echoes-kept`, `scanners/br-frames-kept`, `scanners/br-float-kept`, `scanners/br-big-kept`, `scanners/br-bytes-kept`, `scanners/br-unsigned-kept` …
  - ITK-159: 5 case(s) named it, 2 with changed values (largest difference 1.31e+05), 3 with other changes (exit N -> N; outputs not written): `jpeg2000/signed`, `jpeg2000/signed16-j2k`, `jpeg2000/rgb16-j2k`, `jpeg2000/write-jp2-float`, `jpeg2000/write-j2k-float`
  - ITK-164: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs not written): `dicom-written/series`
  - ITK-165: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (content of o.dcm): `dicom-written/las`, `dicom-written/oblique-las`
  - ITK-166: 2 case(s) named it, 0 with changed values (largest difference 0), 2 with other changes (exit N -> N; outputs written): `dicom-written/tiny`, `dicom-written/column`
  - ITK-167: 4 case(s) named it, 0 with changed values (largest difference 0), 4 with other changes (content of o.dcm): `dicom-written/slice-wide-type-4`, `dicom-written/slice-huge-type-4`, `dicom-written/slice-wide-type-5`, `dicom-written/slice-huge-type-5`
  - ITK-171: 252 case(s) named it, 159 with changed values (largest difference inf), 186 with other changes (exit N -> N; header dim; header dim, intent_code; outputs not written; outputs written): `tiff/g8-tiles`, `tiff/g16-tiles`, `tiff/rgb-tiles`, `tiff/rgb-tiles-channels`, `tiff/rgb16-tiles`, `tiff/rgb16-tiles-channels`, `tiff/g8-tiles-zip`, `tiff/g16-tiles-zip` …
  - ITK-172: 17 case(s) named it, 7 with changed values (largest difference inf), 14 with other changes (exit N -> N; header dim; outputs not written): `tiff/ycc44-21x35-tiles`, `tiff/ycc44-21x35-tiles-channels`, `tiff/ycc44-20x34-tiles`, `tiff/ycc44-20x34-tiles-channels`, `tiff/ycc42-21x35-tiles`, `tiff/ycc42-21x35-tiles-channels`, `tiff/ycc42-20x34-strips`, `tiff/ycc42-20x34-strips-channels` …
  - ITK-173: 3 case(s) named it, 1 with changed values (largest difference 141), 2 with other changes (exit N -> N; outputs not written): `dicom/ls_rgb0_frames`, `dicom/ls_rgb0_frames-kept`, `dicom/ls_rgb0_frames-channels`
  - ITK-175: 4 case(s) named it, 4 with changed values (largest difference inf), 2 with other changes (header dim, intent_code): `tiff/words`, `tiff/words-channels`, `tiff/words-be`, `tiff/words-be-channels`
  - ITK-176: 2 case(s) named it, 2 with changed values (largest difference 366): `tiff/packed-across`, `tiff/packed-across-channels`
- **Corrections against a result known independently** (D13 correction: the known result): 29 of 31 cases give exactly it: `dicom-written/las` (read by ANTs: 100% of the voxels inside, 3.5e-07 voxels off at most); `dicom-written/oblique-las` (read by ANTs: 100% of the voxels inside, 6.8e-07 voxels off at most); `dicom-written/tiny` (read by ANTs: 100% of the voxels inside, 0.0e+00 voxels off at most); `dicom-written/column` (read by ANTs: 100% of the voxels inside, 0.0e+00 voxels off at most); `dicom-written/slice-wide-type-0` (read by ANTs: 0 off at most (char)); `dicom-written/slice-wide-type-1` (read by ANTs: 0 off at most (unsigned char)); `dicom-written/slice-wide-type-2` (read by ANTs: 0 off at most (short)); `dicom-written/slice-wide-type-3` (read by ANTs: 0 off at most (unsigned short)); `dicom-written/slice-wide-type-4` (read by ANTs: 0 off at most (int)); `dicom-written/slice-huge-type-4` (read by ANTs: 0 off at most (int)); `dicom-written/slice-wide-type-5` (read by ANTs: 0 off at most (unsigned int)); `dicom-written/slice-huge-type-5` (read by ANTs: 0 off at most (unsigned int)); `tiff/g8-tiles` (0 of 735 values differ from the file's); `tiff/g16-tiles` (0 of 735 values differ from the file's); `tiff/g8-tiles-zip` (0 of 735 values differ from the file's); `tiff/g16-tiles-zip` (0 of 735 values differ from the file's); `tiff/g8-tiles-pred` (0 of 735 values differ from the file's); `tiff/g16-tiles-pred` (0 of 735 values differ from the file's); `tiff/g8-tiles-be` (0 of 735 values differ from the file's); `tiff/g16-tiles-be` (0 of 735 values differ from the file's); `tiff/g8-tiles-wide` (0 of 735 values differ from the file's); `tiff/g16-tiles-wide` (0 of 735 values differ from the file's); `tiff/f32-tiles` (0 of 735 values differ from the file's); `tiff/u32-tiles` (0 of 735 values differ from the file's); `tiff/f32-pred3-tiles` (0 of 735 values differ from the file's); `tiff/g8-turned2` (0 of 735 values differ from the file's); `tiff/g8-turned3` (0 of 735 values differ from the file's); `tiff/packed-across` (0 of 735 values differ from the file's); `tiff/packed-across-channels` (735 of 735 values differ from the file's); `tiff/big-tiles` (0 of 735 values differ from the file's); `tiff/big-tiles-channels` (735 of 735 values differ from the file's)

| Category | Cases | Pass | Both error | Expected divergence | Bit-identical | Most values differing |
|---|---|---|---|---|---|---|
| components | 16 | 16 | 0 | 0 | 0 | – |
| dicom | 451 | 431 | 20 | 0 | 233 | 0 |
| dicom-written | 32 | 22 | 10 | 0 | 0 | – |
| difftest | 1 | 1 | 0 | 0 | 0 | – |
| fields | 8 | 5 | 3 | 0 | 3 | 0 |
| jpeg | 86 | 85 | 1 | 0 | 85 | 0 |
| jpeg2000 | 98 | 79 | 18 | 1 | 65 | 0 |
| minc | 170 | 156 | 14 | 0 | 51 | 0 |
| programs | 9 | 9 | 0 | 0 | 0 | – |
| read | 228 | 218 | 10 | 0 | 108 | 0 |
| scanners | 80 | 54 | 26 | 0 | 46 | 0 |
| tiff | 293 | 277 | 14 | 0 | 273 | 0 |
| types | 55 | 47 | 8 | 0 | 0 | – |
| write | 104 | 97 | 7 | 0 | 0 | – |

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
| components | 16 | 16 | 0 | 0 | 0 |
| dicom | 451 | 431 | 20 | 0 | 0 |
| dicom-written | 32 | 22 | 10 | 0 | 0 |
| difftest | 1 | 1 | 0 | 0 | 0 |
| fields | 8 | 5 | 3 | 0 | 0 |
| jpeg | 86 | 85 | 1 | 0 | 0 |
| jpeg2000 | 98 | 79 | 18 | 1 | 0 |
| minc | 170 | 156 | 14 | 0 | 0 |
| programs | 9 | 9 | 0 | 0 | 0 |
| read | 228 | 218 | 10 | 0 | 0 |
| scanners | 80 | 54 | 26 | 0 | 0 |
| tiff | 293 | 277 | 14 | 0 | 2 |
| types | 55 | 47 | 8 | 0 | 0 |
| write | 104 | 97 | 7 | 0 | 0 |

## Failures

### `tiff/packed-across-channels`

TIFF file packed-across, its colours as channels

- **D13 correction: the known result** (against the known correct result = 735, threshold the known result): 735 of 735 values differ from the file's

### `tiff/big-tiles-channels`

TIFF file big-tiles, its colours as channels

- **D13 correction: the known result** (against the known correct result = 735, threshold the known result): 735 of 735 values differ from the file's

## Expected divergences

| Case | Reason |
|---|---|
| `jpeg2000/halves` | ITK-147: colours at half the size are read out of the memory beside them |

## Rejected by both

| Case | What it tests | Errors |
|---|---|---|
| `write/png-3d` | 32-bit floats in 3D as .png | ANTs killed by signal 6: PNG supports unsigned char and unsigned short; larmorx exit 1: larmorx: cannot write '<tmp>/larmorx/o.png': ITK ERROR: PNGImageIO: PNG… |
| `write/jpg-3d` | 32-bit floats in 3D as .jpg | ANTs killed by signal 6: ITK ERROR: JPEGImageIO(0x617aecde60e0): JPEG Writer can only write 2-dimensional images; larmorx exit 1: larmorx: cannot write '<tmp>/… |
| `write/jpg-uchar-3d` | 8-bit integers in 3D as .jpg | ANTs killed by signal 6: ITK ERROR: JPEGImageIO(0x65534ef55060): JPEG Writer can only write 2-dimensional images; larmorx exit 1: larmorx: cannot write '<tmp>/… |
| `write/bmp-3d` | 32-bit floats in 3D as .bmp | ANTs killed by signal 6: ITK ERROR: BMPImageIO(0x582e6581a9a0): BMPImageIO cannot write images with a dimension != 2; larmorx exit 1: larmorx: cannot write '<t… |
| `write/bmp-uchar-3d` | 8-bit integers in 3D as .bmp | ANTs killed by signal 6: ITK ERROR: BMPImageIO(0x64758f21f3c0): BMPImageIO cannot write images with a dimension != 2; larmorx exit 1: larmorx: cannot write '<t… |
| `write/lsm-3d` | 32-bit floats in 3D as .lsm | ANTs killed by signal 6: ITK ERROR: LSMImageIO(0x61882571e590): TIFF supports unsigned char and unsigned short; larmorx exit 1: larmorx: cannot write '<tmp>/la… |
| `write/pic-3d` | 32-bit floats in 3D as .pic | ANTs killed by signal 6: ITK ERROR: BioRadImageIO(0x5981199d64e0): Component type not supported.; larmorx exit 1: larmorx: cannot write '<tmp>/larmorx/o.pic': … |
| `types/gipl-int` | -u int as .gipl | ANTs exit 1: ; larmorx exit 1: larmorx: upstream defect ITK-134 (ITK) reproduced: the 32-bit integers of '<tmp>/larmorx/o.gipl' are not written, as in ITK [LAR… |
| `types/mgz-char` | -u char as .mgz | ANTs exit 1: ; larmorx exit 1: larmorx: antsApplyTransforms: ITK ERROR: MGHImageIO: MGHImageIO supports unsigned char, int, float and short |
| `types/mgz-double` | -u double as .mgz | ANTs exit 1: ; larmorx exit 1: larmorx: antsApplyTransforms: ITK ERROR: MGHImageIO: MGHImageIO supports unsigned char, int, float and short |
| `types/mrc-char` | -u char as .mrc | ANTs exit 1: ; larmorx exit 1: Supported pixel types include unsigned byte, unsigned short, short, float, rgb unsigned char, float complex |
| `types/mrc-int` | -u int as .mrc | ANTs exit 1: ; larmorx exit 1: Supported pixel types include unsigned byte, unsigned short, short, float, rgb unsigned char, float complex |
| `types/mrc-double` | -u double as .mrc | ANTs exit 1: ; larmorx exit 1: Supported pixel types include unsigned byte, unsigned short, short, float, rgb unsigned char, float complex |
| `types/tif-int` | -u int as .tif | ANTs exit 1: ; larmorx exit 1: larmorx: antsApplyTransforms: ITK ERROR: TIFFImageIO: TIFF supports unsigned/signed char, unsigned/signed short, and float |
| `types/tif-double` | -u double as .tif | ANTs exit 1: ; larmorx exit 1: larmorx: antsApplyTransforms: ITK ERROR: TIFFImageIO: TIFF supports unsigned/signed char, unsigned/signed short, and float |
| `read/m_bad-mha-3d` | m_bad.mha, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/m_bad.mha; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-1mhr_zoi/m_bad.mha' (ANT… |
| `read/m_noorder-mha-3d` | m_noorder.mha, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/m_noorder.mha; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/m_noorder.m… |
| `read/m_short-mha-3d` | m_short.mha, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/m_short.mha; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-zqcf0n4t/m_short.mha' … |
| `read/n_noend-nrrd-3d` | n_noend.nrrd, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/n_noend.nrrd; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-hmcnenly/n_noend.nrrd… |
| `read/n_dup-nrrd-3d` | n_dup.nrrd, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/n_dup.nrrd; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-hmcnenly/n_dup.nrrd' (A… |
| `read/n_bz-nrrd-3d` | n_bz.nrrd, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/n_bz.nrrd; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-zqcf0n4t/n_bz.nrrd' (ANT… |
| `read/h_be-h5-3d` | h_be.h5, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/h_be.h5; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-1mhr_zoi/h_be.h5' (ANTs cr… |
| `read/h_other-h5-3d` | h_other.h5, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/h_other.h5 is not recognized as a supported image format .; larmorx exit 1: larmorx: cannot read im… |
| `read/z_trunc-png-2d` | z_trunc.png, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/z_trunc.png; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-hmcnenly/z_trunc.png' … |
| `read/t_cut-tif-2d` | t_cut.tif, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/t_cut.tif; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-zqcf0n4t/t_cut.tif' (ANT… |
| `dicom/ls_cut` | DICOM file ls_cut, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/d_ls_cut.dcm; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-hmcnenly/d_ls_cut.dcm… |
| `dicom/at_unknown` | DICOM file at_unknown, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/d_at_unknown.dcm is not recognized as a supported image format .; larmorx exit 1: larmorx: cannot r… |
| `dicom/at_waveform` | DICOM file at_waveform, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/d_at_waveform.dcm is not recognized as a supported image format .; larmorx exit 1: larmorx: cannot … |
| `dicom/ct_positive` | DICOM file ct_positive, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/d_ct_positive.dcm; larmorx exit 1: larmorx: upstream defect ITK-149 (ITK) reproduced: '/tmp/lx-itk-… |
| `dicom/cut_header` | DICOM file cut_header, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/d_cut_header.dcm is not recognized as a supported image format .; larmorx exit 1: larmorx: cannot r… |
| `dicom/i12_padded` | DICOM file i12_padded, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/d_i12_padded.dcm; larmorx exit 1: larmorx: upstream defect ITK-153 (ITK) reproduced: '/tmp/lx-itk-f… |
| `dicom/i24in32` | DICOM file i24in32, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/d_i24in32.dcm; larmorx exit 1: larmorx: upstream defect ITK-153 (ITK) reproduced: '/tmp/lx-itk-form… |
| `dicom/jpeg_cut` | DICOM file jpeg_cut, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/d_jpeg_cut.dcm; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/d_jpeg_cut… |
| `dicom/jpeg_frames_split` | DICOM file jpeg_frames_split, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/d_jpeg_frames_split.dcm; larmorx exit 1: larmorx: upstream defect ITK-155 (ITK) reproduced: '/tmp/l… |
| `dicom/jpeg_missing` | DICOM file jpeg_missing, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/d_jpeg_missing.dcm; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/d_jpeg… |
| `dicom/jpeg_split` | DICOM file jpeg_split, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/d_jpeg_split.dcm; larmorx exit 1: larmorx: upstream defect ITK-155 (ITK) reproduced: '/tmp/lx-itk-f… |
| `dicom/no_bits` | DICOM file no_bits, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/d_no_bits.dcm is not recognized as a supported image format .; larmorx exit 1: larmorx: cannot read… |
| `dicom/no_syntax` | DICOM file no_syntax, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/d_no_syntax.dcm is not recognized as a supported image format .; larmorx exit 1: larmorx: cannot re… |
| `dicom/nopreamble_explicit` | DICOM file nopreamble_explicit, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/d_nopreamble_explicit.dcm is not recognized as a supported image format .; larmorx exit 1: larmorx:… |
| `dicom/nopreamble_implicit` | DICOM file nopreamble_implicit, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/d_nopreamble_implicit.dcm is not recognized as a supported image format .; larmorx exit 1: larmorx:… |
| `dicom/rle_broken` | DICOM file rle_broken, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/d_rle_broken.dcm; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/d_rle_br… |
| `dicom/rle_missing` | DICOM file rle_missing, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/d_rle_missing.dcm; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-zqcf0n4t/d_rle_m… |
| `dicom/u12_padded` | DICOM file u12_padded, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/d_u12_padded.dcm; larmorx exit 1: larmorx: upstream defect ITK-153 (ITK) reproduced: '/tmp/lx-itk-f… |
| `dicom/u24in32` | DICOM file u24in32, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/d_u24in32.dcm; larmorx exit 1: larmorx: upstream defect ITK-153 (ITK) reproduced: '/tmp/lx-itk-form… |
| `dicom/u64` | DICOM file u64, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/d_u64.dcm is not recognized as a supported image format .; larmorx exit 1: larmorx: cannot read ima… |
| `dicom-written/tiny` | noise in a few voxels: ANTs crashes (ITK-166) | ANTs killed by signal 6: malloc(): unaligned tcache chunk detected; larmorx exit 1: larmorx: upstream defect ITK-166 (ITK) reproduced: '<tmp>/larmorx/o.dcm': t… |
| `dicom-written/column` | slices of one column: refused (ITK-166) | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-166 (ITK) reproduced: '<tmp>/larmorx/o.dcm': the code of so small a picture has no roo… |
| `dicom-written/volume-type-0` | a volume of char: bytes and words without a sign only | ANTs killed by signal 6: ITK ERROR: GDCMImageIO(0x58cf22f18bf0): DICOM does not support this component type; larmorx exit 1: larmorx: upstream defect ANTS-06 (… |
| `dicom-written/volume-type-2` | a volume of short: bytes and words without a sign only | ANTs killed by signal 6: ITK ERROR: GDCMImageIO(0x5719af5dabf0): DICOM does not support this component type; larmorx exit 1: larmorx: cannot write '<tmp>/larmo… |
| `dicom-written/volume-type-4` | a volume of int: bytes and words without a sign only | ANTs killed by signal 6: ITK ERROR: GDCMImageIO(0x64143f245bf0): DICOM does not support this component type; larmorx exit 1: larmorx: cannot write '<tmp>/larmo… |
| `dicom-written/volume-type-5` | a volume of unsigned int: bytes and words without a sign only | ANTs killed by signal 6: ITK ERROR: GDCMImageIO(0x5ec7c3a79bf0): DICOM does not support this component type; larmorx exit 1: larmorx: cannot write '<tmp>/larmo… |
| `dicom-written/slice-wide-type-6` | a slice of float | ANTs killed by signal 6: ITK ERROR: GDCMImageIO(0x6022610790f0): A Floating point buffer was passed but the stored pixel type was not specified.This is current… |
| `dicom-written/volume-type-6` | a volume of float: bytes and words without a sign only | ANTs killed by signal 6: ITK ERROR: GDCMImageIO(0x5865337d8bf0): A Floating point buffer was passed but the stored pixel type was not specified.This is current… |
| `dicom-written/slice-wide-type-7` | a slice of double | ANTs killed by signal 6: ITK ERROR: GDCMImageIO(0x63faf2f690c0): A Floating point buffer was passed but the stored pixel type was not specified.This is current… |
| `dicom-written/volume-type-7` | a volume of double: bytes and words without a sign only | ANTs killed by signal 6: ITK ERROR: GDCMImageIO(0x5d451cd96bf0): A Floating point buffer was passed but the stored pixel type was not specified.This is current… |
| `minc/compound` | MINC file compound, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/x_compound.mnc; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-1mhr_zoi/x_compound… |
| `minc/empty` | MINC file empty, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/x_empty.mnc; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/x_empty.mnc' … |
| `minc/frequency` | MINC file frequency, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/x_frequency.mnc; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-hmcnenly/x_frequen… |
| `minc/long` | MINC file long, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/x_long.mnc; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-zqcf0n4t/x_long.mnc' (A… |
| `minc/longer` | MINC file longer, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/x_longer.mnc; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-1mhr_zoi/x_longer.mnc… |
| `minc/minc1` | MINC file minc1, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/x_minc1.mnc; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/x_minc1.mnc' … |
| `minc/no_axes` | MINC file no_axes, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/x_no_axes.mnc; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-zqcf0n4t/x_no_axes.m… |
| `minc/no_order` | MINC file no_order, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/x_no_order.mnc; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-hmcnenly/x_no_order… |
| `minc/notes_new` | MINC file notes_new, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/x_notes_new.mnc; larmorx exit 1: larmorx: upstream defect ITK-157 (ITK) reproduced: '/tmp/lx-itk-fo… |
| `minc/strange` | MINC file strange, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/x_strange.mnc; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/x_strange.m… |
| `minc/text` | MINC file text, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/x_text.mnc; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-hmcnenly/x_text.mnc' (A… |
| `minc/time_one` | MINC file time_one, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/x_time_one.mnc; larmorx exit 1: larmorx: upstream defect ITK-156 (ITK) reproduced: '/tmp/lx-itk-for… |
| `minc/time_vector` | MINC file time_vector, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/x_time_vector.mnc; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-1mhr_zoi/x_time_… |
| `minc/two_axes` | MINC file two_axes, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/x_two_axes.mnc; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/x_two_axes… |
| `jpeg2000/rgb_lrcp` | JPEG 2000 file rgb_lrcp, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/k_rgb_lrcp.jp2; larmorx exit 1: larmorx: upstream defect ITK-147 (ITK) reproduced: '/tmp/lx-itk-for… |
| `jpeg2000/rgb_rlcp` | JPEG 2000 file rgb_rlcp, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/k_rgb_rlcp.jp2; larmorx exit 1: larmorx: upstream defect ITK-147 (ITK) reproduced: '/tmp/lx-itk-for… |
| `jpeg2000/rgb_rpcl` | JPEG 2000 file rgb_rpcl, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/k_rgb_rpcl.jp2; larmorx exit 1: larmorx: upstream defect ITK-147 (ITK) reproduced: '/tmp/lx-itk-for… |
| `jpeg2000/rgb_pcrl` | JPEG 2000 file rgb_pcrl, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/k_rgb_pcrl.jp2; larmorx exit 1: larmorx: upstream defect ITK-147 (ITK) reproduced: '/tmp/lx-itk-for… |
| `jpeg2000/rgb_cprl` | JPEG 2000 file rgb_cprl, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/k_rgb_cprl.jp2; larmorx exit 1: larmorx: upstream defect ITK-147 (ITK) reproduced: '/tmp/lx-itk-for… |
| `jpeg2000/heads_main-j2k` | JPEG 2000 file heads_main.j2k, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/k_heads_main.j2k; larmorx exit 1: larmorx: upstream defect ITK-147 (ITK) reproduced: '/tmp/lx-itk-f… |
| `jpeg2000/heads_tile-j2k` | JPEG 2000 file heads_tile.j2k, doubled | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-147 (ITK) reproduced: '/tmp/lx-itk-formats-zqcf0n4t/k_heads_tile.j2k' has tiles in sev… |
| `jpeg2000/markers_start-j2k` | JPEG 2000 file markers_start.j2k, doubled | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-147 (ITK) reproduced: '/tmp/lx-itk-formats-hmcnenly/k_markers_start.j2k' has tiles in … |
| `jpeg2000/bits12-j2k` | JPEG 2000 file bits12.j2k, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/k_bits12.j2k; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-1mhr_zoi/k_bits12.j2k… |
| `jpeg2000/stream-jpt` | JPEG 2000 file stream.jpt, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/k_stream.jpt; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/k_stream.jpt… |
| `jpeg2000/stream-J2K` | JPEG 2000 file stream.J2K, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/k_stream.J2K; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-zqcf0n4t/k_stream.J2K… |
| `jpeg2000/stream_as-jp2` | JPEG 2000 file stream_as.jp2, doubled | ANTs killed by signal 11: ; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-hmcnenly/k_stream_as.jp2' (ANTs crashes here: it uses the null imag… |
| `jpeg2000/file_as-j2k` | JPEG 2000 file file_as.j2k, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/k_file_as.j2k; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-1mhr_zoi/k_file_as.j… |
| `jpeg2000/cut-j2k` | JPEG 2000 file cut.j2k, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/k_cut.j2k; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/k_cut.j2k' (ANT… |
| `jpeg2000/cut_end-j2k` | JPEG 2000 file cut_end.j2k, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/k_cut_end.j2k; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-zqcf0n4t/k_cut_end.j… |
| `jpeg2000/cut_head-j2k` | JPEG 2000 file cut_head.j2k, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/k_cut_head.j2k; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-hmcnenly/k_cut_head… |
| `jpeg2000/cut-jp2` | JPEG 2000 file cut.jp2, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/k_cut.jp2; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-1mhr_zoi/k_cut.jp2' (ANT… |
| `jpeg2000/cut_tiles-j2k` | JPEG 2000 file cut_tiles.j2k, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/k_cut_tiles.j2k; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/k_cut_til… |
| `tiff/f32-tiles` | TIFF file f32-tiles, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/u_f32-tiles.tif; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-1mhr_zoi/u_f32-til… |
| `tiff/u32-tiles` | TIFF file u32-tiles, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/u_u32-tiles.tif; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-zqcf0n4t/u_u32-til… |
| `tiff/f32-pred3-tiles` | TIFF file f32-pred3-tiles, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/u_f32-pred3-tiles.tif; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-1mhr_zoi/u_f… |
| `tiff/rgb1` | TIFF file rgb1, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/u_rgb1.tif; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/u_rgb1.tif' (A… |
| `tiff/rgb2` | TIFF file rgb2, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/u_rgb2.tif; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/u_rgb2.tif' (A… |
| `tiff/rgb4` | TIFF file rgb4, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/u_rgb4.tif; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-hmcnenly/u_rgb4.tif' (A… |
| `tiff/cmyk16` | TIFF file cmyk16, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/u_cmyk16.tif; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/u_cmyk16.tif… |
| `tiff/ink` | TIFF file ink, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/u_ink.tif; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/u_ink.tif' (ANT… |
| `tiff/mask` | TIFF file mask, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/u_mask.tif; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-1mhr_zoi/u_mask.tif' (A… |
| `tiff/icclab` | TIFF file icclab, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/u_icclab.tif; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-hmcnenly/u_icclab.tif… |
| `tiff/no-colour-2` | TIFF file no-colour-2, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/u_no-colour-2.tif; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/u_no-co… |
| `tiff/ycc42-20x34-tiles` | TIFF file ycc42-20x34-tiles, doubled | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-171 (ITK) reproduced: '/tmp/lx-itk-formats-1mhr_zoi/u_ycc42-20x34-tiles.tif' is read a… |
| `tiff/ycc41-21x35-tiles` | TIFF file ycc41-21x35-tiles, doubled | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-171 (ITK) reproduced: '/tmp/lx-itk-formats-1mhr_zoi/u_ycc41-21x35-tiles.tif' is read a… |
| `tiff/ycc41-20x34-tiles` | TIFF file ycc41-20x34-tiles, doubled | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-171 (ITK) reproduced: '/tmp/lx-itk-formats-lg_5cb9x/u_ycc41-20x34-tiles.tif' is read a… |
| `jpeg/wide-rgb` | JPEG file wide-rgb, doubled | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/q_wide-rgb.jpg; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/q_wide-rgb… |
| `scanners/ge-words4-s1-3d` | GE file words4/s1, doubled in 3D | ANTs killed by signal 6: what(): stoi; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-zqcf0n4t/ge/words4/s1' (ANTs crashes here: it uses the n… |
| `scanners/ge-cut5-s1-3d` | GE file cut5/s1, doubled in 3D | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/ge/cut5/s1; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-zqcf0n4t/ge/cut5/s1' (A… |
| `scanners/ge-small5-s1-3d` | GE file small5/s1, doubled in 3D | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/ge/small5/s1 is not recognized as a supported image format .; larmorx exit 1: larmorx: cannot read … |
| `scanners/br-slices-kept` | Bruker file slices, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '<tmp>/larmorx/o.mha': the entry VisuCoreDimDesc is an empty lis… |
| `scanners/br-volumes-kept` | Bruker file volumes, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '<tmp>/larmorx/o.mha': the entry VisuCoreDimDesc is an empty lis… |
| `scanners/br-echoes-kept` | Bruker file echoes, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '<tmp>/larmorx/o.mha': the entry VisuCoreDimDesc is an empty lis… |
| `scanners/br-frames-kept` | Bruker file frames, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '<tmp>/larmorx/o.mha': the entry VisuCoreDimDesc is an empty lis… |
| `scanners/br-float-kept` | Bruker file float, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '<tmp>/larmorx/o.mha': the entry VisuCoreDimDesc is an empty lis… |
| `scanners/br-big-kept` | Bruker file big, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '<tmp>/larmorx/o.mha': the entry VisuCoreDimDesc is an empty lis… |
| `scanners/br-bytes-kept` | Bruker file bytes, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '<tmp>/larmorx/o.mha': the entry VisuCoreDimDesc is an empty lis… |
| `scanners/br-unsigned-kept` | Bruker file unsigned, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '<tmp>/larmorx/o.mha': the entry VisuCoreDimDesc is an empty lis… |
| `scanners/br-int-kept` | Bruker file int, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '<tmp>/larmorx/o.mha': the entry VisuCoreDimDesc is an empty lis… |
| `scanners/br-reversed-kept` | Bruker file reversed, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '<tmp>/larmorx/o.mha': the entry VisuCoreDimDesc is an empty lis… |
| `scanners/br-coronal-kept` | Bruker file coronal, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '<tmp>/larmorx/o.mha': the entry VisuCoreDimDesc is an empty lis… |
| `scanners/br-method-kept` | Bruker file method, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '<tmp>/larmorx/o.mha': the entry VisuCoreDimDesc is an empty lis… |
| `scanners/br-lone-kept` | Bruker file lone, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '<tmp>/larmorx/o.mha': the entry VisuCoreDimDesc is an empty lis… |
| `scanners/br-spectrum-kept` | Bruker file spectrum, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '/tmp/lx-itk-formats-hmcnenly/br/spectrum/2dseq' has one dimensi… |
| `scanners/br-wide-kept` | Bruker file wide, normalized in place into .mha | ANTs killed by signal 11: ; larmorx exit 1: larmorx: upstream defect ITK-158 (ITK) reproduced: '<tmp>/larmorx/o.mha': the entry VisuCoreDimDesc is an empty lis… |
| `scanners/br-no_order-3d` | Bruker file no_order, doubled in 3D | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/br/no_order/2dseq; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-zqcf0n4t/br/no_o… |
| `scanners/br-no_order-4d` | Bruker file no_order, doubled in 4D | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/br/no_order/2dseq; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-hmcnenly/br/no_o… |
| `scanners/br-strange-3d` | Bruker file strange, doubled in 3D | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/br/strange/2dseq; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-1mhr_zoi/br/stran… |
| `scanners/br-strange-4d` | Bruker file strange, doubled in 4D | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/br/strange/2dseq; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-zqcf0n4t/br/stran… |
| `scanners/br-broken-3d` | Bruker file broken, doubled in 3D | ANTs killed by signal 11: file /tmp/lx-itk-formats-lg_5cb9x/br/broken/2dseq; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-lg_5cb9x/br/broken… |
| `scanners/br-broken-4d` | Bruker file broken, doubled in 4D | ANTs killed by signal 11: file /tmp/lx-itk-formats-hmcnenly/br/broken/2dseq; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-hmcnenly/br/broken… |
| `scanners/br-short-3d` | Bruker file short, doubled in 3D | ANTs killed by signal 11: file /tmp/lx-itk-formats-1mhr_zoi/br/short/2dseq; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-1mhr_zoi/br/short/2… |
| `scanners/br-short-4d` | Bruker file short, doubled in 4D | ANTs killed by signal 11: file /tmp/lx-itk-formats-zqcf0n4t/br/short/2dseq; larmorx exit 1: larmorx: cannot read image '/tmp/lx-itk-formats-zqcf0n4t/br/short/2… |
| `fields/h_vec-hdf5` | h_vec.hdf5 as the displacement field of -t | ANTs exit 1: set the suffix to an unsupported type.; larmorx exit 1: set the suffix to an unsupported type. |
| `fields/xfm-read` | a MINC transform (.xfm): ANTs' build has no reader of it | ANTs exit 1: set the suffix to an unsupported type.; larmorx exit 1: Can't read initial transform <tmp>/a.xfm: <tmp>/a.xfm: unknown transform file type (expect… |
| `fields/xfm-written` | a displacement field as .xfm: ANTs' build has no writer of it | ANTs killed by signal 6: set the suffix to an unsupported type.; larmorx exit 1: larmorx: antsApplyTransforms: <tmp>/larmorx/o.xfm: ANTs has no writer for MINC… |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (eb1d75b149c4) |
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
| `write/mnc-2d` | pass | 3/3 | 32-bit floats in 2D as .mnc |
| `write/mnc-3d` | pass | 3/3 | 32-bit floats in 3D as .mnc |
| `write/mnc-kept` | pass | 3/3 | an image normalized in place as .mnc: ITK's dictionary goes with it |
| `write/mnc-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .mnc |
| `write/mnc-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .mnc |
| `write/mnc2-3d` | pass | 3/3 | 32-bit floats in 3D as .mnc2 |
| `write/mnc2-kept` | pass | 3/3 | an image normalized in place as .mnc2: ITK's dictionary goes with it |
| `write/mnc2-uchar-2d` | pass | 3/3 | 8-bit integers in 2D as .mnc2 |
| `write/mnc2-uchar-3d` | pass | 3/3 | 8-bit integers in 3D as .mnc2 |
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
| `types/mnc-char` | pass | 3/3 | -u char as .mnc |
| `types/mnc-uchar` | pass | 3/3 | -u uchar as .mnc |
| `types/mnc-short` | pass | 3/3 | -u short as .mnc |
| `types/mnc-int` | pass | 3/3 | -u int as .mnc |
| `types/mnc-double` | pass | 3/3 | -u double as .mnc |
| `components/mha-vectors` | pass | 3/3 | vectors as .mha |
| `components/nrrd-vectors` | pass | 3/3 | vectors as .nrrd |
| `components/vtk-vectors` | pass | 3/3 | vectors as .vtk |
| `components/h5-vectors` | pass | 3/3 | vectors as .h5 |
| `components/nia-vectors` | pass | 3/3 | vectors as .nia |
| `components/mnc-vectors` | pass | 3/3 | vectors as .mnc |
| `components/mha-tensors` | pass | 3/3 | tensors as .mha |
| `components/nrrd-tensors` | pass | 3/3 | tensors as .nrrd |
| `components/vtk-tensors` | pass | 3/3 | tensors as .vtk |
| `components/h5-tensors` | pass | 3/3 | tensors as .h5 |
| `components/nia-tensors` | pass | 3/3 | tensors as .nia |
| `components/mnc-tensors` | pass | 3/3 | tensors as .mnc |
| `components/mha-channels` | pass | 3/3 | channels as .mha |
| `components/nrrd-channels` | pass | 3/3 | channels as .nrrd |
| `components/h5-channels` | pass | 3/3 | channels as .h5 |
| `components/mnc-channels` | pass | 3/3 | channels as .mnc |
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
| `dicom/ls_12` | pass | 9/9 | DICOM file ls_12, doubled |
| `dicom/ls_12-kept` | pass | 3/3 | DICOM file ls_12, normalized in place into an NRRD file with its elements |
| `dicom/ls_16` | pass | 9/9 | DICOM file ls_16, doubled |
| `dicom/ls_16-kept` | pass | 3/3 | DICOM file ls_16, normalized in place into an NRRD file with its elements |
| `dicom/ls_8` | pass | 9/9 | DICOM file ls_8, doubled |
| `dicom/ls_8-kept` | pass | 3/3 | DICOM file ls_8, normalized in place into an NRRD file with its elements |
| `dicom/ls_even` | pass | 9/9 | DICOM file ls_even, doubled |
| `dicom/ls_even-kept` | pass | 3/3 | DICOM file ls_even, normalized in place into an NRRD file with its elements |
| `dicom/ls_frames` | pass | 9/9 | DICOM file ls_frames, doubled |
| `dicom/ls_frames-kept` | pass | 3/3 | DICOM file ls_frames, normalized in place into an NRRD file with its elements |
| `dicom/ls_near` | pass | 9/9 | DICOM file ls_near, doubled |
| `dicom/ls_near-kept` | pass | 3/3 | DICOM file ls_near, normalized in place into an NRRD file with its elements |
| `dicom/ls_noise` | pass | 9/9 | DICOM file ls_noise, doubled |
| `dicom/ls_noise-kept` | pass | 3/3 | DICOM file ls_noise, normalized in place into an NRRD file with its elements |
| `dicom/ls_other_size` | pass | 9/9 | DICOM file ls_other_size, doubled |
| `dicom/ls_other_size-kept` | pass | 3/3 | DICOM file ls_other_size, normalized in place into an NRRD file with its elements |
| `dicom/ls_signed` | pass | 9/9 | DICOM file ls_signed, doubled |
| `dicom/ls_signed-kept` | pass | 3/3 | DICOM file ls_signed, normalized in place into an NRRD file with its elements |
| `dicom/ls_split` | pass | 9/9 | DICOM file ls_split, doubled |
| `dicom/ls_split-kept` | pass | 3/3 | DICOM file ls_split, normalized in place into an NRRD file with its elements |
| `dicom/jpeg12_progressive` | pass | 9/9 | DICOM file jpeg12_progressive, doubled |
| `dicom/jpeg12_progressive-kept` | pass | 3/3 | DICOM file jpeg12_progressive, normalized in place into an NRRD file with its elements |
| `dicom/jpeg12_progressive_noise` | pass | 9/9 | DICOM file jpeg12_progressive_noise, doubled |
| `dicom/jpeg12_progressive_noise-kept` | pass | 3/3 | DICOM file jpeg12_progressive_noise, normalized in place into an NRRD file with its elements |
| `dicom/jpeg12_progressive_restarts` | pass | 9/9 | DICOM file jpeg12_progressive_restarts, doubled |
| `dicom/jpeg12_progressive_restarts-kept` | pass | 3/3 | DICOM file jpeg12_progressive_restarts, normalized in place into an NRRD file with its elements |
| `dicom/at_cr` | pass | 9/9 | DICOM file at_cr, doubled |
| `dicom/at_cr-kept` | pass | 3/3 | DICOM file at_cr, normalized in place into an NRRD file with its elements |
| `dicom/at_dx` | pass | 9/9 | DICOM file at_dx, doubled |
| `dicom/at_dx-kept` | pass | 3/3 | DICOM file at_dx, normalized in place into an NRRD file with its elements |
| `dicom/at_ge3d` | pass | 9/9 | DICOM file at_ge3d, doubled |
| `dicom/at_ge3d-kept` | pass | 3/3 | DICOM file at_ge3d, normalized in place into an NRRD file with its elements |
| `dicom/at_hardcopy` | pass | 9/9 | DICOM file at_hardcopy, doubled |
| `dicom/at_hardcopy-kept` | pass | 3/3 | DICOM file at_hardcopy, normalized in place into an NRRD file with its elements |
| `dicom/at_none` | pass | 9/9 | DICOM file at_none, doubled |
| `dicom/at_none-kept` | pass | 3/3 | DICOM file at_none, normalized in place into an NRRD file with its elements |
| `dicom/at_none_ot` | pass | 9/9 | DICOM file at_none_ot, doubled |
| `dicom/at_none_ot-kept` | pass | 3/3 | DICOM file at_none_ot, normalized in place into an NRRD file with its elements |
| `dicom/at_pet` | pass | 9/9 | DICOM file at_pet, doubled |
| `dicom/at_pet-kept` | pass | 3/3 | DICOM file at_pet, normalized in place into an NRRD file with its elements |
| `dicom/at_photo` | pass | 9/9 | DICOM file at_photo, doubled |
| `dicom/at_photo-kept` | pass | 3/3 | DICOM file at_photo, normalized in place into an NRRD file with its elements |
| `dicom/at_rtimage` | pass | 9/9 | DICOM file at_rtimage, doubled |
| `dicom/at_rtimage-kept` | pass | 3/3 | DICOM file at_rtimage, normalized in place into an NRRD file with its elements |
| `dicom/at_sc` | pass | 9/9 | DICOM file at_sc, doubled |
| `dicom/at_sc-kept` | pass | 3/3 | DICOM file at_sc, normalized in place into an NRRD file with its elements |
| `dicom/at_sc_scanned` | pass | 9/9 | DICOM file at_sc_scanned, doubled |
| `dicom/at_sc_scanned-kept` | pass | 3/3 | DICOM file at_sc_scanned, normalized in place into an NRRD file with its elements |
| `dicom/at_two` | pass | 9/9 | DICOM file at_two, doubled |
| `dicom/at_two-kept` | pass | 3/3 | DICOM file at_two, normalized in place into an NRRD file with its elements |
| `dicom/at_us` | pass | 9/9 | DICOM file at_us, doubled |
| `dicom/at_us-kept` | pass | 3/3 | DICOM file at_us, normalized in place into an NRRD file with its elements |
| `dicom/at_us_regions` | pass | 9/9 | DICOM file at_us_regions, doubled |
| `dicom/at_us_regions-kept` | pass | 3/3 | DICOM file at_us_regions, normalized in place into an NRRD file with its elements |
| `dicom/at_us_retired` | pass | 9/9 | DICOM file at_us_retired, doubled |
| `dicom/at_us_retired-kept` | pass | 3/3 | DICOM file at_us_retired, normalized in place into an NRRD file with its elements |
| `dicom/at_xa` | pass | 9/9 | DICOM file at_xa, doubled |
| `dicom/at_xa-kept` | pass | 3/3 | DICOM file at_xa, normalized in place into an NRRD file with its elements |
| `dicom/axes_long` | pass | 9/9 | DICOM file axes_long, doubled |
| `dicom/axes_long-kept` | pass | 3/3 | DICOM file axes_long, normalized in place into an NRRD file with its elements |
| `dicom/axes_none` | pass | 9/9 | DICOM file axes_none, doubled |
| `dicom/axes_none-kept` | pass | 3/3 | DICOM file axes_none, normalized in place into an NRRD file with its elements |
| `dicom/axes_oblique` | pass | 9/9 | DICOM file axes_oblique, doubled |
| `dicom/axes_oblique-kept` | pass | 3/3 | DICOM file axes_oblique, normalized in place into an NRRD file with its elements |
| `dicom/axes_rounded` | pass | 9/9 | DICOM file axes_rounded, doubled |
| `dicom/axes_rounded-kept` | pass | 3/3 | DICOM file axes_rounded, normalized in place into an NRRD file with its elements |
| `dicom/axes_skew` | pass | 9/9 | DICOM file axes_skew, doubled |
| `dicom/axes_skew-kept` | pass | 3/3 | DICOM file axes_skew, normalized in place into an NRRD file with its elements |
| `dicom/axes_zero` | pass | 9/9 | DICOM file axes_zero, doubled |
| `dicom/axes_zero-kept` | pass | 3/3 | DICOM file axes_zero, normalized in place into an NRRD file with its elements |
| `dicom/bare_explicit` | pass | 9/9 | DICOM file bare_explicit, doubled |
| `dicom/bare_explicit-kept` | pass | 3/3 | DICOM file bare_explicit, normalized in place into an NRRD file with its elements |
| `dicom/bare_implicit` | pass | 9/9 | DICOM file bare_implicit, doubled |
| `dicom/bare_implicit-kept` | pass | 3/3 | DICOM file bare_implicit, normalized in place into an NRRD file with its elements |
| `dicom/big` | pass | 9/9 | DICOM file big, doubled |
| `dicom/big-kept` | pass | 3/3 | DICOM file big, normalized in place into an NRRD file with its elements |
| `dicom/bits` | pass | 9/9 | DICOM file bits, doubled |
| `dicom/bits-kept` | pass | 3/3 | DICOM file bits, normalized in place into an NRRD file with its elements |
| `dicom/bits_rest` | pass | 8/8 | DICOM file bits_rest, doubled |
| `dicom/ct` | pass | 9/9 | DICOM file ct, doubled |
| `dicom/ct-kept` | pass | 3/3 | DICOM file ct, normalized in place into an NRRD file with its elements |
| `dicom/ct_signed` | pass | 9/9 | DICOM file ct_signed, doubled |
| `dicom/ct_signed-kept` | pass | 3/3 | DICOM file ct_signed, normalized in place into an NRRD file with its elements |
| `dicom/cut` | pass | 9/9 | DICOM file cut, doubled |
| `dicom/cut-kept` | pass | 3/3 | DICOM file cut, normalized in place into an NRRD file with its elements |
| `dicom/dark_i16` | pass | 9/9 | DICOM file dark_i16, doubled |
| `dicom/dark_i16-kept` | pass | 3/3 | DICOM file dark_i16, normalized in place into an NRRD file with its elements |
| `dicom/dark_i8` | pass | 9/9 | DICOM file dark_i8, doubled |
| `dicom/dark_i8-kept` | pass | 3/3 | DICOM file dark_i8, normalized in place into an NRRD file with its elements |
| `dicom/dark_u12` | pass | 9/9 | DICOM file dark_u12, doubled |
| `dicom/dark_u12-kept` | pass | 3/3 | DICOM file dark_u12, normalized in place into an NRRD file with its elements |
| `dicom/dark_u32` | pass | 8/8 | DICOM file dark_u32, doubled |
| `dicom/dark_u8` | pass | 9/9 | DICOM file dark_u8, doubled |
| `dicom/dark_u8-kept` | pass | 3/3 | DICOM file dark_u8, normalized in place into an NRRD file with its elements |
| `dicom/deflated` | pass | 9/9 | DICOM file deflated, doubled |
| `dicom/deflated-kept` | pass | 3/3 | DICOM file deflated, normalized in place into an NRRD file with its elements |
| `dicom/enhanced_bare` | pass | 9/9 | DICOM file enhanced_bare, doubled |
| `dicom/enhanced_bare-kept` | pass | 3/3 | DICOM file enhanced_bare, normalized in place into an NRRD file with its elements |
| `dicom/enhanced_lost_explicit` | pass | 9/9 | DICOM file enhanced_lost_explicit, doubled |
| `dicom/enhanced_lost_explicit-kept` | pass | 3/3 | DICOM file enhanced_lost_explicit, normalized in place into an NRRD file with its elements |
| `dicom/enhanced_lost_implicit` | pass | 9/9 | DICOM file enhanced_lost_implicit, doubled |
| `dicom/enhanced_lost_implicit-kept` | pass | 3/3 | DICOM file enhanced_lost_implicit, normalized in place into an NRRD file with its elements |
| `dicom/enhanced_one` | pass | 9/9 | DICOM file enhanced_one, doubled |
| `dicom/enhanced_one-kept` | pass | 3/3 | DICOM file enhanced_one, normalized in place into an NRRD file with its elements |
| `dicom/enhanced_own_explicit` | pass | 9/9 | DICOM file enhanced_own_explicit, doubled |
| `dicom/enhanced_own_explicit-kept` | pass | 3/3 | DICOM file enhanced_own_explicit, normalized in place into an NRRD file with its elements |
| `dicom/enhanced_own_implicit` | pass | 9/9 | DICOM file enhanced_own_implicit, doubled |
| `dicom/enhanced_own_implicit-kept` | pass | 3/3 | DICOM file enhanced_own_implicit, normalized in place into an NRRD file with its elements |
| `dicom/enhanced_shared_explicit` | pass | 9/9 | DICOM file enhanced_shared_explicit, doubled |
| `dicom/enhanced_shared_explicit-kept` | pass | 3/3 | DICOM file enhanced_shared_explicit, normalized in place into an NRRD file with its elements |
| `dicom/enhanced_shared_implicit` | pass | 9/9 | DICOM file enhanced_shared_implicit, doubled |
| `dicom/enhanced_shared_implicit-kept` | pass | 3/3 | DICOM file enhanced_shared_implicit, normalized in place into an NRRD file with its elements |
| `dicom/enhanced_still_explicit` | pass | 9/9 | DICOM file enhanced_still_explicit, doubled |
| `dicom/enhanced_still_explicit-kept` | pass | 3/3 | DICOM file enhanced_still_explicit, normalized in place into an NRRD file with its elements |
| `dicom/enhanced_still_implicit` | pass | 9/9 | DICOM file enhanced_still_implicit, doubled |
| `dicom/enhanced_still_implicit-kept` | pass | 3/3 | DICOM file enhanced_still_implicit, normalized in place into an NRRD file with its elements |
| `dicom/enhanced_uneven_explicit` | pass | 9/9 | DICOM file enhanced_uneven_explicit, doubled |
| `dicom/enhanced_uneven_explicit-kept` | pass | 3/3 | DICOM file enhanced_uneven_explicit, normalized in place into an NRRD file with its elements |
| `dicom/enhanced_uneven_implicit` | pass | 9/9 | DICOM file enhanced_uneven_implicit, doubled |
| `dicom/enhanced_uneven_implicit-kept` | pass | 3/3 | DICOM file enhanced_uneven_implicit, normalized in place into an NRRD file with its elements |
| `dicom/explicit` | pass | 9/9 | DICOM file explicit, doubled |
| `dicom/explicit-kept` | pass | 3/3 | DICOM file explicit, normalized in place into an NRRD file with its elements |
| `dicom/frames_dose` | pass | 9/9 | DICOM file frames_dose, doubled |
| `dicom/frames_dose-kept` | pass | 3/3 | DICOM file frames_dose, normalized in place into an NRRD file with its elements |
| `dicom/frames_mr` | pass | 9/9 | DICOM file frames_mr, doubled |
| `dicom/frames_mr-kept` | pass | 3/3 | DICOM file frames_mr, normalized in place into an NRRD file with its elements |
| `dicom/frames_nm` | pass | 9/9 | DICOM file frames_nm, doubled |
| `dicom/frames_nm-kept` | pass | 3/3 | DICOM file frames_nm, normalized in place into an NRRD file with its elements |
| `dicom/frames_nm_plain` | pass | 9/9 | DICOM file frames_nm_plain, doubled |
| `dicom/frames_nm_plain-kept` | pass | 3/3 | DICOM file frames_nm_plain, normalized in place into an NRRD file with its elements |
| `dicom/frames_one` | pass | 9/9 | DICOM file frames_one, doubled |
| `dicom/frames_one-kept` | pass | 3/3 | DICOM file frames_one, normalized in place into an NRRD file with its elements |
| `dicom/frames_planes` | pass | 9/9 | DICOM file frames_planes, doubled |
| `dicom/frames_planes-kept` | pass | 3/3 | DICOM file frames_planes, normalized in place into an NRRD file with its elements |
| `dicom/frames_time` | pass | 9/9 | DICOM file frames_time, doubled |
| `dicom/frames_time-kept` | pass | 3/3 | DICOM file frames_time, normalized in place into an NRRD file with its elements |
| `dicom/ge` | pass | 9/9 | DICOM file ge, doubled |
| `dicom/ge-kept` | pass | 3/3 | DICOM file ge, normalized in place into an NRRD file with its elements |
| `dicom/i12` | pass | 9/9 | DICOM file i12, doubled |
| `dicom/i12-kept` | pass | 3/3 | DICOM file i12, normalized in place into an NRRD file with its elements |
| `dicom/i16` | pass | 9/9 | DICOM file i16, doubled |
| `dicom/i16-kept` | pass | 3/3 | DICOM file i16, normalized in place into an NRRD file with its elements |
| `dicom/i16s` | pass | 9/9 | DICOM file i16s, doubled |
| `dicom/i16s-kept` | pass | 3/3 | DICOM file i16s, normalized in place into an NRRD file with its elements |
| `dicom/i32` | pass | 9/9 | DICOM file i32, doubled |
| `dicom/i32-kept` | pass | 3/3 | DICOM file i32, normalized in place into an NRRD file with its elements |
| `dicom/i8` | pass | 9/9 | DICOM file i8, doubled |
| `dicom/i8-kept` | pass | 3/3 | DICOM file i8, normalized in place into an NRRD file with its elements |
| `dicom/idirty` | pass | 9/9 | DICOM file idirty, doubled |
| `dicom/idirty-kept` | pass | 3/3 | DICOM file idirty, normalized in place into an NRRD file with its elements |
| `dicom/implicit` | pass | 9/9 | DICOM file implicit, doubled |
| `dicom/implicit-kept` | pass | 3/3 | DICOM file implicit, normalized in place into an NRRD file with its elements |
| `dicom/implicit_info` | pass | 9/9 | DICOM file implicit_info, doubled |
| `dicom/implicit_info-kept` | pass | 3/3 | DICOM file implicit_info, normalized in place into an NRRD file with its elements |
| `dicom/intercept_only` | pass | 9/9 | DICOM file intercept_only, doubled |
| `dicom/intercept_only-kept` | pass | 3/3 | DICOM file intercept_only, normalized in place into an NRRD file with its elements |
| `dicom/ishifted` | pass | 9/9 | DICOM file ishifted, doubled |
| `dicom/ishifted-kept` | pass | 3/3 | DICOM file ishifted, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_12in16` | pass | 9/9 | DICOM file jpeg_12in16, doubled |
| `dicom/jpeg_12in16-kept` | pass | 3/3 | DICOM file jpeg_12in16, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_16` | pass | 9/9 | DICOM file jpeg_16, doubled |
| `dicom/jpeg_16-kept` | pass | 3/3 | DICOM file jpeg_16, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_16in12` | pass | 9/9 | DICOM file jpeg_16in12, doubled |
| `dicom/jpeg_16in12-kept` | pass | 3/3 | DICOM file jpeg_16in12, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_16in8` | pass | 9/9 | DICOM file jpeg_16in8, doubled |
| `dicom/jpeg_16in8-kept` | pass | 3/3 | DICOM file jpeg_16in8, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_8` | pass | 9/9 | DICOM file jpeg_8, doubled |
| `dicom/jpeg_8-kept` | pass | 3/3 | DICOM file jpeg_8, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_8in16` | pass | 9/9 | DICOM file jpeg_8in16, doubled |
| `dicom/jpeg_8in16-kept` | pass | 3/3 | DICOM file jpeg_8in16, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_ct` | pass | 9/9 | DICOM file jpeg_ct, doubled |
| `dicom/jpeg_ct-kept` | pass | 3/3 | DICOM file jpeg_ct, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_dark` | pass | 9/9 | DICOM file jpeg_dark, doubled |
| `dicom/jpeg_dark-kept` | pass | 3/3 | DICOM file jpeg_dark, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_early_end` | pass | 9/9 | DICOM file jpeg_early_end, doubled |
| `dicom/jpeg_early_end-kept` | pass | 3/3 | DICOM file jpeg_early_end, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_frames` | pass | 9/9 | DICOM file jpeg_frames, doubled |
| `dicom/jpeg_frames-kept` | pass | 3/3 | DICOM file jpeg_frames, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_lossy` | pass | 9/9 | DICOM file jpeg_lossy, doubled |
| `dicom/jpeg_lossy-kept` | pass | 3/3 | DICOM file jpeg_lossy, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_lossy12` | pass | 9/9 | DICOM file jpeg_lossy12, doubled |
| `dicom/jpeg_lossy12-kept` | pass | 3/3 | DICOM file jpeg_lossy12, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_lossy12in12` | pass | 9/9 | DICOM file jpeg_lossy12in12, doubled |
| `dicom/jpeg_lossy12in12-kept` | pass | 3/3 | DICOM file jpeg_lossy12in12, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_lossy_in16` | pass | 9/9 | DICOM file jpeg_lossy_in16, doubled |
| `dicom/jpeg_lossy_in16-kept` | pass | 3/3 | DICOM file jpeg_lossy_in16, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_no_size` | pass | 9/9 | DICOM file jpeg_no_size, doubled |
| `dicom/jpeg_no_size-kept` | pass | 3/3 | DICOM file jpeg_no_size, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_other_size` | pass | 9/9 | DICOM file jpeg_other_size, doubled |
| `dicom/jpeg_other_size-kept` | pass | 3/3 | DICOM file jpeg_other_size, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_predictor1` | pass | 9/9 | DICOM file jpeg_predictor1, doubled |
| `dicom/jpeg_predictor1-kept` | pass | 3/3 | DICOM file jpeg_predictor1, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_predictor2` | pass | 9/9 | DICOM file jpeg_predictor2, doubled |
| `dicom/jpeg_predictor2-kept` | pass | 3/3 | DICOM file jpeg_predictor2, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_predictor3` | pass | 9/9 | DICOM file jpeg_predictor3, doubled |
| `dicom/jpeg_predictor3-kept` | pass | 3/3 | DICOM file jpeg_predictor3, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_predictor4` | pass | 9/9 | DICOM file jpeg_predictor4, doubled |
| `dicom/jpeg_predictor4-kept` | pass | 3/3 | DICOM file jpeg_predictor4, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_predictor5` | pass | 9/9 | DICOM file jpeg_predictor5, doubled |
| `dicom/jpeg_predictor5-kept` | pass | 3/3 | DICOM file jpeg_predictor5, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_predictor6` | pass | 9/9 | DICOM file jpeg_predictor6, doubled |
| `dicom/jpeg_predictor6-kept` | pass | 3/3 | DICOM file jpeg_predictor6, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_predictor7` | pass | 9/9 | DICOM file jpeg_predictor7, doubled |
| `dicom/jpeg_predictor7-kept` | pass | 3/3 | DICOM file jpeg_predictor7, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_progressive` | pass | 9/9 | DICOM file jpeg_progressive, doubled |
| `dicom/jpeg_progressive-kept` | pass | 3/3 | DICOM file jpeg_progressive, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_restarts` | pass | 9/9 | DICOM file jpeg_restarts, doubled |
| `dicom/jpeg_restarts-kept` | pass | 3/3 | DICOM file jpeg_restarts, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_shifted` | pass | 9/9 | DICOM file jpeg_shifted, doubled |
| `dicom/jpeg_shifted-kept` | pass | 3/3 | DICOM file jpeg_shifted, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_signed12` | pass | 9/9 | DICOM file jpeg_signed12, doubled |
| `dicom/jpeg_signed12-kept` | pass | 3/3 | DICOM file jpeg_signed12, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_signed16` | pass | 9/9 | DICOM file jpeg_signed16, doubled |
| `dicom/jpeg_signed16-kept` | pass | 3/3 | DICOM file jpeg_signed16, normalized in place into an NRRD file with its elements |
| `dicom/masks` | pass | 9/9 | DICOM file masks, doubled |
| `dicom/masks-kept` | pass | 3/3 | DICOM file masks, normalized in place into an NRRD file with its elements |
| `dicom/no_colour` | pass | 9/9 | DICOM file no_colour, doubled |
| `dicom/no_colour-kept` | pass | 3/3 | DICOM file no_colour, normalized in place into an NRRD file with its elements |
| `dicom/no_item_end` | pass | 9/9 | DICOM file no_item_end, doubled |
| `dicom/no_item_end-kept` | pass | 3/3 | DICOM file no_item_end, normalized in place into an NRRD file with its elements |
| `dicom/noinfo_explicit` | pass | 9/9 | DICOM file noinfo_explicit, doubled |
| `dicom/noinfo_explicit-kept` | pass | 3/3 | DICOM file noinfo_explicit, normalized in place into an NRRD file with its elements |
| `dicom/noinfo_implicit` | pass | 9/9 | DICOM file noinfo_implicit, doubled |
| `dicom/noinfo_implicit-kept` | pass | 3/3 | DICOM file noinfo_implicit, normalized in place into an NRRD file with its elements |
| `dicom/nopreamble_short` | pass | 9/9 | DICOM file nopreamble_short, doubled |
| `dicom/nopreamble_short-kept` | pass | 3/3 | DICOM file nopreamble_short, normalized in place into an NRRD file with its elements |
| `dicom/odd_length` | pass | 9/9 | DICOM file odd_length, doubled |
| `dicom/odd_length-kept` | pass | 3/3 | DICOM file odd_length, normalized in place into an NRRD file with its elements |
| `dicom/overlay_apart` | pass | 9/9 | DICOM file overlay_apart, doubled |
| `dicom/overlay_apart-kept` | pass | 3/3 | DICOM file overlay_apart, normalized in place into an NRRD file with its elements |
| `dicom/overlay_inside` | pass | 9/9 | DICOM file overlay_inside, doubled |
| `dicom/overlay_inside-kept` | pass | 3/3 | DICOM file overlay_inside, normalized in place into an NRRD file with its elements |
| `dicom/philips` | pass | 9/9 | DICOM file philips, doubled |
| `dicom/philips-kept` | pass | 3/3 | DICOM file philips, normalized in place into an NRRD file with its elements |
| `dicom/private_implicit` | pass | 9/9 | DICOM file private_implicit, doubled |
| `dicom/private_implicit-kept` | pass | 3/3 | DICOM file private_implicit, normalized in place into an NRRD file with its elements |
| `dicom/rle16` | pass | 9/9 | DICOM file rle16, doubled |
| `dicom/rle16-kept` | pass | 3/3 | DICOM file rle16, normalized in place into an NRRD file with its elements |
| `dicom/rle32` | pass | 9/9 | DICOM file rle32, doubled |
| `dicom/rle32-kept` | pass | 3/3 | DICOM file rle32, normalized in place into an NRRD file with its elements |
| `dicom/rle8` | pass | 9/9 | DICOM file rle8, doubled |
| `dicom/rle8-kept` | pass | 3/3 | DICOM file rle8, normalized in place into an NRRD file with its elements |
| `dicom/rle_frames` | pass | 9/9 | DICOM file rle_frames, doubled |
| `dicom/rle_frames-kept` | pass | 3/3 | DICOM file rle_frames, normalized in place into an NRRD file with its elements |
| `dicom/rle_raw` | pass | 9/9 | DICOM file rle_raw, doubled |
| `dicom/rle_raw-kept` | pass | 3/3 | DICOM file rle_raw, normalized in place into an NRRD file with its elements |
| `dicom/rle_split` | pass | 9/9 | DICOM file rle_split, doubled |
| `dicom/rle_split-kept` | pass | 3/3 | DICOM file rle_split, normalized in place into an NRRD file with its elements |
| `dicom/sequences` | pass | 9/9 | DICOM file sequences, doubled |
| `dicom/sequences-kept` | pass | 3/3 | DICOM file sequences, normalized in place into an NRRD file with its elements |
| `dicom/sequences_defined` | pass | 9/9 | DICOM file sequences_defined, doubled |
| `dicom/sequences_defined-kept` | pass | 3/3 | DICOM file sequences_defined, normalized in place into an NRRD file with its elements |
| `dicom/slope` | pass | 9/9 | DICOM file slope, doubled |
| `dicom/slope-kept` | pass | 3/3 | DICOM file slope, normalized in place into an NRRD file with its elements |
| `dicom/slope2` | pass | 9/9 | DICOM file slope2, doubled |
| `dicom/slope2-kept` | pass | 3/3 | DICOM file slope2, normalized in place into an NRRD file with its elements |
| `dicom/slope_huge` | pass | 9/9 | DICOM file slope_huge, doubled |
| `dicom/slope_huge-kept` | pass | 3/3 | DICOM file slope_huge, normalized in place into an NRRD file with its elements |
| `dicom/slope_i32` | pass | 9/9 | DICOM file slope_i32, doubled |
| `dicom/slope_i32-kept` | pass | 3/3 | DICOM file slope_i32, normalized in place into an NRRD file with its elements |
| `dicom/slope_negative` | pass | 9/9 | DICOM file slope_negative, doubled |
| `dicom/slope_negative-kept` | pass | 3/3 | DICOM file slope_negative, normalized in place into an NRRD file with its elements |
| `dicom/slope_u8` | pass | 9/9 | DICOM file slope_u8, doubled |
| `dicom/slope_u8-kept` | pass | 3/3 | DICOM file slope_u8, normalized in place into an NRRD file with its elements |
| `dicom/slope_wide` | pass | 9/9 | DICOM file slope_wide, doubled |
| `dicom/slope_wide-kept` | pass | 3/3 | DICOM file slope_wide, normalized in place into an NRRD file with its elements |
| `dicom/slope_zero` | pass | 9/9 | DICOM file slope_zero, doubled |
| `dicom/slope_zero-kept` | pass | 3/3 | DICOM file slope_zero, normalized in place into an NRRD file with its elements |
| `dicom/spacing_none` | pass | 9/9 | DICOM file spacing_none, doubled |
| `dicom/spacing_none-kept` | pass | 3/3 | DICOM file spacing_none, normalized in place into an NRRD file with its elements |
| `dicom/spacing_one` | pass | 9/9 | DICOM file spacing_one, doubled |
| `dicom/spacing_one-kept` | pass | 3/3 | DICOM file spacing_one, normalized in place into an NRRD file with its elements |
| `dicom/spacing_slices_empty` | pass | 9/9 | DICOM file spacing_slices_empty, doubled |
| `dicom/spacing_slices_empty-kept` | pass | 3/3 | DICOM file spacing_slices_empty, normalized in place into an NRRD file with its elements |
| `dicom/spacing_space` | pass | 9/9 | DICOM file spacing_space, doubled |
| `dicom/spacing_space-kept` | pass | 3/3 | DICOM file spacing_space, normalized in place into an NRRD file with its elements |
| `dicom/spacing_zero` | pass | 9/9 | DICOM file spacing_zero, doubled |
| `dicom/spacing_zero-kept` | pass | 3/3 | DICOM file spacing_zero, normalized in place into an NRRD file with its elements |
| `dicom/strange_colour` | pass | 9/9 | DICOM file strange_colour, doubled |
| `dicom/strange_colour-kept` | pass | 3/3 | DICOM file strange_colour, normalized in place into an NRRD file with its elements |
| `dicom/texts` | pass | 9/9 | DICOM file texts, doubled |
| `dicom/texts-kept` | pass | 3/3 | DICOM file texts, normalized in place into an NRRD file with its elements |
| `dicom/texts_big` | pass | 9/9 | DICOM file texts_big, doubled |
| `dicom/texts_big-kept` | pass | 3/3 | DICOM file texts_big, normalized in place into an NRRD file with its elements |
| `dicom/texts_implicit` | pass | 9/9 | DICOM file texts_implicit, doubled |
| `dicom/texts_implicit-kept` | pass | 3/3 | DICOM file texts_implicit, normalized in place into an NRRD file with its elements |
| `dicom/texts_unknown` | pass | 9/9 | DICOM file texts_unknown, doubled |
| `dicom/texts_unknown-kept` | pass | 3/3 | DICOM file texts_unknown, normalized in place into an NRRD file with its elements |
| `dicom/too_few` | pass | 8/8 | DICOM file too_few, doubled |
| `dicom/too_many` | pass | 9/9 | DICOM file too_many, doubled |
| `dicom/too_many-kept` | pass | 3/3 | DICOM file too_many, normalized in place into an NRRD file with its elements |
| `dicom/trailing` | pass | 9/9 | DICOM file trailing, doubled |
| `dicom/trailing-kept` | pass | 3/3 | DICOM file trailing, normalized in place into an NRRD file with its elements |
| `dicom/twice` | pass | 9/9 | DICOM file twice, doubled |
| `dicom/twice-kept` | pass | 3/3 | DICOM file twice, normalized in place into an NRRD file with its elements |
| `dicom/u12` | pass | 9/9 | DICOM file u12, doubled |
| `dicom/u12-kept` | pass | 3/3 | DICOM file u12, normalized in place into an NRRD file with its elements |
| `dicom/u16` | pass | 9/9 | DICOM file u16, doubled |
| `dicom/u16-kept` | pass | 3/3 | DICOM file u16, normalized in place into an NRRD file with its elements |
| `dicom/u32` | pass | 9/9 | DICOM file u32, doubled |
| `dicom/u32-kept` | pass | 3/3 | DICOM file u32, normalized in place into an NRRD file with its elements |
| `dicom/u8` | pass | 9/9 | DICOM file u8, doubled |
| `dicom/u8-kept` | pass | 3/3 | DICOM file u8, normalized in place into an NRRD file with its elements |
| `dicom/udirty` | pass | 9/9 | DICOM file udirty, doubled |
| `dicom/udirty-kept` | pass | 3/3 | DICOM file udirty, normalized in place into an NRRD file with its elements |
| `dicom/un16` | pass | 9/9 | DICOM file un16, doubled |
| `dicom/un16-kept` | pass | 3/3 | DICOM file un16, normalized in place into an NRRD file with its elements |
| `dicom/unknown_explicit` | pass | 9/9 | DICOM file unknown_explicit, doubled |
| `dicom/unknown_explicit-kept` | pass | 3/3 | DICOM file unknown_explicit, normalized in place into an NRRD file with its elements |
| `dicom/unknown_sequence` | pass | 9/9 | DICOM file unknown_sequence, doubled |
| `dicom/unknown_sequence-kept` | pass | 3/3 | DICOM file unknown_sequence, normalized in place into an NRRD file with its elements |
| `dicom/ushifted` | pass | 9/9 | DICOM file ushifted, doubled |
| `dicom/ushifted-kept` | pass | 3/3 | DICOM file ushifted, normalized in place into an NRRD file with its elements |
| `dicom/vr16` | pass | 9/9 | DICOM file vr16, doubled |
| `dicom/vr16-kept` | pass | 3/3 | DICOM file vr16, normalized in place into an NRRD file with its elements |
| `dicom/wrong_group_length` | pass | 9/9 | DICOM file wrong_group_length, doubled |
| `dicom/wrong_group_length-kept` | pass | 3/3 | DICOM file wrong_group_length, normalized in place into an NRRD file with its elements |
| `dicom/ls_rgb0` | pass | 9/9 | DICOM file ls_rgb0, doubled |
| `dicom/ls_rgb0-kept` | pass | 3/3 | DICOM file ls_rgb0, normalized in place into an NRRD file with its elements |
| `dicom/ls_rgb0-channels` | pass | 9/9 | DICOM file ls_rgb0, its colours as channels |
| `dicom/ls_rgb0_frames` | pass | 9/9 | DICOM file ls_rgb0_frames, doubled |
| `dicom/ls_rgb0_frames-kept` | pass | 3/3 | DICOM file ls_rgb0_frames, normalized in place into an NRRD file with its elements |
| `dicom/ls_rgb0_frames-channels` | pass | 9/9 | DICOM file ls_rgb0_frames, its colours as channels |
| `dicom/ls_rgb1` | pass | 9/9 | DICOM file ls_rgb1, doubled |
| `dicom/ls_rgb1-kept` | pass | 3/3 | DICOM file ls_rgb1, normalized in place into an NRRD file with its elements |
| `dicom/ls_rgb1-channels` | pass | 9/9 | DICOM file ls_rgb1, its colours as channels |
| `dicom/ls_rgb1_frames` | pass | 9/9 | DICOM file ls_rgb1_frames, doubled |
| `dicom/ls_rgb1_frames-kept` | pass | 3/3 | DICOM file ls_rgb1_frames, normalized in place into an NRRD file with its elements |
| `dicom/ls_rgb1_frames-channels` | pass | 9/9 | DICOM file ls_rgb1_frames, its colours as channels |
| `dicom/ls_rgb2` | pass | 9/9 | DICOM file ls_rgb2, doubled |
| `dicom/ls_rgb2-kept` | pass | 3/3 | DICOM file ls_rgb2, normalized in place into an NRRD file with its elements |
| `dicom/ls_rgb2-channels` | pass | 9/9 | DICOM file ls_rgb2, its colours as channels |
| `dicom/ls_rgb2_frames` | pass | 9/9 | DICOM file ls_rgb2_frames, doubled |
| `dicom/ls_rgb2_frames-kept` | pass | 3/3 | DICOM file ls_rgb2_frames, normalized in place into an NRRD file with its elements |
| `dicom/ls_rgb2_frames-channels` | pass | 9/9 | DICOM file ls_rgb2_frames, its colours as channels |
| `dicom/argb` | pass | 9/9 | DICOM file argb, doubled |
| `dicom/argb-kept` | pass | 3/3 | DICOM file argb, normalized in place into an NRRD file with its elements |
| `dicom/argb-channels` | pass | 9/9 | DICOM file argb, its colours as channels |
| `dicom/ict` | pass | 9/9 | DICOM file ict, doubled |
| `dicom/ict-kept` | pass | 3/3 | DICOM file ict, normalized in place into an NRRD file with its elements |
| `dicom/ict-channels` | pass | 9/9 | DICOM file ict, its colours as channels |
| `dicom/ict_planar` | pass | 9/9 | DICOM file ict_planar, doubled |
| `dicom/ict_planar-kept` | pass | 3/3 | DICOM file ict_planar, normalized in place into an NRRD file with its elements |
| `dicom/ict_planar-channels` | pass | 9/9 | DICOM file ict_planar, its colours as channels |
| `dicom/jpeg_lossy_rgb0` | pass | 9/9 | DICOM file jpeg_lossy_rgb0, doubled |
| `dicom/jpeg_lossy_rgb0-kept` | pass | 3/3 | DICOM file jpeg_lossy_rgb0, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_lossy_rgb0-channels` | pass | 9/9 | DICOM file jpeg_lossy_rgb0, its colours as channels |
| `dicom/jpeg_lossy_rgb1` | pass | 9/9 | DICOM file jpeg_lossy_rgb1, doubled |
| `dicom/jpeg_lossy_rgb1-kept` | pass | 3/3 | DICOM file jpeg_lossy_rgb1, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_lossy_rgb1-channels` | pass | 9/9 | DICOM file jpeg_lossy_rgb1, its colours as channels |
| `dicom/jpeg_lossy_rgb2` | pass | 9/9 | DICOM file jpeg_lossy_rgb2, doubled |
| `dicom/jpeg_lossy_rgb2-kept` | pass | 3/3 | DICOM file jpeg_lossy_rgb2, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_lossy_rgb2-channels` | pass | 9/9 | DICOM file jpeg_lossy_rgb2, its colours as channels |
| `dicom/jpeg_lossy_ybr0` | pass | 9/9 | DICOM file jpeg_lossy_ybr0, doubled |
| `dicom/jpeg_lossy_ybr0-kept` | pass | 3/3 | DICOM file jpeg_lossy_ybr0, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_lossy_ybr0-channels` | pass | 9/9 | DICOM file jpeg_lossy_ybr0, its colours as channels |
| `dicom/jpeg_lossy_ybr1` | pass | 9/9 | DICOM file jpeg_lossy_ybr1, doubled |
| `dicom/jpeg_lossy_ybr1-kept` | pass | 3/3 | DICOM file jpeg_lossy_ybr1, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_lossy_ybr1-channels` | pass | 9/9 | DICOM file jpeg_lossy_ybr1, its colours as channels |
| `dicom/jpeg_lossy_ybr2` | pass | 9/9 | DICOM file jpeg_lossy_ybr2, doubled |
| `dicom/jpeg_lossy_ybr2-kept` | pass | 3/3 | DICOM file jpeg_lossy_ybr2, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_lossy_ybr2-channels` | pass | 9/9 | DICOM file jpeg_lossy_ybr2, its colours as channels |
| `dicom/jpeg_lossy_ybr4220` | pass | 9/9 | DICOM file jpeg_lossy_ybr4220, doubled |
| `dicom/jpeg_lossy_ybr4220-kept` | pass | 3/3 | DICOM file jpeg_lossy_ybr4220, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_lossy_ybr4220-channels` | pass | 9/9 | DICOM file jpeg_lossy_ybr4220, its colours as channels |
| `dicom/jpeg_lossy_ybr4221` | pass | 9/9 | DICOM file jpeg_lossy_ybr4221, doubled |
| `dicom/jpeg_lossy_ybr4221-kept` | pass | 3/3 | DICOM file jpeg_lossy_ybr4221, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_lossy_ybr4221-channels` | pass | 9/9 | DICOM file jpeg_lossy_ybr4221, its colours as channels |
| `dicom/jpeg_lossy_ybr4222` | pass | 9/9 | DICOM file jpeg_lossy_ybr4222, doubled |
| `dicom/jpeg_lossy_ybr4222-kept` | pass | 3/3 | DICOM file jpeg_lossy_ybr4222, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_lossy_ybr4222-channels` | pass | 9/9 | DICOM file jpeg_lossy_ybr4222, its colours as channels |
| `dicom/jpeg_rgb` | pass | 9/9 | DICOM file jpeg_rgb, doubled |
| `dicom/jpeg_rgb-kept` | pass | 3/3 | DICOM file jpeg_rgb, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_rgb-channels` | pass | 9/9 | DICOM file jpeg_rgb, its colours as channels |
| `dicom/jpeg_rgb_ids` | pass | 9/9 | DICOM file jpeg_rgb_ids, doubled |
| `dicom/jpeg_rgb_ids-kept` | pass | 3/3 | DICOM file jpeg_rgb_ids, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_rgb_ids-channels` | pass | 9/9 | DICOM file jpeg_rgb_ids, its colours as channels |
| `dicom/jpeg_rgb_scans` | pass | 9/9 | DICOM file jpeg_rgb_scans, doubled |
| `dicom/jpeg_rgb_scans-kept` | pass | 3/3 | DICOM file jpeg_rgb_scans, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_rgb_scans-channels` | pass | 9/9 | DICOM file jpeg_rgb_scans, its colours as channels |
| `dicom/jpeg_ybr` | pass | 9/9 | DICOM file jpeg_ybr, doubled |
| `dicom/jpeg_ybr-kept` | pass | 3/3 | DICOM file jpeg_ybr, normalized in place into an NRRD file with its elements |
| `dicom/jpeg_ybr-channels` | pass | 9/9 | DICOM file jpeg_ybr, its colours as channels |
| `dicom/no_colour_rgb` | pass | 9/9 | DICOM file no_colour_rgb, doubled |
| `dicom/no_colour_rgb-kept` | pass | 3/3 | DICOM file no_colour_rgb, normalized in place into an NRRD file with its elements |
| `dicom/no_colour_rgb-channels` | pass | 9/9 | DICOM file no_colour_rgb, its colours as channels |
| `dicom/palette` | pass | 9/9 | DICOM file palette, doubled |
| `dicom/palette-kept` | pass | 3/3 | DICOM file palette, normalized in place into an NRRD file with its elements |
| `dicom/palette-channels` | pass | 9/9 | DICOM file palette, its colours as channels |
| `dicom/palette16` | pass | 9/9 | DICOM file palette16, doubled |
| `dicom/palette16-kept` | pass | 3/3 | DICOM file palette16, normalized in place into an NRRD file with its elements |
| `dicom/palette16-channels` | pass | 9/9 | DICOM file palette16, its colours as channels |
| `dicom/palette8` | pass | 9/9 | DICOM file palette8, doubled |
| `dicom/palette8-kept` | pass | 3/3 | DICOM file palette8, normalized in place into an NRRD file with its elements |
| `dicom/palette8-channels` | pass | 9/9 | DICOM file palette8, its colours as channels |
| `dicom/palette_segments` | pass | 9/9 | DICOM file palette_segments, doubled |
| `dicom/palette_segments-kept` | pass | 3/3 | DICOM file palette_segments, normalized in place into an NRRD file with its elements |
| `dicom/palette_segments-channels` | pass | 9/9 | DICOM file palette_segments, its colours as channels |
| `dicom/rgb` | pass | 9/9 | DICOM file rgb, doubled |
| `dicom/rgb-kept` | pass | 3/3 | DICOM file rgb, normalized in place into an NRRD file with its elements |
| `dicom/rgb-channels` | pass | 9/9 | DICOM file rgb, its colours as channels |
| `dicom/rgb16` | pass | 9/9 | DICOM file rgb16, doubled |
| `dicom/rgb16-kept` | pass | 3/3 | DICOM file rgb16, normalized in place into an NRRD file with its elements |
| `dicom/rgb16-channels` | pass | 9/9 | DICOM file rgb16, its colours as channels |
| `dicom/rgb_frames` | pass | 9/9 | DICOM file rgb_frames, doubled |
| `dicom/rgb_frames-kept` | pass | 3/3 | DICOM file rgb_frames, normalized in place into an NRRD file with its elements |
| `dicom/rgb_frames-channels` | pass | 9/9 | DICOM file rgb_frames, its colours as channels |
| `dicom/rgb_lower` | pass | 9/9 | DICOM file rgb_lower, doubled |
| `dicom/rgb_lower-kept` | pass | 3/3 | DICOM file rgb_lower, normalized in place into an NRRD file with its elements |
| `dicom/rgb_lower-channels` | pass | 9/9 | DICOM file rgb_lower, its colours as channels |
| `dicom/rgb_planar` | pass | 9/9 | DICOM file rgb_planar, doubled |
| `dicom/rgb_planar-kept` | pass | 3/3 | DICOM file rgb_planar, normalized in place into an NRRD file with its elements |
| `dicom/rgb_planar-channels` | pass | 9/9 | DICOM file rgb_planar, its colours as channels |
| `dicom/rle_rgb` | pass | 9/9 | DICOM file rle_rgb, doubled |
| `dicom/rle_rgb-kept` | pass | 3/3 | DICOM file rle_rgb, normalized in place into an NRRD file with its elements |
| `dicom/rle_rgb-channels` | pass | 9/9 | DICOM file rle_rgb, its colours as channels |
| `dicom/rle_rgb16` | pass | 9/9 | DICOM file rle_rgb16, doubled |
| `dicom/rle_rgb16-kept` | pass | 3/3 | DICOM file rle_rgb16, normalized in place into an NRRD file with its elements |
| `dicom/rle_rgb16-channels` | pass | 9/9 | DICOM file rle_rgb16, its colours as channels |
| `dicom/rle_ybr` | pass | 9/9 | DICOM file rle_ybr, doubled |
| `dicom/rle_ybr-kept` | pass | 3/3 | DICOM file rle_ybr, normalized in place into an NRRD file with its elements |
| `dicom/rle_ybr-channels` | pass | 9/9 | DICOM file rle_ybr, its colours as channels |
| `dicom/ybr` | pass | 9/9 | DICOM file ybr, doubled |
| `dicom/ybr-kept` | pass | 3/3 | DICOM file ybr, normalized in place into an NRRD file with its elements |
| `dicom/ybr-channels` | pass | 9/9 | DICOM file ybr, its colours as channels |
| `dicom/ybr422` | pass | 9/9 | DICOM file ybr422, doubled |
| `dicom/ybr422-kept` | pass | 3/3 | DICOM file ybr422, normalized in place into an NRRD file with its elements |
| `dicom/ybr422-channels` | pass | 9/9 | DICOM file ybr422, its colours as channels |
| `dicom/ybr_planar` | pass | 9/9 | DICOM file ybr_planar, doubled |
| `dicom/ybr_planar-kept` | pass | 3/3 | DICOM file ybr_planar, normalized in place into an NRRD file with its elements |
| `dicom/ybr_planar-channels` | pass | 9/9 | DICOM file ybr_planar, its colours as channels |
| `dicom/ls_cut` | both-error | 1/1 | DICOM file ls_cut, doubled |
| `dicom/at_unknown` | both-error | 1/1 | DICOM file at_unknown, doubled |
| `dicom/at_waveform` | both-error | 1/1 | DICOM file at_waveform, doubled |
| `dicom/ct_positive` | both-error | 1/1 | DICOM file ct_positive, doubled |
| `dicom/cut_header` | both-error | 1/1 | DICOM file cut_header, doubled |
| `dicom/i12_padded` | both-error | 1/1 | DICOM file i12_padded, doubled |
| `dicom/i24in32` | both-error | 1/1 | DICOM file i24in32, doubled |
| `dicom/jpeg_cut` | both-error | 1/1 | DICOM file jpeg_cut, doubled |
| `dicom/jpeg_frames_split` | both-error | 1/1 | DICOM file jpeg_frames_split, doubled |
| `dicom/jpeg_missing` | both-error | 1/1 | DICOM file jpeg_missing, doubled |
| `dicom/jpeg_split` | both-error | 1/1 | DICOM file jpeg_split, doubled |
| `dicom/no_bits` | both-error | 1/1 | DICOM file no_bits, doubled |
| `dicom/no_syntax` | both-error | 1/1 | DICOM file no_syntax, doubled |
| `dicom/nopreamble_explicit` | both-error | 1/1 | DICOM file nopreamble_explicit, doubled |
| `dicom/nopreamble_implicit` | both-error | 1/1 | DICOM file nopreamble_implicit, doubled |
| `dicom/rle_broken` | both-error | 1/1 | DICOM file rle_broken, doubled |
| `dicom/rle_missing` | both-error | 1/1 | DICOM file rle_missing, doubled |
| `dicom/u12_padded` | both-error | 1/1 | DICOM file u12_padded, doubled |
| `dicom/u24in32` | both-error | 1/1 | DICOM file u24in32, doubled |
| `dicom/u64` | both-error | 1/1 | DICOM file u64, doubled |
| `dicom-written/ras` | pass | 3/3 | a volume in RAS+, in frames of lossless JPEG 2000 |
| `dicom-written/lps` | pass | 3/3 | a volume along DICOM's own axes |
| `dicom-written/oblique` | pass | 3/3 | an oblique volume: orientation and positions |
| `dicom-written/large` | pass | 3/3 | frames of several code-blocks |
| `dicom-written/las` | pass | 4/4 | left-handed axes: ITK's slice positions run the other way (ITK-165) |
| `dicom-written/oblique-las` | pass | 4/4 | left-handed axes: ITK's slice positions run the other way (ITK-165) |
| `dicom-written/series` | pass | 3/3 | a series: ITK mixes its volumes' slices (ITK-164) |
| `dicom-written/tiny` | both-error | 2/2 | noise in a few voxels: ANTs crashes (ITK-166) |
| `dicom-written/column` | both-error | 2/2 | slices of one column: refused (ITK-166) |
| `dicom-written/one-slice` | pass | 3/3 | a volume of one slice: its place is lost (ITK-135) |
| `dicom-written/slice` | pass | 3/3 | a slice, named .DICOM |
| `dicom-written/slice-dcm` | pass | 3/3 | a slice, named .DCM |
| `dicom-written/planes` | pass | 3/3 | TriPlanarView, named .dicom |
| `dicom-written/colours` | pass | 3/3 | a tensor image's colours, not compressed |
| `dicom-written/slice-wide-type-0` | pass | 4/4 | a slice of char |
| `dicom-written/volume-type-0` | both-error | 1/1 | a volume of char: bytes and words without a sign only |
| `dicom-written/slice-wide-type-1` | pass | 4/4 | a slice of unsigned char |
| `dicom-written/volume-type-1` | pass | 3/3 | a volume of unsigned char: bytes and words without a sign only |
| `dicom-written/slice-wide-type-2` | pass | 4/4 | a slice of short |
| `dicom-written/volume-type-2` | both-error | 1/1 | a volume of short: bytes and words without a sign only |
| `dicom-written/slice-wide-type-3` | pass | 4/4 | a slice of unsigned short |
| `dicom-written/volume-type-3` | pass | 3/3 | a volume of unsigned short: bytes and words without a sign only |
| `dicom-written/slice-wide-type-4` | pass | 4/4 | a slice of int (ITK-167) |
| `dicom-written/slice-huge-type-4` | pass | 4/4 | a slice of int (ITK-167) |
| `dicom-written/volume-type-4` | both-error | 1/1 | a volume of int: bytes and words without a sign only |
| `dicom-written/slice-wide-type-5` | pass | 4/4 | a slice of unsigned int (ITK-167) |
| `dicom-written/slice-huge-type-5` | pass | 4/4 | a slice of unsigned int (ITK-167) |
| `dicom-written/volume-type-5` | both-error | 1/1 | a volume of unsigned int: bytes and words without a sign only |
| `dicom-written/slice-wide-type-6` | both-error | 1/1 | a slice of float |
| `dicom-written/volume-type-6` | both-error | 1/1 | a volume of float: bytes and words without a sign only |
| `dicom-written/slice-wide-type-7` | both-error | 1/1 | a slice of double |
| `dicom-written/volume-type-7` | both-error | 1/1 | a volume of double: bytes and words without a sign only |
| `minc/back` | pass | 9/9 | MINC file back, doubled |
| `minc/back-kept-nrrd` | pass | 3/3 | MINC file back, normalized in place into .nrrd with its dictionary |
| `minc/back-kept-mnc` | pass | 3/3 | MINC file back, normalized in place into .mnc with its dictionary |
| `minc/back_x` | pass | 9/9 | MINC file back_x, doubled |
| `minc/back_x-kept-nrrd` | pass | 3/3 | MINC file back_x, normalized in place into .nrrd with its dictionary |
| `minc/back_x-kept-mnc` | pass | 3/3 | MINC file back_x, normalized in place into .mnc with its dictionary |
| `minc/bare` | pass | 9/9 | MINC file bare, doubled |
| `minc/bare-kept-nrrd` | pass | 3/3 | MINC file bare, normalized in place into .nrrd with its dictionary |
| `minc/bare-kept-mnc` | pass | 3/3 | MINC file bare, normalized in place into .mnc with its dictionary |
| `minc/chunks` | pass | 9/9 | MINC file chunks, doubled |
| `minc/chunks-kept-nrrd` | pass | 3/3 | MINC file chunks, normalized in place into .nrrd with its dictionary |
| `minc/chunks-kept-mnc` | pass | 3/3 | MINC file chunks, normalized in place into .mnc with its dictionary |
| `minc/f4` | pass | 9/9 | MINC file f4, doubled |
| `minc/f4-kept-nrrd` | pass | 3/3 | MINC file f4, normalized in place into .nrrd with its dictionary |
| `minc/f4-kept-mnc` | pass | 3/3 | MINC file f4, normalized in place into .mnc with its dictionary |
| `minc/f4_big` | pass | 9/9 | MINC file f4_big, doubled |
| `minc/f4_big-kept-nrrd` | pass | 3/3 | MINC file f4_big, normalized in place into .nrrd with its dictionary |
| `minc/f4_big-kept-mnc` | pass | 3/3 | MINC file f4_big, normalized in place into .mnc with its dictionary |
| `minc/f4_scaled` | pass | 9/9 | MINC file f4_scaled, doubled |
| `minc/f4_scaled-kept-nrrd` | pass | 3/3 | MINC file f4_scaled, normalized in place into .nrrd with its dictionary |
| `minc/f4_scaled-kept-mnc` | pass | 3/3 | MINC file f4_scaled, normalized in place into .mnc with its dictionary |
| `minc/f8` | pass | 9/9 | MINC file f8, doubled |
| `minc/f8-kept-nrrd` | pass | 3/3 | MINC file f8, normalized in place into .nrrd with its dictionary |
| `minc/f8-kept-mnc` | pass | 3/3 | MINC file f8, normalized in place into .mnc with its dictionary |
| `minc/f8_big` | pass | 9/9 | MINC file f8_big, doubled |
| `minc/f8_big-kept-nrrd` | pass | 3/3 | MINC file f8_big, normalized in place into .nrrd with its dictionary |
| `minc/f8_big-kept-mnc` | pass | 3/3 | MINC file f8_big, normalized in place into .mnc with its dictionary |
| `minc/f8_scaled` | pass | 9/9 | MINC file f8_scaled, doubled |
| `minc/f8_scaled-kept-nrrd` | pass | 3/3 | MINC file f8_scaled, normalized in place into .nrrd with its dictionary |
| `minc/f8_scaled-kept-mnc` | pass | 3/3 | MINC file f8_scaled, normalized in place into .mnc with its dictionary |
| `minc/i1` | pass | 9/9 | MINC file i1, doubled |
| `minc/i1-kept-nrrd` | pass | 3/3 | MINC file i1, normalized in place into .nrrd with its dictionary |
| `minc/i1-kept-mnc` | pass | 3/3 | MINC file i1, normalized in place into .mnc with its dictionary |
| `minc/i1_scaled` | pass | 9/9 | MINC file i1_scaled, doubled |
| `minc/i1_scaled-kept-nrrd` | pass | 3/3 | MINC file i1_scaled, normalized in place into .nrrd with its dictionary |
| `minc/i1_scaled-kept-mnc` | pass | 3/3 | MINC file i1_scaled, normalized in place into .mnc with its dictionary |
| `minc/i2` | pass | 9/9 | MINC file i2, doubled |
| `minc/i2-kept-nrrd` | pass | 3/3 | MINC file i2, normalized in place into .nrrd with its dictionary |
| `minc/i2-kept-mnc` | pass | 3/3 | MINC file i2, normalized in place into .mnc with its dictionary |
| `minc/i2_big` | pass | 9/9 | MINC file i2_big, doubled |
| `minc/i2_big-kept-nrrd` | pass | 3/3 | MINC file i2_big, normalized in place into .nrrd with its dictionary |
| `minc/i2_big-kept-mnc` | pass | 3/3 | MINC file i2_big, normalized in place into .mnc with its dictionary |
| `minc/i2_scaled` | pass | 9/9 | MINC file i2_scaled, doubled |
| `minc/i2_scaled-kept-nrrd` | pass | 3/3 | MINC file i2_scaled, normalized in place into .nrrd with its dictionary |
| `minc/i2_scaled-kept-mnc` | pass | 3/3 | MINC file i2_scaled, normalized in place into .mnc with its dictionary |
| `minc/i4` | pass | 9/9 | MINC file i4, doubled |
| `minc/i4-kept-nrrd` | pass | 3/3 | MINC file i4, normalized in place into .nrrd with its dictionary |
| `minc/i4-kept-mnc` | pass | 3/3 | MINC file i4, normalized in place into .mnc with its dictionary |
| `minc/i4_big_scaled` | pass | 9/9 | MINC file i4_big_scaled, doubled |
| `minc/i4_big_scaled-kept-nrrd` | pass | 3/3 | MINC file i4_big_scaled, normalized in place into .nrrd with its dictionary |
| `minc/i4_big_scaled-kept-mnc` | pass | 3/3 | MINC file i4_big_scaled, normalized in place into .mnc with its dictionary |
| `minc/i4_scaled` | pass | 9/9 | MINC file i4_scaled, doubled |
| `minc/i4_scaled-kept-nrrd` | pass | 3/3 | MINC file i4_scaled, normalized in place into .nrrd with its dictionary |
| `minc/i4_scaled-kept-mnc` | pass | 3/3 | MINC file i4_scaled, normalized in place into .mnc with its dictionary |
| `minc/in_order` | pass | 9/9 | MINC file in_order, doubled |
| `minc/in_order-kept-nrrd` | pass | 3/3 | MINC file in_order, normalized in place into .nrrd with its dictionary |
| `minc/in_order-kept-mnc` | pass | 3/3 | MINC file in_order, normalized in place into .mnc with its dictionary |
| `minc/integer` | pass | 9/9 | MINC file integer, doubled |
| `minc/integer-kept-nrrd` | pass | 3/3 | MINC file integer, normalized in place into .nrrd with its dictionary |
| `minc/integer-kept-mnc` | pass | 3/3 | MINC file integer, normalized in place into .mnc with its dictionary |
| `minc/irregular` | pass | 9/9 | MINC file irregular, doubled |
| `minc/irregular-kept-nrrd` | pass | 3/3 | MINC file irregular, normalized in place into .nrrd with its dictionary |
| `minc/irregular-kept-mnc` | pass | 3/3 | MINC file irregular, normalized in place into .mnc with its dictionary |
| `minc/label` | pass | 9/9 | MINC file label, doubled |
| `minc/label-kept-nrrd` | pass | 3/3 | MINC file label, normalized in place into .nrrd with its dictionary |
| `minc/label-kept-mnc` | pass | 3/3 | MINC file label, normalized in place into .mnc with its dictionary |
| `minc/line` | pass | 9/9 | MINC file line, doubled |
| `minc/line-kept-nrrd` | pass | 3/3 | MINC file line, normalized in place into .nrrd with its dictionary |
| `minc/line-kept-mnc` | pass | 3/3 | MINC file line, normalized in place into .mnc with its dictionary |
| `minc/name-MNC` | pass | 9/9 | MINC file name.MNC, doubled |
| `minc/name-MNC-kept-nrrd` | pass | 3/3 | MINC file name.MNC, normalized in place into .nrrd with its dictionary |
| `minc/name-MNC-kept-mnc` | pass | 3/3 | MINC file name.MNC, normalized in place into .mnc with its dictionary |
| `minc/no_class` | pass | 9/9 | MINC file no_class, doubled |
| `minc/no_class-kept-nrrd` | pass | 3/3 | MINC file no_class, normalized in place into .nrrd with its dictionary |
| `minc/no_class-kept-mnc` | pass | 3/3 | MINC file no_class, normalized in place into .mnc with its dictionary |
| `minc/notes` | pass | 9/9 | MINC file notes, doubled |
| `minc/notes-kept-nrrd` | pass | 3/3 | MINC file notes, normalized in place into .nrrd with its dictionary |
| `minc/notes-kept-mnc` | pass | 3/3 | MINC file notes, normalized in place into .mnc with its dictionary |
| `minc/notes_v18` | pass | 9/9 | MINC file notes_v18, doubled |
| `minc/notes_v18-kept-nrrd` | pass | 3/3 | MINC file notes_v18, normalized in place into .nrrd with its dictionary |
| `minc/notes_v18-kept-mnc` | pass | 3/3 | MINC file notes_v18, normalized in place into .mnc with its dictionary |
| `minc/only_max` | pass | 9/9 | MINC file only_max, doubled |
| `minc/only_max-kept-nrrd` | pass | 3/3 | MINC file only_max, normalized in place into .nrrd with its dictionary |
| `minc/only_max-kept-mnc` | pass | 3/3 | MINC file only_max, normalized in place into .mnc with its dictionary |
| `minc/plane` | pass | 9/9 | MINC file plane, doubled |
| `minc/plane-kept-nrrd` | pass | 3/3 | MINC file plane, normalized in place into .nrrd with its dictionary |
| `minc/plane-kept-mnc` | pass | 3/3 | MINC file plane, normalized in place into .mnc with its dictionary |
| `minc/rows` | pass | 9/9 | MINC file rows, doubled |
| `minc/rows-kept-nrrd` | pass | 3/3 | MINC file rows, normalized in place into .nrrd with its dictionary |
| `minc/rows-kept-mnc` | pass | 3/3 | MINC file rows, normalized in place into .mnc with its dictionary |
| `minc/shorter` | pass | 9/9 | MINC file shorter, doubled |
| `minc/shorter-kept-nrrd` | pass | 3/3 | MINC file shorter, normalized in place into .nrrd with its dictionary |
| `minc/shorter-kept-mnc` | pass | 3/3 | MINC file shorter, normalized in place into .mnc with its dictionary |
| `minc/slices` | pass | 9/9 | MINC file slices, doubled |
| `minc/slices-kept-nrrd` | pass | 3/3 | MINC file slices, normalized in place into .nrrd with its dictionary |
| `minc/slices-kept-mnc` | pass | 3/3 | MINC file slices, normalized in place into .mnc with its dictionary |
| `minc/slices_all` | pass | 9/9 | MINC file slices_all, doubled |
| `minc/slices_all-kept-nrrd` | pass | 3/3 | MINC file slices_all, normalized in place into .nrrd with its dictionary |
| `minc/slices_all-kept-mnc` | pass | 3/3 | MINC file slices_all, normalized in place into .mnc with its dictionary |
| `minc/slices_float` | pass | 9/9 | MINC file slices_float, doubled |
| `minc/slices_float-kept-nrrd` | pass | 3/3 | MINC file slices_float, normalized in place into .nrrd with its dictionary |
| `minc/slices_float-kept-mnc` | pass | 3/3 | MINC file slices_float, normalized in place into .mnc with its dictionary |
| `minc/u1` | pass | 9/9 | MINC file u1, doubled |
| `minc/u1-kept-nrrd` | pass | 3/3 | MINC file u1, normalized in place into .nrrd with its dictionary |
| `minc/u1-kept-mnc` | pass | 3/3 | MINC file u1, normalized in place into .mnc with its dictionary |
| `minc/u1_scaled` | pass | 9/9 | MINC file u1_scaled, doubled |
| `minc/u1_scaled-kept-nrrd` | pass | 3/3 | MINC file u1_scaled, normalized in place into .nrrd with its dictionary |
| `minc/u1_scaled-kept-mnc` | pass | 3/3 | MINC file u1_scaled, normalized in place into .mnc with its dictionary |
| `minc/u2` | pass | 9/9 | MINC file u2, doubled |
| `minc/u2-kept-nrrd` | pass | 3/3 | MINC file u2, normalized in place into .nrrd with its dictionary |
| `minc/u2-kept-mnc` | pass | 3/3 | MINC file u2, normalized in place into .mnc with its dictionary |
| `minc/u2_scaled` | pass | 9/9 | MINC file u2_scaled, doubled |
| `minc/u2_scaled-kept-nrrd` | pass | 3/3 | MINC file u2_scaled, normalized in place into .nrrd with its dictionary |
| `minc/u2_scaled-kept-mnc` | pass | 3/3 | MINC file u2_scaled, normalized in place into .mnc with its dictionary |
| `minc/u4` | pass | 9/9 | MINC file u4, doubled |
| `minc/u4-kept-nrrd` | pass | 3/3 | MINC file u4, normalized in place into .nrrd with its dictionary |
| `minc/u4-kept-mnc` | pass | 3/3 | MINC file u4, normalized in place into .mnc with its dictionary |
| `minc/u4_scaled` | pass | 9/9 | MINC file u4_scaled, doubled |
| `minc/u4_scaled-kept-nrrd` | pass | 3/3 | MINC file u4_scaled, normalized in place into .nrrd with its dictionary |
| `minc/u4_scaled-kept-mnc` | pass | 3/3 | MINC file u4_scaled, normalized in place into .mnc with its dictionary |
| `minc/unsaid` | pass | 9/9 | MINC file unsaid, doubled |
| `minc/unsaid-kept-nrrd` | pass | 3/3 | MINC file unsaid, normalized in place into .nrrd with its dictionary |
| `minc/unsaid-kept-mnc` | pass | 3/3 | MINC file unsaid, normalized in place into .mnc with its dictionary |
| `minc/xyz_slices` | pass | 9/9 | MINC file xyz_slices, doubled |
| `minc/xyz_slices-kept-nrrd` | pass | 3/3 | MINC file xyz_slices, normalized in place into .nrrd with its dictionary |
| `minc/xyz_slices-kept-mnc` | pass | 3/3 | MINC file xyz_slices, normalized in place into .mnc with its dictionary |
| `minc/xzy` | pass | 9/9 | MINC file xzy, doubled |
| `minc/xzy-kept-nrrd` | pass | 3/3 | MINC file xzy, normalized in place into .nrrd with its dictionary |
| `minc/xzy-kept-mnc` | pass | 3/3 | MINC file xzy, normalized in place into .mnc with its dictionary |
| `minc/yxz_back` | pass | 9/9 | MINC file yxz_back, doubled |
| `minc/yxz_back-kept-nrrd` | pass | 3/3 | MINC file yxz_back, normalized in place into .nrrd with its dictionary |
| `minc/yxz_back-kept-mnc` | pass | 3/3 | MINC file yxz_back, normalized in place into .mnc with its dictionary |
| `minc/time` | pass | 9/9 | MINC file time, doubled |
| `minc/time-kept-nrrd` | pass | 3/3 | MINC file time, normalized in place into .nrrd with its dictionary |
| `minc/time-kept-mnc` | pass | 3/3 | MINC file time, normalized in place into .mnc with its dictionary |
| `minc/time_back` | pass | 9/9 | MINC file time_back, doubled |
| `minc/time_back-kept-nrrd` | pass | 3/3 | MINC file time_back, normalized in place into .nrrd with its dictionary |
| `minc/time_back-kept-mnc` | pass | 3/3 | MINC file time_back, normalized in place into .mnc with its dictionary |
| `minc/time_last` | pass | 9/9 | MINC file time_last, doubled |
| `minc/time_last-kept-nrrd` | pass | 3/3 | MINC file time_last, normalized in place into .nrrd with its dictionary |
| `minc/time_last-kept-mnc` | pass | 3/3 | MINC file time_last, normalized in place into .mnc with its dictionary |
| `minc/time_plain` | pass | 9/9 | MINC file time_plain, doubled |
| `minc/time_plain-kept-nrrd` | pass | 3/3 | MINC file time_plain, normalized in place into .nrrd with its dictionary |
| `minc/time_plain-kept-mnc` | pass | 3/3 | MINC file time_plain, normalized in place into .mnc with its dictionary |
| `minc/colour` | pass | 9/9 | MINC file colour, doubled |
| `minc/colour-kept-nrrd` | pass | 3/3 | MINC file colour, normalized in place into .nrrd with its dictionary |
| `minc/colour-kept-mnc` | pass | 3/3 | MINC file colour, normalized in place into .mnc with its dictionary |
| `minc/colour-channels` | pass | 3/3 | MINC file colour, its components as channels |
| `minc/vector` | pass | 9/9 | MINC file vector, doubled |
| `minc/vector-kept-nrrd` | pass | 3/3 | MINC file vector, normalized in place into .nrrd with its dictionary |
| `minc/vector-kept-mnc` | pass | 3/3 | MINC file vector, normalized in place into .mnc with its dictionary |
| `minc/vector-channels` | pass | 3/3 | MINC file vector, its components as channels |
| `minc/vector_first` | pass | 9/9 | MINC file vector_first, doubled |
| `minc/vector_first-kept-nrrd` | pass | 3/3 | MINC file vector_first, normalized in place into .nrrd with its dictionary |
| `minc/vector_first-kept-mnc` | pass | 3/3 | MINC file vector_first, normalized in place into .mnc with its dictionary |
| `minc/vector_first-channels` | pass | 3/3 | MINC file vector_first, its components as channels |
| `minc/compound` | both-error | 1/1 | MINC file compound, doubled |
| `minc/empty` | both-error | 1/1 | MINC file empty, doubled |
| `minc/frequency` | both-error | 1/1 | MINC file frequency, doubled |
| `minc/long` | both-error | 1/1 | MINC file long, doubled |
| `minc/longer` | both-error | 1/1 | MINC file longer, doubled |
| `minc/minc1` | both-error | 1/1 | MINC file minc1, doubled |
| `minc/no_axes` | both-error | 1/1 | MINC file no_axes, doubled |
| `minc/no_order` | both-error | 1/1 | MINC file no_order, doubled |
| `minc/notes_new` | both-error | 1/1 | MINC file notes_new, doubled |
| `minc/strange` | both-error | 1/1 | MINC file strange, doubled |
| `minc/text` | both-error | 1/1 | MINC file text, doubled |
| `minc/time_one` | both-error | 1/1 | MINC file time_one, doubled |
| `minc/time_vector` | both-error | 1/1 | MINC file time_vector, doubled |
| `minc/two_axes` | both-error | 1/1 | MINC file two_axes, doubled |
| `jpeg2000/plain` | pass | 9/9 | JPEG 2000 file plain, doubled |
| `jpeg2000/wide16` | pass | 9/9 | JPEG 2000 file wide16, doubled |
| `jpeg2000/whole` | pass | 9/9 | JPEG 2000 file whole, doubled |
| `jpeg2000/levels1` | pass | 9/9 | JPEG 2000 file levels1, doubled |
| `jpeg2000/levels2` | pass | 9/9 | JPEG 2000 file levels2, doubled |
| `jpeg2000/levels5` | pass | 9/9 | JPEG 2000 file levels5, doubled |
| `jpeg2000/point` | pass | 9/9 | JPEG 2000 file point, doubled |
| `jpeg2000/row` | pass | 9/9 | JPEG 2000 file row, doubled |
| `jpeg2000/column` | pass | 9/9 | JPEG 2000 file column, doubled |
| `jpeg2000/two` | pass | 9/9 | JPEG 2000 file two, doubled |
| `jpeg2000/thin` | pass | 9/9 | JPEG 2000 file thin, doubled |
| `jpeg2000/blocks4x4` | pass | 9/9 | JPEG 2000 file blocks4x4, doubled |
| `jpeg2000/blocks64x16` | pass | 9/9 | JPEG 2000 file blocks64x16, doubled |
| `jpeg2000/blocks4x256` | pass | 9/9 | JPEG 2000 file blocks4x256, doubled |
| `jpeg2000/precincts` | pass | 9/9 | JPEG 2000 file precincts, doubled |
| `jpeg2000/order_lrcp` | pass | 9/9 | JPEG 2000 file order_lrcp, doubled |
| `jpeg2000/order_rlcp` | pass | 9/9 | JPEG 2000 file order_rlcp, doubled |
| `jpeg2000/order_rpcl` | pass | 9/9 | JPEG 2000 file order_rpcl, doubled |
| `jpeg2000/order_pcrl` | pass | 9/9 | JPEG 2000 file order_pcrl, doubled |
| `jpeg2000/order_cprl` | pass | 9/9 | JPEG 2000 file order_cprl, doubled |
| `jpeg2000/layers` | pass | 9/9 | JPEG 2000 file layers, doubled |
| `jpeg2000/layers_whole` | pass | 9/9 | JPEG 2000 file layers_whole, doubled |
| `jpeg2000/tiles` | pass | 9/9 | JPEG 2000 file tiles, doubled |
| `jpeg2000/tiles_odd` | pass | 9/9 | JPEG 2000 file tiles_odd, doubled |
| `jpeg2000/lossy` | pass | 9/9 | JPEG 2000 file lossy, doubled |
| `jpeg2000/lossy_fine` | pass | 9/9 | JPEG 2000 file lossy_fine, doubled |
| `jpeg2000/lossy_tiles` | pass | 9/9 | JPEG 2000 file lossy_tiles, doubled |
| `jpeg2000/lossy16` | pass | 9/9 | JPEG 2000 file lossy16, doubled |
| `jpeg2000/lossy_point` | pass | 9/9 | JPEG 2000 file lossy_point, doubled |
| `jpeg2000/signed` | pass | 9/9 | JPEG 2000 file signed, doubled |
| `jpeg2000/lengths` | pass | 9/9 | JPEG 2000 file lengths, doubled |
| `jpeg2000/stream-j2k` | pass | 9/9 | JPEG 2000 file stream.j2k, doubled |
| `jpeg2000/style_bypass-j2k` | pass | 9/9 | JPEG 2000 file style_bypass.j2k, doubled |
| `jpeg2000/style_reset-j2k` | pass | 9/9 | JPEG 2000 file style_reset.j2k, doubled |
| `jpeg2000/style_terminate-j2k` | pass | 9/9 | JPEG 2000 file style_terminate.j2k, doubled |
| `jpeg2000/style_causal-j2k` | pass | 9/9 | JPEG 2000 file style_causal.j2k, doubled |
| `jpeg2000/style_predictable-j2k` | pass | 9/9 | JPEG 2000 file style_predictable.j2k, doubled |
| `jpeg2000/style_segmentation-j2k` | pass | 9/9 | JPEG 2000 file style_segmentation.j2k, doubled |
| `jpeg2000/style_bypass_terminate-j2k` | pass | 9/9 | JPEG 2000 file style_bypass_terminate.j2k, doubled |
| `jpeg2000/style_every-j2k` | pass | 9/9 | JPEG 2000 file style_every.j2k, doubled |
| `jpeg2000/style_bypass16-j2k` | pass | 9/9 | JPEG 2000 file style_bypass16.j2k, doubled |
| `jpeg2000/style_every16-j2k` | pass | 9/9 | JPEG 2000 file style_every16.j2k, doubled |
| `jpeg2000/markers-j2k` | pass | 9/9 | JPEG 2000 file markers.j2k, doubled |
| `jpeg2000/region-j2k` | pass | 9/9 | JPEG 2000 file region.j2k, doubled |
| `jpeg2000/signed16-j2k` | pass | 9/9 | JPEG 2000 file signed16.j2k, doubled |
| `jpeg2000/rgb` | pass | 9/9 | JPEG 2000 file rgb, doubled |
| `jpeg2000/rgb-channels` | pass | 9/9 | JPEG 2000 file rgb, its colours as channels |
| `jpeg2000/rgb_apart` | pass | 9/9 | JPEG 2000 file rgb_apart, doubled |
| `jpeg2000/rgb_apart-channels` | pass | 9/9 | JPEG 2000 file rgb_apart, its colours as channels |
| `jpeg2000/rgb_lossy` | pass | 9/9 | JPEG 2000 file rgb_lossy, doubled |
| `jpeg2000/rgb_lossy-channels` | pass | 9/9 | JPEG 2000 file rgb_lossy, its colours as channels |
| `jpeg2000/rgb_lossy_apart` | pass | 9/9 | JPEG 2000 file rgb_lossy_apart, doubled |
| `jpeg2000/rgb_lossy_apart-channels` | pass | 9/9 | JPEG 2000 file rgb_lossy_apart, its colours as channels |
| `jpeg2000/rgb_tiles` | pass | 9/9 | JPEG 2000 file rgb_tiles, doubled |
| `jpeg2000/rgb_tiles-channels` | pass | 9/9 | JPEG 2000 file rgb_tiles, its colours as channels |
| `jpeg2000/rgba` | pass | 9/9 | JPEG 2000 file rgba, doubled |
| `jpeg2000/rgba-channels` | pass | 9/9 | JPEG 2000 file rgba, its colours as channels |
| `jpeg2000/la` | pass | 9/9 | JPEG 2000 file la, doubled |
| `jpeg2000/la-channels` | pass | 9/9 | JPEG 2000 file la, its colours as channels |
| `jpeg2000/own_coding-j2k` | pass | 9/9 | JPEG 2000 file own_coding.j2k, doubled |
| `jpeg2000/own_coding-j2k-channels` | pass | 9/9 | JPEG 2000 file own_coding.j2k, its colours as channels |
| `jpeg2000/changes-j2k` | pass | 9/9 | JPEG 2000 file changes.j2k, doubled |
| `jpeg2000/changes-j2k-channels` | pass | 9/9 | JPEG 2000 file changes.j2k, its colours as channels |
| `jpeg2000/order_rare-j2k` | pass | 9/9 | JPEG 2000 file order_rare.j2k, doubled |
| `jpeg2000/order_rare-j2k-channels` | pass | 9/9 | JPEG 2000 file order_rare.j2k, its colours as channels |
| `jpeg2000/shifted` | pass | 8/8 | JPEG 2000 file shifted, doubled |
| `jpeg2000/shifted_tiles` | pass | 8/8 | JPEG 2000 file shifted_tiles, doubled |
| `jpeg2000/stretched-j2k` | pass | 8/8 | JPEG 2000 file stretched.j2k, doubled |
| `jpeg2000/rgb16-j2k` | pass | 8/8 | JPEG 2000 file rgb16.j2k, doubled |
| `jpeg2000/rgb_lrcp` | both-error | 1/1 | JPEG 2000 file rgb_lrcp, doubled |
| `jpeg2000/rgb_rlcp` | both-error | 1/1 | JPEG 2000 file rgb_rlcp, doubled |
| `jpeg2000/rgb_rpcl` | both-error | 1/1 | JPEG 2000 file rgb_rpcl, doubled |
| `jpeg2000/rgb_pcrl` | both-error | 1/1 | JPEG 2000 file rgb_pcrl, doubled |
| `jpeg2000/rgb_cprl` | both-error | 1/1 | JPEG 2000 file rgb_cprl, doubled |
| `jpeg2000/heads_main-j2k` | both-error | 1/1 | JPEG 2000 file heads_main.j2k, doubled |
| `jpeg2000/heads_tile-j2k` | both-error | 1/1 | JPEG 2000 file heads_tile.j2k, doubled |
| `jpeg2000/markers_start-j2k` | both-error | 1/1 | JPEG 2000 file markers_start.j2k, doubled |
| `jpeg2000/bits12-j2k` | both-error | 1/1 | JPEG 2000 file bits12.j2k, doubled |
| `jpeg2000/stream-jpt` | both-error | 1/1 | JPEG 2000 file stream.jpt, doubled |
| `jpeg2000/stream-J2K` | both-error | 1/1 | JPEG 2000 file stream.J2K, doubled |
| `jpeg2000/stream_as-jp2` | both-error | 1/1 | JPEG 2000 file stream_as.jp2, doubled |
| `jpeg2000/file_as-j2k` | both-error | 1/1 | JPEG 2000 file file_as.j2k, doubled |
| `jpeg2000/cut-j2k` | both-error | 1/1 | JPEG 2000 file cut.j2k, doubled |
| `jpeg2000/cut_end-j2k` | both-error | 1/1 | JPEG 2000 file cut_end.j2k, doubled |
| `jpeg2000/cut_head-j2k` | both-error | 1/1 | JPEG 2000 file cut_head.j2k, doubled |
| `jpeg2000/cut-jp2` | both-error | 1/1 | JPEG 2000 file cut.jp2, doubled |
| `jpeg2000/cut_tiles-j2k` | both-error | 1/1 | JPEG 2000 file cut_tiles.j2k, doubled |
| `jpeg2000/halves` | expected-divergence | 2/2 | a JPEG 2000 file with colours at half the size |
| `jpeg2000/write-jp2-2d` | pass | 3/3 | 8-bit integers in 2D as .jp2: the first slice |
| `jpeg2000/write-jp2-3d` | pass | 3/3 | 8-bit integers in 3D as .jp2: the first slice |
| `jpeg2000/write-jp2-4d` | pass | 3/3 | 8-bit integers in 4D as .jp2: the first slice |
| `jpeg2000/write-jp2-float` | pass | 3/3 | 32-bit floats as .jp2: a file without a picture (ITK-159) |
| `jpeg2000/write-jp2-colours` | pass | 3/3 | a tensor image's colours as .jp2: the first slice |
| `jpeg2000/write-j2k-2d` | pass | 3/3 | 8-bit integers in 2D as .j2k: the first slice |
| `jpeg2000/write-j2k-3d` | pass | 3/3 | 8-bit integers in 3D as .j2k: the first slice |
| `jpeg2000/write-j2k-4d` | pass | 3/3 | 8-bit integers in 4D as .j2k: the first slice |
| `jpeg2000/write-j2k-float` | pass | 3/3 | 32-bit floats as .j2k: a file without a picture (ITK-159) |
| `jpeg2000/write-j2k-colours` | pass | 3/3 | a tensor image's colours as .j2k: the first slice |
| `tiff/g8-tiles` | pass | 10/10 | TIFF file g8-tiles, doubled |
| `tiff/g16-tiles` | pass | 10/10 | TIFF file g16-tiles, doubled |
| `tiff/rgb-tiles` | pass | 9/9 | TIFF file rgb-tiles, doubled |
| `tiff/rgb-tiles-channels` | pass | 9/9 | TIFF file rgb-tiles, its colours as channels |
| `tiff/rgb16-tiles` | pass | 9/9 | TIFF file rgb16-tiles, doubled |
| `tiff/rgb16-tiles-channels` | pass | 9/9 | TIFF file rgb16-tiles, its colours as channels |
| `tiff/g8-tiles-zip` | pass | 10/10 | TIFF file g8-tiles-zip, doubled |
| `tiff/g16-tiles-zip` | pass | 10/10 | TIFF file g16-tiles-zip, doubled |
| `tiff/rgb-tiles-zip` | pass | 9/9 | TIFF file rgb-tiles-zip, doubled |
| `tiff/rgb-tiles-zip-channels` | pass | 9/9 | TIFF file rgb-tiles-zip, its colours as channels |
| `tiff/rgb16-tiles-zip` | pass | 9/9 | TIFF file rgb16-tiles-zip, doubled |
| `tiff/rgb16-tiles-zip-channels` | pass | 9/9 | TIFF file rgb16-tiles-zip, its colours as channels |
| `tiff/g8-tiles-pred` | pass | 10/10 | TIFF file g8-tiles-pred, doubled |
| `tiff/g16-tiles-pred` | pass | 10/10 | TIFF file g16-tiles-pred, doubled |
| `tiff/rgb-tiles-pred` | pass | 9/9 | TIFF file rgb-tiles-pred, doubled |
| `tiff/rgb-tiles-pred-channels` | pass | 9/9 | TIFF file rgb-tiles-pred, its colours as channels |
| `tiff/rgb16-tiles-pred` | pass | 9/9 | TIFF file rgb16-tiles-pred, doubled |
| `tiff/rgb16-tiles-pred-channels` | pass | 9/9 | TIFF file rgb16-tiles-pred, its colours as channels |
| `tiff/g8-tiles-be` | pass | 10/10 | TIFF file g8-tiles-be, doubled |
| `tiff/g16-tiles-be` | pass | 10/10 | TIFF file g16-tiles-be, doubled |
| `tiff/rgb-tiles-be` | pass | 9/9 | TIFF file rgb-tiles-be, doubled |
| `tiff/rgb-tiles-be-channels` | pass | 9/9 | TIFF file rgb-tiles-be, its colours as channels |
| `tiff/rgb16-tiles-be` | pass | 9/9 | TIFF file rgb16-tiles-be, doubled |
| `tiff/rgb16-tiles-be-channels` | pass | 9/9 | TIFF file rgb16-tiles-be, its colours as channels |
| `tiff/g8-tiles-wide` | pass | 10/10 | TIFF file g8-tiles-wide, doubled |
| `tiff/g16-tiles-wide` | pass | 10/10 | TIFF file g16-tiles-wide, doubled |
| `tiff/rgb-tiles-wide` | pass | 9/9 | TIFF file rgb-tiles-wide, doubled |
| `tiff/rgb-tiles-wide-channels` | pass | 9/9 | TIFF file rgb-tiles-wide, its colours as channels |
| `tiff/rgb16-tiles-wide` | pass | 9/9 | TIFF file rgb16-tiles-wide, doubled |
| `tiff/rgb16-tiles-wide-channels` | pass | 9/9 | TIFF file rgb16-tiles-wide, its colours as channels |
| `tiff/g8-white-tiles` | pass | 9/9 | TIFF file g8-white-tiles, doubled |
| `tiff/g16-white-tiles` | pass | 9/9 | TIFF file g16-white-tiles, doubled |
| `tiff/f32-tiles` | both-error | 2/2 | TIFF file f32-tiles, doubled |
| `tiff/u32-tiles` | both-error | 2/2 | TIFF file u32-tiles, doubled |
| `tiff/f32-pred3-zip` | pass | 9/9 | TIFF file f32-pred3-zip, doubled |
| `tiff/f32-pred3-tiles` | both-error | 2/2 | TIFF file f32-pred3-tiles, doubled |
| `tiff/pal8-tiles` | pass | 9/9 | TIFF file pal8-tiles, doubled |
| `tiff/pal8-tiles-channels` | pass | 9/9 | TIFF file pal8-tiles, its colours as channels |
| `tiff/pal8-old` | pass | 9/9 | TIFF file pal8-old, doubled |
| `tiff/pal8-old-channels` | pass | 9/9 | TIFF file pal8-old, its colours as channels |
| `tiff/pal8-extra-tiles` | pass | 9/9 | TIFF file pal8-extra-tiles, doubled |
| `tiff/pal8-extra-tiles-channels` | pass | 9/9 | TIFF file pal8-extra-tiles, its colours as channels |
| `tiff/g1-0` | pass | 9/9 | TIFF file g1-0, doubled |
| `tiff/g1-1` | pass | 9/9 | TIFF file g1-1, doubled |
| `tiff/g1-tiles` | pass | 9/9 | TIFF file g1-tiles, doubled |
| `tiff/pal1` | pass | 9/9 | TIFF file pal1, doubled |
| `tiff/pal1-channels` | pass | 9/9 | TIFF file pal1, its colours as channels |
| `tiff/pal1-tiles` | pass | 9/9 | TIFF file pal1-tiles, doubled |
| `tiff/pal1-tiles-channels` | pass | 9/9 | TIFF file pal1-tiles, its colours as channels |
| `tiff/rgb1` | both-error | 1/1 | TIFF file rgb1, doubled |
| `tiff/g2-0` | pass | 9/9 | TIFF file g2-0, doubled |
| `tiff/g2-1` | pass | 9/9 | TIFF file g2-1, doubled |
| `tiff/g2-tiles` | pass | 9/9 | TIFF file g2-tiles, doubled |
| `tiff/pal2` | pass | 9/9 | TIFF file pal2, doubled |
| `tiff/pal2-channels` | pass | 9/9 | TIFF file pal2, its colours as channels |
| `tiff/pal2-tiles` | pass | 9/9 | TIFF file pal2-tiles, doubled |
| `tiff/pal2-tiles-channels` | pass | 9/9 | TIFF file pal2-tiles, its colours as channels |
| `tiff/rgb2` | both-error | 1/1 | TIFF file rgb2, doubled |
| `tiff/g4-0` | pass | 9/9 | TIFF file g4-0, doubled |
| `tiff/g4-1` | pass | 9/9 | TIFF file g4-1, doubled |
| `tiff/g4-tiles` | pass | 9/9 | TIFF file g4-tiles, doubled |
| `tiff/pal4` | pass | 9/9 | TIFF file pal4, doubled |
| `tiff/pal4-channels` | pass | 9/9 | TIFF file pal4, its colours as channels |
| `tiff/pal4-tiles` | pass | 9/9 | TIFF file pal4-tiles, doubled |
| `tiff/pal4-tiles-channels` | pass | 9/9 | TIFF file pal4-tiles, its colours as channels |
| `tiff/rgb4` | both-error | 1/1 | TIFF file rgb4, doubled |
| `tiff/rgb-planes` | pass | 9/9 | TIFF file rgb-planes, doubled |
| `tiff/rgb-planes-channels` | pass | 9/9 | TIFF file rgb-planes, its colours as channels |
| `tiff/rgb-planes-tiles` | pass | 9/9 | TIFF file rgb-planes-tiles, doubled |
| `tiff/rgb-planes-tiles-channels` | pass | 9/9 | TIFF file rgb-planes-tiles, its colours as channels |
| `tiff/rgb16-planes` | pass | 9/9 | TIFF file rgb16-planes, doubled |
| `tiff/rgb16-planes-channels` | pass | 9/9 | TIFF file rgb16-planes, its colours as channels |
| `tiff/rgb16-planes-tiles` | pass | 9/9 | TIFF file rgb16-planes-tiles, doubled |
| `tiff/rgb16-planes-tiles-channels` | pass | 9/9 | TIFF file rgb16-planes-tiles, its colours as channels |
| `tiff/rgba0-tiles` | pass | 9/9 | TIFF file rgba0-tiles, doubled |
| `tiff/rgba0-tiles-channels` | pass | 9/9 | TIFF file rgba0-tiles, its colours as channels |
| `tiff/rgba0-planes` | pass | 9/9 | TIFF file rgba0-planes, doubled |
| `tiff/rgba0-planes-channels` | pass | 9/9 | TIFF file rgba0-planes, its colours as channels |
| `tiff/rgba16-0-tiles` | pass | 9/9 | TIFF file rgba16-0-tiles, doubled |
| `tiff/rgba16-0-tiles-channels` | pass | 9/9 | TIFF file rgba16-0-tiles, its colours as channels |
| `tiff/rgba16-0-planes` | pass | 9/9 | TIFF file rgba16-0-planes, doubled |
| `tiff/rgba16-0-planes-channels` | pass | 9/9 | TIFF file rgba16-0-planes, its colours as channels |
| `tiff/la0-tiles` | pass | 9/9 | TIFF file la0-tiles, doubled |
| `tiff/la0-tiles-channels` | pass | 9/9 | TIFF file la0-tiles, its colours as channels |
| `tiff/la0-planes` | pass | 9/9 | TIFF file la0-planes, doubled |
| `tiff/la0-planes-channels` | pass | 9/9 | TIFF file la0-planes, its colours as channels |
| `tiff/rgba1-tiles` | pass | 9/9 | TIFF file rgba1-tiles, doubled |
| `tiff/rgba1-tiles-channels` | pass | 9/9 | TIFF file rgba1-tiles, its colours as channels |
| `tiff/rgba1-planes` | pass | 9/9 | TIFF file rgba1-planes, doubled |
| `tiff/rgba1-planes-channels` | pass | 9/9 | TIFF file rgba1-planes, its colours as channels |
| `tiff/rgba16-1-tiles` | pass | 9/9 | TIFF file rgba16-1-tiles, doubled |
| `tiff/rgba16-1-tiles-channels` | pass | 9/9 | TIFF file rgba16-1-tiles, its colours as channels |
| `tiff/rgba16-1-planes` | pass | 9/9 | TIFF file rgba16-1-planes, doubled |
| `tiff/rgba16-1-planes-channels` | pass | 9/9 | TIFF file rgba16-1-planes, its colours as channels |
| `tiff/la1-tiles` | pass | 9/9 | TIFF file la1-tiles, doubled |
| `tiff/la1-tiles-channels` | pass | 9/9 | TIFF file la1-tiles, its colours as channels |
| `tiff/la1-planes` | pass | 9/9 | TIFF file la1-planes, doubled |
| `tiff/la1-planes-channels` | pass | 9/9 | TIFF file la1-planes, its colours as channels |
| `tiff/rgba2-tiles` | pass | 9/9 | TIFF file rgba2-tiles, doubled |
| `tiff/rgba2-tiles-channels` | pass | 9/9 | TIFF file rgba2-tiles, its colours as channels |
| `tiff/rgba2-planes` | pass | 9/9 | TIFF file rgba2-planes, doubled |
| `tiff/rgba2-planes-channels` | pass | 9/9 | TIFF file rgba2-planes, its colours as channels |
| `tiff/rgba16-2-tiles` | pass | 9/9 | TIFF file rgba16-2-tiles, doubled |
| `tiff/rgba16-2-tiles-channels` | pass | 9/9 | TIFF file rgba16-2-tiles, its colours as channels |
| `tiff/rgba16-2-planes` | pass | 9/9 | TIFF file rgba16-2-planes, doubled |
| `tiff/rgba16-2-planes-channels` | pass | 9/9 | TIFF file rgba16-2-planes, its colours as channels |
| `tiff/la2-tiles` | pass | 9/9 | TIFF file la2-tiles, doubled |
| `tiff/la2-tiles-channels` | pass | 9/9 | TIFF file la2-tiles, its colours as channels |
| `tiff/la2-planes` | pass | 9/9 | TIFF file la2-planes, doubled |
| `tiff/la2-planes-channels` | pass | 9/9 | TIFF file la2-planes, its colours as channels |
| `tiff/rgba-tiles` | pass | 9/9 | TIFF file rgba-tiles, doubled |
| `tiff/rgba-tiles-channels` | pass | 9/9 | TIFF file rgba-tiles, its colours as channels |
| `tiff/cmyk-strips` | pass | 9/9 | TIFF file cmyk-strips, doubled |
| `tiff/cmyk-strips-channels` | pass | 9/9 | TIFF file cmyk-strips, its colours as channels |
| `tiff/ycc11-strips` | pass | 9/9 | TIFF file ycc11-strips, doubled |
| `tiff/ycc11-strips-channels` | pass | 9/9 | TIFF file ycc11-strips, its colours as channels |
| `tiff/cmyk-tiles` | pass | 9/9 | TIFF file cmyk-tiles, doubled |
| `tiff/cmyk-tiles-channels` | pass | 9/9 | TIFF file cmyk-tiles, its colours as channels |
| `tiff/ycc11-tiles` | pass | 9/9 | TIFF file ycc11-tiles, doubled |
| `tiff/ycc11-tiles-channels` | pass | 9/9 | TIFF file ycc11-tiles, its colours as channels |
| `tiff/cmyk-planes` | pass | 9/9 | TIFF file cmyk-planes, doubled |
| `tiff/cmyk-planes-channels` | pass | 9/9 | TIFF file cmyk-planes, its colours as channels |
| `tiff/ycc11-planes` | pass | 9/9 | TIFF file ycc11-planes, doubled |
| `tiff/ycc11-planes-channels` | pass | 9/9 | TIFF file ycc11-planes, its colours as channels |
| `tiff/cmyk16` | both-error | 1/1 | TIFF file cmyk16, doubled |
| `tiff/ink` | both-error | 1/1 | TIFF file ink, doubled |
| `tiff/lab-strips` | pass | 9/9 | TIFF file lab-strips, doubled |
| `tiff/lab-strips-channels` | pass | 9/9 | TIFF file lab-strips, its colours as channels |
| `tiff/lab-white` | pass | 9/9 | TIFF file lab-white, doubled |
| `tiff/lab-white-channels` | pass | 9/9 | TIFF file lab-white, its colours as channels |
| `tiff/mask` | both-error | 1/1 | TIFF file mask, doubled |
| `tiff/icclab` | both-error | 1/1 | TIFF file icclab, doubled |
| `tiff/no-colour` | pass | 9/9 | TIFF file no-colour, doubled |
| `tiff/no-colour-channels` | pass | 9/9 | TIFF file no-colour, its colours as channels |
| `tiff/no-colour-rgb` | pass | 9/9 | TIFF file no-colour-rgb, doubled |
| `tiff/no-colour-rgb-channels` | pass | 9/9 | TIFF file no-colour-rgb, its colours as channels |
| `tiff/no-colour-2` | both-error | 1/1 | TIFF file no-colour-2, doubled |
| `tiff/g8-turned2` | pass | 10/10 | TIFF file g8-turned2, doubled |
| `tiff/rgb-tiles-turned2` | pass | 9/9 | TIFF file rgb-tiles-turned2, doubled |
| `tiff/rgb-tiles-turned2-channels` | pass | 9/9 | TIFF file rgb-tiles-turned2, its colours as channels |
| `tiff/g8-turned3` | pass | 10/10 | TIFF file g8-turned3, doubled |
| `tiff/rgb-tiles-turned3` | pass | 9/9 | TIFF file rgb-tiles-turned3, doubled |
| `tiff/rgb-tiles-turned3-channels` | pass | 9/9 | TIFF file rgb-tiles-turned3, its colours as channels |
| `tiff/g8-turned4` | pass | 9/9 | TIFF file g8-turned4, doubled |
| `tiff/rgb-tiles-turned4` | pass | 9/9 | TIFF file rgb-tiles-turned4, doubled |
| `tiff/rgb-tiles-turned4-channels` | pass | 9/9 | TIFF file rgb-tiles-turned4, its colours as channels |
| `tiff/g8-turned5` | pass | 9/9 | TIFF file g8-turned5, doubled |
| `tiff/rgb-tiles-turned5` | pass | 9/9 | TIFF file rgb-tiles-turned5, doubled |
| `tiff/rgb-tiles-turned5-channels` | pass | 9/9 | TIFF file rgb-tiles-turned5, its colours as channels |
| `tiff/g8-turned6` | pass | 9/9 | TIFF file g8-turned6, doubled |
| `tiff/rgb-tiles-turned6` | pass | 9/9 | TIFF file rgb-tiles-turned6, doubled |
| `tiff/rgb-tiles-turned6-channels` | pass | 9/9 | TIFF file rgb-tiles-turned6, its colours as channels |
| `tiff/g8-turned7` | pass | 9/9 | TIFF file g8-turned7, doubled |
| `tiff/rgb-tiles-turned7` | pass | 9/9 | TIFF file rgb-tiles-turned7, doubled |
| `tiff/rgb-tiles-turned7-channels` | pass | 9/9 | TIFF file rgb-tiles-turned7, its colours as channels |
| `tiff/g8-turned8` | pass | 9/9 | TIFF file g8-turned8, doubled |
| `tiff/rgb-tiles-turned8` | pass | 9/9 | TIFF file rgb-tiles-turned8, doubled |
| `tiff/rgb-tiles-turned8-channels` | pass | 9/9 | TIFF file rgb-tiles-turned8, its colours as channels |
| `tiff/ycc44-20x32-strips` | pass | 9/9 | TIFF file ycc44-20x32-strips, doubled |
| `tiff/ycc44-20x32-strips-channels` | pass | 9/9 | TIFF file ycc44-20x32-strips, its colours as channels |
| `tiff/ycc44-20x32-tiles` | pass | 9/9 | TIFF file ycc44-20x32-tiles, doubled |
| `tiff/ycc44-20x32-tiles-channels` | pass | 9/9 | TIFF file ycc44-20x32-tiles, its colours as channels |
| `tiff/ycc44-21x35-strips` | pass | 9/9 | TIFF file ycc44-21x35-strips, doubled |
| `tiff/ycc44-21x35-strips-channels` | pass | 9/9 | TIFF file ycc44-21x35-strips, its colours as channels |
| `tiff/ycc44-21x35-tiles` | pass | 9/9 | TIFF file ycc44-21x35-tiles, doubled |
| `tiff/ycc44-21x35-tiles-channels` | pass | 9/9 | TIFF file ycc44-21x35-tiles, its colours as channels |
| `tiff/ycc44-20x34-strips` | pass | 9/9 | TIFF file ycc44-20x34-strips, doubled |
| `tiff/ycc44-20x34-strips-channels` | pass | 9/9 | TIFF file ycc44-20x34-strips, its colours as channels |
| `tiff/ycc44-20x34-tiles` | pass | 9/9 | TIFF file ycc44-20x34-tiles, doubled |
| `tiff/ycc44-20x34-tiles-channels` | pass | 9/9 | TIFF file ycc44-20x34-tiles, its colours as channels |
| `tiff/ycc42-20x32-strips` | pass | 9/9 | TIFF file ycc42-20x32-strips, doubled |
| `tiff/ycc42-20x32-strips-channels` | pass | 9/9 | TIFF file ycc42-20x32-strips, its colours as channels |
| `tiff/ycc42-20x32-tiles` | pass | 9/9 | TIFF file ycc42-20x32-tiles, doubled |
| `tiff/ycc42-20x32-tiles-channels` | pass | 9/9 | TIFF file ycc42-20x32-tiles, its colours as channels |
| `tiff/ycc42-21x35-strips` | pass | 9/9 | TIFF file ycc42-21x35-strips, doubled |
| `tiff/ycc42-21x35-strips-channels` | pass | 9/9 | TIFF file ycc42-21x35-strips, its colours as channels |
| `tiff/ycc42-21x35-tiles` | pass | 9/9 | TIFF file ycc42-21x35-tiles, doubled |
| `tiff/ycc42-21x35-tiles-channels` | pass | 9/9 | TIFF file ycc42-21x35-tiles, its colours as channels |
| `tiff/ycc42-20x34-strips` | pass | 8/8 | TIFF file ycc42-20x34-strips, doubled |
| `tiff/ycc42-20x34-strips-channels` | pass | 8/8 | TIFF file ycc42-20x34-strips, its colours as channels |
| `tiff/ycc42-20x34-tiles` | both-error | 1/1 | TIFF file ycc42-20x34-tiles, doubled |
| `tiff/ycc41-20x32-strips` | pass | 9/9 | TIFF file ycc41-20x32-strips, doubled |
| `tiff/ycc41-20x32-strips-channels` | pass | 9/9 | TIFF file ycc41-20x32-strips, its colours as channels |
| `tiff/ycc41-20x32-tiles` | pass | 9/9 | TIFF file ycc41-20x32-tiles, doubled |
| `tiff/ycc41-20x32-tiles-channels` | pass | 9/9 | TIFF file ycc41-20x32-tiles, its colours as channels |
| `tiff/ycc41-21x35-strips` | pass | 9/9 | TIFF file ycc41-21x35-strips, doubled |
| `tiff/ycc41-21x35-strips-channels` | pass | 9/9 | TIFF file ycc41-21x35-strips, its colours as channels |
| `tiff/ycc41-21x35-tiles` | both-error | 1/1 | TIFF file ycc41-21x35-tiles, doubled |
| `tiff/ycc41-20x34-strips` | pass | 9/9 | TIFF file ycc41-20x34-strips, doubled |
| `tiff/ycc41-20x34-strips-channels` | pass | 9/9 | TIFF file ycc41-20x34-strips, its colours as channels |
| `tiff/ycc41-20x34-tiles` | both-error | 1/1 | TIFF file ycc41-20x34-tiles, doubled |
| `tiff/ycc22-20x32-strips` | pass | 9/9 | TIFF file ycc22-20x32-strips, doubled |
| `tiff/ycc22-20x32-strips-channels` | pass | 9/9 | TIFF file ycc22-20x32-strips, its colours as channels |
| `tiff/ycc22-20x32-tiles` | pass | 9/9 | TIFF file ycc22-20x32-tiles, doubled |
| `tiff/ycc22-20x32-tiles-channels` | pass | 9/9 | TIFF file ycc22-20x32-tiles, its colours as channels |
| `tiff/ycc22-21x35-strips` | pass | 9/9 | TIFF file ycc22-21x35-strips, doubled |
| `tiff/ycc22-21x35-strips-channels` | pass | 9/9 | TIFF file ycc22-21x35-strips, its colours as channels |
| `tiff/ycc22-21x35-tiles` | pass | 9/9 | TIFF file ycc22-21x35-tiles, doubled |
| `tiff/ycc22-21x35-tiles-channels` | pass | 9/9 | TIFF file ycc22-21x35-tiles, its colours as channels |
| `tiff/ycc22-20x34-strips` | pass | 9/9 | TIFF file ycc22-20x34-strips, doubled |
| `tiff/ycc22-20x34-strips-channels` | pass | 9/9 | TIFF file ycc22-20x34-strips, its colours as channels |
| `tiff/ycc22-20x34-tiles` | pass | 9/9 | TIFF file ycc22-20x34-tiles, doubled |
| `tiff/ycc22-20x34-tiles-channels` | pass | 9/9 | TIFF file ycc22-20x34-tiles, its colours as channels |
| `tiff/ycc21-20x32-strips` | pass | 9/9 | TIFF file ycc21-20x32-strips, doubled |
| `tiff/ycc21-20x32-strips-channels` | pass | 9/9 | TIFF file ycc21-20x32-strips, its colours as channels |
| `tiff/ycc21-20x32-tiles` | pass | 9/9 | TIFF file ycc21-20x32-tiles, doubled |
| `tiff/ycc21-20x32-tiles-channels` | pass | 9/9 | TIFF file ycc21-20x32-tiles, its colours as channels |
| `tiff/ycc21-21x35-strips` | pass | 9/9 | TIFF file ycc21-21x35-strips, doubled |
| `tiff/ycc21-21x35-strips-channels` | pass | 9/9 | TIFF file ycc21-21x35-strips, its colours as channels |
| `tiff/ycc21-21x35-tiles` | pass | 8/8 | TIFF file ycc21-21x35-tiles, doubled |
| `tiff/ycc21-21x35-tiles-channels` | pass | 8/8 | TIFF file ycc21-21x35-tiles, its colours as channels |
| `tiff/ycc21-20x34-strips` | pass | 9/9 | TIFF file ycc21-20x34-strips, doubled |
| `tiff/ycc21-20x34-strips-channels` | pass | 9/9 | TIFF file ycc21-20x34-strips, its colours as channels |
| `tiff/ycc21-20x34-tiles` | pass | 9/9 | TIFF file ycc21-20x34-tiles, doubled |
| `tiff/ycc21-20x34-tiles-channels` | pass | 9/9 | TIFF file ycc21-20x34-tiles, its colours as channels |
| `tiff/ycc12-20x32-strips` | pass | 9/9 | TIFF file ycc12-20x32-strips, doubled |
| `tiff/ycc12-20x32-strips-channels` | pass | 9/9 | TIFF file ycc12-20x32-strips, its colours as channels |
| `tiff/ycc12-20x32-tiles` | pass | 9/9 | TIFF file ycc12-20x32-tiles, doubled |
| `tiff/ycc12-20x32-tiles-channels` | pass | 9/9 | TIFF file ycc12-20x32-tiles, its colours as channels |
| `tiff/ycc12-21x35-strips` | pass | 9/9 | TIFF file ycc12-21x35-strips, doubled |
| `tiff/ycc12-21x35-strips-channels` | pass | 9/9 | TIFF file ycc12-21x35-strips, its colours as channels |
| `tiff/ycc12-21x35-tiles` | pass | 9/9 | TIFF file ycc12-21x35-tiles, doubled |
| `tiff/ycc12-21x35-tiles-channels` | pass | 9/9 | TIFF file ycc12-21x35-tiles, its colours as channels |
| `tiff/ycc12-20x34-strips` | pass | 9/9 | TIFF file ycc12-20x34-strips, doubled |
| `tiff/ycc12-20x34-strips-channels` | pass | 9/9 | TIFF file ycc12-20x34-strips, its colours as channels |
| `tiff/ycc12-20x34-tiles` | pass | 9/9 | TIFF file ycc12-20x34-tiles, doubled |
| `tiff/ycc12-20x34-tiles-channels` | pass | 9/9 | TIFF file ycc12-20x34-tiles, its colours as channels |
| `tiff/pages-tiles` | pass | 9/9 | TIFF file pages-tiles, doubled |
| `tiff/pages-bits` | pass | 9/9 | TIFF file pages-bits, doubled |
| `tiff/packed-across` | pass | 10/10 | TIFF file packed-across, doubled |
| `tiff/packed-across-channels` | fail | 9/10 | TIFF file packed-across, its colours as channels |
| `tiff/old-lzw` | pass | 9/9 | TIFF file old-lzw, doubled |
| `tiff/old-lzw-channels` | pass | 9/9 | TIFF file old-lzw, its colours as channels |
| `tiff/old-lzw-tiles` | pass | 9/9 | TIFF file old-lzw-tiles, doubled |
| `tiff/old-lzw-tiles-channels` | pass | 9/9 | TIFF file old-lzw-tiles, its colours as channels |
| `tiff/words` | pass | 9/9 | TIFF file words, doubled |
| `tiff/words-channels` | pass | 9/9 | TIFF file words, its colours as channels |
| `tiff/words-be` | pass | 9/9 | TIFF file words-be, doubled |
| `tiff/words-be-channels` | pass | 9/9 | TIFF file words-be, its colours as channels |
| `tiff/bytes` | pass | 9/9 | TIFF file bytes, doubled |
| `tiff/bytes-channels` | pass | 9/9 | TIFF file bytes, its colours as channels |
| `tiff/bytes-big` | pass | 9/9 | TIFF file bytes-big, doubled |
| `tiff/bytes-big-channels` | pass | 9/9 | TIFF file bytes-big, its colours as channels |
| `tiff/bytes-torn-tile` | pass | 9/9 | TIFF file bytes-torn-tile, doubled |
| `tiff/bytes-torn-tile-channels` | pass | 9/9 | TIFF file bytes-torn-tile, its colours as channels |
| `tiff/no-counts` | pass | 9/9 | TIFF file no-counts, doubled |
| `tiff/no-counts-channels` | pass | 9/9 | TIFF file no-counts, its colours as channels |
| `tiff/no-counts-zip` | pass | 9/9 | TIFF file no-counts-zip, doubled |
| `tiff/no-counts-zip-channels` | pass | 9/9 | TIFF file no-counts-zip, its colours as channels |
| `tiff/no-lengths` | pass | 9/9 | TIFF file no-lengths, doubled |
| `tiff/no-lengths-channels` | pass | 9/9 | TIFF file no-lengths, its colours as channels |
| `tiff/pal8-no-map` | pass | 9/9 | TIFF file pal8-no-map, doubled |
| `tiff/pal8-no-map-channels` | pass | 9/9 | TIFF file pal8-no-map, its colours as channels |
| `tiff/pal8-no-map-3` | pass | 9/9 | TIFF file pal8-no-map-3, doubled |
| `tiff/pal8-no-map-3-channels` | pass | 9/9 | TIFF file pal8-no-map-3, its colours as channels |
| `tiff/g8-turned9` | pass | 9/9 | TIFF file g8-turned9, doubled |
| `tiff/big-tiles` | pass | 10/10 | TIFF file big-tiles, doubled |
| `tiff/big-tiles-channels` | fail | 9/10 | TIFF file big-tiles, its colours as channels |
| `tiff/group3-0` | pass | 9/9 | TIFF file group3-0, doubled |
| `tiff/group3-1` | pass | 9/9 | TIFF file group3-1, doubled |
| `tiff/group4-0` | pass | 9/9 | TIFF file group4-0, doubled |
| `tiff/group4-1` | pass | 9/9 | TIFF file group4-1, doubled |
| `tiff/tiff_ccitt-0` | pass | 9/9 | TIFF file tiff_ccitt-0, doubled |
| `tiff/tiff_ccitt-0-channels` | pass | 9/9 | TIFF file tiff_ccitt-0, its colours as channels |
| `tiff/tiff_ccitt-1` | pass | 9/9 | TIFF file tiff_ccitt-1, doubled |
| `tiff/tiff_ccitt-1-channels` | pass | 9/9 | TIFF file tiff_ccitt-1, its colours as channels |
| `tiff/tiff_lzw-0` | pass | 9/9 | TIFF file tiff_lzw-0, doubled |
| `tiff/tiff_lzw-0-channels` | pass | 9/9 | TIFF file tiff_lzw-0, its colours as channels |
| `tiff/tiff_lzw-1` | pass | 9/9 | TIFF file tiff_lzw-1, doubled |
| `tiff/tiff_lzw-1-channels` | pass | 9/9 | TIFF file tiff_lzw-1, its colours as channels |
| `tiff/packbits-0` | pass | 9/9 | TIFF file packbits-0, doubled |
| `tiff/packbits-0-channels` | pass | 9/9 | TIFF file packbits-0, its colours as channels |
| `tiff/packbits-1` | pass | 9/9 | TIFF file packbits-1, doubled |
| `tiff/packbits-1-channels` | pass | 9/9 | TIFF file packbits-1, its colours as channels |
| `tiff/group4-unended` | pass | 9/9 | TIFF file group4-unended, doubled |
| `tiff/jpeg-gray` | pass | 9/9 | TIFF file jpeg-gray, doubled |
| `tiff/jpeg-gray-channels` | pass | 9/9 | TIFF file jpeg-gray, its colours as channels |
| `tiff/jpeg-colours` | pass | 9/9 | TIFF file jpeg-colours, doubled |
| `tiff/jpeg-colours-channels` | pass | 9/9 | TIFF file jpeg-colours, its colours as channels |
| `tiff/jpeg-colours-poor` | pass | 9/9 | TIFF file jpeg-colours-poor, doubled |
| `tiff/jpeg-colours-poor-channels` | pass | 9/9 | TIFF file jpeg-colours-poor, its colours as channels |
| `tiff/jpeg-tiles` | pass | 9/9 | TIFF file jpeg-tiles, doubled |
| `tiff/jpeg-tiles-channels` | pass | 9/9 | TIFF file jpeg-tiles, its colours as channels |
| `tiff/jpeg-tiles-444` | pass | 9/9 | TIFF file jpeg-tiles-444, doubled |
| `tiff/jpeg-tiles-444-channels` | pass | 9/9 | TIFF file jpeg-tiles-444, its colours as channels |
| `tiff/jpeg-rgb` | pass | 9/9 | TIFF file jpeg-rgb, doubled |
| `tiff/jpeg-rgb-channels` | pass | 9/9 | TIFF file jpeg-rgb, its colours as channels |
| `tiff/jpeg-gray-tiles` | pass | 9/9 | TIFF file jpeg-gray-tiles, doubled |
| `tiff/jpeg-gray-tiles-channels` | pass | 9/9 | TIFF file jpeg-gray-tiles, its colours as channels |
| `tiff/jpeg-planes` | pass | 9/9 | TIFF file jpeg-planes, doubled |
| `tiff/jpeg-planes-channels` | pass | 9/9 | TIFF file jpeg-planes, its colours as channels |
| `tiff/jpeg-planes-ycc` | pass | 9/9 | TIFF file jpeg-planes-ycc, doubled |
| `tiff/jpeg-planes-ycc-channels` | pass | 9/9 | TIFF file jpeg-planes-ycc, its colours as channels |
| `jpeg/rgb444` | pass | 9/9 | JPEG file rgb444, doubled |
| `jpeg/rgb444-channels` | pass | 9/9 | JPEG file rgb444, its colours as channels |
| `jpeg/rgb422` | pass | 9/9 | JPEG file rgb422, doubled |
| `jpeg/rgb422-channels` | pass | 9/9 | JPEG file rgb422, its colours as channels |
| `jpeg/rgb420` | pass | 9/9 | JPEG file rgb420, doubled |
| `jpeg/rgb420-channels` | pass | 9/9 | JPEG file rgb420, its colours as channels |
| `jpeg/rgb-progressive` | pass | 9/9 | JPEG file rgb-progressive, doubled |
| `jpeg/rgb-progressive-channels` | pass | 9/9 | JPEG file rgb-progressive, its colours as channels |
| `jpeg/rgb-best` | pass | 9/9 | JPEG file rgb-best, doubled |
| `jpeg/rgb-best-channels` | pass | 9/9 | JPEG file rgb-best, its colours as channels |
| `jpeg/rgb-poor` | pass | 9/9 | JPEG file rgb-poor, doubled |
| `jpeg/rgb-poor-channels` | pass | 9/9 | JPEG file rgb-poor, its colours as channels |
| `jpeg/cmyk` | pass | 9/9 | JPEG file cmyk, doubled |
| `jpeg/cmyk-channels` | pass | 9/9 | JPEG file cmyk, its colours as channels |
| `jpeg/gray` | pass | 9/9 | JPEG file gray, doubled |
| `jpeg/ycc12` | pass | 9/9 | JPEG file ycc12, doubled |
| `jpeg/ycc12-channels` | pass | 9/9 | JPEG file ycc12, its colours as channels |
| `jpeg/ycc21` | pass | 9/9 | JPEG file ycc21, doubled |
| `jpeg/ycc21-channels` | pass | 9/9 | JPEG file ycc21, its colours as channels |
| `jpeg/ycc22` | pass | 9/9 | JPEG file ycc22, doubled |
| `jpeg/ycc22-channels` | pass | 9/9 | JPEG file ycc22, its colours as channels |
| `jpeg/ycc41` | pass | 9/9 | JPEG file ycc41, doubled |
| `jpeg/ycc41-channels` | pass | 9/9 | JPEG file ycc41, its colours as channels |
| `jpeg/ycc14` | pass | 9/9 | JPEG file ycc14, doubled |
| `jpeg/ycc14-channels` | pass | 9/9 | JPEG file ycc14, its colours as channels |
| `jpeg/ycc42` | pass | 9/9 | JPEG file ycc42, doubled |
| `jpeg/ycc42-channels` | pass | 9/9 | JPEG file ycc42, its colours as channels |
| `jpeg/ycc24` | pass | 9/9 | JPEG file ycc24, doubled |
| `jpeg/ycc24-channels` | pass | 9/9 | JPEG file ycc24, its colours as channels |
| `jpeg/ycc31` | pass | 9/9 | JPEG file ycc31, doubled |
| `jpeg/ycc31-channels` | pass | 9/9 | JPEG file ycc31, its colours as channels |
| `jpeg/ycc32` | pass | 9/9 | JPEG file ycc32, doubled |
| `jpeg/ycc32-channels` | pass | 9/9 | JPEG file ycc32, its colours as channels |
| `jpeg/ycc-mixed` | pass | 9/9 | JPEG file ycc-mixed, doubled |
| `jpeg/ycc-mixed-channels` | pass | 9/9 | JPEG file ycc-mixed, its colours as channels |
| `jpeg/ycc-chroma-large` | pass | 9/9 | JPEG file ycc-chroma-large, doubled |
| `jpeg/ycc-chroma-large-channels` | pass | 9/9 | JPEG file ycc-chroma-large, its colours as channels |
| `jpeg/names-rgb` | pass | 9/9 | JPEG file names-rgb, doubled |
| `jpeg/names-rgb-channels` | pass | 9/9 | JPEG file names-rgb, its colours as channels |
| `jpeg/names-none` | pass | 9/9 | JPEG file names-none, doubled |
| `jpeg/names-none-channels` | pass | 9/9 | JPEG file names-none, its colours as channels |
| `jpeg/wide-ycc` | pass | 9/9 | JPEG file wide-ycc, doubled |
| `jpeg/wide-ycc-channels` | pass | 9/9 | JPEG file wide-ycc, its colours as channels |
| `jpeg/wide-rgb` | both-error | 1/1 | JPEG file wide-rgb, doubled |
| `jpeg/adobe0` | pass | 9/9 | JPEG file adobe0, doubled |
| `jpeg/adobe0-channels` | pass | 9/9 | JPEG file adobe0, its colours as channels |
| `jpeg/adobe0-inks` | pass | 9/9 | JPEG file adobe0-inks, doubled |
| `jpeg/adobe0-inks-channels` | pass | 9/9 | JPEG file adobe0-inks, its colours as channels |
| `jpeg/adobe1` | pass | 9/9 | JPEG file adobe1, doubled |
| `jpeg/adobe1-channels` | pass | 9/9 | JPEG file adobe1, its colours as channels |
| `jpeg/adobe1-inks` | pass | 9/9 | JPEG file adobe1-inks, doubled |
| `jpeg/adobe1-inks-channels` | pass | 9/9 | JPEG file adobe1-inks, its colours as channels |
| `jpeg/adobe2` | pass | 9/9 | JPEG file adobe2, doubled |
| `jpeg/adobe2-channels` | pass | 9/9 | JPEG file adobe2, its colours as channels |
| `jpeg/adobe2-inks` | pass | 9/9 | JPEG file adobe2-inks, doubled |
| `jpeg/adobe2-inks-channels` | pass | 9/9 | JPEG file adobe2-inks, its colours as channels |
| `jpeg/ycck` | pass | 9/9 | JPEG file ycck, doubled |
| `jpeg/ycck-channels` | pass | 9/9 | JPEG file ycck, its colours as channels |
| `jpeg/inks` | pass | 9/9 | JPEG file inks, doubled |
| `jpeg/inks-channels` | pass | 9/9 | JPEG file inks, its colours as channels |
| `jpeg/two` | pass | 9/9 | JPEG file two, doubled |
| `jpeg/two-channels` | pass | 9/9 | JPEG file two, its colours as channels |
| `jpeg/arithmetic-gray` | pass | 9/9 | JPEG file arithmetic-gray, doubled |
| `jpeg/arithmetic-gray-channels` | pass | 9/9 | JPEG file arithmetic-gray, its colours as channels |
| `jpeg/arithmetic-colours` | pass | 9/9 | JPEG file arithmetic-colours, doubled |
| `jpeg/arithmetic-colours-channels` | pass | 9/9 | JPEG file arithmetic-colours, its colours as channels |
| `jpeg/arithmetic-420` | pass | 9/9 | JPEG file arithmetic-420, doubled |
| `jpeg/arithmetic-420-channels` | pass | 9/9 | JPEG file arithmetic-420, its colours as channels |
| `jpeg/arithmetic-restarts` | pass | 9/9 | JPEG file arithmetic-restarts, doubled |
| `jpeg/arithmetic-restarts-channels` | pass | 9/9 | JPEG file arithmetic-restarts, its colours as channels |
| `jpeg/arithmetic-tables` | pass | 9/9 | JPEG file arithmetic-tables, doubled |
| `jpeg/arithmetic-tables-channels` | pass | 9/9 | JPEG file arithmetic-tables, its colours as channels |
| `jpeg/arithmetic-inks` | pass | 9/9 | JPEG file arithmetic-inks, doubled |
| `jpeg/arithmetic-inks-channels` | pass | 9/9 | JPEG file arithmetic-inks, its colours as channels |
| `jpeg/arithmetic-progressive` | pass | 9/9 | JPEG file arithmetic-progressive, doubled |
| `jpeg/arithmetic-progressive-channels` | pass | 9/9 | JPEG file arithmetic-progressive, its colours as channels |
| `jpeg/arithmetic-progressive-gray` | pass | 9/9 | JPEG file arithmetic-progressive-gray, doubled |
| `jpeg/arithmetic-progressive-gray-channels` | pass | 9/9 | JPEG file arithmetic-progressive-gray, its colours as channels |
| `jpeg/arithmetic-cut` | pass | 9/9 | JPEG file arithmetic-cut, doubled |
| `jpeg/arithmetic-cut-channels` | pass | 9/9 | JPEG file arithmetic-cut, its colours as channels |
| `jpeg/arithmetic-cut-progressive` | pass | 9/9 | JPEG file arithmetic-cut-progressive, doubled |
| `jpeg/arithmetic-cut-progressive-channels` | pass | 9/9 | JPEG file arithmetic-cut-progressive, its colours as channels |
| `jpeg/cut` | pass | 9/9 | JPEG file cut, doubled |
| `jpeg/cut-channels` | pass | 9/9 | JPEG file cut, its colours as channels |
| `jpeg/cut-progressive` | pass | 9/9 | JPEG file cut-progressive, doubled |
| `jpeg/cut-progressive-channels` | pass | 9/9 | JPEG file cut-progressive, its colours as channels |
| `scanners/ge-axial4-s1-3d` | pass | 9/9 | GE file axial4/s1, doubled in 3D |
| `scanners/ge-axial4-s1-kept` | pass | 3/3 | GE file axial4/s1, normalized in place into .nrrd |
| `scanners/ge-sagittal4-s1-3d` | pass | 9/9 | GE file sagittal4/s1, doubled in 3D |
| `scanners/ge-sagittal4-s1-kept` | pass | 3/3 | GE file sagittal4/s1, normalized in place into .nrrd |
| `scanners/ge-coronal4-s1-3d` | pass | 9/9 | GE file coronal4/s1, doubled in 3D |
| `scanners/ge-coronal4-s1-kept` | pass | 3/3 | GE file coronal4/s1, normalized in place into .nrrd |
| `scanners/ge-oblique4-s2-3d` | pass | 9/9 | GE file oblique4/s2, doubled in 3D |
| `scanners/ge-oblique4-s2-kept` | pass | 3/3 | GE file oblique4/s2, normalized in place into .nrrd |
| `scanners/ge-mixed4-s1-3d` | pass | 9/9 | GE file mixed4/s1, doubled in 3D |
| `scanners/ge-mixed4-s1-kept` | pass | 3/3 | GE file mixed4/s1, normalized in place into .nrrd |
| `scanners/ge-lone4-s1-3d` | pass | 9/9 | GE file lone4/s1, doubled in 3D |
| `scanners/ge-lone4-s1-kept` | pass | 3/3 | GE file lone4/s1, normalized in place into .nrrd |
| `scanners/ge-axial5-s1-3d` | pass | 9/9 | GE file axial5/s1, doubled in 3D |
| `scanners/ge-back5-s1-3d` | pass | 9/9 | GE file back5/s1, doubled in 3D |
| `scanners/ge-old5-s1-3d` | pass | 9/9 | GE file old5/s1, doubled in 3D |
| `scanners/ge-bare5-s1-3d` | pass | 9/9 | GE file bare5/s1, doubled in 3D |
| `scanners/ge-ct5-s2-3d` | pass | 9/9 | GE file ct5/s2, doubled in 3D |
| `scanners/ge-plane5-s1-3d` | pass | 9/9 | GE file plane5/s1, doubled in 3D |
| `scanners/ge-cut4-s1-3d` | pass | 9/9 | GE file cut4/s1, doubled in 3D |
| `scanners/ge-cut4-s1-kept` | pass | 3/3 | GE file cut4/s1, normalized in place into .nrrd |
| `scanners/ge-wide4-s1-3d` | pass | 9/9 | GE file wide4/s1, doubled in 3D |
| `scanners/ge-wide4-s1-kept` | pass | 3/3 | GE file wide4/s1, normalized in place into .nrrd |
| `scanners/ge-wide5-s1-3d` | pass | 9/9 | GE file wide5/s1, doubled in 3D |
| `scanners/ge-words4-s1-3d` | both-error | 1/1 | GE file words4/s1, doubled in 3D |
| `scanners/ge-cut5-s1-3d` | both-error | 1/1 | GE file cut5/s1, doubled in 3D |
| `scanners/ge-small5-s1-3d` | both-error | 1/1 | GE file small5/s1, doubled in 3D |
| `scanners/br-slices-3d` | pass | 9/9 | Bruker file slices, doubled in 3D |
| `scanners/br-slices-4d` | pass | 9/9 | Bruker file slices, doubled in 4D |
| `scanners/br-slices-kept` | both-error | 1/1 | Bruker file slices, normalized in place into .mha |
| `scanners/br-volumes-3d` | pass | 9/9 | Bruker file volumes, doubled in 3D |
| `scanners/br-volumes-4d` | pass | 9/9 | Bruker file volumes, doubled in 4D |
| `scanners/br-volumes-kept` | both-error | 1/1 | Bruker file volumes, normalized in place into .mha |
| `scanners/br-echoes-3d` | pass | 9/9 | Bruker file echoes, doubled in 3D |
| `scanners/br-echoes-4d` | pass | 9/9 | Bruker file echoes, doubled in 4D |
| `scanners/br-echoes-kept` | both-error | 1/1 | Bruker file echoes, normalized in place into .mha |
| `scanners/br-frames-3d` | pass | 9/9 | Bruker file frames, doubled in 3D |
| `scanners/br-frames-4d` | pass | 9/9 | Bruker file frames, doubled in 4D |
| `scanners/br-frames-kept` | both-error | 1/1 | Bruker file frames, normalized in place into .mha |
| `scanners/br-float-3d` | pass | 9/9 | Bruker file float, doubled in 3D |
| `scanners/br-float-4d` | pass | 9/9 | Bruker file float, doubled in 4D |
| `scanners/br-float-kept` | both-error | 1/1 | Bruker file float, normalized in place into .mha |
| `scanners/br-big-3d` | pass | 9/9 | Bruker file big, doubled in 3D |
| `scanners/br-big-4d` | pass | 9/9 | Bruker file big, doubled in 4D |
| `scanners/br-big-kept` | both-error | 1/1 | Bruker file big, normalized in place into .mha |
| `scanners/br-bytes-3d` | pass | 9/9 | Bruker file bytes, doubled in 3D |
| `scanners/br-bytes-4d` | pass | 9/9 | Bruker file bytes, doubled in 4D |
| `scanners/br-bytes-kept` | both-error | 1/1 | Bruker file bytes, normalized in place into .mha |
| `scanners/br-unsigned-3d` | pass | 9/9 | Bruker file unsigned, doubled in 3D |
| `scanners/br-unsigned-4d` | pass | 9/9 | Bruker file unsigned, doubled in 4D |
| `scanners/br-unsigned-kept` | both-error | 1/1 | Bruker file unsigned, normalized in place into .mha |
| `scanners/br-int-3d` | pass | 9/9 | Bruker file int, doubled in 3D |
| `scanners/br-int-4d` | pass | 9/9 | Bruker file int, doubled in 4D |
| `scanners/br-int-kept` | both-error | 1/1 | Bruker file int, normalized in place into .mha |
| `scanners/br-reversed-3d` | pass | 9/9 | Bruker file reversed, doubled in 3D |
| `scanners/br-reversed-4d` | pass | 9/9 | Bruker file reversed, doubled in 4D |
| `scanners/br-reversed-kept` | both-error | 1/1 | Bruker file reversed, normalized in place into .mha |
| `scanners/br-coronal-3d` | pass | 9/9 | Bruker file coronal, doubled in 3D |
| `scanners/br-coronal-4d` | pass | 9/9 | Bruker file coronal, doubled in 4D |
| `scanners/br-coronal-kept` | both-error | 1/1 | Bruker file coronal, normalized in place into .mha |
| `scanners/br-method-3d` | pass | 9/9 | Bruker file method, doubled in 3D |
| `scanners/br-method-4d` | pass | 9/9 | Bruker file method, doubled in 4D |
| `scanners/br-method-kept` | both-error | 1/1 | Bruker file method, normalized in place into .mha |
| `scanners/br-lone-3d` | pass | 9/9 | Bruker file lone, doubled in 3D |
| `scanners/br-lone-4d` | pass | 9/9 | Bruker file lone, doubled in 4D |
| `scanners/br-lone-kept` | both-error | 1/1 | Bruker file lone, normalized in place into .mha |
| `scanners/br-spectrum-3d` | pass | 9/9 | Bruker file spectrum, doubled in 3D |
| `scanners/br-spectrum-4d` | pass | 9/9 | Bruker file spectrum, doubled in 4D |
| `scanners/br-spectrum-kept` | both-error | 1/1 | Bruker file spectrum, normalized in place into .mha |
| `scanners/br-wide-3d` | pass | 9/9 | Bruker file wide, doubled in 3D |
| `scanners/br-wide-4d` | pass | 9/9 | Bruker file wide, doubled in 4D |
| `scanners/br-wide-kept` | both-error | 1/1 | Bruker file wide, normalized in place into .mha |
| `scanners/br-no_order-3d` | both-error | 1/1 | Bruker file no_order, doubled in 3D |
| `scanners/br-no_order-4d` | both-error | 1/1 | Bruker file no_order, doubled in 4D |
| `scanners/br-strange-3d` | both-error | 1/1 | Bruker file strange, doubled in 3D |
| `scanners/br-strange-4d` | both-error | 1/1 | Bruker file strange, doubled in 4D |
| `scanners/br-broken-3d` | both-error | 1/1 | Bruker file broken, doubled in 3D |
| `scanners/br-broken-4d` | both-error | 1/1 | Bruker file broken, doubled in 4D |
| `scanners/br-short-3d` | both-error | 1/1 | Bruker file short, doubled in 3D |
| `scanners/br-short-4d` | both-error | 1/1 | Bruker file short, doubled in 4D |
| `scanners/br-other` | pass | 9/9 | a NIfTI file beside a visu_pars, which ITK reads as Bruker's (ITK-158) |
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
| `difftest/centre-of-negative-zero` | pass | 3/3 | the sign of a zero in the centre of an MGZ file's header: itk::Matrix times itk::Vector sums from 0 (larmorx had the fi… |
