# label-cortex, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | label-cortex | same | `label-cortex --s bare --lh` |

## Options (25 of 26)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--o` (word) | label-cortex:279 | same | `label-cortex --s subj --lh --o out --nolog` |
| `--s` (word) | label-cortex:284 | same | `label-cortex --s bare --lh` |
| `--sd` (word) | label-cortex:289 | same | `label-cortex --s subj --lh --sd ready/.. --log lf.log` |
| `--thresh` (word) | label-cortex:294 | same | `label-cortex --thresh 0.5 --s bare --lh` |
| `--fix-ga` | label-cortex:299 | same | `label-cortex --s subj --log lf.log --fix-ga --no-fix-ga` |
| `--no-fix-ga` | label-cortex:302 | same | `label-cortex --s subj --log lf.log --fix-ga --no-fix-ga` |
| `--hip-amyg` | label-cortex:306 | same | `label-cortex --s subj --log lf.log --lh --hip-amyg` |
| `--no-hip-amyg` | label-cortex:309 | same | `label-cortex --s subj --log lf.log --hip-amyg --no-hip-amyg --rh` |
| `--gii` | label-cortex:313 | same | `label-cortex --s subj --gii` |
| `--lh` | label-cortex:317 | same | `label-cortex --s bare --lh` |
| `--rh` | label-cortex:321 | same | `label-cortex --s subj --log lf.log --hip-amyg --no-hip-amyg --rh` |
| `--force-update` | label-cortex:325 | same | `label-cortex --s ready --lh --log lf.log --force-update` |
| `--force` | label-cortex:325 | same | `label-cortex --s subj --log lf.log --lh --no-run --force` |
| `--no-force` | label-cortex:329 | same | `label-cortex --s ready --lh --log lf.log --force --no-force --o ready/label` [FreeSurfer's result now; its stored one was another] |
| `-dontrun` | label-cortex:333 | same | `label-cortex --s subj --log lf.log --lh -dontrun --fix-ga --tmpdir t` |
| `--dontrun` | label-cortex:333 | same | `label-cortex --s subj --log lf.log --lh --dontrun --fix-ga --tmpdir t` |
| `-no-run` | label-cortex:333 | same | `label-cortex --s subj --log lf.log --lh -no-run --hip-amyg` |
| `--no-run` | label-cortex:333 | same | `label-cortex --s subj --log lf.log --lh --no-run --force` |
| `--log` (word) | label-cortex:340 | same | `label-cortex --s subj --log lf.log` |
| `--nolog` | label-cortex:346 | same | `label-cortex --s subj --lh --o out --nolog` |
| `--no-log` | label-cortex:346 | same | `label-cortex --s subj --lh --o out --no-log` |
| `--tmp` (word) | label-cortex:352 | same | `label-cortex --s subj --log lf.log --rh --fix-ga --tmp t` |
| `--tmpdir` (word) | label-cortex:352 | same | `label-cortex --s subj --log lf.log --lh --o out --tmpdir t` |
| `--nocleanup` | label-cortex:359 | same | `label-cortex --s subj --lh --nolog --nocleanup --cleanup` |
| `--cleanup` | label-cortex:363 | same | `label-cortex --s subj --lh --nolog --nocleanup --cleanup` |
| `--debug` | label-cortex:367 | differs | standard error, line 1: ['set echo = 1 ;'], larmorx [] (`label-cortex --debug --s bare --lh`) |
