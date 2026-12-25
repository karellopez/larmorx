# mri_concatenate_lta, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_concatenate_lta.cpp | same | `mri_concatenate_lta vback.lta r.lta o.lta` |

## Options (8 of 8)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-help` | mri_concatenate_lta.cpp:491 | same | `mri_concatenate_lta -help` |
| `-invert1` | mri_concatenate_lta.cpp:495 | same | `mri_concatenate_lta -invert1 unk.lta to.lta o.lta` |
| `-out_type` (int) | mri_concatenate_lta.cpp:500 | same | `mri_concatenate_lta -out_type 0 tov.lta gen.xfm o.lta` |
| `-tal` (word, word) | mri_concatenate_lta.cpp:506 | same | `mri_concatenate_lta -tal t.mgz obl.mgz vback.lta gen.xfm o.lta` |
| `-invert2` | mri_concatenate_lta.cpp:524 | same | `mri_concatenate_lta -invert2 back.lta ident.lta o.txt` |
| `-invertout` | mri_concatenate_lta.cpp:529 | same | `mri_concatenate_lta -invertout unk.lta vback.lta o.txt` |
| `-rmsdiff` (float, word) | mri_concatenate_lta.cpp:534 | same | `mri_concatenate_lta -rmsdiff 70 o.dat r.lta r.lta` |
| `-subject` (word) | mri_concatenate_lta.cpp:542 | same | `mri_concatenate_lta -subject bert r.lta identity.nofile o.lta` |

## Values (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-rmsdiff nofile` | mri_concatenate_lta.cpp:246 | same | `mri_concatenate_lta -rmsdiff 50.5 nofile r.lta ident.lta` |
