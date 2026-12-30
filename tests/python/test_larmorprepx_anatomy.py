# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's anatomy: the settings, the working folder, the templates, the grid, the brain, the
tissues, the normalisation and the derivatives, on small made-up heads (no data, no network)."""

from __future__ import annotations

import dataclasses
import json
import logging
import shutil
import warnings
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx
from larmorx.image import Image
from larmorx.pipelines.larmorprepx import anatomy, brain, cli, precomputed, tools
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


@stage("warns", version=1)
def warns(a: Path, *, out_dir: Path, settings: Settings) -> Sum:
    warnings.warn("something else", RuntimeWarning, stacklevel=1)
    for _ in range(2):
        lx._defects.warn([("PIPE-93", "a tool", "fix", "what it did")])
    return Sum(1, a, ())


def test_a_stage_that_is_read_says_again_what_was_corrected(tmp_path):
    a = tmp_path / "a.txt"
    a.write_text("1")
    for times in ({"PIPE-93": 2, "else": 1}, {"PIPE-93": 1, "else": 0}):
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("always")
            Work(tmp_path / "work").run(warns, a, settings=FIX)
        said = [str(w.message) for w in caught]
        assert {k: sum(k in text for text in said) for k in times} == times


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


def _functional(head, inside, white) -> np.ndarray:
    """The same head as a functional image: the brain bright, white matter darker than grey."""
    return np.where(white, 500, np.where(inside, 700, head / 4)).astype(np.float32)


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
            "res-02_desc-fMRIPrep_boldref": _functional(head, inside, white),
            "res-01_label-brain_probseg": inside.astype(np.float32),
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
        names = [d.name for d in work.history if not d.read]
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
        assert all(d.read for d in second.history)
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


def test_the_command_session_by_session(tmp_path, templates, capsys):
    """Each session alone; one has a brain without its skull; no output space but the T1w's own."""
    head, inside, _ = _head(shift=(0.6, -0.8, 0.4), seed=7)
    raw = tmp_path / "raw"
    for name, data in (("a", head), ("b", np.where(inside, head, 0))):
        path = raw / "sub-01" / f"ses-{name}" / "anat" / f"sub-01_ses-{name}_T1w.nii.gz"
        path.parent.mkdir(parents=True)
        _save(path, data, HEAD_AFFINE)
    (raw / "dataset_description.json").write_text('{"Name": "x", "BIDSVersion": "1.9.0"}')
    out = tmp_path / "out"
    line = [
        str(raw),
        str(out),
        "participant",
        "--fs-no-reconall",
        "--anat-only",
        "--sloppy",
        "--n-threads",
        "4",
    ]
    line += ["-w", str(tmp_path / "work"), "--templates", str(templates.folder)]
    line += ["--output-spaces", "T1w", "--subject-anatomical-reference", "sessionwise"]
    assert cli.main([*line, "--skull-strip-t1w", "auto"]) == 0
    said = capsys.readouterr().err
    assert (
        "sub-01_ses-a, sub-01_ses-b; 2 T1w images, the volume alone; output spaces: T1w\n" in said
    )
    for name, second in (("a", "brain"), ("b", "stripped")):
        folder = out / "sub-01" / f"ses-{name}"
        assert len([p for p in (folder / "anat").iterdir() if "space-" in p.name]) == 0
        assert (
            len(list((folder / "anat").glob("*_xfm.h5"))) == 2
        )  # the registration is always there
        (log,) = (folder / "log").iterdir()
        record = json.loads((log / "larmorprepx.json").read_text())
        assert [s["Name"] for s in record["Stages"]][1] == second
        sidecar = folder / "anat" / f"sub-01_ses-{name}_desc-preproc_T1w.json"
        assert json.loads(sidecar.read_text())["SkullStripped"] is (name == "b")


def _tilted(path: Path, data: np.ndarray) -> Path:
    """A file whose axes are a little shorter than the voxel size its header names."""
    tilt = np.array([[0.9954, 0.0, 0.0958], [0.0, 1.0, 0.0], [-0.0958, 0.0, 0.9954]])
    affine = HEAD_AFFINE.copy()
    affine[:3, :3] = tilt * ZOOM * np.array([1 - 4e-6, 1, 1])
    affine[:3, 3] = affine[:3, :3] @ np.full(3, -(SIZE - 1) / 2)
    _save(path, data, affine)
    raw = bytearray(path.read_bytes())
    raw[80:92] = np.full(3, ZOOM, np.float32).tobytes()  # pixdim
    path.write_bytes(raw)
    return path


def test_reproduce_in_a_folder_with_a_blank(tmp_path, templates):
    """PIPE-80: nipype leaves file names unquoted; larmorprepx's own folders may have any name."""
    head, _, _ = _head(shift=(0.6, -0.8, 0.4), seed=11)
    out = tmp_path / "the output"
    out.mkdir()
    path = _save(out / "the head.nii.gz", head, HEAD_AFFINE)
    settings = dataclasses.replace(REPRODUCE, sloppy=True, n_threads=4)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", lx.UpstreamDefectWarning)
        clean = anatomy._denoised(path, out / "denoised.nii.gz", settings)
        made = brain.extract_brain(clean, templates.brain(), out_dir=out, settings=settings)
        space = templates.head(Space("MNI152NLin2009cAsym"), 1)
        way = anatomy.normalize(made.t1w, made.mask, space, out_dir=out, settings=settings)
    assert way.to_template.is_file()


@pytest.mark.parametrize("stripped", (False, True))
def test_a_head_whose_axes_are_rounded(tmp_path, templates, stripped):
    """ds004884-sub-M2079: axes of 0.9999975 mm beside a header that says 1. ITK refuses two images whose
    voxel sizes differ by a millionth."""
    head, inside, _ = _head(shift=(0.6, -0.8, 0.4), seed=11)
    path = _tilted(tmp_path / "head.nii", np.where(inside, head, 0) if stripped else head)
    out = tmp_path / "out"
    out.mkdir()
    settings = dataclasses.replace(FIX, sloppy=True, n_threads=4)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", lx.UpstreamDefectWarning)
        if stripped:
            made = brain.mask_stripped_brain(path, out_dir=out, settings=settings)
        else:
            made = brain.extract_brain(path, templates.brain(), out_dir=out, settings=settings)
    assert (np.asarray(lx.load(made.mask).data) > 0).any()


def test_a_head_on_an_empty_background_is_no_brain(tmp_path):
    """PIPE-102: ds004884-sub-M2079's defaced head (here a ball of 3 litres)."""
    head, _, _ = _head(seed=3)
    far = np.zeros_like(head)
    x = np.indices(head.shape) - (SIZE - 1) / 2
    whole = np.where((x**2).sum(axis=0) < 15**2, head, far)
    path = _save(tmp_path / "defaced.nii.gz", whole, HEAD_AFFINE * np.array([2.4, 2.4, 2.4, 1]))
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-102.*a head, not a brain"):
        assert not brain.is_skull_stripped(path)
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-102.*taken for a brain"):
        assert brain.is_skull_stripped(path, "reproduce")


def test_the_command(tmp_path, templates, capsys):
    """BIDS in, derivatives out; one participant fails; started again, it goes on from its results."""
    raw = tmp_path / "raw"
    head, _, _ = _head(shift=(0.6, -0.8, 0.4), scale=1.04, seed=7)
    # the first participant's T1w lies beside its sessions (PIPE-96)
    (raw / "sub-01" / "ses-1" / "func").mkdir(parents=True)
    (raw / "sub-01" / "ses-1" / "func" / "sub-01_ses-1_task-rest_bold.nii.gz").write_bytes(b"")
    for name, data in (("01", head), ("02", None), ("03", head[:, :, :1])):
        path = raw / f"sub-{name}" / "anat" / f"sub-{name}_T1w.nii.gz"
        path.parent.mkdir(parents=True)
        if data is None:
            path.with_name(f"sub-{name}_T2w.nii.gz").write_bytes(b"")
        else:
            _save(path, data, HEAD_AFFINE)
    (raw / "sub-03/anat/sub-03_T1w.nii.gz").write_bytes(b"no image")
    (raw / "dataset_description.json").write_text('{"Name": "x", "BIDSVersion": "1.9.0"}')
    out, work = tmp_path / "out", tmp_path / "work"
    line = [
        str(raw),
        str(out),
        "participant",
        "--fs-no-reconall",
        "--anat-only",
        "--sloppy",
        "--n-threads",
        "4",
    ]
    line += ["-w", str(work), "--templates", str(templates.folder)]
    line += ["--output-spaces", "MNI152NLin2009cAsym:res-2", "T1w", "--mem", "500"]
    assert cli.main(line) == 1
    said = capsys.readouterr().err
    assert "sub-02 is left out: no T1w image" in said and "sub-03 failed" in said
    assert "1 of 3 done" in said
    assert "sub-01_ses-1 needs about 0.8 GB of memory and --mem gives 0.5" in said
    # The corrected defects by name; what each does is in the log
    assert "in the original programs corrected: " in said and "ITK-50" in said
    assert "k-means" not in said and "PIPE-96" in said
    names = {p.name for p in (out / "sub-01" / "anat").iterdir()}
    assert len(names) == 28 and "sub-01_space-MNI152NLin2009cAsym_res-2_dseg.nii.gz" in names
    assert (out / "dataset_description.json").is_file() and (out / ".bidsignore").is_file()
    (log,) = (out / "sub-01" / "ses-1" / "log").iterdir()
    record = json.loads((log / "larmorprepx.json").read_text())
    stages = ["reference", "brain", "tissues", "normalization", "standard"]
    assert [s["Name"] for s in record["Stages"]] == stages and record["Error"] is None
    assert record["Inputs"] == {"t1w": ["sub-01/anat/sub-01_T1w.nii.gz"]}
    assert "ITK-50" in record["UpstreamDefects"]["Entries"]
    assert "k-means" in (log / "larmorprepx.log").read_text(encoding="utf-8")
    assert record["Command"][:3] == ["larmorprepx", "<dataset>", "<output>"]
    # every template file it read, by its contents: the same name may hold another image tomorrow
    assert {n.split("/")[0] for n in record["Templates"]} == {"tpl-OASIS30ANTs", "tpl-MNI152NLin2009cAsym"}  # fmt: skip
    assert all(len(digest) == 64 for digest in record["Templates"].values())
    (failed,) = (out / "sub-03" / "log").iterdir()
    assert json.loads((failed / "larmorprepx.json").read_text())["Error"] is not None
    # Nothing tells where on this computer the run was
    for text in [*log.iterdir(), *failed.iterdir(), *(out / "sub-01" / "anat").glob("*.json")]:
        assert str(tmp_path) not in text.read_text(encoding="utf-8"), text

    # Another output on the anatomy of this one: nothing of it is made again, or written again
    again = [str(raw), str(tmp_path / "again"), *line[2:], "--participant-label", "01"]
    again[again.index("-w") + 1] = str(tmp_path / "w2")
    assert cli.main([*again, "--derivatives", f"first={out}"]) == 0
    said = capsys.readouterr().err
    assert "from earlier runs (--derivatives): t1w, mask, segmentation, gm, wm, csf, to MNI152NLin2009cAsym" in said  # fmt: skip
    made = {p.name for p in (tmp_path / "again/sub-01/anat").iterdir()}
    assert made == {n for n in names if "_res-2_" in n}
    for name in made:
        if name.endswith(".gz"):
            one, two = (lx.load(o / "sub-01/anat" / name) for o in (out, tmp_path / "again"))
            np.testing.assert_array_equal(one.data, two.data)
    (log,) = (tmp_path / "again/sub-01/ses-1/log").iterdir()
    record = json.loads((log / "larmorprepx.json").read_text())
    assert [s["Name"] for s in record["Stages"]] == ["given", "taken", "standard"]
    assert record["Derivatives"]["mask"] == "<first>/sub-01/anat/sub-01_desc-brain_mask.nii.gz"
    about = json.loads((tmp_path / "again/dataset_description.json").read_text())
    assert about["DatasetLinks"]["first"] == "../out"

    # A mask alone, drawn by somebody: it is used as it is, and what follows from it is made
    drawn = tmp_path / "drawn/sub-01/anat"
    drawn.mkdir(parents=True)
    mask = lx.load(out / "sub-01/anat/sub-01_desc-brain_mask.nii.gz")
    values = np.array(mask.data)
    values[: SIZE // 2] = 0
    lx.save(mask.with_data(values), drawn / "sub-01_desc-brain_mask.nii.gz")
    again[1] = str(tmp_path / "half")
    assert cli.main([*again, "-d", f"first={out}", str(tmp_path / "drawn")]) == 0
    assert "sub-01_dseg.nii.gz" not in {p.name for p in (tmp_path / "half/sub-01/anat").iterdir()}
    again[1] = str(tmp_path / "alone")
    assert cli.main([*again, "-d", str(tmp_path / "drawn")]) == 0
    made = {p.name for p in (tmp_path / "alone/sub-01/anat").iterdir()}
    assert names - made == {"sub-01_desc-brain_mask.nii.gz", "sub-01_desc-brain_mask.json"}
    tissues = np.asarray(lx.load(tmp_path / "alone/sub-01/anat/sub-01_dseg.nii.gz").data)
    assert not tissues[: SIZE // 2].any() and tissues[SIZE // 2 :].any()

    before = {p: p.read_bytes() for p in (out / "sub-01" / "anat").iterdir()}
    assert cli.main([*line, "--participant-label", "01"]) == 0
    said = capsys.readouterr().err
    assert "normalization: there already" in said and "ITK-50" in said
    assert "Changing" not in said  # the data sink's own words
    assert {p: p.read_bytes() for p in (out / "sub-01" / "anat").iterdir()} == before


def test_what_earlier_runs_left(tmp_path):
    """Which file is what, by its name; a later folder goes before an earlier one; a way without its way back is none."""
    first, second = tmp_path / "a", tmp_path / "b"

    def put(folder: Path, *names: str) -> None:
        folder.mkdir(parents=True, exist_ok=True)
        for name in names:
            (folder / name).touch()

    put(
        first / "sub-01/anat", "sub-01_acq-x_desc-preproc_T1w.nii.gz", "sub-01_acq-x_desc-preproc_T1w.json",
        "sub-01_acq-x_space-MNI152NLin2009cAsym_res-2_desc-preproc_T1w.nii.gz", "sub-01_desc-brain_mask.nii.gz",
        "sub-01_label-GM_probseg.nii.gz", "sub-01_label-WM_probseg.nii.gz", "sub-01_desc-aseg_dseg.nii.gz",
        "sub-01_from-T1w_to-MNIPediatricAsym+3_mode-image_xfm.h5", "sub-01_from-T1w_to-MNI152NLin6Asym_mode-image_xfm.h5",
        "sub-01_from-MNI152NLin6Asym_to-T1w_mode-image_xfm.h5", "sub-01_from-T1w_to-fsnative_mode-image_xfm.txt",
        "sub-01_from-fsnative_to-T1w_mode-image_xfm.txt", "sub-01_hemi-L_space-fsLR_desc-msmsulc_sphere.surf.gii",
        "sub-01_hemi-R_space-fsLR_desc-msmsulc_sphere.surf.gii", "sub-01_hemi-L_space-fsLR_desc-reg_sphere.surf.gii",
    )  # fmt: skip
    put(second / "sub-01/anat", "sub-01_desc-brain_mask.nii.gz")
    put(second / "sub-01/ses-2/anat", "sub-01_ses-2_dseg.nii.gz")
    folders, spaces = {"a": first, "b": second}, ["MNIPediatricAsym+3", "MNI152NLin6Asym"]
    found = precomputed.find(folders, "01", None, spaces)
    assert set(found.files) == {"t1w", "mask", "to MNI152NLin6Asym", "from MNI152NLin6Asym", "to fsnative", "from fsnative"}  # fmt: skip
    assert found.files["t1w"].name == "sub-01_acq-x_desc-preproc_T1w.nii.gz"
    assert found.files["mask"].is_relative_to(second) and found.probabilities is None
    assert found.both("MNIPediatricAsym+3") is None and found.folds is not None
    assert precomputed.find(folders, "02", None, spaces) == precomputed.Found()
    assert set(precomputed.find({"b": second}, "01", "2", spaces).files) == {"segmentation"}
    put(first / "sub-01/anat", "sub-01_run-2_desc-preproc_T1w.nii.gz")
    with pytest.raises(precomputed.PrecomputedError, match="a: 2 files are t1w"):
        precomputed.find(folders, "01", None, spaces)
    grid, other = (_save(tmp_path / f"{n}.nii.gz", np.ones((n, 4, 4)), np.eye(4)) for n in (4, 5))
    with pytest.raises(precomputed.PrecomputedError, match="does not lie on the grid"):
        precomputed.take(grid, other, out_dir=tmp_path, settings=FIX)


def test_the_command_with_functional_images(tmp_path, templates, capsys):
    """The same with a functional run; a participant without one is left out."""
    raw = tmp_path / "data" / "raw"
    head, inside, white = _head(shift=(0.6, -0.8, 0.4), scale=1.04, seed=7)
    noise = np.random.default_rng(3).random((*head.shape, 8)) * 20
    bold = _functional(head, inside, white)[..., None] + noise.astype(np.float32)
    for name in ("01", "02"):
        path = raw / f"sub-{name}" / "anat" / f"sub-{name}_T1w.nii.gz"
        path.parent.mkdir(parents=True)
        _save(path, head, HEAD_AFFINE)
    func = raw / "sub-01" / "func"
    func.mkdir()
    for task, data in (("rest", bold), ("more", bold[..., ::-1])):
        _save(func / f"sub-01_task-{task}_bold.nii.gz", data, HEAD_AFFINE)
        about = {"RepetitionTime": 2.0, "TaskName": task, "ImageComments": "x"}
        (func / f"sub-01_task-{task}_bold.json").write_text(json.dumps(about))
    (raw / "dataset_description.json").write_text('{"Name": "x", "BIDSVersion": "1.9.0"}')
    out, work = tmp_path / "elsewhere" / "out", tmp_path / "work"
    line = [
        str(raw),
        str(out),
        "participant",
        "--fs-no-reconall",
        "--sloppy",
        "--n-threads",
        "4",
        "-w",
        str(work),
    ]
    line += [
        "--templates",
        str(templates.folder),
        "--output-spaces",
        "MNI152NLin2009cAsym:res-2",
        "func",
    ]
    assert cli.main(line) == 1
    said = capsys.readouterr().err
    assert ", the volume alone; output spaces" in said and "task-rest: no field map" in said
    assert "sub-02 is left out: no functional run to process" in said and "1 of 2 done" in said
    assert "2 functional runs, 0 field maps, the volume alone; output spaces: " in said
    assert "task-more: confounds: " in said
    # the raw dataset lies neither beside the output nor around it
    assert "add DatasetLinks.raw" in said
    names = {p.name for p in (out / "sub-01" / "func").glob("*_task-rest_*")}
    names = {n.removeprefix("sub-01_task-rest_") for n in names}
    names = {n for n in names if not n.endswith(".json")}
    space = "space-MNI152NLin2009cAsym_res-2_"
    assert names == {
        "desc-hmc_boldref.nii.gz", "desc-coreg_boldref.nii.gz", "desc-brain_mask.nii.gz",
        "desc-preproc_bold.nii.gz", f"{space}desc-preproc_bold.nii.gz", f"{space}boldref.nii.gz",
        f"{space}desc-brain_mask.nii.gz", "desc-confounds_timeseries.tsv",
        "from-orig_to-boldref_mode-image_desc-hmc_xfm.txt",
        "from-boldref_to-T1w_mode-image_desc-coreg_xfm.txt",
    }  # fmt: skip
    (log,) = (out / "sub-01" / "log").iterdir()
    record = json.loads((log / "larmorprepx.json").read_text())
    stages = ["reference", "brain", "tissues", "normalization", "standard", "boldref", "motion"]
    stages += ["boldmask", "coreg", "native", "space", "confounds"]
    assert [s["Name"] for s in record["Stages"]] == [*stages, *stages[5:]] and record[
        "Error"
    ] is None
    assert record["Inputs"]["bold"] == [
        f"sub-01/func/sub-01_task-{t}_bold.nii.gz" for t in ("more", "rest")
    ]
    for text in [*log.iterdir(), *(out / "sub-01" / "func").glob("*.json")]:
        assert str(tmp_path) not in text.read_text(encoding="utf-8"), text
    # the brain in the template's space is where the template has it (with a rim of this thin skull)
    laid = np.asarray(
        lx.load(out / f"sub-01/func/sub-01_task-rest_{space}desc-brain_mask.nii.gz").data
    )
    assert _dice(laid > 0, _head(seed=5)[1]) > 0.7
    # one processor, one run after the other: the same, but for what the anatomy has already
    again = tmp_path / "again"
    words = [w if w != str(out) else str(again) for w in line]
    words[words.index("4")] = "1"
    for made in (
        work.glob("sub-01/bold*"),
        work.glob("sub-01/space*"),
        work.glob("sub-01/confounds*"),
    ):
        for folder in made:
            shutil.rmtree(folder)
    assert cli.main([*words, "--participant-label", "01", "--report-pilot"]) == 0
    said = capsys.readouterr().err
    assert "at a time" not in said and "report: " in said
    # the report (test_larmorprepx_report.py): what no file says of a run stands in the run's record
    (log,) = (again / "sub-01" / "log").iterdir()
    record = json.loads((log / "larmorprepx.json").read_text())
    assert record["Runs"]["task-rest"]["Volumes"] == 8 and record["Runs"]["task-rest"]["Orientation"] == "RAS"  # fmt: skip
    assert record["Anatomy"]["Images"] == ["sub-01_T1w.nii.gz"]
    assert {s["Of"] for s in record["Stages"]} == {"sub-01", "task-more", "task-rest"}
    page = (again / "sub-01_report.html").read_text("utf-8")
    assert "not corrected: no field map" in page and str(tmp_path) not in page
    assert not (out / "sub-01_report.html").exists()
    for path in (out / "sub-01" / "func").iterdir():
        other = again / path.relative_to(out)
        if path.name.endswith(".nii.gz"):
            np.testing.assert_array_equal(*(np.asarray(lx.load(p).data) for p in (path, other)))
        else:
            assert path.read_bytes() == other.read_bytes(), path.name


def test_participants_side_by_side(tmp_path, templates, capsys):
    """Two anatomies at once, each in a process of its own: the same files as one after the other, each participant's messages in its
    own log, and a third whose T1w is no image does not stop them."""
    raw = tmp_path / "raw"
    for i, name in enumerate(("01", "02", "03")):
        anat = raw / f"sub-{name}" / "anat"
        anat.mkdir(parents=True)
        _save(
            anat / f"sub-{name}_T1w.nii.gz",
            _head(seed=i)[0].astype(np.int16),
            _affine((3, 3, 3), (-50, -50, -50)),
        )
    (raw / "sub-03" / "anat" / "sub-03_T1w.nii.gz").write_bytes(b"no image")
    (raw / "dataset_description.json").write_text('{"Name": "x", "BIDSVersion": "1.9.0"}')

    def command(name: str, threads: int, *words: str) -> tuple[int, str]:
        line = [
            str(raw),
            str(tmp_path / name),
            "participant",
            "--fs-no-reconall",
            "--sloppy",
            "--anat-only",
            *words,
        ]
        line += ["--n-threads", str(threads), "-w", str(tmp_path / f"work {name}")]
        code = cli.main([*line, "--templates", str(templates.folder)])
        return code, capsys.readouterr().err

    code, said = command("both", 8)
    assert code == 1 and "2 of 3 done" in said and "sub-03 failed" in said
    assert "sub-01: reference ..." in said and "sub-02: reference ..." in said
    code, _ = command("one", 1, "--participant-label", "02")
    assert code == 0
    anat = tmp_path / "both" / "sub-02" / "anat"
    for path in anat.iterdir():
        assert path.read_bytes() == (tmp_path / "one" / "sub-02" / "anat" / path.name).read_bytes()
    for name, other in (("01", "02"), ("02", "01")):
        (log,) = (tmp_path / "both" / f"sub-{name}" / "log").iterdir()
        text = (log / "larmorprepx.log").read_text("utf-8")
        assert f"sub-{name}: done, " in text and f"sub-{other}" not in text
        assert json.loads((log / "larmorprepx.json").read_text("utf-8"))["Error"] is None
    (log,) = (tmp_path / "both" / "sub-03" / "log").iterdir()
    assert (log / "crash.txt").is_file()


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


@pytest.mark.parametrize(("mode", "says"), ((FIX, True), (REPRODUCE, False)))
def test_an_image_without_its_skull_says_so(tmp_path, templates, mode, says):
    """PIPE-99: sMRIPrep's JSON file says "SkullStripped": false of every T1w."""
    image = tmp_path / "raw" / "sub-01" / "anat" / "sub-01_T1w.nii.gz"
    image.parent.mkdir(parents=True)
    _save(image, np.zeros((4, 4, 4), np.float32), np.eye(4))
    reference = anatomy.Reference(image, (image,), (), (), (1, 1, 1), (4, 4, 4), None)
    made = anatomy.Anatomy(
        reference, brain.Brain(*[image] * 5), anatomy.Tissues(*[image] * 4), (), skull_stripped=True
    )
    out = Derivatives(tmp_path / "out", templates, mode, tmp_path / "raw")
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-99"):
        out.anatomy(made)
    sidecar = tmp_path / "out/sub-01/anat/sub-01_desc-preproc_T1w.json"
    assert json.loads(sidecar.read_text())["SkullStripped"] is says


def test_a_registration_that_went_astray(tmp_path):
    head, _, _ = _head(seed=1)
    moved, _, _ = _head(shift=(2, 0, 0), seed=2)
    images = [_save(tmp_path / f"{i}.nii.gz", v, HEAD_AFFINE) for i, v in enumerate((head, moved))]
    # the second head lies 2 voxels to the right: 5 mm
    for shift, wrong in ((-ZOOM * 2, []), (ZOOM * 2, [1]), (0.0, [])):
        back = np.eye(4)
        back[0, 3] = shift
        assert anatomy.astray(images, [np.eye(4), back], FIX) == wrong
        # the same seen from a reference that is neither of them
        middle = np.eye(4)
        middle[:3, 3] = (1, 2, 3)
        assert anatomy.astray(images, [middle, middle @ back], FIX) == wrong


@pytest.mark.parametrize("longitudinal", (False, True))
@pytest.mark.parametrize("mode", (FIX, REPRODUCE))
def test_an_astray_image_stays_where_it_was(tmp_path, monkeypatch, longitudinal, mode):
    """PIPE-95: what is averaged, and with which transforms (the program itself is not run)."""
    from larmorx.pipelines.larmorprepx import robust

    head, _, _ = _head(seed=1)
    images = [
        _save(tmp_path / f"conformed{i}.nii.gz", _head(seed=i)[0], HEAD_AFFINE) for i in (1, 2, 3)
    ]
    wrong, right, middle = np.eye(4), np.eye(4), np.eye(4)
    wrong[:3, 3], right[:3, 3], middle[:3, 3] = (0, 25, 0), (0.1, 0, 0), (0, 0, 0.1)
    calls = []

    def program(images, template, words, settings):
        calls.append((len(images), words))
        lx.save(Image(np.asfortranarray(head), HEAD_AFFINE), template)
        if "--lta" in words:
            found = [np.eye(4), wrong, right] if len(images) == 3 else [middle, middle @ right]
            for path, matrix in zip(words[words.index("--lta") + 1 :], found, strict=True):
                robust.write_lta(matrix, lx.load(images[0]), lx.load(images[0]), Path(path))
        else:
            for path in words[words.index("--ixforms") + 1 : words.index("--iscalein")]:
                calls.append(robust.read_lta(path))
            scales = [float(Path(p).read_text()) for p in words[words.index("--iscalein") + 1 :]]
            # each image's median in the head brought to the first one's (N4 left them apart)
            levels = [np.asarray(lx.load(p).data) for p in images]
            levels = [np.median(v[v > v.mean()]) for v in levels]
            np.testing.assert_allclose(np.multiply(scales, levels), levels[0], rtol=1e-6)
        return tools.Tool("mri_robust_template", "replica", "larmorx-freesurfer", "0")

    monkeypatch.setattr(robust, "_run", program)
    out = tmp_path / "out"
    out.mkdir()
    with pytest.warns(lx.UpstreamDefectWarning, match=r"PIPE-95.*1 of 3.*second_T1w"):
        average, transforms, _ = anatomy._average(
            images, longitudinal, out, mode, ["first_T1w", "second_T1w", "third_T1w"]
        )
    assert {p.name for p in out.iterdir()} == {average.name, *(t.name for t in transforms)}
    start = middle if longitudinal else np.eye(4)
    expected = [start, start, start @ right]
    if mode is REPRODUCE:
        assert len(calls) == 1
        expected = [np.eye(4), wrong, right]
    else:
        assert [c[0] for c in calls if isinstance(c, tuple)] == [3, *([2] * longitudinal), 3]
        for given, matrix in zip(
            [c for c in calls if not isinstance(c, tuple)], expected, strict=True
        ):
            np.testing.assert_allclose(given, matrix)
    for path, matrix in zip(transforms, expected, strict=True):
        (t,) = lx.transforms.read(path)
        shift = -np.linalg.inv(matrix)[:3, 3] * (1, 1, -1)
        np.testing.assert_allclose(t.parameters[9:], shift, atol=1e-6)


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


@pytest.fixture
def no_clean_room(monkeypatch):
    """``mri_robust_template`` as if it had no clean room (it has one since 2026-12-25)."""
    known = dict(tools._replica.registry())
    key = ("freesurfer", "mri_robust_template")
    known[key] = dataclasses.replace(known[key], original=False)
    monkeypatch.setattr(tools._replica, "registry", lambda: known)
    monkeypatch.setattr(tools, "_said", set())


def test_clean_rooms_by_default(no_replica, tmp_path, templates, caplog):
    name, tool = tools.port("fsl", "fast", FIX)
    assert name == tool.port == "clean-room" and tool.package == "larmorx"
    replicas = dataclasses.replace(FIX, implementation="replica")
    with pytest.raises(tools.MissingToolError, match="fast"):
        tools.check([("fsl", "fast", "the tissues")], replicas)
    # Several T1w images: the clean room of FreeSurfer's program averages them
    assert tools.port("freesurfer", "mri_robust_template", FIX)[0] == "clean-room"
    needed = [("freesurfer", "mri_robust_template", "2 T1w images to average")]
    tools.check(needed, FIX)
    with pytest.raises(tools.MissingToolError, match="larmorx-freesurfer"):
        tools.check(needed, replicas)


def test_a_program_that_cannot_run_stops_before_any_work(
    no_replica, no_clean_room, tmp_path, templates
):
    paths = [_save(tmp_path / f"{i}.nii", np.ones((4, 4, 4), np.float32), np.eye(4)) for i in "ab"]
    work = Work(tmp_path / "work")
    with pytest.raises(tools.MissingToolError, match=r"mri_robust_template \(2 T1w images"):
        fit_anatomy(paths, [Space("MNI152NLin2009cAsym")], templates, work, FIX)
    assert not (tmp_path / "work").exists()


def test_a_replica_that_must_run_is_said_once(no_clean_room, monkeypatch, caplog):
    made = lx.Implementation("replica", "larmorx-freesurfer", "9.9", "LicenseRef-FreeSurfer")

    class Chosen:
        def implementation(self):
            return made

    monkeypatch.setattr(tools._replica, "select", lambda *_: Chosen())
    with caplog.at_level(logging.WARNING):
        for _ in range(2):
            name, tool = tools.port("freesurfer", "mri_robust_template", FIX)
    assert name == "replica" and tool.version == "9.9"
    assert sum("no clean room yet" in r.message for r in caplog.records) == 1


def test_two_images_are_averaged_by_the_clean_room(no_replica, tmp_path):
    """larmorprepx's own call of ``mri_robust_template``, whatever folder the process stands in."""
    from larmorx.pipelines.larmorprepx.robust import robust_template

    x, y, z = np.meshgrid(*[np.arange(32) - 15.5] * 3, indexing="ij")
    head = 80 * (abs(x) + abs(y) * 0.8 + abs(z) * 0.9 < 11) + 40 * (
        abs(x - 2) + abs(y) + abs(z) < 5
    )
    paths = [
        _save(tmp_path / f"{i}.nii.gz", np.roll(head, 2 * i, 0).astype(np.float32), np.eye(4))
        for i in range(2)
    ]
    out = tmp_path / "with blank"
    out.mkdir()
    average, matrices, tool = robust_template(paths, out, unbiased=False, settings=FIX)
    assert tool.port == "clean-room" and average.parent == out
    assert sorted(p.name for p in out.iterdir()) == ["robust.nii.gz"]
    np.testing.assert_allclose(matrices[0], np.eye(4), atol=1e-6)
    np.testing.assert_allclose(matrices[1], [[1, 0, 0, -2], *np.eye(4)[1:]], atol=0.05)
    assert abs(np.asarray(lx.load(average).data) - head).max() < 8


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
