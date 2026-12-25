# pctsurfcon, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | pctsurfcon | same | `pctsurfcon --s subj --rh-only` | yes |

## Options (30 of 30, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--s` (word) | pctsurfcon:162 | same | `pctsurfcon --s subj --rh-only` | yes |
| `--fsvol` (word) | pctsurfcon:168 | same | `pctsurfcon --fsvol rawavg --s subj --rh-only` | yes |
| `--mov` (word) | pctsurfcon:173 | same | `pctsurfcon --mov bold.mgh --reg reg.dat --b out --nolog` | yes: `pctsurfcon --mov bold.mgh --reg reg.dat --b out --nolog` |
| `--reg` (word) | pctsurfcon:182 | same | `pctsurfcon --mov bold.mgh --reg reg.dat --b out --nolog` | yes: `pctsurfcon --mov bold.mgh --reg reg.dat --b out --nolog` |
| `--b` (word) | pctsurfcon:193 | same | `pctsurfcon --mov bold.mgh --reg reg.dat --b out --nolog` | yes: `pctsurfcon --mov bold.mgh --reg reg.dat --b out --nolog` |
| `--no-mask` | pctsurfcon:198 | same | `pctsurfcon --no-mask --s subj --rh-only` | yes |
| `--lh-only` | pctsurfcon:202 | same | `pctsurfcon --s subj --tmpdir t --lh-only --no-lh` | yes |
| `--no-rh` | pctsurfcon:202 | same | `pctsurfcon --s subj --tmpdir t --no-rh --no-lh` | yes |
| `--rh-only` | pctsurfcon:207 | same | `pctsurfcon --s subj --rh-only` | yes |
| `--no-lh` | pctsurfcon:207 | same | `pctsurfcon --s subj --tmpdir t --no-rh --no-lh` | yes |
| `--gm-proj-frac` (word) | pctsurfcon:212 | same | `pctsurfcon --gm-proj-frac 0.5 --s subj --rh-only` | yes |
| `--gm-proj-abs` (word) | pctsurfcon:217 | same | `pctsurfcon --s subj --tmpdir t --no-rh --gm-proj-abs 1 --nearest` | yes |
| `--wm-proj-abs` (word) | pctsurfcon:222 | same | `pctsurfcon --wm-proj-abs 1 --s subj --rh-only` | yes |
| `--mgh` | pctsurfcon:227 | same | `pctsurfcon --mgh --s subj --rh-only` | yes |
| `--mgz` | pctsurfcon:230 | same | `pctsurfcon --mgz --s subj --rh-only` | yes |
| `--nii.gz` | pctsurfcon:233 | same | `pctsurfcon --nii.gz --s subj --rh-only` | yes |
| `--nearest` | pctsurfcon:237 | same | `pctsurfcon --s subj --tmpdir t --no-rh --gm-proj-abs 1 --nearest` | yes |
| `--trilin` | pctsurfcon:241 | same | `pctsurfcon --trilin --s subj --rh-only` | yes |
| `--trilinear` | pctsurfcon:241 | same | `pctsurfcon --trilinear --s subj --rh-only` | yes |
| `--neg` | pctsurfcon:246 | same | `pctsurfcon --neg --s subj --rh-only` | yes |
| `--pos` | pctsurfcon:250 | same | `pctsurfcon --pos --s subj --rh-only` | yes |
| `--pial` | pctsurfcon:254 | same | `pctsurfcon --pial --s subj --rh-only` | yes |
| `--tmp` (word) | pctsurfcon:258 | same | `pctsurfcon --s subj --tmp t --no-rh --no-lh` | yes |
| `--tmpdir` (word) | pctsurfcon:258 | same | `pctsurfcon --s subj --tmpdir t --no-rh --no-lh` | yes |
| `--nocleanup` | pctsurfcon:265 | same | `pctsurfcon --s subj --no-rh --no-lh --nocleanup` | yes |
| `--debug` | pctsurfcon:269 | diagnostic |  | - |
| `--nolog` | pctsurfcon:274 | same | `pctsurfcon --mov bold.mgh --reg reg.dat --b out --nolog` | yes: `pctsurfcon --mov bold.mgh --reg reg.dat --b out --nolog` |
| `--nii` (.gz) | its help | help only | exit 1: ERROR: Flag --nii unrecognized. (`pctsurfcon --nii`) | - |
| `--version` | its help | same | `pctsurfcon --version` | yes |
| `--help` | its help | same | `pctsurfcon --help --version` | yes |
| `--o` (outbase.) | its help | help only | exit 1: ERROR: Flag --o unrecognized. (`pctsurfcon --o`) | - |
