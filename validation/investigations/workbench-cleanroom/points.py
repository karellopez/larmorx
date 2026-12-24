# SPDX-License-Identifier: Apache-2.0
"""Where the points are that ``-ribbon-constrained`` divides a voxel into, bit for bit, worked out from the official
program's answers (README.md): with ``-interpolate TRILINEAR`` a flat prism around a single point gives the
volume's value there, and a volume whose values are an index gives the place's own number."""

import itertools
import subprocess
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation.parity.workbench import official
from larmorx_validation.parity.workbench_files import surface
from larmorx_validation.parity.workbench_mapping_lines import volume
from places import inverse, product

F, D = np.float32, np.float64


def places(m: np.ndarray, voxel: np.ndarray, part: np.ndarray, n: int, kind: str) -> np.ndarray:
    """The points in millimetres; ``part``: which one along each axis, from 0."""
    u, c, h = voxel.astype(F), part.astype(F), F(0.5)
    if kind == "middle":
        return product(m, u + ((c + h) / F(n) - h), "single")
    if kind == "corner":
        return product(m, (u - h) + (c + h) / F(n), "single")
    if kind == "whole":
        return product(m, u + (2 * c + 1 - F(n)) / (F(2) * F(n)), "single")
    if kind == "steps":
        return product(m, u + ((h / F(n) - h) + c * (F(1) / F(n))), "single")
    if kind == "steps-whole":
        return product(m, (u + (h / F(n) - h)) + c * (F(1) / F(n)), "single")
    turn = m.copy()
    turn[:3, 3] = 0
    if kind == "apart":
        return product(m, u, "single") + product(turn, (c + h) / F(n) - h, "single")
    if kind == "sides":
        # from the middle, the voxel's three sides one after the other
        out = product(m, u, "single")
        s = (c + h) / F(n) - h
        for k in range(3):
            out = out + m[:3, k][None] * s[:, k][:, None]
        return out
    if kind == "corner-sides":
        out = product(m, u - h, "single")
        for k in range(3):
            out = out + (m[:3, k] / F(n))[None] * (c[:, k] + h)[:, None]
        return out
    if kind == "corner-half-sides":
        # from the voxel's corner half of the three divided sides, then as many of each as the point's number
        sides = m[:3, :3] / F(n)
        out = product(m, u - h, "single") + (((sides[:, 0] + sides[:, 1]) + sides[:, 2]) * h)[None]
        for k in range(3):
            out = out + sides[:, k][None] * c[:, k][:, None]
        return out
    if kind == "first-sides":
        first = product(m, u + (h / F(n) - h), "single")
        for k in range(3):
            first = first + (m[:3, k] / F(n))[None] * c[:, k][:, None]
        return first
    wide = (m[:3, :3].astype(D) @ (voxel + (part + 0.5) / n - 0.5).T).T + m[:3, 3].astype(D)
    return wide.astype(F)


KINDS = ("middle", "corner", "whole", "steps", "steps-whole", "apart", "sides", "corner-sides", "corner-half-sides", "first-sides", "double")  # fmt: skip


def main() -> None:
    found = official()
    if found is None:
        raise SystemExit("no official program")
    program, env = found
    rng = np.random.default_rng(6)
    right = dict.fromkeys(KINDS, 0)
    count = 0
    with tempfile.TemporaryDirectory() as folder:
        at = Path(folder)
        ramp = np.stack(np.meshgrid(*[np.arange(3.0)] * 3, indexing="ij"), -1)
        for _ in range(40):
            m = np.eye(4)
            turn = np.linalg.qr(rng.normal(size=(3, 3)))[0]
            m[:3] = np.column_stack([turn * rng.uniform(1, 4, 3), rng.normal(size=3) * 60])
            m = m.astype(F)
            n = int(rng.integers(2, 8))
            all_ = np.array(list(itertools.product(range(2 * n), repeat=3)))
            voxel, part = all_ // n, all_ % n
            inside = ((voxel + (part + 0.5) / n - 0.5 > 0) & (voxel + (part + 0.5) / n - 0.5 < 1)).all(1)  # fmt: skip
            voxel, part = voxel[inside], part[inside]
            p = places(m, voxel, part, n, "double").astype(D)
            size = 0.05 / n
            ring = np.array([[1.0, 0, 0], [-0.5, 0.9, 0], [-0.5, -0.9, 0]]) * size
            low, high = ((p[:, None] + ring + [0, 0, z * size]).reshape(-1, 3) for z in (-1, 1))
            triangles = np.arange(len(low)).reshape(-1, 3)
            (at / "v.nii").write_bytes(volume(ramp, form=m))
            for name, points in (("in", low), ("out", high)):
                (at / f"{name}.surf.gii").write_text(surface(points, triangles))
            line = f"-volume-to-surface-mapping v.nii in.surf.gii o.func.gii -ribbon-constrained in.surf.gii out.surf.gii -interpolate TRILINEAR -voxel-subdiv {n}"
            subprocess.run([str(program), *line.split()], cwd=at, env=env, check=True, capture_output=True)  # fmt: skip
            got = np.column_stack(nb.load(at / "o.func.gii").agg_data())[::3]
            count += len(got)
            back = inverse(m, "two")
            for kind in KINDS:
                mine = product(back, places(m, voxel, part, n, kind), "single")
                right[kind] += int((mine[:, 0] == got[:, 0]).sum())
    for kind, k in sorted(right.items(), key=lambda x: -x[1]):
        print(f"{kind:14} {k / count:.4f} of {count}")


if __name__ == "__main__":
    main()
