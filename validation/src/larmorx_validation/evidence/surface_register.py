# SPDX-License-Identifier: Apache-2.0
"""The evidence page of ``lx.surface.register``, LARMORX's own registration of cortical surfaces, beside MSM's and
FreeSurfer's.

It copies no program, so nothing here is "the same" or "different from the original": the page shows what each of the
three registrations does to the same people, and the measures that judge them. The people, the registrations and every
number come from the bench (``validation/investigations/surface-registration/``: its ``results/*.json``, and the spheres
under ``oracles/inputs/surface-registration/heads``); this module draws them on one surface and computes no measure of
its own but the maps:

- the surface is the average middle surface of the bench's sixty people in the public domain (``standard_heads.json``),
  laid on fsLR by ``lx.surface.register``, on a regular mesh of 40,962 points (level 6 of an icosahedron split in four);
  *inflated*: the same, each point many times moved to its neighbours' middle;
- a person's map is read where a registration lays the person's cortex, between the corners of the triangle found.

A page of surfaces has ``meshes`` (a mesh's triangles and shapes) and ``surfaces`` (worked examples: panels, and outputs with
one map a panel), both drawn by the site's ``static/js/surface.js``; a map is stored as 16-bit integers with a scale, one
32,000th of its window or finer; -32768 is a place without a value.
"""

from __future__ import annotations

import hashlib
import io
import json
import statistics
import sys

import numpy as np

from larmorx_validation.evidence import core

BENCH = "validation/investigations/surface-registration"
PAGE = "surface-register"
UNKNOWN = -32768
LEVEL = 6

#: Each registration: its name, its mark and colour on the page, and what it is.
METHODS = {
    "standard": ("The standard", "input", "fsLR's average"),
    "rotation": ("Only turned", "input", "where every method starts"),
    "freesurfer": ("FreeSurfer", "freesurfer", "mris_register, carried to fsLR as sMRIPrep does"),
    "msm": ("MSM", "msm", "fMRIPrep's program and settings"),
    "msm-weighted": ("MSM, lesion left out", "msm", "its own --inweight; fMRIPrep gives none"),
    "gentle": ("LARMORX, gentle", "gentle", "distortion='gentle'"),
    "gentle-w": ("LARMORX, gentle, lesion left out", "gentle", "with lesion_weight"),
    "ours": ("LARMORX, moderate", "own", "the default"),
    "ours-w": ("LARMORX, moderate, lesion left out", "own", "with lesion_weight"),
}
#: Colour scales, in nine steps from low to high, the same on light and dark paper.
SCALES = {
    # folds: the sulci dark, the gyri light
    "folds": [
        "#2b2722",
        "#443f38",
        "#5f5950",
        "#7d766b",
        "#9a9387",
        "#b5aea1",
        "#cdc6b8",
        "#e2dccf",
        "#f4efe4",
    ],
    # half to twice: blue, paper, apricot
    "change": [
        "#1f4fb8",
        "#467dea",
        "#7fa3ef",
        "#b9c8ea",
        "#ddd5c4",
        "#ecc3a0",
        "#e09a63",
        "#c76717",
        "#8c3f06",
    ],
    # more is worse: paper to deep apricot
    "worse": [
        "#ece6d9",
        "#efd5b9",
        "#edbf94",
        "#e5a56c",
        "#d98945",
        "#c76f22",
        "#aa570f",
        "#884207",
        "#632e03",
    ],
    # more is better: deep blue to paper, so that what is missing stands out
    "better": [
        "#1b2f5c",
        "#24448a",
        "#3059b4",
        "#4a74d0",
        "#6f92de",
        "#97b1e6",
        "#bccaea",
        "#d9dde4",
        "#ece6d9",
    ],
}


# ------------------------------------------------------------------------------------------- the bench


def bench(ctx: core.Context):
    """The bench's own modules (``common``, ``measure``, ``tables``)."""
    folder = str(ctx.repo / BENCH)
    if folder not in sys.path:
        sys.path.insert(0, folder)
    import common
    import measure
    import tables

    return common, measure, tables


def icosphere(level: int) -> tuple[np.ndarray, np.ndarray]:
    """The icosahedron split in four ``level`` times, on the unit sphere."""
    g = (1 + 5**0.5) / 2
    p = [
        (-1, g, 0),
        (1, g, 0),
        (-1, -g, 0),
        (1, -g, 0),
        (0, -1, g),
        (0, 1, g),
        (0, -1, -g),
        (0, 1, -g),
    ]
    p += [(g, 0, -1), (g, 0, 1), (-g, 0, -1), (-g, 0, 1)]
    f = "0 11 5 0 5 1 0 1 7 0 7 10 0 10 11 1 5 9 5 11 4 11 10 2 10 7 6 7 1 8 3 9 4 3 4 2 3 2 6 3 6 8 3 8 9 4 9 5 2 4 11"
    f = np.array((f + " 6 2 10 8 6 7 9 8 1").split(), dtype=np.int64).reshape(-1, 3)
    p = np.array(p) / np.linalg.norm(p[0])
    for _ in range(level):
        edges = np.sort(np.concatenate([f[:, [1, 2]], f[:, [2, 0]], f[:, [0, 1]]]), axis=1)
        ends, back = np.unique(edges, axis=0, return_inverse=True)
        a, b, c = back.reshape(3, -1) + len(p)
        new = p[ends[:, 0]] + p[ends[:, 1]]
        p = np.concatenate([p, new / np.linalg.norm(new, axis=1, keepdims=True)])
        x, y, z = f.T
        f = np.concatenate([np.stack(t, 1) for t in ((x, c, b), (y, a, c), (z, b, a), (a, b, c))])
    return p, f


class Bench:
    """What the page draws from: the bench's people, laid on the page's mesh by each method."""

    def __init__(self, ctx: core.Context):
        self.ctx = ctx
        self.common, self.measure, self.tables = bench(ctx)
        self.points, self.faces = icosphere(LEVEL)
        self.sources: dict[str, dict] = {}
        self.cache = ctx.cache / PAGE

    def result(self, name: str) -> dict:
        path = self.ctx.repo / BENCH / "results" / f"{name}.json"
        data = path.read_bytes()
        self.sources[name] = {
            "path": f"{BENCH}/results/{name}.json",
            "sha256": hashlib.sha256(data).hexdigest(),
        }
        return json.loads(data)

    def kept(self, name: str, make):
        """``make()``'s arrays, kept in the figures cache (keyed by this module's text for the maps' definition)."""
        path = self.cache / f"{name}.npz"
        if not path.is_file():
            if not self.ctx.compute:
                raise FileNotFoundError(path)
            self.ctx.log(f"{PAGE}: {name}")
            path.parent.mkdir(parents=True, exist_ok=True)
            np.savez_compressed(path, **make())
        with np.load(path) as z:
            return {k: z[k] for k in z.files}

    # ------------------------------------------------------------------------------- one person

    def laid(self, head: str, hemi: str, method: str):
        """The person, and where the page's mesh falls on the person's: triangles and weights."""
        c = self.common
        h = self.measure.head_of(head, hemi)
        moved, faces = c.read_surface(c.folder(head, hemi) / f"{method}.surf.gii")
        face, weight = c.Locator(moved, faces).find(self.points)
        return h, moved, faces, face, weight

    def person(self, head: str, hemi: str, method: str) -> dict:
        """One person's maps after one registration, on the page's mesh."""
        c = self.common
        h, moved, faces, face, weight = self.laid(head, hemi, method)
        cortex = h.maps["cortex"]
        out = {}
        for name in ("sulc", "curv"):
            v = h.maps[name]
            v = (v - v[cortex].mean()) / v[cortex].std()
            out[name] = c.sample(v, faces, face, weight)
        # FreeSurfer's curvature grows into the sulci, the standard's depth onto the gyri
        out["curv"] = -out["curv"]
        j, r, share = c.distortion(h.sphere, moved, faces)
        whole = np.maximum(np.bincount(faces.ravel(), np.repeat(share, 3), len(moved)), 1e-12)
        logs = {
            "area": np.log2(np.clip(np.abs(j), 2**-6, 2**6)),
            "shape": np.log2(np.clip(r, 1, 2**6)),
        }
        for name, log in logs.items():
            v = np.bincount(faces.ravel(), np.repeat(log * share, 3), len(moved)) / whole
            out[name] = c.sample(v, faces, face, weight)
        known = c.sample(cortex.astype(float), faces, face, weight) > 0.999
        lesion = c.folder(head, hemi) / "lesion.npz"
        if lesion.is_file():
            with np.load(lesion) as z:
                inside = (z["rim"] <= 0).astype(float)
            out["lesion"] = c.sample(inside, faces, face, weight)
        out = {k: v.astype(np.float32) for k, v in out.items()}
        return {**out, "known": known}

    def people(self, head: str, hemi: str, methods) -> dict[str, dict]:
        return {
            m: self.kept(f"{head}-{hemi}-{m}", lambda m=m: self.person(head, hemi, m))
            for m in methods
        }

    def standard(self, hemi: str) -> np.ndarray:
        """The standard's folds: spread 1 over fsLR's cortex, with the mask of the person's cortex left to the panels."""
        c = self.common
        big, faces = c.read_surface(c.ref_sphere(hemi))
        face, weight = c.Locator(big, faces).find(self.points)
        v = c.read_map(c.ref_sulc(hemi))
        return c.sample((v - v.mean()) / v.std(), faces, face, weight)

    # --------------------------------------------------------------------------------- the surface

    def average(self, hemi: str) -> dict:
        """The sixty people's average middle surface (each brought onto the running mean by an affine transform)."""
        c = self.common
        people = []
        for head in c.STANDARD:
            done = json.loads((c.folder(head, hemi) / "ours.json").read_text(encoding="utf-8"))
            if "warning" in done["printed"]:
                continue
            h, _, faces, face, weight = self.laid(head, hemi, "ours")
            p = c.sample(h.maps["middle"].astype(float), faces, face, weight)
            people.append(p - p.mean(0))
        mean = np.mean(people, 0)
        for _ in range(3):
            fitted = []
            for p in people:
                base = np.c_[p, np.ones(len(p))]
                fitted.append(base @ np.linalg.lstsq(base, mean, rcond=None)[0])
            mean = np.mean(fitted, 0)
        # an average of positions is smaller than the people: their mean size back
        size = np.mean([np.sqrt((p**2).sum(1).mean()) for p in people])
        mean *= size / np.sqrt((mean**2).sum(1).mean())
        return {"folded": mean, "inflated": self.inflate(mean), "people": np.array(len(people))}

    def inflate(self, p: np.ndarray, times: int = 260) -> np.ndarray:
        a = np.concatenate([self.faces[:, [0, 1]], self.faces[:, [1, 2]], self.faces[:, [2, 0]]])
        both, near = a.T
        count = np.bincount(both, minlength=len(p))[:, None]
        size = self.common.face_areas(p, self.faces).sum()
        for k in range(times):
            mean = np.stack([np.bincount(both, p[near, d], len(p)) for d in range(3)], 1) / count
            p = p + 0.85 * (mean - p)
            if k % 20 == 19:
                p *= np.sqrt(size / self.common.face_areas(p, self.faces).sum())
        return p * 0.8

    # ------------------------------------------------------------------------------------ many people

    def parcels(self, heads, hemi: str, method: str) -> dict:
        """At each place the share of the pairs of people with the same parcel drawn by hand there."""
        c = self.common
        counts = np.zeros((len(self.points), 32))
        folds = []
        for head in heads:
            h, _, faces, face, weight = self.laid(head, hemi, method)
            label = c.sample_label(h.maps["drawn"], faces, face, weight)
            counts[np.arange(len(label)), label] += 1  # (the last column: none)
            v = h.maps["curv"]
            v = -(v - v[h.maps["cortex"]].mean()) / v[h.maps["cortex"]].std()
            folds.append(c.sample(v, faces, face, weight))
        n = len(heads)
        none = counts[:, 31]
        both = (counts[:, :31] * (counts[:, :31] - 1)).sum(1)
        pairs = n * (n - 1) - none * (none - 1)
        share = np.where(none < n / 2, both / np.maximum(pairs, 1), np.nan)
        return {"share": share.astype(np.float32), "curv": np.mean(folds, 0).astype(np.float32)}

    def moved(self, head: str, hemi: str, method: str) -> dict:
        """How far each place's cortex lands from where the same method lays it without the lesion (mm)."""
        c = self.common
        plain = method.split("-")[0]
        h, whole, faces, face, weight = self.laid(head, hemi, plain)
        hurt, _ = c.read_surface(c.folder(f"{head}-lesion", hemi) / f"{method}.surf.gii")
        there = c.on_sphere(c.sample(c.on_sphere(hurt, 1.0), faces, face, weight), 1.0)
        half = np.linalg.norm(there - self.points, axis=1) / 2
        with np.load(c.folder(f"{head}-lesion", hemi) / "lesion.npz") as z:
            rim = c.sample(z["rim"].astype(float), faces, face, weight)
        mm = 200 * np.arcsin(np.clip(half, 0, 1))
        known = c.sample(h.maps["cortex"].astype(float), faces, face, weight) > 0.999
        return {"mm": np.where(known & (rim > 0), mm, np.nan).astype(np.float32)}


# ------------------------------------------------------------------------------------------- the page's data


def stored(ctx, values: np.ndarray, window) -> dict:
    """A map as 16-bit integers with a scale."""
    top = float(np.nanmax(np.abs(values)))
    scale = max(top, max(abs(w) for w in window)) / 32000
    whole = np.full(len(values), UNKNOWN, np.int16)
    good = np.isfinite(values)
    whole[good] = np.round(values[good] / scale).astype(np.int16)
    return core.blob(ctx, whole, scale=float(f"{scale:.9g}"))


def poster(
    b: Bench, shape: np.ndarray, values: np.ndarray, scale: list[str], window, side: float
) -> str:
    """A panel's still picture: the surface from outside, on nothing (it lies on light and dark paper)."""
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    from matplotlib.collections import PolyCollection
    from matplotlib.colors import LinearSegmentedColormap, to_rgba
    from PIL import Image

    faces = b.faces
    p0, p1, p2 = (shape[faces[:, k]] for k in range(3))
    normal = np.cross(p1 - p0, p2 - p0)
    normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)
    front = normal[:, 0] * side > 0
    order = np.flatnonzero(front)[np.argsort((p0 + p1 + p2)[front, 0] * side)]
    v = values[faces].mean(1)
    x = np.clip((v - window[0]) / (window[1] - window[0]), 0, 1)
    colour = LinearSegmentedColormap.from_list("page", scale)(np.nan_to_num(x))
    colour[~np.isfinite(v)] = to_rgba("#a59d8f")
    colour[:, :3] *= (0.58 + 0.42 * np.clip(normal[:, 0] * side, 0, 1))[:, None]
    flat = np.stack([shape[:, 1] * side, shape[:, 2]], axis=1)
    fig = plt.figure(figsize=(4.4, 3.3), dpi=100)
    ax = fig.add_axes((0, 0, 1, 1))
    ax.add_collection(
        PolyCollection(
            flat[faces[order]], facecolors=colour[order], edgecolors=colour[order], linewidths=0.25
        )
    )
    # (the viewer's own scale: 170 mm across, 127.5 up and down)
    ax.set_xlim(-92, 92)
    ax.set_ylim(-69, 69)
    ax.axis("off")
    raw = io.BytesIO()
    fig.savefig(raw, transparent=True)
    plt.close(fig)
    raw.seek(0)
    out = io.BytesIO()
    Image.open(raw).save(out, "WEBP", lossless=True, quality=100, method=6)
    return core.put(b.ctx, out.getvalue(), "webp")


class Example:
    """A worked example: panels, and outputs with one map a panel."""

    def __init__(
        self, b: Bench, shapes: dict, ident: str, title: str, what: str, panels: list[str], **more
    ):
        self.b, self.shapes = b, shapes
        rows = [
            {"id": m, "label": METHODS[m][0], "mark": METHODS[m][1], "note": METHODS[m][2]}
            for m in panels
        ]
        self.doc = {
            "id": ident,
            "title": title,
            "what": what,
            "panels": rows,
            "outputs": [],
            **more,
        }

    def add(
        self,
        ident: str,
        label: str,
        says: str,
        maps: dict,
        window,
        scale: str,
        ends,
        hemi: str,
        **more,
    ) -> None:
        """``maps``: a panel's map; ``more["numbers"]``: a panel's number; ``more["lesion"]``: a panel's lesion (0 to 1)."""
        lesion = more.pop("lesion", {})
        out = {
            "id": ident,
            "label": label,
            "says": says,
            "mesh": hemi,
            "window": list(window),
            "scale": scale,
        }
        out |= {"ends": list(ends), "maps": {}, **more}
        first = not self.doc["outputs"]
        side = 1.0 if hemi == "R" else -1.0
        for m, v in maps.items():
            out["maps"][m] = stored(self.b.ctx, v, window)
            if m in lesion:
                inside = np.round(np.clip(lesion[m], 0, 1) * 255).astype(np.uint8)
                out["maps"][m]["lesion"] = core.blob(self.b.ctx, inside)
            if first:
                shape = self.shapes[hemi]["inflated"]
                out["maps"][m]["poster"] = poster(self.b, shape, v, SCALES[scale], window, side)
        self.doc["outputs"].append(out)


FOLDS = "How deep each place lies in the folds (sulcal depth, in units of its spread): sulci dark, gyri light. After a good registration the person's lie where the standard's do."


def person_example(
    b: Bench, shapes, head: str, hemi: str, ident: str, title: str, what: str, **more
) -> dict:
    methods = ["rotation", "freesurfer", "msm", "gentle", "ours"]
    maps = b.people(head, hemi, methods)
    ex = Example(b, shapes, ident, title, what, ["standard", *methods], **more)
    results = {m: b.result(m)["hemispheres"][f"{head} {hemi}"] for m in methods}

    def of(name: str) -> dict:
        return {m: np.where(v["known"], v[name], np.nan) for m, v in maps.items()}

    def numbers(key: str, label: str) -> dict:
        return {"label": label, "values": {m: r[key] for m, r in results.items()}}

    standard = b.standard(hemi)
    ex.add("folds", "Folds", FOLDS, {"standard": standard, **of("sulc")}, (-2.2, 2.2), "folds",
           ("sulcus", "gyrus"), hemi, numbers=numbers("fit", "agreement with the standard"))  # fmt: skip
    off = {m: np.abs(v - standard) for m, v in of("sulc").items()}
    ex.add("off", "Folds that miss", "How far the person's depth is from the standard's at each place. Some of it no registration can take away: people's folds differ.",
           off, (0, 2.5), "worse", ("the same", "a sulcus on a gyrus"), hemi, unit="spreads")  # fmt: skip
    ex.add("curv", "Small folds", "The curvature, which larmorx and MSM do not see and FreeSurfer's registration aligns.",
           of("curv"), (-1.8, 1.8), "folds", ("bottom of a fold", "crown"), hemi)  # fmt: skip
    ex.add("area", "Area changed", "How much larger or smaller the registration drew each place than the sphere before it.",
           {m: v for m, v in of("area").items() if m != "rotation"}, (-1.5, 1.5), "change", ("a third", "three times"), hemi,
           unit="log2", numbers=numbers("area_mean", "changed on average (1: doubled or halved)"))  # fmt: skip
    ex.add("shape", "Shape changed", "How much longer each small piece became in one direction than across it.",
           {m: v for m, v in of("shape").items() if m != "rotation"}, (0, 2), "worse", ("as before", "four times"), hemi,
           unit="log2", numbers=numbers("shape_mean", "changed on average (1: twice as long as wide)"))  # fmt: skip
    return ex.doc


def group_example(b: Bench, shapes) -> dict:
    c = b.common
    fifty, six = list(c.DRAWN), list(c.MSM_DRAWN)
    ex = Example(b, shapes, "parcels", "Parcels drawn by hand: how many pairs of people agree, place by place",
                 "Fifty healthy adults (Mindboggle-101) whose 31 parcels a rater drew on each person's own surface. "
                 "At each place of the standard: the share of the pairs of people who have the same parcel there. The rater began from "
                 "FreeSurfer's automatic parcels, so these lean to FreeSurfer's registration.",
                 ["rotation", "freesurfer", "msm", "gentle", "ours"])  # fmt: skip
    words = {"L": "left", "R": "right"}
    for heads, name, text, methods in (
        (fifty, "50", "Fifty people", ["rotation", "freesurfer", "gentle", "ours"]),
        (six, "6", "The six MSM ran on", ["rotation", "freesurfer", "msm", "gentle", "ours"]),
    ):
        for hemi in ("L", "R"):
            maps = {
                m: b.kept(f"parcels{name}-{hemi}-{m}", lambda m=m: b.parcels(heads, hemi, m))
                for m in methods
            }
            of = {m: b.result(f"{m}-drawn{'6' if name == '6' else ''}")["drawn"] for m in methods}
            whole = {m: b.tables.mean_of(v) for m, v in of.items()}
            ex.add(f"share{name}{hemi}", f"{text}, {words[hemi]}",
                   "The share of pairs with the same parcel. Along the borders of the parcels people differ after any registration.",
                   {m: v["share"] for m, v in maps.items()}, (0.3, 1), "better", ("30 % of pairs or fewer", "all"), hemi,
                   numbers={"label": "of the cortex, both halves", "values": whole})  # fmt: skip
            if name == "50" and hemi == "L":
                ex.add("average", "Average small folds, left", "The mean of the fifty people's curvature: the better small folds lie on each other, the more is left of them.",
                       {m: v["curv"] for m, v in maps.items()}, (-1.1, 1.1), "folds", ("fold", "crown"), hemi)  # fmt: skip
    return ex.doc


def lesion_example(b: Bench, shapes) -> dict:
    import lesions

    methods = ["freesurfer", "msm", "msm-weighted", "gentle", "gentle-w", "ours", "ours-w"]
    ex = Example(b, shapes, "lesion", "Lesions of our own making: how far the cortex around them ends from its place",
                 "Eight healthy hemispheres got a lesion in their white surface (a cavity, or a swelling); FreeSurfer 8.2.0's own programs "
                 "then made the sulcal depth and the sphere from it, as in recon-all. The right answer is known: where the same method lays each place "
                 "without the lesion. The lesion itself is grey.", methods)  # fmt: skip
    rows = {m: b.result(f"lesion-{m}")["rows"] for m in methods}
    for (head, hemi), (kind, reach) in lesions.LESIONS.items():
        key = f"{head} {hemi}"
        maps = {
            m: b.kept(f"moved-{head}-{hemi}-{m}", lambda m=m: b.moved(head, hemi, m))
            for m in methods
            if key in rows[m]
        }
        ex.add(f"{head}{hemi}", f"{kind.capitalize()}, {reach} mm", f"{head}, {'left' if hemi == 'L' else 'right'}: a {kind} that reaches {reach} mm along the cortex.",
               {m: v["mm"] for m, v in maps.items()}, (0, 12), "worse", ("in its place", "12 mm away"), hemi, unit="mm",
               numbers={"label": "mm on average in the first 10 mm around it", "values": {m: rows[m][key]["0-10"] for m in maps}})  # fmt: skip
    return ex.doc


def tumour_example(b: Bench, shapes) -> dict:
    """The first patient by number whose tumour touches 10 cm2 of the left cortex."""
    c = b.common
    for head, v in c.TUMOURS.items():
        path = c.folder(head, "L") / "lesion.json"
        if "cm3" in v and path.is_file() and json.loads(path.read_text())["cm2"] >= 10:
            break
    methods = ["freesurfer", "gentle", "gentle-w", "ours", "ours-w"]
    maps = b.people(head, "L", methods)
    known = {m: v["known"] for m, v in maps.items()}
    lesion = {m: v["lesion"] for m, v in maps.items()}
    person = head.split("-")[1]
    ex = Example(b, shapes, "tumour", "A real tumour",
                 f"Patient {person} of ds001226 (a brain tumour of {v['cm3']:.0f} cm³; the first by number whose tumour touches 10 cm² of the left cortex or more), "
                 "with the mask the dataset's authors drew. The line is the tumour's border. Nobody knows where this cortex belongs; "
                 "the table below asks healthy partners from the same scanner.", ["standard", *methods])  # fmt: skip
    row = {m: b.result(f"tumour-{m}")["rows"].get(f"{head} L") for m in methods}
    near = {m: r["apart"] for m, r in row.items() if r}
    ex.add("folds", "Folds", FOLDS, {"standard": b.standard("L"), **{m: np.where(known[m], v["sulc"], np.nan) for m, v in maps.items()}},
           (-2.2, 2.2), "folds", ("sulcus", "gyrus"), "L", lesion=lesion,
           numbers={"label": "mm from the partners' cortex, up to 40 mm around the tumour", "values": near})  # fmt: skip
    ex.add("area", "Area changed", "How much larger or smaller the registration drew each place than the sphere before it.",
           {m: np.where(known[m], v["area"], np.nan) for m, v in maps.items()}, (-1.5, 1.5), "change", ("a third", "three times"), "L",
           lesion=lesion, unit="log2")  # fmt: skip
    return ex.doc


# ------------------------------------------------------------------------------------------- the tables


def cell(v: float, fmt: str = "fixed3", best: bool = False) -> dict:
    return {"v": round(float(v), 6), "fmt": fmt, **({"best": True} if best else {})}


#: The judges in the page's words: key, words, unit's format, which way is better, what it is.
JUDGES = (
    (
        "drawn",
        "Parcels drawn by hand, the same in two people",
        "fixed3",
        "higher",
        "share of the cortex",
    ),
    ("drawn_dice", "The same, every parcel counted alike", "fixed3", "higher", "Dice"),
    ("apart", "The same point in two people's heads", "fixed2", "lower", "mm apart"),
    ("thickness", "Thickness, two people", "fixed3", "higher", "correlation"),
    ("sulc", "Folds, two people", "fixed3", "higher", "correlation"),
    ("curv", "Small folds, two people", "fixed3", "higher", "correlation"),
    ("area_mean", "Area changed", "fixed3", "lower", "1: doubled or halved"),
    ("shape_mean", "Shape changed", "fixed3", "lower", "1: twice as long as wide"),
    ("shape_p99", "Shape changed, 99 % of the surface below", "fixed3", "lower", ""),
)


def judged(b: Bench, methods: list[str], end: str, ident: str, title: str, note: str) -> dict:
    results = {m: b.result(f"{m}{end}") for m in methods}
    rows = []
    for key, text, fmt, better, unit in JUDGES:
        v = {m: b.tables.mean_of(r[key]) for m, r in results.items()}
        best = (max if better == "higher" else min)(v.values())
        rows.append({"head": text, "sub": f"{unit}{', ' if unit else ''}{better} is better",
                     "cells": [cell(x, fmt, x == best) for x in v.values()]})  # fmt: skip
    cols = [{"label": "Judge"}, *({"label": METHODS[m][0], "num": True} for m in methods)]
    return {"id": ident, "title": title, "columns": cols, "rows": rows, "note": note}


def differences(
    b: Bench, one: str, others: list[str], end: str, ident: str, title: str, note: str
) -> dict:
    first = b.result(f"{one}{end}")
    rows = []
    for key, text, fmt, better, _ in JUDGES:
        cells = []
        for m in others:
            mean, error, good = b.tables.less(first[key], b.result(f"{m}{end}")[key], better)
            people = len(first[key]) - 1
            sure = abs(mean) >= 2 * error
            ahead = (mean > 0) == (better == "higher")
            digits = 2 if fmt == "fixed2" else 4
            word = "level" if not sure else ("ahead" if ahead else "behind")
            sign = "+" if mean > 0 else "−"
            cells.append(
                {
                    "text": f"{word} ({sign}{abs(mean):.{digits}f} ± {error:.{digits}f}; better in {good} of {people})"
                }
            )
        rows.append({"head": text, "cells": cells})
    cols = [
        {"label": "Judge"},
        *({"label": f"{METHODS[m][0]} against {METHODS[one][0]}"} for m in others),
    ]
    return {"id": ident, "title": title, "columns": cols, "rows": rows, "note": note}


def function_table(b: Bench) -> dict:
    rows = []
    groups = (
        (
            "function-film-all",
            "function-follow-film18",
            "18 people",
            ["rotation", "freesurfer", "gentle", "ours"],
        ),
        (
            "function-film-msm",
            "function-follow-msm",
            "the 7 MSM ran on",
            ["rotation", "freesurfer", "msm", "gentle", "ours"],
        ),
    )
    methods = ["rotation", "freesurfer", "msm", "gentle", "ours"]
    for film, follow, who, have in groups:
        for file, key, text, sub in (
            (
                film,
                "film",
                "One film: two people's signals where it drives them",
                "correlation, higher is better",
            ),
            (
                follow,
                "follow",
                "One map a head: how closely each place follows the whole cortex",
                "correlation, higher is better",
            ),
        ):
            r = b.result(file)["pairs"]
            v = {m: statistics.mean(b.tables.each({"pairs": r[m]}, key).values()) for m in have}
            best = max(v[m] for m in have if m != "rotation")
            cells = [
                cell(v[m], "fixed4", v[m] == best) if m in v else {"text": ""} for m in methods
            ]
            rows.append({"head": text, "sub": f"{who}; {sub}", "cells": cells})
    cols = [{"label": "Judge"}, *({"label": METHODS[m][0], "num": True} for m in methods)]
    return {"id": "function", "title": "Function after each registration (ds000228: people who saw the same short film)",
            "columns": cols, "rows": rows,
            "note": "No registration saw a signal. The differences between the registrations are a fifth to a third of what registering at all brings: function hardly tells them apart."}  # fmt: skip


def lesion_table(b: Bench) -> dict:
    methods = ["freesurfer", "msm", "msm-weighted", "gentle", "gentle-w", "ours", "ours-w"]
    runs = {m: b.result(f"lesion-{m}")["rows"] for m in methods}
    keys = [
        ("0-10", "first 10 mm"),
        ("10-20", "10 to 20 mm"),
        ("20-40", "20 to 40 mm"),
        ("40-inf", "farther"),
    ]
    means = {
        m: {k: statistics.mean(v[k] for v in r.values()) for k, _ in keys} for m, r in runs.items()
    }
    rows = []
    for m in methods:
        sub = f"{len(runs[m])} lesions"
        cells = [
            cell(means[m][k], "fixed2", means[m][k] == min(x[k] for x in means.values()))
            for k, _ in keys
        ]
        rows.append({"head": METHODS[m][0], "sub": sub, "cells": cells})
    cols = [{"label": "Registration"}, *({"label": f"mm off, {t}", "num": True} for _, t in keys)]
    return {"id": "lesions", "title": "How far the cortex around a lesion ends from its place, eight lesions of our own making",
            "columns": cols, "rows": rows, "note": "Lower is better. Most of the error comes from FreeSurfer's sphere, which is out of shape around a hole; every registration begins from it."}  # fmt: skip


def tumour_table(b: Bench) -> dict:
    methods = ["freesurfer", "gentle", "gentle-w", "ours", "ours-w"]
    r = {m: b.result(f"tumour-{m}")["means"] for m in methods}
    keys = (("apart", "mm apart, up to 40 mm around the tumour", "fixed2", min), ("beyond", "mm apart, farther away", "fixed2", min),
            ("curv", "Small folds agree, up to 40 mm around it", "fixed3", max), ("thickness", "Thickness agrees, the same", "fixed3", max))  # fmt: skip
    rows = [
        {
            "head": METHODS[m][0],
            "cells": [
                cell(r[m][k], f, r[m][k] == best(x[k] for x in r.values()))
                for k, _, f, best in keys
            ],
        }
        for m in methods
    ]
    n = len(b.result("tumour-ours")["rows"])
    cols = [{"label": "Registration"}, *({"label": t, "num": True} for _, t, _, _ in keys)]
    return {"id": "tumours", "title": f"Real tumours: the patients' cortex against eleven healthy partners' ({n} hemispheres of 15 patients)",
            "columns": cols, "rows": rows, "note": "MSM did not run on these people."}  # fmt: skip


def cost_table(b: Bench) -> dict:
    """Seconds and memory a hemisphere: the bench's ``timing.py`` and ``memory.py``, and the lesions' runs of MSM."""
    time, memory = b.result("timing"), b.result("memory")
    minutes = list(time["msm"].values())
    peak = {k: v for k, v in memory["larmorx"].items()}
    rows = []
    for n, v in time["larmorx"].items():
        v, m = list(v.values()), list(peak[n].values())
        rows.append(
            (
                f"LARMORX, {n} thread{'s' * (n != '1')}",
                f"{min(v):.1f} to {max(v):.1f} s",
                f"{min(m):.0f} to {max(m):.0f} MB",
            )
        )
    for n in ("1", "4"):
        v = [s for head in time["freesurfer"].values() for s in head.get(n, [])]
        rows.append(
            (
                f"FreeSurfer 8.2.0's mris_register, {n} thread{'s' * (n != '1')}",
                f"{min(v) / 60:.0f} to {max(v) / 60:.0f} minutes",
                "not measured",
            )
        )
    m = list(memory["msm"].values())
    rows.append(
        (
            "MSM, 1 thread (its only way)",
            f"{min(minutes) / 60:.0f} to {max(minutes) / 60:.0f} minutes",
            f"{min(m):.0f} to {max(m):.0f} MB",
        )
    )
    cols = [{"label": "One hemisphere"}, {"label": "Time"}, {"label": "Memory at most"}]
    return {"id": "cost", "title": "Time and memory of one hemisphere, files read and written (six recorded heads)", "columns": cols,
            "rows": [{"head": h, "cells": [{"text": a}, {"text": c}]} for h, a, c in rows],
            "note": "First estimates: other work ran on the machine. FreeSurfer's times are those its recon-all wrote; MSM's memory is from two heads with a lesion."}  # fmt: skip


def strip(b: Bench, ident: str, title: str, note: str, end: str, methods: list[str]) -> dict:
    """The judges as one strip each, better to the right: where each registration stands."""
    results = {m: b.result(f"{m}{end}") for m in methods}
    rows = []
    for key, text, fmt, better, unit in JUDGES[:8]:
        v = {m: round(b.tables.mean_of(r[key]), 6) for m, r in results.items()}
        lo, hi = min(v.values()), max(v.values())
        pad = 0.08 * (hi - lo)
        axis = [lo - pad, hi + pad] if better == "higher" else [hi + pad, lo - pad]
        rows.append(
            {
                "label": text,
                "unit": unit,
                "fmt": fmt,
                "axis": [round(a, 6) for a in axis],
                "values": v,
            }
        )
    series = [{"id": m, "label": METHODS[m][0], "mark": METHODS[m][1]} for m in methods]
    return {"id": ident, "title": title, "series": series, "rows": rows, "note": note}


#: What the bench's data come from, for the page's credits (the catalog of larmorx-testdata does not hold these).
CREDITS = (
    {
        "id": "mindboggle-101", "title": "Mindboggle-101", "source": "OSF nhtur", "version": "of 2026-12-24",
        "doi": "10.3389/fnins.2012.00171", "url": "https://osf.io/nhtur", "licence": "CC-BY-4.0",
        "licence_name": "Creative Commons Attribution 4.0", "licence_url": "https://creativecommons.org/licenses/by/4.0/",
        "text_after": "Attribution: A. Klein and J. Tourville, 101 labeled brain images and a consistent human cortical labeling protocol, "
        "Frontiers in Neuroscience 6:171 (2012). Shown here: the agreement of the parcels between people, and an average of fifty people's curvature, "
        "computed from its surfaces and labels.",
    },
    {
        "id": "openneuro-ds001226", "title": "BTC_preop", "source": "OpenNeuro ds001226", "version": "as in OpenNeuro's derivatives",
        "doi": "10.18112/openneuro.ds001226.v5.0.1", "url": "https://openneuro.org/datasets/ds001226", "licence": "CC0-1.0",
        "licence_name": "CC0 1.0 (public domain)", "licence_url": "https://creativecommons.org/publicdomain/zero/1.0/",
    },
    {
        "id": "hcp-pipelines-fslr", "title": "The average sulcal depth on fsLR's sphere", "source": "HCP pipelines", "version": "5.0.0",
        "doi": "", "url": "https://github.com/Washington-University/HCPpipelines", "licence": "HCP pipelines' own (BSD kind)",
        "licence_name": "the HCP pipelines' licence", "licence_url": "https://github.com/Washington-University/HCPpipelines/blob/v5.0.0/LICENSE.md",
    },
)  # fmt: skip


def export(ctx: core.Context) -> dict:
    b = Bench(ctx)
    shapes = {x: b.kept(f"surface-{x}", lambda x=x: b.average(x)) for x in ("L", "R")}
    meshes = {}
    for x, s in shapes.items():
        rows = []
        for name, label in (("inflated", "Inflated"), ("folded", "Folded")):
            p = s[name] - (s[name].max(0) + s[name].min(0)) / 2
            s[name] = p
            xyz = np.round(p / 0.005).astype(np.int16)
            rows.append({"id": name, "label": label, "xyz": core.blob(ctx, xyz.T, scale=0.005)})
        faces = core.blob(ctx, b.faces.astype(np.uint16).T)
        meshes[x] = {
            "vertices": len(b.points),
            "triangles": len(b.faces),
            "faces": faces,
            "shapes": rows,
        }
        meshes[x]["people"] = int(s["people"])
    surfaces = [
        person_example(
            b,
            shapes,
            "ds000005",
            "L",
            "adult",
            "One healthy adult, five registrations",
            "ds000005, subject 01, left half: recorded with FreeSurfer 8.2.0. Turn one brain and all of them turn; point at a place and every panel says what lies there.",
        ),  # fmt: skip
        person_example(
            b,
            shapes,
            "ds000228",
            "L",
            "child",
            "A child of 3.5 years",
            "ds000228, pixar008, left half: a smaller brain with other proportions than the standard's adults.",
        ),  # fmt: skip
        group_example(b, shapes),
        lesion_example(b, shapes),
        tumour_example(b, shapes),
    ]
    six, fifty = (
        ["rotation", "freesurfer", "msm", "gentle", "ours"],
        ["rotation", "freesurfer", "gentle", "ours"],
    )
    tables = [
        judged(
            b,
            six[1:],
            "-drawn6",
            "six",
            "Six people chosen by number, all three programs",
            "Means over the pairs of people and both halves. In bold the best of a row. MSM needs half an hour a half, so it ran on six of the fifty.",
        ),  # fmt: skip
        differences(
            b,
            "msm",
            ["gentle", "ours"],
            "-drawn6",
            "six-less",
            "LARMORX against MSM on the same six people",
            "The mean difference with its standard error over people; ahead or behind: beyond two standard errors.",
        ),  # fmt: skip
        judged(
            b,
            fifty[1:],
            "-drawn",
            "fifty",
            "Fifty people, without MSM",
            "Mindboggle-101; FreeSurfer 5.0 and 5.1 made these surfaces.",
        ),
        differences(
            b,
            "freesurfer",
            ["gentle", "ours"],
            "-drawn",
            "fifty-less",
            "LARMORX against FreeSurfer on the same fifty people",
            "The mean difference with its standard error over people; ahead or behind: beyond two standard errors.",
        ),  # fmt: skip
        function_table(b),
        lesion_table(b),
        tumour_table(b),
        cost_table(b),
    ]
    strips = [
        strip(
            b,
            "six",
            "Six people: FreeSurfer, MSM and LARMORX, judge by judge",
            "Right is better in every row; each row has its own scale, from the worst to the best of the four. "
            "The first two rows lean to FreeSurfer: the rater began from its parcels.",
            "-drawn6",
            six[1:],
        ),  # fmt: skip
    ]
    return {
        "tool": PAGE,
        "title": "Surface registration",
        "presentation": "writing-guide",
        "meshes": meshes,
        "scales": SCALES,
        "surfaces": surfaces,
        "strips": strips,
        "tables": tables,
        "credits": {c["id"]: c for c in CREDITS},
        "provenance": {
            "records": [b.sources[k] for k in sorted(b.sources)],
            "record": "docs/validation/surface-register.md",
            "bench": BENCH,
            "code": core.tree_hash(ctx.repo, "validation/src/larmorx_validation/evidence"),
        },
    }
