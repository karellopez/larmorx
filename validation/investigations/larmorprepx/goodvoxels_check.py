# SPDX-License-Identifier: Apache-2.0
"""``--project-goodvoxels``, which no recorded run used: fMRIPrep's own workflow in its image, and larmorprepx's stage, on the
same recorded series in the T1w's space and cortical ribbon.

    apptainer exec --cleanenv --contain -B FOLDER:/export -B .:/code fmriprep-25.2.6.sif python /code/goodvoxels_check.py original /export
    python -P goodvoxels_check.py compare FOLDER

``FOLDER`` holds copies of the two: ``bold.nii.gz`` and ``ribbon.nii.gz``.
"""

import sys
import warnings
from pathlib import Path


def original(folder: Path) -> None:
    import nibabel as nb
    import numpy as np
    from fmriprep.workflows.bold.resampling import init_goodvoxels_bold_mask_wf

    wf = init_goodvoxels_bold_mask_wf(mem_gb=1)
    wf.base_dir = str(folder / "work")
    wf.inputs.inputnode.bold_file = str(folder / "bold.nii.gz")
    wf.inputs.inputnode.anat_ribbon = str(folder / "ribbon.nii.gz")
    done = wf.run(plugin="Linear")
    (mask,) = [n.result.outputs.out_file for n in done.nodes if n.name == "goodvoxels_mask"]
    image = nb.load(mask)
    print(mask, image.shape, np.unique(np.asarray(image.dataobj)))
    nb.save(image, folder / "original.nii.gz")


def compare(folder: Path) -> None:
    import tempfile

    import numpy as np

    from larmorx.pipelines.larmorprepx._images import read
    from larmorx.pipelines.larmorprepx.grayordinates import good_voxels
    from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings

    warnings.simplefilter("ignore")
    theirs = np.asarray(read(folder / "original.nii.gz").data)
    exact = Settings("replica", "reproduce", 2, versions=FMRIPREP_25_2_6)
    for name, settings in (("as fMRIPrep does it", exact), ("defaults", Settings(n_threads=2))):
        with tempfile.TemporaryDirectory() as scratch:
            made = good_voxels(folder / "bold.nii.gz", folder / "ribbon.nii.gz", out_dir=Path(scratch), settings=settings)  # fmt: skip
            ours = np.asarray(read(made).data)
        print(
            f"{name}: {np.count_nonzero(ours != theirs)} of {ours.size} voxels differ; {ours.sum()} good ones, fMRIPrep's {int(theirs.sum())}"
        )


if __name__ == "__main__":
    {"original": original, "compare": compare}[sys.argv[1]](Path(sys.argv[2]))
