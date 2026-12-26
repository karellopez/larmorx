# fscalc, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | fscalc | same | `fscalc --version` | yes: `fscalc in.mgz add b.mgz -odt float --o o.mgz` |

## Options (19 of 19, 2 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-o` (word) | fscalc:175 | same | `fscalc vol/a.mgz add vol/b.mgz -o o/s.mgz` | yes: `fscalc in.mgz add b.mgz -odt float -o o.mgz` |
| `--o` (word) | fscalc:175 | same | `fscalc vol/a.mgz sqr --o o/s.mgz` | yes: `fscalc in.mgz add b.mgz -odt float --o o.mgz` |
| `-odt` (word) | fscalc:181 | same | `fscalc in.mgz add b.mgz -odt float --o o.mgz` | yes |
| `--odt` (word) | fscalc:181 | same | `fscalc 1e3 sub vol/a.mgz --o o/s.mgz --odt float` | yes: `fscalc in.mgz add b.mgz --odt float --o o.mgz` |
| `--float` | fscalc:187 | same | `fscalc vol/a.mgz add vol/b.mgz --o o/s.mgz --float` | yes: `fscalc in.mgz add b.mgz --float --o o.mgz` |
| `-float` | fscalc:187 | same | `fscalc in.mgz add b.mgz -float --o o.mgz` | yes |
| `--log` (word) | fscalc:192 | same | `fscalc vol/a.mgz add vol/b.mgz --o o/s.mgz --log f.log` | - |
| `--nolog` | fscalc:197 | same | `fscalc vol/a.mgz add vol/b.mgz --o o/s.mgz --nolog` | yes: `fscalc in.mgz add b.mgz --o o.mgz --nolog` |
| `--no-log` | fscalc:197 | same | `fscalc in.mgz add b.mgz --o o.mgz --no-log` | yes |
| `--tmp` (word) | fscalc:202 | same | `fscalc in.mgz add b.mgz --o o.mgz --tmp tmp --cleanup` | yes |
| `--tmpdir` (word) | fscalc:202 | same | `fscalc vol/a.mgz add vol/b.mgz --o o/s.mgz --tmpdir ft` | yes: `fscalc in.mgz add b.mgz --o o.mgz --tmpdir tmp --cleanup` |
| `--nocleanup` | fscalc:209 | same | `fscalc vol/a.mgz add vol/b.mgz --o o/s.mgz --nocleanup` | yes: `fscalc --nocleanup in.mgz add b.mgz -odt float --o o.mgz` |
| `--cleanup` | fscalc:213 | same | `fscalc in.mgz add b.mgz --o o.mgz --tmp tmp --cleanup` | yes |
| `--no-run` | fscalc:217 | same | `fscalc vol/a.mgz add vol/b.mgz --o o/s.mgz --no-run` | yes: `fscalc --no-run in.mgz add b.mgz -odt float --o o.mgz` |
| `--debug` | fscalc:221 | diagnostic |  | - |
| `--output` (<outputCurvFile>) | its help | help only | exit 1: ERROR: cannot find --output (`fscalc --output 0.5 in.mgz add b.mgz -odt float --o o.mgz`) | - |
| `--label` (<FreeSurferLabelFile>) | its help | help only | exit 1: ERROR: cannot find --label (`fscalc --label 0.5 in.mgz add b.mgz -odt float --o o.mgz`) | - |
| `--version` | its help | same | `fscalc --version` | yes: `fscalc --version in.mgz add b.mgz -odt float --o o.mgz` |
| `-v` | its help | same | `fscalc -v` (prints and stops) | - |
| `--verbosity` (<value>) | its help | diagnostic |  | - |
| `--help` | its help | same | `fscalc --help` (prints and stops) | - |
