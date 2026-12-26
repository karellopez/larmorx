# mri_cor2label, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_cor2label.cpp | same | `mri_cor2label --i values.mgh --id 0 --l ./o.label` | yes: `mri_cor2label --i ../surf/rh.thickness --l ./o.label --surf subj rh --stat --m m.mgh 2` |

## Options (24 of 24)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mri_cor2label.cpp:162 | same | `mri_cor2label -version` | yes: `mri_cor2label -version --i values.mgh --id 0 --l ./o.label` |
| `--all-info` | mri_cor2label.cpp:162 | same | `mri_cor2label --all-info` | yes: `mri_cor2label --all-info --i values.mgh --id 0 --l ./o.label` |
| `-all-info` | mri_cor2label.cpp:162 | same | `mri_cor2label -all-info` | yes: `mri_cor2label -all-info --i values.mgh --id 0 --l ./o.label` |
| `--help` | mri_cor2label.cpp:366 | same | `mri_cor2label --help` (prints and stops) | - |
| `--version` | mri_cor2label.cpp:367 | same | `mri_cor2label --version` | yes |
| `--c` (word, word) | mri_cor2label.cpp:370 | same | `mri_cor2label --c labels.mgh --id 7 --v o.txt --l ./o.label` | yes |
| `--i` (word, word) | mri_cor2label.cpp:370 | same | `mri_cor2label --i values.mgh --id 0 --l ./o.label` | yes: `mri_cor2label --i ../surf/rh.thickness --l ./o.label --surf subj rh --stat --m m.mgh 2` |
| `--l` (word, word) | mri_cor2label.cpp:377 | same | `mri_cor2label --i values.mgh --id 0 --l ./o.label` | yes: `mri_cor2label --i ../surf/rh.thickness --l ./o.label --surf subj rh --stat --m m.mgh 2` |
| `--m` (int, word, word) | mri_cor2label.cpp:384 | same | `mri_cor2label --i labels.mgh --id 3 --m mask.mgh 1 --l ./o.label` | yes: `mri_cor2label --i ../surf/rh.thickness --l ./o.label --surf subj rh --stat --m m.mgh 2` |
| `--v` (word, word) | mri_cor2label.cpp:393 | same | `mri_cor2label --i coarse.mgh --id 3 --v o.txt` | yes: `mri_cor2label --i ../mri/aseg.mgz --id 17 --l ./o.label --v o.txt` |
| `--id` (int, word) | mri_cor2label.cpp:400 | same | `mri_cor2label --i values.mgh --id 0 --l ./o.label` | yes: `mri_cor2label --i ../surf/rh.thickness --l ./o.label --surf-path ../surf/rh.white --id 1 --thresh 0.5` |
| `--thresh` (float, word) | mri_cor2label.cpp:406 | same | `mri_cor2label --i values.mgh --thresh none --l ./o.label` | yes: `mri_cor2label --i ../surf/rh.thickness --l ./o.label --surf-path ../surf/rh.white --id 1 --thresh 0.5` |
| `--stat` (word) | mri_cor2label.cpp:414 | same | `mri_cor2label --i values.mgh --stat --l ./o.label` | yes: `mri_cor2label --i ../surf/rh.thickness --l ./o.label --surf subj rh --stat --m m.mgh 2` |
| `--surf` (word, word, word) | mri_cor2label.cpp:419 | same | `mri_cor2label --i prob.mgh --surf subj lh --opt 40 0.05 area.mgh --l ./o.label` | yes: `mri_cor2label --i ../surf/rh.thickness --l ./o.label --surf subj rh --stat --m m.mgh 2` |
| `--sd` (word, word) | mri_cor2label.cpp:430 | same | `mri_cor2label --i prob.mgh --surf subj lh --stat --sd . --l ./o.label` | yes |
| `--surf-path` | mri_cor2label.cpp:436 | same | `mri_cor2label --i patch.mgh --l ./o.label --surf-path subj/surf/lh.white --id 1 --thresh 0.5` | yes: `mri_cor2label --i ../surf/rh.thickness --l ./o.label --surf-path ../surf/rh.white --id 1 --thresh 0.5` |
| `--opt` (float, float, word, word) | mri_cor2label.cpp:444 | same | `mri_cor2label --i prob.mgh --surf subj lh --opt 40 0.05 area.mgh --l ./o.label` | yes |
| `--dilate` (int, word) | mri_cor2label.cpp:454 | same | `mri_cor2label --i patch.mgh --surf subj lh --id 1 --dilate 2 --l ./o.label` | yes: `mri_cor2label --i ../surf/rh.thickness --l ./o.label --surf-path ../surf/rh.white --thresh 2.5 --remove-holes-islands --dilate 2 --erode 3` |
| `--erode` (int, word) | mri_cor2label.cpp:459 | same | `mri_cor2label --i patch.mgh --surf subj lh --id 1 --erode 1 --l ./o.label` | yes: `mri_cor2label --i ../surf/rh.thickness --l ./o.label --surf-path ../surf/rh.white --thresh 2.5 --remove-holes-islands --dilate 2 --erode 3` |
| `--ring` (int, word) | mri_cor2label.cpp:464 | same | `mri_cor2label --i labels.mgh --id 3 --ring 1 --l ./o.label` | yes: `mri_cor2label --i ../surf/rh.thickness --l ./o.label --surf-path ../surf/rh.white --thresh 3 --ring 3` |
| `--remove-holes-islands` (word) | mri_cor2label.cpp:469 | same | `mri_cor2label --i patch.mgh --surf subj lh --id 1 --remove-holes-islands --l ./o.label` | yes: `mri_cor2label --i ../surf/rh.thickness --l ./o.label --surf-path ../surf/rh.white --thresh 2.5 --remove-holes-islands --dilate 2 --erode 3` |
| `--synthlabel` (word) | mri_cor2label.cpp:474 | same | `mri_cor2label --i labels.mgh --id 5 --verbose --synthlabel --l ./o.label` | yes |
| `--verbose` (word) | mri_cor2label.cpp:480 | same | `mri_cor2label --i labels.mgh --id 5 --verbose --synthlabel --l ./o.label` | yes |
| `--min` (2 lh.thickness.thresh.mgh) | its help | help only | exit 255: ERROR: Option --min unknown (`mri_cor2label --min`) | - |
