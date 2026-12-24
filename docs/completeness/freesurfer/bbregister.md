# bbregister, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | bbregister | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |

## Options (102 of 104)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--subject` (word) | bbregister:535 | same | `bbregister --init-reg reg.dat --subject a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--s` (word) | bbregister:535 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--feat` (word) | bbregister:542 | not shown | it needs FSL's installation (`FSLDIR`) (exit 1: ERROR: cannot find ./a/mri/brainmask (`bbregister --init-reg reg.dat --s a --t2 --reg o.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --feat run.feat`)) |
| `--s-from-reg` (word) | bbregister:564 | same | `bbregister --s-from-reg reg.lta --mov func.mgz --t2 --reg out.dat --init-header --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--mov` (word) | bbregister:575 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--fwhm` (word) | bbregister:584 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --fwhm 3` |
| `--int` (word) | bbregister:590 | same | `bbregister --init-header --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --int three.mgz` |
| `--vsm` (word) | bbregister:599 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --vsm vsm.mgz` |
| `--vsm-reg` (word) | bbregister:609 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --vsm vsm.mgz --vsm-pedir -1 --vsm-reg...` |
| `--vsm-pedir` (word) | bbregister:618 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --vsm vsm.mgz --vsm-pedir -1 --vsm-reg...` |
| `--vsm-mul` (word) | bbregister:629 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --vsm vsm.mgz --vsm-pedir -1 --vsm-reg...` |
| `--reg` (word) | bbregister:634 | same | `bbregister --s a --mov func.nii.gz --t2 --6 --init-header --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` |
| `--fslmat` (word) | bbregister:639 | same | `bbregister --init-reg reg.dat --s a --mov func.mgh --t2 --reg o.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --fslmat o.mat` |
| `--lta` (word) | bbregister:644 | same | `bbregister --s a --mov func.nii.gz --t2 --6 --init-header --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` |
| `--fsl-swap-trans` | bbregister:649 | same | `bbregister --fsl-swap-trans --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--init-coreg` | bbregister:653 | same | `bbregister --init-coreg --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--init-rr` | bbregister:662 | same | `bbregister --init-rr --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--init-fsl` | bbregister:671 | same | `bbregister --init-fsl --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--init-spm` | bbregister:680 | same | `bbregister --init-spm --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --spm-nii` |
| `--spm-nii` | bbregister:689 | same | `bbregister --init-spm --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --spm-nii` |
| `--regheader` | bbregister:693 | same | `bbregister --s a --mov func.nii.gz --t2 --6 --regheader --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` |
| `--reg-header` | bbregister:693 | same | `bbregister --s a --mov func.nii.gz --t2 --6 --reg-header --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` |
| `--init-header` | bbregister:693 | same | `bbregister --s a --mov func.nii.gz --t2 --6 --init-header --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` |
| `--init-reg` (word) | bbregister:703 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--no-coreg-ref-mask` | bbregister:717 | same | `bbregister --init-coreg --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --s m --no-coreg-ref-mask` |
| `--coreg-ref-mask` | bbregister:720 | same | `bbregister --coreg-ref-mask --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--init-reg-out` (word) | bbregister:724 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --init-reg-out first.dat` |
| `--slope1` (word) | bbregister:729 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --slope1 0.3 --slope2 0.7 --offset2 2` |
| `--slope2` (word) | bbregister:734 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --slope1 0.3 --slope2 0.7 --offset2 2` |
| `--offset2` (word) | bbregister:739 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --slope1 0.3 --slope2 0.7 --offset2 2` |
| `--initcost` (word) | bbregister:744 | same | `bbregister --s a --mov func.nii.gz --t2 --6 --init-header --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` |
| `--abs` | bbregister:749 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --abs --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--bold` | bbregister:755 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --bold --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--dti` | bbregister:755 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --dti --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--T2` | bbregister:755 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --T2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--t2` | bbregister:755 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--T1` | bbregister:762 | same | `bbregister --init-reg reg.dat --s a --mov t1.mgz --T1 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--t1` | bbregister:762 | same | `bbregister --init-reg reg.dat --s a --mov t1.mgz --t1 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--s-from-reg` (word) | bbregister:767 | same | `bbregister --s-from-reg reg.lta --mov func.mgz --t2 --reg out.dat --init-header --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--fsvol` (word) | bbregister:777 | same | `bbregister --init-reg reg.dat --s a --mov func.mgh --t2 --reg o.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --fsvol orig` |
| `--template-out` (word) | bbregister:782 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --template-out template.nii.gz` |
| `--frame` (word) | bbregister:787 | same | `bbregister --init-reg reg.dat --s a --mov three.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --frame 2` |
| `--mid-frame` | bbregister:792 | same | `bbregister --init-reg reg.dat --s a --mov three.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --mid-frame` |
| `--lh-only` | bbregister:801 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --label part.label --lh-only` |
| `--rh-only` | bbregister:806 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --rms rms.txt --rh-only` |
| `--o` (word) | bbregister:811 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --o moved.mgz` |
| `--cost-fail` (word) | bbregister:816 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --cost-fail 1e-3` |
| `--brute1max` (word) | bbregister:821 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --brute1max 2 --brute1delta 2 --subsam...` |
| `--brute1delta` (word) | bbregister:826 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --brute1max 2 --brute1delta 2 --subsam...` |
| `--no-brute2` | bbregister:831 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --no-brute2 --no-save-cur-reg` |
| `--subsamp1` (word) | bbregister:835 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --brute1max 2 --brute1delta 2 --subsam...` |
| `--surf` (word) | bbregister:840 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --surf orig` |
| `--init-surf-cost` (word) | bbregister:845 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--init-surf-cost-only` | bbregister:850 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--surf-cost` (word) | bbregister:855 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --surf-cost cost --surf-con con` |
| `--surf-con` (word) | bbregister:860 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --surf-cost cost --surf-con con` |
| `--include-zero-voxels` | bbregister:865 | same | `bbregister --init-reg reg.dat --s a --mov hole.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --include-zero-voxels` |
| `--no-include-zero-voxels` | bbregister:868 | same | `bbregister --init-reg reg.dat --s a --mov hole.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --no-include-zero-voxels` |
| `--tol` (word) | bbregister:872 | same | `bbregister --init-reg reg.dat --s a --mov t1.mgz --T1 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--tolf` (word) | bbregister:879 | same | `bbregister --init-reg reg.dat --s a --mov func.mgh --t2 --reg o.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --tolf 0.01` |
| `--tol1d` (word) | bbregister:884 | same | `bbregister --init-reg reg.dat --s a --mov t1.mgz --T1 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--nmax` (word) | bbregister:889 | same | `bbregister --init-reg reg.dat --s a --mov t1.mgz --T1 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--gm-proj-frac` (word) | bbregister:894 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --gm-proj-frac 0.3 --wm-proj-abs 1.5` |
| `--gm-proj-abs` (word) | bbregister:900 | same | `bbregister --s a --mov func.nii.gz --t2 --init-coreg --6 --reg t2w.dat --lta t2w.lta --gm-proj-abs 2 --wm-proj-abs 1` |
| `--wm-proj-abs` (word) | bbregister:906 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --gm-proj-frac 0.3 --wm-proj-abs 1.5` |
| `--proj-abs` (word) | bbregister:911 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --proj-abs 1.2` |
| `--nsub` (word) | bbregister:919 | same | `bbregister --init-reg reg.dat --s a --mov t1.mgz --T1 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--subsamp` (word) | bbregister:919 | same | `bbregister --init-reg reg.dat --s a --mov t1.mgz --T1 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --subsamp 5` |
| `--6` | bbregister:925 | same | `bbregister --s a --mov func.nii.gz --t2 --6 --init-header --reg bbregister.dat --lta bbregister.lta --initcost bbregister.initcost` |
| `--9` | bbregister:931 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --9` |
| `--12` | bbregister:936 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --12` |
| `--coreg-dof` (word) | bbregister:941 | same | `bbregister --init-coreg --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --coreg-dof 9` |
| `--no-pass1` | bbregister:946 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --no-pass1` |
| `--fsl-dof` (word) | bbregister:950 | same | `bbregister --init-reg reg.dat --s a --mov func.mgh --t2 --reg o.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --fsl-dof 9` |
| `--fsl-bet-mov` | bbregister:955 | same | `bbregister --fsl-bet-mov --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--no-fsl-bet-mov` | bbregister:958 | same | `bbregister --no-fsl-bet-mov --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--rms` (word) | bbregister:962 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --rms rms.txt` |
| `--rms0` (word) | bbregister:967 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --rms0 rms0.txt --no-pass1` |
| `--rand-init` (word) | bbregister:973 | same | `bbregister --init-reg reg.dat --s a --mov func.mgh --t2 --reg o.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --rand-init 1 [drawn from the clock: the...` |
| `--sd` (word) | bbregister:978 | same | `bbregister --sd sub --init-reg sd.dat --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5` |
| `--nearest` | bbregister:983 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --nearest` |
| `--trilin` | bbregister:987 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --nearest --trilin` |
| `--trilinear` | bbregister:987 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --nearest --trilinear` |
| `--label` (word) | bbregister:992 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --label part.label --lh-only` |
| `--mask` (word, word) | bbregister:1001 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --mask lh.mask.mgh rh.mask.mgh` |
| `--epi-mask` | bbregister:1015 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only --epi-mask` |
| `--no-epi-mask` | bbregister:1018 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --epi-mask --no-epi-mask` |
| `--no-cortex-label` | bbregister:1022 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --epi-mask --no-cortex-label` |
| `--no-save-cur-reg` | bbregister:1026 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --no-brute2 --no-save-cur-reg` |
| `--init-best` | bbregister:1030 | same | `bbregister --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --init-best --init-best-coreg --init-best-header` |
| `--no-init-best` | bbregister:1039 | same | `bbregister --no-init-best --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--init-best-fsl` | bbregister:1042 | same | `bbregister --init-best-fsl --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--init-best-spm` | bbregister:1046 | same | `bbregister --init-best-spm --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--init-best-header` | bbregister:1049 | same | `bbregister --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --init-best --init-best-coreg --init-best-header` |
| `--init-best-rr` | bbregister:1052 | same | `bbregister --init-best-rr --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only` |
| `--init-best-coreg` | bbregister:1055 | same | `bbregister --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --init-best --init-best-coreg --init-best-header` |
| `--tmp` (word) | bbregister:1067 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --tmp keep --cleanup` |
| `--tmpdir` (word) | bbregister:1067 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --tmpdir keep` |
| `--nocleanup` | bbregister:1074 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --nocleanup` |
| `--no-cleanup` | bbregister:1074 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --no-cleanup` |
| `--cleanup` | bbregister:1079 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --tmp keep --cleanup` |
| `--clean-up` | bbregister:1079 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --tmp keep --clean-up` |
| `--debug` | bbregister:1084 | differs | standard error, line 1: ['set echo = 1 ;'], larmorx [] (`bbregister --debug --init-reg reg.dat --s a --mov func.mgz --t2 --init-surf-cost cost0 --init-surf-cost-only`) |
| `--nolog` | bbregister:1089 | same | `bbregister --init-reg reg.dat --s a --mov func.mgz --t2 --reg out.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5 --nolog` |
