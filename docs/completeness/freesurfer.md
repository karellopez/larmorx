# FreeSurfer: what is complete and what is not

What FreeSurfer 8.2.0's programs do, beside what larmorx's replicas do of it. A first form: `mri_convert`. Made by
`validation/investigations/completeness/freesurfer.py` from the original's source and runs of both programs on one
small volume. Not edited by hand. *both fail* says how the original refuses the value tried.

## The states

| State | Complete | Meaning |
|---|---|---|
| same | yes | both programs ran on the probe and wrote the same bytes |
| cases | yes | passing parity cases use it (their number is given) |
| both fail | yes | the original fails or crashes on the probe, and larmorx refuses it too |
| differs | no | both ran on the probe and the results differ |
| refused | no | the original does it; larmorx answers that it does not support it yet |
| fails | no | the original does it; larmorx fails with another message |
| missing | no | larmorx has no such operation yet |
| no case | no | larmorx accepts it, and no parity case uses it: nothing proves it |

## The counts

| Program | Items | Complete | Open | same | cases | both fail | differs | refused | fails | missing | no case |
|---|---|---|---|---|---|---|---|---|---|---|---|
| mri_convert | 379 | 373 | 6 | 270 | 0 | 103 | 2 | 0 | 0 | 0 | 4 |
| **all** | 379 | 373 | 6 | 270 | 0 | 103 | 2 | 0 | 0 | 0 | 4 |

Formats that are only read (DICOM, Siemens, GE, Bruker, AFNI, ...) show here as what `-it` does with a file FreeSurfer
wrote; their own files are the programs' probes' (`docs/validation/freesurfer-*.md`).

## mri_convert

### mri_convert: options (252 of 254 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `--debug` | mri_convert.cpp:250 | same |  |
| `-version2` | mri_convert.cpp:371 | same |  |
| `-r` (int, int, int) | mri_convert.cpp:375 | same |  |
| `--reorder` (int, int, int) | mri_convert.cpp:375 | same |  |
| `-r4` (int, int, int, int) | mri_convert.cpp:380 | same |  |
| `--reorder4` (int, int, int, int) | mri_convert.cpp:380 | same |  |
| `--shift` (int, int, int) | mri_convert.cpp:385 | same |  |
| `-ut` (float) | mri_convert.cpp:390 | same |  |
| `--upper_thresh` (float) | mri_convert.cpp:390 | same |  |
| `-oval` (int) | mri_convert.cpp:395 | same |  |
| `--outside_val` (int) | mri_convert.cpp:395 | same |  |
| `--no-dwi` | mri_convert.cpp:400 | same |  |
| `--debug` | mri_convert.cpp:401 | same |  |
| `--left-right-reverse` | mri_convert.cpp:405 | same |  |
| `--left-right-reverse-pix` | mri_convert.cpp:409 | same |  |
| `--left-right-mirror` (string) | mri_convert.cpp:413 | same |  |
| `--left-right-keep` (string) | mri_convert.cpp:424 | same |  |
| `--left-right-swap-label` | mri_convert.cpp:435 | same |  |
| `--left-right-swap-label-table` (string, string) | mri_convert.cpp:439 | same |  |
| `--flip-cols` | mri_convert.cpp:447 | same |  |
| `--slice-reverse` | mri_convert.cpp:451 | same |  |
| `--ascii` | mri_convert.cpp:455 | same |  |
| `--ascii+crsf` | mri_convert.cpp:460 | same |  |
| `--ascii-fcol` | mri_convert.cpp:465 | same |  |
| `--in_stats_table` | mri_convert.cpp:470 | both fail | exit 1: ERROR: loading y in.mgz as a stat table (tried: `--in_stats_table`) |
| `--out_stats_table` | mri_convert.cpp:475 | both fail | exit 1: type mri_convert -u for usage (tried: `--out_stats_table`) |
| `--invert_contrast` (float) | mri_convert.cpp:480 | same |  |
| `-i` (string) | mri_convert.cpp:484 | both fail | exit 1: type mri_convert -u for usage (tried: `-i x.txt`) |
| `--input_volume` (string) | mri_convert.cpp:484 | both fail | exit 1: type mri_convert -u for usage (tried: `--input_volume x.txt`) |
| `-o` (string) | mri_convert.cpp:489 | both fail | exit 1: type mri_convert -u for usage (tried: `-o x.txt`) |
| `--output_volume` (string) | mri_convert.cpp:489 | both fail | exit 1: type mri_convert -u for usage (tried: `--output_volume x.txt`) |
| `-c` | mri_convert.cpp:494 | same |  |
| `--conform` | mri_convert.cpp:494 | same |  |
| `--conform-dc` | mri_convert.cpp:499 | same |  |
| `--cw256` | mri_convert.cpp:504 | same |  |
| `--delete-cmds` | mri_convert.cpp:509 | same |  |
| `--new-transform-fname` (string) | mri_convert.cpp:512 | same |  |
| `--sphinx` | mri_convert.cpp:516 | same |  |
| `--rescale-dicom` | mri_convert.cpp:522 | both fail | exit 1: type mri_convert -u for usage (tried: `--rescale-dicom`) |
| `--no-rescale-dicom` | mri_convert.cpp:528 | same |  |
| `--bvec-scanner` | mri_convert.cpp:533 | same |  |
| `--bvec-voxel` | mri_convert.cpp:539 | same |  |
| `--no-analyze-rescale` | mri_convert.cpp:545 | same |  |
| `--autoalign` (string) | mri_convert.cpp:549 | same |  |
| `-nc` | mri_convert.cpp:556 | same |  |
| `--nochange` | mri_convert.cpp:556 | same |  |
| `-so` | mri_convert.cpp:561 | same |  |
| `--store_orig_ras2vox` | mri_convert.cpp:561 | same |  |
| `-cm` | mri_convert.cpp:566 | same |  |
| `--conform_min` | mri_convert.cpp:566 | same |  |
| `-cs` (float) | mri_convert.cpp:572 | same |  |
| `--conform_size` (float) | mri_convert.cpp:572 | same |  |
| `-po` | mri_convert.cpp:578 | same | writes no file, as FreeSurfer |
| `--parse_only` | mri_convert.cpp:578 | same | writes no file, as FreeSurfer |
| `-ii` | mri_convert.cpp:583 | same |  |
| `--in_info` | mri_convert.cpp:583 | same |  |
| `-oi` | mri_convert.cpp:588 | same |  |
| `--out_info` | mri_convert.cpp:588 | same |  |
| `-ti` | mri_convert.cpp:593 | same |  |
| `--template_info` | mri_convert.cpp:593 | same |  |
| `-is` | mri_convert.cpp:598 | same |  |
| `--in_stats` | mri_convert.cpp:598 | same |  |
| `-os` | mri_convert.cpp:603 | same |  |
| `--out_stats` | mri_convert.cpp:603 | same |  |
| `-ro` | mri_convert.cpp:608 | same | writes no file, as FreeSurfer |
| `--read_only` | mri_convert.cpp:608 | same | writes no file, as FreeSurfer |
| `-nw` | mri_convert.cpp:613 | same | writes no file, as FreeSurfer |
| `--no_write` | mri_convert.cpp:613 | same | writes no file, as FreeSurfer |
| `-im` | mri_convert.cpp:618 | same |  |
| `--in_matrix` | mri_convert.cpp:618 | same |  |
| `-om` | mri_convert.cpp:623 | same |  |
| `--out_matrix` | mri_convert.cpp:623 | same |  |
| `--force_ras_good` | mri_convert.cpp:628 | same |  |
| `--split` | mri_convert.cpp:632 | same |  |
| `-at` (string) | mri_convert.cpp:637 | same |  |
| `--apply_transform` (string) | mri_convert.cpp:637 | same |  |
| `-T` (string) | mri_convert.cpp:637 | same |  |
| `--like` (string) | mri_convert.cpp:645 | same |  |
| `--crop` (int, int, int) | mri_convert.cpp:653 | same |  |
| `--slice-crop` (int, int) | mri_convert.cpp:658 | same |  |
| `--cropsize` (int, int, int) | mri_convert.cpp:669 | same |  |
| `--devolvexfm` (string) | mri_convert.cpp:674 | same |  |
| `-ait` (string) | mri_convert.cpp:680 | same |  |
| `--apply_inverse_transform` (string) | mri_convert.cpp:680 | same |  |
| `--upsample` (int) | mri_convert.cpp:694 | same | its report holds memory: the exit status compared |
| `-iis` (float) | mri_convert.cpp:699 | same |  |
| `--in_i_size` (float) | mri_convert.cpp:699 | same |  |
| `-ijs` (float) | mri_convert.cpp:705 | same |  |
| `--in_j_size` (float) | mri_convert.cpp:705 | same |  |
| `-iks` (float) | mri_convert.cpp:711 | same |  |
| `--in_k_size` (float) | mri_convert.cpp:711 | same |  |
| `-ois` (float) | mri_convert.cpp:717 | same |  |
| `--out_i_size` (float) | mri_convert.cpp:717 | same |  |
| `-ojs` (float) | mri_convert.cpp:723 | same |  |
| `--out_j_size` (float) | mri_convert.cpp:723 | same |  |
| `-oks` (float) | mri_convert.cpp:729 | same |  |
| `--out_k_size` (float) | mri_convert.cpp:729 | same |  |
| `-iid` (float, float, float) | mri_convert.cpp:735 | same |  |
| `--in_i_direction` (float, float, float) | mri_convert.cpp:735 | same |  |
| `-ijd` (float, float, float) | mri_convert.cpp:769 | same |  |
| `--in_j_direction` (float, float, float) | mri_convert.cpp:769 | same |  |
| `-ikd` (float, float, float) | mri_convert.cpp:803 | same |  |
| `--in_k_direction` (float, float, float) | mri_convert.cpp:803 | same |  |
| `--ctab` (string) | mri_convert.cpp:837 | same |  |
| `--no-ctab` | mri_convert.cpp:841 | same |  |
| `--remove-ctab` | mri_convert.cpp:842 | same |  |
| `-io` (string) | mri_convert.cpp:843 | same |  |
| `--in_orientation` (string) | mri_convert.cpp:843 | same |  |
| `-oo` (string) | mri_convert.cpp:858 | same |  |
| `--out_orientation` (string) | mri_convert.cpp:858 | same |  |
| `-oid` (float, float, float) | mri_convert.cpp:873 | same |  |
| `--out_i_direction` (float, float, float) | mri_convert.cpp:873 | same |  |
| `-ojd` (float, float, float) | mri_convert.cpp:906 | same |  |
| `--out_j_direction` (float, float, float) | mri_convert.cpp:906 | same |  |
| `-okd` (float, float, float) | mri_convert.cpp:940 | same |  |
| `--out_k_direction` (float, float, float) | mri_convert.cpp:940 | same |  |
| `-ic` (float, float, float) | mri_convert.cpp:974 | same |  |
| `--in_center` (float, float, float) | mri_convert.cpp:974 | same |  |
| `-dic` (float, float, float) | mri_convert.cpp:980 | same |  |
| `--delta_in_center` (float, float, float) | mri_convert.cpp:980 | same |  |
| `-oc` (float, float, float) | mri_convert.cpp:986 | same |  |
| `--out_center` (float, float, float) | mri_convert.cpp:986 | same |  |
| `-oni` (int) | mri_convert.cpp:992 | same |  |
| `-oic` (int) | mri_convert.cpp:992 | same |  |
| `--out_i_count` (int) | mri_convert.cpp:992 | same |  |
| `-onj` (int) | mri_convert.cpp:999 | same |  |
| `-ojc` (int) | mri_convert.cpp:999 | same |  |
| `--out_j_count` (int) | mri_convert.cpp:999 | same |  |
| `-onk` (int) | mri_convert.cpp:1006 | same |  |
| `-okc` (int) | mri_convert.cpp:1006 | same |  |
| `--out_k_count` (int) | mri_convert.cpp:1006 | same |  |
| `-vs` (float, float, float) | mri_convert.cpp:1013 | same |  |
| `--voxsize` (float, float, float) | mri_convert.cpp:1013 | same |  |
| `-voxsize` (float, float, float) | mri_convert.cpp:1013 | same |  |
| `-ds` (float, float, float) | mri_convert.cpp:1020 | same |  |
| `--downsample` (float, float, float) | mri_convert.cpp:1020 | same |  |
| `-downsample` (float, float, float) | mri_convert.cpp:1020 | same |  |
| `-dsold` (float, float, float) | mri_convert.cpp:1027 | same |  |
| `--downsampleold` (float, float, float) | mri_convert.cpp:1027 | same |  |
| `-downsampleold` (float, float, float) | mri_convert.cpp:1027 | same |  |
| `-ds2` | mri_convert.cpp:1034 | same |  |
| `--downsample2` | mri_convert.cpp:1034 | same |  |
| `-ini` (int) | mri_convert.cpp:1039 | same |  |
| `-iic` (int) | mri_convert.cpp:1039 | same |  |
| `--in_i_count` (int) | mri_convert.cpp:1039 | same |  |
| `-inj` (int) | mri_convert.cpp:1046 | same |  |
| `-ijc` (int) | mri_convert.cpp:1046 | same |  |
| `--in_j_count` (int) | mri_convert.cpp:1046 | same |  |
| `-ink` (int) | mri_convert.cpp:1053 | same |  |
| `-ikc` (int) | mri_convert.cpp:1053 | same |  |
| `--in_k_count` (int) | mri_convert.cpp:1053 | same |  |
| `--antialias` | mri_convert.cpp:1060 | both fail | exit 1: mri_convert --antialias in.mgz out.mgz (tried: `--antialias`) |
| `--nthreads` (int) | mri_convert.cpp:1064 | same |  |
| `--threads` (int) | mri_convert.cpp:1064 | same |  |
| `--fwhm` (float) | mri_convert.cpp:1072 | same |  |
| `--reduce` (int) | mri_convert.cpp:1078 | same |  |
| `-tr` (float) | mri_convert.cpp:1083 | same |  |
| `-TI` (float) | mri_convert.cpp:1088 | same |  |
| `-te` (float) | mri_convert.cpp:1093 | same |  |
| `-flip_angle` (float) | mri_convert.cpp:1098 | same |  |
| `-odt` (string) | mri_convert.cpp:1104 | same |  |
| `--out_data_type` (string) | mri_convert.cpp:1104 | same |  |
| `--bfile-little-endian` | mri_convert.cpp:1136 | same |  |
| `--rescale` | mri_convert.cpp:1138 | same |  |
| `-sc` | mri_convert.cpp:1143 | same |  |
| `--scale` | mri_convert.cpp:1143 | same |  |
| `-osc` | mri_convert.cpp:1149 | same |  |
| `--out-scale` | mri_convert.cpp:1149 | same |  |
| `--rescale-voxel` | mri_convert.cpp:1155 | same |  |
| `-rt` (string) | mri_convert.cpp:1162 | same |  |
| `--resample_type` (string) | mri_convert.cpp:1162 | same |  |
| `-it` (string) | mri_convert.cpp:1198 | same |  |
| `--in_type` (string) | mri_convert.cpp:1198 | same |  |
| `-dicomread3` | mri_convert.cpp:1205 | same |  |
| `-dcm2niix` | mri_convert.cpp:1205 | same |  |
| `--dcm2niix` | mri_convert.cpp:1205 | same |  |
| `-no-dcm2niix` | mri_convert.cpp:1209 | same |  |
| `--no-dcm2niix` | mri_convert.cpp:1209 | same |  |
| `-createBIDS` | mri_convert.cpp:1213 | both fail | exit 1: mri_convert -createBIDS in.mgz out.mgz (tried: `-createBIDS`) |
| `--createBIDS` | mri_convert.cpp:1213 | both fail | exit 1: mri_convert --createBIDS in.mgz out.mgz (tried: `--createBIDS`) |
| `-dcm2niix-createBIDS` | mri_convert.cpp:1213 | both fail | exit 1: mri_convert -dcm2niix-createBIDS in.mgz out.mgz (tried: `-dcm2niix-createBIDS`) |
| `--dcm2niix-createBIDS` | mri_convert.cpp:1213 | both fail | exit 1: mri_convert --dcm2niix-createBIDS in.mgz out.mgz (tried: `--dcm2niix-createBIDS`) |
| `-dcm2niix-outdir` | mri_convert.cpp:1218 | same |  |
| `--dcm2niix-outdir` | mri_convert.cpp:1218 | same |  |
| `-dcm2niix-no-ForceStackSameSeries` | mri_convert.cpp:1222 | same |  |
| `--dcm2niix-no-ForceStackSameSeries` | mri_convert.cpp:1222 | same |  |
| `-dcm2niix-info-dump` | mri_convert.cpp:1226 | same |  |
| `--dcm2niix-info-dump` | mri_convert.cpp:1226 | same |  |
| `-dcm2niix-dicom-flist` | mri_convert.cpp:1230 | same |  |
| `--dcm2niix-dicom-flist` | mri_convert.cpp:1230 | same |  |
| `-dcm2niix-singlefile` | mri_convert.cpp:1234 | same |  |
| `--dcm2niix-singlefile` | mri_convert.cpp:1234 | same |  |
| `-dcm2niix-opts` | mri_convert.cpp:1238 | same |  |
| `--dcm2niix-opts` | mri_convert.cpp:1238 | same |  |
| `-siemens-ascii-dump` | mri_convert.cpp:1245 | same |  |
| `-siemens-ascii-alt-dump` | mri_convert.cpp:1249 | same |  |
| `-dicomread2` | mri_convert.cpp:1253 | same |  |
| `-dicomread0` | mri_convert.cpp:1257 | same |  |
| `-siemensBVecsCross` | mri_convert.cpp:1261 | same |  |
| `-no-siemensBVecsCross` | mri_convert.cpp:1265 | same |  |
| `-ot` (string) | mri_convert.cpp:1269 | same |  |
| `--out_type` (string) | mri_convert.cpp:1269 | same |  |
| `-tt` (string) | mri_convert.cpp:1277 | same |  |
| `--template_type` (string) | mri_convert.cpp:1277 | same |  |
| `-sn` (string) | mri_convert.cpp:1284 | same |  |
| `--subject_name` (string) | mri_convert.cpp:1284 | same |  |
| `-gis` (string) | mri_convert.cpp:1289 | same |  |
| `--gdf_image_stem` (string) | mri_convert.cpp:1289 | same |  |
| `-rl` (string) | mri_convert.cpp:1301 | same |  |
| `--reslice_like` (string) | mri_convert.cpp:1301 | same |  |
| `-f` | mri_convert.cpp:1307 | same |  |
| `--frame` | mri_convert.cpp:1307 | same |  |
| `--erode-seg` (int) | mri_convert.cpp:1321 | same |  |
| `--dil-seg` (int) | mri_convert.cpp:1326 | same |  |
| `--dil-seg-mask` (string) | mri_convert.cpp:1331 | same |  |
| `--cutends` (int) | mri_convert.cpp:1335 | same |  |
| `--slice-bias` (float) | mri_convert.cpp:1340 | same |  |
| `--mid-frame` | mri_convert.cpp:1345 | same |  |
| `--fsubsample` (int, int, int) | mri_convert.cpp:1350 | same |  |
| `-il` (string) | mri_convert.cpp:1363 | same |  |
| `--in_like` (string) | mri_convert.cpp:1363 | same |  |
| `--first-dicom` (string) | mri_convert.cpp:1368 | both fail | exit 1: ERROR: there is no first dicom file (tried: `--first-dicom x.txt`) |
| `-roi` | mri_convert.cpp:1377 | both fail | exit 1: mri_convert -roi in.mgz out.mgz (tried: `-roi`) |
| `--roi` | mri_convert.cpp:1377 | both fail | exit 1: mri_convert --roi in.mgz out.mgz (tried: `--roi`) |
| `-fp` | mri_convert.cpp:1381 | same |  |
| `--fill_parcellation` | mri_convert.cpp:1381 | same |  |
| `-zo` | mri_convert.cpp:1386 | same |  |
| `--zero_outlines` | mri_convert.cpp:1386 | same |  |
| `-sp` (int) | mri_convert.cpp:1391 | both fail | exit 1: type mri_convert -u for usage (tried: `-sp 1`) |
| `--smooth_parcellation` (int) | mri_convert.cpp:1391 | both fail | exit 1: type mri_convert -u for usage (tried: `--smooth_parcellation`) |
| `-cf` (string) | mri_convert.cpp:1404 | same |  |
| `--color_file` (string) | mri_convert.cpp:1404 | same |  |
| `-nt` | mri_convert.cpp:1410 | same |  |
| `--no_translate` | mri_convert.cpp:1410 | same |  |
| `-ns` (int) | mri_convert.cpp:1415 | same |  |
| `--no_scale` (int) | mri_convert.cpp:1415 | same |  |
| `-nth` (int) | mri_convert.cpp:1421 | same |  |
| `--nth_frame` (int) | mri_convert.cpp:1421 | same |  |
| `-cg` | mri_convert.cpp:1426 | same |  |
| `--crop_gdf` | mri_convert.cpp:1426 | same |  |
| `--status` | mri_convert.cpp:1440 | same |  |
| `--statusfile` | mri_convert.cpp:1440 | same |  |
| `--sdcmlist` (int, int, int) | mri_convert.cpp:1464 | same |  |
| `--mosaic-fix-noascii` | mri_convert.cpp:1513 | same |  |
| `-zgez` | mri_convert.cpp:1546 | same |  |
| `--zero_ge_z_offset` | mri_convert.cpp:1546 | same |  |
| `-nozgez` | mri_convert.cpp:1552 | same |  |
| `--no_zero_ge_z_offset` | mri_convert.cpp:1552 | same |  |
| `--nskip` (int) | mri_convert.cpp:1557 | same |  |
| `--ndrop` (int) | mri_convert.cpp:1567 | same |  |
| `--diag` (int) | mri_convert.cpp:1577 | no case | a diagnostic setting, never given to the official program: written from the source (tried: `--diag 1`) |
| `--diag-debug` | mri_convert.cpp:1579 | no case | a diagnostic setting, never given to the official program: written from the source (tried: `--diag-debug`) |
| `--mra` | mri_convert.cpp:1581 | same |  |
| `--auto-slice-res` | mri_convert.cpp:1588 | same |  |

### mri_convert: values (11 of 11 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `--out_data_type uchar` | mri_convert.cpp:1108 | same |  |
| `--out_data_type short` | mri_convert.cpp:1112 | same |  |
| `--out_data_type int` | mri_convert.cpp:1116 | same |  |
| `--out_data_type float` | mri_convert.cpp:1120 | same |  |
| `--out_data_type rgb` | mri_convert.cpp:1124 | both fail | exit 1: ERROR: failure writing out.mgz (tried: `--out_data_type rgb -ns 1`) |
| `--resample_type interpolate` | mri_convert.cpp:1166 | same |  |
| `--resample_type nearest` | mri_convert.cpp:1170 | same |  |
| `--resample_type vote` | mri_convert.cpp:1174 | same |  |
| `--resample_type weighted` | mri_convert.cpp:1178 | same |  |
| `--resample_type sinc` | mri_convert.cpp:1182 | both fail | exit 1: type mri_convert -u for usage (tried: `--resample_type sinc -vs 1.5 1.5 1.5`) |
| `--resample_type cubic` | mri_convert.cpp:1186 | same |  |

### mri_convert: written (55 of 57 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `-ot gz` | mri_identify.cpp:157 | both fail | exit 1: ERROR: failure writing out.gz as volume type -2 |
| `-ot ae` | mri_identify.cpp:158 | both fail | exit 1: ERROR: failure writing out.ae as volume type 30 |
| `-ot sae` | mri_identify.cpp:158 | both fail | exit 1: ERROR: failure writing out.sae as volume type 30 |
| `-ot csae` | mri_identify.cpp:158 | both fail | exit 1: ERROR: failure writing out.csae as volume type 30 |
| `-ot m3z` | mri_identify.cpp:159 | both fail | exit 1: ERROR: failure writing out.m3z as volume type 29 |
| `-ot m3d` | mri_identify.cpp:159 | both fail | exit 1: ERROR: failure writing out.m3d as volume type 29 |
| `-ot cor` | mri_identify.cpp:160 | same |  |
| `-ot minc` | mri_identify.cpp:161 | same |  |
| `-ot mnc` | mri_identify.cpp:161 | same |  |
| `-ot spm` | mri_identify.cpp:162 | same |  |
| `-ot analyze` | mri_identify.cpp:162 | same |  |
| `-ot analyze3d` | mri_identify.cpp:162 | same |  |
| `-ot analyze4d` | mri_identify.cpp:163 | both fail | exit 1: ERROR: failure writing out.analyze4d as volume type 16 |
| `-ot img` | mri_identify.cpp:163 | same |  |
| `-ot mgh` | mri_identify.cpp:165 | same |  |
| `-ot mgz` | mri_identify.cpp:165 | same |  |
| `-ot gca` | mri_identify.cpp:166 | both fail | exit 1: ERROR: failure writing out.gca as volume type 22 |
| `-ot signa` | mri_identify.cpp:167 | both fail | exit 1: ERROR: failure writing out.signa as volume type 14 |
| `-ot ge` | mri_identify.cpp:168 | both fail | exit 1: ERROR: failure writing out.ge as volume type 4 |
| `-ot genesis` | mri_identify.cpp:168 | both fail | exit 1: ERROR: failure writing out.genesis as volume type 4 |
| `-ot gelx` | mri_identify.cpp:169 | differs | stderr line 0: ['error: MRIwriteType(): writing of GE LX file type not supported'] vs ['error: MRIwriteType(): code inconsistency (file type recognized but not caught)'] |
| `-ot lx` | mri_identify.cpp:169 | differs | stderr line 0: ['error: MRIwriteType(): writing of GE LX file type not supported'] vs ['error: MRIwriteType(): code inconsistency (file type recognized but not caught)'] |
| `-ot bshort` | mri_identify.cpp:170 | same |  |
| `-ot bfloat` | mri_identify.cpp:171 | same |  |
| `-ot bhdr` | mri_identify.cpp:172 | same |  |
| `-ot siemens` | mri_identify.cpp:173 | both fail | exit 1: ERROR: failure writing out.siemens as volume type 6 |
| `-ot ima` | mri_identify.cpp:173 | both fail | exit 1: ERROR: failure writing out.ima as volume type 6 |
| `-ot dicom` | mri_identify.cpp:174 | both fail | exit 1: ERROR: failure writing out.dicom as volume type 15 |
| `-ot siemens_dicom` | mri_identify.cpp:175 | both fail | exit 1: ERROR: failure writing out.siemens_dicom as volume type 17 |
| `-ot brik` | mri_identify.cpp:176 | both fail | exit 1: ERROR: failure writing out.brik as volume type 7 |
| `-ot afni` | mri_identify.cpp:176 | both fail | exit 1: ERROR: failure writing out.afni as volume type 7 |
| `-ot sdt` | mri_identify.cpp:177 | both fail | exit 1: ERROR: failure writing out.sdt as volume type 10 |
| `-ot varian` | mri_identify.cpp:177 | both fail | exit 1: ERROR: failure writing out.varian as volume type 10 |
| `-ot otl` | mri_identify.cpp:178 | both fail | exit 1: ERROR: failure writing out.otl as volume type 11 |
| `-ot outline` | mri_identify.cpp:178 | both fail | exit 1: ERROR: failure writing out.outline as volume type 11 |
| `-ot gdf` | mri_identify.cpp:179 | both fail | exit 1: mri_convert -ot gdf in.mgz out.gdf |
| `-ot bruker` | mri_identify.cpp:180 | both fail | exit 1: ERROR: failure writing out.bruker as volume type 18 |
| `-ot ximg` | mri_identify.cpp:181 | both fail | exit 1: ERROR: failure writing out.ximg as volume type 19 |
| `-ot nifti1` | mri_identify.cpp:182 | same |  |
| `-ot nii` | mri_identify.cpp:183 | same |  |
| `-ot nrrd` | mri_identify.cpp:184 | both fail | exit 1: ERROR: failure writing out.nrrd as volume type 26 |
| `-ot mat` | mri_identify.cpp:186 | both fail | exit 252: writing to out.mat... |
| `-ot svs` | mri_identify.cpp:186 | both fail | exit 252: writing to out.svs... |
| `-ot tif` | mri_identify.cpp:186 | both fail | exit 252: writing to out.tif... |
| `-ot tiff` | mri_identify.cpp:186 | both fail | exit 252: writing to out.tiff... |
| `-ot jpg` | mri_identify.cpp:186 | both fail | exit 252: writing to out.jpg... |
| `-ot jpeg` | mri_identify.cpp:186 | both fail | exit 252: writing to out.jpeg... |
| `-ot pgm` | mri_identify.cpp:187 | both fail | exit 252: writing to out.pgm... |
| `-ot ppm` | mri_identify.cpp:187 | both fail | exit 252: writing to out.ppm... |
| `-ot pbm` | mri_identify.cpp:187 | both fail | exit 252: writing to out.pbm... |
| `-ot rgb` | mri_identify.cpp:187 | both fail | exit 252: writing to out.rgb... |
| `-ot curv` | mri_identify.cpp:189 | both fail | exit 1: ERROR: failure writing out.curv as volume type 25 |
| `-ot gii` | mri_identify.cpp:190 | same |  |
| `-ot vtk` | mri_identify.cpp:191 | both fail | exit 1: ERROR: failure writing out.vtk as volume type 28 |
| `-ot label` | mri_identify.cpp:192 | both fail | exit 1: ERROR: failure writing out.label as volume type 32 |
| `-ot annot` | mri_identify.cpp:193 | both fail | exit 1: ERROR: failure writing out.annot as volume type 33 |
| `-ot npy` | mri_identify.cpp:194 | both fail | exit 1: ERROR: failure writing out.npy as volume type 34 |

### mri_convert: read (55 of 57 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `-it gz` | mri_identify.cpp:157 | both fail | nothing to read: FreeSurfer writes none |
| `-it ae` | mri_identify.cpp:158 | both fail | nothing to read: FreeSurfer writes none |
| `-it sae` | mri_identify.cpp:158 | both fail | nothing to read: FreeSurfer writes none |
| `-it csae` | mri_identify.cpp:158 | both fail | nothing to read: FreeSurfer writes none |
| `-it m3z` | mri_identify.cpp:159 | both fail | nothing to read: FreeSurfer writes none |
| `-it m3d` | mri_identify.cpp:159 | both fail | nothing to read: FreeSurfer writes none |
| `-it cor` | mri_identify.cpp:160 | same |  |
| `-it minc` | mri_identify.cpp:161 | same |  |
| `-it mnc` | mri_identify.cpp:161 | same |  |
| `-it spm` | mri_identify.cpp:162 | same |  |
| `-it analyze` | mri_identify.cpp:162 | both fail | exit 1: ERROR: analyzeRead(): cannot find any files for @DIR@/out.analyze |
| `-it analyze3d` | mri_identify.cpp:162 | both fail | exit 1: ERROR: analyzeRead(): cannot find any files for @DIR@/out.analyze3d |
| `-it analyze4d` | mri_identify.cpp:163 | both fail | nothing to read: FreeSurfer writes none |
| `-it img` | mri_identify.cpp:163 | same |  |
| `-it mgh` | mri_identify.cpp:165 | same |  |
| `-it mgz` | mri_identify.cpp:165 | same |  |
| `-it gca` | mri_identify.cpp:166 | both fail | nothing to read: FreeSurfer writes none |
| `-it signa` | mri_identify.cpp:167 | both fail | nothing to read: FreeSurfer writes none |
| `-it ge` | mri_identify.cpp:168 | both fail | nothing to read: FreeSurfer writes none |
| `-it genesis` | mri_identify.cpp:168 | both fail | nothing to read: FreeSurfer writes none |
| `-it gelx` | mri_identify.cpp:169 | no case | nothing to read |
| `-it lx` | mri_identify.cpp:169 | no case | nothing to read |
| `-it bshort` | mri_identify.cpp:170 | both fail | exit 1: reading from out.bshort... |
| `-it bfloat` | mri_identify.cpp:171 | both fail | exit 1: reading from out.bfloat... |
| `-it bhdr` | mri_identify.cpp:172 | same |  |
| `-it siemens` | mri_identify.cpp:173 | both fail | nothing to read: FreeSurfer writes none |
| `-it ima` | mri_identify.cpp:173 | both fail | nothing to read: FreeSurfer writes none |
| `-it dicom` | mri_identify.cpp:174 | both fail | nothing to read: FreeSurfer writes none |
| `-it siemens_dicom` | mri_identify.cpp:175 | both fail | nothing to read: FreeSurfer writes none |
| `-it brik` | mri_identify.cpp:176 | both fail | nothing to read: FreeSurfer writes none |
| `-it afni` | mri_identify.cpp:176 | both fail | nothing to read: FreeSurfer writes none |
| `-it sdt` | mri_identify.cpp:177 | both fail | nothing to read: FreeSurfer writes none |
| `-it varian` | mri_identify.cpp:177 | both fail | nothing to read: FreeSurfer writes none |
| `-it otl` | mri_identify.cpp:178 | both fail | nothing to read: FreeSurfer writes none |
| `-it outline` | mri_identify.cpp:178 | both fail | nothing to read: FreeSurfer writes none |
| `-it gdf` | mri_identify.cpp:179 | both fail | nothing to read: FreeSurfer writes none |
| `-it bruker` | mri_identify.cpp:180 | both fail | nothing to read: FreeSurfer writes none |
| `-it ximg` | mri_identify.cpp:181 | both fail | nothing to read: FreeSurfer writes none |
| `-it nifti1` | mri_identify.cpp:182 | same |  |
| `-it nii` | mri_identify.cpp:183 | same |  |
| `-it nrrd` | mri_identify.cpp:184 | both fail | nothing to read: FreeSurfer writes none |
| `-it mat` | mri_identify.cpp:186 | both fail | nothing to read: FreeSurfer writes none |
| `-it svs` | mri_identify.cpp:186 | both fail | nothing to read: FreeSurfer writes none |
| `-it tif` | mri_identify.cpp:186 | both fail | nothing to read: FreeSurfer writes none |
| `-it tiff` | mri_identify.cpp:186 | both fail | nothing to read: FreeSurfer writes none |
| `-it jpg` | mri_identify.cpp:186 | both fail | nothing to read: FreeSurfer writes none |
| `-it jpeg` | mri_identify.cpp:186 | both fail | nothing to read: FreeSurfer writes none |
| `-it pgm` | mri_identify.cpp:187 | both fail | nothing to read: FreeSurfer writes none |
| `-it ppm` | mri_identify.cpp:187 | both fail | nothing to read: FreeSurfer writes none |
| `-it pbm` | mri_identify.cpp:187 | both fail | nothing to read: FreeSurfer writes none |
| `-it rgb` | mri_identify.cpp:187 | both fail | nothing to read: FreeSurfer writes none |
| `-it curv` | mri_identify.cpp:189 | both fail | nothing to read: FreeSurfer writes none |
| `-it gii` | mri_identify.cpp:190 | same |  |
| `-it vtk` | mri_identify.cpp:191 | both fail | nothing to read: FreeSurfer writes none |
| `-it label` | mri_identify.cpp:192 | both fail | nothing to read: FreeSurfer writes none |
| `-it annot` | mri_identify.cpp:193 | both fail | nothing to read: FreeSurfer writes none |
| `-it npy` | mri_identify.cpp:194 | both fail | nothing to read: FreeSurfer writes none |
