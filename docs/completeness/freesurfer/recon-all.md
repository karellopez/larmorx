# recon-all, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

A row here says that both scripts read the option alike: after it, every variable and the environment are the same, and so are the messages. What recon-all then runs is compared whole in its own probe (`validation/probes/fs-recon-all/`: its runs, steps and calls) and on the recorded heads.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | recon-all | same | `recon-all -s edited -fill` |

## Options (484 of 485, 2 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-v8` | recon-all:424 | same | `recon-all -no-v8 -s s1 -curvHK -v8` |
| `--v8` | recon-all:424 | same | `recon-all -no-v8 -s s1 -curvHK --v8` |
| `-no-v8` | recon-all:429 | same | `recon-all -s hand -show-edits -no-v8` |
| `--no-v8` | recon-all:429 | same | `recon-all -no-v8 -s s1 -curvHK --no-v8` |
| `-v8` | recon-all:6045 | same | `recon-all -no-v8 -s s1 -curvHK -v8` |
| `--v8` | recon-all:6045 | same | `recon-all -no-v8 -s s1 -curvHK --v8` |
| `-no-v8` | recon-all:6050 | same | `recon-all -s hand -show-edits -no-v8` |
| `--no-v8` | recon-all:6050 | same | `recon-all -no-v8 -s s1 -curvHK --no-v8` |
| `-license` (word) | recon-all:6056 | same | `recon-all -no-v8 -s s1 -curvHK -license in/license.txt` |
| `-restart` (word) | recon-all:6065 | same | `recon-all -no-v8 -s s1 -curvHK -restart restart.tar` |
| `-no-cerebellum` | recon-all:6071 | same | `recon-all -no-v8 -s s1 -curvHK -no-cerebellum` |
| `-nocerebellum` | recon-all:6071 | same | `recon-all -no-v8 -s s1 -curvHK -nocerebellum` |
| `-NO-CEREBELLUM` | recon-all:6071 | same | `recon-all -no-v8 -s s1 -curvHK -NO-CEREBELLUM` |
| `-NOCEREBELLUM` | recon-all:6071 | same | `recon-all -no-v8 -s s1 -curvHK -NOCEREBELLUM` |
| `-lh` | recon-all:6077 | same | `recon-all -no-v8 -s s1 -curvHK -lh` |
| `-lh-only` | recon-all:6078 | same | `recon-all -no-v8 -s s1 -curvHK -lh-only` |
| `-rh` | recon-all:6082 | same | `recon-all -no-v8 -s s1 -curvHK -rh` |
| `-rh-only` | recon-all:6083 | same | `recon-all -no-v8 -s s1 -curvHK -rh-only` |
| `-subject` (word) | recon-all:6087 | same | `recon-all -no-v8 -s s1 -curvHK -subject tp1` |
| `-subjid` (word) | recon-all:6087 | same | `recon-all -autorecon2-volonly -openmp 8 -subjid tp1` |
| `-sid` (word) | recon-all:6087 | same | `recon-all -no-v8 -s s1 -curvHK -sid tp1` |
| `-s` (word) | recon-all:6087 | same | `recon-all -s edited -fill` |
| `--s` (word) | recon-all:6087 | same | `recon-all -no-v8 -s s1 -curvHK --s tp1` |
| `-sb` (word) | recon-all:6097 | same | `recon-all -no-v8 -s s1 -curvHK -sb tp1` |
| `-sd` (word) | recon-all:6106 | same | `recon-all -s s9 -all -sd other` |
| `-i` (word) | recon-all:6111 | same | `recon-all -no-v8 -s s1 -curvHK -i in/T1.mgz -s new` |
| `--i` (word) | recon-all:6111 | same | `recon-all -no-v8 -s s1 -curvHK --i in/T1.mgz -s new` |
| `-T2` (word) | recon-all:6138 | same | `recon-all -no-v8 -s s1 -curvHK -T2 in/T2.mgz` |
| `-t2` (word) | recon-all:6138 | same | `recon-all -no-v8 -s s1 -curvHK -t2 in/T2.mgz` |
| `-T2_max_inside` (word) | recon-all:6163 | same | `recon-all -no-v8 -s s1 -curvHK -T2_max_inside 5` |
| `-T2_min_inside` (word) | recon-all:6167 | same | `recon-all -no-v8 -s s1 -curvHK -T2_min_inside 5` |
| `-T2_min_outside` (word) | recon-all:6172 | same | `recon-all -no-v8 -s s1 -curvHK -T2_min_outside 5` |
| `-T2_max_outside` (word) | recon-all:6177 | same | `recon-all -no-v8 -s s1 -curvHK -T2_max_outside 5` |
| `-nsigma_below` (word) | recon-all:6182 | same | `recon-all -no-v8 -s s1 -curvHK -nsigma_below 5` |
| `-nsigma_above` (word) | recon-all:6187 | same | `recon-all -no-v8 -s s1 -curvHK -nsigma_above 5` |
| `-FLAIR` (word) | recon-all:6192 | same | `recon-all -no-v8 -s s1 -curvHK -FLAIR in/T2.mgz` |
| `-flair` (word) | recon-all:6192 | same | `recon-all -no-v8 -s s1 -curvHK -flair in/T2.mgz` |
| `-long` (word, word) | recon-all:6219 | same | `recon-all -long tp1 base1 -all` |
| `-longitudinal` (word, word) | recon-all:6219 | same | `recon-all -no-v8 -s s1 -curvHK -longitudinal tp1 base1` |
| `-uselongbasectrlvol` | recon-all:6234 | same | `recon-all -no-v8 -s s1 -curvHK -uselongbasectrlvol` |
| `-uselongbasewmedits` | recon-all:6238 | same | `recon-all -no-v8 -s s1 -curvHK -uselongbasewmedits` |
| `-long-samseg` (word, word) | recon-all:6242 | same | `recon-all -long-samseg base1 tp3 -autorecon2-samseg -autorecon3` |
| `-asegfusion` | recon-all:6264 | same | `recon-all -no-v8 -s s1 -curvHK -asegfusion` |
| `-noasegfusion` | recon-all:6268 | same | `recon-all -no-v8 -s s1 -curvHK -noasegfusion` |
| `-asegbase` | recon-all:6272 | same | `recon-all -no-v8 -s s1 -curvHK -asegbase` |
| `-noasegbase` | recon-all:6276 | same | `recon-all -no-v8 -s s1 -curvHK -noasegbase` |
| `-addtp` | recon-all:6280 | same | `recon-all -long tp3 base1 -all -addtp` |
| `-base-affine` | recon-all:6285 | same | `recon-all -base-affine base1 -base-tp tp1/ -all` |
| `-base` (word) | recon-all:6288 | same | `recon-all -base base1 -tp tp1 -all` |
| `-base-init` | recon-all:6296 | same | `recon-all -no-v8 -s s1 -curvHK -base-init` |
| `-nobase-init` | recon-all:6299 | same | `recon-all -no-v8 -s s1 -curvHK -nobase-init` |
| `-base-tp` (word) | recon-all:6303 | same | `recon-all -base-affine base1 -base-tp tp1/ -all` |
| `-tp` (word) | recon-all:6303 | same | `recon-all -base base1 -tp tp1 -all` |
| `-base-invol` (word) | recon-all:6320 | same | `recon-all -no-v8 -s s1 -curvHK -base-invol 5` |
| `-xmask` (word) | recon-all:6325 | same | `recon-all -no-v8 -s s1 -curvHK -xmask in/mask.mgz` |
| `-motioncor` | recon-all:6340 | same | `recon-all -no-v8 -s s1 -curvHK -motioncor` |
| `-mc` | recon-all:6340 | same | `recon-all -no-v8 -s s1 -curvHK -mc` |
| `-nomotioncor` | recon-all:6344 | same | `recon-all -no-v8 -s s1 -curvHK -nomotioncor` |
| `-nomc` | recon-all:6344 | same | `recon-all -no-v8 -s s1 -curvHK -nomc` |
| `-robust-motioncor` | recon-all:6349 | same | `recon-all -no-v8 -s s1 -curvHK -robust-motioncor` |
| `-motioncor-robust` | recon-all:6349 | same | `recon-all -no-v8 -s s1 -curvHK -motioncor-robust` |
| `-norobust-motioncor` | recon-all:6354 | same | `recon-all -no-v8 -s s1 -curvHK -norobust-motioncor` |
| `-nomotioncor-robust` | recon-all:6354 | same | `recon-all -no-v8 -s s1 -curvHK -nomotioncor-robust` |
| `-flirt-motioncor` | recon-all:6359 | same | `recon-all -no-v8 -s s1 -curvHK -flirt-motioncor` |
| `-motioncor-flirt` | recon-all:6359 | same | `recon-all -no-v8 -s s1 -curvHK -motioncor-flirt` |
| `-3T` | recon-all:6365 | same | `recon-all -no-v8 -s s1 -curvHK -3T` |
| `-3t` | recon-all:6365 | same | `recon-all -no-v8 -s s1 -curvHK -3t` |
| `-talairach` | recon-all:6371 | same | `recon-all -no-v8 -s s1 -curvHK -talairach` |
| `-talairach-nu` | recon-all:6374 | same | `recon-all -no-v8 -s s1 -curvHK -talairach-nu` |
| `-notalairach` | recon-all:6378 | same | `recon-all -no-v8 -s s1 -curvHK -notalairach` |
| `-no-talairach` | recon-all:6378 | same | `recon-all -no-v8 -s s1 -curvHK -no-talairach` |
| `-use-mritotal` | recon-all:6383 | same | `recon-all -no-v8 -s s1 -curvHK -use-mritotal` |
| `-schwartzya3t-atlas` | recon-all:6386 | same | `recon-all -no-v8 -s s1 -curvHK -schwartzya3t-atlas` |
| `-custom-tal-atlas` (word) | recon-all:6389 | same | `recon-all -no-v8 -s s1 -curvHK -custom-tal-atlas 5` |
| `-samseg-reg` | recon-all:6393 | same | `recon-all -no-v8 -s s1 -curvHK -samseg-reg` |
| `-tal-check` | recon-all:6397 | same | `recon-all -no-v8 -s s1 -curvHK -tal-check` |
| `-talairach-check` | recon-all:6397 | same | `recon-all -no-v8 -s s1 -curvHK -talairach-check` |
| `-talcheck` | recon-all:6397 | same | `recon-all -no-v8 -s s1 -curvHK -talcheck` |
| `-notal-check` | recon-all:6402 | same | `recon-all -no-v8 -s s1 -curvHK -notal-check` |
| `-notalairach-check` | recon-all:6402 | same | `recon-all -no-v8 -s s1 -curvHK -notalairach-check` |
| `-no-tal-check` | recon-all:6402 | same | `recon-all -no-v8 -s s1 -curvHK -no-tal-check` |
| `-no-talairach-check` | recon-all:6402 | same | `recon-all -no-v8 -s s1 -curvHK -no-talairach-check` |
| `-notalcheck` | recon-all:6402 | same | `recon-all -no-v8 -s s1 -curvHK -notalcheck` |
| `-no-talcheck` | recon-all:6402 | same | `recon-all -no-v8 -s s1 -curvHK -no-talcheck` |
| `-deface` | recon-all:6411 | same | `recon-all -no-v8 -s s1 -curvHK -deface` |
| `-nodeface` | recon-all:6414 | same | `recon-all -no-v8 -s s1 -curvHK -nodeface` |
| `-nuiterations` (word) | recon-all:6418 | same | `recon-all -no-v8 -s s1 -curvHK -nuiterations 5` |
| `-norm3diters` (word) | recon-all:6426 | same | `recon-all -no-v8 -s s1 -curvHK -norm3diters 5` |
| `-normmaxgrad` (word) | recon-all:6431 | same | `recon-all -no-v8 -s s1 -curvHK -normmaxgrad 5` |
| `-norm1-b` (word) | recon-all:6435 | same | `recon-all -no-v8 -s s1 -curvHK -norm1-b 5` |
| `-norm1-n` (word) | recon-all:6439 | same | `recon-all -no-v8 -s s1 -curvHK -norm1-n 5` |
| `-norm2-b` (word) | recon-all:6443 | same | `recon-all -no-v8 -s s1 -curvHK -norm2-b 5` |
| `-norm2-n` (word) | recon-all:6447 | same | `recon-all -no-v8 -s s1 -curvHK -norm2-n 5` |
| `-normalization` | recon-all:6452 | same | `recon-all -no-v8 -s s1 -curvHK -normalization` |
| `-nonormalization` | recon-all:6455 | same | `recon-all -no-v8 -s s1 -curvHK -nonormalization` |
| `-normalization2` | recon-all:6458 | same | `recon-all -no-v8 -s s1 -curvHK -normalization2` |
| `-nonormalization2` | recon-all:6461 | same | `recon-all -no-v8 -s s1 -curvHK -nonormalization2` |
| `-usecontrolpoints` | recon-all:6464 | same | `recon-all -no-v8 -s s1 -curvHK -usecontrolpoints` |
| `-maskbfs` | recon-all:6468 | same | `recon-all -no-v8 -s s1 -curvHK -maskbfs` |
| `-nomaskbfs` | recon-all:6471 | same | `recon-all -no-v8 -s s1 -curvHK -nomaskbfs` |
| `-skullstrip` | recon-all:6475 | same | `recon-all -no-v8 -s s1 -curvHK -skullstrip` |
| `-noskullstrip` | recon-all:6478 | same | `recon-all -no-v8 -s s1 -curvHK -noskullstrip` |
| `-multistrip` | recon-all:6482 | same | `recon-all -no-v8 -s s1 -curvHK -multistrip` |
| `-nomultistrip` | recon-all:6487 | same | `recon-all -no-v8 -s s1 -curvHK -nomultistrip` |
| `-watershed` | recon-all:6491 | same | `recon-all -s tp1 -all -watershed watershedonly` |
| `-wsless` | recon-all:6514 | same | `recon-all -no-v8 -s s1 -curvHK -wsless` |
| `-wsmore` | recon-all:6516 | same | `recon-all -no-v8 -s s1 -curvHK -wsmore` |
| `-wsatlas` | recon-all:6518 | same | `recon-all -no-v8 -s s1 -curvHK -wsatlas` |
| `-no-wsatlas` | recon-all:6520 | same | `recon-all -no-v8 -s s1 -curvHK -no-wsatlas` |
| `-wsthresh` (word) | recon-all:6522 | same | `recon-all -s tp1 -all -wsthresh 10` |
| `-wsseed` (word, word, word) | recon-all:6526 | same | `recon-all -no-v8 -s s1 -curvHK -wsseed 1 2 3` |
| `-wsgcaatlas` | recon-all:6531 | same | `recon-all -no-v8 -s s1 -curvHK -wsgcaatlas` |
| `-nowsgcaatlas` | recon-all:6533 | same | `recon-all -no-v8 -s s1 -curvHK -nowsgcaatlas` |
| `-no-wsgcaatlas` | recon-all:6533 | same | `recon-all -no-v8 -s s1 -curvHK -no-wsgcaatlas` |
| `-wstalxfm` | recon-all:6536 | same | `recon-all -no-v8 -s s1 -curvHK -wstalxfm` |
| `-no-wstalxfm` | recon-all:6538 | same | `recon-all -no-v8 -s s1 -curvHK -no-wstalxfm` |
| `-wscopy` | recon-all:6540 | same | `recon-all -no-v8 -s s1 -curvHK -wscopy` |
| `-gcut` | recon-all:6543 | same | `recon-all -no-v8 -s s1 -curvHK -gcut` |
| `-no-gcut` | recon-all:6547 | same | `recon-all -no-v8 -s s1 -curvHK -no-gcut` |
| `-nogcut` | recon-all:6547 | same | `recon-all -no-v8 -s s1 -curvHK -nogcut` |
| `-nuintensitycor` | recon-all:6552 | same | `recon-all -no-v8 -s s1 -curvHK -nuintensitycor` |
| `-nu_correct` | recon-all:6552 | same | `recon-all -no-v8 -s s1 -curvHK -nu_correct` |
| `-nonuintensitycor` | recon-all:6556 | same | `recon-all -no-v8 -s s1 -curvHK -nonuintensitycor` |
| `-nuintensitycor-mask` | recon-all:6560 | same | `recon-all -no-v8 -s s1 -curvHK -nuintensitycor-mask` |
| `-nuintensitycor-nomask` | recon-all:6564 | same | `recon-all -no-v8 -s s1 -curvHK -nuintensitycor-nomask` |
| `-nuintensitycor-mask-dilate` (word) | recon-all:6568 | same | `recon-all -no-v8 -s s1 -curvHK -nuintensitycor-mask-dilate 5` |
| `-nuintensitycor-mask-nodilate` | recon-all:6574 | same | `recon-all -no-v8 -s s1 -curvHK -nuintensitycor-mask-nodilate` |
| `-nuintensitycor-3T` | recon-all:6580 | same | `recon-all -no-v8 -s s1 -curvHK -nuintensitycor-3T` |
| `-nuintensitycor-3t` | recon-all:6580 | same | `recon-all -no-v8 -s s1 -curvHK -nuintensitycor-3t` |
| `-numakeuchar` | recon-all:6586 | same | `recon-all -no-v8 -s s1 -curvHK -numakeuchar` |
| `-no-numakeuchar` | recon-all:6589 | same | `recon-all -no-v8 -s s1 -curvHK -no-numakeuchar` |
| `-nonumakeuchar` | recon-all:6589 | same | `recon-all -no-v8 -s s1 -curvHK -nonumakeuchar` |
| `-gcareg` | recon-all:6594 | same | `recon-all -no-v8 -s s1 -curvHK -gcareg` |
| `-nogcareg` | recon-all:6597 | same | `recon-all -no-v8 -s s1 -curvHK -nogcareg` |
| `-emregmask` (word) | recon-all:6601 | same | `recon-all -no-v8 -s s1 -curvHK -emregmask in/mask.mgz` |
| `-canorm` | recon-all:6612 | same | `recon-all -no-v8 -s s1 -curvHK -canorm` |
| `-nocanorm` | recon-all:6615 | same | `recon-all -no-v8 -s s1 -curvHK -nocanorm` |
| `-canorm-usecps` | recon-all:6618 | same | `recon-all -no-v8 -s s1 -curvHK -canorm-usecps` |
| `-careg` | recon-all:6623 | same | `recon-all -no-v8 -s s1 -curvHK -careg` |
| `-nocareg` | recon-all:6626 | same | `recon-all -no-v8 -s s1 -curvHK -nocareg` |
| `-seg-wlo` (word) | recon-all:6630 | same | `recon-all -no-v8 -s s1 -curvHK -seg-wlo 5` |
| `-seg-ghi` (word) | recon-all:6634 | same | `recon-all -no-v8 -s s1 -curvHK -seg-ghi 5` |
| `-ca-align` | recon-all:6639 | same | `recon-all -no-v8 -s s1 -curvHK -ca-align` |
| `-no-ca-align` | recon-all:6642 | same | `recon-all -no-v8 -s s1 -curvHK -no-ca-align` |
| `-ca-align-after` | recon-all:6646 | same | `recon-all -no-v8 -s s1 -curvHK -ca-align-after` |
| `-no-ca-align-after` | recon-all:6649 | same | `recon-all -no-v8 -s s1 -curvHK -no-ca-align-after` |
| `-rmneck` | recon-all:6653 | same | `recon-all -no-v8 -s s1 -curvHK -rmneck` |
| `-normneck` | recon-all:6656 | same | `recon-all -no-v8 -s s1 -curvHK -normneck` |
| `-skull-lta` | recon-all:6660 | same | `recon-all -no-v8 -s s1 -curvHK -skull-lta` |
| `-noskull-lta` | recon-all:6663 | same | `recon-all -no-v8 -s s1 -curvHK -noskull-lta` |
| `-calabel` | recon-all:6667 | same | `recon-all -no-v8 -s s1 -curvHK -calabel` |
| `-nocalabel` | recon-all:6670 | same | `recon-all -no-v8 -s s1 -curvHK -nocalabel` |
| `-ccseg` | recon-all:6674 | same | `recon-all -no-v8 -s s1 -curvHK -ccseg` |
| `-no-ccseg` | recon-all:6677 | same | `recon-all -no-v8 -s s1 -curvHK -no-ccseg` |
| `-asegmerge` | recon-all:6682 | same | `recon-all -no-v8 -s s1 -curvHK -asegmerge` |
| `-no-asegmerge` | recon-all:6685 | same | `recon-all -no-v8 -s s1 -curvHK -no-asegmerge` |
| `-subcortseg` | recon-all:6690 | same | `recon-all -no-v8 -s s1 -curvHK -subcortseg` |
| `-nosubcortseg` | recon-all:6700 | same | `recon-all -no-v8 -s s1 -curvHK -nosubcortseg` |
| `-noaseg` | recon-all:6711 | same | `recon-all -no-v8 -s s1 -curvHK -noaseg` |
| `-noaseg-inorm2` | recon-all:6727 | same | `recon-all -no-v8 -s s1 -curvHK -noaseg-inorm2` |
| `-twm` (word) | recon-all:6731 | same | `recon-all -no-v8 -s s1 -curvHK -twm in/twm.dat` |
| `-gca-dir` (word) | recon-all:6741 | same | `recon-all -no-v8 -s s1 -curvHK -gca-dir <D>average` |
| `-gcs` (word) | recon-all:6746 | same | `recon-all -no-v8 -s s1 -curvHK -gcs DKaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs` |
| `-gcs-dir` (word) | recon-all:6751 | same | `recon-all -no-v8 -s s1 -curvHK -gcs-dir <D>average` |
| `-dkt2020` | recon-all:6756 | same | `recon-all -no-v8 -s s1 -curvHK -dkt2020` |
| `-segmentation` | recon-all:6760 | same | `recon-all -no-v8 -s s1 -curvHK -segmentation` |
| `-segment` | recon-all:6760 | same | `recon-all -no-v8 -s s1 -curvHK -segment` |
| `-nosegmentation` | recon-all:6764 | same | `recon-all -no-v8 -s s1 -curvHK -nosegmentation` |
| `-nosegment` | recon-all:6764 | same | `recon-all -no-v8 -s s1 -curvHK -nosegment` |
| `-fill` | recon-all:6769 | same | `recon-all -s edited -fill` |
| `-nofill` | recon-all:6772 | same | `recon-all -no-v8 -s s1 -curvHK -nofill` |
| `-allow-filled-edit` | recon-all:6776 | same | `recon-all -no-v8 -s s1 -curvHK -allow-filled-edit` |
| `-no-allow-filled-edit` | recon-all:6779 | same | `recon-all -s tp1 -fill -no-allow-filled-edit` |
| `-pons-crs` (word, word, word) | recon-all:6783 | same | `recon-all -no-v8 -s s1 -curvHK -pons-crs 1 2 3` |
| `-cc-crs` (word, word, word) | recon-all:6788 | same | `recon-all -no-v8 -s s1 -curvHK -cc-crs 1 2 3` |
| `-lh-crs` (word, word, word) | recon-all:6793 | same | `recon-all -no-v8 -s s1 -curvHK -lh-crs 1 2 3` |
| `-rh-crs` (word, word, word) | recon-all:6798 | same | `recon-all -no-v8 -s s1 -curvHK -rh-crs 1 2 3` |
| `-tessellate` | recon-all:6804 | same | `recon-all -no-v8 -s s1 -curvHK -tessellate` |
| `-tess` | recon-all:6804 | same | `recon-all -no-v8 -s s1 -curvHK -tess` |
| `-notessellate` | recon-all:6808 | same | `recon-all -no-v8 -s s1 -curvHK -notessellate` |
| `-notess` | recon-all:6808 | same | `recon-all -no-v8 -s s1 -curvHK -notess` |
| `-mps_n_averages` (word) | recon-all:6813 | same | `recon-all -no-v8 -s s1 -curvHK -mps_n_averages 5` |
| `-no-decimate` | recon-all:6827 | same | `recon-all -no-v8 -s s1 -curvHK -no-decimate` |
| `-noremesh` | recon-all:6836 | same | `recon-all -no-v8 -s s1 -curvHK -noremesh` |
| `-no-remesh` | recon-all:6836 | same | `recon-all -no-v8 -s s1 -curvHK -no-remesh` |
| `-no-ants-denoise` | recon-all:6846 | same | `recon-all -no-v8 -s s1 -curvHK -no-ants-denoise` |
| `-smooth1` | recon-all:6850 | same | `recon-all -no-v8 -s s1 -curvHK -smooth1` |
| `-nosmooth1` | recon-all:6853 | same | `recon-all -no-v8 -s s1 -curvHK -nosmooth1` |
| `-inflate1` | recon-all:6857 | same | `recon-all -no-v8 -s s1 -curvHK -inflate1` |
| `-noinflate1` | recon-all:6860 | same | `recon-all -no-v8 -s s1 -curvHK -noinflate1` |
| `-svinitinflated` | recon-all:6864 | same | `recon-all -no-v8 -s s1 -curvHK -svinitinflated` |
| `-nosvinitinflated` | recon-all:6867 | same | `recon-all -no-v8 -s s1 -curvHK -nosvinitinflated` |
| `-qsphere` | recon-all:6871 | same | `recon-all -no-v8 -s s1 -curvHK -qsphere` |
| `-noqsphere` | recon-all:6874 | same | `recon-all -no-v8 -s s1 -curvHK -noqsphere` |
| `-fix` | recon-all:6878 | same | `recon-all -no-v8 -s s1 -curvHK -fix` |
| `-nofix` | recon-all:6881 | same | `recon-all -no-v8 -s s1 -curvHK -nofix` |
| `-fix-with-ga` | recon-all:6885 | same | `recon-all -no-v8 -s s1 -curvHK -fix-with-ga` |
| `-fix-with-ga-errflag` | recon-all:6889 | same | `recon-all -no-v8 -s s1 -curvHK -fix-with-ga-errflag` |
| `-no-fix-with-ga` | recon-all:6895 | same | `recon-all -no-v8 -s s1 -curvHK -no-fix-with-ga` |
| `-fix-diag-only` | recon-all:6899 | diagnostic |  |
| `-use-old-fixer` | recon-all:6905 | same | `recon-all -no-v8 -s s1 -curvHK -use-old-fixer` |
| `-use-new-fixer` | recon-all:6910 | same | `recon-all -no-v8 -s s1 -curvHK -use-new-fixer` |
| `-white-preaparc` | recon-all:6915 | same | `recon-all -no-v8 -s s1 -curvHK -white-preaparc` |
| `-white.preaparc` | recon-all:6915 | same | `recon-all -no-v8 -s s1 -curvHK -white.preaparc` |
| `-nowhite-preaparc` | recon-all:6919 | same | `recon-all -no-v8 -s s1 -curvHK -nowhite-preaparc` |
| `-no-white-preaparc` | recon-all:6919 | same | `recon-all -no-v8 -s s1 -curvHK -no-white-preaparc` |
| `-cortex-label` | recon-all:6924 | same | `recon-all -no-v8 -s s1 -curvHK -cortex-label` |
| `-no-cortex-label` | recon-all:6927 | same | `recon-all -no-v8 -s s1 -curvHK -no-cortex-label` |
| `-whitesurfs` | recon-all:6931 | same | `recon-all -no-v8 -s s1 -curvHK -whitesurfs` |
| `-white` | recon-all:6931 | same | `recon-all -s conf2 -white` |
| `-nowhitesurfs` | recon-all:6935 | same | `recon-all -no-v8 -s s1 -curvHK -nowhitesurfs` |
| `-nowhite` | recon-all:6935 | same | `recon-all -no-v8 -s s1 -curvHK -nowhite` |
| `-high-myelin` (word) | recon-all:6940 | same | `recon-all -no-v8 -s s1 -curvHK -high-myelin 5` |
| `-smooth2` | recon-all:6946 | same | `recon-all -no-v8 -s s1 -curvHK -smooth2` |
| `-nosmooth2` | recon-all:6949 | same | `recon-all -no-v8 -s s1 -curvHK -nosmooth2` |
| `-autodetgwstats` | recon-all:6953 | same | `recon-all -no-v8 -s s1 -curvHK -autodetgwstats` |
| `-no-autodetgwstats` | recon-all:6956 | same | `recon-all -no-v8 -s s1 -curvHK -no-autodetgwstats` |
| `-noautodetgwstats` | recon-all:6956 | same | `recon-all -no-v8 -s s1 -curvHK -noautodetgwstats` |
| `-inflate2` | recon-all:6962 | same | `recon-all -no-v8 -s s1 -curvHK -inflate2` |
| `-noinflate2` | recon-all:6965 | same | `recon-all -no-v8 -s s1 -curvHK -noinflate2` |
| `-curvHK` | recon-all:6969 | same | `recon-all -no-v8 -s s1 -curvHK -v8` |
| `-nocurvHK` | recon-all:6972 | same | `recon-all -no-v8 -s s1 -curvHK -nocurvHK` (it undoes -curvHK: every variable the same, then nothing is left to do, status 1) |
| `-curvstats` | recon-all:6976 | same | `recon-all -no-v8 -s s1 -curvHK -curvstats` |
| `-nocurvstats` | recon-all:6979 | same | `recon-all -no-v8 -s s1 -curvHK -nocurvstats` |
| `-sphere` | recon-all:6983 | same | `recon-all -no-v8 -s s1 -curvHK -sphere` |
| `-nosphere` | recon-all:6986 | same | `recon-all -no-v8 -s s1 -curvHK -nosphere` |
| `-surfreg` | recon-all:6990 | same | `recon-all -no-v8 -s s1 -curvHK -surfreg` |
| `-nosurfreg` | recon-all:6993 | same | `recon-all -no-v8 -s s1 -curvHK -nosurfreg` |
| `-jacobian_white` | recon-all:6997 | same | `recon-all -no-v8 -s s1 -curvHK -jacobian_white` |
| `-nojacobian_white` | recon-all:7000 | same | `recon-all -no-v8 -s s1 -curvHK -nojacobian_white` |
| `-jacobian_dist0` | recon-all:7004 | same | `recon-all -no-v8 -s s1 -curvHK -jacobian_dist0` |
| `-nojacobian_dist0` | recon-all:7007 | same | `recon-all -no-v8 -s s1 -curvHK -nojacobian_dist0` |
| `-avgcurv` | recon-all:7011 | same | `recon-all -no-v8 -s s1 -curvHK -avgcurv` |
| `-noavgcurv` | recon-all:7014 | same | `recon-all -no-v8 -s s1 -curvHK -noavgcurv` |
| `-cortparc` | recon-all:7018 | same | `recon-all -no-v8 -s s1 -curvHK -cortparc` |
| `-nocortparc` | recon-all:7021 | same | `recon-all -no-v8 -s s1 -curvHK -nocortparc` |
| `-pialsurfs` | recon-all:7025 | same | `recon-all -no-v8 -s s1 -curvHK -pialsurfs` |
| `-pial` | recon-all:7025 | same | `recon-all -no-v8 -s s1 -curvHK -pial` |
| `-nopialsurfs` | recon-all:7029 | same | `recon-all -no-v8 -s s1 -curvHK -nopialsurfs` |
| `-nopial` | recon-all:7029 | same | `recon-all -no-v8 -s s1 -curvHK -nopial` |
| `-pial-noaparc` | recon-all:7034 | same | `recon-all -no-v8 -s s1 -curvHK -pial-noaparc` |
| `-pial_noaparc` | recon-all:7034 | same | `recon-all -no-v8 -s s1 -curvHK -pial_noaparc` |
| `-finalsurfs` | recon-all:7041 | same | `recon-all -no-v8 -s s1 -curvHK -finalsurfs` |
| `-nofinalsurfs` | recon-all:7047 | same | `recon-all -no-v8 -s s1 -curvHK -nofinalsurfs` |
| `-surfvolume` | recon-all:7052 | same | `recon-all -no-v8 -s s1 -curvHK -surfvolume` |
| `-cortribbon` | recon-all:7056 | same | `recon-all -cortribbon -parallel -T2pial -subjid tp1` |
| `-nocortribbon` | recon-all:7059 | same | `recon-all -no-v8 -s s1 -curvHK -nocortribbon` |
| `-parcstats` | recon-all:7063 | same | `recon-all -no-v8 -s s1 -curvHK -parcstats` |
| `-noparcstats` | recon-all:7066 | same | `recon-all -no-v8 -s s1 -curvHK -noparcstats` |
| `-cortparc2` | recon-all:7070 | same | `recon-all -no-v8 -s s1 -curvHK -cortparc2` |
| `-nocortparc2` | recon-all:7073 | same | `recon-all -no-v8 -s s1 -curvHK -nocortparc2` |
| `-parcstats2` | recon-all:7077 | same | `recon-all -no-v8 -s s1 -curvHK -parcstats2` |
| `-noparcstats2` | recon-all:7080 | same | `recon-all -no-v8 -s s1 -curvHK -noparcstats2` |
| `-cortparc3` | recon-all:7084 | same | `recon-all -no-v8 -s s1 -curvHK -cortparc3` |
| `-nocortparc3` | recon-all:7087 | same | `recon-all -no-v8 -s s1 -curvHK -nocortparc3` |
| `-parcstats3` | recon-all:7091 | same | `recon-all -no-v8 -s s1 -curvHK -parcstats3` |
| `-noparcstats3` | recon-all:7094 | same | `recon-all -no-v8 -s s1 -curvHK -noparcstats3` |
| `-pctsurfcon` | recon-all:7098 | same | `recon-all -no-v8 -s s1 -curvHK -pctsurfcon` |
| `-nopctsurfcon` | recon-all:7101 | same | `recon-all -no-v8 -s s1 -curvHK -nopctsurfcon` |
| `-no-pctsurfcon` | recon-all:7101 | same | `recon-all -no-v8 -s s1 -curvHK -no-pctsurfcon` |
| `-hyporelabel` | recon-all:7106 | same | `recon-all -no-v8 -s s1 -curvHK -hyporelabel` |
| `-nohyporelabel` | recon-all:7109 | same | `recon-all -no-v8 -s s1 -curvHK -nohyporelabel` |
| `-aparc2aseg` | recon-all:7113 | same | `recon-all -no-v8 -s s1 -curvHK -aparc2aseg` |
| `-noaparc2aseg` | recon-all:7116 | same | `recon-all -no-v8 -s s1 -curvHK -noaparc2aseg` |
| `-apas2aseg` | recon-all:7120 | same | `recon-all -no-v8 -s s1 -curvHK -apas2aseg` |
| `-noapas2aseg` | recon-all:7123 | same | `recon-all -no-v8 -s s1 -curvHK -noapas2aseg` |
| `-aparc+aseg-stats` | recon-all:7127 | same | `recon-all -no-v8 -s s1 -curvHK -aparc+aseg-stats` |
| `-no-aparc+aseg-stats` | recon-all:7130 | same | `recon-all -no-v8 -s s1 -curvHK -no-aparc+aseg-stats` |
| `-segstats` | recon-all:7134 | same | `recon-all -no-v8 -s s1 -curvHK -segstats` |
| `-nosegstats` | recon-all:7137 | same | `recon-all -no-v8 -s s1 -curvHK -nosegstats` |
| `-wmparc` | recon-all:7141 | same | `recon-all -no-v8 -s s1 -curvHK -wmparc` |
| `-nowmparc` | recon-all:7144 | same | `recon-all -no-v8 -s s1 -curvHK -nowmparc` |
| `-balabels` | recon-all:7148 | same | `recon-all -no-v8 -s s1 -curvHK -balabels` |
| `-ba_labels` | recon-all:7148 | same | `recon-all -no-v8 -s s1 -curvHK -ba_labels` |
| `-ba-labels` | recon-all:7148 | same | `recon-all -no-v8 -s s1 -curvHK -ba-labels` |
| `-label_ba` | recon-all:7148 | same | `recon-all -no-v8 -s s1 -curvHK -label_ba` |
| `-label_BA` | recon-all:7148 | same | `recon-all -no-v8 -s s1 -curvHK -label_BA` |
| `-nobalabels` | recon-all:7156 | same | `recon-all -no-v8 -s s1 -curvHK -nobalabels` |
| `-noba_labels` | recon-all:7156 | same | `recon-all -no-v8 -s s1 -curvHK -noba_labels` |
| `-noba-labels` | recon-all:7156 | same | `recon-all -no-v8 -s s1 -curvHK -noba-labels` |
| `-nolabel_ba` | recon-all:7156 | same | `recon-all -no-v8 -s s1 -curvHK -nolabel_ba` |
| `-nolabel_BA` | recon-all:7156 | same | `recon-all -no-v8 -s s1 -curvHK -nolabel_BA` |
| `-no_ba_labels` | recon-all:7156 | same | `recon-all -no-v8 -s s1 -curvHK -no_ba_labels` |
| `-no-ba-labels` | recon-all:7156 | same | `recon-all -no-v8 -s s1 -curvHK -no-ba-labels` |
| `-no_label_ba` | recon-all:7156 | same | `recon-all -no-v8 -s s1 -curvHK -no_label_ba` |
| `-no_label_BA` | recon-all:7156 | same | `recon-all -no-v8 -s s1 -curvHK -no_label_BA` |
| `-label_v1` | recon-all:7168 | same | `recon-all -no-v8 -s s1 -curvHK -label_v1` |
| `-label_V1` | recon-all:7168 | same | `recon-all -no-v8 -s s1 -curvHK -label_V1` |
| `-label-v1` | recon-all:7168 | same | `recon-all -no-v8 -s s1 -curvHK -label-v1` |
| `-label-V1` | recon-all:7168 | same | `recon-all -no-v8 -s s1 -curvHK -label-V1` |
| `-label_exvivo_ec_avg` | recon-all:7175 | same | `recon-all -no-v8 -s s1 -curvHK -label_exvivo_ec_avg` |
| `-label-exvivo-ec-avg` | recon-all:7175 | same | `recon-all -no-v8 -s s1 -curvHK -label-exvivo-ec-avg` |
| `-label_exvivo_EC_avg` | recon-all:7175 | same | `recon-all -no-v8 -s s1 -curvHK -label_exvivo_EC_avg` |
| `-label-exvivo-EC-avg` | recon-all:7175 | same | `recon-all -no-v8 -s s1 -curvHK -label-exvivo-EC-avg` |
| `-nolabel_exvivo_ec_avg` | recon-all:7182 | same | `recon-all -no-v8 -s s1 -curvHK -nolabel_exvivo_ec_avg` |
| `-nolabel-exvivo-ec-avg` | recon-all:7182 | same | `recon-all -no-v8 -s s1 -curvHK -nolabel-exvivo-ec-avg` |
| `-nolabel_exvivo_EC_avg` | recon-all:7182 | same | `recon-all -no-v8 -s s1 -curvHK -nolabel_exvivo_EC_avg` |
| `-nolabel-exvivo-EC-avg` | recon-all:7182 | same | `recon-all -no-v8 -s s1 -curvHK -nolabel-exvivo-EC-avg` |
| `-no_label_exvivo_ec_avg` | recon-all:7182 | same | `recon-all -no-v8 -s s1 -curvHK -no_label_exvivo_ec_avg` |
| `-no-label-exvivo-ec-avg` | recon-all:7182 | same | `recon-all -no-v8 -s s1 -curvHK -no-label-exvivo-ec-avg` |
| `-no_label_exvivo_EC_avg` | recon-all:7182 | same | `recon-all -no-v8 -s s1 -curvHK -no_label_exvivo_EC_avg` |
| `-no-label-exvivo-EC-avg` | recon-all:7182 | same | `recon-all -no-v8 -s s1 -curvHK -no-label-exvivo-EC-avg` |
| `-all` | recon-all:7198 | same | `recon-all -s tp1/ -all` |
| `-autorecon-all` | recon-all:7198 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon-all` |
| `-autorecon1` | recon-all:7251 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon1` |
| `-gcatrain-iter` (word, word) | recon-all:7261 | same | `recon-all -no-v8 -s s1 -curvHK -gcatrain-iter atlas/my.gca it1` |
| `-gcareg-iters` (word) | recon-all:7281 | same | `recon-all -no-v8 -s s1 -curvHK -gcareg-iters 5` |
| `-gcareg-tol` (word) | recon-all:7285 | same | `recon-all -no-v8 -s s1 -curvHK -gcareg-tol 5` |
| `-autorecon2` | recon-all:7290 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon2` |
| `-autorecon2-synthseg` | recon-all:7315 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon2-synthseg` |
| `-autorecon2-samseg` | recon-all:7315 | same | `recon-all -long-samseg base1 tp3 -autorecon2-samseg -autorecon3` |
| `-autorecon2-volonly` | recon-all:7336 | same | `recon-all -autorecon2-volonly -openmp 8 -subjid tp1` |
| `-autorecon2-perhemi` | recon-all:7350 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon2-perhemi` |
| `-autorecon2-surfonly` | recon-all:7350 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon2-surfonly` |
| `-autorecon2-surfsonly` | recon-all:7350 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon2-surfsonly` |
| `-autorecon2-surf` | recon-all:7350 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon2-surf` |
| `-autorecon2-surfs` | recon-all:7350 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon2-surfs` |
| `-autorecon2-inflate1` | recon-all:7369 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon2-inflate1` |
| `-autorecon2-cp` | recon-all:7386 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon2-cp` |
| `-autorecon2-noaseg` | recon-all:7386 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon2-noaseg` |
| `-autorecon2-wm` | recon-all:7392 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon2-wm` |
| `-autorecon2-fill` | recon-all:7392 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon2-fill` |
| `-autorecon2-filled` | recon-all:7392 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon2-filled` |
| `-autorecon-bfs` | recon-all:7411 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon-bfs` |
| `-autorecon-pial` | recon-all:7411 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon-pial` |
| `-autorecon3` | recon-all:7443 | same | `recon-all -autorecon3 -openmp 8 -subjid tp1` |
| `-autorecon3-T2pial` | recon-all:7468 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon3-T2pial` |
| `-T2pial-only` | recon-all:7468 | same | `recon-all -no-v8 -s s1 -curvHK -T2pial-only` |
| `-autorecon-hemi` (word) | recon-all:7487 | same | `recon-all -no-v8 -s s1 -curvHK -autorecon-hemi rh` |
| `-hemi` (word) | recon-all:7537 | same | `recon-all -no-v8 -s s1 -curvHK -hemi rh` |
| `-fixvertexarea` | recon-all:7550 | same | `recon-all -no-v8 -s s1 -curvHK -fixvertexarea` |
| `-nofixvertexarea` | recon-all:7553 | same | `recon-all -no-v8 -s s1 -curvHK -nofixvertexarea` |
| `-norandomness` | recon-all:7557 | same | `recon-all -no-v8 -s s1 -curvHK -norandomness` |
| `-randomness` | recon-all:7561 | same | `recon-all -no-v8 -s s1 -curvHK -randomness` |
| `-emreg-strip` | recon-all:7566 | same | `recon-all -no-v8 -s s1 -curvHK -emreg-strip` |
| `-no-emreg-strip` | recon-all:7569 | same | `recon-all -no-v8 -s s1 -curvHK -no-emreg-strip` |
| `-emreg-aseg` | recon-all:7576 | same | `recon-all -no-v8 -s s1 -curvHK -emreg-aseg` |
| `-no-emreg-aseg` | recon-all:7579 | same | `recon-all -no-v8 -s s1 -curvHK -no-emreg-aseg` |
| `-emreg` | recon-all:7584 | same | `recon-all -no-v8 -s s1 -curvHK -emreg` |
| `-no-emreg` | recon-all:7588 | same | `recon-all -s tp1 -all -no-emreg` |
| `-wmseg-from-aseg` | recon-all:7593 | same | `recon-all -no-v8 -s s1 -curvHK -wmseg-from-aseg` |
| `-no-wmseg-from-aseg` | recon-all:7598 | same | `recon-all -no-v8 -s s1 -curvHK -no-wmseg-from-aseg` |
| `-th3` | recon-all:7603 | same | `recon-all -no-v8 -s s1 -curvHK -th3` |
| `-no-th3` | recon-all:7606 | same | `recon-all -no-v8 -s s1 -curvHK -no-th3` |
| `-wsizemm` (word) | recon-all:7610 | same | `recon-all -no-v8 -s s1 -curvHK -wsizemm 5` |
| `-rng-seed` (word) | recon-all:7615 | same | `recon-all -no-v8 -s s1 -curvHK -rng-seed 5` |
| `-expert` (word) | recon-all:7621 | same | `recon-all -s tp1 -all -expert in/expert` |
| `-xopts-use` | recon-all:7629 | same | `recon-all -s edited -all -xopts-use` |
| `-xopts-clean` | recon-all:7632 | dead | always refused (FS-1811); by default larmorx removes the file; both end alike: `recon-all -s tp1 -all -xopts-clean` |
| `-xopts-overwrite` | recon-all:7635 | same | `recon-all -no-v8 -s s1 -curvHK -xopts-overwrite` |
| `-termscript` (word) | recon-all:7639 | same | `recon-all -no-v8 -s s1 -curvHK -termscript ls` |
| `-clean` | recon-all:7650 | same | `recon-all -no-v8 -s s1 -curvHK -clean` |
| `-clean-xopts` | recon-all:7669 | same | `recon-all -no-v8 -s s1 -curvHK -clean-xopts` |
| `-clean-cw256` | recon-all:7673 | same | `recon-all -no-v8 -s s1 -curvHK -clean-cw256` |
| `-clean-cp` | recon-all:7677 | same | `recon-all -no-v8 -s s1 -curvHK -clean-cp` |
| `-clean-twm` | recon-all:7681 | same | `recon-all -no-v8 -s s1 -curvHK -clean-twm` |
| `-clean-wm` | recon-all:7685 | same | `recon-all -no-v8 -s s1 -curvHK -clean-wm` |
| `-clean-filled` | recon-all:7689 | same | `recon-all -no-v8 -s s1 -curvHK -clean-filled` |
| `-clean-cpwm` | recon-all:7693 | same | `recon-all -no-v8 -s s1 -curvHK -clean-cpwm` |
| `-clean-wmcp` | recon-all:7693 | same | `recon-all -no-v8 -s s1 -curvHK -clean-wmcp` |
| `-clean-seed` | recon-all:7699 | same | `recon-all -no-v8 -s s1 -curvHK -clean-seed` |
| `-clean-tal` | recon-all:7703 | same | `recon-all -no-v8 -s s1 -curvHK -clean-tal` |
| `-clean-lta` | recon-all:7707 | same | `recon-all -no-v8 -s s1 -curvHK -clean-lta` |
| `-clean-pfh` | recon-all:7711 | same | `recon-all -no-v8 -s s1 -curvHK -clean-pfh` |
| `-clean-bm` | recon-all:7715 | same | `recon-all -no-v8 -s s1 -curvHK -clean-bm` |
| `-clean-aseg` | recon-all:7719 | same | `recon-all -no-v8 -s s1 -curvHK -clean-aseg` |
| `-clean-bfse` | recon-all:7723 | same | `recon-all -no-v8 -s s1 -curvHK -clean-bfse` |
| `-clean-T2` | recon-all:7727 | same | `recon-all -no-v8 -s s1 -curvHK -clean-T2` |
| `-clean-FLAIR` | recon-all:7731 | same | `recon-all -no-v8 -s s1 -curvHK -clean-FLAIR` |
| `-superclean` | recon-all:7735 | same | `recon-all -no-v8 -s s1 -curvHK -superclean` |
| `-super-clean` | recon-all:7735 | same | `recon-all -no-v8 -s s1 -curvHK -super-clean` |
| `-waitfor` (word) | recon-all:7740 | same | `recon-all -no-v8 -s s1 -curvHK -waitfor in/T1.mgz` |
| `-notify` (word) | recon-all:7745 | same | `recon-all -no-v8 -s s1 -curvHK -notify <D>/record.txt` |
| `-mail` (word) | recon-all:7750 | same | `recon-all -no-v8 -s s1 -curvHK -mail 5` |
| `-status` (word) | recon-all:7755 | same | `recon-all -no-v8 -s s1 -curvHK -status <D>/record.txt` |
| `-noappendlog` | recon-all:7760 | same | `recon-all -no-v8 -s s1 -curvHK -noappendlog` |
| `-noappendstatus` | recon-all:7764 | same | `recon-all -no-v8 -s s1 -curvHK -noappendstatus` |
| `-noappend` | recon-all:7768 | same | `recon-all -no-v8 -s s1 -curvHK -noappend` |
| `-done` (word) | recon-all:7773 | same | `recon-all -no-v8 -s s1 -curvHK -done <D>/record.txt` |
| `-log` (word) | recon-all:7779 | same | `recon-all -s hand -show-edits -no-v8 -log <D>/my.log` |
| `-nolog` | recon-all:7784 | same | `recon-all -s hand -show-edits -no-v8 -nolog` |
| `-csurfdir` (word) | recon-all:7788 | same | `recon-all -no-v8 -s s1 -curvHK -csurfdir fsh` |
| `-patch` (word) | recon-all:7799 | same | `recon-all -no-v8 -s s1 -curvHK -patch atlas` |
| `-dontrun` | recon-all:7809 | same | `recon-all -s hand -show-edits -no-v8 -dontrun` |
| `-onlyversions` | recon-all:7813 | same | `recon-all -no-v8 -s s1 -curvHK -onlyversions` |
| `-allowcoredump` | recon-all:7817 | same | `recon-all -no-v8 -s s1 -curvHK -allowcoredump` |
| `-noisrunning` | recon-all:7821 | same | `recon-all -no-v8 -s s1 -curvHK -noisrunning` |
| `-no-isrunning` | recon-all:7821 | same | `recon-all -no-v8 -s s1 -curvHK -no-isrunning` |
| `-chunk` | recon-all:7826 | same | `recon-all -no-v8 -s s1 -curvHK -chunk` |
| `-no-chunk` | recon-all:7829 | same | `recon-all -no-v8 -s s1 -curvHK -no-chunk` |
| `-sbatch` (word) | recon-all:7833 | not shown | it submits the run to a cluster with `sbatch` (exit 1: (`recon-all -s tp1 -sbatch part`)) |
| `-sbatch-jobname` (word) | recon-all:7839 | same | `recon-all -no-v8 -s s1 -curvHK -sbatch-jobname 5` |
| `-sbatch-account` (word) | recon-all:7844 | same | `recon-all -no-v8 -s s1 -curvHK -sbatch-account acc` |
| `-no-sbatch` | recon-all:7849 | same | `recon-all -no-v8 -s s1 -curvHK -no-sbatch` |
| `-force-update` | recon-all:7853 | same | `recon-all -no-v8 -s s1 -curvHK -force-update` |
| `-verbose` | recon-all:7857 | same | `recon-all -no-v8 -s s1 -curvHK -verbose` (tcsh's echo of the script's own lines on standard error is no result of it: larmorx names each program it starts there; the rest the same) |
| `-echo` | recon-all:7861 | same | `recon-all -no-v8 -s s1 -curvHK -echo` (tcsh's echo of the script's own lines on standard error is no result of it: larmorx names each program it starts there; the rest the same) |
| `-debug` | recon-all:7865 | diagnostic |  |
| `-umask` (word) | recon-all:7870 | same | `recon-all -s tp1 -all -umask 99` |
| `-grp` | recon-all:7875 | same | `recon-all -grp -version` |
| `-cm` | recon-all:7885 | same | `recon-all -no-v8 -s s1 -curvHK -cm` |
| `-conform-dc` | recon-all:7890 | same | `recon-all -no-v8 -s s1 -curvHK -conform-dc` |
| `-highres` | recon-all:7895 | same | `recon-all -no-v8 -s s1 -curvHK -highres` |
| `-hires` | recon-all:7895 | same | `recon-all -no-v8 -s s1 -curvHK -hires` |
| `-conf2hires` | recon-all:7906 | same | `recon-all -no-v8 -s s1 -curvHK -conf2hires` |
| `-use-aseg` | recon-all:7920 | same | `recon-all -no-v8 -s s1 -curvHK -use-aseg` |
| `-no-use-aseg` | recon-all:7924 | same | `recon-all -no-v8 -s s1 -curvHK -no-use-aseg` |
| `-noneg` | recon-all:7928 | same | `recon-all -no-v8 -s s1 -curvHK -noneg` |
| `-nothicken` | recon-all:7932 | same | `recon-all -no-v8 -s s1 -curvHK -nothicken` |
| `-uncompress` | recon-all:7936 | same | `recon-all -no-v8 -s s1 -curvHK -uncompress` |
| `-bigventricles` | recon-all:7940 | same | `recon-all -no-v8 -s s1 -curvHK -bigventricles` |
| `-nobigventricles` | recon-all:7944 | same | `recon-all -no-v8 -s s1 -curvHK -nobigventricles` |
| `-secondpassrenorm` | recon-all:7948 | same | `recon-all -no-v8 -s s1 -curvHK -secondpassrenorm` |
| `-mprage` | recon-all:7952 | same | `recon-all -no-v8 -s s1 -curvHK -mprage` |
| `-no-mprage` | recon-all:7956 | same | `recon-all -s tp1 -all -washu_mprage -no-mprage` |
| `-washu_mprage` | recon-all:7960 | same | `recon-all -s tp1 -all -washu_mprage -no-mprage` |
| `-cw256` | recon-all:7964 | same | `recon-all -no-v8 -s s1 -curvHK -cw256` |
| `-nowmsa` | recon-all:7968 | same | `recon-all -no-v8 -s s1 -curvHK -nowmsa` |
| `-avgcurvtifpath` (word) | recon-all:7972 | same | `recon-all -no-v8 -s s1 -curvHK -avgcurvtifpath <D>average` |
| `-avgcurvtif` (word) | recon-all:7977 | same | `recon-all -no-v8 -s s1 -curvHK -avgcurvtif folding.atlas.acfb40.noaparc.i12.2016-08-02.tif` |
| `-qcache` | recon-all:7982 | same | `recon-all -no-v8 -s s1 -curvHK -qcache` |
| `-smooth-cortex-only` | recon-all:7986 | same | `recon-all -no-v8 -s s1 -curvHK -smooth-cortex-only` |
| `-no-smooth-cortex-only` | recon-all:7990 | same | `recon-all -no-v8 -s s1 -curvHK -no-smooth-cortex-only` |
| `-measure` (word, word) | recon-all:7994 | same | `recon-all -no-v8 -s s1 -curvHK -measure 5` |
| `-measuredir` (word) | recon-all:8004 | same | `recon-all -no-v8 -s s1 -curvHK -measuredir 5` |
| `-fwhm` (word) | recon-all:8009 | same | `recon-all -no-v8 -s s1 -curvHK -fwhm 5` |
| `-target` (word) | recon-all:8014 | same | `recon-all -no-v8 -s s1 -curvHK -target 5` |
| `-vno_match_check` | recon-all:8019 | same | `recon-all -no-v8 -s s1 -curvHK -vno_match_check` |
| `-vno_check` | recon-all:8019 | same | `recon-all -no-v8 -s s1 -curvHK -vno_check` |
| `-vno-check` | recon-all:8019 | same | `recon-all -no-v8 -s s1 -curvHK -vno-check` |
| `-make` (word) | recon-all:8025 | dead | it says that it is no longer supported and ends with status 1; both end alike: `recon-all -s tp1 -make all` |
| `-time` | recon-all:8033 | same | `recon-all -no-v8 -s s1 -curvHK -time` |
| `-notime` | recon-all:8037 | same | `recon-all -no-v8 -s s1 -curvHK -notime` |
| `-lgi` | recon-all:8041 | same | `recon-all -no-v8 -s s1 -curvHK -lgi` |
| `-lGI` | recon-all:8041 | same | `recon-all -no-v8 -s s1 -curvHK -lGI` |
| `-localGI` | recon-all:8041 | same | `recon-all -no-v8 -s s1 -curvHK -localGI` |
| `-use-concat-lta-tal` | recon-all:8047 | same | `recon-all -no-v8 -s s1 -curvHK -use-concat-lta-tal` |
| `-show-edits` | recon-all:8051 | same | `recon-all -s hand -show-edits -no-v8` |
| `-show_edits` | recon-all:8051 | same | `recon-all -no-v8 -s s1 -curvHK -show_edits` |
| `-showedits` | recon-all:8051 | same | `recon-all -no-v8 -s s1 -curvHK -showedits` |
| `-parallel` | recon-all:8057 | same | `recon-all -s tp1 -parallel -no-v8` |
| `-openmp` (word) | recon-all:8068 | same | `recon-all -autorecon2-volonly -openmp 8 -subjid tp1` |
| `-threads` (word) | recon-all:8068 | same | `recon-all -no-v8 -s s1 -curvHK -threads 5` |
| `--threads` (word) | recon-all:8068 | same | `recon-all -no-v8 -s s1 -curvHK --threads 5` |
| `-nthreads` (word) | recon-all:8068 | same | `recon-all -no-v8 -s s1 -curvHK -nthreads 5` |
| `-itkthreads` (word) | recon-all:8078 | same | `recon-all -s tp1 -parallel -itkthreads 3` |
| `-subfields` | recon-all:8084 | same | `recon-all -no-v8 -s s1 -curvHK -subfields` |
| `-hippo-subfields` | recon-all:8090 | dead | it says that the subfields are scripts of their own now and ends with status 1; both end alike: `recon-all -s tp1 -hippo-subfields` |
| `-hippocampal-subfields-T1` | recon-all:8090 | dead | it says that the subfields are scripts of their own now and ends with status 1; both end alike: `recon-all -no-v8 -s s1 -curvHK -hippocampal-subfields-T1` |
| `-hippocampal-subfields-T1T2` | recon-all:8090 | dead | it says that the subfields are scripts of their own now and ends with status 1; both end alike: `recon-all -no-v8 -s s1 -curvHK -hippocampal-subfields-T1T2` |
| `-hippocampal-subfields-T2` | recon-all:8090 | dead | it says that the subfields are scripts of their own now and ends with status 1; both end alike: `recon-all -no-v8 -s s1 -curvHK -hippocampal-subfields-T2` |
| `-brainstem-structures` | recon-all:8114 | same | `recon-all -s tp1 -all -brainstem-structures` |
| `-cubic` | recon-all:8129 | same | `recon-all -no-v8 -s s1 -curvHK -cubic` |
| `-nocubic` | recon-all:8132 | same | `recon-all -no-v8 -s s1 -curvHK -nocubic` |
| `-no-cubic` | recon-all:8132 | same | `recon-all -no-v8 -s s1 -curvHK -no-cubic` |
| `-no_cubic` | recon-all:8132 | same | `recon-all -no-v8 -s s1 -curvHK -no_cubic` |
| `-fix_mtl` | recon-all:8138 | same | `recon-all -no-v8 -s s1 -curvHK -fix_mtl` |
| `-fix-mtl` | recon-all:8138 | same | `recon-all -no-v8 -s s1 -curvHK -fix-mtl` |
| `-nofix_mtl` | recon-all:8142 | same | `recon-all -no-v8 -s s1 -curvHK -nofix_mtl` |
| `-nofix-mtl` | recon-all:8142 | same | `recon-all -no-v8 -s s1 -curvHK -nofix-mtl` |
| `-no_fix_mtl` | recon-all:8142 | same | `recon-all -no-v8 -s s1 -curvHK -no_fix_mtl` |
| `-no-fix-mtl` | recon-all:8142 | same | `recon-all -no-v8 -s s1 -curvHK -no-fix-mtl` |
| `-T2pial` | recon-all:8149 | same | `recon-all -cortribbon -parallel -T2pial -subjid tp1` |
| `-t2pial` | recon-all:8149 | same | `recon-all -no-v8 -s s1 -curvHK -t2pial` |
| `-noT2pial` | recon-all:8153 | same | `recon-all -no-v8 -s s1 -curvHK -noT2pial` |
| `-no-T2pial` | recon-all:8153 | same | `recon-all -no-v8 -s s1 -curvHK -no-T2pial` |
| `-no_T2pial` | recon-all:8153 | same | `recon-all -no-v8 -s s1 -curvHK -no_T2pial` |
| `-no-t2pial` | recon-all:8153 | same | `recon-all -no-v8 -s s1 -curvHK -no-t2pial` |
| `-no_t2pial` | recon-all:8153 | same | `recon-all -no-v8 -s s1 -curvHK -no_t2pial` |
| `-FLAIRpial` | recon-all:8161 | same | `recon-all -no-v8 -s s1 -curvHK -FLAIRpial` |
| `-flairpial` | recon-all:8161 | same | `recon-all -no-v8 -s s1 -curvHK -flairpial` |
| `-noFLAIRpial` | recon-all:8165 | same | `recon-all -no-v8 -s s1 -curvHK -noFLAIRpial` |
| `-no-FLAIRpial` | recon-all:8165 | same | `recon-all -no-v8 -s s1 -curvHK -no-FLAIRpial` |
| `-no_FLAIRpial` | recon-all:8165 | same | `recon-all -no-v8 -s s1 -curvHK -no_FLAIRpial` |
| `-no-flairpial` | recon-all:8165 | same | `recon-all -no-v8 -s s1 -curvHK -no-flairpial` |
| `-no_flairpial` | recon-all:8165 | same | `recon-all -no-v8 -s s1 -curvHK -no_flairpial` |
| `-bbr-init-coreg` | recon-all:8173 | same | `recon-all -no-v8 -s s1 -curvHK -bbr-init-coreg` |
| `-bbr-init-fsl` | recon-all:8176 | same | `recon-all -no-v8 -s s1 -curvHK -bbr-init-fsl` |
| `-bbr-init-spm` | recon-all:8179 | same | `recon-all -no-v8 -s s1 -curvHK -bbr-init-spm` |
| `-bbr-init-rr` | recon-all:8182 | same | `recon-all -no-v8 -s s1 -curvHK -bbr-init-rr` |
| `-bbr-init-header` | recon-all:8185 | same | `recon-all -no-v8 -s s1 -curvHK -bbr-init-header` |
| `-bbr-init-best` | recon-all:8188 | same | `recon-all -no-v8 -s s1 -curvHK -bbr-init-best` |
| `-version` | its help | same | `recon-all -version` |
| `-help` | its help | same | `recon-all -help` (prints and stops) |
| `-gca` (gcafile) | its help | same | `recon-all -no-v8 -s s1 -curvHK -gca RB_all_2019_10_25.talxfm.mni305.gca` |
| `-gca-skull` (gcafile) | its help | same | `recon-all -no-v8 -s s1 -curvHK -gca-skull RB_all_withskull_2019_10_22.talxfm.mni305.gca` |
| `-no-orig-pial` | its help | same | `recon-all -no-orig-pial -version` |
