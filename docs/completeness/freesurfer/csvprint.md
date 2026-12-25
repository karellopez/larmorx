# csvprint, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | csvprint | same | `csvprint ` |

## Options (12 of 12)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--csv` (word) | csvprint:50 | same | `csvprint --csv t.csv --f total volume` |
| `--field` (word) | csvprint:54 | same | `csvprint --csv t.csv --field v w` |
| `--f` (word) | csvprint:54 | same | `csvprint --csv t.csv --f total volume` |
| `--rid` (word) | csvprint:59 | same | `csvprint --csv ids.csv --f v --rid 41 7` |
| `--RID` (word) | csvprint:59 | same | `csvprint --csv ids.csv --f v --viscode m06 --RID 41` |
| `--s` (word) | csvprint:64 | same | `csvprint --csv ids.csv --f v --s 0041 007` |
| `--v` (word) | csvprint:69 | same | `csvprint --csv ids.csv --f v --v bl` |
| `--viscode` (word) | csvprint:69 | same | `csvprint --csv ids.csv --f v --viscode m06 --RID 41` |
| `--l` (word) | csvprint:74 | same | `csvprint --csv t.csv --f v --l a` |
| `--label` (word) | csvprint:74 | same | `csvprint --csv t.csv --f v --label a` |
| `--tsv` | csvprint:79 | same | `csvprint --csv t.txt --tsv --f b` |
| `--debug` | csvprint:81 | same | `csvprint --csv t.csv --f v --debug` |
