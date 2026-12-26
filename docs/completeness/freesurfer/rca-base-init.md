# rca-base-init, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | rca-base-init | same | `rca-base-init --version` |

## Options (16 of 16, 2 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-s` (word) | rca-base-init:330 | same | `rca-base-init -s n1 -tp t1 -tp t2 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -nobase-init` |
| `-sd` (word) | rca-base-init:335 | same | `rca-base-init -base n1 -tp t1 -sd <D>/subjects` |
| `-base-affine` | rca-base-init:340 | same | `rca-base-init -base-affine n1 -tp t1 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status` |
| `-base` (word) | rca-base-init:343 | same | `rca-base-init -base n1 -tp t1/` |
| `-base-init` | rca-base-init:351 | same | `rca-base-init -base n1 -tp t1 -tp t2 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -nobase-init -base-init -noskullstrip` |
| `-nobase-init` | rca-base-init:354 | same | `rca-base-init -s n1 -tp t1 -tp t2 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -nobase-init` |
| `-base-tp` (word) | rca-base-init:358 | same | `rca-base-init -base n1 -base-tp t1 -tp t2 -tp t3 -tp t1 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -base-invol nu.mgz` |
| `-tp` (word) | rca-base-init:358 | same | `rca-base-init -base n1 -tp t1/` |
| `-base-invol` (word) | rca-base-init:375 | same | `rca-base-init -base n1 -base-tp t1 -tp t2 -tp t3 -tp t1 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -base-invol nu.mgz` |
| `-skullstrip` | rca-base-init:380 | same | `rca-base-init -base n1 -tp t1 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -noskullstrip -skullstrip` |
| `-noskullstrip` | rca-base-init:383 | same | `rca-base-init -base n1 -tp t1 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -noskullstrip -skullstrip` |
| `-log` (word) | rca-base-init:387 | same | `rca-base-init -base n1/ -tp t1 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status` |
| `-cf` (word) | rca-base-init:392 | same | `rca-base-init -base n1 -tp t1 -cf <D>a.cmd -sf <D>x` |
| `-sf` (word) | rca-base-init:397 | same | `rca-base-init -base n1 -tp t1 -cf <D>a.cmd -sf <D>x` |
| `-nolog` | rca-base-init:402 | same | `rca-base-init -base n1 -tp t1 -nolog` |
| `-no-log` | rca-base-init:402 | same | `rca-base-init -base n1 -tp t1 -no-log` |
| `-debug` | rca-base-init:407 | diagnostic |  |
| `--debug` | rca-base-init:407 | diagnostic |  |
