# SPDX-License-Identifier: Apache-2.0
"""``lx.freesurfer.mri_mask``, ``mri_make_uchar`` and ``mri_add_xform_to_header``. Their answers
against FreeSurfer's: ``docs/validation/freesurfer-mask.md``, ``freesurfer-make-uchar.md`` and
``freesurfer-add-xform.md``."""

from __future__ import annotations

import gzip
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx

#: the clean rooms, whatever replicas this machine has installed
pytestmark = pytest.mark.usefixtures("no_replica")

AFFINE = np.array([[-1.0, 0, 0, 8], [0, 0, 2.0, -9], [0, -1.5, 0, 7], [0, 0, 0, 1]])
XFM = "MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n1 0 0 0\n0 1 0 0\n0 0 1 0;\n"


def head() -> tuple[np.ndarray, np.ndarray]:
    """A volume of 16 × 14 × 12 floats, and a mask of its middle."""
    grid = np.stack(np.meshgrid(*[np.linspace(-1, 1, n) for n in (16, 14, 12)], indexing="ij"))
    r = (grid**2).sum(0)
    return (100 * (1.5 - r)).astype(np.float32), (r < 0.5).astype(np.uint8)


def test_mask() -> None:
    data, mask = head()
    out = lx.freesurfer.mri_mask((data, AFFINE), (mask, AFFINE), value=-1)
    np.testing.assert_array_equal(out.data, np.where(mask, data, -1))
    np.testing.assert_allclose(out.affine, AFFINE, atol=1e-5)
    inverse = lx.freesurfer.mri_mask((data, AFFINE), (mask, AFFINE), invert=True)
    np.testing.assert_array_equal(inverse.data, np.where(mask, 0, data))
    levels = lx.freesurfer.mri_mask((data, AFFINE), (data, AFFINE), threshold=100)
    np.testing.assert_array_equal(levels.data, np.where(data > 100, data, 0))
    both = np.stack([data, 2 * data], -1)
    frames = lx.freesurfer.mri_mask((both, AFFINE), (mask, AFFINE))
    np.testing.assert_array_equal(frames.data, both * mask[..., None])


def test_crops() -> None:
    data, mask = head()
    corner = [int(v.min()) for v in np.nonzero(mask)]
    size = [int(np.ptp(v)) + 1 for v in np.nonzero(mask)]
    out = lx.freesurfer.mri_mask((data, AFFINE), (mask, AFFINE), bounding_box=1)
    # FreeSurfer's box: the pad after the mask comes one voxel short
    assert out.shape == tuple(n + 1 for n in size)
    place = AFFINE @ [*(c - 1 for c in corner), 1]
    np.testing.assert_allclose(out.affine[:, 3], place, atol=1e-5)
    fov = lx.freesurfer.mri_mask(
        (data, AFFINE), (mask, AFFINE), threshold=0.5, crop_to_fov=(4, 6, 2)
    )
    assert fov.shape == (4, 6, 2)
    with pytest.raises(ValueError, match="one, three or six"):
        lx.freesurfer.mri_mask((data, AFFINE), (mask, AFFINE), bounding_box=(1, 2))


def test_mask_of_files(tmp_path: Path) -> None:
    data, mask = head()
    lx.io.save(lx.Image(mask, AFFINE), tmp_path / "mask.nii.gz")
    lx.io.save(lx.Image(data, AFFINE), tmp_path / "data.nii")
    out = lx.freesurfer.mri_mask(
        tmp_path / "data.nii", tmp_path / "mask.nii.gz", tmp_path / "out.mgz"
    )
    assert gzip.decompress((tmp_path / "out.mgz").read_bytes())[:4] == b"\0\0\0\1"
    np.testing.assert_array_equal(out.data, data * mask)
    with pytest.raises(FileNotFoundError):
        lx.freesurfer.mri_mask(tmp_path / "none.nii", tmp_path / "mask.nii.gz")
    with pytest.raises(lx.ReplicaNotFoundError, match="larmorx-freesurfer"):
        lx.freesurfer.mri_mask((data, AFFINE), (mask, AFFINE), implementation="replica")


def test_uchar(tmp_path: Path) -> None:
    data, _ = head()
    (tmp_path / "t.xfm").write_text(XFM)
    out = lx.freesurfer.mri_make_uchar((data, AFFINE), tmp_path / "t.xfm", radius=6)
    assert out.data.dtype == np.uint8 and out.shape == data.shape
    # one rising line for every voxel, white matter (the ball's brightest tenth) at 110
    inside = (out.data > 0) & (out.data < 255)
    before, after = data[inside].astype(float), out.data[inside].astype(float)
    slope, start = np.polyfit(before, after, 1)
    assert slope > 0 and np.abs(before * slope + start - after).max() < 1
    flat = np.zeros((4, 4, 4), np.float32)
    with (
        pytest.warns(lx.UpstreamDefectWarning, match="FS-1131"),
        pytest.raises(RuntimeError, match="no finite mapping"),
    ):
        lx.freesurfer.mri_make_uchar((flat, AFFINE), tmp_path / "t.xfm")


def test_transform_in_a_header(tmp_path: Path) -> None:
    data, mask = head()
    source = tmp_path / "in.mgz"
    lx.freesurfer.mri_mask((data, AFFINE), (mask, AFFINE), source)
    (tmp_path / "t.xfm").write_text(XFM)
    name = str(tmp_path / "t.xfm")
    out = lx.freesurfer.mri_add_xform_to_header(name, source, tmp_path / "out.mgz")
    assert lx.freesurfer.mri_info(out).talairach_xfm == name
    assert lx.freesurfer.mri_info(source).talairach_xfm == ""
    assert lx.freesurfer.mri_add_xform_to_header("later.xfm", source, name_only=True) == source
    assert lx.freesurfer.mri_info(source).talairach_xfm == "later.xfm"
    with (
        pytest.warns(lx.UpstreamDefectWarning, match="FS-1155"),
        pytest.raises(RuntimeError, match="could not open file"),
    ):
        lx.freesurfer.mri_add_xform_to_header(name, source, tmp_path / "no" / "out.mgz")
