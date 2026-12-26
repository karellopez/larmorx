# SPDX-License-Identifier: Apache-2.0
"""``lx.workbench``: its GIFTI files, and its commands with a stand-in program written by the test and, where
it is built, with ``larmorx-gpl``'s replica of ``wb_command``."""

from __future__ import annotations

import base64
import json
import os
import shutil
import sys
import zlib
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx
from larmorx import _replica
from larmorx import workbench as wb

STUB = """\
import json, os, shutil, sys
from pathlib import Path

here = Path(__file__).parent
args = sys.argv[1:]
with open(here / "calls.jsonl", "a", encoding="utf-8") as f:
    f.write(json.dumps({"args": args, "defects": os.environ.get("LARMORX_UPSTREAM_DEFECTS"),
                        "threads": os.environ.get("OMP_NUM_THREADS")}) + "\\n")
if args == ["--version"]:
    print("larmorx-gpl 9.9.9")
    sys.exit(0)
assert args[:2] == ["workbench", "wb_command"], args
if (here / "fail.txt").exists():
    sys.stderr.write("\\nWhile running:\\nwb_command -x\\n\\nERROR: something is wrong\\n\\n")
    sys.exit(255)
outs = [a for a in args if a.startswith("out.")]
shutil.copyfile(args[3], outs[0])
sys.stderr.write("\\nWARNING: a message\\n\\n")
sys.stderr.write("larmorx-gpl: upstream defect WB-02 (wb_command) corrected: 1 character "
                 "[LARMORX_UPSTREAM_DEFECTS=reproduce gives wb_command's result]\\n")
"""


@pytest.fixture
def stub(tmp_path, monkeypatch) -> Path:
    """A stand-in for ``larmorx-gpl``."""
    at = tmp_path / "a stub"
    at.mkdir()
    script = at / "stub.py"
    script.write_text(STUB, encoding="utf-8")
    if os.name == "nt":
        program = at / "larmorx-gpl.cmd"
        text = f'@echo off\r\n"{sys.executable}" "{script}" %*\r\nexit /b %ERRORLEVEL%\r\n'
        program.write_bytes(text.encode("utf-8"))
    else:
        program = at / "larmorx-gpl"
        program.write_text(f'#!/bin/sh\nexec "{sys.executable}" "{script}" "$@"\n', "utf-8")
        program.chmod(0o755)
    monkeypatch.setenv("LARMORX_GPL_BIN", str(program))
    return at


def last_call(stub: Path) -> dict:
    lines = (stub / "calls.jsonl").read_text(encoding="utf-8").splitlines()
    return [c for c in map(json.loads, lines) if c["args"][:1] == ["workbench"]][-1]


def octahedron(radius: float = 100.0) -> wb.Surface:
    points = np.array([[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]])
    triangles = [(0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)]  # fmt: skip
    return wb.Surface(points * radius, np.array(triangles), "CortexLeft", {"Name": "octahedron"})


def test_files(tmp_path):
    metric = wb.Metric(np.arange(6.0).reshape(3, 2), ("a", "b & <c>"), "CortexRight", {"x": "é"})
    metric.save(tmp_path / "m.func.gii")
    again = wb.Metric.load(tmp_path / "m.func.gii")
    assert np.array_equal(again.data, metric.data) and again.data.dtype == np.float32
    assert again.names == metric.names and again.structure == "CortexRight"
    assert dict(again.metadata) == {"x": "é", "AnatomicalStructurePrimary": "CortexRight"}
    assert not again.data.flags.writeable
    surface = octahedron()
    surface.save(tmp_path / "s.surf.gii")
    read = wb.Surface.load(tmp_path / "s.surf.gii")
    assert np.array_equal(read.coordinates, surface.coordinates) and read.structure == "CortexLeft"
    assert np.array_equal(read.triangles, surface.triangles) and read.triangles.dtype == np.int32
    assert wb.Metric(np.arange(4)).data.shape == (4, 1) and wb.Metric(np.arange(4)).names == ("#1",)


def test_files_of_other_programs(tmp_path):
    values = np.arange(6, dtype=">f4").reshape(3, 2)
    values.tofile(tmp_path / "raw.bin")
    zipped = base64.b64encode(zlib.compress(values.tobytes(order="F"))).decode()
    forms = {
        "ASCII": ("RowMajorOrder", "0 1 2 3 4 5", ""),
        "Base64Binary": ("RowMajorOrder", base64.b64encode(values.tobytes()).decode(), ""),
        "GZipBase64Binary": ("ColumnMajorOrder", zipped, ""),
        "ExternalFileBinary": ("RowMajorOrder", "", "raw.bin"),
    }
    for encoding, (order, text, external) in forms.items():
        (tmp_path / "t.func.gii").write_text(
            f'<GIFTI Version="1.0" NumberOfDataArrays="1"><DataArray Intent="NIFTI_INTENT_NONE" DataType="NIFTI_TYPE_FLOAT32" ArrayIndexingOrder="{order}" Dimensionality="2" Dim0="3" Dim1="2" '
            f'Encoding="{encoding}" Endian="BigEndian" ExternalFileName="{external}" ExternalFileOffset="0"><MetaData/><Data>{text}</Data></DataArray></GIFTI>'
        )
        read = wb.Metric.load(tmp_path / "t.func.gii")
        assert np.array_equal(read.data, values), encoding
        assert read.names == ("#1", "#2") and read.structure is None


def test_wrong_values(tmp_path):
    with pytest.raises(ValueError, match="3 dimensions"):
        wb.Metric(np.zeros((2, 2, 2)))
    with pytest.raises(ValueError, match="1 names for 2 columns"):
        wb.Metric(np.zeros((2, 2)), ("a",))
    with pytest.raises(ValueError, match="three columns"):
        wb.Surface(np.zeros((4, 2)), np.zeros((1, 3)))
    (tmp_path / "x.gii").write_text("no xml")
    with pytest.raises(ValueError, match="no valid GIFTI file"):
        wb.Metric.load(tmp_path / "x.gii")
    wb.Metric(np.zeros(3)).save(tmp_path / "m.func.gii")
    with pytest.raises(ValueError, match="no surface"):
        wb.Surface.load(tmp_path / "m.func.gii")


def test_metric_mask_call(stub, tmp_path):
    mask = tmp_path / "with space" / "mask.shape.gii"
    mask.parent.mkdir()
    wb.Metric(np.ones(3)).save(mask)
    with pytest.warns(lx.UpstreamDefectWarning, match="WB-02"):
        r = wb.metric_mask(np.arange(3.0), mask, column="a b", out=tmp_path / "kept.func.gii", n_threads=3, provenance=False)  # fmt: skip
    call = last_call(stub)
    assert call["args"][2:] == ["-metric-mask", "in.func.gii", str(mask), "out.func.gii", "-column", "a b", "-disable-provenance"]  # fmt: skip
    assert call["defects"] == "fix" and call["threads"] == "3"
    assert np.array_equal(r.data[:, 0], [0, 1, 2]) and r.log == "\nWARNING: a message\n\n"
    assert r.implementation is not None and (tmp_path / "kept.func.gii").exists()
    with pytest.warns(lx.UpstreamDefectWarning):
        wb.metric_mask(np.arange(3.0), mask, column=2, upstream_defects="reproduce")
    call = last_call(stub)
    assert call["args"][-2:] == ["-column", "2"] and call["defects"] == "reproduce"


def test_surface_calls(stub, tmp_path):
    ball = octahedron()
    for name in ("one.nii", "two.nii", "a.txt"):
        (tmp_path / name).write_text("x")
    one, two = tmp_path / "one.nii", tmp_path / "two.nii"
    with pytest.warns(lx.UpstreamDefectWarning):
        r = wb.surface_apply_affine(ball, np.eye(3, 4), flirt=(one, two))
    assert last_call(stub)["args"][2:] == ["-surface-apply-affine", "in.surf.gii", "affine.txt", "out.surf.gii", "-flirt", str(one), str(two)]  # fmt: skip
    assert np.array_equal(r.coordinates, ball.coordinates)
    with pytest.warns(lx.UpstreamDefectWarning):
        wb.surface_apply_affine(ball, tmp_path / "a.txt")
    assert last_call(stub)["args"][4] == str(tmp_path / "a.txt")
    with pytest.warns(lx.UpstreamDefectWarning):
        wb.surface_sphere_project_unproject(ball, ball, ball, provenance=False)
    assert last_call(stub)["args"][2:] == ["-surface-sphere-project-unproject", "in.surf.gii", "to.surf.gii", "from.surf.gii", "out.surf.gii", "-disable-provenance"]  # fmt: skip
    for bad in (np.eye(3), np.full((3, 4), np.nan)):
        with pytest.raises(ValueError, match="affine"):
            wb.surface_apply_affine(ball, bad)


def test_failures(stub):
    with pytest.raises(FileNotFoundError, match="no such file"):
        wb.metric_mask("nosuch.func.gii", np.ones(3))
    with pytest.raises(ValueError, match="n_threads"):
        wb.metric_mask(np.ones(3), np.ones(3), n_threads=-1)
    with pytest.raises(ValueError, match="upstream_defects"):
        wb.metric_mask(np.ones(3), np.ones(3), upstream_defects="x")  # type: ignore[arg-type]
    (stub / "fail.txt").write_text("")
    with pytest.raises(lx.ReplicaError, match="something is wrong"):
        wb.metric_mask(np.ones(3), np.ones(3))


def test_without_the_program(monkeypatch):
    monkeypatch.delenv("LARMORX_GPL_BIN", raising=False)
    monkeypatch.setenv("PATH", "")
    monkeypatch.setattr(_replica, "search_dirs", list)
    with pytest.raises(lx.ReplicaNotFoundError, match="larmorx-gpl"):
        wb.metric_mask(np.ones(3), np.ones(3), implementation="replica")
    # the clean room, which has every command
    assert wb.metric_mask(np.ones(3), np.ones(3)).implementation == _replica.CLEAN_ROOM
    assert wb.metric_dilate(np.ones(6), octahedron(), 1).implementation == _replica.CLEAN_ROOM


def test_the_clean_room(tmp_path):
    values = np.array([[1, 10], [2, 20], [np.nan, 30], [4, 40]], np.float32)
    metric = wb.Metric(values, ("one", "two"), "CortexLeft")
    roi = np.array([1.0, 0, 1, -1])
    how = {"implementation": "clean-room", "n_threads": 2}
    kept = tmp_path / "kept.func.gii"
    masked = wb.metric_mask(metric, roi, column="two", out=kept, **how)
    assert np.array_equal(masked.data, [[10], [0], [30], [0]]) and masked.names == ("two",)
    assert masked.implementation == _replica.CLEAN_ROOM and masked.log == ""
    assert masked.metadata["Provenance"].startswith("wb_command -metric-mask in.func.gii")
    assert np.array_equal(wb.Metric.load(kept).data, masked.data)
    ball = octahedron()
    moved = wb.surface_apply_affine(ball, np.array([[2, 0, 0, 1], [0, 1, 0, 2], [0, 0, 1, 3.0]]), **how)  # fmt: skip
    assert np.array_equal(moved.coordinates, ball.coordinates * [2, 1, 1] + [1, 2, 3])
    assert np.allclose(wb.surface_affine_regression(ball, moved, **how).matrix, [[2, 0, 0, 1], [0, 1, 0, 2], [0, 0, 1, 3], [0, 0, 0, 1]], atol=1e-6)  # fmt: skip
    assert np.array_equal(wb.surface_modify_sphere(ball, 1, **how).coordinates, ball.coordinates / 100)  # fmt: skip
    turned = wb.Surface(ball.coordinates[:, [1, 2, 0]], ball.triangles, "CortexRight")
    sphere = wb.surface_sphere_project_unproject(octahedron(1), ball, turned, provenance=False, **how)  # fmt: skip
    assert np.array_equal(sphere.coordinates, turned.coordinates)
    assert sphere.structure == "CortexRight" and "Provenance" not in sphere.metadata
    there = wb.metric_resample(np.arange(6.0), ball, ball, "BARYCENTRIC", valid_roi=True, **how)
    assert np.array_equal(there.data.ravel(), np.arange(6))
    assert np.array_equal(wb.surface_resample(moved, ball, ball, **how).coordinates, moved.coordinates)  # fmt: skip
    with pytest.raises(ValueError, match="mask metric must have the same number of vertices"):
        wb.metric_mask(metric, np.ones(3), **how)
    six = np.array([0, 5, 6, 7, 8, 9], np.float32)
    assert np.array_equal(wb.metric_dilate(six, ball, 1, "nearest", **how).data.ravel()[1:], six[1:])  # fmt: skip
    apart = np.array([[1, 1, 0, 0, 0, 0.0]]).T
    assert wb.metric_fill_holes(ball, 1 - apart, **how).data.sum() == 5
    assert wb.metric_remove_islands(ball, apart, **how).data.sum() == 1
    with pytest.warns(lx.UpstreamDefectWarning, match="WB-02"):
        wb.metric_mask(wb.Metric(values, ("\u00e9", "two")), roi, **how)


BUILT = Path(__file__).resolve().parents[2] / "crates-gpl/target/release" / ("larmorx-gpl.exe" if os.name == "nt" else "larmorx-gpl")  # fmt: skip
PROGRAM = os.environ.get("LARMORX_GPL_BIN") or (
    str(BUILT) if BUILT.exists() else shutil.which("larmorx-gpl")
)


@pytest.mark.skipif(not PROGRAM, reason="larmorx-gpl is not built")
def test_the_replica(monkeypatch, tmp_path):
    monkeypatch.setenv("LARMORX_GPL_BIN", str(PROGRAM))
    values = np.array([[1, 10], [2, 20], [np.nan, 30], [4, 40]], np.float32)
    metric = wb.Metric(values, ("one", "two"), "CortexLeft")
    kept = tmp_path / "kept.func.gii"
    masked = wb.metric_mask(metric, [1, 0, 1, -1] @ np.eye(4), column="two", out=kept, n_threads=1)
    assert np.array_equal(masked.data, [[10], [0], [30], [0]]) and masked.names == ("two",)
    assert masked.structure == "CortexLeft"
    assert masked.metadata["Provenance"].startswith("wb_command -metric-mask in.func.gii")
    assert np.array_equal(wb.Metric.load(kept).data, masked.data)
    ball = octahedron()
    moved = wb.surface_apply_affine(ball, np.array([[2, 0, 0, 1], [0, 1, 0, 2], [0, 0, 1, 3.0]]))
    assert np.array_equal(moved.coordinates, ball.coordinates * [2, 1, 1] + [1, 2, 3])
    turned = wb.Surface(ball.coordinates[:, [1, 2, 0]], ball.triangles, "CortexRight")
    sphere = wb.surface_sphere_project_unproject(octahedron(1), ball, turned, provenance=False)
    assert np.array_equal(sphere.coordinates, turned.coordinates)
    assert sphere.structure == "CortexRight" and "Provenance" not in sphere.metadata
    with pytest.raises(lx.ReplicaError, match="same number of vertices"):
        wb.metric_mask(metric, np.ones(3))


@pytest.mark.skipif(not PROGRAM, reason="larmorx-gpl is not built")
def test_signed_distance(monkeypatch, tmp_path):
    monkeypatch.setenv("LARMORX_GPL_BIN", str(PROGRAM))
    ball = octahedron(6)
    affine = np.diag([-2.0, 2, 2, 1])
    affine[:3, 3] = [10, -10, -10]
    grid = lx.Image(np.zeros((11, 11, 11, 2), np.float32), affine)
    kept = tmp_path / "kept.nii.gz"
    d = wb.create_signed_distance_volume(ball, grid, exact_limit=3, approx_limit=4, fill_value=-50, roi=True, out=kept)  # fmt: skip
    assert d.distance.shape == (11, 11, 11) and np.array_equal(d.distance.affine, affine)
    x, y, z = np.abs(np.indices((11, 11, 11)) - 5.0) * 2
    # outside, over a face, the distance to its plane; inside, less it
    plane = ((x + y + z) - 6) / np.sqrt(3)
    over = (np.minimum(np.minimum(x, y), z) - plane / np.sqrt(3) >= 0) & (np.abs(plane) <= 3)
    assert over.sum() > 20 and np.allclose(d.distance.data[over], plane[over], atol=1e-5)
    assert d.roi is not None and set(np.unique(d.roi.data)) == {0, 1}
    assert np.array_equal(d.distance.data == -50, d.roi.data == 0) and (d.roi.data == 0).any()
    assert np.array_equal(lx.io.load(kept).data, d.distance.data) and d.implementation is not None
    turned = wb.Surface(ball.coordinates, ball.triangles[:, ::-1])
    inside_out = wb.create_signed_distance_volume(turned, kept, winding="NORMALS", exact_limit=3, approx_limit=0)  # fmt: skip
    assert inside_out.roi is None
    assert np.allclose(inside_out.distance.data[over], -plane[over], atol=1e-5)


@pytest.mark.skipif(not PROGRAM, reason="larmorx-gpl is not built")
def test_surfaces_on_one_mesh(monkeypatch, tmp_path):
    monkeypatch.setenv("LARMORX_GPL_BIN", str(PROGRAM))
    ball = octahedron(10)
    matrix = np.array([[2, 0.5, 0, 1], [0, 1, 0, 2], [0, 0, 1, 3.0], [0, 0, 0, 1]])
    moved = wb.surface_apply_affine(ball, matrix)
    found = wb.surface_affine_regression(ball, moved, out=tmp_path / "a.txt")
    assert np.allclose(found.matrix, matrix, atol=1e-6) and found.implementation is not None
    assert np.array_equal(np.loadtxt(tmp_path / "a.txt"), found.matrix)
    again = wb.surface_apply_affine(ball, found)
    assert np.allclose(again.coordinates, moved.coordinates, atol=1e-5)
    sphere = wb.surface_modify_sphere(ball, 2.5)
    assert np.array_equal(sphere.coordinates, octahedron(2.5).coordinates)
    off = wb.Surface(ball.coordinates + np.arange(1, 4), ball.triangles, "CortexLeft")
    centred = wb.surface_modify_sphere(off, 2.5, recenter=True, provenance=False)
    assert np.allclose(centred.coordinates, sphere.coordinates, atol=1e-6)
    flat = wb.Surface(ball.coordinates * [1, 1, 0], ball.triangles)
    with pytest.raises(lx.ReplicaError, match="lies in a plane"):
        wb.surface_affine_regression(flat, ball)
    with pytest.raises(ValueError, match="4 x 4"):
        wb.Affine(np.eye(3))


@pytest.mark.skipif(not PROGRAM, reason="larmorx-gpl is not built")
def test_other_meshes_and_regions(monkeypatch, tmp_path):
    monkeypatch.setenv("LARMORX_GPL_BIN", str(PROGRAM))
    ball = octahedron()
    # the same sphere with a vertex more, in the middle of its first face
    middle = ball.coordinates[[0, 2, 4]].mean(0)
    points = np.vstack([ball.coordinates, middle / np.linalg.norm(middle) * 100])
    finer = wb.Surface(points, np.vstack([ball.triangles[1:], [[0, 2, 6], [2, 4, 6], [4, 0, 6]]]))
    values = wb.Metric(np.array([[1.0, 2, 4, 8, 16, 32]]).T, ("v",), "CortexLeft")
    up = wb.metric_resample(values, ball, finer, "BARYCENTRIC", valid_roi=True)
    assert np.allclose(up.data[:, 0], [1, 2, 4, 8, 16, 32, 7]) and up.names == ("v",)
    assert up.valid is not None and (up.valid.data == 1).all() and up.structure == "CortexLeft"
    region = np.array([1, 0, 0, 0, 0, 1.0])
    some = wb.metric_resample(values, ball, finer, "BARYCENTRIC", current_roi=region, valid_roi_out=tmp_path / "v.func.gii")  # fmt: skip
    assert np.array_equal(some.data[:, 0], [1, 0, 0, 0, 0, 32, 1])
    assert np.array_equal(wb.Metric.load(tmp_path / "v.func.gii").data[:, 0], [1, 0, 0, 0, 0, 1, 1])
    down = wb.metric_resample(up, finer, ball, "ADAP_BARY_AREA", area_surfs=(finer, ball))
    assert down.valid is None and 1 < down.data[0, 0] < 7
    same = wb.metric_resample(up, finer, ball, "ADAP_BARY_AREA", area_metrics=(np.ones(7), np.ones(6)), largest=True)  # fmt: skip
    assert np.array_equal(same.data[:, 0], values.data[:, 0])
    with pytest.raises(lx.ReplicaError, match="no vertex area data"):
        wb.metric_resample(values, ball, finer, "ADAP_BARY_AREA")
    shape = wb.Surface(ball.coordinates * [1, 2, 3], ball.triangles, "CortexRight")
    out = wb.surface_resample(shape, ball, finer)
    assert np.allclose(out.coordinates[6], np.array([100, 200, 300]) / 3, atol=1e-4)
    assert np.array_equal(out.triangles, finer.triangles) and out.structure == "CortexRight"
    # one vertex of the six left out, and the opposite ones
    roi = np.array([1, 1, 1, 1, 1, 0.0])
    assert np.array_equal(wb.metric_fill_holes(ball, roi).data[:, 0], roi)
    two = np.array([0, 0, 1, 1, 1, 1.0])
    areas = np.array([1, 5, 1, 1, 1, 1.0])
    filled = wb.metric_fill_holes(ball, two, corrected_areas=areas)
    assert np.array_equal(filled.data[:, 0], [1, 0, 1, 1, 1, 1])
    left = wb.metric_remove_islands(ball, 1 - two, corrected_areas=areas)
    assert np.array_equal(left.data[:, 0], [0, 1, 0, 0, 0, 0])


@pytest.fixture(params=["replica", "clean-room"])
def either(request, monkeypatch):
    """``auto`` finds the replica, or only the clean room."""
    if request.param == "clean-room":
        monkeypatch.delenv("LARMORX_GPL_BIN", raising=False)
        monkeypatch.setenv("PATH", "")
        monkeypatch.setattr(_replica, "search_dirs", list)
    elif PROGRAM:
        monkeypatch.setenv("LARMORX_GPL_BIN", str(PROGRAM))
    else:
        pytest.skip("larmorx-gpl is not built")
    return request.param


def test_volumes_on_surfaces(either, tmp_path):
    affine = np.diag([2.0, 2, 2, 1])
    affine[:3, 3] = -20
    i, j, k = np.indices((21, 21, 21)) * 2.0 - 20
    ramp = np.stack([i + 2 * j - k, i * 0 + 7], -1).astype(np.float32)
    volume = lx.Image(ramp, affine)
    ball = octahedron(10)
    x, y, z = ball.coordinates.T
    line = wb.volume_to_surface_mapping(volume, ball, "trilinear")
    assert np.allclose(line.data, np.column_stack([x + 2 * y - z, x * 0 + 7]), atol=1e-4)
    assert line.names == (" trilinear", " trilinear") and line.bad_vertices is None
    one = wb.volume_to_surface_mapping(volume, ball, "enclosing", subvolume=1, provenance=False)
    assert np.array_equal(one.data[:, 0], x + 2 * y - z)
    smooth = wb.volume_to_surface_mapping(volume, ball, "cubic", subvolume=1)
    assert np.allclose(smooth.data[:, 0], x + 2 * y - z, atol=1e-2)
    # between two octahedra: flat values stay, and the weights are the voxels' parts
    inner, outer = octahedron(7), octahedron(13)
    roi = lx.Image((i > -9).astype(np.float32), affine)
    ribbon = wb.RibbonConstrained(inner, outer, volume_roi=roi, voxel_subdiv=2)
    kept = tmp_path / "bad.shape.gii"
    column = wb.volume_to_surface_mapping(volume, ball, ribbon, weights_of=0, voxel_weights=True, bad_vertices_out=kept)  # fmt: skip
    assert column.bad_vertices is not None and np.allclose(column.data[:, 1], 7)
    assert np.array_equal(wb.Metric.load(kept).data, column.bad_vertices.data)
    assert column.voxel_weights is not None and len(column.voxel_weights) == 6
    first = column.voxel_weights[0]
    assert column.weights_volume is not None
    shown = column.weights_volume.data[tuple(first.indices.T)]
    assert len(first.weights) > 5 and np.allclose(shown, first.weights, rtol=1e-5)
    assert np.isclose(column.weights_volume.data.sum(), shown.sum())
    mean = (volume.data[..., 0][tuple(first.indices.T)] * shown).sum() / shown.sum()
    assert np.isclose(column.data[0, 0], mean, rtol=1e-5)
    # nothing within the region for the vertex at -10 mm: from the others, or 0
    far = lx.Image((i > 0).astype(np.float32), affine)
    missing = wb.RibbonConstrained(inner, outer, volume_roi=far, thin_columns=True)
    left = wb.volume_to_surface_mapping(volume, ball, missing, bad_vertices=True, subvolume=2)
    assert left.bad_vertices is not None and left.bad_vertices.data[1, 0] == 1
    assert left.data[1, 0] == 0 and np.isclose(left.data[0, 0], 7)
    filled = wb.RibbonConstrained(inner, outer, volume_roi=far, thin_columns=True, dilate_missing=30, dilate_nearest=True)  # fmt: skip
    assert np.allclose(wb.volume_to_surface_mapping(volume, ball, filled, subvolume=2).data, 7)
    inside = wb.RibbonConstrained(inner, outer, gaussian=0.5, interpolate="trilinear", volume_roi=roi, weighted=True)  # fmt: skip
    assert np.allclose(wb.volume_to_surface_mapping(volume, ball, inside).data[:, 1], 7)
    style = wb.MyelinStyle(roi, np.full(6, 5.0), 2.0)
    assert np.allclose(wb.volume_to_surface_mapping(volume, ball, style).data[[0, 2], 1], 7)
    for wrong in ("nearest", 3):
        with pytest.raises(ValueError, match="method must be"):
            wb.volume_to_surface_mapping(volume, ball, wrong)  # type: ignore[arg-type]
    with pytest.raises(ValueError, match="belong to RibbonConstrained"):
        wb.volume_to_surface_mapping(volume, ball, "cubic", bad_vertices=True)
    for options, text in (({"weighted": True}, "needs volume_roi"), ({"dilate_nearest": True}, "needs dilate"), ({"interpolate": "x"}, "must be one of")):  # fmt: skip
        with pytest.raises(ValueError, match=text):
            wb.volume_to_surface_mapping(volume, ball, wb.RibbonConstrained(inner, outer, **options))  # type: ignore[arg-type]  # fmt: skip
    with pytest.raises((lx.ReplicaError, ValueError), match="invalid column"):
        wb.volume_to_surface_mapping(volume, ball, "cubic", subvolume="third")


def test_dilation_and_displacements(either, tmp_path):
    ball = octahedron(10)
    values = wb.Metric(np.array([[0, 2, 4, 6, 8, 10.0]] * 2).T, ("a", "b"), "CortexLeft")
    # (the vertex opposite, with 2, is twice as far and counts a 64th of the others or less)
    mean = wb.metric_dilate(values, ball, 20, column="b")
    assert mean.names == ("b",) and 6.9 < mean.data[0, 0] < (4 + 6 + 8 + 10) / 4
    assert np.array_equal(mean.data[1:, 0], values.data[1:, 0])
    near = wb.metric_dilate(values, ball, 1, "nearest", data_roi=[0, 1, 0, 1, 0, 0] @ np.eye(6))
    assert np.array_equal(near.data[0], [6, 6])
    steep = wb.metric_dilate(values, ball, 20, "linear")
    assert np.allclose(steep.data[0], (4 + 10) / 2)
    bad = np.array([[0, 0, 0, 0, 0, 1.0], [0, 1, 0, 0, 0, 0]]).T
    with pytest.warns(lx.UpstreamDefectWarning, match="WB-21"):
        each = wb.metric_dilate(values, ball, 20, bad_vertices=bad, match_maps=True, exponent=2, corrected_areas=np.ones(6), legacy_cutoff=True)  # fmt: skip
    assert each.data[0, 0] == 0 and each.data[5, 0] == (0 + 2 + 4 + 6) / 4
    assert each.data[5, 1] == 10 and each.data[1, 1] == (4 + 6 + 8 + 10) / 4
    with pytest.raises(ValueError, match="'nearest'"):
        wb.metric_dilate(values, ball, 1, "closest")  # type: ignore[arg-type]
    with pytest.raises(ValueError, match="needs bad_vertices"):
        wb.metric_dilate(values, ball, 1, match_maps=True)
    affine = np.diag([-4.0, 4, 4, 1])
    affine[:3, 3] = [24, -24, -24]
    field = np.zeros((13, 13, 13, 3), np.float32) + np.array([1, -2, 0.5], np.float32)
    moved = wb.surface_apply_warpfield(ball, lx.Image(field, affine), out=tmp_path / "m.surf.gii")
    assert np.allclose(moved.coordinates - ball.coordinates, [[1, -2, 0.5]], atol=1e-5)
    lx.Image(field, affine).save(tmp_path / "field.nii.gz")
    lx.Image(field[..., 0], np.diag([4.0, 4, 4, 1])).save(tmp_path / "forward.nii")
    fsl = wb.surface_apply_warpfield(ball, tmp_path / "field.nii.gz", fnirt_forward=tmp_path / "forward.nii")  # fmt: skip
    # FSL counts x from the other end of a volume that is not mirrored: here 0 is its 48
    x = 48 - ((24 - ball.coordinates[:, 0]) + 1)
    assert np.allclose(fsl.coordinates[:, 0], x, atol=1e-4)
    away = fsl.coordinates[:, 1:] - ball.coordinates[:, 1:]
    assert np.allclose(away, [[22, 24.5]], atol=1e-4)
    with pytest.raises((lx.ReplicaError, ValueError), match="exceeds the bounding box"):
        wb.surface_apply_warpfield(octahedron(40), lx.Image(field, affine))
