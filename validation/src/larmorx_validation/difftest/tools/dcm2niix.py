# SPDX-License-Identifier: Apache-2.0
"""dcm2niix's replica under random testing, against the program itself (the suite
:mod:`larmorx_validation.parity.dcm2niix`, whose tools make the data and compare).

A case is a folder of small series made from a seed (``made_series.py``: plain, with everything scanners
tell, or that with damaged bytes; ``made_foreign.py``: PAR/REC and ECAT 7 files, half of them damaged;
``made_codecs.py``: JPEG 2000 and JPEG-LS) and one of two things:

- **a call** (``compare_command.py``): random arguments, right and wrong ones, a settings file or none, the
  folder, one of its files, or none; with ``reproduce`` the exit status, every line and every file;
- **a conversion**: options with the values they take; with ``reproduce`` every file and every line, and by
  default the same or a defect named.

What the program answers from memory it never set (a second run with other memory tells) and its crashes are
no differences: the case then ends as *expected*, with the reason.
"""

from __future__ import annotations

import random
import shlex
import tempfile
from collections import Counter
from pathlib import Path

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, group
from larmorx_validation.difftest.tools import _ants
from larmorx_validation.parity import dcm2niix as suite
from larmorx_validation.parity.harness import EXPECTED, Case, CheckList, Outcome

KINDS = ("plain", "told", "damaged", "foreign", "codecs")
#: The options of a conversion, with values they take.
VALID = {
    "-a": ("y",), "-b": ("y", "o", "y"), "-ba": ("n",), "-c": ("a comment", "", "Café"), "-d": ("0", "1", "9"),
    "-e": ("y", "o", "j", "b"), "-f": ("%s_%r", "%p_%d", "%f_%t_%e_%u", "%n_%i_%a", "%h", "%v", "%z_ä脑_%x", "a/%s"),
    "-i": ("y",), "-j": ("y",), "-l": ("y", "n"), "-m": ("n", "y", "2", "o"), "-p": ("n",), "-t": ("y",),
    "-v": ("1", "2"), "-w": ("0", "1"), "-x": ("y", "i"), "-y": ("n",), "-z": ("y", "i", "3"), "-9": (), "-1": (),
    "--big-endian": ("y",), "--terse": (), "--ignore_trigger_times": (), "--diffCyclingModeGE": ("0", "1", "2", "3"),
}  # fmt: skip


def draw(d: gen.Draw) -> dict:
    kind = d.choice("data", KINDS, (0.25, 0.3, 0.2, 0.2, 0.05))
    rng = random.Random(d.seed())
    extra = {"seed": d.seed(), "kind": kind, "what": d.choice("what", ("call", "conversion"))}
    if extra["what"] == "call":
        command = suite.tool("compare_command")
        options = [command.option(rng) for _ in range(rng.choice([0, 1, 2, 3, 4, 6]))]
        extra["settings"] = rng.choice(command.SETTINGS) if rng.random() < 0.3 else None
        extra["input"] = d.choice("input", ("folder", "file", "folder/", "nowhere", "none", "twice"), (14, 2, 2, 1, 1, 1))  # fmt: skip
        extra["output"] = d.choice("output", ("out", "missing", "none"), (16, 1, 4))
    else:
        names = rng.sample(sorted(VALID), rng.choice([1, 2, 3, 4, 6]))
        options = [[n, rng.choice(VALID[n])] if VALID[n] else [n] for n in names]
    groups = [group(words[0], *words) for words in options]
    return {"groups": groups, "options": sorted({w[0] for w in options}), "extra": extra}


def case(recipe: dict, impl: str, *, cid=None, description=None, case_prefix=None, **kw) -> Case:
    return Case(cid or _ants.case_id(recipe), "difftest", description or _ants.describe(recipe), {"recipe": recipe, **kw})  # fmt: skip


def _data(at: Path, extra: dict) -> Path:
    folder = at / "made" / "scan"
    if extra["kind"] == "codecs":
        suite.tool("made_codecs").folder(folder, 0, extra["seed"])
        return folder
    if extra["kind"] == "foreign":
        make = suite.tool("made_foreign")
        make.ENDLESS = False  # (no file that keeps the program going for ever)
        make.folder(folder, 0, extra["seed"], clean=False)
        if extra["seed"] % 2:
            make.damage(folder, random.Random(extra["seed"]))
        return folder
    make = suite.tool("made_series")
    make.folder(folder, 0, extra["seed"], clean=False, told=extra["kind"] != "plain")
    if extra["kind"] == "damaged":
        make.damage(folder, random.Random(extra["seed"]))
    return folder


def _call(folder: Path, recipe: dict, at: Path, checks: CheckList) -> None:
    extra = recipe["extra"]
    where = {
        "folder": [str(folder)], "folder/": [f"{folder}/"], "nowhere": ["nowhere"], "none": [],
        "twice": [str(folder)] * 2, "file": [str(p) for p in sorted(folder.iterdir())[:1]],
    }[extra["input"]]  # fmt: skip
    out = [] if extra["output"] == "none" else ["-o", extra["output"]]
    given = [*out, *arguments(recipe), *where]
    judge = suite.tool("compare_command").judge
    kind, what, _, _ = judge(given, extra["settings"], [folder], suite.settings(at))
    checks("reproduce: the call", kind != "different", detail=what)
    if kind in ("crashed", "never set"):
        raise Outcome(EXPECTED, {"crashed": "the program crashed"}.get(kind, "memory never set"))


def _conversion(folder: Path, recipe: dict, at: Path, checks: CheckList) -> None:
    count: Counter = Counter()
    options = shlex.join(arguments(recipe))
    for mode in ("reproduce", "fix"):
        wrong = suite.series(folder, options, at, (mode,), count)
        name = "reproduce: files and lines" if mode == "reproduce" else "fix, without a notice"
        checks(name, not wrong, detail=" | ".join(wrong)[:900])
    if count["the program crashed"]:
        raise Outcome(EXPECTED, "the program crashed")


def run(case: Case, checks: CheckList) -> None:
    recipe = case.payload["recipe"]
    with tempfile.TemporaryDirectory(prefix="lx-dcm2niix-") as name:
        at = Path(name).resolve()
        folder = _data(at, recipe["extra"])
        what = _call if recipe["extra"]["what"] == "call" else _conversion
        what(folder, recipe, at, checks)
    if case.payload.get("expect") == "divergence" and all(c.passed for c in checks.checks):
        raise Outcome(EXPECTED, case.payload.get("reason", ""))


TOOL = Tool(
    name="dcm2niix",
    title="dcm2niix (replica)",
    suite="dcm2niix",
    implementations=("replica",),
    draw=draw,
    case=case,
    run=lambda impl: run,
    exact=lambda impl: False,
    exact_checks=(),
    timeout=300,
    unavailable=suite.available,
    family="dcm2niix",
)
