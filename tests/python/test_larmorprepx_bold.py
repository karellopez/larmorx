# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's functional stages on a small made-up run (no data, no network)."""

from __future__ import annotations

import dataclasses
import warnings
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx
from larmorx.image import Image
from larmorx.pipelines.larmorprepx import bold
from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings
from larmorx.pipelines.larmorprepx.templates import templates_of

FIX = Settings(n_threads=2)
REPRODUCE = dataclasses.replace(FIX, upstream_defects="reproduce", versions=FMRIPREP_25_2_6)
SIZE, ZOOM = 32, 3.0
AFFINE = np.diag([ZOOM, ZOOM, ZOOM, 1.0])
AFFINE[:3, 3] = -(SIZE - 1) / 2 * ZOOM


def _folds(x, y, z) -> np.ndarray:
    """Grey matter reaching into the white: what tells one rotation of the head from another."""
    out = np.zeros(x.shape, bool)
    for cx, cy, cz, radius in ((17, 2, 8, 9), (-13, 15, -7, 8), (-5, -17, 12, 8), (4, -8, -18, 7)):
        out |= (x - cx) ** 2 + (y - cy) ** 2 + (z - cz) ** 2 < radius**2
    return out


def _head(shift=(0.0, 0.0, 0.0), *, functional: bool, seed: int = 0) -> np.ndarray:
    """A head in nested ellipsoids, as a T1w or as a functional volume (``shift`` in mm)."""
    axis = (np.arange(SIZE) - (SIZE - 1) / 2) * ZOOM
    x, y, z = np.meshgrid(axis - shift[0], axis - shift[1], axis - shift[2], indexing="ij")
    r = (x / 0.75) ** 2 + (y / 1.05) ** 2 + (z / 0.85) ** 2
    levels = [(44, 120), (38, 40), (33, 700), (22, 500)] if functional else []
    levels = levels or [(44, 300), (38, 20), (33, 180), (22, 280)]
    out = np.zeros(x.shape)
    for radius, value in levels:
        out[r < radius**2] = value
    out[_folds(x, y, z) & (r < 33**2)] = levels[2][1]
    noise = np.random.default_rng(seed).random(out.shape) * 8
    return (out + noise).astype(np.float32)


def _inside() -> np.ndarray:
    axis = (np.arange(SIZE) - (SIZE - 1) / 2) * ZOOM
    x, y, z = np.meshgrid(axis, axis, axis, indexing="ij")
    return (x / 0.75) ** 2 + (y / 1.05) ** 2 + (z / 0.85) ** 2 < 33**2


def _save(path: Path, data: np.ndarray, affine: np.ndarray = AFFINE) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    lx.save(Image(np.asfortranarray(data), affine), path)
    return path


@pytest.fixture
def out(tmp_path) -> Path:
    """A folder with a blank in its name, as a Windows user's may have (PIPE-80)."""
    folder = tmp_path / "the output"
    folder.mkdir()
    return folder


@pytest.fixture(autouse=True)
def quiet():
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", lx.UpstreamDefectWarning)
        yield


def test_reference_and_motion(tmp_path, out):
    """Two volumes before the steady state make the reference; the sixth volume moved by 1.5 mm."""
    volumes = [_head(functional=True, seed=i) for i in range(12)]
    volumes[0] *= 1.6
    volumes[1] *= 1.3
    volumes[5] = _head((0, 0, 1.5), functional=True, seed=5)
    series = _save(tmp_path / "bold.nii.gz", np.stack(volumes, axis=3))
    made = bold.motion_reference(series, out_dir=out, settings=FIX)
    assert made.detected == made.dummy_scans == 2
    # (the made-up header has no qform: niworkflows' check writes the run again with one)
    assert {p.name for p in out.iterdir()} == {"boldref.nii.gz", made.bold.name}
    reference = np.asarray(lx.load(made.image).data)
    assert reference.shape == (SIZE,) * 3
    assert np.corrcoef(reference.ravel(), volumes[3].ravel())[0, 1] > 0.99
    given = bold.motion_reference(series, 4, out_dir=out, settings=FIX)
    assert (given.dummy_scans, given.detected) == (4, 2)

    moved = bold.head_motion(made.bold, made.image, out_dir=out, settings=FIX)
    assert moved.volumes == 12 and moved.tools[0].port == "clean-room"
    shifts = [t.parameters[9:] for t in lx.transforms.read(moved.transforms)]
    np.testing.assert_allclose(shifts[5], (0, 0, 1.5), atol=0.3)
    assert max(np.abs(s).max() for i, s in enumerate(shifts) if i != 5) < 0.3


def test_slice_timing(tmp_path, out):
    """A slow wave read slice by slice comes out as if every slice had been read at the middle."""
    tr, n = 2.0, 24
    times = [0.0, 0.5, 1.0, 1.5]
    t = np.arange(n) * tr

    def wave(at) -> np.ndarray:
        return 1000 + 100 * np.sin(2 * np.pi * (t + at) / (n * tr / 3))

    data = np.stack([np.tile(wave(at), (4, 4, 1)) for at in times], axis=2)
    series = _save(tmp_path / "bold.nii.gz", data.astype(np.float32))
    made = bold.correct_slice_timing(series, times, tr, out_dir=out, settings=FIX)
    fixed = np.asarray(lx.load(made).data)
    assert np.abs(data - wave(0.75)).max() > 25
    # (3dTshift takes the run for a circle: its two ends know nothing of what lies beyond)
    expected = np.broadcast_to(wave(0.75), fixed.shape)
    np.testing.assert_allclose(fixed[..., 2:-2], expected[..., 2:-2], atol=8)
    np.testing.assert_array_equal(lx.load(made).affine, lx.load(series).affine)
    # The slices listed from the other end; the start of the acquisition instead of its middle
    turned = bold.correct_slice_timing(
        series, times[::-1], tr, direction="k-", reference=0, out_dir=out, settings=FIX
    )
    fixed = np.asarray(lx.load(turned).data)
    expected = np.broadcast_to(wave(0), fixed.shape)
    np.testing.assert_allclose(fixed[..., 2:-2], expected[..., 2:-2], atol=8)


def test_a_series_stored_with_a_scale(tmp_path, out):
    """PIPE-100: fMRIPrep rounds it to integers a second time."""
    values = np.random.default_rng(0).integers(1000, 2000, (4, 4, 4, 16)).astype(np.int16)
    path = tmp_path / "scaled.nii.gz"
    plain = Image(np.asfortranarray(values), AFFINE)
    lx.save(plain, path)
    import gzip

    raw = bytearray(gzip.decompress(path.read_bytes()))
    raw[112:116] = np.float32(47.5).tobytes()  # scl_slope
    path.write_bytes(gzip.compress(bytes(raw), mtime=0))
    times = [0.0, 0.5, 1.0, 1.5]
    results = {}
    for settings in (FIX, REPRODUCE):
        with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-100"):
            made = bold.correct_slice_timing(path, times, 2.0, out_dir=out, settings=settings)
        stored = lx.load(made)
        results[settings.upstream_defects] = (stored.header.data_dtype, np.asarray(stored.data))
    (kind, ours), (theirs_kind, theirs) = results["fix"], results["reproduce"]
    assert kind == np.float32 and theirs_kind == np.int16
    gap = np.abs(ours.astype(float) - theirs).max()
    assert 0 < gap < 1


def test_a_series_of_unsigned_integers(tmp_path, out):
    """ds004958: 3dTshift makes float32 of uint16, and nothing is rounded twice in either mode."""
    values = np.random.default_rng(0).integers(1000, 60000, (4, 4, 4, 16)).astype(np.uint16)
    path = tmp_path / "unsigned.nii.gz"
    lx.save(Image(np.asfortranarray(values), AFFINE), path)
    results = []
    for settings in (FIX, REPRODUCE):
        with warnings.catch_warnings(record=True) as said:
            warnings.simplefilter("always")
            made = bold.correct_slice_timing(
                path, [0.0, 0.5, 1.0, 1.5], 2.0, out_dir=out, settings=settings
            )
        assert not any("PIPE-100" in str(w.message) for w in said)
        assert lx.load(made).header.data_dtype == np.float32
        results.append(np.asarray(lx.load(made).data))
    np.testing.assert_array_equal(*results)


def _templates(folder: Path):
    root = folder / "tpl-MNI152NLin2009cAsym"
    name = "tpl-MNI152NLin2009cAsym_res-0"
    _save(root / f"{name}2_desc-fMRIPrep_boldref.nii.gz", _head(functional=True, seed=50))
    _save(root / f"{name}2_desc-brain_mask.nii.gz", _inside().astype(np.uint8))
    _save(root / f"{name}1_label-brain_probseg.nii.gz", _inside().astype(np.float32))
    return templates_of(folder)


@pytest.mark.parametrize("settings", (FIX, REPRODUCE))
def test_the_references_brain(tmp_path, out, settings, monkeypatch):
    starts = []
    search = bold.ants.ai
    monkeypatch.setattr(
        bold.ants, "ai", lambda *a, **k: starts.append(k["transform"]) or search(*a, **k)
    )
    template = _templates(tmp_path / "templates").bold()
    reference = _save(tmp_path / "ref.nii.gz", _head(functional=True, seed=3))
    if settings is REPRODUCE:  # fMRIPrep's: FSL's bet, which this test does not need
        monkeypatch.setattr(bold, "port", lambda f, n, s: ("clean-room", bold.own(n)[0]))
    made = bold.coregistration_reference(reference, template, out_dir=out, settings=settings)
    # niworkflows 1.15.2 looked for an affine transform, the releases after it for a rigid one
    assert starts == ["Affine" if settings is REPRODUCE else "Rigid"]
    assert {p.name for p in out.iterdir()} == {"image.nii.gz", "mask.nii.gz"}
    mask = np.asarray(lx.load(made.mask).data) > 0
    inside = _inside()
    # (at 3 mm this skull is two voxels thick: bet and 3dAutomask take a rim of it)
    assert 2 * (mask & inside).sum() / (mask.sum() + inside.sum()) > 0.75
    names = [t.name for t in made.tools]
    assert names[:2] == ["antsAI", "antsRegistration"] and "bet" in names


def test_a_reference_whose_axes_are_rounded(tmp_path, out):
    """A tilted image's axes are a few millionths shorter than the voxel size its header names: ITK refuses
    the two together (ds002422-sub-02's resting run stopped here)."""
    tilt = np.array([[0.9954, 0.0, 0.0958], [0.0, 1.0, 0.0], [-0.0958, 0.0, 0.9954]])
    affine = AFFINE.copy()
    affine[:3, :3] = tilt * ZOOM * np.array([1 - 4e-6, 1, 1])
    path = _save(tmp_path / "ref.nii", _head(functional=True, seed=3), affine)
    raw = bytearray(path.read_bytes())
    raw[80:92] = np.full(3, ZOOM, np.float32).tobytes()  # pixdim
    path.write_bytes(raw)
    expected = Image(_inside().astype(np.float32), affine)
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-97.*shrunk by 2"):
        made = bold._without_bias(path, expected, out / "image.nii.gz", FIX)
    assert [p.name for p in out.iterdir()] == ["image.nii.gz"]
    values, before = (np.asarray(lx.load(p).data)[_inside()] for p in (made, path))
    assert np.corrcoef(values, before)[0, 1] > 0.98
    # PIPE-97: fMRIPrep's N4 shrinks by its own 4
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-97.*shrunk by 4"):
        theirs = bold._without_bias(path, expected, out / "theirs.nii.gz", REPRODUCE)
    four = bold._without_bias(path, expected, out / "four.nii.gz", FIX, shrink=4)
    np.testing.assert_allclose(*(np.asarray(lx.load(p).data) for p in (theirs, four)), rtol=1e-4)


def test_a_template_brain_that_lies_elsewhere(tmp_path):
    """PIPE-101: the image's own crude mask is the judge, and takes its place."""
    path = _save(tmp_path / "ref.nii.gz", _head(functional=True, seed=3))
    good = Image(_inside().astype(np.float32), AFFINE)
    assert bold._checked_brain(path, good, FIX) is good
    away = Image(np.roll(_inside(), 14, axis=2).astype(np.float32), AFFINE)
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-101.*hardly meets"):
        used = np.asarray(bold._checked_brain(path, away, FIX).data) > 0
    inside = _inside()
    assert 2 * (used & inside).sum() / (used.sum() + inside.sum()) > 0.75
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-101.*all the same"):
        assert bold._checked_brain(path, away, REPRODUCE) is away


@pytest.mark.parametrize("boundary", (None, True, False))
def test_registration_to_the_t1w(tmp_path, out, monkeypatch, boundary):
    """``mri_coreg`` is played (it has a replica only): 2 mm off, then 40 mm off."""
    from larmorx import freesurfer
    from larmorx.pipelines.larmorprepx.robust import write_lta

    # The functional image lies 4 mm to the right and 2 mm behind the T1w
    reference = _save(tmp_path / "ref.nii.gz", _head((4, -2, 0), functional=True, seed=1))
    t1w = _save(tmp_path / "t1w.nii.gz", _head(functional=False, seed=2))
    mask = _save(tmp_path / "mask.nii.gz", _inside().astype(np.uint8))
    axis = (np.arange(SIZE) - (SIZE - 1) / 2) * ZOOM
    x, y, z = np.meshgrid(axis, axis, axis, indexing="ij")
    white = (x / 0.75) ** 2 + (y / 1.05) ** 2 + (z / 0.85) ** 2 < 22**2
    white &= ~_folds(x, y, z)
    labels = np.where(white, 2, np.where(_inside(), 1, 0)).astype(np.int16)
    segmentation = _save(tmp_path / "dseg.nii.gz", labels)
    true = np.eye(4)
    true[:3, 3] = (-4, 2, 0)

    def shift(made: bold.Coregistration) -> np.ndarray:
        """Of the images, from the reference to the T1w (the file holds the points' way back)."""
        (t,) = lx.transforms.read(made.transform)
        return -t.parameters[9:] * (-1, -1, 1)

    start = true.copy()
    start[2, 3] += 2
    port = bold.port
    monkeypatch.setattr(
        bold, "port",
        lambda f, n, s: ("clean-room", bold.own(n)[0]) if n == "mri_coreg" else port(f, n, s),
    )  # fmt: skip
    monkeypatch.setattr(
        freesurfer, "mri_coreg",
        lambda moving, target, output, **_: write_lta(start, lx.load(moving), lx.load(target), output),
    )  # fmt: skip
    made = bold.register_to_t1w(
        reference, t1w, mask, segmentation, boundary=boundary, out_dir=out, settings=FIX
    )
    assert [p.name for p in out.iterdir()] == ["to_t1w.txt"]
    if boundary is False:
        assert made.method == "mri_coreg" and made.distance is None
        np.testing.assert_allclose(shift(made), start[:3, 3], atol=1e-4)
        return
    assert made.method == "flirt" and 0.5 < made.distance <= bold.FAR
    np.testing.assert_allclose(shift(made), true[:3, 3], atol=1)

    # A start (or an end) far away: the first registration is kept, unless the second is asked for
    monkeypatch.setattr(bold, "FAR", 0.1)
    far = bold.register_to_t1w(
        reference, t1w, mask, segmentation, boundary=boundary, out_dir=out, settings=FIX
    )
    assert far.method == ("flirt" if boundary else "mri_coreg")


def test_registration_refuses_other_freedoms(tmp_path):
    with pytest.raises(ValueError, match="6, 9 or 12"):
        bold.register_to_t1w(*[tmp_path / "x"] * 4, dof=7, out_dir=tmp_path, settings=FIX)


def test_the_whole_fit(tmp_path, monkeypatch):
    """From the raw run to the T1w (``mri_coreg`` is played); a second time everything is read."""
    from larmorx import freesurfer
    from larmorx.pipelines.larmorprepx.robust import write_lta
    from larmorx.pipelines.larmorprepx.work import Work

    raw = _save(
        tmp_path / "bold.nii.gz",
        np.stack([_head(functional=True, seed=i) for i in range(6)], axis=3),
    )
    t1w = _save(tmp_path / "t1w.nii.gz", _head(functional=False, seed=9))
    mask = _save(tmp_path / "mask.nii.gz", _inside().astype(np.uint8))
    labels = np.where(_head(functional=False, seed=9) > 230, 2, 1) * _inside()
    segmentation = _save(tmp_path / "dseg.nii.gz", labels.astype(np.int16))
    port = bold.port
    monkeypatch.setattr(
        bold, "port",
        lambda f, n, s: ("clean-room", bold.own(n)[0]) if n == "mri_coreg" else port(f, n, s),
    )  # fmt: skip
    monkeypatch.setattr(
        freesurfer, "mri_coreg",
        lambda moving, target, output, **_: write_lta(
            np.eye(4), lx.load(moving), lx.load(target), output
        ),
    )  # fmt: skip
    template = _templates(tmp_path / "templates").bold()
    # A single-band reference of its own takes the place of the run's for the mask and the T1w
    sbref = _save(tmp_path / "sbref.nii.gz", _head(functional=True, seed=70))
    names = []
    for given in (None, sbref, None):
        work = Work(tmp_path / "work")
        made = bold.fit_bold(raw, t1w, mask, segmentation, template, work, FIX, sbref=given)
        names.append([(d.name, d.read) for d in work.history])
        (t,) = lx.transforms.read(made.coregistration.transform)
        # (within a voxel: this head has a second valley 2.6 mm away, with or without a bias field)
        assert np.abs(t.parameters[9:]).max() < ZOOM
    stages = ["boldref", "motion", "boldmask", "coreg"]
    assert names[0] == [(n, False) for n in stages]
    assert names[1] == list(zip(stages, (True, True, False, False), strict=True))
    assert names[2] == [(n, True) for n in stages]
    assert {p[1] for p in bold.programs()} == {"mcflirt", "bet", "mri_coreg", "flirt"}
