# mri_compile_edits, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_compile_edits.cpp | same | `mri_compile_edits wm o.nii.gz` |

## Options (3 of 3)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-sdir` (word) | mri_compile_edits.cpp:391 | same | `mri_compile_edits -sdir esubs wm o.mgz more` |
| `-?` | mri_compile_edits.cpp:399 | same | `mri_compile_edits '-?'` |
| `-u` | mri_compile_edits.cpp:399 | same | `mri_compile_edits -U` |
