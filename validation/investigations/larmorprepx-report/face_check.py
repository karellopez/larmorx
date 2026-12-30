# SPDX-License-Identifier: Apache-2.0
"""What a head looks like from the front and the side, made in 3D from the T1w that a report holds, beside the same from the whole T1w: is there a face?

    face_check.py REPORT.html T1W.nii.gz OUT.png

The pictures are for one's own eyes: the second shows the participant's face.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image as Picture

from larmorx.pipelines.larmorprepx.report import grids
from larmorx.pipelines.larmorprepx.report.pack import unpacked


def skin(data: np.ndarray, level: float, axis: int, back: bool) -> np.ndarray:
    """The first voxel above ``level`` along ``axis`` as a surface with light on it, 0 where there is none."""
    v = np.moveaxis(data, axis, 0)
    v = v[::-1] if back else v
    hit = v > level
    depth = np.where(hit.any(axis=0), hit.argmax(axis=0), np.nan).astype(float)
    a, b = np.gradient(depth)
    light = 1 / np.sqrt(1 + a**2 + b**2)
    return np.nan_to_num(np.where(np.isfinite(depth), 0.15 + 0.85 * light, 0)).T[::-1]


def main() -> None:
    page = Path(sys.argv[1]).read_text("utf-8")
    doc = json.loads(re.search(r'id="doc">(.*?)</script>', page, re.DOTALL)[1])  # type: ignore[index]
    spec = doc["images"]["t1w"]
    text = re.search(r'id="b-t1w">([^<]*)<', page)[1]  # type: ignore[index]
    kept = unpacked(spec, text) * spec["step"]
    whole = grids.load(Path(sys.argv[2])).data
    level = 0.12 * 255 * spec["step"]
    rows = []
    for data in (kept, whole):
        parts = [skin(data, level, 1, True), skin(data, level, 0, False), skin(data, level, 0, True)]  # fmt: skip
        tall = max(p.shape[0] for p in parts)
        rows.append(np.hstack([np.pad(p, ((0, tall - p.shape[0]), (4, 4))) for p in parts]))
    wide = max(r.shape[1] for r in rows)
    sheet = np.vstack([np.pad(r, ((4, 4), (0, wide - r.shape[1]))) for r in rows])
    Picture.fromarray((255 * np.clip(sheet, 0, 1)).astype(np.uint8)).save(sys.argv[3])


if __name__ == "__main__":
    main()
