# `mri_ca_register`'s rare options, checked by models of the text

**Closed to the clean room of `mri_ca_register`** (written by the specification's author, who has read FreeSurfer's source; `docs/porting-guide.md` §1).

Three small programs from `specs/freesurfer-mri-ca-register.md` alone, beside the official program on small made atlases, heads and morphs (those of `validation/investigations/freesurfer-cleanroom-careg/`, whose helpers they use; `CAREG_TRIALS` names another copy of that folder):

- `relief.py`, §4.12 (`-uncompress`): the size of the relief's first searched step.
- `start.py`, §4.13 (`-align`): where the new linear start leaves the nodes, and **FS-2460**.
- `ventricles.py`, §4.14, A (`-bigventricles`): where the ventricles are, the passes of their growth, `v.mgz`.

    WORK=<a scratch folder> scripts/orchestration/boxed.sh 10 python -P validation/investigations/freesurfer-mri-ca-register-spec-check/ventricles.py

- `unfolding.py`, §4.7's unfolding after an earlier morph (`-X`), and **FS-2465**: `python -P unfolding.py <morph.m3z> [--without-faces]`.
- `rounding.py`, §4.4 and §4.13: which differences are roundings and which are rules (`nudge`: FreeSurfer's program against itself with the affine's seventh digit changed; `places`, `linear`: the numbers a printing copy of the program gave, beside the text; `mean`: `-RENORM`'s ventricle).
- `start_spread.py`, §4.13 on a head: FreeSurfer's program against itself with the affine's seventh digit changed.

**Results (relay 57, 2026-12-27)**

- `relief.py`: six morphs: the scan's centre is 0.0333 (0.01 voxel over the longest direction), its best 0.8533, the parabola's place within 0.01 to 0.35 % of FreeSurfer's (energies in numpy differ in the seventh digit, and the fit in single precision makes that of them).
- `start.py`: 2,937 nodes with a target up to 3.33 voxels away; FreeSurfer's nodes end within 0.0056 voxels of **one** linear step (a tenth of the way), 1.11 voxels from the targets' own affine: after the first step the targets are the nodes' own places. A copy of the program that prints its numbers says the same: the second step's transform is the identity to seven digits.
- `ventricles.py`: four images (floats and bytes, ventricles as large as the atlas's, 3 and 5 mm larger): every count of every pass and every voxel of `v.mgz`.
- `unfolding.py` (relay 59, 2026-12-28): two morphs with a ball of nodes pushed through its middle (19 and 71 folds): the folds left after each of the fourteen rounds are those a printing copy of FreeSurfer's program counts (2681, 237, ... 174, 0 and 2711, 245, ... 174, 0), and its line `after 13 iterations, nbhd size=2, neg = 0`; without the grid's faces in the mask two rounds are enough.
- `rounding.py` (relay 60, 2026-12-29): `places`: 129 of 129 samples of the likelihood are taken at the node's place rounded to single precision (6 at the place itself), which is why a level near rest takes one step more than in double precision, in 16 runs of 16 (114 lines, whatever the affine's seventh digit). `linear`: all twelve numbers of the linear step's transform in four steps, by VNL's single-precision SVD.
  `nudge` on the random case 20270101-00032: FreeSurfer goes on to its 33rd line of the new linear start in the plain call only; with the seventh digit changed eleven ways it stops after `0004` (ten) or `0006` (one). `mean`: 249 lines of 249 when a prior point that does not list the ventricle counts with 0.1 over its training count.
- `start_spread.py` (relay 60): five runs of FreeSurfer's program on ds000228-sub-pixar008 (a slope and noise added): the plain one goes on to line `0010` of the new linear start, the four with a changed seventh digit stop after `0003`; the nodes of the plain run lie 0.36 to 0.37 voxel from the others' at the farthest (0.16 on average), the others 0.016 to 0.079 from each other (0.007 to 0.029).
