# pctsurfcon, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | pctsurfcon | same | `pctsurfcon --s subj --rh-only` |

## Options (26 of 27)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--s` (word) | pctsurfcon:162 | same | `pctsurfcon --s subj --rh-only` |
| `--fsvol` (word) | pctsurfcon:168 | same | `pctsurfcon --fsvol rawavg --s subj --rh-only` |
| `--mov` (word) | pctsurfcon:173 | same | `pctsurfcon --mov bold.mgh --reg reg.dat --b out --nolog` |
| `--reg` (word) | pctsurfcon:182 | same | `pctsurfcon --mov bold.mgh --reg reg.dat --b out --nolog` |
| `--b` (word) | pctsurfcon:193 | same | `pctsurfcon --mov bold.mgh --reg reg.dat --b out --nolog` |
| `--no-mask` | pctsurfcon:198 | same | `pctsurfcon --no-mask --s subj --rh-only` |
| `--lh-only` | pctsurfcon:202 | same | `pctsurfcon --s subj --tmpdir t --lh-only --no-lh` |
| `--no-rh` | pctsurfcon:202 | same | `pctsurfcon --s subj --tmpdir t --no-rh --no-lh` |
| `--rh-only` | pctsurfcon:207 | same | `pctsurfcon --s subj --rh-only` |
| `--no-lh` | pctsurfcon:207 | same | `pctsurfcon --s subj --tmpdir t --no-rh --no-lh` |
| `--gm-proj-frac` (word) | pctsurfcon:212 | same | `pctsurfcon --gm-proj-frac 0.5 --s subj --rh-only` |
| `--gm-proj-abs` (word) | pctsurfcon:217 | same | `pctsurfcon --s subj --tmpdir t --no-rh --gm-proj-abs 1 --nearest` |
| `--wm-proj-abs` (word) | pctsurfcon:222 | same | `pctsurfcon --wm-proj-abs 1 --s subj --rh-only` |
| `--mgh` | pctsurfcon:227 | same | `pctsurfcon --mgh --s subj --rh-only` |
| `--mgz` | pctsurfcon:230 | same | `pctsurfcon --mgz --s subj --rh-only` |
| `--nii.gz` | pctsurfcon:233 | same | `pctsurfcon --nii.gz --s subj --rh-only` |
| `--nearest` | pctsurfcon:237 | same | `pctsurfcon --s subj --tmpdir t --no-rh --gm-proj-abs 1 --nearest` |
| `--trilin` | pctsurfcon:241 | same | `pctsurfcon --trilin --s subj --rh-only` |
| `--trilinear` | pctsurfcon:241 | same | `pctsurfcon --trilinear --s subj --rh-only` |
| `--neg` | pctsurfcon:246 | same | `pctsurfcon --neg --s subj --rh-only` |
| `--pos` | pctsurfcon:250 | same | `pctsurfcon --pos --s subj --rh-only` |
| `--pial` | pctsurfcon:254 | same | `pctsurfcon --pial --s subj --rh-only` |
| `--tmp` (word) | pctsurfcon:258 | same | `pctsurfcon --s subj --tmp t --no-rh --no-lh` |
| `--tmpdir` (word) | pctsurfcon:258 | same | `pctsurfcon --s subj --tmpdir t --no-rh --no-lh` |
| `--nocleanup` | pctsurfcon:265 | same | `pctsurfcon --s subj --no-rh --no-lh --nocleanup` |
| `--debug` | pctsurfcon:269 | differs | standard error, line 1: ['set echo = 1 ;'], larmorx [] (`pctsurfcon --debug --s subj --rh-only`) |
| `--nolog` | pctsurfcon:274 | same | `pctsurfcon --mov bold.mgh --reg reg.dat --b out --nolog` |
