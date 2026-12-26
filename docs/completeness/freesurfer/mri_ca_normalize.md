# mri_ca_normalize, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_ca_normalize.cpp | same | `mri_ca_normalize flash25.mgz atlas_flash.gca init.lta out.mgz` | yes: `mri_ca_normalize -n 2 -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca talairach.lta norm.mgz` |

## Options (40 of 40, 5 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--version` | mri_ca_normalize.cpp:166 | same | `mri_ca_normalize --version` | yes |
| `-version` | mri_ca_normalize.cpp:166 | same | `mri_ca_normalize -version` | yes |
| `--all-info` | mri_ca_normalize.cpp:166 | same | `mri_ca_normalize --all-info` | yes |
| `-all-info` | mri_ca_normalize.cpp:166 | same | `mri_ca_normalize -all-info` | yes |
| `-fsamples` (word) | mri_ca_normalize.cpp:718 | same | `mri_ca_normalize -fsamples fs.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -fsamples fs.mgz -n 1 -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `--help` | mri_ca_normalize.cpp:724 | same | `mri_ca_normalize --help` | yes |
| `--usage` | mri_ca_normalize.cpp:724 | same | `mri_ca_normalize --usage` | yes |
| `-t2mask` (float, word) | mri_ca_normalize.cpp:728 | dead | given without `-amask`, always a crash (FS-616); both end alike: `mri_ca_normalize -t2mask @vol@ 10 flash25.mgz atlas_flash.gca init.lta out.mgz` | - |
| `-extra_norm` (float) | mri_ca_normalize.cpp:736 | same | `mri_ca_normalize -extra_norm 0.2 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -extra_norm 0.1 -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca talairach.lta norm.mgz` |
| `-amask` (float, word, word) | mri_ca_normalize.cpp:744 | same | `mri_ca_normalize -amask aseg.mgz t2.mgz 150 in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -amask aseg.mgz t2.mgz 120 -c c.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-mask` (word) | mri_ca_normalize.cpp:753 | same | `mri_ca_normalize -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -n 2 -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca talairach.lta norm.mgz` |
| `-aseg` (float, word) | mri_ca_normalize.cpp:759 | same | `mri_ca_normalize -aseg aseg.mgz 0.5 in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -aseg aseg.mgz 0.5 -c c.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-seg` (word) | mri_ca_normalize.cpp:769 | same | `mri_ca_normalize -seg aseg.mgz in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -seg aseg.mgz -mask brainmask.mgz float.mgz none none norm.mgz` |
| `-long` (word) | mri_ca_normalize.cpp:776 | same | `mri_ca_normalize -long aseg.mgz in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -long aseg.mgz -n 2 -nsamples ns.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-noedit` (int) | mri_ca_normalize.cpp:783 | same | `mri_ca_normalize -noedit 1 inf.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -noedit 1 -dilate 2 -n 1 -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-lh` | mri_ca_normalize.cpp:789 | same | `mri_ca_normalize -lh -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -lh -nocerebellum -c c.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-rh` | mri_ca_normalize.cpp:794 | same | `mri_ca_normalize -rh -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -renorm re.txt -rh -c c.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-nocerebellum` | mri_ca_normalize.cpp:799 | same | `mri_ca_normalize -nocerebellum -n 1 inf.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -lh -nocerebellum -c c.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-fonly` (word) | mri_ca_normalize.cpp:804 | same | `mri_ca_normalize -fonly control.dat -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -fonly control.dat -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-sigma` (float) | mri_ca_normalize.cpp:811 | same | `mri_ca_normalize -sigma 3 -mask mask.mgz in.mgz atlas.gca ident.lta out.mgz` | yes: `mri_ca_normalize -f control.dat -sigma 3 -n 2 -c c.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-dilate` (float) | mri_ca_normalize.cpp:817 | same | `mri_ca_normalize -dilate 1 -rh inf.mgz atlas.gca ident.lta out.mgz` | yes: `mri_ca_normalize -noedit 1 -dilate 2 -n 1 -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-dilate_mask` (float) | mri_ca_normalize.cpp:817 | same | `mri_ca_normalize -dilate_mask 1 -rh inf.mgz atlas.gca ident.lta out.mgz` | yes |
| `-diag` (word) | mri_ca_normalize.cpp:823 | diagnostic |  | - |
| `-debug_voxel` (int, int, int) | mri_ca_normalize.cpp:832 | diagnostic |  | - |
| `-debug_node` (int, int, int) | mri_ca_normalize.cpp:840 | diagnostic |  | - |
| `-tr` (float) | mri_ca_normalize.cpp:848 | same | `mri_ca_normalize -tr 20 -te 3 -alpha 30 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -flash fp.txt -tr 20 -alpha 30 -te 3 -c c.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-example` (word, word) | mri_ca_normalize.cpp:854 | same | `mri_ca_normalize -example in.mgz aseg.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -example ex.mgz exseg.mgz -c c.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-te` (float) | mri_ca_normalize.cpp:862 | same | `mri_ca_normalize -tr 20 -te 3 -alpha 30 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -flash fp.txt -tr 20 -alpha 30 -te 3 -c c.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-alpha` (float) | mri_ca_normalize.cpp:868 | same | `mri_ca_normalize -tr 20 -te 3 -alpha 30 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -flash fp.txt -tr 20 -alpha 30 -te 3 -c c.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-nsamples` (word) | mri_ca_normalize.cpp:874 | same | `mri_ca_normalize -nsamples ns.mgz -mask mask.mgz inf.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -long aseg.mgz -n 2 -nsamples ns.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-renorm` (word) | mri_ca_normalize.cpp:881 | same | `mri_ca_normalize -renorm renorm_bad.txt in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -renorm re.txt -rh -c c.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-renormalize` (word) | mri_ca_normalize.cpp:881 | same | `mri_ca_normalize -renormalize renorm_bad.txt in.mgz atlas.gca init.lta out.mgz` | yes |
| `-flash` (word) | mri_ca_normalize.cpp:888 | same | `mri_ca_normalize -flash tissue.txt -c c.mgz -mask mask.mgz flash20.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -flash fp.txt -tr 20 -alpha 30 -te 3 -c c.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-prior` (float) | mri_ca_normalize.cpp:895 | same | `mri_ca_normalize -prior 0.5 inf.mgz atlas.gca ident.lta out.mgz` | yes: `mri_ca_normalize -prior 0.5 -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca talairach.lta norm.mgz` |
| `-novar` (int) | mri_ca_normalize.cpp:901 | same | `mri_ca_normalize -novar inf.mgz atlas.gca ident.lta out.mgz` | yes: `mri_ca_normalize -novar -prior 0.4 -extra_norm 0.15 -n 4 -c c.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-r` (word) | mri_ca_normalize.cpp:908 | same | `mri_ca_normalize -r ctrl_in.mgz in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -r given.mgz -n 2 -c c.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-c` (word) | mri_ca_normalize.cpp:913 | same | `mri_ca_normalize -c ctrl.mgz inf.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -c c.mgz -mask brainmask.mgz short.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-w` | mri_ca_normalize.cpp:918 | diagnostic |  | - |
| `-n` (int) | mri_ca_normalize.cpp:921 | same | `mri_ca_normalize -n 0 in.mgz atlas.gca init.lta out.mgz` | yes: `mri_ca_normalize -n 2 -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca talairach.lta norm.mgz` |
| `-f` (word) | mri_ca_normalize.cpp:926 | same | `mri_ca_normalize -f control.dat in.mgz atlas.gca morph.m3z out.mgz` | yes: `mri_ca_normalize -f control.dat -sigma 3 -n 2 -c c.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz` |
| `-v` (int) | mri_ca_normalize.cpp:932 | diagnostic |  | - |
| `-?` | mri_ca_normalize.cpp:936 | same | `mri_ca_normalize '-?'` | yes |
| `-h` | mri_ca_normalize.cpp:936 | same | `mri_ca_normalize -h` | yes |
| `-u` | mri_ca_normalize.cpp:936 | same | `mri_ca_normalize -u` | yes |
| `-p` (float) | mri_ca_normalize.cpp:941 | same | `mri_ca_normalize -p 0.3 inf.mgz atlas.gca ident.lta out.mgz` | yes |
