# mri_robust_register, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_robust_register.cpp | same | `mri_robust_register --test 30 b16.mgz` |

## Options (65 of 65)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--mov` (word) | mri_robust_register.cpp:1852 | same | `mri_robust_register --mov b34.mgz --affine --test 3 b34.mgz --dst x` |
| `--m` (word) | mri_robust_register.cpp:1852 | same | `mri_robust_register --m b34.mgz --affine --test 3 b34.mgz --dst x` |
| `--dst` (word) | mri_robust_register.cpp:1858 | same | `mri_robust_register --mov b34.mgz --affine --test 3 b34.mgz --dst x` |
| `--d` (word) | mri_robust_register.cpp:1858 | same | `mri_robust_register --mov b34.mgz --affine --test 3 b34.mgz --d x` |
| `--lta` (word) | mri_robust_register.cpp:1864 | same | `mri_robust_register --mov small.mgz --dst dst.mgz --lta o.lta --sat 4` |
| `--vox2vox` | mri_robust_register.cpp:1870 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.dat --sat 8 --nosym --vox2vox` |
| `--affine` | mri_robust_register.cpp:1875 | same | `mri_robust_register --mov b34.mgz --affine --test 3 b34.mgz --dst x` |
| `--a` | mri_robust_register.cpp:1875 | same | `mri_robust_register --mov b34.mgz --a --test 3 b34.mgz --dst x` |
| `--isoscale` | mri_robust_register.cpp:1880 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost mi --isoscale --transonly` |
| `--initscaling` | mri_robust_register.cpp:1885 | same | `mri_robust_register --initscaling --test 30 b16.mgz` |
| `--iscale` | mri_robust_register.cpp:1892 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --iscale` |
| `--i` | mri_robust_register.cpp:1892 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --i` |
| `--iscaleonly` | mri_robust_register.cpp:1897 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --iscaleonly` |
| `--transonly` | mri_robust_register.cpp:1909 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --transonly` |
| `--transform` (word) | mri_robust_register.cpp:1914 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 4 --transform init.lta --verbose 2` |
| `--ixform` (word) | mri_robust_register.cpp:1914 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 4 --ixform init.lta --verbose 2` |
| `--initorient` | mri_robust_register.cpp:1921 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.xfm --sat 2 --initorient` |
| `--noinit` | mri_robust_register.cpp:1926 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --noinit` |
| `--leastsquares` | mri_robust_register.cpp:1931 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --leastsquares --epsit 0.5` |
| `--cost` (word) | mri_robust_register.cpp:1937 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost tb` |
| `--entradius` (int) | mri_robust_register.cpp:1978 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost robent --sat 4 --entradius 1` |
| `--radius` (int) | mri_robust_register.cpp:1978 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost robent --sat 4 --radius 1` |
| `--entdst` (word) | mri_robust_register.cpp:1985 | same | `mri_robust_register --mov smov.mgz --dst dst.mgz --lta reg.lta --cost ROBENT --sat 4 --entmov em.mgz --entdst ed.mgz` |
| `--entball` | mri_robust_register.cpp:1991 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost robent --sat 4 --entradius 2 --entball` |
| `--entcorrection` | mri_robust_register.cpp:1997 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost robent --sat 4 --entradius 1 --entcorrection` |
| `--entmov` (word) | mri_robust_register.cpp:2004 | same | `mri_robust_register --mov flatmov.mgz --dst flatdst.mgz --lta out.lta --cost ROBENT --sat 4 --entradius 2 --entmov e1.mgz` |
| `--sobel` | mri_robust_register.cpp:2010 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --sobel` |
| `--maxit` (int) | mri_robust_register.cpp:2016 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 8 --maxit 3` |
| `--highit` (int) | mri_robust_register.cpp:2023 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 12 --iscale --highit 2` |
| `--epsit` (float) | mri_robust_register.cpp:2030 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --leastsquares --epsit 0.5` |
| `--nomulti` | mri_robust_register.cpp:2037 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost MI --nomulti` |
| `--maxsize` (int) | mri_robust_register.cpp:2044 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 4 --wlimit 0.3 --highit 2 --minsize 8 --maxsize 32` |
| `--minsize` (int) | mri_robust_register.cpp:2050 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 4 --wlimit 0.3 --highit 2 --minsize 8 --maxsize 32` |
| `--sat` (float) | mri_robust_register.cpp:2056 | same | `mri_robust_register --mov small.mgz --dst dst.mgz --lta o.lta --sat 4` |
| `--wlimit` (float) | mri_robust_register.cpp:2062 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.xfm --sat 8 --subsample 12 --wlimit 0.25` |
| `--subsample` (int) | mri_robust_register.cpp:2068 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --subsample 8` |
| `--satit` | mri_robust_register.cpp:2087 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit` |
| `--satest` | mri_robust_register.cpp:2101 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satest --conform --sat 4 --entball --entcorrection --entradius 2` |
| `--powelltol` (float) | mri_robust_register.cpp:2107 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost LS --powelltol 0.001` |
| `--doubleprec` | mri_robust_register.cpp:2113 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 8 --doubleprec` |
| `--debug` | mri_robust_register.cpp:2121 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost tb --debug` |
| `--verbose` (int) | mri_robust_register.cpp:2127 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --verbose 0` |
| `--weights` (word) | mri_robust_register.cpp:2133 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 8 --weights w.mgz` |
| `--warp` (word) | mri_robust_register.cpp:2140 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --warp mm.mgz` |
| `--mapmov` (word) | mri_robust_register.cpp:2140 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --mapmov mm.mgz` |
| `--mapmovhdr` (word) | mri_robust_register.cpp:2147 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --mapmovhdr mh.mgz` |
| `--halfmov` (word) | mri_robust_register.cpp:2154 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 6 --nosym --halfmov h.mgz` |
| `--halfdst` (word) | mri_robust_register.cpp:2160 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --halfmov hm.mgz --halfdst hd.mgz --halfweights hw.mgz --halfmovlta hm.lta --hal...` |
| `--halfweights` (word) | mri_robust_register.cpp:2166 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.xfm --sat 12 --mapmov mm.mgz --halfmov hm.mgz --halfweights hw.mgz --halfdstlta hd.lta` |
| `--halfmovlta` (word) | mri_robust_register.cpp:2173 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --vox2vox --halfmovlta hm.lta --halfdstlta hd.lta` |
| `--halfdstlta` (word) | mri_robust_register.cpp:2180 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --vox2vox --halfmovlta hm.lta --halfdstlta hd.lta` |
| `--maskmov` (word) | mri_robust_register.cpp:2187 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --maskmov mask.mgz` |
| `--maskdst` (word) | mri_robust_register.cpp:2194 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost robent --sat 4 --entradius 2 --maskmov mask.mgz --maskdst mask.mgz --entdst e2.mg...` |
| `--test` (int, word) | mri_robust_register.cpp:2201 | same | `mri_robust_register --test 30 b16.mgz` |
| `--conform` | mri_robust_register.cpp:2209 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satest --conform --sat 4 --entball --entcorrection --entradius 2` |
| `--floattype` | mri_robust_register.cpp:2216 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --floattype` |
| `--oneminusw` | mri_robust_register.cpp:2223 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.xfm --satit --oneminusw` |
| `--nosym` | mri_robust_register.cpp:2231 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --nosym` |
| `--whitebgmov` | mri_robust_register.cpp:2238 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --whitebgmov --subsample 12` |
| `--whitebgdst` | mri_robust_register.cpp:2245 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --whitebgmov --whitebgdst` |
| `--uchar` | mri_robust_register.cpp:2252 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --uchar` |
| `--iscaleout` (word) | mri_robust_register.cpp:2259 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 4 --iscaleout i.txt` |
| `--iscalein` (word) | mri_robust_register.cpp:2267 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --iscalein .` |
| `--help` | mri_robust_register.cpp:2273 | same | `mri_robust_register --help` (prints and stops) |
| `--h` | mri_robust_register.cpp:2273 | same | `mri_robust_register --h` (prints and stops) |
