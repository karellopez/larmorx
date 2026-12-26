# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's functional images from the dataset to the output folder, on a small made-up head: which
runs there are, their field maps, their echoes, their files (no data, no network). The stages up to the
registration to the T1w are in test_larmorprepx_bold.py."""

from __future__ import annotations

import dataclasses
import json
import warnings
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx
from larmorx.image import Image
from larmorx.pipelines.larmorprepx import anatomy, brain, functional, participants, series
from larmorx.pipelines.larmorprepx.derivatives import Derivatives, timing
from larmorx.pipelines.larmorprepx.distortion import Correction, Fieldmap
from larmorx.pipelines.larmorprepx.estimators import fmriprep_layout
from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings
from larmorx.pipelines.larmorprepx.templates import Space, templates_of
from larmorx.pipelines.larmorprepx.work import Work

FIX = Settings(n_threads=2)
REPRODUCE = dataclasses.replace(FIX, upstream_defects="reproduce", versions=FMRIPREP_25_2_6)
SIZE, ZOOM = 32, 3.0
AFFINE = np.diag([ZOOM, ZOOM, ZOOM, 1.0])
AFFINE[:3, 3] = -(SIZE - 1) / 2 * ZOOM
AXIS = (np.arange(SIZE) - (SIZE - 1) / 2) * ZOOM
X, Y, Z = np.meshgrid(AXIS, AXIS, AXIS, indexing="ij")
RADIUS = (X / 0.75) ** 2 + (Y / 1.05) ** 2 + (Z / 0.85) ** 2
IDENTITY = """#Insight Transform File V1.0
#Transform 0
Transform: AffineTransform_double_3_3
Parameters: 1 0 0 0 1 0 0 0 1 {} {} {}
FixedParameters: 0 0 0
"""


def _head(levels, seed: int = 0) -> np.ndarray:
    """Nested ellipsoids: scalp, skull, grey matter (two lumps of it in the white), white matter."""
    out = np.zeros(RADIUS.shape)
    for radius, value in zip((44, 38, 33, 22), levels, strict=True):
        out[radius**2 > RADIUS] = value
    for x, y, z in ((17, 2, 8), (-13, 15, -7)):
        out[(X - x) ** 2 + (Y - y) ** 2 + (Z - z) ** 2 < 81] = levels[2]
    return (out + np.random.default_rng(seed).random(out.shape) * 8).astype(np.float32)


T1W, BOLD = (300, 20, 180, 280), (120, 40, 700, 500)


def _save(path: Path, data: np.ndarray, about: dict | None = None, affine=AFFINE) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    lx.save(Image(np.asfortranarray(data), affine), path)
    if about is not None:
        path.with_name(path.name.replace(".nii.gz", ".json")).write_text(json.dumps(about), "utf-8")
    return path


def _dataset(folder: Path) -> Path:
    folder.mkdir(parents=True)
    about = {"Name": "made up", "BIDSVersion": "1.9.0"}
    (folder / "dataset_description.json").write_text(json.dumps(about), "utf-8")
    return folder


@pytest.fixture(autouse=True)
def quiet():
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", lx.UpstreamDefectWarning)
        yield


# -- the runs ------------------------------------------------------------------------------------


def _runs(folder: Path, **options) -> list[participants.BoldRun]:
    layout = fmriprep_layout(folder)
    (group,) = participants.groups(layout, ["01"])
    group = participants.collect(layout, group, task=options.pop("task", None))
    return participants.functional_runs(layout, group, **options)


def test_runs_and_their_echoes(tmp_path):
    """The echoes by their times, whatever their numbers; each run's own single-band reference."""
    data, small = _dataset(tmp_path / "d"), np.zeros((4, 4, 4, 7), np.int16)
    func = data / "sub-01" / "func"
    for echo, te in ((1, 0.05), (2, 0.01), (3, 0.03)):
        about = {"RepetitionTime": 2.0, "EchoTime": te}
        _save(func / f"sub-01_task-a_run-1_echo-{echo}_bold.nii.gz", small, about)
        _save(func / f"sub-01_task-a_run-1_echo-{echo}_sbref.nii.gz", small[..., 0], about)
    _save(func / "sub-01_task-b_bold.nii.gz", small, {"RepetitionTime": 1.0})
    first, second = _runs(data)
    assert first.name == "task-a_run-1" and first.multi_echo
    assert [m["EchoTime"] for m in first.metadata] == [0.01, 0.03, 0.05]
    assert first.file.name == "sub-01_task-a_run-1_echo-2_bold.nii.gz"
    assert [p.name.split("_")[3] for p in first.sbref] == ["echo-2", "echo-3", "echo-1"]
    assert second.name == "task-b" and not second.multi_echo and second.sbref == ()
    assert [r.name for r in _runs(data, task="b")] == ["task-b"]
    assert _runs(data, use_sbref=False)[0].sbref == ()
    (one,) = _runs(data, echo=3)
    assert one.name == "task-a_run-1_echo-3" and not one.multi_echo


def test_two_echoes_are_refused(tmp_path):
    """PIPE-104: fMRIPrep would write both under one name."""
    data, small = _dataset(tmp_path / "d"), np.zeros((4, 4, 4, 7), np.int16)
    for echo in (1, 2):
        about = {"RepetitionTime": 2.0, "EchoTime": echo / 100}
        _save(data / "sub-01/func" / f"sub-01_task-a_echo-{echo}_bold.nii.gz", small, about)
    with pytest.raises(participants.ParticipantError, match=r"two echoes.*--echo-idx \(PIPE-104"):
        _runs(data)
    assert len(_runs(data, echo=2)) == 1


def _plan(folder: Path, options=None, settings=FIX) -> functional.Plan:
    layout = fmriprep_layout(folder)
    (group,) = participants.groups(layout, ["01"])
    return functional.plan(
        layout, participants.collect(layout, group), options or functional.Options(), settings
    )


def test_what_cannot_be_processed(tmp_path, caplog):
    data = _dataset(tmp_path / "d")
    short, long = (np.zeros((4, 4, 4, n), np.int16) for n in (5, 6))
    func = data / "sub-01" / "func"
    with pytest.raises(participants.ParticipantError, match="no functional run"):
        _plan(data / ".." / "d") if func.exists() else functional.plan(
            fmriprep_layout(data), participants.Group("01", None), functional.Options(), FIX
        )
    _save(func / "sub-01_task-a_bold.nii.gz", short, {"RepetitionTime": 2.0})
    with pytest.raises(participants.ParticipantError, match="no functional run"):
        _plan(data)
    _save(func / "sub-01_task-b_bold.nii.gz", long, {"RepetitionTime": 2.0})
    with caplog.at_level("WARNING", "larmorx.larmorprepx"):
        assert [r.name for r in _plan(data).runs] == ["task-b"]
    assert "sub-01_task-a_bold.nii.gz has 5 volumes" in caplog.text
    assert len(_plan(data, settings=dataclasses.replace(FIX, sloppy=True)).runs) == 2
    _save(func / "sub-01_task-c_bold.nii.gz", long, {})
    with pytest.raises(participants.ParticipantError, match=r"task-c.*have no RepetitionTime"):
        _plan(data)


@pytest.mark.parametrize(
    ("words", "message"),
    (
        ({"SliceTiming": [0, 1, 0]}, "has 4 slices, and its metadata name 3 times"),
        ({"SliceTiming": [0, 1, 0, 1], "SliceEncodingDirection": "j"}, "slices lie along 'j'"),
    ),
)
def test_slice_times_that_fit_no_slice(tmp_path, words, message):
    data, small = _dataset(tmp_path / "d"), np.zeros((4, 4, 4, 7), np.int16)
    about = {"RepetitionTime": 2.0, **words}
    _save(data / "sub-01/func/sub-01_task-a_bold.nii.gz", small, about)
    with pytest.raises(participants.ParticipantError, match=f"{message}.*--ignore slicetiming"):
        _plan(data)
    assert len(_plan(data, functional.Options(slice_timing=False)).runs) == 1


def test_echoes_of_different_sizes(tmp_path):
    data = _dataset(tmp_path / "d")
    for echo in (1, 2, 3):
        about = {"RepetitionTime": 2.0, "EchoTime": echo / 100}
        small = np.zeros((4, 4, 3 + (echo == 3), 7), np.int16)
        _save(data / "sub-01/func" / f"sub-01_task-a_echo-{echo}_bold.nii.gz", small, about)
    with pytest.raises(participants.ParticipantError, match="echoes of task-a differ in size"):
        _plan(data)


def test_a_missing_readout_time_is_said_before_any_work(tmp_path):
    """PIPE-20, and sdcflows' own check of the images a field map is made from."""
    data, small = _dataset(tmp_path / "d"), np.zeros((4, 4, 4, 7), np.int16)
    run = {"RepetitionTime": 2.0, "PhaseEncodingDirection": "j-"}
    _save(data / "sub-01/func/sub-01_task-a_bold.nii.gz", small, run)
    fmap, words = data / "sub-01/fmap", {"IntendedFor": ["func/sub-01_task-a_bold.nii.gz"]}
    _save(fmap / "sub-01_fieldmap.nii.gz", small[..., 0], {**words, "Units": "Hz"})
    _save(fmap / "sub-01_magnitude.nii.gz", small[..., 0], {})
    with pytest.raises(
        participants.ParticipantError, match=r"readout time.*task-a.*--ignore fieldmaps"
    ):
        _plan(data)
    assert len(_plan(data, functional.Options(fallback_readout=0.05)).estimators) == 1
    assert _plan(data, functional.Options(fieldmaps=False)).of_run == {}
    assert len(_plan(data, settings=REPRODUCE).of_run) == 1  # fMRIPrep goes on, unseen
    for f in fmap.iterdir():
        f.unlink()
    for way, direction in (("AP", "j-"), ("PA", "j")):
        about = {**words, "PhaseEncodingDirection": direction}
        _save(fmap / f"sub-01_dir-{way}_epi.nii.gz", small[..., 0], about)
    with pytest.raises(participants.ParticipantError, match=r"readout.*dir-AP_epi"):
        _plan(data)


# -- when the volumes were taken -------------------------------------------------------------------


@pytest.mark.parametrize(
    ("given", "corrected", "expected"),
    [  # fMRIPrep's own examples
        ({"RepetitionTime": 2}, True, {"RepetitionTime": 2, "SliceTimingCorrected": False}),
        (
            {"RepetitionTime": 2, "SliceTiming": [0.0, 0.2, 0.4, 0.6]}, True,
            {"RepetitionTime": 2, "SliceTimingCorrected": True, "DelayTime": 1.2, "StartTime": 0.3},
        ),
        (
            {"RepetitionTime": 2, "SliceTiming": [0.0, 0.2, 0.4, 0.6]}, False,
            {"RepetitionTime": 2, "SliceTimingCorrected": False, "DelayTime": 1.2},
        ),
        (
            {"VolumeTiming": [0.0, 5.0], "SliceTiming": [0.0, 0.2, 0.4, 0.6, 0.8]}, True,
            {"VolumeTiming": [0.0, 5.0], "SliceTimingCorrected": True, "AcquisitionDuration": 1.0, "StartTime": 0.4},
        ),
        ({"RepetitionTime": 2, "SliceTiming": [0.0]}, True, {"RepetitionTime": 2, "SliceTimingCorrected": False}),
        ({"RepetitionTime": 2, "SliceTiming": []}, True, {"RepetitionTime": 2, "SliceTimingCorrected": False}),
    ],
)  # fmt: skip
def test_timing(given, corrected, expected):
    found = timing(given, corrected, 0.5)
    assert set(found) == set(expected)
    for k, v in expected.items():
        assert found[k] == (v if isinstance(v, bool | list) else pytest.approx(v))


# -- resampling ------------------------------------------------------------------------------------


def _field(folder: Path, name: str = "auto_00000") -> Fieldmap:
    """A field map of about -40 to 40 Hz, as B-spline coefficients."""
    knots = np.zeros((8, 8, 8), np.float32)
    knots[2:6, 2:6, 2:6] = np.random.default_rng(4).random((4, 4, 4)) * 80 - 40
    affine = np.diag([16.0, 16.0, 16.0, 1.0])
    affine[:3, 3] = -56
    coefficients = _save(folder / "coeff.nii.gz", knots, affine=affine)
    reference = _save(folder / "magnitude.nii.gz", _head(BOLD))
    mask = _save(folder / "fmap_mask.nii.gz", (RADIUS < 33**2).astype(np.uint8))
    files = (reference, coefficients, mask)
    return Fieldmap(
        name, "PHASEDIFF", "made up", reference, reference, (coefficients,), mask, folder, files, ()
    )


def _transform(path: Path, x: float = 0, y: float = 0, z: float = 0, volumes: int = 1) -> Path:
    text = IDENTITY.format(x, y, z)
    text += "".join(
        IDENTITY.format(x, y, z).split("\n", 1)[1].replace("#Transform 0", f"#Transform {i}")
        for i in range(1, volumes)
    )
    path.write_text(text, "utf-8")
    return path


def test_the_fallback_reaches_every_space(tmp_path):
    """PIPE-103: without a readout time in the metadata fMRIPrep's series on a template keep their
    distortion; the T1w's do not."""
    raw = _save(tmp_path / "bold.nii.gz", np.stack([_head(BOLD, i) for i in range(3)], axis=3))
    reference = _save(tmp_path / "ref.nii.gz", _head(BOLD))
    mask = _save(tmp_path / "mask.nii.gz", (RADIUS < 33**2).astype(np.uint8))
    way = _transform(tmp_path / "way.txt")
    motion = _transform(tmp_path / "motion.txt", volumes=3)
    about = {"PhaseEncodingDirection": "j-", "RepetitionTime": 2.0}

    def made(settings: Settings, template: bool, fallback: float | None, **words) -> np.ndarray:
        out = tmp_path / f"{settings.upstream_defects}{template}{fallback}{len(words)}"
        out.mkdir()
        about_run = {**about, **words}
        found = series.series_in_space(
            raw, reference, mask, reference, mask, way, way if template else None, motion,
            Correction(_field(tmp_path), way, about_run, False, fallback),
            native=False, out_dir=out, settings=settings,
        )  # fmt: skip
        assert {p.name for p in out.iterdir()} == {
            "bold.nii.gz", "reference.nii.gz", "mask.nii.gz",
        }  # fmt: skip
        return np.asarray(lx.load(found.image).data)

    known = made(FIX, True, None, TotalReadoutTime=0.05)
    assert np.abs(known - np.asarray(lx.load(raw).data)).max() > 50
    np.testing.assert_array_equal(made(FIX, False, 0.05), known)
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-103.*used on the template"):
        np.testing.assert_array_equal(made(FIX, True, 0.05), known)
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-103.*keeps its distortion"):
        theirs = made(REPRODUCE, True, 0.05)
    assert np.abs(theirs - np.asarray(lx.load(raw).data)).max() < 1


# -- the output folder ---------------------------------------------------------------------------------


def test_names_that_hold_everywhere(tmp_path):
    """BIDS' addresses of files, by the nearest folder."""
    raw = _dataset(tmp_path / "raw")
    out = Derivatives(raw / "derivatives" / "x", templates_of(tmp_path / "tf"), FIX, raw)
    assert out.uri(raw / "sub-01/func/a.nii") == "bids:raw:sub-01/func/a.nii"
    assert out.uri(raw / "derivatives/x/sub-01/b.txt") == "bids::sub-01/b.txt"
    assert out.uri(tmp_path / "tf/tpl-A/c.nii") == "bids:templateflow:tpl-A/c.nii"


@pytest.mark.parametrize("settings", (FIX, REPRODUCE))
def test_a_field_maps_files(tmp_path, settings):
    """PIPE-105: the raw images by their place in the dataset, not on this computer."""
    raw, folder = _dataset(tmp_path / "raw"), tmp_path / "work" / "derivatives"
    source = raw / "sub-01" / "fmap" / "sub-01_phasediff.nii.gz"
    made = _field(folder / "sub-01" / "fmap")
    about = folder / "sub-01" / "fmap" / "field.json"
    about.write_text(json.dumps({"Units": "Hz", "RawSources": [str(source)]}), "utf-8")
    made = dataclasses.replace(made, folder=folder, files=(*made.files, about))
    out = Derivatives(tmp_path / "out", templates_of(tmp_path), settings, raw)
    there, written = out.fieldmap(made)
    assert there.reference == tmp_path / "out/sub-01/fmap/magnitude.nii.gz"
    assert all(p.is_file() and p.is_relative_to(tmp_path / "out") for p in written.files.values())
    text = json.loads(written["field.json"].read_text("utf-8"))
    place = str(source) if settings.reproduce else "sub-01/fmap/sub-01_phasediff.nii.gz"
    assert text["RawSources"] == [place] and text["GeneratedBy"][0]["Name"] == "larmorprepx"


# -- everything ------------------------------------------------------------------------------------------


def _templates(folder: Path):
    root = folder / "tpl-MNI152NLin2009cAsym"
    name = "tpl-MNI152NLin2009cAsym_res-0"
    inside = RADIUS < 33**2
    _save(root / f"{name}2_desc-fMRIPrep_boldref.nii.gz", _head(BOLD, 50))
    _save(root / f"{name}2_desc-brain_mask.nii.gz", inside.astype(np.uint8))
    _save(root / f"{name}2_T1w.nii.gz", _head(T1W, 51))
    _save(root / f"{name}1_label-brain_probseg.nii.gz", inside.astype(np.float32))
    about = {"res": {"02": {"zooms": [2.0, 2.0, 2.0]}}}
    (root / "template_description.json").write_text(json.dumps(about), "utf-8")
    return templates_of(folder)


def _anatomy(folder: Path) -> anatomy.Anatomy:
    folder.mkdir()
    inside = RADIUS < 33**2
    t1w = _save(folder / "t1w.nii.gz", _head(T1W, 9))
    mask = _save(folder / "mask.nii.gz", inside.astype(np.uint8))
    white = (RADIUS < 22**2) & (_head(T1W, 9) > 230)
    tissue = [inside & ~white & (RADIUS > 26**2), white, inside & (RADIUS <= 26**2) & ~white]
    maps = [
        _save(folder / f"{k}.nii.gz", t.astype(np.float32))
        for k, t in zip("gwc", tissue, strict=True)
    ]
    labels = _save(folder / "labels.nii.gz", np.where(white, 2, inside).astype(np.int16))
    way = _transform(folder / "way.txt")
    return anatomy.Anatomy(
        anatomy.Reference(t1w, (t1w,), (), (), (3, 3, 3), (SIZE,) * 3, None),
        brain.Brain(t1w, mask, t1w, t1w, labels),
        anatomy.Tissues(labels, *maps),
        (anatomy.Normalization("MNI152NLin2009cAsym", way, way, ""),),
        False,
    )


def test_a_participants_runs(tmp_path):
    """One run with a field map and one of three echoes, from the raw images to fMRIPrep's files; a second time
    everything is read."""
    raw, rng = _dataset(tmp_path / "raw"), np.random.default_rng(1)
    signal = rng.normal(0, 6, (4, 12))

    def volumes(scale: float = 1.0) -> np.ndarray:
        parts = [RADIUS < 22**2, (RADIUS >= 22**2) & (RADIUS < 26**2), RADIUS >= 26**2, X > 0]
        noise = rng.normal(0, 3, (SIZE, SIZE, SIZE, 12)) * (RADIUS < 44**2)[..., None]
        wave = sum(p[..., None] * s for p, s in zip(parts, signal, strict=True))
        inside = (RADIUS < 33**2)[..., None]
        return ((_head(BOLD)[..., None] + wave * inside + noise) * scale).astype(np.float32)

    func, fmap = raw / "sub-01/func", raw / "sub-01/fmap"
    about = {"RepetitionTime": 2.0, "TaskName": "a", "SliceTiming": list(np.arange(SIZE) * 0.05)}
    about |= {"PhaseEncodingDirection": "j-", "TotalReadoutTime": 0.03}
    _save(func / "sub-01_task-a_bold.nii.gz", volumes(), about)
    for echo, te in ((1, 0.012), (2, 0.03), (3, 0.05)):
        data = volumes(float(np.exp(-te / 0.04)))
        words = {"RepetitionTime": 2.0, "TaskName": "b", "EchoTime": te}
        _save(func / f"sub-01_task-b_echo-{echo}_bold.nii.gz", data, words)
    field = (30 * np.exp(-((Y - 40) ** 2 + X**2 + Z**2) / 800)).astype(np.float32)
    for_run = {"IntendedFor": ["func/sub-01_task-a_bold.nii.gz"], "Units": "Hz"}
    _save(fmap / "sub-01_fieldmap.nii.gz", field, for_run)
    _save(fmap / "sub-01_magnitude.nii.gz", _head((20, 20, 700, 700), 7), {})

    todo = _plan(raw)
    assert [r.name for r in todo.runs] == ["task-a", "task-b"] and len(todo.estimators) == 1
    (name,) = todo.of_run.values()
    assert todo.estimators[name].kind == "MAPPED"
    assert {p[1] for p in functional.programs(todo)} >= {"fslmaths", "t2smap", "mcflirt"}

    templates, made = _templates(tmp_path / "tf"), _anatomy(tmp_path / "anat")
    options, space = functional.Options(save_echoes=True), Space("MNI152NLin2009cAsym", None, "2")
    target = functional.Target(space, templates.head(space, 2), made.normalizations[0].to_template)
    histories, written = [], {}
    for _ in range(2):
        work = Work(tmp_path / "work")
        out = Derivatives(tmp_path / "out", templates, FIX, raw)
        maps, files = functional.field_maps(todo, made, out, work, options, FIX)
        assert len(files) == 5
        for run in todo.runs:
            written[run.name] = functional.process_run(
                run, made, maps.get(todo.of_run.get(run.file)), templates.bold(), out, work,
                options, FIX, native=True, in_t1w=True, targets=[target],
            )  # fmt: skip
        histories.append([(d.name, d.read) for d in work.history])
    assert not any(read for _, read in histories[0]) and all(read for _, read in histories[1])

    there = {p.relative_to(tmp_path / "out/sub-01").as_posix() for p in (tmp_path / "out").rglob("*.*") if p.is_file()}  # fmt: skip
    there = {p for p in there if not p.endswith(".json")}
    spaces = ("", "space-T1w_", "space-MNI152NLin2009cAsym_res-2_")
    one = [f"{s}desc-preproc_bold.nii.gz" for s in spaces]
    one += [f"{s}desc-brain_mask.nii.gz" for s in spaces] + [
        f"{s}boldref.nii.gz" for s in spaces[1:]
    ]
    one += ["desc-hmc_boldref.nii.gz", "desc-coreg_boldref.nii.gz", "desc-confounds_timeseries.tsv"]
    one += ["from-orig_to-boldref_mode-image_desc-hmc_xfm.txt"]
    one += ["from-boldref_to-T1w_mode-image_desc-coreg_xfm.txt"]
    maps_of = ["space-boldref_", *spaces[1:]]
    three = [*one, *(f"{s}T2starmap.nii.gz" for s in maps_of)]
    expected = {f"func/sub-01_task-a_{n}" for n in one} | {f"func/sub-01_task-b_{n}" for n in three}
    expected |= {f"func/sub-01_task-b_echo-{i}_desc-preproc_bold.nii.gz" for i in (1, 2, 3)}
    expected |= {"func/sub-01_task-a_from-boldref_to-auto00000_mode-image_desc-fmap_xfm.txt"}
    expected |= {f"fmap/sub-01_fmapid-auto00000_desc-{k}_fieldmap.nii.gz" for k in ("coeff", "magnitude", "preproc")}  # fmt: skip
    expected |= {"fmap/sub-01_fmapid-auto00000_desc-brain_mask.nii.gz"}
    assert there == expected

    # what the files say
    files = written["task-a"]
    text = json.loads(files["series T1w"].with_suffix("").with_suffix(".json").read_text("utf-8"))
    assert text["SliceTimingCorrected"] is True and text["StartTime"] == 0.775
    assert text["SkullStripped"] is False and text["TaskName"] == "a"
    assert text["Sources"][0] == "bids:raw:sub-01/func/sub-01_task-a_bold.nii.gz"
    assert text["Sources"][3].startswith(
        "bids::sub-01/func/sub-01_task-a_from-boldref_to-auto00000"
    )
    tools = [t["Name"] for t in text["GeneratedBy"][0]["Tools"]]
    assert tools == ["mcflirt", "3dTshift", "ResampleSeries"]
    series_a = lx.load(files["series"])
    assert series_a.shape == (SIZE, SIZE, SIZE, 12) and series_a.header.pixdim[4] == 2.0
    # (the field pushes the front of the head by a voxel: the correction moved it)
    before = np.asarray(lx.load(func / "sub-01_task-a_bold.nii.gz").data)[..., 5]
    assert np.abs(np.asarray(series_a.data)[..., 5] - before).max() > 100
    table = np.genfromtxt(files["confounds"], names=True, missing_values="n/a", delimiter="\t")
    assert len(table) == 12 and table["framewise_displacement"][1:].max() < 0.3
    white = np.corrcoef(table["white_matter"], signal[0])[0, 1]
    assert white > 0.8  # (the slices' times mix neighbouring volumes)
    # the decay the echoes were made with
    t2star = np.asarray(lx.load(written["task-b"]["T2*"]).data)
    assert abs(np.median(t2star[RADIUS < 20**2]) - 0.04) < 0.002
    minimal = functional.process_run(
        todo.runs[0], made, maps[name], templates.bold(), out, work, options, FIX, level="minimal"
    )
    assert set(minimal) == {"motion reference", "motion", "to field map", "reference", "mask", "to T1w"}  # fmt: skip
