# mris_label2annot, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_label2annot.cpp | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.end.label` |

## Options (27 of 27)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mris_label2annot.cpp:308 | same | `mris_label2annot --help` (prints and stops) |
| `--version` | mris_label2annot.cpp:309 | same | `mris_label2annot --version` |
| `--debug` | mris_label2annot.cpp:310 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --checkopts --nocheckopts --debug --noverbose` |
| `--checkopts` | mris_label2annot.cpp:311 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --checkopts --nocheckopts --debug --noverbose` |
| `--nocheckopts` | mris_label2annot.cpp:312 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --checkopts --nocheckopts --debug --noverbose` |
| `--no-unknown` | mris_label2annot.cpp:313 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --no-unknown --noverbose` |
| `--ldir-default` | mris_label2annot.cpp:314 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --ldir-default` |
| `--noverbose` | mris_label2annot.cpp:315 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --ldir dir --noverbose` |
| `--maxstatwinner` | mris_label2annot.cpp:316 | same | `mris_label2annot --s subj --ctab t.txt --hemi lh --a x --maxstatwinner --noverbose --l lh.a.label --l lh.b.label` |
| `--do-unknown-stat` | mris_label2annot.cpp:317 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --l lh.c.label --l rh.d.label --maxstatwinner --do-unknown-stat` |
| `--dilate-into-unknown` (word) | mris_label2annot.cpp:318 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --dilate-into-unknown a --noverbose` |
| `--s` (word) | mris_label2annot.cpp:325 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.end.label` |
| `--subject` (word) | mris_label2annot.cpp:325 | same | `mris_label2annot --subject subj --h lh --ctab t.txt --a x --l lh.end.label` |
| `--h` (word) | mris_label2annot.cpp:329 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.end.label` |
| `--hemi` (word) | mris_label2annot.cpp:329 | same | `mris_label2annot --s subj --hemi lh --ctab t.txt --a x --l lh.end.label` |
| `--ctab` (word) | mris_label2annot.cpp:333 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.end.label` |
| `--prn-ctab` (word) | mris_label2annot.cpp:341 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --noverbose --nhits no/hits.mgh --prn-ctab no/p.txt` |
| `--l` (word) | mris_label2annot.cpp:349 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.end.label` |
| `--thresh` (float) | mris_label2annot.cpp:359 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --l lh.c.label --l rh.d.label --thresh 0.4` |
| `--offset` (int) | mris_label2annot.cpp:365 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --l lh.c.label --l rh.d.label --offset 1 --noverbose` |
| `--sd` (word) | mris_label2annot.cpp:371 | same | `mris_label2annot --sd . --s subj --h lh --ctab t.txt --a x --l lh.end.label` |
| `--ldir` (word) | mris_label2annot.cpp:376 | same | `mris_label2annot --s subj --h lh --ctab z.txt --a x --ldir ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd...` |
| `--surf` (word) | mris_label2annot.cpp:381 | same | `mris_label2annot --s subj --h lh --ctab t.txt --annot-path ./here --l lh.a.label --l lh.b.label --noverbose --surf white` |
| `--a` (word) | mris_label2annot.cpp:386 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.end.label` |
| `--annot` (word) | mris_label2annot.cpp:386 | same | `mris_label2annot --s subj --h lh --ctab t.txt --annot x --l lh.a.label --l lh.b.label --l lh.c.label --l rh.d.label --nhits hits.mgh --prn-ctab p.txt ...` |
| `--annot-path` (word) | mris_label2annot.cpp:390 | same | `mris_label2annot --s subj --h lh --ctab t.txt --annot-path ./h.mgz --l lh.a.label --l lh.b.label --noverbose` |
| `--nhits` (word) | mris_label2annot.cpp:394 | same | `mris_label2annot --s subj --h lh --ctab t.txt --annot-path here.annot --l lh.a.label --l lh.b.label --nhits hits --noverbose` |
