# vertexvol, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | vertexvol | same | `vertexvol --s nest --lh` |

## Options (13 of 14)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--o` (word) | vertexvol:112 | same | `vertexvol --s nest --lh --o my.vol` |
| `--s` (word) | vertexvol:117 | same | `vertexvol --s nest --lh` |
| `--th3` | vertexvol:122 | same | `vertexvol --s sub-01 --lh --th3` |
| `--no-th3` | vertexvol:126 | same | `vertexvol --s subj --lh --no-th3` |
| `--lh` | vertexvol:130 | same | `vertexvol --s nest --lh` |
| `--rh` | vertexvol:134 | same | `vertexvol --s subj --rh --th3` |
| `--log` (word) | vertexvol:138 | same | `vertexvol --s subj --lh --no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup` |
| `--nolog` | vertexvol:143 | same | `vertexvol --s subj --lh --no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup` |
| `--no-log` | vertexvol:143 | same | `vertexvol --s subj --lh --no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup` |
| `--tmp` (word) | vertexvol:148 | same | `vertexvol --s subj --lh --no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup` |
| `--tmpdir` (word) | vertexvol:148 | same | `vertexvol --s subj --lh --no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup` |
| `--nocleanup` | vertexvol:155 | same | `vertexvol --s subj --lh --no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup` |
| `--cleanup` | vertexvol:159 | same | `vertexvol --s subj --lh --no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup` |
| `--debug` | vertexvol:163 | differs | standard error, line 1: ['set echo = 1 ;'], larmorx ["Saving result to 'lh.area.mid' (type = MRI_CURV_FILE) [ ok ]"] (`vertexvol --debug --s nest --lh`) |
