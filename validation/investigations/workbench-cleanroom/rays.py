# SPDX-License-Identifier: Apache-2.0
"""On which side of a triangle's plane and of its edges a point a few units in the last place away is, bit for bit,
worked out from the official program's answers (README.md): the signs of ``-create-signed-distance-volume`` for a single
triangle on a grid whose voxels lie in the plane (or along an edge) and are a millionth of a millimetre high."""

import argparse
import subprocess
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation.parity.workbench import official
from larmorx_validation.parity.workbench_files import surface
from places import product

F, D = np.float32, np.float64


def ask(folder: Path, triangle: np.ndarray, matrix: np.ndarray, dims: tuple[int, int, int]) -> np.ndarray:  # fmt: skip
    """The signed distance of every voxel."""
    found = official()
    assert found is not None
    program, env = found
    (folder / "s.surf.gii").write_text(surface(triangle, np.array([[0, 1, 2]])))
    image = nb.Nifti1Image(np.zeros(dims, "u1"), None)
    image.header.set_sform(matrix, 1)
    image.header["qform_code"] = 0
    nb.save(image, folder / "g.nii")
    words = "-create-signed-distance-volume s.surf.gii g.nii o.nii -exact-limit 60 -approx-limit 1"
    subprocess.run(
        [str(program), *words.split()], cwd=folder, env=env, check=True, stderr=subprocess.DEVNULL
    )
    return np.asarray(nb.load(folder / "o.nii").dataobj).reshape(-1)


def below_plane(t: np.ndarray, p: np.ndarray) -> np.ndarray:
    """The rule: the normal of the first two sides as they go around, normalised in double precision and rounded; the
    point from the first corner, along it, summed from left to right."""
    n = np.cross((t[1] - t[0]).astype(D), (t[2] - t[1]).astype(D))
    n = (n / np.sqrt((n * n).sum())).astype(F)
    q = p - t[0]
    s = (q[:, 0] * n[0] + q[:, 1] * n[1]) + q[:, 2] * n[2]
    return s < 0 if n[2] > 0 else s > 0


def under_triangle(t: np.ndarray, p: np.ndarray) -> np.ndarray:
    """The rule for the outline: each edge from its end with the larger x, the slope first."""
    x, y = p[:, 0], p[:, 1]
    inside = np.zeros(len(p), bool)
    for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
        u, v = (b, a) if b[0] > a[0] else (a, b)
        height = u[1] + (x - u[0]) * ((v[1] - u[1]) / (v[0] - u[0]))
        inside ^= ((a[0] < x) != (b[0] < x)) & (y < height)
    return inside


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("seed", nargs="?", type=int, default=1)
    parser.add_argument("--triangles", type=int, default=20)
    args = parser.parse_args()
    rng = np.random.default_rng(args.seed)
    wrong, asked = {"plane": 0, "edge": 0}, {"plane": 0, "edge": 0}
    with tempfile.TemporaryDirectory() as folder:
        for _ in range(args.triangles):
            t = (rng.normal(size=(3, 3)) * [20, 20, 6] + rng.normal(size=3) * 30).astype(F)
            exact = t.astype(D)
            u, v = exact[1] - exact[0], exact[2] - exact[0]
            n = np.cross(u, v)
            if abs(n[2]) < 0.4 * np.linalg.norm(n):
                continue
            # voxels in the plane, around the middle
            m, dims, c = np.eye(4), (24, 24, 40), exact.mean(0)
            m[:3, 0], m[:3, 1], m[:3, 2] = u / 80, v / 80, [0, 0, 8e-7 * max(1, abs(c[2]) / 8)]
            m[:3, 3] = c - m[:3, :3] @ [12, 12, 20]
            for what in ("plane", "edge"):
                if what == "edge":
                    k, dims = rng.integers(3), (200, 40, 3)
                    e = (exact[(k + 1) % 3] - exact[k])[:2]
                    across = np.array([-e[1], e[0]]) / np.linalg.norm(e)
                    m = np.eye(4)
                    m[:2, 0], m[:2, 1] = e / 210, across * 6e-7 * max(1, np.abs(exact[k, :2]).max() / 8)  # fmt: skip
                    m[2, :3] = 0, 0, -3
                    m[:2, 3] = exact[k, :2] + e / 40 - m[:2, 1] * 20
                    m[2, 3] = exact[:, 2].min() - 6
                d = ask(Path(folder), t, m, dims)
                p = product(m.astype(F), np.indices(dims).reshape(3, -1).T.astype(F), "single")
                rule = below_plane(t, p) if what == "plane" else under_triangle(t, p)
                wrong[what] += int(((d < 0) != rule)[d != 0].sum())
                asked[what] += int((d != 0).sum())
    for what, count in wrong.items():
        print(f"{what}: {count} of {asked[what]} points on another side")


if __name__ == "__main__":
    main()
