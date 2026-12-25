# mri_mergelabels, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_mergelabels | same | `mri_mergelabels -d labels -o out.label` | yes |

## Options (6 of 6, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-o` (word) | mri_mergelabels:79 | same | `mri_mergelabels -d labels -o out.label` | yes |
| `-i` (word) | mri_mergelabels:84 | same | `mri_mergelabels -i a.label -i odd/none.label -o out.label` | yes |
| `-d` (word) | mri_mergelabels:94 | same | `mri_mergelabels -d labels -o out.label` | yes |
| `-verbose` | mri_mergelabels:104 | same | `mri_mergelabels -verbose -d labels -o out.label` (tcsh's echo of the script's own lines on standard error is no result of it: larmorx names each program it starts there; the rest the same) | - |
| `-echo` | mri_mergelabels:108 | same | `mri_mergelabels -echo -d labels -o out.label` (tcsh's echo of the script's own lines on standard error is no result of it: larmorx names each program it starts there; the rest the same) | - |
| `-debug` | mri_mergelabels:112 | diagnostic |  | - |
| `-version` | mri_mergelabels:117 | same | `mri_mergelabels -version` | yes |
