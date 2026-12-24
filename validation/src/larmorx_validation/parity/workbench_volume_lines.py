# SPDX-License-Identifier: Apache-2.0
"""The command lines of the Workbench suites that write volumes, and the small files they run on
(``workbench.py``). Open to clean-room implementers: it holds nothing of Workbench's."""

from __future__ import annotations

import gzip
from pathlib import Path

import numpy as np

from larmorx_validation.parity.workbench import Command
from larmorx_validation.parity.workbench_files import ball, nifti, surface, write
from larmorx_validation.parity.workbench_lines import SURFACES, VOLUMES

Mesh = tuple[np.ndarray, np.ndarray]


def _join(*parts: Mesh) -> Mesh:
    """Several meshes as one."""
    starts = np.cumsum([0, *(len(p) for p, _ in parts)])
    return np.vstack([p for p, _ in parts]), np.vstack([t + n for (_, t), n in zip(parts, starts, strict=False)])  # fmt: skip


def _sheet(n: int, step: float) -> Mesh:
    """An open surface: ``n`` by ``n`` squares, wavy."""
    x, y = (v.ravel() for v in np.meshgrid(np.arange(n + 1.0), np.arange(n + 1.0), indexing="ij"))
    points = np.column_stack([x * step, y * step, 2 * np.sin(x) + np.cos(1.3 * y)]) - [n * step / 2, n * step / 2, 0]  # fmt: skip
    a = (np.arange(n)[:, None] * (n + 1) + np.arange(n)).ravel()
    return points, np.vstack(
        [np.column_stack([a, a + n + 1, a + 1]), np.column_stack([a + 1, a + n + 1, a + n + 2])]
    )


def _solids() -> dict[str, Mesh]:
    """Surfaces about 20 mm wide around the origin."""
    points, triangles = ball(4)
    fine, fine_triangles = ball(12)
    coarse, coarse_triangles = ball(1)
    turned = np.linalg.qr(np.random.default_rng(5).normal(size=(3, 3)))[0]
    solid = points @ turned * [9, 11, 7]
    out = {
        "ball": (solid, triangles), "inward": (solid, triangles[:, ::-1]), "fine": (fine @ turned * [10, 8, 9], fine_triangles), "coarse": (coarse @ turned * 13, coarse_triangles), "coarse-far": (coarse * 40, coarse_triangles),
        "nested": _join((solid, triangles), (solid * 0.5, triangles)), "nested-out": _join((solid, triangles), (solid * 0.5, triangles[:, ::-1])), "crossing": _join((solid * 0.8, triangles), (solid * 0.8 + [6, 1, 2], triangles)),
        "sheet": _sheet(7, 2.5), "half": (solid, triangles[: len(triangles) // 2]), "one": (np.array([[-6.0, -5, 1], [7, -4, 2], [0, 8, -1]]), np.array([[0, 1, 2]])), "whole": (np.rint(points * 8), triangles), "box": (coarse * 6, coarse_triangles), "doubled": (solid, np.vstack([triangles, triangles[:9]])), "patched": (np.vstack([solid, [[0, 0, 14]]]), np.vstack([triangles, [[*triangles[3, :2], len(solid)]]])),
        "loose": (np.vstack([solid, [[13, 13, 13]], [[60, 0, 0]]]), triangles), "point": (np.ones((3, 3)) * 2, np.array([[0, 1, 2]])), "line": (np.array([[-5.0, 0, 0], [0, 0, 0], [5, 0, 0]]), np.array([[0, 1, 2]])), "sliver": (np.array([[-5.0, 0, 0], [0, 1e-6, 0], [5, 0, 0], [0, 4, 1]]), np.array([[0, 1, 2], [0, 2, 3]])),
        "nan": (np.where(np.arange(solid.size).reshape(solid.shape) == 40, np.nan, solid), triangles), "inf": (np.where(np.arange(solid.size).reshape(solid.shape) == 40, np.inf, solid), triangles), "far": (solid * 1e30, triangles), "away": (solid + 500, triangles),
    }  # fmt: skip
    # triangles with two or all three of their vertices at one place
    for i, j in ((0, 1), (1, 2), (2, 0)):
        p = solid.copy()
        p[triangles[4][i]] = p[triangles[4][j]]
        p[triangles[40][i]] = p[triangles[40][j]]
        out[f"joined-{i}{j}"] = (p, triangles)
    p = solid.copy()
    p[triangles[7]] = p[triangles[7][0]]
    # (a corner of triangles without area alone, away from the rest)
    out["shrunk"] = (np.vstack([p, [[12, 0, 0], [12, 0, 0], [14, 0, 0]]]), np.vstack([triangles, [[len(p), len(p) + 1, len(p) + 2]]]))  # fmt: skip
    return out


SOLIDS = _solids()


def _grid(shape: tuple[int, ...], step: np.ndarray | list, centre: tuple[float, float, float] = (0, 0, 0), **more) -> bytes:  # fmt: skip
    """A volume's header, its middle at ``centre``; ``step``: the voxels' sizes, or their steps as columns."""
    m = np.asarray(step, float)
    m = np.diag(m) if m.ndim == 1 else m
    form = np.eye(4)
    form[:3, :3] = m
    form[:3, 3] = np.asarray(centre) - m @ ((np.array([*shape, 1, 1][:3]) - 1) / 2)
    return gzip.compress(nifti(shape, sform=form, sizes=np.sqrt((m**2).sum(0)).tolist(), data=False, **more), mtime=0)  # fmt: skip


_TURN = np.linalg.qr(np.random.default_rng(8).normal(size=(3, 3)))[0]
GRIDS: dict[str, bytes] = {
    "one": _grid((30, 28, 26), [1, 1, 1]), "two": _grid((16, 17, 15), [2, 2, 2]), "uneven": _grid((30, 20, 12), [-0.9, 1.4, 2.6]), "tilted": _grid((20, 22, 18), _TURN * [1.4, 1.3, 1.6]), "wide": _grid((30, 28, 26), [2, 2, 2]), "whole": _grid((29, 29, 29), [1, 1, 1]),
    "vertical-i": _grid((14, 18, 16), np.array([[0, 0, 2.0], [0, -1.5, 0], [1.8, 0, 0]])), "vertical-j": _grid((18, 14, 16), np.array([[-1.5, 0, 0], [0, 0, 1.5], [0, -1.9, 0]])), "sheared": _grid((18, 18, 18), np.array([[1.5, 0.3, 0], [0, 1.5, 0], [0, 0, 1.5]])), "sheared-back": _grid((18, 18, 18), np.array([[1.5, -0.3, 0.1], [0, 1.5, 0], [0, 0, 1.5]])), "sheared-little": _grid((9, 9, 9), np.array([[3, -0.0002, 0], [0, 3, 0], [0, 0, 3.0]])),
    "long": _grid((40000, 2, 2), [0.001, 1, 1], version=2), "slice": _grid((25, 25, 1), [1, 1, 1]), "row": _grid((25, 1, 1), [1, 1, 1]), "voxel": _grid((1, 1, 1), [1, 1, 1]), "plane": _grid((21, 21), [1, 1, 1]), "four": _grid((12, 12, 12, 3), [2, 2, 2]), "version-2": _grid((12, 12, 12), [2, 2, 2], version=2),
    "singular": _grid((8, 8, 8), [2, 2, 0]), "zero": _grid((8, 8, 8), [0, 0, 0]), "left": _grid((14, 14, 14), [-2, 2, 2]), "too-large": _grid((32767, 32767, 32767), [1, 1, 1]), "far": _grid((8, 8, 8), [2, 2, 2], (1e8, 0, 1e8)),
}  # fmt: skip


def distance_files(where: Path) -> None:
    """The surfaces and volumes of ``-create-signed-distance-volume``."""
    write(where, {f"{k}.surf.gii": surface(*mesh) for k, mesh in SOLIDS.items()})
    write(where, {f"{k}.nii.gz": c for k, c in GRIDS.items()} | {f"v/{k}": c for k, c in VOLUMES.items()})  # fmt: skip
    write(where, {"dir/x": "", "readonly.nii.gz": "kept", "metric.func.gii": SURFACES["metric"], "v/dir.nii/x": ""})  # fmt: skip


VOL, ROI = "out.nii.gz", "-roi-out roi.nii.gz"


def _distance(mesh: str = "ball", grid: str = "two", more: str = "", out: str = VOL) -> str:
    return f"{mesh}.surf.gii {grid}.nii.gz {out} {more}".strip()


def _typed(kind: str, scale: str, line: str) -> str:
    """A line whose volumes are stored as another type, their values spread over a range."""
    return f"!-nifti-output-datatype {kind} {f'-nifti-output-range {scale} ' if scale else ''}-create-signed-distance-volume {line}"


_TYPES = ("INT8", "UINT8", "INT16", "UINT16", "INT32", "UINT32", "INT64", "UINT64", "FLOAT32", "FLOAT64", "FLOAT128")  # fmt: skip
_WINDINGS = ("EVEN_ODD", "NEGATIVE", "NONZERO", "NORMALS")
DISTANCE: dict[str, tuple[str, list[str]]] = {
    "calls": ("fMRIPrep's call", [_distance("fine", "one"), _distance("ball", "one"), _distance("fine", "uneven"), _distance("fine", "tilted"), _distance("sheet", "one"), _distance("ball", "one", ROI), _distance("ball", "one", "-disable-provenance")]),
    "surfaces": ("surfaces of every kind", [_distance(k, "two", ROI) for k in SOLIDS]),
    "files": ("surface files of every kind", ["metric.func.gii two.nii.gz out.nii.gz", "nosuch.gii two.nii.gz out.nii.gz", "nosuch.gii nosuch.nii out.nii.gz"]),
    "winding": ("every way to find the side", [_distance(k, g, f"-winding {w} {ROI}") for w in _WINDINGS for k, g in (("ball", "one"), ("inward", "two"), ("nested", "one"), ("nested-out", "two"), ("crossing", "one"), ("sheet", "one"), ("half", "two"), ("whole", "whole"), ("box", "whole"), ("coarse", "two"), ("patched", "two"), ("doubled", "two"), ("sliver", "two"), ("shrunk", "one"), ("joined-01", "one"), ("one", "tilted"), ("fine", "vertical-i"), ("fine", "vertical-j"), ("nan", "two"), ("line", "two"))]),
    "grids": ("volumes of every kind", [_distance("ball", k, ROI) for k in GRIDS] + [_distance("fine", k) for k in ("two", "sheared", "vertical-i", "wide")] + [f"ball.surf.gii v/{k} out.nii.gz" for k in VOLUMES] + ["ball.surf.gii nosuch.nii out.nii.gz", "ball.surf.gii v/dir.nii out.nii.gz"]),
    "limits": ("the exact and the approximate limits", [_distance(k, g, f"-exact-limit {e} -approx-limit {a} {ROI}") for k, g in (("ball", "one"), ("coarse", "two"), ("coarse-far", "wide")) for e, a in ((0.5, 20), (1, 3), (3, 3), (3, 2), (3, 3.5), (2.5, 4), (5, 5.5), (5, 6), (8, 12), (12, 30), (30, 60), (0.01, 5), (2, 1000), (4, -3))]
               + [_distance("ball", "two", f"-exact-limit {e} {ROI}") for e in ("0", "-1", "nan", "inf", "1e-30", "1e39", "1e10", "1e20", "1e-50", "x")] + [_distance("ball", "two", f"-approx-limit {e} {ROI}") for e in ("0", "nan", "inf", "-inf", "1e39", "x")] + [_distance("fine", "two", f"-exact-limit {e} -approx-limit 0 {ROI}") for e in (0.3, 1, 2, 10, 25)] + [_distance("loose", g, f"-exact-limit 3 {ROI}") for g in ("one", "two")] + [_distance("fine", "one", f"-exact-limit {e}") for e in (1, 7)]),
    "neighbourhood": ("the steps of the approximation", [_distance(k, g, f"-exact-limit 2 -approx-neighborhood {n}") for k, g in (("ball", "one"), ("fine", "uneven"), ("sheet", "tilted")) for n in (1, 2, 3, 4)] + [_distance(more=f"-approx-neighborhood {n}") for n in ("0", "-1", "7", "4294967296", "4294967297", "4294967295", "x", "1.5", "")]),
    "fill": ("the value of the other voxels", [_distance("ball", "one", f"-exact-limit 1 -approx-limit 2 -fill-value {v} {ROI}") for v in ("-7.5", "100", "nan", "-inf", "1e39", "1e-46", "-0", "x")]),
    "types": ("volumes of every type", [_typed(t, r, _distance("ball", "two", f"-exact-limit 3 -approx-limit 6 -fill-value -100 {ROI}")) for t in _TYPES for r in ("", "-10 10", "0 1", "5 -5")]
              + [_typed(t, r, _distance("ball", "two", f"-exact-limit 3 -approx-limit 6 -fill-value {v}")) for t in _TYPES for r in ("", "-10 10") for v in ("nan", "inf", "-inf", "9223372036854775808", "18446744073709551616", "-9223372036854775808", "2147483648", "0.49999997", "-0.5", "254.5")]
              + [_typed(t, r, _distance("ball", "two")) for t in ("INT16", "FLOAT32", "FLOAT64") for r in ("0 0", "nan 1", "0 inf", "1e300 2e300", "0 1e-40", "-32768 32767", "-1e308 1e308")] + ["!-nifti-output-range -5 20 -create-signed-distance-volume " + _distance("ball", "two"), "!-nifti-output-datatype INT7 -create-signed-distance-volume " + _distance(), "!-nifti-output-datatype -create-signed-distance-volume " + _distance()]),
    "outputs": ("names of outputs", [_distance(out=o) for o in ("out.nii", "out.gz", "out", "dir/out.nii.gz", "dir", "nosuch/out.nii.gz", "nosuch/out.nii", "readonly.nii.gz", "two.nii.gz", "<DIR>/out.nii", "''")] + [_distance(more=f"-roi-out {o}") for o in ("roi.nii", "out.nii.gz", "roi", "dir", "nosuch/roi.nii.gz", "two.nii.gz")] + [_distance(out="out.nii", more="-roi-out out.nii"), _distance(out="dir", more="-roi-out roi.nii")]),
    "arguments": ("wrong arguments", ["", "ball.surf.gii", "ball.surf.gii two.nii.gz", _distance() + " more", _distance() + " -x", _distance(more="-winding even_odd"), _distance(more="-winding X -exact-limit 0"), _distance(more="-exact-limit 0 -approx-neighborhood 0"), "ball.surf.gii nosuch.nii out.nii.gz -winding X", _distance(more="-winding"), _distance(more="-roi-out"), _distance(more="-roi-out a.nii -roi-out b.nii"), "-winding NEGATIVE ball.surf.gii -roi-out roi.nii two.nii.gz -fill-value 3 out.nii.gz", _distance(more="-exact-limit 0 -winding NORMALS"), "!-completion -create-signed-distance-volume a b", "!-completion -create-signed-distance-volume a b c -winding", "!-create-signed-distance-volume"]),
}  # fmt: skip


def draw_distance(rng: np.random.Generator, where: Path) -> str:
    """A surface with some of its vertices moved or brought together, in a volume drawn at random."""
    points, triangles = ball(int(rng.integers(1, 9))) if rng.random() < 0.8 else _sheet(int(rng.integers(1, 9)), 0.3)  # fmt: skip
    size = rng.uniform(2, 14, 3)
    points = points * size + rng.normal(size=points.shape) * float(rng.choice([0, 0.05, 0.5, 2]))
    if rng.random() < 0.3:
        points = np.rint(points)
    if rng.random() < 0.25:
        for t in triangles[rng.integers(0, len(triangles), int(rng.integers(1, 4)))]:
            points[t[rng.integers(0, 3)]] = points[t[rng.integers(0, 3)]]
    if rng.random() < 0.3:
        other, more = ball(int(rng.integers(1, 5)))
        points, triangles = _join(
            (points, triangles), (other * rng.uniform(1, 8) + rng.normal(size=3) * 4, more)
        )
    triangles = np.array([np.roll(t, k) for t, k in zip(triangles, rng.integers(0, 3, len(triangles)), strict=True)])[rng.permutation(len(triangles))]  # fmt: skip
    step = np.round(rng.uniform(0.8, 3.5, 3), int(rng.integers(0, 4))) + 0.0
    way = rng.random()
    turn = np.eye(3)[rng.permutation(3)] * rng.choice([-1.0, 1.0], 3) if way < 0.6 else np.linalg.qr(rng.normal(size=(3, 3)))[0]  # fmt: skip
    turn = turn @ (np.eye(3) + rng.normal(size=(3, 3)) * 0.1) if way > 0.9 else turn
    shape = tuple(int(n) for n in rng.integers(1, 26, 3))
    centre = np.round(rng.normal(size=3) * 3, int(rng.integers(0, 3)))
    write(where, {"drawn.surf.gii": surface(points, triangles), "drawn.nii.gz": _grid(shape, turn * step, tuple(centre))})  # fmt: skip
    options = [
        f"-winding {rng.choice(_WINDINGS)}",
        f"-exact-limit {rng.uniform(0.2, 9):.3g}",
        f"-approx-limit {rng.uniform(0, 25):.3g}",
        f"-approx-neighborhood {rng.integers(1, 4)}",
        "-fill-value -50",
        ROI,
    ]
    line = f"drawn.surf.gii drawn.nii.gz out.nii.gz {' '.join(o for o in options if rng.random() < 0.5)}"
    if rng.random() < 0.2:
        low = rng.uniform(-60, 0)
        return _typed(str(rng.choice(_TYPES)), f"{low:.4g} {low + rng.uniform(1, 90):.4g}" if rng.random() < 0.7 else "", line)  # fmt: skip
    return line


COMMANDS = (
    Command("create-signed-distance-volume", distance_files, DISTANCE, draw_distance, {"smoke": (20, 41), "standard": (400, 42), "full": (4000, 43)},
            real=("@.white.surf.gii t1w.nii.gz out.nii.gz", "@.white.surf.gii t1w.nii.gz out.nii.gz -winding NORMALS -approx-limit 8 -roi-out roi.nii.gz")),
)  # fmt: skip
