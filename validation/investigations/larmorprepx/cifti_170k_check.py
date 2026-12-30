# SPDX-License-Identifier: Apache-2.0
"""``--cifti-output 170k``, which no recorded run asked for: niworkflows' ``GenerateCifti`` in fMRIPrep's image and larmorprepx's stage on the same made-up
volumes, below the cortex, where the two differ from ``91k``: fMRIPrep lays the run on voxels of 1 mm, and niworkflows takes them to the file's of 1.6 mm
by nilearn's cubic splines (PIPE-115, reproduced with ``--upstream-defects reproduce``).

    python -P cifti_170k_check.py inputs FOLDER --templates TEMPLATEFLOW
    apptainer exec --cleanenv --contain -B FOLDER:/export -B .:/code fmriprep-25.2.6.sif python /code/cifti_170k_check.py original /export
    python -P cifti_170k_check.py compare FOLDER

It also says what the second interpolation costs: the made-up volumes are waves whose true values are known at every place.
"""

import sys
from pathlib import Path

import numpy as np

TEMPLATE = "tpl-MNI152NLin6Asym/tpl-MNI152NLin6Asym_res-06_atlas-HCP_dseg.nii.gz"
#: The waves' lengths (mm).
WAVES = (6.0, 8.0, 12.0, 20.0)


def wave(x: np.ndarray, y: np.ndarray, z: np.ndarray, length: float) -> np.ndarray:
    k = 2 * np.pi / length
    return 1000 + 100 * np.sin(k * x + 0.3) * np.sin(k * y + 1.1) * np.sin(k * z + 2.0)


def places(shape: tuple[int, ...], affine: np.ndarray) -> tuple[np.ndarray, ...]:
    axes = [np.arange(n) * affine[i, i] + affine[i, 3] for i, n in enumerate(shape)]
    return tuple(np.meshgrid(*axes, indexing="ij", sparse=True))


def inputs(folder: Path, templates: Path) -> None:
    import nibabel as nb

    folder.mkdir(parents=True, exist_ok=True)
    (folder / "dseg.nii.gz").write_bytes((templates / TEMPLATE).read_bytes())
    affine = np.eye(4)
    affine[:3, 3] = (-91, -126, -72)
    shape = (182, 218, 182)
    data = np.stack([wave(*places(shape, affine), w) for w in WAVES], axis=3).astype(np.float32)
    nb.save(nb.Nifti1Image(data, affine), folder / "bold.nii.gz")
    for h in "LR":
        values = [nb.gifti.GiftiDataArray(np.ones(59412, np.float32)) for _ in WAVES]
        nb.save(nb.gifti.GiftiImage(darrays=values), folder / f"{h}.func.gii")
        wall = nb.gifti.GiftiDataArray(np.ones(59412, np.int32))
        nb.save(nb.gifti.GiftiImage(darrays=[wall]), folder / f"{h}.label.gii")


def original(folder: Path) -> None:
    import os

    from niworkflows.interfaces.cifti import _create_cifti_image

    os.chdir(folder)
    pairs = [tuple(str(folder / f"{h}.{k}.gii") for h in "LR") for k in ("func", "label")]
    made = _create_cifti_image(str(folder / "bold.nii.gz"), str(folder / "dseg.nii.gz"), pairs[0], pairs[1], 2.0)  # fmt: skip
    print(made)


def compare(folder: Path) -> None:
    from larmorx.pipelines.larmorprepx import _cifti
    from larmorx.pipelines.larmorprepx._images import read
    from larmorx.pipelines.larmorprepx.grayordinates import BELOW, _left_first, _once_more
    from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings

    theirs = _cifti.read_matrix(folder / "bold.dtseries.nii")[0][:, 2 * 59412 :]
    grid = read(folder / "dseg.nii.gz")
    settings = Settings("clean-room", "reproduce", 1, versions=FMRIPREP_25_2_6)
    labels, affine = _left_first(grid)
    at = [np.nonzero(label == labels.T)[::-1] for label in BELOW.values()]
    volumes, _ = _left_first(_once_more(read(folder / "bold.nii.gz"), grid, settings))
    ours = np.concatenate([volumes[i] for i in at]).T
    same = np.count_nonzero(ours != theirs)
    print(f"{ours.shape[1]:,} voxels below the cortex, {len(WAVES)} volumes: {same} of {ours.size:,} values differ, at most {np.abs(ours - theirs).max():.3g}")  # fmt: skip
    for t, length in enumerate(WAVES):
        truth = wave(*places(labels.shape, affine), length)
        truth = np.concatenate([np.broadcast_to(truth, labels.shape)[i] for i in at])
        gap = theirs[t] - truth
        print(f"a wave of {length:g} mm: its amplitude after the second interpolation {np.polyfit(truth - 1000, theirs[t] - 1000, 1)[0]:.4f}, error {np.sqrt(np.mean(gap**2)):.2f} of 100")  # fmt: skip


if __name__ == "__main__":
    what, where = sys.argv[1], Path(sys.argv[2])
    if what == "inputs":
        inputs(where, Path(sys.argv[4]))
    else:
        {"original": original, "compare": compare}[what](where)
