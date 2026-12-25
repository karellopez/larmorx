# SPDX-License-Identifier: Apache-2.0
"""The completeness table's column "on a whole head": a small volume shows that a path is there; a whole head shows that
its sums, its thousands of labels and its surfaces come out the same.

A row's call is made again with a recorded head's files in the place of its small ones (:class:`Head`): a file of the
same name where the head has it (``surf/lh.white``, ``mri/aseg.mgz``), else one of the same kind (an intensity volume,
a segmentation, a mask, a surface, an overlay, a label, an annotation, a transform), with the small one's type and
number of frames. Both programs run on it; a call FreeSurfer refuses proves nothing.
"""

from __future__ import annotations

import re
import threading
from pathlib import Path

import nibabel as nb
import numpy as np

#: The head whose files are taken (read only: every file is copied into the call's own folder).
HEAD = "oracles/freesurfer-8.2.0/runs/ds000005-sub-01-classic/subjects/sub-01"
#: An input at least this large is a whole head's (a conformed volume compressed, a surface, an overlay).
WHOLE = 400_000
#: Inputs that are never a head's: atlases, tables, texts.
NEVER = (".gca", ".gcs", ".tif", ".txt", ".ctab", ".lut", ".log", ".gz")
VOLUME = re.compile(r"\.(mgz|mgh|nii|nii\.gz)$")
SEGMENTATION = re.compile(r"seg|parc|label|filled|ribbon|wmparc|atlas", re.I)


def surface_name(name: str) -> str:
    """The head's surface that stands for a small one, by what its name says."""
    for word, real in (
        ("sphere.reg", "sphere.reg"), ("qsphere", "qsphere.nofix"), ("sphere", "sphere"), ("inflated", "inflated"),
        ("smoothwm", "smoothwm"), ("pial", "pial"), ("orig", "orig"),
    ):  # fmt: skip
        if word in name:
            return real
    return "white"


class Head:
    """A recorded head's files, and what is made of them, for the inputs of small calls."""

    def __init__(self, ws: Path, made: Path) -> None:
        self.root, self.made = ws / HEAD, made
        self.made.mkdir(parents=True, exist_ok=True)
        self.lock = threading.Lock()
        self.nvertices: dict[str, int] = {}

    def of(self, small: Path) -> Path | None:
        """The head's file for ``small`` (``None``: it stays: a table, an atlas, a text)."""
        name = small.name
        for folder in ("surf", "label", "mri", "mri/transforms"):
            if (q := self.root / folder / name).is_file():
                return q
        hemi = "rh" if re.match(r"r(h|ight)?[._]", name) else "lh"
        data = small.read_bytes()[:4]
        if name.endswith(".annot"):
            return self.root / f"label/{hemi}.aparc.annot"
        if name.endswith(".label"):
            return self.root / f"label/{hemi}.cortex.label"
        if data[:3] == b"\xff\xff\xfe":
            return self.root / "surf" / f"{hemi}.{surface_name(name)}"
        if data[:3] == b"\xff\xff\xff":
            return self.root / "surf" / f"{hemi}.thickness"
        if name.endswith((".lta", ".xfm")):
            return self.root / "mri/transforms" / f"talairach{small.suffix}"
        if m := VOLUME.search(name):
            return self.volume(small, m[0], hemi)
        return None

    def volume(self, small: Path, suffix: str, hemi: str) -> Path | None:
        try:
            img = nb.load(small)
            x = np.asanyarray(img.dataobj)
        except Exception:  # a damaged or odd volume stays as it is
            return None
        frames = x.shape[3] if x.ndim > 3 else 1
        kind = x.dtype.newbyteorder("=")
        if x.ndim >= 3 and x.shape[1] == x.shape[2] == 1:
            what = f"{hemi}-overlay"
        elif x.size and np.array_equal(x, np.rint(x)) and len(np.unique(x)) <= 2:
            what = "mask"
        elif SEGMENTATION.search(small.name) and np.array_equal(x, np.rint(x)):
            what = "aseg"
        else:
            what = "intensity"
        if frames > 4:
            return None
        to = self.made / f"{what}-{kind.name}-{frames}{suffix}"
        with self.lock:
            if not to.is_file():
                self.make(what, hemi, kind, frames, to)
        return to

    def make(self, what: str, hemi: str, kind: np.dtype, frames: int, to: Path) -> None:
        if what.endswith("overlay"):
            y = nb.freesurfer.read_morph_data(self.root / "surf" / f"{hemi}.thickness")
            y = y.reshape(-1, 1, 1).astype(np.float64)
            affine = np.eye(4)
        else:
            source = {"aseg": "aseg.mgz", "mask": "brainmask.mgz", "intensity": "nu.mgz"}[what]
            img = nb.load(self.root / "mri" / source)
            y, affine = np.asanyarray(img.dataobj).astype(np.float64), img.affine
            if what == "mask":
                y = (y > 0).astype(np.float64)
        if kind.kind == "f" and what in ("intensity", f"{hemi}-overlay"):
            y = y * 1.0173  # (no whole numbers)
        if frames > 1:
            y = np.stack([y * (1 + 0.05 * k) for k in range(frames)], axis=-1)
        if kind.kind in "iu":
            info = np.iinfo(kind)
            y = np.clip(np.rint(y), info.min, info.max)
        z = y.astype(kind)
        part = to.with_name("part-" + to.name)
        if to.name.endswith((".mgz", ".mgh")):
            if kind.name not in ("uint8", "int16", "int32", "float32"):
                z = y.astype(np.float32)
            nb.save(nb.MGHImage(z, affine), part)
        else:
            nb.save(nb.Nifti1Image(z, affine), part)
        part.rename(to)


__all__ = ["HEAD", "NEVER", "WHOLE", "Head"]
