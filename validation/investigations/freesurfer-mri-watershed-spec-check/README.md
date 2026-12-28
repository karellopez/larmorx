# `mri_watershed`'s white matter numbers, checked by a model of the text

**Closed to the clean room of `mri_watershed`** (written by the specification's author, who has read FreeSurfer's source; `docs/porting-guide.md` §1).

`white_matter.py` works out the CSF value, the white matter's intensity, variance, bounds, maximum and minimum and `Imax` from `specs/mri_watershed.md` §3.2, §3.3 and §3.3a alone, and compares them with the lines `mri_watershed -wat` prints.

    scripts/orchestration/boxed.sh 4 python -P validation/investigations/freesurfer-mri-watershed-spec-check/white_matter.py <volume>::<its standard output> ...

**Results (relay 56, 2026-12-27)**: 22 volumes of 22, every number: 18 made by the clean room (its question: which numbers the half bounds are read from), four heads made darker, which FreeSurfer scales and measures twice.

`regions.py` (relay 58, 2026-12-27) does the same for §3.0 (the weighting) and §5.4, steps 2, 4 and 5 (the fluid's and the grey matter's histograms and each region's numbers), from the numbers a printing copy of FreeSurfer's program wrote (the copy is FreeSurfer's code and stays outside the repository; its brainmask is the recorded one on all six heads):

    scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-mri-watershed-spec-check/regions.py weighting <head>.txt <T1.mgz> <brain map.f32.gz>
    ... regions.py histograms <head>.txt <T1.mgz>
    ... regions.py values <head>.txt ...

**Results**: the weighted volume of ds002422: 0 of 16,777,216 voxels differ with halves going up (16,368 with halves to the even number); the fluid's histograms the same in every count on three heads, the grey matter's to 9 counts of 140,904 (with a going-out value one lower or higher: 794 to 2,060 off); every region's numbers of step 5 on 38 of 38 regions (six heads, two calls without the atlas), FS-1663's among them.

`atlas.py` (relay 59, 2026-12-28): `-atlas`, that is §5.6.4 (the errors of a turn, the search, the template's fields), §5.6.6 (their scaling), §5.7.3 and §5.7.4 (the local values) and §5.8's two pulls, from the tables a printing copy wrote before and after each step:

    FSH=<FreeSurfer's folder> scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-mri-watershed-spec-check/atlas.py search <folder> ...
    ... atlas.py passes <neighbours.i32> <folder>=<T1.mgz> ...

**Results**: five calls (ds000005 with and without the atlas's registration and unconformed, ds004173, ds000228): every error looked at (80 of 80 a call), every turned position, the eight fields before and after the scaling, the averages of the local values, both pulls and the places after each pass looked at: the same in the last bit. The grey value taken from the template at some 3,000 vertices a round is within 0.0014: the input's trilinear sample, whose map this program inverts in its own way.
