# talairach_afd, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | talairach_afd.cpp | same | `talairach_afd -h` | yes: `talairach_afd -h` |

## Options (15 of 15)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--version` | talairach_afd.cpp:82 | same | `talairach_afd --version` | yes: `talairach_afd --version` |
| `--all-info` | talairach_afd.cpp:82 | same | `talairach_afd --all-info` | yes: `talairach_afd --all-info -h` |
| `-all-info` | talairach_afd.cpp:82 | same | `talairach_afd -all-info` | yes: `talairach_afd -all-info -h` |
| `--help` | talairach_afd.cpp:285 | same | `talairach_afd --help` (prints and stops) | - |
| `--usage` | talairach_afd.cpp:285 | same | `talairach_afd --usage` (prints and stops) | - |
| `-version` | talairach_afd.cpp:289 | same | `talairach_afd -version` | yes: `talairach_afd -version` |
| `-subj` (word) | talairach_afd.cpp:293 | same | `talairach_afd -subj subjects/one` | yes: `talairach_afd -subj subjects/one` |
| `-xfm` (word) | talairach_afd.cpp:298 | same | `talairach_afd -xfm one.lta` | yes: `talairach_afd -xfm one.lta` |
| `-afd` (word) | talairach_afd.cpp:303 | same | `talairach_afd -subj subjects/one -afd afd` | yes: `talairach_afd -xfm ds000005-sub-01.xfm -afd afd -V` |
| `-T` (float) | talairach_afd.cpp:308 | same | `talairach_afd -xfm t.xfm -T ./0.089425` | yes: `talairach_afd -T 0.005 -xfm ds005454-sub-16.xfm` |
| `-threshold` (float) | talairach_afd.cpp:308 | same | `talairach_afd -xfm t.xfm -threshold +0.089425` | yes |
| `-?` | talairach_afd.cpp:315 | same | `talairach_afd -?` | yes |
| `-h` | talairach_afd.cpp:315 | same | `talairach_afd -h` | yes: `talairach_afd -h` |
| `-u` | talairach_afd.cpp:315 | same | `talairach_afd -u` | yes |
| `-v` | talairach_afd.cpp:321 | same | `talairach_afd -xfm t.xfm -V` | yes: `talairach_afd -xfm ds000005-sub-01.xfm -afd afd -V` |
