# SPDX-License-Identifier: Apache-2.0
"""``lx.ants`` image programs (ImageMath, ThresholdImage, MultiplyImages): behaviour that does
not need ANTs (parity with ANTs is in ``tests/parity`` and ``validation/``)."""

from __future__ import annotations

import contextlib
import io

import numpy as np
import pytest

import larmorx as lx
from larmorx.cli import run as cli_run

AFFINE = np.diag([2.0, 2.0, 3.0, 1.0])


def image(data, affine=AFFINE):
    return lx.Image(np.asfortranarray(np.asarray(data, dtype=np.float32)), affine)


def ramp(shape=(6, 5, 4)):
    i, j, k = np.meshgrid(*(np.arange(n, dtype=np.float32) for n in shape), indexing="ij")
    return image(1.0 + 2.0 * i - 0.5 * j + 3.0 * k)


def run(argv):
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = cli_run(["larmorx", "ants", *argv])
    return code, out.getvalue(), err.getvalue()


# --- ThresholdImage -----------------------------------------------------------------------------


def test_threshold_is_inclusive_float32_and_keeps_geometry():
    img = image([[[0.0, 0.5, 0.75, 1.0, 1.5]]])
    out = lx.ants.threshold_image(img, 0.5, 1.0)
    assert out.data.dtype == np.float32
    np.testing.assert_array_equal(out.data.ravel(), [0, 1, 1, 1, 0])
    np.testing.assert_array_equal(out.affine, AFFINE)
    out = lx.ants.threshold_image(img, 0.5, 1.0, inside=7, outside=-2)
    np.testing.assert_array_equal(out.data.ravel(), [-2, 7, 7, 7, -2])
    with pytest.raises(ValueError, match="Lower threshold cannot be greater"):
        lx.ants.threshold_image(img, 2.0, 1.0)


def test_otsu_labels_and_mask():
    rng = np.random.default_rng(0)
    data = np.concatenate([rng.normal(10, 1, 500), rng.normal(50, 2, 500)]).reshape(10, 10, 10)
    r = lx.ants.otsu_threshold(image(data), 1)
    # Every threshold between the clusters ties; the first (lowest) bin wins.
    assert len(r.thresholds) == 1 and 12 < r.thresholds[0] < 46
    assert set(np.unique(r.image.data)) == {0.0, 1.0}
    mask = (np.arange(1000).reshape(10, 10, 10) % 2).astype(np.int16)
    r = lx.ants.otsu_threshold(image(data), 1, mask=mask)
    assert set(np.unique(r.image.data[mask == 1])) <= {1.0, 2.0}
    assert not r.image.data[mask == 0].any()
    with pytest.raises(ValueError, match="thresholds"):
        lx.ants.otsu_threshold(image(data), 0)


# --- ImageMath ----------------------------------------------------------------------------------


def test_generic_image_math_equals_the_typed_functions():
    img = ramp()
    for op, operand in [("m", 2.5), ("+", 1), ("abs", None), ("exp", 0.01)]:
        operands = [] if operand is None else [operand]
        generic = lx.ants.image_math(op, img, *operands)
        typed = lx.ants.image_arithmetic(img, op, 1.0 if operand is None else operand)
        np.testing.assert_array_equal(generic.data, typed.data, err_msg=op)
        np.testing.assert_allclose(generic.affine, img.affine, atol=1e-12)
    t1 = lx.ants.image_math("TruncateImageIntensity", img, 0.05, 0.95, 32)
    t2 = lx.ants.truncate_image_intensity(img, 0.05, 0.95, 32)
    np.testing.assert_array_equal(t1.data, t2.data)


def test_division_where_the_divisor_is_not_positive():
    a = image([[[6.0, 8.0, 10.0, 12.0]]])
    b = image([[[2.0, 0.0, -1.0, 4.0]]])
    # ANTS-08 corrected: divided wherever the divisor is not 0, 0 where it is.
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-08"):
        out = lx.ants.image_arithmetic(a, "divide", b)
    np.testing.assert_array_equal(out.data.ravel(), [3, 0, -10, 3])
    # ANTs keeps the previous voxel's value.
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-08"):
        out = lx.ants.image_arithmetic(a, "divide", b, upstream_defects="reproduce")
    np.testing.assert_array_equal(out.data.ravel(), [3, 3, 3, 3])


def test_add_to_zero_and_running_total():
    a = image([[[0.0, 1.0, 0.0, 2.0]]])
    b = image([[[5.0, 5.0, 5.0, 5.0]]])
    np.testing.assert_array_equal(lx.ants.add_to_zero(a, b).data.ravel(), [5, 1, 5, 2])
    # ANTS-09: the total in every voxel; ANTs writes the running sum.
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-09"):
        total = lx.ants.image_arithmetic(a, "total", 1.0)
    np.testing.assert_array_equal(total.data.ravel(), [3, 3, 3, 3])
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-09"):
        total = lx.ants.image_arithmetic(a, "total", 1.0, upstream_defects="reproduce")
    np.testing.assert_array_equal(total.data.ravel(), [0, 1, 1, 3])


def test_truncation_normalize_rescale():
    data = np.arange(1, 1001, dtype=np.float32).reshape(10, 10, 10)
    out = lx.ants.truncate_image_intensity(image(data), 0.01, 0.99, 100)
    assert out.data.min() > 1 and out.data.max() < 1000
    assert lx.ants.normalize_image(image(data)).data.max() == 1.0
    np.testing.assert_allclose(
        lx.ants.normalize_image(image(data), by_mean=True).data.mean(), 1.0, rtol=1e-5
    )
    r = lx.ants.rescale_image(image(data), -1, 1)
    assert (r.data.min(), r.data.max()) == (-1.0, 1.0)


def test_multiply_images():
    img = ramp()
    np.testing.assert_array_equal(lx.ants.multiply_images(img, 2).data, img.data * 2)
    np.testing.assert_array_equal(lx.ants.multiply_images(img, img).data, img.data * img.data)
    with pytest.raises(FileNotFoundError):
        lx.ants.multiply_images(img, "does-not-exist.nii.gz")


def test_operations_and_errors():
    ops = lx.ants.image_math_operations()
    assert {"m", "addtozero", "TruncateImageIntensity", "Normalize"} <= set(ops)
    with pytest.raises(lx.ants.ImageMathError, match="not found"):
        lx.ants.image_math("Bogus", ramp())
    assert len(ops) == len(set(ops))


# --- Gaussian group -----------------------------------------------------------------------------


def textured(shape=(9, 8, 7), affine=AFFINE, seed=0):
    rng = np.random.default_rng(seed)
    return image(rng.uniform(0, 100, shape), affine)


def test_typed_gaussian_functions_equal_image_math():
    img = textured()
    pairs = [
        # larmorx reads Laplacian's normalize flag from its own argument (ANTS-16).
        (lx.ants.laplacian(img, 1.5, normalize=True), ("Laplacian", 1.5, 1)),
        (lx.ants.laplacian(img, 0.8), ("Laplacian", 0.8)),
        (lx.ants.gradient_magnitude(img, 1.2), ("Grad", 1.2)),
        (lx.ants.gradient_magnitude(img, 2.0, normalize=True), ("Grad", 2.0, 1)),
        (lx.ants.discrete_gaussian(img, 1.5), ("G", 1.5)),
        (lx.ants.discrete_gaussian(img, [1.0, 2.0, 0.5]), ("G", "1x2x0.5")),
        (lx.ants.unsharp_mask(img, 0.7, 1.5, 2.0), ("UnsharpMask", 0.7, 1.5, 2.0)),
    ]
    for typed, (op, *operands) in pairs:
        generic = lx.ants.image_math(op, img, *operands)
        np.testing.assert_array_equal(typed.data, generic.data, err_msg=op)
        assert typed.data.dtype == np.float32
    lap = lx.ants.laplacian(img, 1.5, normalize=True).data
    assert (lap.min(), lap.max()) == (0.0, 1.0)
    # ANTs reads the flag from the sigma's argument: stoi("1.5") is 1, so it normalizes.
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-16"):
        ants = lx.ants.image_math("Laplacian", img, 1.5, 0, upstream_defects="reproduce")
    np.testing.assert_array_equal(ants.data, lap)


def test_smooth_image_modes_threads_and_dimensions():
    img = textured()
    a = lx.ants.smooth_image(img, 1.0, n_threads=1)
    b = lx.ants.smooth_image(img, [1.0, 1.0, 1.0], n_threads=4)
    np.testing.assert_array_equal(a.data, b.data)
    assert np.abs(a.data - img.data).max() > 1  # it smooths
    # One voxel is 2 × 2 × 3 mm.
    physical = lx.ants.smooth_image(img, [2.0, 2.0, 3.0], sigma_in_physical_units=True)
    np.testing.assert_allclose(physical.data, a.data, atol=1e-4)
    med = lx.ants.smooth_image(img, 1, median=True)
    assert set(np.unique(med.data)) <= set(np.unique(img.data))
    # 2D and 4D are filtered in their own dimensions; a 4D image along time too.
    two = lx.ants.smooth_image(image(img.data[:, :, 0]), 1.0)
    assert two.shape == (9, 8)
    series = image(np.random.default_rng(1).uniform(0, 1, (6, 5, 4, 8)))
    four = lx.ants.smooth_image(series, 1.0)
    assert four.shape == series.shape
    assert not np.allclose(
        four.data[..., 0], lx.ants.smooth_image(image(series.data[..., 0]), 1).data
    )
    with pytest.raises(ValueError, match="sigmas"):
        lx.ants.smooth_image(img, [1.0, 2.0])
    with pytest.raises(ValueError, match="less than 4"):
        lx.ants.smooth_image(image(np.ones((9, 8, 3))), 1.0)


def test_resample_image_by_spacing_grid_and_command_line(tmp_path):
    img = textured((10, 9, 8))
    out = lx.ants.resample_image_by_spacing(img, [4.0, 4.0, 3.0])
    assert out.shape == (5, 4, 8)
    np.testing.assert_allclose(out.affine[:3, :3], np.diag([4.0, 4.0, 3.0]), atol=1e-12)
    np.testing.assert_allclose(out.affine[:3, 3], img.affine[:3, 3], atol=1e-12)
    src, dst = tmp_path / "in.nii.gz", tmp_path / "out.nii.gz"
    lx.save(img, src)
    code, stdout, _ = run(["ResampleImageBySpacing", "3", str(src), str(dst), "4", "4", "3"])
    assert code == 0 and " output size [5, 4, 8]" in stdout
    np.testing.assert_array_equal(lx.load(dst).data, out.data)
    from_path = lx.ants.resample_image_by_spacing(src, [4.0, 4.0, 3.0], n_threads=3)
    np.testing.assert_array_equal(from_path.data, out.data)
    nn = lx.ants.resample_image_by_spacing(img, [1.0, 1.0, 3.0], smooth=False, nearest=True)
    assert nn.shape == (20, 18, 8)
    # The voxels beyond the input are 0 (ANTS-32; ANTs gives them the value at (1, 1, 1)).
    assert set(np.unique(nn.data)) <= set(np.unique(img.data)) | {0.0}
    ants = lx.ants.resample_image_by_spacing(
        img, [1.0, 1.0, 3.0], smooth=False, nearest=True, upstream_defects="reproduce"
    )
    assert set(np.unique(ants.data)) <= set(np.unique(img.data))
    code, _, _ = run(["SmoothImage", "3", str(src), "1.5", str(dst)])
    assert code == 0
    np.testing.assert_array_equal(lx.load(dst).data, lx.ants.smooth_image(src, 1.5).data)


def test_resample_image_types_interpolators_and_command_line(tmp_path):
    img = textured((10, 9, 8))
    src, dst = tmp_path / "in.nii.gz", tmp_path / "out.nii.gz"
    lx.save(img, src)
    out = lx.ants.resample_image(img, 1.5)
    assert out.shape == (13, 12, 16) and out.data.dtype == np.float32
    np.testing.assert_allclose(np.diag(out.affine)[:3], [1.5, 1.5, 1.5], atol=1e-12)
    for args, kw in [
        (["1.5"], {}),
        (["1.5", "0", "1"], {"interpolation": "nearest"}),
        # The pixel type after the B-spline order (ANTS-30: ANTs reads both from argument 7).
        (
            ["0.8", "0", "4", "5", "5"],
            {"interpolation": "bspline", "order": 5, "pixel_type": "uint"},
        ),
        (["1.2", "0", "3"], {"interpolation": "sinc"}),
        (["2", "0", "2"], {"interpolation": "gaussian"}),
        (["20x18x16", "1"], {"size": [20, 18, 16]}),
        (["1", "0", "0", "2"], {"pixel_type": "short"}),
    ]:
        code, _, err = run(["ResampleImage", "3", str(src), str(dst), *args])
        assert code == 0, err
        spacing = None if "size" in kw else float(args[0])
        typed = lx.ants.resample_image(src, spacing, **kw)
        written = lx.load(dst)
        assert written.data.dtype == typed.data.dtype, args
        np.testing.assert_array_equal(written.data, typed.data, err_msg=str(args))
    by_size = lx.ants.resample_image(img, size=[19, 17, 15])
    np.testing.assert_allclose(np.diag(by_size.affine)[:3], [1.0, 1.0, 1.5], atol=1e-12)
    two = lx.ants.resample_image(image(img.data[:, :, 0]), 0.5, interpolation="nearest")
    assert two.shape == (40, 36)
    with pytest.raises(ValueError, match="3D"):
        lx.ants.resample_image(image(img.data[:, :, 0]), 0.5, interpolation="bspline")
    with pytest.raises(ValueError, match="either"):
        lx.ants.resample_image(img)
    code, stdout, _ = run(["ResampleImage", "3", str(src), str(dst), "1", "0", "0", "9"])
    assert (code, stdout) == (1, "Unsupported pixel type\n")


# --- Morphology group ---------------------------------------------------------------------------


def cube_mask(shape=(11, 11, 11)):
    d = np.zeros(shape, np.float32)
    d[2:9, 2:9, 2:9] = 1.0
    d[5, 5, 5] = 0.0  # a one-voxel hole
    d[0, 0, 0] = 1.0  # a one-voxel object
    return image(d)


def test_typed_morphology_equals_image_math():
    mask = cube_mask()
    img = textured((9, 8, 7))
    pairs = [
        (lx.ants.morphological_dilate(mask, 2), ("MD", mask, 2)),
        (lx.ants.morphological_erode(mask, 1), ("ME", mask, 1)),
        (lx.ants.morphological_open(mask, 1), ("MO", mask, 1)),
        (lx.ants.morphological_close(mask, 1), ("MC", mask, 1)),
        (lx.ants.morphological_dilate(mask, 1, value=0.0), ("MD", mask, 1, 0)),
        (lx.ants.grayscale_dilate(img, 2), ("GD", img, 2)),
        (lx.ants.grayscale_erode(img, 1), ("GE", img, 1)),
        (lx.ants.grayscale_open(img, 1), ("GO", img, 1)),
        (lx.ants.grayscale_close(img, 2), ("GC", img, 2)),
        (lx.ants.fill_holes(mask), ("FillHoles", mask, 2)),
        (lx.ants.fill_holes(mask, 0.5), ("FillHoles", mask, 0.5)),
    ]
    for typed, (op, *operands) in pairs:
        generic = lx.ants.image_math(op, *operands)
        np.testing.assert_array_equal(typed.data, generic.data, err_msg=op)
        assert typed.data.dtype == np.float32
    # The ball of radius 1 in 3D is the 3 x 3 x 3 cube without its corners.
    point = np.zeros((5, 5, 5), np.float32)
    point[2, 2, 2] = 1
    assert lx.ants.morphological_dilate(image(point), 1).data.sum() == 19
    assert lx.ants.morphological_dilate(image(point[:, :, 2]), 1).data.sum() == 9
    closed = lx.ants.morphological_close(mask, 1).data
    assert closed[5, 5, 5] == 1 and lx.ants.fill_holes(mask).data[5, 5, 5] == 1
    assert lx.ants.morphological_open(mask, 1).data[0, 0, 0] == 0
    # ME's output is 0/1: the eroded foreground. ANTs keeps the voxels above 0.5 that are not
    # the foreground as 1 (ANTS-17).
    labels = mask.data * 2
    eroded = lx.ants.morphological_erode(image(labels), 1).data
    np.testing.assert_array_equal(eroded, np.zeros_like(eroded))
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-17"):
        ants = lx.ants.morphological_erode(image(labels), 1, upstream_defects="reproduce").data
    np.testing.assert_array_equal(ants, (labels > 0.5).astype(np.float32))
    for n in (1, 4):
        np.testing.assert_array_equal(
            lx.ants.grayscale_close(img, 2, n_threads=n).data, pairs[8][0].data
        )
    with pytest.raises(ValueError, match="radius"):
        lx.ants.morphological_dilate(mask, -1)
    with pytest.raises(ValueError, match="unknown operation"):
        lx.ants.morphology(mask, "XX")


def test_pad_image_moves_the_origin(tmp_path):
    img = textured((6, 5, 4))
    padded = lx.ants.pad_image(img, 3, value=-1)
    assert padded.shape == (12, 11, 10)
    np.testing.assert_array_equal(padded.data[3:9, 3:8, 3:7], img.data)
    assert (padded.data[:3] == -1).all()
    # Voxel (3, 3, 3) of the padded image is where voxel (0, 0, 0) was.
    np.testing.assert_allclose(padded.affine @ [3, 3, 3, 1], img.affine @ [0, 0, 0, 1])
    back = lx.ants.pad_image(padded, -3)
    np.testing.assert_array_equal(back.data, img.data)
    np.testing.assert_allclose(back.affine, img.affine)
    generic = lx.ants.image_math("PadImage", img, 3, -1)
    np.testing.assert_array_equal(generic.data, padded.data)
    np.testing.assert_allclose(generic.affine, padded.affine)
    src = tmp_path / "in.nii.gz"
    lx.save(img, src)
    # A fractional pad: 2 voxels on each side (ANTS-22; ANTs adds 2 before and 3 after).
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-22"):
        from_path = lx.ants.pad_image(src, 2.5)
    assert from_path.shape == (10, 9, 8)
    np.testing.assert_array_equal(from_path.data[2:8, 2:7, 2:6], img.data)
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-22"):
        ants = lx.ants.pad_image(src, 2.5, upstream_defects="reproduce")
    assert ants.shape == (11, 10, 9)
    np.testing.assert_array_equal(ants.data[2:8, 2:7, 2:6], img.data)
    np.testing.assert_allclose(ants.affine, from_path.affine)
    with pytest.raises(ValueError, match="voxels"):
        lx.ants.pad_image(img, -2)


# --- Components and distance maps ---------------------------------------------------------------


def test_typed_components_and_distances_equal_image_math():
    mask = cube_mask()
    img = textured((9, 8, 7))
    pairs = [
        (lx.ants.largest_component(mask), ("GetLargestComponent", mask)),
        (lx.ants.largest_component(mask, 0), ("GetLargestComponent", mask, 0)),
        (lx.ants.distance_map(mask), ("D", mask)),
        (lx.ants.maurer_distance(mask), ("MaurerDistance", mask)),
        (lx.ants.maurer_distance(image(2 * mask.data), 2), ("MaurerDistance", mask, 1)),
        (lx.ants.threshold_at_mean(img, 1.2), ("ThresholdAtMean", img, 1.2)),
        (lx.ants.extract_contours(mask), ("ExtractContours", mask)),
        (lx.ants.extract_contours(mask, False), ("ExtractContours", mask, 0)),
        (lx.ants.replace_voxel_value(img, 10, 50, -1), ("ReplaceVoxelValue", img, 10, 50, -1)),
    ]
    for typed, (op, *operands) in pairs:
        generic = lx.ants.image_math(op, *operands)
        np.testing.assert_array_equal(typed.data, generic.data, err_msg=op)
        assert typed.data.dtype == np.float32
    # The 343-voxel cube with its hole is the largest component; the corner voxel is not.
    largest = pairs[1][0].data
    assert largest[0, 0, 0] == 0 and largest[4, 4, 4] == 1 and largest[5, 5, 5] == 0
    # Nothing as large as 50 voxels: everything becomes 0 (ANTS-20; ANTs makes it all 1).
    point = np.zeros((6, 6, 6), np.float32)
    point[2, 2, 2] = 1
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-20"):
        assert (lx.ants.largest_component(image(point)).data == 0).all()
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-20"):
        ants = lx.ants.largest_component(image(point), upstream_defects="reproduce")
    assert (ants.data == 1).all()
    # Distances in millimetres (2 x 2 x 3 mm voxels); Maurer is negative inside.
    d = lx.ants.distance_map(image(point)).data
    assert d[2, 2, 2] == 0 and d[3, 2, 2] == 2 and d[2, 2, 3] == 3
    m = lx.ants.maurer_distance(cube_mask()).data
    assert np.signbit(m[2, 2, 2]) and m[2, 2, 2] == 0 and m[3, 3, 3] == -2 and m[1, 4, 4] == 2
    for n in (1, 3):
        np.testing.assert_array_equal(lx.ants.maurer_distance(cube_mask(), n_threads=n).data, m)
    with pytest.raises(ValueError, match="Lower threshold"):
        lx.ants.threshold_at_mean(img, 100)


# --- command lines ------------------------------------------------------------------------------


def test_command_lines_on_files(tmp_path):
    src = tmp_path / "in.nii.gz"
    lx.save(ramp(), src)
    out = tmp_path / "out.nii.gz"
    code, stdout, _ = run(["ImageMath", "3", str(out), "total", str(src), "1"])
    assert code == 0
    assert stdout.startswith("total: ")
    assert lx.load(out).data.dtype == np.float32
    code, _, _ = run(["ThresholdImage", "3", str(src), str(out), "10", "20"])
    assert code == 0
    assert set(np.unique(lx.load(out).data)) <= {0.0, 1.0}
    code, _, _ = run(["MultiplyImages", "3", str(src), "0.5", str(out)])
    assert code == 0
    np.testing.assert_array_equal(lx.load(out).data, ramp().data * 0.5)


def test_command_line_errors_follow_ants(tmp_path):
    code, stdout, _ = run(["ImageMath", "3", "o.nii.gz", "m"])
    assert code == 1 and "Usage: ImageMath" in stdout
    code, stdout, _ = run(["ImageMath", "--help"])
    assert code == 0
    code, stdout, _ = run(["ImageMath", "7", "o.nii.gz", "m", "a.nii.gz"])
    assert (code, stdout) == (1, " Dimension 7 is not supported \n")
    missing = str(tmp_path / "missing.nii.gz")
    code, _, err = run(["ImageMath", "3", str(tmp_path / "o.nii.gz"), "m", missing, "2"])
    assert code == 1 and "does not exist" in err
    code, stdout, _ = run(["ThresholdImage", "9", "a", "b", "1", "2"])
    assert (code, stdout) == (1, "Unsupported dimension\n")


# --- DenoiseImage --------------------------------------------------------------------------------


def noisy_phantom(seed=1, shape=(24, 18, 14)):
    """A bright blob with a gradient and Rician noise: (noisy image, clean values, the blob's
    core)."""
    rng = np.random.default_rng(seed)
    i, j, k = np.meshgrid(*(np.arange(n, dtype=np.float64) for n in shape), indexing="ij")
    r2 = ((i - 12) / 8) ** 2 + ((j - 9) / 6) ** 2 + ((k - 7) / 5) ** 2
    clean = np.where(r2 < 1, 200.0 + 3 * i, 20.0)
    noisy = np.abs(clean + rng.normal(0, 15, shape) + 1j * rng.normal(0, 15, shape))
    return image(noisy), clean, r2 < 0.7


def test_denoise_image_models_threads_and_noise():
    img, clean, core = noisy_phantom()
    r = lx.ants.denoise_image(img)
    assert r.denoised.data.dtype == np.float32 and r.denoised.data.shape == img.data.shape
    np.testing.assert_array_equal(r.denoised.affine, AFFINE)
    # The output is input - noise, in float.
    np.testing.assert_array_equal(r.denoised.data, img.data - r.noise.data)
    error = lambda d: float(np.std((np.asarray(d, np.float64) - clean)[core]))  # noqa: E731
    assert error(r.denoised.data) < 0.75 * error(img.data)
    # The result does not depend on the number of threads.
    r4 = lx.ants.denoise_image(img, n_threads=4)
    assert r4.denoised.data.tobytes() == r.denoised.data.tobytes()
    gaussian = lx.ants.denoise_image(img, "GAUSSIAN")
    assert gaussian.denoised.data.tobytes() != r.denoised.data.tobytes()
    # Per-axis radii equal the same radius given once.
    a = lx.ants.denoise_image(img, patch_radius=(1, 1, 1), search_radius=[2, 2, 2])
    assert a.denoised.data.tobytes() == r.denoised.data.tobytes()


def test_denoise_image_mask_shrink_and_errors(tmp_path):
    img, _, _ = noisy_phantom(2)
    mask = np.zeros(img.data.shape, np.uint8)
    mask[4:20, 3:15, 2:12] = 1
    masked = lx.ants.denoise_image(img, mask=lx.Image(mask, AFFINE))
    full = lx.ants.denoise_image(img)
    # Far from the mask (beyond the patch radius) the image is averaged with itself only: it
    # changes by rounding alone.
    far = np.ones(mask.shape, bool)
    far[2:22, 1:17, 0:14] = False
    np.testing.assert_allclose(masked.denoised.data[far], img.data[far], rtol=1e-5)
    # ANTS-44: just outside the mask, the voxels the patches reach get the corrected bias;
    # ANTs leaves them the raw noise estimate.
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-44"):
        ants = lx.ants.denoise_image(img, mask=lx.Image(mask, AFFINE), upstream_defects="reproduce")
    near = ~far & (mask == 0)
    assert (ants.denoised.data[near] != masked.denoised.data[near]).any()
    # (Inside the mask the two modes differ by ANTS-43 alone; far from it not at all.)
    np.testing.assert_array_equal(ants.denoised.data[far], masked.denoised.data[far])
    assert masked.denoised.data.tobytes() != full.denoised.data.tobytes()
    shrunk = lx.ants.denoise_image(img, shrink_factor=2)
    assert shrunk.denoised.data.shape == img.data.shape
    # With shrink 2 the mask must be on the shrunk grid.
    with pytest.raises(ValueError, match="grid"):
        lx.ants.denoise_image(img, mask=lx.Image(mask, AFFINE), shrink_factor=2)
    with pytest.raises(ValueError, match="noise_model"):
        lx.ants.denoise_image(img, "Poisson")
    with pytest.raises(ValueError, match="patch_radius"):
        lx.ants.denoise_image(img, patch_radius=(1, 1))


def test_denoise_image_command_line(tmp_path):
    img, _, _ = noisy_phantom(3)
    src, out, noise = tmp_path / "in.nii.gz", tmp_path / "out.nii.gz", tmp_path / "noise.nii.gz"
    lx.save(img, src)
    code, _, err = run(["DenoiseImage", "-i", str(src), "-n", "Rician", "-o", f"[{out},{noise}]"])
    assert code == 0, err
    r = lx.ants.denoise_image(src)
    assert lx.load(out).data.tobytes() == r.denoised.data.tobytes()
    assert lx.load(noise).data.tobytes() == r.noise.data.tobytes()
    code, _, _ = run(["DenoiseImage", "-d", "3", "-i", str(src), "-n", "Poisson", "-o", str(out)])
    assert code == 1
    code, _, _ = run(["DenoiseImage", "-d", "3", "-i", str(src), "-p", "1x1", "-o", str(out)])
    assert code == 1


def test_image_math_outputs():
    """The operations that write several images or text, or print (lx.ants.image_math_outputs)."""
    rng = np.random.default_rng(5)
    series = lx.Image(rng.uniform(0, 9, (6, 5, 4, 4)).astype(np.float32), np.eye(4))
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-184"):
        halves = lx.ants.image_math_outputs("SplitAlternatingTimeSeries", series, dimension=4)
    assert sorted(halves.images) == ["0", "1"]
    np.testing.assert_array_equal(halves.images["1"].data, series.data[..., 1::2])
    volume = lx.Image(series.data[..., 0], np.eye(4))
    axes = lx.ants.image_math_outputs("CoordinateComponentImages", volume)
    # LPS: the world's x and y turned round.
    np.testing.assert_array_equal(axes.images["1"].data[0, :, 0], -np.arange(5.0))
    same = lx.ants.image_math_outputs("PearsonCorrelation", volume, volume)
    assert (same.printed, same.images, same.text) == ("1\n", {}, "")
    ones = lx.Image(np.ones((2, 2), np.float32), np.eye(4))
    values = lx.ants.image_math_outputs("ConvertImageToFile", ones, ones, dimension=2)
    assert values.text == " 1 1 1 1\n"
    with pytest.raises(lx.ants.ImageMathError, match="image_math_outputs"):
        lx.ants.image_math("PearsonCorrelation", volume, volume)
    labels = [lx.Image(np.full((2, 2, 2), k, np.int16), np.eye(4)) for k in (1, 1, 2)]
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-169"):
        shares = lx.ants.image_math_outputs("AverageLabels", *labels).images
    np.testing.assert_allclose(shares["0001"].data, 2 / 3, rtol=1e-6)


def test_image_math_vectors_and_tensors():
    """Vectors, displacement fields and tensors keep their kind from one operation to the next."""
    rng = np.random.default_rng(17)
    affine = np.diag([2.0, 2.0, 2.0, 1.0])
    parts = [lx.Image(rng.normal(size=(6, 5, 4)).astype(np.float32), affine) for _ in range(3)]
    vectors = lx.ants.image_math("FuseNImagesIntoNDVectorField", *parts)
    # NIfTI's layout: the components on the fifth axis.
    assert vectors.data.shape == (6, 5, 4, 1, 3)
    np.testing.assert_array_equal(vectors.data[..., 0, 1], parts[1].data)
    twice = lx.ants.image_math("vm", vectors, 2)
    np.testing.assert_array_equal(twice.data, 2 * vectors.data)
    second = lx.ants.image_math("ExtractVectorComponent", twice, 2)
    np.testing.assert_array_equal(second.data, 2 * parts[2].data)

    values = rng.uniform(0.1, 1, (6, 5, 4, 6)) * (3e-3, 2e-4, 2e-4, 2e-3, 2e-4, 1e-3)
    upper = values.astype(np.float32)
    tensors = lx.ants.image_math("4DTensorTo3DTensor", lx.Image(upper, affine))
    mean = lx.ants.image_math("TensorMeanDiffusion", tensors)
    np.testing.assert_allclose(mean.data, upper[..., [0, 3, 5]].mean(-1), rtol=1e-6)
    xy = lx.ants.image_math("ExtractComponentFrom3DTensor", tensors, "xy")
    np.testing.assert_array_equal(xy.data, upper[..., 1])
    with pytest.raises(lx.ants.ImageMathError, match="ANTS-224"):
        lx.ants.image_math("TensorEigenvalue", tensors, 3)
    # Tensors are no vectors (ANTs takes their first values for a colour's).
    with pytest.raises(lx.ants.ImageMathError, match="ANTS-216"):
        lx.ants.image_math("vm", tensors, 2)


def test_image_math_transforms_and_several_tables():
    """A transform comes back as ITK's text, several tables by what is added to the name."""
    volume = ramp()
    text = lx.ants.image_math_outputs("ReflectionMatrix", volume, 0).text
    assert text.startswith("#Insight Transform File V1.0")
    line = next(x for x in text.splitlines() if x.startswith("Parameters:"))
    parameters = line.split()[1:]
    assert [float(x) for x in parameters[:9]] == [-1, 0, 0, 0, 1, 0, 0, 0, 1]

    rng = np.random.default_rng(23)
    mask = np.ones((5, 5, 5), np.float32)
    mask[3:] = 2
    images = [image(rng.normal(size=mask.shape)) for _ in range(4)]
    with pytest.warns(lx.UpstreamDefectWarning, match="ANTS-231"):
        tables = lx.ants.image_math_outputs(
            "ConvertImageSetToEigenvectors", 2, image(mask), *images
        )
    names = ["avg_for_labels.csv", "evecs_for_label1.csv", "evecs_for_label2.csv"]
    assert sorted(tables.texts) == names
    assert all(len(t.splitlines()) >= 4 for t in tables.texts.values())
    printed = lx.ants.image_math_outputs("Mattes", images[0], images[0]).printed
    assert float(printed) < 0


def test_image_math_tables_and_labels():
    """The operations that write tables, a log and a table, or over their inputs."""
    rng = np.random.default_rng(31)
    affine = np.diag([2.0, 2.0, 2.0, 1.0])
    labels = np.zeros((8, 8, 6), np.uint8)
    labels[1:4, 1:7, 1:5], labels[4:7, 1:7, 1:5] = 1, 2
    values = rng.uniform(1, 9, labels.shape).astype(np.float32)
    stats = lx.ants.image_math_outputs("LabelStats", (labels, affine), (values, affine)).text
    rows = [line.split(",") for line in stats.splitlines()]
    assert rows[0] == ["x", "y", "z", "t", "label", "mass", "volume", "count"]
    assert [r[4] for r in rows[1:]] == ["1", "2"] and rows[1][7] == "72"
    assert float(rows[2][5]) == pytest.approx(values[labels == 2].sum(), rel=1e-4)

    moved = np.roll(labels, 1, axis=1)
    both = lx.ants.image_math_outputs("DiceAndMinDistSum", (labels, affine), (moved, affine))
    assert both.text.startswith("Label Name,Dice,RO,")
    assert sorted(both.images) == ["dice", "mds"]
    assert float(both.text.splitlines()[1].split(",")[1]) == pytest.approx(10 / 12, abs=1e-6)

    faces = lx.ants.image_math_outputs(
        "EnumerateLabelInterfaces", (labels, affine), "lx-output-colors.nii.gz"
    ).images
    assert sorted(faces) == ["", "-colors", "face"]
    assert faces["face"].shape == (3, 3) and set(np.unique(faces["-colors"].data)) == {0, 1, 2}

    # Called 2 and 1 against the priors: renamed, and the posteriors with them.
    priors = [np.where(labels == k, 0.9, 0.05).astype(np.float32) for k in (1, 2, 3)]
    posteriors = [np.full(labels.shape, k, np.float32) for k in (1, 2, 3)]
    called = np.array([0, 2, 1], np.uint8)[labels]
    out = lx.ants.image_math_outputs(
        "Check3TissueLabeling", *((a, affine) for a in (called, *priors, *posteriors))
    ).images
    assert sorted(out) == ["", "1", "2"]
    assert np.array_equal(out[""].data, labels)
    assert (out["1"].data == 2).all() and (out["2"].data == 1).all()

    series = (rng.uniform(100, 200, (*labels.shape, 12)).astype(np.float32), affine)
    table = lx.ants.image_math_outputs("TimeSeriesToMatrix", series, (labels, affine), dimension=4)
    lines = table.text.splitlines()
    assert len(lines) == 13 and lines[0].startswith("V0,V1,") and lines[0].endswith("V143")
    parts = lx.ants.image_math_outputs(
        "CompCorrAuto", series, ((labels > 0).astype(np.uint8), affine), 2, dimension=4
    )
    assert parts.text.startswith("GlobalSignal,CompCorrVec1,CompCorrVec2\n")
    assert sorted(parts.images) == ["_corrected", "_variance"]
    with pytest.raises(lx.ants.ImageMathError, match="mask with a voxel"):
        lx.ants.image_math_outputs("TimeSeriesToMatrix", series, (labels * 0, affine), dimension=4)


FORMATS = (".mha", ".nrrd", ".vtk", ".gipl", ".mgz", ".h5")


@pytest.mark.parametrize("ending", FORMATS)
def test_every_function_reads_itks_other_formats(tmp_path, ending):
    """A path of another format than NIfTI gives what the same image in a NIfTI file gives."""
    from larmorx import _core

    rng = np.random.default_rng(3)
    values = rng.uniform(1, 90, (9, 8, 7)).astype(np.float32)
    nifti, other = tmp_path / "a.nii", tmp_path / f"a{ending}"
    # (ITK's origin 0 and identity direction: what every one of the formats can hold.)
    lx.save(lx.Image(values, np.diag([-1.0, -1.0, 1.0, 1.0])), nifti)
    argv = ["larmorx", "ants", "MultiplyImages", "3", str(nifti), "1", str(other)]
    assert _core.cli_main(argv, [], "clean-room")[0] == 0
    for run in (
        lambda p: lx.ants.multiply_images(p, 2.0),
        lambda p: lx.ants.smooth_image(p, 1.0),
        lambda p: lx.ants.resample_image_by_spacing(p, [2.0] * 3),
        lambda p: lx.ants.denoise_image(p, search_radius=1).denoised,
        lambda p: lx.ants.apply_transforms(p, reference=p, transforms=[]),
    ):
        want, got = run(nifti), run(other)
        np.testing.assert_array_equal(got.data, want.data)
        np.testing.assert_allclose(got.affine, want.affine, atol=1e-6)


def test_the_frames_of_an_mgh_file_are_a_series(tmp_path):
    nib = pytest.importorskip("nibabel")
    rng = np.random.default_rng(4)
    values = rng.uniform(1, 90, (9, 8, 7, 3)).astype(np.float32)
    image = nib.MGHImage(values, np.diag([2.0, 2.0, 2.0, 1.0]))
    image.header["tr"] = 1500
    nib.save(image, tmp_path / "s.mgz")
    out = lx.ants.multiply_images(tmp_path / "s.mgz", 1.0)
    np.testing.assert_array_equal(out.data, values)
    assert out.header.pixdim[4] == 1.5


def test_kmeans_classes_are_numbered_by_their_means():
    rng = np.random.default_rng(6)
    level = rng.integers(0, 3, (12, 11, 10))
    values = np.array([10.0, 50.0, 90.0])[level] + rng.normal(0, 2, level.shape)
    r = lx.ants.kmeans_threshold(image(values.astype(np.float32)), 2)
    np.testing.assert_array_equal(r.image.data, level + 1)
    assert np.allclose(r.means, (10, 50, 90), atol=0.5)
    mask = (rng.random(level.shape) < 0.5).astype(np.int16)
    r = lx.ants.kmeans_threshold(image(values.astype(np.float32)), 2, mask=mask)
    np.testing.assert_array_equal(r.image.data, (level + 1) * mask)
    with pytest.raises(ValueError, match="no voxel"):
        lx.ants.kmeans_threshold(image(values.astype(np.float32)), 2, mask=mask * 0)
