# `specs/freesurfer-mris-sphere.md`, checked by a model

**Closed to the clean-room implementer of `mris_sphere`** (and of any other program of the surface family): the model
was written by the spec's writer, who read FreeSurfer's source (`docs/porting-guide.md` §1). The implementer uses the open
tool `../freesurfer-mris-sphere-compare/`.

`model.py` is the spec's §4 in Python, written from its text: whole arrays at a time, double precision, its own random
numbers, the averaging as a sparse matrix, the last folds removed locally. It answers whether the text is enough and
what the free choices move. Not a candidate: it is slow, and it prints nothing of §5.

```sh
M=validation/investigations/freesurfer-mris-sphere-spec-check/model.py
scripts/orchestration/boxed.sh 3 python -P $M --head ds005454-sub-16 --hemi rh --call full --out <file.npy>
scripts/orchestration/boxed.sh 3 python -P $M --head ds005454-sub-16 --hemi rh --call quick --out <file.npy>
#   --draws apart (the spec's rule), sector (one vertex per 45 degrees), random; --seed <k>
```

`diagnostics.cpp` is `fs_sphere_diagnostics`, which the open tool runs for `-v`, `-w`, `-debug` and `-expand`: `../freesurfer-volume-probe/build.sh <workspace> <output> <this folder>/diagnostics.cpp` (the unit oracle's compiler and
libraries). FreeSurfer's own program is never given these options (the licence check would print the licence file); this one passes the check by FreeSurfer's own switch and turns its diagnostics on only after the surfaces are read. With `-expand` it
leaves out the expansion's steps, whose count and spring weight are not numbers in FreeSurfer (FS-1536), and prints the lines the options spec gives them; the inflation with its expansion term is the library's.

**The replica beside it (relay 51, 2026-12-24)**, 20 calls: equal in every line and file, but for the RMS angle error of the status line (`-debug`; four calls), where the replica does not turn the angles' signs in a line minimization's
trial steps, and `-expand` with `-w`, which it does not have. (`expand*` in the default mode: `reproduce` ends as FreeSurfer does.)

## Results (relay 43, 2026-12-22 and 23)

Every run made with the final text, log `oracles/logs/fs-mris-sphere-spec-check-2026-12-23.log`. Distances are means over the vertices
in mm, after the best rotation. "FreeSurfer's own" is its run with a last bit of the input changed (quick) or with another
seed (full: `-seed 1` and `-seed 2`), against the recorded run.

| call | surface | draws | to the recorded sphere | FreeSurfer's own | folded faces, model and FreeSurfer |
|---|---|---|---|---|---|
| quick | ds005454-sub-16 rh | none | 0.48 | 0.30 | 3,186 and 3,516 |
| quick | ds005454-sub-16 lh | none | 0.09 | 0.20 | 2,138 and 2,246 |
| quick | ds000228-sub-pixar008 lh | none | 0.97 | 0.87 | 1,221 and 1,217 |
| quick | ds004173-sub-603309 rh | none | 0.24 | 0.27 | 15,909 and 15,925 |
| full | ds005454-sub-16 rh | apart, first seed | 2.48 | 1.88, 2.34 | 0 and 0 |
| full | ds005454-sub-16 rh | apart, second seed | 1.60 | 1.88, 2.34 | 0 and 0 |
| full | ds005454-sub-16 rh | sector | 2.44 | 1.88, 2.34 | 0 and 0 |
| full | ds005454-sub-16 lh | apart | 0.79 | 1.20, 1.13 | 4 and 7 |
| full | ds000228-sub-pixar008 lh | apart | 1.72 | 1.03, 0.72 | 0 and 0 |

On fsaverage4 the draw mattered (the spec's §4.3: 0.6 to 0.8 mm with `apart`, 2.2 to 3.0 with `sector`, 3.2 to 3.9 with `random`);
on ds005454-sub-16's right hemisphere `sector` is not clearly worse. An earlier version of the model, from the first draft
of the text, did not follow FreeSurfer (another scale, two whole rings, momentum steps in the full call): the text was
corrected from FreeSurfer's source, then the model.

