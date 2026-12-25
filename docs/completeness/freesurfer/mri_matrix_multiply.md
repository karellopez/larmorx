# mri_matrix_multiply, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_matrix_multiply.cpp | same | `mri_matrix_multiply -im a.xfm -om o.xfm` | yes: `mri_matrix_multiply -v -fsl -im a.fsl -iim b.fsl -om o.fsl` |

## Options (11 of 11)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--version` | mri_matrix_multiply.cpp:74 | same | `mri_matrix_multiply --version` | yes: `mri_matrix_multiply --version` |
| `-version` | mri_matrix_multiply.cpp:74 | same | `mri_matrix_multiply -version` | yes |
| `--all-info` | mri_matrix_multiply.cpp:74 | same | `mri_matrix_multiply --all-info` | yes: `mri_matrix_multiply --all-info -im a.xfm -om o.xfm` |
| `-all-info` | mri_matrix_multiply.cpp:74 | same | `mri_matrix_multiply -all-info` | yes: `mri_matrix_multiply -all-info -im a.xfm -om o.xfm` |
| `-im` | mri_matrix_multiply.cpp:91 | same | `mri_matrix_multiply -im a.xfm -om o.xfm` | yes: `mri_matrix_multiply -v -fsl -im a.fsl -iim b.fsl -om o.fsl` |
| `-iim` | mri_matrix_multiply.cpp:95 | same | `mri_matrix_multiply -iim m0.reg -om o0.xfm -om o1.xfm` | yes: `mri_matrix_multiply -v -fsl -im a.fsl -iim b.fsl -om o.fsl` |
| `-s` (word) | mri_matrix_multiply.cpp:99 | same | `mri_matrix_multiply -im a.dat -om o.dat -s` | yes: `mri_matrix_multiply -im a.dat -om o.dat -s` |
| `-om` | mri_matrix_multiply.cpp:102 | same | `mri_matrix_multiply -im a.xfm -om o.xfm` | yes: `mri_matrix_multiply -v -fsl -im a.fsl -iim b.fsl -om o.fsl` |
| `-v` | mri_matrix_multiply.cpp:106 | same | `mri_matrix_multiply -v -iim m0.dat -om o0.xfm` | yes: `mri_matrix_multiply -v -fsl -im a.fsl -iim b.fsl -om o.fsl` |
| `-fsl` | mri_matrix_multiply.cpp:108 | same | `mri_matrix_multiply -fsl -im empty.fsl -om o.fsl` | yes: `mri_matrix_multiply -v -fsl -im a.fsl -iim b.fsl -om o.fsl` |
| `-bin` | mri_matrix_multiply.cpp:110 | same | `mri_matrix_multiply -fsl -bin -im a.fsl -om o.fsl` | yes: `mri_matrix_multiply -fsl -bin -im a.fsl -om o.fsl` |
