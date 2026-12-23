# SPDX-License-Identifier: Apache-2.0
"""The command lines of the Workbench suite about ``-metric-dilate``, and the small files they run on
(``workbench.py``). Open to clean-room implementers: it holds nothing of Workbench's."""

from __future__ import annotations

from pathlib import Path

import numpy as np

from larmorx_validation.parity.workbench import Command
from larmorx_validation.parity.workbench_files import array, ball, gifti, surface, write
from larmorx_validation.parity.workbench_lines import METRICS, PALETTES, SURFACES

RIGHT = {"AnatomicalStructurePrimary": "CortexRight", "Provenance": "by hand"}
#: The balls: how often an edge is divided, and their three half axes in mm.
BALLS = {"fine": (12, (20, 30, 25)), "coarse": (3, (20, 30, 25)), "even": (6, (1, 1, 1))}


def _metrics(points: np.ndarray, triangles: np.ndarray, seed: int) -> dict[str, str]:
    """Values with zeros in patches, regions of bad vertices and of data, and areas."""
    n = len(points)
    rng = np.random.default_rng(seed)
    unit = points / np.sqrt((points**2).sum(1, keepdims=True))
    near = unit @ np.array([[0, 0, 1.0], [0.6, 0.8, 0], [-0.6, 0, -0.8]]).T
    patch = (near > [0.8, 0.9, 0.93]).any(1)
    smooth = 3 * near[:, 0] + np.sin(4 * unit[:, 1]) + 5 + rng.random(n) * 0.1
    v = np.where(patch, 0.0, smooth)
    each = np.arange(n)
    odd = np.where(each % 11 == 3, np.nan, v)
    maps = {"one": v, "two": np.where(each % 3 == 0, 0, smooth), "three": np.where(patch, 0.0, -smooth), "same": v * 2}  # fmt: skip
    data = {
        "patch": v, "speckled": np.where(rng.random(n) < 0.4, 0, smooth), "nearly": np.where(each == 5, smooth, 0), "zeros": v * 0, "full": smooth, "nan": odd, "inf": np.where(each % 11 == 3, np.inf, v), "infs": np.where(each % 11 == 3, np.where(each % 2, np.inf, -np.inf), v), "mixed": np.where(each % 7 == 3, np.choose(each % 3, [np.nan, np.inf, -np.inf]), v), "minus-zero": np.where(patch, -0.0, smooth), "large": np.where(patch, 0, smooth * 5e37), "little": np.where(patch, 0, smooth * 1e-41), "steps": np.where(patch, 0, np.rint(smooth)),
        "bad": patch, "bad-odd": np.where(each % 5 == 0, np.nan, np.where(patch, 1e-30, -1)), "bad-all": each >= 0, "bad-none": each < 0, "bad-one": each == 7,
        "data": each % 4 != 0, "data-half": near[:, 0] < 0.85, "data-none": each < 0, "data-odd": np.where(each % 7 == 0, np.nan, 1.0),
        "area": 0.5 + rng.random(n) * 3, "area-zero": np.zeros(n), "area-minus": rng.random(n) - 0.3, "area-some": (each % 3 > 0) * 2.0, "area-nan": np.where(each % 9, 1.0, np.nan),
    }  # fmt: skip
    colour = f"<MD><Name>PaletteColorMapping</Name><Value><![CDATA[{PALETTES['full']}]]></Value></MD></MetaData>"  # fmt: skip
    out = {k: gifti(array(x, names={"Name": k}), entries=RIGHT) for k, x in data.items()}
    out["maps"] = gifti(*[array(x, names={"Name": k}).replace("</MetaData>", colour) if k == "two" else array(x, names={"Name": k}) for k, x in maps.items()], entries=RIGHT)  # fmt: skip
    out["bads"] = gifti(*[array(x) for x in (patch, each % 3 == 0, ~patch, each % 5 == 1)])
    out["bads-2"] = gifti(array(patch), array(each % 3 == 0))
    out["bads-6"] = gifti(*[array(each % k == 0) for k in range(2, 8)])
    return out


def dilate_files(where: Path) -> None:
    """The surfaces and metrics."""
    for name, (n, axes) in BALLS.items():
        points, triangles = ball(n)
        mesh = points * axes
        joined, odd = mesh.copy(), mesh.copy()
        joined[triangles[4][0]] = joined[triangles[4][1]]
        joined[triangles[9][1]] = joined[triangles[9][2]]
        odd[7] = np.nan
        meshes = {"": (mesh, triangles), "-cut": (mesh, triangles[: len(triangles) * 3 // 4]), "-joined": (joined, triangles), "-nan": (odd, triangles), "-point": (mesh * 0, triangles), "-few": (mesh, triangles[::3]), "-doubled": (mesh, np.vstack([triangles, triangles[:9]])), "-flat": (mesh * [1, 1, 0], triangles)}  # fmt: skip
        write(where, {f"{name}{k}.surf.gii": surface(*m) for k, m in meshes.items()})
        write(where, {f"{name}.{k}.func.gii": c for k, c in _metrics(mesh, triangles, n).items()})
    write(where, {"dir/x": "", "readonly.func.gii": "kept", "other.func.gii": METRICS["plain"], "other.surf.gii": SURFACES["plain"], "empty.func.gii": gifti()})  # fmt: skip


def _dilate(values: str = "patch", distance: str | float = 6, more: str = "", mesh: str = "fine", out: str = "out.func.gii") -> str:  # fmt: skip
    of = mesh.split("-")[0]
    more = more.replace("@", f"{of}.")
    return f"{of}.{values}.func.gii {mesh}.surf.gii {distance} {out} {more}".strip()


_METHODS = ("", "-nearest", "-linear")
_KINDS = ("patch", "speckled", "nearly", "zeros", "full", "nan", "inf", "infs", "mixed", "minus-zero", "large", "little", "steps", "maps")  # fmt: skip
_BAD = "-bad-vertex-roi @{}.func.gii"
DILATE: dict[str, tuple[str, list[str]]] = {
    "calls": ("fMRIPrep's call", [_dilate(v, "10.000000", "-nearest", m) for v in ("patch", "maps", "speckled") for m in ("fine", "coarse")] + [_dilate(more="-nearest -disable-provenance"), _dilate(more="-nearest -column 1")]),
    "values": ("values of every kind", [_dilate(v, d, m, b) for v in _KINDS for m in _METHODS for b, d in (("fine", 6), ("coarse", 15), ("even", 0.6))]),
    "distances": ("the distance", [_dilate("patch", d, m, b) for d in (0, 0.5, 3, 12, 40, 1000, "inf", "nan", "1e39", "1e-30", "-0") for m in _METHODS for b in ("fine", "coarse")] + [_dilate(distance=d) for d in ("-1", "-1e-30", "x", "", "-inf")]),
    "bad": ("a region of bad vertices", [_dilate(v, 6, f"{_BAD.format(b)} {m}") for b in ("bad", "bad-odd", "bad-all", "bad-none", "bad-one", "bads") for m in _METHODS for v in ("full", "patch", "nan", "maps")] + [_dilate(v, 6, f"{_BAD.format('bad')} {m}") for m in _METHODS for v in ("infs", "mixed")]),
    "maps": ("a region for each map", [_dilate("maps", 6, f"{_BAD.format(b)} -match-maps {m} {c}") for b in ("bads", "bads-2", "bads-6", "bad") for m in _METHODS for c in ("", "-column 1", "-column 2", "-column 4")] + [_dilate("patch", 6, f"{_BAD.format('bad')} -match-maps {c}") for c in ("", "-column 1")]),
    "data": ("a region with data", [_dilate(v, 6, f"-data-roi @{d}.func.gii {b} {m}") for d in ("data", "data-half", "data-none", "data-odd") for b in ("", _BAD.format("bad")) for m in _METHODS for v in ("patch", "maps")]),
    "exponent": ("the weights' exponent and the older rule", [_dilate("patch", d, f"-exponent {e} {o} {b}", m) for e in (6, 2, 2.5, 1, 0, -1, 3, 10, 40, 1000, 2.1, 100, -40, "nan", "inf", "1e39") for o in ("", "-legacy-cutoff") for b in ("", _BAD.format("bad")) for m, d in (("fine", 4), ("coarse", 9))] + [_dilate(more="-legacy-cutoff"), _dilate(more="-exponent x"), _dilate(more="-exponent 3 -nearest"), _dilate(more="-exponent 3 -linear -legacy-cutoff")]),
    "areas": ("areas from a metric", [_dilate(v, 6, f"-corrected-areas @{a}.func.gii {b} {m}", k) for a in ("area", "area-zero", "area-minus", "area-some", "area-nan", "bads") for b in ("", _BAD.format("bad")) for m in _METHODS for k, v in (("fine", "patch"), ("coarse", "maps"))]),
    "surfaces": ("surfaces of every kind", [_dilate(v, d, f"{b} {m}", f"{k}-{s}") for s in ("cut", "joined", "nan", "point", "few", "doubled", "flat") for k, d in (("fine", 5), ("coarse", 12)) for m in _METHODS for b, v in (("", "speckled"), (_BAD.format("bad"), "full"))] + [_dilate("speckled", 5, f"-corrected-areas @area.func.gii {m}", f"fine-{s}") for s in ("joined", "cut", "point") for m in _METHODS]),
    "column": ("one column", [_dilate("maps", 6, f"-column {c} {m}") for c in ("1", "4", "two", "same", "5", "0", "x", "''") for m in ("", "-linear")]),
    "outputs": ("names of outputs", [_dilate(mesh="coarse", out=o) for o in ("out.shape.gii", "out.gii", "dir/out.func.gii", "dir", "nosuch/out.func.gii", "readonly.func.gii", "coarse.patch.func.gii", "''")]),
    "arguments": ("wrong arguments and files", ["", "fine.patch.func.gii fine.surf.gii 4", _dilate(more="-nearest -linear"), _dilate(more="-linear -column 9"), _dilate(more="-column 9 -nearest -linear"), _dilate(more="x"), _dilate(more="-nearest -nearest"), _dilate(more="-bad-vertex-roi"), _dilate(more="-match-maps"), _dilate(more="-bad-vertex-roi nosuch.gii"), _dilate(more="-bad-vertex-roi coarse.bad.func.gii"), _dilate(more="-bad-vertex-roi coarse.bads.func.gii -match-maps"), _dilate(more="-data-roi coarse.data.func.gii"), _dilate(more="-corrected-areas coarse.area.func.gii"), _dilate(more="-bad-vertex-roi empty.func.gii"), _dilate(more="-data-roi empty.func.gii -corrected-areas empty.func.gii"), _dilate(distance=-1, more="-data-roi coarse.data.func.gii"),
                  "coarse.patch.func.gii fine.surf.gii 4 out.func.gii", "empty.func.gii fine.surf.gii 4 out.func.gii", "nosuch.gii fine.surf.gii 4 out.func.gii", "fine.patch.func.gii nosuch.gii 4 out.func.gii", "fine.surf.gii fine.patch.func.gii 4 out.func.gii", "-nearest fine.patch.func.gii -column 1 fine.surf.gii 4 out.func.gii", "!-metric-dilate", "!-completion -metric-dilate a b 3 c", "!-completion -metric-dilate a b 3 c -bad-vertex-roi d"]),
}  # fmt: skip


def draw_dilate(rng: np.random.Generator, where: Path) -> str:
    """Values with zeros drawn at random on a ball that is not quite one."""
    points, triangles = ball(int(rng.integers(1, 11)))
    triangles = np.array([np.roll(t, k) for t, k in zip(triangles, rng.integers(0, 3, len(triangles)), strict=True)])[rng.permutation(len(triangles))]  # fmt: skip
    if rng.random() < 0.3:
        triangles = triangles[: max(1, len(triangles) * 2 // 3)]
    unit = points
    points = points * rng.uniform(5, 30, 3) + rng.normal(size=points.shape) * float(rng.choice([0, 0.1, 1]))  # fmt: skip
    if rng.random() < 0.2:
        points = np.rint(points)
    n = len(points)

    def patches() -> np.ndarray:
        at = rng.normal(size=(3, int(rng.integers(1, 5))))
        return (unit @ (at / np.sqrt((at**2).sum(0))) > rng.uniform(0.5, 1, at.shape[1])).any(1)

    maps = int(rng.integers(1, 4))
    values = [np.where(patches() | (rng.random(n) < 0.05), 0, rng.normal(size=n) * 5 + unit @ [9, 3, 2]) for _ in range(maps)]  # fmt: skip
    if maps > 1 and rng.random() < 0.4:
        values[1] = np.where(values[0] == 0, 0, values[1] + 1)
    write(where, {"drawn.surf.gii": surface(points, triangles), "drawn.func.gii": gifti(*map(array, values)), "bad.func.gii": gifti(*[array(patches()) for _ in range(maps)]),
                  "data.func.gii": gifti(array(rng.random(n) > 0.2)), "area.func.gii": gifti(array(rng.random(n) * float(rng.choice([1, 5]))))})  # fmt: skip
    options = [
        str(rng.choice(_METHODS)),
        f"-bad-vertex-roi bad.func.gii {f'-match-maps -column {rng.integers(1, maps + 1)}' if rng.random() < 0.3 else ''}",
        "-data-roi data.func.gii",
        "-corrected-areas area.func.gii",
        f"-exponent {rng.uniform(0.5, 9):.3g}",
        "-legacy-cutoff",
    ]
    return f"drawn.func.gii drawn.surf.gii {rng.uniform(0, 15):.3g} out.func.gii {' '.join(o for o, p in zip(options, (0.8, 0.4, 0.3, 0.25, 0.4, 0.2), strict=True) if rng.random() < p)}"


#: Lines that ask for a map the region of bad vertices does not have: Workbench takes what lies behind its
#: list of maps, larmorx says so.
_NO_MAP = {_dilate("maps", 6, f"{_BAD.format(b)} -match-maps {m} -column {c}"): "WB-22" for b, c in (("bad", 2), ("bad", 4), ("bads-2", 4)) for m in _METHODS}  # fmt: skip
COMMANDS = (
    Command("metric-dilate", dilate_files, DILATE, draw_dilate, {"smoke": (20, 121), "standard": (400, 122), "full": (4000, 123)}, unlike=_NO_MAP, rounded=True,
            real=("@.maps.shape.gii @.white.surf.gii 10.000000 out.shape.gii -nearest", "@.maps.shape.gii @.white.surf.gii 4 out.shape.gii", "@.maps.shape.gii @.white.surf.gii 3 out.shape.gii -linear -column thickness")),
)  # fmt: skip
