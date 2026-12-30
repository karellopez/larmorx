# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's report (a pilot), on a made-up participant: one file that needs no network, holds nothing private, and says the numbers that are in
the derivatives. How it looks and what its scripts do in a browser: validation/investigations/larmorprepx-report."""

from __future__ import annotations

import json
import re
from pathlib import Path

import numpy as np
import pytest

from larmorx.image import Image
from larmorx.io import save_nibabel
from larmorx.pipelines.larmorprepx import _gifti, cli
from larmorx.pipelines.larmorprepx.report import (
    FolderError,
    PrivateError,
    grids,
    measure,
    pack,
    private,
    verdicts,
    write_report,
)
from larmorx.pipelines.larmorprepx.report.folder import Folder
from larmorx.pipelines.larmorprepx.templates import templates_of

#: Where people's folders lie (in two parts: a search of this repository for paths of a computer finds none).
HOME = "/" + "home"
#: What a careless header, a command and a log could tell: none of it may be in a report.
SECRETS = ("Jane Roe", "19610203", "roe.jane", "mars-ws17", f"{HOME}/roe.jane", "D:\\studies", "jane@clinic.example")  # fmt: skip
VOLUMES = 30


def _save(path: Path, data: np.ndarray, affine: np.ndarray, about: dict | None = None) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    save_nibabel(Image(data, affine), path, dtype=data.dtype)
    if about is not None:
        side = path.name.split(".")[0] + ".json"
        (path.parent / side).write_text(json.dumps(about), "utf-8")
    return path


def _points(shape, affine):
    return grids.centres(shape, affine).reshape(*shape, 3)


def _depth(p):
    """How deep a point lies in a brain with a few folds: 1 in its middle, 0 at its border (mm in, no unit out)."""
    r = np.sqrt((p[..., 0] / 58) ** 2 + (p[..., 1] / 74) ** 2 + (p[..., 2] / 52) ** 2)
    angle = np.arctan2(p[..., 1], p[..., 0])
    return 1 - r + 0.05 * np.cos(9 * angle) * np.minimum(1, r * 2)


def _maps(p):
    """Grey matter, white matter and fluid at each point."""
    d = _depth(p)
    inside = np.clip(d / 0.04 + 0.5, 0, 1)
    white = np.clip((d - 0.17) / 0.04 + 0.5, 0, 1)
    fluid = np.clip((0.22 - np.sqrt((p[..., 0] / 60) ** 2 + (p[..., 1] / 90) ** 2 + (p[..., 2] / 60) ** 2)) / 0.03 + 0.5, 0, 1)  # fmt: skip
    white = white * (1 - fluid)
    return np.clip(inside - white - fluid, 0, 1), white, fluid, inside


def _itk(path: Path, matrix: np.ndarray) -> None:
    """A linear transform file that carries the points of the T1w (RAS+) by ``matrix``."""
    turn = np.diag([-1.0, -1, 1, 1])
    m = turn @ matrix @ turn
    words = " ".join(repr(float(v)) for v in (*m[:3, :3].ravel(), *m[:3, 3]))
    path.write_text(f"#Insight Transform File V1.0\n#Transform 0\nTransform: AffineTransform_double_3_3\nParameters: {words}\nFixedParameters: 0 0 0\n", "utf-8")  # fmt: skip


def _ball(level: int):
    """A sphere's points and triangles, from an octahedron."""
    points = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]
    points = [np.array(p, float) for p in points]
    faces = [(0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)]
    for _ in range(level):
        middle: dict = {}

        def mid(a, b, middle=middle):
            key = (min(a, b), max(a, b))
            if key not in middle:
                p = points[a] + points[b]
                points.append(p / np.linalg.norm(p))
                middle[key] = len(points) - 1
            return middle[key]

        faces = [
            t
            for a, b, c in faces
            for t in ((a, mid(a, b), mid(a, c)), (b, mid(b, c), mid(a, b)), (c, mid(a, c), mid(b, c)), (mid(a, b), mid(b, c), mid(a, c)))
        ]  # fmt: skip
    return np.array(points), np.array(faces, np.int32)


#: How the made-up run lies on the T1w: 3 mm to the front, turned a little.
WAY = np.array([[0.9998, -0.02, 0, 1.0], [0.02, 0.9998, 0, -3.0], [0, 0, 1, 2.0], [0, 0, 0, 1]])


def derivatives(root: Path, *, by: str = "larmorprepx", func: bool = True) -> Path:
    """A folder of derivatives of one participant, as ``by`` would have left it."""
    anat, runs, fmap = (root / "sub-01" / k for k in ("anat", "func", "fmap"))
    made = {"GeneratedBy": [{"Name": "larmorprepx", "Version": "0", "Stage": "brain-0123456789ab", "Tools": [{"Name": "fast", "Port": "clean-room", "Package": "larmorx", "Version": "0"}]}]} if by == "larmorprepx" else {}  # fmt: skip
    # a header's personal fields, as an image converted without care brings them along
    careless = {**made, "PatientName": SECRETS[0], "PatientBirthDate": SECRETS[1], "StationName": SECRETS[3]}  # fmt: skip
    (root / "dataset_description.json").parent.mkdir(parents=True, exist_ok=True)
    (root / "dataset_description.json").write_text(json.dumps({"Name": "x", "GeneratedBy": [{"Name": by, "Version": "25.2.6"}]}), "utf-8")  # fmt: skip
    affine = np.diag([4.0, 4, 4, 1])
    affine[:3, 3] = (-78, -98, -74)
    shape = (40, 50, 38)
    p = _points(shape, affine)
    grey, white, fluid, inside = _maps(p)
    skull = (_depth(p) < -0.1) & (_depth(p) > -0.35)
    rng = np.random.default_rng(3)
    head = 400 * grey + 620 * white + 120 * fluid + 500 * skull + rng.normal(0, 12, shape)
    mask, tissue = inside > 0.5, np.argmax([1 - inside, grey, white, fluid], axis=0) * (inside > 0.5)  # fmt: skip
    for space in ("", "_space-MNI152NLin2009cAsym_res-2"):
        about = careless if not space else {**made, "SkullStripped": True}
        _save(anat / f"sub-01{space}_desc-preproc_T1w.nii.gz", (np.maximum(head, 0) * (mask if space else 1)).astype(np.float32), affine, about)  # fmt: skip
        _save(anat / f"sub-01{space}_desc-brain_mask.nii.gz", mask.astype(np.uint8), affine, made)
        _save(anat / f"sub-01{space}_dseg.nii.gz", tissue.astype(np.uint8), affine, made)
        for k, v in (("GM", grey), ("WM", white), ("CSF", fluid)):
            _save(anat / f"sub-01{space}_label-{k}_probseg.nii.gz", v.astype(np.float32), affine, made)  # fmt: skip
    codes = np.where(tissue == 1, np.where(p[..., 0] < 0, 1024, 2024), np.where(tissue == 2, 2, np.where(tissue == 3, 4, 0)))  # fmt: skip
    _save(anat / "sub-01_desc-aparcaseg_dseg.nii.gz", codes.astype(np.int16), affine, made)
    aseg = np.where(codes == 1024, 3, np.where(codes == 2024, 42, codes))
    _save(anat / "sub-01_desc-aseg_dseg.nii.gz", aseg.astype(np.int16), affine, made)
    rows = ["index\tname\tcolor", '2\t"Left-Cerebral-White-Matter"\t#f5f5f5', '3\t"Left-Cerebral-Cortex"\t#cd3e4e', '4\t"Left-Lateral-Ventricle"\t#781286', '42\t"Right-Cerebral-Cortex"\t#cd3e4e', '1024\t"ctx-lh-precentral"\t#3c14dc', '2024\t"ctx-rh-precentral"\t#3c14dc']  # fmt: skip
    for k in ("aseg", "aparcaseg"):
        (root / f"desc-{k}_dseg.tsv").write_text("\n".join(rows) + "\n", "utf-8")
    ball, faces = _ball(3)
    for h, side in (("L", -1), ("R", 1)):
        for k, size in (("white", 0.8), ("pial", 0.96), ("inflated", 1.0), ("sphere", 1.7)):
            at = ball * (27, 70, 48) * size + (side * 28, 0, 0) if k != "sphere" else ball * 100
            arrays = [_gifti.Array("NIFTI_INTENT_POINTSET", at.astype(np.float32)), _gifti.Array("NIFTI_INTENT_TRIANGLE", faces, type="NIFTI_TYPE_INT32")]  # fmt: skip
            _gifti.write(_gifti.Gifti(arrays), anat / f"sub-01_hemi-{h}_{k}.surf.gii")
        for k, v in (("sulc", 8 * ball[:, 2]), ("curv", 0.2 * ball[:, 1]), ("thickness", 2.5 + ball[:, 0])):  # fmt: skip
            _gifti.write(_gifti.Gifti([_gifti.Array("NIFTI_INTENT_SHAPE", v.astype(np.float32))]), anat / f"sub-01_hemi-{h}_{k}.shape.gii")  # fmt: skip
    # a run whose first volumes are quiet and whose 12th jumps
    small = np.diag([5.0, 5, 6, 1])
    small[:3, 3] = (-85, -105, -78)
    size = (35, 43, 27)
    q = grids.apply(np.linalg.inv(WAY), _points(size, small).reshape(-1, 3)).reshape(*size, 3)
    g, w, f, held = _maps(q)
    image = 1000 * g + 760 * w + 1400 * f + 40
    series = image[..., None] * (1 + 0.004 * rng.normal(size=(*size, VOLUMES)))
    series[..., 12] *= 1 + 0.05 * np.sign(q[..., 0]) * held
    stem = "sub-01_task-rest"
    if func:
        _save(runs / f"{stem}_desc-preproc_bold.nii.gz", series.astype(np.float32), small, {**careless, "RepetitionTime": 2.0})  # fmt: skip
    _save(runs / f"{stem}_desc-coreg_boldref.nii.gz", image.astype(np.float32), small, made)
    _save(runs / f"{stem}_desc-hmc_boldref.nii.gz", np.roll(image, 1, axis=1).astype(np.float32), small, made)  # fmt: skip
    _save(runs / f"{stem}_desc-brain_mask.nii.gz", (held > 0.5).astype(np.uint8), small, made)
    decay = np.where(held > 0.5, 0.045 + 0.03 * f, 0)
    _save(runs / f"{stem}_space-boldref_T2starmap.nii.gz", decay.astype(np.float32), small, made)
    _itk(runs / f"{stem}_from-boldref_to-T1w_mode-image_desc-coreg_xfm.txt", WAY)
    _itk(runs / f"{stem}_from-boldref_to-auto00000_mode-image_desc-fmap_xfm.txt", np.eye(4))
    fd = np.abs(rng.normal(0.1, 0.03, VOLUMES))
    fd[12], outlier = 1.25, (np.arange(VOLUMES) == 12).astype(float)
    table = {"global_signal": series[held > 0.5].mean(axis=0), "csf": rng.normal(900, 2, VOLUMES), "white_matter": rng.normal(700, 2, VOLUMES), "std_dvars": 1 + 10 * outlier / 10,
             "framewise_displacement": fd, "a_comp_cor_00": rng.normal(size=VOLUMES), "edge_comp_00": rng.normal(size=VOLUMES), "global_signal_derivative1": rng.normal(size=VOLUMES), "motion_outlier00": outlier,
             **{f"{a}_{b}": rng.normal(0, 0.01, VOLUMES) for a in ("trans", "rot") for b in "xyz"}}  # fmt: skip
    lines = ["\t".join(table)]
    lines += ["\t".join("n/a" if k in ("std_dvars", "framewise_displacement") and i == 0 else repr(float(v[i])) for k, v in table.items()) for i in range(VOLUMES)]  # fmt: skip
    (runs / f"{stem}_desc-confounds_timeseries.tsv").write_text("\n".join(lines) + "\n", "utf-8")
    shares = {"a_comp_cor_00": {"Method": "aCompCor", "Mask": "combined", "CumulativeVarianceExplained": 0.51, "Retained": True}}  # fmt: skip
    (runs / f"{stem}_desc-confounds_timeseries.json").write_text(json.dumps(shares), "utf-8")
    name = "sub-01_fmapid-auto00000"
    field = 60 * np.exp(-((q[..., 1] - 60) ** 2 + q[..., 0] ** 2 + (q[..., 2] + 20) ** 2) / 900)
    _save(fmap / f"{name}_desc-preproc_fieldmap.nii.gz", field.astype(np.float32), small, {**careless, "IntendedFor": ["func/sub-01_task-rest_bold.nii.gz"], "RawSources": ["sub-01/fmap/sub-01_phasediff.nii.gz"]})  # fmt: skip
    _save(fmap / f"{name}_desc-magnitude_fieldmap.nii.gz", image.astype(np.float32), small)
    _save(fmap / f"{name}_desc-brain_mask.nii.gz", (held > 0.5).astype(np.uint8), small)
    if by == "larmorprepx":
        _log(root)
    else:
        (root / "sub-01.html").write_text("fMRIPrep's own report", "utf-8")
    return root


def _log(root: Path) -> None:
    log = root / "sub-01/log/20260102-030405_x"
    log.mkdir(parents=True)
    record = {
        "Name": "larmorprepx", "Version": "0", "Threads": 2, "Seconds": 100.0, "Settings": {"upstream_defects": "fix", "random_seed": 0},
        "Command": ["larmorprepx", "<dataset>", "out", "participant", "-w", f"{HOME}/roe.jane/studies/work", "--bids-filter-file", "D:\\studies\\jane\\f.json"],
        "Anatomy": {"Images": ["sub-01_T1w.nii.gz"], "LeftOut": [], "HeaderNote": None, "FieldMaps": {"auto_00000": "PHASEDIFF"}},
        "Runs": {"task-rest": {"Orientation": "LAS", "PhaseEncoding": "Anterior-Posterior", "PhaseEncodingDirection": "j-", "RepetitionTime": 2.0, "DummyScans": 0, "DummyScansFound": 0,
                               "SliceTimingCorrected": True, "FieldMap": "auto_00000", "Registration": {"Program": "bbregister", "DegreesOfFreedom": 6, "FromFirstStep": 1.2}}},
        "Inputs": {"t1w": ["sub-01/anat/sub-01_T1w.nii.gz"]}, "UpstreamDefects": {"Mode": "fix", "Entries": ["PIPE-97"]},
        "Stages": [{"Name": "brain", "Of": "sub-01", "Folder": "brain-0123456789ab", "ReadFromBefore": False, "Seconds": 61.0, "Memory": 2.3}], "Error": None,
    }  # fmt: skip
    (log / "larmorprepx.json").write_text(json.dumps(record), "utf-8")
    lines = [
        "2026-01-02 03:04:05 INFO sub-01: the anatomy",
        f"2026-01-02 03:04:06 WARNING the header of {HOME}/roe.jane/data/x.nii.gz was mended on mars-ws17 by roe.jane (jane@clinic.example)",
        "2026-01-02 03:04:07 DEBUG PIPE-97 (niworkflows N4 of the reference) corrected: the image is shrunk by 2. upstream_defects='reproduce' gives the other",
    ]  # fmt: skip
    (log / "larmorprepx.log").write_text("\n".join(lines) + "\n", "utf-8")


@pytest.fixture(scope="module")
def templates(tmp_path_factory):
    """A folder of templates with the made-up head as MNI152NLin2009cAsym's."""
    root = tmp_path_factory.mktemp("t") / "tpl-MNI152NLin2009cAsym"
    affine = np.diag([4.0, 4, 4, 1])
    affine[:3, 3] = (-78, -98, -74)
    p = _points((40, 50, 38), affine)
    grey, white, fluid, inside = _maps(p)
    _save(root / "tpl-MNI152NLin2009cAsym_res-02_T1w.nii.gz", (400 * grey + 620 * white + 120 * fluid).astype(np.float32), affine)  # fmt: skip
    _save(root / "tpl-MNI152NLin2009cAsym_res-02_desc-brain_mask.nii.gz", (inside > 0.5).astype(np.uint8), affine)  # fmt: skip
    about = {"Name": "MNI", "Identifier": "MNI152NLin2009cAsym", "res": {"02": {"zooms": [4, 4, 4]}}}  # fmt: skip
    (root / "template_description.json").write_text(json.dumps(about), "utf-8")
    return templates_of(root.parent)


@pytest.fixture(scope="module")
def report(tmp_path_factory, templates):
    root = derivatives(tmp_path_factory.mktemp("d") / "out")
    with pytest.MonkeyPatch.context() as m:
        m.setenv("USER", "roe.jane")
        m.setattr("socket.gethostname", lambda: "mars-ws17")
        return write_report(root, "sub-01", templates=templates)


def _doc(report) -> tuple[str, dict, dict[str, str]]:
    page = report.page.read_text("utf-8")
    doc = re.search(r'<script type="application/json" id="doc">(.*?)</script>', page, re.DOTALL)
    assert doc is not None
    blobs = dict(re.findall(r'<script type="text/plain" id="b-([^"]+)">([^<]*)</script>', page))
    return page, json.loads(doc[1]), blobs


def test_the_page_needs_no_network(report):
    page, _, blobs = _doc(report)
    words = page
    for text in blobs.values():
        words = words.replace(text, "")
    assert len(words) > 50_000 and blobs
    # no address of a server, and nothing that would fetch: the policy forbids it as well
    assert not re.search(r"\b(?:https?|wss?|ftp)://", words)
    assert not re.search(r"<(?:link|img|iframe|object|embed|video|audio|source|base)\b", words)
    assert not re.search(r"<script[^>]*\bsrc=|@import|url\((?!data:)|\bfetch\(|XMLHttpRequest|WebSocket|importScripts|sendBeacon", words)  # fmt: skip
    policy = re.search(r'http-equiv="Content-Security-Policy" content="([^"]+)"', page)
    assert policy is not None and "default-src 'none'" in policy[1] and "connect-src" not in policy[1]  # fmt: skip


def test_nothing_private_is_in_it(report):
    for path in (report.page, report.numbers):
        text = path.read_text("utf-8")
        for secret in SECRETS:
            assert secret not in text, (secret, path.name)
        assert "PatientName" not in text and "StationName" not in text
    page = report.page.read_text("utf-8")
    assert "…/work" in page and "…/f.json" in page and "…/x.nii.gz was mended on …" in page
    # what is no folder of a computer stays as it was
    assert private.clean("sub-01/func/x.nii.gz and 3 mm/s, s/he, ~/x, <dataset>/a") == "sub-01/func/x.nii.gz and 3 mm/s, s/he, ~/x, <dataset>/a"  # fmt: skip


@pytest.mark.parametrize("bad", [f"see {HOME}/x/y", r"C:\Users\x\y", "at https://x.org", "x@y.org"])
def test_a_page_that_would_tell_is_not_written(bad):
    with pytest.raises(PrivateError):
        private.check(f"<p>{bad}</p>")


def test_the_numbers_are_the_files(report, tmp_path):
    """What the page's scripts read are the derivatives' own numbers: the signals bit for bit, labels whole, images and the film within half of
    their step."""
    _, doc, blobs = _doc(report)
    root = report.page.parent
    folder = Folder.read(root, "01")
    (run,) = folder.runs()
    r = doc["runs"][0]
    table = measure.read_table(run.find("timeseries", desc="confounds", ending=".tsv").path)
    values = pack.unpacked(r["signals"], blobs[r["signals"]["blob"]])
    assert "global_signal_derivative1" not in r["signals"]["names"] and r["marked"] == [12] and r["worst"] == 12  # fmt: skip
    for name, row in zip(r["signals"]["names"], values, strict=True):
        assert np.array_equal(row, table[name], equal_nan=True), name

    def whole(name):
        spec = doc["images"][name]
        box = pack.unpacked(spec, blobs[spec["blob"]])
        return box * (1 if spec["kind"] == "labels" else spec["step"]), np.vstack([spec["affine"], [0, 0, 0, 1]])  # fmt: skip

    for name, path in (("aseg", folder.anat("dseg", desc="aseg").path), ("t1w", folder.anat("T1w", desc="preproc").path), ("run0-reference", run.find("boldref", desc="coreg").path)):  # fmt: skip
        data, affine = whole(name)
        source = grids.load(path, None)
        first = np.rint(np.linalg.inv(source.affine) @ affine[:, 3])[:3].astype(int)
        there = source.data[tuple(slice(a, a + n) for a, n in zip(first, data.shape, strict=True))]
        if name == "aseg":
            codes = np.array([0, *np.unique(source.data[source.data > 0])])
            assert np.array_equal(codes[data], there)
            assert doc["images"]["aseg"]["table"][1] == ["Left-Cerebral-Cortex", "#cd3e4e"]
            continue
        step, held = doc["images"][name]["step"], data > 0
        top = held & (data < 255 * step)
        assert np.abs(data - there)[top].max() <= 0.5001 * step
    film = r["film"]
    change = pack.unpacked(film["change"], blobs[film["change"]["blob"]]) * film["step"]
    cells = pack.unpacked(doc["images"][film["cells"]], blobs[doc["images"][film["cells"]]["blob"]])
    assert film["joined"] == [1, 1, 1] and change.shape == (int((cells > 0).sum()), VOLUMES)
    assert sum(n for _, _, n in film["groups"]) == len(change)
    # the first row: the first voxel of the first group, x fastest
    group = film["groups"][0][0]
    at = np.argwhere(group == cells.T)[0][::-1]
    affine = np.vstack([doc["images"][film["cells"]]["affine"], [0, 0, 0, 1]])
    series = grids.load(run.find("bold", desc="preproc", space=None).path)
    index = np.rint(np.linalg.inv(series.affine) @ affine @ [*at, 1])[:3].astype(int)
    course = series.data[tuple(index)].astype(float)
    assert np.abs(change[0] - 100 * (course - course.mean()) / film["level"]).max() <= 0.51 * film["step"]  # fmt: skip


def test_every_vertex_is_there(report):
    _, doc, blobs = _doc(report)
    folder = Folder.read(report.page.parent, "01")
    for h, half in doc["surfaces"]["halves"].items():
        points, faces = (np.asarray(a.data) for a in _gifti.read(folder.anat("pial", hemi=h, ending=".surf.gii").path).arrays)  # fmt: skip
        got = np.cumsum(pack.unpacked(half["shapes"]["pial"], blobs[half["shapes"]["pial"]["blob"]]).reshape(3, -1), axis=1).T * 0.01  # fmt: skip
        order = np.lexsort(np.round(points, 2).T), np.lexsort(np.round(got, 2).T)
        assert np.abs(points[order[0]] - got[order[1]]).max() <= 0.0051
        triangles = np.cumsum(pack.unpacked(half["faces"], blobs[half["faces"]["blob"]]).reshape(3, -1), axis=1).T  # fmt: skip

        def corners(p, f):
            c = np.sort(np.round(p[f], 1).view([("", p.dtype)] * 3).reshape(-1, 3), axis=1)
            return np.sort(c.view([("", c.dtype)] * 3).ravel())

        assert len(triangles) == len(faces)
        assert np.allclose(np.sort(np.linalg.norm(got[triangles].mean(axis=1), axis=1)), np.sort(np.linalg.norm(points[faces].mean(axis=1), axis=1)), atol=0.02)  # fmt: skip
        names = [n for n, _ in half["names"]]
        found = pack.unpacked(half["parcels"], blobs[half["parcels"]["blob"]])
        assert names[int(np.bincount(found[found > 0]).argmax()) - 1] == f"ctx-{h.lower()}h-precentral"  # fmt: skip


def test_freesurfers_own_parcels(tmp_path, templates):
    """With FreeSurfer's folder in the output its annotation gives the parcels, vertex by vertex, and its table the holes."""
    from larmorx.freesurfer.formats import Annotation, write_annotation

    root = derivatives(tmp_path / "out")
    there = root / "sourcedata/freesurfer/sub-01"
    for k in ("surf", "label", "stats"):
        (there / k).mkdir(parents=True)
    points = np.asarray(_gifti.read(root / "sub-01/anat/sub-01_hemi-L_sphere.surf.gii").arrays[0].data)  # fmt: skip
    regions = np.where(points[:, 2] > 0, 2, np.where(points[:, 2] < -50, 1, -1)).astype(np.int32)
    names, colours = {0: "unknown", 1: "low", 2: "high"}, {0: (25, 5, 25, 0), 1: (10, 200, 30, 0), 2: (220, 20, 20, 0)}  # fmt: skip
    for h in ("lh", "rh"):
        write_annotation(Annotation(regions, names, colours), there / f"label/{h}.aparc.annot")
    line = "# Measure SurfaceHoles, SurfaceHoles, Total number of defect holes in surfaces prior to fixing, 14, unitless"  # fmt: skip
    (there / "stats/aseg.stats").write_text(line + "\n", "utf-8")
    made = write_report(root, "01", templates=templates)
    _, doc, blobs = _doc(made)
    half = doc["surfaces"]["halves"]["L"]
    found = pack.unpacked(half["parcels"], blobs[half["parcels"]["blob"]]) - 1
    assert half["names"][1:] == [["low", "#0ac81e"], ["high", "#dc1414"]]
    assert np.array_equal(found, regions[pack.ordered_mesh(np.zeros((1, 3), int), points)[0]])
    numbers = json.loads(made.numbers.read_text("utf-8"))
    assert numbers["Measured"]["surfaces"]["holes"] == 14


def test_the_words(report):
    """The parts that need no JavaScript: facts, verdicts, where each file comes from, the methods and the messages."""
    page, doc, _ = _doc(report)
    assert "45 ms (median)" in page and np.argmax(doc["runs"][0]["decays"]["counts"]) == 22
    for said in ("Anterior-Posterior (j-)", "bbregister, 6 degrees of freedom", "a phase difference", "fast (clean room)", "61 s", "2.3 GB",
                 "To make all of it again", "doi:10.1109/42.906424", "PIPE-97", "1 of 30 volumes marked", "Among the recorded are"):  # fmt: skip
        assert said in page, said
    assert "throw" not in page.split("<script")[0] and "exclude" not in page.split("<script")[0]
    numbers = json.loads(report.numbers.read_text("utf-8"))
    by = {(v["Name"], v["Of"]): v for v in numbers["Verdicts"]}
    assert by["mask_dice", "anatomy"]["Verdict"] == "good" and by["place", "task-rest"]["Verdict"] == "good"  # fmt: skip
    assert by["motion", "task-rest"]["Verdict"] == "no limit" and by["motion", "task-rest"]["Limit"] is None  # fmt: skip


def test_a_wrong_place_is_found(tmp_path, templates):
    """The run moved by 5 mm on the T1w and the T1w by 4 mm on the template: both lie beyond their limits, and the page says where to look."""
    root = derivatives(tmp_path / "out")
    off = np.eye(4)
    off[1, 3] = 5.0
    _itk(root / "sub-01/func/sub-01_task-rest_from-boldref_to-T1w_mode-image_desc-coreg_xfm.txt", WAY @ off)  # fmt: skip
    for name in ("desc-preproc_T1w", "desc-brain_mask"):
        path = root / f"sub-01/anat/sub-01_space-MNI152NLin2009cAsym_res-2_{name}.nii.gz"
        image = grids.load(path, None)
        _save(path, np.roll(image.data, 1, axis=0), image.affine)
    made = write_report(root, "01", tmp_path / "r", templates=templates)
    numbers = json.loads(made.numbers.read_text("utf-8"))
    by = {v["Name"]: v for v in numbers["Verdicts"]}
    assert by["place"]["Verdict"] == by["template_shift"]["Verdict"] == by["mask_dice"]["Verdict"] == "look"  # fmt: skip
    assert abs(by["place"]["Value"] - 5) < 1.2 and made.beyond == 3
    assert "Look here" in made.page.read_text("utf-8")
    assert not (root / "sub-01_report.html").exists()


def test_a_folder_of_fmripreps(tmp_path, capsys, templates):
    """fMRIPrep's output: a report by the command, its own is left alone; without the volumes in the run's own space there is no film, and the page
    says so."""
    root = derivatives(tmp_path / "out", by="fMRIPrep", func=False)
    words = [str(tmp_path / "raw"), str(root), "participant", "--reports-only", "--templates", str(templates.folder), "--n-threads", "1"]  # fmt: skip
    assert cli.main(words) == 0
    assert (root / "sub-01.html").read_text("utf-8") == "fMRIPrep's own report"
    page = (root / "sub-01_report.html").read_text("utf-8")
    assert "processed by fMRIPrep 25.2.6" in page and "there is no carpet" in page
    assert "To make all of it again" not in page
    assert "report: " in capsys.readouterr().err
    assert cli.main([*words[:4], "--participant-label", "02"]) == 1
    assert "holds no participant 02 (there: 01)" in capsys.readouterr().err


def test_a_folder_without_anything(tmp_path):
    (tmp_path / "sub-01/anat").mkdir(parents=True)
    with pytest.raises(FolderError, match="no T1w with its brain mask"):
        write_report(tmp_path, "01")


def test_limits_say_how_they_were_found():
    """A verdict needs a limit, and a limit needs its measurement: results made wrong on purpose that lie beyond it."""
    for key, about in verdicts.limits()["measures"].items():
        assert about["values"], key
        assert ("limit" in about) == ("found" in about) == ("good" in about), key
        if "limit" in about:
            wrong = about["found"]["wrong"]
            assert sum(v["beyond"] for v in wrong.values()) >= 0.95 * sum(v["count"] for v in wrong.values()), key  # fmt: skip
            assert about["found"]["good"]["beyond"] == 0, key


def test_many_volumes_are_joined_within_the_slice():
    """Above the film's size the voxels of a slice are joined; across slices last, as a slice is taken at one time."""
    from larmorx.pipelines.larmorprepx.report.gather import JOINED, _joined

    groups = np.zeros((9, 8, 4), np.uint8)
    groups[2:7, 2:6] = 8
    cells, of = _joined(groups, (2, 2, 1))
    assert cells.shape == (5, 4, 4) and set(np.unique(cells)) == {0, 8}
    assert cells[1, 1, 0] == 8 and cells[3, 1, 0] == 8 and cells[4, 1, 0] == 0
    assert of[0][3, 3, 3] == 1 and of[2][3, 3, 3] == 3
    assert [j[2] for j in JOINED[:3]] == [1, 1, 1]
