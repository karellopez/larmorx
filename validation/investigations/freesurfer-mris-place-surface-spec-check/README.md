# `specs/freesurfer-mris-place-surface.md` §8 to §16, checked by a model

**Closed to the clean-room implementer of `mris_place_surface`** (and of any other program of the surface family): written by the spec's writer, who read FreeSurfer's source (`docs/porting-guide.md` §1). The implementer uses the open tool
`../freesurfer-mris-place-surface-compare/`.

- `volumes.py`: the volumes the surface is placed in (options spec §3).
- `place.py`: makes the folder of one placement from a recorded subject (read only), and compares the model's surface with the recorded one.
- `place.cpp`: the placement: the still vertices, the targets, the movement, the removal of crossing faces; plain loops, one thread. It stops with a line after `##` where a case the text does not settle comes up (a vertex without a normal, fewer than five neighbours, a fit without an inverse, a step turned out of its cell).
- `library.hpp`: what the second contrast and the point set need of FreeSurfer's library, called by name (the filled interior and the distance maps, a label's histogram and its fit, the nearest vertex, the connected groups); their texts are elsewhere and have their own checks.
- `check.py`: all 36 recorded placements: every coordinate, and the lines with numbers; `--v8`: the 36 of version 8's stream (`--restore-255`, the basal ganglia everywhere and with a fourth region); `--long`: the six of a longitudinal time point.
- `ends.py`: small made heads whose surface touches the volume's end, with a T2 (`--heads 24`, twenty seconds each).
- `track_places.py`: where viewers put the lines of `--tps-vector`'s file, FreeSurfer's and the default one (FS-2196).
- `more.py`: a T2 (recon-all's own `-T2pial` run, both hemispheres), other limits, a FLAIR made from the T1, the edges' forces, a point set with rings, holes and prunings, `--fit`, and what recon-all adds to its calls when asked (`--blend-surf` and `--max-cbv-dist`, lesions, the first peaks, high myelin and a stop mask), and the options no pipeline gives (`--spring`, `--intensity` with a T2, `--shrink`, `--cbv-zero`, `--cover-seg`, `--neg-sign`, `--rip-projection`, `--mm-refine`): the model beside the official program (through the oracle cache; the inputs in `oracles/inputs/fs-place-surface-more/`).

```sh
D=$PWD/validation/investigations/freesurfer-mris-place-surface-spec-check; W=<a scratch folder>
validation/investigations/freesurfer-volume-probe/build.sh <workspace> $W/place $D/place.cpp
scripts/orchestration/boxed.sh 4 python -P $D/check.py --model $W/place --work $W/run [--heads ds005454-sub-16] [--hemis lh] [--which white]
scripts/orchestration/boxed.sh 7 python -P $D/more.py --model $W/place --work $W/more [recorded limits flair edges points fit longitudinal sick peaks peak myelin spring values shrink zero cover sign refine]
```

## Results (relay 49, 2026-12-24)

- **All 36 recorded placements (six heads, both hemispheres, `white.preaparc`, `white`, `pial.T1`): 4,588,260 vertices, 0 differ in any coordinate; 4,158 lines, 0 differ** (`check.py`).
- The volumes (`volumes.py` beside `--outvol-only`, one hemisphere, white and pial): 0 voxels. The still vertices beside `--ripflag-out`: the same 6,448.

**Relay 50 (2026-12-24), `more.py` and `check.py --v8`: 0 vertices and 0 lines differ in every case**; the table is the text's own (its §14).

**Relay 51 (2026-12-24)**: `more.py spring values scanner shrink zero cover sign refine` and `flair` through the oracle cache: 0 vertices and 0 lines differ in every case (the text's §14); `check.py --which white.preaparc` on ds005454 and ds000005 again, since a vertex that has become still keeps its last step now (the text's §8.6): 0 differ.

**Relay 52 (2026-12-25)**: 0 vertices and 0 lines differ in every case:

- all 72 recorded placements again (`check.py` and `check.py --v8`, the model as relay 51 left it): 9,443,010 vertices, 7,080 lines;
- `check.py --long`: the longitudinal time point of ds000114 (its own input surfaces, `--max-cbv-dist 3.5`, `--blend-surf .25`), six placements: 624,885 vertices, 452 lines;
- `ends.py`: 24 small made heads whose surface touches the volume's end, with a T2. **The model of relay 51 was wrong on every one of them**: a place outside a map of distances samples as 100, not 0, and the segmentation's label there is not the last voxel's but the one FreeSurfer's memory holds at that count (past the last column the next row's first voxel). Only the targets on a second contrast read there;
  with both corrected `more.py recorded flair refine` are the same as before. The last slice's end is left out: FreeSurfer reads past its memory (FS-2254).

What the first versions of §9 to §13 did not have right, each found by a difference: the box of the bounding volume is that of the very positions it is made for (225 targets of 105,651); the springs' resting length is kept in single precision (0.15 mm at one vertex after a whole placement); the weights too (`--fit 0.4`: 5e-4 mm).

What the options spec and the library's text did not say, each found by a difference (all now in §8 or in the texts named):

- a vertex's bucket is looked up in single precision (surfio §136.1 said double): the first error of a placement was 0.4 off in 1,831,639;
- the normals are made anew after the first removal of crossing faces, before the midline is looked for: 7 vertices of 95,160;
- `sse` is printed in single precision; the steps are numbered on through all scales.
