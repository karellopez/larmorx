# bbregister, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | bbregister | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | yes: `bbregister --s sub-01 --mov bold.nii.gz --t2 --6 --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost --init-reg coreg.lta` |

## Options (113 of 113, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-h` | bbregister:525 | same | `bbregister -h` (prints and stops) | - |
| `-u` | bbregister:525 | same | `bbregister -u` (prints and stops) | - |
| `-usage` | bbregister:525 | same | `bbregister -usage` (prints and stops) | - |
| `--usage` | bbregister:525 | same | `bbregister --usage` (prints and stops) | - |
| `-help` | bbregister:525 | same | `bbregister -help` (prints and stops) | - |
| `--help` | bbregister:525 | same | `bbregister --help` (prints and stops) | - |
| `--subject` (word) | bbregister:535 | same | `bbregister --init-reg reg.dat --subject a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | long |
| `--s` (word) | bbregister:535 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | yes: `bbregister --s sub-01 --mov bold.nii.gz --t2 --6 --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost --init-reg coreg.lta` |
| `--feat` (word) | bbregister:542 | same | `bbregister --init-reg reg.dat --s a --t2 --reg o.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --feat run.feat` | long |
| `--s-from-reg` (word) | bbregister:564 | same | `bbregister --s-from-reg reg.lta --mov func.mgz --t2 --reg out.dat --init-header --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--mov` (word) | bbregister:575 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | yes: `bbregister --s sub-01 --mov bold.nii.gz --t2 --6 --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost --init-reg coreg.lta` |
| `--fwhm` (word) | bbregister:584 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --fwhm 3` | long |
| `--int` (word) | bbregister:590 | same | `bbregister --init-header --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --int three.mgz` | long |
| `--vsm` (word) | bbregister:599 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --vsm vsm.mgz` | long |
| `--vsm-reg` (word) | bbregister:609 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --vsm vsm.mgz --vsm-pedir -1 --vsm-reg...` | long |
| `--vsm-pedir` (word) | bbregister:618 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --vsm vsm.mgz --vsm-pedir -1 --vsm-reg...` | long |
| `--vsm-mul` (word) | bbregister:629 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --vsm vsm.mgz --vsm-pedir -1 --vsm-reg...` | long |
| `--reg` (word) | bbregister:634 | same | `bbregister --s a --mov func.nii.gz --t2 --6 --init-header --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` | yes: `bbregister --s sub-01 --mov bold.nii.gz --t2 --6 --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost --init-reg coreg.lta` |
| `--fslmat` (word) | bbregister:639 | same | `bbregister --init-reg reg.dat --s a --mov func.mgh --t2 --reg o.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --fslmat o.mat` | long |
| `--lta` (word) | bbregister:644 | same | `bbregister --s a --mov func.nii.gz --t2 --6 --init-header --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` | yes: `bbregister --s sub-01 --mov bold.nii.gz --t2 --6 --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost --init-reg coreg.lta` |
| `--fsl-swap-trans` | bbregister:649 | same | `bbregister --fsl-swap-trans --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | long |
| `--init-coreg` | bbregister:653 | same | `bbregister --init-coreg --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--init-rr` | bbregister:662 | same | `bbregister --init-rr --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--init-fsl` | bbregister:671 | same | `bbregister --init-fsl --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--init-spm` | bbregister:680 | same | `bbregister --init-spm --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --spm-nii` | long |
| `--spm-nii` | bbregister:689 | same | `bbregister --init-spm --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --spm-nii` | long |
| `--regheader` | bbregister:693 | same | `bbregister --s a --mov func.nii.gz --t2 --6 --regheader --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` | long |
| `--reg-header` | bbregister:693 | same | `bbregister --s a --mov func.nii.gz --t2 --6 --reg-header --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` | long |
| `--init-header` | bbregister:693 | same | `bbregister --s a --mov func.nii.gz --t2 --6 --init-header --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` | yes: `bbregister --s sub-01 --mov bold.nii.gz --t2 --6 --init-header --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` |
| `--init-reg` (word) | bbregister:703 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | yes: `bbregister --s sub-01 --mov bold.nii.gz --t2 --6 --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost --init-reg coreg.lta` |
| `--no-coreg-ref-mask` | bbregister:717 | same | `bbregister --init-coreg --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --s m --no-coreg-ref-mask` | long |
| `--coreg-ref-mask` | bbregister:720 | same | `bbregister --coreg-ref-mask --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | long |
| `--init-reg-out` (word) | bbregister:724 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --init-reg-out first.dat` | long |
| `--slope1` (word) | bbregister:729 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --slope1 0.3 --slope2 0.7 --offset2 2` | long |
| `--slope2` (word) | bbregister:734 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --slope1 0.3 --slope2 0.7 --offset2 2` | long |
| `--offset2` (word) | bbregister:739 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --slope1 0.3 --slope2 0.7 --offset2 2` | long |
| `--initcost` (word) | bbregister:744 | same | `bbregister --s a --mov func.nii.gz --t2 --6 --init-header --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` | yes: `bbregister --s sub-01 --mov bold.nii.gz --t2 --6 --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost --init-reg coreg.lta` |
| `--abs` | bbregister:749 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --abs --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--bold` | bbregister:755 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --bold --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--dti` | bbregister:755 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --dti --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--T2` | bbregister:755 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --T2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--t2` | bbregister:755 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | yes: `bbregister --s sub-01 --mov bold.nii.gz --t2 --6 --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost --init-reg coreg.lta` |
| `--T1` | bbregister:762 | same | `bbregister --init-reg reg.dat --s a --mov t1.mgz --T1 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--t1` | bbregister:762 | same | `bbregister --init-reg reg.dat --s a --mov t1.mgz --t1 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--s-from-reg` (word) | bbregister:767 | same | `bbregister --s-from-reg reg.lta --mov func.mgz --t2 --reg out.dat --init-header --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--fsvol` (word) | bbregister:777 | same | `bbregister --init-reg reg.dat --s a --mov func.mgh --t2 --reg o.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --fsvol orig` | long |
| `--template-out` (word) | bbregister:782 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --template-out template.nii.gz` | long |
| `--frame` (word) | bbregister:787 | same | `bbregister --init-reg reg.dat --s a --mov three.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --frame 2` | long |
| `--mid-frame` | bbregister:792 | same | `bbregister --init-reg reg.dat --s a --mov three.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --mid-frame` | long |
| `--target-volume` (word) | bbregister:796 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --target-volume targ.mgz --lta out.lta` | long |
| `--lh-only` | bbregister:801 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --label part.label --lh-only` | long |
| `--rh-only` | bbregister:806 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --rms rms.txt --rh-only` | long |
| `--o` (word) | bbregister:811 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --o moved.mgz` | long |
| `--cost-fail` (word) | bbregister:816 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --cost-fail 1e-3` | long |
| `--brute1max` (word) | bbregister:821 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --brute1max 2 --brute1delta 2 --subsam...` | long |
| `--brute1delta` (word) | bbregister:826 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --brute1max 2 --brute1delta 2 --subsam...` | long |
| `--no-brute2` | bbregister:831 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --no-brute2 --no-save-cur-reg` | long |
| `--subsamp1` (word) | bbregister:835 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --brute1max 2 --brute1delta 2 --subsam...` | long |
| `--surf` (word) | bbregister:840 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --surf orig` | long |
| `--init-surf-cost` (word) | bbregister:845 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | long |
| `--init-surf-cost-only` | bbregister:850 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | long |
| `--surf-cost` (word) | bbregister:855 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --surf-cost cost --surf-con con` | long |
| `--surf-con` (word) | bbregister:860 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --surf-cost cost --surf-con con` | long |
| `--include-zero-voxels` | bbregister:865 | same | `bbregister --init-reg reg.dat --s a --mov hole.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --include-zero-voxels` | long |
| `--no-include-zero-voxels` | bbregister:868 | same | `bbregister --init-reg reg.dat --s a --mov hole.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --no-include-zero-voxels` | long |
| `--tol` (word) | bbregister:872 | same | `bbregister --init-reg reg.dat --s a --mov t1.mgz --T1 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--tolf` (word) | bbregister:879 | same | `bbregister --init-reg reg.dat --s a --mov func.mgh --t2 --reg o.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --tolf 0.01` | long |
| `--tol1d` (word) | bbregister:884 | same | `bbregister --init-reg reg.dat --s a --mov t1.mgz --T1 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--nmax` (word) | bbregister:889 | same | `bbregister --init-reg reg.dat --s a --mov t1.mgz --T1 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--gm-proj-frac` (word) | bbregister:894 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --gm-proj-frac 0.3 --wm-proj-abs 1.5` | long |
| `--gm-proj-abs` (word) | bbregister:900 | same | `bbregister --s a --mov func.nii.gz --t2 --init-coreg --6 --reg t2w.dat --lta t2w.lta --gm-proj-abs 2 --wm-proj-abs 1` | long |
| `--wm-proj-abs` (word) | bbregister:906 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --gm-proj-frac 0.3 --wm-proj-abs 1.5` | long |
| `--proj-abs` (word) | bbregister:911 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --proj-abs 1.2` | long |
| `--nsub` (word) | bbregister:919 | same | `bbregister --init-reg reg.dat --s a --mov t1.mgz --T1 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--subsamp` (word) | bbregister:919 | same | `bbregister --init-reg reg.dat --s a --mov t1.mgz --T1 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --subsamp 5` | long |
| `--6` | bbregister:925 | same | `bbregister --s a --mov func.nii.gz --t2 --6 --init-header --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` | yes: `bbregister --s sub-01 --mov bold.nii.gz --t2 --6 --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost --init-reg coreg.lta` |
| `--9` | bbregister:931 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --9` | long |
| `--12` | bbregister:936 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --12` | long |
| `--coreg-dof` (word) | bbregister:941 | same | `bbregister --init-coreg --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --coreg-dof 9` | long |
| `--no-pass1` | bbregister:946 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --no-pass1` | long |
| `--fsl-dof` (word) | bbregister:950 | same | `bbregister --init-reg reg.dat --s a --mov func.mgh --t2 --reg o.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --fsl-dof 9` | long |
| `--fsl-bet-mov` | bbregister:955 | same | `bbregister --fsl-bet-mov --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | long |
| `--no-fsl-bet-mov` | bbregister:958 | same | `bbregister --no-fsl-bet-mov --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | long |
| `--rms` (word) | bbregister:962 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --rms rms.txt` | long |
| `--rms0` (word) | bbregister:967 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --rms0 rms0.txt --no-pass1` | long |
| `--rand-init` (word) | bbregister:973 | same | `bbregister --init-reg reg.dat --s a --mov func.mgh --t2 --reg o.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --rand-init 1 [drawn from the clock: the...` | long |
| `--sd` (word) | bbregister:978 | same | `bbregister --sd sub --init-reg sd.dat --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` | long |
| `--nearest` | bbregister:983 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --nearest` | long |
| `--trilin` | bbregister:987 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --nearest --trilin` | long |
| `--trilinear` | bbregister:987 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --nearest --trilinear` | long |
| `--label` (word) | bbregister:992 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --label part.label --lh-only` | long |
| `--mask` (word, word) | bbregister:1001 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --mask lh.mask.mgh rh.mask.mgh` | long |
| `--epi-mask` | bbregister:1015 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only --epi-mask` | long |
| `--no-epi-mask` | bbregister:1018 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --epi-mask --no-epi-mask` | long |
| `--no-cortex-label` | bbregister:1022 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --epi-mask --no-cortex-label` | long |
| `--no-save-cur-reg` | bbregister:1026 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --no-brute2 --no-save-cur-reg` | long |
| `--init-best` | bbregister:1030 | same | `bbregister --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --init-best --init-best-coreg --init-best-header` | long |
| `--no-init-best` | bbregister:1039 | same | `bbregister --no-init-best --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | long |
| `--init-best-fsl` | bbregister:1042 | same | `bbregister --init-best-fsl --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | long |
| `--init-best-spm` | bbregister:1046 | same | `bbregister --init-best-spm --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | long |
| `--init-best-header` | bbregister:1049 | same | `bbregister --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --init-best --init-best-coreg --init-best-header` | long |
| `--init-best-rr` | bbregister:1052 | same | `bbregister --init-best-rr --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` | long |
| `--init-best-coreg` | bbregister:1055 | same | `bbregister --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --init-best --init-best-coreg --init-best-header` | long |
| `--threads` (word) | bbregister:1059 | same | `bbregister --init-coreg --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --threads 2` | long |
| `--nthreads` (word) | bbregister:1059 | same | `bbregister --init-coreg --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --nthreads 2` | long |
| `--tmp` (word) | bbregister:1067 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --tmp keep --cleanup` | long |
| `--tmpdir` (word) | bbregister:1067 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --tmpdir keep` | long |
| `--nocleanup` | bbregister:1074 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --nocleanup` | long |
| `--no-cleanup` | bbregister:1074 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --no-cleanup` | long |
| `--cleanup` | bbregister:1079 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --tmp keep --cleanup` | long |
| `--clean-up` | bbregister:1079 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --tmp keep --clean-up` | long |
| `--debug` | bbregister:1084 | diagnostic |  | - |
| `--nolog` | bbregister:1089 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --nolog` | long |
| `--version` | its help | same | `bbregister --version` | long |
