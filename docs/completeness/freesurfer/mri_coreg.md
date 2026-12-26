# mri_coreg, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_coreg.cpp | same | `mri_coreg --lrrev v.lta lr.lta` | yes: `mri_coreg --dof 6 --ftol 1.000000e-04 --linmintol 1.000000e-02 --lta o.lta --regdat o.dat --params p.txt --final-cost c.txt --mov sub-RS001_ses-1_task...` |

## Options (75 of 75, 4 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mri_coreg.cpp:230 | same | `mri_coreg -version` | yes: `mri_coreg -version --lrrev v.lta lr.lta` |
| `--all-info` | mri_coreg.cpp:230 | same | `mri_coreg --all-info` | yes: `mri_coreg --all-info --lrrev v.lta lr.lta` |
| `-all-info` | mri_coreg.cpp:230 | same | `mri_coreg -all-info` | yes: `mri_coreg -all-info --lrrev v.lta lr.lta` |
| `--help` | mri_coreg.cpp:575 | same | `mri_coreg --help` (prints and stops) | - |
| `--version` | mri_coreg.cpp:576 | same | `mri_coreg --version` | yes |
| `--debug` | mri_coreg.cpp:577 | diagnostic |  | - |
| `--checkopts` | mri_coreg.cpp:578 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --checkopts --nocheckopts --no-bf --nitersmax 1 --sep 4` | yes |
| `--nocheckopts` | mri_coreg.cpp:579 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --checkopts --nocheckopts --no-bf --nitersmax 1 --sep 4` | yes |
| `--init-cost-only` (word) | mri_coreg.cpp:580 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --init-cost-only init.txt` | yes |
| `--no-smooth` | mri_coreg.cpp:585 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --no-smooth` | yes |
| `--cras0` | mri_coreg.cpp:586 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --regheader --cras0` | yes |
| `--centroid` | mri_coreg.cpp:590 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --centroid --init-reg-save-only i.lta` | yes |
| `--no-cras0` | mri_coreg.cpp:594 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-cras0 --init-reg-save-only i.lta` | yes |
| `--ras2ras` | mri_coreg.cpp:595 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --ras2ras` | yes: `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --ras2ras` |
| `--regheader` | mri_coreg.cpp:596 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --regheader --cras0` | yes |
| `--conf-ref` | mri_coreg.cpp:597 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --conf-ref` | yes |
| `--bf` | mri_coreg.cpp:598 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --bf --bf-lim 4 --bf-nsamp 4` | yes |
| `--no-bf` | mri_coreg.cpp:599 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1` | yes: `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 2 --sep 4` |
| `--mov-oob` | mri_coreg.cpp:600 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 6 --mov-oob` | yes |
| `--no-mov-oob` | mri_coreg.cpp:601 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --no-mov-oob` | yes |
| `--rusage` (word) | mri_coreg.cpp:603 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --rusage ru.txt` | yes |
| `--seed` (int) | mri_coreg.cpp:608 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --seed 7` | yes |
| `--mov` (word) | mri_coreg.cpp:613 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --init-reg-save-only i.lta` | yes: `mri_coreg --dof 6 --ftol 1.000000e-04 --linmintol 1.000000e-02 --lta o.lta --regdat o.dat --params p.txt --final-cost c.txt --mov sub-RS001_ses-1_task...` |
| `--movout` (word) | mri_coreg.cpp:618 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --movout movout.mgz` | yes |
| `--mov-idither` (word) | mri_coreg.cpp:623 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --mov-idither dith.mgz` | yes |
| `--ref` (word) | mri_coreg.cpp:628 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --init-reg-save-only i.lta` | yes |
| `--targ` (word) | mri_coreg.cpp:628 | same | `mri_coreg --mov mov.mgz --targ ref.mgz --reg reg.lta --init-reg-save-only i.lta` | yes |
| `--ref-mask` (word) | mri_coreg.cpp:633 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --ref-mask seg.mgz` | yes |
| `--no-ref-mask` | mri_coreg.cpp:638 | same | `mri_coreg --mov mov.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --s bert --no-ref-mask` | yes |
| `--mov-mask` (word) | mri_coreg.cpp:639 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --mov-mask mmask.mgz` | yes |
| `--reg` (word) | mri_coreg.cpp:644 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --init-reg-save-only i.lta` | yes |
| `--lta` (word) | mri_coreg.cpp:644 | same | `mri_coreg --s sub-pixar008 --sd subjects --mov sub-pixar008_task-pixar_desc-coreg_boldref.nii.gz --lta registration.lta --dof 6 --sep 4 --ftol 1.00000...` | yes: `mri_coreg --dof 6 --ftol 1.000000e-04 --linmintol 1.000000e-02 --lta o.lta --regdat o.dat --params p.txt --final-cost c.txt --mov sub-RS001_ses-1_task...` |
| `--regdat` (word) | mri_coreg.cpp:649 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --regdat reg.dat` | yes: `mri_coreg --dof 6 --ftol 1.000000e-04 --linmintol 1.000000e-02 --lta o.lta --regdat o.dat --params p.txt --final-cost c.txt --mov sub-RS001_ses-1_task...` |
| `--params` (word) | mri_coreg.cpp:654 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --params par.txt --final-cost cost.txt` | yes: `mri_coreg --dof 6 --ftol 1.000000e-04 --linmintol 1.000000e-02 --lta o.lta --regdat o.dat --params p.txt --final-cost c.txt --mov sub-RS001_ses-1_task...` |
| `--final-cost` (word) | mri_coreg.cpp:659 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --params par.txt --final-cost cost.txt` | yes: `mri_coreg --dof 6 --ftol 1.000000e-04 --linmintol 1.000000e-02 --lta o.lta --regdat o.dat --params p.txt --final-cost c.txt --mov sub-RS001_ses-1_task...` |
| `--log-cost` (word) | mri_coreg.cpp:664 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --log-cost log.txt` | yes |
| `--s` (word) | mri_coreg.cpp:669 | same | `mri_coreg --s bert --par2mat 0 0 0 10 0 0 1 1 1 0 0 0 mov.mgz ref.mgz p.lta` | yes: `mri_coreg --dof 6 --ftol 1.000000e-04 --linmintol 1.000000e-02 --lta o.lta --regdat o.dat --params p.txt --final-cost c.txt --mov sub-RS001_ses-1_task...` |
| `--sd` (word) | mri_coreg.cpp:675 | same | `mri_coreg --mov mov.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --sd case-116 --s bert` | yes: `mri_coreg --mov mov.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --sd case-116 --s bert` |
| `-SDIR` (word) | mri_coreg.cpp:675 | same | `mri_coreg --mov mov.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 -SDIR case-116 --s bert` | yes: `mri_coreg --mov mov.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 -SDIR case-116 --s bert` |
| `--sat` (float) | mri_coreg.cpp:680 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --sat 100` | yes |
| `--dof` (int) | mri_coreg.cpp:685 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 2 --dof 12` | yes: `mri_coreg --dof 6 --ftol 1.000000e-04 --linmintol 1.000000e-02 --lta o.lta --regdat o.dat --params p.txt --final-cost c.txt --mov sub-RS001_ses-1_task...` |
| `--xztrans+yrot` | mri_coreg.cpp:691 | same | `mri_coreg --xztrans+yrot --lrrev v.lta lr.lta` | yes |
| `--2dz` | mri_coreg.cpp:691 | same | `mri_coreg --2dz --lrrev v.lta lr.lta` | yes |
| `--xytrans+zrot` | mri_coreg.cpp:695 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --xytrans+zrot --no-bf --nitersmax 1 --sep 4 --centroid --ras2ras` | yes |
| `--xytrans+zrot+xyscale+xyshear` | mri_coreg.cpp:699 | same | `mri_coreg --xytrans+zrot+xyscale+xyshear --lrrev v.lta lr.lta` | yes |
| `--zscale` | mri_coreg.cpp:703 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 2 --zscale` | yes: `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --zscale` |
| `--bf-lim` (float) | mri_coreg.cpp:707 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --bf-lim 2 --bf-nsamp 5 --nitersmax 1` | yes: `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --bf-lim 4 --bf-nsamp 3 --nitersmax 1 --sep 6` |
| `--bf-nsamp` (int) | mri_coreg.cpp:713 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --bf-lim 2 --bf-nsamp 5 --nitersmax 1` | yes: `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --bf-lim 4 --bf-nsamp 3 --nitersmax 1 --sep 6` |
| `--6` | mri_coreg.cpp:719 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --9 --6` | yes |
| `--9` | mri_coreg.cpp:720 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --9 --6` | yes |
| `--12` | mri_coreg.cpp:721 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --12` | yes |
| `--nitersmax` (int) | mri_coreg.cpp:722 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1` | yes: `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 2 --sep 4` |
| `--mat2par` (word) | mri_coreg.cpp:727 | same | `mri_coreg --mat2par v.lta` | yes |
| `--mat2par-vox` (word) | mri_coreg.cpp:727 | same | `mri_coreg --mat2par-vox a.lta` | yes |
| `--mat2rot` (word, word) | mri_coreg.cpp:742 | same | `mri_coreg --mat2rot a.lta rot.lta` | yes |
| `--par2mat` (float, word, word, word, word, word, word, word, word, word, word, word, word, word, word) | mri_coreg.cpp:752 | same | `mri_coreg --par2mat 1 x 3 4 5 6 1 1 1 0 0 0 mov.mgz ref.mgz p.lta` | yes |
| `--lrrev` (word, word) | mri_coreg.cpp:775 | same | `mri_coreg --lrrev v.lta lr.lta` | yes |
| `--landmarks` (word, word, word, word, word, word) | mri_coreg.cpp:846 | same | `mri_coreg --landmarks pairs.txt stvp TKR mov.mgz ref.mgz lm.lta lm.json` | yes |
| `--landmarks-2d` (word, word, word, word, word, word) | mri_coreg.cpp:846 | same | `mri_coreg --s bert --landmarks-2d pairs.txt stvp RAS mov.mgz ref.mgz lm.lta lm.json` | yes |
| `--rms` (float, word, word, word) | mri_coreg.cpp:867 | same | `mri_coreg --rms 50 rms.txt a.lta v.lta` | yes |
| `--ftol` (float) | mri_coreg.cpp:896 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --ftol 1e-4 --linmintol 1e-2` | yes: `mri_coreg --dof 6 --ftol 1.000000e-04 --linmintol 1.000000e-02 --lta o.lta --regdat o.dat --params p.txt --final-cost c.txt --mov sub-RS001_ses-1_task...` |
| `--linmintol` (float) | mri_coreg.cpp:901 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --ftol 1e-4 --linmintol 1e-2` | yes: `mri_coreg --dof 6 --ftol 1.000000e-04 --linmintol 1.000000e-02 --lta o.lta --regdat o.dat --params p.txt --final-cost c.txt --mov sub-RS001_ses-1_task...` |
| `--sep` (int) | mri_coreg.cpp:906 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 2 --sep 4` | yes: `mri_coreg --dof 6 --ftol 1.000000e-04 --linmintol 1.000000e-02 --lta o.lta --regdat o.dat --params p.txt --final-cost c.txt --mov sub-RS001_ses-1_task...` |
| `--ref-fwhm` (float) | mri_coreg.cpp:912 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --ref-fwhm 3` | yes |
| `--trans` (float, float, float) | mri_coreg.cpp:921 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --trans 1 2 3 --rot 4 5 6 --scale 1.1 1 0.9 --shear 0.1 0 0 --init-reg-save-only i.lta` | yes |
| `--rot` (float, float, float) | mri_coreg.cpp:929 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --trans 1 2 3 --rot 4 5 6 --scale 1.1 1 0.9 --shear 0.1 0 0 --init-reg-save-only i.lta` | yes |
| `--scale` (float, float, float) | mri_coreg.cpp:936 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --trans 1 2 3 --rot 4 5 6 --scale 1.1 1 0.9 --shear 0.1 0 0 --init-reg-save-only i.lta` | yes |
| `--shear` (float, float, float) | mri_coreg.cpp:943 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --trans 1 2 3 --rot 4 5 6 --scale 1.1 1 0.9 --shear 0.1 0 0 --init-reg-save-only i.lta` | yes |
| `--init-reg` (word) | mri_coreg.cpp:950 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --init-reg a.lta --init-reg-save-only i.lta` | yes |
| `--init-reg-save` (word) | mri_coreg.cpp:961 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --init-reg v.lta --init-reg-save i.lta` | yes |
| `--init-reg-save-only` (word) | mri_coreg.cpp:966 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --init-reg-save-only i.lta` | yes |
| `--no-coord-dither` | mri_coreg.cpp:972 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --no-coord-dither` | yes |
| `--no-intensity-dither` | mri_coreg.cpp:973 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --no-intensity-dither` | yes |
| `--no-dither` | mri_coreg.cpp:974 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --no-dither` | yes |
| `--threads` (int) | mri_coreg.cpp:978 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --threads 2` | yes |
| `--nthreads` (int) | mri_coreg.cpp:978 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --nthreads abc` | yes |
| `--diag` (int) | mri_coreg.cpp:987 | diagnostic |  | - |
| `--diag-show` | mri_coreg.cpp:992 | diagnostic |  | - |
| `--diag-verbose` | mri_coreg.cpp:993 | diagnostic |  | - |

## Values (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--rms nofile` | mri_coreg.cpp:888 | same | `mri_coreg --rms 50 nofile a.lta a.lta` | yes |
