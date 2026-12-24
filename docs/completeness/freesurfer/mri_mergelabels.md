# mri_mergelabels, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_mergelabels | same | `mri_mergelabels -d labels -o out.label` |

## Options (1 of 4)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-verbose` | mri_mergelabels:104 | differs | standard error, line 2: ['breaksw'], larmorx [] (`mri_mergelabels -verbose -d labels -o out.label`) |
| `-echo` | mri_mergelabels:108 | differs | standard error, line 2: ['breaksw'], larmorx [] (`mri_mergelabels -echo -d labels -o out.label`) |
| `-debug` | mri_mergelabels:112 | differs | standard error, line 2: ['set echo = 1 ;'], larmorx [] (`mri_mergelabels -debug -d labels -o out.label`) |
| `-version` | mri_mergelabels:117 | same | `mri_mergelabels -version` |
