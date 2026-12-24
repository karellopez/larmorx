# `specs/freesurfer-mris-place-surface.md` §8, checked by a model

**Closed to the clean-room implementer of `mris_place_surface`** (and of any other program of the surface family): written by the spec's writer, who read FreeSurfer's source (`docs/porting-guide.md` §1). The implementer uses the open tool
`../freesurfer-mris-place-surface-compare/`.

- `volumes.py`: the volumes the surface is placed in (options spec §3).
- `place.py`: makes the folder of one placement from a recorded subject (read only), and compares the model's surface with the recorded one.
- `place.cpp`: the placement: the still vertices, the targets, the movement, the removal of crossing faces; plain loops, one thread. It stops with a line after `##` where a case the text does not settle comes up (a vertex without a normal, fewer than five neighbours, a fit without an inverse, a step turned out of its cell).
- `check.py`: all 36 recorded placements: every coordinate, and the lines with numbers.

```sh
D=$PWD/validation/investigations/freesurfer-mris-place-surface-spec-check; W=<a scratch folder>
validation/investigations/freesurfer-volume-probe/build.sh <workspace> $W/place $D/place.cpp
scripts/orchestration/boxed.sh 4 python -P $D/check.py --model $W/place --work $W/run [--heads ds005454-sub-16] [--hemis lh] [--which white]
```

## Results (relay 49, 2026-12-24)

RESULTS_PLACE

What the options spec and the library's text did not say, each found by a difference (all now in §8 or in the texts named):

- a vertex's bucket is looked up in single precision (surfio §136.1 said double): the first error of a placement was 0.4 off in 1,831,639;
- the normals are made anew after the first removal of crossing faces, before the midline is looked for: 7 vertices of 95,160;
- `sse` is printed in single precision; the steps are numbered on through all scales.
