# mri_concat, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| the call without the options below | mri_concat.cpp | same | `mri_concat b.mgz seg1.mgz b.mgz --o outdir/o.mgz` | yes: `mri_concat rh.wm.mgh rh.gm.mgh --paired-diff-norm --mul 100 --o rh.w-g.pct.mgh` | same |  |

## Options (66 of 66, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `-version` | mri_concat.cpp:149 | same | `mri_concat -version` | yes: `mri_concat -version b.mgz seg1.mgz b.mgz --o outdir/o.mgz` | same |  |
| `--all-info` | mri_concat.cpp:149 | same | `mri_concat --all-info` | yes: `mri_concat --all-info b.mgz seg1.mgz b.mgz --o outdir/o.mgz` | same |  |
| `-all-info` | mri_concat.cpp:149 | same | `mri_concat -all-info` | yes: `mri_concat -all-info b.mgz seg1.mgz b.mgz --o outdir/o.mgz` | same |  |
| `--help` | mri_concat.cpp:804 | same | `mri_concat --help` (prints and stops) | - | same |  |
| `--version` | mri_concat.cpp:808 | same | `mri_concat a.mgz --version --o o.mgz` | yes | same |  |
| `--debug` | mri_concat.cpp:812 | diagnostic |  | - | - |  |
| `--check` | mri_concat.cpp:816 | same | `mri_concat a.mgz --check b.mgz --o o.mgz` | yes | same |  |
| `--no-check` | mri_concat.cpp:820 | same | `mri_concat --no-check a.mgz big.mgz --o o.mgz` | yes | same |  |
| `--mean` | mri_concat.cpp:824 | same | `mri_concat z.mgz --mean --o o.mgz` | yes: `mri_concat nu.mgz norm.mgz brain.mgz --mean --o out.mgz` | same |  |
| `--median` | mri_concat.cpp:828 | same | `mri_concat f4.mgz --median --o o.mgz` | yes | same |  |
| `--mean-div-n` | mri_concat.cpp:832 | same | `mri_concat f4.mgz --mean-div-n --o o.mgz` | yes | same |  |
| `--mean2` | mri_concat.cpp:836 | same | `mri_concat --mean2 b.mgz seg1.mgz b.mgz --o outdir/o.mgz` | yes | same |  |
| `--sum` | mri_concat.cpp:840 | same | `mri_concat seg1.mgz seg2.mgz --sum --o o.mgz` | yes: `mri_concat seg.lh.uncropped.mgz seg.rh.uncropped.mgz --sum --ctab mca-dura.ctab --o mca-dura.mgz` | same |  |
| `--std` | mri_concat.cpp:844 | same | `mri_concat a.mgz b.mgz c.mgz --std --o o.mgz` | yes: `mri_concat nu.mgz norm.mgz brain.mgz --std --o out.mgz` | same |  |
| `--var` | mri_concat.cpp:848 | same | `mri_concat z.mgz --var --o o.mgz` | yes | same |  |
| `--abs` | mri_concat.cpp:852 | same | `mri_concat nan.mgz seg2.mgz nan.mgz --abs --o o.mgh` | yes | same |  |
| `--fnorm` | mri_concat.cpp:856 | same | `mri_concat z.mgz --fnorm --o o.mgz` | yes | same |  |
| `--pos` | mri_concat.cpp:860 | same | `mri_concat a.mgz b.mgz c.mgz --pos --o o.mgz` | yes | same |  |
| `--neg` | mri_concat.cpp:864 | same | `mri_concat a.mgz f4.mgz --neg --o o.mgh` | yes | same |  |
| `--max` | mri_concat.cpp:868 | same | `mri_concat z.mgz --max --o o.mgz` | yes | same |  |
| `--max-index` | mri_concat.cpp:872 | same | `mri_concat --o o.nii.gz a.mgz --max-index` | yes | same |  |
| `--max-index-prune` | mri_concat.cpp:876 | same | `mri_concat f4.mgz --max-index-prune --o o.mgz` | yes | same |  |
| `--max-index-add` (int) | mri_concat.cpp:881 | same | `mri_concat z.mgz --max-index-add 5 --o o.mgz` | yes | same |  |
| `--min` | mri_concat.cpp:893 | same | `mri_concat a.mgz b.mgz c.mgz --min --o o.mgz` | yes | same |  |
| `--conjunct` | mri_concat.cpp:897 | same | `mri_concat f4.mgz --conjunct --o o.mgz` | yes | same |  |
| `--vote` | mri_concat.cpp:901 | same | `mri_concat a.mgz b.mgz c.mgz --vote --o o.mgz` | yes | same |  |
| `--vote-ex0` | mri_concat.cpp:902 | same | `mri_concat seg4.mgz --vote-ex0 --o o.mgz` | yes | same |  |
| `--first-non-zero` | mri_concat.cpp:903 | same | `mri_concat seg4.mgz --first-non-zero --o outdir/o.mgz` | yes | same |  |
| `--sort` | mri_concat.cpp:904 | same | `mri_concat z.mgz --sort --o o.mgz` | yes | same |  |
| `--norm-mean` | mri_concat.cpp:908 | same | `mri_concat --o o.mgz seg1.mgz --norm-mean` | yes | same |  |
| `--norm1` | mri_concat.cpp:912 | same | `mri_concat b.mgz e.nii --norm1 --o o.nii` | yes | same |  |
| `--prune` | mri_concat.cpp:916 | same | `mri_concat z1.mgz a.mgz --prune --o o.nii` | yes | same |  |
| `--no-prune` | mri_concat.cpp:917 | same | `mri_concat z.mgz --prune --no-prune --o o.mgz` | yes | same |  |
| `--max-bonfcor` | mri_concat.cpp:919 | same | `mri_concat z.mgz --max-bonfcor --o o.mgz` | yes | same |  |
| `--asl` | mri_concat.cpp:924 | same | `mri_concat a.mgz b.mgz c.mgz --asl --o o.mgz` | yes | same |  |
| `--paired-avg` | mri_concat.cpp:928 | same | `mri_concat lh.wm.mgh lh.gm.mgh --paired-avg --o o.mgh` | yes | same |  |
| `--paired-sum` | mri_concat.cpp:933 | same | `mri_concat f4.mgz --paired-sum --o o.mgz` | yes | same |  |
| `--paired-diff` | mri_concat.cpp:938 | same | `mri_concat lh.wm.mgh lh.gm.mgh --paired-diff --o o.mgh` | yes | same |  |
| `--paired-diff-norm` | mri_concat.cpp:943 | same | `mri_concat f4.mgz --paired-diff-norm --o o.mgz` | yes: `mri_concat rh.wm.mgh rh.gm.mgh --paired-diff-norm --mul 100 --o rh.w-g.pct.mgh` | same |  |
| `--paired-diff-norm1` | mri_concat.cpp:949 | same | `mri_concat lh.wm.mgh lh.gm.mgh --paired-diff-norm1 --o o.mgh` | yes | same |  |
| `--paired-diff-norm2` | mri_concat.cpp:955 | same | `mri_concat u2.mgz d.nii.gz --paired-diff-norm2 --o o.mgh` | yes | same |  |
| `--combine` | mri_concat.cpp:961 | same | `mri_concat f4.mgz --combine --o o.mgz` | yes | same |  |
| `--cumsum` | mri_concat.cpp:965 | same | `mri_concat z.mgz --cumsum --o o.mgz` | yes | same |  |
| `--rms` | mri_concat.cpp:966 | same | `mri_concat f4.mgz --rms --o o.mgz` | yes | same |  |
| `--keep-datatype` | mri_concat.cpp:970 | same | `mri_concat z.mgz --keep-datatype --o o.mgz` | yes | same |  |
| `--pca` | mri_concat.cpp:974 | same | `mri_concat f4.mgz --pca --o o.mgz` | yes | same |  |
| `--chunk` | mri_concat.cpp:978 | same | `mri_concat a.mgz --chunk b.mgz --NO-CHUNK --o o.mgz` | yes | same |  |
| `--no-chunk` | mri_concat.cpp:979 | same | `mri_concat a.mgz --chunk b.mgz --NO-CHUNK --o o.mgz` | yes | same |  |
| `--scm` | mri_concat.cpp:981 | same | `mri_concat u2.mgz seg1.mgz nan.mgz --scm --o o.nii.gz` | refused: exit 139: Allocing output | same |  |
| `--pca-mask` (word) | mri_concat.cpp:985 | same | `mri_concat f4.mgz --pca-mask k.mgz --o o.mgz` | yes | same |  |
| `--i` (word) | mri_concat.cpp:994 | same | `mri_concat --i f4.mgz --o o.mgh` | yes | same |  |
| `--mtx` (word) | mri_concat.cpp:1004 | same | `mri_concat f4.mgz --mtx m14.txt --o o.mgz` | yes | same |  |
| `--w` | mri_concat.cpp:1019 | same | `mri_concat f4.mgz --w wnan.txt --o o.mgz` | yes | same |  |
| `--wn` | mri_concat.cpp:1019 | same | `mri_concat f4.mgz --wn wnan.txt --o o.mgz` | yes | same |  |
| `--gmean` (int) | mri_concat.cpp:1037 | same | `mri_concat f4.mgz --gmean 0 --o o.mgz` | yes | same |  |
| `--in-frame` (int) | mri_concat.cpp:1046 | same | `mri_concat f4.mgz --in-frame 0 --o o.mgz` | yes | same |  |
| `--rep` (int) | mri_concat.cpp:1052 | same | `mri_concat f4.mgz --rep 0 --o o.mgz` | yes | same |  |
| `--o` (word) | mri_concat.cpp:1061 | same | `mri_concat b.mgz seg1.mgz b.mgz --o outdir/o.mgz` | yes: `mri_concat rh.wm.mgh rh.gm.mgh --paired-diff-norm --mul 100 --o rh.w-g.pct.mgh` | same |  |
| `--rusage` (word) | mri_concat.cpp:1070 | same | `mri_concat --rusage ru.dat b.mgz seg1.mgz b.mgz --o outdir/o.mgz` | yes | same |  |
| `--mask` (word) | mri_concat.cpp:1076 | same | `mri_concat z.mgz --mask k.mgz --o o.mgz` | yes | same |  |
| `--mul` | mri_concat.cpp:1085 | same | `mri_concat f4.mgz --mul 2.5 --o o.mgz` | yes: `mri_concat rh.wm.mgh rh.gm.mgh --paired-diff-norm --mul 100 --o rh.w-g.pct.mgh` | same |  |
| `--div` | mri_concat.cpp:1085 | same | `mri_concat --o o.nii seg1.mgz d.nii.gz a.mgz --div 4` | yes | same |  |
| `--zconcat` | mri_concat.cpp:1098 | same | `mri_concat --zconcat zb.mgz zt.mgz 2x oz.mgz` | yes | same |  |
| `--add` (float) | mri_concat.cpp:1112 | same | `mri_concat a.mgz --add +inf --o o.mgz` | yes | same |  |
| `--ctab` (word) | mri_concat.cpp:1123 | same | `mri_concat f4.mgz --ctab lut.txt --o o.mgz` | yes: `mri_concat seg.lh.uncropped.mgz seg.rh.uncropped.mgz --sum --ctab mca-dura.ctab --o mca-dura.mgz` | same |  |
| `--tar1` (int) | mri_concat.cpp:1129 | same | `mri_concat b.mgz u2.mgz --tar1 1 --o o.nii` | yes | same |  |
| `--f` (word) | mri_concat.cpp:1139 | same | `mri_concat --f ' list.txt' --o o.mgz` | yes | same |  |
