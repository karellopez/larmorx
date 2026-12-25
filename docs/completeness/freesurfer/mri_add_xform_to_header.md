# mri_add_xform_to_header, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| the call without the options below | mri_add_xform_to_header.cpp | same | `mri_add_xform_to_header t.xfm r.mgz cor2` | same |  |

## Options (8 of 8)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| `--help` | mri_add_xform_to_header.cpp:182 | same | `mri_add_xform_to_header --help` (prints and stops) | same |  |
| `--usage` | mri_add_xform_to_header.cpp:182 | same | `mri_add_xform_to_header --usage` (prints and stops) | same |  |
| `-c` | mri_add_xform_to_header.cpp:188 | same | `mri_add_xform_to_header -c gone r.mgh o.mgz` | same |  |
| `-v` | mri_add_xform_to_header.cpp:191 | same | `mri_add_xform_to_header -v sing.xfm r.mgh o.mgz` | same |  |
| `-n` (word) | mri_add_xform_to_header.cpp:194 | same | `mri_add_xform_to_header -n skipped t.xfm r.mgz cor2` | same |  |
| `-?` | mri_add_xform_to_header.cpp:197 | same | `mri_add_xform_to_header -?` (prints and stops) | same |  |
| `-h` | mri_add_xform_to_header.cpp:197 | same | `mri_add_xform_to_header -h` (prints and stops) | same |  |
| `-u` | mri_add_xform_to_header.cpp:197 | same | `mri_add_xform_to_header -u` (prints and stops) | same |  |
