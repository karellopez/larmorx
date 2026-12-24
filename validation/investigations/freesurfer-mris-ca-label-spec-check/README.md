# `specs/mris_ca_label.md`, checked by a model

**Closed to the clean-room implementer of `mris_ca_label`** (and of any other program of the surface family): written by the spec's writer, who read FreeSurfer's source (`docs/porting-guide.md` §1). The implementer uses the open tools `../freesurfer-mris-ca-label-compare/` and `../freesurfer-mris-ca-label-probe/`.

`model.cpp`: recon-all's calls from the options spec's §2 to §7 and the sections of `specs/freesurfer-surfio.md` named there, in plain loops, one thread; the surface, its curvatures and the averaging from `../freesurfer-mris-curvature-spec-check/model.cpp` (included). FreeSurfer's own functions are called by name for the random
numbers, the small matrices and the colour table (compared elsewhere).

```sh
D=validation/investigations/freesurfer-mris-ca-label-spec-check; W=<a scratch folder>
validation/investigations/freesurfer-volume-probe/build.sh <workspace> $W/calabel $PWD/$D/model.cpp
scripts/orchestration/boxed.sh 5 python -P $D/check.py --model $W/calabel --work $W [--heads ds005454-sub-16] [--show]
```

## Results (relay 48, 2026-12-23)

- **36 recorded calls (six heads, both hemispheres, three atlases): every vertex's annotation and all 882 lines with counts.**
- What the text did not say or said otherwise, each found by a difference: the sphere is centred before it is put on radius 100 (it does not count as a sphere there: 25 of 79,909 vertices got another class node); the first found of equally near nodes; the islands' order (annotation by annotation, as the annotations stand) and their areas (the surface's as read, not the
  sphere's); the mode filter's end, its count and its first table entry; the order of the additions in a likelihood.
