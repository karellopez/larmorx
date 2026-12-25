# SPDX-License-Identifier: Apache-2.0
"""``lx.surface.register`` and ``lx.surface.lesion_weight``: larmorx's own method, so no original is
there to agree with. What a case checks instead is what must hold whatever is drawn:

- *right* (a known answer: a map made of smooth hills, seen by the person through a bend and a turn):
  nothing turned over, the radius, the same bits on another number of threads, the numbers reported
  against numpy's own (agreement, area, shape), nearer to the truth than the best turn alone, and
  the same place when the map has another gain and offset, when the vertices come in another order
  and when the sphere arrives turned otherwise;
- *files*: the same call through files of every kind it reads (GIFTI in each encoding, FreeSurfer's
  own) and through the command line gives the arrays' result; a damaged file ends in words;
- *mask*: a lesion's weight against numpy's own look into the mask, margin included;
- *wrong*: one thing broken: refused in words, or warned of; never a crash, a hang or silence.

A case's groups are words ``name=value``; shrinking drops the optional ones.
"""

from __future__ import annotations

import re
import tempfile
import warnings
from pathlib import Path

import numpy as np

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, group, required

#: What can be broken in a call, and what must be said: an error, or (``~``) at least a warning.
WRONG = {
    "map nan": "not a number",
    "map short": "values for",
    "map constant": "says nothing",
    "map huge": "says nothing",
    "map noise": "~no clear place|sign turned",
    "map sign": "~sign turned|no clear place",
    "reference constant": "reference's sphere: map 1 says nothing",
    "position nan": "position is not a number",
    "position infinite": "position is not a number",
    "squashed": "not a sphere around the origin",
    "off its centre": "not a sphere around the origin",
    "faces inwards": "face inwards",
    "mirrored": "face inwards",
    "open": "not a closed surface",
    "reference open": "reference's sphere: not a closed surface",
    "vertex twice": "same vertex twice",
    "vertex too high": "vertex the surface does not have",
    "vertex below 0": "names vertex -",
    "other positions": "turned over|face inwards|not a sphere",
    "weight zero": "says nothing",
    "weight above 1": "weights are not",
    "weight nan": "weights are not",
    "weight short": "weights are not",
    "importance zero": "more than 0",
    "importance many": "importance",
    "importance below 0": "importance",
    "prices two": "three numbers",
    "prices below 0": "three numbers",
    "prices huge": "price is a number",
    "distortion name": "distortion must be",
    "finest 2": "finest is",
    "finest 8": "finest is",
    "threads below 0": "n_threads",
    "maps none": "no map",
    "maps two": "maps of the person",
    "no reference": "give reference",
    "both references": "give reference",
    "no such file": "no such file",
}
KINDS = ("right", "files", "mask", "wrong")
ENCODINGS = ("ASCII", "B64BIN", "B64GZ")


# ------------------------------------------------------------------------------------------------
# Drawing


def draw(d: gen.Draw) -> dict:
    kind = d.choice("kind", KINDS, (5, 2, 2, 2))
    groups = [required("kind", f"kind={kind}"), required("seed", f"seed={d.seed()}")]
    options = [kind]

    def maybe(name: str, p: float, value) -> bool:
        if not d.chance(name, p):
            return False
        groups.append(group(name, f"{name}={value()}"))
        options.append(name)
        return True

    if kind == "mask":
        for k in "xyz":
            groups.append(required(f"n{k}", f"n{k}={d.integer(f'n{k}', 3, 24)}"))
        groups.append(required("mesh", f"mesh={d.integer('mesh', 1, 4)}"))
        maybe("margin", 0.5, lambda: d.step("margin mm", 0.5, 25, 0.5))
        maybe("oblique", 0.4, lambda: 1)
        maybe("flipped", 0.4, lambda: 1)
        maybe("dtype", 0.7, lambda: d.choice("type", ("bool", "uint8", "int16", "float32", ">i2")))
        maybe("nan outside", 0.15, lambda: 1)
        maybe("one voxel", 0.15, lambda: 1)
        return {"groups": groups, "options": options}

    groups.append(required("mesh", f"mesh={d.choice('mesh', (3, 4, 5), (4, 4, 1))}"))
    groups.append(required("standard", f"standard={d.choice('standard', (3, 4, 5), (3, 4, 1))}"))
    groups.append(required("finest", f"finest={d.choice('finest', (3, 4, 5, 6), (6, 6, 2, 1))}"))
    maybe("irregular", 0.4, lambda: d.step("jitter", 0.05, 0.35, 0.05))
    maybe("bend", 0.8, lambda: d.step("bent by", 0.02, 0.2, 0.02))
    maybe("radius", 0.4, lambda: d.choice("mm", (1.0, 0.001, 37.5, 1e4)))
    maybe("noise", 0.4, lambda: d.step("noise share", 0.05, 0.4, 0.05))
    maybe("gentle", 0.3, lambda: 1)
    if not maybe("still", 0.15, lambda: 1):
        maybe("turn", 0.8, lambda: 1)
    maybe("second", 0.25, lambda: d.step("second counts", 0.0, 2.0, 0.25))
    maybe("hole", 0.3, lambda: d.step("hole share", 0.05, 0.5, 0.05))
    if kind == "right":
        maybe(
            "prices", 0.2, lambda: d.choice("prices", ("0,0,0", "0.1,0.1,0", "2,0.1,10", "5,5,0"))
        )
        maybe("pressed", 0.3, lambda: d.integer("vertices pressed over", 1, 12))
    elif kind == "files":
        maybe("damage", 0.4, lambda: d.choice("how", ("cut", "byte", "empty", "text")))
        maybe("strict", 0.2, lambda: 1)
    else:
        broken = d.choice("broken", tuple(WRONG))
        groups.append(required("broken", f"broken={broken}"))
        options.append(broken)
    return {"groups": groups, "options": options}


def case(recipe: dict, impl: str, **kw):
    from larmorx_validation.parity.harness import Case

    given = dict(w.split("=", 1) for w in arguments(recipe))
    text = ", ".join(f"{k} {v}" for k, v in given.items() if k not in ("kind", "seed"))
    name = f"surface-register-{gen.digest(recipe['groups'])[:12]}"
    return Case(name, "difftest", f"{given['kind']}: {text}"[:300], given)


# ------------------------------------------------------------------------------------------------
# The person and the standard


def ball(level: int) -> tuple[np.ndarray, np.ndarray]:
    """The octahedron split in four ``level`` + 1 times, on the unit sphere."""
    p = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]
    p = np.array(p, dtype=float)
    f = [(0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)]
    f = np.array(f)
    for _ in range(level + 1):
        edges = np.sort(np.concatenate([f[:, [1, 2]], f[:, [2, 0]], f[:, [0, 1]]]), axis=1)
        ends, back = np.unique(edges, axis=0, return_inverse=True)
        a, b, c = back.reshape(3, -1) + len(p)
        p = np.concatenate([p, unit(p[ends[:, 0]] + p[ends[:, 1]])])
        x, y, z = f.T
        f = np.concatenate([np.stack(t, 1) for t in ((x, c, b), (y, a, c), (z, b, a), (a, b, c))])
    return p, f


def unit(p: np.ndarray) -> np.ndarray:
    return p / np.sqrt((p * p).sum(-1, keepdims=True))


def irregular(p: np.ndarray, jitter: float, rng) -> tuple[np.ndarray, np.ndarray]:
    """The vertices moved by a share of their distance, and triangles of their own."""
    from scipy.spatial import ConvexHull

    p = unit(p + jitter * np.sqrt(4 * np.pi / len(p)) * rng.uniform(-1, 1, p.shape))
    f = ConvexHull(p).simplices.astype(np.int64)
    out = side(p, f) < 0
    f[out] = f[out][:, ::-1]
    return p, f


def side(p: np.ndarray, f: np.ndarray) -> np.ndarray:
    a, b, c = (p[f[:, k]] for k in range(3))
    return np.einsum("ij,ij->i", a, np.cross(b, c))


def rotation(rng) -> np.ndarray:
    w, x, y, z = unit(rng.uniform(-1, 1, 4))
    return np.array(
        [
            [1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
            [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
            [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)],
        ]
    )


class Hills:
    """Hills and hollows of drawn places, widths and heights."""

    def __init__(self, rng, n: int, steep: tuple[float, float]):
        self.middle = unit(rng.uniform(-1, 1, (n, 3)))
        self.steep = rng.uniform(*steep, n)
        self.height = rng.uniform(0.5, 1.5, n) * np.where(rng.random(n) < 0.5, -1, 1)

    def each(self, p: np.ndarray) -> np.ndarray:
        return 1 / (1 + self.steep * (1 - p @ self.middle.T)) ** 2

    def __call__(self, p: np.ndarray) -> np.ndarray:
        return self.each(p) @ self.height


class Person:
    """A case's person and standard: ``args`` and ``kw`` of the call, and what is known of the answer."""

    def __init__(self, g: dict):
        rng = np.random.default_rng(int(g["seed"]))
        self.g, self.rng = g, rng
        self.hills = Hills(rng, 14, (3.0, 10.0))
        second = Hills(rng, 9, (3.0, 10.0))
        p, f = ball(int(g["mesh"]))
        q, t = ball(int(g["standard"]))
        if "irregular" in g:
            p, f = irregular(p, float(g["irregular"]), rng)
            q, t = irregular(q, float(g["irregular"]), rng)
        turn = rotation(rng) if "turn" in g else np.eye(3)
        push = Hills(rng, 6, (2.0, 5.0))
        ways = unit(rng.uniform(-1, 1, (6, 3)))
        much = float(g.get("bend", 0))
        while True:
            self.truth = unit(p @ turn.T + much * push.each(p @ turn.T) @ ways)
            if (side(self.truth, f) > 0).all():
                break
            much /= 2
        self.turned = p @ turn.T
        own = [self.hills(self.truth), second(self.truth)]
        if "noise" in g:
            own = [m + float(g["noise"]) * m.std() * rng.uniform(-1, 1, len(m)) for m in own]
        theirs = [self.hills(q), second(q)]
        n = 2 if "second" in g else 1
        self.radius = float(g.get("radius", 100))
        self.clean = p.copy()
        if "pressed" in g:
            for v in rng.choice(len(p), int(g["pressed"]), replace=False):
                w = f[(f == v).any(1)][0]
                w = int(w[w != v][0])
                p[v] = unit(1.5 * p[w] - 0.5 * p[v])
        self.points, self.faces = p, f
        self.own, self.theirs = own[:n], theirs[:n]
        self.standard = (q * 100, t)
        kw: dict = {"finest": int(g["finest"])}
        if "gentle" in g:
            kw["distortion"] = "gentle"
        if "prices" in g:
            kw.pop("distortion", None)
            kw["prices"] = tuple(float(v) for v in g["prices"].split(","))
        if "still" in g:
            kw["rotation"] = False
        if "second" in g:
            kw["importance"] = [1.0, float(g["second"])]
        if "hole" in g:
            middle = unit(rng.uniform(-1, 1, 3))
            kw["weight"] = (p @ middle < 1 - 2 * float(g["hole"])).astype(float)
        self.kw = kw
        self.threads = int(rng.integers(2, 4))

    def args(self) -> list:
        return [(self.points * self.radius, self.faces), self.own, self.standard, self.theirs]


def call(args, kw):
    """The registration and what it warned of."""
    import larmorx as lx

    with warnings.catch_warnings(record=True) as said:
        warnings.simplefilter("always")
        done = lx.surface.register(*args, **kw)
    return done, [str(w.message) for w in said]


def apart(a: np.ndarray, b: np.ndarray, weight: np.ndarray) -> float:
    """How far two places of each vertex lie apart on average (mm on a sphere of 100 mm)."""
    return float(100 * np.average(np.linalg.norm(unit(a) - unit(b), axis=1), weights=weight))


def areas(p: np.ndarray, f: np.ndarray) -> np.ndarray:
    """Each vertex's share of the triangles around it."""
    a, b, c = (p[f[:, k]] for k in range(3))
    s = np.linalg.norm(np.cross(b - a, c - a), axis=1) / 6
    return sum(np.bincount(f[:, k], s, len(p)) for k in range(3))


def changes(p: np.ndarray, q: np.ndarray, f: np.ndarray) -> tuple[float, float]:
    """The mean change of area and of shape, from each triangle's linear map (singular values)."""
    p, q = unit(p), unit(q)
    sound = (side(p, f) > 0) & (side(q, f) > 0)
    f = f[sound]

    def flat(x):
        a, b, c = (x[f[:, k]] for k in range(3))
        u, v = b - a, c - a
        e = unit(u)
        w = v - np.einsum("ij,ij->i", v, e)[:, None] * e
        # columns: the two sides in the triangle's own plane
        m = np.zeros((len(f), 2, 2))
        m[:, 0, 0] = np.linalg.norm(u, axis=1)
        m[:, 0, 1] = np.einsum("ij,ij->i", v, e)
        m[:, 1, 1] = np.linalg.norm(w, axis=1)
        return m

    a, b = flat(p), flat(q)
    s = np.linalg.svd(b @ np.linalg.inv(a), compute_uv=False)
    w = np.linalg.det(a)
    area = np.abs(np.log2(s[:, 0] * s[:, 1]))
    shape = np.log2(s[:, 0] / s[:, 1])
    return float(np.average(area, weights=w)), float(np.average(shape, weights=w))


# ------------------------------------------------------------------------------------------------
# The checks


def right(g: dict, checks) -> None:
    x = Person(g)
    done, said = call(x.args(), {**x.kw, "n_threads": 1})
    p = done.sphere.points
    checks("every position a number", bool(np.isfinite(p).all()))
    radius = np.linalg.norm(p, axis=1)
    checks("radius 100", bool(np.abs(radius - 100).max() < 1e-6), value=float(radius.max()))
    over = int((side(p.astype(np.float32).astype(float), x.faces) <= 0).sum())
    checks("nothing turned over", over == 0 == done.turned_over_left, value=over)
    found = int((side(x.points, x.faces) <= 0).sum())
    checks(
        "what arrives turned over is found", found == 0 or done.turned_over_found > 0, value=found
    )
    other, _ = call(x.args(), {**x.kw, "n_threads": x.threads})
    checks("another number of threads", bool(np.array_equal(other.sphere.points, p)))
    checks("agreement within -1 and 1", all(-1 <= v <= 1 for v in done.agreement))

    weight = areas(x.clean, x.faces) * x.kw.get("weight", 1.0)
    # the hills at the places found, against the person's map: the agreement, seen without any mesh
    seen = x.hills(unit(p))
    mine = np.cov(seen, x.own[0], aweights=weight)
    mine = mine[0, 1] / np.sqrt(mine[0, 0] * mine[1, 1])
    # (a map of noise is averaged on the mesh, and agrees better there)
    low, high = done.agreement[0] - (0.12 if "noise" in g else 0.05), done.agreement[0] + 0.05
    checks("agreement", low <= mine <= high, value=float(mine), detail=f"{done.agreement[0]:.4f}")
    if "pressed" not in g:
        area, shape = changes(x.points, p, x.faces)
        checks("area changed", abs(area - done.area_mean) < 1e-6, value=area - done.area_mean)
        checks("shape changed", abs(shape - done.shape_mean) < 1e-6, value=shape - done.shape_mean)

    # nearer to the truth than the best turn of all (found from the truth itself)
    known = weight > 0
    u, _, vt = np.linalg.svd((x.truth * weight[:, None]).T @ x.clean)
    best = u @ np.diag([1, 1, np.linalg.det(u @ vt)]) @ vt
    turned = apart(x.clean @ best.T, x.truth, weight)
    left = apart(p, x.truth, weight)
    text = f"{left:.2f} mm, the best turn {turned:.2f} mm, ambiguity {done.ambiguity:.2f}"
    # (noise pulls too, and without a price nothing holds a vertex along a line of one height; at a price as high
    # as 5 little but a turn is left, and the best one for the map is not the best one for the places)
    free = g.get("prices") == "0,0,0"
    turned *= 1.4 if g.get("prices") == "5,5,0" else 1
    more = 0.7 + 5 * float(g.get("noise", 0)) + (0.8 if "pressed" in g else 0)
    if not free:
        checks(
            "nearer to the truth", left < max(1.05 * turned, turned + more), value=left, detail=text
        )
    clear = not done.ambiguity > 0.75
    checks("no warning", not said or not clear, detail="; ".join(said)[:300])
    checks("the place stands out", clear, value=done.ambiguity)

    # changes of the input that say nothing new
    a, b = x.rng.uniform(0.01, 50), x.rng.uniform(-100, 100)
    args = x.args()
    args[1] = [a * m + b for m in x.own]
    away = apart(call(args, x.kw)[0].sphere.points, p, weight)
    if not free:
        checks("another gain and offset", away < 1e-3, value=away)
    order, back = x.rng.permutation(len(p)), np.empty(len(p), int)
    back[order] = np.arange(len(p))
    kw = {k: (v[order] if k == "weight" else v) for k, v in x.kw.items()}
    args = x.args()
    faces = back[x.faces][x.rng.permutation(len(x.faces))]
    args[:2] = [(args[0][0][order], faces), [m[order] for m in x.own]]
    again = call(args, kw)[0].sphere.points[back]
    away = apart(again, p, weight)
    # (what is laid out anew begins from the order of the vertices)
    if done.turned_over_found == 0:
        checks("the vertices in another order", away < 1e-3, value=away)
    if "still" not in g and clear and known.mean() > 0.6 and not free:
        args = x.args()
        args[0] = (args[0][0] @ rotation(x.rng).T, x.faces)
        otherwise = call(args, x.kw)[0]
        away = apart(otherwise.sphere.points, p, weight)
        less = abs(otherwise.agreement[0] - done.agreement[0])
        checks(
            "arriving turned otherwise",
            less < 0.005 and away < 0.5,
            value=away,
            detail=f"{less:.5f}",
        )


def write(path: Path, surface, values, how: str, encoding: str, half: str) -> tuple[Path, Path]:
    """A surface's and a map's files: GIFTI, or FreeSurfer's own."""
    import nibabel as nib

    points, faces = surface
    if how == "freesurfer":
        a, b = path.with_name(f"{path.name}.sphere"), path.with_name(f"{path.name}.map")
        nib.freesurfer.write_geometry(a, points, faces)
        nib.freesurfer.write_morph_data(b, values)
        return a, b
    arrays = [
        nib.gifti.GiftiDataArray(
            points.astype(np.float32), "NIFTI_INTENT_POINTSET", encoding=encoding
        ),
        nib.gifti.GiftiDataArray(
            faces.astype(np.int32), "NIFTI_INTENT_TRIANGLE", encoding=encoding
        ),
    ]
    meta = nib.gifti.GiftiMetaData({"AnatomicalStructurePrimary": half} if half else {})
    a, b = path.with_name(f"{path.name}.surf.gii"), path.with_name(f"{path.name}.shape.gii")
    nib.save(nib.gifti.GiftiImage(darrays=arrays, meta=meta), a)
    one = nib.gifti.GiftiDataArray(
        values.astype(np.float32), "NIFTI_INTENT_SHAPE", encoding=encoding
    )
    nib.save(nib.gifti.GiftiImage(darrays=[one]), b)
    return a, b


def damaged(path: Path, how: str, rng) -> None:
    data = bytearray(path.read_bytes())
    if how == "cut":
        data = data[: int(rng.integers(1, len(data)))]
    elif how == "byte":
        for k in rng.integers(0, len(data), 3):
            data[k] = int(rng.integers(0, 256))
    else:
        data = b"" if how == "empty" else b"a few words, and no surface\n" * 40
    path.write_bytes(data)


def files(g: dict, checks) -> None:
    import larmorx as lx
    from larmorx import _core

    x = Person(g)
    x.radius = 100.0
    rng = x.rng
    kinds = [str(rng.choice(["gifti", "gifti", "freesurfer"])) for _ in range(2)]
    codes = [f"GIFTI_ENCODING_{rng.choice(ENCODINGS)}" for _ in range(2)]
    half = str(rng.choice(["CortexLeft", "CortexRight", ""]))
    with tempfile.TemporaryDirectory(prefix="lx dt surface_") as t:
        here = Path(t)
        s, m = write(here / "own", (x.points * 100, x.faces), x.own[0], kinds[0], codes[0], half)
        r, n = write(here / "standard", x.standard, x.theirs[0], kinds[1], codes[1], half)
        kw = {k: v for k, v in x.kw.items() if k in ("finest", "distortion", "rotation")}
        argv = ["--sphere", str(s), "--map", str(m), "--reference-sphere", str(r)]
        argv += ["--reference-map", str(n), "--out", str(here / "out.surf.gii")]
        argv += [f"--finest={kw['finest']}"]
        argv += ["--distortion", "gentle"] if "distortion" in kw else []
        argv += ["--no-rotation"] if "rotation" in kw else []
        if "strict" in g:
            argv, kw = [*argv, "--strict"], {**kw, "strict": True}
        if "damage" in g:
            damaged([s, m, r, n][rng.integers(4)], g["damage"], rng)
        else:
            surface, values = lx.surface.read_surface(s), lx.surface.read_map(m)
            # (nibabel writes six digits after the point as text)
            near = 2e-6 if kinds[0] == "gifti" and codes[0].endswith("ASCII") else 0
            same = np.abs(surface.points - (x.points * 100).astype(np.float32)).max() <= 10 * near
            checks("the surface read", bool(same) and np.array_equal(surface.faces, x.faces))
            same = np.abs(values - x.own[0].astype(np.float32)).max() <= near
            checks("the map read", bool(same))
        try:
            done, said = call([s, m, r, n], kw)
            words = ""
        except (ValueError, OSError) as e:
            done, said, words = None, [], str(e)
        code, out, err = _core.cli_main(["larmorx", "surface", "register", *argv])
        written = (here / "out.surf.gii").is_file()
        checks(
            "the same outcome",
            code == (0 if done else 1),
            value=code,
            detail=f"{words} | {err}"[:400],
        )
        checks("a file only with an end", written == (code == 0))
        if done is None:
            checks(
                "said in words", len(words) > 8 and err.startswith("error: "), detail=words[:300]
            )
            checks(
                "refused only what is damaged", "damage" in g or "strict" in g, detail=words[:300]
            )
            return
        text = lx.surface.read_surface(here / "out.surf.gii")
        same = np.array_equal(text.points, done.sphere.points.astype(np.float32))
        checks("the command line's file", same and np.array_equal(text.faces, done.sphere.faces))
        checks("the command line's warnings", len(said) == err.count("warning: "), detail=err[:300])
        if "damage" not in g:
            # (a file named own.sphere does not say it; the standard's may)
            checks("which half", text.structure == (half if "gifti" in kinds else ""))
        shown = re.search(r"after the movement: +(-?[\d.]+)", out)
        near = shown is not None and abs(float(shown[1]) - done.agreement[0]) < 6e-4
        checks("the agreement printed", near, detail=out[:200])


def mask(g: dict, checks) -> None:
    import nibabel as nib
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import dijkstra

    import larmorx as lx

    rng = np.random.default_rng(int(g["seed"]))
    shape = tuple(int(g[f"n{k}"]) for k in "xyz")
    zooms = rng.uniform(1.5, 6, 3)
    turn = rotation(rng) if "oblique" in g else np.eye(3)
    if "flipped" in g:
        turn = turn @ np.diag([-1, 1, 1])
    affine = np.eye(4)
    affine[:3, :3] = turn * zooms
    affine[:3, 3] = rng.uniform(-20, 20, 3) - affine[:3, :3] @ ((np.array(shape) - 1) / 2)
    # an uneven ball about as large as the image, and one a few mm around it
    p, f = ball(int(g["mesh"]))
    size = 0.4 * float((np.array(shape) * zooms).mean())
    # (a little beside the image's middle: no vertex on the border between two voxels)
    middle = affine[:3, :3] @ ((np.array(shape) - 1) / 2) + affine[:3, 3] + rng.uniform(-1, 1, 3)
    hills = Hills(rng, 5, (2.0, 8.0))
    white = middle + p * (size * (1 + 0.15 * hills(p)))[:, None]
    pial = white + p * rng.uniform(1, 4, (len(p), 1))
    at = np.stack(np.indices(shape), -1).reshape(-1, 3)
    centre = at[rng.integers(len(at))]
    reach = 0 if "one voxel" in g else rng.uniform(0, max(shape) / 2)
    data = (np.linalg.norm(at - centre, axis=1) <= reach).reshape(shape)
    lesion = data.copy()
    kind = "float32" if "nan outside" in g else g.get("dtype", "uint8")
    data = data.astype(kind)
    if "nan outside" in g:
        data[~lesion & (rng.random(shape) < 0.5)] = np.nan
    margin = float(g.get("margin", 0))
    surfaces = [lx.surface.Surface(s, f) for s in (white, pial)]
    given = lx.surface.lesion_weight((data, affine), *surfaces, margin=margin)

    back = np.linalg.inv(affine)
    hidden = np.zeros(len(p), bool)
    for t in (0, 0.25, 0.5, 0.75, 1):
        v = nib.affines.apply_affine(back, (1 - t) * white + t * pial) + 0.5
        i = np.floor(v).astype(int)
        inside = ((i >= 0) & (i < shape)).all(1)
        hidden[inside] |= lesion[tuple(i[inside].T)]
    if margin > 0 and hidden.any():
        half = (white + pial) / 2
        a, b = np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]]).T
        far = np.linalg.norm(half[a] - half[b], axis=1)
        graph = coo_matrix((far, (a, b)), (len(p),) * 2).tocsr()
        # (a closed surface has each side once in each direction: nothing is summed twice)
        along = dijkstra(graph, indices=np.flatnonzero(hidden), min_only=True)
        hidden = along <= margin
    wrong = int(((given == 0) != hidden).sum())
    checks(
        "the weight against numpy's", wrong == 0, value=wrong, detail=f"{int(hidden.sum())} hidden"
    )
    checks("0 and 1 alone", set(np.unique(given)) <= {0.0, 1.0})
    if data.dtype != bool:
        with tempfile.TemporaryDirectory(prefix="lx dt mask_") as t:
            path = Path(t) / "mask.nii.gz"
            nib.save(nib.Nifti1Image(data, affine), path)
            stored = nib.load(path).affine
            from_file = lx.surface.lesion_weight(path, *surfaces, margin=margin)
            again = lx.surface.lesion_weight((data, stored), *surfaces, margin=margin)
        checks("the mask's file", bool(np.array_equal(from_file, again)))


def broken(g: dict, checks) -> None:
    what = g["broken"]
    x = Person(g)
    rng, n = x.rng, len(x.points)
    args, kw = x.args(), x.kw
    (points, faces), own, (theirs, triangles), reference = args
    faces, points, own = faces.copy(), points.copy(), [m.copy() for m in own]
    v, t = int(rng.integers(n)), int(rng.integers(len(faces)))
    if what == "map nan":
        own[-1][v] = rng.choice([np.nan, np.inf, -np.inf])
    elif what == "map short":
        own[-1] = own[-1][: int(rng.integers(0, n))]
    elif what == "map constant":
        own[0] = np.full(n, rng.uniform(-5, 5))
    elif what == "map huge":
        own[0] = own[0] * 10.0 ** rng.choice([200, -200])
    elif what == "map noise":
        own, reference = [rng.uniform(-1, 1, n)], reference[:1]
        kw.pop("importance", None)
    elif what == "map sign":
        own = [-m for m in own]
    elif what == "reference constant":
        reference = [np.zeros(len(theirs)), *reference[1:]]
    elif what.startswith("position"):
        points[v, rng.integers(3)] = np.nan if what.endswith("nan") else np.inf
    elif what == "squashed":
        points = points * unit(rng.uniform(0.3, 1, 3)) * [1, 1, 1.5]
    elif what == "off its centre":
        points = points + x.radius * rng.uniform(0.02, 2) * unit(rng.uniform(-1, 1, 3))
    elif what == "faces inwards":
        faces = faces[:, ::-1]
    elif what == "mirrored":
        points = points * [-1, 1, 1]
    elif what == "open":
        faces = np.delete(
            faces, np.arange(t, t + rng.integers(1, len(faces) // 2)) % len(faces), axis=0
        )
    elif what == "reference open":
        triangles = triangles[: -int(rng.integers(1, len(triangles) // 2))]
    elif what == "vertex twice":
        faces[t, 0] = faces[t, 1]
    elif what == "vertex too high":
        faces[t, 0] = n + rng.integers(1000)
    elif what == "vertex below 0":
        faces[t, 0] = -1 - rng.integers(1000)
    elif what == "other positions":
        points = points[rng.permutation(n)]
    elif what == "weight zero":
        kw["weight"] = np.zeros(n)
    elif what == "weight above 1":
        kw["weight"] = np.full(n, 1.5)
    elif what == "weight nan":
        kw["weight"] = np.where(np.arange(n) == v, np.nan, 1.0)
    elif what == "weight short":
        kw["weight"] = np.ones(n - 1)
    elif what == "importance zero":
        kw["importance"] = [0.0] * len(own)
    elif what == "importance many":
        kw["importance"] = [1.0] * (len(own) + 1)
    elif what == "importance below 0":
        kw["importance"] = [-1.0]
    elif what == "prices two":
        kw["prices"] = (1.0, 1.0)
    elif what == "prices below 0":
        kw["prices"] = (1.0, float(rng.choice([-1, np.nan, np.inf])), 1.0)
    elif what == "prices huge":
        kw["prices"] = (1e300, 1.0, 1.0)
    elif what == "distortion name":
        kw["distortion"] = "Gentle"
    elif what.startswith("finest"):
        kw["finest"] = int(what.split()[1])
    elif what == "threads below 0":
        kw["n_threads"] = -int(rng.integers(1, 100))
    elif what == "maps none":
        own, reference = [], []
        kw.pop("importance", None)
    elif what == "maps two":
        own = [*own, own[0]]
    args = [(points, faces), own, (theirs, triangles), reference]
    if what == "no reference":
        args = args[:2]
    elif what == "both references":
        kw["reference"] = "fsLR"
    elif what == "no such file":
        args[0] = "/no such folder/lh.sphere"
    wanted = WRONG[what]
    try:
        done, said = call(args, kw)
        how, text = "warning", " / ".join(said)
        if what == "map sign" and not said and done.agreement[0] > 0.85:
            return  # these hills look like their own hollows once turned: a drawn map may, a cortex does not
    except (ValueError, OSError) as e:
        how, text = "error", str(e)
    if wanted.startswith("~"):
        # (without the search nothing is compared, and nothing is said)
        fine = kw.get("rotation") is False or bool(re.search(wanted[1:], text))
        checks("warned of", how == "warning" and fine, detail=f"{how}: {text}"[:300])
        if fine and text:
            try:
                call(args, {**kw, "strict": True})
                checks("strict", False, detail="no error")
            except ValueError as e:
                checks("strict", bool(re.search(wanted[1:], str(e))), detail=str(e)[:300])
    else:
        fine = how == "error" and bool(re.search(wanted, text))
        checks("refused in words", fine, detail=f"{how}: {text}"[:300])


def run(impl: str):
    kinds = {"right": right, "files": files, "mask": mask, "wrong": broken}

    def run_case(c, checks) -> None:
        kinds[c.payload["kind"]](c.payload, checks)

    return run_case


TOOL = Tool(
    name="surface-register",
    title="Surface registration (larmorx's own)",
    suite="surface-register",
    implementations=("own",),
    draw=draw,
    case=case,
    run=run,
    exact_checks=(),
    timeout=120,
    weight=1.0,
    family="python",
    payload_fields=(),
)
