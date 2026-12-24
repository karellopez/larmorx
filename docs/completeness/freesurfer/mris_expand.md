# mris_expand, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_expand.cpp | same | `mris_expand lh.white 0 lh.out` |

## Options (27 of 31)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-thickness` | mris_expand.cpp:264 | same | `mris_expand -thickness -navgs 2 0 lh.white 0 lh.out` |
| `-label` (word) | mris_expand.cpp:269 | same | `mris_expand -label part.label lh.white 1 lh.out` |
| `-convex` (float) | mris_expand.cpp:276 | same | `mris_expand -navgs 30 27 -convex 0.056 -nbrs 1 -n 3 lh.sheets 0.134 lh.out` |
| `-norm` (float) | mris_expand.cpp:282 | same | `mris_expand -convex x -norm y -max_spring z -curv w lh.white 0.5 lh.out` |
| `-max_spring` (float) | mris_expand.cpp:288 | same | `mris_expand -navgs 30 21 -max_spring 0.045 -location 0.570 -n 3 lh.sheets 0.029 lh.out` |
| `-nbrs` (int) | mris_expand.cpp:294 | same | `mris_expand -navgs 30 27 -convex 0.056 -nbrs 1 -n 3 lh.sheets 0.134 lh.out` |
| `-thickness_name` (word) | mris_expand.cpp:300 | same | `mris_expand -thickness -navgs 2 0 -thickness_name thin lh.white 0.5 lh.out` |
| `-navgs` (float, int) | mris_expand.cpp:306 | same | `mris_expand -navgs 0 0 lh.white 1 lh.out` |
| `-intensity` (float, word) | mris_expand.cpp:313 | same | `mris_expand -navgs 8 5 -intensity 111.923 t1.mgz rh.white 1.260 lh.out` |
| `-curv` (float) | mris_expand.cpp:322 | same | `mris_expand -label part.label -curv 0.5 lh.white 1 lh.out` |
| `-location` (float) | mris_expand.cpp:328 | same | `mris_expand -navgs 30 21 -max_spring 0.045 -location 0.570 -n 3 lh.sheets 0.029 lh.out` |
| `-nspring` (float) | mris_expand.cpp:334 | same | `mris_expand -navgs 1 1 -t 0.171 -nspring 0.106 lh.sheets -0.004 lh.out` |
| `-angle` (float) | mris_expand.cpp:340 | same | `mris_expand -orig outer -angle 0.1 lh.white 0.5 lh.out` |
| `-pangle` (float) | mris_expand.cpp:346 | same | `mris_expand -pangle 0.2 lh.white 0.5 lh.out` |
| `-spring_norm` (float) | mris_expand.cpp:352 | same | `mris_expand -navgs 8 2 -tspring 0.313 -spring_norm 0.082 -norm 0.835 -max_spring 0.079 lh.white -0.032 lh.out` |
| `-nltspring` (float) | mris_expand.cpp:358 | same | `mris_expand -nltspring 0.5 lh.white 0.5 lh.out` |
| `-tspring` (float) | mris_expand.cpp:364 | same | `mris_expand -navgs 8 5 -tspring 0.331 -intensity 123.451 t1.mgz rh.white 0.928 lh.out` |
| `-surf_repulse` (float) | mris_expand.cpp:370 | same | `mris_expand -surf_repulse 3 lh.white 0.5 lh.out` |
| `-wd` (word) | mris_expand.cpp:376 | same | `mris_expand -wd wd.mgz lh.white 0 lh.out` |
| `-pial` (word) | mris_expand.cpp:382 | same | `mris_expand -thickness -pial outer -navgs 3 1 -t 0.505 -curv 0.670 -tspring 0.326 -norm 0.519 -nbrs 1 rh.white -0.116 lh.out` |
| `-tmap` (float, float, float, int, word) | mris_expand.cpp:388 | same | `mris_expand -tmap map.nii.gz -navgs 2 2 -curv 0.497 -tspring 0.465 -norm 0.961 -max_spring 0.102 -angle 0.060 lh.white -0.184 lh.out` [FreeSurfer's result now; its stored one was another] |
| `-o` (word) | mris_expand.cpp:410 | same | `mris_expand -o nosuch lh.white 0.5 lh.out` |
| `-?` | mris_expand.cpp:415 | diagnostic |  |
| `-u` | mris_expand.cpp:415 | diagnostic |  |
| `-v` (int) | mris_expand.cpp:419 | diagnostic |  |
| `-r` (float) | mris_expand.cpp:424 | same | `mris_expand -r 3 lh.white 0.5 lh.out` |
| `-s` (float) | mris_expand.cpp:429 | same | `mris_expand -s 0.5 lh.white 1 lh.out` |
| `-t` (float) | mris_expand.cpp:434 | same | `mris_expand -t 5 lh.white 1 lh.out` |
| `-w` (int) | mris_expand.cpp:439 | diagnostic |  |
| `-a` (int) | mris_expand.cpp:446 | same | `mris_expand -a 5 lh.white 1 lh.out` |
| `-n` (int) | mris_expand.cpp:452 | same | `mris_expand -navgs 30 26 -curv 0.408 -n 2 lh.groove 1.823 lh.out` |

## Values (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-tmap random` | mris_expand.cpp:391 | same | `mris_expand -tmap random 0 .25 .75 3 -navgs 2 0 lh.white 0.5 lh.out` |
