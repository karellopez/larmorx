# mris_place_surface, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_place_surface.cpp | same | `mris_place_surface --THICKNESS rh.cube rh.bumpy 0 5 rh.o9` |

## Options (117 of 117, 2 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mris_place_surface.cpp:954 | same | `mris_place_surface --help` (prints and stops) |
| `--version` | mris_place_surface.cpp:955 | same | `mris_place_surface --version` |
| `--debug` | mris_place_surface.cpp:956 | same | `mris_place_surface --debug --THICKNESS rh.cube rh.bumpy 0 5 rh.o9` |
| `--checkopts` | mris_place_surface.cpp:957 | same | `mris_place_surface --white --i a --o b --checkopts` |
| `--nocheckopts` | mris_place_surface.cpp:958 | same | `mris_place_surface --nocheckopts --THICKNESS rh.cube rh.bumpy 0 5 rh.o9` |
| `--white` | mris_place_surface.cpp:960 | same | `mris_place_surface --white --s subj lh orig out` |
| `--pial` | mris_place_surface.cpp:961 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --invol t1f.mgh -...` |
| `--use-aparc` | mris_place_surface.cpp:962 | same | `mris_place_surface --use-aparc --THICKNESS rh.cube rh.bumpy 0 5 rh.o9` |
| `--rip-wmsa` | mris_place_surface.cpp:963 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --i lh.cube --rip-wmsa --rip-lesi...` |
| `--no-rip-wmsa` | mris_place_surface.cpp:964 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-lab...` |
| `--rip-freeze` | mris_place_surface.cpp:965 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-lab...` |
| `--no-rip-freeze` | mris_place_surface.cpp:966 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --i lh.cube --rip-wmsa --rip-lesi...` |
| `--rip-lesion` | mris_place_surface.cpp:967 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --i lh.cube --rip-wmsa --rip-lesi...` |
| `--no-rip-lesion` | mris_place_surface.cpp:968 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-lab...` |
| `--rip-bg` | mris_place_surface.cpp:969 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --aparc lh.aparc.annot --rip-bg` |
| `--rip-bg-lof` | mris_place_surface.cpp:970 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --aparc lh.plain.annot --no-rip-m...` |
| `--no-rip-bg-lof` | mris_place_surface.cpp:971 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-lab...` |
| `--rip-bg-no-annot` | mris_place_surface.cpp:972 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --wm wm.mgh --seg...` |
| `--no-rip-bg` | mris_place_surface.cpp:973 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-lab...` |
| `--rip-midline` | mris_place_surface.cpp:974 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-lab...` |
| `--no-rip-midline` | mris_place_surface.cpp:975 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --rip-overlay over.mgh --no-rip-m...` |
| `--no-rip` | mris_place_surface.cpp:976 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip` |
| `--no-intensity-proc` | mris_place_surface.cpp:983 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-lab...` |
| `--first-peak-d1` | mris_place_surface.cpp:984 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --first-peak-d1` |
| `--no-first-peak-d1` | mris_place_surface.cpp:985 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-lab...` |
| `--first-peak-d2` | mris_place_surface.cpp:986 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --first-peak-d2` |
| `--no-first-peak-d2` | mris_place_surface.cpp:987 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-lab...` |
| `--neg-sign` | mris_place_surface.cpp:988 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --neg-sign` |
| `--cbv-zero` | mris_place_surface.cpp:989 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --no-rip --cbv-ze...` |
| `--no-cbv-zero` | mris_place_surface.cpp:990 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-lab...` |
| `--lh` | mris_place_surface.cpp:991 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip` |
| `--rh` | mris_place_surface.cpp:992 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --wm wm.mgh --no-...` |
| `--smooth-after-rip` | mris_place_surface.cpp:993 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --nsmooth 3 --smooth-after-rip` |
| `--restore-255` | mris_place_surface.cpp:994 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --restore-255 --outvol-only w1.mg...` |
| `--rip-projection` (float, float, float) | mris_place_surface.cpp:995 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --rip-lesion --rip-projection -1 ...` |
| `--fill-lat-vents` (float, int, int) | mris_place_surface.cpp:1002 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --fill-lat-vents 1 1 1 --outvol-o...` |
| `--pin-medial-wall` (word) | mris_place_surface.cpp:1010 | same | `mris_place_surface --adgws-in stats.dat --lh --invol brain.mgh --wm wm.mgh --seg aseg.mgh --o lh.out --i lh.outer --pial --repulse-surf lh.outer --whi...` |
| `--no-pin-medial-wall` | mris_place_surface.cpp:1016 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-lab...` |
| `--seg` (word) | mris_place_surface.cpp:1017 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --outvol-only w0.mgh` |
| `--no-seg` | mris_place_surface.cpp:1022 | same | `mris_place_surface --no-seg --THICKNESS rh.cube rh.bumpy 0 5 rh.o9` |
| `--wm` (word) | mris_place_surface.cpp:1025 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --outvol-only w0.mgh` |
| `--invol` (word) | mris_place_surface.cpp:1031 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip` |
| `--stopmask` (word) | mris_place_surface.cpp:1036 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --no-rip --stopma...` |
| `--mmvol` (word, word) | mris_place_surface.cpp:1042 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.vgbumpy --o lh.out --pial --repulse-surf lh.vgcube --white-surf lh.vgcube --seg aseg....` |
| `--cover-seg` (word) | mris_place_surface.cpp:1068 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --wm wm.mgh --seg...` |
| `--cover_seg` (word) | mris_place_surface.cpp:1068 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --wm wm.mgh --no-...` |
| `--mm-min-p-grey` (float) | mris_place_surface.cpp:1073 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.vgbumpy --o lh.out --pial --repulse-surf lh.vgcube --white-surf lh.vgcube --seg aseg....` [FreeSurfer's result now; its stored one was another] |
| `--mm-weights` | mris_place_surface.cpp:1077 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --no-rip --repuls...` |
| `--mm-refine` | mris_place_surface.cpp:1080 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.vgbumpy --o lh.out --pial --repulse-surf lh.vgcube --white-surf lh.vgcube --seg aseg....` |
| `--i` (word) | mris_place_surface.cpp:1104 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip` |
| `--outvol` (word) | mris_place_surface.cpp:1111 | same | `mris_place_surface --outvol outvol.mgz --THICKNESS rh.cube rh.bumpy 0 5 rh.o9` |
| `--outvol-only` (word) | mris_place_surface.cpp:1116 | same | `mris_place_surface --white --s subj lh orig out --adgws-out g1.dat --outvol-only v1.mgh` |
| `--blend-surf` (float, word) | mris_place_surface.cpp:1122 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --blend-surf .25 lh.cube` |
| `--rip-surf` (word) | mris_place_surface.cpp:1128 | same | `mris_place_surface --adgws-in stats.dat --lh --invol brain.mgh --wm wm.mgh --seg aseg.mgh --o lh.out --i lh.orig --white --rip-label lh.cortex.label -...` |
| `--rip-label` (word) | mris_place_surface.cpp:1133 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --rip-label lh.cortex.label --spr...` |
| `--rip-overlay` (word) | mris_place_surface.cpp:1139 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --rip-overlay over.mgh --no-rip-m...` |
| `--o` (word) | mris_place_surface.cpp:1144 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip` |
| `--repulse-surf` (word) | mris_place_surface.cpp:1149 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --surf-repulse 3 --repulse-surf lh.cube` |
| `--white-surf` (word) | mris_place_surface.cpp:1154 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --invol t1f.mgh -...` |
| `--aparc` (word) | mris_place_surface.cpp:1159 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --aparc lh.aparc.annot --rip-bg` |
| `--max-cbv-dist` (float) | mris_place_surface.cpp:1166 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --first-peak-d1 --first-peak-d2 --max-cbv-dist 3` |
| `--adgws` (word) | mris_place_surface.cpp:1173 | same | `mris_place_surface --adgws gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-label ...` |
| `--adgws-in` (word) | mris_place_surface.cpp:1173 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip` |
| `--adgws-out` (word) | mris_place_surface.cpp:1183 | same | `mris_place_surface --white --s subj lh orig out --adgws-out g1.dat --outvol-only v1.mgh` |
| `--white_border_hi` (float) | mris_place_surface.cpp:1191 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --white_border_hi 100 --white_outside_low 30 --whit...` |
| `--white_border_low` (float) | mris_place_surface.cpp:1196 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --white_border_low 60` |
| `--white_border_low_factor` (float) | mris_place_surface.cpp:1201 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --white_border_hi 100 --white_outside_low 30 --whit...` |
| `--white_outside_low` (float) | mris_place_surface.cpp:1206 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --white_border_hi 100 --white_outside_low 30 --whit...` |
| `--white_inside_hi` (float) | mris_place_surface.cpp:1211 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --white_border_hi 100 --white_outside_low 30 --whit...` |
| `--white_outside_hi` (float) | mris_place_surface.cpp:1216 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --white_border_hi 100 --white_outside_low 30 --whit...` |
| `--pial_border_hi` (float) | mris_place_surface.cpp:1221 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --no-rip --pial_b...` |
| `--pial_border_low` (float) | mris_place_surface.cpp:1226 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --no-rip --pial_b...` |
| `--pial_outside_low` (float) | mris_place_surface.cpp:1231 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --no-rip --pial_b...` |
| `--pial_inside_hi` (float) | mris_place_surface.cpp:1236 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --no-rip --pial_b...` |
| `--pial_outside_hi` (float) | mris_place_surface.cpp:1241 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --no-rip --pial_b...` |
| `--nsmooth` (int) | mris_place_surface.cpp:1248 | same | `mris_place_surface --adgws-in stats.dat --lh --invol brain.mgh --wm wm.mgh --seg aseg.mgh --o lh.out --i lh.orig --white --nsmooth 5` |
| `--mm_min_inside` (float) | mris_place_surface.cpp:1253 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.vgbumpy --o lh.out --pial --repulse-surf lh.vgcube --white-surf lh.vgcube --seg aseg....` |
| `--mm_max_inside` (float) | mris_place_surface.cpp:1258 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.vgbumpy --o lh.out --pial --repulse-surf lh.vgcube --white-surf lh.vgcube --seg aseg....` |
| `--mm_min_outside` (float) | mris_place_surface.cpp:1263 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.vgbumpy --o lh.out --pial --repulse-surf lh.vgcube --white-surf lh.vgcube --seg aseg....` |
| `--mm_max_outside` (float) | mris_place_surface.cpp:1268 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.vgbumpy --o lh.out --pial --repulse-surf lh.vgcube --white-surf lh.vgcube --seg aseg....` |
| `--intensity` (float) | mris_place_surface.cpp:1274 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --intensity 0` |
| `--hinge` (float) | mris_place_surface.cpp:1281 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --hinge 10` |
| `--spring_nzr` (float) | mris_place_surface.cpp:1287 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --rip-label lh.cortex.label --spr...` |
| `--spring` (float) | mris_place_surface.cpp:1293 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --spring .4` |
| `--tspring` (float) | mris_place_surface.cpp:1299 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --spring 2 --tspring 0 --nspring 0 --curv 0` |
| `--nspring` (float) | mris_place_surface.cpp:1305 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --spring 2 --tspring 0 --nspring 0 --curv 0` |
| `--curv` (float) | mris_place_surface.cpp:1312 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --spring 2 --tspring 0 --nspring 0 --curv 0` |
| `--surf-repulse` (float) | mris_place_surface.cpp:1319 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --surf-repulse 3 --repulse-surf lh.cube` |
| `--repulse` (float) | mris_place_surface.cpp:1325 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --no-rip --repuls...` |
| `--location` (float) | mris_place_surface.cpp:1332 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --n_averages 1 --intensity .1 --repulse 2 --nspring...` |
| `--tps` (float, int, int, int, float, int, float, word) | mris_place_surface.cpp:1339 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --tps 0 points.json 2 1 1 60 1 1` |
| `--tps-debug` | mris_place_surface.cpp:1372 | same | `mris_place_surface --tps-debug --area-map lh.cube lh.area` |
| `--tps-targetpointset` (word) | mris_place_surface.cpp:1373 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --tps 1 points.json 2 1 1 60 1 1 --tps-targetpoints...` |
| `--tps-vertexpointset` (word) | mris_place_surface.cpp:1378 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --tps 1 points.json 2 1 1 60 1 1 --tps-targetpoints...` |
| `--tps-mask` (word) | mris_place_surface.cpp:1383 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --tps 1 points.json 2 1 1 60 1 1 --tps-targetpoints...` |
| `--tps-vector` (word) | mris_place_surface.cpp:1388 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.vgbumpy --o lh.out --white --no-rip --tps-debug --tps 2 scanner.json 4 1 1 40 1 .5 --...` |
| `--tps-patch` (word) | mris_place_surface.cpp:1393 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --tps 1 points.json 2 1 1 60 1 1 --tps-mask nodir/a...` |
| `--location-mov-len` (float) | mris_place_surface.cpp:1399 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial --repulse-surf lh.cube --white-surf lh.cube --no-rip --locati...` |
| `--n_averages` (int) | mris_place_surface.cpp:1407 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --max-cbv-dist .7 --n_averages 9 --subiters 2` |
| `--subiters` (int) | mris_place_surface.cpp:1411 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --max-cbv-dist .7 --n_averages 9 --subiters 2` |
| `--shrink` (float) | mris_place_surface.cpp:1415 | diagnostic |  |
| `--debug-vertex` (int) | mris_place_surface.cpp:1419 | diagnostic |  |
| `--ripflag-out` (word) | mris_place_surface.cpp:1425 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --ripflag-out nodir/r.mgh --local-max nodir/l.mgh -...` |
| `--sd` (word) | mris_place_surface.cpp:1431 | same | `mris_place_surface --white --sd subj --s . lh orig out --outvol-only x.mgh` |
| `--s` (word, word, word, word) | mris_place_surface.cpp:1437 | same | `mris_place_surface --white --s subj lh orig out` |
| `--segvolname` (word) | mris_place_surface.cpp:1450 | same | `mris_place_surface --segvolname aseg.presurf.mgz --THICKNESS rh.cube rh.bumpy 0 5 rh.o9` |
| `--involname` (word) | mris_place_surface.cpp:1456 | same | `mris_place_surface --involname brain.mgz --THICKNESS rh.cube rh.bumpy 0 5 rh.o9` |
| `--thickness` (int, float, word, word) | mris_place_surface.cpp:1462 | same | `mris_place_surface --THICKNESS rh.cube rh.bumpy 0 5 rh.o9` |
| `--curv-map` (int, int, word) | mris_place_surface.cpp:1493 | same | `mris_place_surface --curv-map lh.cube x 3 lh.o4` |
| `--area-map` (word, word) | mris_place_surface.cpp:1524 | same | `mris_place_surface --area-map lh.bumpy lh.o5` |
| `--fit` | mris_place_surface.cpp:1545 | same | `mris_place_surface --fit lh.short t1b.mgh lh.cube 0 1 5 2 3 lh.out` |
| `--threads` (int) | mris_place_surface.cpp:1595 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-lab...` |
| `--nthreads` (int) | mris_place_surface.cpp:1595 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --nthreads 1 --nsmooth 5 --rip-la...` |
| `--max-threads` | mris_place_surface.cpp:1603 | same | `mris_place_surface --max-threads --THICKNESS rh.cube rh.bumpy 0 5 rh.o9` |
| `--max-threads-1` | mris_place_surface.cpp:1610 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --max-threads-1 --nsmooth 5 --rip...` |
| `--max-threads-minus-1` | mris_place_surface.cpp:1610 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --max-threads-minus-1 --nsmooth 5...` |
| `--alt-border-low` (float, word) | mris_place_surface.cpp:1618 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --alt-border-low lh.cortex.label .4` |
| `--local-max` (word) | mris_place_surface.cpp:1624 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --ripflag-out nodir/r.mgh --local-max nodir/l.mgh -...` |
| `--target` (word) | mris_place_surface.cpp:1629 | same | `mris_place_surface --adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip --o lh.other.gii --target lh.targ.asc` |

## Values (3 of 3)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--s white.preaparc` | mris_place_surface.cpp:1448 | same | `mris_place_surface --white --s subj lh white.preaparc out --outvol-only x.mgh` |
| `--s white` | mris_place_surface.cpp:1448 | same | `mris_place_surface --white --s subj lh white out` |
| `--s orig` | mris_place_surface.cpp:1674 | same | `mris_place_surface --white --s subj lh orig out` |
