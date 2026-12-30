# SPDX-License-Identifier: Apache-2.0
"""What moves two results of a whole run from fMRIPrep's: one input or one correction after the other, from fMRIPrep's way to larmorprepx's.

    python -P whole_run_causes.py mask PARTICIPANT ...
    python -P whole_run_causes.py tissues PARTICIPANT=OUTPUT ...            (both: LARMORX_NC_BIN, FSL's exact replicas)
    python -P whole_run_causes.py normalization PARTICIPANT=OUTPUT ...      (some seven minutes a registration; LARMORX_THREADS)

PARTICIPANT: ``ds000228-sub-pixar008``, with a recorded run ``<PARTICIPANT>-surfaces``. ``mask``: a functional run's brain mask on fMRIPrep's recorded reference, a line a
run: 1 - Dice with the recorded mask after each step. ``tissues``: FAST's segmentation, 1 - Dice of the worst of the three tissues, with fMRIPrep's brain and with that of
OUTPUT, a whole run's folder. ``normalization``: how far each way between the T1w and MNI152NLin6Asym, which was recorded with surfaces alone and so only once, ends from
fMRIPrep's (mm, the mean over the brain): made again from fMRIPrep's T1w and mask as fMRIPrep does it (what is left is ANTs' threads), with the corrections, and OUTPUT's.
"""

from __future__ import annotations

import os
import sys
import tempfile
import warnings
from dataclasses import replace
from pathlib import Path

import numpy as np
from larmorx_validation.parity.fmriprep_nodes import root
from larmorx_validation.prep.measure import Transform, compare
from larmorx_validation.prep.record import YARDSTICK, Recorded

from larmorx.pipelines.larmorprepx import anatomy, bold
from larmorx.pipelines.larmorprepx._images import read, write_like
from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings
from larmorx.pipelines.larmorprepx.templates import Space, templates_of

THEIRS = Settings("replica", "reproduce", 1, versions=FMRIPREP_25_2_6)
OURS = Settings("replica", "fix", 1)
STEPS = (
    "as fMRIPrep", "N4 on an image shrunk by 2 (PIPE-97)", "N4's own corrections", "the template's brain (registration, PIPE-101)",
    "BET's and AFNI's corrections", "BET's clean room",
)  # fmt: skip


def away(a: Path, b: Path) -> float:
    x, y = (np.asarray(read(p).data) > 0 for p in (a, b))
    return 1 - 2 * float((x & y).sum()) / float(x.sum() + y.sum())


def masks(participants: list[str]) -> None:
    folder = root()
    assert folder is not None
    template = templates_of(None).bold()
    print("| Run | " + " | ".join(STEPS) + " |\n|---|" + "---:|" * len(STEPS))
    for participant in participants:
        out = Recorded(f"{participant}-surfaces", folder.parent / YARDSTICK).run.root / "out"
        for reference in sorted(out.rglob("*_desc-hmc_boldref.nii.gz")):
            record = reference.with_name(reference.name.replace("hmc_boldref", "brain_mask"))
            said = []
            with tempfile.TemporaryDirectory(prefix="mask") as scratch:
                here = Path(scratch)

                def step(ours: int, expected, name=reference, there=here) -> tuple[Path, Path]:  # fmt: skip
                    """The mask with the first ``ours`` corrections, where the template's brain is ``expected``."""
                    image = bold._without_bias(name, expected, there / f"i{ours}.nii.gz", OURS if ours > 1 else THEIRS, shrink=2 if ours else 4)  # fmt: skip
                    how = THEIRS if ours < 4 else OURS if ours < 5 else replace(OURS, implementation="clean-room")  # fmt: skip
                    return image, bold._brain_mask(image, there / f"m{ours}.nii.gz", how)[0]

                theirs, ours = (bold._checked_brain(reference, bold._expected_brain(reference, template, here / s.upstream_defects, s), s) for s in (THEIRS, OURS))  # fmt: skip
                for k in range(6):
                    said.append(away(record, step(k, theirs if k < 3 else ours)[1]))
            name = reference.name.removesuffix("_desc-hmc_boldref.nii.gz")
            print(f"| {participant.split('-')[0]} {name} | " + " | ".join(f"{v:.4f}" for v in said) + " |", flush=True)  # fmt: skip


def tissues(participants: list[str]) -> None:
    folder = root()
    assert folder is not None
    steps = ("fMRIPrep's brain, FAST's replica", "FAST's clean room", "larmorprepx's T1w in fMRIPrep's mask", "in its own mask", "as written")  # fmt: skip
    print("| Participant | " + " | ".join(steps) + " |\n|---|" + "---:|" * len(steps))
    for text in participants:
        participant, _, output = text.partition("=")
        run = Recorded(f"{participant}-surfaces", folder.parent / YARDSTICK)
        names = ("*_desc-preproc_T1w.nii.gz", "*_desc-brain_mask.nii.gz", "*_dseg.nii.gz")
        theirs = [run.derivative(n) for n in names]
        anat = Path(output) / theirs[0].parent.relative_to(run.run.root / "out")
        ours = [anat / p.name for p in theirs]
        record = np.asarray(read(theirs[2]).data)
        clean = replace(OURS, implementation="clean-room")
        said = []
        with tempfile.TemporaryDirectory(prefix="tissues") as scratch:
            here = Path(scratch)
            for k, (t1w, mask, how) in enumerate((
                (theirs[0], theirs[1], THEIRS), (theirs[0], theirs[1], clean), (ours[0], theirs[1], clean), (ours[0], ours[1], clean),
            )):  # fmt: skip
                image = read(t1w)
                inside = np.asarray(image.data, np.float32) * (np.asarray(read(mask).data) > 0)
                brain = write_like(inside, image, here / f"brain{k}.nii.gz", dtype=np.float32)
                (here / str(k)).mkdir()
                made = anatomy.segment_tissues(brain, out_dir=here / str(k), settings=how)
                said.append(worst(record, np.asarray(read(made.segmentation).data)))
        said.append(worst(record, np.asarray(read(ours[2]).data)))
        print(f"| {participant} | " + " | ".join(f"{v:.4f}" for v in said) + " |", flush=True)


def normalization(participants: list[str]) -> None:
    folder, threads = root(), int(os.environ.get("LARMORX_THREADS", "3"))
    assert folder is not None
    head = templates_of(None).head(Space("MNI152NLin6Asym"), 1)
    print("| Participant | Way | as fMRIPrep, its T1w and mask | with the corrections | the whole run |\n|---|---|---:|---:|---:|")  # fmt: skip
    for text in participants:
        participant, _, output = text.partition("=")
        run = Recorded(f"{participant}-surfaces", folder.parent / YARDSTICK)
        t1w, mask = (run.derivative(f"*_desc-{k}.nii.gz") for k in ("preproc_T1w", "brain_mask"))
        names = {"to": "*_from-T1w_to-MNI152NLin6Asym_mode-image_xfm.h5", "from": "*_from-MNI152NLin6Asym_to-T1w_mode-image_xfm.h5"}  # fmt: skip
        record = {k: run.derivative(n) for k, n in names.items()}
        said: dict[str, list[float]] = {"to": [], "from": []}
        with tempfile.TemporaryDirectory(prefix="ways") as scratch:
            made = []
            for k, how in enumerate((THEIRS, OURS)):
                (out := Path(scratch) / str(k)).mkdir()
                way = anatomy.normalize(t1w, mask, head, run.lesion, out_dir=out, settings=replace(how, n_threads=threads))  # fmt: skip
                made.append({"to": way.to_template, "from": way.from_template})
            anat = Path(output) / t1w.parent.relative_to(run.run.root / "out")
            made.append({k: anat / p.name for k, p in record.items()})
            for ways in made:
                for k, p in ways.items():
                    d = compare("way", Transform((record[k],), mask), Transform((p,), mask))
                    said[k].append(d.numbers["mean_mm"])
        for k, values in said.items():
            print(f"| {participant} | {k} the template | " + " | ".join(f"{v:.3f}" for v in values) + " |", flush=True)  # fmt: skip


def worst(a: np.ndarray, b: np.ndarray) -> float:
    each = [2 * float(((a == k) & (b == k)).sum()) / float((a == k).sum() + (b == k).sum()) for k in (1, 2, 3)]  # fmt: skip
    return 1 - min(each)


def main() -> int:
    warnings.simplefilter("ignore")
    {"mask": masks, "tissues": tissues, "normalization": normalization}[sys.argv[1]](sys.argv[2:])
    return 0


if __name__ == "__main__":
    sys.exit(main())
