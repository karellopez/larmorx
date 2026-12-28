# SPDX-License-Identifier: Apache-2.0
"""What the numbers say: a verdict where its limit was measured, else where the number lies among recorded runs.

``data/report_limits.json`` holds, for each number, the values of fMRIPrep's recorded runs and, for some, a limit with how it was found:
results were made wrong on purpose (a run moved by 3 mm, a mask grown by 4), and the limit lies between them and the good ones
(``validation/investigations/larmorprepx-report``). A number without such a limit gets none: the page shows it among the others and says so.

A verdict is about the processing, never about the data: it says where to look, not what to throw away.
"""

from __future__ import annotations

import json
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from functools import cache
from typing import Any, Literal

from larmorx.pipelines.larmorprepx._images import data_path

__all__ = ["Step", "limits", "steps"]


@cache
def limits() -> dict[str, Any]:
    return json.loads(data_path("report_limits.json").read_text(encoding="utf-8"))


@dataclass(frozen=True)
class Step:
    """A number of the overview. ``of``: the run it is of (``None``: the anatomy); ``value`` as it is compared, ``text`` as it is read;
    ``verdict``: ``"good"``, ``"look"`` or ``None`` (no limit was measured); ``says``: one sentence; ``others``: the same number in the
    recorded runs; ``go``: where the page leads."""

    key: str
    title: str
    of: str | None
    value: float
    text: str
    verdict: Literal["good", "look"] | None
    says: str
    limit: float | None
    others: Sequence[float]
    go: Mapping[str, Any] = field(default_factory=dict)


def _step(key: str, value: float | None, *, of: str | None = None, go: Mapping[str, Any] | None = None) -> Step | None:  # fmt: skip
    if value is None:
        return None
    about = limits()["measures"][key]
    others = [v for _, v in about["values"]]
    scale, digits = about.get("scale", 1), about["digits"]
    unit = f" {about['unit']}" if about["unit"] else ""
    text = f"{round(value * scale, digits) + 0.0:.{digits}f}{unit}"  # (never -0.000)
    limit, verdict = about.get("limit"), None
    if limit is not None:
        good = value >= limit if about["better"] == "higher" else value <= limit
        verdict = "good" if good else "look"
        says = about["good"] if good else about["look"]
    else:
        below = sum(v < value for v in others)
        says = f"{below} of {len(others)} recorded {'runs' if of else 'heads'} are lower. No limit was measured."  # fmt: skip
    return Step(key, about["title"], of, float(value), text, verdict, says, limit, others, go or {})


def steps(doc: Mapping[str, Any]) -> list[Step]:
    """Every number of the overview, from a page's ``doc`` (:func:`.gather.gather`)."""
    m = doc["measured"]
    on, first = m.get("template", {}), (doc["template"] or [{}])[0]
    out = [
        _step("mask_dice", on.get("mask_dice"), go={"part": "anatomy"}),
        _step("contrast", m.get("contrast"), go={"part": "anatomy"}),
        _step("template_shift", on.get("median"), go={"part": "template"}),
        _step("template_worst", on.get("p95"), go={"part": "template"}),
    ]
    if m.get("surfaces"):
        out += [
            _step("thickness", m["surfaces"].get("thickness_mm"), go={"part": "surfaces"}),
            _step("holes", m["surfaces"].get("holes"), go={"part": "surfaces"}),
        ]
    del first
    for i, run in enumerate(doc["runs"]):
        r, name = m["runs"][run["name"]], run["name"]
        there = {"part": "runs", "run": i}
        after, before = r.get("place"), r.get("before_correction")
        worst = r.get("motion", {}).get("fd_max")
        out += [
            _step("place", None if after is None else after["distance"], of=name, go=there),
            _step("coverage", r.get("coverage", {}).get("in_mask"), of=name, go=there),
            _step("correction", None if after is None or before is None else before["best"] - after["best"], of=name, go=there),
            _step("motion", r.get("motion", {}).get("fd_mean"), of=name, go=there if worst is None else {**there, "volume": run.get("worst", 0)}),
            _step("steadiness", r.get("tsnr", {}).get("grey"), of=name, go=there),
        ]  # fmt: skip
    return [s for s in out if s is not None]
