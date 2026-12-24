# SPDX-License-Identifier: Apache-2.0
"""Two of ``wb_command``'s commands written down from their specifications alone, as plainly as they stand there, in
double precision: does Workbench give the same on drawn lines (README.md)? What ``by_value.py`` asks of a vertex for the
other commands this asks of whole files: ``ADAP_BARY_AREA`` (``specs/wb-metric-resample.md``) and the signed distance
(``specs/wb-create-signed-distance-volume.md``)."""

import argparse
import heapq
from collections import Counter
from math import gcd

import numpy as np
from larmorx_validation import oracle_cache
from larmorx_validation.parity import workbench, workbench_ties, workbench_values
from larmorx_validation.parity.workbench_content import Gifti, Volume
from larmorx_validation.parity.workbench_ties import Line, Mesh, Ways, nearest, on_sphere


def resampled(line: Line) -> tuple[np.ndarray, np.ndarray]:
    """``-metric-resample ... ADAP_BARY_AREA``: the values, and which new vertices have weights."""
    values = line.gifti(line.params[0]).columns().astype(float)
    a, b = (Mesh(on_sphere(p), t) for p, t in (line.gifti(n).surface() for n in line.params[1:3]))
    if names := line.options.get("-area-surfs"):
        areas = [Ways(*line.gifti(n).surface()).areas for n in names]
    else:
        areas = [line.gifti(n).columns()[:, 0].astype(float) for n in line.options["-area-metrics"]]
    keep = np.ones(len(a.points), bool)
    if roi := line.options.get("-current-roi"):
        keep = line.gifti(roi[0]).columns()[:, 0] > 0
    forward = [a.near(p)[0] for p in b.points]
    share: list[dict[int, float]] = [{} for _ in forward]
    for c, p in enumerate(a.points):
        for n, w in b.near(p)[0].items():
            share[n][c] = w
    weights = [f if set(s) <= set(f) else s for f, s in zip(forward, share, strict=True)]
    weights = [{c: w * areas[1][n] for c, w in one.items()} for n, one in enumerate(weights)]
    given = np.zeros(len(a.points))
    for one in weights:
        for c, w in one.items():
            given[c] += w
    out, has = np.zeros((len(weights), values.shape[1])), np.zeros(len(weights), bool)
    for n, one in enumerate(weights):
        one = {c: w / given[c] * areas[0][c] if given[c] else 0.0 for c, w in one.items() if keep[c]}  # fmt: skip
        total = sum(one.values()) or 1.0
        if not one:
            continue
        has[n] = True
        if "-largest" in line.options:
            out[n] = values[max(sorted(one), key=one.__getitem__)]
        else:
            out[n] = sum(w * values[c] for c, w in one.items()) / total
    return out, has


class Distance:
    """``-create-signed-distance-volume`` with the windings that a ray counts."""

    def __init__(self, line: Line) -> None:
        o = line.options
        points, triangles = line.gifti(line.params[0]).surface()
        volume = line.volume(line.params[1])
        self.points = points.astype(float)
        self.t = self.points[triangles]
        self.form, self.dims = volume.matrix(), tuple(int(n) for n in volume.raw.shape[:3])
        self.exact, self.limit = (float(o.get(k, [d])[0]) for k, d in (("-exact-limit", "5"), ("-approx-limit", "20")))  # fmt: skip
        self.around = int(o.get("-approx-neighborhood", ["2"])[0])
        self.winding = o.get("-winding", ["EVEN_ODD"])[0]
        self.fill = float(o.get("-fill-value", ["0"])[0])
        self.values = np.full(self.dims, self.fill)
        self.final = np.zeros(self.dims, bool)
        self.asked = np.zeros(self.dims, bool)

    def at(self, voxel: tuple[int, ...]) -> float:
        """The signed distance of a voxel's middle."""
        p = self.form[:3, :3] @ voxel + self.form[:3, 3]
        d = nearest(p, self.t)[0].min()
        x, y, z = p
        count = 0
        for t in self.t:
            inside = False
            for (x1, y1, _), (x2, y2, _) in zip(t, np.roll(t, -1, 0), strict=True):
                if min(x1, x2) < x <= max(x1, x2):
                    inside ^= y1 + (y2 - y1) / (x2 - x1) * (x - x1) > y
            if inside:
                n = np.cross(t[1] - t[0], t[2] - t[0])
                if n[2] and t[0, 2] - (n[0] * (x - t[0, 0]) + n[1] * (y - t[0, 1])) / n[2] > z:
                    count += -1 if n[2] > 0 else 1
        within = {"EVEN_ODD": count % 2 == 1, "NEGATIVE": count < 0, "NONZERO": count != 0}
        return -d if within[self.winding] else d

    def ask(self, voxel: tuple[int, ...], limit: float) -> bool:
        """Works a voxel out; whether its distance counts."""
        self.asked[voxel] = True
        d = self.at(voxel)
        if abs(d) < limit:
            self.values[voxel], self.final[voxel] = d, True
        return self.final[voxel]

    def run(self) -> tuple[np.ndarray, np.ndarray]:
        """The values, WB-40's among them, and where they are final."""
        axes = self.form[:3, :3].T
        sizes = np.sqrt((axes**2).sum(1))
        across = [np.cross(axes[1], axes[2]), np.cross(axes[2], axes[0]), np.cross(axes[0], axes[1])]  # fmt: skip
        heights = [abs(a @ c) / np.sqrt((c**2).sum()) for a, c in zip(axes, across, strict=True)]
        ball = self.exact + sizes.min()
        # (the first index runs fastest)
        index = np.array(list(np.ndindex(*self.dims[::-1])))[:, ::-1]
        faces = [*np.eye(3, dtype=int), *-np.eye(3, dtype=int)]
        if 2.9 * np.prod(self.dims) > len(self.points) * ball**3 / np.prod(heights):
            most = max(self.exact, self.limit)
            middles = index @ self.form[:3, :3].T + self.form[:3, 3]
            close = [bool((((self.points - m) ** 2).sum(1) <= ball**2).any()) for m in middles]
            self.order = [v for v in map(tuple, index[close].tolist()) if self.ask(v, most) or True]
            for v in self.order:
                # (the list grows while it is gone through)
                if not self.final[v] or abs(self.values[v]) > self.exact:
                    continue
                for s in faces:
                    w = tuple(int(x) for x in np.add(v, s))
                    if self._inside(w) and not self.asked[w] and self.ask(w, most):
                        self.order.append(w)
        else:
            self.order = [v for v in map(tuple, index.tolist()) if self.ask(v, self.exact)]
            self.asked = self.final.copy()
        if self.limit > self.exact:
            some = [
                tuple(x - self.around for x in k) for k in np.ndindex(*[2 * self.around + 1] * 3)
            ]
            some = [k for k in some if gcd(gcd(abs(k[0]), abs(k[1])), abs(k[2])) == 1]
            self.steps = [(k, float(np.sqrt(((np.array(k) @ axes) ** 2).sum()))) for k in some]
            exact = self.final.copy()
            for sign in (1, -1):
                self._way(sign, exact, 1.01 * sizes.max(), faces)
        return self.values, self.final

    def _inside(self, v: tuple[int, ...]) -> bool:
        return all(0 <= x < n for x, n in zip(v, self.dims, strict=True))

    def _way(self, sign: int, exact: np.ndarray, short: float, faces: list[np.ndarray]) -> None:
        reached, waits = np.zeros(self.dims, bool), np.zeros(self.dims, bool)

        def around(v: tuple[int, ...], d: float) -> list[tuple[int, ...]]:
            # offers the sum of a value and a step to the voxels around; those that a short step puts on the way, and those
            # there that move up
            beside = []
            for s, length in self.steps:
                w = tuple(x + y for x, y in zip(v, s, strict=True))
                if not self._inside(w) or self.final[w]:
                    continue
                if abs(d + length) <= self.limit and (not reached[w] or d + length < self.values[w] * sign):  # fmt: skip
                    self.values[w], reached[w] = (d + length) * sign, True
                    if waits[w]:
                        beside.append(w)
                if length <= short and reached[w] and not waits[w]:
                    beside.append(w)
            return beside

        queue = []
        for v in self.order:
            if not exact[v] and not reached[v]:
                continue
            d = float(self.values[v] * sign)
            around(v, d)  # (nothing waits yet)
            faced = [tuple(int(x) for x in np.add(v, s)) for s in faces]
            if d > 0 and any(self._inside(w) and not self.asked[w] for w in faced):
                # (what it has at its turn is what it offers, though it may be offered less)
                queue.append((d, v, True))
        heapq.heapify(queue)
        done = np.zeros(self.dims, bool)
        while queue:
            d, v, listed = heapq.heappop(queue)
            if done[v] or (not listed and d > self.values[v] * sign):
                continue
            done[v] = self.final[v] = True
            for w in around(v, d):
                waits[w] = True
                heapq.heappush(queue, (float(self.values[w] * sign), w, False))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("metric-resample", "create-signed-distance-volume"))
    parser.add_argument("--lines", type=int, default=40)
    parser.add_argument("--seed", type=int, default=1)
    args = parser.parse_args()
    command = workbench.commands()[f"workbench-{args.command}"]
    oracle_cache.begin_case("from-spec")
    rng, how, worst, ties = np.random.default_rng(args.seed), Counter(), 0.0, 0
    for i in range(args.lines):
        drawn: list[str] = []
        at = workbench.Folder(lambda where, drawn=drawn: drawn.append(command.draw(rng, where)))
        try:
            words = [f"-{command.name}", *drawn[0].split()]
            line = Line.of(words, at.given)
            plain = "ADAP_BARY_AREA" in words if args.command == "metric-resample" else line.options.get("-winding") != ["NORMALS"] and not any("-nifti" in w for w in words)  # fmt: skip
            if not plain:
                continue
            (code, _, _, files), _ = at.run(words, "official")
            if code:
                how["Workbench stopped"] += 1
                continue
            (_, _, _, corrected), notices = at.run(words, "fix")
            strays = workbench.ids(notices) == ["WB-40"]
            if strays:
                how["with WB-40, as Workbench and corrected"] += 1
            elif workbench.ids(notices):
                # (the specification says what is right; a defect of Workbench's is not repeated here)
                files, _ = corrected, how.update(["with a defect of Workbench's, corrected"])
            if args.command == "metric-resample":
                b = Gifti.of(files[line.params[4]].raw)
                assert b is not None
                theirs = b.columns()
                mine, has = resampled(line)
                limits = workbench_values.within(theirs, workbench_values.SHARE["metric-resample"])
                far = workbench_values.beyond(mine, theirs, limits)
                choices = workbench_ties.resampled(line)
                for v, c in np.argwhere(far):
                    x, y = (z[v, c : c + 1].astype(float) for z in (mine, theirs))
                    far[v, c] = not workbench_ties.is_tie(choices(int(v), int(c), y), x, y, float(limits[c]))  # fmt: skip
                    ties += not far[v, c]
                    mine[v, c] = theirs[v, c]
                worst = max(worst, float(np.nanmax(np.abs(mine - theirs) / np.maximum(limits, 1e-30))))  # fmt: skip
                name, region = line.options.get("-valid-roi-out", [""])[0], has
                other = Gifti.of(files[name].raw).columns()[:, 0] > 0 if name else has
            else:
                volume = Volume.of(files[line.params[2]].raw)
                assert volume is not None
                theirs, distance = volume.values()[..., 0, 0], Distance(line)
                mine, region = distance.run()
                if workbench.ids(notices) and not strays:
                    mine = np.where(region, mine, distance.fill)
                far = workbench_values.beyond(mine, theirs, 1e-3)
                if strays:
                    right = Volume.of(corrected[line.params[2]].raw).values()[..., 0, 0]
                    far |= workbench_values.beyond(np.where(region, mine, distance.fill), right, 1e-3)  # fmt: skip
                worst = max(worst, float(np.abs(mine - theirs).max() / 1e-3))
                name = line.options.get("-roi-out", [""])[0]
                other = Volume.of(files[name].raw).raw[..., 0, 0] > 0 if name else region
            wrong, regions = int(far.sum()), int((region != other).sum())
            how["the same" if not wrong and not regions else "WRONG"] += 1
            if wrong or regions:
                print(f"[{i}] {wrong} of {far.size} numbers, {regions} of the region: {drawn[0]}"[:300])  # fmt: skip
        finally:
            at.close()
    print(
        args.command, dict(how), f"the largest difference {worst:.2g} of the threshold; {ties} ties"
    )


if __name__ == "__main__":
    main()
