# longmc, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | longmc | same | `longmc -version` |

## Options (13 of 23)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-long` (word, word) | longmc:245 | same | `longmc -long t1 b1` |
| `-longitudinal` (word, word) | longmc:245 | not shown | no call tried |
| `-s` (word) | longmc:258 | same | `longmc -long t1/ b1/ -s other` |
| `--s` (word) | longmc:258 | not shown | no call tried |
| `-sd` (word) | longmc:265 | same | `longmc -long t1 b1 -sd <D>/subjects` |
| `--sd` (word) | longmc:265 | not shown | no call tried |
| `--conf2hires` | longmc:271 | not shown | no call tried |
| `-conf2hires` | longmc:271 | same | `longmc -long t2 b1 -conf2hires` |
| `--no-conf2hires` | longmc:275 | not shown | no call tried |
| `-no-conf2hires` | longmc:275 | same | `longmc -long t1 b1 -conf2hires -no-conf2hires --nolog` |
| `--force-update` | longmc:280 | same | `longmc -long t1 b4 -no-force-update --force-update` |
| `-force-update` | longmc:280 | not shown | no call tried |
| `--no-force-update` | longmc:284 | same | `longmc -long t1 b5 --no-force-update` |
| `-no-force-update` | longmc:284 | same | `longmc -long t1 b4 -no-force-update` |
| `--log` (word) | longmc:289 | same | `longmc -long t1 b1 --log <D>/a.log` |
| `--nolog` | longmc:294 | same | `longmc -long t1 b1 -conf2hires -no-conf2hires --nolog` |
| `--no-log` | longmc:294 | not shown | no call tried |
| `--tmp` (word) | longmc:299 | same | `longmc -long t1 b1 --tmp x --nocleanup --cleanup` |
| `--tmpdir` (word) | longmc:299 | not shown | exit 1: (`longmc -long t1 b1 --tmpdir`) |
| `--nocleanup` | longmc:306 | same | `longmc -long t1 b1 --tmp x --nocleanup --cleanup` |
| `--cleanup` | longmc:310 | same | `longmc -long t1 b1 --tmp x --nocleanup --cleanup` |
| `-debug` | longmc:314 | not shown | no call tried |
| `--debug` | longmc:314 | not shown | no call tried |
