# SPDX-License-Identifier: Apache-2.0
"""The command lines of the Workbench suites that take data from one mesh to another
(``-metric-resample``, ``-surface-resample``), and the small files they run on (``workbench.py``).
Open to clean-room implementers: it holds nothing of Workbench's."""

from __future__ import annotations

from pathlib import Path

import numpy as np

from larmorx_validation.parity.workbench import Command
from larmorx_validation.parity.workbench_files import array, ball, gifti, meta, surface, write
from larmorx_validation.parity.workbench_lines import LEFT, METRICS, SPHERES, SURFACES

_METHODS = ("ADAP_BARY_AREA", "BARYCENTRIC")
#: The meshes of the spheres in ``SPHERES`` by their division: ``to``, ``in`` and ``fine``.
_TO, _IN, _FINE = ball(3), ball(5), ball(14)


def _shape(mesh: tuple[np.ndarray, np.ndarray], seed: int) -> str:
    """A bumpy surface on a mesh."""
    points, triangles = mesh
    bumps = 1 + 0.2 * np.random.default_rng(seed).normal(size=(len(points), 1))
    names = {"AnatomicalStructurePrimary": "CortexRight", "AnatomicalStructureSecondary": "MidThickness", "GeometricType": "Anatomical"}  # fmt: skip
    return surface(points * bumps * [40, 60, 50], triangles, first={"names": names}, entries={"UserName": "x"})  # fmt: skip


def _values(n: int, columns: int = 1, **names: str) -> str:
    """A metric of positive values."""
    v = np.random.default_rng(n + columns).random((columns, n)) * 3 + 0.1
    return gifti(*(array(c, names={"Name": f"c{k}"}) for k, c in enumerate(v)), entries={**LEFT, **names})  # fmt: skip


def resample_files(where: Path) -> None:
    """Spheres, surfaces, metrics and areas on three meshes."""
    n = {"to": len(_TO[0]), "in": len(_IN[0]), "fine": len(_FINE[0])}
    half = {k: (np.arange(v) % 3 > 0).astype(float) for k, v in n.items()}
    write(where, {f"{k}.surf.gii": c for k, c in SPHERES.items()} | {"dir/x": "", "readonly.func.gii": "kept", "readonly.surf.gii": "kept"})  # fmt: skip
    write(where, {f"{k}.shape.surf.gii": _shape(m, i) for i, (k, m) in enumerate({"to": _TO, "in": _IN, "fine": _FINE}.items())})  # fmt: skip
    write(where, {f"{k}.func.gii": _values(v, 3) for k, v in n.items()} | {f"{k}.area.func.gii": _values(v) for k, v in n.items()})  # fmt: skip
    write(where, {f"{k}.roi.func.gii": gifti(array(v)) for k, v in half.items()} | {f"{k}.none.func.gii": gifti(array(v * 0)) for k, v in half.items()})  # fmt: skip
    write(where, {
        "in.odd.func.gii": gifti(*(array(np.where(np.arange(n["in"]) % 7 == k, v, np.arange(n["in"]))) for k, v in enumerate((np.nan, np.inf, -0.0, 1e38)))),
        "to.zeros.func.gii": gifti(array(half["to"])), "in.zeros.func.gii": gifti(array(half["in"])), "to.minus.func.gii": gifti(array(half["to"] - 0.5)), "to.nan.func.gii": gifti(array(np.where(half["to"] > 0, np.nan, 1))), "to.nought.func.gii": gifti(array(half["to"] * 0)), "in.nought.func.gii": gifti(array(half["in"] * 0)),
        "in.minus.func.gii": gifti(array(np.arange(n["in"]) - 40.0)), "empty.func.gii": gifti(), "labels.label.gii": METRICS["labels"] if "labels" in METRICS else METRICS["plain"], "in.names.shape.gii": gifti(array(np.arange(n["in"]), names={"Name": "a b", "x": "y"}), array(np.arange(n["in"]) * 0.5), entries={"AnatomicalStructurePrimary": "Nowhere", "Provenance": "by hand"}),
        "in.pial.surf.gii": surface(_IN[0] * [3, 4, 5], _IN[1], first={"names": {"AnatomicalStructureSecondary": "Pial", "GeometricType": "Pial", "a": "b"}}, second={"names": {"ClosedSurface": "Yes"}}), "unique.surf.gii": SPHERES["to"].replace("<MetaData></MetaData>", meta({"UniqueID": "{3586d388}", "UserName": "x"}), 1), "in.plain.surf.gii": gifti(array(_IN[0] * 7, intent="POINTSET"), array(_IN[1], intent="TRIANGLE", kind="i4")),
        "in.flat.surf.gii": surface(_IN[0] * [1, 1, 0], _IN[1]), "in.point.surf.gii": surface(_IN[0] * 0, _IN[1]), "in.nan.surf.gii": surface(np.where(np.arange(_IN[0].size).reshape(_IN[0].shape) == 13, np.nan, _IN[0]), _IN[1]), "egg.surf.gii": SURFACES["plain"], "far.shape.surf.gii": surface(_IN[0] * 60 + 400, _IN[1]),
    })  # fmt: skip


def _metric(current: str = "in", new: str = "to", method: str = "ADAP_BARY_AREA", more: str | None = None,
            metric: str | None = None, out: str = "out.func.gii") -> str:  # fmt: skip
    if more is None:
        more = f"-area-surfs {current.split('-')[0]}.shape.surf.gii {new.split('-')[0]}.shape.surf.gii" if method == "ADAP_BARY_AREA" else ""  # fmt: skip
    return f"{metric or current.split('-')[0]}.func.gii {current}.surf.gii {new}.surf.gii {method} {out} {more}".strip()


_AREAS = "-area-metrics in.area.func.gii to.area.func.gii"
_ROI = "-valid-roi-out roi.func.gii"
_PAIRS = [("in", "to"), ("to", "in"), ("in", "in"), ("fine", "in"), ("in", "fine"), ("fine", "fine"), ("to", "fine")]  # fmt: skip
METRIC: dict[str, tuple[str, list[str]]] = {
    "calls": ("fMRIPrep's calls", [_metric(a, b) for a, b in _PAIRS] + [_metric(a, b, more=f"-area-surfs {a}.shape.surf.gii {b}.shape.surf.gii -current-roi {a}.roi.func.gii") for a, b in _PAIRS] + [_metric() + " -disable-provenance"]),
    "barycentric": ("the nearest triangle's weights", [_metric(a, b, "BARYCENTRIC", m) for a, b in _PAIRS for m in ("", _ROI, "-largest", f"-current-roi {a}.roi.func.gii {_ROI}")]),
    "areas": ("areas from metrics, with zeros and values that are no areas", [_metric(more=f"{_AREAS} {m}") for m in ("", _ROI, "-largest", f"-largest -current-roi in.roi.func.gii {_ROI}", f"-current-roi in.none.func.gii {_ROI}")]
              + [_metric(more=f"-area-metrics in.{a}.func.gii to.{b}.func.gii {m}") for a, b in (("area", "zeros"), ("zeros", "area"), ("zeros", "zeros"), ("area", "minus"), ("area", "nan"), ("nought", "area"), ("area", "nought"), ("minus", "area")) for m in (_ROI, "-current-roi in.roi.func.gii")]
              + [_metric(more=f"-area-surfs {a}.surf.gii to.shape.surf.gii") for a in ("in.flat", "in.point", "in.nan", "in", "far.shape")]),
    "regions": ("where the current mesh has data", [_metric(m, "to", w, f"{'-area-surfs ' + m + '.shape.surf.gii to.shape.surf.gii' if w != 'BARYCENTRIC' else ''} -current-roi {m}.{r}.func.gii {_ROI} {x}") for w in _METHODS for m in ("in", "fine") for r in ("roi", "none", "area") for x in ("", "-largest")] + [_metric(method="BARYCENTRIC", more=f"-current-roi {r}.func.gii") for r in ("in.minus", "in.odd", "to.roi", "empty")]),
    "values": ("values that are no numbers, metrics of every kind", [_metric(method=w, metric=m, more=None if x is None else x) for w in _METHODS for m in ("in.odd", "to", "empty", "fine") for x in (None,)] + [_metric(method="BARYCENTRIC", metric="in.odd", more="-largest"), "in.names.shape.gii in.surf.gii to.surf.gii BARYCENTRIC out.shape.gii", "in.surf.gii in.surf.gii to.surf.gii BARYCENTRIC out.shape.gii"]),
    "spheres": ("spheres of other sizes, and surfaces that are none", [_metric(a, b, w, None if w == "BARYCENTRIC" else x) for w, x in (("BARYCENTRIC", ""), ("ADAP_BARY_AREA", "-area-metrics to.area.func.gii in.area.func.gii")) for a, b in (("to-small", "in"),)][:0]
                + [f"to.func.gii {k}.surf.gii in.surf.gii BARYCENTRIC out.func.gii {m}" for k in ("small", "tiny", "tinier", "huge", "huger", "zero", "off", "nearly", "beyond", "nan", "nan-first", "inf", "half", "one", "turned", "shuffled", "from", "joined-01", "joined-12", "joined-20") for m in ("", "-bypass-sphere-check")]
                + [f"in.func.gii in.surf.gii {k}.surf.gii ADAP_BARY_AREA out.func.gii -area-metrics in.area.func.gii to.area.func.gii {m}" for k in ("small", "zero", "off", "beyond", "nan", "inf", "half", "one", "shuffled", "joined-01", "joined-12", "joined-20") for m in (_ROI, f"{_ROI} -bypass-sphere-check")]
                + [f"in.func.gii {a}.surf.gii {b}.surf.gii {w} out.func.gii -bypass-sphere-check {'' if w == 'BARYCENTRIC' else _AREAS}" for w in _METHODS for a, b in (("in.shape", "to.shape"), ("far.shape", "to"), ("in.flat", "to.shape"))]),
    "outputs": ("names of outputs", [_metric(method="BARYCENTRIC", out=o) for o in ("out.gii", "dir/out.func.gii", "dir", "nosuch/out.func.gii", "readonly.func.gii", "in.func.gii", "in.surf.gii")] + [_metric(method="BARYCENTRIC", more=f"-valid-roi-out {o}") for o in ("roi.gii", "dir", "out.func.gii", "in.func.gii")]),
    "arguments": ("wrong arguments and files", ["", "in.func.gii in.surf.gii to.surf.gii BARYCENTRIC", _metric(more=""), _metric(method="BARY"), _metric(method="barycentric"), _metric(method="''"), _metric(more="-area-surfs in.shape.surf.gii"), _metric(more=f"{_AREAS} -area-surfs in.shape.surf.gii to.shape.surf.gii"), _metric(method="BARYCENTRIC", more=f"{_AREAS} -area-surfs in.shape.surf.gii to.shape.surf.gii"), _metric(method="BARYCENTRIC", more=_AREAS), _metric(method="BARYCENTRIC", more="-area-surfs to.shape.surf.gii in.shape.surf.gii"),
                  _metric(more="-area-metrics to.area.func.gii in.area.func.gii"), _metric(more="-area-metrics in.area.func.gii in.area.func.gii"), _metric(more="-area-metrics empty.func.gii empty.func.gii"), _metric(more="-area-surfs to.shape.surf.gii in.shape.surf.gii"), _metric("nosuch"), _metric("in", "nosuch", "BARYCENTRIC"), _metric(method="NONE", more="-area-surfs nosuch.gii nosuch.gii"), _metric(method="BARYCENTRIC", more="-current-roi nosuch.gii"), _metric(more="x"), _metric(more="-x"), _metric(method="BARYCENTRIC", more="-largest -largest"), "!-metric-resample", "!-completion -metric-resample a b c d e -area-surfs"]),
}  # fmt: skip


def _surface(name: str = "in.shape", current: str = "in", new: str = "to", method: str = "BARYCENTRIC", more: str = "",
             out: str = "out.surf.gii") -> str:  # fmt: skip
    return f"{name}.surf.gii {current}.surf.gii {new}.surf.gii {method} {out} {more}".strip()


SURFACE: dict[str, tuple[str, list[str]]] = {
    "calls": ("fMRIPrep's calls", [_surface(f"{a}.shape", a, b) for a, b in _PAIRS] + [_surface() + " -disable-provenance"]),
    "areas": ("the other method", [_surface(f"{a}.shape", a, b, "ADAP_BARY_AREA", f"-area-surfs {a}.shape.surf.gii {b}.shape.surf.gii") for a, b in _PAIRS] + [_surface(method="ADAP_BARY_AREA", more=m) for m in (_AREAS, "-area-metrics in.area.func.gii to.zeros.func.gii", "-area-metrics in.nought.func.gii to.area.func.gii", "")]),
    "surfaces": ("surfaces of every kind", [_surface(k, new=n) for k in ("in", "in.pial", "in.plain", "in.flat", "in.point", "in.nan", "far.shape", "egg", "to.shape") for n in ("to", "bare", "nowhere", "from", "unique")]),
    "spheres": ("spheres of other sizes, and surfaces that are none", [_surface(k, k, "in", more=m) for k in ("small", "huge", "zero", "off", "beyond", "nan", "inf", "half", "one", "joined-01", "joined-12", "joined-20") for m in ("", "-bypass-sphere-check")] + [_surface(new=k, more=m) for k in ("small", "off", "nan", "inf", "to.shape", "egg") for m in ("", "-bypass-sphere-check")]),
    "arguments": ("wrong arguments and files", ["", _surface(method="NONE"), _surface(out="dir"), _surface(out="readonly.surf.gii"), _surface(out="out.gii"), _surface(out="to.surf.gii"), _surface("nosuch"), _surface(current="nosuch"), _surface(more=_AREAS), _surface(more="-area-surfs in.shape.surf.gii to.shape.surf.gii"), _surface(more=f"{_AREAS} -area-surfs in.shape.surf.gii to.shape.surf.gii"), _surface(method="ADAP_BARY_AREA", more="-area-surfs to.shape.surf.gii in.shape.surf.gii"), _surface(more="-largest"), _surface(more="x"), "!-surface-resample", "!-completion -surface-resample a b c d"]),
}  # fmt: skip


def _drawn(rng: np.random.Generator, where: Path) -> tuple[int, int]:
    """Two spheres of meshes and noise drawn at random, and surfaces on them; their vertices' counts."""
    counts = []
    for name in "ab":
        points, triangles = ball(int(rng.integers(1, 13)))
        turn = np.linalg.qr(rng.normal(size=(3, 3)))[0] if rng.random() < 0.7 else np.eye(3)
        points = points @ turn + rng.normal(size=points.shape) * float(rng.choice([0, 0.01, 0.05]))
        points = points / np.sqrt((points**2).sum(1, keepdims=True)) * float(rng.choice([100, 1, 37.5]))  # fmt: skip
        if rng.random() < 0.15:
            for t in triangles[rng.integers(0, len(triangles), 2)]:
                points[t[rng.integers(0, 3)]] = points[t[rng.integers(0, 3)]]
        triangles = np.array([np.roll(t, k) for t, k in zip(triangles, rng.integers(0, 3, len(triangles)), strict=True)])[rng.permutation(len(triangles))]  # fmt: skip
        bumps = 1 + 0.2 * rng.normal(size=(len(points), 1))
        write(where, {f"drawn-{name}.surf.gii": surface(points, triangles), f"drawn-{name}.shape.surf.gii": surface(points * bumps * rng.uniform(0.2, 2, 3), triangles)})  # fmt: skip
        counts.append(len(points))
    return counts[0], counts[1]


def draw_metric(rng: np.random.Generator, where: Path) -> str:
    """A metric from one sphere drawn at random to another."""
    a, b = _drawn(rng, where)
    values = rng.normal(size=(int(rng.integers(1, 4)), a)) * float(rng.choice([1, 1000]))
    area = [rng.random(n) + (0.0 if rng.random() < 0.8 else -0.2) for n in (a, b)]
    write(where, {"drawn.func.gii": gifti(*map(array, values)), "drawn-roi.func.gii": gifti(array((rng.random(a) < 0.6).astype(float)))} | {f"drawn-{k}.area.func.gii": gifti(array(np.maximum(v, 0))) for k, v in zip("ab", area, strict=True)})  # fmt: skip
    options = [o for o in ("-current-roi drawn-roi.func.gii", _ROI, "-largest") if rng.random() < 0.4]  # fmt: skip
    method = str(rng.choice(_METHODS))
    if method == "ADAP_BARY_AREA":
        options.append(str(rng.choice(["-area-surfs drawn-a.shape.surf.gii drawn-b.shape.surf.gii", "-area-metrics drawn-a.area.func.gii drawn-b.area.func.gii"])))  # fmt: skip
    return f"drawn.func.gii drawn-a.surf.gii drawn-b.surf.gii {method} out.func.gii {' '.join(options)}"


def draw_surface(rng: np.random.Generator, where: Path) -> str:
    """A surface from one sphere drawn at random to another."""
    _drawn(rng, where)
    line = "drawn-a.shape.surf.gii drawn-a.surf.gii drawn-b.surf.gii"
    if rng.random() < 0.6:
        return f"{line} BARYCENTRIC out.surf.gii"
    return f"{line} ADAP_BARY_AREA out.surf.gii -area-surfs drawn-a.shape.surf.gii drawn-b.shape.surf.gii"


COMMANDS = (
    Command("metric-resample", resample_files, METRIC, draw_metric, {"smoke": (10, 71), "standard": (300, 72), "full": (3000, 73)},
            real=("@.maps.shape.gii @.sphere.reg.surf.gii @.fsLR.surf.gii ADAP_BARY_AREA out.shape.gii -area-surfs @.white.surf.gii @.fsaverage.surf.gii -current-roi @.roi.shape.gii",)),
    Command("surface-resample", resample_files, SURFACE, draw_surface, {"smoke": (10, 81), "standard": (200, 82), "full": (2000, 83)},
            real=("@.white.surf.gii @.sphere.reg.surf.gii @.fsLR.surf.gii BARYCENTRIC out.surf.gii",)),
)  # fmt: skip
