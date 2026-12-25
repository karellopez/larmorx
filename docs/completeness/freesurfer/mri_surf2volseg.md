# mri_surf2volseg, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_surf2volseg.cpp | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --lh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --lh-an...` |

## Options (34 of 34)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mri_surf2volseg.cpp:193 | same | `mri_surf2volseg --help` (prints and stops) |
| `-h` | mri_surf2volseg.cpp:193 | same | `mri_surf2volseg -h` (prints and stops) |
| `--usage` | mri_surf2volseg.cpp:193 | same | `mri_surf2volseg --usage` (prints and stops) |
| `-u` | mri_surf2volseg.cpp:193 | same | `mri_surf2volseg -u` (prints and stops) |
| `--version` | mri_surf2volseg.cpp:197 | same | `mri_surf2volseg --version` |
| `--debug` | mri_surf2volseg.cpp:198 | same | `mri_surf2volseg --debug --o o.mgh --ctab t.txt --i aseg.mgh --lh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label...` |
| `--lh` | mri_surf2volseg.cpp:202 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --lh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --lh-an...` |
| `--rh` | mri_surf2volseg.cpp:206 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --fix-presurf-with-ribbon ribbon.mgh --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cor...` |
| `--hypo-as-wm` | mri_surf2volseg.cpp:210 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --fix-presurf-with-ribbon ribbon.mgh --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cor...` |
| `--no-hypo-as-wm` | mri_surf2volseg.cpp:211 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --label-wm --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --rh-white rh.wh...` |
| `--rip-unknown` | mri_surf2volseg.cpp:212 | same | `mri_surf2volseg --rip-unknown --o o.mgh --ctab t.txt --i aseg.mgh --lh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex...` |
| `--i` (word) | mri_surf2volseg.cpp:213 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --lh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --lh-an...` |
| `--fix-presurf-with-ribbon` (word) | mri_surf2volseg.cpp:218 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --fix-presurf-with-ribbon ribbon.mgh --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cor...` |
| `--label-cortex` | mri_surf2volseg.cpp:225 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --lh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --lh-an...` |
| `--label-wm` | mri_surf2volseg.cpp:229 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --label-wm --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --rh-white rh.wh...` |
| `--label-wm-unknown` (int, int) | mri_surf2volseg.cpp:234 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --label-wm --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --rh-white rh.wh...` |
| `--lh-white` (word) | mri_surf2volseg.cpp:241 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --lh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --lh-an...` |
| `--lh-pial` (word) | mri_surf2volseg.cpp:246 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --lh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --lh-an...` |
| `--rh-white` (word) | mri_surf2volseg.cpp:251 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --fix-presurf-with-ribbon ribbon.mgh --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cor...` |
| `--rh-pial` (word) | mri_surf2volseg.cpp:256 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --fix-presurf-with-ribbon ribbon.mgh --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cor...` |
| `--lh-cortex-mask` (word) | mri_surf2volseg.cpp:261 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --lh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --lh-an...` |
| `--rh-cortex-mask` (word) | mri_surf2volseg.cpp:266 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --fix-presurf-with-ribbon ribbon.mgh --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cor...` |
| `--lh-annot` (int, word) | mri_surf2volseg.cpp:271 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --lh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --lh-an...` |
| `--rh-annot` (int, word) | mri_surf2volseg.cpp:277 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --rh-white r...` |
| `--o` (word) | mri_surf2volseg.cpp:283 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --lh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --lh-an...` |
| `--src` (word) | mri_surf2volseg.cpp:288 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --fix-presurf-with-ribbon ribbon.mgh --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cor...` |
| `--ctab` (word) | mri_surf2volseg.cpp:295 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --lh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --lh-an...` |
| `--sd` (word) | mri_surf2volseg.cpp:301 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --fix-presurf-with-ribbon ribbon.mgh --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cor...` |
| `--hashres` (float) | mri_surf2volseg.cpp:307 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --hashres 0 --fix-presurf-with-ribbon ribbon.mgh --lh-white lh.white --lh-pial lh.pial --lh-cortex...` |
| `--wmparc-dmax` (float) | mri_surf2volseg.cpp:312 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --label-wm --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --rh-white rh.wh...` |
| `--nhops` (int) | mri_surf2volseg.cpp:318 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --rh-white r...` |
| `--crs-test` (int, int, int) | mri_surf2volseg.cpp:323 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label --rh-white r...` |
| `--threads` (int) | mri_surf2volseg.cpp:334 | same | `mri_surf2volseg --o o.mgh --ctab t.txt --i aseg.mgh --fix-presurf-with-ribbon ribbon.mgh --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cor...` |
| `--nthreads` (int) | mri_surf2volseg.cpp:334 | same | `mri_surf2volseg --nthreads 1 --o o.mgh --ctab t.txt --i aseg.mgh --lh --label-cortex --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex....` |
