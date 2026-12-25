# mri_map_cpdat, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_map_cpdat.cpp | same | `mri_map_cpdat -slf list.txt -out o.dat` |

## Options (4 of 6)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--in` (word) | mri_map_cpdat.cpp:145 | same | `mri_map_cpdat --IN c.dat --Out o.dat --lta v.lta` |
| `--out` (word) | mri_map_cpdat.cpp:151 | same | `mri_map_cpdat --slf list.txt --out o.dat` [FreeSurfer's result now; its stored one was another] |
| `--lta` (word) | mri_map_cpdat.cpp:157 | same | `mri_map_cpdat --IN c.dat --Out o.dat --lta v.lta` |
| `--slf` (word) | mri_map_cpdat.cpp:163 | same | `mri_map_cpdat --slf list.txt --out o.dat` [FreeSurfer's result now; its stored one was another] |
| `--tomni305` (word) | mri_map_cpdat.cpp:169 | differs | exit 0, larmorx 1; files missing ['cwd/o.dat'] (`mri_map_cpdat --tomni305 s --in s.dat --out o.dat`) |
| `--frommni305` (word) | mri_map_cpdat.cpp:174 | differs | exit 0, larmorx 1; files missing ['cwd/o.dat'] (`mri_map_cpdat --frommni305 s --in s.dat --out o.dat`) |
