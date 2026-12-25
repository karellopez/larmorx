# SPDX-License-Identifier: Apache-2.0
"""The cases of a FreeSurfer replica's record, one entry a comparison, for the documentation
site's case explorer (:mod:`larmorx_validation.evidence`): recon-all's recorded steps replayed, and
the command lines of a program's probe beside FreeSurfer's own program.

Each entry: ``id``, ``category``, ``description``, ``command``, ``outcome`` (pass, both-error,
expected-divergence, fail), ``verdict`` (the site's taxonomy), ``checks`` and ``reason``."""

from __future__ import annotations

import re
import statistics
from collections.abc import Iterable
from pathlib import PurePath

VERDICT = {"pass": "bit-identical", "both-error": "both-reject", "expected-divergence": "divergence", "fail": "open"}  # fmt: skip


def command(program: str, args: Iterable[str]) -> str:
    """A command line without the folders it ran in."""
    return " ".join([program, *(PurePath(a).name if a.startswith("/") else a for a in args)])


def entry(cid: str, category: str, description: str, cmd: str, outcome: str, checks: str, reason: str) -> dict:  # fmt: skip
    return {"id": cid, "category": category, "description": description, "command": cmd,
            "outcome": outcome, "verdict": VERDICT[outcome], "checks": checks, "reason": reason}  # fmt: skip


def recorded(steps: list[dict], what: dict[str, tuple[str, str]]) -> list[dict]:
    """recon-all's recorded steps (``run``, ``step``, ``mode``, ``verdict``), one case a step.
    ``what``: the step's kind ("1st", ...; :func:`kinds`) -> (description, command)."""
    out = []
    for run, step in sorted({(s["run"], s["step"]) for s in steps}):
        of = [s for s in steps if (s["run"], s["step"]) == (run, step)]
        good = [s["mode"] for s in of if s["verdict"] == "reproduced"]
        kind = kinds(steps)[(run, step)]
        text, cmd = what[kind] if kind in what else what[""]
        ok = len(good) == len(of)
        modes = " and in ".join(f"`{m}`" for m in dict.fromkeys(s["mode"] for s in of))
        reason = (
            f"the recorded file's values and header, every byte but the command line it keeps, and the exit status, in {modes}"
            if ok
            else "not reproduced: "
            + ", ".join(f"`{s['mode']}`" for s in of if s["mode"] not in good)
        )
        out.append(
            entry(
                f"{run}/{step}",
                "recon-all",
                text,
                cmd,
                "pass" if ok else "fail",
                f"{len(good)}/{len(of)}",
                reason,
            )
        )
    return out


def kinds(steps: list[dict]) -> dict[tuple[str, str], str]:
    """Each recorded step's place among its run's steps of the program: "1", "2", ..."""
    out = {}
    for run in {s["run"] for s in steps}:
        for k, step in enumerate(sorted({s["step"] for s in steps if s["run"] == run}), 1):
            out[(run, step)] = str(k)
    return out


def speed_rows(
    per: dict[tuple[str, str, int], dict], labels: dict[str, str], steps: list[dict]
) -> list[dict]:
    """The record's speed rows: ``per[(run, step, threads)]`` the seconds of each side
    (``freesurfer``, ``port`` and, when it ran, ``base``: the clean room), as medians. ``steps``: every recorded step of the
    program, which gives a timed one its place in its run ("1", ...: ``labels``)."""
    out = []
    order = kinds(steps)
    for run, step in sorted({(r, s) for r, s, _t in per}):
        th = {}
        for (r, s, t), row in sorted(per.items()):
            if (r, s) != (run, step):
                continue
            th[str(t)] = {"runs": len(row["port"]), "official_s": round(statistics.median(row["freesurfer"]), 2),
                          "port_s": round(statistics.median(row["port"]), 2)}  # fmt: skip
            if row.get("base"):
                th[str(t)]["clean_s"] = round(statistics.median(row["base"]), 2)
        out.append({"head": run, "step": step, "threads": th, "clean_room": any("clean_s" in x for x in th.values()),
                    "label": f"{labels.get(order[(run, step)], step)}, {re.sub(r'-(classic|v8).*$', '', run)}"})  # fmt: skip
    return out
