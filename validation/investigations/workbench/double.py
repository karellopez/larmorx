# SPDX-License-Identifier: Apache-2.0
"""``-ribbon-constrained``'s solids worked out in double precision (README.md):

- ``judge``: as a stand-in for a clean room: Workbench's files with the weights, values and lists of double precision in
  the place of its own, judged by value (``parity/workbench_values.py``);
- ``units``: how far from a triangle's plane, or from its outline seen from above, the points are that single precision
  (``parity/workbench_single.py``: Workbench's own arithmetic) puts on another side than double precision, in units of
  2^-24 of the numbers that their coordinates are added up from: the bound of the proof of ties is one unit.

On drawn files, or with ``--head`` on vertices drawn from a recorded head's surfaces and its functional series."""

from __future__ import annotations

import argparse
import base64
import re
import tempfile
import zlib
from pathlib import Path

import numpy as np
from bits import drawn_ribbon
from larmorx_validation import oracle_cache
from larmorx_validation.parity import workbench_real, workbench_values
from larmorx_validation.parity import workbench_single as single
from larmorx_validation.parity.workbench_content import Gifti
from larmorx_validation.parity.workbench_mapping_lines import volume
from larmorx_validation.parity.workbench_ties import UNIT, Line

Voxels = dict[tuple[int, ...], float]


class Solids:
    """A line's surfaces and volume, and the solid of each vertex in both precisions."""

    def __init__(self, line: Line) -> None:
        o = line.options
        (self.inner, tri), (self.outer, _) = (line.gifti(n).surface() for n in o["-ribbon-constrained"])  # fmt: skip
        found = line.volume(line.params[0])
        self.form, self.values = found.matrix(), found.values()
        self.shape = self.values.shape[:3]
        self.thin, self.n = "-thin-columns" in o, int(o.get("-voxel-subdiv", ["3"])[0])
        self.back = single.inverse(self.form.astype(np.float32))
        order = np.argsort(tri.ravel(), kind="stable") // 3
        first = np.searchsorted(np.sort(tri.ravel()), np.arange(len(self.inner) + 1))
        self.around = lambda v: tri[order[first[v] : first[v + 1]]]

    def single(self, v: int) -> Voxels:
        """The voxels of a vertex with their shares, as Workbench has them."""
        return single.counted(self.around(v), self.inner, self.outer, v, self.thin, self.form.astype(np.float32), self.back, self.shape, self.n)  # fmt: skip

    def triangles(self, v: int) -> np.ndarray:
        """The caps' and the side faces' triangles in double precision."""
        kept, single.F = single.F, np.float64
        try:
            caps, sides = single.solid(self.around(v), self.inner.astype(float), self.outer.astype(float), v, self.thin)  # fmt: skip
        finally:
            single.F = kept
        self.caps = len(caps)
        return np.concatenate([caps, sides])

    def voxels(self, v: int) -> np.ndarray:
        """The box of voxels around a vertex."""
        near = np.append(np.unique(self.around(v)), v)
        back = np.linalg.inv(self.form)
        index = np.concatenate([self.inner[near], self.outer[near]]) @ back[:3, :3].T + back[:3, 3]
        low = np.maximum(np.ceil(index.min(0) - 0.5), 0).astype(int)
        high = np.minimum(np.floor(index.max(0) + 0.5), np.array(self.shape) - 1).astype(int)
        return np.stack(np.meshgrid(*[np.arange(a, b + 1) for a, b in zip(low, high, strict=True)], indexing="ij"), -1).reshape(-1, 3)  # fmt: skip

    def double(self, v: int) -> Voxels:
        """:meth:`single` in double precision."""
        voxels = self.voxels(v)
        if not len(voxels) or not len(self.around(v)):
            return {}
        t = self.triangles(v)
        under = beneath((self._parts(voxels) @ self.form[:3, :3].T) + self.form[:3, 3], t)
        cuts = under[:, self.caps :].reshape(len(under), -1, 2, 2).sum(3) & 1
        odd = (under[:, : self.caps].sum(1) + cuts[:, :, 0].sum(1)) & 1
        inside = np.where((cuts[:, :, 0] != cuts[:, :, 1]).any(1), 1, 2 * odd)
        count = inside.reshape(len(voxels), -1).sum(1)
        return {tuple(map(int, x)): c / (2 * self.n**3) for x, c in zip(voxels, count, strict=True) if c}  # fmt: skip

    def _parts(self, voxels: np.ndarray) -> np.ndarray:
        part = (np.arange(self.n) + 0.5) / self.n - 0.5
        steps = np.stack(np.meshgrid(part, part, part, indexing="ij"), -1).reshape(-1, 3)
        return (voxels[:, None] + steps).reshape(-1, 3)

    def units(self, v: int) -> tuple[int, list[tuple[float, float]]]:
        """How many pairs of a point and a triangle a vertex has, and for those that the two precisions see otherwise the
        distances from the plane and from the outline."""
        voxels, around = self.voxels(v), self.around(v)
        if not len(voxels) or not len(around):
            return 0, []
        t, places = self.triangles(v), self._parts(voxels)
        exact = places @ self.form[:3, :3].T + self.form[:3, 3]
        sizes = np.abs(places) @ np.abs(self.form[:3, :3]).T + np.abs(self.form[:3, 3])
        f = self.form.astype(np.float32)
        rounded = single_points(f, voxels, self.n)
        caps, sides = single.solid(around, self.inner, self.outer, v, self.thin)
        differ = single.under(rounded, np.concatenate([caps, sides])) != beneath(exact, t)
        found = []
        for k, m in np.argwhere(differ):
            normal = np.cross(t[m, 1] - t[m, 0], t[m, 2] - t[m, 0])
            normal = normal / max(np.linalg.norm(normal), 1e-300)
            most = np.maximum(sizes[k], np.abs(t[m]).max(0))
            aside = []
            for a, b in ((0, 1), (1, 2), (2, 0)):
                e, q = (t[m, b] - t[m, a])[:2], (exact[k] - t[m, a])[:2]
                aside.append(abs(e[0] * q[1] - e[1] * q[0]) / max(np.hypot(*e), 1e-300))
            plane = abs(normal @ (exact[k] - t[m, 0])) / (UNIT * max(np.abs(normal) @ most, 1e-300))  # fmt: skip
            found.append((float(plane), float(min(aside) / (UNIT * most[:2].sum()))))
        return differ.size, found


def single_points(form: np.ndarray, voxels: np.ndarray, n: int) -> np.ndarray:
    """The points of voxels as Workbench adds them up (``specs/wb-volume-to-surface-mapping.md`` §4.1)."""
    half = np.float32(0.5)
    s = (form[:3, :3] / np.float32(n)).T
    corner = single.placed(form, voxels.astype(np.float32) - half) + ((s[0] * half + s[1] * half) + s[2] * half)  # fmt: skip
    steps = np.stack(np.meshgrid(*[np.arange(n, dtype=np.float32)] * 3, indexing="ij"), -1).reshape(-1, 3)  # fmt: skip
    points = corner[:, None]
    for k in range(3):
        points = points + steps[:, k, None] * s[k]
    return points.reshape(-1, 3)


def beneath(points: np.ndarray, t: np.ndarray) -> np.ndarray:
    """Which points are under which triangles, in double precision."""
    x, y = (points[:, k, None] for k in range(2))
    odd = np.zeros((len(points), len(t)), bool)
    for i, j in ((0, 1), (1, 2), (2, 0)):
        turned = (t[:, i, 0] < t[:, j, 0])[:, None]
        a, b = np.where(turned, t[:, i], t[:, j]), np.where(turned, t[:, j], t[:, i])
        height = (a[:, 1] - b[:, 1]) / (a[:, 0] - b[:, 0]) * (x - b[:, 0]) + b[:, 1]
        odd ^= ((a[:, 0] < x) != (b[:, 0] < x)) & (height > y)
    normal = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
    side = ((points[:, None] - t[:, 0]) * normal).sum(2)
    return odd & (normal[:, 2] != 0) & np.where(normal[:, 2] > 0, side < 0, side > 0)


def with_columns(file: bytes, columns: np.ndarray) -> bytes:
    """A GIFTI file with other values."""
    each = iter(columns.T)
    data = lambda _: f"<Data>{base64.b64encode(zlib.compress(next(each).astype('<f4').tobytes())).decode()}</Data>"  # fmt: skip  # noqa: E731
    return re.sub(r"<Data>[^<]*</Data>", data, file.decode()).encode()


def judge(at: Path, words: list[str], some: np.ndarray | None = None) -> tuple[int, tuple[str, int]]:  # fmt: skip
    """At how many vertices double precision has other weights, and the verdict on a line's files with them."""
    words = ["-disable-provenance", *words, "-output-weights-text", "w.txt", "-bad-vertices-out", "bad.func.gii"]  # fmt: skip
    line = Line.of(words, at)
    solids, theirs = Solids(line), line.ask(words)
    roi = line.volume(line.options["-volume-roi"][0]).values()[..., 0, 0] if "-volume-roi" in line.options else None  # fmt: skip
    columns, bad = (Gifti.of(theirs[n]).columns().copy() for n in (line.params[2], "bad.func.gii"))
    rows, moved = theirs["w.txt"].decode().splitlines(), 0
    for v in map(int, range(len(solids.inner)) if some is None else np.unique(some)):
        weights = solids.double(v)
        if weights == solids.single(v):
            continue
        moved += 1
        weights = {k: w for k, w in weights.items() if roi is None or roi[k] > 0}
        total = sum(weights.values())
        columns[v] = sum((w * solids.values[k].ravel() for k, w in weights.items()), np.zeros(columns.shape[1])) / (total or 1)  # fmt: skip
        bad[v] = not total
        rows[v] = ", ".join([f"{v}, {len(weights)}", *(f"{i}, {j}, {k}, {w:.6g}" for (i, j, k), w in weights.items())])  # fmt: skip
    mine = {**theirs, line.params[2]: with_columns(theirs[line.params[2]], columns), "bad.func.gii": with_columns(theirs["bad.func.gii"], bad), "w.txt": ("\n".join(rows) + "\n").encode()}  # fmt: skip
    return moved, workbench_values.judge(words, at, (0, "", "", mine), (0, "", "", theirs))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("what", choices=("judge", "units"))
    parser.add_argument("--files", type=int, default=40, help="drawn files")
    parser.add_argument("--head", choices=sorted(workbench_real.SERIES))
    parser.add_argument("--vertices", type=int, default=2000, help="of each surface of a head")
    parser.add_argument("--seed", type=int, default=1)
    args = parser.parse_args()
    oracle_cache.begin_case("double")
    np.seterr(all="ignore")
    rng = np.random.default_rng(args.seed)
    moved = ties = refused = pairs = 0
    units: list[tuple[float, float]] = []

    def look(at: Path, words: list[str], some: np.ndarray | None) -> None:
        nonlocal moved, ties, refused, pairs
        if args.what == "units":
            solids = Solids(Line.of(words, at))
            for v in range(len(solids.inner)) if some is None else some:
                n, found = solids.units(int(v))
                pairs, _ = pairs + n, units.extend(found)
            return
        n, (problem, proven) = judge(at, words, some)
        moved, ties, refused = moved + n, ties + proven, refused + bool(problem)
        if problem:
            print(problem[:300], " ".join(words))

    if args.head:
        at = workbench_real.series(args.head, 6)
        for side in "LR":
            n = len(Line("", at).gifti(f"{side}.white.surf.gii").surface()[0])
            for more in ([], ["-thin-columns"], ["-volume-roi", "good.nii.gz"]):
                words = ["-volume-to-surface-mapping", "bold.nii.gz", f"{side}.midthickness.surf.gii", "out.func.gii", "-ribbon-constrained", f"{side}.white.surf.gii", f"{side}.pial.surf.gii", *more]  # fmt: skip
                look(at, words, rng.integers(0, n, args.vertices))
    for _ in range(0 if args.head else args.files):
        with tempfile.TemporaryDirectory(prefix="lx-double_") as folder:
            words = drawn_ribbon(rng, Path(folder))
            form = Line.of(words, Path(folder)).volume("v.nii").matrix()
            (Path(folder) / "v.nii").write_bytes(volume(rng.normal(size=(16, 16, 16)), form=form))
            look(Path(folder), words, None)
    if args.what == "units":
        most = max((min(u) for u in units), default=0.0)
        plane = max((p for p, aside in units if aside > 20), default=0.0)
        print(f"{pairs} pairs of a point and a triangle, {len(units)} seen otherwise; at most {most:.2g} units from the plane or the outline, {plane:.2g} from the plane away from the outline")  # fmt: skip
    else:
        print(f"{moved} vertices with other weights, {ties} proven ties, {refused} files refused")


if __name__ == "__main__":
    main()
