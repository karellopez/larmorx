# seg2cc, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | seg2cc | same | `seg2cc --version` |

## Options (22 of 23)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--cc` (word) | seg2cc:198 | same | `seg2cc --s s --cc a.mgz --nocc aseg.auto_noCCseg --no-log --no-force-update --tmp tmp --cleanup` |
| `--nocc` (word) | seg2cc:203 | same | `seg2cc --s s --cc a.mgz --nocc aseg.auto_noCCseg --no-log --no-force-update --tmp tmp --cleanup` |
| `--s` (word) | seg2cc:208 | same | `seg2cc --s x--version` |
| `--n` (word) | seg2cc:213 | same | `seg2cc --s s --n norm --ctab @FS@/FreeSurferColorLUT.txt --threads 2 --nolog --nocleanup` |
| `--ctab` (word) | seg2cc:218 | same | `seg2cc --s s --n norm --ctab @FS@/FreeSurferColorLUT.txt --threads 2 --nolog --nocleanup` |
| `--threads` (word) | seg2cc:223 | same | `seg2cc --s s --n norm --ctab @FS@/FreeSurferColorLUT.txt --threads 2 --nolog --nocleanup` |
| `--expert` (word) | seg2cc:228 | dead | the script names a variable it never set, `XOptsFiles` (scripts/seg2cc:234); both end alike: `seg2cc --expert` |
| `-lh` | seg2cc:237 | same | `seg2cc --s s -lh` |
| `-lh-only` | seg2cc:237 | same | `seg2cc --s s -lh-only` |
| `--lh-only` | seg2cc:237 | same | `seg2cc --s s --lh-only --rh-only` |
| `-rh` | seg2cc:242 | same | `seg2cc --s s -rh` |
| `-rh-only` | seg2cc:242 | same | `seg2cc --s s -rh-only` |
| `--rh-only` | seg2cc:242 | same | `seg2cc --s s --lh-only --rh-only` |
| `--log` (word) | seg2cc:248 | same | `seg2cc --s s --log my.log --force-update --tmpdir tmp` |
| `--nolog` | seg2cc:253 | same | `seg2cc --s s --n norm --ctab @FS@/FreeSurferColorLUT.txt --threads 2 --nolog --nocleanup` |
| `--no-log` | seg2cc:253 | same | `seg2cc --s s --cc a.mgz --nocc aseg.auto_noCCseg --no-log --no-force-update --tmp tmp --cleanup` |
| `--no-force-update` | seg2cc:258 | same | `seg2cc --s s --cc a.mgz --nocc aseg.auto_noCCseg --no-log --no-force-update --tmp tmp --cleanup` |
| `--force-update` | seg2cc:261 | same | `seg2cc --s s --log my.log --force-update --tmpdir tmp` |
| `--tmp` (word) | seg2cc:265 | same | `seg2cc --s s --cc a.mgz --nocc aseg.auto_noCCseg --no-log --no-force-update --tmp tmp --cleanup` |
| `--tmpdir` (word) | seg2cc:265 | same | `seg2cc --s s --log my.log --force-update --tmpdir tmp` |
| `--nocleanup` | seg2cc:272 | same | `seg2cc --s s --n norm --ctab @FS@/FreeSurferColorLUT.txt --threads 2 --nolog --nocleanup` |
| `--cleanup` | seg2cc:276 | same | `seg2cc --s s --cc a.mgz --nocc aseg.auto_noCCseg --no-log --no-force-update --tmp tmp --cleanup` |
| `--debug` | seg2cc:280 | differs | standard error, line 1: ['set echo = 1 ;'], larmorx [] (`seg2cc --s s --nolog --debug`) |
