# `mri_ca_register`'s rare options, checked by models of the text

**Closed to the clean room of `mri_ca_register`** (written by the specification's author, who has read FreeSurfer's source; `docs/porting-guide.md` §1).

Three small programs from `specs/freesurfer-mri-ca-register.md` alone, beside the official program on small made atlases, heads and morphs (those of `validation/investigations/freesurfer-cleanroom-careg/`, whose helpers they use; `CAREG_TRIALS` names another copy of that folder):

- `relief.py`, §4.12 (`-uncompress`): the size of the relief's first searched step.
- `start.py`, §4.13 (`-align`): where the new linear start leaves the nodes, and **FS-2460**.
- `ventricles.py`, §4.14, A (`-bigventricles`): where the ventricles are, the passes of their growth, `v.mgz`.

    WORK=<a scratch folder> scripts/orchestration/boxed.sh 10 python -P validation/investigations/freesurfer-mri-ca-register-spec-check/ventricles.py

- `unfolding.py`, §4.7's unfolding after an earlier morph (`-X`), and **FS-2465**: `python -P unfolding.py <morph.m3z> [--without-faces]`.

**Results (relay 57, 2026-12-27)**

- `relief.py`: six morphs: the scan's centre is 0.0333 (0.01 voxel over the longest direction), its best 0.8533, the parabola's place within 0.01 to 0.35 % of FreeSurfer's (energies in numpy differ in the seventh digit, and the fit in single precision makes that of them).
- `start.py`: 2,937 nodes with a target up to 3.33 voxels away; FreeSurfer's nodes end within 0.0056 voxels of **one** linear step (a tenth of the way), 1.11 voxels from the targets' own affine: after the first step the targets are the nodes' own places. A copy of the program that prints its numbers says the same: the second step's transform is the identity to seven digits.
- `ventricles.py`: four images (floats and bytes, ventricles as large as the atlas's, 3 and 5 mm larger): every count of every pass and every voxel of `v.mgz`.
- `unfolding.py` (relay 59, 2026-12-28): two morphs with a ball of nodes pushed through its middle (19 and 71 folds): the folds left after each of the fourteen rounds are those a printing copy of FreeSurfer's program counts (2681, 237, ... 174, 0 and 2711, 245, ... 174, 0), and its line `after 13 iterations, nbhd size=2, neg = 0`; without the grid's faces in the mask two rounds are enough.
