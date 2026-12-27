# SPDX-License-Identifier: Apache-2.0
"""The evidence of programs that write surfaces, and the cases of FreeSurfer's records: the distance
between two spheres, what an example stores, its still pictures, the comparisons of a recorded step."""

from __future__ import annotations

import zlib

import numpy as np
import pytest
from larmorx_validation.evidence import core, surface
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.freesurfer import record_cases


def ball(n: int = 12) -> tuple[np.ndarray, np.ndarray]:
    """A sphere of radius 100: a cube's six sides of n x n cells, pushed out to it."""
    index: dict[tuple[int, ...], int] = {}
    pts, faces = [], []

    def at(p: tuple[int, ...]) -> int:
        if p not in index:
            index[p] = len(pts)
            v = np.array(p, dtype=np.float64) - n / 2
            pts.append(100 * v / np.linalg.norm(v))
        return index[p]

    for axis in range(3):
        u, v = (axis + 1) % 3, (axis + 2) % 3
        for side in (0, n):
            for a in range(n):
                for b in range(n):
                    q = []
                    for da, db in ((0, 0), (1, 0), (1, 1), (0, 1)):
                        p = [0, 0, 0]
                        p[axis], p[u], p[v] = side, a + da, b + db
                        q.append(at(tuple(p)))
                    if side == 0:
                        q.reverse()
                    faces += [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]
    return np.array(pts, dtype=np.float32), np.array(faces, dtype=np.int32)


def turned(xyz: np.ndarray, angle: float) -> np.ndarray:
    c, s = np.cos(angle), np.sin(angle)
    return (xyz @ np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]]).T).astype(np.float32)


def test_two_spheres_a_turn_apart_are_the_same():
    xyz, _ = ball()
    assert surface.apart(turned(xyz, 0.3), xyz).max() < 1e-3
    moved = xyz.copy()
    moved[5] = 100 * surface.unit(moved[5:6] + np.array([[0, 0, 3.0]]))[0]
    d = surface.apart(moved, xyz)
    assert int(np.argmax(d)) == 5
    assert 1 < d[5] < 3.1
    assert np.median(d) < 0.01


def test_a_folded_face_is_found_and_areas_compare():
    xyz, faces = ball()
    assert not surface.folded(xyz, faces).any()
    twisted = faces.copy()
    twisted[7] = twisted[7][::-1]
    assert np.flatnonzero(surface.folded(xyz, twisted)).tolist() == [7]
    # the same shape at another size keeps every area
    assert np.abs(surface.area_change(xyz, 0.5 * xyz, faces)).max() < 1e-3


def test_what_an_example_stores_reads_back(tmp_path):
    ctx = core.Context(repo=tmp_path, site=tmp_path, cache=tmp_path)
    xyz, faces = ball()
    s = surface.Surface(ctx, "lh", faces)
    s.shape("own", "Its sphere", None)
    s.shape("inflated", "Inflated", 0.5 * xyz)
    s.paint("folds", "Folds", xyz[:, 0], 50.0, "folds")
    s.add("fs", "original", "FreeSurfer", "", {"position": xyz.reshape(-1)})
    s.add("replica", "replica", "replica", "", {"position": xyz.reshape(-1).copy()})
    d = s.describe()
    assert (d["vertices"], d["faces"]) == (len(xyz), len(faces))
    raw = zlib.decompress((ctx.blobs / d["mesh"]["blob"]).read_bytes())
    planes = np.frombuffer(raw, np.uint8).reshape(4, -1)
    delta = np.frombuffer(planes.T.tobytes(), "<i4")
    assert np.array_equal(np.cumsum(delta).reshape(-1, 3), faces)
    # the replica's coordinates are FreeSurfer's: stored once
    assert s.panels[1]["arrays"]["position"]["same"] == "fs:position"
    assert (ctx.blobs / s.poster("fs", "own", "folds", surface.camera("lh", "lateral"))).is_file()


@pytest.mark.parametrize("hemi", ["lh", "rh"])
def test_a_still_shows_the_outer_side(hemi):
    xyz, faces = ball()
    rot = surface.camera(hemi, "lateral")
    assert np.allclose(rot @ rot.T, np.eye(3))
    assert np.linalg.det(rot) == pytest.approx(1)
    # the side that faces the reader is painted, the other is not
    outer = -1 if hemi == "lh" else 1
    colour = np.where((outer * xyz[:, :1]) > 0, [[1.0, 0.0, 0.0]], [[0.0, 0.0, 1.0]])
    img = surface.picture(xyz.astype(np.float64), faces, colour, rot, size=64, ball=True)
    assert img.shape == (64, 64, 4)
    assert img[0, 0, 3] == 0
    assert img[32, 32, 3] == 255
    assert img[32, 32, 0] > 200
    assert img[32, 32, 2] < 10


def test_the_comparisons_of_a_recorded_step():
    sides = [
        fs.Side("fs", "original", 4),
        fs.Side("fs-1", "original", 1),
        fs.Side("replica-fix", "replica", 4, "fix"),
        fs.Side("replica", "replica", 4),
        fs.Side("clean", "clean-room", 4),
        fs.Side("clean-1", "clean-room", 1),
    ]
    diffs = fs.comparisons("mri_normalize", sides, "fs")
    ids = [d["id"] for d in diffs]
    assert len(ids) == len(set(ids))
    assert ids == ["replica-fix-fs", "replica-fs", "clean-fs", "clean-1-fs", "replica-fix-replica",
                   "clean-1-clean", "fs-1-fs"]  # fmt: skip
    order = fs.order([{"id": s.label} for s in sides], diffs)
    assert sorted(order["diffs"]) == sorted(ids)


def test_the_cases_of_a_record():
    steps = [
        {"run": "a-classic", "step": f"00{n}-mris_sphere", "mode": m, "verdict": v}
        for n, m, v in ((35, "reproduce", "reproduced"), (35, "fix", "reproduced"),
                        (60, "reproduce", "reproduced"), (60, "fix", "differs"))
    ]  # fmt: skip
    a, b = record_cases.recorded(steps, {"1": ("quick", "cmd -q"), "2": ("full", "cmd")})
    assert (a["description"], a["verdict"], a["checks"]) == ("quick", "bit-identical", "2/2")
    assert (b["description"], b["verdict"], b["checks"]) == ("full", "open", "1/2")
    assert record_cases.command("p", ["-i", "/tmp/x/nu.mgz", "3"]) == "p -i nu.mgz 3"
    per = {
        ("a-classic", "0035-mris_sphere", 4): {
            "freesurfer": [3.0, 5.0],
            "port": [1.0],
            "base": [0.5],
        }
    }
    (row,) = record_cases.speed_rows(per, {"1": "the quick call", "2": "the full call"}, steps)
    assert row["label"] == "the quick call, a"
    assert row["threads"]["4"] == {"runs": 1, "official_s": 4.0, "port_s": 1.0, "clean_s": 0.5}
    # a full call timed alone keeps its place in the run
    late = {("a-classic", "0060-mris_sphere", 4): {"freesurfer": [9.0], "port": [2.0]}}
    (row,) = record_cases.speed_rows(late, {"1": "the quick call", "2": "the full call"}, steps)
    assert row["label"] == "the full call, a"
    assert not row["clean_room"]


def sheet(height) -> tuple[np.ndarray, np.ndarray]:
    """A sheet of 41 x 41 vertices, 1 mm apart, at ``height(x)``, its faces upwards."""
    n = 41
    i, j = (a.ravel() for a in np.meshgrid(np.arange(n), np.arange(n), indexing="ij"))
    xyz = np.stack([i, j, height(i.astype(np.float64))], 1).astype(np.float32)
    k = np.arange(n * n).reshape(n, n)
    a, b, c, d = k[:-1, :-1].ravel(), k[1:, :-1].ravel(), k[1:, 1:].ravel(), k[:-1, 1:].ravel()
    return xyz, np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)]).astype(np.int32)


def test_what_lies_in_a_fold():
    flat, faces = sheet(lambda x: 0 * x)
    assert not surface.in_folds(flat, faces).any()
    # a trench 6 mm wide and 12 deep in a plain, a vertex a millimetre along its profile: the walls look at
    # each other, its floor and the plain look up
    left = [(x, 0) for x in range(10)] + [(10, -z) for z in range(12)]
    profile = np.array([*left, *((10 + x, -12) for x in range(7)), *((26 - x, z) for x, z in left[::-1])])  # fmt: skip
    n, m = len(profile), 20
    xyz = np.array([(x, y, z) for x, z in profile for y in range(m)], dtype=np.float32)
    k = np.arange(n * m).reshape(n, m)
    a, b, c, d = k[:-1, :-1].ravel(), k[1:, :-1].ravel(), k[1:, 1:].ravel(), k[:-1, 1:].ravel()
    faces = np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)]).astype(np.int32)
    inside = surface.in_folds(xyz, faces)
    x, z = xyz[:, 0], xyz[:, 2]
    assert inside[np.isin(x, (10, 16)) & (z < -2) & (z > -10)].all()
    assert not inside[z == 0].any()
    assert not inside[(z == -12) & (x > 11) & (x < 15)].any()


def test_angles_and_distances():
    flat, faces = sheet(lambda x: 0 * x)
    assert surface.tilt(flat, faces).max() < 0.05
    roof, _ = sheet(
        lambda x: -np.abs(x - 20)
    )  # two slopes of 45 degrees: a right angle at the ridge
    t = surface.tilt(roof, faces)
    ridge = roof[:, 0] == 20
    assert t[ridge].min() > 20
    assert t[np.abs(roof[:, 0] - 20) > 1].max() < 0.05
    assert surface.stretch(flat, 2 * flat, faces) == pytest.approx(2.0)


def test_a_view_from_near_keeps_its_vertex_and_a_paint_stands_in(tmp_path):
    ctx = core.Context(repo=tmp_path, site=tmp_path, cache=tmp_path)
    xyz, faces = ball()
    rot = surface.camera("lh", "lateral")
    at = int(np.argmin(xyz[:, 0]))
    colour = np.where(np.arange(len(xyz))[:, None] == at, [[1.0, 0, 0]], [[0, 0, 1.0]])
    red = [
        (surface.picture(xyz.astype(np.float64), faces, colour, rot, 64, True, z, at)[..., 0] > 128).sum()
        for z in (1.0, 4.0)
    ]  # fmt: skip
    assert red[1] > 4 * red[0]
    s = surface.Surface(ctx, "lh", faces)
    s.shape("own", "Its own", None, ball=True)
    s.paint("folds", "Folds", xyz[:, 0], 50.0, "folds")
    s.paint("depth", "Depth", None, 5.0, "folds", instead="folds", ends=("shallow", "deep"))
    s.add("in", "input", "the input", "", {"position": xyz})
    s.add("fs", "original", "FreeSurfer", "", {"position": 2 * xyz, "depth": xyz[:, 1]})
    assert s.paints[1]["else"] == "folds"
    # the input has no depth: painted with the folds
    assert s.poster("in", "own", "depth", rot) == s.poster("in", "own", "folds", rot)
    assert s.poster("fs", "own", "depth", rot) != s.poster("fs", "own", "folds", rot)


def test_a_correction_is_not_an_open_difference():
    steps = [
        {"run": "a-classic", "step": s, "mode": m, "verdict": v}
        for s, m, v in (("1-p", "reproduce", "reproduced"), ("1-p", "fix", "differs"),
                        ("2-p", "reproduce", "differs"), ("2-p", "fix", "reproduced"))
    ]  # fmt: skip
    what = {"": ("a call", "p"), "a-classic/2": ("another", "p -x")}
    one, two = record_cases.recorded(steps, what, corrected="FS-1")
    assert (one["verdict"], two["verdict"]) == ("d13", "open")
    assert "FS-1" in one["reason"]
    assert (one["command"], two["command"]) == ("p", "p -x")
    assert record_cases.recorded(steps, what)[0]["verdict"] == "open"


def test_a_probe_s_log_as_cases():
    log = "a: SAME (exit 0, 2 files); notices []\nb: SAME (exit 1, 0 files)\nc: port only, exit 0, 3 files\nd: DIFFERS: lines\nCHECK-PASS\n"
    args = {"a": ["-n", "1"], "b": ["/tmp/x/in"], "c": [], "d": ["y" * 80]}
    got = record_cases.check_log(log, args, "p", "small", "no answer")
    assert [c["verdict"] for c in got] == ["bit-identical", "both-reject", "divergence", "open"]
    assert [c["command"] for c in got] == ["p -n 1", "p in", "p", "p yyyyyyyy…(80 letters)"]
