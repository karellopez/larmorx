# `mri_surfcluster`'s table, checked by a model of its text

**Closed to the clean room of `mri_surfcluster`** (written by the specification's author, who has read FreeSurfer's source; `docs/porting-guide.md` §1). The clean room uses the open probe `../freesurfer-mri-surfcluster-probe/`.

`model.py` works the summary's table out once more from `specs/mri_surfcluster.md` and `specs/freesurfer-surfio.md` §132 alone (clusters, areas, places, thresholds, false discovery rate, simulations' probabilities, random
fields, the sorting and the pruning) and compares every number with the official program's on the probe's calls and on drawn ones.

    scripts/orchestration/boxed.sh 4 python -P validation/investigations/freesurfer-mri-surfcluster-spec-check/model.py <scratch folder> 160 7

**Results (relay 56, 2026-12-27)**: 227 calls the same to the digits printed. Named and not the same: calls it does not know (another surface by its path, values that are no volume, halves in place of thirds of the faces' areas), and three drawn calls with FS-2393's probabilities of -1e10 to -1e37, equal to seven digits.
