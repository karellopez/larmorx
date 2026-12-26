# mri_concatenate_lta, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_concatenate_lta.cpp | same | `mri_concatenate_lta vback.lta r.lta o.lta` | yes |

## Options (12 of 12)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--version` | mri_concatenate_lta.cpp:76 | same | `mri_concatenate_lta --version` | yes |
| `-version` | mri_concatenate_lta.cpp:76 | same | `mri_concatenate_lta -version` | yes |
| `--all-info` | mri_concatenate_lta.cpp:76 | same | `mri_concatenate_lta --all-info` | yes: `mri_concatenate_lta --all-info vback.lta r.lta o.lta` |
| `-all-info` | mri_concatenate_lta.cpp:76 | same | `mri_concatenate_lta -all-info` | yes: `mri_concatenate_lta -all-info vback.lta r.lta o.lta` |
| `-help` | mri_concatenate_lta.cpp:491 | same | `mri_concatenate_lta -help` | yes |
| `-invert1` | mri_concatenate_lta.cpp:495 | same | `mri_concatenate_lta -invert1 unk.lta to.lta o.lta` | yes |
| `-out_type` (int) | mri_concatenate_lta.cpp:500 | same | `mri_concatenate_lta -out_type 0 tov.lta gen.xfm o.lta` | yes: `mri_concatenate_lta -out_type 1 tov.lta tov.lta o.txt` |
| `-tal` (word, word) | mri_concatenate_lta.cpp:506 | same | `mri_concatenate_lta -tal t.mgz obl.mgz vback.lta gen.xfm o.lta` | yes |
| `-invert2` | mri_concatenate_lta.cpp:524 | same | `mri_concatenate_lta -invert2 back.lta ident.lta o.txt` | yes |
| `-invertout` | mri_concatenate_lta.cpp:529 | same | `mri_concatenate_lta -invertout unk.lta vback.lta o.txt` | yes |
| `-rmsdiff` (float, word) | mri_concatenate_lta.cpp:534 | same | `mri_concatenate_lta -rmsdiff 70 o.dat r.lta r.lta` | yes |
| `-subject` (word) | mri_concatenate_lta.cpp:542 | same | `mri_concatenate_lta -subject bert r.lta identity.nofile o.lta` | yes |

## Values (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-rmsdiff nofile` | mri_concatenate_lta.cpp:246 | same | `mri_concatenate_lta -rmsdiff 50.5 nofile r.lta ident.lta` | yes |
