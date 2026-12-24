# mri_ca_register, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| the call without the options below | mri_ca_register.cpp | same | `mri_ca_register small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |

## Options (103 of 117)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| `-DIST` (float) | mri_ca_register.cpp:1654 | refused | the l_distance term is not ported yet (larmorx) (`mri_ca_register -dist 0.5 -levels 2 -n 2 -T small.lta small.mgh small.gca out.m3z`) | not asked |  |
| `-DISTANCE` (float) | mri_ca_register.cpp:1654 | refused | the l_distance term is not ported yet (larmorx) (`mri_ca_register -DISTANCE 0.5 -levels 2 -n 2 -T small.lta small.mgh small.gca out.m3z`) | not asked |  |
| `-GSMOOTH` (float) | mri_ca_register.cpp:1660 | same | `mri_ca_register -gsmooth 0.1 -levels 1 -n 1 -T small.lta small.mgh small.gca out.m3z` | refused | mri_ca_register: -gsmooth is not supported yet |
| `-REGULARIZE` (float) | mri_ca_register.cpp:1667 | same | `mri_ca_register -regularize 0.5 -regularize_mean 0.5 -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.43 voxels on average, at most 3.46; 28432 vs 28432 bytes (decompressed) |
| `-TWM` (word) | mri_ca_register.cpp:1673 | same | `mri_ca_register -twm twm_real.dat -levels 1 -n 1 -T small.lta small.mgh small.gca out.m3z` | refused | mri_ca_register: -twm is not supported yet |
| `-MAX_GRAD` (float) | mri_ca_register.cpp:1680 | same | `mri_ca_register -smooth 4 -ll 0.5 -dt 0.1 -tol 0.1 -momentum 0.5 -A 64 -min_avgs 2 -nsmall 2 -rthresh 0.2 -J 2 -K 10 -S 1.5 -max_grad 0.5 -T small.lta...` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.16 voxels on average, at most 3.31; 28432 vs 28432 bytes (decompressed) |
| `-LH` | mri_ca_register.cpp:1686 | same | `mri_ca_register -lh -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 2.44 voxels on average, at most 4.43; 28432 vs 28432 bytes (decompressed) |
| `-FROM_ATLAS` | mri_ca_register.cpp:1691 | same | `mri_ca_register -FROM_ATLAS small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-write_grad` | mri_ca_register.cpp:1697 | diagnostic |  | - |  |
| `-RH` | mri_ca_register.cpp:1703 | same | `mri_ca_register -rh -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 37.2 voxels on average, at most 37.2; 28432 vs 28432 bytes (decompressed) |
| `-NOCEREBELLUM` | mri_ca_register.cpp:1708 | same | `mri_ca_register -nocerebellum -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.982 voxels on average, at most 2.93; 28432 vs 28432 bytes (decompressed) |
| `-write_gca` (word) | mri_ca_register.cpp:1713 | same | `mri_ca_register -align -no-reinit -write_gca norm.gca -levels 1 -n 1 -T renorm_out.lta renorm.mgh renorm.gca out.m3z` | refused | mri_ca_register: -align is not supported yet |
| `-MIN_AVGS` (int) | mri_ca_register.cpp:1719 | same | `mri_ca_register -smooth 4 -ll 0.5 -dt 0.1 -tol 0.1 -momentum 0.5 -A 64 -min_avgs 2 -nsmall 2 -rthresh 0.2 -J 2 -K 10 -S 1.5 -max_grad 0.5 -T small.lta...` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.16 voxels on average, at most 3.31; 28432 vs 28432 bytes (decompressed) |
| `-REGULARIZE_MEAN` (float) | mri_ca_register.cpp:1725 | same | `mri_ca_register -regularize 0.5 -regularize_mean 0.5 -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.43 voxels on average, at most 3.46; 28432 vs 28432 bytes (decompressed) |
| `-scale_smoothness` (int) | mri_ca_register.cpp:1732 | same | `mri_ca_register -scale_smoothness 1 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-NOBRIGHT` | mri_ca_register.cpp:1741 | same | `mri_ca_register -NOBRIGHT -invert-and-save init.m3z inv.m3z` | same |  |
| `-bigventricles` | mri_ca_register.cpp:1746 | same | `mri_ca_register -bigventricles -invert-and-save init.m3z inv.m3z` | same |  |
| `-nobigventricles` | mri_ca_register.cpp:1751 | same | `mri_ca_register -nobigventricles -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.982 voxels on average, at most 2.93; 28432 vs 28432 bytes (decompressed) |
| `-uncompress` | mri_ca_register.cpp:1756 | same | `mri_ca_register -uncompress -invert-and-save init.m3z inv.m3z` | same |  |
| `-secondpassrenorm` | mri_ca_register.cpp:1761 | same | `mri_ca_register -secondpassrenorm -invert-and-save init.m3z inv.m3z` | same |  |
| `-RENORM_MAP` | mri_ca_register.cpp:1766 | same | `mri_ca_register -nobigventricles -renorm_map -T mapren.lta mapren.mgh mapren.gca out.m3z` | refused | mri_ca_register: -renorm_map is not supported yet |
| `-RENORMALIZE_MAP` | mri_ca_register.cpp:1766 | same | `mri_ca_register -RENORMALIZE_MAP -invert-and-save init.m3z inv.m3z` | same |  |
| `-read_lta` | mri_ca_register.cpp:1771 | same | `mri_ca_register -read_lta -invert-and-save init.m3z inv.m3z` | same |  |
| `-SMOOTH` (float) | mri_ca_register.cpp:1776 | same | `mri_ca_register -smooth 4 -ll 0.5 -dt 0.1 -tol 0.1 -momentum 0.5 -A 64 -min_avgs 2 -nsmall 2 -rthresh 0.2 -J 2 -K 10 -S 1.5 -max_grad 0.5 -T small.lta...` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.16 voxels on average, at most 3.31; 28432 vs 28432 bytes (decompressed) |
| `-SMOOTHNESS` (float) | mri_ca_register.cpp:1776 | same | `mri_ca_register -SMOOTHNESS 4 -ll 0.5 -dt 0.1 -tol 0.1 -momentum 0.5 -A 64 -min_avgs 2 -nsmall 2 -rthresh 0.2 -J 2 -K 10 -S 1.5 -max_grad 0.5 -T small...` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.16 voxels on average, at most 3.31; 28432 vs 28432 bytes (decompressed) |
| `-SAMPLES` (word) | mri_ca_register.cpp:1782 | same | `mri_ca_register -SAMPLES samples.mgz small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-SMALL` (int) | mri_ca_register.cpp:1788 | same | `mri_ca_register -smooth 4 -ll 0.5 -dt 0.1 -tol 0.1 -momentum 0.5 -A 64 -min_avgs 2 -SMALL 2 -rthresh 0.2 -J 2 -K 10 -S 1.5 -max_grad 0.5 -T small.lta ...` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.16 voxels on average, at most 3.31; 28432 vs 28432 bytes (decompressed) |
| `-NSMALL` (int) | mri_ca_register.cpp:1788 | same | `mri_ca_register -smooth 4 -ll 0.5 -dt 0.1 -tol 0.1 -momentum 0.5 -A 64 -min_avgs 2 -nsmall 2 -rthresh 0.2 -J 2 -K 10 -S 1.5 -max_grad 0.5 -T small.lta...` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.16 voxels on average, at most 3.31; 28432 vs 28432 bytes (decompressed) |
| `-FIXED` | mri_ca_register.cpp:1795 | same | `mri_ca_register -fixed -levels 2 -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.0413 voxels on average, at most 0.0749; 28432 vs 28432 bytes (decompressed) |
| `-OPTIMAL` | mri_ca_register.cpp:1800 | same | `mri_ca_register -optimal -levels 2 -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.06 voxels on average, at most 2.05; 28432 vs 28432 bytes (decompressed) |
| `-NONEG` (int) | mri_ca_register.cpp:1805 | same | `mri_ca_register -noneg 0 -levels 2 -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.06 voxels on average, at most 2.05; 28432 vs 28432 bytes (decompressed) |
| `-NEG` (int) | mri_ca_register.cpp:1812 | same | `mri_ca_register -neg 1 -levels 2 -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.06 voxels on average, at most 2.05; 28432 vs 28432 bytes (decompressed) |
| `-ISIZE` (int) | mri_ca_register.cpp:1832 | same | `mri_ca_register -ISIZE 1 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-IMAGE_SIZE` (int) | mri_ca_register.cpp:1832 | same | `mri_ca_register -IMAGE_SIZE 1 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-WM` | mri_ca_register.cpp:1838 | same | `mri_ca_register -WM -invert-and-save init.m3z inv.m3z` | same |  |
| `-TL` (word) | mri_ca_register.cpp:1843 | same | `mri_ca_register -TL @gca@ small.mgh small.gca out.m3z` | refused | mri_ca_register: -TL is not supported yet |
| `-RELABEL` (int) | mri_ca_register.cpp:1849 | same | `mri_ca_register -RELABEL 1 -invert-and-save init.m3z inv.m3z` | same |  |
| `-RELABEL_AVGS` (int) | mri_ca_register.cpp:1856 | same | `mri_ca_register -relabel_avgs 256 -levels 2 -n 1 -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.12 voxels on average, at most 1.99; 28432 vs 28432 bytes (decompressed) |
| `-RESET_AVGS` (int) | mri_ca_register.cpp:1863 | same | `mri_ca_register -RESET_AVGS 1 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.59; 28432 vs 26816 bytes (decompressed) |
| `-RESET` | mri_ca_register.cpp:1869 | same | `mri_ca_register -reset -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.997 voxels on average, at most 2.88; 28432 vs 28432 bytes (decompressed) |
| `-VF` (word) | mri_ca_register.cpp:1874 | same | `mri_ca_register -vf vf.txt -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.982 voxels on average, at most 2.93; 28432 vs 28432 bytes (decompressed) |
| `-INSERT` (int, int, int, int, int, int) | mri_ca_register.cpp:1880 | same | `mri_ca_register -INSERT 1 1 1 1 1 1 -invert-and-save init.m3z inv.m3z` | same |  |
| `-MASK` (word) | mri_ca_register.cpp:1905 | same | `mri_ca_register -mask small.mgh -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.982 voxels on average, at most 2.93; 28432 vs 28432 bytes (decompressed) |
| `-THREADS` (int) | mri_ca_register.cpp:1911 | same | `mri_ca_register -threads 1 -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.982 voxels on average, at most 2.93; 28432 vs 28432 bytes (decompressed) |
| `-RUSAGE` (word) | mri_ca_register.cpp:1919 | same | `mri_ca_register -RUSAGE ru.dat small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-T2MASK` (float, word) | mri_ca_register.cpp:1925 | dead | alone it reads the aparc+aseg volume only `-amask` gives: a crash (FS-616, utils/mri2.cpp:4028); both end alike: `mri_ca_register -T2MASK @vol@ 10 small.mgh small.gca out.m3z` | - |  |
| `-AMASK` (float, word, word) | mri_ca_register.cpp:1933 | same | `mri_ca_register -AMASK @vol@ @vol@ 10 small.mgh small.gca out.m3z` | refused | mri_ca_register: -AMASK is not supported yet |
| `-DIAG` (word) | mri_ca_register.cpp:1942 | diagnostic |  | - |  |
| `-TR` (float) | mri_ca_register.cpp:1951 | same | `mri_ca_register -TR 0.5 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-EXAMPLE` (word, word) | mri_ca_register.cpp:1957 | same | `mri_ca_register -EXAMPLE @vol@ @vol@ small.mgh small.gca out.m3z` | refused | mri_ca_register: -EXAMPLE is not supported yet |
| `-TE` (float) | mri_ca_register.cpp:1965 | same | `mri_ca_register -TE 0.5 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-ALPHA` (float) | mri_ca_register.cpp:1971 | same | `mri_ca_register -ALPHA 0.5 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-FSAMPLES` (word) | mri_ca_register.cpp:1977 | same | `mri_ca_register -FSAMPLES samples.mgz small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-ISAMPLES` (word) | mri_ca_register.cpp:1977 | same | `mri_ca_register -ISAMPLES samples.mgz small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-NSAMPLES` (word) | mri_ca_register.cpp:1984 | same | `mri_ca_register -NSAMPLES samples.mgz small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-CONTRAST` | mri_ca_register.cpp:1991 | same | `mri_ca_register -CONTRAST small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-RENORM` (word) | mri_ca_register.cpp:1996 | same | `mri_ca_register -renorm labels.txt -levels 2 -T small.lta small.mgh small.gca out.m3z` | refused | mri_ca_register: -renorm is not supported yet |
| `-RENORMALIZE` (word) | mri_ca_register.cpp:1996 | same | `mri_ca_register -RENORMALIZE labels.txt -levels 2 -T small.lta small.mgh small.gca out.m3z` | refused | mri_ca_register: -RENORMALIZE is not supported yet |
| `-FLASH` | mri_ca_register.cpp:2003 | same | `mri_ca_register -FLASH -invert-and-save init.m3z inv.m3z` | same |  |
| `-FLASH_PARMS` (word) | mri_ca_register.cpp:2008 | same | `mri_ca_register -FLASH_PARMS ./parms.txt -invert-and-save init.m3z inv.m3z` | same |  |
| `-TRANSONLY` | mri_ca_register.cpp:2015 | same | `mri_ca_register -TRANSONLY small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-WRITE_MEAN` (word) | mri_ca_register.cpp:2020 | same | `mri_ca_register -WRITE_MEAN mean.mgz small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-PRIOR` (float) | mri_ca_register.cpp:2026 | same | `mri_ca_register -PRIOR 0.5 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-NOVAR` | mri_ca_register.cpp:2032 | same | `mri_ca_register -NOVAR small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-USEVAR` | mri_ca_register.cpp:2037 | same | `mri_ca_register -usevar -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.58 voxels on average, at most 4.21; 28432 vs 28432 bytes (decompressed) |
| `-DT` (float) | mri_ca_register.cpp:2042 | same | `mri_ca_register -smooth 4 -ll 0.5 -dt 0.1 -tol 0.1 -momentum 0.5 -A 64 -min_avgs 2 -nsmall 2 -rthresh 0.2 -J 2 -K 10 -S 1.5 -max_grad 0.5 -T small.lta...` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.16 voxels on average, at most 3.31; 28432 vs 28432 bytes (decompressed) |
| `-TOL` (float) | mri_ca_register.cpp:2048 | same | `mri_ca_register -smooth 4 -ll 0.5 -dt 0.1 -tol 0.1 -momentum 0.5 -A 64 -min_avgs 2 -nsmall 2 -rthresh 0.2 -J 2 -K 10 -S 1.5 -max_grad 0.5 -T small.lta...` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.16 voxels on average, at most 3.31; 28432 vs 28432 bytes (decompressed) |
| `-CENTER` | mri_ca_register.cpp:2054 | same | `mri_ca_register -CENTER small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-NOSCALE` | mri_ca_register.cpp:2059 | same | `mri_ca_register -NOSCALE small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-LEVELS` (int) | mri_ca_register.cpp:2064 | same | `mri_ca_register -levels 1 -n 1 -T small.lta small16.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 2.14 voxels on average, at most 3.42; 28432 vs 28432 bytes (decompressed) |
| `-LIKELIHOOD` (float) | mri_ca_register.cpp:2070 | refused | the likelihood term is not ported yet (larmorx) (`mri_ca_register -likelihood 0.1 -levels 2 -n 2 -T small.lta small.mgh small.gca out.m3z`) | not asked |  |
| `-LOGLIKELIHOOD` (float) | mri_ca_register.cpp:2076 | refused | the likelihood term is not ported yet (larmorx) (`mri_ca_register -likelihood 0.1 -LOGLIKELIHOOD 0 -levels 2 -n 2 -T small.lta small.mgh small.gca out.m3z`) | not asked |  |
| `-LL` (float) | mri_ca_register.cpp:2076 | refused | the likelihood term is not ported yet (larmorx) (`mri_ca_register -likelihood 0.1 -ll 0 -levels 2 -n 2 -T small.lta small.mgh small.gca out.m3z`) | not asked |  |
| `-LABEL` (float) | mri_ca_register.cpp:2082 | same | `mri_ca_register -label 0 -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.01 voxels on average, at most 2.65; 28432 vs 28432 bytes (decompressed) |
| `-MAP` (float) | mri_ca_register.cpp:2088 | refused | the l_map term is not ported yet (larmorx) (`mri_ca_register -map 0.2 -levels 2 -n 2 -T small.lta small.mgh small.gca out.m3z`) | not asked |  |
| `-LDIST` (float) | mri_ca_register.cpp:2094 | same | `mri_ca_register -LDIST 0.5 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-LABEL_DIST` (float) | mri_ca_register.cpp:2094 | same | `mri_ca_register -LABEL_DIST 0.5 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-REDUCE` (int) | mri_ca_register.cpp:2100 | same | `mri_ca_register -REDUCE 1 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-DEBUG_NODE` (int, int, int) | mri_ca_register.cpp:2107 | refused | the l_map term is not ported yet (larmorx) (`mri_ca_register -dist 0.3 -area 0.2 -map 0.1 -likelihood 0.05 -debug_node 5 5 5 -levels 1 -n 1 -T small.lta small.mgh small.gca out.m3z`) | not asked |  |
| `-SNAPSHOTS` (int, int, int) | mri_ca_register.cpp:2115 | same | `mri_ca_register -SNAPSHOTS 1 1 1 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-read_intensities` (word) | mri_ca_register.cpp:2123 | same | `mri_ca_register -read_intensities ri_bad.txt -levels 1 -n 1 -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.857 voxels on average, at most 1.44; 28432 vs 28432 bytes (decompressed) |
| `-ri` (word) | mri_ca_register.cpp:2123 | same | `mri_ca_register -ri ri_bad.txt -levels 1 -n 1 -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.857 voxels on average, at most 1.44; 28432 vs 28432 bytes (decompressed) |
| `-DEBUG_VOXEL` (int, int, int) | mri_ca_register.cpp:2134 | same | `mri_ca_register -DEBUG_VOXEL 1 1 1 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-norm` (word) | mri_ca_register.cpp:2142 | same | `mri_ca_register -norm norm.mgz small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-avgs` (int) | mri_ca_register.cpp:2148 | same | `mri_ca_register -avgs 1 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-cross-sequence` | mri_ca_register.cpp:2156 | same | `mri_ca_register -cross-sequence -invert-and-save init.m3z inv.m3z` | same |  |
| `-cross_sequence` | mri_ca_register.cpp:2156 | same | `mri_ca_register -cross_sequence -invert-and-save init.m3z inv.m3z` | same |  |
| `-align-cross-sequence` | mri_ca_register.cpp:2166 | same | `mri_ca_register -align-cross-sequence -invert-and-save init.m3z inv.m3z` | same |  |
| `-align` | mri_ca_register.cpp:2166 | same | `mri_ca_register -align -levels 1 -n 1 -T renorm_out.lta renorm.mgh renorm.gca out.m3z` | refused | mri_ca_register: -align is not supported yet |
| `-align-after` | mri_ca_register.cpp:2166 | same | `mri_ca_register -align-after -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.29 voxels on average, at most 3.61; 28432 vs 28432 bytes (decompressed) |
| `-no-re-init` | mri_ca_register.cpp:2187 | same | `mri_ca_register -no-re-init small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-no-reinit` | mri_ca_register.cpp:2187 | same | `mri_ca_register -no-reinit small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-no_re_init` | mri_ca_register.cpp:2187 | same | `mri_ca_register -no_re_init small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-cross-sequence-new` | mri_ca_register.cpp:2193 | same | `mri_ca_register -cross-sequence-new -invert-and-save init.m3z inv.m3z` | same |  |
| `-cross_sequence_new` | mri_ca_register.cpp:2193 | same | `mri_ca_register -cross_sequence_new -invert-and-save init.m3z inv.m3z` | same |  |
| `-area` (float) | mri_ca_register.cpp:2203 | refused | the l_area term is not ported yet (larmorx) (`mri_ca_register -area 0.5 -levels 2 -n 2 -T small.lta small.mgh small.gca out.m3z`) | not asked |  |
| `-rthresh` (float) | mri_ca_register.cpp:2209 | same | `mri_ca_register -smooth 4 -ll 0.5 -dt 0.1 -tol 0.1 -momentum 0.5 -A 64 -min_avgs 2 -nsmall 2 -rthresh 0.2 -J 2 -K 10 -S 1.5 -max_grad 0.5 -T small.lta...` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.16 voxels on average, at most 3.31; 28432 vs 28432 bytes (decompressed) |
| `-invert-and-save` | mri_ca_register.cpp:2216 | same | `mri_ca_register -invert-and-save init.m3z inv.m3z` | same |  |
| `-histo-norm` | mri_ca_register.cpp:2232 | same | `mri_ca_register -histo-norm -invert-and-save init.m3z inv.m3z` | same |  |
| `-l` (word, word) | mri_ca_register.cpp:2239 | same | `mri_ca_register -l init.m3z init.m3z -levels 2 -T small.lta small.mgh small.gca out.m3z` | refused | mri_ca_register: -l is not supported yet |
| `-j` (float) | mri_ca_register.cpp:2249 | same | `mri_ca_register -smooth 4 -ll 0.5 -dt 0.1 -tol 0.1 -momentum 0.5 -A 64 -min_avgs 2 -nsmall 2 -rthresh 0.2 -J 2 -K 10 -S 1.5 -max_grad 0.5 -T small.lta...` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.16 voxels on average, at most 3.31; 28432 vs 28432 bytes (decompressed) |
| `-a` (int) | mri_ca_register.cpp:2254 | same | `mri_ca_register -smooth 4 -ll 0.5 -dt 0.1 -tol 0.1 -momentum 0.5 -A 64 -min_avgs 2 -nsmall 2 -rthresh 0.2 -J 2 -K 10 -S 1.5 -max_grad 0.5 -T small.lta...` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.16 voxels on average, at most 3.31; 28432 vs 28432 bytes (decompressed) |
| `-z` (int) | mri_ca_register.cpp:2259 | same | `mri_ca_register -Z 0 -levels 2 -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.06 voxels on average, at most 2.05; 28432 vs 28432 bytes (decompressed) |
| `-f` (word) | mri_ca_register.cpp:2264 | same | `mri_ca_register -f ./pts.label -invert-and-save init.m3z inv.m3z` | same |  |
| `-x` (word) | mri_ca_register.cpp:2270 | same | `mri_ca_register -X init.m3z -levels 1 -n 1 -T small.lta small.mgh small.gca out.m3z` | refused | mri_ca_register: -X is not supported yet |
| `-k` (float) | mri_ca_register.cpp:2275 | same | `mri_ca_register -smooth 4 -ll 0.5 -dt 0.1 -tol 0.1 -momentum 0.5 -A 64 -min_avgs 2 -nsmall 2 -rthresh 0.2 -J 2 -K 10 -S 1.5 -max_grad 0.5 -T small.lta...` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.16 voxels on average, at most 3.31; 28432 vs 28432 bytes (decompressed) |
| `-t` (word) | mri_ca_register.cpp:2281 | same | `mri_ca_register -label 0 -T small.lta small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 1.01 voxels on average, at most 2.65; 28432 vs 28432 bytes (decompressed) |
| `-b` (float) | mri_ca_register.cpp:2294 | diagnostic |  | - |  |
| `-v` (int) | mri_ca_register.cpp:2299 | diagnostic |  | - |  |
| `-s` (float) | mri_ca_register.cpp:2303 | refused | the l_distance term is not ported yet (larmorx) (`mri_ca_register -dist 2 -area 3 -S 1.5 -likelihood 1 -levels 1 -n 2 -T small.lta small.mgh small.gca out.m3z`) | not asked |  |
| `-?` | mri_ca_register.cpp:2309 | same | `mri_ca_register -?` (prints and stops) | same |  |
| `-h` | mri_ca_register.cpp:2309 | same | `mri_ca_register -h` (prints and stops) | same |  |
| `-u` | mri_ca_register.cpp:2309 | same | `mri_ca_register -u` (prints and stops) | same |  |
| `-n` (int) | mri_ca_register.cpp:2315 | same | `mri_ca_register -levels 1 -n 1 -T small.lta small16.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 2.14 voxels on average, at most 3.42; 28432 vs 28432 bytes (decompressed) |
| `-w` (int) | mri_ca_register.cpp:2320 | diagnostic |  | - |  |
| `-p` (float) | mri_ca_register.cpp:2326 | same | `mri_ca_register -p 0.5 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |
| `-m` (float) | mri_ca_register.cpp:2332 | same | `mri_ca_register -m 0.5 small.mgh small.gca out.m3z` | near | cwd/out.m3z: 640 of 640 nodes moved, by 0.927 voxels on average, at most 2.31; 28432 vs 26816 bytes (decompressed) |

## Values (1 of 1)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| `-l identity.nofile` | mri_ca_register.cpp:738 | same | `mri_ca_register -l init.m3z identity.nofile -levels 2 -T small.lta small.mgh small.gca out.m3z` | refused | mri_ca_register: -l is not supported yet |
