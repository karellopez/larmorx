# vertexvol, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | vertexvol | same | `vertexvol --s nest --lh` | yes: `vertexvol --s sub-01 --lh --th3` |

## Options (13 of 13, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--o` (word) | vertexvol:112 | same | `vertexvol --s nest --lh --o my.vol` | yes |
| `--s` (word) | vertexvol:117 | same | `vertexvol --s nest --lh` | yes: `vertexvol --s sub-01 --lh --th3` |
| `--th3` | vertexvol:122 | same | `vertexvol --s sub-01 --lh --th3` | yes: `vertexvol --s sub-01 --lh --th3` |
| `--no-th3` | vertexvol:126 | same | `vertexvol --s subj --lh --no-th3` | yes |
| `--lh` | vertexvol:130 | same | `vertexvol --s nest --lh` | yes: `vertexvol --s sub-01 --lh --th3` |
| `--rh` | vertexvol:134 | same | `vertexvol --s subj --rh --th3` | yes: `vertexvol --s subj --rh --th3` |
| `--log` (word) | vertexvol:138 | same | `vertexvol --s subj --lh --no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup` | yes |
| `--nolog` | vertexvol:143 | same | `vertexvol --s subj --lh --no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup` | yes |
| `--no-log` | vertexvol:143 | same | `vertexvol --s subj --lh --no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup` | yes |
| `--tmp` (word) | vertexvol:148 | same | `vertexvol --s subj --lh --no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup` | yes |
| `--tmpdir` (word) | vertexvol:148 | same | `vertexvol --s subj --lh --no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup` | yes |
| `--nocleanup` | vertexvol:155 | same | `vertexvol --s subj --lh --no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup` | yes |
| `--cleanup` | vertexvol:159 | same | `vertexvol --s subj --lh --no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup` | yes |
| `--debug` | vertexvol:163 | diagnostic |  | - |
