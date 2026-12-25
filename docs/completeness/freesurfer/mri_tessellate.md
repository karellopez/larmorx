# mri_tessellate, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_tessellate.cpp | same | `mri_tessellate filled.mgz lh.auto` |

## Options (13 of 13)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mri_tessellate.cpp:603 | same | `mri_tessellate --help` |
| `--usage` | mri_tessellate.cpp:603 | same | `mri_tessellate --usage` |
| `--version` | mri_tessellate.cpp:607 | same | `mri_tessellate --VERSION` |
| `-seed` (int) | mri_tessellate.cpp:612 | same | `mri_tessellate -seed 1 filled.mgz lh.auto` |
| `-maxv` (int) | mri_tessellate.cpp:619 | same | `mri_tessellate -maxv -1 filled.mgz 255 lh.neg` |
| `-max_vertices` (int) | mri_tessellate.cpp:619 | same | `mri_tessellate -max_vertices -1 filled.mgz 255 lh.neg` |
| `-new` | mri_tessellate.cpp:626 | same | `mri_tessellate -new filled.mgz 127 rh.new` |
| `-no-new` | mri_tessellate.cpp:627 | same | `mri_tessellate -no-new filled.mgz 255 lh.orig.nofix` |
| `-h` | mri_tessellate.cpp:630 | same | `mri_tessellate -h aseg.mgz 17 lh.hippo` |
| `-a` | mri_tessellate.cpp:636 | same | `mri_tessellate -a aseg.mgz 0 all.surf` |
| `-n` | mri_tessellate.cpp:641 | same | `mri_tessellate -n filled.mgz 255 lh.real` |
| `-?` | mri_tessellate.cpp:647 | same | `mri_tessellate -?` (prints and stops) |
| `-u` | mri_tessellate.cpp:647 | same | `mri_tessellate -u` (prints and stops) |
