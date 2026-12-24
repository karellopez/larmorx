# rca-surfreg, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | rca-surfreg | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --dontrun` |

## Options (35 of 36)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--s` (word) | rca-surfreg:186 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --dontrun` |
| `-s` (word) | rca-surfreg:186 | same | `rca-surfreg -s done --log lf.log --tif-path atlas --tif-name t.mgh -lh --long base --force --usenoneg -dontrun` |
| `-sd` (word) | rca-surfreg:192 | same | `rca-surfreg -sd more --s reg --log lf.log --tif-path atlas --tif-name t.mgh -rh -dontrun` |
| `--sd` (word) | rca-surfreg:192 | same | `rca-surfreg --sd more --s reg --log lf.log --tif-path atlas --tif-name t.mgh -rh -dontrun` |
| `--sdir` (word) | rca-surfreg:192 | same | `rca-surfreg --sdir more --s reg --log lf.log --tif-path atlas --tif-name t.mgh -rh -dontrun` |
| `--threads` (word) | rca-surfreg:199 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --threads 2 -dontrun` |
| `-threads` (word) | rca-surfreg:199 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh -dontrun --rh -threads 2 -usenoneg --long base` |
| `--tif-path` (word) | rca-surfreg:207 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --dontrun` |
| `-tif-path` (word) | rca-surfreg:207 | same | `rca-surfreg --s reg --log lf.log -tif-path atlas --tif-name t.mgh --dontrun` |
| `--tif-name` (word) | rca-surfreg:213 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --dontrun` |
| `-tif-name` (word) | rca-surfreg:213 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas -tif-name t.mgh --dontrun` |
| `--josa` | rca-surfreg:219 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --josa --dontrun` |
| `-josa` | rca-surfreg:219 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh -josa -dontrun --lh --force` |
| `--lh` | rca-surfreg:224 | same | `rca-surfreg --s done --log lf.log --tif-path atlas --tif-name t.mgh -expert quick.txt --lh` |
| `-lh` | rca-surfreg:224 | same | `rca-surfreg -s done --log lf.log --tif-path atlas --tif-name t.mgh -lh --long base --force --usenoneg -dontrun` |
| `--rh` | rca-surfreg:229 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh -dontrun --rh -threads 2 -usenoneg --long base` |
| `-rh` | rca-surfreg:229 | same | `rca-surfreg --sd more --s reg --log lf.log --tif-path atlas --tif-name t.mgh -rh -dontrun` |
| `-long` (word) | rca-surfreg:234 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh -dontrun --rh -threads 2 -usenoneg -long base` |
| `--long` (word) | rca-surfreg:234 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh -dontrun --rh -threads 2 -usenoneg --long base` |
| `--usenoneg` | rca-surfreg:241 | same | `rca-surfreg -s done --log lf.log --tif-path atlas --tif-name t.mgh -lh --long base --force --usenoneg -dontrun` |
| `-usenoneg` | rca-surfreg:241 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh -dontrun --rh -threads 2 -usenoneg --long base` |
| `-dontrun` | rca-surfreg:246 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --lh -dontrun` |
| `--dontrun` | rca-surfreg:246 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --dontrun` |
| `-expert` (word) | rca-surfreg:251 | same | `rca-surfreg --s done --log lf.log --tif-path atlas --tif-name t.mgh -expert quick.txt --lh` |
| `--force` | rca-surfreg:259 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh -josa -dontrun --lh --force` |
| `--no-force` | rca-surfreg:262 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --lh --dontrun --force --no-force --o x --i y --tmp z --tmpdir z --nocleanup --clea...` |
| `--log` (word) | rca-surfreg:266 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --dontrun` |
| `--nolog` | rca-surfreg:271 | same | `rca-surfreg --s reg --lh -dontrun --nolog` |
| `--no-log` | rca-surfreg:271 | same | `rca-surfreg --s reg --lh -dontrun --no-log -threads 3` |
| `--o` (word) | rca-surfreg:276 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --lh --dontrun --force --no-force --o x --i y --tmp z --tmpdir z --nocleanup --clea...` |
| `--i` (word) | rca-surfreg:282 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --lh --dontrun --force --no-force --o x --i y --tmp z --tmpdir z --nocleanup --clea...` |
| `--tmp` (word) | rca-surfreg:288 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --lh --dontrun --force --no-force --o x --i y --tmp z --tmpdir z --nocleanup --clea...` |
| `--tmpdir` (word) | rca-surfreg:288 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --lh --dontrun --force --no-force --o x --i y --tmp z --tmpdir z --nocleanup --clea...` |
| `--nocleanup` | rca-surfreg:295 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --lh --dontrun --force --no-force --o x --i y --tmp z --tmpdir z --nocleanup --clea...` |
| `--cleanup` | rca-surfreg:299 | same | `rca-surfreg --s reg --log lf.log --tif-path atlas --tif-name t.mgh --lh --dontrun --force --no-force --o x --i y --tmp z --tmpdir z --nocleanup --clea...` |
| `--debug` | rca-surfreg:303 | differs | standard error, line 1: ['set echo = 1 ;'], larmorx [] (`rca-surfreg --debug --s reg --log lf.log --tif-path atlas --tif-name t.mgh --dontrun`) |
