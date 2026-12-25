# fscalc, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | fscalc | same | `fscalc --version` |

## Options (14 of 15)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-o` (word) | fscalc:175 | same | `fscalc vol/a.mgz add vol/b.mgz -o o/s.mgz` |
| `--o` (word) | fscalc:175 | same | `fscalc vol/a.mgz sqr --o o/s.mgz` |
| `-odt` (word) | fscalc:181 | same | `fscalc in.mgz add b.mgz -odt float --o o.mgz` |
| `--odt` (word) | fscalc:181 | same | `fscalc 1e3 sub vol/a.mgz --o o/s.mgz --odt float` |
| `--float` | fscalc:187 | same | `fscalc vol/a.mgz add vol/b.mgz --o o/s.mgz --float` |
| `-float` | fscalc:187 | same | `fscalc in.mgz add b.mgz -float --o o.mgz` |
| `--log` (word) | fscalc:192 | same | `fscalc vol/a.mgz add vol/b.mgz --o o/s.mgz --log f.log` |
| `--nolog` | fscalc:197 | same | `fscalc vol/a.mgz add vol/b.mgz --o o/s.mgz --nolog` |
| `--no-log` | fscalc:197 | same | `fscalc in.mgz add b.mgz --o o.mgz --no-log` |
| `--tmp` (word) | fscalc:202 | same | `fscalc in.mgz add b.mgz --o o.mgz --tmp tmp --cleanup` |
| `--tmpdir` (word) | fscalc:202 | same | `fscalc vol/a.mgz add vol/b.mgz --o o/s.mgz --tmpdir ft` |
| `--nocleanup` | fscalc:209 | same | `fscalc vol/a.mgz add vol/b.mgz --o o/s.mgz --nocleanup` |
| `--cleanup` | fscalc:213 | same | `fscalc in.mgz add b.mgz --o o.mgz --tmp tmp --cleanup` |
| `--no-run` | fscalc:217 | same | `fscalc vol/a.mgz add vol/b.mgz --o o/s.mgz --no-run` |
| `--debug` | fscalc:221 | differs | standard error, line 1: ['set echo = 1 ;'], larmorx ["Saving result to './tmp.…/tmp.mgh' (type = MGH ) [ ok ]"] (`fscalc --debug in.mgz add b.mgz -odt float --o o.mgz`) |
