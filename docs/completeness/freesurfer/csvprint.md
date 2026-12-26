# csvprint, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | csvprint | same | `csvprint ` | yes: `csvprint --csv t.csv --field v w` |

## Options (11 of 11, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--csv` (word) | csvprint:50 | same | `csvprint --csv t.csv --f total volume` | yes: `csvprint --csv t.csv --field v w` |
| `--field` (word) | csvprint:54 | same | `csvprint --csv t.csv --field v w` | yes |
| `--f` (word) | csvprint:54 | same | `csvprint --csv t.csv --f total volume` | yes: `csvprint --csv t.csv --f v --l a` |
| `--rid` (word) | csvprint:59 | same | `csvprint --csv ids.csv --f v --rid 41 7` | - |
| `--RID` (word) | csvprint:59 | same | `csvprint --csv ids.csv --f v --viscode m06 --RID 41` | - |
| `--s` (word) | csvprint:64 | same | `csvprint --csv ids.csv --f v --s 0041 007` | - |
| `--v` (word) | csvprint:69 | same | `csvprint --csv ids.csv --f v --v bl` | - |
| `--viscode` (word) | csvprint:69 | same | `csvprint --csv ids.csv --f v --viscode m06 --RID 41` | - |
| `--l` (word) | csvprint:74 | same | `csvprint --csv t.csv --f v --l a` | yes |
| `--label` (word) | csvprint:74 | same | `csvprint --csv t.csv --f v --label a` | yes |
| `--tsv` | csvprint:79 | same | `csvprint --csv t.txt --tsv --f b` | yes: `csvprint --tsv --csv t.csv --field v w` |
| `--debug` | csvprint:81 | diagnostic |  | - |
