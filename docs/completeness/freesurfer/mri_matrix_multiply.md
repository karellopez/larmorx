# mri_matrix_multiply, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_matrix_multiply.cpp | same | `mri_matrix_multiply -im a.xfm -om o.xfm` |

## Options (7 of 7)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-im` | mri_matrix_multiply.cpp:91 | same | `mri_matrix_multiply -im a.xfm -om o.xfm` |
| `-iim` | mri_matrix_multiply.cpp:95 | same | `mri_matrix_multiply -iim m0.reg -om o0.xfm -om o1.xfm` |
| `-s` (word) | mri_matrix_multiply.cpp:99 | same | `mri_matrix_multiply -im a.dat -om o.dat -s` |
| `-om` | mri_matrix_multiply.cpp:102 | same | `mri_matrix_multiply -im a.xfm -om o.xfm` |
| `-v` | mri_matrix_multiply.cpp:106 | same | `mri_matrix_multiply -v -iim m0.dat -om o0.xfm` |
| `-fsl` | mri_matrix_multiply.cpp:108 | same | `mri_matrix_multiply -fsl -im empty.fsl -om o.fsl` |
| `-bin` | mri_matrix_multiply.cpp:110 | same | `mri_matrix_multiply -fsl -bin -im a.fsl -om o.fsl` |
