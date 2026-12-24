# `specs/freesurfer-mris-inflate.md`, checked by a model

**Closed to the clean-room implementer of `mris_inflate`** (and of any other program of the surface family): the model was written by the spec's writer, who read FreeSurfer's source (`docs/porting-guide.md` §1). The implementer
uses the open tool `../freesurfer-mris-inflate-compare/`.

`model.cpp` is recon-all's two calls in plain loops, one thread, written from the texts the spec names; `check.py` gives it the recorded heads' files and compares every bit.

```sh
D=validation/investigations/freesurfer-mris-inflate-spec-check; W=<a scratch folder>
g++ -O2 -ffp-contract=off -o $W/model $D/model.cpp
scripts/orchestration/boxed.sh 4 python -P $D/check.py --model $W/model --work $W [--heads ds005454-sub-16] [--double]
```

`diagnostics.cpp` is `fs_inflate_diagnostics`, which the open tool runs for `-v` and `-w`: `../freesurfer-volume-probe/build.sh <workspace> <output> $D/diagnostics.cpp` (the unit oracle's compiler and libraries). FreeSurfer's own program is never given these options (the
licence check would print the licence file); this one passes the check by FreeSurfer's own switch and turns its diagnostics on only after the surface is read.

## Results (relay 46, 2026-12-23)

All 24 recorded files (six heads, both hemispheres, `?h.inflated.nofix` and `?h.inflated`) and the twelve `?h.sulc`: **0 vertices and 0 values differ**. Two mistakes on the way: the time step 0.9 is a `float` in FreeSurfer's step (the texts said 0.9: corrected in
`specs/mris_inflate.md` and `specs/mris_smooth.md`); the depth's mean is a sum in double (the text was right).

`--double` takes 0.9 in double, a change in the eighth digit of each step:

| file (12 of each) | values that differ | mean distance, mm: average (largest) | largest distance, mm: average (largest) |
|---|---|---|---|
| `?h.inflated.nofix` | 99.4 to 100.0 % | 4.8e-05 (0.00033) | 0.011 (0.029) |
| `?h.inflated` | 99.5 to 100.0 % | 0.00032 (0.0035) | 0.021 (0.053) |
| `?h.sulc` | 97.5 to 99.1 % | 1.5e-05 (3.7e-05) | 0.13 (0.39) |
