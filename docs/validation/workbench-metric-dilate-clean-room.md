# Parity: Connectome Workbench's wb_command -metric-dilate

**4 case(s) fail.** 17 cases on the `standard` tier: 13 pass, 0 rejected by both, 0 expected divergences, 4 failures.

- **Validated:** larmorx workbench wb_command -metric-dilate (the clean room, crates/larmorx-workbench)
- **Reference:** Connectome Workbench 2.2.1, the official Linux build (GCC 9.4), one thread, in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity workbench-metric-dilate-clean-room --tier standard`
- **Original programs:** 1166 runs: 44 from the oracle cache, 1122 run (420 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 728 chosen lines and the drawn ones; each in both modes: exit status, messages and every file, by value (`specs/wb-command.md` §10).

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, messages, the files written, everything in them but the numbers of arrays | the same content |
| regions, masks, lists of vertices or voxels without data | the same numbers |
| other numbers | the threshold of `specs/wb-metric-dilate.md`, or a proven tie (at most 1 vertex in 1,000 of a real surface) |
| the default | the same, or a defect of the original named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 12 | 9 | 0 | 0 | 3 |
| random | 2 | 1 | 0 | 0 | 1 |
| real | 3 | 3 | 0 | 0 | 0 |

## Failures

### `values`

values of every kind

- **126 lines** (count = 2, threshold 0): 'coarse.mixed.func.gii coarse.surf.gii 15 out.func.gii -linear': reproduce: file out.func.gii: 1 of 38 vertices beyond the threshold; vertex 18, column 0: np.float32(nan) / np.float32(-inf), limit 0.000555; no tie at vertex 18, column 0: [nan] / [-inf]; 'coarse.large.func.gii coarse.surf.gii 15 out.func.gii -linear': reproduce: file out.func.gii: 1 of 38 vertices beyond the threshold; vertex 7, column 0: np.float32(-inf) / np.float32(inf), limit 2.15e+34; no tie at vertex 7, column 0: [-inf] / [inf]

### `areas`

areas from a metric

- **72 lines** (count = 9, threshold 0): 'fine.patch.func.gii fine.surf.gii 6 out.func.gii -corrected-areas fine.area-minus.func.gii  -linear': reproduce: file out.func.gii: 68 of 578 vertices beyond the threshold; vertex 8, column 0: np.float32(7.169685) / np.float32(6.3145366), limit 0.000826; no tie at vertex 8, column 0: [7.16968489] / [6.31453657]; 'coarse.maps.func.gii coarse.surf.gii 6 out.func.gii -corrected-areas coarse.area-minus.func.gii  -linear': reproduce: file out.func.gii: 4 of 38 vertices beyond the threshold; vertex 0, column 1: np.float32(5.684876) / np.float32(4.8559527), limit 0.000626; no tie at vertex 3, column 0: [6.53302383] / [6.74104452]; 'fine.patch.func.gii fine.surf.gii 6 out.func.gii -corrected-areas fine.area-minus.func.gii -bad-vertex-roi fine.bad.func.gii -linear': reproduce: file out.func.gii: 68 of 578 vertices beyond the threshold; vertex 8, column 0: np.float32(7.169685) / np.float32(6.3145366), limit 0.000826; no tie at vertex 8, column 0: [7.16968489] / [6.31453657]; 'coarse.maps.func.gii coarse.surf.gii 6 out.func.gii -corrected-areas coarse.area-minus.func.gii -bad-vertex-roi coarse.bad.func.gii -linear': reproduce: file out.func.gii: 3 of 38 vertices beyond the threshold; vertex 3, column 0: np.float32(6.533024) / np.float32(6.7410445), limit 0.000555; no tie at vertex 3, column 0: [6.53302383] / [6.74104452]; 'fine.patch.func.gii fine.surf.gii 6 out.func.gii -corrected-areas fine.area-nan.func.gii  -linear': reproduce: file out.func.gii: 92 of 578 vertices beyond the threshold; vertex 7, column 0: np.float32(7.278727) / np.float32(7.072686), limit 0.000826; no tie at vertex 7, column 0: [7.27872705] / [7.0726862]

### `surfaces`

surfaces of every kind

- **93 lines** (count = 2, threshold 0): 'fine.speckled.func.gii fine-nan.surf.gii 5 out.func.gii  -linear': reproduce: file out.func.gii: 9 of 578 vertices beyond the threshold; vertex 24, column 0: np.float32(8.363401) / np.float32(8.345537), limit 0.000758; no tie at vertex 24, column 0: [8.36340141] / [8.34553719]; 'fine.full.func.gii fine-nan.surf.gii 5 out.func.gii -bad-vertex-roi fine.bad.func.gii -linear': reproduce: file out.func.gii: 2 of 578 vertices beyond the threshold; vertex 77, column 0: np.float32(4.684884) / np.float32(4.7523766), limit 0.000826; no tie at vertex 77, column 0: [4.68488407] / [4.75237656]

### `random-standard`

400 lines drawn with files made for them

- **400 lines** (count = 3, threshold 0): 'drawn.func.gii drawn.surf.gii 0.0248 out.func.gii  -data-roi data.func.gii -corrected-areas area.func.gii -legacy-cutoff': reproduce: file out.func.gii: 1 of 102 vertices beyond the threshold; vertex 30, column 2: np.float32(-7.045031) / np.float32(-7.736486), limit 0.00402; no tie at vertex 30, column 2: [-7.04503107] / [-7.73648596]; 'drawn.func.gii drawn.surf.gii 1.77 out.func.gii -bad-vertex-roi bad.func.gii  -data-roi data.func.gii -corrected-areas area.func.gii -legacy-cutoff': reproduce: file out.func.gii: 1 of 258 vertices beyond the threshold; vertex 47, column 0: np.float32(-1.9447806) / np.float32(-1.9559009), limit 0.00247; no tie at vertex 47, column 0: [-1.94478059] / [-1.95590091]; 'drawn.func.gii drawn.surf.gii 12.7 out.func.gii -linear -bad-vertex-roi bad.func.gii ': reproduce: file out.func.gii: 1 of 326 vertices beyond the threshold; vertex 150, column 1: np.float32(-2.8999872) / np.float32(4.5289783), limit 0.00392; no tie at vertex 150, column 1: [-2.89998722] / [4.52897835]

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (c7555d3f31da) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

Masked: the program's own path, and in the files `ProgramProvenance` (larmorx's names larmorx, in both modes) and `WorkingDirectory`.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `calls` | pass | 2/2 | fMRIPrep's call |
| `values` | fail | 1/2 | values of every kind |
| `distances` | pass | 2/2 | the distance |
| `bad` | pass | 2/2 | a region of bad vertices |
| `maps` | pass | 2/2 | a region for each map |
| `data` | pass | 2/2 | a region with data |
| `exponent` | pass | 2/2 | the weights' exponent and the older rule |
| `areas` | fail | 1/2 | areas from a metric |
| `surfaces` | fail | 1/2 | surfaces of every kind |
| `column` | pass | 2/2 | one column |
| `outputs` | pass | 2/2 | names of outputs |
| `arguments` | pass | 2/2 | wrong arguments and files |
| `random-smoke` | pass | 2/2 | 20 lines drawn with files made for them |
| `random-standard` | fail | 1/2 | 400 lines drawn with files made for them |
| `real-adult` | pass | 2/2 | a recorded head (ds000005-sub-01-classic), both hemispheres |
| `real-child` | pass | 2/2 | a recorded head (ds000228-sub-pixar008-classic), both hemispheres |
| `real-moved` | pass | 2/2 | a recorded head (ds004173-sub-603309-classic), both hemispheres |
