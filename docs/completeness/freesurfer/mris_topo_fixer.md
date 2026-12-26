# mris_topo_fixer, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mris_topo_fixer.cpp | same | `mris_topo_fixer -orig_name orig.nofix -out_name orig.premesh -mgz -warnings -seed 1234 -int golden lh` | yes: `mris_topo_fixer -orig_name orig e2 lh` |

## Options (6 of 6, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--version` | mris_topo_fixer.cpp:160 | same | `mris_topo_fixer --version` | long |
| `-version` | mris_topo_fixer.cpp:160 | same | `mris_topo_fixer -version` | long |
| `--all-info` | mris_topo_fixer.cpp:160 | same | `mris_topo_fixer --all-info` | long |
| `-all-info` | mris_topo_fixer.cpp:160 | same | `mris_topo_fixer -all-info` | long |
| `-?` | mris_topo_fixer.cpp:602 | same | `mris_topo_fixer -?` (prints and stops) | - |
| `-u` | mris_topo_fixer.cpp:602 | same | `mris_topo_fixer -u` (prints and stops) | - |
| `-v` (int) | mris_topo_fixer.cpp:607 | diagnostic |  | - |
