# Parity: dcm2niix: DICOM files to images

**All cases agree.** 139 cases on the `standard` tier: 139 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** `larmorx dcm2niix` and `lx.dcm2niix` (the port, crates/larmorx-dcm2niix)
- **Reference:** dcm2niix v1.0.20241211, built from its own release with JPEG 2000 and JPEG-LS (scripts/build_dcm2niix_codecs_oracle.sh), run beside larmorx on the same folder
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-25 on Linux x86_64, with `python -m larmorx_validation parity dcm2niix --tier standard`
- **Original programs:** 19730 runs: 0 from the oracle cache, 19730 run (19730 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**The public validation sets:** 896 runs, 9,884 files, 3,752 images, 10 the program crashed, 10 hang on memory it never set (`images`: of `lx.dcm2niix`, against the command's files); by default 170 runs differ, each with its defect named.
**Folders of made series:** 3,700 runs, 14,455 files, 162 the program crashed, 34 hang on memory it never set; by default 1,302 runs differ, each with its defect named.
**nibabel's PAR files of Philips scanners:** 192 runs, 578 files; by default 1,841 slices, 1,841 slices at their place (each against its own line in the file).
**Folders of made PAR/REC and ECAT 7 files:** 3,000 runs, 8,534 files, 176 the program crashed, 5 hang on memory it never set; by default 11,821 slices, 11,821 slices at their place, 3,193 frames (each against its own line in the file).
**JPEG 2000 and JPEG-LS:** 630 runs, 1,054 files, 630 series with their own voxels.
**Calls with random arguments:** 5,100: 4,883 the same exit status, lines and files, 151 where the program crashes, 66 whose answer hangs on memory it never set.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, every line printed, every byte of the files | identical with `reproduce` |
| the default | identical, or the defect named |
| `lx.dcm2niix` | its files the command's; its images in memory those files as `lx.load` and nibabel read them |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| codecs | 5 | 5 | 0 | 0 | 0 |
| command | 22 | 22 | 0 | 0 | 0 |
| difftest | 19 | 19 | 0 | 0 | 0 |
| foreign | 14 | 14 | 0 | 0 | 0 |
| function | 2 | 2 | 0 | 0 | 0 |
| made | 20 | 20 | 0 | 0 | 0 |
| public | 56 | 56 | 0 | 0 | 0 |
| samples | 1 | 1 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (eb6a6c30b093) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |
| nibabel | 5.4.2 |

## Notes

Counted apart, never as the same: runs in which the program crashes, and answers that hang on memory it never set (told by a second run with other memory). More was compared with the crate's own tools, FreeSurfer 8.2.0's library included: `docs/dcm2niix.md`.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `public-dcm_qa` | pass | 4/4 | the public set dcm_qa, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_12bit` | pass | 5/5 | the public set dcm_qa_12bit, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_agfa` | pass | 5/5 | the public set dcm_qa_agfa, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_asl` | pass | 5/5 | the public set dcm_qa_asl, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_canon` | pass | 5/5 | the public set dcm_qa_canon, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_canon_61` | pass | 4/4 | the public set dcm_qa_canon_61, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_canon_enh` | pass | 5/5 | the public set dcm_qa_canon_enh, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_cs_dl` | pass | 4/4 | the public set dcm_qa_cs_dl, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_ct` | pass | 6/6 | the public set dcm_qa_ct, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_decubitus` | pass | 5/5 | the public set dcm_qa_decubitus, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_decubitus_ge` | pass | 4/4 | the public set dcm_qa_decubitus_ge, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_deident` | pass | 6/6 | the public set dcm_qa_deident, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_dixon` | pass | 4/4 | the public set dcm_qa_dixon, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_dti` | pass | 5/5 | the public set dcm_qa_dti, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_enh` | pass | 5/5 | the public set dcm_qa_enh, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_enh_compressed` | pass | 5/5 | the public set dcm_qa_enh_compressed, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_ep3d` | pass | 5/5 | the public set dcm_qa_ep3d, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_fmap` | pass | 5/5 | the public set dcm_qa_fmap, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_frag` | pass | 5/5 | the public set dcm_qa_frag, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_ge` | pass | 5/5 | the public set dcm_qa_ge, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_jpg` | pass | 5/5 | the public set dcm_qa_jpg, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_me` | pass | 5/5 | the public set dcm_qa_me, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_mosaic` | pass | 5/5 | the public set dcm_qa_mosaic, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_mprage` | pass | 4/4 | the public set dcm_qa_mprage, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_mrs` | pass | 4/4 | the public set dcm_qa_mrs, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_nih` | pass | 5/5 | the public set dcm_qa_nih, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_noRF` | pass | 5/5 | the public set dcm_qa_noRF, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_parametermap` | pass | 6/6 | the public set dcm_qa_parametermap, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_pdt2` | pass | 5/5 | the public set dcm_qa_pdt2, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_philips` | pass | 5/5 | the public set dcm_qa_philips, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_philips_asl` | pass | 5/5 | the public set dcm_qa_philips_asl, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_philips_asl_enh` | pass | 4/4 | the public set dcm_qa_philips_asl_enh, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_philips_dwi` | pass | 4/4 | the public set dcm_qa_philips_dwi, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_philips_enh` | pass | 4/4 | the public set dcm_qa_philips_enh, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_physio` | pass | 5/5 | the public set dcm_qa_physio, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_polar` | pass | 5/5 | the public set dcm_qa_polar, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_rgb` | pass | 5/5 | the public set dcm_qa_rgb, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_sag` | pass | 5/5 | the public set dcm_qa_sag, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_seg` | pass | 5/5 | the public set dcm_qa_seg, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_spec` | pass | 4/4 | the public set dcm_qa_spec, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_stc` | pass | 6/6 | the public set dcm_qa_stc, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_table` | pass | 5/5 | the public set dcm_qa_table, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_toshiba` | pass | 5/5 | the public set dcm_qa_toshiba, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_trt` | pass | 5/5 | the public set dcm_qa_trt, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_ts` | pass | 5/5 | the public set dcm_qa_ts, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_uih` | pass | 5/5 | the public set dcm_qa_uih, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_xa30` | pass | 5/5 | the public set dcm_qa_xa30, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_xa30i` | pass | 4/4 | the public set dcm_qa_xa30i, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_xa60` | pass | 5/5 | the public set dcm_qa_xa60, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_canon_61-unpacked` | pass | 5/5 | the public set dcm_qa_canon_61, unpacked, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_decubitus_ge-unpacked` | pass | 5/5 | the public set dcm_qa_decubitus_ge, unpacked, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_dixon-unpacked` | pass | 5/5 | the public set dcm_qa_dixon, unpacked, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_philips_asl_enh-unpacked` | pass | 5/5 | the public set dcm_qa_philips_asl_enh, unpacked, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_philips_dwi-unpacked` | pass | 5/5 | the public set dcm_qa_philips_dwi, unpacked, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_philips_enh-unpacked` | pass | 5/5 | the public set dcm_qa_philips_enh, unpacked, 5 sets of options, both modes, and `lx.dcm2niix` |
| `public-dcm_qa_xa30i-unpacked` | pass | 5/5 | the public set dcm_qa_xa30i, unpacked, 5 sets of options, both modes, and `lx.dcm2niix` |
| `samples-nibabel` | pass | 9/9 | nibabel's 32 PAR files, three sets of options, both modes, every slice's place |
| `made-1` | pass | 5/5 | 25 folders of made series (seed 1), both modes |
| `made-2` | pass | 5/5 | 25 folders of made series (seed 2), both modes |
| `command-1` | pass | 2/2 | 50 calls with random arguments (seed 1) |
| `command-2` | pass | 2/2 | 50 calls with random arguments (seed 2) |
| `foreign-1` | pass | 11/11 | 30 folders of made PAR/REC and ECAT 7 files (seed 1), both modes, every slice's place |
| `foreign-2` | pass | 12/12 | 30 folders of made PAR/REC and ECAT 7 files (seed 2), both modes, every slice's place |
| `codecs-1` | pass | 6/6 | 30 made series in JPEG 2000 and JPEG-LS (seed 1), their voxels known |
| `function-smoke` | pass | 3/3 | `lx.dcm2niix` on 5 folders of made series, three sets of options, both modes |
| `made-101` | pass | 6/6 | 100 folders of made series (seed 101), both modes |
| `made-102` | pass | 6/6 | 100 folders of made series (seed 102), both modes |
| `made-103` | pass | 5/5 | 100 folders of made series (seed 103), both modes |
| `made-104` | pass | 6/6 | 100 folders of made series (seed 104), both modes |
| `made-105` | pass | 6/6 | 100 folders of made series (seed 105), both modes |
| `made-106` | pass | 5/5 | 100 folders of made series (seed 106), both modes |
| `made-107` | pass | 6/6 | 100 folders of made series (seed 107), both modes |
| `made-108` | pass | 6/6 | 100 folders of made series (seed 108), both modes |
| `made-109` | pass | 6/6 | 100 folders of made series (seed 109), both modes |
| `made-110` | pass | 6/6 | 100 folders of made series (seed 110), both modes |
| `made-111` | pass | 6/6 | 100 folders of made series (seed 111), both modes |
| `made-112` | pass | 5/5 | 100 folders of made series (seed 112), both modes |
| `made-113` | pass | 6/6 | 100 folders of made series (seed 113), both modes |
| `made-114` | pass | 6/6 | 100 folders of made series (seed 114), both modes |
| `made-115` | pass | 6/6 | 100 folders of made series (seed 115), both modes |
| `made-116` | pass | 6/6 | 100 folders of made series (seed 116), both modes |
| `made-117` | pass | 5/5 | 100 folders of made series (seed 117), both modes |
| `made-118` | pass | 6/6 | 100 folders of made series (seed 118), both modes |
| `command-101` | pass | 3/3 | 250 calls with random arguments (seed 101) |
| `command-102` | pass | 3/3 | 250 calls with random arguments (seed 102) |
| `command-103` | pass | 3/3 | 250 calls with random arguments (seed 103) |
| `command-104` | pass | 4/4 | 250 calls with random arguments (seed 104) |
| `command-105` | pass | 2/2 | 250 calls with random arguments (seed 105) |
| `command-106` | pass | 3/3 | 250 calls with random arguments (seed 106) |
| `command-107` | pass | 2/2 | 250 calls with random arguments (seed 107) |
| `command-108` | pass | 3/3 | 250 calls with random arguments (seed 108) |
| `command-109` | pass | 2/2 | 250 calls with random arguments (seed 109) |
| `command-110` | pass | 3/3 | 250 calls with random arguments (seed 110) |
| `command-111` | pass | 4/4 | 250 calls with random arguments (seed 111) |
| `command-112` | pass | 3/3 | 250 calls with random arguments (seed 112) |
| `command-113` | pass | 2/2 | 250 calls with random arguments (seed 113) |
| `command-114` | pass | 3/3 | 250 calls with random arguments (seed 114) |
| `command-115` | pass | 2/2 | 250 calls with random arguments (seed 115) |
| `command-116` | pass | 3/3 | 250 calls with random arguments (seed 116) |
| `command-117` | pass | 2/2 | 250 calls with random arguments (seed 117) |
| `command-118` | pass | 3/3 | 250 calls with random arguments (seed 118) |
| `command-119` | pass | 2/2 | 250 calls with random arguments (seed 119) |
| `command-120` | pass | 3/3 | 250 calls with random arguments (seed 120) |
| `foreign-101` | pass | 12/12 | 120 folders of made PAR/REC and ECAT 7 files (seed 101), both modes, every slice's place |
| `foreign-102` | pass | 13/13 | 120 folders of made PAR/REC and ECAT 7 files (seed 102), both modes, every slice's place |
| `foreign-103` | pass | 12/12 | 120 folders of made PAR/REC and ECAT 7 files (seed 103), both modes, every slice's place |
| `foreign-104` | pass | 13/13 | 120 folders of made PAR/REC and ECAT 7 files (seed 104), both modes, every slice's place |
| `foreign-105` | pass | 12/12 | 120 folders of made PAR/REC and ECAT 7 files (seed 105), both modes, every slice's place |
| `foreign-106` | pass | 12/12 | 120 folders of made PAR/REC and ECAT 7 files (seed 106), both modes, every slice's place |
| `foreign-107` | pass | 12/12 | 120 folders of made PAR/REC and ECAT 7 files (seed 107), both modes, every slice's place |
| `foreign-108` | pass | 12/12 | 120 folders of made PAR/REC and ECAT 7 files (seed 108), both modes, every slice's place |
| `foreign-109` | pass | 12/12 | 120 folders of made PAR/REC and ECAT 7 files (seed 109), both modes, every slice's place |
| `foreign-110` | pass | 13/13 | 120 folders of made PAR/REC and ECAT 7 files (seed 110), both modes, every slice's place |
| `foreign-111` | pass | 13/13 | 120 folders of made PAR/REC and ECAT 7 files (seed 111), both modes, every slice's place |
| `foreign-112` | pass | 12/12 | 120 folders of made PAR/REC and ECAT 7 files (seed 112), both modes, every slice's place |
| `codecs-101` | pass | 5/5 | 150 made series in JPEG 2000 and JPEG-LS (seed 101), their voxels known |
| `codecs-102` | pass | 5/5 | 150 made series in JPEG 2000 and JPEG-LS (seed 102), their voxels known |
| `codecs-103` | pass | 5/5 | 150 made series in JPEG 2000 and JPEG-LS (seed 103), their voxels known |
| `codecs-104` | pass | 6/6 | 150 made series in JPEG 2000 and JPEG-LS (seed 104), their voxels known |
| `function-standard` | pass | 3/3 | `lx.dcm2niix` on 20 folders of made series, three sets of options, both modes |
| `difftest/b-values-beyond-counting` | pass | 1/1 | damaged b-values of 1e23: one more is the same number, so no volume counts as measured and none is moved |
| `difftest/empty-pixel-spacing` | pass | 2/2 | an empty pixel spacing is not told, noted (DCM-03) |
| `difftest/empty-slice-orientation` | pass | 2/2 | an empty orientation of Philips' slices is not told, noted (DCM-03) |
| `difftest/line-of-the-top-as-a-slice-old` | pass | 2/2 | the same in a version 3 file, whose image larmorx saves by default |
| `difftest/line-of-the-top-as-a-slice` | pass | 1/1 | a line of a PAR file's top that has lost its point is a slice, put by the counts read by then, noted (DCM-113) |
| `difftest/list-of-frames-far-behind` | pass | 2/2 | a damaged ECAT file whose next list of frames lies 4 GiB behind its place: 32 bits find it all the same, noted (DCM-129) |
| `difftest/no-times-but-an-order` | pass | 2/2 | slice times that are all 0: the protocol's order gives them, noted (DCM-77) |
| `difftest/par-by-name-dcm-in-pattern` | pass | 1/1 | a PAR file given by its name keeps the .dcm of the images' pattern |
| `difftest/rows-below-zero` | pass | 1/1 | a damaged file of -248 rows: its values are not stretched |
| `difftest/sampling-alone` | pass | 2/2 | a percent sampling without a percent phase field of view, noted (DCM-04) |
| `difftest/scales-of-another-file` | pass | 2/2 | the scales of the folder's last file, a multi-frame one, are not a series' own: noted (DCM-45) |
| `difftest/slice-times-in-seconds` | pass | 2/2 | slice times of 5 s with a repetition time of 2.5 s: the program compares seconds with milliseconds, noted (DCM-78) |
| `difftest/slices-far-away` | pass | 1/1 | a damaged position 1.5e19 mm away: the slices are not made even |
| `difftest/spacing-of-zero-damaged` | pass | 1/1 | the same in a damaged series |
| `difftest/spacing-of-zero` | pass | 1/1 | a slice's thickness over a spacing of 0 is no factor of interpolation |
| `difftest/tilt-of-90-degrees` | pass | 1/1 | a damaged tilt of 90 degrees: the rows it asks for overflow the header (DCM-36) |
| `difftest/tilt-of-files-in-no-order` | pass | 2/2 | a gantry's tilt told by the farthest slice, noted (DCM-102) |
| `difftest/times-beyond-an-int` | pass | 2/2 | damaged frames whose reference times fit no whole number: the order of the volumes |
| `difftest/times-of-the-series-before` | pass | 1/1 | reference times for one of two volumes: the program compares with what the series before left, noted (DCM-69) |
