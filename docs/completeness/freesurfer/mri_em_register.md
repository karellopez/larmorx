# mri_em_register, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| the call without the options below | mri_em_register.cpp | same | `mri_em_register -scales 0 h.mgh a.gca o.lta` | yes: `mri_em_register -s 1 -uns 3 -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta` | same |  |

## Options (80 of 80, 5 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `--version` | mri_em_register.cpp:246 | same | `mri_em_register --version` | long | same |  |
| `-version` | mri_em_register.cpp:246 | same | `mri_em_register -version` | long | same |  |
| `--all-info` | mri_em_register.cpp:246 | same | `mri_em_register --all-info` | long | same |  |
| `-all-info` | mri_em_register.cpp:246 | same | `mri_em_register -all-info` | long | same |  |
| `-dist` (float) | mri_em_register.cpp:1666 | same | `mri_em_register -steps 2 -nscales 2 -dist 2 h.mgh a.gca o.lta` | long | same |  |
| `-distance` (float) | mri_em_register.cpp:1666 | same | `mri_em_register -steps 2 -nscales 2 -distance 2 h.mgh a.gca o.lta` | long | same |  |
| `--help` | mri_em_register.cpp:1673 | same | `mri_em_register --help` (prints and stops) | - | same |  |
| `--usage` | mri_em_register.cpp:1673 | same | `mri_em_register --usage` (prints and stops) | - | same |  |
| `-nomap` | mri_em_register.cpp:1678 | same | `mri_em_register -s 1 -nomap flash25.mgz atlas_flash.gca out.lta` | long | near | the same files, other messages |
| `-bigvent` | mri_em_register.cpp:1683 | same | `mri_em_register -steps 2 -bigvent h.mgh a.gca o.lta` | long | refused | mri_em_register: -bigvent is not supported yet |
| `-var` | mri_em_register.cpp:1689 | same | `mri_em_register -s 1 -var in.mgz atlas.gca out.lta` | long | refused | mri_em_register: -var is not supported yet |
| `-lscale` (int, float) | mri_em_register.cpp:1694 | same | `mri_em_register -steps 3 -lscale 2 0.9 -lscale 3 1.3 h.mgh a.gca o.lta` | long | same |  |
| `-clamp` (float) | mri_em_register.cpp:1705 | same | `mri_em_register -s 1 -clamp 3 in.mgz atlas.gca out.lta` | long | same |  |
| `-robust` | mri_em_register.cpp:1712 | same | `mri_em_register -steps 3 -robust -rigid h.mgh a.gca o.lta` | long | refused | mri_em_register: -robust is not supported yet |
| `-flash` | mri_em_register.cpp:1716 | same | `mri_em_register -steps 2 -flash e1.mgh np.gca o.lta` | long | refused | mri_em_register: -flash is not supported yet |
| `-max_angle` (float) | mri_em_register.cpp:1721 | same | `mri_em_register -s 1 -b 0.75 -max_angle 10 inf.mgz atlas.gca out.lta` | long | same |  |
| `-max_scale` (float) | mri_em_register.cpp:1728 | same | `mri_em_register -s 1 -max_scale 0.05 in.mgz atlas.gca out.lta` | long | same |  |
| `-lh` | mri_em_register.cpp:1735 | same | `mri_em_register -s 1 -lh in.mgz atlas.gca out.lta` | long | near | the same files, other messages |
| `-rh` | mri_em_register.cpp:1740 | same | `mri_em_register -s 1 -rh in.mgz atlas.gca out.lta` [FreeSurfer's result now; its stored one was another] | long | near | cwd/out.lta: 3 of 30 lines differ, numbers by at most 1.19209e-07; the first, line 9: '1.140396237373352e+00 9.107857197523117e-02 1.1548522 |
| `-exvivo` | mri_em_register.cpp:1745 | same | `mri_em_register -exvivo -scales 0 -t i.lta h.mgh n.gca o.lta` | long | fails | assuming input is ex vivo image with unknown conditional distributions |
| `-baby` | mri_em_register.cpp:1750 | same | `mri_em_register -s 1 -baby in.mgz atlas.gca out.lta` | long | refused | mri_em_register: -baby is not supported yet |
| `-insert` (int, int, int, int, int, int) | mri_em_register.cpp:1755 | same | `mri_em_register -s 1 -insert 17 90 16 16 16 1 in.mgz atlas_mrf.gca out.lta` | long | refused | mri_em_register: -insert is not supported yet |
| `-t2mask` (float, word) | mri_em_register.cpp:1778 | dead | given without `-amask`, always a crash (FS-616); both end alike: `mri_em_register -t2mask @vol@ 10 -scales 0 h.mgh a.gca o.lta` | - | - |  |
| `-amask` (float, word, word) | mri_em_register.cpp:1786 | same | `mri_em_register -s 1 -amask aseg.mgz t2.mgz 150 in.mgz atlas.gca out.lta` | long | refused | mri_em_register: -amask is not supported yet |
| `-threads` (int) | mri_em_register.cpp:1795 | same | `mri_em_register -threads 1 -scales 0 h.mgh a.gca o.lta` | long | same |  |
| `-mask` (word) | mri_em_register.cpp:1806 | same | `mri_em_register -s 1 -t ident.lta -mask mask.mgz in.mgz atlas.gca out.lta` | yes: `mri_em_register -s 1 -uns 3 -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta` | same |  |
| `-skull` | mri_em_register.cpp:1812 | same | `mri_em_register -s 1 -skull in.mgz atlas.gca out.lta` | yes: `mri_em_register -skull nu.mgz RB_all_withskull_2020_01_02.gca transforms/t.lta` | same |  |
| `-rusage` (word) | mri_em_register.cpp:1819 | same | `mri_em_register -rusage ru.dat -scales 0 h.mgh a.gca o.lta` | long | same |  |
| `-nocerebellum` | mri_em_register.cpp:1825 | same | `mri_em_register -s 1 -nocerebellum inf.mgz atlas.gca out.lta` | long | same |  |
| `-rigid` | mri_em_register.cpp:1830 | same | `mri_em_register -steps 3 -rigid h.mgh a.gca o.lta` | long | same |  |
| `-uns` (int) | mri_em_register.cpp:1835 | same | `mri_em_register -s 1 -uns 3 in.mgz atlas.gca out.lta` | yes: `mri_em_register -s 1 -uns 3 -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta` | same |  |
| `-vent_spacing` (int) | mri_em_register.cpp:1841 | same | `mri_em_register -steps 2 -vent_spacing 6 h.mgh a.gca o.lta` | long | refused | mri_em_register: -vent_spacing is not supported yet |
| `-diag` (word) | mri_em_register.cpp:1848 | diagnostic |  | - | - |  |
| `-debug_voxel` (int, int, int) | mri_em_register.cpp:1859 | diagnostic |  | - | - |  |
| `-debug_label` (int) | mri_em_register.cpp:1867 | diagnostic |  | - | - |  |
| `-tr` (float) | mri_em_register.cpp:1875 | same | `mri_em_register -steps 2 -tr 30 -te 5 -alpha 20 e1.mgh nq.gca o.lta` | long | near | cwd/o.lta: 3 of 30 lines differ, numbers by at most 13.9594; the first, line 9: '9.963467717170715e-01 5.395699292421341e-02 -2.085779309272 |
| `-te` (float) | mri_em_register.cpp:1881 | same | `mri_em_register -steps 2 -tr 30 -te 5 -alpha 20 e1.mgh nq.gca o.lta` | long | near | cwd/o.lta: 3 of 30 lines differ, numbers by at most 13.9594; the first, line 9: '9.963467717170715e-01 5.395699292421341e-02 -2.085779309272 |
| `-alpha` (float) | mri_em_register.cpp:1887 | same | `mri_em_register -steps 2 -tr 30 -te 5 -alpha 20 e1.mgh nq.gca o.lta` | long | near | cwd/o.lta: 3 of 30 lines differ, numbers by at most 13.9594; the first, line 9: '9.963467717170715e-01 5.395699292421341e-02 -2.085779309272 |
| `-example` (word, word) | mri_em_register.cpp:1893 | same | `mri_em_register -s 1 -example in.mgz aseg.mgz in.mgz atlas.gca out.lta` | long | refused | mri_em_register: -example is not supported yet |
| `-samples` (word) | mri_em_register.cpp:1902 | dead | always a crash (FS-1387); both end alike: `mri_em_register -samples samples.mgz -scales 0 h.mgh a.gca o.lta` | - | - |  |
| `-fsamples` (word) | mri_em_register.cpp:1908 | same | `mri_em_register -s 1 -fsamples fs.mgz in.mgz atlas.gca out.lta` | long | refused | mri_em_register: -fsamples is not supported yet |
| `-isamples` (word) | mri_em_register.cpp:1908 | same | `mri_em_register -steps 2 -isamples fs.mgz f.mgh a.gca o.lta` | long | refused | mri_em_register: -isamples is not supported yet |
| `-nsamples` (word) | mri_em_register.cpp:1915 | same | `mri_em_register -steps 2 -nsamples ns.mgh h.mgh a.gca o.lta` | long | refused | mri_em_register: -nsamples is not supported yet |
| `-contrast` | mri_em_register.cpp:1923 | same | `mri_em_register -contrast -scales 0 h.mgh a.gca o.lta` | long | refused | mri_em_register: -contrast is no longer supported |
| `-renorm` (word) | mri_em_register.cpp:1928 | same | `mri_em_register -s 1 -renorm fsh in.mgz atlas.gca out.lta` | long | refused | mri_em_register: -renorm is not supported yet |
| `-renormalize` (word) | mri_em_register.cpp:1928 | same | `mri_em_register -steps 2 -renormalize rbad.txt h.mgh a.gca o.lta` | long | refused | mri_em_register: -renormalize is not supported yet |
| `-flash_parms` (word) | mri_em_register.cpp:1935 | same | `mri_em_register -s 1 -flash_parms tissue_bad.txt flash20.mgz atlas.gca out.lta` | long | refused | mri_em_register: -flash_parms is not supported yet |
| `-transonly` | mri_em_register.cpp:1942 | same | `mri_em_register -transonly -scales 0 h.mgh a.gca o.lta` | long | same |  |
| `-write_mean` (word) | mri_em_register.cpp:1947 | same | `mri_em_register -s 1 -write_mean mean.mgz in.mgz atlas.gca out.lta` | long | refused | mri_em_register: -write_mean is not supported yet |
| `-prior` (float) | mri_em_register.cpp:1953 | same | `mri_em_register -steps 3 -prior 0.8 h.mgh a.gca o.lta` | long | same |  |
| `-spacing` (int) | mri_em_register.cpp:1959 | same | `mri_em_register -steps 2 -spacing 16 h.mgh a.gca o.lta` | long | same |  |
| `-scales` (int) | mri_em_register.cpp:1965 | same | `mri_em_register -scales 0 h.mgh a.gca o.lta` | long | same |  |
| `-nscales` (int) | mri_em_register.cpp:1971 | same | `mri_em_register -steps 1 -nscales 1 h.mgh a.gca o.lta` | long | same |  |
| `-novar` | mri_em_register.cpp:1977 | same | `mri_em_register -s 1 -novar flash25.mgz atlas_flash.gca out.lta` | long | near | cwd/out.lta: 4 of 30 lines differ, numbers by at most 6; the first, line 6: 'mean = 18.0000 15.0000 22.0000' vs 'mean = 16.0000 16 |
| `-dt` (float) | mri_em_register.cpp:1982 | same | `mri_em_register -steps 3 -n 7 -dt 1e-4 -m 0.5 h.mgh a.gca o.lta` | long | same |  |
| `-tol` (float) | mri_em_register.cpp:1988 | same | `mri_em_register -steps 3 -tol 0.01 h.mgh a.gca o.lta` | long | same |  |
| `-center` | mri_em_register.cpp:1994 | same | `mri_em_register -center -scales 0 h.mgh a.gca o.lta` | long | same |  |
| `-noscale` | mri_em_register.cpp:1999 | same | `mri_em_register -s 1 -noscale -t ident.lta inf.mgz atlas.gca out.lta` | long | near | the same files, other messages |
| `-noiscale` | mri_em_register.cpp:2004 | same | `mri_em_register -steps 3 -noiscale h.mgh a.gca o.lta` | long | same |  |
| `-iscale` (float) | mri_em_register.cpp:2009 | same | `mri_em_register -s 1 -clamp 3 -iscale 1.2 in.mgz atlas.gca out.lta` | long | same |  |
| `-num` (int) | mri_em_register.cpp:2016 | same | `mri_em_register -num 1 -scales 0 h.mgh a.gca o.lta` | long | same |  |
| `-area` (float) | mri_em_register.cpp:2022 | same | `mri_em_register -steps 2 -nscales 2 -area 1.5 h.mgh a.gca o.lta` | long | same |  |
| `-nlarea` (float) | mri_em_register.cpp:2028 | same | `mri_em_register -steps 2 -nscales 2 -nlarea 2 h.mgh a.gca o.lta` | long | same |  |
| `-levels` (int) | mri_em_register.cpp:2034 | same | `mri_em_register -levels 1 -scales 0 h.mgh a.gca o.lta` | long | same |  |
| `-intensity` (float) | mri_em_register.cpp:2040 | same | `mri_em_register -steps 2 -nscales 2 -intensity 3 -skull h.mgh a.gca o.lta` | long | same |  |
| `-corr` (float) | mri_em_register.cpp:2040 | same | `mri_em_register -steps 2 -nscales 2 -corr 3 -skull h.mgh a.gca o.lta` | long | same |  |
| `-reduce` (int) | mri_em_register.cpp:2046 | same | `mri_em_register -reduce 1 -scales 0 h.mgh a.gca o.lta` | long | same |  |
| `-norm` (word) | mri_em_register.cpp:2059 | same | `mri_em_register -s 1 -norm norm.mgz in.mgz atlas.gca out.lta` | long | refused | mri_em_register: -norm is not supported yet |
| `-trans` (float) | mri_em_register.cpp:2065 | same | `mri_em_register -s 1 -trans 10 in.mgz atlas.gca out.lta` | long | same |  |
| `-steps` (int) | mri_em_register.cpp:2071 | same | `mri_em_register -steps 2 fr.mgh a.gca o.lta` | long | near | cwd/o.lta: 1 of 30 lines differ, numbers by at most 37; the first, line 6: 'mean = 28.0000 35.0000 31.0000' vs 'mean = 28.0000 35. |
| `-l` (word, word) | mri_em_register.cpp:2079 | same | `mri_em_register -s 1 -l init.lta reg.lta in.mgz atlas.gca out.lta` | long | same |  |
| `-f` (word) | mri_em_register.cpp:2110 | same | `mri_em_register -steps 2 -norm n.mgh -f cp.dat h.mgh a.gca o.lta` | long | refused | mri_em_register: -norm is not supported yet |
| `-d` (float, float, float) | mri_em_register.cpp:2116 | same | `mri_em_register -steps 2 -d 1 0 0 h.mgh fr.mgh v.gca o.lta` | long | refused | mri_em_register: -d is not supported yet |
| `-r` (float, float, float) | mri_em_register.cpp:2122 | same | `mri_em_register -s 1 -r 0 3 0 -trans 10 in.mgz atlas.gca out.lta` | long | refused | mri_em_register: -r is not supported yet |
| `-t` (word) | mri_em_register.cpp:2128 | same | `mri_em_register -s 1 -t init.lta in.mgz atlas.gca out.lta` | long | same |  |
| `-b` (float) | mri_em_register.cpp:2155 | same | `mri_em_register -s 1 -b 1.5 in.mgz atlas.gca out.lta` | long | same |  |
| `-v` (int) | mri_em_register.cpp:2160 | diagnostic |  | - | - |  |
| `-s` (int) | mri_em_register.cpp:2164 | same | `mri_em_register -s 1 in.mgz atlas.gca out.lta` | yes: `mri_em_register -s 1 -uns 3 -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta` | same |  |
| `-?` | mri_em_register.cpp:2177 | same | `mri_em_register -?` (prints and stops) | - | same |  |
| `-h` | mri_em_register.cpp:2177 | same | `mri_em_register -h` (prints and stops) | - | same |  |
| `-u` | mri_em_register.cpp:2177 | same | `mri_em_register -u` (prints and stops) | - | same |  |
| `-n` (int) | mri_em_register.cpp:2183 | same | `mri_em_register -steps 3 -n 7 -dt 1e-4 -m 0.5 h.mgh a.gca o.lta` | long | same |  |
| `-w` (int) | mri_em_register.cpp:2188 | diagnostic |  | - | - |  |
| `-p` (float) | mri_em_register.cpp:2194 | same | `mri_em_register -p 0.5 -scales 0 h.mgh a.gca o.lta` | long | same |  |
| `-m` (float) | mri_em_register.cpp:2200 | same | `mri_em_register -steps 3 -n 7 -dt 1e-4 -m 0.5 h.mgh a.gca o.lta` | long | same |  |
