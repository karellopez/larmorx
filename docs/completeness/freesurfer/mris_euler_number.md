# mris_euler_number, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mris_euler_number.cpp | same | `mris_euler_number -p ././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././....` | yes: `mris_euler_number rh.orig.premesh` |

## Options (12 of 12)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mris_euler_number.cpp:58 | same | `mris_euler_number -version lh.cube` | yes |
| `--all-info` | mris_euler_number.cpp:58 | same | `mris_euler_number --all-info` | yes: `mris_euler_number --all-info -p ./././././././././././././././././././././././././././././././././././././././././././././././././././././././././././...` |
| `-all-info` | mris_euler_number.cpp:58 | same | `mris_euler_number -all-info` | yes: `mris_euler_number -all-info -p ./././././././././././././././././././././././././././././././././././././././././././././././././././././././././././....` |
| `--help` | mris_euler_number.cpp:158 | same | `mris_euler_number --help` (prints and stops) | - |
| `--usage` | mris_euler_number.cpp:158 | same | `mris_euler_number --usage` (prints and stops) | - |
| `--version` | mris_euler_number.cpp:162 | same | `mris_euler_number --version` | yes |
| `-p` | mris_euler_number.cpp:168 | same | `mris_euler_number -p ././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././....` | yes: `mris_euler_number -p rh.orig.nofix` |
| `-?` | mris_euler_number.cpp:171 | same | `mris_euler_number -?` (prints and stops) | - |
| `-h` | mris_euler_number.cpp:171 | same | `mris_euler_number -h` (prints and stops) | - |
| `-u` | mris_euler_number.cpp:171 | same | `mris_euler_number -u` (prints and stops) | - |
| `-t` (float) | mris_euler_number.cpp:177 | same | `mris_euler_number -T 100 -P lh.open` | yes |
| `-o` (word) | mris_euler_number.cpp:181 | same | `mris_euler_number -o holes1.txt lh.two` | yes: `mris_euler_number -o holes.txt rh.orig.nofix` |
