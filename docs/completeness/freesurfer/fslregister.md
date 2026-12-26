# fslregister, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | fslregister | same | `fslregister --s a --mov func.mgz --reg out.dat` | yes: `fslregister --s sub-01 --mov bold.nii.gz --reg out.dat --tmp keep --cleanup --betmov --no-trans --maxangle 0` |

## Options (43 of 43, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--s` (word) | fslregister:412 | same | `fslregister --s a --mov func.mgz --reg out.dat` | yes: `fslregister --s sub-01 --mov bold.nii.gz --reg out.dat --tmp keep --cleanup --betmov --no-trans --maxangle 0` |
| `--fsvol` (word) | fslregister:417 | same | `fslregister --s a --mov func.mgz --reg out.dat --fsvol orig.mgz --no-trans --maxangle 0` | long |
| `--mov` (word) | fslregister:424 | same | `fslregister --s a --mov func.mgz --reg out.dat` | yes: `fslregister --s sub-01 --mov bold.nii.gz --reg out.dat --tmp keep --cleanup --betmov --no-trans --maxangle 0` |
| `--out` (word) | fslregister:429 | same | `fslregister --s a --mov func.mgz --reg out.dat --out moved.mgz --no-trans --maxangle 0` | long |
| `--dof` (word) | fslregister:434 | same | `fslregister --s a --mov func.mgz --reg out.dat --dof 7 --no-trans --maxangle 0` | long |
| `--bins` (word) | fslregister:439 | same | `fslregister --s a --mov func.mgz --reg out.dat --bins 64 --no-trans --maxangle 0` | long |
| `--niters` (word) | fslregister:444 | same | `fslregister --s a --mov func.mgz --reg out.dat --niters 0 --no-trans --maxangle 0` | long |
| `--cost` (word) | fslregister:449 | same | `fslregister --s a --mov func.mgz --reg out.dat --cost mutualinfo --no-trans --maxangle 0` | long |
| `--maxangle` (word) | fslregister:454 | same | `fslregister --s sub-01 --mov func.mgz --reg out.dat --no-trans --maxangle 0` | yes: `fslregister --s sub-01 --mov bold.nii.gz --reg out.dat --tmp keep --cleanup --betmov --no-trans --maxangle 0` |
| `--betfunc` | fslregister:459 | dead | it starts `betfunc`, a program FSL 6 does not have: both stop with `ERROR: bet mov`; both end alike: `fslregister --betfunc --s a --mov func.mgz --reg out.dat` | - |
| `--betmov` | fslregister:464 | same | `fslregister --s a --mov func.mgz --reg out.dat --betmov --no-trans --maxangle 0` | yes: `fslregister --s sub-01 --mov bold.nii.gz --reg out.dat --tmp keep --cleanup --betmov --no-trans --maxangle 0` |
| `--nobetmov` | fslregister:468 | same | `fslregister --s a --mov func.mgz --reg out.dat --betmov --nobetmov --no-trans --maxangle 0` | long |
| `--betfvalue` (word) | fslregister:472 | same | `fslregister --s a --mov func.mgz --reg out.dat --betmov --betfvalue 0.4 --no-trans --maxangle 0` | long |
| `--betref` | fslregister:477 | same | `fslregister --s a --mov func.mgz --reg out.dat --no-trans --maxangle 0 --betref` | long |
| `--noinitxfm` | fslregister:481 | same | `fslregister --s a --mov func.mgz --reg out.dat --noinitxfm --no-trans --maxangle 0` | long |
| `--initxfm` | fslregister:485 | same | `fslregister --s a --mov func.mgz --reg out.dat --noinitxfm --initxfm --no-trans --maxangle 0` | long |
| `--initfslmat` (word) | fslregister:489 | same | `fslregister --s a --mov func.mgz --reg out.dat --initfslmat init.mat` | long |
| `--trans` | fslregister:499 | same | `fslregister --s a --mov turned.nii.gz --reg out.dat --niters 1 --nobetmov --allow-swap --trans --nolog` | long |
| `--notrans` | fslregister:503 | same | `fslregister --s sub-01 --mov func.mgz --reg out.dat --notrans --maxangle 0` | long |
| `--no-trans` | fslregister:503 | same | `fslregister --s sub-01 --mov func.mgz --reg out.dat --no-trans --maxangle 0` | yes: `fslregister --s sub-01 --mov bold.nii.gz --reg out.dat --tmp keep --cleanup --betmov --no-trans --maxangle 0` |
| `--allow-swap` | fslregister:508 | same | `fslregister --s a --mov turned.nii.gz --reg out.dat --no-allow-swap --allow-swap --no-trans --maxangle 0` | long |
| `--noallow-swap` | fslregister:512 | same | `fslregister --s a --mov turned.nii.gz --reg out.dat --noallow-swap --no-trans --maxangle 0` | long |
| `--no-allow-swap` | fslregister:512 | same | `fslregister --s Bert --mov three.mgz --reg out.dat --no-trans --no-allow-swap` | long |
| `--fslmat` (word) | fslregister:517 | same | `fslregister --s a --mov func.mgz --reg out.dat --fslmat my.mat --no-trans --maxangle 0` | long |
| `--template-out` (word) | fslregister:522 | same | `fslregister --s Bert --mov three.mgz --reg out.dat --maxangle 0 --fsvol brainmask.mgz --template-out template.nii.gz` | long |
| `--frame` (word) | fslregister:527 | same | `fslregister --s a --mov three.mgz --reg out.dat --frame 2 --no-trans --maxangle 0` | long |
| `--mid-frame` | fslregister:532 | same | `fslregister --s a --mov three.mgz --reg out.dat --mid-frame --no-trans --maxangle 0` | long |
| `--reg` (word) | fslregister:536 | same | `fslregister --s a --mov func.mgz --reg out.dat` | yes: `fslregister --s sub-01 --mov bold.nii.gz --reg out.dat --tmp keep --cleanup --betmov --no-trans --maxangle 0` |
| `--lta` (word) | fslregister:541 | same | `fslregister --s Bert --mov func.mgz --reg old.dat --maxangle 0 --lta out.lta --no-trans` | yes: `fslregister --s sub-01 --mov turned.nii.gz --reg out.dat --tmp keep --cleanup --lta out.lta` |
| `--bbr` (word) | fslregister:546 | same | `fslregister --s r --mov func.mgz --reg out.dat --bbr bbr.dat --no-trans --maxangle 0` | long |
| `--segreg` (word) | fslregister:546 | same | `fslregister --s a --mov func.mgz --reg out.dat --segreg bbr.dat --bbr-no-mask --no-trans --maxangle 0` | long |
| `--bbr-mask` | fslregister:552 | same | `fslregister --s a --mov func.mgz --reg out.dat --bbr bbr.dat --bbr-no-mask --bbr-mask --no-trans --maxangle 0` | long |
| `--bbr-no-mask` | fslregister:555 | same | `fslregister --s a --mov func.mgz --reg out.dat --segreg bbr.dat --bbr-no-mask --no-trans --maxangle 0` | long |
| `--tmp` (word) | fslregister:559 | same | `fslregister --s a --mov func.mgz --reg out.dat --tmp keep --no-trans --maxangle 0` | yes: `fslregister --s sub-01 --mov bold.nii.gz --reg out.dat --tmp keep --cleanup --betmov --no-trans --maxangle 0` |
| `--no-new-schedule` | fslregister:565 | same | `fslregister --s a --mov func.mgz --reg out.dat --no-new-schedule --no-trans --maxangle 0` | long |
| `--verbose` (word) | fslregister:569 | same | `fslregister --s a --mov func.mgz --reg out.dat --verbose 1 --no-trans --maxangle 0` | long |
| `--nocleanup` | fslregister:574 | same | `fslregister --s a --mov func.mgz --reg out.dat --nocleanup --no-trans --maxangle 0` [FreeSurfer's result now; its stored one was another] | long |
| `--cleanup` | fslregister:578 | same | `fslregister --s a --mov func.mgz --reg out.dat --tmp keep --cleanup --initfslmat init.mat` | yes: `fslregister --s sub-01 --mov bold.nii.gz --reg out.dat --tmp keep --cleanup --betmov --no-trans --maxangle 0` |
| `--no-log` | fslregister:582 | same | `fslregister --s a --mov func.mgz --reg out.dat --no-log --no-trans --maxangle 0` | long |
| `--nolog` | fslregister:582 | same | `fslregister --s sub-01 --mov func.mgz --reg old.dat --maxangle 0 --no-trans --nolog` | long |
| `--debug` | fslregister:587 | diagnostic |  | - |
| `--version` | its help | same | `fslregister --version` | long |
| `--help` | its help | same | `fslregister --help` (prints and stops) | - |
| `--fslreg` (fsl.init.mat) | its help | help only | exit 1: ERROR: Flag --fslreg unrecognized. (`fslregister --fslreg`) | - |
