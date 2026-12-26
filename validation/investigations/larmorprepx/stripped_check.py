# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's stage for a T1w that comes without its skull (``mask_stripped_brain``) against niworkflows'
own workflow (``init_n4_only_wf``), which no recorded run used. ANTs on one thread, whose results larmorx
reproduces.

    python -P stripped_check.py make RUN FOLDER          # the run's T1w reference inside its mask: FOLDER/brain.nii.gz
    apptainer exec --cleanenv --contain -B FOLDER:/x -B .:/code fmriprep-25.2.6.sif python /code/stripped_check.py original /x
    python -P stripped_check.py compare FOLDER
"""

import sys
from pathlib import Path


def make(run: str, folder: Path) -> None:
    import numpy as np
    from larmorx_validation.prep.record import Recorded

    from larmorx.pipelines.larmorprepx._images import read, write_like

    recorded = Recorded(run)
    head = read(recorded.reference)
    mask = np.asarray(read(recorded.derivative("*_desc-brain_mask.nii.gz")).data) > 0
    folder.mkdir(parents=True, exist_ok=True)
    data = np.asanyarray(head.data) * mask
    write_like(data, head, folder / "brain.nii.gz", dtype=head.header.data_dtype)


def original(folder: Path) -> None:
    from niworkflows.anat.ants import init_n4_only_wf

    wf = init_n4_only_wf(atropos_use_random_seed=False, omp_nthreads=1, name="stripped")
    wf.base_dir = str(folder / "work")
    wf.inputs.inputnode.in_files = [str(folder / "brain.nii.gz")]
    wf.config["execution"]["remove_unnecessary_outputs"] = "false"
    wf.run()


def compare(folder: Path) -> None:
    import warnings

    from larmorx_validation.prep.measure import compare as measure

    from larmorx.pipelines.larmorprepx.brain import is_skull_stripped, mask_stripped_brain
    from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings

    assert is_skull_stripped(folder / "brain.nii.gz")
    settings = Settings("replica", "reproduce", n_threads=1, versions=FMRIPREP_25_2_6)
    out = folder / "ours"
    out.mkdir(exist_ok=True)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        made = mask_stripped_brain(folder / "brain.nii.gz", out_dir=out, settings=settings)
    work = folder / "work" / "stripped"

    def one(pattern: str) -> Path:
        (found,) = work.glob(pattern)
        return found

    theirs = {
        "mask": one("binarize/brain_mask.nii.gz"),
        "t1w": one("atropos_wf/copy_xform/brain_corrected_xform.nii.gz"),
        "bias": one("atropos_wf/copy_xform/brain_bias_xform.nii.gz"),
        "labels": one("atropos_wf/copy_xform/09_relabel_wm_maths_maths_xform.nii.gz"),
        "brain": one("atropos_wf/apply_mask/mapflow/*/*_masked.nii.gz"),
    }
    for name, file in theirs.items():
        d = measure(name, file, getattr(made, name))
        print(f"{name}: {d.verdict}: {d.text}")


if __name__ == "__main__":
    what, *rest = sys.argv[1:]
    if what == "make":
        make(rest[0], Path(rest[1]))
    else:
        {"original": original, "compare": compare}[what](Path(rest[0]))
