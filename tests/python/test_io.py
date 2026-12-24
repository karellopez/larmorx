# SPDX-License-Identifier: Apache-2.0
"""larmorx.Image and NIfTI reading/writing (no external test data needed)."""

import gzip
import logging

import numpy as np
import pytest

import larmorx as lx
from larmorx.io import NiftiError, NiftiHeader

DTYPES = [
    "uint8",
    "int8",
    "uint16",
    "int16",
    "uint32",
    "int32",
    "uint64",
    "int64",
    "float32",
    "float64",
    "complex64",
    "complex128",
]
SUFFIXES = [".nii", ".nii.gz", ".hdr", ".img.gz"]


def oblique_affine() -> np.ndarray:
    c, s = np.cos(0.3), np.sin(0.3)
    a = np.array(
        [[2 * c, 0, -3 * s, -80.0], [0, 2.5, 0, 110.0], [2 * s, 0, 3 * c, -50.0], [0, 0, 0, 1]]
    )
    return a


def sample(dtype: str, shape=(4, 5, 6)) -> np.ndarray:
    rng = np.random.default_rng(0)
    values = rng.standard_normal(int(np.prod(shape))) * 100
    if np.dtype(dtype).kind == "c":
        values = values + 1j * values[::-1]
    return np.asarray(values.reshape(shape), dtype=dtype)


# --- Image --------------------------------------------------------------------------------------


def test_image_validates_and_freezes_its_affine():
    img = lx.Image(np.zeros((2, 3, 4), np.float32), np.eye(4))
    assert img.affine.dtype == np.float64
    assert not img.affine.flags.writeable
    assert img.shape == (2, 3, 4) and img.ndim == 3 and img.dtype == np.float32
    assert img.voxel_sizes == (1.0, 1.0, 1.0)
    assert img.header is None and img.tr is None
    assert "shape=(2, 3, 4)" in repr(img)
    with pytest.raises(ValueError, match="4x4"):
        lx.Image(np.zeros(3), np.eye(3))
    with pytest.raises(ValueError, match="dimensions"):
        lx.Image(np.zeros((1,) * 8), np.eye(4))
    with pytest.raises(AttributeError):
        img.data = np.zeros(1)  # frozen


def test_with_data_and_replace_keep_the_rest():
    img = lx.Image(np.zeros((2, 2, 2)), oblique_affine())
    doubled = img.with_data(np.ones((2, 2, 2)))
    assert np.array_equal(doubled.affine, img.affine) and doubled.data.sum() == 8
    moved = img.replace(affine=np.eye(4))
    assert np.array_equal(moved.affine, np.eye(4))


def test_as_image_accepts_paths_pairs_and_nibabel(tmp_path):
    data, aff = sample("float32"), oblique_affine()
    assert lx.as_image(lx.Image(data, aff)).shape == data.shape
    pair = lx.as_image((data, aff))
    assert np.array_equal(pair.data, data)
    path = tmp_path / "x.nii.gz"
    lx.save(pair, path)
    assert np.array_equal(lx.as_image(path).data, data)
    assert np.array_equal(lx.as_image(str(path)).data, data)
    nib = pytest.importorskip("nibabel")
    from_nib = lx.as_image(nib.load(path))
    assert np.array_equal(from_nib.data, data)
    assert from_nib.header is not None and from_nib.header.sform_code == 2
    with pytest.raises(TypeError):
        lx.as_image(42)


# --- reading and writing ----------------------------------------------------------------------------


@pytest.mark.parametrize("suffix", SUFFIXES)
@pytest.mark.parametrize("dtype", DTYPES)
def test_round_trip_every_type_and_layout(tmp_path, dtype, suffix):
    data = sample(dtype)
    path = tmp_path / f"img{suffix}"
    lx.save(lx.Image(data, oblique_affine()), path)
    back = lx.load(path)
    assert back.dtype == data.dtype
    np.testing.assert_array_equal(back.data, data)
    np.testing.assert_allclose(back.affine, oblique_affine(), atol=1e-4)  # float32 storage
    assert back.data.flags.f_contiguous


@pytest.mark.parametrize("version", [1, 2])
def test_versions_and_big_endian_templates(tmp_path, version):
    data = sample("int16", (3, 4, 5, 6))
    path = tmp_path / "v.nii"
    lx.save(lx.Image(data, np.eye(4)), path, version=version)
    img = lx.load(path)
    assert img.header.version == version
    big = img.replace(header=img.header.replace(byte_order=">"))
    lx.save(big, tmp_path / "be.nii.gz")
    back = lx.load(tmp_path / "be.nii.gz")
    assert back.header.byte_order == ">"
    assert back.data.dtype.isnative  # values come back in native byte order
    np.testing.assert_array_equal(back.data, data)


def test_save_converts_what_nifti_cannot_store(tmp_path):
    path = tmp_path / "x.nii"
    lx.save((np.array([[[True, False]]]), np.eye(4)), path)
    assert lx.load(path).dtype == np.uint8
    big_endian = np.arange(8, dtype=">f4").reshape(2, 2, 2)
    lx.save((big_endian, np.eye(4)), path)
    np.testing.assert_array_equal(lx.load(path).data, big_endian)
    with pytest.raises(TypeError, match="float16"):
        lx.save((np.zeros((2, 2, 2), np.float16), np.eye(4)), path)
    lx.save((np.arange(8.0).reshape(2, 2, 2), np.eye(4)), path, dtype=np.int16)
    assert lx.load(path).dtype == np.int16


def test_non_contiguous_arrays_are_written_correctly(tmp_path):
    base = sample("float64", (6, 7, 8))
    views = [base[::2, :, 1:], base.transpose(2, 0, 1), np.ascontiguousarray(base)]
    for i, view in enumerate(views):
        path = tmp_path / f"v{i}.nii"
        lx.save((view, np.eye(4)), path)
        np.testing.assert_array_equal(lx.load(path).data, view)


def test_compressed_output_does_not_depend_on_threads(tmp_path):
    data = sample("float32", (64, 64, 40))
    outputs = []
    for n in (1, 3, 0):
        path = tmp_path / f"t{n}.nii.gz"
        lx.save((data, np.eye(4)), path, n_threads=n)
        outputs.append(path.read_bytes())
    assert outputs[0] == outputs[1] == outputs[2]
    assert gzip.decompress(outputs[0])[352:] == np.asfortranarray(data).tobytes(order="F")


def test_compression_level(tmp_path):
    data = np.zeros((32, 32, 32), np.int16)
    sizes = {}
    for level in (0, 1, 9):
        path = tmp_path / f"l{level}.nii.gz"
        lx.save((data, np.eye(4)), path, compression_level=level)
        sizes[level] = path.stat().st_size
    assert sizes[0] > sizes[1] >= sizes[9]


# --- scaling and read modes -------------------------------------------------------------------


def scaled_file(tmp_path):
    path = tmp_path / "s.nii"
    stored = np.arange(-6, 6, dtype=np.int16).reshape(2, 3, 2)
    img = lx.Image(stored, np.eye(4))
    lx.save(img, path)
    header = lx.load(path).header.replace(scl_slope=0.5, scl_inter=10.0)
    lx.io.nifti._core.nifti_write(str(path), stored, header.to_dict())
    return path, stored


def test_read_modes(tmp_path):
    path, stored = scaled_file(tmp_path)
    expected = stored * 0.5 + 10.0
    assert lx.load(path).dtype == np.float64
    np.testing.assert_array_equal(lx.load(path).data, expected)
    np.testing.assert_array_equal(lx.load(path, dtype=np.float32).data, expected.astype(np.float32))
    raw = lx.load(path, scaled=False)
    assert raw.dtype == np.int16
    np.testing.assert_array_equal(raw.data, stored)
    with pytest.raises(ValueError):
        lx.load(path, dtype=np.float32, scaled=False)
    with pytest.raises(ValueError):
        lx.load(path, dtype=np.int16)


def test_saving_scaled_data_stores_values_unscaled(tmp_path):
    path, _ = scaled_file(tmp_path)
    img = lx.load(path)
    out = tmp_path / "out.nii"
    lx.save(img, out)
    again = lx.load(out)
    assert again.header.slope_inter == (1.0, 0.0)
    np.testing.assert_array_equal(again.data, img.data)


# --- headers ----------------------------------------------------------------------------------------


def test_header_properties(tmp_path):
    path = tmp_path / "bold.nii.gz"
    lx.save(lx.Image(np.zeros((4, 4, 3, 5), np.int16), np.diag([2, 2, 3, 1.0])), path)
    header = lx.load(path).header.replace(
        xyzt_units=2 | 16, pixdim=(1, 2, 2, 3, 800.0, 1, 1, 1), descrip=b"hello"
    )
    assert header.spatial_unit == "mm" and header.time_unit == "msec"
    assert header.tr == pytest.approx(0.8)
    assert header.description == "hello"
    assert header.shape == (4, 4, 3, 5)
    assert header.zooms == (2.0, 2.0, 3.0, 800.0)
    assert header.data_dtype == np.dtype("int16")
    assert header.is_single_file
    np.testing.assert_array_equal(header.affine, np.diag([2, 2, 3, 1.0]))
    assert NiftiHeader.from_dict(header.to_dict()).to_bytes() == header.to_bytes()


def test_save_keeps_header_metadata_and_codes(tmp_path):
    path = tmp_path / "a.nii"
    lx.save(lx.Image(np.zeros((3, 3, 3, 2), np.float32), oblique_affine()), path)
    img = lx.load(path)
    tagged = img.replace(
        header=img.header.replace(sform_code=4, qform_code=1, xyzt_units=10, descrip=b"keep me")
    )
    lx.save(tagged, tmp_path / "b.nii")
    back = lx.load(tmp_path / "b.nii").header
    assert (back.sform_code, back.qform_code, back.xyzt_units, back.description) == (
        4,
        1,
        10,
        "keep me",
    )
    # Changing the affine resets the codes to nibabel's defaults (sform aligned, qform unknown).
    lx.save(tagged.replace(affine=np.eye(4)), tmp_path / "c.nii")
    moved = lx.load(tmp_path / "c.nii").header
    assert (moved.sform_code, moved.qform_code, moved.description) == (2, 0, "keep me")


def test_extensions_survive(tmp_path):
    path = tmp_path / "e.nii"
    lx.save(lx.Image(np.zeros((2, 2, 2), np.uint8), np.eye(4)), path)
    img = lx.load(path)
    ext = lx.io.Extension(6, b"comment")
    lx.save(img.replace(header=img.header.replace(extensions=(ext,))), path)
    back = lx.load(path).header.extensions
    assert len(back) == 1 and back[0].code == 6 and back[0].trimmed_content == b"comment"


def test_read_header_is_raw_but_load_fixes(tmp_path, caplog):
    path = tmp_path / "f.nii"
    lx.save(lx.Image(np.zeros((2, 2, 2), np.float32), np.eye(4)), path)
    raw = bytearray(path.read_bytes())
    raw[76:80] = np.float32(0).tobytes()  # qfac = 0
    path.write_bytes(bytes(raw))
    assert lx.io.read_header(path).pixdim[0] == 0.0
    with caplog.at_level(logging.WARNING, logger="larmorx.io"):
        assert lx.load(path).header.pixdim[0] == 1.0
    assert "qfac" in caplog.text


# --- errors ----------------------------------------------------------------------------------------


def test_errors(tmp_path):
    with pytest.raises(FileNotFoundError):
        lx.load(tmp_path / "missing.nii")
    with pytest.raises(ValueError, match="NIfTI file name"):
        lx.load(tmp_path / "x.mnc")
    bad = tmp_path / "bad.nii"
    bad.write_bytes(b"not an image" * 40)
    with pytest.raises(NiftiError):
        lx.load(bad)
    assert issubclass(NiftiError, ValueError)


# --- nibabel interoperability -----------------------------------------------------------------------


def test_nibabel_reads_what_larmorx_writes_and_back(tmp_path):
    nib = pytest.importorskip("nibabel")
    data = sample("float32", (5, 6, 7, 3))
    path = tmp_path / "x.nii.gz"
    lx.save(lx.Image(data, oblique_affine()), path)
    n = nib.load(path)
    np.testing.assert_array_equal(np.asanyarray(n.dataobj), data)
    np.testing.assert_allclose(n.affine, oblique_affine(), atol=1e-4)
    converted = lx.load(path).to_nibabel()
    np.testing.assert_array_equal(np.asanyarray(converted.dataobj), data)
    assert int(converted.header["sform_code"]) == 2


# --- memory mapping -------------------------------------------------------------------------------


@pytest.mark.parametrize("suffix", [".nii", ".hdr"])
def test_mmap_maps_eligible_files(tmp_path, suffix):
    data = sample("float32", (5, 6, 7, 2))
    path = tmp_path / f"m{suffix}"
    lx.save(lx.Image(data, oblique_affine()), path)
    img = lx.load(path, mmap=True)
    assert isinstance(img.data.base, np.memmap) or isinstance(img.data, np.memmap)
    np.testing.assert_array_equal(img.data, data)
    np.testing.assert_array_equal(img.affine, lx.load(path).affine)
    img.data[0, 0, 0, 0] = 42  # copy-on-write: the file is unchanged
    np.testing.assert_array_equal(lx.load(path).data, data)


def test_mmap_falls_back_for_compressed_and_scaled_files(tmp_path):
    data = sample("int16")
    gz = tmp_path / "c.nii.gz"
    lx.save(lx.Image(data, np.eye(4)), gz)
    assert not isinstance(lx.load(gz, mmap=True).data.base, np.memmap)
    path, stored = scaled_file(tmp_path)
    scaled = lx.load(path, mmap=True)
    assert scaled.dtype == np.float64  # scaled: read normally
    raw = lx.load(path, mmap=True, scaled=False)
    np.testing.assert_array_equal(raw.data, stored)


def test_save_nibabel_scales_floats_into_the_header_type(tmp_path):
    from larmorx.io.nifti import NiftiHeader

    data = np.linspace(-3.5, 120.25, 60, dtype=np.float32).reshape(5, 4, 3)
    hdr = NiftiHeader.from_dict(
        lx._core.nifti_header_for_image([5, 4, 3], "int16", np.eye(4), None, None)
    )
    img = lx.Image(data, np.eye(4), hdr)
    lx.io.save_nibabel(img, tmp_path / "x.nii.gz")
    back = lx.load(tmp_path / "x.nii.gz", dtype=np.float32)
    stored = lx.load(tmp_path / "x.nii.gz", scaled=False)
    assert stored.data.dtype == np.int16
    slope = (120.25 + 3.5) / 65535
    np.testing.assert_allclose(back.data, data, atol=slope)
    stored_values, s, _ = lx.io.nibabel_stored(data, np.int16)
    assert stored_values.min() == -32768 and stored_values.max() == 32767
    assert s == float(np.float32(slope))


def test_save_nibabel_errors_and_types(tmp_path):
    from larmorx.io.nifti import NiftiHeader

    hdr = NiftiHeader.from_dict(
        lx._core.nifti_header_for_image([2, 2, 2], "uint8", np.eye(4), None, None)
    )
    # A constant float image: nibabel stores zeros with the value as the intercept (probed).
    img = lx.Image(np.full((2, 2, 2), 7.0, dtype=np.float32), np.eye(4), hdr)
    lx.io.save_nibabel(img, tmp_path / "c.nii")
    raw = lx.load(tmp_path / "c.nii", scaled=False)
    assert raw.data.dtype == np.uint8 and np.all(raw.data == 0)
    assert (raw.header.scl_slope, raw.header.scl_inter) == (1.0, 7.0)
    assert np.all(lx.load(tmp_path / "c.nii").data == 7.0)
    # Without a header, the array's own type; dtype= overrides the header's.
    lx.io.save_nibabel(lx.Image(np.arange(8.0).reshape(2, 2, 2), np.eye(4)), tmp_path / "f.nii")
    assert lx.load(tmp_path / "f.nii", scaled=False).data.dtype == np.float64
    lx.io.save_nibabel(img, tmp_path / "d.nii", dtype=np.float32)
    assert lx.load(tmp_path / "d.nii", scaled=False).data.dtype == np.float32
    # An infinite value is clipped to the type's range, as nibabel 5.4.2 stores it (values,
    # slope and intercept probed with nibabel itself).
    inf = np.array([np.inf, 0, 1, 2, 3, 4, 5, 6], np.float32).reshape(2, 2, 2)
    lx.io.save_nibabel(lx.Image(inf, np.eye(4), hdr), tmp_path / "inf.nii")
    stored = lx.load(tmp_path / "inf.nii", scaled=False)
    assert stored.data.ravel().tolist() == [255, 0, 42, 85, 128, 170, 212, 255]
    assert stored.header.scl_slope == np.float32(0.0235294122248888)
    assert stored.header.scl_inter == 0.0


# --- nibabel's own header arithmetic (lx.io.nibabel_header) -----------------------------------
# The expected values were computed with nibabel 5.4.2 on x86-64 Linux with numpy 2.5.4
# (OpenBLAS 0.3.34, LAPACK 3.12.1) and numpy 2.3.5 (OpenBLAS 0.3.30, LAPACK 3.12.0), Haswell
# kernels; larmorx gives them on every platform.


def _rot(q):
    q = np.asarray(q, float)
    q = q / np.sqrt(q @ q)
    w, x, y, z = q
    return np.array(
        [
            [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
            [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
            [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
        ]
    )


_PERM = np.array([[0, -2.0, 0, 10.0], [0, 0, 3.0, -20.0], [-1.5, 0, 0, 5.0], [0, 0, 0, 1]])
_OBLIQUE = np.r_[np.c_[_rot([2, 1, -1, 3]) * [2.5, 2.0, 3.0], [-90.0, 12.5, 33.0]], [[0, 0, 0, 1]]]
_TIE = np.r_[np.c_[_rot([5, 3, 3, 0]), [0.0, 0.0, 0.0]], [[0, 0, 0, 1]]]


def _f32(bits):
    return np.array(bits, dtype=np.uint32).view(np.float32)


@pytest.mark.parametrize(
    ("affine", "bits", "lapack"),
    [
        (_PERM, [0xBF000000, 0x3F000000, 0x3F000000], "3.12.1"),
        (_OBLIQUE, [0x3E8432A5, 0xBE8432A5, 0x3F464BF8], "3.12.1"),
        # numpy's SVD of an exact rotation leaves a last bit: LAPACK 3.12.1's DLARF1F and
        # 3.12.0's DLARF leave different ones
        (_TIE, [0x3EEA3CE1, 0x3EEA3CE1, 0x255B344D], "3.12.1"),
        (_TIE, [0x3EEA3CE1, 0x3EEA3CE1, 0x248BE45C], "3.12.0"),
    ],
)
def test_nibabel_qform_quaternions(affine, bits, lapack):
    from larmorx import _core

    q = _core.nibabel_qform(np.ascontiguousarray(affine), lapack)
    assert q["qfac"] == 1.0
    got = np.asarray(q["quaternion"][1:], dtype=np.float32)
    assert got.tobytes() == _f32(bits).tobytes()


def test_save_nibabel_writes_nibabels_quaternions(tmp_path):
    p = tmp_path / "perm.nii"
    lx.io.save_nibabel(lx.Image(np.zeros((2, 3, 4), np.float32), _PERM), p)
    h = lx.io.read_header(p)
    got = np.array([h.quatern_b, h.quatern_c, h.quatern_d], dtype=np.float32)
    assert got.tobytes() == _f32([0xBF000000, 0x3F000000, 0x3F000000]).tobytes()
    assert int(h.qform_code) == 0 and int(h.sform_code) == 2


def test_nibabel_io_orientation_breaks_ties_as_numpy(tmp_path):
    from larmorx.io.nibabel_header import io_orientation

    np.testing.assert_array_equal(io_orientation(_TIE), [[1, 1], [2, 1], [0, 1]])
    np.testing.assert_array_equal(io_orientation(_PERM), [[2, -1], [0, -1], [1, 1]])
    np.testing.assert_array_equal(io_orientation(_OBLIQUE), [[1, 1], [0, -1], [2, 1]])


def test_load_nibabel_reads_a_qform_in_extended_precision(tmp_path):
    from larmorx import _core
    from larmorx.io.nibabel_header import header_for_image

    fields = header_for_image((2, 3, 4), "float32", _OBLIQUE)
    fields.update(qform_code=1, sform_code=0)
    p = tmp_path / "qform-only.nii"
    _core.nifti_write(str(p), np.zeros((2, 3, 4), np.float32), fields, 1, 1)
    want = [
        "-0x1.aaaab020ae5e8p-1", "-0x1.dddddcf6d0672p+0", "0x1.99999ebdb8961p-2",
        "-0x1.6800000000000p+6", "0x1.aaaaa9c458a27p+0", "-0x1.555559b3beb20p-1",
        "-0x1.ffffff70faea8p+0", "0x1.9000000000000p+3", "0x1.aaaaaa337bc37p+0",
        "-0x1.1111147e7b0ebp-2", "0x1.199999bcb27a8p+1", "0x1.0800000000000p+5",
        "0x0.0p+0", "0x0.0p+0", "0x0.0p+0", "0x1.0000000000000p+0",
    ]  # fmt: skip
    img = lx.io.load_nibabel(p)
    assert [float(v).hex() for v in np.asarray(img.affine).ravel()] == want
    assert np.array_equal(lx.io.nibabel_affine(img.header), img.affine)


def test_nibabel_base_affine_keeps_negative_zero_translations():
    from larmorx import _core

    fields = _core.nifti_header_for_image([1, 4, 1], "float32", np.eye(4), None, None)
    fields.update(qform_code=0, sform_code=0, pixdim=[1.0, 2.0, 3.0, 1.5, 1.0, 1.0, 1.0, 1.0])
    a = lx.io.nibabel_affine(lx.io.NiftiHeader.from_dict(fields))
    want = [-2.0, 0.0, 0.0, 0.0, 0.0, 3.0, 0.0, -4.5, 0.0, 0.0, 1.5, -0.0, 0, 0, 0, 1]
    assert a.ravel().tobytes() == np.array(want, dtype=np.float64).tobytes()


# FreeSurfer's volumes -----------------------------------------------------------------------------

MGH_AFFINE = np.array(
    [[-0.9, 0.1, 0.0, 12.0], [0.05, 0.2, 2.9, -7.5], [0.1, -1.1, 0.3, 3.25], [0, 0, 0, 1.0]]
)


@pytest.mark.parametrize("suffix", [".mgh", ".mgz", ".mgh.gz"])
@pytest.mark.parametrize("dtype", ["uint8", "int16", "uint16", "int32", "float32"])
@pytest.mark.parametrize("shape", [(5, 4, 3), (5, 4, 3, 2)])
def test_freesurfer_volumes_round_trip(tmp_path, suffix, dtype, shape):
    data = (np.arange(np.prod(shape)) % 200).astype(dtype).reshape(shape, order="F")
    path = tmp_path / f"volume{suffix}"
    lx.save((data, MGH_AFFINE), path)
    img = lx.load(path)
    assert img.data.dtype == data.dtype and np.array_equal(img.data, data)
    assert np.allclose(img.affine, MGH_AFFINE, atol=1e-5) and img.header is None
    assert (path.read_bytes()[:2] == b"\x1f\x8b") == (suffix != ".mgh")
    first = path.read_bytes()
    lx.save(img, path)
    assert np.array_equal(lx.load(path).affine, img.affine) and len(first) == path.stat().st_size
    # another reader gives the same
    nib = pytest.importorskip("nibabel")
    if suffix != ".mgh.gz":
        other = nib.load(path)
        assert np.array_equal(np.asanyarray(other.dataobj), data)
        assert np.allclose(other.affine, img.affine, atol=1e-5)


def test_freesurfer_volumes_of_other_types(tmp_path):
    path = tmp_path / "v.mgz"
    for given, stored in (("bool", "uint8"), ("float64", "float32"), ("int64", "int16"), ("int8", "int16")):  # fmt: skip
        lx.save((np.ones((2, 2, 2), dtype=given), np.eye(4)), path)
        assert lx.load(path).data.dtype == stored
    lx.save((np.full((2, 2, 2), 70000), np.eye(4)), path)
    assert lx.load(path).data.dtype == "int32"
    assert lx.load(path, dtype=np.float64).data.dtype == np.float64
    lx.save((np.ones((2, 2, 2)), np.eye(4)), path, dtype=np.uint8)
    assert lx.load(path).data.dtype == "uint8"
    with pytest.raises(TypeError, match="32 bits"):
        lx.save((np.full((2, 2, 2), 2**40), np.eye(4)), path)
    with pytest.raises(TypeError, match="complex64"):
        lx.save((np.ones((2, 2, 2), dtype=np.complex64), np.eye(4)), path)
    with pytest.raises(ValueError, match="three or four dimensions"):
        lx.save((np.ones((2, 2)), np.eye(4)), path)


def test_wrong_freesurfer_volumes_are_refused(tmp_path):
    path = tmp_path / "v.mgh"
    path.write_bytes(b"no volume")
    with pytest.raises(ValueError, match="is not a volume"):
        lx.load(path)
    lx.save((np.ones((2, 2, 2), dtype=np.uint8), np.eye(4)), path)
    whole = path.read_bytes()
    path.write_bytes(whole[:-1])
    with pytest.raises(ValueError, match="shorter than its header"):
        lx.load(path)
    path.write_bytes(whole[:20] + b"\0\0\0\7" + whole[24:])
    with pytest.raises(ValueError, match="of the type 7"):
        lx.load(path)
    # a file that does not know its coordinates: FreeSurfer's coronal slices of 1 mm, centred
    path.write_bytes(whole[:28] + b"\0\0" + whole[30:])
    axes = [[-1, 0, 0, 1], [0, 0, 1, -1], [0, -1, 0, 1], [0, 0, 0, 1]]
    assert np.array_equal(lx.load(path).affine, axes)
    with pytest.raises(FileNotFoundError):
        lx.load(tmp_path / "none.mgz")
