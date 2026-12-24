# SPDX-License-Identifier: Apache-2.0
"""Two of ``wb_command``'s decisions as ``parity/workbench_single.py`` writes them down from the specifications, bit for bit
in single precision, beside the official program's answers on drawn files (README.md):

- ``nearest``: the triangle a point belongs to and the shares of its corners (``specs/wb-surface-sphere-project-unproject.md``
  §5), through ``-metric-resample ... BARYCENTRIC -bypass-sphere-check`` of metrics that are 1 at one vertex;
- ``ribbon``: the points of each voxel inside a vertex's solid (``specs/wb-volume-to-surface-mapping.md`` §4.1), through
  ``-output-weights-text``.

Open to clean-room implementers."""

from __future__ import annotations

import argparse
import tempfile
from pathlib import Path

import numpy as np
from larmorx_validation import oracle_cache
from larmorx_validation.parity.workbench_content import Gifti
from larmorx_validation.parity.workbench_files import array, ball, gifti, surface, write
from larmorx_validation.parity.workbench_mapping_lines import volume
from larmorx_validation.parity.workbench_single import INSIDE, Cells, F, counted, inverse
from larmorx_validation.parity.workbench_ties import Line


def drawn_surface(rng: np.random.Generator) -> tuple[np.ndarray, np.ndarray]:
    """A surface with vertices brought together, on lines, folded."""
    points, triangles = ball(int(rng.integers(2, 9)))
    points = points * rng.uniform(3, 60, 3) + rng.normal(size=points.shape) * float(rng.choice([0, 0.1, 2]))  # fmt: skip
    if rng.random() < 0.4:
        points = np.rint(points / 2) * 2
    for t in triangles[rng.integers(0, len(triangles), int(rng.integers(0, 12)))]:
        a, b = rng.permutation(3)[:2]
        points[t[a]] = points[t[b]]
    turned = np.array([np.roll(t, k) for t, k in zip(triangles, rng.integers(0, 3, len(triangles)), strict=True)])  # fmt: skip
    return points.astype(F), turned[rng.permutation(len(turned))]


def drawn_places(rng: np.random.Generator, points: np.ndarray, n: int) -> np.ndarray:
    """Points near a surface, some in line with its vertices, some exactly there."""
    a, b, c = (points[rng.integers(0, len(points), n)] for _ in range(3))
    way = rng.random((n, 1))
    p = np.where(way < 0.3, a, np.where(way < 0.6, a + (b - a) * F(0.5), (a + b + c) / 3))
    off = rng.normal(size=(n, 3)) * rng.choice([0, 0.01, 1, 20], (n, 1))
    return np.where(rng.random((n, 1)) < 0.2, np.rint(p + off), p + off).astype(F)


def compare_nearest(rng: np.random.Generator, at: Path, count: int) -> tuple[int, int, int]:
    """The shares of drawn places in a drawn surface: how many, how many are not Workbench's, and how many are of
    triangles without an area."""
    points, triangles = drawn_surface(rng)
    places = drawn_places(rng, points, count)
    n = len(points)
    fan = np.array([[k, (k + 1) % count, (k + 2) % count] for k in range(count)])
    ones = [array((np.arange(n) == k).astype(F)) for k in range(n)]
    write(at, {"a.func.gii": gifti(*ones), "s.surf.gii": surface(points, triangles), "p.surf.gii": surface(places, fan)})  # fmt: skip
    line = Line("metric-resample", at)
    answer = line.ask(["-metric-resample", "a.func.gii", "s.surf.gii", "p.surf.gii", "BARYCENTRIC", "out.func.gii", "-bypass-sphere-check"])  # fmt: skip
    found = Gifti.of(answer["out.func.gii"])
    assert found is not None
    theirs, cells = found.columns(), Cells(points, triangles)
    wrong = without = 0
    for p, theirs_here in zip(places, theirs, strict=True):
        k, q, on, _ = cells.search(p)
        mine = np.zeros(n, F)
        w = cells.of.shares(k, q, on)
        mine[triangles[k]] = w
        # (a share that is no number makes every value none)
        mine = np.where(np.isnan(w).any(), np.nan, mine)
        wrong += not np.array_equal(mine, theirs_here, equal_nan=True)
        without += bool(cells.of.flat[k]) or (on == INSIDE and np.ptp(cells.of.t[k][:2], 0).max() == 0)  # fmt: skip
    return count, wrong, without


def compare_ribbon(at: Path, words: list[str], some: np.ndarray | None = None) -> tuple[int, int]:
    """The weights of a line's vertices: how many voxels, and at how many vertices they are not Workbench's."""
    line = Line.of(words, at)
    answer = line.ask([*words, "-output-weights-text", "w.txt"])["w.txt"].decode().splitlines()
    (inner, tri), (outer, _) = (line.gifti(n).surface() for n in line.options["-ribbon-constrained"])  # fmt: skip
    v = line.volume(line.params[0])
    form, shape = v.matrix().astype(F), v.values().shape[:3]
    back = inverse(form)
    n = int(line.options.get("-voxel-subdiv", ["3"])[0])
    order = np.argsort(tri.ravel(), kind="stable") // 3
    first = np.searchsorted(np.sort(tri.ravel()), np.arange(len(inner) + 1))
    voxels = wrong = 0
    for k in range(len(inner)) if some is None else some:
        mine = counted(tri[order[first[k] : first[k + 1]]], inner, outer, int(k), "-thin-columns" in line.options, form, back, shape, n)  # fmt: skip
        row = answer[k].replace(",", " ").split()[2:]
        theirs = {tuple(map(int, row[c : c + 3])): float(row[c + 3]) for c in range(0, len(row), 4)}
        voxels += len(theirs)
        same = mine.keys() == theirs.keys() and all(float(f"{mine[x]:.6g}") == theirs[x] for x in theirs)  # fmt: skip
        wrong += not same
    return voxels, wrong


def drawn_ribbon(rng: np.random.Generator, at: Path) -> list[str]:
    """Two surfaces of one mesh, near each other or crossing, some at whole places, in a volume of any grid."""
    points, triangles = ball(int(rng.integers(2, 8)))
    inner = points * rng.uniform(4, 9, 3) + rng.normal(size=points.shape) * float(rng.choice([0, 0.3]))  # fmt: skip
    outer = inner + points * rng.uniform(0, 3) + rng.normal(size=points.shape) * float(rng.choice([0, 0.3]))  # fmt: skip
    if rng.random() < 0.5:
        inner, outer = np.rint(inner), np.rint(outer)
    away = rng.normal(size=3) * float(rng.choice([0, 60]))
    inner, outer = inner + away, outer + away
    if rng.random() < 0.2:
        triangles = triangles[: len(triangles) // 2]
    step = np.round(rng.uniform(1, 3.5, 3), int(rng.integers(0, 3)))
    turn = np.eye(3)[rng.permutation(3)] if rng.random() < 0.6 else np.linalg.qr(rng.normal(size=(3, 3)))[0]  # fmt: skip
    form = np.eye(4)
    form[:3, :3] = turn * step
    form[:3, 3] = np.round(away - form[:3, :3] @ [7.5, 7.5, 7.5], int(rng.integers(0, 3)))
    write(at, {"v.nii": volume(np.zeros((16, 16, 16)), form=form), "i.surf.gii": surface(inner, triangles), "o.surf.gii": surface(outer, triangles)})  # fmt: skip
    more = [["-thin-columns"], ["-voxel-subdiv", str(rng.integers(1, 5))]]
    return ["-volume-to-surface-mapping", "v.nii", "i.surf.gii", "out.func.gii", "-ribbon-constrained", "i.surf.gii", "o.surf.gii", *[w for m in more if rng.random() < 0.5 for w in m]]  # fmt: skip


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("which", choices=["nearest", "ribbon"])
    parser.add_argument("--files", type=int, default=40, help="drawn files")
    parser.add_argument("--places", type=int, default=200, help="places in each surface")
    parser.add_argument("--seed", type=int, default=1)
    args = parser.parse_args()
    oracle_cache.begin_case("bits")
    np.seterr(all="ignore")
    rng = np.random.default_rng(args.seed)
    totals = np.zeros(3, int)
    for k in range(args.files):
        with tempfile.TemporaryDirectory(prefix="lx-bits_") as folder:
            at = Path(folder)
            if args.which == "nearest":
                found = compare_nearest(rng, at, args.places)
            else:
                found = (*compare_ribbon(at, drawn_ribbon(rng, at)), 0)
        totals += found
        if found[1]:
            print(f"file {k}: {found}")
    print({"nearest": "places, wrong, on triangles without an area:", "ribbon": "voxels, vertices wrong:"}[args.which], *totals)  # fmt: skip


if __name__ == "__main__":
    main()
