# label-cortex, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | label-cortex | same | `label-cortex --s bare --lh` | yes |

## Options (26 of 26, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--o` (word) | label-cortex:279 | same | `label-cortex --s subj --lh --o out --nolog` | yes |
| `--s` (word) | label-cortex:284 | same | `label-cortex --s bare --lh` | yes |
| `--sd` (word) | label-cortex:289 | same | `label-cortex --s subj --lh --sd ready/.. --log lf.log` | yes |
| `--thresh` (word) | label-cortex:294 | same | `label-cortex --thresh 0.5 --s bare --lh` | yes |
| `--fix-ga` | label-cortex:299 | same | `label-cortex --s subj --fix-ga` | yes |
| `--no-fix-ga` | label-cortex:302 | same | `label-cortex --s subj --log lf.log --fix-ga --no-fix-ga` | yes |
| `--hip-amyg` | label-cortex:306 | same | `label-cortex --s subj --log lf.log --lh --hip-amyg` | yes |
| `--no-hip-amyg` | label-cortex:309 | same | `label-cortex --s subj --log lf.log --hip-amyg --no-hip-amyg --rh` | yes |
| `--gii` | label-cortex:313 | same | `label-cortex --s subj --gii` | refused: exit 1: ERROR: |
| `--lh` | label-cortex:317 | same | `label-cortex --s bare --lh` | yes |
| `--rh` | label-cortex:321 | same | `label-cortex --s subj --log lf.log --hip-amyg --no-hip-amyg --rh` | yes |
| `--force-update` | label-cortex:325 | same | `label-cortex --s ready --lh --log lf.log --force-update` | yes |
| `--force` | label-cortex:325 | same | `label-cortex --s subj --log lf.log --lh --no-run --force` | yes |
| `--no-force` | label-cortex:329 | same | `label-cortex --s ready --lh --log lf.log --force --no-force --o ready/label` [FreeSurfer's result now; its stored one was another] | yes |
| `-dontrun` | label-cortex:333 | same | `label-cortex --s subj --log lf.log --lh -dontrun --fix-ga --tmpdir t` | yes |
| `--dontrun` | label-cortex:333 | same | `label-cortex --s subj --log lf.log --lh --dontrun --fix-ga --tmpdir t` | yes |
| `-no-run` | label-cortex:333 | same | `label-cortex --s subj --log lf.log --lh -no-run --hip-amyg` | yes |
| `--no-run` | label-cortex:333 | same | `label-cortex --s subj --log lf.log --lh --no-run --force` | yes |
| `--log` (word) | label-cortex:340 | same | `label-cortex --s subj --log lf.log` | yes |
| `--nolog` | label-cortex:346 | same | `label-cortex --s subj --lh --o out --nolog` | yes |
| `--no-log` | label-cortex:346 | same | `label-cortex --s subj --lh --o out --no-log` | yes |
| `--tmp` (word) | label-cortex:352 | same | `label-cortex --s subj --log lf.log --rh --fix-ga --tmp t` | yes |
| `--tmpdir` (word) | label-cortex:352 | same | `label-cortex --s subj --log lf.log --lh --o out --tmpdir t` | yes |
| `--nocleanup` | label-cortex:359 | same | `label-cortex --s subj --lh --nolog --nocleanup --cleanup` | yes |
| `--cleanup` | label-cortex:363 | same | `label-cortex --s subj --lh --nolog --nocleanup --cleanup` | yes |
| `--debug` | label-cortex:367 | diagnostic |  | - |
| `--help` | its help | same | `label-cortex --help` (prints and stops) | - |
