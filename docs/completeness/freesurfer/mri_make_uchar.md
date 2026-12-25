# mri_make_uchar, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| the call without the options below | mri_make_uchar.cpp | same | `mri_make_uchar vtiny.mgz tal.xfm o.mgz` | yes: `mri_make_uchar nu.mgz talairach.xfm nu.mgz` | same |  |

## Options (12 of 12)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `--version` | mri_make_uchar.cpp:66 | same | `mri_make_uchar --version vf.mgz tal.xfm o.mgz` | yes: `mri_make_uchar --version vf.mgz tal.xfm o.mgz` | same |  |
| `-version` | mri_make_uchar.cpp:66 | same | `mri_make_uchar -version vf.mgz tal.xfm o.mgz` | yes: `mri_make_uchar -version vf.mgz tal.xfm o.mgz` | same |  |
| `--all-info` | mri_make_uchar.cpp:66 | same | `mri_make_uchar --all-info` | yes: `mri_make_uchar --all-info vtiny.mgz tal.xfm o.mgz` | same |  |
| `-all-info` | mri_make_uchar.cpp:66 | same | `mri_make_uchar -all-info` | yes: `mri_make_uchar -all-info vtiny.mgz tal.xfm o.mgz` | same |  |
| `-n` | mri_make_uchar.cpp:129 | same | `mri_make_uchar -n vf.mgz tal.xfm o.mgz` | yes: `mri_make_uchar -n vf.mgz tal.xfm o.mgz` | same |  |
| `-?` | mri_make_uchar.cpp:131 | same | `mri_make_uchar '-?'` | - | same |  |
| `-u` | mri_make_uchar.cpp:131 | same | `mri_make_uchar -U` | - | same |  |
| `-f` (float) | mri_make_uchar.cpp:135 | same | `mri_make_uchar -f nan vf.mgz tal.xfm o.mgz` | yes: `mri_make_uchar -f nan vf.mgz tal.xfm o.mgz` | same |  |
| `-w` (float) | mri_make_uchar.cpp:139 | same | `mri_make_uchar -W 0.99 vf.mgz tal.xfm o.mgz` | yes: `mri_make_uchar -W 0.99 vf.mgz tal.xfm o.mgz` | same |  |
| `-r` (float) | mri_make_uchar.cpp:143 | same | `mri_make_uchar -r 1000 vodd.mgz tal.xfm o.mgz` | yes: `mri_make_uchar -h h.txt -v rad.mgz -r 60 T1.mgz talairach.xfm o.mgz` | same |  |
| `-h` (word) | mri_make_uchar.cpp:147 | same | `mri_make_uchar -h h.txt vf.mgz far.xfm o.mgz` | yes: `mri_make_uchar -h h.txt -v rad.mgz -r 60 T1.mgz talairach.xfm o.mgz` | same |  |
| `-v` (word) | mri_make_uchar.cpp:151 | same | `mri_make_uchar -v nodir/r.mgz vf.mgz tal.xfm o.mgz` | yes: `mri_make_uchar -h h.txt -v rad.mgz -r 60 T1.mgz talairach.xfm o.mgz` | same |  |
