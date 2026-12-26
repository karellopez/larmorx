# mris_autodet_gwstats, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mris_autodet_gwstats.cpp | same | `mris_autodet_gwstats --sd . --s subj --o o12.dat` | yes: `mris_autodet_gwstats --o ../surf/autodet.gw.stats.lh.dat --i brain.finalsurfs.mgz --wm wm.mgz --surf ../surf/lh.orig.premesh` |

## Options (27 of 27, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mris_autodet_gwstats.cpp:81 | same | `mris_autodet_gwstats -version` | yes: `mris_autodet_gwstats -version --sd . --s subj --o o12.dat` |
| `--all-info` | mris_autodet_gwstats.cpp:81 | same | `mris_autodet_gwstats --all-info` | yes: `mris_autodet_gwstats --all-info --sd . --s subj --o o12.dat` |
| `-all-info` | mris_autodet_gwstats.cpp:81 | same | `mris_autodet_gwstats -all-info` | yes: `mris_autodet_gwstats -all-info --sd . --s subj --o o12.dat` |
| `--help` | mris_autodet_gwstats.cpp:169 | same | `mris_autodet_gwstats --help` (prints and stops) | - |
| `--version` | mris_autodet_gwstats.cpp:170 | same | `mris_autodet_gwstats --version` | yes |
| `--debug` | mris_autodet_gwstats.cpp:171 | diagnostic |  | - |
| `--checkopts` | mris_autodet_gwstats.cpp:172 | same | `mris_autodet_gwstats --checkopts --o o14.dat --i x --wm y --surf z` | yes |
| `--nocheckopts` | mris_autodet_gwstats.cpp:173 | same | `mris_autodet_gwstats --threads 2 --o o11.dat --i t1.mgh --wm wm.mgh --surf rh.cube --surf lh.cube --NTHREADS abc --nocheckopts` | yes |
| `--o` (word) | mris_autodet_gwstats.cpp:174 | same | `mris_autodet_gwstats --sd . --s subj --o o12.dat` | yes: `mris_autodet_gwstats --o ../surf/autodet.gw.stats.lh.dat --i brain.finalsurfs.mgz --wm wm.mgz --surf ../surf/lh.orig.premesh` |
| `--i` (word) | mris_autodet_gwstats.cpp:179 | same | `mris_autodet_gwstats --o o10.dat --i zero.mgh --wm wm.mgh --surf lh.cube` | yes: `mris_autodet_gwstats --o ../surf/autodet.gw.stats.lh.dat --i brain.finalsurfs.mgz --wm wm.mgz --surf ../surf/lh.orig.premesh` |
| `--wm` (word) | mris_autodet_gwstats.cpp:184 | same | `mris_autodet_gwstats --o o10.dat --i zero.mgh --wm wm.mgh --surf lh.cube` | yes: `mris_autodet_gwstats --o ../surf/autodet.gw.stats.lh.dat --i brain.finalsurfs.mgz --wm wm.mgz --surf ../surf/lh.orig.premesh` |
| `--surf` (word) | mris_autodet_gwstats.cpp:189 | same | `mris_autodet_gwstats --o o10.dat --i zero.mgh --wm wm.mgh --surf lh.cube` | yes: `mris_autodet_gwstats --o ../surf/autodet.gw.stats.lh.dat --i brain.finalsurfs.mgz --wm wm.mgz --surf ../surf/lh.orig.premesh` |
| `--surfs` (word, word) | mris_autodet_gwstats.cpp:198 | same | `mris_autodet_gwstats --o o4.dat --i t1.mgh --wm wm.mgh --surfs lh.cube rh.bumpy` | yes: `mris_autodet_gwstats --o both.dat --i brain.finalsurfs.mgz --wm wm.mgz --surfs ../surf/lh.orig.premesh ../surf/rh.orig.premesh` |
| `--lh-surf` (word) | mris_autodet_gwstats.cpp:204 | same | `mris_autodet_gwstats --o o5.dat --i t1.mgh --wm wm.mgh --lh-surf lh.bumpy` | yes: `mris_autodet_gwstats --o ov.dat --i brain.finalsurfs.mgz --wm wm.mgz --lh-surf ../surf/lh.orig.premesh -wlo 75 --max_csf 50 -ghi 88.5` |
| `--rh-surf` (word) | mris_autodet_gwstats.cpp:209 | same | `mris_autodet_gwstats --rh-surf rh.bumpy --o o6.dat --wm wm.mgh --i t1.mgh` | yes |
| `--sd` (word) | mris_autodet_gwstats.cpp:214 | same | `mris_autodet_gwstats --sd . --s subj --o o12.dat` | yes |
| `--s` (word) | mris_autodet_gwstats.cpp:220 | same | `mris_autodet_gwstats --sd . --s subj --o o12.dat` | yes |
| `--min_border_white` (float) | mris_autodet_gwstats.cpp:225 | same | `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` | yes: `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` |
| `-wlo` (float) | mris_autodet_gwstats.cpp:225 | same | `mris_autodet_gwstats --o o8.dat --i t1.mgh --wm wm.mgh --surf lh.cube -wlo -3 -ghi 2` | yes: `mris_autodet_gwstats --o ov.dat --i brain.finalsurfs.mgz --wm wm.mgz --lh-surf ../surf/lh.orig.premesh -wlo 75 --max_csf 50 -ghi 88.5` |
| `--max_border_white` (float) | mris_autodet_gwstats.cpp:231 | same | `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` | yes: `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` |
| `--min_gray_at_white_border` (float) | mris_autodet_gwstats.cpp:237 | same | `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` | yes: `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` |
| `--max_gray` (float) | mris_autodet_gwstats.cpp:243 | same | `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` | yes: `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` |
| `-ghi` (float) | mris_autodet_gwstats.cpp:243 | same | `mris_autodet_gwstats --o o8.dat --i t1.mgh --wm wm.mgh --surf lh.cube -wlo -3 -ghi 2` | yes: `mris_autodet_gwstats --o ov.dat --i brain.finalsurfs.mgz --wm wm.mgz --lh-surf ../surf/lh.orig.premesh -wlo 75 --max_csf 50 -ghi 88.5` |
| `--max_gray_at_csf_border` (float) | mris_autodet_gwstats.cpp:249 | same | `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` | yes: `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` |
| `--min_gray_at_csf_border` (float) | mris_autodet_gwstats.cpp:255 | same | `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` | yes: `mris_autodet_gwstats --o o7.dat --i t1.mgh --wm wm.mgh --surf lh.cube --min_border_white 80.5 --max_border_white 100 --min_gray_at_white_border 1e1 --...` |
| `--max_csf` (float) | mris_autodet_gwstats.cpp:261 | same | `mris_autodet_gwstats --o ov.dat --i brain.finalsurfs.mgz --wm wm.mgz --lh-surf ../surf/lh.orig.premesh -wlo 75 --max_csf 50 -ghi 88.5` | yes: `mris_autodet_gwstats --o ov.dat --i brain.finalsurfs.mgz --wm wm.mgz --lh-surf ../surf/lh.orig.premesh -wlo 75 --max_csf 50 -ghi 88.5` |
| `--threads` (int) | mris_autodet_gwstats.cpp:267 | same | `mris_autodet_gwstats --threads 2 --o o11.dat --i t1.mgh --wm wm.mgh --surf rh.cube --surf lh.cube --NTHREADS abc --nocheckopts` | yes |
| `--nthreads` (int) | mris_autodet_gwstats.cpp:267 | same | `mris_autodet_gwstats --threads 2 --o o11.dat --i t1.mgh --wm wm.mgh --surf rh.cube --surf lh.cube --NTHREADS abc --nocheckopts` | yes |
