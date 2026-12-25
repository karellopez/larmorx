# SPDX-License-Identifier: Apache-2.0
"""How far two results of a step are from each other, as one line and as numbers.

Images voxel by voxel (labels by their Dice), transforms by where they send points of the brain,
plain values by equality. The limits are PLAN.md §11.3's.
"""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import numpy as np

from larmorx_validation.stages.compare import compare_files, load

__all__ = ["Difference", "Transform", "compare"]

#: PLAN.md §11.3 for what the anatomy writes.
NCC = 0.995
DICE = {"mask": 0.98, "1": 0.95, "2": 0.95, "3": 0.90}
#: The displacement of brain points (mm): mean and 95th percentile.
POINTS = (0.2, 0.5)


@dataclass(frozen=True)
class Transform:
    """Transforms to compare by what they do to points: ``files`` in ``antsApplyTransforms``'
    order, with their inversion flags, and the mask whose voxels are the points."""

    files: tuple[Path, ...]
    mask: Path
    invert: tuple[bool, ...] | None = None


@dataclass(frozen=True)
class Difference:
    """``exact``: no difference at all; ``within``: inside PLAN.md §11.3's limit; ``text``: the
    measure in words; ``numbers``: the same as data."""

    exact: bool
    within: bool
    text: str
    numbers: dict[str, Any] = field(default_factory=dict)

    @property
    def verdict(self) -> str:
        return "exact" if self.exact else "within" if self.within else "BEYOND"


def _points(mask: Path, step: float = 5.0) -> np.ndarray:
    """Points of a mask about every ``step`` mm (scanner coordinates, RAS)."""
    data, affine, _ = load(mask)
    sizes = np.sqrt((affine[:3, :3] ** 2).sum(axis=0))
    every = np.maximum(np.rint(step / sizes).astype(int), 1)
    ijk = np.stack(np.nonzero(data[:: every[0], :: every[1], :: every[2]]), axis=1) * every
    return ijk @ affine[:3, :3].T + affine[:3, 3]


def _transforms(a: Transform, b: Transform) -> Difference:
    from larmorx import ants

    points = _points(a.mask)
    moved = [
        ants.apply_transforms_to_points(points, list(t.files), invert=t.invert, coordinates="ras")
        for t in (a, b)
    ]
    d = np.sqrt(((moved[0] - moved[1]) ** 2).sum(axis=1))
    mean, p95, largest = float(d.mean()), float(np.percentile(d, 95)), float(d.max())
    text = f"points move {mean:.3g} mm (95 %: {p95:.3g}, most: {largest:.3g})"
    return Difference(
        bool(largest == 0),
        mean <= POINTS[0] and p95 <= POINTS[1],
        "the same points" if largest == 0 else text,
        {"points": len(points), "mean_mm": mean, "p95_mm": p95, "max_mm": largest},
    )


def _images(name: str, a: Path, b: Path) -> Difference:
    labels = name in ("mask", "labels", "segmentation")
    d = compare_files(a, b, "labels" if labels else None)
    text = d.summary()
    if d.note:
        return Difference(False, False, d.note, {"note": d.note})
    if d.affine_diff:
        text += f"; the affines differ by {d.affine_diff:.2g}"
    if d.dtype_ref != d.dtype_test:
        text += f"; {d.dtype_ref} against {d.dtype_test}"
    if labels:
        dices = d.dice_labels or {"mask": d.dice or 0.0}
        within = all(v >= DICE.get(k, 0.9) for k, v in dices.items())
        if d.dice_labels and not d.identical:
            text += " (" + ", ".join(f"{k}: {v:.5f}" for k, v in dices.items()) + ")"
    else:
        within = d.ncc >= NCC
    exact = d.identical and d.affine_diff == 0
    return Difference(exact, exact or (within and d.affine_diff < 1e-4), text, d.to_dict())


def _linear_files(a: Path, b: Path) -> Difference:
    """Text files of rigid transforms, one or one a volume: the same text, or how far apart they
    move six points on the outside of a head."""
    if a.read_bytes() == b.read_bytes():
        return Difference(True, True, "the same text")
    from larmorx.transforms.chain import _parse_itk_text

    x, y = (np.stack([t.to_ras() for t in _parse_itk_text(f.read_text("utf-8"))]) for f in (a, b))
    if x.shape != y.shape:
        return Difference(False, False, f"{len(x)} transforms against {len(y)}")
    points = np.vstack([np.hstack([np.diag([70, 70, 75]), np.diag([-70, -110, -45])]), np.ones(6)])
    d = np.sqrt((((x - y) @ points)[:, :3] ** 2).sum(axis=1)).max(axis=1)
    mean, p95, largest = float(d.mean()), float(np.percentile(d, 95)), float(d.max())
    text = f"a head's outside moves {mean:.3g} mm (95 %: {p95:.3g}, most: {largest:.3g})"
    numbers = {"transforms": len(d), "mean_mm": mean, "p95_mm": p95, "max_mm": largest}
    return Difference(False, mean <= POINTS[0] and p95 <= POINTS[1], text, numbers)


def compare(name: str, recorded: Any, ours: Any) -> Difference:
    """The difference between a recorded result and ours."""
    if isinstance(recorded, Transform):
        return _transforms(recorded, ours)
    if isinstance(recorded, Path) and recorded.suffix in (".nii", ".gz"):
        return _images(name, recorded, ours)
    if isinstance(recorded, Path) and recorded.suffix in (".txt", ".tfm"):
        return _linear_files(recorded, ours)
    if isinstance(recorded, Path):
        a, b = recorded.read_bytes(), ours.read_bytes()
        return Difference(a == b, a == b, "the same text" if a == b else "the text differs")
    if isinstance(recorded, Sequence) and isinstance(ours, Sequence):
        recorded, ours = tuple(recorded), tuple(ours)
    same = recorded == ours
    return Difference(same, same, "the same" if same else f"{recorded} against {ours}")
