# SPDX-License-Identifier: Apache-2.0
"""How often fMRIPrep's first step of the functional mask goes astray, and what it costs (PIPE-101).

In every recorded functional run, the template's brain as ``antsRegistration`` laid it on the reference
(N4's weight) against (1) a crude mask of the image itself, larmorprepx's judge, (2) fMRIPrep's final mask;
then that final mask against the T1w's brain laid on the reference by fMRIPrep's own registration. Where the
brain lies elsewhere the mask is made again: from fMRIPrep's weight, and from the crude mask.

    LARMORX_NC_BIN=... python -P expected_brain.py
"""

import tempfile
import warnings
from pathlib import Path

import numpy as np
from larmorx_validation.prep.bold_steps import COREG, MASK
from larmorx_validation.prep.record import Recorded, all_runs

from larmorx import afni, ants
from larmorx.image import Image
from larmorx.pipelines.larmorprepx import bold
from larmorx.pipelines.larmorprepx._images import read
from larmorx.pipelines.larmorprepx.settings import Settings

warnings.simplefilter("ignore")
#: Second recordings of a participant.
TWINS = ("-syn", "-epi", "-direct", "-pepolar")


def dice(a: np.ndarray, b: np.ndarray) -> float:
    return 2 * np.count_nonzero(a & b) / (np.count_nonzero(a) + np.count_nonzero(b))


def again(reference: Path, weight: Image) -> np.ndarray:
    """larmorprepx's mask with N4 looking where ``weight`` says."""
    settings = Settings(n_threads=1)
    with tempfile.TemporaryDirectory() as folder:
        image = bold._without_bias(reference, weight, Path(folder) / "image.nii.gz", settings)
        mask, _ = bold._brain_mask(image, Path(folder) / "mask.nii.gz", settings)
        return np.asarray(read(mask).data) > 0


def main() -> None:
    print(
        "| Run | Laid brain, crude mask | Laid brain, final mask | Final mask, T1w's brain | From fMRIPrep's weight | From the crude mask |"
    )
    print("|---|---:|---:|---:|---:|---:|")
    for name in all_runs():
        if name.endswith(TWINS):
            continue
        run = Recorded(name)
        for b in run.bold_runs:
            reference = run.input(run.node(f"{MASK.format(b)}/n4_correct"), "input_image")
            assert reference is not None
            head = read(reference)
            laid = read(run.output(f"{MASK.format(b)}/fix_header"))
            crude = np.asarray(afni.automask(reference).mask.data) > 0
            final = np.asarray(read(run.output(f"{MASK.format(b)}/combine_masks")).data) > 0
            way = str(run.output(f"{COREG.format(b)}/xfm2itk", "out_xfm"))
            brain = run.derivative("*_desc-brain_mask.nii.gz")
            t1w = (
                np.asarray(ants.apply_transforms(brain, reference, [way], invert=[True]).data) > 0.5
            )
            expected = np.asarray(laid.data) > 0.5
            cells = [dice(expected, crude), dice(expected, final), dice(final, t1w)]
            if cells[0] < bold.MEETS:
                rough = Image(crude.astype(np.float32), head.affine, head.header)
                cells += [dice(again(reference, w), t1w) for w in (laid, rough)]
            text = " | ".join([f"{c:.3f}" for c in cells] + [""] * (5 - len(cells)))
            print(f"| {run.short} {b} | {text} |", flush=True)


if __name__ == "__main__":
    main()
