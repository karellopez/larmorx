# fs_temp_dir, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | fs_temp_dir.cpp | same | `fs_temp_dir` |

## Options (5 of 5)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-b` (word) | fs_temp_dir.cpp:17 | same | `fs_temp_dir -b .` |
| `--base` (word) | fs_temp_dir.cpp:17 | same | `fs_temp_dir --base .` |
| `--scratch` | fs_temp_dir.cpp:18 | same | `fs_temp_dir --scratch` |
| `-h` | its help | same | `fs_temp_dir -h` |
| `--help` | its help | same | `fs_temp_dir --help` |
