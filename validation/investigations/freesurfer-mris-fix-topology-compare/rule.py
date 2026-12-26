# SPDX-License-Identifier: Apache-2.0
"""The judging rule of ``specs/freesurfer-mris-fix-topology.md`` §6: what it measures, FreeSurfer's own spread, the limits, a candidate's trial.

An open comparison tool (``README.md``), beside ``topology.py``, whose runs it reads. It holds no FreeSurfer code.

- ``measure``: every run of each hemisphere measured against every other one, and each candidate's run against FreeSurfer's: per defect the
  patch's fitness, size and largest face, how far the patches lie apart, how far the white surfaces grown from them do (``spread.json``);
- ``closed``: whether a corrected surface is one sphere without a crossing;
- ``limits``: FreeSurfer's own spread, pooled, and the limits it gives; ``chance``: how often a program as good, or worse, passes;
- ``trial``: a candidate's runs, item by item.
"""

from __future__ import annotations

import argparse
import itertools
import json
import re
import sys
from pathlib import Path

import numpy as np
from scipy.spatial import cKDTree

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import topology as tp  # noqa: E402  (its folder)

sp, HEADS = tp.sp, tp.HEADS
SPREAD_FILE = HERE / "spread.json"
OWN = ("r", "s1", "s2", "s3", "s4", "s5", "e1")
#: how far from a patch (mm, where the surface starts) the white surface is looked at
AROUND = 2.0


# ---------------------------------------------------------------- geometry


def to_triangles(p: np.ndarray, corners: np.ndarray) -> np.ndarray:
    """The distance from each point (m, 3) to the nearest of its own triangles (m, k, 3, 3)."""
    a, b, c = corners[:, :, 0], corners[:, :, 1], corners[:, :, 2]
    ab, ac, ap = b - a, c - a, p[:, None] - a
    dot = lambda x, y: (x * y).sum(-1)  # noqa: E731
    d11, d12, d22, e1, e2 = dot(ab, ab), dot(ab, ac), dot(ac, ac), dot(ap, ab), dot(ap, ac)
    det = d11 * d22 - d12 * d12
    safe = np.where(det > 0, det, 1)
    s, t = (d22 * e1 - d12 * e2) / safe, (d11 * e2 - d12 * e1) / safe
    inside = (det > 0) & (s >= 0) & (t >= 0) & (s + t <= 1)
    flat = ap - s[..., None] * ab - t[..., None] * ac
    best = np.where(inside, dot(flat, flat), np.inf)
    for q, e in ((a, ab), (a, ac), (b, c - b)):
        w = p[:, None] - q
        k = np.clip(dot(w, e) / np.maximum(dot(e, e), 1e-30), 0, 1)[..., None]
        best = np.minimum(best, dot(w - k * e, w - k * e))
    return np.sqrt(best.min(1))


class Skin:
    """A surface that answers how far points lie from it."""

    def __init__(self, xyz: np.ndarray, faces: np.ndarray, near: int = 24) -> None:
        self.xyz, self.faces, self.near = np.asarray(xyz, float), faces, near
        self.corners = self.xyz[faces]
        self.tree = cKDTree(self.corners.mean(1))

    def distance(self, p: np.ndarray) -> np.ndarray:
        if not len(p):
            return np.zeros(0)
        at = self.tree.query(p, k=min(self.near, len(self.faces)))[1]
        return to_triangles(p, self.corners[at])


def crossings(xyz: np.ndarray, faces: np.ndarray, some: np.ndarray) -> list[tuple[int, int]]:
    """Pairs of faces without a common corner that cut each other, one of each pair among ``some`` (face numbers): an edge of one through the other."""
    xyz = np.asarray(xyz, float)
    c = xyz[faces]
    middle = c.mean(1)
    reach = np.linalg.norm(c - middle[:, None], axis=2).max(1)
    tree, out = cKDTree(middle), set()
    largest = reach.max()
    for part in np.array_split(some, max(1, len(some) // 5000)):
        near = tree.query_ball_point(middle[part], reach[part] + largest)
        i = np.repeat(part, [len(x) for x in near])
        j = np.fromiter(itertools.chain.from_iterable(near), int, len(i))
        ok = (i != j) & (np.linalg.norm(middle[i] - middle[j], axis=1) <= reach[i] + reach[j])
        i, j = i[ok], j[ok]
        ok = ~(faces[i][:, :, None] == faces[j][:, None, :]).any((1, 2))
        i, j = i[ok], j[ok]
        hit = np.zeros(len(i), bool)
        for x, y in ((i, j), (j, i)):
            t = c[y]
            n = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
            for k in range(3):
                p, q = c[x][:, k], c[x][:, (k + 1) % 3]
                u, v = ((p - t[:, 0]) * n).sum(1), ((q - t[:, 0]) * n).sum(1)
                through = (u * v < 0) & (u != v)
                s = np.where(through, u / np.where(u == v, 1, u - v), 0)[:, None]
                at = p + s * (q - p)
                side = [(np.cross(t[:, (m + 1) % 3] - t[:, m], at - t[:, m]) * n).sum(1) for m in range(3)]  # fmt: skip
                hit |= through & (np.min(side, axis=0) > 0)
        out |= {(min(a, b), max(a, b)) for a, b in zip(i[hit].tolist(), j[hit].tolist(), strict=True)}  # fmt: skip
    return sorted(out)


def closed(xyz: np.ndarray, faces: np.ndarray, some: np.ndarray) -> dict:
    """Whether the surface is one sphere: its Euler number, edges not in exactly two faces, edges run twice the same way, pieces, crossing faces."""
    e = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]).astype(np.int64)
    n = len(xyz)
    way = np.unique(e[:, 0] * n + e[:, 1], return_counts=True)[1]
    edge, times = np.unique(e.min(1) * n + e.max(1), return_counts=True)
    from scipy import sparse
    from scipy.sparse import csgraph

    pieces = csgraph.connected_components(sparse.coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (n, n)), directed=False)[0]  # fmt: skip
    a, b, c = (np.asarray(xyz, float)[faces[:, k]] for k in range(3))
    return {
        "euler": n - len(edge) + len(faces),
        "edges not in two faces": int((times != 2).sum()),
        "edges run twice one way": int((way != 1).sum()),
        "pieces": int(pieces),
        "volume": float((a * np.cross(b, c)).sum() / 6),
        "crossing faces": len(crossings(xyz, faces, some)),
    }


# ---------------------------------------------------------------- one run


class Run:
    """A finished run: its patches, their sizes, the white surface grown from them."""

    def __init__(self, head: str, h: str, variant: str, who: str) -> None:
        given = sp.recorded(head) / "surf"
        made = tp.surf(head, h, variant, who)
        self.cut = c = tp.Corrected(made, given, h)
        self.defects = range(1, c.count + 1)
        p = c.xyz[c.patch].astype(float)
        area = 0.5 * np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1)
        self.inner, self.largest = [], []
        for d in self.defects:
            k = c.defect == d
            v = np.unique(c.patch[k])
            self.inner.append(int((v >= c.outside).sum()))
            self.largest.append(round(float(area[k].max()), 3) if k.any() else 0.0)
        self.white = None
        if (made / f"{h}.white.preaparc").is_file():
            self.start = sp.read_surface(made / f"{h}.orig")[0]
            self.white = Skin(*sp.read_surface(made / f"{h}.white.preaparc"))

    def open(self, d: int) -> None:
        """The patch ``d`` as points: a tenth of a millimetre apart, to be found (a tree), and three tenths apart, to ask from; the white surface near it."""
        q = self.cut.points(d)[0]
        self.asking = self.cut.points(d, 0.3)
        self.tree = cKDTree(q) if len(q) else None
        self.region = np.zeros(0, int)
        if self.white and self.tree:
            self.region = np.flatnonzero(self.tree.query(self.start, distance_upper_bound=AROUND)[0] < AROUND)  # fmt: skip


def patches_apart(a: Run, b: Run) -> list[float] | None:
    (p, w), (q, x) = a.asking, b.asking
    if not len(p) or not len(q):
        return None
    r = np.concatenate([b.tree.query(p)[0], a.tree.query(q)[0]])  # type: ignore[union-attr]
    s = np.concatenate([w / w.sum(), x / x.sum()]) / 2
    o = np.argsort(r)
    return [round(float((r * s).sum()), 4), round(float(r[o][np.searchsorted(np.cumsum(s[o]), 0.95)]), 4)]  # fmt: skip


def whites_apart(a: Run, b: Run) -> list[float] | None:
    if not a.white or not b.white or not len(a.region) or not len(b.region):
        return None
    r = [y.white.distance(x.white.xyz[x.region]) for x, y in ((a, b), (b, a))]
    return [round(float((r[0].mean() + r[1].mean()) / 2), 4), round(float(max(np.percentile(q, 95) for q in r)), 4)]  # fmt: skip


def pairs(runs: dict[str, Run], want: list[tuple[str, str]]) -> dict[str, list[list[float] | None]]:
    """For each pair of runs, per defect: the patches' mean distance and the one 95 % stay within, then the white surfaces' (mm)."""
    out: dict[str, list[list[float] | None]] = {f"{a}~{b}": [] for a, b in want}
    for d in next(
        iter(runs.values())
    ).defects:  # one defect at a time: a large one is millions of points
        for run in runs.values():
            run.open(d)
        for a, b in want:
            p, w = patches_apart(runs[a], runs[b]), whites_apart(runs[a], runs[b])
            out[f"{a}~{b}"].append([*p, *w] if p and w else None)
    return out


def forms(home: Path) -> set[str]:
    """The kinds of lines a run printed, numbers and folders aside; what stands between ``CORRECTING DEFECT`` and ``After retessellation``
    is the search's own."""
    out, inside = set(), False
    for line in (home / "run.log").read_text(errors="replace").splitlines():
        if line.startswith(("== ", "larmorx: ")):
            continue
        inside &= not line.startswith("After retessellation of defect")
        if not inside:
            out.add(sp.NUMBER.sub("<n>", re.sub(r"/\S+/", "", line.rstrip())))
        inside |= line.startswith("CORRECTING DEFECT")
    return out


def given_back(head: str, h: str, variant: str, who: str, own_who: str, c: tp.Corrected) -> dict:
    """What the rule's item (a) asks to be FreeSurfer's own: the vertices and faces outside the defects, the three defect files, the kinds of lines."""
    made, theirs = tp.surf(head, h, variant, who), sp.recorded(head) / "surf"
    xyz, faces = sp.read_surface(theirs / f"{h}.orig.premesh")
    n, f = c.outside, c.inside_faces
    a, b = forms(tp.folder(head, h, variant, who)), forms(tp.folder(head, h, "r", own_who))
    return {
        "vertices": int((c.xyz[:n] != xyz[:n]).any(1).sum()),
        "faces": int((c.faces[:f] != faces[:f]).any(1).sum()),
        "files": [k for k in tp.LEFT[1:] if (made / f"{h}.{k}").read_bytes() != (theirs / f"{h}.{k}").read_bytes()],
        "lines": [f"without: {k}" for k in sorted(b - a)] + [f"more: {k}" for k in sorted(a - b)],
    }  # fmt: skip


def describe(head: str, h: str, variant: str, who: str, run: Run) -> dict:
    """What a run says by itself: each patch's fitness by the program's own measure, inner vertices, largest face; the whole surface."""
    c = run.cut
    said = tp.scored(head, h, tp.surf(head, h, variant, who) / f"{h}.orig.premesh")
    return {
        "fitness": [s["fitness"] for s in said],
        "inner": run.inner,
        "largest": run.largest,
        "whole": closed(c.xyz, c.faces, np.arange(c.inside_faces, len(c.faces))),
        "outside": [c.outside, c.inside_faces],
    }


def ready(head: str, h: str, variant: str, who: str) -> bool:
    return (tp.folder(head, h, variant, who) / "WHITE").is_file()


def measure(args: argparse.Namespace) -> int:
    """FreeSurfer's runs (``--own``, made by ``--own-who``) among themselves; with ``--who``, that program's runs against them."""
    file = Path(args.file) if args.file else SPREAD_FILE
    got = json.loads(file.read_text()) if file.is_file() else {}
    for head in args.heads.split(","):
        for h in sp.HEMIS:
            key = f"{head} {h}"
            own = [v for v in args.own.split(",") if ready(head, h, v, args.own_who)]
            mine = [v for v in args.variants.split(",") if v and ready(head, h, v, args.who)]
            it = got.setdefault(key, {"runs": {}, "pairs": {}})
            want = [(a, b) for a, b in itertools.combinations(own, 2)] if not args.who else [(a, f"{args.who}:{m}") for m in mine for a in own]  # fmt: skip
            want = [(a, b) for a, b in want if f"{a}~{b}" not in it["pairs"]]
            if not want:
                continue
            runs = {v: Run(head, h, v, args.own_who) for v in own}
            runs |= {f"{args.who}:{m}": Run(head, h, m, args.who) for m in mine}
            for name, run in runs.items():
                if name not in it["runs"]:
                    who, v = name.split(":") if ":" in name else (args.own_who, name)
                    it["runs"][name] = describe(head, h, v, who, run)
                    if ":" in name:
                        it["runs"][name]["given back"] = given_back(head, h, v, who, args.own_who, run.cut)  # fmt: skip
            if "vertices" not in it:
                it["vertices"] = [d["vertices"] for d in tp.spoken(tp.folder(head, h, own[0], args.own_who) / "run.log")]  # fmt: skip
            it["pairs"] |= pairs(runs, want)
            file.write_text(json.dumps(got, separators=(",", ":"), sort_keys=True) + "\n")
            print(f"{key}: {len(own)} of FreeSurfer's runs, {len(want)} pairs", flush=True)
    return 0


# ---------------------------------------------------------------- the rule

Z = 2.3263  # one-sided, 99 %
#: name, what it is, which way is better
NAMES = {
    "fitness": "fitness, each defect alike, less FreeSurfer's",
    "fitness by size": "the same, each defect by its vertices",
    "lowest": "share of patches less fit than every one of FreeSurfer's on that defect",
    "inner": "vertices kept, over FreeSurfer's",
    "largest": "the largest face's area, over FreeSurfer's",
    "patch": "the patches' distance (mm)",
    "patch 95 %": "95 % of a patch within (mm)",
    "white": "the white surfaces' distance near the defects (mm)",
    "white 95 %": "95 % of it within (mm)",
    "lost": "share of defects where the white surface lies away from every six of FreeSurfer's seven",
}
HIGHER = {"fitness", "fitness by size", "inner"}
AWAY = 1.0  # mm: 95 % of the white surface near a defect further than this from each of FreeSurfer's: another anatomy


class Table:
    """Every defect's numbers: FreeSurfer's runs and, with ``who``, a candidate's."""

    def __init__(self, got: dict, who: str | None = None) -> None:
        size, own, mine, between, across = [], [], [], [], []
        for it in got.values():
            f = [k for k in it["runs"] if ":" not in k]
            c = [k for k in it["runs"] if who and k.startswith(who + ":")]
            if len(f) < 2 or (who and not c):
                continue
            for i, n in enumerate(it["vertices"]):
                size.append(n)
                take = lambda r: [r["fitness"][i], np.log(max(1, r["inner"][i])), np.log(max(1e-3, r["largest"][i]))]  # noqa: B023, E731  # fmt: skip
                own.append([take(it["runs"][k]) for k in f])
                mine.append([take(it["runs"][k]) for k in c])
                d = np.full((len(f), len(f), 4), np.nan)
                for a, b in itertools.combinations(range(len(f)), 2):
                    p = it["pairs"].get(f"{f[a]}~{f[b]}") or it["pairs"].get(f"{f[b]}~{f[a]}")
                    if p and p[i]:
                        d[a, b] = d[b, a] = p[i]
                between.append(d)
                across.append([[(it["pairs"].get(f"{a}~{b}") or [None] * (i + 1))[i] or [np.nan] * 4 for b in c] for a in f])  # fmt: skip
        self.size = np.array(size, float)
        self.own, self.mine, self.between, self.across = own, mine, between, across


def values(size, own, mine, across, between) -> tuple[np.ndarray, dict[str, np.ndarray]]:
    """Each measure per defect: the candidate's runs held against FreeSurfer's; for distances also FreeSurfer's own (``<name>, own``)."""
    n, out = len(size), {}
    fit = np.array([np.mean([m[0] for m in b]) - np.mean([m[0] for m in a]) for a, b in zip(own, mine, strict=True)])  # fmt: skip
    out["fitness"] = fit
    out["fitness by size"] = fit * size / size.mean()
    out["lowest"] = np.array([np.mean([m[0] < min(x[0] for x in a) - 1e-3 for m in b]) for a, b in zip(own, mine, strict=True)])  # fmt: skip
    for k, name in ((1, "inner"), (2, "largest")):
        out[name] = np.array([np.mean([m[k] for m in b]) - np.mean([m[k] for m in a]) for a, b in zip(own, mine, strict=True)])  # fmt: skip
    import warnings

    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for k, name in enumerate(("patch", "patch 95 %", "white", "white 95 %")):
            out[name] = np.array([np.nanmean(np.asarray(a, float)[..., k]) for a in across])
            out[name + ", own"] = np.array([np.nanmean(b[..., k]) for b in between])
        # against every six of FreeSurfer's seven in turn, as many as each of its own runs has beside it: the share falls with their number
        rest = [np.stack([np.nanmin(np.delete(np.asarray(a, float)[..., 3], k, axis=0), axis=0) for k in range(len(a))]) for a in across]  # fmt: skip
        out["lost"] = np.array([np.mean(x > AWAY) for x in rest])
        loo = [np.nanmin(np.where(np.eye(len(b), dtype=bool), np.nan, b[..., 3]), axis=1) for b in between]  # fmt: skip
        out["lost, own"] = np.array([np.mean(x > AWAY) for x in loo])
    return np.arange(n), out


def pooled(v: dict[str, np.ndarray]) -> dict[str, float]:
    out = {}
    for name in NAMES:
        m = float(np.nanmean(v[name]))
        out[name] = float(np.exp(m)) if name in ("inner", "largest") else m
    return out


def split(t: Table, rng: np.random.Generator, take: int) -> dict[str, np.ndarray]:
    """FreeSurfer's runs of each defect dealt at random: ``take`` in the candidate's place, the others as FreeSurfer's."""
    own, mine, across, between = [], [], [], []
    for o, b in zip(t.own, t.between, strict=True):
        order = rng.permutation(len(o))
        c, f = order[:take], order[take:]
        own.append([o[k] for k in f])
        mine.append([o[k] for k in c])
        across.append(b[np.ix_(f, c)])
        between.append(b[np.ix_(f, f)])
    return values(t.size, own, mine, across, between)[1]


#: what the clean room's patches may be coarser by (their mesh is made even afterwards: the white surfaces decide)
COARSER = {"inner": 0.90, "largest": 1.10}
#: how much farther than FreeSurfer's own patches lie from each other: a guard only, the white surfaces decide
FARTHER = 1.25


def limits_of(t: Table, theirs: int, runs: int, rng: np.random.Generator) -> dict[str, dict]:
    """Each measure's value for FreeSurfer against itself and its limit, for ``runs`` of a candidate's against ``theirs`` of FreeSurfer's a hemisphere.
    The chance part of a mean over the defects is taken from FreeSurfer's runs dealt at random in the two places (as many shares as in the trial)."""
    n = len(t.size)
    take = max(1, round(min(map(len, t.own)) * runs / (runs + theirs)))
    deals = [split(t, rng, take) for _ in range(200)]
    first = min(map(len, t.own)) - take
    shrink = np.sqrt((1 / theirs + 1 / runs) / (1 / first + 1 / take))
    out: dict[str, dict] = {}
    for name in NAMES:
        v = np.array([d[name] - d.get(f"{name}, own", 0) for d in deals])
        each = np.nanstd(v, axis=0)  # one defect's chance part
        se = float(np.sqrt(np.nansum(each**2)) / n * shrink)
        if name in ("fitness", "fitness by size"):
            own, limit = 0.0, -Z * se
        elif name in COARSER:
            own, limit = 1.0, COARSER[name]
        elif name == "lowest":
            m = np.mean(
                [len(o) for o in t.own]
            )  # one of m runs below the others: from that, one new run below ``theirs``
            below = [np.mean([o[k][0] < min(x[0] for j, x in enumerate(o) if j != k) - 1e-3 for k in range(len(o))]) for o in t.own]  # fmt: skip
            own = float(np.mean(below)) * m / (theirs + 1)
            # a share of ``runs`` draws against the lowest of ``theirs``: exact for draws from one distribution
            q = 1 / (theirs + 1)
            spread = (q - 2 / ((theirs + 1) * (theirs + 2))) / runs + 2 / ((theirs + 1) * (theirs + 2)) - q**2  # fmt: skip
            limit = own + Z * np.sqrt(spread / n)
        else:
            own = float(np.nanmean([np.nanmean(b[..., ("patch", "patch 95 %", "white", "white 95 %").index(name)]) for b in t.between])) if name != "lost" else float(np.nanmean(values(t.size, t.own, t.own, t.between, t.between)[1]["lost, own"]))  # fmt: skip
            limit = own * FARTHER if name.startswith("patch") else own + Z * se
        out[name] = {"own": own, "limit": float(limit), "se": se}
    return out


def say(lim: dict[str, dict], mine: dict[str, float] | None = None) -> bool:
    good = True
    print(
        "| measure | FreeSurfer against itself | limit |" + (" the candidate | |" if mine else "")
    )
    print("|---|---|---|" + ("---|---|" if mine else ""))
    for name, what in NAMES.items():
        q = lim[name]
        line = f"| {what} | {q['own']:.4g} | {'>=' if name in HIGHER else '<='} {q['limit']:.4g} |"
        if mine:
            ok = mine[name] >= q["limit"] if name in HIGHER else mine[name] <= q["limit"]
            good &= ok
            line += f" {mine[name]:.4g} | {'passes' if ok else 'FAILS'} |"
        print(line)
    return good


def limits(args: argparse.Namespace) -> int:
    t = Table(json.loads(SPREAD_FILE.read_text()))
    print(f"{len(t.size)} defects, {min(map(len, t.own))} to {max(map(len, t.own))} runs a hemisphere, a candidate's {args.runs}")  # fmt: skip
    say(limits_of(t, min(map(len, t.own)), args.runs, np.random.default_rng(1)))
    return 0


def trial(args: argparse.Namespace) -> int:
    mine = json.loads(Path(args.file).read_text())
    got = json.loads(SPREAD_FILE.read_text())
    if len(mine) < len(got):  # a look on the way: the limits of the same hemispheres
        print(f"NOT A TRIAL: {len(mine)} of {len(got)} hemispheres; the limits are made for these")
        got = {k: v for k, v in got.items() if k in mine}
    lim = limits_of(Table(got), min(len(it["runs"]) for it in got.values()), args.runs, np.random.default_rng(1))  # fmt: skip
    for key, it in mine.items():  # FreeSurfer's own runs and pairs beside the candidate's
        it["runs"] |= got[key]["runs"]
        it["pairs"] |= got[key]["pairs"]
    t = Table(mine, args.who)
    bad = 0
    for key, it in mine.items():
        for name, r in it["runs"].items():
            w = r["whole"]
            if name.startswith(args.who + ":") and (w["euler"] != 2 or w["pieces"] != 1 or w["edges not in two faces"] or w["edges run twice one way"] or w["volume"] <= 0 or w["crossing faces"] or r["outside"] != it["runs"]["r"]["outside"]):  # fmt: skip
                bad += 1
                print(f"{key} {name}: {w}, outside {r['outside']}")
    print(f"one sphere without a crossing, as many vertices and faces outside the defects: {'every run' if not bad else f'NOT {bad} runs'}")  # fmt: skip
    for what, text in (("vertices", "the vertices outside the defects bit for bit"), ("faces", "the faces outside them"), ("files", "the three defect files byte for byte"), ("lines", "the kinds of lines but the search's own")):  # fmt: skip
        other = [
            (f"{key} {name}", r.get("given back", {what: "not measured"})[what])
            for key, it in mine.items()
            for name, r in it["runs"].items()
            if name.startswith(args.who + ":") and r.get("given back", {what: 1})[what]
        ]
        bad += len(other)
        print(f"{text}: {'every run' if not other else f'NOT {len(other)} runs, the first {other[0]}'}")  # fmt: skip
    print(f"{len(t.size)} defects, {np.mean([len(m) for m in t.mine]):.1f} runs a defect")
    ok = say(lim, pooled(values(t.size, t.own, t.mine, t.across, t.between)[1]))
    print("TRIAL: " + ("passes" if ok and not bad else "FAILS"))
    return 0 if ok and not bad else 1


def chance(args: argparse.Namespace) -> int:
    """FreeSurfer's own runs dealt at random, some in the candidate's place: how often every measure stays within limits made for that deal."""
    t = Table(json.loads(SPREAD_FILE.read_text()))
    rng = np.random.default_rng(2)
    m = min(map(len, t.own))
    lim = limits_of(t, m - args.take, args.take, rng)
    passed = dict.fromkeys(NAMES, 0)
    whole = 0
    for _ in range(args.draws):
        v = split(t, rng, args.take)
        got = pooled(v)
        ok = {}
        for name in NAMES:
            limit = lim[name]["limit"]
            if (
                f"{name}, own" in v
            ):  # that deal's own FreeSurfer runs give the figure the margin stands on
                limit = float(np.nanmean(v[f"{name}, own"])) + lim[name]["limit"] - lim[name]["own"]
            ok[name] = got[name] >= limit if name in HIGHER else got[name] <= limit
            passed[name] += ok[name]
        whole += all(ok.values())
    print(f"{args.take} of FreeSurfer's {m} runs in the candidate's place: all at once {whole / args.draws:.3f}; " + ", ".join(f"{k} {v / args.draws:.3f}" for k, v in passed.items()))  # fmt: skip
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    sub = ap.add_subparsers(required=True)
    m = sub.add_parser("measure")
    m.add_argument("--own", default=",".join(OWN))
    m.add_argument("--own-who", default="replica", help="who made FreeSurfer's runs: fs, or a replica that gives its bits")  # fmt: skip
    m.add_argument("--who", help="a candidate's name (its runs: --variants); without it FreeSurfer's runs among themselves")  # fmt: skip
    m.add_argument("--variants", default="s1,s2,s3,s4,s5")
    m.add_argument("--heads", default=",".join(HEADS))
    m.add_argument("--file", help="where a candidate's numbers go (json)")
    m.set_defaults(run=measure)
    k = sub.add_parser("limits")
    k.add_argument("--runs", type=int, default=5)
    k.set_defaults(run=limits)
    c = sub.add_parser("chance")
    c.add_argument("--take", type=int, default=3)
    c.add_argument("--draws", type=int, default=2000)
    c.set_defaults(run=chance)
    t = sub.add_parser("trial")
    t.add_argument("--who", required=True)
    t.add_argument("--file", required=True)
    t.add_argument("--runs", type=int, default=5)
    t.set_defaults(run=trial)
    args = ap.parse_args()
    if getattr(args, "run", None) is measure and args.who and not args.file:
        ap.error("a candidate's numbers go into a file of their own: --file")
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main())
