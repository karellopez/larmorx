# `specs/freesurfer-small-scripts.md`, checked by a model

**Closed to FreeSurfer clean-room implementers**: written by the spec's writer, who read FreeSurfer's source (`docs/porting-guide.md` §1). The implementer uses the open tool `../freesurfer-small-scripts-probe/`.

`model.py`: each function answers a script's calls from the text's section alone (status, both streams, every file); beside them FreeSurfer's answers from the open probe's tables, and drawn calls on the official scripts.

```sh
C=validation/investigations/freesurfer-small-scripts-spec-check
scripts/orchestration/boxed.sh 3 python -P $C/model.py --show
scripts/orchestration/boxed.sh 3 python -P $C/model.py --random 300 --seed 5
```

Results (relay 54, 2026-12-25): 446 calls of 14 programs, 0 differ; left to the programs themselves: usages, helps, the calls on real volumes, one that depends on memory, and six whose text says "kept" or names a defect only. Drawn: `fsr-checkxopts`, `csvprint`, `rca-config`, 300 each, 0 differ.
