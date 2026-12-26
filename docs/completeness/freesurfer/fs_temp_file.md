# fs_temp_file, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| the call without the options below | fs_temp_file.cpp | same | `fs_temp_file --base .` | same |  |

## Options (7 of 7)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| `-s` (word) | fs_temp_file.cpp:17 | same | `fs_temp_file -b . -s .mgz` | same |  |
| `--suffix` (word) | fs_temp_file.cpp:17 | same | `fs_temp_file --base . --suffix .mgz` | same |  |
| `-b` (word) | fs_temp_file.cpp:18 | same | `fs_temp_file -b .` | same |  |
| `--base` (word) | fs_temp_file.cpp:18 | same | `fs_temp_file --base .` | same |  |
| `--scratch` | fs_temp_file.cpp:19 | same | `fs_temp_file --scratch` | same |  |
| `-h` | its help | same | `fs_temp_file -h` | same |  |
| `--help` | its help | same | `fs_temp_file --help` | same |  |
