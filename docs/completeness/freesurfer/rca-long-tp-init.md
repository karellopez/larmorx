# rca-long-tp-init, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | rca-long-tp-init | same | `rca-long-tp-init -version` |

## Options (24 of 24, 2 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-sd` (word) | rca-long-tp-init:322 | same | `rca-long-tp-init -long t1 b1 -sd <D>/subjects` |
| `-long` (word, word) | rca-long-tp-init:329 | same | `rca-long-tp-init -long t1 b1` |
| `-longitudinal` (word, word) | rca-long-tp-init:329 | same | `rca-long-tp-init -longitudinal t1 b1 -nolog` |
| `-long-samseg` (word, word) | rca-long-tp-init:344 | same | `rca-long-tp-init -long-samseg b1 seg1 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status` |
| `-subject` (word) | rca-long-tp-init:365 | same | `rca-long-tp-init -long t1 b1 -subject other -nolog` |
| `-subjid` (word) | rca-long-tp-init:365 | same | `rca-long-tp-init -long t1 b1 -subjid other -nolog` |
| `-sid` (word) | rca-long-tp-init:365 | same | `rca-long-tp-init -long t1 b1 -sid other -nolog` |
| `-s` (word) | rca-long-tp-init:365 | same | `rca-long-tp-init -long t1 b1 -s other -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status` |
| `-sb` (word) | rca-long-tp-init:375 | same | `rca-long-tp-init -long t1 b1 -sb deep/er -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status` |
| `-uselongbasectrlvol` | rca-long-tp-init:383 | same | `rca-long-tp-init -long t1 b1 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -uselongbasectrlvol` |
| `-hemi` (word) | rca-long-tp-init:387 | same | `rca-long-tp-init -long t1 b1 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -hemi lh` |
| `-expert` (word) | rca-long-tp-init:396 | same | `rca-long-tp-init -long t1 b1 -expert in/long` |
| `-conf2hires` | rca-long-tp-init:404 | same | `rca-long-tp-init -long t1 b1 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -conf2hires` |
| `-dontrun` | rca-long-tp-init:413 | same | `rca-long-tp-init -long t1 b1 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -dontrun` |
| `--force-update` | rca-long-tp-init:417 | same | `rca-long-tp-init -long t1 b4 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -cp-force -no-cp-force --force-update` |
| `-log` (word) | rca-long-tp-init:421 | same | `rca-long-tp-init -long t1 b1 -log a.log -cf b.cmd` |
| `-cf` (word) | rca-long-tp-init:426 | same | `rca-long-tp-init -long t1 b1 -cf <D>a.cmd` |
| `-sf` (word) | rca-long-tp-init:431 | same | `rca-long-tp-init -long t1 b4 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status` |
| `-cp-fp` | rca-long-tp-init:436 | same | `rca-long-tp-init -long t1 b1 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -cp-fp` |
| `-no-cp-fp` | rca-long-tp-init:439 | same | `rca-long-tp-init -long t1 b1 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -cp-fp -no-cp-fp` |
| `-cp-force` | rca-long-tp-init:443 | same | `rca-long-tp-init -long t1 b4 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -cp-force` |
| `-no-cp-force` | rca-long-tp-init:446 | same | `rca-long-tp-init -long t1 b4 -log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status -cp-force -no-cp-force --force-update` |
| `-nolog` | rca-long-tp-init:450 | same | `rca-long-tp-init -longitudinal t1 b1 -nolog` |
| `-no-log` | rca-long-tp-init:450 | same | `rca-long-tp-init -long t1 b1 -no-log` |
| `-debug` | rca-long-tp-init:455 | diagnostic |  |
| `--debug` | rca-long-tp-init:455 | diagnostic |  |
