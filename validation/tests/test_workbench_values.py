# SPDX-License-Identifier: Apache-2.0
"""The checker by value for clean rooms of ``wb_command``'s commands (``parity/workbench_values.py``): an answer changed
on purpose passes just within each threshold and fails just beyond it, ties count when they are ties, and nothing else
does. Every file is made here; no original program runs."""

from __future__ import annotations

from pathlib import Path

import numpy as np
import pytest

pytest.importorskip("scipy")

from larmorx_validation.parity import workbench_ties, workbench_values
from larmorx_validation.parity.workbench_files import (
    array,
    ball,
    gifti,
    surface,
    write,
)
from larmorx_validation.parity.workbench_mapping_lines import volume

POINTS, TRIANGLES = ball(4)
HEAD = POINTS * 80
OUT = "out.gii"


def drawn(seed: int = 5) -> np.random.Generator:
    """Numbers of a test's own: they do not depend on which tests ran before it in the same process."""
    return np.random.default_rng(seed)


def judge(at: Path, words: str, mine, theirs, **more: tuple) -> tuple[str, int]:
    """The verdict on one output, and on further ones (``name=(mine, theirs)``)."""
    files = {OUT: (mine, theirs), **{k.replace("_", "."): v for k, v in more.items()}}
    a, b = ({k: v[i].encode() if isinstance(v[i], str) else v[i] for k, v in files.items()} for i in (0, 1))  # fmt: skip
    return workbench_values.judge(words.split(), at, (0, "", "", a), (0, "", "", b))


def moved(points: np.ndarray, much: float) -> np.ndarray:
    """One vertex moved along x."""
    return points + np.where(np.arange(points.size).reshape(points.shape) == 9, much, 0)


@pytest.mark.parametrize(
    ("line", "limit"),
    [
        ("-surface-apply-affine a m.txt out.gii", 1e-4),
        ("-surface-apply-warpfield a w.nii out.gii", 1e-4),
        ("-surface-modify-sphere a 80 out.gii -recenter", 1e-4),
    ],
)
def test_places(tmp_path, line, limit):
    theirs = surface(HEAD, TRIANGLES)
    assert judge(tmp_path, line, theirs, theirs) == ("", 0)
    assert judge(tmp_path, line, surface(moved(HEAD, 0.8 * limit), TRIANGLES), theirs) == ("", 0)
    assert "beyond the threshold" in judge(tmp_path, line, surface(moved(HEAD, 1.3 * limit), TRIANGLES), theirs)[0]  # fmt: skip
    elsewhere = line.replace("out.gii", "<DIR>/dir/../out.gii")
    assert judge(tmp_path, elsewhere, surface(moved(HEAD, 0.8 * limit), TRIANGLES), theirs) == ("", 0)  # fmt: skip
    # a surface a tenth of a head's size: a tenth of the threshold
    small = surface(HEAD / 100, TRIANGLES)
    assert judge(tmp_path, line, surface(moved(HEAD / 100, 0.9 * limit), TRIANGLES), small)[0]
    assert "triangles" in judge(tmp_path, line, surface(HEAD, TRIANGLES[:, [1, 2, 0]]), theirs)[0]
    other = surface(HEAD, TRIANGLES, entries={"x": "y"})
    assert "metadata" in judge(tmp_path, line, other, theirs)[0]


def test_the_same_numbers(tmp_path):
    v = drawn().normal(size=len(POINTS)).astype("f4")
    theirs, near = gifti(array(v)), gifti(array(np.nextafter(v, np.float32(9))))
    for line in ("-metric-mask a b out.gii", "-metric-fill-holes s a out.gii", "-metric-remove-islands s a out.gii", "-volume-to-surface-mapping v s out.gii -enclosing"):  # fmt: skip
        assert judge(tmp_path, line, theirs, theirs) == ("", 0)
        assert judge(tmp_path, line, near, theirs) == ("file out.gii: values", 0)
    line = "-volume-to-surface-mapping v s out.gii -trilinear"
    assert judge(tmp_path, line, near, theirs) == ("", 0)


@pytest.mark.parametrize(
    ("line", "share"),
    [
        ("-metric-resample a s t BARYCENTRIC out.gii", 1e-5),
        ("-metric-dilate a s 5 out.gii", 1e-4),
        ("-volume-to-surface-mapping v s out.gii -cubic", 1e-5),
        ("-volume-to-surface-mapping v s out.gii -ribbon-constrained i o", 1e-4),
        ("-volume-to-surface-mapping v s out.gii -myelin-style r t 1", 1e-5),
    ],
)
def test_values(tmp_path, line, share):
    # (two columns, each with its own range; what is no number must be none)
    v = np.stack([np.linspace(-1, 1, 50), np.linspace(0, 1000, 50)])
    v[0, 4] = np.nan
    theirs = gifti(*map(array, v))

    def changed(column: int, much: float) -> str:
        w = v.copy()
        w[column, 20] += much
        return gifti(*map(array, w))

    for column, wide in ((0, 2), (1, 1000)):
        assert judge(tmp_path, line, changed(column, 0.9 * share * wide), theirs) == ("", 0)
        assert "vertex 20" in judge(tmp_path, line, changed(column, 1.2 * share * wide), theirs)[0]
    w = v.copy()
    w[0, 4] = 0
    assert "vertex 4" in judge(tmp_path, line, gifti(*map(array, w)), theirs)[0]
    region = [gifti(array(np.arange(50) < k)) for k in (20, 21)]
    assert "file roi.gii: values" in judge(tmp_path, f"{line} -valid-roi-out roi.gii", theirs, theirs, roi_gii=(region[0], region[1]))[0]  # fmt: skip


def test_the_nearest_of_two(tmp_path):
    # (a grid of squares: many vertices are as near as others)
    n = 9
    grid = np.array([[x, y, 0.0] for y in range(n) for x in range(n)])
    squares = [(y * n + x, y * n + x + 1, y * n + x + n, y * n + x + n + 1) for y in range(n - 1) for x in range(n - 1)]  # fmt: skip
    mesh = np.array([t for a, b, c, d in squares for t in ((a, b, d), (a, d, c))])
    v = np.arange(1.0, n * n + 1)
    middle = n * n // 2
    v[[middle, middle + 1, middle - 1]] = 0
    write(tmp_path, {"s.surf.gii": surface(grid, mesh), "a.func.gii": gifti(array(v))})
    line = "-metric-dilate a.func.gii s.surf.gii 5 out.gii"

    def with_value(x: float) -> str:
        w = v.copy()
        w[[middle + 1, middle - 1]] = v[[middle + 2, middle - 2]]
        w[middle] = x
        return gifti(array(w))

    above, below, beside = v[middle + n], v[middle - n], v[middle + 2]
    assert judge(tmp_path, f"{line} -nearest", with_value(above), with_value(below)) == ("", 1)
    problem, _ = judge(tmp_path, f"{line} -nearest", with_value(beside), with_value(below))
    assert "no tie at vertex 40" in problem
    # along a slope: up and down, and across, are not as steep
    choices = workbench_ties.dilated(workbench_ties.Line.of(f"{line} -linear".split(), tmp_path))
    found = [float(c.value[0]) for c in choices(middle, 0, np.array([41.0]))]
    assert 41.0 in found
    problem, _ = judge(tmp_path, f"{line} -linear", with_value(30.0), with_value(41.0))
    assert "no tie" in problem


def test_a_real_surface_has_few_ties(tmp_path, monkeypatch):
    v = np.arange(1.0, len(POINTS) + 1)
    v[::3] = 0
    write(tmp_path, {"s.surf.gii": surface(np.rint(HEAD / 9), TRIANGLES), "a.func.gii": gifti(array(v))})  # fmt: skip
    line = workbench_ties.Line.of(["-metric-dilate", "a.func.gii", "s.surf.gii", "30", "out.gii", "-nearest"], tmp_path)  # fmt: skip
    choices = workbench_ties.dilated(line)
    answers = {k: [float(c.value[0]) for c in choices(k, 0, np.zeros(1))] for k in range(0, len(v), 3)}  # fmt: skip
    first, last = v.copy(), v.copy()
    for k, found in answers.items():
        first[k], last[k] = min(found), max(found)
    ties = int((first != last).sum())
    assert ties > 3
    files = [gifti(array(x)) for x in (first, last)]
    assert judge(tmp_path, " ".join(line.words()), *files) == ("", ties)
    monkeypatch.setattr(workbench_values, "REAL", 10)
    assert f"{ties} of {len(v)} vertices beyond" in judge(tmp_path, " ".join(line.words()), *files)[0]  # fmt: skip


def test_a_fold(tmp_path):
    # (a sphere whose triangles all stand there twice, the second time turned round: a vertex has two places)
    back = np.concatenate([TRIANGLES, TRIANGLES])
    away = np.concatenate([POINTS, POINTS @ np.diag([-1.0, -1, 1])])
    write(tmp_path, {"a.gii": surface(HEAD, TRIANGLES), "p.gii": surface(np.concatenate([HEAD, HEAD]), np.concatenate([TRIANGLES, TRIANGLES + len(POINTS)])), "u.gii": surface(away * 100, np.concatenate([TRIANGLES, TRIANGLES + len(POINTS)]))})  # fmt: skip
    assert len(back) == 2 * len(TRIANGLES)
    line = "-surface-sphere-project-unproject a.gii p.gii u.gii out.gii"
    one, other = POINTS * 100, POINTS @ np.diag([-1.0, -1, 1]) * 100
    ties = int((np.abs(one - other).max(1) > 1e-3).sum())
    mixed = [surface(p, TRIANGLES) for p in (one, other)]
    assert judge(tmp_path, line, mixed[0], mixed[1]) == ("", ties)
    assert "no tie" in judge(tmp_path, line, surface(moved(one, 0.01), TRIANGLES), mixed[0])[0]
    assert judge(tmp_path, line, surface(moved(one, 8e-4), TRIANGLES), mixed[0]) == ("", 0)


def test_the_largest_weight(tmp_path):
    # a new vertex in the middle of an edge has two largest weights
    n = len(POINTS)
    a, b, c = TRIANGLES[0]
    middle = POINTS[a] + POINTS[b]
    new = np.concatenate([POINTS, [middle / np.sqrt((middle**2).sum())]]) * 100
    more = np.concatenate([TRIANGLES[1:], [[a, n, c], [n, b, c]]])
    v = np.arange(1.0, n + 1)
    write(tmp_path, {"a.gii": gifti(array(v)), "s.gii": surface(POINTS * 100, TRIANGLES), "t.gii": surface(new, more)})  # fmt: skip
    line = "-metric-resample a.gii s.gii t.gii BARYCENTRIC out.gii -largest"
    answers = {k: gifti(array(np.append(v, v[k]))) for k in (a, b, c)}
    assert judge(tmp_path, line, answers[a], answers[b]) == ("", 1)
    assert "no tie" in judge(tmp_path, line, answers[c], answers[b])[0]


FORM = np.diag([2.0, 2, 2, 1])


def column_files(at: Path, seed: int) -> tuple[np.ndarray, str]:
    """A flat sheet with its inner side on the middles of voxels, and the line that maps a volume to it."""
    n = 6
    grid = np.array([[2 * x + 1.3, 2 * y + 0.9, 4.0] for y in range(n) for x in range(n)])
    squares = [(y * n + x, y * n + x + 1, y * n + x + n, y * n + x + n + 1) for y in range(n - 1) for x in range(n - 1)]  # fmt: skip
    mesh = np.array([t for a, b, c, d in squares for t in ((a, b, d), (a, d, c))])
    values = drawn(seed).normal(size=(8, 8, 8))
    write(at, {"v.nii": volume(values, form=FORM), "i.gii": surface(grid, mesh), "o.gii": surface(grid + np.array([0, 0, 3]), mesh), "m.gii": surface(grid + np.array([0, 0, 1.5]), mesh)})  # fmt: skip
    return values, "-volume-to-surface-mapping v.nii m.gii out.gii -ribbon-constrained i.gii o.gii -voxel-subdiv 1 -output-weights-text w.txt"  # fmt: skip


@pytest.mark.parametrize("seed", range(6))
def test_points_on_a_face(tmp_path, seed):
    values, words = column_files(tmp_path, seed)
    ribbon = workbench_ties.Ribbon(workbench_ties.Line.of(words.split(), tmp_path))
    n, v = len(ribbon.inner), 14
    columns = [ribbon.column(k) for k in range(n)]
    on = columns[v].on_face
    # the inner side holds voxels' middles, the outer one none
    assert on.any() and set(columns[v].voxels[on > 0][:, 2]) == {2}

    def answer(at: int, weights: np.ndarray) -> tuple[str, str]:
        means, table = [], []
        for k, c in enumerate(columns):
            w = weights if k == at else np.where(c.on_face > 0, 0, c.inside)
            x = values[tuple(c.voxels.T)]
            means.append((w * x).sum() / w.sum() if w.sum() else 0)
            some = [(*c.voxels[i], w[i]) for i in np.flatnonzero(w)]
            table.append(", ".join(map(str, [k, len(some), *[f"{x:g}" for s in some for x in s]])))
        return gifti(array(np.array(means))), "\n".join(table) + "\n"

    outside = np.where(on > 0, 0, columns[v].inside)
    theirs = answer(v, outside)
    # (one of the points on the face counts for the other program)
    k = int(np.flatnonzero(on > 0)[0])
    tie = outside.copy()
    tie[k] = 1
    mine = answer(v, tie)
    assert judge(tmp_path, words, mine[0], theirs[0], w_txt=(mine[1], theirs[1])) == ("", 2)
    # a point away from every face is a mistake
    wrong = outside.copy()
    wrong[np.flatnonzero((on == 0) & (outside > 0))[0]] = 0
    mine = answer(v, wrong)
    assert "no tie" in judge(tmp_path, words, mine[0], theirs[0], w_txt=(theirs[1], theirs[1]))[0]
    assert "the weight of vertex 14" in judge(tmp_path, words, theirs[0], theirs[0], w_txt=(mine[1], theirs[1]))[0]  # fmt: skip


def test_distances(tmp_path):
    write(tmp_path, {"s.gii": surface(POINTS * 5, TRIANGLES), "r.nii": volume(np.zeros((7, 7, 7)), form=FORM)})  # fmt: skip
    line = "-create-signed-distance-volume s.gii r.nii out.gii -roi-out roi.nii"
    d = drawn().normal(size=(7, 7, 7)) * 4
    d[3, 3, 3], d[1, 1, 1] = 4e-4, -0.005

    def changed(at: tuple[int, int, int], x: float) -> bytes:
        w = d.copy()
        w[at] = x
        return volume(w, form=FORM)

    theirs, region = volume(d, form=FORM), volume(d > 0, "uint8", form=FORM)
    same = {"roi_nii": (region, region)}
    assert judge(tmp_path, line, theirs, theirs, **same) == ("", 0)
    assert judge(tmp_path, line, changed((1, 2, 3), d[1, 2, 3] + 9e-4), theirs, **same) == ("", 0)
    assert "voxel 1, 2, 3" in judge(tmp_path, line, changed((1, 2, 3), d[1, 2, 3] + 1.1e-3), theirs, **same)[0]  # fmt: skip
    # a sign may turn on the surface only
    assert judge(tmp_path, line, changed((3, 3, 3), -4e-4), theirs, **same) == ("", 0)
    assert "voxel 1, 2, 3" in judge(tmp_path, line, changed((1, 2, 3), -d[1, 2, 3]), theirs, **same)[0]  # fmt: skip
    more = volume(d > -0.01, "uint8", form=FORM)
    assert "file roi.nii: values" in judge(tmp_path, line, theirs, theirs, roi_nii=(more, region))[0]  # fmt: skip
    assert "header" in judge(tmp_path, line, volume(d, form=FORM * 1.001), theirs, **same)[0]


def test_a_volume_of_whole_numbers(tmp_path):
    # (a number that falls between two may be stored as either)
    line = "-create-signed-distance-volume s.gii r.nii out.gii -nifti-output-datatype INT16"
    d = np.arange(27).reshape(3, 3, 3)
    theirs = volume(d, "int16", form=FORM, slope=(0.5, 0))
    d = d.copy()
    d[1, 1, 1] += 1
    assert judge(tmp_path, line, volume(d, "int16", form=FORM, slope=(0.5, 0)), theirs) == ("", 0)
    d[1, 1, 1] += 1
    assert judge(tmp_path, line, volume(d, "int16", form=FORM, slope=(0.5, 0)), theirs)[0]


def test_an_affine(tmp_path):
    write(tmp_path, {"s.gii": surface(HEAD, TRIANGLES), "flat.gii": surface(HEAD * [1, 1, 0], TRIANGLES)})  # fmt: skip
    m = np.array([[1.01, 0.02, 0, 3], [0.1, 0.9, 0, -50], [0, 0, 1, 0], [0, 0, 0, 1]])

    def text(m: np.ndarray) -> str:
        return "".join("  ".join(f"{x:.10f}" for x in row) + "\n" for row in m)

    line = "-surface-affine-regression s.gii t.gii out.gii"
    more, much = m.copy(), m.copy()
    more[0, 0] += 1e-5
    much[0, 1] += 5e-5
    assert judge(tmp_path, line, text(more), text(m)) == ("", 0)
    assert "numbers" in judge(tmp_path, line, text(much), text(m))[0]
    assert "no affine" in judge(tmp_path, line, "1 0 0", text(m))[0]
    assert judge(tmp_path, line.replace("s.gii", "flat.gii"), text(much), text(m)) == ("", 0)


def test_messages_and_files(tmp_path):
    def answer(code: int, err: str, **files: bytes) -> tuple:
        return code, "", err, files

    def error(text: str) -> str:
        return f"\nWhile running:\nwb_command -x\n\nERROR: {text}\n\n"

    words = ["-metric-mask", "a", "b", OUT]
    file = "NAME OF FILE: a.gii\nPATH TO FILE: m\n   "
    pairs = {
        "": (error(f"{file}File is not a valid GIFTI file: tag mismatch\nline 3"), error(f"{file}File is not a valid GIFTI file: letter is expected")),
        "err": (error(f"{file}File does not exist."), error(f"{file}File is not readable due its permissions.")),
    }  # fmt: skip
    for found, (a, b) in pairs.items():
        assert workbench_values.judge(words, tmp_path, answer(255, a), answer(255, b))[0][:3] == found  # fmt: skip
    warned = "\nWARNING: something\n\n"
    assert workbench_values.judge(words, tmp_path, answer(0, ""), answer(0, warned))[0][:3] == "err"
    assert workbench_values.judge(words, tmp_path, answer(0, ""), answer(255, ""))[0][:6] == "status"  # fmt: skip
    assert workbench_values.judge(words, tmp_path, answer(0, "", x=b"1"), answer(0, ""))[0][:5] == "files"  # fmt: skip


def test_palettes_by_their_content(tmp_path):
    def with_palette(text: str) -> str:
        return gifti(array(np.arange(5), names={"Name": "a", "PaletteColorMapping": text}))

    line = "-metric-mask a b out.gii"
    one = "<PaletteColorMapping Version='1'><ScaleMode>MODE_USER_SCALE</ScaleMode><UserScaleValues>-1.000000 0 0 2.5</UserScaleValues></PaletteColorMapping>"  # fmt: skip
    assert judge(tmp_path, line, with_palette(one.replace("-1.000000", "\n -1 ")), with_palette(one)) == ("", 0)  # fmt: skip
    assert "PaletteColorMapping" in judge(tmp_path, line, with_palette(one.replace("2.5", "2.6")), with_palette(one))[0]  # fmt: skip


def test_a_half_line():
    # corners 1 and 2 of the first triangle at one place: with `reproduce` it is the half-line from there through corner 3
    # (WB-11). The second one lies beside it
    along, aside = np.array([0.8, 0.48, 0.36]), np.array([0.6, -0.64, -0.48])
    points = np.array([along * 0, along * 0, along * 10, along * 5 + aside * 8])
    points += np.array([1.3, -2.1, 0.7])
    mesh = workbench_ties.Mesh(points, np.array([[0, 1, 2], [0, 3, 2]]))
    line, beside = {0: 0.5, 1: 0.5}, {0: 0.5, 2: 0.5}

    def near(far: float, off: float = 0) -> list[dict[int, float]]:
        p = points[0] + along * far + aside * off
        return [{k: round(w, 4) for k, w in one.items() if w > 1e-4} for one in mesh.places(p)]

    # between its two places the edge of the other triangle is as near: both answers, just within the threshold ...
    assert line in near(5) and beside in near(5)
    assert line in near(5, 0.8 * workbench_ties.EQUAL)
    # ... and one of them just beyond it, and behind its second place
    assert near(5, 1.2 * workbench_ties.EQUAL) == [beside]
    # (there its shares are a half each, or no numbers where rounding makes both areas 0)
    assert [near(far) for far in (17.3, 20, 23.7, 31.9)].count([line]) >= 2
    assert all(near(far) in ([line], [{}]) for far in (17.3, 20, 23.7, 31.9))
    # corners at three places: no half-line, and one answer
    apart = workbench_ties.Mesh(points + np.outer([0, 1, 0, 0], -aside), mesh.triangles)
    assert apart.reaching is None
    assert len(apart.places(points[0] + along * 5 + aside)) == 1


@pytest.mark.parametrize(("size", "unit"), [(60.0, 0.0), (900.0, 900 * 2.0**-24)])
def test_a_point_that_rounding_puts_on_a_side(size, unit):
    # a face at right angles to z, in a head's coordinates and in ones so large that single precision's last places are
    # farther apart than 1e-5 mm
    limit = max(workbench_ties.EQUAL, unit)
    face = np.array([[-9.0, -9, size], [9, -9, size], [0, 9, size]])

    def touches(point: list[float], face: np.ndarray = face) -> bool:
        p = np.array([point], float)
        return bool(workbench_ties._above(p, face, np.maximum(np.abs(p), 1))[1][0])

    for side in (-1, 1):
        assert touches([0, 0, size + side * 0.9 * limit])
        assert not touches([0, 0, size + side * 1.1 * limit])
    assert not touches([0, 20, size])
    # a vertical face: a point far above it, but in its plane, is under it or not by a rounding
    wall = np.array([[size, 0, 0], [size, 10, 0], [size, 5, 8]])
    step = size * 2.0**-24
    assert touches([size + 0.9 * step, 5, 100], wall) and touches([size, 5, -100], wall)
    assert not touches([size + 1.1 * step, 5, 100], wall)
    assert not touches([size, 20, 100], wall)
    # corners on one line: rounding gives it any plane
    row = np.array([[size, 0, 0], [size + 4, 2, 9], [size + 2, 1, 4.5]])
    assert touches([size + 1, 0.5, 50], row) and not touches([size + 1, 0.6, 50], row)
    # one that leans by more than that has two sides
    assert not touches([size, 5, 100], wall + np.array([[0, 0, 0], [0, 0, 0], [0.01, 0, 0]]))


def test_a_point_under_an_edge():
    # (between two triangles nothing changes when a ray meets the one or the other; an edge of one triangle alone decides)
    face = np.array([[60.0, 0, 5], [70, 0, 5], [60, 10, 7]])
    other = np.array([[70.0, 0, 5], [60, 10, 7], [70, 10, 6]])
    edges = {frozenset(map(tuple, e)) for e in workbench_ties._alone([face, other])}
    assert len(edges) == 4 and frozenset(((70.0, 0, 5), (60.0, 10, 7))) not in edges

    def over(point: list[float]) -> bool:
        p = np.array([point])
        return bool(workbench_ties._over(p, face[0], face[1], np.array([[65.0, 4, 5]]))[0])

    step = (70 + 4) * 2.0**-24
    assert over([65, 0.9 * step, -100]) and not over([65, 1.1 * step, -100])
    assert over([65, 0, 5]) and not over([65, 0, 5.1])


def test_a_voxel_that_the_box_just_reaches(tmp_path):
    # one triangle: around its corners the solid is open, and points below it count; the box ends them. Its lowest index
    # is a voxel's border: that voxel may count or not, one a little farther away does not
    x, y, z = np.eye(3) * 6
    for off, reached in ((0.0, True), (1e-6, True), (1e-2, False)):
        inner = np.array([x + y, x * 2 + y, x + y * 2]) + z / 6 * (2 * 2.5 + off)
        write(tmp_path, {"v.nii": volume(np.ones((8, 8, 8)), form=FORM), "i.gii": surface(inner, np.array([[0, 1, 2]])), "o.gii": surface(inner + z / 2 + x / 4, np.array([[0, 1, 2]]))})  # fmt: skip
        line = workbench_ties.Line.of(["-volume-to-surface-mapping", "v.nii", "i.gii", "out.gii", "-ribbon-constrained", "i.gii", "o.gii"], tmp_path)  # fmt: skip
        column = workbench_ties.Ribbon(line).column(0)
        lowest = column.voxels[:, 2] == 2
        assert lowest.any() == reached and not column.inside[lowest].any()
        assert column.on_face[lowest].any() == reached
        assert column.inside[~lowest].any()


def test_the_means_of_some_points():
    x, share = np.array([1.0, 2, 10]), np.ones(3)

    def found(sure: list[int], on: list[int]) -> list[tuple[float, float]]:
        means = workbench_ties.means(x, share, np.array(sure, float), np.array(on, float))
        return [(float(c.value[0]), c.slack) for c in means]

    # one point of the last voxel on a face: out, half in, in; nothing between
    assert found([2, 2, 0], [0, 0, 1]) == [(1.5, 0), (11 / 4.5, 0), (16 / 5, 0)]  # fmt: skip
    # none inside for certain: perhaps no data
    assert found([0, 0, 0], [0, 0, 1]) == [(0.0, 0), (10.0, 0)]
    # very many: the least mean has all the points of the voxels below it and none of the last one's
    ((middle, half),) = found([5, 5, 5], [9, 9, 9])
    assert middle - half == pytest.approx((14 * 1 + 14 * 2 + 5 * 10) / 33)
    assert middle + half == pytest.approx((5 * 1 + 5 * 2 + 14 * 10) / 24)


def rhombus(more: float) -> workbench_ties.Ways:
    """A bad vertex 0 and a good one 3 across the edge of 1 (good) and 2 (bad), which stands ``more`` farther out."""
    points = np.array([[0, 0, 0], [1, 0.8, 0], [1, -0.8 - more, 0], [2, 0, 0]])
    return workbench_ties.Ways(points, np.array([[0, 2, 1], [1, 2, 3]]))


def cost(ways: workbench_ties.Ways, over: int) -> float:
    """What the way from 0 to 3 over a vertex costs."""
    p = ways.points
    m = np.mean([np.linalg.norm(p[a] - p[b]) for a, b in ((0, 1), (0, 2), (1, 2), (1, 3), (2, 3))])
    return 2 * np.linalg.norm(p[over]) * (1 + abs(p[over, 1]) / (2 * m))


def test_two_ways_of_one_cost():
    good = np.array([False, True, False, True])

    def seen(more: float) -> tuple[bool, bool]:
        sure, perhaps = rhombus(more).hidden(0, np.array([3]), good, 3.0)
        return bool(sure[0]), bool(perhaps[0])

    slope = (cost(rhombus(1e-3), 2) - cost(rhombus(1e-3), 1)) / 1e-3
    limit = workbench_ties.EQUAL / slope
    # the ways past the good vertex and past the bad one cost the same: hidden or not
    for more in (0, 0.9 * limit, -0.9 * limit):
        assert seen(more) == (False, True)
    # the way past the bad one costs more by just more than that: hidden; less: seen
    assert seen(1.1 * limit) == (False, False)
    assert seen(-1.1 * limit) == (True, True)
    # the answers: between the two good vertices, or the nearest one's value
    ways = rhombus(0)
    x = np.array([[0.0], [5], [0], [9]])
    dilation = workbench_ties.Dilation(ways, x, ~good[:, None], good[:, None], 3.0, "-linear")
    found = sorted(float(c.value[0]) for c in dilation.choices(0, 0, np.zeros(1)))
    near = float(np.linalg.norm(ways.points[1]))
    assert found == pytest.approx([5, 5 + 4 * near / (near + 2)])


def test_vertices_and_values_that_are_no_numbers():
    # (what the specification says of them is what the choices are: exact)
    good = np.array([[False], [True], [False], [True]])

    def answers(x: list[float], method: str = "", points: np.ndarray | None = None, far: float = 3) -> list[float]:  # fmt: skip
        p = rhombus(-0.1).points if points is None else points
        ways = workbench_ties.Ways(p, np.array([[0, 2, 1], [1, 2, 3]]))
        dilation = workbench_ties.Dilation(ways, np.array(x, float)[:, None], ~good, good, far, method)  # fmt: skip
        return [float(c.value[0]) for c in dilation.choices(0, 0, np.zeros(1))]

    inf, nan = np.inf, np.nan
    assert answers([0, 5, 0, inf]) == [inf] and np.isnan(answers([0, inf, 0, -inf])).all()
    # along the slope from the nearer vertex: no number when its own value is infinite, infinite when the other's is
    assert answers([0, 5, 0, -inf], "-linear") == [-inf]
    assert np.isnan(answers([0, inf, 0, 5], "-linear")).all()
    # two infinite values of one sign have no slope: the nearest one's value
    assert answers([0, inf, 0, inf], "-linear") == [inf]
    # the nearest neighbour's edge has no length: its value, or none of a mean
    lost = rhombus(0).points
    lost[1] = nan
    assert answers([0, 5, 0, 9], "-nearest", lost, 0.5) == [5]
    assert answers([0, 5, 0, 9], "", lost, 0.5) == [0]
