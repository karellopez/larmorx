# `mri_watershed`'s white matter numbers, checked by a model of the text

**Closed to the clean room of `mri_watershed`** (written by the specification's author, who has read FreeSurfer's source; `docs/porting-guide.md` §1).

`white_matter.py` works out the CSF value, the white matter's intensity, variance, bounds, maximum and minimum and `Imax` from `specs/mri_watershed.md` §3.2, §3.3 and §3.3a alone, and compares them with the lines `mri_watershed -wat` prints.

    scripts/orchestration/boxed.sh 4 python -P validation/investigations/freesurfer-mri-watershed-spec-check/white_matter.py <volume>::<its standard output> ...

**Results (relay 56, 2026-12-27)**: 22 volumes of 22, every number: 18 made by the clean room (its question: which numbers the half bounds are read from), four heads made darker, which FreeSurfer scales and measures twice.
