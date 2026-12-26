# mri_diff, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_diff.cpp | same | `mri_diff da.mgz dv1.mgz --segdiff 17 o3.mgz` | yes |

## Options (45 of 45, 2 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mri_diff.cpp:226 | same | `mri_diff -version` | yes: `mri_diff -version da.mgz dv1.mgz --segdiff 17 o3.mgz` |
| `--all-info` | mri_diff.cpp:226 | same | `mri_diff --all-info` | yes: `mri_diff --all-info da.mgz dv1.mgz --segdiff 17 o3.mgz` |
| `-all-info` | mri_diff.cpp:226 | same | `mri_diff -all-info` | yes: `mri_diff -all-info da.mgz dv1.mgz --segdiff 17 o3.mgz` |
| `--help` | mri_diff.cpp:709 | same | `mri_diff --help` (prints and stops) | - |
| `--diag-debug` | mri_diff.cpp:710 | diagnostic |  | - |
| `--version` | mri_diff.cpp:711 | same | `mri_diff --version` | yes: `mri_diff --version da.mgz dv1.mgz --segdiff 17 o3.mgz` |
| `--debug` | mri_diff.cpp:712 | diagnostic |  | - |
| `--verbose` | mri_diff.cpp:713 | same | `mri_diff du2.mgz du.mgz --segdiff 17 o3.mgz --verbose` | yes |
| `--checkopts` | mri_diff.cpp:714 | same | `mri_diff --checkopts a b` | yes: `mri_diff --checkopts da.mgz dv1.mgz --segdiff 17 o3.mgz` |
| `--nocheckopts` | mri_diff.cpp:715 | same | `mri_diff --nocheckopts da.mgz dv1.mgz --segdiff 17 o3.mgz` | yes |
| `--no-exit-on-diff` | mri_diff.cpp:716 | same | `mri_diff dseg.mgz dseg.mgz --avg-diff o.avg --no-exit-on-diff` | yes |
| `--no-exit-on-error` | mri_diff.cpp:717 | same | `mri_diff --no-exit-on-error da.mgz dv1.mgz --segdiff 17 o3.mgz` | yes |
| `--notallow-res` | mri_diff.cpp:719 | same | `mri_diff da.mgz dres.mgz --notallow-res --notallow-geo` | yes |
| `--notallow-acq` | mri_diff.cpp:720 | same | `mri_diff da.mgz dacq.mgz --notallow-acq` | yes |
| `--notallow-geo` | mri_diff.cpp:721 | same | `mri_diff dseg3.mgz dseg2.mgz --notallow-geo --segdiff 17 o3.mgz` | yes |
| `--notallow-prec` | mri_diff.cpp:722 | same | `mri_diff da.mgz du.mgz --notallow-prec --notallow-pix` | yes |
| `--notallow-type` | mri_diff.cpp:723 | same | `mri_diff da.mgz da2.mgz --rgb-thresh 1 --notallow-type --count` | yes |
| `--notallow-pix` | mri_diff.cpp:724 | same | `mri_diff da.mgz du.mgz --notallow-prec --notallow-pix` | yes |
| `--notallow-ori` | mri_diff.cpp:725 | same | `mri_diff da.mgz dori.mgz --notallow-geo --notallow-ori` | yes |
| `--no-absdiff` | mri_diff.cpp:726 | same | `mri_diff dseg2.mgz dseg2.mgz --diff_label_suspicious o2.mgz --no-absdiff` | yes |
| `--absdiff` | mri_diff.cpp:727 | same | `mri_diff --absdiff da.mgz dv1.mgz --segdiff 17 o3.mgz` | yes |
| `--diffabs` | mri_diff.cpp:728 | same | `mri_diff dseg2.mgz dseg2.mgz --diff o.mgz --diffabs` | yes |
| `--diffpct` | mri_diff.cpp:729 | same | `mri_diff d4b.mgz d4a.mgz --diffpct --segdiff 17 o3.mgz --avg-diff o.avg` | yes |
| `--rss` | mri_diff.cpp:730 | same | `mri_diff dseg3.mgz dseg3.mgz --rss --segdiff 17 o3.mgz` | yes |
| `--ssd` | mri_diff.cpp:731 | same | `mri_diff du2.mgz dseg.mgz --ssd --segdiff 17 o3.mgz` | yes |
| `--rms` | mri_diff.cpp:732 | same | `mri_diff dseg3.mgz dseg3.mgz --segdiff 17 o3.mgz --rms` | yes |
| `--count` | mri_diff.cpp:733 | same | `mri_diff dseg.mgz dseg.mgz --segdiff 2 o.mgz --count` | yes |
| `--diff-ctab` | mri_diff.cpp:734 | same | `mri_diff dseg3.mgz dseg3.mgz --diff-ctab --avg-diff o.avg` | yes |
| `--diff-imag` | mri_diff.cpp:735 | same | `mri_diff --diff-imag da.mgz dv1.mgz --segdiff 17 o3.mgz` | yes |
| `--qa` | mri_diff.cpp:736 | same | `mri_diff du.mgz du2.mgz --segdiff 17 o3.mgz --diff-ctab --qa` | yes |
| `--pix-only` | mri_diff.cpp:739 | same | `mri_diff dres.mgz dori.mgz --thresh 0.4 --diff_label_suspicious o2.mgz --pix-only` | yes |
| `--po` | mri_diff.cpp:739 | same | `mri_diff dres.mgz dori.mgz --thresh 0.4 --diff_label_suspicious o2.mgz --po` | yes |
| `--pixonly` | mri_diff.cpp:739 | same | `mri_diff dres.mgz dori.mgz --thresh 0.4 --diff_label_suspicious o2.mgz --pixonly` | yes |
| `--v1` (word) | mri_diff.cpp:747 | same | `mri_diff --V1 da.mgz --V2 da2.mgz` | yes |
| `--v2` (word) | mri_diff.cpp:751 | same | `mri_diff --V1 da.mgz --V2 da2.mgz` | yes |
| `--thresh` (float) | mri_diff.cpp:755 | same | `mri_diff dseg2.mgz du2.mgz --thresh 30 --segdiff 17 o3.mgz` | yes |
| `--count-thresh` (int) | mri_diff.cpp:759 | same | `mri_diff d4b.mgz d4b.mgz --ssd --diffabs --count-thresh 5 --diff o.mgz` | yes |
| `--res-thresh` (float) | mri_diff.cpp:763 | same | `mri_diff --res-thresh 0.5 da.mgz dv1.mgz --segdiff 17 o3.mgz` | yes |
| `--geo-thresh` (float) | mri_diff.cpp:768 | same | `mri_diff dless.mgz dgeo.mgz --diff_label_suspicious o2.mgz --thresh 30 --geo-thresh 0.3` | yes |
| `--rgb-thresh` (float) | mri_diff.cpp:773 | same | `mri_diff da.mgz da2.mgz --rgb-thresh 1 --notallow-type --count` | yes |
| `--diff-file` (word) | mri_diff.cpp:777 | same | `mri_diff da.nii da.mgz --pix-only --diff-file o.log --avg-diff o.avg --diff o.mgz` | yes |
| `--log` (word) | mri_diff.cpp:777 | same | `mri_diff da.nii da.mgz --pix-only --log o.log --avg-diff o.avg --diff o.mgz` | yes |
| `--diff` (word) | mri_diff.cpp:782 | same | `mri_diff dseg2.mgz dseg2.mgz --diff o.mgz --diffabs` | yes |
| `--avg-diff` (word) | mri_diff.cpp:787 | same | `mri_diff d4b.mgz d4b.mgz --avg-diff o.avg` | yes |
| `--diff_label_suspicious` (word) | mri_diff.cpp:791 | same | `mri_diff dseg2.mgz dseg2.mgz --diff_label_suspicious o2.mgz --no-absdiff` | yes |
| `--merge-edits` (word) | mri_diff.cpp:795 | same | `mri_diff --merge-edits du.mgz du2.mgz dseg.mgz o.mgz` | yes |
| `--segdiff` (int, word) | mri_diff.cpp:810 | same | `mri_diff da.mgz dv1.mgz --segdiff 17 o3.mgz` | yes |
