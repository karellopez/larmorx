# SPDX-License-Identifier: Apache-2.0
"""What the pages of FreeSurfer's programs measure themselves, and the cases their records list."""

import json

import numpy as np
from larmorx_validation.evidence import core
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence.freesurfer_mri_pretess import touching
from larmorx_validation.freesurfer import record_cases


def cube(*on):
    v = np.zeros((4, 4, 4), dtype=bool)
    for p in on:
        v[p] = True
    return v


def test_voxels_that_touch_only_at_an_edge_or_a_corner():
    assert touching(cube((1, 1, 1), (2, 1, 1))) == (0, 0)
    assert touching(cube((1, 1, 1), (2, 2, 1))) == (1, 0)
    assert touching(cube((1, 1, 1), (2, 2, 1), (2, 1, 1))) == (0, 0)
    assert touching(cube((1, 2, 1), (2, 1, 1))) == (1, 0)
    assert touching(cube((1, 1, 1), (2, 2, 2))) == (0, 1)
    # joined through two voxels, side by side by side
    assert touching(cube((1, 1, 1), (2, 1, 1), (2, 2, 1), (2, 2, 2))) == (0, 0)
    # one of the two alone leaves an edge
    assert touching(cube((1, 1, 1), (2, 1, 1), (2, 2, 2))) == (1, 1)


def test_the_quiet_machines_table(tmp_path):
    ctx = core.Context(repo=tmp_path, site=tmp_path, cache=tmp_path)
    rep = {"cases": [{"id": f"{page.QUIET_RUN}/0007-mri_x", "description": "recon-all's call: a head made even"}]}  # fmt: skip
    assert page.quiet_table(ctx, "mri_x", rep) is None
    for n, recorded, port in ((1, 90.0, [2.0, 1.5]), (4, 60.0, [0.5, 0.6]), (8, 60.0, [0.4, 0.4])):
        path = tmp_path / page.QUIET.format(n)
        path.parent.mkdir(parents=True, exist_ok=True)
        row = {"run": page.QUIET_RUN, "step": "0007-mri_x", "program": "mri_x", "threads": n, "recorded": recorded, "port": port, "exit_ok": True}  # fmt: skip
        path.write_text(json.dumps([row, {**row, "program": "mri_y"}]), encoding="utf-8")
    t = page.quiet_table(ctx, "mri_x", rep)
    (row,) = t["rows"]
    assert row["head"] == "Call" and row["sub"] == "step 7"
    assert [c["text"] for c in row["cells"]] == ["90.0", "60.0", "1.50", "0.50", "0.40", "120 times"]  # fmt: skip


def test_a_black_boxs_lines_as_cases():
    def row(case, code, reproduce, fix, notices=(), differ=()):
        return {"case": case, "args": ["--o", "/somewhere/out.mgz"], "inputs": "made", "exit": code, "files": 1,
                "reproduce": {"verdict": reproduce, "notices": [], "differ": [] if reproduce == "SAME" else ["exit 1, not 0"]},
                "fix": {"verdict": fix, "notices": list(notices), "differ": list(differ)}}  # fmt: skip

    rows = [
        row("plain", 0, "SAME", "SAME"),
        row("refused", 1, "SAME", "SAME"),
        row("crash", 139, "SAME", "FIXED", ["FS-9999: gone"], ["exit 1, not 139"]),
        row("wrong", 0, "DIFFERS", "DIFFERS"),
    ]
    got = record_cases.black_box("mri_x", rows, {"": "a small made head"})
    assert [c["outcome"] for c in got] == ["pass", "both-error", "corrected", "fail"]
    assert [c["verdict"] for c in got] == ["bit-identical", "both-reject", "d13", "open"]
    assert got[0]["command"] == "mri_x --o out.mgz" and "FS-9999" in got[2]["reason"]
    assert got[3]["checks"] == "0/1" and got[3]["reason"] == "exit 1, not 0"
