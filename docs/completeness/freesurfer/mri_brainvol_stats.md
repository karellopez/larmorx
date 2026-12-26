# mri_brainvol_stats, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_brainvol_stats.cpp | same | `mri_brainvol_stats -s coarse` | yes |

## Options (3 of 3)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-s` (word) | mri_brainvol_stats.cpp:17 | same | `mri_brainvol_stats -s coarse` | yes |
| `--subject` (word) | mri_brainvol_stats.cpp:17 | same | `mri_brainvol_stats --subject subj` | yes |
| `--sd` (word) | mri_brainvol_stats.cpp:19 | same | `mri_brainvol_stats --sd . --subject subj` | yes |
