# SPDX-License-Identifier: Apache-2.0
"""Whether an answer that is not Workbench's is as good as its answer: the proof of ties for judging a clean room of
``wb_command``'s commands (``workbench_values.py``). Open to clean-room implementers: it is written from the
specifications (``specs/wb-*.md``), in double precision and without regard to speed.

A **tie** is a place where Workbench's answer rests on a choice between things that are equal: two vertices equally
near, two slopes equally steep, two triangles equally near, a point on a face. For a vertex the functions here work
out the *choices*: the answers that such a choice can give, each with how far things that stand exactly on a border
may move it. Equal means within :data:`EQUAL`. An answer is proven when both it and Workbench's are among a vertex's
choices, and there is more than one."""

from __future__ import annotations

import subprocess
import tempfile
from collections.abc import Callable
from dataclasses import dataclass, field
from functools import cached_property
from itertools import pairwise
from pathlib import Path

import numpy as np

from larmorx_validation.parity import workbench_single
from larmorx_validation.parity.workbench_content import Gifti, Volume

#: Two distances (in mm) are equal when they differ by this; two slopes or weights, by this share.
EQUAL = 1e-5
#: Half the last place of single precision, as a share.
UNIT = 2.0**-24
GLOBAL = {"-disable-provenance": 0, "-logging": 1, "-simd": 1, "-nifti-output-datatype": 1, "-nifti-output-range": 2,
          "-cifti-output-datatype": 1, "-cifti-output-range": 2, "-cifti-read-memory": 0}  # fmt: skip
_AREAS = {"-area-surfs": 2, "-area-metrics": 2, "-bypass-sphere-check": 0}
#: Each command's options with the number of arguments they take.
OPTIONS: dict[str, dict[str, int]] = {
    "metric-mask": {"-column": 1},
    "metric-fill-holes": {"-corrected-areas": 1},
    "metric-remove-islands": {"-corrected-areas": 1},
    "metric-resample": {**_AREAS, "-current-roi": 1, "-valid-roi-out": 1, "-largest": 0},
    "surface-resample": _AREAS,
    "metric-dilate": {"-bad-vertex-roi": 1, "-match-maps": 0, "-data-roi": 1, "-column": 1, "-nearest": 0, "-linear": 0,
                      "-exponent": 1, "-corrected-areas": 1, "-legacy-cutoff": 0},
    "volume-to-surface-mapping": {"-trilinear": 0, "-enclosing": 0, "-cubic": 0, "-ribbon-constrained": 2, "-volume-roi": 1,
                                  "-weighted": 0, "-dilate-missing": 1, "-nearest": 0, "-voxel-subdiv": 1, "-thin-columns": 0,
                                  "-gaussian": 1, "-interpolate": 1, "-bad-vertices-out": 1, "-output-weights": 2,
                                  "-output-weights-text": 1, "-myelin-style": 3, "-legacy-bug": 0, "-subvol-select": 1},
    "create-signed-distance-volume": {"-roi-out": 1, "-fill-value": 1, "-exact-limit": 1, "-approx-limit": 1,
                                      "-approx-neighborhood": 1, "-winding": 1},
    "surface-affine-regression": {},
    "surface-apply-affine": {"-flirt": 2},
    "surface-apply-warpfield": {"-fnirt": 1},
    "surface-modify-sphere": {"-recenter": 0},
    "surface-sphere-project-unproject": {},
}  # fmt: skip


@dataclass
class Line:
    """A command line taken apart, and the folder it runs in."""

    command: str
    at: Path
    params: list[str] = field(default_factory=list)
    options: dict[str, list[str]] = field(default_factory=dict)

    @classmethod
    def of(cls, words: list[str], at: Path) -> Line:
        """The line ``words`` (``<DIR>``: the folder)."""
        words = [w.replace("<DIR>/", "") for w in words]
        takes = {}
        line = cls("", at)
        while words:
            w = words.pop(0)
            name = "-" + w[1:] if w[:1] in "\u2010\u2011\u2012\u2013\u2014\u2015\u2212" else w
            if name in GLOBAL or name in takes:
                n = GLOBAL.get(name, takes.get(name, 0))
                line.options[name] = [words.pop(0) for _ in range(min(n, len(words)))]
            elif not line.command and name[1:] in OPTIONS:
                line.command, takes = name[1:], OPTIONS[name[1:]]
            else:
                line.params.append(w)
        return line

    def words(self, *without: str, **more: list[str]) -> list[str]:
        """The line again, without some options and with others (``roi_out=["x"]`` for ``-roi-out x``)."""
        found = [f"-{self.command}", *self.params]
        # (behind an option of the command itself no option of -ribbon-constrained may follow)
        for name, args in sorted(self.options.items(), key=lambda o: o[0] != "-subvol-select"):
            if name not in without:
                found += [name, *args]
        for name, args in more.items():
            found += ["-" + name.replace("_", "-"), *args]
        return found

    def gifti(self, name: str) -> Gifti:
        """An input file."""
        found = Gifti.of((self.at / name).read_bytes())
        if found is None:
            raise ValueError(f"{name} is no GIFTI file")
        return found

    def volume(self, name: str) -> Volume:
        """An input volume."""
        found = Volume.of((self.at / name).read_bytes())
        if found is None:
            raise ValueError(f"{name} is no volume")
        return found

    def ask(self, words: list[str], files: dict[str, bytes] | None = None) -> dict[str, bytes]:
        """What the official program writes for another line on the same files (and ``files``)."""
        from larmorx_validation.parity import workbench

        found = workbench.official()
        assert found is not None
        with tempfile.TemporaryDirectory(prefix="lx-workbench-ask_") as folder:
            at = Path(folder)
            for p in self.at.iterdir():
                (at / p.name).symlink_to(p.resolve())
            for name, content in (files or {}).items():
                (at / name).write_bytes(content)
            before = {p.name for p in at.iterdir()}
            subprocess.run([str(found[0]), *words], env=found[1], cwd=at, capture_output=True, check=True, timeout=600)  # fmt: skip
            return {p.name: p.read_bytes() for p in at.iterdir() if p.name not in before}


@dataclass
class Choice:
    """An answer at a vertex: a value (or a place), and how far it may move by things exactly on a border."""

    value: np.ndarray
    slack: float = 0.0


Choices = Callable[[int, int, np.ndarray], list[Choice]]


def is_tie(choices: list[Choice], mine: np.ndarray, theirs: np.ndarray, limit: float) -> bool:
    """Whether both answers are among the choices, and there is a choice at all."""

    def among(x: np.ndarray) -> bool:
        with np.errstate(all="ignore"):
            near = [(c.value == x) | (np.abs(c.value - x) <= c.slack + limit) | ((c.value != c.value) & (x != x)) for c in choices]  # fmt: skip
        return any(bool(n.all()) for n in near)

    several = any(c.slack > 0 or bool((c.value != choices[0].value).any()) for c in choices)
    return several and among(mine) and among(theirs)


# ---- places on a surface -----------------------------------------------------------------------


def corners(points: np.ndarray, triangles: np.ndarray) -> np.ndarray:
    """Each triangle's three places, in double precision."""
    return points.astype(float)[triangles]


def nearest(p: np.ndarray, t: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """The distance of a point to each triangle, and the weights of the triangle's corners at its nearest place."""
    m = len(t)
    best, weights = np.full(m, np.inf), np.zeros((m, 3))

    def offer(w: np.ndarray, where: np.ndarray) -> None:
        d = np.sqrt((((w[:, :, None] * t).sum(1) - p) ** 2).sum(1))
        better = where & (d < best)
        best[better], weights[better] = d[better], w[better]

    everywhere = np.ones(m, bool)
    for i, j in ((0, 1), (1, 2), (2, 0)):
        edge = t[:, j] - t[:, i]
        length = (edge**2).sum(1)
        along = np.clip(np.divide(((p - t[:, i]) * edge).sum(1), length, out=np.zeros(m), where=length > 0), 0, 1)  # fmt: skip
        w = np.zeros((m, 3))
        w[:, i], w[:, j] = 1 - along, along
        offer(w, everywhere)
    a, b = t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]
    normal = np.cross(a, b)
    size = (normal**2).sum(1)
    flat = size > 1e-24 * np.maximum((a**2).sum(1), (b**2).sum(1)) ** 2
    q = p - t[:, 0]
    with np.errstate(all="ignore"):
        v = (np.cross(q, b) * normal).sum(1) / size
        u = (np.cross(a, q) * normal).sum(1) / size
    w = np.stack([1 - v - u, v, u], 1)
    offer(np.where(flat[:, None], w, 0), flat & (np.nan_to_num(w, nan=-1) >= 0).all(1))
    return best, weights


class Mesh:
    """A surface asked for the triangles nearest to points."""

    def __init__(self, points: np.ndarray, triangles: np.ndarray) -> None:
        self.points, self.triangles = points, triangles
        self.corners = corners(points, triangles)
        self.middles = self.corners.mean(1)
        self.sizes = np.sqrt(((self.corners - self.middles[:, None]) ** 2).sum(2)).max(1)

    @cached_property
    def mean_side(self) -> float:
        """The triangles' sides' mean length."""
        t = self.corners
        return float(np.mean([np.sqrt(((t[:, i] - t[:, j]) ** 2).sum(1)).mean() for i, j in ((0, 1), (1, 2), (2, 0))]))  # fmt: skip

    @cached_property
    def reaching(self) -> tuple[np.ndarray, workbench_single.Triangles] | None:
        """The triangles whose corners lie on one line and that the original takes for a half-line or a half-plane (WB-11,
        WB-25), as single precision sees them."""
        t = self.corners
        a, b, c = t[:, 1] - t[:, 0], t[:, 2] - t[:, 0], t[:, 2] - t[:, 1]
        longest = np.max([(s**2).sum(1) for s in (a, b, c)], 0)
        thin = np.flatnonzero((np.cross(a, b) ** 2).sum(1) <= 1e-12 * longest**2)
        if not len(thin):
            return None
        with np.errstate(all="ignore"):
            single = workbench_single.Triangles(self.points, self.triangles[thin])
        return (thin, single) if not single.flat.all() else None

    def _beyond(self, p: np.ndarray) -> list[tuple[float, dict[int, float]]]:
        """The places of :attr:`reaching` triangles inside which the original finds a point, with their distances."""
        if self.reaching is None:
            return []
        numbers, single = self.reaching
        with np.errstate(all="ignore"):
            far, places, on = single.nearest(p.astype(np.float32))
            some = np.flatnonzero((on == workbench_single.INSIDE) & ~np.isnan(far))
            return [(float(far[k]), {int(v): float(w) for v, w in zip(self.triangles[numbers[k]], single.shares(k, places[k], on[k]), strict=True) if w != 0}) for k in some]  # fmt: skip

    def near(self, p: np.ndarray) -> list[dict[int, float]]:
        """The weights of the vertices at a point's nearest place, for each triangle that is as near. (Where only
        ``reproduce`` differs from the default: a half-line counts beside the triangles that are as near.)"""
        p = p.astype(float)
        away = np.sqrt(((self.middles - p) ** 2).sum(1))
        if not np.isfinite(away).any():
            return []
        # (no triangle farther than the nearest middle, less its own size, can be as near)
        some = np.flatnonzero(away - self.sizes <= np.nanmin(away) + EQUAL)
        distance, weights = nearest(p, self.corners[some])
        beyond = self._beyond(p)
        least = min([float(np.nanmin(distance)), *(far for far, _ in beyond)]) + EQUAL
        found = [{int(v): float(w) for v, w in zip(self.triangles[some[k]], weights[k], strict=True) if w > 0} for k in np.flatnonzero(distance <= least)]  # fmt: skip
        return found + [w for far, w in beyond if far <= least]

    def places(self, p: np.ndarray) -> list[dict[int, float]]:
        """:meth:`near` without the triangles whose nearest place is one already there."""
        found: list[dict[int, float]] = []
        for one in self.near(p):
            if all(_apart(one, other) for other in found):
                found.append(one)
        return found


def _apart(a: dict[int, float], b: dict[int, float]) -> bool:
    return not all(abs(a.get(v, 0) - b.get(v, 0)) <= 1e-7 for v in {*a, *b})


def on_sphere(points: np.ndarray, *, once: bool = False) -> np.ndarray:
    """Vertices brought to a distance of 100 from the origin; ``once``: by one factor, as the resampling commands do."""
    p = points.astype(np.float32)
    length = np.sqrt(workbench_single.dot(p, p))[:, None]
    return p * (np.float32(100) / length) if once else p / length * np.float32(100)


def at_places(mesh: Mesh, p: np.ndarray, value: Callable[[dict[int, float]], np.ndarray]) -> list[Choice]:  # fmt: skip
    """The values at a point's nearest places on a surface, each with how far it moves when the point does by
    :data:`EQUAL` along an axis: next to nothing, but on a sliver, whose weights rest on its height."""
    found = [value(w) for w in mesh.places(p)]
    moved = [value(w) for d in (*np.eye(3), *-np.eye(3)) for w in mesh.places(p + EQUAL * d)]
    choices = []
    for v in found:
        near = [x for m in moved if (x := np.abs(m - v).max()) == x] or [0.0]
        # (the same place moved, not another one)
        choices.append(Choice(v, float(max((x for x in near if x < 100 * min(near) + 1e-9), default=0))))  # fmt: skip
    return choices


def projected(line: Line) -> Choices:
    """``-surface-sphere-project-unproject``: the triangles of *project-to* nearest to a vertex."""
    sphere, to, back = (line.gifti(n).surface() for n in line.params[:3])
    p, onto, places = on_sphere(sphere[0]), Mesh(on_sphere(to[0]), to[1]), on_sphere(back[0]).astype(float)  # fmt: skip

    def place(w: dict[int, float]) -> np.ndarray:
        q = sum(x * places[k] for k, x in w.items())
        return q / np.sqrt((q**2).sum()) * 100

    return lambda v, c, theirs: at_places(onto, p[v].astype(float), place)


def resampled(line: Line) -> Choices:
    """``-surface-resample`` and ``-metric-resample``: the triangles nearest to a vertex, and equal weights."""
    source, current, new = line.gifti(line.params[0]), *(line.gifti(n).surface() for n in line.params[1:3])  # fmt: skip
    values = (source.columns() if line.command == "metric-resample" else source.surface()[0]).astype(float)  # fmt: skip
    keep = np.ones(len(values), bool)
    if roi := line.options.get("-current-roi"):
        keep = line.gifti(roi[0]).columns()[:, 0] > 0
    round_ = "-bypass-sphere-check" not in line.options
    a, b = (Mesh(on_sphere(s[0], once=True) if round_ else s[0], s[1]) for s in (current, new))
    reach = 2 * max(a.mean_side, b.mean_side)
    largest = "-largest" in line.options

    def column(row: np.ndarray, c: int) -> np.ndarray:
        return row if c < 0 else row[c : c + 1]

    def mean(w: dict[int, float]) -> np.ndarray:
        kept = {k: x for k, x in w.items() if keep[k]}
        total = sum(kept.values()) or 1.0
        return sum((x * values[k] for k, x in kept.items()), np.zeros(values.shape[1])) / total

    def direct(v: int, c: int, _: np.ndarray) -> list[Choice]:
        p = b.points[v].astype(float)
        if not largest:
            return at_places(a, p, lambda w: column(mean(w), c))
        found = []
        for w in a.places(p):
            kept = {k: x for k, x in w.items() if keep[k]}
            most = max(kept.values(), default=0) * (1 - EQUAL)
            found += [Choice(column(values[k], c)) for k, x in kept.items() if x >= most]
            found += [] if kept else [Choice(column(np.zeros(values.shape[1]), c))]
        return found

    def around(v: int) -> np.ndarray:
        return np.flatnonzero(((a.points - b.points[v]) ** 2).sum(1) <= reach**2)

    def weights_of(v: int, vertices: list[int]) -> np.ndarray:
        """The weights Workbench gives some vertices at a new one: its answers for metrics that are 1 there."""
        from larmorx_validation.parity.workbench_files import array, gifti

        ones = [array((np.arange(len(values)) == k).astype(float)) for k in vertices]
        ask = Line("metric-resample", line.at, ["asked.func.gii", *line.params[1:4], "answer.func.gii"], line.options)  # fmt: skip
        answer = ask.ask(ask.words("-largest", "-valid-roi-out"), {"asked.func.gii": gifti(*ones).encode()})  # fmt: skip
        found = Gifti.of(answer["answer.func.gii"])
        assert found is not None
        return found.columns()[v]

    def shared(v: int, c: int, theirs: np.ndarray) -> list[Choice]:
        # a vertex is resampled from its nearest triangle's data or, when others share theirs with it, from those, and
        # each data vertex gives its whole area away: a vertex of either mesh that stands as near to two triangles of
        # the other one decides that one way or the other, for its neighbours too. Any answer is a mean (with -largest,
        # one) of the vertex's own data
        ones = [{*w} for w in a.near(b.points[v])]
        own, either = set().union(*ones), any(w != ones[0] for w in ones)
        near = around(v)
        for k in near:
            ones = [{*w} for w in b.near(a.points[k])]
            either |= any(w != ones[0] for w in ones)
            if any(v in w for w in ones):
                own.add(int(k))
        for k in np.flatnonzero(((b.points - b.points[v]) ** 2).sum(1) <= reach**2):
            ones = [{*w} for w in a.near(b.points[k])]
            either |= any(w != ones[0] for w in ones)
        # (with a region one of the ways may leave the vertex without data)
        none = [np.zeros(values.shape[1])] if any(not keep[k] for k in own) else []
        own = [k for k in own if keep[k]]
        if largest:
            if not own:
                return [Choice(np.zeros(1))]
            if either or not (x := weights_of(v, near.tolist())).max(initial=0) > 0:
                # (weights that an area made 0 are equal)
                return [Choice(column(x, c)) for x in [*values[own], *none]]
            return [Choice(column(values[k], c)) for k in near[x >= x.max() * (1 - EQUAL)]]
        if not either or not own:
            return []
        data = np.array([*values[own], *none])
        low, high = data.min(0), data.max(0)
        return [Choice(column((low + high) / 2, c), float(column((high - low) / 2, c).max()))]

    return shared if line.params[3] == "ADAP_BARY_AREA" else direct


# ---- ways along a surface ----------------------------------------------------------------------


@dataclass
class Ways:
    """The steps along a surface (``specs/wb-metric-dilate.md`` §3)."""

    points: np.ndarray
    triangles: np.ndarray
    given: np.ndarray | None = None
    _neighbours: dict[int, list[int]] = field(default_factory=dict)

    @cached_property
    def areas(self) -> np.ndarray:
        """The vertices' areas: a third of each triangle around."""
        t = corners(self.points, self.triangles)
        size = np.sqrt((np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]) ** 2).sum(1)) / 6
        return np.bincount(self.triangles.ravel(), np.repeat(size, 3), len(self.points))

    @cached_property
    def edges(self) -> tuple[np.ndarray, np.ndarray]:
        """The edges, and the vertices opposite each one's first two triangles (-1: none)."""
        t = self.triangles
        ends = np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1)
        far = np.concatenate([t[:, 2], t[:, 0], t[:, 1]])
        number = np.tile(np.arange(len(t)), 3)
        order = np.lexsort((number, ends[:, 1], ends[:, 0]))
        ends, far = ends[order], far[order]
        first = np.flatnonzero(np.r_[True, (ends[1:] != ends[:-1]).any(1)])
        second = np.minimum(first + 1, len(ends) - 1)
        shared = (second > first) & (ends[second] == ends[first]).all(1)
        return ends[first], np.stack([far[first], np.where(shared, far[second], -1)], 1)

    @cached_property
    def mean_edge(self) -> float:
        """The edges' mean length, of those that have one."""
        p, (e, _) = self.points.astype(float), self.edges
        length = np.sqrt(((p[e[:, 0]] - p[e[:, 1]]) ** 2).sum(1))
        return float(length[np.isfinite(length)].mean())

    @cached_property
    def _all(self) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
        """The steps that have a length: their two ends, their lengths, and whether each is an edge."""
        ends, sizes = self._ends, self._lengths
        ok = np.isfinite(sizes) & (ends[:, 0] != ends[:, 1])
        return ends[ok], sizes[ok], np.arange(len(ok))[ok] < len(self.edges[0])

    @property
    def _ends(self) -> np.ndarray:
        return self._steps[0]

    @property
    def _lengths(self) -> np.ndarray:
        return self._steps[1]

    @cached_property
    def _steps(self) -> tuple[np.ndarray, np.ndarray]:
        """The steps, over the edges and then across them: their two ends and their lengths."""
        p, (e, far) = self.points.astype(float), self.edges
        a, b = p[e[:, 0]], p[e[:, 1]]
        length = np.sqrt(((b - a) ** 2).sum(1))
        two = (far[:, 1] >= 0) & (length > 0)
        x, y = [], []
        for side in (0, 1):
            q = p[far[two, side]] - a[two]
            along = (q * (b - a)[two]).sum(1) / length[two]
            x.append(along)
            y.append(np.sqrt(np.maximum((q**2).sum(1) - along**2, 0)))
        with np.errstate(all="ignore"):
            at = x[0] + (x[1] - x[0]) * y[0] / (y[0] + y[1])
        crosses = (at > 0) & (at < length[two])
        rows = np.concatenate([e[:, 0], far[two, 0][crosses]])
        columns = np.concatenate([e[:, 1], far[two, 1][crosses]])
        sizes = np.concatenate([length, np.hypot(x[0] - x[1], y[0] + y[1])[crosses]])
        if self.given is not None:
            own, other = np.sqrt(self.areas), np.sqrt(self.given.astype(float))
            with np.errstate(all="ignore"):
                sizes = sizes * (other[rows] + other[columns]) / (own[rows] + own[columns])
        return np.stack([rows, columns], 1), sizes

    @cached_property
    def steps(self):
        """The steps as a sparse matrix of lengths."""
        ends, sizes, _ = self._all
        return _joined(ends, sizes, len(self.points))

    def distances(self, v: int, limit: float = np.inf) -> np.ndarray:
        """The distance of a vertex to every other one (infinite beyond ``limit``)."""
        from scipy.sparse.csgraph import dijkstra

        return dijkstra(self.steps, indices=v, limit=limit)

    def neighbours(self, v: int) -> list[int]:
        """The vertices an edge joins to ``v``: those with a lower number, then the others as its triangles name them."""
        if v not in self._neighbours:
            around = self.triangles[(self.triangles == v).any(1)]
            named = [int(w) for t in around for w in np.roll(t, -int(np.flatnonzero(t == v)[0]))[1:]]  # fmt: skip
            self._neighbours[v] = sorted({w for w in named if w < v}) + [w for w in dict.fromkeys(named) if w > v]  # fmt: skip
        return self._neighbours[v]

    @cached_property
    def lost(self) -> bool:
        """Whether an edge has no length (WB-27)."""
        return bool(np.isnan(self._lengths[: len(self.edges[0])]).any())

    def edge_distances(self, v: int) -> np.ndarray:
        """The distances of a vertex's neighbours along the surface: none to one whose edge has no length."""
        found = self.distances(v)
        with np.errstate(all="ignore"):
            for a, b in ((0, 1), (1, 0)):
                e = self.edges[0]
                at = np.flatnonzero((e[:, a] == v) & np.isnan(self._lengths[: len(e)]))
                found[e[at, b]] = np.nan
        return found

    def _by_the_list(self, v: int, end: int) -> list[int]:
        """The vertices between two of them when no cost has a number (WB-27)."""
        waits, before = [v], {v: -1}
        while waits:
            at, last = waits[0], waits.pop()
            if waits:
                waits[0] = last
            if at == end:
                break
            for w in self.neighbours(at):
                if w not in before:
                    before[w] = at
                    waits.append(w)
        way, at = [], before.get(end, -1)
        while at not in (-1, v):
            way.append(at)
            at = before[at]
        return way

    def hidden(self, v: int, ends: np.ndarray, good: np.ndarray, reach: float) -> tuple[np.ndarray, np.ndarray]:  # fmt: skip
        """For each of some good vertices whether the way to it from ``v`` along the straight line passes another good
        one: for certain not, and perhaps not (the ways with and without one cost the same, within :data:`EQUAL`)."""
        from scipy.sparse.csgraph import dijkstra

        if self.lost:
            open_ = np.array([not any(good[w] for w in self._by_the_list(v, int(k))) for k in ends], bool)  # fmt: skip
            return open_, open_.copy()
        two, sizes, is_edge = self._all
        two, sizes, p = two[is_edge], sizes[is_edge], self.points.astype(float)
        # (an infinite one leaves only the lengths)
        mean = float(self._lengths[: len(self.edges[0])].mean())
        # (a way that costs no more than the direct ones stays near: these vertices are enough)
        near = np.isfinite(self.distances(v, 3 * reach + 2 * float(sizes.mean())))
        kept = near[two].all(1)
        number = np.cumsum(near) - 1
        two, sizes, p, inside = number[two[kept]], sizes[kept], p[near], good[near]
        start = int(number[v])
        sure, perhaps = np.zeros(len(ends), bool), np.zeros(len(ends), bool)
        for k, end in enumerate(number[ends]):
            along = p[end] - p[start]
            length = (along**2).sum()
            with np.errstate(all="ignore"):
                at = np.clip(np.nan_to_num((p - p[start]) @ along / length), 0, 1)
            off = np.sqrt(((p - p[start] - at[:, None] * along) ** 2).sum(1))
            costs = sizes * (1 + (off[two[:, 0]] + off[two[:, 1]]) / (2 * mean))
            good_ones = np.flatnonzero(inside & (np.arange(len(p)) != end) & (np.arange(len(p)) != start))  # fmt: skip
            clear = np.ones(len(p), bool)
            clear[good_ones] = False
            both = clear[two].all(1)
            without = dijkstra(_joined(two[both], costs[both], len(p)), indices=start)[end]
            there, back = dijkstra(_joined(two, costs, len(p)), indices=[start, end])
            over = (there + back)[good_ones].min(initial=np.inf)
            sure[k] = without < over - EQUAL or not np.isfinite(min(without, over))
            perhaps[k] = without <= over + EQUAL
        return sure, perhaps


def _joined(ends: np.ndarray, sizes: np.ndarray, n: int):
    """Steps between vertices as a sparse matrix, of several between two the shortest."""
    from scipy.sparse import csr_matrix

    ends = np.sort(ends, 1)
    order = np.lexsort((sizes, ends[:, 1], ends[:, 0]))
    ends, sizes = ends[order], np.maximum(sizes[order], 1e-30)
    first = np.r_[True, (ends[1:] != ends[:-1]).any(1)] if len(ends) else np.zeros(0, bool)
    half = csr_matrix((sizes[first], (ends[first, 0], ends[first, 1])), (n, n))
    return half + half.T


@dataclass
class Dilation:
    """The choices of ``-metric-dilate``: which vertices are equally near, equally steep or at the end of the reach."""

    ways: Ways
    values: np.ndarray
    bad: np.ndarray
    good: np.ndarray
    distance: float
    method: str = ""
    exponent: float = 6.0
    legacy: bool = False
    _good: np.ndarray = field(default_factory=lambda: np.zeros(0, bool))

    def choices(self, v: int, c: int, theirs: np.ndarray) -> list[Choice]:
        """The answers for column ``c`` of vertex ``v``."""
        good, bad = (w[:, min(c, w.shape[1] - 1)] for w in (self.good, self.bad))
        self._good = good
        x = self.values[:, c].astype(float)
        if not bad[v]:
            return [Choice(x[v : v + 1])]
        d = self.ways.distances(v, self._most + 1 if np.isfinite(self.distance) else np.inf)
        d = np.where(good, d, np.inf)
        found: list[Choice] = []
        if d.min(initial=np.inf) <= self.distance + EQUAL:
            found += self._by_method(v, d, x, float(d.min()))
        if not d.min(initial=np.inf) <= self.distance - EQUAL:
            near = [w for w in self.ways.neighbours(v) if good[w]]
            beside = self.ways.edge_distances(v)
            if not near:
                found.append(Choice(np.zeros(1)))
            elif np.isnan(beside[near[0]]):
                found += self._without_a_distance(near[0], d, x)
            else:
                around = np.full(len(d), np.inf)
                around[near] = np.where(np.isnan(beside[near]), np.inf, beside[near])
                near_only = np.where(np.isfinite(d), d, around)
                found += self._by_method(v, near_only, x, float(around.min()))
        return found

    def _without_a_distance(self, w: int, d: np.ndarray, x: np.ndarray) -> list[Choice]:
        """The answer when the nearest good vertex is a neighbour whose edge has no length."""
        if self.method:
            return [Choice(x[w : w + 1])]
        if self.legacy or np.isfinite(self._ratio):
            return [Choice(np.zeros(1))]
        area = self.ways.areas if self.ways.given is None else self.ways.given.astype(float)
        inside = d <= self._most
        total = area[inside].sum()
        return [Choice(np.array([float((area * x)[inside].sum() / total) if total else 0.0]))]

    def _by_method(self, v: int, d: np.ndarray, x: np.ndarray, least: float) -> list[Choice]:
        """The answers when the nearest good vertex is ``least`` away."""
        first = [Choice(x[k : k + 1]) for k in np.flatnonzero(d <= least + EQUAL)]
        if self.method == "-nearest":
            return first
        if self.method == "-linear":
            return self._between(v, d, x) or first
        reach = self._reach(least)
        area = self.ways.areas if self.ways.given is None else self.ways.given.astype(float)
        inside, border = d <= reach + EQUAL, np.abs(d - reach) <= EQUAL
        ratio = d[inside] / least if least > 0 else np.zeros(inside.sum())
        x, area = x[inside], area[inside]
        with np.errstate(all="ignore"):
            # (a ratio of distances is known to a few last places of single precision, which a large exponent shows; none
            # is below the nearest one's)
            w, *ends = (area / np.maximum(r, 0.9) ** self.exponent for r in (ratio, np.where(ratio > 1, np.maximum(ratio * (1 - 8 * UNIT), 1), ratio), np.where(ratio > 1, ratio * (1 + 8 * UNIT), ratio)))  # fmt: skip
            total = w.sum()
            if total == 0:
                return [Choice(np.zeros(1))]
            # (each product in single precision, which the largest values exceed)
            value = float((x.astype(np.float32) * w.astype(np.float32)).astype(float).sum() / total)
        low, high = np.minimum(*ends), np.maximum(*ends)
        low, high = (np.where(border[inside], f(0, w), w) for f, w in ((np.minimum, low), (np.maximum, high)))  # fmt: skip
        if not np.isfinite(x).all() or not np.isfinite(high).all() or (low == high).all():
            return [Choice(np.array([value]))]
        least_mean, most_mean = span(x, low, high)
        return [Choice(np.array([value]), max(value - least_mean, most_mean - value, 0.0))]

    def _between(self, v: int, d: np.ndarray, x: np.ndarray) -> list[Choice]:
        """``-linear``: between the two vertices with the steepest slope, of those that no good one hides."""
        some = np.flatnonzero(d <= self.distance + EQUAL)
        some = some[np.argsort(d[some], kind="stable")]
        if not len(some):
            return []
        sure, perhaps = self.ways.hidden(v, some, self._good, float(d[some].max()))
        sure &= d[some] <= self.distance - EQUAL
        some, sure = some[perhaps], sure[perhaps]
        value = x[some].astype(np.float32)
        # (a way over steps without a length is 0)
        far = np.where(d[some] < 1e-20, 0, d[some]).astype(np.float32)
        with np.errstate(all="ignore"):
            slope = np.abs(value[:, None].astype(float) - value) / (far[:, None].astype(float) + far)  # fmt: skip
            # (from the vertex of the row, to that of the column)
            between = value[:, None] + (value - value[:, None]) * far[:, None] / (far[:, None] + far)  # fmt: skip
        # a pair counts when it can be the steepest: steeper than those of the vertices that are there for certain, and
        # than what these make with its own two
        height = np.where(np.isnan(slope), -1, slope)
        np.fill_diagonal(height, -1)
        beside = np.where(sure, height, -1).max(1, initial=-1)
        certain = beside[sure].max(initial=-1)
        most = np.maximum(np.maximum(beside[:, None], beside), max(certain, 0))
        steep = (height >= 0) & (height >= most * (1 - EQUAL))
        if (certain == np.inf) or np.isinf(height[steep]).any():
            # of infinite slopes the first one counts: by the nearer vertex, then by the other
            infinite = np.isinf(height)
            first = np.where(infinite & sure, far, np.inf).min(1, initial=np.inf)
            nearer = np.minimum(first, far)[sure & np.isfinite(first)].min(initial=np.inf)
            low, high = np.minimum(far[:, None], far), np.maximum(far[:, None], far)
            of_low = np.where(far[:, None] <= far, first[:, None], first)
            of_high = np.where(far[:, None] <= far, first, first[:, None])
            later = (nearer < low - EQUAL) | (of_low < high - EQUAL) | (of_high < low - EQUAL)
            steep &= ~(infinite & later)
        # (from the nearer vertex to the other: either way round where they are as near, which only an infinite value shows)
        steep &= far[:, None] <= far + EQUAL
        found = [Choice(np.array([v], float)) for v in np.unique(between[steep], equal_nan=True)]
        # with fewer than two vertices, or none that differ: the nearest one's value
        if sure.sum() < 2 or certain < 0:
            found += [Choice(x[k : k + 1]) for k in np.flatnonzero(d <= d.min() + EQUAL)]
        return found

    @property
    def _most(self) -> float:
        return max(2 * self.distance, 2 * self.ways.mean_edge) if np.isfinite(self.distance) else self.distance  # fmt: skip

    @property
    def _ratio(self) -> float:
        """How far beyond the nearest one a mean reaches: infinite where only its upper end counts."""
        with np.errstate(all="ignore"):
            ratio = np.power(49.0, 1 / np.float64(self.exponent - 2)) if self.exponent > 2 else np.inf  # fmt: skip
        return np.inf if ratio >= 100 else max(float(ratio), 1.1)

    def _reach(self, d: float) -> float:
        if self.legacy:
            with np.errstate(all="ignore"):
                ratio = np.power(10.0, 1 / np.float64(self.exponent))
            return d * (1.5 if not 1 <= ratio <= 1.5 else max(ratio, 1.1))
        if self._ratio == np.inf:
            return self._most
        end = np.inf if np.isnan(self._most) else self._most
        return max(min(self._ratio * d, end), 1.5 * self.ways.mean_edge)


def dilated(line: Line) -> Choices:
    """``-metric-dilate``."""
    metric = line.gifti(line.params[0])
    points, triangles = line.gifti(line.params[1]).surface()
    option = line.options.get
    values = metric.columns()
    column = metric.column(option("-column", [""])[0]) if option("-column") else -1
    bad = values == 0
    if roi := option("-bad-vertex-roi"):
        maps = line.gifti(roi[0]).columns() > 0
        bad = maps if "-match-maps" in line.options else maps[:, :1]
    good = ~bad
    if roi := option("-data-roi"):
        good &= line.gifti(roi[0]).columns()[:, :1] > 0
    areas = line.gifti(option("-corrected-areas", [""])[0]).columns()[:, 0] if option("-corrected-areas") else None  # fmt: skip
    if column >= 0:
        values, bad, good = (w[:, column : column + 1] if w.shape[1] > 1 else w for w in (values, bad, good))  # fmt: skip
    method = next((m for m in ("-nearest", "-linear") if m in line.options), "")
    exponent = float(option("-exponent", ["6"])[0])
    return Dilation(Ways(points, triangles, areas), values, bad, good, float(line.params[2]), method, exponent, "-legacy-cutoff" in line.options).choices  # fmt: skip


# ---- voxels around a vertex --------------------------------------------------------------------


@dataclass
class Column:
    """The voxels of a vertex's polyhedron: their indices, how many of their points are inside for certain (a half one
    counts a half), and how many stand on a face, so that rounding decides about them."""

    voxels: np.ndarray
    inside: np.ndarray
    on_face: np.ndarray


@dataclass
class Ribbon:
    """``-ribbon-constrained``'s polyhedra (``specs/wb-volume-to-surface-mapping.md`` §4)."""

    line: Line

    def __post_init__(self) -> None:
        o = self.line.options
        self.inner, self.triangles = self.line.gifti(o["-ribbon-constrained"][0]).surface()
        self.outer = self.line.gifti(o["-ribbon-constrained"][1]).surface()[0]
        self.volume = self.line.volume(self.line.params[0])
        self.values = self.volume.values()
        self.form = self.volume.matrix()
        self.n = int(o.get("-voxel-subdiv", ["3"])[0])
        self.roi = self.line.volume(o["-volume-roi"][0]).values()[:, :, :, 0, 0] if "-volume-roi" in o else None  # fmt: skip
        self._last: tuple[int, Column] | None = None

    def _faces(self, v: int) -> tuple[np.ndarray, list[np.ndarray]]:
        """The caps' triangles, and each side face's two cuts, two triangles each."""
        caps, sides = [], []
        for tri in self.triangles[(self.triangles == v).any(1)]:
            k = int(np.flatnonzero(tri == v)[0])
            p, a, b = tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]
            rims = []
            for s in (self.inner.astype(float), self.outer.astype(float)):
                if "-thin-columns" in self.line.options:
                    rim = [(s[p] + s[a]) / 2, (s[p] + s[a] + s[b]) / 3, (s[p] + s[b]) / 2]
                else:
                    rim = [s[a], s[b]]
                caps += [[s[p], q, r] for q, r in pairwise(rim)]
                rims.append(rim)
            for i in range(len(rims[0]) - 1):
                q, r, t, u = rims[0][i], rims[0][i + 1], rims[1][i + 1], rims[1][i]
                sides.append(np.array([[[q, r, t], [q, t, u]], [[q, r, u], [r, t, u]]]))
        return np.array(caps), sides

    def column(self, v: int) -> Column:
        """The voxels of vertex ``v`` that the region lets in."""
        if self._last is None or self._last[0] != v:
            self._last = v, self._column(v)
        return self._last[1]

    def _column(self, v: int) -> Column:
        around = np.unique(self.triangles[(self.triangles == v).any(1)])
        places = np.concatenate([[self.inner[v], self.outer[v]], self.inner[around], self.outer[around]]).astype(float)  # fmt: skip
        back = np.linalg.inv(self.form)
        index = places @ back[:3, :3].T + back[:3, 3]
        # (whether a voxel that the box just reaches is in it, single precision decides; it shows where the solid is open)
        eps = 8 * UNIT * (np.abs(places) @ np.abs(back[:3, :3]).T + np.abs(back[:3, 3])).max(0)
        first, last = index.min(0) - 0.5, index.max(0) + 0.5
        low = np.maximum(np.ceil(first - eps), 0).astype(int)
        high = np.minimum(np.floor(last + eps), np.array(self.values.shape[:3]) - 1).astype(int)
        voxels = np.stack(np.meshgrid(*[np.arange(a, b + 1) for a, b in zip(low, high, strict=True)], indexing="ij"), -1).reshape(-1, 3)  # fmt: skip
        if self.roi is not None and len(voxels):
            voxels = voxels[self.roi[tuple(voxels.T)] > 0]
        if not len(voxels) or not len(around):
            return Column(voxels, np.zeros(len(voxels)), np.zeros(len(voxels)))
        part = (np.arange(self.n) + 0.5) / self.n - 0.5
        parts = np.stack(np.meshgrid(part, part, part, indexing="ij"), -1).reshape(-1, 3)
        places = (voxels[:, None] + parts).reshape(-1, 3)
        points = places @ self.form[:3, :3].T + self.form[:3, 3]
        # (the largest numbers a coordinate is added up from)
        sizes = np.abs(places) @ np.abs(self.form[:3, :3]).T + np.abs(self.form[:3, 3])
        caps, sides = self._faces(v)
        count = np.zeros(len(points), bool)
        between = np.zeros(len(points), bool)
        on = np.zeros(len(points), bool)
        for t in caps:
            hit, touch = _above(points, t, sizes)
            count ^= hit
            on |= touch
        for cuts in sides:
            two = []
            for cut in cuts:
                one = np.zeros(len(points), bool)
                for t in cut:
                    hit, touch = _above(points, t, sizes)
                    one ^= hit
                    on |= touch
                two.append(one)
            between |= two[0] != two[1]
            count ^= two[0]
        for one, other in _alone([*caps, *(t for cuts in sides for t in cuts[0])]):
            on |= _over(points, one, other, sizes)
        inside = np.where(on, 0, np.where(between, 0.5, count)).reshape(len(voxels), -1).sum(1)
        on_face = on.reshape(len(voxels), -1).sum(1)
        certain = ((voxels >= first + eps) & (voxels <= last - eps)).all(1)
        return Column(voxels, np.where(certain, inside, 0), np.where(certain, on_face, on_face + np.ceil(inside)))  # fmt: skip

    def share(self, v: int, voxels: np.ndarray) -> np.ndarray:
        """What multiplies the voxels' weights: the region's values, a bell around the surface."""
        o = self.line.options
        found = np.ones(len(voxels))
        if "-weighted" in o and self.roi is not None:
            found *= self.roi[tuple(voxels.T)]
        if "-gaussian" in o:
            wide = float(self._thickness[v]) * float(o["-gaussian"][0])
            with np.errstate(all="ignore"):
                found *= np.exp(-((self._away(voxels) / wide) ** 2) / 2)
        # (a share that single precision does not hold is none)
        return found.astype(np.float32).astype(float)

    @cached_property
    def _thickness(self) -> np.ndarray:
        return np.sqrt(((self.inner.astype(float) - self.outer) ** 2).sum(1))

    @cached_property
    def _distances(self) -> np.ndarray:
        """The distances that ``-gaussian`` takes, beyond three of the largest width approximate ones: Workbench's own."""
        o, p = self.line.options, self.line.params
        limit = repr(float(np.float32(3 * np.nanmax(self._thickness) * float(o["-gaussian"][0]))))
        answer = self.line.ask(["-create-signed-distance-volume", p[1], p[0], "asked.nii", "-exact-limit", limit, "-fill-value", limit])  # fmt: skip
        found = Volume.of(answer["asked.nii"])
        assert found is not None
        return found.values()[..., 0, 0].astype(float)

    def _away(self, voxels: np.ndarray) -> np.ndarray:
        """How far voxels' middles are from the surface."""
        if "-interpolate" not in self.line.options:
            return self._distances[tuple(voxels.T)]
        t = corners(*self.line.gifti(self.line.params[1]).surface())
        return np.array([nearest(p, t)[0].min() for p in voxels @ self.form[:3, :3].T + self.form[:3, 3]])  # fmt: skip

    def choices(self, v: int, c: int, theirs: np.ndarray) -> list[Choice]:
        """The answer where points on faces fall either way."""
        parts = self.values.shape[4]
        if "-subvol-select" in self.line.options:
            c += (int(self.line.options["-subvol-select"][0]) - 1) * parts
        found = self.column(v)
        x = self.values[..., c // parts, c % parts][tuple(found.voxels.T)]
        share = self.share(v, found.voxels)
        some = (found.inside > 0) | (found.on_face > 0)
        x, share, sure, on = x[some], share[some], found.inside[some], found.on_face[some]
        reached = means(x, share / self.n**3, sure, on)
        if (
            np.isnan(theirs).all()
            and "-gaussian" in self.line.options
            and self.inner[v].tolist() == self.outer[v].tolist()
        ):
            # (without a thickness the bell is 0 / 0 where a voxel's middle lies on the surface, by the last bit)
            return [Choice(theirs), *reached]
        if "-interpolate" not in self.line.options:
            return reached
        # (the values at the points themselves are not worked out here: how far those on faces can move their mean)
        moved, total = (on * share).sum(), (sure * share).sum()
        if not moved > 0:
            return []
        wide = float(np.ptp(x))
        return [Choice(theirs, wide * moved / total if total > 0 else wide + float(np.abs(x).max()))]  # fmt: skip


def means(x: np.ndarray, share: np.ndarray, sure: np.ndarray, on: np.ndarray) -> list[Choice]:
    """The means of voxels' values ``x`` when each has its ``sure`` points and any number, by halves, of those ``on`` a
    face, all times its ``share``: every one of them, or what lies between the least and the greatest one where they are
    very many."""

    if not len(x):
        return [Choice(np.zeros(1))]

    def mean(counts: np.ndarray) -> np.ndarray:
        w = counts * share
        total = w.sum(-1)
        with np.errstate(all="ignore"):
            # (a voxel without a point does not count, whatever its value; the sum grows in single precision, which the
            # largest values exceed)
            sums = np.cumsum(np.where(counts > 0, w * x, 0), -1)
            last, over = sums[..., -1], np.abs(sums) > np.finfo(np.float32).max
            beyond = np.take_along_axis(sums, over.argmax(-1)[..., None], -1)[..., 0]
            last = np.where(over.any(-1) & np.isfinite(last), np.copysign(np.inf, beyond), last)
            return np.where(total == 0, 0.0, last / total)

    free = np.flatnonzero(on > 0)
    if not len(free):
        return [Choice(np.array([float(mean(sure))]))]
    if np.prod(2.0 * on[free] + 1) <= 4096:
        steps = [np.arange(2 * int(on[k]) + 1) / 2 for k in free]
        grid = np.stack(np.meshgrid(*steps, indexing="ij"), -1).reshape(-1, len(free))
        counts = np.repeat(sure[None].astype(float), len(grid), 0)
        counts[:, free] += grid
        return [Choice(np.array([v])) for v in np.unique(mean(counts), equal_nan=True)]
    if not share.any():
        return [Choice(np.zeros(1))]
    low, high = span(x, sure * share, (sure + on) * share)
    if not (sure * share).any():
        low, high = min(low, 0.0), max(high, 0.0)
    return [Choice(np.array([(low + high) / 2]), (high - low) / 2)]


def span(x: np.ndarray, low: np.ndarray, high: np.ndarray) -> tuple[float, float]:
    """The least and the greatest mean of values when each one's weight is anything from ``low`` to ``high``: the least one
    gives those below some value all they can have and the others as little as they can, the greatest one the reverse."""
    order = np.argsort(x)
    x, low, high = x[order], low[order], high[order]

    def sums(first: np.ndarray, rest: np.ndarray) -> np.ndarray:
        """The sums with the first 0, 1, ... from ``first`` and the others from ``rest``."""
        return np.r_[0, np.cumsum(first)] + np.r_[np.cumsum(rest[::-1])[::-1], 0]

    with np.errstate(all="ignore"):
        ends = [sums(a * x, b * x) / sums(a, b) for a, b in ((high, low), (low, high))]
    return float(np.nanmin(ends[0])), float(np.nanmax(ends[1]))


def _above(points: np.ndarray, t: np.ndarray, sizes: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Whether a ray upwards from each point crosses a triangle, and whether rounding decides about it: the point stands on
    the triangle, within :data:`EQUAL`; or it lies in the triangle's plane and, seen from above, in its outline, both
    within single precision's last place of the numbers that a place is added up from (``sizes``). So a triangle that is
    vertical but for rounding, or whose corners stand on one line but for that, counts for a point above or below it as
    it likes."""
    x, y = points.T[:2]
    inside = np.zeros(len(points), bool)
    for ends in zip(t, np.roll(t, -1, 0), strict=True):
        # (an edge always the same way round, so that both of its triangles have the same answer)
        (x1, y1, _), (x2, y2, _) = sorted(ends, key=lambda p: p[0])
        if x1 != x2:
            across = (x1 < x) & (x <= x2)
            inside ^= across & ((y1 - y2) / (x1 - x2) * (x - x2) + y2 > y)
    normal = np.cross(t[1] - t[0], t[2] - t[0])
    size = np.sqrt((normal**2).sum())
    # (single precision's last places: of each coordinate, and seen from above)
    most = np.maximum(sizes, np.abs(t).max(0))
    aside = UNIT * (most[:, 0] + most[:, 1])
    longest = max(float(np.sqrt(((p - q) ** 2).sum())) for p, q in zip(t, np.roll(t, -1, 0), strict=True))  # fmt: skip
    if size <= longest * UNIT * most.sum(1).max(initial=0):
        # corners on one line: rounding gives the triangle some plane, or none, for the points in that line's outline
        low, high = t.min(0)[:2] - aside[:, None], t.max(0)[:2] + aside[:, None]
        touch = ((points[:, :2] >= low) & (points[:, :2] <= high)).all(1)
        for k in np.flatnonzero(touch):
            touch[k] = _beside(points[k, :2], t[:, :2]) <= aside[k]
        return np.zeros(len(points), bool), touch
    height = (points - t[0]) @ normal / size
    low, high = t.min(0) - EQUAL, t.max(0) + EQUAL
    touch = (np.abs(height) <= EQUAL) & ((points >= low) & (points <= high)).all(1)
    for k in np.flatnonzero(touch):
        touch[k] = nearest(points[k], t[None])[0][0] <= EQUAL
    in_plane = np.abs(height) <= UNIT * (most @ np.abs(normal / size))
    for k in np.flatnonzero(in_plane & ~touch):
        touch[k] = _beside(points[k, :2], t[:, :2]) <= aside[k]
    if abs(normal[2]) <= 1e-12 * size:
        return np.zeros(len(points), bool), touch
    return inside & ((height < 0) if normal[2] > 0 else (height > 0)), touch


def _alone(triangles: list[np.ndarray]) -> list[tuple[np.ndarray, np.ndarray]]:
    """The edges that an odd number of triangles have: those of a solid around a vertex of a mesh's border, which is
    open there."""
    seen: dict[frozenset, tuple[np.ndarray, np.ndarray]] = {}
    for t in triangles:
        for ends in zip(t, np.roll(t, -1, 0), strict=True):
            key = frozenset(tuple(map(float, p)) for p in ends)
            if key in seen:
                del seen[key]
            else:
                seen[key] = ends
    return list(seen.values())


def _over(points: np.ndarray, one: np.ndarray, other: np.ndarray, sizes: np.ndarray) -> np.ndarray:
    """Whether a ray upwards from each point meets an edge, within single precision's last place seen from above. (Where
    two triangles share the edge the ray meets one or the other, and nothing changes.)"""
    along = other - one
    length = (along[:2] ** 2).sum()
    at = np.clip((points[:, :2] - one[:2]) @ along[:2] / length, 0, 1) if length > 0 else np.zeros(len(points))  # fmt: skip
    place = one + at[:, None] * along
    most = np.maximum(sizes, np.maximum(np.abs(one), np.abs(other)))
    aside = np.sqrt(((points[:, :2] - place[:, :2]) ** 2).sum(1))
    top = np.maximum(place[:, 2], max(one[2], other[2]) if length == 0 else -np.inf)
    return (aside <= UNIT * (most[:, 0] + most[:, 1])) & (points[:, 2] <= top + EQUAL)


def _beside(p: np.ndarray, t: np.ndarray) -> float:
    """How far a point of a plane is from a triangle there (0: inside)."""
    flat = np.zeros((1, 3, 3))
    flat[0, :, :2] = t
    return float(nearest(np.append(p, 0.0), flat)[0][0])


def mapped(line: Line) -> Choices:
    """``-volume-to-surface-mapping``: points on the faces of a polyhedron, voxels at the border of a cylinder, places
    at the end of the volume."""
    if "-ribbon-constrained" in line.options:
        ribbon = Ribbon(line)
        if "-dilate-missing" not in line.options:
            return ribbon.choices
        rest = line.words("-dilate-missing", "-nearest", "-bad-vertices-out", "-output-weights", "-output-weights-text", bad_vertices_out=["asked-bad.func.gii"])  # fmt: skip
        rest[rest.index(line.params[2])] = "asked.func.gii"
        answer = line.ask(rest)
        before, bad = Gifti.of(answer["asked.func.gii"]), Gifti.of(answer["asked-bad.func.gii"])
        assert before is not None and bad is not None
        points, triangles = line.gifti(line.params[1]).surface()
        missing = bad.columns()[:, :1] > 0
        method = "-nearest" if "-nearest" in line.options else ""
        dilation = Dilation(Ways(points, triangles), before.columns(), missing, ~missing, float(line.options["-dilate-missing"][0]), method)  # fmt: skip
        return lambda v, c, theirs: (dilation if missing[v, 0] else ribbon).choices(v, c, theirs)
    points, triangles = line.gifti(line.params[1]).surface()
    volume = line.volume(line.params[0])
    values, form = volume.values(), volume.matrix()
    parts = values.shape[4]
    first = (int(line.options["-subvol-select"][0]) - 1) * parts if "-subvol-select" in line.options else 0  # fmt: skip
    back = np.linalg.inv(form)
    if "-myelin-style" in line.options:
        region, thick, sigma = line.options["-myelin-style"]
        # (the voxels' places are the region's, whose header may be a thousandth off the volume's)
        ribbon_roi = line.volume(region)
        form = ribbon_roi.matrix()
        back = np.linalg.inv(form)
        voxels = np.argwhere(ribbon_roi.values()[:, :, :, 0, 0] > 0)
        centres = voxels @ form[:3, :3].T + form[:3, 3]
        thickness = line.gifti(thick).columns()[:, 0].astype(float)
        t = corners(points, triangles)
        normals = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
        with np.errstate(all="ignore"):
            normals = np.nan_to_num(normals / np.sqrt((normals**2).sum(1, keepdims=True)))

        def cylinder(v: int, c: int, _: np.ndarray) -> list[Choice]:
            normal = normals[(triangles == v).any(1)].sum(0)
            length = np.sqrt((normal**2).sum())
            normal = normal if length == 0 else normal / length
            away = centres - points[v].astype(float)
            along = np.abs(away @ normal)
            r = (away**2).sum(1)
            across = np.sqrt(np.maximum(r - along**2, 0))
            wide = thickness[v]
            ends = [(along, wide / 2), (across, wide)]
            old = "-legacy-bug" in line.options
            if old or length == 0:
                # (the box of indices around a ball: how far beyond its end a voxel stands. A vertex without a normal has
                # no other limit)
                reach = wide * (1 if old else np.sqrt(5) / 2) * np.sqrt((back[:3, :3] ** 2).sum(1))
                middle = back[:3, :3] @ points[v] + back[:3, 3]
                ends[1] = ((np.abs(voxels - middle) - reach).max(1), 0)
            maybe = np.logical_and.reduce([d <= limit + EQUAL for d, limit in ends])
            sure = np.logical_and.reduce([d <= limit - EQUAL for d, limit in ends])
            c += first
            x = values[..., c // parts, c % parts][tuple(voxels.T)]
            x, w, sure = x[maybe], np.exp(-r[maybe] / (2 * float(sigma) ** 2)), sure[maybe]
            border = ~sure
            value = float((w * x).sum() / w.sum()) if len(w) else 0.0
            rest = max(w[sure].sum(), 1e-30)
            return [Choice(np.array([value]), float((w * np.abs(x - value))[border].sum() / rest))]

        return cylinder

    def edge(v: int, _: int, theirs: np.ndarray) -> list[Choice]:
        at = back[:3, :3] @ points[v] + back[:3, 3]
        ends = np.concatenate([at + 0.01, at - np.array(values.shape[:3]) + 0.99])
        close = bool((np.abs(ends) <= EQUAL).any())
        return [Choice(theirs), Choice(np.zeros(1))] if close else []

    return edge


def signed(line: Line) -> Callable[[np.ndarray], bool]:
    """``-create-signed-distance-volume -winding NORMALS``: whether a voxel's sign is a choice: two nearest places,
    or at a vertex two triangles as nearly parallel to the way there."""
    points, triangles = line.gifti(line.params[0]).surface()
    surface = Mesh(points, triangles)
    form = line.volume(line.params[1]).matrix()

    def either(voxel: np.ndarray) -> bool:
        p = form[:3, :3] @ voxel + form[:3, 3]
        ones = surface.places(p)
        if len(ones) > 1:
            return True
        if len(ones) != 1 or max(ones[0].values()) < 1 - 1e-4:
            return False
        v = max(ones[0], key=ones[0].__getitem__)
        around = surface.corners[(triangles == v).any(1)]
        normals = np.cross(around[:, 1] - around[:, 0], around[:, 2] - around[:, 0])
        way = p - around.mean(1)
        with np.errstate(all="ignore"):
            much = np.abs((normals * way).sum(1)) / np.sqrt((normals**2).sum(1) * (way**2).sum(1))
        much = np.sort(np.nan_to_num(much))[::-1]
        return len(much) > 1 and much[1] >= much[0] - EQUAL

    return either
