# mris_euler_number, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_euler_number.cpp | same | `mris_euler_number -p ././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././....` |

## Options (9 of 9)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mris_euler_number.cpp:158 | same | `mris_euler_number --help` (prints and stops) |
| `--usage` | mris_euler_number.cpp:158 | same | `mris_euler_number --usage` (prints and stops) |
| `--version` | mris_euler_number.cpp:162 | same | `mris_euler_number --version` |
| `-p` | mris_euler_number.cpp:168 | same | `mris_euler_number -p ././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././././....` |
| `-?` | mris_euler_number.cpp:171 | same | `mris_euler_number -?` (prints and stops) |
| `-h` | mris_euler_number.cpp:171 | same | `mris_euler_number -h` (prints and stops) |
| `-u` | mris_euler_number.cpp:171 | same | `mris_euler_number -u` (prints and stops) |
| `-t` (float) | mris_euler_number.cpp:177 | same | `mris_euler_number -T 100 -P lh.open` |
| `-o` (word) | mris_euler_number.cpp:181 | same | `mris_euler_number -o holes1.txt lh.two` |
