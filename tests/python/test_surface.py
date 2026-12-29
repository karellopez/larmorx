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


def test_a_sphere_may_arrive_in_any_position(sphere):
    points, faces = sphere
    own, theirs = bumps(bent(points)), bumps(points)
    straight = lx.surface.register((points, faces), own, (points, faces), theirs, finest=3)
    q = np.array([0.3, -0.5, 0.7, 0.4])
    w, x, y, z = q / np.linalg.norm(q)
    turn = np.array(
        [
            [1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
            [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
            [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)],
        ]
    )
    turned = lx.surface.register((points @ turn.T, faces), own, (points, faces), theirs, finest=3)
    away = np.linalg.norm(turned.sphere.points - straight.sphere.points, axis=1)
    assert away.mean() < 0.5
    assert turned.ambiguity < 0.6 and abs(turned.agreement[0] - straight.agreement[0]) < 0.002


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

    def hills(p: np.ndarray) -> np.ndarray:
        # (steeper than the valleys between them: no turn makes one of the other)
        return bumps(p) + 0.8 * bumps(p) ** 2

    own, theirs = -hills(bent(points)), hills(points)
    with pytest.warns(UserWarning, match="sign turned"):
        wrong = lx.surface.register((points, faces), own, (points, faces), theirs, finest=3)
    assert wrong.ambiguity > 0.75
    with pytest.raises(ValueError, match="sign turned"):
        lx.surface.register((points, faces), own, (points, faces), theirs, finest=3, strict=True)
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
    assert np.isnan(done.agreement_rotated) and np.isnan(done.ambiguity)
    assert np.abs(done.sphere.points / 100 - points).max() < 2e-4


def test_freesurfers_own_files(sphere, tmp_path, monkeypatch):
    fs = pytest.importorskip("nibabel.freesurfer")
    points, faces = sphere
    own, theirs = bumps(bent(points)), bumps(points)
    fs.write_geometry(tmp_path / "lh.sphere", points * 100.0, faces)
    fs.write_morph_data(tmp_path / "lh.sulc", -own)
    person = lx.surface.read_surface(tmp_path / "lh.sphere")
    assert person.structure == "CortexLeft" and np.array_equal(person.faces, faces)
    assert np.array_equal(person.points, (points * 100.0).astype(np.float32).astype(float))
    values = lx.surface.read_map(tmp_path / "lh.sulc")
    assert np.array_equal(values, (-own).astype(np.float32).astype(float))
    straight = lx.surface.register(person, -values, (points, faces), theirs, finest=3).sphere.points
    # against a standard given as files the sign is the user's to say
    done = lx.surface.register(
        tmp_path / "lh.sphere", tmp_path / "lh.sulc", (points, faces), theirs, finest=3, invert=True
    )
    assert np.array_equal(done.sphere.points, straight)
    # a named standard turns FreeSurfer's own file by itself, asked or not
    monkeypatch.setattr(
        "larmorx.surface.registration._standard",
        lambda name, half, person: (lx.surface.Surface(points, faces, "CortexLeft"), [theirs]),
    )
    for more in ({}, {"invert": True}):
        done = lx.surface.register(
            tmp_path / "lh.sphere", tmp_path / "lh.sulc", reference="fsLR", finest=3, **more
        )
        assert np.array_equal(done.sphere.points, straight)


def test_a_named_standard(sphere, tmp_path, monkeypatch):
    points, faces = sphere
    m = bumps(points)
    monkeypatch.setenv("LARMORX_DATA_DIR", str(tmp_path / "data"))
    folder, files = _core.surface_standard_files("fsLR")
    assert Path(folder) == tmp_path / "data" / "fsLR-164k"
    assert len(files) == 4 and all(u.endswith(n) for n, u, _, _ in files)
    fetched = []

    def fetch(what, into, wanted, *, say=None):
        fetched.append((what, Path(into), list(wanted)))

    monkeypatch.setattr("larmorx._fetch.fetch", fetch)
    left = lx.surface.Surface(points, faces, "CortexLeft")
    # (nothing arrives here, so the file it needs is named)
    with pytest.raises(
        ValueError, match=r"fsaverage\.L_LR\.spherical_std\.164k_fs_LR\.surf\.gii is not in"
    ):
        lx.surface.register(left, m, reference="fsLR")
    assert fetched == [("the fsLR standard sphere and its sulcal depth", folder, files)]
    with pytest.raises(ValueError, match="says it is CortexLeft, not CortexRight"):
        lx.surface.register(left, m, reference="fsLR", hemisphere="R")
    with pytest.raises(ValueError, match="does not say which half"):
        lx.surface.register((points, faces), m, reference="fsLR")
    with pytest.raises(ValueError, match=r"fsaverage\.R_LR"):
        lx.surface.register((points, faces), m, reference="fsLR", hemisphere="rh")
    with pytest.raises(ValueError, match='hemisphere is "L" or "R"'):
        lx.surface.register((points, faces), m, reference="fsLR", hemisphere="both")
    with pytest.raises(ValueError, match="no standard is named"):
        lx.surface.register(left, m, reference="fsaverage")
    for wrong in ({}, {"reference": "fsLR", "reference_sphere": left, "reference_maps": m}):
        with pytest.raises(ValueError, match="give reference, or reference_sphere"):
            lx.surface.register(left, m, **wrong)
    # the console script fetches before the command runs
    argv = ["larmorx", "surface", "register", "--sphere", "lh.sphere", "--map", "lh.sulc"]
    what, into, needed = _core.cli_data_needed([*argv, "--reference", "fsLR", "--out", "o"])
    assert (Path(into), needed) == (Path(folder), files) and "fsLR" in what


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
    with pytest.raises(ValueError, match="finest is a whole number from 3 to 7, not 9"):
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
    with pytest.raises(ValueError, match="n_threads is 0"):
        call(*good, n_threads=-1)
    # a map that says nothing, and surfaces that are no sphere
    with pytest.raises(ValueError, match="map 1 says nothing"):
        call((points, faces), np.ones(len(m)), (points, faces), m)
    with pytest.raises(ValueError, match="the reference's sphere: map 1 says nothing"):
        call((points, faces), m, (points, faces), np.ones(len(m)))
    with pytest.raises(ValueError, match="one of them is more than 0"):
        call(*good, importance=[0.0])
    with pytest.raises(ValueError, match="not a sphere around the origin"):
        call((points * [60.0, 80.0, 50.0], faces), m, (points, faces), m)
    with pytest.raises(ValueError, match="triangles face inwards"):
        call((points, faces[:, ::-1]), m, (points, faces), m)
    with pytest.raises(ValueError, match="the reference's sphere: not a closed surface"):
        call((points, faces), m, (points, faces[:-3]), m)


def test_a_lesions_mask_becomes_a_weight(sphere, tmp_path):
    nib = pytest.importorskip("nibabel")
    points, faces = sphere
    white, pial = points * 60.0, points * 63.0
    # the lesion: voxels of 2 mm above z = 40 mm, in an image whose middle lies elsewhere
    middle = np.array([5.0, -10.0, 20.0])
    affine = np.diag([2.0, 2.0, 2.0, 1.0])
    affine[:3, 3] = middle - 70.0
    k = np.arange(71)
    data = np.zeros((71, 71, 71), np.uint8)
    data[:, :, k * 2.0 - 70.0 > 40.0] = 3
    nib.save(nib.Nifti1Image(data, affine), tmp_path / "lesion mask.nii.gz")
    mask = tmp_path / "lesion mask.nii.gz"
    there = [lx.surface.Surface(p + middle, faces) for p in (white, pial)]
    bare = lx.surface.lesion_weight(mask, *there, margin=0)
    assert set(np.unique(bare)) == {0.0, 1.0}
    assert (bare[pial[:, 2] > 42.0] == 0).all() and (bare[pial[:, 2] < 38.0] == 1).all()
    wide = lx.surface.lesion_weight((data, affine), *there, margin=12.0, n_threads=3)
    assert (wide <= bare).all() and (wide == 0).sum() > (bare == 0).sum()
    assert np.array_equal(lx.surface.lesion_weight(mask, *there), bare)
    # a voxel that is not a number is not the lesion, in an array and in a file
    empty = np.where(data == 0, np.nan, data).astype(np.float32)
    nib.save(nib.Nifti1Image(empty, affine), tmp_path / "nan.nii.gz")
    for odd in ((empty, affine), tmp_path / "nan.nii.gz"):
        assert np.array_equal(lx.surface.lesion_weight(odd, *there), bare)
    with pytest.raises(ValueError, match="complex numbers are no mask"):
        lx.surface.lesion_weight((data + 1j, affine), *there)
    # FreeSurfer's own files count from the middle of their volume and say where it lies
    geometry = {
        "head": [2, 0, 20],
        "valid": "1  # volume info valid",
        "filename": "../mri/orig.mgz",
        "volume": [256, 256, 256],
        "voxelsize": [1.0, 1.0, 1.0],
        "xras": [-1.0, 0.0, 0.0],
        "yras": [0.0, 0.0, -1.0],
        "zras": [0.0, 1.0, 0.0],
        "cras": list(middle),
    }
    for name, p in (("lh.white", white), ("lh.pial", pial)):
        nib.freesurfer.write_geometry(tmp_path / name, p, faces, volume_info=geometry)
    files = [tmp_path / "lh.white", str(tmp_path / "lh.pial")]
    assert np.array_equal(lx.surface.lesion_weight(mask, *files, margin=0), bare)
    # the command line hides the same places
    lx.surface.Surface(points * 100.0, faces, "CortexLeft").save_sphere(tmp_path / "s.surf.gii")
    fs = nib.freesurfer
    fs.write_morph_data(tmp_path / "own.map", bumps(bent(points)))
    fs.write_morph_data(tmp_path / "theirs.map", bumps(points))
    argv = ["larmorx", "surface", "register", "--sphere", str(tmp_path / "s.surf.gii")]
    argv += ["--map", str(tmp_path / "own.map"), "--reference-map", str(tmp_path / "theirs.map")]
    argv += ["--reference-sphere", str(tmp_path / "s.surf.gii"), "--finest", "3"]
    argv += ["--out", str(tmp_path / "o.surf.gii"), "--lesion", str(mask), "--lesion-margin=0"]
    argv += ["--white", str(files[0]), "--pial", files[1]]
    code, printed, err = _core.cli_main(argv)
    assert (code, err) == (0, "")
    assert f"left out for the lesion:        {int((bare == 0).sum())} of 642 vertices" in printed
    own, theirs = (lx.surface.read_map(tmp_path / f"{n}.map") for n in ("own", "theirs"))
    s = lx.surface.read_surface(tmp_path / "s.surf.gii")
    done = lx.surface.register(s, own, s, theirs, weight=bare, finest=3)
    moved = lx.surface.read_surface(tmp_path / "o.surf.gii").points
    assert np.array_equal(moved, done.sphere.points.astype(np.float32).astype(float))
    with pytest.raises(ValueError, match="every voxel is 0"):
        lx.surface.lesion_weight((data * 0, affine), *there)
    with pytest.raises(ValueError, match="more than one volume"):
        lx.surface.lesion_weight((np.stack([data, data], -1), affine), *there)
    lx.surface.Surface(points, faces).save_sphere(tmp_path / "x.surf.gii")
    fs.write_geometry(tmp_path / "lh.bare", white, faces)
    with pytest.raises(OSError, match="where in the scanner"):
        lx.surface.lesion_weight(mask, tmp_path / "lh.bare", there[1])
