# mri_seg_diff, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_seg_diff.cpp | same | `mri_seg_diff --version` |

## Options (12 of 12)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mri_seg_diff.cpp:197 | same | `mri_seg_diff --help` (prints and stops) |
| `--version` | mri_seg_diff.cpp:198 | same | `mri_seg_diff --version` |
| `--debug` | mri_seg_diff.cpp:199 | same | `mri_seg_diff --SEG1 v/a.mgz --Seg2 v/b.mgz --DIFF d.mgz --Debug --seg1 v/b.mgz` |
| `--checkopts` | mri_seg_diff.cpp:200 | same | `mri_seg_diff --checkopts --seg1 v/a.mgz --diff d.mgz --seg2 v/b.mgz` |
| `--nocheckopts` | mri_seg_diff.cpp:201 | same | `mri_seg_diff --checkopts --nocheckopts --seg1 v/a.mgz --diff d.mgz --seg2 v/b.mgz` |
| `--diff-force` | mri_seg_diff.cpp:202 | same | `mri_seg_diff --seg1 v/a.mgz --seg2 v/a.mgz --diff d.mgz --diff-force` |
| `--seg1` (word) | mri_seg_diff.cpp:204 | same | `mri_seg_diff --seg1 v/a.mgz --seg2 v/b.mgz --diff d.mgz` |
| `--seg` (word) | mri_seg_diff.cpp:204 | same | `mri_seg_diff --seg v/a.mgz --diff-in v/d.mgz --merged m.mgz` |
| `--seg2` (word) | mri_seg_diff.cpp:209 | same | `mri_seg_diff --seg1 v/a.mgz --seg2 v/b.mgz --diff d.mgz` |
| `--diff` (word) | mri_seg_diff.cpp:214 | same | `mri_seg_diff --seg1 v/a.mgz --seg2 v/b.mgz --diff d.mgz` |
| `--diff-in` (word) | mri_seg_diff.cpp:219 | same | `mri_seg_diff --seg v/a.mgz --diff-in v/d.mgz --merged m.mgz` |
| `--merged` (word) | mri_seg_diff.cpp:224 | same | `mri_seg_diff --seg v/a.mgz --diff-in v/d.mgz --merged m.mgz` |
