# seg2cc, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | seg2cc | same | `seg2cc --version` | yes: `seg2cc --s s --nolog -lh` |

## Options (23 of 23, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--cc` (word) | seg2cc:198 | same | `seg2cc --s s --cc a.mgz --nocc aseg.auto_noCCseg --no-log --no-force-update --tmp tmp --cleanup` | yes |
| `--nocc` (word) | seg2cc:203 | same | `seg2cc --s s --cc a.mgz --nocc aseg.auto_noCCseg --no-log --no-force-update --tmp tmp --cleanup` | yes |
| `--s` (word) | seg2cc:208 | same | `seg2cc --s x--version` | yes: `seg2cc --s s --nolog -lh` |
| `--n` (word) | seg2cc:213 | same | `seg2cc --s s --n norm --ctab @FS@/FreeSurferColorLUT.txt --threads 2 --nolog --nocleanup` | yes |
| `--ctab` (word) | seg2cc:218 | same | `seg2cc --s s --n norm --ctab @FS@/FreeSurferColorLUT.txt --threads 2 --nolog --nocleanup` | yes |
| `--threads` (word) | seg2cc:223 | same | `seg2cc --s s --n norm --ctab @FS@/FreeSurferColorLUT.txt --threads 2 --nolog --nocleanup` | yes |
| `--expert` (word) | seg2cc:228 | dead | it always stops with `XOptsFiles: Undefined variable.`; both end alike: `seg2cc --expert` | - |
| `-lh` | seg2cc:237 | same | `seg2cc --s s -lh` | yes: `seg2cc --s s --nolog -lh` |
| `-lh-only` | seg2cc:237 | same | `seg2cc --s s -lh-only` | yes: `seg2cc --s s --nolog -lh-only` |
| `--lh-only` | seg2cc:237 | same | `seg2cc --s s --lh-only --rh-only` | yes: `seg2cc --s s --nolog --lh-only` |
| `-rh` | seg2cc:242 | same | `seg2cc --s s -rh` | yes: `seg2cc --s s --nolog -rh` |
| `-rh-only` | seg2cc:242 | same | `seg2cc --s s -rh-only` | yes: `seg2cc --s s --nolog -rh-only` |
| `--rh-only` | seg2cc:242 | same | `seg2cc --s s --lh-only --rh-only` | yes: `seg2cc --s s --nolog --rh-only` |
| `--log` (word) | seg2cc:248 | same | `seg2cc --s s --log my.log --force-update --tmpdir tmp` | yes |
| `--nolog` | seg2cc:253 | same | `seg2cc --s s --nolog -lh` | yes: `seg2cc --s s --nolog -lh` |
| `--no-log` | seg2cc:253 | same | `seg2cc --s s --no-log -lh` | yes |
| `--no-force-update` | seg2cc:258 | same | `seg2cc --s s --cc a.mgz --nocc aseg.auto_noCCseg --no-log --no-force-update --tmp tmp --cleanup` | yes |
| `--force-update` | seg2cc:261 | same | `seg2cc --s s --log my.log --force-update --tmpdir tmp` | yes |
| `--tmp` (word) | seg2cc:265 | same | `seg2cc --s s --cc a.mgz --nocc aseg.auto_noCCseg --no-log --no-force-update --tmp tmp --cleanup` | yes |
| `--tmpdir` (word) | seg2cc:265 | same | `seg2cc --s s --log my.log --force-update --tmpdir tmp` | yes |
| `--nocleanup` | seg2cc:272 | same | `seg2cc --s s --n norm --ctab @FS@/FreeSurferColorLUT.txt --threads 2 --nolog --nocleanup` | yes |
| `--cleanup` | seg2cc:276 | same | `seg2cc --s s --cc a.mgz --nocc aseg.auto_noCCseg --no-log --no-force-update --tmp tmp --cleanup` | yes |
| `--debug` | seg2cc:280 | diagnostic |  | - |
| `--normvol` | its help | help only | exit 1: ERROR: Flag --normvol unrecognized. (`seg2cc --normvol`) | - |
