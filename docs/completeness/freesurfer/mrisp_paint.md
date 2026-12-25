# mrisp_paint, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mrisp_paint.cpp | same | `mrisp_paint bad.mgh lh.ball lh.o9` | yes: `mrisp_paint 'rh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif#6' ../surf/rh.sphere.reg ../surf/rh.atlas_curv` |

## Options (17 of 17, 2 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mrisp_paint.cpp:78 | same | `mrisp_paint -version` | yes: `mrisp_paint -version bad.mgh lh.ball lh.o9` |
| `--all-info` | mrisp_paint.cpp:78 | same | `mrisp_paint --all-info` | yes: `mrisp_paint --all-info bad.mgh lh.ball lh.o9` |
| `-all-info` | mrisp_paint.cpp:78 | same | `mrisp_paint -all-info` | yes: `mrisp_paint -all-info bad.mgh lh.ball lh.o9` |
| `--help` | mrisp_paint.cpp:271 | same | `mrisp_paint --help` (prints and stops) | - |
| `--usage` | mrisp_paint.cpp:271 | same | `mrisp_paint --usage` (prints and stops) | - |
| `--version` | mrisp_paint.cpp:275 | same | `mrisp_paint --version map.tif lh.round lh.o24` | yes |
| `-COORDS` (word) | mrisp_paint.cpp:279 | same | `mrisp_paint -COORDS WHITE 'map.tif#4' lh.far lh.o17` | yes |
| `-SDIR` (word) | mrisp_paint.cpp:290 | same | `mrisp_paint -sdir . -variance subj lh 1 'map.tif#2' lh.round lh.o19` | yes: `mrisp_paint -sdir .. -variance subj rh 1 'rh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif#3' ../surf/rh.sphere.reg ../surf/rh.avg_curv` |
| `-NFRAMES` (int) | mrisp_paint.cpp:296 | dead | it prints `NOT IMPLEMENTED YET` and ends with status 1; both end alike: `mrisp_paint -NFRAMES 1 bad.mgh lh.ball lh.o9` | - |
| `-variance` (int, word, word) | mrisp_paint.cpp:303 | same | `mrisp_paint -sdir . -variance subj lh 1 'map.tif#2' lh.round lh.o19` | yes: `mrisp_paint -sdir .. -variance subj rh 1 'rh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif#3' ../surf/rh.sphere.reg ../surf/rh.avg_curv` |
| `-a` (int) | mrisp_paint.cpp:319 | same | `mrisp_paint -a 5 'map.tif#2' lh.round lh.o1` | yes: `mrisp_paint -a 5 'lh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif#6' ../surf/lh.sphere.reg ../surf/lh.avg_curv` |
| `-f` (int) | mrisp_paint.cpp:324 | same | `mrisp_paint -f 3 map.tif lh.ball lh.o3` | yes: `mrisp_paint -s -f 7 rh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif ../surf/rh.sphere.reg ../surf/rh.avg_curv` |
| `-n` | mrisp_paint.cpp:329 | same | `mrisp_paint -n 'map.tif#2' lh.far lh.o13` | yes: `mrisp_paint -n 'rh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif#3' ../surf/rh.sphere.reg ../surf/rh.avg_curv` |
| `-w` | mrisp_paint.cpp:333 | diagnostic |  | - |
| `-s` | mrisp_paint.cpp:336 | same | `mrisp_paint -s 'map.tif#1' lh.round lh.o10` | yes: `mrisp_paint -s -f 7 rh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif ../surf/rh.sphere.reg ../surf/rh.avg_curv` |
| `-v` (int) | mrisp_paint.cpp:340 | diagnostic |  | - |
| `-?` | mrisp_paint.cpp:344 | same | `mrisp_paint -?` (prints and stops) | - |
| `-h` | mrisp_paint.cpp:344 | same | `mrisp_paint -h` (prints and stops) | - |
| `-u` | mrisp_paint.cpp:344 | same | `mrisp_paint -u` (prints and stops) | - |

## Values (2 of 2)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-COORDS white` | mrisp_paint.cpp:281 | same | `mrisp_paint -COORDS WHITE 'map.tif#4' lh.far lh.o17` | yes |
| `-COORDS pial` | mrisp_paint.cpp:283 | dead | always refused: `unsupported which_vertices`; both end alike: `mrisp_paint -COORDS pial bad.mgh lh.ball lh.o9` | - |
