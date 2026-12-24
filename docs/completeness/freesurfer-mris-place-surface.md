# mris_place_surface: what is complete and what is not

Every option FreeSurfer 8.2.0's `mris_place_surface` takes, beside the comparisons with FreeSurfer's program that use it in
larmorx's replica. Made by `validation/investigations/completeness/place_surface.py` from the original's source, the
recordings and the probe's lists. Not edited by hand. Each comparison passes: the validation record
(`docs/validation/freesurfer-mris-place-surface.md`), without which the page is not made.

## The states

| State | Complete | Meaning |
|---|---|---|
| same | yes | both programs ran on the probe and wrote the same bytes |
| cases | yes | passing parity cases use it (their number is given) |
| both fail | yes | the original fails or crashes on the probe, and larmorx refuses it too |
| differs | no | both ran on the probe and the results differ |
| refused | no | the original does it; larmorx answers that it does not support it yet |
| fails | no | the original does it; larmorx fails with another message |
| missing | no | larmorx has no such operation yet |
| no case | no | larmorx accepts it, and no parity case uses it: nothing proves it |

## The counts

| Program | Items | Complete | Open | same | cases | both fail | differs | refused | fails | missing | no case |
|---|---|---|---|---|---|---|---|---|---|---|---|
| mris_place_surface | 98 | 97 | 1 | 14 | 80 | 3 | 0 | 0 | 0 | 0 | 1 |
| **all** | 98 | 97 | 1 | 14 | 80 | 3 | 0 | 0 | 0 | 0 | 1 |

The comparisons: 210 recorded calls (six heads in both streams, one with a T2w image); 79 whole placements; 76 calls that end earlier; 36 states before a positioning; 8 options on a real head; 31 calls that crash FreeSurfer.
`P`, the placement an option without a comparison is tried on by both programs: `--adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-label lh.cortex.label`.

## mris_place_surface

### mris_place_surface: options (97 of 98 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `--help` | mris_place_surface.cpp:954 | cases | 1 calls that end earlier |
| `--version` | mris_place_surface.cpp:955 | cases | 1 calls that end earlier |
| `--debug` | mris_place_surface.cpp:956 | cases | 1 calls that end earlier |
| `--checkopts` | mris_place_surface.cpp:957 | cases | 2 calls that end earlier |
| `--nocheckopts` | mris_place_surface.cpp:958 | cases | 1 calls that end earlier |
| `--white` | mris_place_surface.cpp:960 | cases | 46 whole placements, 35 calls that end earlier, 26 states before a positioning, 52 recorded calls, 18 crashes |
| `--pial` | mris_place_surface.cpp:961 | cases | 28 whole placements, 4 calls that end earlier, 10 states before a positioning, 28 recorded calls |
| `--use-aparc` | mris_place_surface.cpp:962 | cases | 1 whole placements, 1 states before a positioning |
| `--rip-wmsa` | mris_place_surface.cpp:963 | cases | 2 whole placements, 2 states before a positioning |
| `--no-rip-wmsa` | mris_place_surface.cpp:964 | same | tried: `P --rip-wmsa --no-rip-wmsa` |
| `--rip-freeze` | mris_place_surface.cpp:965 | same | tried: `P --rip-freeze` |
| `--no-rip-freeze` | mris_place_surface.cpp:966 | cases | 1 whole placements, 1 states before a positioning |
| `--rip-lesion` | mris_place_surface.cpp:967 | cases | 2 whole placements, 2 states before a positioning |
| `--no-rip-lesion` | mris_place_surface.cpp:968 | same | tried: `P --rip-lesion --no-rip-lesion` |
| `--rip-bg` | mris_place_surface.cpp:969 | cases | 5 whole placements, 1 calls that end earlier, 5 states before a positioning, 38 recorded calls |
| `--rip-bg-lof` | mris_place_surface.cpp:970 | cases | 3 whole placements, 3 states before a positioning, 24 recorded calls |
| `--no-rip-bg-lof` | mris_place_surface.cpp:971 | same | tried: `P --rip-bg-lof --no-rip-bg-lof` |
| `--rip-bg-no-annot` | mris_place_surface.cpp:972 | cases | 2 whole placements, 2 states before a positioning, 12 recorded calls |
| `--no-rip-bg` | mris_place_surface.cpp:973 | same | tried: `P --rip-bg --no-rip-bg` |
| `--rip-midline` | mris_place_surface.cpp:974 | same | tried: `P --no-rip-midline --rip-midline` |
| `--no-rip-midline` | mris_place_surface.cpp:975 | cases | 3 whole placements, 1 calls that end earlier, 3 states before a positioning |
| `--no-rip` | mris_place_surface.cpp:976 | cases | 55 whole placements, 1 calls that end earlier, 22 states before a positioning, 14 crashes |
| `--no-intensity-proc` | mris_place_surface.cpp:983 | same | tried: `P --no-intensity-proc` |
| `--first-peak-d1` | mris_place_surface.cpp:984 | cases | 2 whole placements, 2 states before a positioning |
| `--no-first-peak-d1` | mris_place_surface.cpp:985 | same | tried: `P --first-peak-d1 --no-first-peak-d1` |
| `--first-peak-d2` | mris_place_surface.cpp:986 | cases | 2 whole placements, 2 states before a positioning |
| `--no-first-peak-d2` | mris_place_surface.cpp:987 | same | tried: `P --first-peak-d2 --no-first-peak-d2` |
| `--neg-sign` | mris_place_surface.cpp:988 | cases | 1 whole placements, 1 states before a positioning |
| `--cbv-zero` | mris_place_surface.cpp:989 | cases | 2 whole placements, 3 states before a positioning |
| `--no-cbv-zero` | mris_place_surface.cpp:990 | same | tried: `P --cbv-zero --no-cbv-zero` |
| `--lh` | mris_place_surface.cpp:991 | cases | 72 whole placements, 25 calls that end earlier, 34 states before a positioning, 40 recorded calls, 16 crashes |
| `--rh` | mris_place_surface.cpp:992 | cases | 3 whole placements, 2 states before a positioning, 40 recorded calls |
| `--smooth-after-rip` | mris_place_surface.cpp:993 | cases | 1 whole placements, 1 states before a positioning |
| `--restore-255` | mris_place_surface.cpp:994 | cases | 1 whole placements, 2 calls that end earlier, 1 states before a positioning, 36 recorded calls |
| `--rip-projection` | mris_place_surface.cpp:995 | cases | 1 whole placements, 1 calls that end earlier, 1 states before a positioning |
| `--fill-lat-vents` | mris_place_surface.cpp:1002 | cases | 4 calls that end earlier |
| `--pin-medial-wall` | mris_place_surface.cpp:1010 | cases | 4 whole placements, 2 calls that end earlier, 1 states before a positioning, 28 recorded calls |
| `--no-pin-medial-wall` | mris_place_surface.cpp:1016 | same | tried: `P --pin-medial-wall lh.cortex.label --no-pin-medial-wall` |
| `--seg` | mris_place_surface.cpp:1017 | cases | 25 whole placements, 14 calls that end earlier, 12 states before a positioning, 80 recorded calls, 1 on a real head, 5 crashes |
| `--no-seg` | mris_place_surface.cpp:1022 | both fail | exit 1: -- (tried: `P --no-rip-midline --no-seg`) |
| `--wm` | mris_place_surface.cpp:1025 | cases | 17 whole placements, 9 calls that end earlier, 12 states before a positioning, 80 recorded calls |
| `--invol` | mris_place_surface.cpp:1031 | cases | 72 whole placements, 24 calls that end earlier, 34 states before a positioning, 80 recorded calls, 17 crashes |
| `--stopmask` | mris_place_surface.cpp:1036 | cases | 1 whole placements, 1 calls that end earlier, 1 states before a positioning |
| `--mmvol` | mris_place_surface.cpp:1042 | cases | 5 whole placements, 2 calls that end earlier, 2 recorded calls, 2 on a real head, 1 crashes |
| `--cover-seg` | mris_place_surface.cpp:1068 | cases | 1 whole placements, 1 calls that end earlier, 1 states before a positioning |
| `--cover_seg` | mris_place_surface.cpp:1068 | cases | 1 whole placements, 1 states before a positioning |
| `--mm-min-p-grey` | mris_place_surface.cpp:1073 | cases | 2 whole placements, 1 on a real head, 1 crashes |
| `--mm-weights` | mris_place_surface.cpp:1077 | cases | 3 whole placements, 2 states before a positioning |
| `--mm-refine` | mris_place_surface.cpp:1080 | cases | 5 whole placements, 2 on a real head, 9 crashes |
| `--i` | mris_place_surface.cpp:1104 | cases | 72 whole placements, 38 calls that end earlier, 34 states before a positioning, 80 recorded calls, 4 on a real head, 18 crashes |
| `--outvol` | mris_place_surface.cpp:1111 | cases | 24 recorded calls |
| `--outvol-only` | mris_place_surface.cpp:1116 | cases | 11 calls that end earlier |
| `--blend-surf` | mris_place_surface.cpp:1122 | cases | 1 whole placements, 2 calls that end earlier, 1 states before a positioning |
| `--rip-surf` | mris_place_surface.cpp:1128 | cases | 1 whole placements, 1 calls that end earlier, 1 states before a positioning, 26 recorded calls |
| `--rip-label` | mris_place_surface.cpp:1133 | cases | 6 whole placements, 1 calls that end earlier, 2 states before a positioning, 54 recorded calls |
| `--rip-overlay` | mris_place_surface.cpp:1139 | cases | 1 whole placements, 2 calls that end earlier, 1 states before a positioning |
| `--o` | mris_place_surface.cpp:1144 | cases | 72 whole placements, 35 calls that end earlier, 34 states before a positioning, 80 recorded calls, 18 crashes |
| `--repulse-surf` | mris_place_surface.cpp:1149 | cases | 29 whole placements, 4 calls that end earlier, 10 states before a positioning, 28 recorded calls, 8 crashes |
| `--white-surf` | mris_place_surface.cpp:1154 | cases | 27 whole placements, 3 calls that end earlier, 9 states before a positioning, 28 recorded calls, 8 crashes |
| `--aparc` | mris_place_surface.cpp:1159 | cases | 7 whole placements, 1 calls that end earlier, 5 states before a positioning, 54 recorded calls |
| `--max-cbv-dist` | mris_place_surface.cpp:1166 | cases | 2 whole placements, 2 states before a positioning |
| `--adgws` | mris_place_surface.cpp:1173 | same | tried: `--adgws gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1 --nsmooth 5 --rip-label lh.cortex.label` |
| `--adgws-in` | mris_place_surface.cpp:1173 | cases | 72 whole placements, 25 calls that end earlier, 34 states before a positioning, 80 recorded calls, 17 crashes |
| `--adgws-out` | mris_place_surface.cpp:1183 | cases | 2 calls that end earlier |
| `--white_border_hi` | mris_place_surface.cpp:1191 | cases | 1 whole placements, 1 states before a positioning |
| `--white_border_low` | mris_place_surface.cpp:1196 | cases | 1 whole placements, 1 states before a positioning |
| `--white_border_low_factor` | mris_place_surface.cpp:1201 | cases | 2 whole placements, 2 states before a positioning |
| `--white_outside_low` | mris_place_surface.cpp:1206 | cases | 1 whole placements, 1 states before a positioning |
| `--white_inside_hi` | mris_place_surface.cpp:1211 | cases | 1 whole placements, 1 states before a positioning |
| `--white_outside_hi` | mris_place_surface.cpp:1216 | cases | 1 whole placements, 1 states before a positioning |
| `--pial_border_hi` | mris_place_surface.cpp:1221 | cases | 1 whole placements, 1 states before a positioning |
| `--pial_border_low` | mris_place_surface.cpp:1226 | cases | 1 whole placements, 1 states before a positioning |
| `--pial_outside_low` | mris_place_surface.cpp:1231 | cases | 1 whole placements, 1 states before a positioning |
| `--pial_inside_hi` | mris_place_surface.cpp:1236 | cases | 1 whole placements, 1 states before a positioning |
| `--pial_outside_hi` | mris_place_surface.cpp:1241 | cases | 1 whole placements, 1 states before a positioning |
| `--nsmooth` | mris_place_surface.cpp:1248 | cases | 5 whole placements, 1 calls that end earlier, 4 states before a positioning, 80 recorded calls |
| `--mm_min_inside` | mris_place_surface.cpp:1253 | cases | 2 whole placements |
| `--mm_max_inside` | mris_place_surface.cpp:1258 | cases | 2 whole placements |
| `--mm_min_outside` | mris_place_surface.cpp:1263 | cases | 2 whole placements |
| `--mm_max_outside` | mris_place_surface.cpp:1268 | cases | 2 whole placements |
| `--debug-vertex` | mris_place_surface.cpp:1419 | no case | a diagnostic setting, never given to the official program: written from the source |
| `--ripflag-out` | mris_place_surface.cpp:1425 | cases | 2 whole placements |
| `--sd` | mris_place_surface.cpp:1431 | cases | 1 calls that end earlier |
| `--s` | mris_place_surface.cpp:1437 | cases | 2 whole placements, 6 calls that end earlier, 2 states before a positioning |
| `--segvolname` | mris_place_surface.cpp:1450 | both fail | exit 1: error: mghRead(./subj/mri/other.mgz, -1): could not open file  (tried: `--adgws-in gw.dat --sd . --s subj lh orig lh.out --white --threads 1 --segvolname other.mgz`) |
| `--involname` | mris_place_surface.cpp:1456 | both fail | exit 1: error: mghRead(./subj/mri/other.mgz, -1): could not open file  (tried: `--adgws-in gw.dat --sd . --s subj lh orig lh.out --white --threads 1 --involname other.mgz`) |
| `--thickness` | mris_place_surface.cpp:1462 | cases | 5 calls that end earlier, 26 recorded calls, 1 crashes |
| `--curv-map` | mris_place_surface.cpp:1493 | cases | 7 calls that end earlier, 52 recorded calls, 1 crashes |
| `--area-map` | mris_place_surface.cpp:1524 | cases | 1 whole placements, 4 calls that end earlier, 52 recorded calls |
| `--fit` | mris_place_surface.cpp:1545 | cases | 4 whole placements, 1 calls that end earlier, 3 crashes |
| `--threads` | mris_place_surface.cpp:1595 | cases | 1 whole placements, 1 calls that end earlier, 1 states before a positioning, 80 recorded calls |
| `--nthreads` | mris_place_surface.cpp:1595 | same | tried: `--adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --nthreads 1 --nsmooth 5 --rip-label lh.cortex.label` |
| `--max-threads` | mris_place_surface.cpp:1603 | cases | 1 calls that end earlier |
| `--max-threads-1` | mris_place_surface.cpp:1610 | cases | 1 calls that end earlier |
| `--max-threads-minus-1` | mris_place_surface.cpp:1610 | same | tried: `--adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --max-threads-minus-1 --nsmooth 5 --rip-label lh.cortex.label` |
| `--alt-border-low` | mris_place_surface.cpp:1618 | cases | 1 whole placements, 1 calls that end earlier, 1 states before a positioning |
| `--local-max` | mris_place_surface.cpp:1624 | cases | 2 whole placements |
| `--target` | mris_place_surface.cpp:1629 | cases | 13 whole placements |
