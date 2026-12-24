# mrisp_paint, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mrisp_paint.cpp | same | `mrisp_paint bad.mgh lh.ball lh.o9` |

## Options (12 of 16)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mrisp_paint.cpp:271 | same | `mrisp_paint --help` (prints and stops) |
| `--usage` | mrisp_paint.cpp:271 | same | `mrisp_paint --usage` (prints and stops) |
| `--version` | mrisp_paint.cpp:275 | same | `mrisp_paint --version map.tif lh.round lh.o24` |
| `-COORDS` (word) | mrisp_paint.cpp:279 | same | `mrisp_paint -COORDS WHITE 'map.tif#4' lh.far lh.o17` |
| `-SDIR` (word) | mrisp_paint.cpp:290 | same | `mrisp_paint -sdir . -variance subj lh 1 'map.tif#2' lh.round lh.o19` |
| `-NFRAMES` (int) | mrisp_paint.cpp:296 | dead | it prints `NOT IMPLEMENTED YET` and ends with status 1 (mrisp_paint.cpp:296); both end alike: `mrisp_paint -NFRAMES 1 bad.mgh lh.ball lh.o9` |
| `-variance` (int, word, word) | mrisp_paint.cpp:303 | same | `mrisp_paint -sdir . -variance subj lh 1 'map.tif#2' lh.round lh.o19` |
| `-a` (int) | mrisp_paint.cpp:319 | same | `mrisp_paint -a 5 'map.tif#2' lh.round lh.o1` |
| `-f` (int) | mrisp_paint.cpp:324 | same | `mrisp_paint -f 3 map.tif lh.ball lh.o3` |
| `-n` | mrisp_paint.cpp:329 | diagnostic |  |
| `-w` | mrisp_paint.cpp:333 | diagnostic |  |
| `-s` | mrisp_paint.cpp:336 | diagnostic |  |
| `-v` (int) | mrisp_paint.cpp:340 | diagnostic |  |
| `-?` | mrisp_paint.cpp:344 | same | `mrisp_paint -?` (prints and stops) |
| `-h` | mrisp_paint.cpp:344 | same | `mrisp_paint -h` (prints and stops) |
| `-u` | mrisp_paint.cpp:344 | same | `mrisp_paint -u` (prints and stops) |

## Values (2 of 2)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `-COORDS white` | mrisp_paint.cpp:281 | same | `mrisp_paint -COORDS WHITE 'map.tif#4' lh.far lh.o17` |
| `-COORDS pial` | mrisp_paint.cpp:283 | same | `mrisp_paint -COORDS pial -COORDS WHITE 'map.tif#4' lh.far lh.o17` |
