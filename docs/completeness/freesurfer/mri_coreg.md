# mri_coreg, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_coreg.cpp | same | `mri_coreg --lrrev v.lta lr.lta` |

## Options (73 of 73, 3 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mri_coreg.cpp:575 | same | `mri_coreg --help` (prints and stops) |
| `--version` | mri_coreg.cpp:576 | same | `mri_coreg --version` |
| `--debug` | mri_coreg.cpp:577 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --debug` |
| `--checkopts` | mri_coreg.cpp:578 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --checkopts --nocheckopts --no-bf --nitersmax 1 --sep 4` |
| `--nocheckopts` | mri_coreg.cpp:579 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --checkopts --nocheckopts --no-bf --nitersmax 1 --sep 4` |
| `--init-cost-only` (word) | mri_coreg.cpp:580 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --init-cost-only init.txt` |
| `--no-smooth` | mri_coreg.cpp:585 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --no-smooth` |
| `--cras0` | mri_coreg.cpp:586 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --regheader --cras0` |
| `--centroid` | mri_coreg.cpp:590 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --centroid --init-reg-save-only i.lta` |
| `--no-cras0` | mri_coreg.cpp:594 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-cras0 --init-reg-save-only i.lta` |
| `--ras2ras` | mri_coreg.cpp:595 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --ras2ras` |
| `--regheader` | mri_coreg.cpp:596 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --regheader --cras0` |
| `--conf-ref` | mri_coreg.cpp:597 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --conf-ref` |
| `--bf` | mri_coreg.cpp:598 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --bf --bf-lim 4 --bf-nsamp 4` |
| `--no-bf` | mri_coreg.cpp:599 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1` |
| `--mov-oob` | mri_coreg.cpp:600 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 6 --mov-oob` |
| `--no-mov-oob` | mri_coreg.cpp:601 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --no-mov-oob` |
| `--rusage` (word) | mri_coreg.cpp:603 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --rusage ru.txt` |
| `--seed` (int) | mri_coreg.cpp:608 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --seed 7` |
| `--mov` (word) | mri_coreg.cpp:613 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --init-reg-save-only i.lta` |
| `--movout` (word) | mri_coreg.cpp:618 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --movout movout.mgz` |
| `--mov-idither` (word) | mri_coreg.cpp:623 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --mov-idither dith.mgz` |
| `--ref` (word) | mri_coreg.cpp:628 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --init-reg-save-only i.lta` |
| `--targ` (word) | mri_coreg.cpp:628 | same | `mri_coreg --mov mov.mgz --targ ref.mgz --reg reg.lta --init-reg-save-only i.lta` |
| `--ref-mask` (word) | mri_coreg.cpp:633 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --ref-mask seg.mgz` |
| `--no-ref-mask` | mri_coreg.cpp:638 | same | `mri_coreg --mov mov.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --s bert --no-ref-mask` |
| `--mov-mask` (word) | mri_coreg.cpp:639 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --mov-mask mmask.mgz` |
| `--reg` (word) | mri_coreg.cpp:644 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --init-reg-save-only i.lta` |
| `--lta` (word) | mri_coreg.cpp:644 | same | `mri_coreg --s sub-pixar008 --sd subjects --mov sub-pixar008_task-pixar_desc-coreg_boldref.nii.gz --lta registration.lta --dof 6 --sep 4 --ftol 1.00000...` |
| `--regdat` (word) | mri_coreg.cpp:649 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --regdat reg.dat` |
| `--params` (word) | mri_coreg.cpp:654 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --params par.txt --final-cost cost.txt` |
| `--final-cost` (word) | mri_coreg.cpp:659 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --params par.txt --final-cost cost.txt` |
| `--log-cost` (word) | mri_coreg.cpp:664 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --log-cost log.txt` |
| `--s` (word) | mri_coreg.cpp:669 | same | `mri_coreg --s bert --par2mat 0 0 0 10 0 0 1 1 1 0 0 0 mov.mgz ref.mgz p.lta` |
| `--sd` (word) | mri_coreg.cpp:675 | same | `mri_coreg --mov mov.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --sd case-116 --s bert` |
| `-SDIR` (word) | mri_coreg.cpp:675 | same | `mri_coreg --mov mov.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 -SDIR case-116 --s bert` |
| `--sat` (float) | mri_coreg.cpp:680 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --sat 100` |
| `--dof` (int) | mri_coreg.cpp:685 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 2 --dof 12` |
| `--xztrans+yrot` | mri_coreg.cpp:691 | same | `mri_coreg --xztrans+yrot --lrrev v.lta lr.lta` |
| `--2dz` | mri_coreg.cpp:691 | same | `mri_coreg --2dz --lrrev v.lta lr.lta` |
| `--xytrans+zrot` | mri_coreg.cpp:695 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --xytrans+zrot --no-bf --nitersmax 1 --sep 4 --centroid --ras2ras` |
| `--xytrans+zrot+xyscale+xyshear` | mri_coreg.cpp:699 | same | `mri_coreg --xytrans+zrot+xyscale+xyshear --lrrev v.lta lr.lta` |
| `--zscale` | mri_coreg.cpp:703 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 2 --zscale` |
| `--bf-lim` (float) | mri_coreg.cpp:707 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --bf-lim 2 --bf-nsamp 5 --nitersmax 1` |
| `--bf-nsamp` (int) | mri_coreg.cpp:713 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --bf-lim 2 --bf-nsamp 5 --nitersmax 1` |
| `--6` | mri_coreg.cpp:719 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --9 --6` |
| `--9` | mri_coreg.cpp:720 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --9 --6` |
| `--12` | mri_coreg.cpp:721 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --12` |
| `--nitersmax` (int) | mri_coreg.cpp:722 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1` |
| `--mat2par` (word) | mri_coreg.cpp:727 | same | `mri_coreg --mat2par v.lta` |
| `--mat2par-vox` (word) | mri_coreg.cpp:727 | same | `mri_coreg --mat2par-vox a.lta` |
| `--mat2rot` (word, word) | mri_coreg.cpp:742 | same | `mri_coreg --mat2rot a.lta rot.lta` |
| `--par2mat` (float, word, word, word, word, word, word, word, word, word, word, word, word, word, word) | mri_coreg.cpp:752 | same | `mri_coreg --par2mat 1 x 3 4 5 6 1 1 1 0 0 0 mov.mgz ref.mgz p.lta` |
| `--lrrev` (word, word) | mri_coreg.cpp:775 | same | `mri_coreg --lrrev v.lta lr.lta` |
| `--landmarks` (word, word, word, word, word, word) | mri_coreg.cpp:846 | same | `mri_coreg --landmarks pairs.txt stvp TKR mov.mgz ref.mgz lm.lta lm.json` |
| `--landmarks-2d` (word, word, word, word, word, word) | mri_coreg.cpp:846 | same | `mri_coreg --s bert --landmarks-2d pairs.txt stvp RAS mov.mgz ref.mgz lm.lta lm.json` |
| `--rms` (float, word, word, word) | mri_coreg.cpp:867 | same | `mri_coreg --rms 50 rms.txt a.lta v.lta` |
| `--ftol` (float) | mri_coreg.cpp:896 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --ftol 1e-4 --linmintol 1e-2` |
| `--linmintol` (float) | mri_coreg.cpp:901 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --ftol 1e-4 --linmintol 1e-2` |
| `--sep` (int) | mri_coreg.cpp:906 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 2 --sep 4` |
| `--ref-fwhm` (float) | mri_coreg.cpp:912 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --ref-fwhm 3` |
| `--trans` (float, float, float) | mri_coreg.cpp:921 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --trans 1 2 3 --rot 4 5 6 --scale 1.1 1 0.9 --shear 0.1 0 0 --init-reg-save-only i.lta` |
| `--rot` (float, float, float) | mri_coreg.cpp:929 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --trans 1 2 3 --rot 4 5 6 --scale 1.1 1 0.9 --shear 0.1 0 0 --init-reg-save-only i.lta` |
| `--scale` (float, float, float) | mri_coreg.cpp:936 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --trans 1 2 3 --rot 4 5 6 --scale 1.1 1 0.9 --shear 0.1 0 0 --init-reg-save-only i.lta` |
| `--shear` (float, float, float) | mri_coreg.cpp:943 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --trans 1 2 3 --rot 4 5 6 --scale 1.1 1 0.9 --shear 0.1 0 0 --init-reg-save-only i.lta` |
| `--init-reg` (word) | mri_coreg.cpp:950 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --init-reg a.lta --init-reg-save-only i.lta` |
| `--init-reg-save` (word) | mri_coreg.cpp:961 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --init-reg v.lta --init-reg-save i.lta` |
| `--init-reg-save-only` (word) | mri_coreg.cpp:966 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --init-reg-save-only i.lta` |
| `--no-coord-dither` | mri_coreg.cpp:972 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --no-coord-dither` |
| `--no-intensity-dither` | mri_coreg.cpp:973 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --no-intensity-dither` |
| `--no-dither` | mri_coreg.cpp:974 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --no-dither` |
| `--threads` (int) | mri_coreg.cpp:978 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --threads 2` |
| `--nthreads` (int) | mri_coreg.cpp:978 | same | `mri_coreg --mov mov.mgz --ref ref.mgz --reg reg.lta --no-bf --nitersmax 1 --sep 4 --nthreads abc` |
| `--diag` (int) | mri_coreg.cpp:987 | diagnostic |  |
| `--diag-show` | mri_coreg.cpp:992 | diagnostic |  |
| `--diag-verbose` | mri_coreg.cpp:993 | diagnostic |  |

## Values (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--rms nofile` | mri_coreg.cpp:888 | same | `mri_coreg --rms 50 nofile a.lta a.lta` |
