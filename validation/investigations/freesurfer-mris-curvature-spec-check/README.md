# `specs/freesurfer-mris-curvature.md` and `specs/freesurfer-mris-smooth.md`, checked by a model

**Closed to the clean-room implementers of `mris_curvature` and `mris_smooth`** (and of any other program of the surface family): the model was written by the specs' writer, who read FreeSurfer's source (`docs/porting-guide.md` §1). The implementers use
the open tools `../freesurfer-mris-curvature-compare/` and `../freesurfer-mris-smooth-probe/`.

`model.cpp` is recon-all's two calls of each program in plain loops, one thread, written from the texts the specs name; it calls FreeSurfer's own functions, by name, for the random numbers, the small matrices' decompositions, the angle of two vectors and the histogram's peak (compared elsewhere: fs.core's and fs.maths' open probes).
`check.py` gives it the recorded heads' files, compares every value, and looks for each line it prints in recon-all's log.

```sh
D=validation/investigations/freesurfer-mris-curvature-spec-check; W=<a scratch folder>
validation/investigations/freesurfer-volume-probe/build.sh <workspace> $W/model $PWD/$D/model.cpp
scripts/orchestration/boxed.sh 4 python -P $D/check.py --model $W/model --work $W [--heads ds005454-sub-16] [--calls nofix,smoothwm,white,inflated]
$W/model lists 3 7 8 <surface>      # the sampled lists' hashes, as fs_surfio_probe's step `lists` prints them (group screal)
```

## Results (relay 47, 2026-12-23)

- All 72 recorded files (six heads, both hemispheres: `?h.smoothwm.nofix`, `?h.smoothwm`, `?h.white.preaparc.K` and `.H`, `?h.inflated.K` and `.H`): **0 values differ**. The programs' lines with numbers stand in recon-all's logs.
- The sampled lists of ds000005-sub-01's left `smoothwm` (7 rings of 8): counts, lists and original distances have the probe's hashes.
- Everything but the sampling agreed at the first run. The sampling did not, twice, and the text (surfio §140.1) now says why: a ring that the list holds already is asked for again (its vertices stand twice), and the draw that is kept counts as a try.
- With other seeds: `specs/freesurfer-mris-curvature.md` §4.3.
