# SPDX-License-Identifier: Apache-2.0
"""What moves two results of a whole run from fMRIPrep's: one input or one correction after the other, from fMRIPrep's way to larmorprepx's.

    python -P whole_run_causes.py mask PARTICIPANT ...
    python -P whole_run_causes.py tissues PARTICIPANT=OUTPUT ...            (both: LARMORX_NC_BIN, FSL's exact replicas)
    python -P whole_run_causes.py reference PARTICIPANT ...
    python -P whole_run_causes.py bias PARTICIPANT=OUTPUT ...
    python -P whole_run_causes.py brain PARTICIPANT[=REFERENCE] ...         (some six minutes a step; LARMORX_THREADS)
    python -P whole_run_causes.py normalization PARTICIPANT=OUTPUT ...      (some seven minutes a registration; LARMORX_THREADS)

PARTICIPANT: ``ds000228-sub-pixar008``, with a recorded run ``<PARTICIPANT>-surfaces``. ``mask``: a functional run's brain mask on fMRIPrep's recorded reference, a line a
run: 1 - Dice with the recorded mask after each step. ``tissues``: FAST's segmentation, 1 - Dice of the worst of the three tissues, with fMRIPrep's brain and with that of
OUTPUT, a whole run's folder. ``reference``: the T1w reference, denoised and
conformed, the bias field still in it: 1 - r with fMRIPrep's, made as ANTs' `DenoiseImage` does it and with its error corrected (ANTS-43), and the difference there (the mean, of the
voxels of the head, in the image's units) beside fMRIPrep's own two recordings'. ``bias``: the T1w without its bias field, 1 - r with fMRIPrep's: the last N4 made again from fMRIPrep's own image and weights, as ANTs does it
and with one entry of the register after the other corrected. ``brain``: the whole brain extraction from fMRIPrep's reference, as
ANTs' programs do it, then with the corrections of one program after the other (REFERENCE: from that T1w reference instead): 1 - r of the T1w without its bias field, 1 - Dice of the mask (before FreeSurfer's brain refines
it), as fMRIPrep's extraction left them. ``normalization``: how far each way between the T1w and MNI152NLin6Asym, which was recorded with surfaces alone and so only once, ends from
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
from larmorx_validation.prep.record import YARDSTICK, Recorded, yardstick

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


def references(participants: list[str]) -> None:
    folder, threads = root(), int(os.environ.get("LARMORX_THREADS", "3"))
    assert folder is not None

    def apart(a: np.ndarray, b: np.ndarray) -> str:
        head = a > np.percentile(a, 60)
        return f"{1 - np.corrcoef(a.ravel(), b.ravel())[0, 1]:.2g} ({(b - a)[head].mean():+.3g})"

    def values(p: Path) -> np.ndarray:
        return np.asarray(read(p).data, np.float64)

    print("| Participant | as ANTs does it | corrected | fMRIPrep's other recordings |\n|---|---:|---:|---:|")  # fmt: skip
    for participant in participants:
        run = Recorded(f"{participant}-surfaces", folder.parent / YARDSTICK)
        theirs, said = values(run.reference), []
        for how in (THEIRS, OURS):
            with tempfile.TemporaryDirectory(prefix="reference") as scratch:
                made = anatomy.anatomical_reference(tuple(run.t1w), out_dir=Path(scratch), settings=replace(how, n_threads=threads))  # fmt: skip
                said.append(apart(theirs, values(made.image)))
        others = [apart(theirs, values(r.reference)) for r in yardstick(participant).values()]
        print(f"| {participant} | {said[0]} | {said[1]} | {', '.join(others)} |", flush=True)


def bias(participants: list[str]) -> None:
    from larmorx_validation.prep.steps import ATROPOS_WF

    from larmorx import ants

    folder = root()
    assert folder is not None
    print("| Participant | ANTs' way | with the corrections | the whole run | voxels without a logarithm among those it uses |\n|---|---:|---:|---:|---|")  # fmt: skip
    for text in participants:
        participant, _, output = text.partition("=")
        run = Recorded(f"{participant}-surfaces", folder.parent / YARDSTICK)
        (node,) = run.nodes(f"{ATROPOS_WF}/inu_n4_final") or [run.node(f"{ATROPOS_WF}/inu_n4_final")]  # fmt: skip
        image, weight = (run.input(node, k) for k in ("input_image", "weight_image"))
        assert image is not None and weight is not None
        record = run.derivative("*_desc-preproc_T1w.nii.gz")
        theirs = np.asarray(read(record).data, np.float64).ravel()
        said, note = [], ""
        for mode in ("reproduce", "fix"):
            with warnings.catch_warnings(record=True) as caught:
                warnings.simplefilter("always")
                made = ants.n4_bias_field_correction(
                    image, weight=weight, shrink_factor=4, convergence=((50,) * 5, 1e-7), bspline_fitting=200,
                    rescale_intensities=True, upstream_defects=mode, n_threads=1,
                ).corrected  # fmt: skip
            texts = [str(w.message) for w in caught if "ANTS-40" in str(w.message)]
            note = texts[0].split("corrected: ")[-1].split(" have no logarithm")[0] if texts else "none"  # fmt: skip
            said.append(1 - np.corrcoef(theirs, np.asarray(made.data, np.float64).ravel())[0, 1])
        ours = Path(output) / record.relative_to(run.run.root / "out")
        said.append(1 - np.corrcoef(theirs, np.asarray(read(ours).data, np.float64).ravel())[0, 1])
        print(f"| {participant} | " + " | ".join(f"{v:.2g}" for v in said) + f" | {note} |", flush=True)  # fmt: skip


def brains(participants: list[str]) -> None:
    from larmorx_validation.prep.steps import _brain_recorded

    from larmorx.pipelines.larmorprepx import brain

    folder, threads = root(), int(os.environ.get("LARMORX_THREADS", "3"))
    assert folder is not None
    template = templates_of(None).brain()
    programs = {
        "N4": ["n4_bias_field_correction"],
        "Atropos": ["atropos"],
        "the registration": ["ai", "image_math", "truncate_image_intensity"],
    }

    def corrected(function):
        return lambda *a, **k: function(*a, **{**k, "upstream_defects": "fix"})

    print("| Participant | Corrected | T1w | mask |\n|---|---|---:|---:|")
    for text in participants:
        participant, _, other = text.partition("=")
        run = Recorded(f"{participant}-surfaces", folder.parent / YARDSTICK)
        record, reference = _brain_recorded(run), Path(other) if other else run.reference
        theirs = np.asarray(read(record["t1w"]).data, np.float64).ravel()
        for name, functions in {"nothing": [], **programs}.items():
            for f in functions:
                setattr(brain.ants, f, corrected(getattr(brain.ants, f)))
            if name == "the registration":
                brain._nipype.run = corrected(brain._nipype.run)
            with tempfile.TemporaryDirectory(prefix="brain") as scratch:
                made = brain.extract_brain(reference, template, out_dir=Path(scratch), settings=replace(THEIRS, n_threads=threads))  # fmt: skip
                r = np.corrcoef(theirs, np.asarray(read(made.t1w).data, np.float64).ravel())[0, 1]
                word = name if name == "nothing" or name == "N4" else f"and {name}"
                print(f"| {participant} | {word} | {1 - r:.2g} | {away(record['mask'], made.mask):.5f} |", flush=True)  # fmt: skip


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
                way = anatomy.normalize(t1w, mask, head, None, out_dir=out, settings=replace(how, n_threads=threads))  # fmt: skip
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
    {
        "mask": masks,
        "tissues": tissues,
        "reference": references,
        "bias": bias,
        "brain": brains,
        "normalization": normalization,
    }[sys.argv[1]](sys.argv[2:])
    return 0


if __name__ == "__main__":
    sys.exit(main())
