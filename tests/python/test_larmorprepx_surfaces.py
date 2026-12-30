# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's surface part on spheres (no data, no network): the files it writes, the refined mask, the ribbon, fsLR and
CIFTI, FreeSurfer's folder, and the way to the T1w on the cortex' boundary."""

from __future__ import annotations

import dataclasses
import json
import warnings
from pathlib import Path
from typing import Any

import numpy as np
import pytest

import larmorx as lx
from larmorx import _replica
from larmorx.freesurfer import formats
from larmorx.image import Image
from larmorx.pipelines.larmorprepx import (
    _cifti,
    _gifti,
    _lta,
    bold,
    grayordinates,
    onsurface,
    surfaces,
)
from larmorx.pipelines.larmorprepx._images import read
from larmorx.pipelines.larmorprepx.derivatives import Derivatives
from larmorx.pipelines.larmorprepx.functional import Options
from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings
from larmorx.pipelines.larmorprepx.templates import (
    FINE,
    FsLR,
    SurfaceSpace,
    TemplateError,
    parse_surfaces,
    templates_of,
)

FIX = Settings(n_threads=2)
REPRODUCE = dataclasses.replace(FIX, upstream_defects="reproduce", versions=FMRIPREP_25_2_6)


@pytest.fixture(autouse=True)
def quiet():
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", lx.UpstreamDefectWarning)
        yield


# -- spheres ----------------------------------------------------------------------------------------


def _finer(points: np.ndarray, faces: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Each triangle split into four, the new points on the sphere."""
    edges = np.sort(faces[:, [[0, 1], [1, 2], [2, 0]]], axis=2)
    pairs, where = np.unique(edges.reshape(-1, 2), axis=0, return_inverse=True)
    x, y, z = (where.reshape(-1, 3) + len(points)).T
    a, b, c = faces.T
    split = np.concatenate([np.stack(t, 1) for t in ((a, x, z), (b, y, x), (c, z, y), (x, y, z))])
    points = np.concatenate([points, points[pairs].sum(axis=1)])
    return points / np.linalg.norm(points, axis=1, keepdims=True), split


def _icosphere(times: int) -> tuple[np.ndarray, np.ndarray]:
    """Points on the unit sphere and their triangles, seen from outside counterclockwise."""
    g = (1 + 5**0.5) / 2
    corners = [(-1, g, 0), (1, g, 0), (-1, -g, 0), (1, -g, 0), (0, -1, g), (0, 1, g)]
    corners += [(0, -1, -g), (0, 1, -g), (g, 0, -1), (g, 0, 1), (-g, 0, -1), (-g, 0, 1)]
    sides = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4)]
    sides += [(11, 10, 2), (10, 7, 6), (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8)]
    sides += [(3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]
    points = np.array(corners) / np.linalg.norm(corners, axis=1, keepdims=True)
    faces = np.array(sides)
    for _ in range(times):
        points, faces = _finer(points, faces)
    return points, faces


CENTRES = (np.array([-16.0, 3.0, 1.0]), np.array([16.0, 3.0, 1.0]))
SIDES = ("CortexLeft", "CortexRight")


def _surface(path: Path, points: np.ndarray, faces: np.ndarray, side: str) -> Path:
    points_array = _gifti.Array("NIFTI_INTENT_POINTSET", points, {"AnatomicalStructurePrimary": side})  # fmt: skip
    faces_array = _gifti.Array("NIFTI_INTENT_TRIANGLE", faces, {}, type="NIFTI_TYPE_INT32")
    return _gifti.write(_gifti.Gifti([points_array, faces_array]), path)


def _values(path: Path, values: np.ndarray, side: str) -> Path:
    array = _gifti.Array("NIFTI_INTENT_SHAPE", np.asarray(values, dtype=np.float32))
    return _gifti.write(_gifti.Gifti([array], {"AnatomicalStructurePrimary": side}), path)


def _pair(folder: Path, name: str, make) -> surfaces.Pair:
    folder.mkdir(parents=True, exist_ok=True)
    left, right = (make(folder / f"{h}.{name}", i) for i, h in enumerate(("lh", "rh")))
    return left, right


@pytest.fixture(scope="module")
def cortex(tmp_path_factory) -> surfaces.Surfaces:
    """Two balls of white matter of 10 mm in a cortex 4 mm thick; no thickness at the pole that looks at the other."""
    folder = tmp_path_factory.mktemp("cortex")
    points, faces = _icosphere(3)
    wall = [points[:, 0] * s > 0.9 for s in (1, -1)]  # the middle wall

    def ball(radius: float, centred: bool = True):
        return lambda path, i: _surface(path, points * radius + (CENTRES[i] if centred else 0), faces, SIDES[i])  # fmt: skip

    def map_of(make):
        return lambda path, i: _values(path, make(i), SIDES[i])

    return surfaces.Surfaces(
        white=_pair(folder, "white.surf.gii", ball(10)),
        pial=_pair(folder, "pial.surf.gii", ball(14)),
        midthickness=_pair(folder, "midthickness.surf.gii", ball(12)),
        inflated=_pair(folder, "inflated.surf.gii", ball(12)),
        sphere=_pair(folder, "sphere.surf.gii", ball(100, False)),
        registration=_pair(folder, "reg.surf.gii", ball(100, False)),
        thickness=_pair(folder, "thickness.shape.gii", map_of(lambda i: np.where(wall[i], 0, 4))),
        sulc=_pair(folder, "sulc.shape.gii", map_of(lambda i: points[:, 2])),
        curvature=_pair(folder, "curv.shape.gii", map_of(lambda i: points[:, 1] / 10)),
    )


@pytest.fixture(scope="module")
def template(tmp_path_factory) -> FsLR:
    """A small fsLR: a coarser sphere, its middle wall, an atlas that turns nothing, and three voxels below the cortex."""
    folder = tmp_path_factory.mktemp("template")
    coarse, faces = _icosphere(2)
    fine, more = _icosphere(3)
    labels = np.zeros((20, 20, 20), np.int16)
    labels[4, 5, 6], labels[4, 5, 7], labels[9, 9, 9] = 26, 26, 16
    affine = np.diag([-4.0, 4, 4, 1])
    affine[:3, 3] = (38, -38, -38)
    below = folder / "tpl-MNI152NLin6Asym_res-02_atlas-HCP_dseg.nii.gz"
    lx.save(Image(np.asfortranarray(labels), affine), below)

    def sphere(points, triangles):
        return lambda path, i: _surface(path, points * 100, triangles, SIDES[i])

    wall = [coarse[:, 0] * s < 0.8 for s in (1, -1)]
    return FsLR(
        "32k", "91k", "91,282", "2mm",
        sphere=_pair(folder, "sphere.surf.gii", sphere(coarse, faces)),
        cortex=_pair(folder, "cortex.label.gii", lambda path, i: _values(path, wall[i], SIDES[i])),
        fsaverage=_pair(folder, "fsaverage.surf.gii", sphere(fine, more)),
        fsaverage_on_fslr=_pair(folder, "there.surf.gii", sphere(fine, more)),
        subcortex=below,
    )  # fmt: skip


SIZE, ZOOM = 40, 2.0
AFFINE = np.diag([ZOOM, ZOOM, ZOOM, 1.0])
AFFINE[:3, 3] = -(SIZE - 1) / 2 * ZOOM


def _grid() -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    axis = (np.arange(SIZE) - (SIZE - 1) / 2) * ZOOM
    x, y, z = np.meshgrid(axis, axis, axis, indexing="ij")
    return x, y, z


def _radius(i: int) -> np.ndarray:
    """Each voxel's distance to a hemisphere's middle (mm)."""
    return np.sqrt(sum((a - c) ** 2 for a, c in zip(_grid(), CENTRES[i], strict=True)))


def _head() -> np.ndarray:
    """The T1w of the two balls."""
    r = np.minimum(_radius(0), _radius(1))
    return np.select([r < 10, r < 14, r < 18], [200, 100, 30], 5).astype(np.float32)


def _volume(path: Path, data: np.ndarray, affine: np.ndarray = AFFINE) -> Path:
    lx.save(Image(np.asfortranarray(data), affine), path)
    return path


# -- the files --------------------------------------------------------------------------------------


def test_gifti_files_are_nibabels(tmp_path):
    """The same bytes, for every kind of array; what is read is what was written."""
    nb = pytest.importorskip("nibabel")
    rng = np.random.default_rng(1)
    system = _gifti.CoordinateSystem("NIFTI_XFORM_SCANNER_ANAT", "NIFTI_XFORM_TALAIRACH", rng.random((4, 4)))  # fmt: skip
    made = _gifti.Gifti(
        [
            _gifti.Array("NIFTI_INTENT_POINTSET", rng.random((7, 3)), {"Name": "a < b & c", "Empty": ""}, system),
            _gifti.Array("NIFTI_INTENT_TRIANGLE", np.arange(12).reshape(4, 3), type="NIFTI_TYPE_INT32", order="ColumnMajorOrder"),
            _gifti.Array("NIFTI_INTENT_LABEL", np.arange(7) > 3, type="NIFTI_TYPE_UINT8", encoding="Base64Binary"),
        ],
        {"Date": "today"},
        [_gifti.Label(0, "???", {"Red": 0.5, "Green": 1.0, "Blue": 0.0, "Alpha": 1.0})],
    )  # fmt: skip
    ours = _gifti.write(made, tmp_path / "ours.gii")
    nb.save(nb.load(ours), tmp_path / "theirs.gii")
    assert ours.read_bytes() == (tmp_path / "theirs.gii").read_bytes()
    back = _gifti.read(ours)
    assert back.arrays[0].metadata == {"Name": "a < b & c", "Empty": ""} and back.labels == made.labels  # fmt: skip
    for a, b in zip(made.arrays, back.arrays, strict=True):
        np.testing.assert_array_equal(np.asarray(a.data, dtype=b.data.dtype), b.data)
    (tmp_path / "no.gii").write_text("no", "utf-8")
    with pytest.raises(ValueError, match="not a GIFTI file"):
        _gifti.read(tmp_path / "no.gii")
    with pytest.raises(ValueError, match="no array of the intent POINTSET"):
        _gifti.Gifti([]).of("POINTSET")


def test_cifti_files_are_nibabels(tmp_path):
    nb = pytest.importorskip("nibabel")
    rng = np.random.default_rng(2)
    parts = [
        _cifti.Cortex("CIFTI_STRUCTURE_CORTEX_LEFT", np.array([0, 2, 5]), 9),
        _cifti.Cortex("CIFTI_STRUCTURE_CORTEX_RIGHT", np.array([1]), 9),
        _cifti.Voxels("CIFTI_STRUCTURE_BRAIN_STEM", np.array([[1, 2, 3], [4, 5, 6]])),
    ]
    table, grid = rng.random((4, 6)).astype(np.float32), ((9, 9, 9), np.diag([-2.0, 2, 2, 1]))
    series = _cifti.write_series(tmp_path / "a.dtseries.nii", table, parts, grid, 0.72, {"a": 1})
    maps = _cifti.write_maps(tmp_path / "a.dscalar.nii", table[:1, :4], parts[:2], ["x & y"], {})
    for path, values in ((series, table), (maps, table[:1, :4])):
        image = nb.load(path)
        np.testing.assert_array_equal(np.asarray(image.dataobj), values)
        nb.save(nb.Cifti2Image(values, image.header, image.nifti_header), tmp_path / "theirs.nii")
        assert path.read_bytes() == (tmp_path / "theirs.nii").read_bytes()
        np.testing.assert_array_equal(_cifti.read_matrix(path)[0], values)
    axis = nb.load(series).header.get_axis(0)
    assert (axis.step, axis.unit, axis.size) == (0.72, "SECOND", 4)
    with pytest.raises(ValueError, match="not a CIFTI-2 file"):
        _cifti.read_matrix(_volume(tmp_path / "v.nii", np.zeros((9, 9, 9), np.float32)))


def test_lta_files(tmp_path):
    """A way written and read again; and one from voxel to voxel, as FreeSurfer's older programs write it."""
    nb = pytest.importorskip("nibabel")
    turn = np.array([[0.0, 1, 0, 5], [-1, 0, 0, -3], [0, 0, 1, 2], [0, 0, 0, 1]])
    oblique = AFFINE @ np.array([[0.8, 0.6, 0, 1], [-0.6, 0.8, 0, 2], [0, 0, 1.5, 3], [0, 0, 0, 1]])
    data = np.zeros((5, 6, 7), np.float32)
    nifti = _volume(tmp_path / "a.nii", data, oblique)
    nb.save(nb.MGHImage(data, oblique), tmp_path / "b.mgz")
    shape, affine = _lta._grid(tmp_path / "b.mgz")
    assert shape == (5, 6, 7)
    np.testing.assert_array_equal(affine, nb.load(tmp_path / "b.mgz").affine)
    path = _lta.write_way(turn, tmp_path / "w.lta", moving=tmp_path / "b.mgz", target=nifti)
    np.testing.assert_allclose(_lta.read_way(path), turn, atol=1e-6)
    text = path.read_text("utf-8")
    lines = text.splitlines()
    voxels = np.linalg.inv(affine) @ np.linalg.inv(turn) @ np.asarray(read(nifti).affine)
    lines[1] = "type      = 0 # LINEAR_VOX_TO_VOX"
    lines[6:10] = [" ".join(f"{v:.15e}" for v in row) for row in voxels]
    path.write_text("\n".join(lines) + "\n", "utf-8")
    # (its source is the target, as nitransforms writes it)
    np.testing.assert_allclose(_lta.read_way(path), turn, atol=1e-4)
    path.write_text("no", "utf-8")
    with pytest.raises(ValueError, match="not an LTA file"):
        _lta.read_way(path)


# -- the mask ---------------------------------------------------------------------------------------


def _ball(radius: int) -> np.ndarray:
    axis = np.arange(-radius, radius + 1)
    x, y, z = np.meshgrid(axis, axis, axis, indexing="ij")
    return np.argwhere(x**2 + y**2 + z**2 <= radius**2) - radius


def _dilated(mask: np.ndarray, outside: bool = False) -> np.ndarray:
    """Every voxel within 4 of one of ``mask`` (``outside``: what lies outside the image counts as one)."""
    n = 4
    wide = np.pad(mask, 2 * n, constant_values=outside)
    out = np.zeros_like(wide)
    for shift in _ball(n):
        out |= np.roll(wide, tuple(shift), (0, 1, 2))
    return out[(slice(2 * n, -2 * n),) * 3]


@pytest.mark.parametrize("settings", [FIX, REPRODUCE], ids=["fix", "reproduce"])
def test_the_mask_grows_by_what_looks_like_grey_matter(settings):
    """Against the definition written out: a slab of brain that touches the image's first plane, a rim half as bright as
    the grey matter and half dark."""
    rng = np.random.default_rng(3)
    shape = (26, 26, 26)
    aseg = np.zeros(shape, np.int16)
    aseg[3:16, 8:18, 8:18] = 3
    aseg[6:12, 11:15, 11:15] = 41
    aseg[14:16, 8:18, 8:18] = 42
    head = np.where((np.arange(26) > 12)[None, :, None], 100, 20) + rng.random(shape) * 10
    head = head.astype(np.float32)
    head[aseg > 0] = 100 + 10 * rng.random(int((aseg > 0).sum()))
    labels = (rng.random(shape) > 0.9).astype(np.int16) * 2
    made = surfaces._grown(head, aseg, labels, settings, "head")

    brain = ~_dilated(~_dilated(aseg > 0))
    grown = brain.copy()
    grey = np.where((aseg == 3) | (aseg == 42), head, 0)
    for v in np.argwhere(_dilated(brain) & ~brain):
        at = tuple(v)
        if labels[at] == 2:
            grown[at] = True
            continue
        low = v - 7
        if (low < 0).any() and settings.reproduce:
            continue
        box = grey[tuple(slice(max(a, 0), a + 14) for a in low)]
        box = box[box > 0]
        grown[at] = box.size > 0 and abs(head[at] - box.mean()) / max(box.std(), 1e-5) < 2
    grown = _dilated(~_dilated(~grown))
    np.testing.assert_array_equal(made > 0, grown)
    other = surfaces._grown(head, aseg, labels, REPRODUCE if settings == FIX else FIX, "head")
    assert (made[:4] != other[:4]).any()  # beside the first plane, where fMRIPrep takes nothing in


# -- the ribbon, fsLR, CIFTI --------------------------------------------------------------------------


def test_ribbon_and_cortex(tmp_path, cortex):
    t1w = _volume(tmp_path / "t1w.nii.gz", _head())
    ribbon = surfaces.cortical_ribbon(
        t1w, cortex.white, cortex.pial, out_dir=tmp_path, settings=FIX
    )
    found = np.asarray(read(ribbon).data) > 0
    r = np.minimum(_radius(0), _radius(1))
    assert found[(r > 10.3) & (r < 13.7)].all() and not found[(r < 9.7) | (r > 14.1)].any()

    thickness = [_gifti.read(p).arrays[0].data for p in cortex.thickness]
    left = thickness[0].copy()
    hole = int(np.argmin(_gifti.read(cortex.sphere[0]).of("POINTSET").data[:, 0]))
    left[hole] = 0
    holed = (_values(tmp_path / "t.shape.gii", left, SIDES[0]), cortex.thickness[1])
    made = surfaces.cortex_masks(cortex.midthickness, holed, out_dir=tmp_path, settings=FIX)
    for path, values in zip(made, thickness, strict=True):
        np.testing.assert_array_equal(_gifti.read(path).arrays[0].data, values > 0)
        assert "UserName" not in _gifti.read(path).metadata


def _on_template(cortex, template, folder: Path) -> tuple:
    way = surfaces.register_to_fslr(cortex.registration, template, out_dir=folder, settings=FIX)
    there = surfaces.surfaces_on_fslr(
        cortex.white, cortex.pial, cortex.midthickness, way, template, out_dir=folder, settings=FIX
    )
    vertices = surfaces.cortex_masks(cortex.midthickness, cortex.thickness, out_dir=folder, settings=FIX)  # fmt: skip
    return way, there, vertices


def test_surfaces_and_maps_on_fslr(tmp_path, cortex, template):
    way, there, vertices = _on_template(cortex, template, tmp_path)
    for made, before in zip(way, cortex.registration, strict=True):
        a, b = (_gifti.read(p).of("POINTSET").data for p in (made, before))
        np.testing.assert_allclose(a, b, atol=1e-3)
    points = _gifti.read(there.white[1]).of("POINTSET").data
    assert len(points) == 162
    np.testing.assert_allclose(np.linalg.norm(points - CENTRES[1], axis=1), 10, atol=0.3)
    maps = surfaces.maps_on_fslr(
        cortex, vertices, way, there.midthickness, template, subject="sub-1", out_dir=tmp_path, settings=FIX,
    )  # fmt: skip
    parts = surfaces.cortex_rows(template)
    table, text = _cifti.read_matrix(maps.thickness)
    assert table.shape == (1, sum(map(len, parts)))
    np.testing.assert_allclose(table, 4, atol=1e-4)
    assert "<MapName>thickness</MapName>" in text and "/home" not in text
    height = np.concatenate([_gifti.read(p).of("POINTSET").data[r.vertices, 2] / 100 for p, r in zip(template.sphere, parts, strict=True)])  # fmt: skip
    np.testing.assert_allclose(_cifti.read_matrix(maps.sulc)[0][0], -height, atol=0.05)


# -- the way refined by the folds -----------------------------------------------------------------------


def _folds(points: np.ndarray) -> np.ndarray:
    """A pattern of folds that looks like itself in one position only."""
    rng = np.random.default_rng(7)
    out = np.zeros(len(points))
    for _ in range(40):
        way, size = rng.normal(size=3), rng.normal()
        out += size * np.exp(6 * (points @ (way / np.linalg.norm(way)) - 1))
    return out - out.mean()


def _turned(points: np.ndarray, degrees: float) -> np.ndarray:
    a = np.deg2rad(degrees)
    turn = np.array([[np.cos(a), -np.sin(a), 0], [np.sin(a), np.cos(a), 0], [0, 0, 1]])
    return points @ turn.T


@pytest.fixture(scope="module")
def folded(tmp_path_factory, template):
    """A person's spheres and folds, and the standard they belong to: the person's own sphere is turned by 25 degrees, FreeSurfer's
    registration has left 6."""
    folder = tmp_path_factory.mktemp("folded")
    points, faces = _icosphere(5)
    values = _folds(points)

    def sphere(degrees: float):
        return lambda path, i: _surface(path, _turned(points, degrees) * 100, faces, SIDES[i])

    def folds(sign: float):
        return lambda path, i: _values(path, sign * values, SIDES[i])

    standard = dataclasses.replace(
        template,
        fine=_pair(folder, "fine.surf.gii", sphere(0)),
        folds=_pair(folder, "folds.shape.gii", folds(1)),
    )
    own = _pair(folder, "own.surf.gii", sphere(25))
    # FreeSurfer's sulcal depth grows into the folds, the standard's onto their crowns
    return points, own, _pair(folder, "sulc.shape.gii", folds(-1)), _pair(folder, "reg.surf.gii", sphere(6)), standard  # fmt: skip


def test_the_folds_find_their_place(tmp_path, folded):
    points, own, sulc, before, standard = folded
    made = surfaces.refine_by_folds(own, sulc, before, standard, out_dir=tmp_path, settings=FIX)
    assert min(made.agreement) > 0.99 and made.kept == (False, False)
    for path, side in zip(made.sphere, SIDES, strict=True):
        found = _gifti.read(path).of("POINTSET")
        assert found.metadata["AnatomicalStructurePrimary"] == side
        apart = np.linalg.norm(found.data / 100 - points, axis=1) * 100
        assert apart.mean() < 1  # mm; FreeSurfer's registration was up to 10 away
    assert 4 < made.moved[0] < 11
    more = surfaces.refine_by_folds(own, sulc, before, standard, distortion="moderate", out_dir=tmp_path, settings=FIX)  # fmt: skip
    assert min(more.agreement) >= min(made.agreement) - 1e-3


def test_a_lesion_says_nothing_about_the_place(tmp_path, folded):
    """Wrong folds in a lesion pull the cortex; with its mask they do not."""
    points, own, _, before, standard = folded
    wrong = -_folds(points)
    hurt = np.linalg.norm(points - points[100], axis=1) < 0.5
    wrong[hurt] = np.random.default_rng(0).normal(size=hurt.sum()) * 3
    sulc = _pair(tmp_path / "in", "sulc.shape.gii", lambda p, i: _values(p, wrong, SIDES[i]))
    faces = _icosphere(5)[1]
    body = {
        name: _pair(tmp_path / "in", f"{name}.surf.gii", lambda p, i, r=radius: _surface(p, points * r, faces, SIDES[i]))
        for name, radius in (("white", 30), ("pial", 33))
    }  # fmt: skip
    x, y, z = _grid()
    at = points[100] * 31.5
    mask = (x - at[0]) ** 2 + (y - at[1]) ** 2 + (z - at[2]) ** 2 < 16.5**2
    lesion = _volume(tmp_path / "lesion.nii.gz", mask.astype(np.uint8))

    def away(**words) -> float:
        out = tmp_path / str(len(words))
        out.mkdir()
        made = surfaces.refine_by_folds(own, sulc, before, standard, **words, out_dir=out, settings=FIX)  # fmt: skip
        found = _gifti.read(made.sphere[0]).of("POINTSET").data
        return float((np.linalg.norm(found / 100 - points, axis=1) * 100)[~hurt].mean())

    assert away(lesion=lesion, **body) < away()


def test_folds_without_a_place(tmp_path, folded, caplog):
    """Noise lies as well anywhere: FreeSurfer's registration stands, and that is said."""
    points, own, _, before, standard = folded
    noise = np.random.default_rng(3).normal(size=len(points))
    sulc = _pair(tmp_path / "in", "sulc.shape.gii", lambda p, i: _values(p, noise, SIDES[i]))
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", UserWarning)
        made = surfaces.refine_by_folds(own, sulc, before, standard, out_dir=tmp_path, settings=FIX)
    assert made.kept == (True, True)
    assert [p.read_bytes() for p in made.sphere] == [p.read_bytes() for p in before]
    surfaces._tell(made)
    assert "the left hemisphere's folds find no clear place" in caplog.text
    with pytest.raises(ValueError, match="fine sphere"):
        surfaces.refine_by_folds(own, sulc, before, dataclasses.replace(standard, folds=None), out_dir=tmp_path, settings=FIX)  # fmt: skip


# -- a run on FreeSurfer's surfaces -----------------------------------------------------------------------


@pytest.mark.parametrize("settings", [FIX, REPRODUCE], ids=["fix", "reproduce"])
@pytest.mark.parametrize("name", ["fsnative", "fsaverage5"])
def test_a_run_on_freesurfers_surfaces(tmp_path, name, settings):
    """The cortex' voxels swing; the vertices take their course, and the middle wall "not a number" when asked for."""
    if settings.reproduce and not _replica.find("freesurfer", "mri_vol2surf"):
        settings = dataclasses.replace(settings, implementation="clean-room")
    folder = _reconstructed(tmp_path / "fs" / "sub-1")
    points, faces = _icosphere(3)
    # FreeSurfer's surfaces lie in coordinates of its own, for this volume mirrored and shifted from the scanner's
    own = np.array([[-2.0, 0, 0, SIZE], [0, 0, 2, -SIZE], [0, -2, 0, SIZE], [0, 0, 0, 1]]) @ np.linalg.inv(AFFINE)  # fmt: skip
    for centre, h in zip(CENTRES, ("lh", "rh"), strict=True):
        white = (points * 10 + centre) @ own[:3, :3].T + own[:3, 3]
        formats.write_surface(formats.Surface(white, faces[:, ::-1]), folder / f"surf/{h}.white")
        formats.write_label(formats.Label(np.arange(40, 642), points[40:], np.zeros(602)), folder / f"label/{h}.cortex.label")  # fmt: skip
    course = np.array([1.0, 2.0, 3.0], dtype=np.float32)
    r = np.minimum(_radius(0), _radius(1))
    bold_file = _volume(tmp_path / "bold.nii.gz", ((r > 6) & (r < 18)).astype(np.float32)[..., None] * course)  # fmt: skip
    way = tmp_path / "way.txt"
    from larmorx.transforms.chain import _itk_linear_text

    way.write_text(_itk_linear_text(np.eye(4)), "utf-8")
    space = SurfaceSpace(name)
    if name != "fsnative":
        few, some = _icosphere(2)
        sphere = _pair(tmp_path / "t", "sphere.surf.gii", lambda p, i: _surface(p, few * 100, some, SIDES[i]))  # fmt: skip

        def parcels(path: Path, i: int) -> Path:
            array = _gifti.Array("NIFTI_INTENT_LABEL", np.where(np.arange(162) < 9, 42, 5), type="NIFTI_TYPE_INT32")  # fmt: skip
            table = [_gifti.Label(5, "G_cuneus", {}), _gifti.Label(42, "Medial_wall", {})]
            return _gifti.write(_gifti.Gifti([array], {}, table), path)

        space = SurfaceSpace(name, sphere, _pair(tmp_path / "t", "parcels.label.gii", parcels))
    made = surfaces.reconstruction(folder)
    for nan in (False, True):
        out = tmp_path / f"out-{nan}"
        out.mkdir()
        found = onsurface.on_surface(bold_file, made, way, space, wall_nan=nan, out_dir=out, settings=settings)  # fmt: skip
        assert sorted(out.iterdir()) == sorted(found.files)
        for path, side in zip(found.files, SIDES, strict=True):
            series = _gifti.read(path)
            assert series.metadata["AnatomicalStructurePrimary"] == side
            assert ("UserName" in series.metadata) == settings.reproduce
            values = np.stack([a.data for a in series.arrays])
            wall = np.arange(values.shape[1]) < (40 if name == "fsnative" else 9)
            assert values.shape == (3, 642 if name == "fsnative" else 162)
            empty = np.isnan(values)
            np.testing.assert_array_equal(
                empty.any(axis=0), wall if nan and not settings.reproduce else 0 * wall
            )
            np.testing.assert_allclose(values[:, ~empty[0]], np.tile(course[:, None], (~empty[0]).sum()), atol=1e-4)  # fmt: skip


def _swinging(tmp_path: Path) -> tuple[Path, np.ndarray]:
    """A run whose cortex swings and whose surroundings do not."""
    r = np.minimum(_radius(0), _radius(1))
    course = np.array([1.0, 2.0, 3.0], dtype=np.float32)
    inside = ((r > 6) & (r < 18)).astype(np.float32)
    return _volume(tmp_path / "t1w.nii", inside[..., None] * course), course


@pytest.mark.parametrize("settings", [FIX, REPRODUCE], ids=["fix", "reproduce"])
def test_a_run_on_a_templates_surface(tmp_path, cortex, template, settings, monkeypatch):
    """By way of fsLR; and without --cifti-output, where fMRIPrep leaves it out (PIPE-112)."""
    from larmorx.pipelines.larmorprepx import functional
    from larmorx.pipelines.larmorprepx.series import SeriesInSpace
    from larmorx.pipelines.larmorprepx.work import Work

    settings = dataclasses.replace(settings, implementation="clean-room")
    way, _, vertices = _on_template(cortex, template, tmp_path)
    in_t1w, course = _swinging(tmp_path)
    space = SurfaceSpace("onavg", template.sphere, density="10k")
    made = surfaces.Cortex(None, surfaces.HeadWay(in_t1w, in_t1w), None, None, cortex, None, vertices, way)  # fmt: skip
    written = []

    class Files:
        def on_surface(self, found, tools, way):
            written.append(found)

    head = SeriesInSpace(in_t1w, in_t1w, in_t1w)
    with warnings.catch_warnings(record=True) as said:
        warnings.simplefilter("always")
        functional._on_surfaces(head, None, made, (space,), None, Files(), (), 2.0, Work(tmp_path / "w"), Options(), settings)  # fmt: skip
    (notice,) = [str(w.message) for w in said if "PIPE-112" in str(w.message)]
    if settings.reproduce:
        assert not written and "onavg:den-10k: left out without --cifti-output" in notice
        return
    (found,) = written
    assert found.density == "10k" and "written without --cifti-output too" in notice
    assert len([p for p in found.files[0].parent.iterdir() if p.suffix == ".gii"]) == 2
    for path in found.files:
        series = _gifti.read(path)
        values = np.stack([a.data for a in series.arrays])
        np.testing.assert_allclose(values, np.tile(course[:, None], 162), atol=1e-4)
        assert "UserName" not in series.metadata and "WorkingDirectory" not in series.metadata
    with pytest.raises(ValueError, match="need the participant's reconstruction"):
        functional._on_surfaces(head, None, None, (space,), None, Files(), (), 2.0, Work(tmp_path / "w"), Options(), settings)  # fmt: skip


def test_the_surfaces_among_the_output_spaces():
    assert parse_surfaces("fsnative") == ("fsnative",)
    assert parse_surfaces("fsaverage") == parse_surfaces("fsaverage:den-164k") == ("fsaverage",)
    assert parse_surfaces("fsaverage:den-10k:den-41k") == ("fsaverage5", "fsaverage6")
    assert parse_surfaces("onavg:den-10k:den-41k") == ("onavg:den-10k", "onavg:den-41k")
    assert parse_surfaces("MNI152NLin2009cAsym:res-2") == ()
    for text in ("fsLR", "onavg:res-2"):
        with pytest.raises(ValueError, match="say how many vertices"):
            parse_surfaces(text)
    for text in ("fsaverage3", "fsaverage:den-30k", "fsaverage:res-2", "fsaverage5:den-10k"):
        with pytest.raises(ValueError, match="the surfaces there are fsaverage, fsaverage6"):
            parse_surfaces(text)


@pytest.mark.parametrize("settings", [FIX, REPRODUCE], ids=["fix", "reproduce"])
def test_a_run_on_grayordinates(tmp_path, cortex, template, settings):
    """The cortex' voxels swing, its surroundings do not; three voxels below the cortex have courses of their own."""
    way, there, vertices = _on_template(cortex, template, tmp_path)
    r = np.minimum(_radius(0), _radius(1))
    course = np.array([1.0, 2.0, 3.0, 2.0])
    inside = ((r > 6) & (r < 18)).astype(np.float32)
    in_t1w = _volume(tmp_path / "t1w.nii", inside[..., None] * course.astype(np.float32))
    below = np.zeros((20, 20, 20, 4), np.float32)
    below[4, 5, 6], below[4, 5, 7], below[9, 9, 9] = (1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 5, 0)
    # the same grid with its first axis the other way round
    affine = np.asarray(read(template.subcortex).affine) @ np.array([[-1.0, 0, 0, 19], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]])  # fmt: skip
    in_mni = _volume(tmp_path / "mni.nii", below[::-1], affine)
    made = grayordinates.on_grayordinates(
        in_t1w, in_mni, cortex.white, cortex.pial, cortex.midthickness, there.midthickness, way, vertices,
        template, 1.5, out_dir=tmp_path, settings=settings,
    )  # fmt: skip
    table, text = _cifti.read_matrix(made.image)
    count = sum(map(len, surfaces.cortex_rows(template)))
    assert table.shape == (4, count + 3)
    np.testing.assert_allclose(table[:, :count], np.tile(course[:, None], count), atol=1e-4)
    np.testing.assert_array_equal(table[:, count:].T, [(1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 5, 0)])
    assert "4 5 6\n4 5 7" in text and 'SeriesStep="1.5"' in text
    names = set(made.description["SpatialReference"]) - {"VolumeReference"}
    known = {"CIFTI_STRUCTURE_CORTEX_LEFT", "CIFTI_STRUCTURE_CORTEX_RIGHT"}
    assert (names == known) != settings.reproduce


@pytest.mark.parametrize("settings", [FIX, REPRODUCE], ids=["fix", "reproduce"])
def test_a_run_below_the_cortex_at_170k(tmp_path, cortex, template, settings):
    """Interpolated once, on the file's own grid (PIPE-115); fMRIPrep's way goes over a finer grid first."""
    way, there, vertices = _on_template(cortex, template, tmp_path)
    in_t1w = _volume(tmp_path / "t1w.nii", np.ones((SIZE, SIZE, SIZE, 2), np.float32))
    affine = np.asarray(read(template.subcortex).affine)
    names = {"name": "170k", "grayordinates": "170,494", "voxel": "1.6mm"}
    large = dataclasses.replace(template, **names)

    def rises(shape: tuple[int, int, int], affine: np.ndarray) -> np.ndarray:
        """Values that rise along the head, twice as fast in the second volume: a spline keeps them."""
        z, y = np.arange(shape[2]) * affine[2, 2], np.arange(shape[1]) * affine[1, 1]
        one = np.broadcast_to(z + 2 * y[:, None] + 500, shape)
        return np.stack([one, 2 * one], axis=3).astype(np.float32)

    if settings.reproduce:
        finer = affine @ np.diag([0.5, 0.5, 0.5, 1])
        in_mni = _volume(tmp_path / "mni.nii", rises((40, 40, 40), finer), finer)
    else:
        in_mni = _volume(tmp_path / "mni.nii", rises((20, 20, 20), affine), affine)
    with pytest.warns(lx.UpstreamDefectWarning) as said:
        made = grayordinates.on_grayordinates(
            in_t1w, in_mni, cortex.white, cortex.pial, cortex.midthickness, there.midthickness, way, vertices,
            large, 1.5, out_dir=tmp_path, settings=settings,
        )  # fmt: skip
    assert {"PIPE-115", "PIPE-116"} <= {w.message.entry for w in said}
    table, _ = _cifti.read_matrix(made.image)
    wanted = np.array([500 + 4 * k + 8 * j for _, j, k in ((4, 5, 6), (4, 5, 7), (9, 9, 9))])
    np.testing.assert_allclose(table[:, -3:], [wanted, 2 * wanted], atol=0.5 if settings.reproduce else 0)  # fmt: skip
    volume = made.description["SpatialReference"]["VolumeReference"]
    assert volume.endswith("_res-02_T1w.nii.gz" if settings.reproduce else "_res-02_atlas-HCP_dseg.nii.gz")  # fmt: skip


def test_good_voxels(tmp_path):
    """A few voxels of the cortex swing twenty times as much as the others: they give nothing to the surface."""
    r = np.minimum(_radius(0), _radius(1))
    ribbon = (r > 10) & (r < 14)
    noise = np.random.default_rng(4).normal(size=(*r.shape, 20))
    size = np.ones(r.shape)
    wild = np.argwhere(ribbon)[::97]
    size[tuple(wild.T)] = 20
    data = np.where(r[..., None] < 18, 1000 + size[..., None] * 5 * noise, 0).astype(np.float32)
    made = grayordinates.good_voxels(
        _volume(tmp_path / "bold.nii", data), _volume(tmp_path / "ribbon.nii", ribbon.astype(np.uint8)),
        out_dir=tmp_path, settings=FIX,
    )  # fmt: skip
    good = np.asarray(read(made).data)
    assert good.dtype == np.uint8 and not good[tuple(wild.T)].any() and not good[r > 18].any()
    others = ribbon.copy()
    others[tuple(wild.T)] = False
    assert good[others].mean() > 0.6


def test_the_atlas_that_templateflow_does_not_have(tmp_path):
    """With ``--templates`` nothing is fetched: the message says what to save where."""
    with pytest.raises(TemplateError, match="fs_L-to-fs_LR") as said:
        templates_of(tmp_path)._fsaverage_on_fslr()
    assert "https://" in str(said.value) and str(tmp_path / "atlases") in str(said.value)
    with pytest.raises(TemplateError, match=r"--no-msm does without these") as said:
        templates_of(tmp_path)._fslr_folds()
    assert all(f"/{name}\n" in str(said.value) for name in FINE)
    (tmp_path / "atlases").mkdir()
    for name in FINE:
        (tmp_path / "atlases" / name).write_text("x", "utf-8")
    assert [p.name for p in templates_of(tmp_path)._fslr_folds()] == list(FINE)


# -- FreeSurfer's folder ------------------------------------------------------------------------------


def _reconstructed(folder: Path) -> Path:
    """FreeSurfer's folder of the two balls."""
    points, faces = _icosphere(3)
    for name in surfaces.VOLUMES:
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        lx.io.mgh.write_mgh(Image(np.asfortranarray(_head()), AFFINE), folder / name)
    (folder / "surf").mkdir()
    (folder / "label").mkdir()
    for i, h in enumerate(("lh", "rh")):
        for name, radius in (("white", 10), ("pial", 14), ("midthickness", 12), ("inflated", 12)):
            s = formats.Surface(points * radius + CENTRES[i], faces)
            formats.write_surface(s, folder / "surf" / f"{h}.{name}")
        for name in ("sphere", "sphere.reg"):
            formats.write_surface(
                formats.Surface(points * 100, faces), folder / "surf" / f"{h}.{name}"
            )
        for name in ("thickness", "sulc", "curv"):
            formats.write_values(
                np.full(len(points), 4.0), folder / "surf" / f"{h}.{name}", len(faces)
            )
        (folder / "label" / f"{h}.cortex.label").write_text("#!ascii label\n0\n", "utf-8")
    return folder


def test_a_folder_that_is_not_finished(tmp_path):
    folder = _reconstructed(tmp_path / "sub-1")
    made = surfaces.reconstruction(folder)
    assert made.pair("surf/white") == (folder / "surf/lh.white", folder / "surf/rh.white")
    assert made.pair("label/cortex.label")[1] == folder / "label/rh.cortex.label"
    (folder / "surf/rh.pial").unlink()
    with pytest.raises(surfaces.ReconstructionError, match=r"no surf/rh\.pial"):
        surfaces.reconstruction(folder)


def _can(*programs: str) -> bool:
    known = _replica.registry()
    return all(known["freesurfer", p].original or _replica.find("freesurfer", p) for p in programs)


@pytest.mark.skipif(not _can("mris_convert"), reason="mris_convert's replica is not installed")
def test_the_surfaces_as_files(tmp_path):
    """Moved to the T1w's space, and nothing in them says who made them where."""
    made = surfaces.reconstruction(_reconstructed(tmp_path / "somebody" / "sub-1"))
    way = tmp_path / "to_t1w.txt"
    shift = np.eye(4)
    shift[:3, 3] = (-5, 0, 0)  # a point of the T1w lies 5 mm further left in FreeSurfer's space
    from larmorx.transforms.chain import _itk_linear_text

    way.write_text(_itk_linear_text(shift), "utf-8")
    out = tmp_path / "out"
    out.mkdir()
    found = surfaces.native_surfaces(made, way, out_dir=out, settings=FIX)
    original = formats.read_surface(made["surf/lh.white"]).vertices
    np.testing.assert_allclose(_gifti.read(found.white[0]).of("POINTSET").data - original, [(5, 0, 0)] * len(original), atol=1e-3)  # fmt: skip
    sphere = _gifti.read(found.sphere[0]).of("POINTSET")
    np.testing.assert_allclose(np.linalg.norm(sphere.data, axis=1), 100, atol=1e-3)
    assert sphere.metadata["GeometricType"] == "Spherical"
    middle = _gifti.read(found.midthickness[1]).of("POINTSET").metadata
    assert middle["AnatomicalStructureSecondary"] == "MidThickness"
    assert _gifti.read(found.sulc[0]).arrays[0].metadata["Name"] == "surf/lh.sulc"
    files = sorted(out.iterdir())
    assert len(files) == 18
    for f in files:
        text = f.read_text("utf-8")
        assert "somebody" not in text and "UserName" not in text and "CMDLINE" not in text, f.name


@pytest.mark.skipif(
    not _can("mris_convert", "mris_expand"), reason="the replicas are not installed"
)
def test_a_reconstruction_without_a_middle_surface(tmp_path):
    """It is made halfway through the cortex, and nothing is written into FreeSurfer's folder."""
    folder = _reconstructed(tmp_path / "sub-1")
    for h in ("lh", "rh"):
        (folder / "surf" / f"{h}.midthickness").unlink()
    before = sorted(folder.rglob("*"))
    way = tmp_path / "to_t1w.txt"
    way.write_text(
        "#Insight Transform File V1.0\n#Transform 0\nTransform: AffineTransform_float_3_3\n"
        "Parameters: 1 0 0 0 1 0 0 0 1 0 0 0\nFixedParameters: 0 0 0\n",
        "utf-8",
    )
    out = tmp_path / "out"
    out.mkdir()
    found = surfaces.native_surfaces(
        surfaces.reconstruction(folder), way, out_dir=out, settings=FIX
    )
    for i, path in enumerate(found.midthickness):
        points = _gifti.read(path).of("POINTSET").data
        assert abs(np.linalg.norm(points - CENTRES[i], axis=1).mean() - 12) < 0.3
    assert sorted(folder.rglob("*")) == before and len(list(out.iterdir())) == 18
    assert "mris_expand" in [t.name for t in found.tools]


def test_the_ways_order(tmp_path, monkeypatch):
    """A point of the T1w goes to FreeSurfer's space first, from there to the run's (PIPE-108)."""
    from larmorx import freesurfer
    from larmorx.pipelines.larmorprepx.surfaces import _way
    from larmorx.transforms.chain import _itk_linear_text

    folder = _reconstructed(tmp_path / "sub-1")
    head = np.array([[0.0, -1, 0, 4], [1, 0, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]])
    run = np.array([[1.0, 0, 0, 0], [0, 1, 0, 7], [0, 0, 1, 0], [0, 0, 0, 1]])
    way = tmp_path / "head.txt"
    way.write_text(_itk_linear_text(head), "utf-8")
    volume = _volume(tmp_path / "ref.nii.gz", _head())

    def coreg(moving, *, output, **_):
        _lta.write_way(run, output, moving=volume, target=volume)

    monkeypatch.setattr(freesurfer, "mri_coreg", coreg)
    made = {}
    for name, settings in (("fix", FIX), ("reproduce", dataclasses.replace(REPRODUCE, implementation="clean-room"))):  # fmt: skip
        out = tmp_path / name
        out.mkdir()
        found = bold.register_to_cortex(
            volume, surfaces.reconstruction(folder), way, boundary=False, out_dir=out, settings=settings
        )  # fmt: skip
        assert found.method == "mri_coreg" and list(out.iterdir()) == [found.transform]
        made[name] = _way(found.transform)
    np.testing.assert_allclose(made["fix"], run @ head, atol=1e-5)
    np.testing.assert_allclose(made["reproduce"], head @ run, atol=1e-5)


def _rigid(angle: float, shift: tuple[float, float, float]) -> np.ndarray:
    c, s = np.cos(angle), np.sin(angle)
    return np.array([[c, -s, 0, shift[0]], [s, c, 0, shift[1]], [0, 0, 1, shift[2]], [0, 0, 0, 1.0]])  # fmt: skip


def test_what_a_run_is_laid_on_first(tmp_path, monkeypatch):
    """The T2w image that the reconstruction was made with, the T1w, or nothing (``--bold2anat-init``)."""
    from larmorx import freesurfer

    folder = _reconstructed(tmp_path / "sub-1")
    way = tmp_path / "head.txt"
    way.write_text("#Insight Transform File V1.0\n#Transform 0\nTransform: AffineTransform_float_3_3\n"
                   "Parameters: 1 0 0 0 1 0 0 0 1 0 0 0\nFixedParameters: 0 0 0\n", "utf-8")  # fmt: skip
    volume = _volume(tmp_path / "ref.nii.gz", _head())
    said: list[tuple[str, dict]] = []

    def coreg(moving, *, output, **words):
        said.append(("mri_coreg", words))
        _lta.write_way(np.eye(4), output, moving=volume, target=volume)

    def boundary(moving, *, output, initcost, **words):
        said.append(("bbregister", words))
        _lta.write_way(_rigid(0.0, (0, 0, 90)), output, moving=volume, target=volume)
        Path(initcost).write_text("0.5 1 1 1\n")

    monkeypatch.setattr(freesurfer, "mri_coreg", coreg)
    monkeypatch.setattr(freesurfer, "bbregister", boundary)

    def go(name: str, **words: Any) -> bold.Coregistration:
        said.clear()
        (tmp_path / name).mkdir()
        made = surfaces.reconstruction(folder)
        return bold.register_to_cortex(volume, made, way, out_dir=tmp_path / name, settings=FIX, **words)  # fmt: skip

    assert go("t1w").method == "mri_coreg"  # 90 mm away: the boundary's went astray
    assert said[0][1]["subject"] == "sub-1" and "init_reg" in said[1][1]
    (folder / "mri/T2.mgz").write_bytes(b"")
    for i, start in enumerate(("auto", "t2w")):
        go(f"with{i}", start=start)
        assert said[0][1]["reference"] == folder / "mri/T2.mgz" and said[0][1]["no_ref_mask"]
        assert (
            said[0][1]["subject"] == said[1][1]["subject"] == "sub-1"
        )  # (its name goes from one to the other)
    go("forced", start="t1w")
    assert "reference" not in said[0][1]
    # without a start there is nothing to fall back on
    found = go("header", start="header")
    assert [name for name, _ in said] == ["bbregister"] and said[0][1]["init_header"]
    assert found.method == "bbregister" and found.distance is None
    with pytest.raises(ValueError, match="needs the registration on the cortex' boundary"):
        go("never", start="header", boundary=False)
    with pytest.raises(ValueError, match="start must be"):
        go("what", start="flair")


@pytest.mark.parametrize("settings", [FIX, dataclasses.replace(REPRODUCE, implementation="clean-room")])  # fmt: skip
def test_the_t2w_on_the_t1w(tmp_path, monkeypatch, settings):
    """One interpolation, by the way of the two in the right order (PIPE-114)."""
    from larmorx import freesurfer
    from larmorx.pipelines.larmorprepx.surfaces import _way
    from larmorx.transforms.chain import _itk_linear_text

    folder = _reconstructed(tmp_path / "sub-1")
    head, found = _rigid(0.0, (1, 0, 0)), _rigid(np.pi / 2, (0, 2, 0))
    way = tmp_path / "head.txt"
    way.write_text(_itk_linear_text(head), "utf-8")
    t1w, t2w = _volume(tmp_path / "t1w.nii.gz", _head()), _volume(tmp_path / "t2w.nii.gz", _head() * 2)  # fmt: skip

    def boundary(moving, subject, output, **words):
        assert words["init_coreg"] and words["t2"] and words["dof6"]
        assert (words["gm_proj_abs"], words["wm_proj_abs"]) == (2, 1)
        _lta.write_way(found, output, moving=t2w, target=t1w)
        (Path(output).parent / "bbregister.lta.log").write_text("log")

    monkeypatch.setattr(freesurfer, "bbregister", boundary)
    out = tmp_path / "out"
    out.mkdir()
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-114"):
        warnings.simplefilter("always")
        made = surfaces.second_contrast(
            t2w, surfaces.reconstruction(folder), way, t1w, (t2w,), out_dir=out, settings=settings
        )  # fmt: skip
    assert sorted(p.name for p in out.iterdir()) == ["t2w.nii.gz", "to_t1w.txt"]
    expected = head @ found if settings.reproduce else found @ head
    np.testing.assert_allclose(_way(out / "to_t1w.txt"), expected, atol=1e-5)
    image, grid = read(made.image), read(t1w)
    assert image.shape == grid.shape and np.array_equal(image.affine, grid.affine)
    assert np.asarray(image.data).dtype == np.float32 and np.asarray(image.data).max() > 0
    assert made.sources == (t2w,) and [t.name for t in made.tools] == ["bbregister", "antsApplyTransforms"]  # fmt: skip


def test_the_surfaces_derivatives(tmp_path, cortex, template):
    """fMRIPrep's names, and addresses that hold on every computer."""
    from larmorx.pipelines.larmorprepx import anatomy
    from larmorx.pipelines.larmorprepx.brain import Brain

    raw = tmp_path / "data" / "sub-1" / "anat" / "sub-1_T1w.nii.gz"
    raw.parent.mkdir(parents=True)
    t1w = _volume(raw, _head())
    work = tmp_path / "work"
    work.mkdir()
    way, there, vertices = _on_template(cortex, template, work)
    maps = surfaces.maps_on_fslr(cortex, vertices, way, there.midthickness, template, subject="sub-1", out_dir=work, settings=FIX)  # fmt: skip
    folds = surfaces.FoldsWay(way, (0.87, 0.86), (0.3, 0.31), (0.1, 0.1), (0.2, 0.2), (2.5, 2.6), (False, False))  # fmt: skip
    text = work / "way.txt"
    text.write_text("#Insight Transform File V1.0\n", "utf-8")
    labels = _volume(work / "seg.nii.gz", np.zeros((SIZE,) * 3, np.int32))
    made = surfaces.Cortex(
        surfaces.reconstruction(_reconstructed(tmp_path / "fs" / "sub-1")), surfaces.HeadWay(text, text), labels, labels,
        cortex, labels, vertices, way, folds, there, maps,
    )  # fmt: skip
    head = anatomy.Anatomy(
        anatomy.Reference(t1w, (t1w,), (), (), (1, 1, 1), (1, 1, 1), None), Brain(t1w, t1w, t1w, t1w, t1w),
        anatomy.Tissues(t1w, t1w, t1w, t1w), (), False, made,
    )  # fmt: skip
    out = Derivatives(tmp_path / "out", templates_of(tmp_path), FIX, tmp_path / "data")
    placed, written = out.cortex(head)
    names = {p.name.removeprefix("sub-1_") for p in written.files.values()}
    assert len(names) == len(written.files) == 2 + 2 + 18 + 1 + 2 + 2 + 2 + 6 + 3
    assert {
        "from-T1w_to-fsnative_mode-image_xfm.txt", "from-fsnative_to-T1w_mode-image_xfm.txt",
        "desc-aseg_dseg.nii.gz", "desc-aparcaseg_dseg.nii.gz", "desc-ribbon_mask.nii.gz",
        "hemi-L_white.surf.gii", "hemi-R_space-fsaverage_desc-reg_sphere.surf.gii", "hemi-L_curv.shape.gii",
        "hemi-L_space-fsLR_desc-reg_sphere.surf.gii", "hemi-R_desc-cortex_mask.label.gii", "hemi-R_space-fsLR_desc-larmorxsulc_sphere.surf.gii",
        "hemi-L_space-fsLR_den-32k_midthickness.surf.gii", "space-fsLR_den-91k_thickness.dscalar.nii",
    } <= names  # fmt: skip
    assert placed.cortex.surfaces.white[1] == written["white R"]
    about = json.loads((written["cortex L"].parent / "sub-1_hemi-L_desc-cortex_mask.json").read_text("utf-8"))  # fmt: skip
    assert about["Sources"][0] == "bids::sub-1/anat/sub-1_hemi-L_midthickness.surf.gii"
    assert placed.cortex.to_fslr[0] == written["refined sphere on fsLR L"]
    about = json.loads((written["cortex L"].parent / "sub-1_hemi-L_space-fsLR_desc-larmorxsulc_sphere.json").read_text("utf-8"))  # fmt: skip
    assert about["FoldsAgreement"] == 0.87 and about["DistanceFromReg"] == 2.5


# -- the whole command ----------------------------------------------------------------------------------


def _whole_head() -> tuple[np.ndarray, np.ndarray]:
    """A head in nested ellipsoids (skin, bone, fluid, grey matter, white matter), and its brain."""
    x, y, z = _grid()
    r = np.sqrt((x / 0.85) ** 2 + y**2 + (z / 0.9) ** 2)
    dent = (x - 6) ** 2 + (y - 9) ** 2 + (
        z + 4
    ) ** 2 < 49  # tells one turn of the head from another
    white = (r < 18) & ~dent
    head = np.select([white, r < 25, r < 28, r < 31, r < 36], [280, 180, 60, 20, 300], 0)
    noise = np.random.default_rng(0).random(head.shape) * 12
    return (head + noise).astype(np.float32), r < 25


def _halves(folder: Path) -> None:
    """The head's cortex as FreeSurfer's folder has it: each hemisphere an ellipsoid cut flat at the middle."""
    points, faces = _icosphere(3)
    for i, h in enumerate(("lh", "rh")):
        side = -1 if i == 0 else 1
        for name, radius in (
            ("white", 18),
            ("pial", 25),
            ("midthickness", 21.5),
            ("inflated", 21.5),
        ):
            p = points * (0.85, 1, 0.9) * radius
            p[:, 0] = side * np.maximum(side * p[:, 0], 1)
            formats.write_surface(formats.Surface(p, faces), folder / "surf" / f"{h}.{name}")
        cortex = side * points[:, 0] > 0.1
        for name, values in (
            ("thickness", 7 * cortex),
            ("sulc", _folds(points)),
            ("curv", points[:, 1]),
        ):
            formats.write_values(values, folder / "surf" / f"{h}.{name}", len(faces))
        formats.write_label(
            formats.Label(np.flatnonzero(cortex), points[cortex], np.zeros(cortex.sum())), folder / "label" / f"{h}.cortex.label"
        )  # fmt: skip


def test_the_command_with_surfaces(tmp_path, monkeypatch, template, capsys):
    """From a dataset and a finished reconstruction to the surfaces and a CIFTI file, by the command."""
    from larmorx.pipelines.larmorprepx import cli
    from larmorx.pipelines.larmorprepx.templates import Templates
    from larmorx.pipelines.larmorprepx.work import stage

    head, brain = _whole_head()
    raw, anat, func = tmp_path / "raw", tmp_path / "raw/sub-1/anat", tmp_path / "raw/sub-1/func"
    anat.mkdir(parents=True)
    func.mkdir()
    (raw / "dataset_description.json").write_text('{"Name": "x", "BIDSVersion": "1.9.0"}', "utf-8")
    _volume(anat / "sub-1_T1w.nii.gz", head.astype(np.int16))
    (func / "sub-1_task-a_bold.json").write_text(
        '{"RepetitionTime": 2.0, "TaskName": "a"}', "utf-8"
    )
    volume = np.where(head > 240, 500, np.where(brain, 700, head / 4))
    noise = np.random.default_rng(1).normal(size=(*head.shape, 8)) * 8
    _volume(func / "sub-1_task-a_bold.nii.gz", (volume[..., None] + noise).astype(np.float32))

    folder = _reconstructed(tmp_path / "fs" / "sub-1")
    for name in surfaces.VOLUMES:
        data = head * brain if "brain" in name else head
        if "aseg" in name:
            data = np.where(head * brain > 240, 41, np.where(brain, 42, 0)).astype(np.int32)
        lx.io.mgh.write_mgh(Image(np.asfortranarray(data), AFFINE), folder / name)
    _halves(folder)

    # the templates: the head itself, and fsLR's small one with the structures below the cortex on its grid
    files = {
        "OASIS30ANTs": {"res-01_T1w": head, "res-01_label-brain_probseg": brain, "res-01_label-WM_probseg": brain & (head > 240)},
        "MNI152NLin2009cAsym": {
            "res-01_T1w": head, "res-01_desc-brain_mask": brain, "res-02_T1w": head, "res-02_desc-brain_mask": brain,
            "res-02_desc-fMRIPrep_boldref": volume, "res-01_label-brain_probseg": brain,
        },
        "MNI152NLin6Asym": {"res-01_T1w": head, "res-01_desc-brain_mask": brain, "res-02_T1w": head, "res-02_desc-brain_mask": brain},
        "fsaverage": {}, "onavg": {},
    }  # fmt: skip
    for name, images in files.items():
        (tmp_path / "templates" / f"tpl-{name}").mkdir(parents=True)
        for entities, data in images.items():
            kind = np.uint8 if entities.endswith("mask") else np.float32
            _volume(
                tmp_path / "templates" / f"tpl-{name}" / f"tpl-{name}_{entities}.nii.gz",
                data.astype(kind),
            )
        zooms = {"zooms": [ZOOM] * 3}
        text = json.dumps({"Name": name, "res": {"01": zooms, "02": zooms}})
        (tmp_path / "templates" / f"tpl-{name}" / "template_description.json").write_text(
            text, "utf-8"
        )
    average = tmp_path / "templates" / "tpl-fsaverage"
    names = "index\tname\tcolor\n0\tUnknown\t#000000\n"
    (average / "tpl-fsaverage_seg-aparc_dseg.tsv").write_text(names, "utf-8")
    few, some = _icosphere(2)
    for i, letter in enumerate("LR"):
        _surface(average / f"tpl-fsaverage_hemi-{letter}_den-10k_sphere.surf.gii", few * 100, some, SIDES[i])  # fmt: skip
        parcels = _gifti.Array("NIFTI_INTENT_LABEL", np.arange(162) // 100, type="NIFTI_TYPE_INT32")
        table = [_gifti.Label(0, "G_cuneus", {}), _gifti.Label(1, "Medial_wall", {})]
        _gifti.write(_gifti.Gifti([parcels], {}, table), average / f"tpl-fsaverage_hemi-{letter}_den-10k_atlas-Destrieux2009_dseg.label.gii")  # fmt: skip
        _surface(tmp_path / f"templates/tpl-onavg/tpl-onavg_space-fsLR_hemi-{letter}_den-10k_sphere.surf.gii", few * 100, some, SIDES[i])  # fmt: skip
    labels = np.zeros((SIZE,) * 3, np.int16)
    labels[20, 20, 17:20] = 16
    below = _volume(tmp_path / "tpl-MNI152NLin6Asym_res-02_atlas-HCP_dseg.nii.gz", labels)
    small = dataclasses.replace(template, subcortex=below)

    def fslr(self, name="91k", *, folds=True):
        # (the standard's folds are the head's own)
        if not folds:
            return small
        points, faces = _icosphere(3)
        fine = _pair(tmp_path / "fine", "s.surf.gii", lambda p, i: _surface(p, points * 100, faces, SIDES[i]))  # fmt: skip
        depth = _pair(tmp_path / "fine", "f.shape.gii", lambda p, i: _values(p, -_folds(points), SIDES[i]))  # fmt: skip
        return dataclasses.replace(small, fine=fine, folds=depth)

    monkeypatch.setattr(Templates, "fslr", fslr)
    if not _can("mris_convert"):  # what it does here, without it

        @stage("surfaces", version=0)
        def converted(made, to_t1w, *, out_dir, settings):
            pairs = {}
            for name, source in (*((n, n) for n in ("white", "pial", "midthickness", "inflated", "sphere")), ("registration", "sphere.reg")):  # fmt: skip
                read_in = [formats.read_surface(p) for p in made.pair(f"surf/{source}")]
                pairs[name] = _pair(Path(out_dir), f"{name}.surf.gii", lambda p, i, r=read_in: _surface(p, r[i].vertices, r[i].faces, SIDES[i]))  # fmt: skip
            for name, source in (
                ("thickness", "thickness"),
                ("sulc", "sulc"),
                ("curvature", "curv"),
            ):
                values = [formats.read_values(p) for p in made.pair(f"surf/{source}")]
                pairs[name] = _pair(Path(out_dir), f"{name}.shape.gii", lambda p, i, v=values: _values(p, v[i], SIDES[i]))  # fmt: skip
            return surfaces.Surfaces(**pairs)

        converted.__annotations__["return"] = surfaces.Surfaces
        monkeypatch.setattr(surfaces, "native_surfaces", converted)
        monkeypatch.setattr(surfaces, "programs", list)

    out = tmp_path / "out"
    line = [
        str(raw),
        str(out),
        "participant",
        "--sloppy",
        "--n-threads",
        "1",
        "-w",
        str(tmp_path / "w"),
    ]
    line += [
        "--templates",
        str(tmp_path / "templates"),
        "--output-spaces",
        "T1w",
        "fsnative",
        "fsaverage:den-10k",
        "onavg:den-10k",
        "--medial-surface-nan",
        "--project-goodvoxels",
    ]
    line += ["--fs-subjects-dir", str(tmp_path / "fs"), "--cifti-output"]
    assert cli.main(line) == 0, capsys.readouterr().err
    said = capsys.readouterr().err
    assert "FreeSurfer's surfaces; output spaces: T1w, fsnative, fsaverage5, onavg:den-10k, fsLR (91k CIFTI files)" in said  # fmt: skip
    assert (
        "in the place of fMRIPrep's MSM" in said
    )  # not where a user's CIFTI files from fMRIPrep lie
    assert "fsLR: the folds agree with the average's at 1.00 and 1.00" in said
    made = {p.name.removeprefix("sub-1_") for p in (out / "sub-1").rglob("*.*")}
    assert {
        "hemi-L_white.surf.gii", "hemi-R_space-fsLR_desc-reg_sphere.surf.gii", "desc-ribbon_mask.nii.gz", "desc-aseg_dseg.nii.gz",
        "space-fsLR_den-91k_curv.dscalar.nii", "task-a_space-fsLR_den-91k_bold.dtseries.nii", "task-a_space-fsLR_den-91k_bold.json",
        "task-a_space-T1w_desc-goodvoxels_mask.nii.gz", "from-T1w_to-MNI152NLin6Asym_mode-image_xfm.h5",
        "hemi-R_space-fsLR_desc-larmorxsulc_sphere.surf.gii", "task-a_hemi-L_space-fsnative_bold.func.gii",
        "task-a_hemi-R_space-fsaverage5_bold.func.gii", "task-a_hemi-R_space-fsaverage5_bold.json",
        "task-a_hemi-R_space-onavg_den-10k_bold.func.gii",
    } <= made  # fmt: skip
    assert (out / "desc-aseg_dseg.tsv").read_text("utf-8") == names
    assert (out / "desc-aparcaseg_dseg.tsv").read_text("utf-8") == names
    series = _gifti.read(out / "sub-1/func/sub-1_task-a_hemi-R_space-fsaverage5_bold.func.gii")
    assert len(series.arrays) == 8 and np.isnan(series.arrays[0].data).sum() == 62
    about = json.loads((out / "sub-1/func/sub-1_task-a_hemi-R_space-fsaverage5_bold.json").read_text("utf-8"))  # fmt: skip
    assert about["RepetitionTime"] == 2 and about["Sources"][-1] == "bids::sub-1/anat/sub-1_from-fsnative_to-T1w_mode-image_xfm.txt"  # fmt: skip
    table, _ = _cifti.read_matrix(
        out / "sub-1/func/sub-1_task-a_space-fsLR_den-91k_bold.dtseries.nii"
    )
    count = sum(map(len, surfaces.cortex_rows(small)))
    assert table.shape == (8, count + 3)
    on_cortex = table[:, :count]
    assert 550 < np.median(on_cortex[on_cortex > 0]) < 720  # grey matter is 700, white 500
    way = json.loads((out / "sub-1/func/sub-1_task-a_from-boldref_to-T1w_mode-image_desc-coreg_xfm.json").read_text("utf-8"))  # fmt: skip
    assert way["GeneratedBy"][0]["Tools"][0]["Name"] == "mri_coreg" and "FinalCost" in way

    # FreeSurfer's registration alone: another way to fsLR, on the work that is there
    plain = [w for w in line if w not in ("fsnative", "fsaverage:den-10k", "onavg:den-10k")]
    plain[1] = str(tmp_path / "plain")
    assert cli.main([*plain, "--no-msm"]) == 0
    said = capsys.readouterr().err
    assert "in the place of fMRIPrep's MSM" not in said and "brain: there already" in said
    assert "--medial-surface-nan: no effect without fsnative or fsaverage" in said
    assert not [p for p in (tmp_path / "plain").rglob("*") if "larmorxsulc" in p.name]

    # a participant whose reconstruction is not finished is left out
    (folder / "surf" / "lh.pial").unlink()
    assert cli.main([*line, "--no-msm"]) == 2
    said = capsys.readouterr().err
    assert "is no complete FreeSurfer reconstruction: it has no surf/lh.pial" in said
