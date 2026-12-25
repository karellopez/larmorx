# SPDX-License-Identifier: Apache-2.0
"""The volumes ``mris_place_surface`` places its surfaces in, from the text (closed to the clean room: README.md)."""

from __future__ import annotations

import numpy as np
from scipy import ndimage

CUBE = np.ones((3, 3, 3), bool)
#: the labels of a bright voxel outside the white matter, and of the dark or bright border around it
BRIGHT, BORDER = 130, 100


def least(v: np.ndarray) -> np.ndarray:
    return ndimage.minimum_filter(v, size=3, mode="nearest")


def most(v: np.ndarray) -> np.ndarray:
    return ndimage.maximum_filter(v, size=3, mode="nearest")


def clip(t1: np.ndarray, wm: np.ndarray) -> tuple[np.ndarray, int]:
    high = (wm >= 5) & (t1 > 110)
    return np.where(high, 110, t1).astype(np.uint8), int(high.sum())


def bright(t1: np.ndarray, wm: np.ndarray) -> tuple[np.ndarray, int]:
    """The label volume: 0, 100 and 130."""
    white = (wm >= 5).astype(np.int32)
    near = ndimage.convolve(white, np.ones((3, 3, 3), np.int32), mode="nearest")
    label = np.where((wm < 5) & (t1 > 125) & (near < 13), BRIGHT, 0).astype(np.uint8)
    label = least(most(label))  # closed
    wider = np.where(label == BRIGHT, BRIGHT, 0)
    grown = ndimage.binary_dilation(label == BRIGHT, CUBE) & (t1 >= 100) & (label != BRIGHT)
    wider = np.where(grown, BRIGHT, label)
    rim = ((wider >= 1) != (label >= 1)).astype(np.uint8) * BORDER
    label = np.maximum(label, rim).astype(np.uint8)
    n = int((label == BRIGHT).sum())
    for _ in range(3):
        add = ndimage.binary_dilation(label == BRIGHT, CUBE) & (t1 == 0) & (label != BRIGHT)
        label[add] = BRIGHT
    return label, n


def prepared(
    t1: np.ndarray, wm: np.ndarray, kind: str, mid_gray: float, restore: bool = False
) -> dict[str, np.ndarray]:
    """``out`` (``--outvol``), ``targets`` and ``moves``, the volumes of the targets and of the movement."""
    v, n = clip(t1, wm)
    label, m = bright(v, wm)
    print(f"MRIclipBrightWM(): nthresh={n}, wmmin=5, clip=110 \nMRIfindBrightNonWM(): {m} bright non-wm voxels segmented.")  # fmt: skip
    if kind == "white":
        out = np.where((label == BRIGHT) | (label == BORDER), 0, v).astype(np.uint8)
        if restore:  # --restore-255: a voxel somebody set to 255 counts as white matter
            out[t1 == 255] = 110
        return {"out": out, "targets": out, "moves": out}
    gray = np.uint8(min(255.0, max(0.0, np.float32(mid_gray))) + 0.5)
    out = np.where(label == BORDER, gray, v).astype(np.uint8)
    return {
        "out": out,
        "targets": np.where(label == BRIGHT, 255, out).astype(np.uint8),
        "moves": np.where(label == BRIGHT, 0, out).astype(np.uint8),
    }
