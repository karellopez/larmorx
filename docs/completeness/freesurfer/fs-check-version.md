# fs-check-version, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | fs-check-version | same | `fs-check-version --version` |

## Options (7 of 9)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--o` (word) | fs-check-version:242 | same | `fs-check-version --o ans` |
| `--s` (word) | fs-check-version:247 | same | `fs-check-version --o ans --s s1` |
| `--sd` (word) | fs-check-version:252 | same | `fs-check-version --o ans --sd <D>/other` |
| `--require-match` | fs-check-version:257 | same | `fs-check-version --o ans --require-match` |
| `--no-require-match` | fs-check-version:261 | same | `fs-check-version --o ans --s s2 --no-require-match` |
| `--test` | fs-check-version:265 | same | `fs-check-version --test` |
| `--test-debug` | fs-check-version:265 | differs | standard output, line 3: ['setenv SUBJECTS_DIR fs-check-version-test-1475167'], larmorx ['setenv SUBJECTS_DIR fs-check-version-test-4082086']; standard error, line 1: ['set echo = 1 ;'], larmorx [] (`fs-check-version --test-debug`) |
| `--log` (word) | fs-check-version:358 | same | `fs-check-version --o ans --log x/one` |
| `--debug` | fs-check-version:363 | differs | standard output, line 5: ['-rwxr-xr-x 1 <user> <user> 18565 Mar 14 2026 fs-check-version'], larmorx ['freesurfer-linux-ubuntu22_x86_64-8.2.0-20260314-d932c45']; standard error, line 1: ['set echo = 1 ;'], larmorx [] (`fs-check-version --o o.txt --debug`) |
