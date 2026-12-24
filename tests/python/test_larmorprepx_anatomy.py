# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's anatomy: the settings, the working folder, the templates, the grid, the brain, the
tissues, the normalisation and the derivatives, on small made-up heads (no data, no network)."""

from __future__ import annotations

import dataclasses
import json
import logging
import warnings
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx
from larmorx.image import Image
from larmorx.pipelines.larmorprepx import anatomy, brain, tools
from larmorx.pipelines.larmorprepx.anatomy import _without_lesion, fit_anatomy, standard_volumes
from larmorx.pipelines.larmorprepx.conform import Grid, conform, template_dimensions
from larmorx.pipelines.larmorprepx.derivatives import Derivatives
from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings, ants_seed
from larmorx.pipelines.larmorprepx.templates import (
    Space,
    TemplateError,
    parse_space,
    templates_of,
)
from larmorx.pipelines.larmorprepx.work import Work, stage

FIX = Settings(n_threads=2)
REPRODUCE = dataclasses.replace(FIX, upstream_defects="reproduce", versions=FMRIPREP_25_2_6)


# -- settings and the working folder -------------------------------------------------------------


def test_seed_is_fmripreps():
    # ANTS_RANDOM_SEED of every recorded run (--random-seed 0)
    assert ants_seed(0) == 50495


def test_settings_refuse_unknown_words():
    for wrong in ({"implementation": "auto"}, {"upstream_defects": "no"}, {"n_threads": 0}):
        with pytest.raises(ValueError):
            Settings(**wrong)


@dataclasses.dataclass(frozen=True)
class Sum:
    total: int
    file: Path
    parts: tuple[Path, ...]
    note: str | None = None


calls: list[str] = []


@stage("sum", version=1)
def add(a: Path, b: Path | None, *, times: int = 1, out_dir: Path, settings: Settings) -> Sum:
    calls.append("add")
    total = times * sum(int(p.read_text()) for p in (a, b) if p is not None)
    if total < 0:
        raise ValueError("negative")
    (out_dir / "sum.txt").write_text(str(total))
    return Sum(total, out_dir / "sum.txt", (out_dir / "sum.txt", a))


def test_work_runs_a_stage_once(tmp_path):
    calls.clear()
    a, b = tmp_path / "a.txt", tmp_path / "b.txt"
    a.write_text("1")
    b.write_text("2")
    work = Work(tmp_path / "work")
    first = work.run(add, a, b, settings=FIX)
    assert first.total == 3 and first.file.read_text() == "3"
    assert first.parts == (first.file, a) and first.note is None
    # The threads and the files' names are not part of the key; their contents are
    renamed = tmp_path / "other.txt"
    renamed.write_text("1")
    again = Work(tmp_path / "work").run(
        add, renamed, b, settings=dataclasses.replace(FIX, n_threads=1)
    )
    assert again.file == first.file and calls == ["add"]
    for changed in (
        lambda: work.run(add, a, None, settings=FIX),
        lambda: work.run(add, a, b, times=2, settings=FIX),
        lambda: work.run(add, a, b, settings=REPRODUCE),
        lambda: Work(tmp_path / "work", reuse=False).run(add, a, b, settings=FIX),
    ):
        changed()
    assert calls == ["add"] * 5
    a.write_text("5")
    assert work.run(add, a, b, settings=FIX).total == 7


def test_work_leaves_nothing_of_a_failed_stage(tmp_path):
    a = tmp_path / "a.txt"
    a.write_text("-1")
    work = Work(tmp_path / "work")
    with pytest.raises(ValueError, match="negative"):
        work.run(add, a, None, settings=FIX)
    assert list((tmp_path / "work").iterdir()) == []


# -- the templates -------------------------------------------------------------------------------


def _touch(folder: Path, *names: str, text: str = "x") -> None:
    for name in names:
        path = folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)


def test_spaces():
    assert parse_space("MNI152NLin2009cAsym:res-2") == Space("MNI152NLin2009cAsym", None, "2")
    child = parse_space("MNIPediatricAsym:cohort-3")
    assert child == Space("MNIPediatricAsym", "3", "native")
    assert child.name == "MNIPediatricAsym+3"
    for wrong in ("", "X:2", "X:res-", "X:den-32k", "X:res-1:res-2"):
        with pytest.raises(ValueError):
            parse_space(wrong)


def test_templates_from_a_folder(tmp_path):
    _touch(
        tmp_path,
        "tpl-A/tpl-A_res-01_T1w.nii.gz",
        "tpl-A/tpl-A_res-02_T1w.nii.gz",
        "tpl-A/tpl-A_res-02_desc-brain_T1w.nii.gz",
        "tpl-A/tpl-A_res-02_desc-brain_mask.nii.gz",
        "tpl-A/tpl-A_res-02_desc-brain_mask.json",
        "tpl-B/cohort-1/tpl-B_cohort-1_res-1_T1w.nii.gz",
        "tpl-B/cohort-2/tpl-B_cohort-2_res-1_T1w.nii.gz",
        "tpl-B/cohort-2/tpl-B_cohort-2_res-1_label-brain_mask.nii.gz",
    )
    _touch(tmp_path, "tpl-A/tpl-A_res-01_desc-brain_mask.nii.gz", text="")
    t = templates_of(tmp_path)
    assert t.head(Space("A"), 2).head.name == "tpl-A_res-02_T1w.nii.gz"
    assert (
        t.head(Space("B", "2"), 1).brain_mask.name == "tpl-B_cohort-2_res-1_label-brain_mask.nii.gz"
    )
    with pytest.raises(TemplateError, match="never downloaded"):
        t.head(Space("A"), 1)
    with pytest.raises(TemplateError, match="fits 2 files"):
        t.get("B", suffix="T1w")
    with pytest.raises(TemplateError, match="no file with"):
        t.get("A", suffix="T2w")
    assert t.get("A", optional=True, suffix="T2w") is None
    with pytest.raises(TemplateError, match="no template C"):
        t.get("C", suffix="T1w")
    with pytest.warns(UserWarning, match="its resolution 1 is used"):
        assert t.resolution("B", 2) == 1


# -- one grid ------------------------------------------------------------------------------------


def _save(path: Path, data: np.ndarray, affine: np.ndarray) -> Path:
    lx.save(Image(np.asfortranarray(data), affine), path)
    return path


def _affine(zooms, origin) -> np.ndarray:
    out = np.diag([*zooms, 1.0])
    out[:3, 3] = origin
    return out


def test_grid_takes_the_finest_voxels_and_the_largest_matrix(tmp_path):
    a = _save(tmp_path / "a.nii", np.ones((8, 10, 6), np.float32), _affine((1, 1, 1.5), (0, 0, 0)))
    b = _save(tmp_path / "b.nii", np.ones((9, 8, 6), np.float32), _affine((1.2, 0.9, 1), (0, 0, 0)))
    coarse = _save(
        tmp_path / "c.nii", np.ones((20, 4, 4), np.float32), _affine((3, 1, 1), (0, 0, 0))
    )
    grid = template_dimensions([a, b, coarse])
    assert grid.shape == (9, 10, 6)
    np.testing.assert_allclose(grid.zooms, (1, 0.9, 1), rtol=1e-6)
    assert grid.images == (a, b) and grid.dropped == (coarse,)
    # Reoriented first: the matrix is in RAS order
    turned = np.array([[0, 0, 1.5, 0], [-1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 0, 1.0]])
    d = _save(tmp_path / "d.nii", np.ones((8, 10, 6), np.float32), turned)
    assert template_dimensions([d]).shape == (6, 8, 10)
    with pytest.raises(ValueError):
        template_dimensions([])


def test_conform_leaves_or_reorders(tmp_path):
    data = np.arange(24, dtype=np.float32).reshape(2, 3, 4)
    same = _save(tmp_path / "same.nii", data, _affine((1, 1, 1), (0, 0, 0)))
    grid = template_dimensions([same])
    assert conform(same, grid, tmp_path / "out.nii", FIX) == same
    flipped = _save(tmp_path / "flip.nii", data[::-1], _affine((-1, 1, 1), (1, 0, 0)))
    out = conform(flipped, grid, tmp_path / "out.nii", FIX)
    np.testing.assert_array_equal(lx.load(out).data, data)
    np.testing.assert_array_equal(lx.load(out).affine, np.eye(4))


def test_conform_centres_a_smaller_image_without_interpolating(tmp_path):
    """PIPE-92: 0.8 mm voxels, an origin on the positive side."""
    data = np.random.default_rng(1).random((10, 10, 10)).astype(np.float32)
    path = _save(tmp_path / "a.nii", data, _affine((0.8,) * 3, (-4, -4, 12)))
    grid = Grid((0.800000011920929,) * 3, (10, 10, 14), (path,))
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-92"):
        out = lx.load(conform(path, grid, tmp_path / "fix.nii", FIX))
    assert out.shape == (10, 10, 14)
    np.testing.assert_array_equal(out.data[:, :, 2:12], data)
    np.testing.assert_allclose(out.affine[:3, 3], (-4, -4, 12 - 1.6), atol=1e-6)
    theirs = lx.load(conform(path, grid, tmp_path / "reproduce.nii", REPRODUCE))
    # niworkflows starts 4 mm further up: five slices of the image are gone
    np.testing.assert_allclose(theirs.affine[:3, 3], (-4, -4, 16), atol=1e-6)


# -- a made-up head ------------------------------------------------------------------------------

SIZE = 36
ZOOM = 2.5


def _head(shift=(0.0, 0.0, 0.0), scale=1.0, seed=0) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """A head (skin, fluid, grey and white matter in nested ellipsoids, a ventricle), its brain and
    its white matter. Plain arithmetic only, so every platform makes the same."""
    x, y, z = np.meshgrid(*[np.arange(SIZE) - (SIZE - 1) / 2] * 3, indexing="ij")
    x, y, z = ((v - s) / scale for v, s in zip((x, y, z), shift, strict=True))
    r = (x / 0.85) ** 2 + y**2 + (z / 0.9) ** 2
    white = (r < 8.5**2) & ~((x / 0.6) ** 2 + (y - 1) ** 2 + z**2 < 2.5**2)
    inside = r < 11.5**2
    image = np.zeros((SIZE,) * 3)
    image[r < 15.5**2] = 300
    image[r < 13.5**2] = 20
    image[r < 12.5**2] = 60
    image[inside] = 180
    image[r < 8.5**2] = 60
    image[white] = 280
    noise = np.random.default_rng(seed).random(image.shape) * 12
    return (image + noise).astype(np.float32), inside, white


HEAD_AFFINE = _affine((ZOOM,) * 3, [-(SIZE - 1) / 2 * ZOOM] * 3)


@pytest.fixture(scope="module")
def templates(tmp_path_factory):
    """A template folder: a brain-extraction atlas and one space at two resolutions."""
    folder = tmp_path_factory.mktemp("templates")
    head, inside, white = _head(seed=5)
    files = {
        "OASIS30ANTs": {
            "res-01_T1w": head,
            "res-01_label-brain_probseg": inside.astype(np.float32),
            "res-01_label-WM_probseg": white.astype(np.float32),
        },
        "MNI152NLin2009cAsym": {
            "res-01_T1w": head,
            "res-01_desc-brain_mask": inside.astype(np.uint8),
            "res-02_T1w": head,
            "res-02_desc-brain_mask": inside.astype(np.uint8),
        },
    }
    for name, images in files.items():
        root = folder / f"tpl-{name}"
        root.mkdir()
        for entities, data in images.items():
            _save(root / f"tpl-{name}_{entities}.nii.gz", data, HEAD_AFFINE)
        zooms = {"zooms": [ZOOM] * 3}
        text = json.dumps({"Name": name, "res": {"01": zooms, "02": zooms}})
        (root / "template_description.json").write_text(text)
    return templates_of(folder)


def _dice(a, b) -> float:
    a, b = np.asarray(a) > 0, np.asarray(b) > 0
    return 2 * (a & b).sum() / (a.sum() + b.sum())


def test_whole_anatomy(tmp_path, templates):
    """From a raw head to its derivatives, with fMRIPrep's fast settings."""
    head, inside, _ = _head(shift=(0.6, -0.8, 0.4), scale=1.04, seed=7)
    raw = tmp_path / "raw" / "sub-01" / "anat" / "sub-01_T1w.nii.gz"
    raw.parent.mkdir(parents=True)
    _save(raw, head, HEAD_AFFINE)
    settings = dataclasses.replace(FIX, sloppy=True, n_threads=4)
    space = parse_space("MNI152NLin2009cAsym:res-2")
    work = Work(tmp_path / "work")
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", lx.UpstreamDefectWarning)
        made = fit_anatomy([raw], [space, space], templates, work, settings)
        names = [name for name, _, read in work.history if not read]
        assert names == ["reference", "brain", "tissues", "normalization"]
        assert not made.skull_stripped
        # The mask ends two voxels outside the grey matter, as fMRIPrep's morphology leaves it
        mask = np.asarray(lx.load(made.brain.mask).data) > 0
        assert mask[inside].mean() > 0.99 and mask.sum() < 1.9 * inside.sum()
        labels = np.asarray(lx.load(made.tissues.segmentation).data)
        assert set(np.unique(labels)) == {0, 1, 2, 3}

        folder = tmp_path / "out"
        out = Derivatives(folder, templates, settings, raw.parents[2])
        made, _ = out.anatomy(made)
        way = made.normalization(space)
        volumes = work.run(
            standard_volumes,
            made.brain.t1w,
            made.brain.mask,
            made.tissues,
            way.to_template,
            space,
            templates.head(space, 2).head,
            settings=settings,
        )
        out.standard(volumes, made.reference.sources)
        # Nothing runs twice
        second = Work(tmp_path / "work")
        fit_anatomy([raw], [space], templates, second, settings)
        assert all(read for _, _, read in second.history)
    assert _dice(np.asarray(lx.load(volumes.mask).data) > 0, _head(seed=5)[1]) > 0.7

    written = {p.relative_to(folder / "sub-01" / "anat").as_posix() for p in folder.rglob("*.*")}
    std = "sub-01_space-MNI152NLin2009cAsym_res-2_"
    images = {
        f"{start}{name}"
        for start in ("sub-01_", std)
        for name in (
            "desc-preproc_T1w.nii.gz",
            "desc-brain_mask.nii.gz",
            "dseg.nii.gz",
            "label-GM_probseg.nii.gz",
            "label-WM_probseg.nii.gz",
            "label-CSF_probseg.nii.gz",
        )
    } | {
        "sub-01_from-T1w_to-MNI152NLin2009cAsym_mode-image_xfm.h5",
        "sub-01_from-MNI152NLin2009cAsym_to-T1w_mode-image_xfm.h5",
    }
    assert written == images | {
        i.replace(".nii.gz", ".json").replace(".h5", ".json") for i in images
    }
    sidecar = json.loads((folder / "sub-01/anat/sub-01_desc-brain_mask.json").read_text())
    assert sidecar["RawSources"] == ["sub-01/anat/sub-01_T1w.nii.gz"]  # PIPE-94
    sidecar = json.loads((folder / "sub-01/anat/sub-01_dseg.json").read_text())
    (tool,) = sidecar["GeneratedBy"][0]["Tools"]
    assert (tool["Name"], tool["Port"], tool["Package"]) == ("fast", "clean-room", "larmorx")


def test_image_without_its_skull(tmp_path):
    """PIPE-93: a brain scaled to 0-1 has nothing above 2."""
    head, inside, _ = _head(seed=3)
    small = _save(
        tmp_path / "brain.nii.gz", np.where(inside, head / 300, 0).astype(np.float32), HEAD_AFFINE
    )
    assert brain.is_skull_stripped(small)
    assert not brain.is_skull_stripped(_save(tmp_path / "head.nii.gz", head + 1, HEAD_AFFINE))
    out = tmp_path / "out"
    out.mkdir()
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-93"):
        made = brain.mask_stripped_brain(small, out_dir=out, settings=FIX)
    np.testing.assert_array_equal(np.asarray(lx.load(made.mask).data) > 0, inside)


def test_a_registration_that_went_astray(tmp_path):
    head, _, _ = _head(seed=1)
    moved, _, _ = _head(shift=(2, 0, 0), seed=2)
    images = [_save(tmp_path / f"{i}.nii.gz", v, HEAD_AFFINE) for i, v in enumerate((head, moved))]
    text = "#Insight Transform File V1.0\n#Transform 0\nTransform: AffineTransform_double_3_3\n"
    text += "Parameters: 1 0 0 0 1 0 0 0 1 {} 0 0\nFixedParameters: 0 0 0\n"
    # the second head lies 2 voxels to the right: 5 mm, -5 in ITK's coordinates
    for shift, wrong in ((-ZOOM * 2, []), (ZOOM * 2, [1])):
        path = tmp_path / "xfm.txt"
        path.write_text(text.format(shift))
        assert anatomy.astray(images, [path, path], FIX) == wrong


def test_lesion_marked_with_255(tmp_path):
    """PIPE-91: 1 - 255 wraps to 2 in unsigned bytes, and the registration uses the lesion."""
    lesion = np.zeros((4, 4, 4), np.uint8)
    lesion[1, 1, 1:3] = 255
    path = _save(tmp_path / "lesion.nii", lesion, np.eye(4))
    like = lx.load(path)
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-91.*2 of 2"):
        fixed = lx.load(_without_lesion(path, like, tmp_path / "fix.nii", FIX))
    np.testing.assert_array_equal(fixed.data, lesion == 0)
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-91"):
        theirs = lx.load(_without_lesion(path, like, tmp_path / "rep.nii", REPRODUCE))
    np.testing.assert_array_equal(theirs.data, np.where(lesion == 0, 1, 2))
    # A mask of ones and zeros is the same either way, without a warning
    ones = _save(tmp_path / "ones.nii", (lesion > 0).astype(np.uint8), np.eye(4))
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        for settings in (FIX, REPRODUCE):
            out = lx.load(_without_lesion(ones, like, tmp_path / "ones-out.nii", settings))
            np.testing.assert_array_equal(out.data, lesion == 0)
    with pytest.raises(ValueError, match="draw it on the T1w"):
        _without_lesion(
            path,
            lx.load(_save(tmp_path / "x.nii", np.zeros((5, 4, 4)), np.eye(4))),
            tmp_path / "y.nii",
            FIX,
        )


# -- which port runs -----------------------------------------------------------------------------


def test_clean_rooms_by_default(no_replica, tmp_path, templates, caplog):
    name, tool = tools.port("fsl", "fast", FIX)
    assert name == tool.port == "clean-room" and tool.package == "larmorx"
    replicas = dataclasses.replace(FIX, implementation="replica")
    with pytest.raises(tools.MissingToolError, match="fast"):
        tools.check([("fsl", "fast", "the tissues")], replicas)
    # Several T1w images need a program without a clean room: said before anything runs
    paths = [_save(tmp_path / f"{i}.nii", np.ones((4, 4, 4), np.float32), np.eye(4)) for i in "ab"]
    work = Work(tmp_path / "work")
    with pytest.raises(tools.MissingToolError, match=r"mri_robust_template \(2 T1w images"):
        fit_anatomy(paths, [Space("MNI152NLin2009cAsym")], templates, work, FIX)
    assert not (tmp_path / "work").exists()


def test_a_replica_that_must_run_is_said_once(monkeypatch, caplog):
    made = lx.Implementation("replica", "larmorx-freesurfer", "9.9", "LicenseRef-FreeSurfer")

    class Chosen:
        def implementation(self):
            return made

    monkeypatch.setattr(tools._replica, "select", lambda *_: Chosen())
    monkeypatch.setattr(tools, "_said", set())
    with caplog.at_level(logging.WARNING):
        for _ in range(2):
            name, tool = tools.port("freesurfer", "mri_robust_template", FIX)
    assert name == "replica" and tool.version == "9.9"
    assert sum("no clean room yet" in r.message for r in caplog.records) == 1


def test_read_lta(tmp_path):
    from larmorx.pipelines.larmorprepx.robust import read_lta

    path = tmp_path / "a.lta"
    rows = "1 0 0 2 \n0 1 0 3 \n0 0 1 4 \n0 0 0 1 \n"
    path.write_text(
        f"# a\ntype      = 1 # LINEAR_RAS_TO_RAS\nnxforms   = 1\nmean = 0 0 0\n1 4 4\n{rows}src volume info\n"
    )
    np.testing.assert_array_equal(read_lta(path)[:3, 3], (2, 3, 4))
    path.write_text(path.read_text().replace("type      = 1", "type      = 0"))
    with pytest.raises(ValueError):
        read_lta(path)


def test_anatomy_names_an_unknown_space():
    empty = anatomy.Anatomy(None, None, None, (), False)  # type: ignore[arg-type]
    with pytest.raises(KeyError, match="not registered to X"):
        empty.normalization(Space("X"))
