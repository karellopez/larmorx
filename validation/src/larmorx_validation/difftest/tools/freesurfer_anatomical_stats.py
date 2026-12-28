# SPDX-License-Identifier: Apache-2.0
"""``mris_anatomical_stats``: the clean room (``crates/larmorx-fs-surfaces``, written from ``specs/mris_anatomical_stats.md``) against FreeSurfer 8.2.0's program, by
the clean-room implementers (FreeSurfer's program is run, never opened; never with ``-v``).

A case is one small made subject (:func:`larmorx_validation.parity.freesurfer_anatomical_stats.head`) and a call that measures it. Judged as
the suite judges a line. Inputs are written under ``TMPDIR``; no run is stored in the oracle-output cache.
"""

from __future__ import annotations

from collections import Counter

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, group
from larmorx_validation.difftest.tools.freesurfer_place import case

NAME = "freesurfer-anatomical-stats"


def draw(d: gen.Draw) -> dict:
    subject = {
        "seed": d.seed(),
        "times": d.choice("times", (1, 2, 3)),
        "size": d.choice("size", (0.8, 1.0, 1.3)),
        "voxels": d.choice("voxels", (6, 17, 140)),
        "cached": d.chance("cached", 0.5),
    }
    side = d.choice("side", ("lh", "rh"))
    chances = {
        f"-a r/label/{side}.regions.annot": 0.5, f"-a r/label/{side}.few.annot": 0.3, f"-l {side}.spot.label": 0.2, "-b": 0.6, "-no-th3": 0.5, "-f t.txt": 0.8, "-noglobal": 0.2,
        f"-cortex r/label/{side}.cortex.label": 0.5, "-c c.txt": 0.3, "-nsmooth 1": 0.15, "-nsmooth 9": 0.15, "-crosscheck": 0.1, "-i 1.5 3": 0.1, "-white mid": 0.1, "-pial mid": 0.1,
    }  # fmt: skip
    given = [x.split() for k, (x, chance) in enumerate(chances.items()) if d.chance(f"option.{k}", chance)]  # fmt: skip
    groups = [group(w[0], *w) for w in given]
    names = ["r", side, d.choice("surface", ("white", "pial", "mid"))]
    extra = {"subject": subject, "names": names}
    return {"groups": groups, "inputs": {}, "options": [w[0] for w in given], "extra": extra}


def _run(case, checks) -> None:
    from larmorx_validation.parity import freesurfer_anatomical_stats as suite
    from larmorx_validation.parity.freesurfer_lines import compare_lines, folder
    from larmorx_validation.parity.harness import EXPECTED, Outcome

    if why := suite.available():
        raise Outcome("skipped", why)
    recipe = case.payload["recipe"]
    line = " ".join([suite.HERE, *arguments(recipe), *recipe["extra"]["names"]])
    ways: Counter[str] = Counter()
    with folder(lambda where: suite.head(where / "r", **recipe["extra"]["subject"])) as at:
        wrong = compare_lines(suite.PROGRAM, [line], at, ways, mask=suite.mask)
    checks("the answer", not wrong, detail="; ".join(wrong)[:2000])
    corrected = [k for k in ways if k and k != "the same"]
    if not wrong and corrected:
        raise Outcome(EXPECTED, corrected[0])


def _unavailable() -> str:
    from larmorx_validation.parity import freesurfer_anatomical_stats as suite

    return suite.available()


#: mris_anatomical_stats's clean room against FreeSurfer 8.2.0.
TOOL = Tool(
    name=NAME,
    title="mris_anatomical_stats (clean room)",
    suite="freesurfer-anatomical-stats",
    implementations=("clean-room",),
    draw=draw,
    case=case,
    run=lambda impl: _run,
    exact=lambda impl: True,
    exact_checks=("the answer",),
    group_differences="implementation",
    timeout=300,
    weight=0.3,
    unavailable=_unavailable,
    family="freesurfer",
    notes="needs FreeSurfer 8.2.0's package",
)
