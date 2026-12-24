# SPDX-License-Identifier: Apache-2.0
"""``lx.surface``: larmorx's own registration of cortical surfaces on the sphere."""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx
from larmorx import _core


def _registry():
    path = Path(__file__).parents[1] / "golden/registry.py"
    spec = importlib.util.spec_from_file_location("larmorx_surface_registry", path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


@pytest.fixture(scope="module")
def sphere():
    return _registry()._regular_sphere(3)


def bumps(p: np.ndarray) -> np.ndarray:
    x, y, z = p.T
    return x * y + 2.0 * z * z * x - y + 0.5 * z * y * y + z * z * z


def bent(p: np.ndarray) -> np.ndarray:
    x, y, z = p.T
    q = np.stack([x + 0.09 * y * z, y - 0.08 * x * x, z + 0.07 * x * y], 1)
    return q / np.linalg.norm(q, axis=1, keepdims=True)


def over(points: np.ndarray, faces: np.ndarray) -> int:
    a, b, c = (points[faces[:, k]] for k in range(3))
    return int((np.einsum("ij,ij->i", a, np.cross(b, c)) <= 0).sum())


def test_a_bent_map_is_laid_back():
    points, faces = _registry()._regular_sphere(4)
    truth = bent(points)
    done = lx.surface.register(
        lx.surface.Surface(points * 37.0, faces, "CortexRight"),
        2.0 * bumps(truth) + 5.0,
        (points, faces),
        bumps(points),
        prices=(0.02, 0.02, 0.0),
        finest=4,
        n_threads=2,
    )
    assert np.allclose(np.linalg.norm(done.sphere.points, axis=1), 100.0)
    assert done.sphere.structure == "CortexRight"
    away = np.linalg.norm(points - truth, axis=1).mean() * 100
    left = np.linalg.norm(done.sphere.points / 100 - truth, axis=1).mean() * 100
    # (along the lines where the map is the same nothing says where a point belongs)
    assert left < 0.6 * away
    assert done.agreement[0] > 0.99
    assert over(done.sphere.points, faces) == 0 == done.turned_over_left
    assert 0 < done.area_mean < done.area_95 and 0 < done.shape_mean < done.shape_95
    assert np.allclose(done.rotation @ done.rotation.T, np.eye(3))
    assert "2562 vertices, agreement 1.000" in repr(done) and repr(done.sphere).endswith(
        "CortexRight)"
    )


def test_threads_files_and_the_command_line_agree(sphere, tmp_path):
    points, faces = sphere
    person = lx.surface.Surface(points * 100.0, faces, "CortexLeft")
    path = tmp_path / "person sphere.surf.gii"
    person.save_sphere(path)
    # the file's own single-precision numbers
    person = lx.surface.read_surface(path)
    assert person.structure == "CortexLeft"
    assert np.array_equal(person.points, (points * 100.0).astype(np.float32).astype(float))
    own, theirs = bumps(bent(points)), bumps(points)
    a, b = (lx.surface.register(person, own, person, theirs, finest=3, n_threads=n) for n in (1, 3))
    assert np.array_equal(a.sphere.points, b.sphere.points)
    nib = pytest.importorskip("nibabel")
    for name, values in (("own", own), ("theirs", theirs)):
        array = nib.gifti.GiftiDataArray(values.astype(np.float32), intent="NIFTI_INTENT_SHAPE")
        nib.save(nib.gifti.GiftiImage(darrays=[array]), tmp_path / f"{name}.shape.gii")
    names = [tmp_path / "own.shape.gii", tmp_path / "theirs.shape.gii"]
    from_files = lx.surface.register(path, names[0], str(path), [names[1]], finest=3)
    out = tmp_path / "moved.surf.gii"
    argv = ["larmorx", "--n-threads", "2", "surface", "register", "--sphere", str(path)]
    argv += ["--map", str(names[0]), "--reference-sphere", str(path)]
    argv += ["--reference-map", str(names[1]), "--out", str(out), "--finest=3"]
    code, printed, err = _core.cli_main(argv)
    assert (code, err) == (0, "")
    assert "triangles turned over:          0" in printed
    moved = lx.surface.read_surface(out)
    assert np.array_equal(moved.points, from_files.sphere.points.astype(np.float32).astype(float))
    # another reader's view of the file
    image = nib.load(out)
    assert np.array_equal(image.darrays[0].data, moved.points.astype(np.float32))
    assert np.array_equal(image.darrays[1].data, faces)


def test_a_fold_that_arrives_is_opened(sphere):
    points, faces = sphere
    folded = points * 100.0
    beside = faces[(faces == 200).any(axis=1)][0]
    other = int(beside[beside != 200][0])
    folded[200] = 1.5 * folded[other] - 0.5 * folded[200]
    assert over(folded, faces) > 0
    done = lx.surface.register(
        (folded, faces), bumps(points), (points, faces), bumps(points), finest=3
    )
    assert done.turned_over_found > 0 and done.laid_out_anew > 0 and done.turned_over_left == 0
    assert over(done.sphere.points.astype(np.float32).astype(float), faces) == 0


def test_a_surface_with_a_handle_is_said(sphere):
    points, faces = sphere
    # two triangles far enough apart taken out, their sides joined by a tube
    first = faces[0]
    near = set(faces[np.isin(faces, first).any(axis=1)].ravel())
    other = next(f for f in faces if not near & set(f))
    (a, b, c), (d, e, h) = first, other
    tube = [[a, b, d], [b, h, d], [b, c, h], [c, e, h], [c, a, e], [a, d, e]]
    keep = [f for f in faces if f is not first and not np.array_equal(f, other)]
    keep = [f for f in keep if not np.array_equal(f, first)]
    odd = np.array([*keep, *tube])
    with pytest.warns(UserWarning, match="stay turned over"):
        done = lx.surface.register(
            (points, odd), bumps(points), (points, faces), bumps(points), finest=3
        )
    assert done.turned_over_left > 0


def test_a_map_with_the_other_sign_is_said(sphere):
    points, faces = sphere
    own, theirs = -bumps(bent(points)), bumps(points)
    with pytest.warns(UserWarning, match="sign turned"):
        lx.surface.register((points, faces), own, (points, faces), theirs, finest=3)
    turned = lx.surface.register(
        (points, faces), own, (points, faces), theirs, finest=3, invert=True
    )
    plain = lx.surface.register((points, faces), -own, (points, faces), theirs, finest=3)
    assert np.array_equal(turned.sphere.points, plain.sphere.points)


def test_weights_and_several_maps(sphere):
    points, faces = sphere
    own, theirs = bumps(bent(points)), bumps(points)
    second = points[:, 0] * points[:, 2]
    # a place where the person's map says nothing: with weight 0 its values do not matter
    hole = points[:, 2] > 0.8
    weight = np.where(hole, 0.0, 1.0)
    results = [
        lx.surface.register(
            (points, faces),
            [np.where(hole, fill, own), second],
            (points, faces),
            [theirs, second],
            weight=weight,
            importance=[1.0, 0.25],
            finest=3,
        )
        for fill in (0.0, 9.0)
    ]
    assert np.array_equal(results[0].sphere.points, results[1].sphere.points)
    assert len(results[0].agreement) == 2


def test_no_search_for_the_rotation(sphere):
    points, faces = sphere
    done = lx.surface.register(
        (points, faces), bumps(points), (points, faces), bumps(points), rotation=False, finest=3
    )
    assert np.array_equal(done.rotation, np.eye(3))
    assert np.isnan(done.agreement_rotated)
    assert np.abs(done.sphere.points / 100 - points).max() < 2e-4


def test_wrong_arguments_are_named(sphere, tmp_path):
    points, faces = sphere
    m = bumps(points)

    def call(*args, **kwargs):
        return lx.surface.register(*args, **{"finest": 3, **kwargs})

    good = ((points, faces), m, (points, faces), m)
    with pytest.raises(ValueError, match="distortion must be one of moderate, gentle"):
        call(*good, distortion="none")
    with pytest.raises(ValueError, match="prices are three numbers"):
        call(*good, prices=(1, 2))
    with pytest.raises(ValueError, match="finest is a whole number from 2 to 7, not 9"):
        call(*good, finest=9)
    with pytest.raises(ValueError, match="importance"):
        call(*good, importance=(1, 1))
    with pytest.raises(ValueError, match="641 values for 642 vertices"):
        call((points, faces), m[1:], (points, faces), m)
    with pytest.raises(ValueError, match="1 maps of the person and 2 of the reference"):
        call((points, faces), m, (points, faces), [m, m])
    with pytest.raises(ValueError, match="names vertex -1"):
        call((points, faces - 1), m, (points, faces), m)
    with pytest.raises(ValueError, match="a vertex the surface does not have"):
        call((points, faces + 1), m, (points, faces), m)
    with pytest.raises(OSError, match="no such file"):
        call(tmp_path / "none.surf.gii", m, (points, faces), m)
    with pytest.raises(ValueError, match="weights are not one number from 0 to 1"):
        call(*good, weight=np.full(len(m), 2.0))
