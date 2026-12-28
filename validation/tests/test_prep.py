# SPDX-License-Identifier: Apache-2.0
"""The comparison of larmorprepx with the recorded runs: its measures, its table and its record, on
made-up results (no recorded run is read)."""

import dataclasses
import json

import numpy as np
import pytest
from larmorx_validation import prep
from larmorx_validation.prep.measure import Difference, Transform, compare
from larmorx_validation.prep.report import SURFACES, short, write
from larmorx_validation.prep.steps import STEPS

import larmorx as lx
from larmorx.image import Image
from larmorx.transforms import itk


def _save(path, data):
    lx.save(Image(np.asfortranarray(data), np.diag([2.0, 2, 2, 1])), path)
    return path


def test_images_and_labels(tmp_path):
    rng = np.random.default_rng(0)
    a = _save(tmp_path / "a.nii", rng.random((12, 12, 12)).astype(np.float32))
    assert compare("t1w", a, a).verdict == "exact"
    b = _save(tmp_path / "b.nii", np.asarray(lx.load(a).data) + np.float32(1e-4))
    d = compare("t1w", a, b)
    assert d.verdict == "within" and 0 < d.numbers["max_abs"] < 2e-4
    c = _save(tmp_path / "c.nii", rng.random((12, 12, 12)).astype(np.float32))
    assert compare("t1w", a, c).verdict == "BEYOND"
    m = np.zeros((12, 12, 12), np.uint8)
    m[2:10, 2:10, 2:10] = 1
    n = m.copy()
    n[2, 2, 2] = 0
    x, y = _save(tmp_path / "m.nii", m), _save(tmp_path / "n.nii", n)
    d = compare("mask", x, y)
    assert d.verdict == "within" and d.numbers["changed"] == 1


def test_transforms_by_points(tmp_path):
    mask = _save(tmp_path / "mask.nii", np.ones((10, 10, 10), np.uint8))
    files = []
    for name, shift in (("a", 0.0), ("b", 0.1), ("c", 3.0)):
        text = "#Insight Transform File V1.0\n#Transform 0\nTransform: AffineTransform_double_3_3\n"
        text += f"Parameters: 1 0 0 0 1 0 0 0 1 {shift} 0 0\nFixedParameters: 0 0 0\n"
        path = tmp_path / f"{name}.txt"
        path.write_text(text)
        assert len(itk.read(path)) == 1
        files.append(Transform((path,), mask))
    a, b, c = files
    assert compare("to_template", a, a).verdict == "exact"
    d = compare("to_template", a, b)
    assert d.verdict == "within" and abs(d.numbers["mean_mm"] - 0.1) < 1e-9
    assert compare("to_template", a, c).verdict == "BEYOND"


def _row(verdict, mean, **more):
    numbers = {"mean_mm": mean, "p95_mm": 2 * mean, "max_mm": 3 * mean, "points": 9}
    row = prep.Row("ds1-sub-1", "normalization", "to_template", verdict, "text |x|", 1.0, numbers)
    return dataclasses.replace(row, **more)


def test_beside_and_table():
    ours = _row("BEYOND", 0.3)
    near, far = (Difference(False, False, f"{v} mm", {"mean_mm": v}) for v in (0.2, 0.4))
    # As far from the first recording as the two are from each other, or nearer to the second
    assert prep.beside(ours, far, far).verdict == "as its own"
    assert prep.beside(_row("BEYOND", 0.5), far, near).verdict == "as its own"
    assert prep.beside(ours, near, far).verdict == "BEYOND"
    row = prep.beside(ours, near, far)
    lines = prep.table([row, dataclasses.replace(row, result="from_template")]).splitlines()
    start = "| ds1-sub-1 | normalization | to_template | BEYOND | text \\|x\\| | 0.4 mm | 0.2 mm |"
    assert lines[2].startswith(start)
    assert lines[3].startswith("|  |  | from_template |")
    assert short(dataclasses.asdict(row) | {"second_numbers": {"ncc": 0.99}}).endswith(
        "[r = 0.9900]"
    )


def test_record(tmp_path):
    rows = [
        ("replica reproduce", _row("within", 0.1)),
        ("between", _row("within", 0.2)),
        ("replica reproduce", _row("within", 0.3, step="chain")),
        ("clean-room fix", _row("exact", 0.0, step="chain")),
    ]
    file = tmp_path / "rows.jsonl"
    with file.open("w") as f:
        for mode, row in rows:
            f.write(json.dumps({"mode": mode, "larmorx": "abc", **dataclasses.asdict(row)}) + "\n")
    page = write([file], tmp_path / "out")
    text = page.read_text()
    assert "| to_template | 0.10 mm (95 %: 0.20) | 0.30 mm (95 %: 0.60) | exact | 0.20 mm" in text
    # The words before the tables are kept when the record is written again
    page.write_text("Words.\n\n" + text)
    assert write([file], tmp_path / "out").read_text() == "Words.\n\n" + text
    assert short({"verdict": "within", "numbers": {"ncc": 1 - 2e-5}, "text": ""}) == "r = 1 - 2e-05"


def test_steps_have_their_own_names():
    names = [s.name for s in STEPS]
    assert len(set(names)) == len(names)
    volume = [s.name for s in STEPS if not s.functional and s.name not in SURFACES]
    assert volume[-1] == "chain"
    assert set(SURFACES) <= set(names)  # the report has a place for each


def test_a_failure_is_never_left_out_silently(tmp_path):
    row = {
        "mode": "clean-room fix",
        "run": "a",
        "step": "fs-mask",
        "larmorx": "c0ffee",
        "numbers": {},
    }
    failed = {**row, "result": "-", "verdict": "FAILED", "text": "an error"}
    made = {**row, "result": "refined mask", "verdict": "exact", "text": "bit-identical"}
    file = tmp_path / "rows.jsonl"

    def record(*rows):
        file.write_text("".join(json.dumps(r) + "\n" for r in rows))
        return write([file], tmp_path / "out").read_text()

    for rows in ((failed, made), (made, failed, made)):  # measured again since
        assert "| refined mask | 1 | 1 |" in record(*rows)
    for rows in ((failed,), (failed, made, failed), (failed, {**made, "step": "fs-way"})):
        with pytest.raises(SystemExit, match=r"not measured again: a fs-mask \(clean-room fix\)"):
            record(*rows)


def test_the_functional_runs_have_their_own_tables(tmp_path):
    base = {"step": "bold-motion", "text": "x", "larmorx": "c0ffee"}
    near = {"mean_mm": 0.01, "p95_mm": 0.02}
    rows = [
        {**base, "run": "a", "mode": m, "result": f"task_{r}: motion", "verdict": v, "numbers": n}
        for m, r, v, n in (
            ("replica reproduce", 1, "exact", {}),
            ("replica reproduce", 2, "within", near),
            ("clean-room fix", 1, "within", near),
        )
    ]
    file = tmp_path / "rows.jsonl"
    file.write_text("".join(json.dumps(r) + "\n" for r in rows))
    text = write([file], tmp_path / "out").read_text()
    assert "| motion | 2 | 1 | 0.01 mm (95 %: 0.02) (a task_2) |" in text
    assert "| a task_2 | motion | 0.01 mm (95 %: 0.02) |" in text
    assert "The same, larmorprepx's defaults" in text and "anatomy" not in text
