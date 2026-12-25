# mri_binarize, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| the call without the options below | mri_binarize.cpp | same | `mri_binarize --crop-around-ras crop.mgz t1_u8_32_sra.mgz nolta 0 0 0 10 12 14` | yes: `mri_binarize --crop-around-ras invol.crop.mgz nu.mgz nolta cras mincrop.mgz 0 144 144 144` | same |  |

## Options (80 of 80, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `-version` | mri_binarize.cpp:294 | same | `mri_binarize -version` | yes: `mri_binarize -version --crop-around-ras crop.mgz t1_u8_32_sra.mgz nolta 0 0 0 10 12 14` | same |  |
| `--all-info` | mri_binarize.cpp:294 | same | `mri_binarize --all-info` | yes: `mri_binarize --all-info --crop-around-ras crop.mgz t1_u8_32_sra.mgz nolta 0 0 0 10 12 14` | same |  |
| `-all-info` | mri_binarize.cpp:294 | same | `mri_binarize -all-info` | yes: `mri_binarize -all-info --crop-around-ras crop.mgz t1_u8_32_sra.mgz nolta 0 0 0 10 12 14` | same |  |
| `--help` | mri_binarize.cpp:763 | same | `mri_binarize --help` (prints and stops) | - | same |  |
| `--version` | mri_binarize.cpp:764 | same | `mri_binarize --version` | yes: `mri_binarize --version --crop-around-ras crop.mgz t1_u8_32_sra.mgz nolta 0 0 0 10 12 14` | same |  |
| `--debug` | mri_binarize.cpp:765 | diagnostic |  | - | - |  |
| `--noverbose` | mri_binarize.cpp:766 | same | `mri_binarize --i seg_32.mgz --match 2 41 --noverbose --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 41 --noverbose --o out.mgz` | same |  |
| `--checkopts` | mri_binarize.cpp:767 | same | `mri_binarize --i seg_32.mgz --min 1 --checkopts --nocheckopts --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --min 1 --checkopts --nocheckopts --o out.mgz` | same |  |
| `--nocheckopts` | mri_binarize.cpp:768 | same | `mri_binarize --i seg_32.mgz --min 1 --checkopts --nocheckopts --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --min 1 --checkopts --nocheckopts --o out.mgz` | same |  |
| `--abs` | mri_binarize.cpp:769 | same | `mri_binarize --i nxyz_32x3.mgz --abs --min 1 --o out.mgz` | yes: `mri_binarize --i nxyz_32x3.mgz --abs --min 1 --o out.mgz` | same |  |
| `--neg` | mri_binarize.cpp:770 | same | `mri_binarize --i nxyz_32x3.mgz --neg --min 1 --o out.mgz` | yes: `mri_binarize --i nxyz_32x3.mgz --neg --min 1 --o out.mgz` | same |  |
| `--bincol` | mri_binarize.cpp:771 | same | `mri_binarize --i seg_32.mgz --match 2 41 --bincol --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 41 --bincol --o out.mgz` | same |  |
| `--uchar` | mri_binarize.cpp:772 | same | `mri_binarize --i seg_u8_32.mgz --match 2 41 --uchar --o out.mgz` | yes: `mri_binarize --i seg_u8_32.mgz --match 2 41 --uchar --o out.mgz` | same |  |
| `--no-count` | mri_binarize.cpp:773 | same | `mri_binarize --i seg_32.mgz --match 2 --o out.mgz --count c.txt --no-count` | yes: `mri_binarize --i seg_32.mgz --match 2 --o out.mgz --count c.txt --no-count` | same |  |
| `--reverse` | mri_binarize.cpp:774 | same | `mri_binarize --i seg_32.mgz --match 17 --surf lh.out --reverse --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 17 --surf lh.out --reverse --o out.mgz` | same |  |
| `--zero-edges` | mri_binarize.cpp:775 | same | `mri_binarize --i seg_32.mgz --match 2 --zero-edges --binvalnot 3 --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 --zero-edges --binvalnot 3 --o out.mgz` | same |  |
| `--zero-slice-edges` | mri_binarize.cpp:780 | same | `mri_binarize --i seg_32.mgz --match 2 --zero-slice-edges --merge merge_32.mgz --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 --zero-slice-edges --merge merge_32.mgz --o out.mgz` | same |  |
| `--fill-holes` | mri_binarize.cpp:781 | same | `mri_binarize --i seg_32.mgz --match 2 --fill-holes --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 --fill-holes --o out.mgz` | same |  |
| `--no-fill-holes` | mri_binarize.cpp:782 | same | `mri_binarize --i seg_32.mgz --match 2 --remove-islands --no-remove-islands --fill-holes --no-fill-holes --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 --remove-islands --no-remove-islands --fill-holes --no-fill-holes --o out.mgz` | same |  |
| `--remove-islands` | mri_binarize.cpp:783 | same | `mri_binarize --i seg_32.mgz --match 2 --remove-islands --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 --remove-islands --o out.mgz` | same |  |
| `--no-remove-islands` | mri_binarize.cpp:784 | same | `mri_binarize --i seg_32.mgz --match 2 --remove-islands --no-remove-islands --fill-holes --no-fill-holes --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 --remove-islands --no-remove-islands --fill-holes --no-fill-holes --o out.mgz` | same |  |
| `--fix-vol-topo` | mri_binarize.cpp:785 | same | `mri_binarize --i seg.mgz --match 7 --fix-vol-topo --o out.mgz` | yes: `mri_binarize --i aseg.mgz --match 17 --fix-vol-topo --o hippo.mgz --surf lh.hippo` | same |  |
| `--no-fix-vol-topo` | mri_binarize.cpp:786 | same | `mri_binarize --i torus_20.mgz --match 7 --fix-vol-topo --no-fix-vol-topo --o out.mgz` | yes: `mri_binarize --i torus_20.mgz --match 7 --fix-vol-topo --no-fix-vol-topo --o out.mgz` | same |  |
| `--erode-edges` | mri_binarize.cpp:787 | same | `mri_binarize --i seg_32.mgz --match 2 41 --erode-edge 1 --erode-edges --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 41 --erode-edge 1 --erode-edges --o out.mgz` | same |  |
| `--no-erode-edges` | mri_binarize.cpp:788 | same | `mri_binarize --no-erode-edges --crop-around-ras crop.mgz t1_u8_32_sra.mgz nolta 0 0 0 10 12 14` | yes: `mri_binarize --no-erode-edges --crop-around-ras crop.mgz t1_u8_32_sra.mgz nolta 0 0 0 10 12 14` | same |  |
| `--ctx-wm` | mri_binarize.cpp:789 | same | `mri_binarize --i seg_32.mgz --ctx-wm --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --ctx-wm --o out.mgz` | same |  |
| `--wm` | mri_binarize.cpp:789 | same | `mri_binarize --i seg_32.mgz --wm --count c.txt` | yes: `mri_binarize --i seg_32.mgz --wm --count c.txt` | same |  |
| `--all-wm` | mri_binarize.cpp:800 | same | `mri_binarize --i seg_32.mgz --all-wm --o out.mgz` | yes: `mri_binarize --i synthseg.rca.mgz --all-wm --o wm.mgz` | same |  |
| `--ventricles` | mri_binarize.cpp:813 | same | `mri_binarize --i seg_32.mgz --ventricles --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --ventricles --o out.mgz` | same |  |
| `--wm+vcsf` | mri_binarize.cpp:826 | same | `mri_binarize --i seg_32.mgz --wm+vcsf --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --wm+vcsf --o out.mgz` | same |  |
| `--gm` | mri_binarize.cpp:848 | same | `mri_binarize --i seg_32.mgz --gm --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --gm --o out.mgz` | same |  |
| `--scm-lh` | mri_binarize.cpp:876 | same | `mri_binarize --i seg_32.mgz --scm-lh --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --scm-lh --o out.mgz` | same |  |
| `--scm-rh` | mri_binarize.cpp:894 | same | `mri_binarize --i seg_32.mgz --scm-rh --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --scm-rh --o out.mgz` | same |  |
| `--i` (word) | mri_binarize.cpp:912 | same | `mri_binarize --i seg_32.mgz --ctx-wm --o out.mgz` | yes: `mri_binarize --i brainmask.mgz --min 1 --bb 0 --o out.mgz` | same |  |
| `--o` (word) | mri_binarize.cpp:917 | same | `mri_binarize --i seg_32.mgz --ctx-wm --o out.mgz` | yes: `mri_binarize --i brainmask.mgz --min 1 --bb 0 --o out.mgz` | same |  |
| `--surf` (word) | mri_binarize.cpp:922 | same | `mri_binarize --i seg_32.mgz --match 2 --surf lh.out` | yes: `mri_binarize --i aseg.mgz --match 17 --surf lh.hippo --surf-smooth 2` | same |  |
| `--surf-smooth` (int) | mri_binarize.cpp:927 | same | `mri_binarize --i seg.mgz --match 17 53 --surf lh.out --surf-smooth 2` | yes: `mri_binarize --i aseg.mgz --match 17 --surf lh.hippo --surf-smooth 2` | same |  |
| `--merge` (word) | mri_binarize.cpp:932 | same | `mri_binarize --i seg_32.mgz --match 2 --merge merge_32.mgz --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 --merge merge_32.mgz --o out.mgz` | same |  |
| `--copy` (word) | mri_binarize.cpp:936 | same | `mri_binarize --i seg_32.mgz --match 2 --copy merge_32.mgz --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 --copy merge_32.mgz --o out.mgz` | same |  |
| `--mask` (word) | mri_binarize.cpp:940 | same | `mri_binarize --i seg_32.mgz --replace 2 5 --mask mask_f32_32.mgz --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --replace 2 5 --mask mask_f32_32.mgz --o out.mgz` | same |  |
| `--mask-thresh` (float) | mri_binarize.cpp:944 | same | `mri_binarize --i t1_u8_32.mgz --min 60 --mask mask_f32_32.mgz --mask-thresh 0.3 --o out.mgz` | yes: `mri_binarize --i t1_u8_32.mgz --min 60 --mask mask_f32_32.mgz --mask-thresh 0.3 --o out.mgz` | same |  |
| `--pct` (float) | mri_binarize.cpp:948 | same | `mri_binarize --i t1_u8_32.mgz --pct 10 --o out.mgz` | yes: `mri_binarize --i t1_u8_32.mgz --pct 10 --o out.mgz` | same |  |
| `--min` (float) | mri_binarize.cpp:954 | same | `mri_binarize --i t1_u8_32.mgz --min nan --o out.mgz` | yes: `mri_binarize --i brainmask.mgz --min 1 --bb 0 --o out.mgz` | same |  |
| `--max` (float) | mri_binarize.cpp:959 | same | `mri_binarize --i t1_f32_32.mgz --max 0 --o out.mgz` | yes: `mri_binarize --i wm.mgz --min 255 --max 255 --o wm255.mgz --count wm255.txt` | same |  |
| `--rmin` (float) | mri_binarize.cpp:964 | same | `mri_binarize --i t1_u8_32.mgz --rmin 0.5 --o out.mgz` | yes: `mri_binarize --i t1_u8_32.mgz --rmin 0.5 --o out.mgz` | same |  |
| `--rmax` (float) | mri_binarize.cpp:969 | same | `mri_binarize --i t1_f32_32.mgz --rmin 0.5 --rmax 1.5 --o out.mgz` | yes: `mri_binarize --i t1_f32_32.mgz --rmin 0.5 --rmax 1.5 --o out.mgz` | same |  |
| `--fdr` (float) | mri_binarize.cpp:974 | same | `mri_binarize --i sig_f32_32.mgz --fdr 0.05 --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --fdr 0.05 --o out.mgz` | same |  |
| `--ohe` (int, word, word) | mri_binarize.cpp:980 | same | `mri_binarize --ohe small_16.mgz ohe.mgz 1 2 4` | yes: `mri_binarize --ohe small_16.mgz ohe.mgz 1 2 4` | same |  |
| `--threads` (int) | mri_binarize.cpp:992 | same | `mri_binarize --i seg_32.mgz --match 2 --threads 1 --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 --threads 1 --o out.mgz` | same |  |
| `--nthreads` (int) | mri_binarize.cpp:992 | same | `mri_binarize --i seg_32.mgz --match 2 --nthreads abc --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 --nthreads abc --o out.mgz` | same |  |
| `--fdr-pos` | mri_binarize.cpp:1001 | same | `mri_binarize --i sig_f32_32.mgz --fdr 0.05 --fdr-pos --o out.mgz` | yes: `mri_binarize --i sig_f32_32.mgz --fdr 0.05 --fdr-pos --o out.mgz` | same |  |
| `--fdr-neg` | mri_binarize.cpp:1002 | same | `mri_binarize --i sig_f32_32.mgz --fdr 0.05 --fdr-neg --mask mask_f32_32.mgz --o out.mgz` | yes: `mri_binarize --i sig_f32_32.mgz --fdr 0.05 --fdr-neg --mask mask_f32_32.mgz --o out.mgz` | same |  |
| `--fdr-abs` | mri_binarize.cpp:1003 | same | `mri_binarize --i sig_f32_32.mgz --fdr 0.05 --fdr-abs --o out.mgz` | yes: `mri_binarize --i sig_f32_32.mgz --fdr 0.05 --fdr-abs --o out.mgz` | same |  |
| `--bb` (int) | mri_binarize.cpp:1005 | same | `mri_binarize --i seg_32.mgz --match 17 --bb 2 --o out.mgz` | yes: `mri_binarize --i brainmask.mgz --min 1 --bb 0 --o out.mgz` | same |  |
| `--crop` (int) | mri_binarize.cpp:1005 | same | `mri_binarize --i seg_32.mgz --match 17 --crop 0 --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 17 --crop 0 --o out.mgz` | same |  |
| `--crop-around-ras` (float, int, int, word, word, word, word, word, word) | mri_binarize.cpp:1011 | same | `mri_binarize --crop-around-ras crop.mgz t1_u8_32_sra.mgz nolta 0 0 0 10 12 14` | yes: `mri_binarize --crop-around-ras invol.crop.mgz nu.mgz nolta cras mincrop.mgz 0 144 144 144` | same |  |
| `--no-transitive-replace` | mri_binarize.cpp:1052 | same | `mri_binarize --i seg_32.mgz --replaceonly 2 41 --replaceonly 41 3 --no-transitive-replace --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --replaceonly 2 41 --replaceonly 41 3 --no-transitive-replace --o out.mgz` | same |  |
| `--replace` (int, int) | mri_binarize.cpp:1054 | same | `mri_binarize --i seg_32.mgz --replace 2 5 --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --replace 2 5 --o out.mgz` | same |  |
| `--replaceonly` (int, int) | mri_binarize.cpp:1061 | same | `mri_binarize --i seg_32.mgz --replaceonly 2 abc --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --replaceonly 2 abc --o out.mgz` | same |  |
| `--replace-nn` (int, int) | mri_binarize.cpp:1069 | same | `mri_binarize --i seg_32.mgz --replace-nn 77 3 --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --replace-nn 77 3 --o out.mgz` | same |  |
| `--replaceonly-nn` (int, int) | mri_binarize.cpp:1076 | same | `mri_binarize --i seg_32.mgz --replaceonly-nn 77 3 --replaceonly-nn 251 5 --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --replaceonly-nn 77 3 --replaceonly-nn 251 5 --o out.mgz` | same |  |
| `--binval` (int) | mri_binarize.cpp:1084 | same | `mri_binarize --i brainmask.mgz --o brainmask.mgz --binval 999 --min 1` | yes: `mri_binarize --i brainmask.mgz --o brainmask.mgz --binval 999 --min 1` | same |  |
| `--binvalnot` (int) | mri_binarize.cpp:1088 | same | `mri_binarize --i seg_32.mgz --match 2 --zero-edges --binvalnot 3 --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 --zero-edges --binvalnot 3 --o out.mgz` | same |  |
| `--inv` | mri_binarize.cpp:1092 | same | `mri_binarize --i seg_32.mgz --match 3 42 --inv --o out.mgz` | yes: `mri_binarize --i aseg.mgz --match 3 42 --inv --o ctxsegmask.mgz` | same |  |
| `--match` (int) | mri_binarize.cpp:1096 | same | `mri_binarize --i seg_32.mgz --match --o out.mgz` | yes: `mri_binarize --i aseg.mgz --match 251 --o ccbin.mgh` | same |  |
| `--copy-ctab` | mri_binarize.cpp:1107 | same | `mri_binarize --i seg_32.mgz --match 2 --copy-ctab --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 --copy-ctab --o out.mgz` | same |  |
| `--ctab` (word) | mri_binarize.cpp:1108 | same | `mri_binarize --i seg_32.mgz --match 2 --ctab lut.txt --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 --ctab lut.txt --o out.mgz` | same |  |
| `--match-ctab` (int) | mri_binarize.cpp:1113 | same | `mri_binarize --i seg_32.mgz --match-ctab lut.txt 2 41 --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match-ctab lut.txt 2 41 --o out.mgz` | same |  |
| `--subcort-gm` | mri_binarize.cpp:1143 | same | `mri_binarize --i seg_32.mgz --subcort-gm --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --subcort-gm --o out.mgz` | same |  |
| `--frame` (int) | mri_binarize.cpp:1167 | same | `mri_binarize --i nxyz_32x3.mgz --frame -1 --min 0 --o out.mgz` | yes: `mri_binarize --i nxyz_32x3.mgz --frame -1 --min 0 --o out.mgz` | same |  |
| `--frame-sum` | mri_binarize.cpp:1173 | same | `mri_binarize --i frames_u8_32x3.mgz --frame-sum --min 2 --o out.mgz` | yes: `mri_binarize --i frames_u8_32x3.mgz --frame-sum --min 2 --o out.mgz` | same |  |
| `--frame-and` | mri_binarize.cpp:1177 | same | `mri_binarize --i frames_u8_32x3.mgz --frame-and --o out.mgz` | yes: `mri_binarize --i frames_u8_32x3.mgz --frame-and --o out.mgz` | same |  |
| `--dilate` (int) | mri_binarize.cpp:1182 | same | `mri_binarize --i seg_32.mgz --match 2 41 --dilate 2 --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 41 --dilate 2 --o out.mgz` | same |  |
| `--erode-face` (int) | mri_binarize.cpp:1187 | same | `mri_binarize --i seg_32.mgz --match 2 41 --erode-face 2 --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 41 --erode-face 2 --o out.mgz` | same |  |
| `--erode-edge` (int) | mri_binarize.cpp:1193 | same | `mri_binarize --i seg_32.mgz --match 2 41 --erode-edge 1 --erode-edges --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 41 --erode-edge 1 --erode-edges --o out.mgz` | same |  |
| `--erode-corner` (int) | mri_binarize.cpp:1199 | same | `mri_binarize --i seg_32.mgz --match 2 41 --erode-corner 1 --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 41 --erode-corner 1 --o out.mgz` | same |  |
| `--erode` (int) | mri_binarize.cpp:1199 | same | `mri_binarize --i seg_32.mgz --match 2 41 --erode 1 --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 41 --erode 1 --o out.mgz` | same |  |
| `--erode2d` (int) | mri_binarize.cpp:1211 | same | `mri_binarize --i seg_32.mgz --match 2 41 --erode2d 1 --o out.mgz` | yes: `mri_binarize --i seg_32.mgz --match 2 41 --erode2d 1 --o out.mgz` | same |  |
| `--count` (word) | mri_binarize.cpp:1216 | same | `mri_binarize --i seg_32.mgz --wm --count c.txt` | yes: `mri_binarize --i wm.mgz --min 255 --max 255 --o wm255.mgz --count wm255.txt` | same |  |
| `--dilate-vertex-sum` | mri_binarize.cpp:1222 | same | `mri_binarize --dilate-vertex-sum 0 subj/surf/lh.white area 20 o.mgz` | yes | same |  |
| `--dilate-vertex` | mri_binarize.cpp:1222 | same | `mri_binarize --dilate-vertex 0 subj/surf/lh.white 3 o.mgz` | yes | same |  |
