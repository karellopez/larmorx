# mri_fwhm, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_fwhm.cpp | same | `mri_fwhm --soap one.mgz mask.mgz 3 o.mgz --i f.mgz` | yes: `mri_fwhm --i bold.nii.gz --auto-mask .2 --sum s.txt --ar1red r.mgz` |

## Options (63 of 63, 2 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mri_fwhm.cpp:343 | same | `mri_fwhm -version` | yes: `mri_fwhm -version --soap one.mgz mask.mgz 3 o.mgz --i f.mgz` |
| `--all-info` | mri_fwhm.cpp:343 | same | `mri_fwhm --all-info` | yes |
| `-all-info` | mri_fwhm.cpp:343 | same | `mri_fwhm -all-info` | yes |
| `--help` | mri_fwhm.cpp:768 | same | `mri_fwhm --help` (prints and stops) | - |
| `--version` | mri_fwhm.cpp:769 | same | `mri_fwhm --version` | yes |
| `--debug` | mri_fwhm.cpp:770 | diagnostic |  | - |
| `--checkopts` | mri_fwhm.cpp:771 | same | `mri_fwhm --i f.mgz --checkopts` | yes |
| `--nocheckopts` | mri_fwhm.cpp:772 | same | `mri_fwhm --checkopts --nocheckopts --i f.mgz` | yes |
| `--synth` | mri_fwhm.cpp:773 | same | `mri_fwhm --synth --i f.mgz --o o.mgz --sum s.txt` | yes |
| `--nosynth` | mri_fwhm.cpp:774 | same | `mri_fwhm --synth --nosynth --i f.mgz` | yes |
| `--mask-inv` | mri_fwhm.cpp:775 | same | `mri_fwhm --i f.mgz --mask mask.mgz --mask-inv --out-mask m.mgz --sum s.txt` | yes: `mri_fwhm --i half.mgz --auto-mask 0.0851 --mask-inv --fwhm 2.31 --ar1red red.mgz` |
| `--save-detrended` | mri_fwhm.cpp:776 | same | `mri_fwhm --i half.mgz --nframesmin 1 --o o.mgz --save-detrended --ar1red red.mgz` | yes |
| `--save-unmasked` | mri_fwhm.cpp:777 | same | `mri_fwhm --i one.mgz --o o.mgz --save-unmasked --so --dat one.dat` | yes |
| `--smooth-only` | mri_fwhm.cpp:778 | same | `mri_fwhm --smooth-only --fwhm 5 --i few.mgz --o few.mgz` | yes |
| `--so` | mri_fwhm.cpp:779 | same | `mri_fwhm --so --i few.mgz --o o.mgz` | yes: `mri_fwhm --so --fwhm 5 --i bold.nii.gz --o o.nii.gz` |
| `--sqr` | mri_fwhm.cpp:780 | same | `mri_fwhm --i half.mgz --sqr --ar1red red.mgz --fwhmvol vol.mgz` | yes |
| `--ispm` | mri_fwhm.cpp:781 | same | `mri_fwhm --ispm --soap one.mgz mask.mgz 3 o.mgz --i f.mgz` | yes |
| `--ar2` | mri_fwhm.cpp:782 | same | `mri_fwhm --i f.mgz --ar2 --ar1 a.mgz` | yes |
| `--gdiag` | mri_fwhm.cpp:783 | diagnostic |  | - |
| `--inorm` | mri_fwhm.cpp:784 | same | `mri_fwhm --inorm --i f.mgz --o o.mgz` | yes |
| `--i` (word) | mri_fwhm.cpp:785 | same | `mri_fwhm --soap one.mgz mask.mgz 3 o.mgz --i f.mgz` | yes: `mri_fwhm --i bold.nii.gz --auto-mask .2 --sum s.txt --ar1red r.mgz` |
| `--mask` (word) | mri_fwhm.cpp:789 | same | `mri_fwhm --i white.mgz --mask thin.mgz --arN 4 n.mgz` | refused: exit 1: ERROR: dimension mismatch between mask and input |
| `--mask-thresh` (float) | mri_fwhm.cpp:793 | same | `mri_fwhm --i f.mgz --mask part.mgz --mask-thresh 0.9 --out-mask m.mgz --sum s.txt` | yes: `mri_fwhm --i few.mgz --mask twomask.mgz --mask-thresh 0.45 --fwhmc 4.84 --o o.mgz --so --fwhmvolmn vol.dat` |
| `--auto-mask` (float) | mri_fwhm.cpp:797 | same | `mri_fwhm --i bold.nii.gz --auto-mask .2 --sum s.txt --ar1red r.mgz` | yes: `mri_fwhm --i bold.nii.gz --auto-mask .2 --sum s.txt --ar1red r.mgz` |
| `--out-mask` (word) | mri_fwhm.cpp:802 | same | `mri_fwhm --i f.mgz --mask twomask.mgz --out-mask m.mgz` | yes: `mri_fwhm --i white.mgz --nframesmin 1 --auto-mask 0.492 --out-mask m.mgz --gstd 1.37` |
| `--sum` (word) | mri_fwhm.cpp:806 | same | `mri_fwhm --i white.mgz --g2 0.822 12.6 --detrend 2 --sum sum.txt` | yes: `mri_fwhm --i bold.nii.gz --auto-mask .2 --sum s.txt --ar1red r.mgz` |
| `--dat` (word) | mri_fwhm.cpp:810 | same | `mri_fwhm --i white.mgz --to-gstd 2.5 --dat d.txt` | yes: `mri_fwhm --i bold.nii.gz --auto-mask .2 --fwhm 5 --o o.nii.gz --detrend 2 --dat d.txt` |
| `--fwhm` (float) | mri_fwhm.cpp:815 | same | `mri_fwhm --i few.mgz --sum2 s2.txt --fwhm 3` | yes: `mri_fwhm --so --fwhm 5 --i bold.nii.gz --o o.nii.gz` |
| `--mb-rad` (float, float) | mri_fwhm.cpp:821 | same | `mri_fwhm --so --mb-rad 0 30 --i one.mgz --o o.mgz` | yes: `mri_fwhm --so --mb-rad 2 20 --i f.mgz --o o.mgz` |
| `--mb-tan` (float, float) | mri_fwhm.cpp:831 | same | `mri_fwhm --mb-tan 2 20 --i f.mgz --o o.mgz` | yes |
| `--median` (int) | mri_fwhm.cpp:841 | same | `mri_fwhm --so --median 3 --i slice.mgz --o o.mgz` | yes |
| `--fwhmc` (float) | mri_fwhm.cpp:847 | same | `mri_fwhm --i slice.mgz --fwhmc 3.51 --ar1 ar1.mgz --dat one.dat` | yes |
| `--fwhmr` (float) | mri_fwhm.cpp:852 | same | `mri_fwhm --i one.mgz --nframesmin 1 --fwhmr 4.63 --fwhmdat mean.dat --dat one.dat` | yes |
| `--fwhms` (float) | mri_fwhm.cpp:858 | same | `mri_fwhm --i f.mgz --fwhmc 4 --fwhms 7 --o o.mgz --dat d.txt` | yes |
| `--fwhmf` (float) | mri_fwhm.cpp:864 | same | `mri_fwhm --i nan.mgz --fwhmf 4000 --o o.mgz` | yes |
| `--gstd` (float) | mri_fwhm.cpp:870 | same | `mri_fwhm --i f.mgz --gstd 2 --o o.mgz --dat d.txt` | yes |
| `--to-fwhm` (float) | mri_fwhm.cpp:875 | same | `mri_fwhm --i white.mgz --to-fwhm 6 --to-fwhm-tol .05 --o o.mgz --dat d.txt` | yes |
| `--to-gstd` (float) | mri_fwhm.cpp:879 | same | `mri_fwhm --i white.mgz --to-gstd 2.5 --dat d.txt` | yes |
| `--to-fwhm-tol` (float) | mri_fwhm.cpp:884 | same | `mri_fwhm --i white.mgz --to-fwhm 6 --to-fwhm-tol .05 --o o.mgz --dat d.txt` | yes |
| `--to-fwhm-nmax` (int) | mri_fwhm.cpp:888 | same | `mri_fwhm --i half.mgz --auto-mask 0.119 --to-fwhm 7.97 --to-fwhm-tol 0.47 --to-fwhm-nmax 0 --o o.mgz` | yes |
| `--to-fwhm-file` (word) | mri_fwhm.cpp:892 | same | `mri_fwhm --i f.mgz --mask mask.mgz --to-fwhm 9 --to-fwhm-file to.txt --o o.mgz --ar1 ar1.mgz --ar1red red.mgz --fwhmvol vol.mgz --fwhmvolmn vol.dat --...` | refused: exit 1: ERROR: dimension mismatch between mask and input |
| `--nerode` (int) | mri_fwhm.cpp:896 | same | `mri_fwhm --i f.mgz --mask twomask.mgz --nerode 1 --fwhmvol vol.mgz` | yes: `mri_fwhm --i short.mgz --nframesmin 1 --auto-mask 0.83 --nerode 1 --fwhmr 4.64 --ar1 ar1.mgz --fwhmvol vol.mgz` |
| `--nframesmin` (int) | mri_fwhm.cpp:900 | same | `mri_fwhm --i one.mgz --nframesmin 1 --ar1 ar1.mgz --fwhmvolmn vol.dat` | yes: `mri_fwhm --i s/mri/brainmask.mgz --nframesmin 1 --auto-mask .1 --fwhm 3 --o out.mgz --ar1red r.mgz --dat d.txt` |
| `--synth-frames` (int) | mri_fwhm.cpp:905 | same | `mri_fwhm --i slice.mgz --synth-frames 10 --fwhmdat mean.dat --sum sum.txt` | yes |
| `--g2` (float, float) | mri_fwhm.cpp:911 | same | `mri_fwhm --i white.mgz --g2 0.822 12.6 --detrend 2 --sum sum.txt` | yes |
| `--g2c` (float, float) | mri_fwhm.cpp:926 | same | `mri_fwhm --i f.mgz --fwhm 4 --g2c .7 12 --g2r .5 9 --g2s 1 3 --o o.mgz` | yes |
| `--g2r` (float, float) | mri_fwhm.cpp:937 | same | `mri_fwhm --i white.mgz --nframesmin 1 --g2r 0.813 7.44 --ar1 ar1.mgz --sum sum.txt` | yes |
| `--g2s` (float, float) | mri_fwhm.cpp:948 | same | `mri_fwhm --i white.mgz --nframesmin 1 --g2s 0.069 11.4 --o o.mgz --fwhmvol vol.mgz --sum sum.txt` | yes |
| `--seed` (int) | mri_fwhm.cpp:959 | same | `mri_fwhm --seed 54 --i f.mgz --fwhm 5 --o o.mgz` | yes |
| `--tr` (float) | mri_fwhm.cpp:964 | same | `mri_fwhm --i f.mgz --fwhmf 3 --tr 0 --o o.mgz` | yes |
| `--o` (word) | mri_fwhm.cpp:969 | same | `mri_fwhm --so --i few.mgz --o o.mgz` | yes: `mri_fwhm --so --fwhm 5 --i bold.nii.gz --o o.nii.gz` |
| `--ar1` (word) | mri_fwhm.cpp:974 | same | `mri_fwhm --i short.mgz --ar1 ar1.mgz --fwhmdat mean.dat` | yes |
| `--ar1red` (word) | mri_fwhm.cpp:979 | same | `mri_fwhm --i white.mgz --mask thin.mgz --ar1red red.mgz --dat one.dat` | yes: `mri_fwhm --i bold.nii.gz --auto-mask .2 --sum s.txt --ar1red r.mgz` |
| `--fwhmvol` (word) | mri_fwhm.cpp:984 | same | `mri_fwhm --i few.mgz --nframesmin 1 --detrend 2 --fwhmvol vol.mgz` | yes |
| `--fwhmvolmn` (word) | mri_fwhm.cpp:989 | same | `mri_fwhm --i one.mgz --nframesmin 1 --ar1 ar1.mgz --fwhmvolmn vol.dat` | yes |
| `--fwhmdat` (word) | mri_fwhm.cpp:994 | same | `mri_fwhm --i short.mgz --ar1 ar1.mgz --fwhmdat mean.dat` | yes |
| `--arN` (int, word) | mri_fwhm.cpp:999 | same | `mri_fwhm --i f.mgz --arN 0 n.mgz` | yes |
| `--sum2` (word) | mri_fwhm.cpp:1005 | same | `mri_fwhm --i f.mgz --sum2 s2.txt` | yes |
| `--X` (word) | mri_fwhm.cpp:1009 | same | `mri_fwhm --i half.mgz --nframesmin 1 --auto-mask 1.06 --g2r 0.513 9.61 --X x.mat --fwhmvolmn vol.dat` | yes |
| `--detrend` (int) | mri_fwhm.cpp:1019 | same | `mri_fwhm --i white.mgz --g2 0.822 12.6 --detrend 2 --sum sum.txt` | yes: `mri_fwhm --i bold.nii.gz --auto-mask .2 --fwhm 5 --o o.nii.gz --detrend 2 --dat d.txt` |
| `--in_nspmzeropad` (int) | mri_fwhm.cpp:1027 | same | `mri_fwhm --in_nspmzeropad 1 --soap one.mgz mask.mgz 3 o.mgz --i f.mgz` | yes |
| `--threads` (int) | mri_fwhm.cpp:1033 | same | `mri_fwhm --threads 2 --i f.mgz --nthreads 1 --fwhm 4 --dat d.txt` | yes |
| `--nthreads` (int) | mri_fwhm.cpp:1033 | same | `mri_fwhm --threads 2 --i f.mgz --nthreads 1 --fwhm 4 --dat d.txt` | yes |
| `--soap` (int, word, word, word) | mri_fwhm.cpp:1042 | same | `mri_fwhm --soap one.mgz mask.mgz 3 o.mgz --i f.mgz` | yes |
| `--save-detended` | its help | help only | exit 255: ERROR: Option --save-detended unknown (`mri_fwhm --save-detended`) | - |
