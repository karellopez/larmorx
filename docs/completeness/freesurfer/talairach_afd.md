# talairach_afd, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | talairach_afd.cpp | same | `talairach_afd -h` |

## Options (12 of 12)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | talairach_afd.cpp:285 | same | `talairach_afd --help` (prints and stops) |
| `--usage` | talairach_afd.cpp:285 | same | `talairach_afd --usage` (prints and stops) |
| `-version` | talairach_afd.cpp:289 | same | `talairach_afd -version` |
| `-subj` (word) | talairach_afd.cpp:293 | same | `talairach_afd -subj subjects/one` |
| `-xfm` (word) | talairach_afd.cpp:298 | same | `talairach_afd -xfm one.lta` |
| `-afd` (word) | talairach_afd.cpp:303 | same | `talairach_afd -subj subjects/one -afd afd` |
| `-T` (float) | talairach_afd.cpp:308 | same | `talairach_afd -xfm t.xfm -T ./0.089425` |
| `-threshold` (float) | talairach_afd.cpp:308 | same | `talairach_afd -xfm t.xfm -threshold +0.089425` |
| `-?` | talairach_afd.cpp:315 | same | `talairach_afd -?` |
| `-h` | talairach_afd.cpp:315 | same | `talairach_afd -h` |
| `-u` | talairach_afd.cpp:315 | same | `talairach_afd -u` |
| `-v` | talairach_afd.cpp:321 | same | `talairach_afd -xfm t.xfm -V` |
