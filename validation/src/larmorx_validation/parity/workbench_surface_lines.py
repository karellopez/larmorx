# SPDX-License-Identifier: Apache-2.0
"""The command lines of the Workbench suites that change or compare surfaces
(``-surface-affine-regression``, ``-surface-modify-sphere``), and the small files they run on
(``workbench.py``). Open to clean-room implementers: it holds nothing of Workbench's."""

from __future__ import annotations

from pathlib import Path

import numpy as np

from larmorx_validation.parity.workbench import Command
from larmorx_validation.parity.workbench_files import ball, surface, write
from larmorx_validation.parity.workbench_lines import POINTS, SPHERES, SURF, SURFACES, TRIANGLES

_MATRIX = np.array([[0.9, 0.1, -0.02], [-0.1, 1.05, 0.03], [0.01, 0.02, 0.97]])


def _moved(points: np.ndarray, noise: float = 0.0) -> np.ndarray:
    """Points moved by an affine, and a little more each by itself."""
    return points @ _MATRIX.T + [3, -7.5, 10] + np.random.default_rng(3).normal(size=points.shape) * noise  # fmt: skip


def _pairs() -> dict[str, str]:
    """Surfaces on the mesh of ``POINTS``, and on others."""
    fine, fine_triangles = ball(6)
    fine = fine * [40, 60, 50] + [-30, 5, 12]
    spoilt = {k: np.where(np.arange(POINTS.size).reshape(POINTS.shape) == 13, v, POINTS) for k, v in (("nan", np.nan), ("inf", np.inf))}  # fmt: skip
    meshes = {
        "source": (POINTS, TRIANGLES), "moved": (_moved(POINTS), TRIANGLES), "noisy": (_moved(POINTS, 2.0), TRIANGLES), "turned": (_moved(POINTS), TRIANGLES[:, ::-1]), "fewer": (POINTS, TRIANGLES[1:]), "fine": (fine, fine_triangles), "fine-noisy": (_moved(fine, 0.5), fine_triangles),
        "flat-z": (POINTS * [1, 1, 0], TRIANGLES), "flat-x": (POINTS * [0, 1, 1], TRIANGLES), "level": (POINTS * [1, 1, 0] + [0, 0, 12.3], TRIANGLES), "tilted": (np.column_stack([POINTS[:, :2], POINTS[:, 0] * 0.3 - POINTS[:, 1] * 0.7 + 4]), TRIANGLES), "line": (POINTS * [1, 0, 0], TRIANGLES), "point": (POINTS * 0 + 2, TRIANGLES), "origin": (POINTS * 0, TRIANGLES), "thin": (POINTS * [1, 1, 1e-3], TRIANGLES), "far": (POINTS + 5000, TRIANGLES), "small": (POINTS * 1e-12, TRIANGLES), "large": (POINTS * 1e18, TRIANGLES), "larger": (POINTS * 1e25, TRIANGLES), "one": (POINTS[:3], np.array([[0, 1, 2]])), **{k: (v, TRIANGLES) for k, v in spoilt.items()},
    }  # fmt: skip
    return {k: surface(*m) for k, m in meshes.items()}


PAIRS = _pairs()


def pair_files(where: Path) -> None:
    """The surfaces of ``-surface-affine-regression``."""
    write(where, {f"{k}.surf.gii": c for k, c in PAIRS.items()} | {"dir/x": "", "readonly.txt": "kept", "metric.func.gii": SURFACES["metric"]})  # fmt: skip
    (where / "empty").mkdir()


def _regress(a: str = "source", b: str = "moved", out: str = "out.txt") -> str:
    return f"{a}.surf.gii {b}.surf.gii {out}"


REGRESSION: dict[str, tuple[str, list[str]]] = {
    "calls": ("fMRIPrep's kind of call", [_regress(), _regress("source", "noisy"), _regress("noisy", "source"), _regress("fine", "fine-noisy"), _regress("fine-noisy", "fine"), _regress("source", "source"), "-disable-provenance " + _regress()]),
    "meshes": ("meshes that match and that do not", [_regress("source", k) for k in ("turned", "fewer", "fine", "one")] + [_regress("turned", "moved"), _regress("fine", "source"), _regress("one", "one")]),
    "shapes": ("surfaces without a thickness, tiny, huge and far ones", [_regress(k, "moved") for k in ("flat-z", "flat-x", "level", "tilted", "line", "point", "origin", "thin", "far", "small", "large", "larger", "nan", "inf")] + [_regress("source", k) for k in ("flat-z", "flat-x", "level", "tilted", "line", "point", "origin", "thin", "far", "small", "large", "larger", "nan", "inf")] + [_regress("flat-z", "flat-z"), _regress("large", "small"), _regress("small", "large"), _regress("nan", "nan"), _regress("far", "far")]),
    "arguments": ("wrong arguments and files", ["", "source.surf.gii", "source.surf.gii moved.surf.gii", _regress() + " more", _regress() + " -x", _regress("nosuch"), _regress("source", "nosuch"), "metric.func.gii moved.surf.gii out.txt", _regress(out="dir"), _regress(out="empty"), _regress(out="''"), _regress(out="readonly.txt"), _regress(out="nosuch/out.txt"), _regress(out="dir/out.txt"), _regress(out="source.surf.gii"), _regress(out="'a b.txt'"), _regress(out="<DIR>/out.txt"), _regress(out="-x"), "!-surface-affine-regression", "!-completion -surface-affine-regression a b"]),
}  # fmt: skip


def draw_regression(rng: np.random.Generator, where: Path) -> str:
    """Two surfaces on one mesh, one moved by an affine drawn at random."""
    points, triangles = ball(int(rng.integers(1, 9)))
    points = points * rng.uniform(0.5, 90, 3) + rng.normal(size=3) * float(rng.choice([0, 20, 200]))
    moved = points @ (np.eye(3) + rng.normal(size=(3, 3)) * float(rng.choice([0, 0.05, 0.5]))) + rng.normal(size=3) * 10  # fmt: skip
    moved = moved + rng.normal(size=points.shape) * float(rng.choice([0, 0.01, 1, 5]))
    write(where, {"drawn-a.surf.gii": surface(points, triangles), "drawn-b.surf.gii": surface(moved, triangles)})  # fmt: skip
    return "drawn-a.surf.gii drawn-b.surf.gii out.txt"


def modify_files(where: Path) -> None:
    """The spheres of ``-surface-modify-sphere``."""
    points, triangles = ball(3)
    more = {
        "egg-little": points * [100, 100, 104.9], "egg-more": points * [100, 100, 105.1], "moved": points * 50 + [1, -2, 3], "origin": np.where((np.arange(len(points)) == 5)[:, None], 0, points * 10), "two-origins": np.where((np.arange(len(points)) % 9 == 5)[:, None], 0, points * 10), "tiny-vertex": np.where((np.arange(len(points)) == 5)[:, None], 1e-25, points * 10),
        "both": np.where((np.arange(len(points)) % 9 == 5)[:, None], [[np.nan, 1, 2]], np.where((np.arange(len(points)) % 9 == 4)[:, None], 0, points * 10)),
    }  # fmt: skip
    write(where, {f"{k}.surf.gii": c for k, c in SPHERES.items()} | {f"{k}.surf.gii": surface(p, triangles) for k, p in more.items()} | {"dir/x": "", "readonly.surf.gii": "kept"})  # fmt: skip


def _modify(sphere: str = "in", radius: str = "100", out: str = SURF, more: str = "") -> str:
    return f"{sphere}.surf.gii {radius} {out} {more}".strip()


_ODD = ("egg", "egg-little", "egg-more", "moved", "origin", "two-origins", "tiny-vertex", "both", "nan", "nan-first", "inf", "zero", "one", "loose", "loose-out", "tiny", "tinier", "huge", "huger", "off", "nearly", "beyond", "bare", "metric")  # fmt: skip
MODIFY: dict[str, tuple[str, list[str]]] = {
    "calls": ("fMRIPrep's call", [_modify(), _modify("fine"), _modify("to", "1"), _modify("in", "50.25"), _modify(more="-recenter"), _modify("fine", "100", SURF, "-recenter"), _modify(more="-disable-provenance")]),
    "spheres": ("spheres of every kind", [_modify(k, "100", SURF, m) for k in _ODD for m in ("", "-recenter")]),
    "radius": ("every radius", [_modify("in", r) for r in ("0", "-5", "1e-30", "1e39", "1e-50", "nan", "inf", "-inf", "1e38", "x", "", "1,5", "0x10", " 7 ".replace(" ", ""))] + [_modify("origin", r) for r in ("-5", "nan", "0")]),
    "arguments": ("wrong arguments and files", ["", "in.surf.gii", "in.surf.gii 100", _modify(more="x"), _modify(more="-x"), _modify(more="-recenter -recenter"), "-recenter in.surf.gii 100 out.surf.gii", "in.surf.gii -recenter 100 out.surf.gii", _modify("nosuch"), _modify("nosuch", "x"), _modify(out="dir"), _modify(out="readonly.surf.gii"), _modify(out="in.surf.gii"), _modify(out="out.gii"), "!-surface-modify-sphere", "!-completion -surface-modify-sphere a b c"]),
}  # fmt: skip


def draw_modify(rng: np.random.Generator, where: Path) -> str:
    """A sphere that is not quite one."""
    points, triangles = ball(int(rng.integers(1, 9)))
    points = points * float(rng.choice([1, 37.5, 100])) + rng.normal(size=points.shape) * float(rng.choice([0, 1e-4, 0.5, 3])) + rng.normal(size=3) * float(rng.choice([0, 0.01, 4]))  # fmt: skip
    if rng.random() < 0.3:
        points[rng.integers(0, len(points))] = float(rng.choice([0, np.nan]))
    write(where, {"drawn.surf.gii": surface(points, triangles)})
    return f"drawn.surf.gii {rng.uniform(0.1, 200):.{rng.integers(1, 9)}g} out.surf.gii {'-recenter' if rng.random() < 0.5 else ''}"


COMMANDS = (
    Command("surface-affine-regression", pair_files, REGRESSION, draw_regression, {"smoke": (10, 51), "standard": (200, 52), "full": (2000, 53)},
            real=("@.white.surf.gii @.sphere.reg.surf.gii out.txt",)),
    Command("surface-modify-sphere", modify_files, MODIFY, draw_modify, {"smoke": (10, 61), "standard": (200, 62), "full": (2000, 63)},
            real=("@.sphere.reg.surf.gii 100 out.surf.gii -recenter",)),
)  # fmt: skip
