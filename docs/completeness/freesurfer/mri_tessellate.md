# mri_tessellate, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_tessellate.cpp | same | `mri_tessellate filled.mgz lh.auto` | yes: `mri_tessellate -no-new filled.mgz 255 lh.orig.nofix` |

## Options (16 of 16)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mri_tessellate.cpp:137 | same | `mri_tessellate -version` | yes: `mri_tessellate -version filled.mgz lh.auto` |
| `--all-info` | mri_tessellate.cpp:137 | same | `mri_tessellate --all-info` | yes: `mri_tessellate --all-info filled.mgz lh.auto` |
| `-all-info` | mri_tessellate.cpp:137 | same | `mri_tessellate -all-info` | yes: `mri_tessellate -all-info filled.mgz lh.auto` |
| `--help` | mri_tessellate.cpp:603 | same | `mri_tessellate --help` | yes: `mri_tessellate --help filled.mgz lh.auto` |
| `--usage` | mri_tessellate.cpp:603 | same | `mri_tessellate --usage` | yes: `mri_tessellate --usage filled.mgz lh.auto` |
| `--version` | mri_tessellate.cpp:607 | same | `mri_tessellate --VERSION` | yes |
| `-seed` (int) | mri_tessellate.cpp:612 | same | `mri_tessellate -seed 1 filled.mgz lh.auto` | yes |
| `-maxv` (int) | mri_tessellate.cpp:619 | same | `mri_tessellate -maxv -1 filled.mgz 255 lh.neg` | yes |
| `-max_vertices` (int) | mri_tessellate.cpp:619 | same | `mri_tessellate -max_vertices -1 filled.mgz 255 lh.neg` | yes |
| `-new` | mri_tessellate.cpp:626 | same | `mri_tessellate -new filled.mgz 127 rh.new` | yes |
| `-no-new` | mri_tessellate.cpp:627 | same | `mri_tessellate -no-new filled.mgz 255 lh.orig.nofix` | yes: `mri_tessellate -no-new filled.mgz 255 lh.orig.nofix` |
| `-h` | mri_tessellate.cpp:630 | same | `mri_tessellate -h aseg.mgz 17 lh.hippo` | yes |
| `-a` | mri_tessellate.cpp:636 | same | `mri_tessellate -a aseg.mgz 0 all.surf` | yes |
| `-n` | mri_tessellate.cpp:641 | same | `mri_tessellate -n filled.mgz 255 lh.real` | yes |
| `-?` | mri_tessellate.cpp:647 | same | `mri_tessellate -?` (prints and stops) | - |
| `-u` | mri_tessellate.cpp:647 | same | `mri_tessellate -u` (prints and stops) | - |
