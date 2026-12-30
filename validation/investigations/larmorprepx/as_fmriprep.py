# SPDX-License-Identifier: Apache-2.0
"""What fMRIPrep with surfaces writes for a participant when only the number of its threads is another: the yardstick for ``whole_run.py``.

    python -P as_fmriprep.py PARTICIPANT THREADS RECONSTRUCTIONS DATASET OUTPUT WORK [--n-threads N]

fMRIPrep was recorded with surfaces once a participant (8 threads), and its anatomy alone again with 1, 2 and 8 threads (``THREADS``; ``surfaces``: the
recorded run itself, a control). What these recordings lack, the reconstruction and all that follows from it, is made here by larmorprepx as fMRIPrep
does it (``--upstream-defects reproduce``, FSL's programs as their exact replicas), which gives fMRIPrep's results bit for bit wherever no program of ANTs is at work
(docs/larmorprepx/comparison.md). ANTs' part of the anatomy is the recording's own: the T1w without its bias field, Atropos' labels, the way to the template. ``RECONSTRUCTIONS``:
a folder with FreeSurfer's of that recording's T1w and brain (``larmorprepx-recon-all/reconstruct.py``).

The way to fsLR is larmorprepx's own in every one, as MSM is not there: files on fsLR are to be compared among these outputs, not with the record.
"""

from __future__ import annotations

import argparse
import dataclasses
import sys
from pathlib import Path

from larmorx_validation.parity.fmriprep_nodes import root
from larmorx_validation.prep.record import YARDSTICK, Recorded
from larmorx_validation.prep.surface_steps import ATROPOS

from larmorx import _replica
from larmorx.pipelines.larmorprepx import anatomy, cli
from larmorx.pipelines.larmorprepx.brain import Brain
from larmorx.pipelines.larmorprepx.surfaces import (
    fit_cortex,
    refine_brain_mask,
    register_reconstruction,
)

# FSL's programs as their exact replicas, whatever the settings say. (Here, not in main: the functional runs' processes read this file too.)
_EXACT = {
    k: dataclasses.replace(v, original=False) if k[0] == "fsl" else v
    for k, v in _replica.registry().items()
}
_replica.registry = lambda: _EXACT


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("participant")
    p.add_argument("threads")
    for name in ("reconstructions", "dataset", "output", "work"):
        p.add_argument(name, type=Path)
    p.add_argument("--n-threads", default="3")
    args = p.parse_args()
    folder = root()
    assert folder is not None
    whole = Recorded(f"{args.participant}-surfaces", folder.parent / YARDSTICK)
    run = whole if args.threads == "surfaces" else Recorded(f"{args.participant}-anat-omp{args.threads}", folder.parent / YARDSTICK)  # fmt: skip

    def fit(images, spaces, templates, work, settings, *, reconstruction, fslr, distortion, cifti, **_):  # fmt: skip
        t1w, labels = run.derivative("*_desc-preproc_T1w.nii.gz"), run.output(ATROPOS, "out_segm")
        head = reconstruction["mri/T1.mgz"]
        reference = anatomy.Reference(run.reference, tuple(map(Path, images)), (), (), (1, 1, 1), (1, 1, 1), None)  # fmt: skip
        way = work.run(register_reconstruction, head, run.reference, settings=settings)
        refined = work.run(refine_brain_mask, t1w, labels, reconstruction["mri/aseg.mgz"], head, way.to_t1w, settings=settings)  # fmt: skip
        tissues = work.run(anatomy.segment_tissues, refined.brain, settings=settings)
        ways = []
        for space in spaces:
            of = (
                run if space.name == "MNI152NLin2009cAsym" else whole
            )  # (MNI152NLin6Asym: recorded with surfaces alone)
            ways.append(anatomy.Normalization(
                space.name, of.derivative(f"*_from-T1w_to-{space.name}_mode-image_xfm.h5"),
                of.derivative(f"*_from-{space.name}_to-T1w_mode-image_xfm.h5"), "",
            ))  # fmt: skip
        cortex = fit_cortex(reconstruction, way, t1w, fslr, work, settings, distortion=distortion, cifti=cifti)  # fmt: skip
        return anatomy.Anatomy(reference, Brain(t1w, refined.mask, refined.brain), tissues, tuple(ways), False, cortex)  # fmt: skip

    anatomy.fit_anatomy = fit
    words = [args.dataset, args.output, "participant", "--participant-label", args.participant.split("-sub-")[1], "-w", args.work]  # fmt: skip
    words += ["--output-spaces", "MNI152NLin2009cAsym:res-2", "T1w", "func", "--cifti-output", "91k", "--upstream-defects", "reproduce"]  # fmt: skip
    words += ["--fs-subjects-dir", args.reconstructions, "--fs-no-resume", "--n-threads", args.n_threads]  # fmt: skip
    return cli.main([str(w) for w in words])


if __name__ == "__main__":
    sys.exit(main())
