# SPDX-License-Identifier: Apache-2.0
"""The method of ``specs/antsAI.md`` (section 4) as a model in numpy: the alignment, the list of start points and the
metric's value, laid beside ANTs 2.6.5 and larmorx's exact port. CLOSED to the implementer of the clean room (written by
the spec writer, who has read ANTs' source).

    python -P model.py small           made images: the alignment, the start points, the value at the result
    python -P model.py rank CASE...    fMRIPrep's calls: a search from the best starts only, beside antsAI's from all
"""

import argparse
import itertools
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "ants-head-compare"))
ORACLES = Path(os.environ["LARMORX_WORKSPACE"]) / "oracles"
ANTS = str(ORACLES / "ants-2.6.5/bin/antsAI")
LPS = np.diag([-1.0, -1.0, 1.0, 1.0])


class Picture:
    """An image with its voxel-to-LPS matrix."""

    def __init__(self, path) -> None:
        image = nb.load(path)
        self.data = np.asarray(image.dataobj, np.float32).squeeze().astype(np.float64)
        self.to_mm = LPS @ image.affine
        self.to_voxel = np.linalg.inv(self.to_mm)

    def points(self) -> np.ndarray:
        ijk = np.stack(np.unravel_index(np.arange(self.data.size), self.data.shape, "F"), 1)
        return ijk @ self.to_mm[:3, :3].T + self.to_mm[:3, 3]

    def moments(self) -> tuple[np.ndarray, np.ndarray]:
        """The centre of mass, and the principal axes in rows, the smallest spread first."""
        x, w = self.points(), self.data.ravel("F")
        centre = (w[:, None] * x).sum(0) / w.sum()
        d = x - centre
        _, axes = np.linalg.eigh((w[:, None] * d).T @ d / w.sum())
        return centre, axes.T

    def read(self, x: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
        """Trilinear values at points in mm, and which of them lie inside."""
        c = x @ self.to_voxel[:3, :3].T + self.to_voxel[:3, 3]
        n = np.array(self.data.shape)
        inside = ((c >= -0.5) & (c < n - 0.5)).all(1)
        c = np.clip(c[inside], 0, n - 1)
        i = np.minimum(np.floor(c).astype(int), np.maximum(n - 2, 0))
        f = c - i
        out = np.zeros(len(c))
        for corner in itertools.product((0, 1), repeat=3):
            w = np.prod(np.where(corner, f, 1 - f), axis=1)
            j = np.minimum(i + corner, n - 1)
            out += w * self.data[j[:, 0], j[:, 1], j[:, 2]]
        return out, inside


def turn(axis: np.ndarray, angle: float) -> np.ndarray:
    a = axis / np.linalg.norm(axis)
    k = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    return np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k


def steps(limit: float, step: float) -> np.ndarray:
    return -limit + step * np.arange(int(np.floor((2 * limit + 1e-6) / step)) + 1)


def starts(
    fixed: Picture, moving: Picture, factor: float, arc: float, grid
) -> tuple[np.ndarray, list]:
    """The fixed centre of mass, and every start point as (matrix, offset): ``y = A x + b``."""
    (cf, axes), (cm, _) = fixed.moments(), moving.moments()
    second = axes[1]
    third = np.cross(axes[2], axes[1])
    angles = steps(np.pi * arc, np.radians(factor))
    shifts = [steps(g, grid[0]) for g in grid[1]] if grid else [np.zeros(1)] * 3
    out = []
    for a, b, c in itertools.product(angles, repeat=3):
        m = turn(third, a) @ turn(second, b) @ turn(third, c)
        out += [(m, cm - m @ cf + np.array(t)) for t in itertools.product(*shifts)]
    return cf, out


def bspline3(x: np.ndarray) -> np.ndarray:
    x = np.abs(x)
    return np.where(x < 1, (4 - 6 * x**2 + 3 * x**3) / 6, np.where(x < 2, (2 - x) ** 3 / 6, 0))


class Mattes:
    """The information of the two images on every voxel of the fixed one (in its mask), negative."""

    def __init__(
        self, fixed: Picture, moving: Picture, bins: int, mask=None, moving_mask=None
    ) -> None:
        self.moving, self.bins, self.mm = moving, bins, moving_mask
        f, x = fixed.data.ravel("F"), fixed.points()
        if mask is not None:
            on, inside = mask.read(x)
            keep = np.zeros(len(x), bool)
            keep[inside] = on > 0.5
            f, x = f[keep], x[keep]
        self.x, self.lo, self.hi = x, f.min(), f.max()
        width = (self.hi - self.lo) / (bins - 4)
        self.row = np.clip(np.floor(f / width - self.lo / width + 2).astype(int), 2, bins - 3)
        m = moving.data if moving_mask is None else moving.data[moving_mask.data > 0]
        self.width = (m.max() - m.min()) / (bins - 4)
        self.shift = m.min() / self.width - 2

    def share(self, a: np.ndarray, b: np.ndarray) -> float:
        """The part of the points that lie in the moving image."""
        c = (self.x @ a.T + b) @ self.moving.to_voxel[:3, :3].T + self.moving.to_voxel[:3, 3]
        return float(((c >= -0.5) & (c < np.array(self.moving.data.shape) - 0.5)).all(1).mean())

    def __call__(self, a: np.ndarray, b: np.ndarray) -> float:
        y = self.x @ a.T + b
        v, ok = self.moving.read(y)
        row = self.row[ok]
        if self.mm is not None:
            on, inside = self.mm.read(y[ok])
            keep = np.zeros(len(v), bool)
            keep[inside] = on > 0.5
            v, row = v[keep], row[keep]
        t = v / self.width - self.shift
        first = np.clip(np.floor(t).astype(int), 2, self.bins - 3) - 1
        table = np.zeros(self.bins * self.bins)
        for k in range(4):
            table += np.bincount(row * self.bins + first + k, bspline3(first + k - t), table.size)
        p = table.reshape(self.bins, self.bins) / table.sum()
        both = np.outer(p.sum(1), p.sum(0))
        use = (p > 1e-16) & (both > 1e-16)
        return -float((p[use] * np.log(p[use] / both[use])).sum())


def written(path: Path) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """A transform file as (matrix, offset, centre)."""
    from larmorx.transforms import itk

    t = itk.read(path)[0]
    p, c = np.asarray(t.parameters), np.asarray(t.fixed_parameters)[:3]
    if "Affine" in t.name:
        a, shift = p[:9].reshape(3, 3), p[9:]
    else:
        x, y, z = (turn(np.eye(3)[k], p[k]) for k in range(3))
        a, shift = z @ x @ y, p[3:6]
    return a, c + shift - a @ c, c


def small() -> None:
    rng = np.random.default_rng(5)
    n = (26, 30, 24)
    g = np.stack(np.meshgrid(*[np.linspace(-1, 1, k) for k in n], indexing="ij"))

    def head(turned: float, shift: float) -> np.ndarray:
        x = np.cos(turned) * (g[0] - shift) + np.sin(turned) * g[1]
        y = -np.sin(turned) * (g[0] - shift) + np.cos(turned) * g[1]
        r = np.sqrt((x / 0.6) ** 2 + (y / 0.8) ** 2 + (g[2] / 0.7) ** 2)
        blob = np.exp(-20 * ((x - 0.2) ** 2 + (y - 0.3) ** 2 + (g[2] - 0.1) ** 2))
        data = np.select([r < 0.5, r < 0.8, r < 1], [120.0, 80.0, 40.0], 2.0) + 60 * blob
        return np.float32(data + rng.normal(0, 1, n))

    affine = np.diag([4.0, 4.0, 4.5, 1.0])
    affine[:3, 3] = (-50, -70, -40)
    other = np.diag([4.2, 4.0, 4.0, 1.0])
    other[:3, 3] = (-44, -61, -52)
    with tempfile.TemporaryDirectory() as t:
        folder = Path(t)
        mask = np.uint8((np.abs(g) < 0.75).all(0))
        for name, data, a in (("f", head(0, 0), affine), ("m", head(0.2, 0.1), other), ("x", mask, affine), ("y", mask, other)):  # fmt: skip
            nb.save(nb.Nifti1Image(data, a), folder / f"{name}.nii")
        f, m, x, y = (Picture(folder / f"{k}.nii") for k in "fmxy")
        cases = {
            "affine": ("Affine", ["-s", "[90,0.5]"], (90, 0.5, None), {}),
            "affine, shifts": ("Affine", ["-s", "[30,0.1]", "-g", "[8,0x8x8]"], (30, 0.1, (8, (0, 8, 8))), {}),
            "rigid": ("Rigid", ["-s", "[60,0.4]"], (60, 0.4, None), {}),
            "a fixed mask": ("Affine", ["-s", "[90,0.5]", "-x", "x.nii"], (90, 0.5, None), {"mask": x}),
            "both masks": ("Affine", ["-s", "[90,0.5]", "-x", "[x.nii,y.nii]"], (90, 0.5, None), {"mask": x, "moving_mask": y}),
        }  # fmt: skip
        for name, (kind, words, (factor, arc, grid), masks) in cases.items():
            call = [
                ANTS,
                "-d",
                "3",
                "-m",
                "Mattes[f.nii,m.nii,24,None,1]",
                "-t",
                f"{kind}[0.1]",
                "-v",
                "1",
            ]
            p = subprocess.run(
                [*call, *words, "-c", "[3,1e-6,3]", "-o", "o.mat"],
                cwd=folder,
                capture_output=True,
                text=True,
                check=True,
            )
            best = float(re.search(r"Best metric value: (\S+)", p.stdout)[1])
            count = int(re.search(r"with (\d+) starting", p.stdout)[1])
            a, b, c = written(folder / "o.mat")
            cf, mine = starts(f, m, factor, arc, grid)
            value = Mattes(f, m, 24, **masks)(a, b)
            print(
                f"{name:16} starts {len(mine)} {count}; centre {np.abs(c - cf).max():.0e} mm; value at the result "
                f"{value:.6f}, theirs {best:.6f}",
                flush=True,
            )
            # a step of no length: the value printed for a start is the value where it stands
            call = [w.replace("[0.1]", "[1e-7]") for w in call]
            p = subprocess.run(
                [*call, *words, "-c", "[1,1e-6,3]"],
                cwd=folder,
                capture_output=True,
                text=True,
                check=True,
            )
            said = {
                int(k) - 1: float(v) for k, v in re.findall(r"^(\d+)/\d+,(\S+)", p.stdout, re.M)
            }
            metric = Mattes(f, m, 24, **masks)
            off = max(abs(metric(*mine[k]) - v) for k, v in said.items())
            print(
                f"{'':16} {len(said)} of the starts, where they stand: the values differ by at most {off:.1e}",
                flush=True,
            )
        for words, kind in (
            (["-t", "AlignCentersOfMass"], "mass"),
            (["-t", "Rigid[0.1]"], "mass"),
            (["-t", "AlignGeometricCenters"], "middle"),
        ):
            subprocess.run(
                [ANTS, "-d", "3", "-m", "Mattes[f.nii,m.nii,24,None,1]", *words, "-o", "o.mat"],
                cwd=folder,
                check=True,
            )
            a, b, c = written(folder / "o.mat")
            if kind == "mass":
                cf, cm = f.moments()[0], m.moments()[0]
            else:
                cf, cm = ((q.to_mm @ [*((np.array(q.data.shape) - 1) / 2), 1])[:3] for q in (f, m))
            print(
                f"{words[1]:22} centre {np.abs(c - cf).max():.0e}, shift {np.abs(b - (cm - cf)).max():.0e} mm"
            )


def short(
    folder: Path, fixed: str, moving: str, bins: str, mask: str, cf, a, b, iterations: int
) -> tuple:
    """An affine search on every voxel from a start (ANTs' antsRegistration), and where it ends."""
    text = "#Insight Transform File V1.0\n#Transform 0\nTransform: AffineTransform_double_3_3\n"
    text += "Parameters: " + " ".join(f"{v:.17g}" for v in [*a.ravel(), *(b + a @ cf - cf)])
    text += "\nFixedParameters: " + " ".join(f"{v:.17g}" for v in cf) + "\n"
    (folder / "s.txt").write_text(text)
    call = [
        str(ORACLES / "ants-2.6.5/bin/antsRegistration"),
        "-d",
        "3",
        "-r",
        "[s.txt,0]",
        "-o",
        "e",
    ]
    call += [
        "-t",
        "Affine[0.1]",
        "-m",
        f"Mattes[{fixed},{moving},1,{bins},None,1]",
        "-f",
        "1",
        "-s",
        "0vox",
    ]
    call += ["-c", f"[{iterations},1e-7,10]", "-x", f"[{mask},NULL]"]
    subprocess.run(call, cwd=folder, check=True, capture_output=True)
    return written(folder / "e0GenericAffine.mat")[:2]


def rank(case: str, most: int) -> None:
    """The value at every start, a short search from the best ``most`` only, the best end, and an affine registration
    from it: once with the value alone, as antsAI chooses, and once with the value times the share of the points that
    lie in the image; beside the kept runs of antsAI, which searches from all."""
    import compare

    words = compare.words_of(case)
    metric = words[words.index("-m") + 1]
    fixed, moving, bins = metric[metric.index("[") + 1 : -1].split(",")[:3]
    factor, arc = map(float, words[words.index("-s") + 1][1:-1].split(","))
    step, extent = words[words.index("-g") + 1][1:-1].split(",")
    mask = words[words.index("-x") + 1]
    f, m, inner = Picture(fixed), Picture(moving), Picture(mask)
    cf, mine = starts(f, m, factor, arc, (float(step), tuple(map(float, extent.split("x")))))
    value = Mattes(f, m, int(bins), inner)
    kind, run = compare.CASES[case]
    where = (
        "anat/*_desc-brain_mask.nii.gz" if kind == "ai-head" else "func/*_desc-brain_mask.nii.gz"
    )
    brain = Picture(compare.reg.derivative(run, where))
    every = brain.points()[:: 27 if kind == "ai-head" else 1]
    true = brain.data.ravel("F")[:: 27 if kind == "ai-head" else 1] > 0

    def laid(a, b) -> float:
        on, inside = inner.read((every - b) @ np.linalg.inv(a).T)
        got = np.zeros(len(every), bool)
        got[inside] = on > 0.5
        return float(2 * (got & true).sum() / (got.sum() + true.sum()))

    before = np.array([value(a, b) for a, b in mine])
    shares = np.array([value.share(a, b) for a, b in mine])
    print(f"{case}: {len(mine)} starts on {len(value.x)} voxels", flush=True)
    with tempfile.TemporaryDirectory() as t:
        folder = Path(t)

        def tell(name: str, a, b, place: str = "") -> None:
            end = short(folder, fixed, moving, bins, mask, cf, a, b, 100)
            print(
                f"  {name:22} value {value(a, b):8.4f}, {100 * value.share(a, b):3.0f} % inside, brain {laid(a, b):.3f}; after a "
                f"registration {value(*end):8.4f}, {100 * value.share(*end):3.0f} % inside, brain {laid(*end):.3f} {place}",
                flush=True,
            )

        for name, order in (("the value", before), ("the value x the share", before * shares)):
            best = []
            for k in np.argsort(order)[:most]:
                a, b = short(folder, fixed, moving, bins, mask, cf, *mine[k], 10)
                e = value(a, b)
                best.append((e if name == "the value" else e * value.share(a, b), a, b))
            ends = np.array([v[0] for v in best])
            n = int(ends.argmin())
            tell(
                name,
                *best[n][1:],
                f"(the end of start {n + 1} of {most}; of the first 5: {ends[:5].min() / ends.min():.3f} of its value)",
            )
        for p in sorted((compare.WORK / case).glob("ants*")):
            if (p / "start.mat").exists() and p.name not in ("ants-p1", "ants-t1", "ants-t8"):
                tell(f"antsAI {p.name}", *written(p / "start.mat")[:2])


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("what", choices=("small", "rank"))
    p.add_argument("case", nargs="*")
    p.add_argument("--most", type=int, default=10)
    a = p.parse_args()
    if a.what == "small":
        small()
    else:
        for case in a.case:
            rank(case, a.most)
