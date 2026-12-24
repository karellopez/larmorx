# mri_convert, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_convert.cpp | same | `mri_convert in.mgz out.nii.gz` |

## Options (256 of 262)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--debug` | mri_convert.cpp:250 | same | `mri_convert --debug in.mgz out.mgz` |
| `-version2` | mri_convert.cpp:371 | same | `mri_convert -version2 in.mgz out.mgz` |
| `-r` (int, int, int) | mri_convert.cpp:375 | same | `mri_convert -r 2 1 3 b.mgz out.nii.gz` |
| `--reorder` (int, int, int) | mri_convert.cpp:375 | same | `mri_convert --reorder 1 -3 2 in.mgz out.mgz` |
| `-r4` (int, int, int, int) | mri_convert.cpp:380 | same | `mri_convert -r4 1 2 3 4 two.mgz out.mgz` |
| `--reorder4` (int, int, int, int) | mri_convert.cpp:380 | same | `mri_convert --reorder4 1 2 3 4 two.mgz out.mgz` |
| `--shift` (int, int, int) | mri_convert.cpp:385 | same | `mri_convert --shift 1 0 2 in.mgz out.mgz` |
| `-ut` (float) | mri_convert.cpp:390 | same | `mri_convert -ut 1.5 in.mgz out.mgz` |
| `--upper_thresh` (float) | mri_convert.cpp:390 | same | `mri_convert --upper_thresh 1.5 in.mgz out.mgz` |
| `-oval` (int) | mri_convert.cpp:395 | same | `mri_convert -oval 1 in.mgz out.mgz` |
| `--outside_val` (int) | mri_convert.cpp:395 | same | `mri_convert --outside_val 1 in.mgz out.mgz` |
| `--no-dwi` | mri_convert.cpp:400 | same | `mri_convert --no-dwi in.mgz out.mgz` |
| `--left-right-reverse` | mri_convert.cpp:405 | same | `mri_convert --left-right-reverse in.mgz out.mgz` |
| `--left-right-reverse-pix` | mri_convert.cpp:409 | same | `mri_convert --left-right-reverse-pix in.mgz out.mgz` |
| `--left-right-mirror` (word) | mri_convert.cpp:413 | same | `mri_convert --left-right-mirror lh in.mgz out.mgz` |
| `--left-right-keep` (word) | mri_convert.cpp:424 | same | `mri_convert --left-right-keep rh in.mgz out.mgz` |
| `--left-right-swap-label` | mri_convert.cpp:435 | same | `mri_convert --left-right-swap-label in.mgz out.mgz` |
| `--left-right-swap-label-table` (word, word) | mri_convert.cpp:439 | same | `mri_convert --left-right-swap-label-table x.txt x.txt in.mgz out.mgz` |
| `--flip-cols` | mri_convert.cpp:447 | same | `mri_convert --flip-cols in.mgz out.mgz` |
| `--slice-reverse` | mri_convert.cpp:451 | same | `mri_convert --slice-reverse in.mgz out.mgz` |
| `--ascii` | mri_convert.cpp:455 | same | `mri_convert --ascii in.mgz out.mgz` |
| `--ascii+crsf` | mri_convert.cpp:460 | same | `mri_convert --ascii+crsf in.mgz out.mgz` |
| `--ascii-fcol` | mri_convert.cpp:465 | same | `mri_convert --ascii-fcol in.mgz out.mgz` |
| `--in_stats_table` | mri_convert.cpp:470 | same | `mri_convert --in_stats_table t.dat out.mgz` |
| `--out_stats_table` | mri_convert.cpp:475 | same | `mri_convert --out_stats_table --in_stats_table --like t.dat t.dat out.dat` |
| `--invert_contrast` (float) | mri_convert.cpp:480 | same | `mri_convert --invert_contrast 1.5 in.mgz out.mgz` |
| `-i` (word) | mri_convert.cpp:484 | same | `mri_convert -i in.mgz -o out.mgz` |
| `--input_volume` (word) | mri_convert.cpp:484 | same | `mri_convert --input_volume in.mgz --output_volume out.mgz` |
| `-o` (word) | mri_convert.cpp:489 | same | `mri_convert -i in.mgz -o out.mgz` |
| `--output_volume` (word) | mri_convert.cpp:489 | same | `mri_convert --input_volume in.mgz --output_volume out.mgz` |
| `-c` | mri_convert.cpp:494 | same | `mri_convert -c in.mgz out.mgz` |
| `--conform` | mri_convert.cpp:494 | same | `mri_convert --conform in.mgz out.mgz` |
| `--conform-dc` | mri_convert.cpp:499 | same | `mri_convert --conform-dc in.mgz out.mgz` |
| `--cw256` | mri_convert.cpp:504 | same | `mri_convert --cw256 in.mgz out.mgz` |
| `--delete-cmds` | mri_convert.cpp:509 | same | `mri_convert --delete-cmds in.mgz out.mgz` |
| `--new-transform-fname` (word) | mri_convert.cpp:512 | same | `mri_convert --new-transform-fname x.txt in.mgz out.mgz` |
| `--sphinx` | mri_convert.cpp:516 | same | `mri_convert --sphinx in.mgz out.mgz` |
| `--no-rescale-dicom` | mri_convert.cpp:528 | same | `mri_convert --no-rescale-dicom in.mgz out.mgz` |
| `--bvec-scanner` | mri_convert.cpp:533 | same | `mri_convert --bvec-scanner in.mgz out.mgz` |
| `--bvec-voxel` | mri_convert.cpp:539 | same | `mri_convert --bvec-voxel in.mgz out.mgz` |
| `--no-analyze-rescale` | mri_convert.cpp:545 | same | `mri_convert --no-analyze-rescale in.mgz out.mgz` |
| `--autoalign` (word) | mri_convert.cpp:549 | same | `mri_convert --autoalign x.txt in.mgz out.mgz` |
| `-nc` | mri_convert.cpp:556 | same | `mri_convert -nc in.mgz out.mgz` |
| `--nochange` | mri_convert.cpp:556 | same | `mri_convert --nochange in.mgz out.mgz` |
| `-so` | mri_convert.cpp:561 | same | `mri_convert -so in.mgz out.mgz` |
| `--store_orig_ras2vox` | mri_convert.cpp:561 | same | `mri_convert --store_orig_ras2vox in.mgz out.mgz` |
| `-cm` | mri_convert.cpp:566 | same | `mri_convert -cm in.mgz out.mgz` |
| `--conform_min` | mri_convert.cpp:566 | same | `mri_convert --conform_min in.mgz out.mgz` |
| `-cs` (float) | mri_convert.cpp:572 | same | `mri_convert -cs 2 in.mgz out.mgz` |
| `--conform_size` (float) | mri_convert.cpp:572 | same | `mri_convert --conform_size 2 in.mgz out.mgz` |
| `-po` | mri_convert.cpp:578 | same | `mri_convert -po in.mgz out.mgz` |
| `--parse_only` | mri_convert.cpp:578 | same | `mri_convert --parse_only in.mgz out.mgz` |
| `-ii` | mri_convert.cpp:583 | same | `mri_convert -ii in.mgz out.mgz` |
| `--in_info` | mri_convert.cpp:583 | same | `mri_convert --in_info in.mgz out.mgz` |
| `-oi` | mri_convert.cpp:588 | same | `mri_convert -oi in.mgz out.mgz` |
| `--out_info` | mri_convert.cpp:588 | same | `mri_convert --out_info in.mgz out.mgz` |
| `-ti` | mri_convert.cpp:593 | same | `mri_convert -TI 1.5 in.mgz out.mgz` |
| `--template_info` | mri_convert.cpp:593 | same | `mri_convert --template_info in.mgz out.mgz` |
| `-is` | mri_convert.cpp:598 | same | `mri_convert -is in.mgz out.mgz` |
| `--in_stats` | mri_convert.cpp:598 | same | `mri_convert --in_stats in.mgz out.mgz` |
| `-os` | mri_convert.cpp:603 | same | `mri_convert -os in.mgz out.mgz` |
| `--out_stats` | mri_convert.cpp:603 | same | `mri_convert --out_stats in.mgz out.mgz` |
| `-ro` | mri_convert.cpp:608 | same | `mri_convert -ro in.mgz out.mgz` |
| `--read_only` | mri_convert.cpp:608 | same | `mri_convert --read_only in.mgz out.mgz` |
| `-nw` | mri_convert.cpp:613 | same | `mri_convert -nw in.mgz out.mgz` |
| `--no_write` | mri_convert.cpp:613 | same | `mri_convert --no_write in.mgz out.mgz` |
| `-im` | mri_convert.cpp:618 | same | `mri_convert -im in.mgz out.mgz` |
| `--in_matrix` | mri_convert.cpp:618 | same | `mri_convert --in_matrix in.mgz out.mgz` |
| `-om` | mri_convert.cpp:623 | same | `mri_convert -om a.mgz out.mgz` |
| `--out_matrix` | mri_convert.cpp:623 | same | `mri_convert --out_matrix in.mgz out.mgz` |
| `--force_ras_good` | mri_convert.cpp:628 | same | `mri_convert --force_ras_good in.mgz out.mgz` |
| `--split` | mri_convert.cpp:632 | same | `mri_convert --split two.mgz out.mgz` |
| `-at` (word) | mri_convert.cpp:637 | same | `mri_convert in.mgz out.mgz -at in.lta` |
| `--apply_transform` (word) | mri_convert.cpp:637 | same | `mri_convert --apply_transform t.xfm in.mgz out.mgz` |
| `-T` (word) | mri_convert.cpp:637 | same | `mri_convert -T t.xfm in.mgz out.mgz` |
| `--like` (word) | mri_convert.cpp:645 | same | `mri_convert --like like.mgz in.mgz out.mgz` |
| `--crop` (int, int, int) | mri_convert.cpp:653 | same | `mri_convert --crop 6 5 4 in.mgz out.mgz` |
| `--slice-crop` (int, int) | mri_convert.cpp:658 | same | `mri_convert --slice-crop 2 5 in.mgz out.mgz` |
| `--cropsize` (int, int, int) | mri_convert.cpp:669 | same | `mri_convert --cropsize 6 5 4 in.mgz out.mgz` |
| `--devolvexfm` (word) | mri_convert.cpp:674 | same | `mri_convert --devolvexfm x.txt in.mgz out.mgz` |
| `-ait` (word) | mri_convert.cpp:680 | same | `mri_convert -ait t.xfm in.mgz out.mgz` |
| `--apply_inverse_transform` (word) | mri_convert.cpp:680 | same | `mri_convert --apply_inverse_transform t.xfm in.mgz out.mgz` |
| `--upsample` (int) | mri_convert.cpp:694 | same | `mri_convert --upsample 2 b.mgz out.nii.gz` |
| `-iis` (float) | mri_convert.cpp:699 | same | `mri_convert -iis 1.5 in.mgz out.mgz` |
| `--in_i_size` (float) | mri_convert.cpp:699 | same | `mri_convert --in_i_size 2 in.mgz out.mgz` |
| `-ijs` (float) | mri_convert.cpp:705 | same | `mri_convert -ijs 1.5 in.mgz out.mgz` |
| `--in_j_size` (float) | mri_convert.cpp:705 | same | `mri_convert --in_j_size 2 in.mgz out.mgz` |
| `-iks` (float) | mri_convert.cpp:711 | same | `mri_convert -iks 1.5 in.mgz out.mgz` |
| `--in_k_size` (float) | mri_convert.cpp:711 | same | `mri_convert --in_k_size 2 in.mgz out.mgz` |
| `-ois` (float) | mri_convert.cpp:717 | same | `mri_convert -ois 1.5 in.mgz out.mgz` |
| `--out_i_size` (float) | mri_convert.cpp:717 | same | `mri_convert --out_i_size 1.5 in.mgz out.mgz` |
| `-ojs` (float) | mri_convert.cpp:723 | same | `mri_convert -ojs 1.5 in.mgz out.mgz` |
| `--out_j_size` (float) | mri_convert.cpp:723 | same | `mri_convert --out_j_size 1.5 in.mgz out.mgz` |
| `-oks` (float) | mri_convert.cpp:729 | same | `mri_convert -oks 1.5 in.mgz out.mgz` |
| `--out_k_size` (float) | mri_convert.cpp:729 | same | `mri_convert --out_k_size 1.5 in.mgz out.mgz` |
| `-iid` (float, float, float) | mri_convert.cpp:735 | same | `mri_convert -iid 1.5 1.5 1.5 in.mgz out.mgz` |
| `--in_i_direction` (float, float, float) | mri_convert.cpp:735 | same | `mri_convert --in_i_direction 1.5 1.5 1.5 in.mgz out.mgz` |
| `-ijd` (float, float, float) | mri_convert.cpp:769 | same | `mri_convert -ijd 1.5 1.5 1.5 in.mgz out.mgz` |
| `--in_j_direction` (float, float, float) | mri_convert.cpp:769 | same | `mri_convert --in_j_direction 1.5 1.5 1.5 in.mgz out.mgz` |
| `-ikd` (float, float, float) | mri_convert.cpp:803 | same | `mri_convert -ikd 1.5 1.5 1.5 in.mgz out.mgz` |
| `--in_k_direction` (float, float, float) | mri_convert.cpp:803 | same | `mri_convert --in_k_direction 1.5 1.5 1.5 in.mgz out.mgz` |
| `--ctab` (word) | mri_convert.cpp:837 | same | `mri_convert --ctab lut.txt in.mgz out.mgz` |
| `--no-ctab` | mri_convert.cpp:841 | same | `mri_convert --no-ctab in.mgz out.mgz` |
| `--remove-ctab` | mri_convert.cpp:842 | same | `mri_convert --remove-ctab in.mgz out.mgz` |
| `-io` (word) | mri_convert.cpp:843 | same | `mri_convert -io RAS b.mgz out.nii.gz` |
| `--in_orientation` (word) | mri_convert.cpp:843 | same | `mri_convert --in_orientation LIA in.mgz out.mgz` |
| `-oo` (word) | mri_convert.cpp:858 | same | `mri_convert -oo RAS in.mgz out.mgz` |
| `--out_orientation` (word) | mri_convert.cpp:858 | same | `mri_convert --out_orientation RAS in.mgz out.mgz` |
| `-oid` (float, float, float) | mri_convert.cpp:873 | same | `mri_convert -oid 1.5 1.5 1.5 in.mgz out.mgz` |
| `--out_i_direction` (float, float, float) | mri_convert.cpp:873 | same | `mri_convert --out_i_direction 1.5 1.5 1.5 in.mgz out.mgz` |
| `-ojd` (float, float, float) | mri_convert.cpp:906 | same | `mri_convert -ojd 1.5 1.5 1.5 in.mgz out.mgz` |
| `--out_j_direction` (float, float, float) | mri_convert.cpp:906 | same | `mri_convert --out_j_direction 1.5 1.5 1.5 in.mgz out.mgz` |
| `-okd` (float, float, float) | mri_convert.cpp:940 | same | `mri_convert -okd 1.5 1.5 1.5 in.mgz out.mgz` |
| `--out_k_direction` (float, float, float) | mri_convert.cpp:940 | same | `mri_convert --out_k_direction 1.5 1.5 1.5 in.mgz out.mgz` |
| `-ic` (float, float, float) | mri_convert.cpp:974 | same | `mri_convert -ic 1.5 1.5 1.5 in.mgz out.mgz` |
| `--in_center` (float, float, float) | mri_convert.cpp:974 | same | `mri_convert --in_center 1.5 1.5 1.5 in.mgz out.mgz` |
| `-dic` (float, float, float) | mri_convert.cpp:980 | same | `mri_convert -dic 1.5 1.5 1.5 in.mgz out.mgz` |
| `--delta_in_center` (float, float, float) | mri_convert.cpp:980 | same | `mri_convert --delta_in_center 1.5 1.5 1.5 in.mgz out.mgz` |
| `-oc` (float, float, float) | mri_convert.cpp:986 | same | `mri_convert -oc 1.5 1.5 1.5 in.mgz out.mgz` |
| `--out_center` (float, float, float) | mri_convert.cpp:986 | same | `mri_convert --out_center 1.5 1.5 1.5 in.mgz out.mgz` |
| `-oni` (int) | mri_convert.cpp:992 | same | `mri_convert -oni 9 in.mgz out.mgz` |
| `-oic` (int) | mri_convert.cpp:992 | same | `mri_convert -oic 9 in.mgz out.mgz` |
| `--out_i_count` (int) | mri_convert.cpp:992 | same | `mri_convert --out_i_count 9 in.mgz out.mgz` |
| `-onj` (int) | mri_convert.cpp:999 | same | `mri_convert -onj 0 a.mgz out.mgz` |
| `-ojc` (int) | mri_convert.cpp:999 | same | `mri_convert -ojc 9 in.mgz out.mgz` |
| `--out_j_count` (int) | mri_convert.cpp:999 | same | `mri_convert --out_j_count 9 in.mgz out.mgz` |
| `-onk` (int) | mri_convert.cpp:1006 | same | `mri_convert -onk 9 in.mgz out.mgz` |
| `-okc` (int) | mri_convert.cpp:1006 | same | `mri_convert -okc 9 in.mgz out.mgz` |
| `--out_k_count` (int) | mri_convert.cpp:1006 | same | `mri_convert --out_k_count 9 in.mgz out.mgz` |
| `-vs` (float, float, float) | mri_convert.cpp:1013 | same | `mri_convert -vs 1.5 1.5 1.5 in.mgz out.mgz` |
| `--voxsize` (float, float, float) | mri_convert.cpp:1013 | same | `mri_convert --voxsize 1.5 1.5 1.5 in.mgz out.mgz` |
| `-voxsize` (float, float, float) | mri_convert.cpp:1013 | same | `mri_convert -voxsize 1.5 1.5 1.5 in.mgz out.mgz` |
| `-ds` (float, float, float) | mri_convert.cpp:1020 | same | `mri_convert -ds 1.5 1.5 1.5 in.mgz out.mgz` |
| `--downsample` (float, float, float) | mri_convert.cpp:1020 | same | `mri_convert --downsample 1.5 1.5 1.5 in.mgz out.mgz` |
| `-downsample` (float, float, float) | mri_convert.cpp:1020 | same | `mri_convert -downsample 1.5 1.5 1.5 in.mgz out.mgz` |
| `-dsold` (float, float, float) | mri_convert.cpp:1027 | same | `mri_convert -dsold 1.5 1.5 1.5 in.mgz out.mgz` |
| `--downsampleold` (float, float, float) | mri_convert.cpp:1027 | same | `mri_convert --downsampleold 1.5 1.5 1.5 in.mgz out.mgz` |
| `-downsampleold` (float, float, float) | mri_convert.cpp:1027 | same | `mri_convert -downsampleold 1.5 1.5 1.5 in.mgz out.mgz` |
| `-ds2` | mri_convert.cpp:1034 | same | `mri_convert -ds2 in.mgz out.mgz` |
| `--downsample2` | mri_convert.cpp:1034 | same | `mri_convert --downsample2 in.mgz out.mgz` |
| `-ini` (int) | mri_convert.cpp:1039 | same | `mri_convert -ini 1 in.mgz out.mgz` |
| `-iic` (int) | mri_convert.cpp:1039 | same | `mri_convert -iic 1 in.mgz out.mgz` |
| `--in_i_count` (int) | mri_convert.cpp:1039 | same | `mri_convert --in_i_count 1 in.mgz out.mgz` |
| `-inj` (int) | mri_convert.cpp:1046 | same | `mri_convert -inj 1 in.mgz out.mgz` |
| `-ijc` (int) | mri_convert.cpp:1046 | same | `mri_convert -ijc 1 in.mgz out.mgz` |
| `--in_j_count` (int) | mri_convert.cpp:1046 | same | `mri_convert --in_j_count 1 in.mgz out.mgz` |
| `-ink` (int) | mri_convert.cpp:1053 | same | `mri_convert -ink 1 in.mgz out.mgz` |
| `-ikc` (int) | mri_convert.cpp:1053 | same | `mri_convert -ikc 1 in.mgz out.mgz` |
| `--in_k_count` (int) | mri_convert.cpp:1053 | same | `mri_convert --in_k_count 1 in.mgz out.mgz` |
| `--antialias` | mri_convert.cpp:1060 | same | `mri_convert --antialias -vs 3 3 3 big.mgz out.mgz` |
| `--nthreads` (int) | mri_convert.cpp:1064 | same | `mri_convert --nthreads 1 two.mgz out.mgz` |
| `--threads` (int) | mri_convert.cpp:1064 | same | `mri_convert --threads 2 in.mgz out.mgz` |
| `--fwhm` (float) | mri_convert.cpp:1072 | same | `mri_convert --fwhm 3 two.mgz out.mgz` |
| `--reduce` (int) | mri_convert.cpp:1078 | same | `mri_convert --reduce 1 in.mgz out.mgz` |
| `-tr` (float) | mri_convert.cpp:1083 | same | `mri_convert -tr 1.5 in.mgz out.mgz` |
| `-te` (float) | mri_convert.cpp:1093 | same | `mri_convert -te 1.5 in.mgz out.mgz` |
| `-flip_angle` (float) | mri_convert.cpp:1098 | same | `mri_convert -flip_angle 1.5 in.mgz out.mgz` |
| `-odt` (word) | mri_convert.cpp:1104 | same | `mri_convert in.mgz out.mgz -odt uchar` |
| `--out_data_type` (word) | mri_convert.cpp:1104 | same | `mri_convert --out_data_type short in.mgz out.mgz` |
| `--bfile-little-endian` | mri_convert.cpp:1136 | same | `mri_convert --bfile-little-endian in.mgz out.mgz` |
| `--rescale` (float) | mri_convert.cpp:1138 | same | `mri_convert --rescale 2 in.mgz out.mgz` |
| `-sc` (float) | mri_convert.cpp:1143 | same | `mri_convert -sc 2 in.mgz out.mgz` |
| `--scale` (float) | mri_convert.cpp:1143 | same | `mri_convert --scale 2 in.mgz out.mgz` |
| `-osc` (float) | mri_convert.cpp:1149 | same | `mri_convert -osc 2 in.mgz out.mgz` |
| `--out-scale` (float) | mri_convert.cpp:1149 | same | `mri_convert --out-scale 2 in.mgz out.mgz` |
| `--rescale-voxel` (int) | mri_convert.cpp:1155 | same | `mri_convert --rescale-voxel 2 2 2 in.mgz out.mgz` |
| `-rt` (word) | mri_convert.cpp:1162 | same | `mri_convert -rt nearest in.mgz out.mgz` |
| `--resample_type` (word) | mri_convert.cpp:1162 | same | `mri_convert --resample_type nearest in.mgz out.mgz` |
| `-it` (word) | mri_convert.cpp:1198 | same | `mri_convert -it nii out.nii back.mgz` |
| `--in_type` (word) | mri_convert.cpp:1198 | same | `mri_convert --in_type mgz in.mgz out.mgz` |
| `-dicomread3` | mri_convert.cpp:1205 | same | `mri_convert -dicomread3 in.mgz out.mgz` |
| `-dcm2niix` | mri_convert.cpp:1205 | same | `mri_convert -dcm2niix in.mgz out.mgz` |
| `--dcm2niix` | mri_convert.cpp:1205 | same | `mri_convert --dcm2niix in.mgz out.mgz` |
| `-no-dcm2niix` | mri_convert.cpp:1209 | same | `mri_convert -no-dcm2niix in.mgz out.mgz` |
| `--no-dcm2niix` | mri_convert.cpp:1209 | same | `mri_convert --no-dcm2niix in.mgz out.mgz` |
| `-createBIDS` | mri_convert.cpp:1213 | not shown | it starts dcm2niix on DICOM files (dcm2niix's port is under way) (exit 1: ERROR: use --dcm2niix-outdir <> to specify output directory for BIDS (`mri_convert -createBIDS --slice-reverse in.mgz out.mgz`)) |
| `--createBIDS` | mri_convert.cpp:1213 | not shown | it starts dcm2niix on DICOM files (dcm2niix's port is under way) (exit 1: ERROR: use --dcm2niix-outdir <> to specify output directory for BIDS (`mri_convert --createBIDS --slice-reverse in.mgz out.mgz`)) |
| `-dcm2niix-createBIDS` | mri_convert.cpp:1213 | not shown | it starts dcm2niix on DICOM files (dcm2niix's port is under way) (exit 1: ERROR: use --dcm2niix-outdir <> to specify output directory for BIDS (`mri_convert -dcm2niix-createBIDS --slice-reverse in.mgz out.mgz`)) |
| `--dcm2niix-createBIDS` | mri_convert.cpp:1213 | not shown | it starts dcm2niix on DICOM files (dcm2niix's port is under way) (exit 1: ERROR: use --dcm2niix-outdir <> to specify output directory for BIDS (`mri_convert --dcm2niix-createBIDS --slice-reverse in.mgz out.mgz`)) |
| `-dcm2niix-outdir` (word) | mri_convert.cpp:1218 | same | `mri_convert -dcm2niix-outdir 2 in.mgz out.mgz` |
| `--dcm2niix-outdir` (word) | mri_convert.cpp:1218 | same | `mri_convert --dcm2niix-outdir 2 in.mgz out.mgz` |
| `-dcm2niix-no-ForceStackSameSeries` | mri_convert.cpp:1222 | same | `mri_convert -dcm2niix-no-ForceStackSameSeries in.mgz out.mgz` |
| `--dcm2niix-no-ForceStackSameSeries` | mri_convert.cpp:1222 | same | `mri_convert --dcm2niix-no-ForceStackSameSeries in.mgz out.mgz` |
| `-dcm2niix-info-dump` (word) | mri_convert.cpp:1226 | same | `mri_convert -dcm2niix-info-dump 2 in.mgz out.mgz` |
| `--dcm2niix-info-dump` (word) | mri_convert.cpp:1226 | same | `mri_convert --dcm2niix-info-dump 2 in.mgz out.mgz` |
| `-dcm2niix-dicom-flist` (word) | mri_convert.cpp:1230 | same | `mri_convert -dcm2niix-dicom-flist 2 in.mgz out.mgz` |
| `--dcm2niix-dicom-flist` (word) | mri_convert.cpp:1230 | same | `mri_convert --dcm2niix-dicom-flist 2 in.mgz out.mgz` |
| `-dcm2niix-singlefile` | mri_convert.cpp:1234 | same | `mri_convert -dcm2niix-singlefile in.mgz out.mgz` |
| `--dcm2niix-singlefile` | mri_convert.cpp:1234 | same | `mri_convert --dcm2niix-singlefile in.mgz out.mgz` |
| `-dcm2niix-opts` | mri_convert.cpp:1238 | same | `mri_convert -dcm2niix-opts 2 in.mgz out.mgz` |
| `--dcm2niix-opts` | mri_convert.cpp:1238 | same | `mri_convert --dcm2niix-opts 2 in.mgz out.mgz` |
| `-siemens-ascii-dump` | mri_convert.cpp:1245 | same | `mri_convert -siemens-ascii-dump in.mgz out.mgz` |
| `-siemens-ascii-alt-dump` | mri_convert.cpp:1249 | same | `mri_convert -siemens-ascii-alt-dump in.mgz out.mgz` |
| `-dicomread2` | mri_convert.cpp:1253 | same | `mri_convert -dicomread2 in.mgz out.mgz` |
| `-dicomread0` | mri_convert.cpp:1257 | same | `mri_convert -dicomread0 in.mgz out.mgz` |
| `-siemensBVecsCross` | mri_convert.cpp:1261 | same | `mri_convert -siemensBVecsCross in.mgz out.mgz` |
| `-no-siemensBVecsCross` | mri_convert.cpp:1265 | same | `mri_convert -no-siemensBVecsCross in.mgz out.mgz` |
| `-ot` (word) | mri_convert.cpp:1269 | same | `mri_convert -ot nii in.mgz out.mgz` |
| `--out_type` (word) | mri_convert.cpp:1269 | same | `mri_convert --out_type nii in.mgz out.mgz` |
| `-tt` (word) | mri_convert.cpp:1277 | same | `mri_convert -tt mgz in.mgz out.mgz` |
| `--template_type` (word) | mri_convert.cpp:1277 | same | `mri_convert --template_type mgz in.mgz out.mgz` |
| `-sn` (word) | mri_convert.cpp:1284 | same | `mri_convert -sn x.txt in.mgz out.mgz` |
| `--subject_name` (word) | mri_convert.cpp:1284 | same | `mri_convert --subject_name x.txt two.mgz out.mgz` |
| `-gis` (word) | mri_convert.cpp:1289 | same | `mri_convert -gis x.txt in.mgz out.mgz` |
| `--gdf_image_stem` (word) | mri_convert.cpp:1289 | same | `mri_convert --gdf_image_stem x.txt in.mgz out.mgz` |
| `-rl` (word) | mri_convert.cpp:1301 | same | `mri_convert -rl like.mgz in.mgz out.mgz` |
| `--reslice_like` (word) | mri_convert.cpp:1301 | same | `mri_convert --reslice_like like.mgz in.mgz out.mgz` |
| `-f` | mri_convert.cpp:1307 | same | `mri_convert -f 0 two.mgz out.mgz` |
| `--frame` | mri_convert.cpp:1307 | same | `mri_convert --frame 0 two.mgz out.mgz` |
| `--erode-seg` (int) | mri_convert.cpp:1321 | same | `mri_convert --erode-seg 1 in.mgz out.mgz` |
| `--dil-seg` (int) | mri_convert.cpp:1326 | same | `mri_convert --dil-seg 1 in.mgz out.mgz` |
| `--dil-seg-mask` (word) | mri_convert.cpp:1331 | same | `mri_convert --dil-seg-mask mask.mgz in.mgz out.mgz` |
| `--cutends` (int) | mri_convert.cpp:1335 | same | `mri_convert --cutends 2 in.mgz out.mgz` |
| `--slice-bias` (float) | mri_convert.cpp:1340 | same | `mri_convert --slice-bias 0.1 in.mgz out.mgz` |
| `--mid-frame` | mri_convert.cpp:1345 | same | `mri_convert --mid-frame two.mgz out.mgz` |
| `--fsubsample` (int, int, int) | mri_convert.cpp:1350 | same | `mri_convert --fsubsample 0 1 1 two.mgz out.mgz` |
| `-il` (word) | mri_convert.cpp:1363 | same | `mri_convert -il like8.mgz a.mgz out.mgz` |
| `--in_like` (word) | mri_convert.cpp:1363 | same | `mri_convert --in_like mask.mgz in.mgz out.mgz` |
| `--first-dicom` (word) | mri_convert.cpp:1368 | same | `mri_convert --no-dcm2niix --first-dicom first.txt mosaic/a01 o.mgh` |
| `-roi` | mri_convert.cpp:1377 | dead | an ROI is read from GE Genesis files only (mri_convert.cpp:1911), which FreeSurfer cannot read (FS-680); both end alike: `mri_convert -roi in.mgz out.nii.gz` |
| `--roi` | mri_convert.cpp:1377 | dead | an ROI is read from GE Genesis files only (mri_convert.cpp:1911), which FreeSurfer cannot read (FS-680); both end alike: `mri_convert --roi in.mgz out.nii.gz` |
| `-fp` | mri_convert.cpp:1381 | same | `mri_convert -fp in.mgz out.mgz` |
| `--fill_parcellation` | mri_convert.cpp:1381 | same | `mri_convert --fill_parcellation in.mgz out.mgz` |
| `-zo` | mri_convert.cpp:1386 | same | `mri_convert -zo in.mgz out.mgz` |
| `--zero_outlines` | mri_convert.cpp:1386 | same | `mri_convert --zero_outlines in.mgz out.mgz` |
| `-sp` (int) | mri_convert.cpp:1391 | same | `mri_convert -fp -sp 15 a.mgz out.mgz` |
| `--smooth_parcellation` (int) | mri_convert.cpp:1391 | same | `mri_convert -fp --smooth_parcellation 15 a.mgz out.mgz` |
| `-cf` (word) | mri_convert.cpp:1404 | same | `mri_convert -cf x.txt in.mgz out.mgz` |
| `--color_file` (word) | mri_convert.cpp:1404 | same | `mri_convert --color_file lut.txt in.mgz out.mgz` |
| `-nt` | mri_convert.cpp:1410 | same | `mri_convert -nt in.mgz out.mgz` |
| `--no_translate` | mri_convert.cpp:1410 | same | `mri_convert --no_translate in.mgz out.mgz` |
| `-ns` (int) | mri_convert.cpp:1415 | same | `mri_convert -ns 1 in.mgz out.mgz` |
| `--no_scale` (int) | mri_convert.cpp:1415 | same | `mri_convert --no_scale 1 in.mgz out.mgz` |
| `-nth` (int) | mri_convert.cpp:1421 | same | `mri_convert -nth 0 two.mgz out.mgz` |
| `--nth_frame` (int) | mri_convert.cpp:1421 | same | `mri_convert --nth_frame 1 two.mgz out.mgz` |
| `-cg` | mri_convert.cpp:1426 | same | `mri_convert -cg in.mgz out.mgz` |
| `--crop_gdf` | mri_convert.cpp:1426 | same | `mri_convert --crop_gdf in.mgz out.mgz` |
| `-u` | mri_convert.cpp:1431 | same | `mri_convert -u` |
| `--usage` | mri_convert.cpp:1431 | same | `mri_convert --usage` |
| `--help` | mri_convert.cpp:1431 | same | `mri_convert --help` |
| `-h` | mri_convert.cpp:1431 | same | `mri_convert -h` |
| `--status` | mri_convert.cpp:1440 | same | `mri_convert --status 2 in.mgz out.mgz` |
| `--statusfile` | mri_convert.cpp:1440 | same | `mri_convert --statusfile 2 in.mgz out.mgz` |
| `--sdcmlist` | mri_convert.cpp:1464 | same | `mri_convert --sdcmlist x.txt in.mgz out.mgz` |
| `--nslices-override` (int) | mri_convert.cpp:1490 | same | `mri_convert --nslices-override 1 in.mgz out.nii.gz` |
| `--ncols-override` (int) | mri_convert.cpp:1498 | same | `mri_convert --ncols-override 1 in.mgz out.nii.gz` |
| `--nrows-override` (int) | mri_convert.cpp:1506 | same | `mri_convert --nrows-override 1 in.mgz out.nii.gz` |
| `--mosaic-fix-noascii` | mri_convert.cpp:1513 | same | `mri_convert --mosaic-fix-noascii in.mgz out.mgz` |
| `--nspmzeropad` | mri_convert.cpp:1517 | same | `mri_convert --nspmzeropad 3 in.mgz out.nii.gz` |
| `--out_nspmzeropad` | mri_convert.cpp:1517 | same | `mri_convert --out_nspmzeropad 3 in.mgz out.nii.gz` |
| `--in_nspmzeropad` | mri_convert.cpp:1531 | same | `mri_convert a.mgz out.mgz --in_nspmzeropad x` |
| `--no-strip-pound` | mri_convert.cpp:1543 | same | `mri_convert --no-strip-pound in.mgz out.nii.gz` |
| `-zgez` | mri_convert.cpp:1546 | same | `mri_convert -zgez in.mgz out.mgz` |
| `--zero_ge_z_offset` | mri_convert.cpp:1546 | same | `mri_convert --zero_ge_z_offset in.mgz out.mgz` |
| `-nozgez` | mri_convert.cpp:1552 | same | `mri_convert -nozgez in.mgz out.mgz` |
| `--no_zero_ge_z_offset` | mri_convert.cpp:1552 | same | `mri_convert --no_zero_ge_z_offset in.mgz out.mgz` |
| `--nskip` (int) | mri_convert.cpp:1557 | same | `mri_convert --nskip 1 two.mgz out.mgz` |
| `--ndrop` (int) | mri_convert.cpp:1567 | same | `mri_convert --ndrop 1 two.mgz out.mgz` |
| `--diag` (int) | mri_convert.cpp:1577 | diagnostic |  |
| `--diag-debug` | mri_convert.cpp:1579 | diagnostic |  |
| `--mra` | mri_convert.cpp:1581 | same | `mri_convert --mra in.mgz out.mgz` |
| `--auto-slice-res` | mri_convert.cpp:1588 | same | `mri_convert --auto-slice-res in.mgz out.mgz` |

## Values (13 of 13)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--left-right-mirror lh` | mri_convert.cpp:417 | same | `mri_convert --left-right-mirror lh in.mgz out.mgz` |
| `--left-right-mirror rh` | mri_convert.cpp:418 | same | `mri_convert --left-right-mirror rh in.mgz out.nii.gz` |
| `-odt uchar` | mri_convert.cpp:1108 | same | `mri_convert in.mgz out.mgz -odt uchar` |
| `-odt short` | mri_convert.cpp:1112 | same | `mri_convert --out_data_type short in.mgz out.mgz` |
| `-odt int` | mri_convert.cpp:1116 | same | `mri_convert -odt int b.mgz out.nii.gz` |
| `-odt float` | mri_convert.cpp:1120 | same | `mri_convert -odt float b.mgz out.nii.gz` |
| `-odt rgb` | mri_convert.cpp:1124 | same | `mri_convert -odt rgb in.mgz out.mgz -odt uchar` |
| `-rt interpolate` | mri_convert.cpp:1166 | same | `mri_convert -rt interpolate a.mgz out.mgz` |
| `-rt nearest` | mri_convert.cpp:1170 | same | `mri_convert --resample_type nearest in.mgz out.mgz` |
| `-rt vote` | mri_convert.cpp:1174 | same | `mri_convert -rt vote a.mgz out.mgz` |
| `-rt weighted` | mri_convert.cpp:1178 | same | `mri_convert -rt weighted b.mgz out.nii.gz` |
| `-rt cubic` | mri_convert.cpp:1186 | same | `mri_convert -rt cubic a.mgz out.mgz` |
| `-it spm` | mri_convert.cpp:1752 | same | `mri_convert -it spm out.spm back.mgz` |

## Formats written (55 of 57)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-ot gz` | mri_identify.cpp:157 | dead | FreeSurfer has none (code inconsistency (file type recognized but not caught); both end alike: `mri_convert -ot gz in.mgz out.gz` |
| `-ot ae` | mri_identify.cpp:158 | dead | FreeSurfer has none (code inconsistency (file type recognized but not caught); both end alike: `mri_convert -ot ae in.mgz out.ae` |
| `-ot sae` | mri_identify.cpp:158 | dead | FreeSurfer has none (code inconsistency (file type recognized but not caught); both end alike: `mri_convert -ot sae in.mgz out.sae` |
| `-ot csae` | mri_identify.cpp:158 | dead | FreeSurfer has none (code inconsistency (file type recognized but not caught); both end alike: `mri_convert -ot csae in.mgz out.csae` |
| `-ot m3z` | mri_identify.cpp:159 | same | `mri_convert -ot m3z three.mgz out.m3z` |
| `-ot m3d` | mri_identify.cpp:159 | same | `mri_convert -ot m3d three.mgz out.m3d` |
| `-ot cor` | mri_identify.cpp:160 | same | `mri_convert wm.nii wm -ot cor` [FreeSurfer's result now; its stored one was another] |
| `-ot minc` | mri_identify.cpp:161 | same | `mri_convert -ot minc in.mgz out.minc` |
| `-ot mnc` | mri_identify.cpp:161 | same | `mri_convert -ot mnc in.mgz out.mnc` |
| `-ot spm` | mri_identify.cpp:162 | same | `mri_convert -ot spm in.mgz out.spm` |
| `-ot analyze` | mri_identify.cpp:162 | same | `mri_convert -ot analyze in.mgz out.analyze` |
| `-ot analyze3d` | mri_identify.cpp:162 | same | `mri_convert -ot analyze3d in.mgz out.analyze3d` |
| `-ot analyze4d` | mri_identify.cpp:163 | same | `mri_convert -ot analyze4d two.mgz out.img` |
| `-ot img` | mri_identify.cpp:163 | same | `mri_convert -ot img in.mgz out.img` |
| `-ot mgh` | mri_identify.cpp:165 | same | `mri_convert -ot mgh in.mgz out.mgh` |
| `-ot mgz` | mri_identify.cpp:165 | same | `mri_convert -ot mgz in.mgz out.mgz` |
| `-ot gca` | mri_identify.cpp:166 | dead | FreeSurfer has none (code inconsistency (file type recognized but not caught); both end alike: `mri_convert -ot gca in.mgz out.gca` |
| `-ot signa` | mri_identify.cpp:167 | dead | FreeSurfer has none (writing of SIGNA file type not supported); both end alike: `mri_convert -ot signa in.mgz out.signa` |
| `-ot ge` | mri_identify.cpp:168 | dead | FreeSurfer has none (writing of GENESIS file type not supported); both end alike: `mri_convert -ot ge in.mgz out.ge` |
| `-ot genesis` | mri_identify.cpp:168 | dead | FreeSurfer has none (writing of GENESIS file type not supported); both end alike: `mri_convert -ot genesis in.mgz out.genesis` |
| `-ot gelx` | mri_identify.cpp:169 | not shown | FreeSurfer refuses it, and larmorx does with another message (exit 1: error: MRIwriteType(): writing of GE LX file type not supported (`mri_convert -ot gelx in.mgz out.gelx`)) |
| `-ot lx` | mri_identify.cpp:169 | not shown | FreeSurfer refuses it, and larmorx does with another message (exit 1: error: MRIwriteType(): writing of GE LX file type not supported (`mri_convert -ot lx in.mgz out.lx`)) |
| `-ot bshort` | mri_identify.cpp:170 | same | `mri_convert -ot bshort in.mgz out.bshort` |
| `-ot bfloat` | mri_identify.cpp:171 | same | `mri_convert -ot bfloat in.mgz out.bfloat` |
| `-ot bhdr` | mri_identify.cpp:172 | same | `mri_convert -ot bhdr in.mgz out.bhdr` |
| `-ot siemens` | mri_identify.cpp:173 | dead | FreeSurfer has none (writing of SIEMENS file type not supported); both end alike: `mri_convert -ot siemens in.mgz out.siemens` |
| `-ot ima` | mri_identify.cpp:173 | dead | FreeSurfer has none (writing of SIEMENS file type not supported); both end alike: `mri_convert -ot ima in.mgz out.ima` |
| `-ot dicom` | mri_identify.cpp:174 | dead | FreeSurfer has none (writing of DICOM file type not supported); both end alike: `mri_convert -ot dicom in.mgz out.dicom` |
| `-ot siemens_dicom` | mri_identify.cpp:175 | dead | FreeSurfer has none (writing of SIEMENS DICOM file type not supported); both end alike: `mri_convert -ot siemens_dicom in.mgz out.siemens_dicom` |
| `-ot brik` | mri_identify.cpp:176 | dead | FreeSurfer has none (AFNI BRIK write unsupported); both end alike: `mri_convert -ot brik in.mgz out.brik` |
| `-ot afni` | mri_identify.cpp:176 | dead | FreeSurfer has none (AFNI BRIK write unsupported); both end alike: `mri_convert -ot afni in.mgz out.afni` |
| `-ot sdt` | mri_identify.cpp:177 | dead | FreeSurfer has none (writing of SDT file type not supported); both end alike: `mri_convert -ot sdt in.mgz out.sdt` |
| `-ot varian` | mri_identify.cpp:177 | dead | FreeSurfer has none (writing of SDT file type not supported); both end alike: `mri_convert -ot varian in.mgz out.varian` |
| `-ot otl` | mri_identify.cpp:178 | dead | FreeSurfer has none (writing of OTL file type not supported); both end alike: `mri_convert -ot otl in.mgz out.otl` |
| `-ot outline` | mri_identify.cpp:178 | dead | FreeSurfer has none (writing of OTL file type not supported); both end alike: `mri_convert -ot outline in.mgz out.outline` |
| `-ot gdf` | mri_identify.cpp:179 | same | `mri_convert -ot gdf -gis stem in.mgz out.gdf` |
| `-ot bruker` | mri_identify.cpp:180 | dead | FreeSurfer has none (writing of BRUKER file type not supported); both end alike: `mri_convert -ot bruker in.mgz out.bruker` |
| `-ot ximg` | mri_identify.cpp:181 | dead | FreeSurfer has none (writing of XIMG file type not supported); both end alike: `mri_convert -ot ximg in.mgz out.ximg` |
| `-ot nifti1` | mri_identify.cpp:182 | same | `mri_convert -ot nifti1 in.mgz out.nifti1` |
| `-ot nii` | mri_identify.cpp:183 | same | `mri_convert -ot nii in.mgz out.mgz` |
| `-ot nrrd` | mri_identify.cpp:184 | dead | FreeSurfer has none (Nrrd output not supported!); both end alike: `mri_convert -ot nrrd in.mgz out.nrrd` |
| `-ot mat` | mri_identify.cpp:186 | same | `mri_convert -ot mat slice.mgz out.mat` |
| `-ot svs` | mri_identify.cpp:186 | same | `mri_convert -ot svs slice.mgz out.svs` |
| `-ot tif` | mri_identify.cpp:186 | same | `mri_convert -ot tif slice.mgz out.tif` |
| `-ot tiff` | mri_identify.cpp:186 | same | `mri_convert -ot tiff slice.mgz out.tiff` |
| `-ot jpg` | mri_identify.cpp:186 | same | `mri_convert -ot jpg slice.mgz out.jpg` |
| `-ot jpeg` | mri_identify.cpp:186 | same | `mri_convert -ot jpeg slice.mgz out.jpeg` |
| `-ot pgm` | mri_identify.cpp:187 | same | `mri_convert -ot pgm slice.mgz out.pgm` |
| `-ot ppm` | mri_identify.cpp:187 | same | `mri_convert -ot ppm slice.mgz out.ppm` |
| `-ot pbm` | mri_identify.cpp:187 | same | `mri_convert -ot pbm slice.mgz out.pbm` |
| `-ot rgb` | mri_identify.cpp:187 | same | `mri_convert -ot rgb slice.mgz out.rgb` [but for the image's header, which holds an address and a file number of the program: FS-722] |
| `-ot curv` | mri_identify.cpp:189 | dead | FreeSurfer has none (code inconsistency (file type recognized but not caught); both end alike: `mri_convert -ot curv in.mgz out.curv` |
| `-ot gii` | mri_identify.cpp:190 | same | `mri_convert -ot gii in.mgz out.gii` |
| `-ot vtk` | mri_identify.cpp:191 | dead | FreeSurfer has none (code inconsistency (file type recognized but not caught); both end alike: `mri_convert -ot vtk in.mgz out.vtk` |
| `-ot label` | mri_identify.cpp:192 | dead | FreeSurfer has none (code inconsistency (file type recognized but not caught); both end alike: `mri_convert -ot label in.mgz out.label` |
| `-ot annot` | mri_identify.cpp:193 | dead | FreeSurfer has none (code inconsistency (file type recognized but not caught); both end alike: `mri_convert -ot annot in.mgz out.annot` |
| `-ot npy` | mri_identify.cpp:194 | dead | FreeSurfer has none (code inconsistency (file type recognized but not caught); both end alike: `mri_convert -ot npy in.mgz out.npy` |

## Formats read (54 of 57)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-it gz` | mri_identify.cpp:157 | dead | FreeSurfer has none (code inconsistency (file type recognized but not caught); both end alike: `mri_convert -it gz in.mgz back.mgz` |
| `-it ae` | mri_identify.cpp:158 | differs | standard error, line 1: ['mri_convert supposed to be reproducible but seed not set'], larmorx [' supposed to be reproducible but seed not set'] (`mri_convert -it ae w/a.ae back.mgz`) |
| `-it sae` | mri_identify.cpp:158 | differs | standard error, line 1: ['mri_convert supposed to be reproducible but seed not set'], larmorx [' supposed to be reproducible but seed not set'] (`mri_convert -it sae w/a.sae back.mgz`) |
| `-it csae` | mri_identify.cpp:158 | differs | standard error, line 1: ['mri_convert supposed to be reproducible but seed not set'], larmorx [' supposed to be reproducible but seed not set'] (`mri_convert -it csae w/a.sae back.mgz`) |
| `-it m3z` | mri_identify.cpp:159 | same | `mri_convert -it m3z w/a.m3z back.mgz` |
| `-it m3d` | mri_identify.cpp:159 | same | `mri_convert -it m3d w/a.m3z back.mgz` |
| `-it cor` | mri_identify.cpp:160 | same | `mri_convert -it cor out.cor back.mgz` |
| `-it minc` | mri_identify.cpp:161 | same | `mri_convert -it minc out.minc back.mgz` |
| `-it mnc` | mri_identify.cpp:161 | same | `mri_convert -it mnc out.mnc back.mgz` |
| `-it spm` | mri_identify.cpp:162 | same | `mri_convert -it spm out.spm back.mgz` |
| `-it analyze` | mri_identify.cpp:162 | same | `mri_convert -it analyze a3.img back.mgz` |
| `-it analyze3d` | mri_identify.cpp:162 | same | `mri_convert -it analyze3d a3d.img back.mgz` |
| `-it analyze4d` | mri_identify.cpp:163 | same | `mri_convert -it analyze4d a4.img back.mgz` |
| `-it img` | mri_identify.cpp:163 | same | `mri_convert -it img out.img back.mgz` |
| `-it mgh` | mri_identify.cpp:165 | same | `mri_convert -it mgh out.mgh back.mgz` |
| `-it mgz` | mri_identify.cpp:165 | same | `mri_convert -it mgz in.mgz out.mgz` |
| `-it gca` | mri_identify.cpp:166 | same | `mri_convert -it gca w/a.gcz back.mgz` |
| `-it signa` | mri_identify.cpp:167 | same | `mri_convert -it signa w/I.002 back.mgz` |
| `-it ge` | mri_identify.cpp:168 | dead | FreeSurfer crashes on every GE Genesis and GE Signa LX series (FS-680, utils/mriio.cpp); by default larmorx reads them; both end alike: `mri_convert -it ge w/e1e2s3i4 back.mgz` |
| `-it genesis` | mri_identify.cpp:168 | dead | FreeSurfer crashes on every GE Genesis and GE Signa LX series (FS-680, utils/mriio.cpp); by default larmorx reads them; both end alike: `mri_convert -it genesis w/e1e2s3i4 back.mgz` |
| `-it gelx` | mri_identify.cpp:169 | dead | FreeSurfer crashes on every GE Genesis and GE Signa LX series (FS-680, utils/mriio.cpp); by default larmorx reads them; both end alike: `mri_convert -it gelx w/e1e2s3i4 back.mgz` |
| `-it lx` | mri_identify.cpp:169 | dead | FreeSurfer crashes on every GE Genesis and GE Signa LX series (FS-680, utils/mriio.cpp); by default larmorx reads them; both end alike: `mri_convert -it lx w/e1e2s3i4 back.mgz` |
| `-it bshort` | mri_identify.cpp:170 | same | `mri_convert -it bshort bs_000.bshort back.mgz` |
| `-it bfloat` | mri_identify.cpp:171 | same | `mri_convert -it bfloat bf_000.bfloat back.mgz` |
| `-it bhdr` | mri_identify.cpp:172 | same | `mri_convert -it bhdr out.bhdr back.mgz` |
| `-it siemens` | mri_identify.cpp:173 | same | `mri_convert -it siemens mosaic/a01 o.mgh` |
| `-it ima` | mri_identify.cpp:173 | same | `mri_convert -it ima w/19-9-1.ima back.mgz` |
| `-it dicom` | mri_identify.cpp:174 | same | `mri_convert -it dicom --no-dcm2niix ge/a00 o.mgh` |
| `-it siemens_dicom` | mri_identify.cpp:175 | same | `mri_convert --no-dcm2niix -it siemens_dicom mosaic/a01 o.mgh` |
| `-it brik` | mri_identify.cpp:176 | same | `mri_convert -it brik in+orig.BRIK back.mgz` |
| `-it afni` | mri_identify.cpp:176 | same | `mri_convert -it afni in+orig.BRIK back.mgz` |
| `-it sdt` | mri_identify.cpp:177 | same | `mri_convert -it sdt in.sdt back.mgz` |
| `-it varian` | mri_identify.cpp:177 | same | `mri_convert -it varian in.sdt back.mgz` |
| `-it otl` | mri_identify.cpp:178 | same | `mri_convert -it otl --in_like like.mgh -cf lut.txt in_1.otl out.mgz` |
| `-it outline` | mri_identify.cpp:178 | same | `mri_convert -it outline --in_like like.mgh -cf lut.txt in_1.otl out.mgz` |
| `-it gdf` | mri_identify.cpp:179 | same | `mri_convert -it gdf w/g.gdf back.mgz` |
| `-it bruker` | mri_identify.cpp:180 | same | `mri_convert -it bruker w/s back.mgz` |
| `-it ximg` | mri_identify.cpp:181 | same | `mri_convert -it ximg w/I.001 back.mgz` |
| `-it nifti1` | mri_identify.cpp:182 | same | `mri_convert -it nifti1 out.nifti1 back.mgz` |
| `-it nii` | mri_identify.cpp:183 | same | `mri_convert -it nii out.nii back.mgz` |
| `-it nrrd` | mri_identify.cpp:184 | same | `mri_convert -it nrrd in.nrrd back.mgz` |
| `-it mat` | mri_identify.cpp:186 | same | `mri_convert -it mat w/m.mat back.mgz` |
| `-it svs` | mri_identify.cpp:186 | same | `mri_convert -it svs w/h.x back.mgz` |
| `-it tif` | mri_identify.cpp:186 | same | `mri_convert -it tif in.tif back.mgz` |
| `-it tiff` | mri_identify.cpp:186 | same | `mri_convert -it tiff in.tiff back.mgz` |
| `-it jpg` | mri_identify.cpp:186 | same | `mri_convert -it jpg w/h.x back.mgz` |
| `-it jpeg` | mri_identify.cpp:186 | same | `mri_convert -it jpeg w/h.x back.mgz` |
| `-it pgm` | mri_identify.cpp:187 | dead | FreeSurfer has no reader of it (utils/imageio.cpp:1497); both end alike: `mri_convert -it pgm in.pgm back.mgz` |
| `-it ppm` | mri_identify.cpp:187 | dead | FreeSurfer has no reader of it (utils/imageio.cpp:1497); both end alike: `mri_convert -it ppm in.ppm back.mgz` |
| `-it pbm` | mri_identify.cpp:187 | dead | FreeSurfer has no reader of it (utils/imageio.cpp:1497); both end alike: `mri_convert -it pbm w/p.pbm back.mgz` |
| `-it rgb` | mri_identify.cpp:187 | same | `mri_convert -it rgb w/i.rgb back.mgz` |
| `-it curv` | mri_identify.cpp:189 | same | `mri_convert -it curv lh.curv back.mgz` |
| `-it gii` | mri_identify.cpp:190 | same | `mri_convert -it gii out.gii back.mgz` |
| `-it vtk` | mri_identify.cpp:191 | dead | FreeSurfer has none (code inconsistency (file type recognized but not caught); both end alike: `mri_convert -it vtk in.mgz back.mgz` |
| `-it label` | mri_identify.cpp:192 | dead | FreeSurfer has none (code inconsistency (file type recognized but not caught); both end alike: `mri_convert -it label in.mgz back.mgz` |
| `-it annot` | mri_identify.cpp:193 | same | `mri_convert -it annot w/rh.x.annot back.mgz` |
| `-it npy` | mri_identify.cpp:194 | same | `mri_convert -it npy in.npy back.mgz` |
