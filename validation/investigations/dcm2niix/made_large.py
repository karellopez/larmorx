# SPDX-License-Identifier: Apache-2.0
"""One large Philips PAR/REC scan and one large ECAT 7 file, for measures of memory and time.

python -P validation/investigations/dcm2niix/made_large.py FOLDER

FOLDER/par: 60 volumes of 36 slices of 128 x 128 pixels (68 MiB); FOLDER/ecat: 20 frames of 128 x 128 x 63
voxels, each with its scale (39 MiB).
"""

from __future__ import annotations

import random
import struct
import sys
from pathlib import Path

import numpy as np

sys.path.append(str(Path(__file__).resolve().parent))
import made_foreign


def par(folder: Path) -> None:
    folder.mkdir(parents=True, exist_ok=True)
    s = made_foreign.Scan(random.Random(1), True)
    s.version, s.v, s.scales, s.orient, s.bits = "4.2", 4.2, "one", 1, 16
    s.slices, s.dynamics, s.x, s.y = 36, 60, 128, 128
    s.echoes = s.cardiac = s.labels = s.b_values = s.gradients = 1
    s.kinds, s.sequences = [0], [1]
    text, n = made_foreign.top(s, "large"), 0
    for dynamic in range(1, s.dynamics + 1):
        for k in range(s.slices):
            text += made_foreign.row(s, n, k, (0, 1, 1, 1, 1, 1, 1, dynamic), (0.0, 1.0, 1.0))
            n += 1
    (folder / "large.PAR").write_text(text, encoding="utf-8")
    voxels = np.random.default_rng(0).integers(0, 4096, (n, s.y, s.x))
    voxels.astype("<i2").tofile(folder / "large.REC")


def ecat(folder: Path) -> None:
    folder.mkdir(parents=True, exist_ok=True)
    x, y, z, frames = 128, 128, 63, 20
    blocks = (x * y * z * 2 + 511) // 512
    out = bytearray(512 * (3 + frames * (1 + blocks)))
    struct.pack_into(">14s32sHHH", out, 0, b"MATRIX72v", b"phantom", 72, 962, 7)
    struct.pack_into(">I8sf32s", out, 62, 1_400_000_000, b"F-18", 6586.2, b"FDG")
    struct.pack_into(">f", out, 144, 1.0)
    struct.pack_into(">4H", out, 352, z, frames, 1, 1)
    struct.pack_into(">4i", out, 512, 31 - frames, 2, 0, frames)
    r = np.random.default_rng(0)
    for i in range(frames):
        block = 3 + i * (1 + blocks)
        frame = (i + 1) | 1 << 16 | 1 << 24
        struct.pack_into(">4i", out, 528 + 16 * i, frame, block, block + blocks, 1)
        sub = (6, 3, x, y, z, 0.0, 0.0, 0.0, 1.0, 0.5 + 0.01 * i, 0, 32767, 0.2, 0.2, 0.425)
        struct.pack_into(">5h5f2h3f2i", out, 512 * (block - 1), *sub, 60000, 60000 * i)
        data = r.integers(-3000, 20000, x * y * z).astype(">i2").tobytes()
        out[512 * block : 512 * block + len(data)] = data
    (folder / "large.v").write_bytes(out)


if __name__ == "__main__":
    par(Path(sys.argv[1]) / "par")
    ecat(Path(sys.argv[1]) / "ecat")
