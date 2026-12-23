# SPDX-License-Identifier: Apache-2.0
"""The command lines of the Workbench suites about regions of a surface (``-metric-fill-holes``,
``-metric-remove-islands``), and the small files they run on (``workbench.py``). Open to clean-room
implementers: it holds nothing of Workbench's."""

from __future__ import annotations

from pathlib import Path

import numpy as np

from larmorx_validation.parity.workbench import Command
from larmorx_validation.parity.workbench_files import array, ball, gifti, surface, write
from larmorx_validation.parity.workbench_lines import METRICS, SURFACES

NAMED = {"AnatomicalStructurePrimary": "CortexRight", "Provenance": "by hand"}


def _regions(points: np.ndarray) -> dict[str, np.ndarray]:
    """Regions of a ball: caps around some directions, their rings and what is outside them."""
    unit = points / np.sqrt((points**2).sum(1, keepdims=True))
    at = np.array([[0, 0, 1], [1, 0, 0], [0, -1, 0], [-1, -1, -1]])
    near = unit @ (at / np.sqrt((at**2).sum(1, keepdims=True))).T
    caps = (near > [0.95, 0.8, 0.9, 0.7]).any(1)
    ring = (np.abs(near[:, 0] - 0.7) < 0.15) | (near[:, 1] > 0.9)
    each = np.arange(len(points))
    return {
        "caps": caps, "outside": ~caps, "ring": ring, "all": each >= 0, "none": each < 0, "one": each == 5, "all-but-one": each != 5, "scattered": each % 5 == 0, "most": each % 5 != 0,
        "values": np.where(caps, near[:, 0] + 2, -near[:, 1] * 1e-3), "nan": np.where(each % 7 == 0, np.nan, caps), "inf": np.where(each % 7 == 0, np.inf, -1.0), "minus": -1.0 * caps,
    }  # fmt: skip


def region_files(where: Path) -> None:
    """A fine and a coarse ball of several sizes, regions of them, and areas."""
    for name, n in (("fine", 12), ("coarse", 3)):
        points, triangles = ball(n)
        write(where, {f"{name}.surf.gii": surface(points * [40, 60, 50], triangles), f"{name}-small.surf.gii": surface(points, triangles), f"{name}-tiny.surf.gii": surface(points * 1e-3, triangles), f"{name}-huge.surf.gii": surface(points * 1e6, triangles), f"{name}-cut.surf.gii": surface(points * [40, 60, 50], triangles[: len(triangles) * 3 // 4])})  # fmt: skip
        regions = _regions(points)
        write(where, {f"{name}.{k}.func.gii": gifti(array(v, names={"Name": k}), entries=NAMED) for k, v in regions.items()})  # fmt: skip
        rng = np.random.default_rng(n)
        areas = {"area": rng.random(len(points)) * 3, "little": rng.random(len(points)) * 1e-2, "large": rng.random(len(points)) * 1e9, "minus": rng.random(len(points)) - 0.5, "nan-area": np.where(np.arange(len(points)) % 9, 1.0, np.nan), "zero": np.zeros(len(points))}  # fmt: skip
        write(where, {f"{name}.{k}.func.gii": gifti(array(v)) for k, v in areas.items()})
        columns = [array(regions[k], names={"Name": k}) for k in ("caps", "none", "ring", "all")]
        write(where, {f"{name}.many.func.gii": gifti(*columns, entries=NAMED)})
    write(where, {"dir/x": "", "readonly.func.gii": "kept", "other.func.gii": METRICS["plain"], "other.surf.gii": SURFACES["plain"], "empty.func.gii": gifti()})  # fmt: skip


_REGIONS = tuple(_regions(ball(1)[0]))


def _groups(name: str) -> dict[str, tuple[str, list[str]]]:
    def line(surf: str = "fine", roi: str | None = None, more: str = "", out: str = "out.func.gii") -> str:  # fmt: skip
        return (
            f"{surf}.surf.gii {roi or surf.split('-')[0] + '.caps'}.func.gii {out} {more}".strip()
        )

    return {
        "calls": ("sMRIPrep's kind of call", [line(), line("coarse"), line("fine", "fine.many"), line("coarse", "coarse.many"), line(more="-disable-provenance")]),
        "regions": ("regions of every kind", [line(m, f"{m}.{r}") for m in ("fine", "coarse") for r in _REGIONS]),
        "sizes": ("surfaces of other sizes, and one with a border", [line(f"{m}-{s}", f"{m}.{r}") for m in ("fine", "coarse") for s in ("small", "tiny", "huge", "cut") for r in ("caps", "outside", "ring", "scattered", "values")]),
        "areas": ("areas from a metric", [line(m, f"{m}.{r}", f"-corrected-areas {m}.{a}.func.gii") for m in ("fine", "coarse") for a in ("area", "little", "large", "minus", "nan-area", "zero", "many") for r in ("caps", "outside", "scattered")]),
        "arguments": ("wrong arguments and files", ["", "fine.surf.gii fine.caps.func.gii", line("fine", "coarse.caps"), line("coarse", "fine.caps"), line("fine", "empty"), line(more="-corrected-areas coarse.area.func.gii"), line(more="-corrected-areas empty.func.gii"), line(more="-corrected-areas"), line(more="-corrected-areas nosuch.gii"), line("nosuch", "fine.caps"), line("fine", "nosuch"), line(out="dir"), line(out="readonly.func.gii"), line(out="out.gii"), line(out="fine.caps.func.gii"), line(more="x"), line(more="-x"), "fine.caps.func.gii fine.surf.gii out.func.gii", "other.surf.gii other.func.gii out.func.gii", f"!-{name}", f"!-completion -{name} a b c"]),
    }  # fmt: skip


def draw_region(rng: np.random.Generator, where: Path) -> str:
    """Regions drawn at random on a ball that is not quite one."""
    points, triangles = ball(int(rng.integers(1, 11)))
    triangles = np.array([np.roll(t, k) for t, k in zip(triangles, rng.integers(0, 3, len(triangles)), strict=True)])[rng.permutation(len(triangles))]  # fmt: skip
    if rng.random() < 0.3:
        triangles = triangles[: max(1, len(triangles) * 2 // 3)]
    unit = points
    points = points * rng.uniform(0.5, 3, 3) * float(rng.choice([0.1, 1, 30])) + rng.normal(size=points.shape) * 0.01  # fmt: skip
    regions = []
    for _ in range(int(rng.integers(1, 4))):
        at = rng.normal(size=(3, int(rng.integers(1, 6))))
        near = (unit @ (at / np.sqrt((at**2).sum(0))) > rng.uniform(0.5, 1, at.shape[1])).any(1)
        near ^= rng.random(len(points)) < float(rng.choice([0, 0.05, 0.4]))
        regions.append(near if rng.random() < 0.5 else ~near)
    write(where, {"drawn.surf.gii": surface(points, triangles), "drawn.func.gii": gifti(*map(array, regions)), "area.func.gii": gifti(array(rng.random(len(points)) * float(rng.choice([0.1, 1, 5]))))})  # fmt: skip
    return f"drawn.surf.gii drawn.func.gii out.func.gii {'-corrected-areas area.func.gii' if rng.random() < 0.4 else ''}"


_COUNTS = {"smoke": (10, 91), "standard": (200, 92), "full": (2000, 93)}
COMMANDS = tuple(
    Command(name, region_files, _groups(name), draw_region, _COUNTS, real=("@.white.surf.gii @.roi.shape.gii out.shape.gii",))
    for name in ("metric-fill-holes", "metric-remove-islands")
)  # fmt: skip
