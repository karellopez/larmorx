# SPDX-License-Identifier: Apache-2.0
"""The evidence pages of FreeSurfer's smaller programs: labels in their own colours, what a program says without what differs between
any two runs, transforms' files read as they stand, a record of several programs taken apart, and which defects a run names."""

from __future__ import annotations

import io
from types import SimpleNamespace

import numpy as np
import pytest
from larmorx_validation.evidence import example as exm
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import surface
from larmorx_validation.evidence.core import Context
from larmorx_validation.evidence.freesurfer_transforms import matrix


@pytest.fixture
def ctx(tmp_path) -> Context:
    return Context(repo=tmp_path, site=tmp_path / "site", cache=tmp_path / "cache", compute=False)


def picture(ctx: Context, name: str) -> np.ndarray:
    from PIL import Image

    raw = next(ctx.site.rglob(name)).read_bytes()
    return np.asarray(Image.open(io.BytesIO(raw)))


def test_a_label_is_drawn_in_its_own_colour_and_the_plain_one_not_at_all(ctx):
    base = np.full((1, 4), 100.0)
    labels = np.array([[0, 2, 7, 256]])
    name = exm.poster_regions(ctx, base, labels, np.ones((1, 4), bool), 0.0, 200.0, {"2": [255, 0, 0, "two"]}, 256)  # fmt: skip
    rgba = picture(ctx, name)
    grey = 128  # 100 of 0 to 200
    assert rgba[0, 0, :3].tolist() == rgba[0, 3, :3].tolist() == [grey] * 3
    assert rgba[0, 1, 0] > 200 and rgba[0, 1, 1] < 60  # two thirds red
    assert rgba[0, 2, :3].tolist() == [128] * 3  # a label the table does not name: grey


def test_a_region_of_the_surface_has_its_colour():
    colour = surface.regions(np.array([-1.0, 5.0, 6.0]), {"5": [0, 255, 0, "five"]})
    assert colour[1].tolist() == [0.0, 1.0, 0.0]
    assert colour[0].tolist() == colour[2].tolist() == [200 / 255, 195 / 255, 186 / 255]


def test_what_a_program_says_without_its_folder_and_a_temporary_name(tmp_path):
    (tmp_path / "fs").mkdir()
    text = "/x/y/freesurfer/8.2.0/bin/mris_convert a b\nwriting /tmp/MRISupsample.tmpsurf.6gah4O\n"
    (tmp_path / "fs/stdout").write_text(text, encoding="utf-8")
    entry = SimpleNamespace(dir=tmp_path)
    assert clean.said(entry, "fs") == "mris_convert a b\nwriting /tmp/MRISupsample.tmpsurf.*\n"


def test_the_defects_a_run_names(tmp_path):
    line = "larmorx: upstream defect FS-2442 (FreeSurfer) corrected: they are kept [...]"
    (tmp_path / "clean-fix.log").write_text(f"$ x\n--- stdout\nFS-1\n--- stderr\n{line}\n", encoding="utf-8")  # fmt: skip
    assert clean.corrected(SimpleNamespace(dir=tmp_path)) == ["FS-2442"]


@pytest.mark.parametrize(
    ("text", "rows"),
    [
        ("type = 1\n1 4 4\n1 0 0 5 \n0 1 0 6 \n0 0 1 7 \n0 0 0 1 \nsrc volume info\n", 4),
        ("MNI Transform File\n\nLinear_Transform = \n1 0 0 5\n0 1 0 6\n0 0 1 7;\n", 3),
        ("1 0 0 5\n0 1 0 6\n0 0 1 7\n0 0 0 1\n", 4),
    ],
)
def test_a_transform_is_read_as_it_stands(tmp_path, text, rows):
    (tmp_path / "t").write_text(text, encoding="utf-8")
    found = matrix(tmp_path / "t")
    assert len(found) == rows
    assert found[:3] == ["1 0 0 5", "0 1 0 6", "0 0 1 7"]


def test_the_crosshair_in_the_slice_asked_for():
    mask = np.zeros((9, 9, 9), bool)
    mask[1:8, 6, 1:8] = True  # the slice with the most of it
    mask[3:6, 4, 3:6] = True  # the middle one
    assert clean.most(mask, "coronal")[1] == 6
    assert clean.most(mask, "coronal", 0.5) == [4, 4, 4]


def test_a_record_of_several_programs_gives_each_its_own_cases(monkeypatch):
    record = {"results": [{"case": c, "category": "lines", "status": "pass", "checks_passed": 1, "checks_total": 1, "measured": {"3 lines": 0}} for c in
                          ("mri_diff-headers", "mri_seg_diff-merge", "mri_diff-recorded-ds000005-sub-01-classic", "mri_diff on a head-calls")]}  # fmt: skip
    text = "| `mri_diff-headers` | pass | 1/1 | mri_diff: volumes that differ |\n"
    monkeypatch.setattr(clean.page, "load", lambda _ctx, _name: record)
    monkeypatch.setattr(clean.fs, "repo_file", lambda *_a: SimpleNamespace(read_text=lambda encoding: text))  # fmt: skip
    p = clean.Program("mri_diff", "freesurfer-small-volumes", prefix="mri_diff")
    cases = clean.cases_of(SimpleNamespace(repo=None), p, {"mri_diff-headers": "shown"})
    assert [c["id"] for c in cases] == ["mri-diff/headers", "mri-diff/recorded-ds000005-sub-01-classic", "mri-diff/mri_diff on a head-calls"]  # fmt: skip
    assert cases[0]["description"] == "3 command lines: volumes that differ"
    assert cases[0]["example"] == "shown"
    assert cases[1]["category"] == "recon-all"
    assert all(list(c["results"]) == ["mri-diff"] for c in cases)


def test_a_verdict_stands_where_it_can_be_read():
    rows = [
        {"head": "one", "cells": [{"text": "1 0"}, {"text": "the same"}], "verdict": "bit-identical"},
        {"head": "", "cells": [{"text": "0 1"}, {"text": "the same"}], "verdict": "bit-identical"},
        {"head": "two", "cells": [{"text": "2 0"}, {"text": "corrected"}], "verdict": "d13"},
    ]  # fmt: skip
    t = clean.judged(clean.common.table("t", "T", ["Transform", "FreeSurfer", "clean room"], rows))
    assert [r["cells"][-1] for r in t["rows"]] == [{"verdict": "bit-identical"}, {"text": "the same"}, {"verdict": "d13", "text": "corrected"}]  # fmt: skip
    assert clean.judged(t) is t and len(t["rows"][0]["cells"]) == 2  # once is enough
    numbers = [{"head": "a", "cells": [{"v": 3, "fmt": "count"}], "verdict": "bit-identical"}]
    t = clean.judged(clean.common.table("n", "N", ["Structure", {"label": "Voxels", "num": True}], numbers))  # fmt: skip
    assert t["columns"][-1]["label"] == "Verdict" and t["rows"][0]["cells"][-1] == {"verdict": "bit-identical"}  # fmt: skip
