# `specs/freesurfer-mris-register.md`, checked by a model

**Closed to the clean-room implementer of `mris_register`** (and of any other program of the surface family): the model was written by the spec's writer, who read FreeSurfer's source
(`docs/porting-guide.md` §1). The implementer uses the open tool `../freesurfer-mris-register-compare/`.

`model.cpp` is the spec's §4 in double precision and plain loops, one thread, written from its text; `model.py` gives it a recorded hemisphere's files and measures its registered sphere against FreeSurfer's. It
answers whether the text is enough and what the free choices move. Not a candidate: it prints nothing of §5.

```sh
D=validation/investigations/freesurfer-mris-register-spec-check; W=<a scratch folder>
g++ -O3 -march=native -std=c++17 -o $W/model $D/model.cpp
scripts/orchestration/boxed.sh 6 python -P $D/model.py --head ds000005-sub-01 --hemi lh --work $W          # 4 to 6 minutes
MODEL_CHANGE=ring scripts/orchestration/boxed.sh 6 python -P $D/model.py --head ds000005-sub-01 --hemi lh --work $W --tag=-ring     # one rule changed
MODEL_STEPS=1 ... --given 3.5 -6.5 10                    # every step's energy, the first rotation given
```

FreeSurfer's own energies to compare with: the official program with `FREESURFER_logSSE=1` in its environment (it prints no licence, unlike a diagnostic level) prints every energy's parts.

## Results (relay 45, 2026-12-23)

**Step by step**, ds005454-sub-16's left hemisphere: the first rotation (3.50, -6.50, 10.00) degrees with the sum 227,817.4 (FreeSurfer 227,816.3), about 3,400 rotations tried; the features' printed means and standard deviations equal to the third decimal, the
second feature's 13.841 for 13.839; the first energy 2,163,380 for 2,163,802 (its parts within 0.03 %), after the first step 2,096,172 for 2,096,609, at the start of the second feature 2,027,837 for 2,028,698.

**The registered sphere**, mean distance over the vertices in mm (none taken out by a rotation):

| surface | the model to FreeSurfer's recorded sphere | FreeSurfer with a last bit changed, or its exact arctangent, to its recorded one | with another sphere (`mris_sphere`'s seeds) |
|---|---|---|---|
| ds000005-sub-01 lh | 0.04 | 0.12 (0.04 to 0.18) | 0.34 |
| ds000228-sub-pixar008 lh | 0.28 | 0.10 (0.04 to 0.23) | 0.53 |
| ds000228-sub-pixar008 rh | 0.28 | 0.41 (0.14 to 0.87) | 0.69 |
| ds004173-sub-603309 rh | 0.16 | 0.23 (0.11 to 0.43) | 0.49 |
| ds005003-sub-RS001 rh | 0.12 | 0.26 (0.12 to 0.57) | 0.39 |
| ds005454-sub-16 lh | 0.84 | 0.80 (0.52 to 1.07) | 1.03 |
| ds005454-sub-16 rh | 1.29 | 0.78 (0.47 to 1.26) | 18.76 |
| the average | 0.43 | 0.38 | |

**One rule changed at a time** (distance to FreeSurfer's recorded sphere; energies computed):

| what is changed | ds000005-sub-01 lh | ds000228-sub-pixar008 lh | |
|---|---|---|---|
| nothing | 0.04 (926) | 0.28 (1,018) | |
| after the first epoch the sulcal depth's other epochs left out | 0.13 (583) | 0.20 (681) | as near, 40 % less work |
| only the first epoch, no second feature | 0.30 (294) | 0.62 (311) | |
| the correlation's direction divided by the variance, not its root | 0.78 | 0.93 | a MUST |
| the distances' pull divided by the count of the first ring, not of three | 0.74 | 0.86 | a MUST |
| the original distances and areas scaled by the surfaces' areas | 4.09 | 3.39 | a MUST |
| no rule for ill-conditioned fits | 0.04 | 0.28 | these two surfaces have none that matters |
