# SPDX-License-Identifier: Apache-2.0
"""The bridge from FreeSurfer's black-box probes to random testing (``larmorx_validation.difftest.probes``): the
recipe, the verdicts and the shrinking, with runs made up here (no FreeSurfer)."""

from __future__ import annotations

import pytest

difftest = pytest.importorskip("larmorx_validation.difftest")

from larmorx_validation.difftest import core, probes, runner, shrink, tools  # noqa: E402
from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.parity import harness  # noqa: E402

NAME = "freesurfer-mri-matrix-multiply"


def _judged(monkeypatch, tmp_path, runs: dict) -> core.Judgement:
    """The verdict where each side's run gives ``runs[side]``: exit status, stdout, notices, files."""

    def run_side(probe, case, candidate, inputs, root, ws, timeout=0):
        side = "fs" if candidate is None else candidate[candidate.index("--upstream-defects") + 1]
        code, out, notes, files = runs[side]
        kept = root / f"out-{side}"
        kept.mkdir()
        for name, text in files.items():
            (kept / name).write_text(text, encoding="utf-8")
        return code, out, "", notes, {name: kept / name for name in files}

    monkeypatch.setattr(blackbox, "run_side", run_side)
    monkeypatch.setattr(probes, "workspace", lambda: tmp_path)
    monkeypatch.setattr(probes, "_made", lambda *a: tmp_path / "small")
    tool = tools.get(NAME)
    j, _, _ = runner.execute(tool, core.make_recipe(tool, "test", 0), "replica")
    return j


SAME = (0, "one\n", [], {"o.dat": "1 2 3\n"})


@pytest.mark.parametrize(
    ("reproduce", "fix", "verdict", "signature"),
    [
        (SAME, SAME, core.AGREE, ()),
        # a correction: another result, with its notice
        ((0, "one\n", ["FS-1675"], SAME[3]), (0, "two\n", ["FS-1675"], {}), core.AGREE, ()),
        # a difference larmorx says nothing of
        (SAME, (0, "two\n", [], SAME[3]), core.DIFFER, ("fix, without a notice: stdout",)),
        ((1, "one\n", [], {"o.dat": "1 2 4\n"}), SAME, core.DIFFER,
         ("reproduce: FreeSurfer's", "reproduce: exit status", "reproduce: file o.dat")),
        # a notice where nothing changes, and a line of larmorx's own that is no notice
        (SAME, (0, "one\n", ["FS-1675"], SAME[3]), core.NOTICE, ("notice: FS-1675",)),
        (SAME, (0, "one\n", ["larmorx: a word"], SAME[3]), core.AGREE, ()),
        # what memory held
        ((0, "x\n", ["FS-1676"], SAME[3]), SAME, runner.UNDEFINED, ("undefined: FS-1676",)),
    ],
)  # fmt: skip
def test_verdicts(monkeypatch, tmp_path, reproduce, fix, verdict, signature):
    j = _judged(monkeypatch, tmp_path, {"fs": SAME, "reproduce": reproduce, "fix": fix})
    assert (j.verdict, set(j.signature)) == (verdict, set(signature)), j.detail


def test_a_call_both_refuse_agrees(monkeypatch, tmp_path):
    refused = (1, "no\n", [], {})
    j = _judged(monkeypatch, tmp_path, dict.fromkeys(("fs", "reproduce", "fix"), refused))
    assert (j.verdict, j.status) == (core.AGREE, harness.BOTH_ERROR)
    assert not list(tmp_path.glob("case-*"))


def test_the_words_of_a_call_are_dropped_an_option_at_a_time():
    recipe = {"groups": [core.required("words", "-v", "-s", "bert", "-im", "a.dat", "-om", "o.dat")],
              "inputs": {}, "tool": NAME, "extra": {"seed": 1}}  # fmt: skip

    def run(r: dict) -> core.Judgement:
        words = core.arguments(r)
        shows = "a.dat" in words and "-om" in words
        return core.Judgement(core.DIFFER if shows else core.AGREE, ("stdout",) if shows else ())

    small, kept, _, _ = shrink.shrink(recipe, ("stdout",), run, extra=tools.get(NAME).shrink)
    assert core.arguments(small) == ["a.dat", "-om", "o.dat"]
    assert kept
    assert not list(
        tools.get(NAME).shrink({**recipe, "groups": [core.required("words", "a", "b")]})
    )


def test_every_probe_draws_the_same_call_from_the_same_seed():
    names = [n for n in tools.names() if tools.get(n).suite == "freesurfer-probes"]
    assert len(names) >= 8
    for name in names:
        a, b = (core.make_recipe(tools.get(name), "seed", 1) for _ in range(2))
        assert a == b
        assert a["extra"]["seed"] == b["extra"]["seed"]
        assert all(isinstance(w, str) for w in core.arguments(a))


def test_a_notice_after_a_message_without_a_line_end():
    text = "Error: Image dimensions differ 3 4larmorx: upstream defect DCM-19 (dcm2niix) reproduced: x\nmore\n"
    assert blackbox.split_notices(text) == ("Error: Image dimensions differ 3 4more\n", ["DCM-19"])
    assert blackbox.split_notices("larmorx: a line\n") == ("", ["larmorx: a line"])


def test_a_name_that_is_no_utf8_text_is_larmorxs_with_a_replacement(tmp_path):
    kept = tmp_path / "volume.txt"
    kept.write_text("1 2 3\n")
    probe = blackbox.Probe("mri_convert", lambda n, seed: [], {})
    case = blackbox.Case("odd-name", ("in.dcm", "o.mgz"))
    official, ours, other = (
        (0, "", "", [], {name: kept}) for name in ("o\udcff.mgz", "o\ufffd.mgz", "o_.mgz")
    )
    assert blackbox.differences(case, "reproduce", official, ours, probe) == []
    assert blackbox.differences(case, "reproduce", official, other, probe)[0][0] == "files left"
