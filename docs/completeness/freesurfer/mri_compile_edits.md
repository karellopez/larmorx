# mri_compile_edits, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_compile_edits.cpp | same | `mri_compile_edits wm o.nii.gz` | yes |

## Options (7 of 7)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--version` | mri_compile_edits.cpp:72 | same | `mri_compile_edits --version` | yes: `mri_compile_edits --version wm o.nii.gz` |
| `-version` | mri_compile_edits.cpp:72 | same | `mri_compile_edits -version` | yes: `mri_compile_edits -version wm o.nii.gz` |
| `--all-info` | mri_compile_edits.cpp:72 | same | `mri_compile_edits --all-info` | yes: `mri_compile_edits --all-info wm o.nii.gz` |
| `-all-info` | mri_compile_edits.cpp:72 | same | `mri_compile_edits -all-info` | yes: `mri_compile_edits -all-info wm o.nii.gz` |
| `-sdir` (word) | mri_compile_edits.cpp:391 | same | `mri_compile_edits -sdir esubs wm o.mgz more` | yes |
| `-?` | mri_compile_edits.cpp:399 | same | `mri_compile_edits '-?'` | - |
| `-u` | mri_compile_edits.cpp:399 | same | `mri_compile_edits -U` | - |
