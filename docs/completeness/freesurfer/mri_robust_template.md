# mri_robust_template, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_robust_template.cpp | same | `mri_robust_template --mov d2a.mgz d2b.mgz --template tp.mgz --satit --inittp 1` |

## Options (50 of 50)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--mov` | mri_robust_template.cpp:439 | same | `mri_robust_template --mov d2a.mgz d2b.mgz --template tp.mgz --satit --inittp 1` |
| `--template` (word) | mri_robust_template.cpp:462 | same | `mri_robust_template --mov d2a.mgz d2b.mgz --template tp.mgz --satit --inittp 1` |
| `--lta` | mri_robust_template.cpp:469 | same | `mri_robust_template --mov t1.mgz t3.mgz --template tp.mgz --satit --inittp 2 --lta a1.lta a2.lta --mapmov w1.mgz w2.mgz` |
| `--masks` | mri_robust_template.cpp:485 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --fixtp --inittp 1 --masks mask1.mgz mask2.mgz` |
| `--iscaleout` | mri_robust_template.cpp:501 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --inittp 1 --iscaleonly --iscaleout i1.txt i2.txt` |
| `--iscalein` | mri_robust_template.cpp:518 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --noit --ixforms identity.nofile identity.nofile --iscalein sempty.txt xd --iscale` |
| `--ixforms` | mri_robust_template.cpp:533 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --noit --ixforms identity.nofile identity.nofile` |
| `--average` (int) | mri_robust_template.cpp:550 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --fixtp --inittp 1 --average 0` |
| `--vox2vox` | mri_robust_template.cpp:557 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.nii.gz --satit --inittp 2 --noit --vox2vox` |
| `--affine` | mri_robust_template.cpp:562 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --inittp 1 --affine` |
| `--a` | mri_robust_template.cpp:562 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --inittp 1 --a` |
| `--iscale` | mri_robust_template.cpp:567 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --inittp 1 --iscale` |
| `--i` | mri_robust_template.cpp:567 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --inittp 1 --i` |
| `--transonly` | mri_robust_template.cpp:572 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.nii.gz --sat 8 --seed 5 --noit --transonly` |
| `--iscaleonly` | mri_robust_template.cpp:577 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --inittp 0 --iscaleonly` |
| `--nomulti` | mri_robust_template.cpp:585 | same | `mri_robust_template --mov t1.nii.gz t2.nii.gz --template tp.mgz --affine --sat 4.685 --seed 32 --noit --nomulti` |
| `--leastsquares` | mri_robust_template.cpp:590 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --sat 6 --fixtp --inittp 1 --leastsquares --weights w1.mgz w2.mgz` |
| `--l` | mri_robust_template.cpp:590 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --sat 6 --fixtp --inittp 1 --l --weights w1.mgz w2.mgz` |
| `--maxit` (int) | mri_robust_template.cpp:596 | same | `mri_robust_template --mov t1.mgz t2.mgz t3.mgz --template tp.mgz --sat 4 --inittp 0 --maxit 2 --iscaleonly` |
| `--highit` (int) | mri_robust_template.cpp:603 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --fixtp --inittp 1 --highit 1` |
| `--epsit` (float) | mri_robust_template.cpp:610 | same | `mri_robust_template --mov t1.mgz t2.mgz t3.mgz --template tp.mgz --satit --inittp 1 --maxit 2 --epsit 0.5` |
| `--pairmaxit` (int) | mri_robust_template.cpp:617 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --seed 33 --noit --highit 2 --pairmaxit 3` |
| `--pairepsit` (float) | mri_robust_template.cpp:624 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --fixtp --inittp 1 --pairmaxit 2 --pairepsit 0.1 --maxit -1 --epsit 0` |
| `--sat` (float) | mri_robust_template.cpp:631 | same | `mri_robust_template --mov e1.mgz e2.mgz --template tp.mgz --sat 4 --noit --ixforms identity.nofile identity.nofile` |
| `--subsample` (int) | mri_robust_template.cpp:637 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --fixtp --inittp 1 --subsample 8` |
| `--debug` | mri_robust_template.cpp:651 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --inittp 1 --debug` |
| `--noit` | mri_robust_template.cpp:657 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --noit --ixforms identity.nofile identity.nofile` |
| `--fixtp` | mri_robust_template.cpp:663 | same | `mri_robust_template --mov t1.mgz fl.mgz --template tp.mgz --satit --inittp 2 --fixtp` |
| `--allow-diff-vox-size` | mri_robust_template.cpp:669 | same | `mri_robust_template --mov t1.mgz an.mgz --template tp.mgz --satit --inittp 1 --allow-diff-vox-size` |
| `--satit` | mri_robust_template.cpp:675 | same | `mri_robust_template --mov d2a.mgz d2b.mgz --template tp.mgz --satit --inittp 1` |
| `--doubleprec` | mri_robust_template.cpp:681 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --sat 4.685 --fixtp --inittp 1 --doubleprec` |
| `--weights` | mri_robust_template.cpp:689 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --fixtp --inittp 1 --weights w1.mgz w2.mgz` |
| `--warp` | mri_robust_template.cpp:705 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --fixtp --inittp 1 --warp w1.mgz w2.mgz --mapmovhdr h1.mgz h2.mgz` |
| `--mapmov` | mri_robust_template.cpp:705 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --fixtp --inittp 1 --mapmov w1.mgz w2.mgz` |
| `--mapmovhdr` | mri_robust_template.cpp:721 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --fixtp --inittp 1 --mapmovhdr h1.mgz nodir/h2.mgz` |
| `--test` (int, word) | mri_robust_template.cpp:736 | same | `mri_robust_template --test 30 t1.mgz --mov t1.mgz t2.mgz --template tp.mgz --satit --seed 7` |
| `--conform` (word) | mri_robust_template.cpp:744 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --fixtp --inittp 1 --conform c.mgz` |
| `--floattype` | mri_robust_template.cpp:757 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --fixtp --inittp 1 --floattype` |
| `--finalnearest` | mri_robust_template.cpp:764 | same | `mri_robust_template --mov t1.mgz t2.mgz t3.mgz --template tp.nii --sat 8 --seed 7 --noit --finalnearest` |
| `--inittp` (int) | mri_robust_template.cpp:772 | same | `mri_robust_template --mov d2a.mgz d2b.mgz --template tp.mgz --satit --inittp 1` |
| `--oneminusw` | mri_robust_template.cpp:788 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.nii.gz --satit --inittp 2 --noit --subsample 12 --mapmov w1.mgz w2.mgz --weights wt1.mgz wt2.mgz...` |
| `--seed` (int) | mri_robust_template.cpp:796 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --seed 7` |
| `--cras` | mri_robust_template.cpp:802 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --inittp 1 --cras` |
| `--help` | mri_robust_template.cpp:808 | same | `mri_robust_template --help` |
| `--usage` | mri_robust_template.cpp:808 | same | `mri_robust_template --usage` |
| `--h` | mri_robust_template.cpp:808 | same | `mri_robust_template --h` |
| `--u` | mri_robust_template.cpp:808 | same | `mri_robust_template --u` |
| `--res-thresh` (float) | mri_robust_template.cpp:814 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --fixtp --inittp 1 --res-thresh 0.5` |
| `--frobnorm-thresh` (float) | mri_robust_template.cpp:820 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --inittp 1 --frobnorm-thresh 0.00000001` |
| `--threads` (int) | mri_robust_template.cpp:826 | same | `mri_robust_template --mov t1.mgz t2.mgz --template tp.mgz --satit --fixtp --inittp 1 --threads 1` |
