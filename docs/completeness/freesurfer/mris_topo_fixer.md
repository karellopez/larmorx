# mris_topo_fixer, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_topo_fixer.cpp | same | `mris_topo_fixer -orig_name orig.nofix -out_name orig.premesh -mgz -warnings -seed 1234 -int golden lh` |

## Options (0 of 0, 3 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-?` | mris_topo_fixer.cpp:602 | diagnostic |  |
| `-u` | mris_topo_fixer.cpp:602 | diagnostic |  |
| `-v` (int) | mris_topo_fixer.cpp:607 | diagnostic |  |
