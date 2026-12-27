# SPDX-License-Identifier: Apache-2.0
"""`mri_ca_register -uncompress`: the size of the relief's first searched step from specs/freesurfer-mri-ca-register.md §4.12 and §4.7,
beside FreeSurfer's (six morphs with a ball of nodes pulled to its middle; ``FOUND`` are the official program's `dt`)."""

import gzip
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))  # `python -P` leaves it out
from shared import trials as t

FOUND = {
    (0.9, 20): 1.084195,
    (0.9, 8): 1.356349,
    (0.9, 40): 0.889555,
    (0.8, 20): 0.890778,
    (0.85, 30): 0.875531,
    (0.95, 12): 1.119295,
}
VOXEL = 1.0  # the smallest of the atlas's voxel sizes


def pulled(share: float):
    def change(n: np.ndarray) -> None:
        i = np.stack(np.meshgrid(*[np.arange(32)] * 3, indexing="ij"), -1)
        r = np.sqrt(((i - np.array([14, 16, 16])) ** 2).sum(-1))
        w = np.clip((6 - r) / 6, 0, 1)[..., None] * share
        n["pos"] = n["pos"] * (1 - w) + n["pos"][14, 16, 16] * w

    return change


def main() -> None:
    first = 8 * np.linalg.det(t.IA)
    inside = ~t.border()
    for (share, k), found in FOUND.items():
        raw = gzip.decompress(t.edited(pulled(share)))
        p = np.frombuffer(raw, t.REC, t.N, 24)["pos"].reshape(32, 32, 32, 3).astype(float)
        g = t.bgrad(p, first, k)
        long = np.linalg.norm(g, axis=-1)
        g = (
            t.bord(g * np.minimum(1, 0.3 / np.maximum(long, 1e-30))[..., None])
            .astype(np.float32)
            .astype(float)
        )

        def rms(dt: float, p=p, g=g, k=k) -> float:
            return float((t.barrier(p + dt * g, first, k, use=inside) / t.N) ** 0.5)

        def folds(dt: float, p=p, g=g) -> bool:
            return any(
                (np.nan_to_num(a, nan=1) <= 0)[inside].any()
                for a in t.areas(p + dt * g, np.float64)
            )

        d = min(0.1 * VOXEL, 0.01 * VOXEL / np.linalg.norm(g, axis=-1).max())
        best, size, dt = rms(0), 0.0, d / 2560
        while dt <= d * 25600 and not folds(dt):
            if rms(dt) < best:
                best, size = rms(dt), dt
            dt *= 4
        five = [size, *(size + e * size for e in (-0.2, -0.4, 0.2, 0.4))]
        place = t.vertex(five, [rms(x) for x in five])
        print(
            f"pulled {share}, barrier {k}: centre {d:.5f}, the scan's best {size:.5f}, the parabola's {place:.6f}, FreeSurfer {found}, {100 * (place / found - 1):+.3f} %"
        )


if __name__ == "__main__":
    main()
