# mri_seg_diff, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_seg_diff.cpp | same | `mri_seg_diff --version` | yes: `mri_seg_diff --seg aseg.auto.mgz --diff-in aseg.presurf.hypos.mgz --merged out.mgz` |

## Options (14 of 14, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mri_seg_diff.cpp:123 | same | `mri_seg_diff -version` | yes: `mri_seg_diff -version --seg aseg.auto.mgz --diff-in aseg.presurf.hypos.mgz --merged out.mgz` |
| `--all-info` | mri_seg_diff.cpp:123 | same | `mri_seg_diff --all-info` | yes: `mri_seg_diff --all-info --seg aseg.auto.mgz --diff-in aseg.presurf.hypos.mgz --merged out.mgz` |
| `-all-info` | mri_seg_diff.cpp:123 | same | `mri_seg_diff -all-info` | yes: `mri_seg_diff -all-info --seg aseg.auto.mgz --diff-in aseg.presurf.hypos.mgz --merged out.mgz` |
| `--help` | mri_seg_diff.cpp:197 | same | `mri_seg_diff --help` (prints and stops) | - |
| `--version` | mri_seg_diff.cpp:198 | same | `mri_seg_diff --version` | yes: `mri_seg_diff --version --seg aseg.auto.mgz --diff-in aseg.presurf.hypos.mgz --merged out.mgz` |
| `--debug` | mri_seg_diff.cpp:199 | diagnostic |  | - |
| `--checkopts` | mri_seg_diff.cpp:200 | same | `mri_seg_diff --checkopts --seg1 v/a.mgz --diff d.mgz --seg2 v/b.mgz` | yes: `mri_seg_diff --checkopts --seg aseg.auto.mgz --diff-in aseg.presurf.hypos.mgz --merged out.mgz` |
| `--nocheckopts` | mri_seg_diff.cpp:201 | same | `mri_seg_diff --checkopts --nocheckopts --seg1 v/a.mgz --diff d.mgz --seg2 v/b.mgz` | yes: `mri_seg_diff --nocheckopts --seg aseg.auto.mgz --diff-in aseg.presurf.hypos.mgz --merged out.mgz` |
| `--diff-force` | mri_seg_diff.cpp:202 | same | `mri_seg_diff --seg1 v/a.mgz --seg2 v/a.mgz --diff d.mgz --diff-force` | yes: `mri_seg_diff --diff-force --seg aseg.auto.mgz --diff-in aseg.presurf.hypos.mgz --merged out.mgz` |
| `--seg1` (word) | mri_seg_diff.cpp:204 | same | `mri_seg_diff --seg1 v/a.mgz --seg2 v/b.mgz --diff d.mgz` | yes: `mri_seg_diff --seg1 aseg.auto.mgz --seg2 aseg.presurf.hypos.mgz --diff out.mgz` |
| `--seg` (word) | mri_seg_diff.cpp:204 | same | `mri_seg_diff --seg v/a.mgz --diff-in v/d.mgz --merged m.mgz` | yes: `mri_seg_diff --seg aseg.auto.mgz --diff-in aseg.presurf.hypos.mgz --merged out.mgz` |
| `--seg2` (word) | mri_seg_diff.cpp:209 | same | `mri_seg_diff --seg1 v/a.mgz --seg2 v/b.mgz --diff d.mgz` | yes: `mri_seg_diff --seg1 aseg.auto.mgz --seg2 aseg.presurf.hypos.mgz --diff out.mgz` |
| `--diff` (word) | mri_seg_diff.cpp:214 | same | `mri_seg_diff --seg1 v/a.mgz --seg2 v/b.mgz --diff d.mgz` | yes: `mri_seg_diff --seg1 aseg.auto.mgz --seg2 aseg.presurf.hypos.mgz --diff out.mgz` |
| `--diff-in` (word) | mri_seg_diff.cpp:219 | same | `mri_seg_diff --seg v/a.mgz --diff-in v/d.mgz --merged m.mgz` | yes: `mri_seg_diff --seg aseg.auto.mgz --diff-in aseg.presurf.hypos.mgz --merged out.mgz` |
| `--merged` (word) | mri_seg_diff.cpp:224 | same | `mri_seg_diff --seg v/a.mgz --diff-in v/d.mgz --merged m.mgz` | yes: `mri_seg_diff --seg aseg.auto.mgz --diff-in aseg.presurf.hypos.mgz --merged out.mgz` |
