# SPDX-License-Identifier: Apache-2.0
"""antsApplyTransforms on vectors and tensors through a chain of rotations, against the truth measured
from ANTs itself (ANTS-187, ITK-120). See README.md.

    python chain_truth.py --larmorx <the larmorx program> [--picture rod.png] [--table table.md]
"""

from __future__ import annotations

import argparse
import os
import subprocess
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np

SHAPE = (16, 16, 16)
AFFINE = np.diag([-2.0, -2.0, 2.0, 1.0])
AFFINE[:3, 3] = (15, 15, -15)
MIDDLE = (8, 8, 8, 0)


def oracle() -> Path:
    if env := os.environ.get("LARMORX_ANTS_BIN"):
        return Path(env)
    for parent in Path(__file__).resolve().parents:
        if (parent / "oracles/ants-2.6.5/bin").is_dir():
            return parent / "oracles/ants-2.6.5/bin"
    raise SystemExit("no ANTs 2.6.5 (LARMORX_ANTS_BIN)")


def rotation(axis, degrees: float) -> np.ndarray:
    a = np.deg2rad(degrees)
    x, y, z = np.asarray(axis, float) / np.linalg.norm(axis)
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + np.sin(a) * k + (1 - np.cos(a)) * k @ k


def between(x: np.ndarray, y: np.ndarray) -> float:
    """The angle between two lines, in degrees."""
    c = abs(x @ y) / np.linalg.norm(x) / np.linalg.norm(y)
    return float(np.rad2deg(np.arccos(np.clip(c, -1, 1))))


def full(t: np.ndarray) -> np.ndarray:
    """NIfTI's lower triangle as a matrix."""
    return np.array([[t[0], t[1], t[3]], [t[1], t[2], t[4]], [t[3], t[4], t[5]]])


def main_direction(matrix: np.ndarray) -> np.ndarray:
    return np.linalg.eigh(matrix)[1][:, -1]


class Chain:
    """Two rotations, ``-t a.txt -t b.txt``, in a folder of their own."""

    def __init__(self, folder: Path, larmorx: str, first: np.ndarray, second: np.ndarray) -> None:
        self.folder = folder
        self.programs = {"ANTs": [str(oracle() / "antsApplyTransforms")]}
        self.programs["larmorx"] = [larmorx, "ants", "antsApplyTransforms"]
        ijk = np.stack(np.meshgrid(*map(np.arange, SHAPE), indexing="ij"), -1)
        self.points = (ijk @ AFFINE[:3, :3].T + AFFINE[:3, 3]) * (-1, -1, 1)
        for name, matrix in (("a.txt", first), ("b.txt", second)):
            values = " ".join(f"{v:.17g}" for v in [*matrix.ravel(), 0, 0, 0])
            (folder / name).write_text(
                "#Insight Transform File V1.0\n#Transform 0\n"
                f"Transform: AffineTransform_double_3_3\nParameters: {values}\n"
                "FixedParameters: 0 0 0\n",
                encoding="utf-8",
            )
        self.direction = np.array([0.3, -0.8, 0.52]) / np.linalg.norm([0.3, -0.8, 0.52])
        turn = rotation((1, 1, 0), 25)
        self.tensor = turn @ np.diag([1.7, 0.5, 0.2]) @ turn.T
        self.save("grid", np.zeros(SHAPE))
        everywhere = (*SHAPE, 1, 3)
        self.save("vectors", np.broadcast_to(self.direction, everywhere), "vector")
        six = self.tensor[np.tril_indices(3)]
        self.save("tensors", np.broadcast_to(six, (*SHAPE, 1, 6)), "symmetric matrix")
        self.run("ANTs", "Linear[one.mat]", "-t", "a.txt", "-t", "b.txt")

    def save(self, name: str, data: np.ndarray, intent: str = "") -> None:
        image = nib.Nifti1Image(np.array(data, np.float32), AFFINE)
        if intent:
            image.header.set_intent(intent)
        nib.save(image, self.folder / f"{name}.nii.gz")

    def load(self, name: str) -> np.ndarray:
        return np.asarray(nib.load(self.folder / f"{name}.nii.gz").dataobj, dtype=np.float64)

    def run(self, program: str, output: str, *words: str) -> None:
        argv = [*self.programs[program], "-d", "3", "-r", "grid.nii.gz", *words, "-o", output]
        env = {**os.environ, "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "2"}
        env.pop("LARMORX_UPSTREAM_DEFECTS", None)
        subprocess.run(argv, cwd=self.folder, env=env, check=True, capture_output=True)

    def through(self, program: str, kind: int, image: str, one: bool = False) -> np.ndarray:
        """``image`` (``-e kind``) through the chain, or through its one collapsed transform."""
        chain = ("-t", "one.mat") if one else ("-t", "a.txt", "-t", "b.txt")
        out = f"out-{program}-{image}-{one}"
        source = ("-e", str(kind), "-i", f"{image}.nii.gz")
        self.run(program, f"{out}.nii.gz", *source, *chain)
        return self.load(out)

    def mapping(self, one: bool = False) -> np.ndarray:
        """Where ANTs' chain takes its points: images of each voxel's own coordinate, resampled
        (a linear function is interpolated exactly), and the matrix that fits them."""
        found = []
        for k in range(3):
            self.save(f"coordinate{k}", self.points[..., k])
            found.append(self.through("ANTs", 0, f"coordinate{k}", one))
        y = np.stack(found, -1)
        inside = np.linalg.norm(self.points, axis=-1) < 11
        x = np.c_[self.points[inside], np.ones(inside.sum())]
        return np.linalg.lstsq(x, y[inside], rcond=None)[0][:3].T

    def errors(self) -> dict[tuple[str, str, bool], float]:
        """(program, image, through the one transform) -> degrees from the truth. The output holds at
        x what the input holds at M x, so a direction of the input is seen turned by M^-1."""
        back = np.linalg.inv(self.mapping())
        vector = back @ self.direction
        tensor = main_direction(back @ self.tensor @ back.T)
        out = {}
        for program in self.programs:
            for one in (False, True):
                v = self.through(program, 1, "vectors", one)[MIDDLE]
                out[program, "vectors", one] = between(v, vector)
                t = self.through(program, 2, "tensors", one)[MIDDLE]
                out[program, "tensors", one] = between(main_direction(full(t)), tensor)
        return out

    def rod(self) -> tuple[np.ndarray, np.ndarray]:
        """A rod drawn along the direction and moved as a scalar picture: its image and its axis."""
        far = np.linalg.norm(np.cross(self.points, self.direction), axis=-1)
        self.save("rod", np.exp(-((far / 2.2) ** 2)))
        moved = self.through("ANTs", 0, "rod")
        w = moved * (np.linalg.norm(self.points, axis=-1) < 11)
        spread = np.einsum("abc,abci,abcj->ij", w, self.points, self.points)
        return moved, main_direction(spread)


def picture(chain: Chain, path: Path) -> None:
    """The moved rod seen along the axis across both directions, with the vectors on it."""
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    moved, axis = chain.rod()
    arrows = {p: chain.through(p, 1, "vectors")[MIDDLE] for p in chain.programs}
    normal = np.cross(axis, arrows["ANTs"])
    normal /= np.linalg.norm(normal)
    across = np.cross(normal, axis)
    u, v = chain.points @ axis, chain.points @ across
    near = np.abs(chain.points @ normal) < 2.5
    fig, ax = plt.subplots(figsize=(5.2, 4.6), layout="constrained")
    ax.hexbin(u[near], v[near], C=moved[near], gridsize=15, cmap="Greys", extent=(-14, 14, -14, 14))
    for (program, a), colour in zip(arrows.items(), ("#d1495b", "#00798c"), strict=True):
        a = a * np.sign(a @ axis) * 12
        beside = between(a, axis)
        label = f"{program}: {beside:.1f}° beside the rod"
        ax.annotate(
            "",
            (a @ axis, a @ across),
            (0, 0),
            arrowprops={"arrowstyle": "-|>", "lw": 2.5, "color": colour},
        )
        ax.plot([], [], color=colour, lw=2.5, label=label)
    ax.set(aspect="equal", xlabel="mm along the moved rod", ylabel="mm across it")
    ax.set_title("A rod moved as a picture, its direction as a vector", fontsize=10)
    ax.legend(loc="upper left", fontsize=8, frameon=False)
    fig.savefig(path, dpi=160)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--larmorx", required=True)
    parser.add_argument("--picture", type=Path)
    parser.add_argument("--table", type=Path)
    a = parser.parse_args()
    larmorx = str(Path(a.larmorx).resolve())
    axes = (1, 2, -1), (-2, 1, 1.5)

    def chain(folder: str, first: float, second: float) -> Chain:
        d = Path(tempfile.mkdtemp(dir=folder))
        return Chain(d, larmorx, rotation(axes[0], first), rotation(axes[1], second))

    with tempfile.TemporaryDirectory(prefix="lx-directions-") as folder:
        c = chain(folder, 35, 40)
        m = c.mapping()
        first, second = rotation(axes[0], 35), rotation(axes[1], 40)
        print(f"-t A -t B sends x to B A x: off by {np.abs(m - second @ first).max():.1e}")
        print(f"(to A B x it would be off by {np.abs(m - first @ second).max():.2f})")
        print(f"the one transform's mapping: off by {np.abs(m - c.mapping(True)).max():.1e}")
        for (program, image, one), error in c.errors().items():
            how = "one transform" if one else "the chain"
            print(f"{program}, {image}, {how}: {error:.4f} degrees from the truth")
        _, axis = c.rod()
        for program in c.programs:
            v = c.through(program, 1, "vectors")[MIDDLE]
            print(f"a rod moved as a picture: {program}'s vector {between(v, axis):.2f} beside it")
        if a.picture:
            picture(c, a.picture)
        rows = [
            "| Each rotation | ANTs, vectors | ANTs, tensors | larmorx, both |",
            "|---|---|---|---|",
        ]
        for angle in (5, 10, 20, 35):
            e = chain(folder, angle, angle).errors()
            ours = max(v for (p, _, _), v in e.items() if p == "larmorx")
            v, t = e["ANTs", "vectors", False], e["ANTs", "tensors", False]
            rows.append(f"| {angle}° | {v:.2f}° | {t:.2f}° | {ours:.2f}° |")
        print("\n".join(rows))
        if a.table:
            a.table.write_text("\n".join(rows) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
