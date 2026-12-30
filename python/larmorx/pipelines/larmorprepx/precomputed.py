# SPDX-License-Identifier: Apache-2.0
"""What an earlier run left of a participant's anatomy (``--derivatives``), taken in the place of the stages that would make it: larmorprepx's own output,
fMRIPrep's or sMRIPrep's, or another program's with the same names.

:func:`find` looks for the files, :func:`.anatomy.fit_anatomy` uses them. As in sMRIPrep each file is taken or not by itself: a T1w without its bias
field, a brain mask, the tissues, the way to a template (both directions), the way between FreeSurfer's head and the T1w. A given mask is final, so it is not
refined by FreeSurfer's brain. Two things are done otherwise: the surfaces are always read from the reconstruction (some seconds, the same
values), and of the way to fsLR refined by the folds larmorprepx's own is taken as well as MSM's.

Ported from sMRIPrep 0.19.2, fMRIPrep 25.2.6's (Apache-2.0, the NiPreps developers): ``utils/bids.py`` (``collect_derivatives``), ``data/io_spec.json``,
``workflows/anatomical.py`` (``init_anat_fit_wf``: what each file stands for).
"""

from __future__ import annotations

import re
from collections.abc import Iterator, Mapping, Sequence
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np

from larmorx.image import Image
from larmorx.io.nibabel_writer import save_nibabel
from larmorx.pipelines.larmorprepx._images import read
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.work import stage

__all__ = ["Found", "PrecomputedError", "Taken", "find", "take"]

#: What a file is, by the words of its name: the entities it must have (``None``: must not) and its ending.
_WHAT: dict[str, dict[str, str | None]] = {
    "t1w": {"suffix": "T1w", "desc": "preproc", "space": None},
    "mask": {"suffix": "mask", "desc": "brain", "space": None, "label": None},
    "segmentation": {"suffix": "dseg", "desc": None, "space": None},
    "gm": {"suffix": "probseg", "label": "GM", "space": None},
    "wm": {"suffix": "probseg", "label": "WM", "space": None},
    "csf": {"suffix": "probseg", "label": "CSF", "space": None},
}
#: The spheres on fsLR that were refined by the folds, by who made them.
_FOLDS = ("larmorxsulc", "msmsulc")


class PrecomputedError(ValueError):
    """Files of an earlier run that do not fit, or that leave a choice."""


@dataclass(frozen=True)
class Found:
    """The parts of a participant's anatomy that are there: ``files`` by the names :class:`.derivatives.Written` gives them (``"t1w"``, ``"mask"``,
    ``"segmentation"``, ``"gm"``, ``"wm"``, ``"csf"``, ``"to <space>"`` and ``"from <space>"``, ``"to fsnative"``, ``"from fsnative"``); ``folds``: the
    left and the right sphere on fsLR, refined by the folds."""

    files: Mapping[str, Path] = field(default_factory=dict)
    folds: tuple[Path, Path] | None = None

    def get(self, name: str) -> Path | None:
        return self.files.get(name)

    def both(self, space: str) -> tuple[Path, Path] | None:
        """The way to ``space`` and back."""
        to, back = self.files.get(f"to {space}"), self.files.get(f"from {space}")
        return None if to is None or back is None else (to, back)

    @property
    def probabilities(self) -> tuple[Path, Path, Path] | None:
        gm, wm, csf = (self.files.get(k) for k in ("gm", "wm", "csf"))
        return None if gm is None or wm is None or csf is None else (gm, wm, csf)


def _words(name: str) -> dict[str, str]:
    """The entities, the suffix and the extension of a file's name."""
    stem, dot, extension = name.partition(".")
    *parts, suffix = stem.split("_")
    out = {k: v for k, _, v in (p.partition("-") for p in parts) if v}
    return out | {"suffix": suffix, "extension": dot + extension}


def find(
    folders: Mapping[str, Path], participant: str, session: str | None, spaces: Sequence[str]
) -> Found:
    """The files of ``participant`` (of one ``session``, when it is processed alone) in ``folders``: a file of a later folder goes before an
    earlier one's. ``spaces``: the templates asked for (``MNIPediatricAsym+3``)."""
    files: dict[str, Path] = {}
    folds = None
    for name, folder in folders.items():
        whole = folder / f"sub-{participant}"
        places = [whole / f"ses-{session}" / "anat", whole / "anat"] if session else [whole / "anat"]  # fmt: skip
        anat = next((p for p in places if p.is_dir()), None)
        if anat is None:
            continue
        there = [(p, _words(p.name)) for p in sorted(anat.iterdir()) if p.is_file()]

        def one(what: str, wanted: Mapping[str, str | None], endings: Sequence[str]) -> Iterator[Path]:  # fmt: skip
            fits = [
                p
                for p, words in there  # noqa: B023 (used within this turn)
                if words["extension"] in endings
                and all(words.get(k) == v for k, v in wanted.items())
            ]
            if len(fits) > 1:
                names = ", ".join(p.name for p in fits)
                raise PrecomputedError(f"--derivatives {name}: {len(fits)} files are {what} ({names})")  # noqa: B023  # fmt: skip
            yield from fits

        found = {k: p for k, w in _WHAT.items() for p in one(k, w, (".nii.gz", ".nii"))}
        for space in spaces:
            for direction, a, b in (("to", "T1w", space), ("from", space, "T1w")):
                wanted = {"suffix": "xfm", "from": a, "to": b, "mode": "image"}
                found |= {f"{direction} {space}": p for p in one(f"{a} to {b}", wanted, (".h5", ".txt"))}  # fmt: skip
        for direction, a, b in (("to", "T1w", "fsnative"), ("from", "fsnative", "T1w")):
            wanted = {"suffix": "xfm", "from": a, "to": b, "mode": "image"}
            found |= {f"{direction} fsnative": p for p in one(f"{a} to {b}", wanted, (".txt",))}
        for kind in (*("gm", "wm", "csf"),):  # the three or none
            if kind in found and not {"gm", "wm", "csf"} <= set(found):
                del found[kind]
        for space in (*spaces, "fsnative"):  # both ways or none
            if (f"to {space}" in found) != (f"from {space}" in found):
                found.pop(f"to {space}", None)
                found.pop(f"from {space}", None)
        files |= found
        for desc in _FOLDS:
            sphere: dict[str, str | None] = {"suffix": "sphere", "space": "fsLR", "desc": desc}
            pair = [p for h in "LR" for p in one("the sphere", {**sphere, "hemi": h}, (".surf.gii",))]  # fmt: skip
            if len(pair) == 2:
                folds = (pair[0], pair[1])
                break
    return Found(files, folds)


# ------------------------------------------------------------------------------------------------


@dataclass(frozen=True)
class Taken:
    """A T1w and a brain mask that were given: ``brain``, the T1w inside ``mask``."""

    brain: Path
    mask: Path


@stage("taken", version=1)
def take(t1w: Path, mask: Path | None, *, out_dir: Path, settings: Settings) -> Taken:
    """``t1w`` inside the ``mask`` (niworkflows' ``ApplyMask``); without one ``t1w`` is a brain already, and what is brighter than 2 in it is
    inside (niworkflows' ``Binarize``; of an image in other units a fiftieth of its brightest tissue, PIPE-93)."""
    from larmorx.pipelines.larmorprepx._images import write_like
    from larmorx.pipelines.larmorprepx.brain import brightness_of_a_brain

    out, image = Path(out_dir), read(t1w)
    if mask is None:
        values = np.asarray(image.data, dtype=np.float32)
        inside = values > brightness_of_a_brain(values, Path(t1w).name, settings)
        return Taken(Path(t1w), write_like(inside.astype(np.uint8), image, out / "mask.nii.gz"))
    given = read(mask)
    same = np.asarray(given.data).shape == image.shape and np.allclose(given.affine, image.affine, atol=1e-3)  # fmt: skip
    if not same:
        raise PrecomputedError(f"{Path(mask).name} does not lie on the grid of {_plain(t1w)}: sizes {np.asarray(given.data).shape} and {image.shape}")  # fmt: skip
    data = np.array(image.data, dtype=np.float64)
    data[np.asanyarray(given.data) == 0] = 0
    save_nibabel(Image(data, image.affine, image.header), out / "brain.nii.gz")
    return Taken(out / "brain.nii.gz", Path(mask))


def _plain(image: Path) -> str:
    return "the T1w reference" if re.fullmatch(r"reference\.nii\.gz", Path(image).name) else Path(image).name  # fmt: skip
