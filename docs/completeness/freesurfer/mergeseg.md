# mergeseg, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mergeseg | same | `mergeseg --version` |

## Options (15 of 16)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--src` (word) | mergeseg:159 | same | `mergeseg --src vol/src.mgz --merge vol/merge.mgz --o o/a.mgz` |
| `--merge` (word) | mergeseg:168 | same | `mergeseg --src vol/src.mgz --merge vol/merge.mgz --o o/a.mgz` |
| `--o` (word) | mergeseg:177 | same | `mergeseg --src vol/src.mgz --merge vol/merge.mgz --o o/a.mgz` |
| `--i` (word) | mergeseg:182 | same | `mergeseg --src vol/src.mgz --merge vol/merge.mgz --o o/a.mgz --i 9` |
| `--segid` (word) | mergeseg:182 | same | `mergeseg --src vol/src.mgz --merge vol/merge.mgz --o o/a.mgz --segid 7` |
| `--segid-only` (word) | mergeseg:188 | same | `mergeseg --src vol/src.mgz --merge vol/merge.mgz --o o/a.mgz --segid-only 2` |
| `--segid-erode` (word) | mergeseg:194 | same | `mergeseg --src vol/src.mgz --merge vol/merge.mgz --o o/a.mgz --segid-erode 2` |
| `--ctab` (word) | mergeseg:200 | same | `mergeseg --src vol/src.mgz --merge vol/merge.mgz --o o/a.mgz --segid 251 --ctab vol/ctab.txt` |
| `--log` (word) | mergeseg:205 | same | `mergeseg --src vol/src.mgz --merge vol/merge.mgz --o o/a.mgz --log m.log` |
| `--nolog` | mergeseg:210 | same | `mergeseg --src vol/src.mgz --merge vol/merge.mgz --o o/a.mgz --nolog` |
| `--no-log` | mergeseg:210 | same | `mergeseg --src u8.mgz --merge mask.mgz --o o.mgz --no-log` |
| `--tmp` (word) | mergeseg:215 | same | `mergeseg --src u8.mgz --merge mask.mgz --o o.mgz --tmp tmp` |
| `--tmpdir` (word) | mergeseg:215 | same | `mergeseg --src vol/src.mgz --merge vol/merge.mgz --o o/a.mgz --tmpdir tm` |
| `--nocleanup` | mergeseg:222 | same | `mergeseg --src vol/src.mgz --merge vol/merge.mgz --o o/a.mgz --nocleanup` |
| `--cleanup` | mergeseg:226 | same | `mergeseg --src u8.mgz --merge mask.mgz --o o.mgz --tmp tmp --cleanup` |
| `--debug` | mergeseg:230 | differs | standard error, line 1: ['set echo = 1 ;'], larmorx ["Saving result to './tmp.…/tmp.mgh' (type = MGH ) [ ok ]"] (`mergeseg --debug --src u8.mgz --merge mask.mgz --o o.mgz --no-log`) |
