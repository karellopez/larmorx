# SPDX-License-Identifier: Apache-2.0
"""``lx.ants.apply_transforms`` beyond 3D scalar images and series: ``image_type`` and ``dimension``.

The results themselves are compared with ANTs' in the ``ants-apply-transforms`` parity suite; here,
that the Python call gives the command line's files, and properties that need no original program.
"""

from __future__ import annotations

import numpy as np
import pytest

import larmorx as lx
from larmorx import _core
from larmorx.io.nifti import NiftiHeader

SHAPE = (9, 8, 7)
AFFINE = np.array([[1.2, -1.2, 0, -4], [1.6, 0.9, 0, -7], [0, 0, 2.0, -6], [0, 0, 0, 1]])
REFERENCE = np.diag([1.5, 1.7, 1.9, 1.0])
REFERENCE[:3, 3] = [-5, -5, -6]
VECTOR, TENSOR = 1007, 1005


def _header(data, affine, intent):
    fields = _core.nifti_header_for_image(list(data.shape), data.dtype.name, affine)
    return NiftiHeader.from_dict(fields).replace(intent_code=intent)


def _vectors(rng, shape=SHAPE, n=3, affine=AFFINE):
    data = rng.normal(0, 2, (*shape, *(1,) * (4 - len(shape)), n)).astype(np.float32)
    return lx.Image(data, affine, _header(data, affine, VECTOR))


def _tensors(rng):
    a = rng.normal(size=(*SHAPE, 3, 3))
    m = np.einsum("...ij,...kj->...ik", a, a) * 1e-3 + np.eye(3) * 2e-4
    lower = [m[..., i, j] for i, j in ((0, 0), (1, 0), (1, 1), (2, 0), (2, 1), (2, 2))]
    data = np.stack(lower, -1)[..., np.newaxis, :].astype(np.float32)
    return lx.Image(data, AFFINE, _header(data, AFFINE, TENSOR))


def _reference(shape=(8, 7, 6), affine=REFERENCE):
    return lx.Image(np.zeros(shape, np.uint8), affine)


def _rotation(angles, name="Euler3DTransform_double_3_3"):
    return lx.transforms.ItkTransform(name, np.array([*angles, 0.5, -1.0, 0.25]), np.zeros(4))


def _matrices(image):
    d = np.asarray(image.data)[..., 0, :].astype(np.float64)
    m = np.zeros((*d.shape[:-1], 3, 3))
    for k, (i, j) in enumerate(((0, 0), (1, 0), (1, 1), (2, 0), (2, 1), (2, 2))):
        m[..., i, j] = m[..., j, i] = d[..., k]
    return m


def _cli(*args):
    from larmorx.cli import run

    assert run(["larmorx", "ants", "antsApplyTransforms", *map(str, args)]) == 0


@pytest.mark.parametrize(
    ("image_type", "intent"),
    [("vector", VECTOR), ("physical-vector", VECTOR), ("tensor", TENSOR), ("multichannel", VECTOR)],
)
def test_the_python_call_gives_the_command_lines_file(tmp_path, image_type, intent):
    rng = np.random.default_rng(1)
    image = _tensors(rng) if image_type == "tensor" else _vectors(rng)
    chain = [_rotation([0.3, -0.2, 0.5])]
    lx.save(image, tmp_path / "in.nii")
    lx.save(_reference(), tmp_path / "ref.nii")
    lx.transforms.write(tmp_path / "t.txt", chain)
    _cli("-d", 3, "-e", image_type, "-i", tmp_path / "in.nii", "-r", tmp_path / "ref.nii",
         "-t", tmp_path / "t.txt", "-o", tmp_path / "out.nii")  # fmt: skip
    expected = lx.load(tmp_path / "out.nii")
    for source in (tmp_path / "in.nii", image):
        out = lx.ants.apply_transforms(
            source, tmp_path / "ref.nii", tmp_path / "t.txt", image_type=image_type
        )
        assert out.shape == expected.shape == (8, 7, 6, 1, image.shape[-1])
        assert out.header is not None and out.header.intent_code == intent
        if source is image:
            # In memory the affine is in double precision; a NIfTI file holds it in single.
            atol = 1e-5 * float(np.abs(expected.data).max())
            assert np.allclose(out.data, expected.data, rtol=0, atol=atol)
        else:
            assert np.array_equal(out.data, expected.data)
    # What it returns can be saved and read again as the same kind of image.
    out.save(tmp_path / "again.nii")
    lx.save((np.zeros((8, 7, 6), np.uint8), out.affine), tmp_path / "grid.nii")
    again = lx.ants.apply_transforms(
        tmp_path / "again.nii", tmp_path / "grid.nii", image_type=image_type
    )
    assert np.allclose(again.data, out.data, atol=1e-5 * float(np.abs(out.data).max()))


def test_components_along_the_last_axis():
    rng = np.random.default_rng(2)
    v = _vectors(rng)
    five = lx.ants.apply_transforms(v, _reference(), image_type="multichannel")
    four = lx.ants.apply_transforms(
        (v.data[..., 0, :], AFFINE), _reference(), image_type="multichannel"
    )
    assert np.array_equal(five.data, four.data)
    # Each channel is the scalar image of that channel.
    for c in range(3):
        one = lx.ants.apply_transforms((v.data[..., 0, c], AFFINE), _reference())
        assert np.array_equal(one.data, five.data[..., 0, c])


def test_a_chain_turns_vectors_and_tensors_as_its_collapsed_transform():
    """Two rotations that do not commute (ANTS-187, ITK-120)."""
    rng = np.random.default_rng(3)
    chain = [_rotation([0.3, -0.2, 0.5]), _rotation([-0.4, 0.6, 0.1])]
    both = lx.ants.combine_transforms(chain, output="linear")
    for image, kind, defect in (
        (_vectors(rng), "physical-vector", "ANTS-187"),
        (_tensors(rng), "tensor", "ITK-120"),
    ):
        options = {"image_type": kind, "interpolation": "nearest"}
        one = lx.ants.apply_transforms(image, _reference(), both, **options)
        with pytest.warns(lx.UpstreamDefectWarning, match=defect):
            two = lx.ants.apply_transforms(image, _reference(), chain, **options)
        with pytest.warns(lx.UpstreamDefectWarning, match=defect):
            ants = lx.ants.apply_transforms(
                image, _reference(), chain, upstream_defects="reproduce", **options
            )
        scale = float(np.abs(one.data).max())
        assert np.abs(one.data - two.data).max() < 1e-12 * scale
        assert np.abs(one.data - ants.data).max() > 0.1 * scale


def test_tensors_keep_their_eigenvalues_and_the_background():
    rng = np.random.default_rng(4)
    image = _tensors(rng)
    out = lx.ants.apply_transforms(
        image, image, [_rotation([0.1, 0.05, -0.1])], image_type="tensor",
        interpolation="nearest", default_value=7e-4,
    )  # fmt: skip
    values = np.linalg.eigvalsh(_matrices(out))
    stored = np.sort(np.linalg.eigvalsh(_matrices(image)).reshape(-1, 3), axis=0)
    outside = np.allclose(values[0, 0, 0], 7e-4, rtol=1e-9) or values[0, 0, 0].min() > 0
    assert outside
    background = np.all(np.isclose(values, 7e-4, rtol=1e-9), axis=-1)
    assert background.any() and not background.all()
    inside = values[~background]
    assert inside.min() > 0 and inside.max() <= stored.max() * (1 + 1e-6)


def test_two_and_four_dimensions():
    rng = np.random.default_rng(5)
    flat = np.diag([1.5, 1.2, 1.0, 1.0])
    plane = (rng.uniform(0, 100, (12, 10)).astype(np.float32), flat)
    same = lx.ants.apply_transforms(plane, plane, dimension=2)
    assert same.shape == (12, 10) and np.allclose(same.data, plane[0], rtol=1e-12)
    shift = lx.transforms.ItkTransform(
        "TranslationTransform_double_2_2", np.array([1.5, 0.0]), np.zeros(0)
    )
    moved = lx.ants.apply_transforms(plane, plane, [shift], dimension=2, interpolation="nearest")
    # LPS +1.5 mm is one voxel along the first axis, which runs to the right.
    assert np.array_equal(moved.data[1:], plane[0][:-1])
    assert not moved.data[0].any()
    back = lx.ants.apply_transforms(moved, plane, [shift], invert=[True], dimension=2)
    assert np.allclose(back.data[:-1], plane[0][:-1], rtol=1e-12)
    # A series of planes along the third axis, volume by volume.
    series = rng.uniform(0, 100, (12, 10, 4)).astype(np.float32)
    out = lx.ants.apply_transforms((series, flat), plane, [shift], dimension=2, time_series=True)
    for k in range(4):
        one = lx.ants.apply_transforms((series[..., k], flat), plane, [shift], dimension=2)
        assert np.array_equal(out.data[..., k], one.data)
    # A 4D image as one image: half-way between two volumes.
    bold = rng.uniform(0, 100, (6, 5, 4, 3)).astype(np.float32)
    later = lx.transforms.ItkTransform(
        "TranslationTransform_double_4_4", np.array([0.0, 0.0, 0.0, 0.5]), np.zeros(0)
    )
    image = (bold, np.eye(4))
    half = lx.ants.apply_transforms(image, image, [later], dimension=4)
    assert half.shape == bold.shape
    assert np.allclose(half.data[..., 0], (bold[..., 0].astype(float) + bold[..., 1]) / 2)


def test_every_sub_brick_of_a_five_dimensional_image():
    rng = np.random.default_rng(6)
    data = rng.uniform(0, 100, (*SHAPE, 2, 3)).astype(np.float32)
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-188"):
        out = lx.ants.apply_transforms((data, AFFINE), _reference(), image_type="five-dimensional")
    assert out.shape == (8, 7, 6, 2, 3)
    for t in range(2):
        for k in range(3):
            one = lx.ants.apply_transforms((data[..., t, k], AFFINE), _reference())
            assert np.array_equal(out.data[..., t, k], one.data)


def test_the_result_does_not_depend_on_the_threads():
    rng = np.random.default_rng(7)
    chain = [_rotation([0.3, -0.2, 0.5]), _rotation([-0.4, 0.6, 0.1])]
    for image, kind in ((_vectors(rng), "vector"), (_tensors(rng), "tensor")):
        outs = [
            lx.ants.apply_transforms(
                image, _reference((21, 19, 17)), chain, image_type=kind, n_threads=n,
                upstream_defects="reproduce",
            )
            for n in (1, 3)
        ]  # fmt: skip
        assert outs[0].data.tobytes() == outs[1].data.tobytes()


def test_what_is_refused():
    rng = np.random.default_rng(8)
    scalar = (rng.uniform(size=SHAPE).astype(np.float32), AFFINE)
    v = _vectors(rng)
    with pytest.raises(ValueError, match="image_type must be one of"):
        lx.ants.apply_transforms(scalar, scalar, image_type="gradient")
    with pytest.raises(ValueError, match="dimension must be 2, 3 or 4"):
        lx.ants.apply_transforms(scalar, scalar, dimension=5)
    with pytest.raises(ValueError, match="contradicts"):
        lx.ants.apply_transforms(scalar, scalar, image_type="vector", time_series=True)
    with pytest.raises(ValueError, match="not implemented for 2-D tensor"):
        lx.ants.apply_transforms(v, _reference(), image_type="tensor", dimension=2)
    with pytest.raises(ValueError, match="not what -e vector reads"):
        lx.ants.apply_transforms(_vectors(rng, n=5), _reference(), image_type="vector")
