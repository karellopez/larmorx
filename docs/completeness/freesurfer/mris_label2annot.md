# mris_label2annot, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mris_label2annot.cpp | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.end.label` | yes: `mris_label2annot --s sub-01 --ctab colortable_vpnl.txt --hemi lh --a mpm.vpnl --maxstatwinner --noverbose --l lh.FG1.mpm.vpnl.label --l lh.FG2.mpm.vpn...` |

## Options (30 of 30, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mris_label2annot.cpp:209 | same | `mris_label2annot -version` | yes: `mris_label2annot -version --s subj --h lh --ctab t.txt --a x --l lh.end.label` |
| `--all-info` | mris_label2annot.cpp:209 | same | `mris_label2annot --all-info` | yes: `mris_label2annot --all-info --s subj --h lh --ctab t.txt --a x --l lh.end.label` |
| `-all-info` | mris_label2annot.cpp:209 | same | `mris_label2annot -all-info` | yes: `mris_label2annot -all-info --s subj --h lh --ctab t.txt --a x --l lh.end.label` |
| `--help` | mris_label2annot.cpp:308 | same | `mris_label2annot --help` (prints and stops) | - |
| `--version` | mris_label2annot.cpp:309 | same | `mris_label2annot --version` | yes |
| `--debug` | mris_label2annot.cpp:310 | diagnostic |  | - |
| `--checkopts` | mris_label2annot.cpp:311 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --checkopts` | yes |
| `--nocheckopts` | mris_label2annot.cpp:312 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --checkopts --nocheckopts --noverbose` | yes |
| `--no-unknown` | mris_label2annot.cpp:313 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --no-unknown --noverbose` | yes |
| `--ldir-default` | mris_label2annot.cpp:314 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --ldir-default` | yes |
| `--noverbose` | mris_label2annot.cpp:315 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --ldir dir --noverbose` | yes: `mris_label2annot --s sub-01 --ctab colortable_vpnl.txt --hemi lh --a mpm.vpnl --maxstatwinner --noverbose --l lh.FG1.mpm.vpnl.label --l lh.FG2.mpm.vpn...` |
| `--maxstatwinner` | mris_label2annot.cpp:316 | same | `mris_label2annot --s subj --ctab t.txt --hemi lh --a x --maxstatwinner --noverbose --l lh.a.label --l lh.b.label` | yes: `mris_label2annot --s sub-01 --ctab colortable_vpnl.txt --hemi lh --a mpm.vpnl --maxstatwinner --noverbose --l lh.FG1.mpm.vpnl.label --l lh.FG2.mpm.vpn...` |
| `--do-unknown-stat` | mris_label2annot.cpp:317 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --l lh.c.label --l rh.d.label --maxstatwinner --do-unknown-stat` | yes |
| `--dilate-into-unknown` (word) | mris_label2annot.cpp:318 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --dilate-into-unknown a --noverbose` | yes |
| `--s` (word) | mris_label2annot.cpp:325 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.end.label` | yes: `mris_label2annot --s sub-01 --ctab colortable_vpnl.txt --hemi lh --a mpm.vpnl --maxstatwinner --noverbose --l lh.FG1.mpm.vpnl.label --l lh.FG2.mpm.vpn...` |
| `--subject` (word) | mris_label2annot.cpp:325 | same | `mris_label2annot --subject subj --h lh --ctab t.txt --a x --l lh.end.label` | yes |
| `--h` (word) | mris_label2annot.cpp:329 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.end.label` | yes |
| `--hemi` (word) | mris_label2annot.cpp:329 | same | `mris_label2annot --s subj --hemi lh --ctab t.txt --a x --l lh.end.label` | yes: `mris_label2annot --s sub-01 --ctab colortable_vpnl.txt --hemi lh --a mpm.vpnl --maxstatwinner --noverbose --l lh.FG1.mpm.vpnl.label --l lh.FG2.mpm.vpn...` |
| `--ctab` (word) | mris_label2annot.cpp:333 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.end.label` | yes: `mris_label2annot --s sub-01 --ctab colortable_vpnl.txt --hemi lh --a mpm.vpnl --maxstatwinner --noverbose --l lh.FG1.mpm.vpnl.label --l lh.FG2.mpm.vpn...` |
| `--prn-ctab` (word) | mris_label2annot.cpp:341 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --noverbose --nhits no/hits.mgh --prn-ctab no/p.txt` | yes |
| `--l` (word) | mris_label2annot.cpp:349 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.end.label` | yes: `mris_label2annot --s sub-01 --ctab colortable_vpnl.txt --hemi lh --a mpm.vpnl --maxstatwinner --noverbose --l lh.FG1.mpm.vpnl.label --l lh.FG2.mpm.vpn...` |
| `--thresh` (float) | mris_label2annot.cpp:359 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --l lh.c.label --l rh.d.label --thresh 0.4` | yes |
| `--offset` (int) | mris_label2annot.cpp:365 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.a.label --l lh.b.label --l lh.c.label --l rh.d.label --offset 1 --noverbose` | yes |
| `--sd` (word) | mris_label2annot.cpp:371 | same | `mris_label2annot --sd . --s subj --h lh --ctab t.txt --a x --l lh.end.label` | yes |
| `--ldir` (word) | mris_label2annot.cpp:376 | same | `mris_label2annot --s subj --h lh --ctab z.txt --a x --ldir ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd...` | yes: `mris_label2annot --s subj --h lh --ctab z.txt --a x --ldir ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd...` |
| `--surf` (word) | mris_label2annot.cpp:381 | same | `mris_label2annot --s subj --h lh --ctab t.txt --annot-path ./here --l lh.a.label --l lh.b.label --noverbose --surf white` | yes |
| `--a` (word) | mris_label2annot.cpp:386 | same | `mris_label2annot --s subj --h lh --ctab t.txt --a x --l lh.end.label` | yes: `mris_label2annot --s sub-01 --ctab colortable_vpnl.txt --hemi lh --a mpm.vpnl --maxstatwinner --noverbose --l lh.FG1.mpm.vpnl.label --l lh.FG2.mpm.vpn...` |
| `--annot` (word) | mris_label2annot.cpp:386 | same | `mris_label2annot --s subj --h lh --ctab t.txt --annot x --l lh.a.label --l lh.b.label --l lh.c.label --l rh.d.label --nhits hits.mgh --prn-ctab p.txt ...` | yes: `mris_label2annot --s subj --h lh --ctab t.txt --annot x --l lh.a.label --l lh.b.label --l lh.c.label --l rh.d.label --nhits hits.mgh --prn-ctab p.txt ...` |
| `--annot-path` (word) | mris_label2annot.cpp:390 | same | `mris_label2annot --s subj --h lh --ctab t.txt --annot-path ./h.mgz --l lh.a.label --l lh.b.label --noverbose` | yes |
| `--nhits` (word) | mris_label2annot.cpp:394 | same | `mris_label2annot --s subj --h lh --ctab t.txt --annot-path here.annot --l lh.a.label --l lh.b.label --nhits hits --noverbose` | yes |
| `--dilate_into_unknown` (label) | its help | help only | exit 255: ERROR: Option --dilate_into_unknown unknown (`mris_label2annot --dilate_into_unknown`) | - |
