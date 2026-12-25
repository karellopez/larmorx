# `specs/mri_segreg.md`, checked by a model

**Closed to the clean-room implementer of `mri_segreg`** (and of any other program of the surface family): written by the spec's writer, who read FreeSurfer's source (`docs/porting-guide.md` §1). The implementer uses the open tool `../freesurfer-mri-segreg-probe/`.

`segreg.cpp`: the text's §2 to §7 for `bbregister`'s calls in plain loops, one thread. FreeSurfer's library is called by name to read files, for the small matrices' product and inverse, for the rotation of three angles and for its Powell minimiser (their texts are elsewhere and have their own checks).
`check.py`: the model beside the official program (through the oracle cache) on ds000005-sub-01's recorded surfaces with fMRIPrep's BOLD reference, the open probe's own inputs (`oracles/inputs/fs-segreg-spec/`).

```sh
D=validation/investigations/freesurfer-mri-segreg-spec-check; W=<a scratch folder>
validation/investigations/freesurfer-volume-probe/build.sh <workspace> $W/segreg $PWD/$D/segreg.cpp
scripts/orchestration/boxed.sh 4 python -P $D/check.py --model $W/segreg [pass1 pass2 dof9 dof12 t1]
```

## Results (relay 52, 2026-12-25)

| call | lines with numbers | differ |
|---|---|---|
| `pass1` (`bbregister`'s first: a grid of 729 places on every hundredth vertex, 6 parameters) | 84 | 0 |
| `pass2` (its second, every vertex: some 220,000) | 114 | 0 |
| `dof9` (9 parameters, cortex 2 mm out, white matter 1 mm in, every fifth vertex) | 147 | 0 |
| `dof12` (12 parameters, seven tenths of the thickness, slope 0.3, every seventh vertex) | 120 | 0 |
| `t1` (white matter brighter than cortex) | 85 | 0 |

The lines: the relative costs (six decimals), the first and last costs, the grid's, each better place of the minimiser (ten decimals), the parameters, the final matrix. The first version already gave them all: the text needed only what the precision of each step is (now in its §3 to §5), no correction.
