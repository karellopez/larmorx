# fs-check-os, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | fs-check-os | same | `fs-check-os --version` |

## Options (6 of 6, 1 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--v` | fs-check-os:93 | same | `fs-check-os --v` |
| `--get` | fs-check-os:97 | same | `fs-check-os --get` |
| `--check` | fs-check-os:107 | same | `fs-check-os --check` |
| `--no-check` | fs-check-os:111 | same | `fs-check-os --no-check --v` |
| `--sd` (word) | fs-check-os:115 | same | `fs-check-os --sd <D>/other --v --check` |
| `--debug` | fs-check-os:120 | diagnostic |  |
| `--help` | its help | same | `fs-check-os --help` (prints and stops) |
