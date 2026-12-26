# mni152reg, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mni152reg | same | `mni152reg --s a` | long |

## Options (13 of 13, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--s` (word) | mni152reg:109 | same | `mni152reg --s a` | long |
| `--o` (word) | mni152reg:114 | same | `mni152reg --s a --o sub.d/anat2std.register.dat` | long |
| `--1` | mni152reg:119 | same | `mni152reg --s a --1` | long |
| `--2` | mni152reg:123 | same | `mni152reg --s a --1 --2` | long |
| `--sym` | mni152reg:127 | same | `mni152reg --s a --sym --save-vol` | long |
| `--save-vol` | mni152reg:131 | same | `mni152reg --s a --save-vol --o std.dat` | long |
| `--debug` | mni152reg:135 | diagnostic |  | - |
| `--reg` | its help | help only | exit 1: ERROR: Flag --reg unrecognized. (`mni152reg --reg`) | - |
| `--surf` | its help | help only | exit 1: ERROR: Flag --surf unrecognized. (`mni152reg --surf`) | - |
| `-overlay` | its help | help only | exit 1: ERROR: Flag -overlay unrecognized. (`mni152reg -overlay`) | - |
| `-reg` | its help | help only | exit 1: ERROR: Flag -reg unrecognized. (`mni152reg -reg`) | - |
| `--hemi` (lh 0.5 lh.subject.zstat1.mgh) | its help | help only | exit 1: ERROR: Flag --hemi unrecognized. (`mni152reg --hemi`) | - |
| `--iv` | its help | help only | exit 1: ERROR: Flag --iv unrecognized. (`mni152reg --iv`) | - |
| `--out` (lh.fsaverage.cope1.mgh) | its help | help only | exit 1: ERROR: Flag --out unrecognized. (`mni152reg --out`) | - |
