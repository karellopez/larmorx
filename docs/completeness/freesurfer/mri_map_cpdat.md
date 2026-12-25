# mri_map_cpdat, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_map_cpdat.cpp | same | `mri_map_cpdat -slf list.txt -out o.dat` | yes |

## Options (10 of 10)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--version` | mri_map_cpdat.cpp:57 | same | `mri_map_cpdat --version` | yes |
| `-version` | mri_map_cpdat.cpp:57 | same | `mri_map_cpdat -version` | yes |
| `--all-info` | mri_map_cpdat.cpp:57 | same | `mri_map_cpdat --all-info` | yes: `mri_map_cpdat --all-info -slf list.txt -out o.dat` |
| `-all-info` | mri_map_cpdat.cpp:57 | same | `mri_map_cpdat -all-info` | yes: `mri_map_cpdat -all-info -slf list.txt -out o.dat` |
| `--in` (word) | mri_map_cpdat.cpp:145 | same | `mri_map_cpdat --IN c.dat --Out o.dat --lta v.lta` | yes |
| `--out` (word) | mri_map_cpdat.cpp:151 | same | `mri_map_cpdat --slf list.txt --out o.dat` | yes |
| `--lta` (word) | mri_map_cpdat.cpp:157 | same | `mri_map_cpdat --IN c.dat --Out o.dat --lta v.lta` | yes |
| `--slf` (word) | mri_map_cpdat.cpp:163 | same | `mri_map_cpdat --slf list.txt --out o.dat` | yes |
| `--tomni305` (word) | mri_map_cpdat.cpp:169 | same | `mri_map_cpdat --tomni305 s --in s.dat --out o.dat` | yes |
| `--frommni305` (word) | mri_map_cpdat.cpp:174 | same | `mri_map_cpdat --frommni305 s --in s.dat --out o.dat` | yes |
