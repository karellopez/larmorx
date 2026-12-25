# Parity: Connectome Workbench's wb_command -volume-to-surface-mapping

**6 case(s) fail.** 20 cases on the `standard` tier: 14 pass, 0 rejected by both, 0 expected divergences, 6 failures.

- **Validated:** larmorx workbench wb_command -volume-to-surface-mapping (the clean room, crates/larmorx-workbench)
- **Reference:** Connectome Workbench 2.2.1, the official Linux build (GCC 9.4), one thread, in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity workbench-volume-to-surface-mapping-clean-room --tier standard`
- **Original programs:** 1467 runs: 0 from the oracle cache, 1467 run (420 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 1011 chosen lines and the drawn ones; each in both modes: exit status, messages and every file, by value (`specs/wb-command.md` §10).

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, messages, the files written, everything in them but the numbers of arrays | the same content |
| regions, masks, lists of vertices or voxels without data | the same numbers |
| other numbers | the threshold of `specs/wb-volume-to-surface-mapping.md`, or a proven tie (at most 1 vertex in 1,000 of a real surface) |
| the default | the same, or a defect of the original named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 15 | 13 | 0 | 0 | 2 |
| random | 2 | 1 | 0 | 0 | 1 |
| real | 3 | 0 | 0 | 0 | 3 |

## Failures

### `ribbon`

the ribbon and its options

- **93 lines** (count = 1, threshold 0): 'whole.nii whole.mid.surf.gii out.func.gii -ribbon-constrained whole.in.surf.gii whole.out.surf.gii -thin-columns -output-weights-text weights.txt': reproduce: file out.func.gii: 246 of 402 vertices beyond the threshold; vertex 4, column 0: np.float32(10.72) / np.float32(10.25974), limit 0.0215; no tie at vertex 31, column 0: [43.5581398] / [44.53191757]

### `surfaces`

surfaces of every kind

- **24 lines** (count = 1, threshold 0): 'one.nii.gz fine.mid.surf.gii out.func.gii -ribbon-constrained whole.in.surf.gii whole.out.surf.gii -thin-columns -bad-vertices-out bad.func.gii -output-weights-text weights.txt': reproduce: file out.func.gii: 248 of 402 vertices beyond the threshold; vertex 4, column 0: np.float32(10.834456) / np.float32(10.374165), limit 0.0215; no tie at vertex 31, column 0: [43.31476974] / [44.28309631]

### `random-standard`

400 lines drawn with files made for them

- **400 lines** (count = 2, threshold 0): 'drawn.nii.gz drawn-mid.surf.gii out.func.gii -ribbon-constrained drawn-in.surf.gii drawn-out.surf.gii -thin-columns -gaussian 1.75 -dilate-missing 0.529 -nearest -bad-vertices-out bad.func.gii': reproduce: file out.func.gii: 5 of 146 vertices beyond the threshold; vertex 2, column 0: np.float32(58.122974) / np.float32(58.167686), limit 0.0063; no tie at vertex 2, column 0: [58.1229744] / [58.16768646]; 'drawn.nii.gz drawn-mid.surf.gii out.func.gii -ribbon-constrained drawn-in.surf.gii drawn-out.surf.gii -volume-roi drawn-roi.nii  -voxel-subdiv 2 -gaussian 1.07 -dilate-missing 4.08  -interpolate CUBIC': reproduce: file out.func.gii: 12 of 102 vertices beyond the threshold; vertex 17, column 0: np.float32(-0.41295883) / np.float32(-0.37505347), limit 0.000266; no tie at vertex 17, column 0: [-0.41295883] / [-0.37505347]

### `real-adult`

6 volumes of a functional series on its head (ds000005-sub-01-classic), both hemispheres

- **12 lines** (count = 2, threshold 0): 'bold.nii.gz R.midthickness.surf.gii out.func.gii -ribbon-constrained R.white.surf.gii R.pial.surf.gii -volume-roi weights.nii.gz -weighted -thin-columns -gaussian 0.8 -dilate-missing 2 -bad-vertices-out bad.func.gii -subvol-select 1': reproduce: file bad.func.gii: values; 'bold.nii.gz L.midthickness.surf.gii out.func.gii -ribbon-constrained L.white.surf.gii L.pial.surf.gii -interpolate TRILINEAR -volume-roi good.nii.gz -subvol-select 3': reproduce: file out.func.gii: 2 of 123004 vertices beyond the threshold; vertex 59994, column 0: np.float32(561.5822) / np.float32(560.38666), limit 0.088; no tie at vertex 59994, column 0: [561.58221436] / [560.38665771]

### `real-child`

6 volumes of a functional series on its head (ds000228-sub-pixar008-classic), both hemispheres

- **12 lines** (count = 3, threshold 0): 'bold.nii.gz L.midthickness.surf.gii out.func.gii -ribbon-constrained L.white.surf.gii L.pial.surf.gii -volume-roi good.nii.gz': reproduce: file out.func.gii: 6 of 119164 vertices beyond the threshold; vertex 2414, column 0: np.float32(0.0) / np.float32(1939.2222), limit 0.422; no tie at vertex 2414, column 0: [0.] / [1939.22216797]; 'bold.nii.gz R.midthickness.surf.gii out.func.gii -ribbon-constrained R.white.surf.gii R.pial.surf.gii -volume-roi weights.nii.gz -weighted -thin-columns -gaussian 0.8 -dilate-missing 2 -bad-vertices-out bad.func.gii -subvol-select 1': reproduce: file out.func.gii: 4 of 121260 vertices beyond the threshold; vertex 20254, column 0: np.float32(1261.1829) / np.float32(1242.5485), limit 0.344; no tie at vertex 52018, column 0: [1009.25524902] / [1011.44567871]; 'bold.nii.gz L.midthickness.surf.gii out.func.gii -ribbon-constrained L.white.surf.gii L.pial.surf.gii -interpolate TRILINEAR -volume-roi good.nii.gz -subvol-select 3': reproduce: file out.func.gii: 7 of 119164 vertices beyond the threshold; vertex 2414, column 0: np.float32(0.0) / np.float32(2018.0684), limit 0.395; no tie at vertex 2414, column 0: [0.] / [2018.06835938]

### `real-multiband`

6 volumes of a functional series on its head (ds005454-sub-16-classic), both hemispheres

- **12 lines** (count = 1, threshold 0): 'bold.nii.gz R.midthickness.surf.gii out.func.gii -ribbon-constrained R.white.surf.gii R.pial.surf.gii -volume-roi weights.nii.gz -weighted -thin-columns -gaussian 0.8 -dilate-missing 2 -bad-vertices-out bad.func.gii -subvol-select 1': reproduce: file out.func.gii: 9 of 79909 vertices beyond the threshold; vertex 28017, column 0: np.float32(431.08884) / np.float32(432.4918), limit 0.133; no tie at vertex 46087, column 0: [352.63015747] / [353.93792725]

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
| `methods` | pass | 2/2 | a value at each vertex |
| `types` | pass | 2/2 | volumes of every type, scale and byte order |
| `headers` | pass | 2/2 | headers of every kind |
| `extensions` | pass | 2/2 | Caret's extension |
| `select` | pass | 2/2 | one map of several |
| `ribbon` | fail | 1/2 | the ribbon and its options |
| `surfaces` | fail | 1/2 | surfaces of every kind |
| `gaussian` | pass | 2/2 | less weight away from the surface |
| `interpolate` | pass | 2/2 | values at points inside the ribbon |
| `dilate` | pass | 2/2 | values for vertices that miss |
| `weights` | pass | 2/2 | the weights of one vertex and of all |
| `myelin` | pass | 2/2 | the cylinder around each vertex |
| `outputs` | pass | 2/2 | names of outputs |
| `arguments` | pass | 2/2 | wrong arguments |
| `random-smoke` | pass | 2/2 | 20 lines drawn with files made for them |
| `random-standard` | fail | 1/2 | 400 lines drawn with files made for them |
| `real-adult` | fail | 1/2 | 6 volumes of a functional series on its head (ds000005-sub-01-classic), both hemispheres |
| `real-child` | fail | 1/2 | 6 volumes of a functional series on its head (ds000228-sub-pixar008-classic), both hemispheres |
| `real-multiband` | fail | 1/2 | 6 volumes of a functional series on its head (ds005454-sub-16-classic), both hemispheres |
