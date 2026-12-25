# mris_autodet_gwstats, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_autodet_gwstats.cpp | same | `mris_autodet_gwstats --sd . --s subj --o o12.dat` |

## Options (25 of 25)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mris_autodet_gwstats.cpp:169 | same | `mris_autodet_gwstats --help` (prints and stops) |
| `--version` | mris_autodet_gwstats.cpp:170 | same | `mris_autodet_gwstats --version` |
| `--debug` | mris_autodet_gwstats.cpp:171 | same | `mris_autodet_gwstats --threads 2 --debug --o o11.dat --i t1.mgh --wm wm.mgh --surf rh.cube --surf lh.cube --NTHREADS abc --nocheckopts` |
| `--checkopts` | mris_autodet_gwstats.cpp:172 | same | `mris_autodet_gwstats --checkopts --o o14.dat --i x --wm y --surf z` |
| `--nocheckopts` | mris_autodet_gwstats.cpp:173 | same | `mris_autodet_gwstats --threads 2 --debug --o o11.dat --i t1.mgh --wm wm.mgh --surf rh.cube --surf lh.cube --NTHREADS abc --nocheckopts` |
| `--o` (word) | mris_autodet_gwstats.cpp:174 | same | `mris_autodet_gwstats --sd . --s subj --o o12.dat` |
| `--i` (word) | mris_autodet_gwstats.cpp:179 | same | `mris_autodet_gwstats --o o10.dat --i zero.mgh --wm wm.mgh --surf lh.cube` |
| `--wm` (word) | mris_autodet_gwstats.cpp:184 | same | `mris_autodet_gwstats --o o10.dat --i zero.mgh --wm wm.mgh --surf lh.cube` |
| `--surf` (word) | mris_autodet_gwstats.cpp:189 | same | `mris_autodet_gwstats --o o10.dat --i zero.mgh --wm wm.mgh --surf lh.cube` |
| `--surfs` (word, word) | mris_autodet_gwstats.cpp:198 | same | `mris_autodet_gwstats --o o4.dat --i t1.mgh --wm wm.mgh --surfs lh.cube rh.bumpy` |
| `--lh-surf` (word) | mris_autodet_gwstats.cpp:204 | same | `mris_autodet_gwstats --o o5.dat --i t1.mgh --wm wm.mgh --lh-surf lh.bumpy` |
| `--rh-surf` (word) | mris_autodet_gwstats.cpp:209 | same | `mris_autodet_gwstats --rh-surf rh.bumpy --o o6.dat --wm wm.mgh --i t1.mgh` |
| `--sd` (word) | mris_autodet_gwstats.cpp:214 | same | `mris_autodet_gwstats --sd . --s subj --o o12.dat` |
| `--s` (word) | mris_autodet_gwstats.cpp:220 | same | `mris_autodet_gwstats --sd . --s subj --o o12.dat` |
| `--min_border_white` (float) | mris_autodet_gwstats.cpp:225 | same | `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` |
| `-wlo` (float) | mris_autodet_gwstats.cpp:225 | same | `mris_autodet_gwstats --o o8.dat --i t1.mgh --wm wm.mgh --surf lh.cube -wlo -3 -ghi 2` |
| `--max_border_white` (float) | mris_autodet_gwstats.cpp:231 | same | `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` |
| `--min_gray_at_white_border` (float) | mris_autodet_gwstats.cpp:237 | same | `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` |
| `--max_gray` (float) | mris_autodet_gwstats.cpp:243 | same | `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` |
| `-ghi` (float) | mris_autodet_gwstats.cpp:243 | same | `mris_autodet_gwstats --o o8.dat --i t1.mgh --wm wm.mgh --surf lh.cube -wlo -3 -ghi 2` |
| `--max_gray_at_csf_border` (float) | mris_autodet_gwstats.cpp:249 | same | `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` |
| `--min_gray_at_csf_border` (float) | mris_autodet_gwstats.cpp:255 | same | `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` |
| `--max_csf` (float) | mris_autodet_gwstats.cpp:261 | same | `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` |
| `--threads` (int) | mris_autodet_gwstats.cpp:267 | same | `mris_autodet_gwstats --threads 2 --debug --o o11.dat --i t1.mgh --wm wm.mgh --surf rh.cube --surf lh.cube --NTHREADS abc --nocheckopts` |
| `--nthreads` (int) | mris_autodet_gwstats.cpp:267 | same | `mris_autodet_gwstats --threads 2 --debug --o o11.dat --i t1.mgh --wm wm.mgh --surf rh.cube --surf lh.cube --NTHREADS abc --nocheckopts` |
