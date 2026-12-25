# mri_robust_register, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_robust_register.cpp | same | `mri_robust_register --test 30 b16.mgz` | yes: `mri_robust_register --cost LS --powelltol 0.1 --mov T1.mgz --dst rawavg.mgz --lta reg.lta` |

## Options (68 of 68, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--version` | mri_robust_register.cpp:602 | same | `mri_robust_register --version` | yes |
| `-version` | mri_robust_register.cpp:602 | same | `mri_robust_register -version` | yes |
| `--all-info` | mri_robust_register.cpp:602 | same | `mri_robust_register --all-info` | yes: `mri_robust_register --all-info --test 30 b16.mgz` |
| `-all-info` | mri_robust_register.cpp:602 | same | `mri_robust_register -all-info` | yes: `mri_robust_register -all-info --test 30 b16.mgz` |
| `--mov` (word) | mri_robust_register.cpp:1852 | same | `mri_robust_register --mov b34.mgz --affine --test 3 b34.mgz --dst x` | yes: `mri_robust_register --cost LS --powelltol 0.1 --mov T1.mgz --dst rawavg.mgz --lta reg.lta` |
| `--m` (word) | mri_robust_register.cpp:1852 | same | `mri_robust_register --m b34.mgz --affine --test 3 b34.mgz --dst x` | yes |
| `--dst` (word) | mri_robust_register.cpp:1858 | same | `mri_robust_register --mov b34.mgz --affine --test 3 b34.mgz --dst x` | yes: `mri_robust_register --cost LS --powelltol 0.1 --mov T1.mgz --dst rawavg.mgz --lta reg.lta` |
| `--d` (word) | mri_robust_register.cpp:1858 | same | `mri_robust_register --mov b34.mgz --affine --test 3 b34.mgz --d x` | yes |
| `--lta` (word) | mri_robust_register.cpp:1864 | same | `mri_robust_register --mov small.mgz --dst dst.mgz --lta o.lta --sat 4` | yes: `mri_robust_register --cost LS --powelltol 0.1 --mov T1.mgz --dst rawavg.mgz --lta reg.lta` |
| `--vox2vox` | mri_robust_register.cpp:1870 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.dat --sat 8 --nosym --vox2vox` | yes |
| `--affine` | mri_robust_register.cpp:1875 | same | `mri_robust_register --mov b34.mgz --affine --test 3 b34.mgz --dst x` | yes |
| `--a` | mri_robust_register.cpp:1875 | same | `mri_robust_register --mov b34.mgz --a --test 3 b34.mgz --dst x` | yes |
| `--isoscale` | mri_robust_register.cpp:1880 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost mi --isoscale --transonly` | yes |
| `--initscaling` | mri_robust_register.cpp:1885 | same | `mri_robust_register --initscaling --test 30 b16.mgz` | yes |
| `--iscale` | mri_robust_register.cpp:1892 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --iscale` | yes: `mri_robust_register --satit --iscale --mov T1.mgz --dst rawavg.mgz --lta reg.lta` |
| `--i` | mri_robust_register.cpp:1892 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --i` | yes |
| `--iscaleonly` | mri_robust_register.cpp:1897 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --iscaleonly` | yes |
| `--transonly` | mri_robust_register.cpp:1909 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --transonly` | yes |
| `--transform` (word) | mri_robust_register.cpp:1914 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 4 --transform init.lta --verbose 2` | yes |
| `--ixform` (word) | mri_robust_register.cpp:1914 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 4 --ixform init.lta --verbose 2` | yes |
| `--initorient` | mri_robust_register.cpp:1921 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.xfm --sat 2 --initorient` | yes |
| `--noinit` | mri_robust_register.cpp:1926 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --noinit` | yes |
| `--leastsquares` | mri_robust_register.cpp:1931 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --leastsquares --epsit 0.5` | yes |
| `--cost` (word) | mri_robust_register.cpp:1937 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost tb` | yes: `mri_robust_register --cost LS --powelltol 0.1 --mov T1.mgz --dst rawavg.mgz --lta reg.lta` |
| `--entradius` (int) | mri_robust_register.cpp:1978 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost robent --sat 4 --entradius 1` | yes |
| `--radius` (int) | mri_robust_register.cpp:1978 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost robent --sat 4 --radius 1` | yes |
| `--entdst` (word) | mri_robust_register.cpp:1985 | same | `mri_robust_register --mov smov.mgz --dst dst.mgz --lta reg.lta --cost ROBENT --sat 4 --entmov em.mgz --entdst ed.mgz` | yes: `mri_robust_register --mov T1.mgz --dst rawavg.mgz --lta reg.lta --satit --iscale --cost ROBENT --entmov em.mgz --entdst ed.mgz` |
| `--entball` | mri_robust_register.cpp:1991 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost robent --sat 4 --entradius 2 --entball` | yes |
| `--entcorrection` | mri_robust_register.cpp:1997 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost robent --sat 4 --entradius 1 --entcorrection` | long: more than 120 s |
| `--entmov` (word) | mri_robust_register.cpp:2004 | same | `mri_robust_register --mov flatmov.mgz --dst flatdst.mgz --lta out.lta --cost ROBENT --sat 4 --entradius 2 --entmov e1.mgz` | yes: `mri_robust_register --mov T1.mgz --dst rawavg.mgz --lta reg.lta --satit --iscale --cost ROBENT --entmov em.mgz --entdst ed.mgz` |
| `--sobel` | mri_robust_register.cpp:2010 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --sobel` | yes |
| `--maxit` (int) | mri_robust_register.cpp:2016 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 8 --maxit 3` | yes |
| `--highit` (int) | mri_robust_register.cpp:2023 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 12 --iscale --highit 2` | yes |
| `--epsit` (float) | mri_robust_register.cpp:2030 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --leastsquares --epsit 0.5` | yes |
| `--nomulti` | mri_robust_register.cpp:2037 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost MI --nomulti` | yes |
| `--maxsize` (int) | mri_robust_register.cpp:2044 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 4 --wlimit 0.3 --highit 2 --minsize 8 --maxsize 32` | yes |
| `--minsize` (int) | mri_robust_register.cpp:2050 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 4 --wlimit 0.3 --highit 2 --minsize 8 --maxsize 32` | yes |
| `--sat` (float) | mri_robust_register.cpp:2056 | same | `mri_robust_register --mov small.mgz --dst dst.mgz --lta o.lta --sat 4` | yes |
| `--wlimit` (float) | mri_robust_register.cpp:2062 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.xfm --sat 8 --subsample 12 --wlimit 0.25` | yes |
| `--subsample` (int) | mri_robust_register.cpp:2068 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --subsample 8` | yes |
| `--satit` | mri_robust_register.cpp:2087 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit` | yes: `mri_robust_register --satit --iscale --mov T1.mgz --dst rawavg.mgz --lta reg.lta` |
| `--satest` | mri_robust_register.cpp:2101 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satest --conform --sat 4 --entball --entcorrection --entradius 2` | yes |
| `--powelltol` (float) | mri_robust_register.cpp:2107 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost LS --powelltol 0.001` | yes: `mri_robust_register --cost LS --powelltol 0.1 --mov T1.mgz --dst rawavg.mgz --lta reg.lta` |
| `--doubleprec` | mri_robust_register.cpp:2113 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 8 --doubleprec` | yes |
| `--debug` | mri_robust_register.cpp:2121 | diagnostic |  | - |
| `--verbose` (int) | mri_robust_register.cpp:2127 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --verbose 0` | yes |
| `--weights` (word) | mri_robust_register.cpp:2133 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 8 --weights w.mgz` | yes: `mri_robust_register --mov T1.mgz --dst rawavg.mgz --lta reg.lta --satit --iscale --mapmov mapmov.mgz --weights weights.mgz --halfmov halfmov.mgz --hal...` |
| `--warp` (word) | mri_robust_register.cpp:2140 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --warp mm.mgz` | yes |
| `--mapmov` (word) | mri_robust_register.cpp:2140 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --mapmov mm.mgz` | yes: `mri_robust_register --mov T1.mgz --dst rawavg.mgz --lta reg.lta --satit --iscale --mapmov mapmov.mgz --weights weights.mgz --halfmov halfmov.mgz --hal...` |
| `--mapmovhdr` (word) | mri_robust_register.cpp:2147 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --mapmovhdr mh.mgz` | yes |
| `--halfmov` (word) | mri_robust_register.cpp:2154 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 6 --nosym --halfmov h.mgz` | yes: `mri_robust_register --mov T1.mgz --dst rawavg.mgz --lta reg.lta --satit --iscale --mapmov mapmov.mgz --weights weights.mgz --halfmov halfmov.mgz --hal...` |
| `--halfdst` (word) | mri_robust_register.cpp:2160 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --halfmov hm.mgz --halfdst hd.mgz --halfweights hw.mgz --halfmovlta hm.lta --hal...` | yes: `mri_robust_register --mov T1.mgz --dst rawavg.mgz --lta reg.lta --satit --iscale --mapmov mapmov.mgz --weights weights.mgz --halfmov halfmov.mgz --hal...` |
| `--halfweights` (word) | mri_robust_register.cpp:2166 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.xfm --sat 12 --mapmov mm.mgz --halfmov hm.mgz --halfweights hw.mgz --halfdstlta hd.lta` | yes: `mri_robust_register --mov T1.mgz --dst rawavg.mgz --lta reg.lta --satit --iscale --mapmov mapmov.mgz --weights weights.mgz --halfmov halfmov.mgz --hal...` |
| `--halfmovlta` (word) | mri_robust_register.cpp:2173 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --vox2vox --halfmovlta hm.lta --halfdstlta hd.lta` | yes: `mri_robust_register --mov T1.mgz --dst rawavg.mgz --lta reg.lta --satit --iscale --mapmov mapmov.mgz --weights weights.mgz --halfmov halfmov.mgz --hal...` |
| `--halfdstlta` (word) | mri_robust_register.cpp:2180 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --vox2vox --halfmovlta hm.lta --halfdstlta hd.lta` | yes: `mri_robust_register --mov T1.mgz --dst rawavg.mgz --lta reg.lta --satit --iscale --mapmov mapmov.mgz --weights weights.mgz --halfmov halfmov.mgz --hal...` |
| `--maskmov` (word) | mri_robust_register.cpp:2187 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --maskmov mask.mgz` | yes |
| `--maskdst` (word) | mri_robust_register.cpp:2194 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost robent --sat 4 --entradius 2 --maskmov mask.mgz --maskdst mask.mgz --entdst e2.mg...` | yes: `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --cost robent --sat 4 --entradius 2 --maskmov mask.mgz --maskdst mask.mgz --entdst e2.mg...` |
| `--test` (int, word) | mri_robust_register.cpp:2201 | same | `mri_robust_register --test 30 b16.mgz` | yes |
| `--conform` | mri_robust_register.cpp:2209 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satest --conform --sat 4 --entball --entcorrection --entradius 2` | yes |
| `--floattype` | mri_robust_register.cpp:2216 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --floattype` | yes |
| `--oneminusw` | mri_robust_register.cpp:2223 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.xfm --satit --oneminusw` | yes |
| `--nosym` | mri_robust_register.cpp:2231 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --nosym` | yes |
| `--whitebgmov` | mri_robust_register.cpp:2238 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --whitebgmov --subsample 12` | yes |
| `--whitebgdst` | mri_robust_register.cpp:2245 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --whitebgmov --whitebgdst` | yes |
| `--uchar` | mri_robust_register.cpp:2252 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --uchar` | yes |
| `--iscaleout` (word) | mri_robust_register.cpp:2259 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --sat 4 --iscaleout i.txt` | yes |
| `--iscalein` (word) | mri_robust_register.cpp:2267 | same | `mri_robust_register --mov mov.mgz --dst dst.mgz --lta out.lta --satit --iscalein .` | yes |
| `--help` | mri_robust_register.cpp:2273 | same | `mri_robust_register --help` (prints and stops) | - |
| `--h` | mri_robust_register.cpp:2273 | same | `mri_robust_register --h` (prints and stops) | - |
